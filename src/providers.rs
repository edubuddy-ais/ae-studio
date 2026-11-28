use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Provider {
    Gemini,
    Groq,
    FreeLlmApi,
}

impl Provider {
    fn named(name: &str) -> Result<Self, ApiError> {
        match name {
            "gemini" => Ok(Self::Gemini),
            "groq" => Ok(Self::Groq),
            "freellmapi" => Ok(Self::FreeLlmApi),
            _ => Err(bad("Choose Gemini, Groq, or the local FreeLLMAPI gateway")),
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
            Self::FreeLlmApi => "freellmapi",
        }
    }

    fn variable(self) -> &'static str {
        match self {
            Self::Gemini => "GEMINI_API_KEY",
            Self::Groq => "GROQ_API_KEY",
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
                id.len() <= 160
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

#[derive(Deserialize)]
pub struct Check {
    provider: Option<String>,
    key: Option<String>,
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
        .or_else(|| env::var(provider.variable()).ok())
        .filter(|key| (12..=512).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic()))
        .ok_or_else(|| bad("No valid API key for this provider"))?;
    usage_policy::reserve(&a,provider.name(),false).map_err(bad)?;
    let mut response = provider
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
    let mut payload = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| bad("Could not read model discovery"))?
    {
        if payload.len() + chunk.len() > 1024 * 1024 {
            return Err(bad("Model discovery response exceeded 1 MiB"));
        }
        payload.extend_from_slice(&chunk);
    }
    let decoded: Value =
        serde_json::from_slice(&payload).map_err(|_| bad("Invalid model discovery response"))?;
    let mut models = provider.models(&decoded)?;
    models.retain(|id| !id.contains(&key));
    let partial = models.len() > 100
        || decoded["nextPageToken"]
            .as_str()
            .is_some_and(|p| !p.is_empty());
    models.truncate(100);
    Ok(Json(
        json!({"provider":provider.name(),"models":models,"partial":partial}),
    ))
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
}
