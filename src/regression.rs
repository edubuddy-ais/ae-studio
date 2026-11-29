//! Owner-attached, deterministic tests for standalone Luau modules.
use super::*;
use mlua::{Lua, LuaOptions, StdLib, Value as LuaValue, VmState};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    function: String,
    args: Vec<Value>,
    expected: Value,
}

fn scalar(value: &Value) -> bool {
    value.is_null()
        || value.is_boolean()
        || value.as_str().is_some_and(|s| s.len() <= 128)
        || value
            .as_f64()
            .is_some_and(|n| n.abs() <= 9_007_199_254_740_991.)
}

pub(crate) fn attached(references: &Value) -> ResultApi<Option<Value>> {
    let files: Vec<_> = references
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| {
            item["path"]
                .as_str()
                .is_some_and(|p| p.ends_with(".regression.json"))
        })
        .collect();
    match files.as_slice() {
        [] => Ok(None),
        [file] => {
            let text = file["excerpt"].as_str().unwrap_or_default();
            if file["digest"] != hash(text) {
                return Err(bad(
                    "The regression suite must fit the complete credential-free attachment excerpt",
                ));
            }
            let spec =
                serde_json::from_str(text).map_err(|_| bad("Invalid regression suite JSON"))?;
            parse(&spec).map_err(bad)?;
            Ok(Some(spec))
        }
        _ => Err(bad("Attach one regression suite for the scoped script")),
    }
}

fn parse(spec: &Value) -> Result<Suite, String> {
    let suite: Suite =
        serde_json::from_value(spec.clone()).map_err(|_| "Invalid Luau regression suite")?;
    let mut names = std::collections::HashSet::new();
    if suite.cases.is_empty()
        || suite.cases.len() > 12
        || suite.cases.iter().any(|test| {
            !valid_id(&test.name)
                || !names.insert(&test.name)
                || test.function.is_empty()
                || test.function.len() > 48
                || !test
                    .function
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || test.args.len() > 8
                || !test.args.iter().all(scalar)
                || !scalar(&test.expected)
        })
    {
        return Err("Use 1–12 unique named cases with a function, scalar arguments and a scalar expected value".into());
    }
    Ok(suite)
}

fn lua_value(lua: &Lua, value: &Value) -> mlua::Result<LuaValue> {
    Ok(match value {
        Value::Bool(v) => LuaValue::Boolean(*v),
        Value::Number(v) => LuaValue::Number(v.as_f64().unwrap_or_default()),
        Value::String(v) => LuaValue::String(lua.create_string(v)?),
        _ => LuaValue::Nil,
    })
}

fn run_case(case: &Case, source: &str) -> mlua::Result<bool> {
    let lua = Lua::new_with(
        StdLib::MATH | StdLib::STRING | StdLib::TABLE,
        LuaOptions::default(),
    )?;
    lua.set_memory_limit(8 * 1024 * 1024)?;
    let budget = std::cell::Cell::new(0usize);
    lua.set_interrupt(move |_| {
        budget.set(budget.get() + 1);
        if budget.get() > 50_000 {
            return Err(mlua::Error::runtime(
                "Regression instruction budget exceeded",
            ));
        }
        Ok(VmState::Continue)
    });
    lua.sandbox(true)?;
    let globals = lua.globals();
    let environment = lua.create_table()?;
    for name in [
        "assert", "error", "ipairs", "pairs", "next", "select", "tonumber", "tostring", "type",
        "typeof", "math", "string", "table", "unpack",
    ] {
        environment.raw_set(name, globals.raw_get::<LuaValue>(name)?)?;
    }
    let module = lua
        .load(source)
        .set_environment(environment)
        .eval::<mlua::Table>()?;
    let function = module.raw_get::<mlua::Function>(case.function.as_str())?;
    let args: mlua::MultiValue = case
        .args
        .iter()
        .map(|value| lua_value(&lua, value))
        .collect::<mlua::Result<_>>()?;
    let actual: LuaValue = function.call(args)?;
    let expected = lua_value(&lua, &case.expected)?;
    Ok(match (&actual, &expected) {
        (LuaValue::Integer(a), LuaValue::Number(b)) => (*a as f64) == *b,
        _ => actual == expected,
    })
}

pub(crate) async fn verify(source: &str, spec: &Value) -> (&'static str, String) {
    let suite = match parse(spec) {
        Ok(suite) => suite,
        Err(error) => return ("error", error),
    };
    static RUNTIME: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
    // Move the lease with the VM, including when the caller cancels its future.
    let source = source.to_owned();
    let permit = match RUNTIME.acquire().await {
        Ok(permit) => permit,
        Err(_) => return ("error", "Luau regression runner unavailable".into()),
    };
    match tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let failed: Vec<_> = suite
            .cases
            .iter()
            .filter_map(|case| match run_case(case, &source) {
                Ok(true) => None,
                Ok(false) => Some(format!("{}: wrong return value", case.name)),
                Err(_) => Some(format!(
                    "{}: runtime, missing export or resource limit error",
                    case.name
                )),
            })
            .collect();
        if failed.is_empty() {
            (
                "passed",
                format!("{} standalone Luau cases passed", suite.cases.len()),
            )
        } else {
            ("failed", failed.join("; "))
        }
    })
    .await
    {
        Ok(result) => result,
        Err(_) => ("error", "Luau regression worker failed".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn runs_module_and_restricts_candidate_capabilities() {
        let suite =
            json!({"cases":[{"name":"damage","function":"damage","args":[10, 2],"expected":20}]});
        for (source, expected) in [
            ("return {damage=function(x,y) return x*y end}", "passed"),
            ("return {damage=function(x,y) return x+y end}", "failed"),
            (
                "return {damage=function() return require('../outside') end}",
                "failed",
            ),
            ("return {damage=function() while true do end end}", "failed"),
            (
                "return {damage=function() return table.create(1000000000) end}",
                "failed",
            ),
        ] {
            assert_eq!(verify(source, &suite).await.0, expected);
        }
    }
}
