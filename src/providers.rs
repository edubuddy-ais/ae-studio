use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Provider {
    Gemini,
    Groq,
    OpenRouter,
    FreeLlmApi,
}

impl Provider {
    fn named(name: &str) -> Result<Self, ApiError> {
        match name {
            "gemini" => Ok(Self::Gemini),
            "groq" => Ok(Self::Groq),
            "openrouter" => Ok(Self::OpenRouter),
            "freellmapi" => Ok(Self::FreeLlmApi),
            _ => Err(bad("Choose Gemini, Groq, OpenRouter or FreeLLMAPI")),
        }
    }

    fn detect(key: &str) -> Result<Self, ApiError> {
        if !(12..=512).contains(&key.len())
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        {
            return Err(bad("Invalid API key format"));
        }
        if key.starts_with("AIza") {
            Ok(Self::Gemini)
        } else if key.starts_with("gsk_") {
            Ok(Self::Groq)
        } else if key.starts_with("sk-or-") {
            Ok(Self::OpenRouter)
        } else if key.starts_with("freellmapi-") {
            Ok(Self::FreeLlmApi)
        } else {
            Err(bad(
                "Key prefix is unrecognized. Select its provider explicitly.",
            ))
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Gemini => "gemini",
            Self::Groq => "groq",
            Self::OpenRouter => "openrouter",
            Self::FreeLlmApi => "freellmapi",
        }
    }

    fn variable(self) -> &'static str {
        match self {
            Self::Gemini => "GEMINI_API_KEY",
            Self::Groq => "GROQ_API_KEY",
            Self::OpenRouter => "OPENROUTER_API_KEY",
            Self::FreeLlmApi => "FREELLMAPI_API_KEY",
        }
    }

    fn request(
        self,
        client: &reqwest::Client,
        key: &str,
    ) -> Result<reqwest::RequestBuilder, ApiError> {
        match self {
            Self::Gemini => Ok(client
                .get("https://generativelanguage.googleapis.com/v1beta/models")
                .query(&[("pageSize", 100)])
                .header("x-goog-api-key", key)),
            Self::Groq => Ok(client
                .get("https://api.groq.com/openai/v1/models")
                .bearer_auth(key)),
            Self::OpenRouter => Ok(client
                .get("https://openrouter.ai/api/v1/models")
                .bearer_auth(key)),
            Self::FreeLlmApi => {
                let port = gateway_port().map_err(bad)?;
                let local = reqwest::Client::builder()
                    .no_proxy()
                    .redirect(reqwest::redirect::Policy::none())
                    .build()
                    .map_err(internal)?;
                Ok(local
                    .get(format!("http://127.0.0.1:{port}/v1/models"))
                    .bearer_auth(key))
            }
        }
    }

    fn models(self, payload: &Value) -> Result<Vec<String>, ApiError> {
        let field = if self == Self::Gemini {
            "models"
        } else {
            "data"
        };
        let entries = payload[field]
            .as_array()
            .ok_or_else(|| bad("Unexpected model discovery response"))?;
        let mut models = Vec::new();
        for entry in entries {
            if self == Self::OpenRouter && !openrouter_free_model(entry) {
                continue;
            }
            let id = if self == Self::Gemini {
                if !entry["supportedGenerationMethods"]
                    .as_array()
                    .is_some_and(|list| list.iter().any(|m| m == "generateContent"))
                {
                    continue;
                }
                entry["name"]
                    .as_str()
                    .and_then(|name| name.strip_prefix("models/"))
            } else {
                entry["id"].as_str()
            };
            if let Some(id) = id.filter(|id| {
                !id.is_empty()
                    && id.len() <= 160
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_.:/".contains(&b))
            }) {
                models.push(id.to_string());
            }
        }
        models.sort();
        models.dedup();
        Ok(models)
    }
}

const OPENROUTER_CHAT: &str = "https://openrouter.ai/api/v1/chat/completions";

