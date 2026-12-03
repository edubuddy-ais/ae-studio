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

/// On-demand checks inspect bounded local source snapshots and never execute project code.
pub async fn health(State(a): State<App>, h: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    static SCAN: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
    let lease = SCAN.try_acquire().map_err(|_| bad("A project health scan is already running"))?;
    let report = tokio::task::spawn_blocking(move || {
        let _lease = lease;
        let mut findings = Vec::new();
        let mut checked = 0;
        let mut skipped = 0;
        let mut bytes = 0;
        for entry in extension::inventory(&a) {
            if !matches!(entry["kind"].as_str(), Some("lua" | "luau")) { continue }
            let name = entry["path"].as_str().unwrap_or("").replace('\\', "/");
            let size = entry["bytes"].as_u64().unwrap_or(u64::MAX);
            if checked >= 64 || size > 96 * 1024 || bytes + size > 2 * 1024 * 1024 {
                skipped += 1;
                continue;
            }
            let Some(source) = assets::target(&a, &name).ok()
                .and_then(|path| assets::current(&path).ok()).flatten() else {
                skipped += 1;
                continue;
            };
            if source.len() > 96 * 1024 || bytes + source.len() as u64 > 2 * 1024 * 1024 {
                skipped += 1;
                continue;
            }
            bytes += source.len() as u64;
            checked += 1;
            findings.extend(source_findings(&name, &source));
        }
        findings.sort_by_key(|v| if v["priority"] == "high" { 0 } else { 1 });
        json!({"scope":"bounded_project_inventory","evidence":"static_source","checked":checked,
            "skipped":skipped,"bytes":bytes,"findings":findings})
    }).await.map_err(internal)?;
    Ok(Json(report))
}

fn source_findings(name: &str, source: &str) -> Vec<Value> {
    let digest = hash(source);
    let finding = |priority: &str, line: Option<usize>, reason: &str, employee: &str| {
        json!({"path":name,"hash":digest,"line":line,"priority":priority,
            "finding":reason,"employee":employee})
    };
    if let Err(error) = mlua::Compiler::new().compile(source) {
        let line = error.to_string().split(':').find_map(|part| part.trim().parse::<usize>().ok());
        return vec![finding("high", line, "The Luau compiler rejected this file.", "codex")];
    }
    let mut found = Vec::new();
    let mut remote = false;
    let mut replication = false;
    let mut particles = false;
    for (index, text) in source.lines().enumerate() {
        let code = text.split("--").next().unwrap_or("").trim();
        let check = if !remote && code.contains(".OnServerEvent:Connect(") {
            remote = true;
            Some(("Review client input validation and rate limits in this server event handler.", "security-engineer"))
        } else if !replication && code.contains(":FireAllClients(") {
            replication = true;
            Some(("Review broadcast frequency and whether every client needs this event.", "performance-engineer"))
        } else if !particles && code.split_once(".Rate").and_then(|(_, rest)| rest.trim().strip_prefix('='))
            .and_then(|rate| rate.trim().parse::<u32>().ok()).is_some_and(|rate| rate >= 200) {
            particles = true;
            Some(("Check whether this high rate assignment controls a particle emitter and measure it on mobile.", "vfx-designer"))
        } else { None };
        if let Some((reason, employee)) = check {
            found.push(finding("review", Some(index + 1), reason, employee));
        }
    }
    found
}

#[cfg(test)]
#[test]
fn health_distinguishes_compiler_failures_from_review_hints() {
    let broken = source_findings("broken.luau", "local = 3");
    assert_eq!(broken[0]["priority"], "high");
    let source = "-- emitter.Rate = 500\neffect.Rate = 250\nremote:FireAllClients(message)";
    let hints = source_findings("effect.luau", source);
    assert_eq!(hints.len(), 2);
    assert_eq!(hints[0]["line"], 2);
    assert_eq!(hints[1]["priority"], "review");
    assert_eq!(hints[0]["hash"], hash(source));
}