fn openrouter_free_model(entry: &Value) -> bool {
    let Some(id) = entry["id"].as_str() else {
        return false;
    };
    if !id.ends_with(":free") {
        return false;
    }
    let Some(pricing) = entry["pricing"].as_object() else {
        return false;
    };
    let zero = |value: &Value| {
        value
            .as_f64()
            .or_else(|| value.as_str()?.parse::<f64>().ok())
            == Some(0.0)
    };
    pricing.get("prompt").is_some_and(zero)
        && pricing.get("completion").is_some_and(zero)
        && pricing.values().all(zero)
}

#[derive(Deserialize)]
pub struct Check {
    provider: Option<String>,
    key: Option<String>,
    #[serde(default)]
    authorize_configuration: bool,
}

pub async fn check(
    State(a): State<App>,
    headers: HeaderMap,
    Json(input): Json<Check>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    if a.mock {
        return Err(bad("Provider checks require a live session"));
    }
    let key = input
        .key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let provider = match input.provider.as_deref() {
        Some(name) => {
            let selected = Provider::named(name)?;
            if let Some(detected) = key.and_then(|key| Provider::detect(key).ok()) {
                if selected != detected {
                    return Err(bad("Key prefix belongs to a different provider"));
                }
            }
            selected
        }
        None => Provider::detect(key.ok_or_else(|| bad("Enter an API key or select a provider"))?)?,
    };
    let key = key
        .map(str::to_owned)
        .or_else(|| configured(&a, provider.name()).map(|c| c.key))
        .or_else(|| env::var(provider.variable()).ok())
        .filter(|key| (12..=512).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic()))
        .ok_or_else(|| bad("No valid API key for this provider"))?;
    usage_policy::reserve(&a, provider.name(), false).map_err(bad)?;
    if provider == Provider::OpenRouter {
        let key_status = a
            .client
            .get("https://openrouter.ai/api/v1/key")
            .bearer_auth(&key)
            .timeout(Duration::from_secs(12))
            .send()
            .await
            .map_err(|_| bad("Could not reach OpenRouter key verification"))?;
        if !key_status.status().is_success() {
            return Err(bad(format!(
                "OpenRouter key verification returned HTTP {}",
                key_status.status().as_u16()
            )));
        }
        usage_policy::reserve(&a, provider.name(), false).map_err(bad)?;
    }
    let response = provider
        .request(&a.client, &key)?
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .map_err(|_| bad("Could not reach the selected provider"))?;
    if !response.status().is_success() {
        return Err(bad(format!(
            "Model discovery returned HTTP {}",
            response.status().as_u16()
        )));
    }
    let decoded = json_response(response, 1024 * 1024).await.map_err(bad)?;
    let mut models = provider.models(&decoded)?;
    models.retain(|id| !id.contains(&key));
    let partial = models.len() > 100
        || decoded["nextPageToken"]
            .as_str()
            .is_some_and(|p| !p.is_empty());
    models.truncate(100);
    let mut result = json!({"provider":provider.name(),"models":models,"partial":partial});
    if input.authorize_configuration && !models.is_empty() {
        let nonce = new_key();
        let mut connections = a.connections.lock().map_err(internal)?;
        connections
            .discovery
            .retain(|_, item| item.checked_at.elapsed() < Duration::from_secs(300));
        connections.discovery.insert(
            provider,
            Discovery {
                nonce: nonce.clone(),
                key,
                models,
                checked_at: std::time::Instant::now(),
                owner: requester(&headers),
            },
        );
        result["discovery"] = json!(nonce);
    }
    Ok(Json(result))
}

#[derive(Clone)]
pub struct ConnectionConfig {
    pub key: String,
    pub model: String,
}

struct Discovery {
    nonce: String,
    key: String,
    models: Vec<String>,
    checked_at: std::time::Instant,
    owner: String,
}

#[derive(Default)]
pub struct Connections {
    active: std::collections::HashMap<Provider, ConnectionConfig>,
    discovery: std::collections::HashMap<Provider, Discovery>,
    reviewer: Option<Provider>,
}

impl Connections {
    pub fn load(db: &Connection) -> rusqlite::Result<Self> {
        #[cfg(not(windows))]
        {
            let _ = db;
            Ok(Self::default())
        }
        #[cfg(windows)]
        {
            let mut connections = Self::default();
            let mut stmt =
                db.prepare("SELECT provider, model, secret FROM provider_connections")?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                if let (Ok(provider), Ok(key)) = (
                    Provider::named(&row.get::<_, String>(0)?),
                    crate::secrets::unprotect(&row.get::<_, Vec<u8>>(2)?)
                        .and_then(|data| String::from_utf8(data).map_err(std::io::Error::other)),
                ) {
                    connections.active.insert(
                        provider,
                        ConnectionConfig {
                            key,
                            model: row.get(1)?,
                        },
                    );
                }
            }
            let reviewer: Option<String> = db
                .query_row(
                    "SELECT value FROM settings WHERE name='reviewer_connection'",
                    [],
                    |row| row.get(0),
                )
                .optional()?;
            connections.reviewer = reviewer
                .as_deref()
                .and_then(|name| Provider::named(name).ok());
            Ok(connections)
        }
    }
}

pub fn configured(a: &App, name: &str) -> Option<ConnectionConfig> {
    let provider = Provider::named(name).ok()?;
    a.connections.lock().ok()?.active.get(&provider).cloned()
}

// A configured reviewer is explicit. If its encrypted credential is unavailable, the
// caller receives the selected route with no key and fails closed.
pub fn selected_reviewer(a: &App) -> Option<(&'static str, Option<ConnectionConfig>)> {
    let connections = a.connections.lock().ok()?;
    let provider = connections.reviewer?;
    Some((provider.name(), connections.active.get(&provider).cloned()))
}

fn requester(headers: &HeaderMap) -> String {
    hash(
        headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default(),
    )
}

#[derive(Deserialize)]
pub struct Activate {
    provider: String,
    model: String,
    discovery: String,
    #[serde(default)]
    confirm_free: bool,
}

pub async fn activate(
    State(a): State<App>,
    headers: HeaderMap,
    Json(input): Json<Activate>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    if a.mock {
        return Err(bad("Configuring inference requires a live session"));
    }
    let provider = Provider::named(&input.provider)?;
    if provider != Provider::Gemini && !input.confirm_free {
        return Err(bad(
            "Confirm the selected reviewer model and account are free-only",
        ));
    }
    if provider == Provider::Gemini && !valid_gemini_model(&input.model) {
        return Err(bad("Select a Gemini generation model"));
    }
    let mut connections = a.connections.lock().map_err(internal)?;
    let staged = connections
        .discovery
        .get(&provider)
        .filter(|staged| {
            staged.owner == requester(&headers)
                && staged.nonce == input.discovery
                && staged.checked_at.elapsed() < Duration::from_secs(300)
                && staged.models.contains(&input.model)
        })
        .ok_or_else(|| bad("Select a model from a current connection check"))?;
    let config = ConnectionConfig {
        key: staged.key.clone(),
        model: input.model.clone(),
    };
    #[cfg(windows)]
    {
        let ciphertext = crate::secrets::protect(config.key.as_bytes()).map_err(internal)?;
        let mut db = a.db.lock().map_err(internal)?;
        let tx = db.transaction().map_err(internal)?;
        tx.execute(
            "INSERT INTO provider_connections(provider,model,secret) VALUES(?1,?2,?3)
             ON CONFLICT(provider) DO UPDATE SET model=excluded.model,secret=excluded.secret",
            params![provider.name(), input.model, ciphertext],
        )
        .map_err(internal)?;
        if provider != Provider::Gemini {
            tx.execute(
                "INSERT INTO settings(name,value) VALUES('reviewer_connection',?1)
                 ON CONFLICT(name) DO UPDATE SET value=excluded.value",
                [provider.name()],
            )
            .map_err(internal)?;
        }
        tx.commit().map_err(internal)?;
    }
    connections.discovery.remove(&provider);
    connections.active.insert(provider, config);
    if provider != Provider::Gemini {
        connections.reviewer = Some(provider);
    }
    Ok(Json(
        json!({"provider":provider.name(),"model":input.model,"persistent":cfg!(windows)}),
    ))
}

pub async fn disconnect(
    State(a): State<App>,
    headers: HeaderMap,
    Path(name): Path<String>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    if a.mock {
        return Err(bad("Connection changes require a live session"));
    }
    let provider = Provider::named(&name)?;
    let mut connections = a.connections.lock().map_err(internal)?;
    #[cfg(windows)]
    a.db.lock()
        .map_err(internal)?
        .execute(
            "DELETE FROM provider_connections WHERE provider=?1",
            [provider.name()],
        )
        .map_err(internal)?;
    connections.active.remove(&provider);
    connections.discovery.remove(&provider);
    Ok(Json(
        json!({"provider":provider.name(),"disconnected":true}),
    ))
}

pub fn redact(a: &App, mut text: String) -> String {
    if let Ok(connections) = a.connections.lock() {
        for key in connections
            .active
            .values()
            .map(|entry| &entry.key)
            .chain(connections.discovery.values().map(|entry| &entry.key))
        {
            text = text.replace(key, "[REDACTED]");
        }
    }
    workflow::redact(&text)
}

pub async fn json_response(mut response: reqwest::Response, limit: usize) -> Result<Value, String> {
    let mut payload = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Could not read the provider response")?
    {
        if payload.len().saturating_add(chunk.len()) > limit {
            return Err("Provider response exceeded the size limit".into());
        }
        payload.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&payload).map_err(|_| "Invalid provider response".into())
}

pub(crate) fn response_body(result: &str) -> &str {
    let trimmed = result.trim();
    if let Some((header, body)) = trimmed.split_once('\n') {
        if header.starts_with("Gateway route (reported): ")
            || header.starts_with("Ae gateway route: ")
            || matches!(header, "Direct Groq (text evidence only)" | "Direct OpenRouter reviewer")
        {
            return body.trim();
        }
    }
    trimmed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn determines_route_from_supported_prefixes() {
        assert_eq!(
            Provider::detect("AIza-example-test").unwrap(),
            Provider::Gemini
        );
        assert_eq!(
            Provider::detect("gsk_example-test").unwrap(),
            Provider::Groq
        );
        assert_eq!(
            Provider::detect("sk-or-example-test").unwrap(),
            Provider::OpenRouter
        );
        assert_eq!(
            Provider::detect("freellmapi-example-test").unwrap(),
            Provider::FreeLlmApi
        );
        assert!(Provider::detect("unknown-example-test").is_err());
    }

    #[test]
    fn parses_only_generate_content_models_for_gemini() {
        let payload = json!({"models":[
            {"name":"models/gemini-2.5-flash","supportedGenerationMethods":["generateContent"]},
            {"name":"models/text-embedding","supportedGenerationMethods":["embedContent"]}
        ]});
        assert_eq!(
            Provider::Gemini.models(&payload).unwrap(),
            ["gemini-2.5-flash"]
        );
    }

    #[test]
    fn openrouter_excludes_priced_and_unverified_models() {
        let response = json!({"data": [
            {"id":"vendor/free:free","pricing":{"prompt":"0","completion":"0","image":"0"}},
            {"id":"vendor/paid","pricing":{"prompt":"0","completion":"0"}},
            {"id":"vendor/unknown:free","pricing":{"prompt":"0"}},
            {"id":"vendor/paid-vision:free","pricing":{"prompt":"0","completion":"0","image":"0.012"}}
        ]});
        assert_eq!(
            Provider::OpenRouter.models(&response).unwrap(),
            ["vendor/free:free"]
        );
    }
}

pub fn cli_path(agent: &str) -> Result<std::ffi::OsString, String> {
    let setting = match agent {
        "claude" => "NEXUS_CLAUDE_EXE",
        "codex" => "NEXUS_CODEX_EXE",
        _ => return Err("Select Claude or Codex".into()),
    };
    Ok(env::var_os(setting).unwrap_or_else(|| agent.into()))
}

pub fn cli_enabled(a: &App, agent: &str) -> bool {
    if env::var("NEXUS_ENABLE_CLI").ok().as_deref() == Some("1") {
        return true;
    }
    a.db.lock().ok().is_some_and(|db| {
        db.query_row(
            "SELECT value='1' FROM settings WHERE name=?1",
            [format!("cli_{agent}_enabled")],
            |row| row.get(0),
        )
        .unwrap_or(false)
    })
}

pub async fn enable_cli(
    State(a): State<App>,
    headers: HeaderMap,
    Path(agent): Path<String>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    if a.mock {
        return Err(bad("CLI connections require a live session"));
    }
    let mut command = Command::new(cli_path(&agent).map_err(bad)?);
    command
        .args(if agent == "claude" {
            ["auth", "status"]
        } else {
            ["login", "status"]
        })
        .kill_on_drop(true)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    clean_cli_env(&mut command);
    let status = tokio::time::timeout(Duration::from_secs(12), command.status())
        .await
        .map_err(|_| bad("The CLI sign-in check timed out"))?
        .map_err(|_| bad("Install the official CLI and sign in first"))?;
    if !status.success() {
        return Err(bad("The CLI did not confirm sign-in"));
    }
    a.db.lock().map_err(internal)?.execute(
        "INSERT INTO settings(name,value) VALUES(?1,'1') ON CONFLICT(name) DO UPDATE SET value='1'",
        [format!("cli_{agent}_enabled")],
    ).map_err(internal)?;
    Ok(Json(json!({"agent":agent,"enabled":true})))
}

pub fn clean_cli_env(command: &mut Command) {
    for key in [
        "GEMINI_API_KEY",
        "OPENROUTER_API_KEY",
        "FREELLMAPI_API_KEY",
        "GROQ_API_KEY",
        "OPENAI_API_KEY",
        "ANTHROPIC_API_KEY",
        "AE_LOCAL_API_KEY",
        "ROBLOX_API_KEY",
        "TAVILY_API_KEY",
        "GH_TOKEN",
        "GITHUB_TOKEN",
    ] {
        command.env_remove(key);
    }
}

pub fn vision_route(a: &App) -> Result<(&'static str, String, ConnectionConfig), String> {
    let (name, managed) = selected_reviewer(a)
        .map(|(name, selected)| {
            selected
                .map(|profile| (name.to_string(), Some(profile)))
                .ok_or("Selected reviewer is disconnected")
        })
        .unwrap_or_else(|| {
            Ok((
                env::var("NEXUS_REVIEWER_ROUTE").unwrap_or_else(|_| "freellmapi".into()),
                None,
            ))
        })?;
    match name.as_str() {
        "freellmapi" => {
            let (url, config) = match managed {
                Some(c) => (
                    format!("http://127.0.0.1:{}/v1/chat/completions", gateway_port()?),
                    c,
                ),
                None => {
                    let (url, key, _) = free_config()?;
                    let model = env::var("AE_FREELLMAPI_VISION_MODEL")
                        .map_err(|_| "Select a vision-capable gateway model")?;
                    (url, ConnectionConfig { key, model })
                }
            };
            Ok(("freellmapi", url, config))
        }
        "groq" => {
            let config = match managed {
                Some(c) => c,
                None => ConnectionConfig {
                    key: groq_config()?,
                    model: env::var("AE_GROQ_VISION_MODEL")
                        .map_err(|_| "Select a vision-capable Groq model")?,
                },
            };
            Ok((
                "groq",
                "https://api.groq.com/openai/v1/chat/completions".into(),
                config,
            ))
        }
        "openrouter" => {
            let config = managed.ok_or("Connect an OpenRouter free model in Settings")?;
            Ok(("openrouter", OPENROUTER_CHAT.into(), config))
        }
        _ => Err("Select an explicitly free reviewer route".into()),
    }
}

fn openrouter_routing() -> Value {
    json!({"allow_fallbacks":false,"max_price":{"prompt":0,"completion":0,"request":0,"image":0}})
}

pub async fn openrouter_review(
    a: &App,
    prompt: &str,
    config: ConnectionConfig,
    max_tokens: u64,
) -> Result<String, String> {
    check_task_context(prompt, Some(&config.model))?;
    budget(a, "openrouter")?;
    let response = a
        .client
        .post(OPENROUTER_CHAT)
        .bearer_auth(&config.key)
        .json(
            &json!({"model":config.model,"messages":[{"role":"user","content":prompt}],
            "max_tokens":max_tokens,"stream":false,"provider":openrouter_routing()}),
        )
        .send()
        .await
        .map_err(|_| "Could not reach OpenRouter")?;
    if !response.status().is_success() {
        return Err(format!("OpenRouter HTTP {}", response.status().as_u16()));
    }
    let response = json_response(response, 256 * 1024).await?;
    let text = response
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .ok_or("OpenRouter returned no text")?;
    let text = workflow::redact(&text.replace(&config.key, "[REDACTED]"));
    Ok(format!(
        "Direct OpenRouter reviewer\n{}",
        chars(&text, 16000)
    ))
}

pub async fn request_vision(
    a: &App,
    provider: &str,
    url: &str,
    config: ConnectionConfig,
    instruction: String,
    content: Value,
    final_report: bool,
) -> Result<String, String> {
    let local;
    let client = if provider == "freellmapi" {
        local = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "Cannot initialize local gateway connection")?;
        &local
    } else {
        &a.client
    };
    let mut payload = json!({"model":config.model,"messages":[
        {"role":"system","content":instruction},{"role":"user","content":content}
    ],"stream":false});
    let token_field = if provider == "groq" {
        "max_completion_tokens"
    } else {
        "max_tokens"
    };
    payload[token_field] = json!(if final_report { 1000 } else { 500 });
    if provider == "openrouter" {
        payload["provider"] = openrouter_routing();
    }
    let response = client
        .post(url)
        .bearer_auth(&config.key)
        .timeout(Duration::from_secs(60))
        .json(&payload)
        .send()
        .await
        .map_err(|_| "Cannot reach the selected vision route")?;
    if !response.status().is_success() {
        return Err(format!(
            "Reviewer HTTP {}. Verify that the selected model supports images.",
            response.status().as_u16()
        ));
    }
    let data = json_response(response, 256 * 1024).await?;
    data.pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .map(|s| chars(&s.replace(&config.key, "[REDACTED]"), 8000))
        .ok_or_else(|| "Reviewer returned no text".into())
}

pub async fn run_cli(mut command: Command, prompt: String) -> Result<String, String> {
    use std::process::Stdio;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    const MAX_OUTPUT: u64 = 64 * 1024;
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "Cannot start the official CLI")?;
    let mut errors = child.stderr.take().ok_or("Cannot open CLI diagnostics")?;
    let mut stdin = child.stdin.take().ok_or("Cannot open CLI input")?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or("Cannot open CLI output")?
        .take(MAX_OUTPUT + 1);
    tokio::time::timeout(Duration::from_secs(180), async {
        let write = async move {
            stdin.write_all(prompt.as_bytes()).await?;
            stdin.shutdown().await
        };
        let read = async move {
            let mut output = Vec::new();
            stdout.read_to_end(&mut output).await?;
            Ok::<_, std::io::Error>(output)
        };
        let diagnostic=async move {
            // Drain the pipe without retaining complete logs, paths, or credentials.
            let mut buf=[0u8;4096];
            let mut category=None;
            loop {
                let n=errors.read(&mut buf).await?;
                if n==0 {break}
                let text=String::from_utf8_lossy(&buf[..n]).to_lowercase();
                if text.contains("proxy connection failed") || text.contains("failed to connect") {category=Some("The CLI could not reach its model provider");}
                else if text.contains("read-only file system"){category=Some("The CLI could not initialize its local state directory");}
                else if text.contains("rate limit") || text.contains("usage limit"){category=Some("The CLI reported a provider usage limit");}
            }
            Ok::<_,std::io::Error>(category)
        };
        let (_, output, reason) =
            tokio::try_join!(write, read,diagnostic).map_err(|_| "CLI could not process the task")?;
        if output.len() > MAX_OUTPUT as usize {
            return Err("CLI output exceeded the size limit".into());
        }
        if !child
            .wait()
            .await
            .map_err(|_| "Cannot read CLI exit status")?
            .success()
        {
            return Err(reason.unwrap_or("CLI exited unsuccessfully. Check the account and selected model.").into());
        }
        let output = String::from_utf8_lossy(&output);
        if output.trim().is_empty() {
            return Err("CLI returned no task output".into());
        }
        Ok(chars(&output, 16_000))
    })
    .await
    .map_err(|_| "CLI request timed out")?
}
