//! Minimal OpenAI-compatible chat client with streaming.
//!
//! Only Rust talks to the network: the webview never sees the key and the CSP
//! does not have to allow any external origin. Tokens are forwarded through a
//! callback so the UI can render the answer while it is being generated, and a
//! shared flag stops the request between chunks.
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub struct LlmCfg {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

/// Accepts `https://host`, `https://host/v1`, a versioned compatibility path
/// such as Gemini's `/v1beta/openai`, or a full chat-completions URL.
fn endpoint(base: &str) -> String {
    let b = base.trim().trim_end_matches('/');
    if b.ends_with("/chat/completions") {
        return b.to_string();
    }
    let path = b.split_once("://").map(|(_, rest)| rest).unwrap_or(b);
    let versioned = path
        .split('/')
        .any(|segment| matches!(segment, "v1" | "v1beta" | "v2" | "openai" | "api"));
    if versioned {
        format!("{b}/chat/completions")
    } else {
        format!("{b}/v1/chat/completions")
    }
}

/// A stable id for this process, used by OpenCode Go routing.
fn session_id() -> &'static str {
    static SESSION: OnceLock<String> = OnceLock::new();
    SESSION.get_or_init(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0);
        format!("gitwright-{}-{nanos}", std::process::id())
    })
}

/// A server running on this machine normally ignores the bearer token.
pub fn is_local(base: &str) -> bool {
    let lower = base.trim().to_ascii_lowercase();
    let authority = lower
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(&lower)
        .split('/')
        .next()
        .unwrap_or("");
    authority.starts_with("localhost")
        || authority.starts_with("127.0.0.1")
        || authority.starts_with("[::1]")
        || authority.starts_with("0.0.0.0")
}

fn validate(cfg: &LlmCfg) -> Result<(), String> {
    if cfg.api_key.trim().is_empty() && !is_local(&cfg.base_url) {
        return Err("No API key configured. Open Settings and add one.".into());
    }
    if cfg.base_url.trim().is_empty() {
        return Err("No API base URL configured. Open Settings and add one.".into());
    }
    if cfg.model.trim().is_empty() {
        return Err("No model configured. Open Settings and add a model id.".into());
    }
    Ok(())
}

fn http_error(status: reqwest::StatusCode, text: &str) -> String {
    let snippet: String = text.trim().chars().take(600).collect();
    format!("LLM request failed ({}): {}", status.as_u16(), snippet)
}

fn content_of(value: &Value) -> Option<&str> {
    value
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .or_else(|| value.pointer("/choices/0/text").and_then(|v| v.as_str()))
}

/// Sends one chat completion, calling `on_delta` for every streamed token.
///
/// Providers that ignore `stream: true` are handled too: when the response is
/// plain JSON the content is emitted in one piece.
pub async fn complete<F>(
    cfg: &LlmCfg,
    system: &str,
    user: &str,
    mut on_delta: F,
    cancel: &AtomicBool,
) -> Result<String, String>
where
    F: FnMut(&str) + Send,
{
    validate(cfg)?;

    let body = json!({
        "model": cfg.model,
        "temperature": 0.2,
        "stream": true,
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user }
        ]
    });

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("could not create http client: {e}"))?;

    let mut request = client
        .post(endpoint(&cfg.base_url))
        .header(
            "User-Agent",
            format!("Gitwright/{}", env!("CARGO_PKG_VERSION")),
        )
        .header("x-opencode-session", session_id())
        .json(&body);
    if !cfg.api_key.trim().is_empty() {
        request = request.bearer_auth(cfg.api_key.trim());
    }
    let resp = request.send().await.map_err(|e| {
        if cancel.load(Ordering::SeqCst) {
            "cancelled".to_string()
        } else {
            format!("request failed: {e}")
        }
    })?;

    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(http_error(status, &text));
    }

    let is_stream = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.contains("text/event-stream"))
        .unwrap_or(false);

    if !is_stream {
        let text = resp
            .text()
            .await
            .map_err(|e| format!("could not read response: {e}"))?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|_| "LLM returned a non-JSON response".to_string())?;
        let content = content_of(&value)
            .ok_or_else(|| "LLM response did not contain choices[0].message.content".to_string())?;
        let content = content.trim().to_string();
        on_delta(&content);
        return Ok(content);
    }

    let mut resp = resp;
    let mut pending = String::new();
    let mut full = String::new();
    let mut last_data = Instant::now();

    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }

        // Poll in short slices so a cancel is noticed even while the model is
        // quiet, and fail if the stream stalls for two minutes.
        let chunk = match tokio::time::timeout(Duration::from_millis(500), resp.chunk()).await {
            Err(_) => {
                if last_data.elapsed() > Duration::from_secs(120) {
                    return Err("LLM stream timed out".into());
                }
                continue;
            }
            Ok(Err(e)) => return Err(format!("could not read response: {e}")),
            Ok(Ok(None)) => break,
            Ok(Ok(Some(bytes))) => bytes,
        };
        last_data = Instant::now();
        pending.push_str(&String::from_utf8_lossy(&chunk));

        while let Some(pos) = pending.find('\n') {
            let line = pending[..pos].trim_end_matches('\r').to_string();
            pending.drain(..=pos);
            handle_line(&line, &mut full, &mut on_delta);
        }
    }

    let tail = pending.trim();
    if !tail.is_empty() {
        handle_line(tail, &mut full, &mut on_delta);
    }

    let text = full.trim().to_string();
    if text.is_empty() {
        return Err("the model returned an empty answer".into());
    }
    Ok(text)
}

fn handle_line<F>(line: &str, full: &mut String, on_delta: &mut F)
where
    F: FnMut(&str) + Send,
{
    let Some(data) = line.strip_prefix("data:") else {
        return;
    };
    let data = data.trim();
    if data.is_empty() || data == "[DONE]" {
        return;
    }
    let Ok(value) = serde_json::from_str::<Value>(data) else {
        return;
    };
    let delta = value
        .pointer("/choices/0/delta/content")
        .and_then(|v| v.as_str())
        .or_else(|| value.pointer("/choices/0/text").and_then(|v| v.as_str()));
    if let Some(delta) = delta {
        if !delta.is_empty() {
            full.push_str(delta);
            on_delta(delta);
        }
    }
}

/// Where the OpenAI-compatible model list lives. A preset may override it
/// because some gateways expose `/models` outside the chat path.
fn models_endpoint(base: &str, explicit: Option<&str>) -> String {
    if let Some(url) = explicit.map(str::trim).filter(|url| !url.is_empty()) {
        return url.to_string();
    }
    let base = base.trim().trim_end_matches('/');
    if let Some(prefix) = base.strip_suffix("/chat/completions") {
        format!("{prefix}/models")
    } else {
        format!("{base}/models")
    }
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LlmModel {
    pub id: String,
    pub name: String,
}

fn model_entries(value: &Value) -> Vec<LlmModel> {
    let items = value
        .get("data")
        .and_then(Value::as_array)
        .or_else(|| value.as_array());
    let Some(items) = items else {
        return Vec::new();
    };
    let mut models: Vec<LlmModel> = items
        .iter()
        .filter_map(|item| {
            let id = item
                .as_str()
                .map(str::to_string)
                .or_else(|| item.get("id").and_then(Value::as_str).map(str::to_string))?;
            let id = id.trim().to_string();
            if id.is_empty() {
                return None;
            }
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or(&id)
                .to_string();
            Some(LlmModel { id, name })
        })
        .collect();
    models.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    models.dedup_by(|a, b| a.id == b.id);
    models.truncate(500);
    models
}

/// Reads the provider's model list. The endpoint is never guessed from the
/// model field, and a missing key is allowed only for local servers.
pub async fn list_models(cfg: &LlmCfg, models_url: Option<&str>) -> Result<Vec<LlmModel>, String> {
    if cfg.base_url.trim().is_empty() {
        return Err("No API base URL configured. Open Settings and add one.".into());
    }
    if cfg.api_key.trim().is_empty() && !is_local(&cfg.base_url) {
        return Err("No API key configured. Open Settings and add one.".into());
    }
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| format!("could not create http client: {error}"))?;
    let mut request = client
        .get(models_endpoint(&cfg.base_url, models_url))
        .header(
            "User-Agent",
            format!("Gitwright/{}", env!("CARGO_PKG_VERSION")),
        )
        .header("x-opencode-session", session_id());
    if !cfg.api_key.trim().is_empty() {
        request = request.bearer_auth(cfg.api_key.trim());
    }
    let response = request
        .send()
        .await
        .map_err(|error| format!("request failed: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(http_error(status, &text));
    }
    let value: Value = response
        .json()
        .await
        .map_err(|_| "the model list was not JSON".to_string())?;
    let models = model_entries(&value);
    if models.is_empty() {
        return Err("the endpoint returned no models".into());
    }
    Ok(models)
}

/// Strips markdown fences and wrapping quotes a model may add around JSON/answers.
pub fn clean_model_text(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if s.starts_with("```") {
        let mut lines: Vec<&str> = s.lines().collect();
        lines.remove(0);
        if lines
            .last()
            .map(|l| l.trim().starts_with("```"))
            .unwrap_or(false)
        {
            lines.pop();
        }
        s = lines.join("\n").trim().to_string();
    }
    if s.len() >= 2 {
        let bytes = s.as_bytes();
        let wrapped = (bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\'');
        if wrapped {
            s = s[1..s.len() - 1].trim().to_string();
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(lines: &[&str]) -> (String, String) {
        let mut full = String::new();
        let mut seen = String::new();
        for line in lines {
            handle_line(line, &mut full, &mut |delta| seen.push_str(delta));
        }
        (full, seen)
    }

    #[test]
    fn reads_streamed_deltas() {
        let (full, seen) = feed(&[
            r#"data: {"choices":[{"delta":{"content":"Hel"}}]}"#,
            "",
            r#"data: {"choices":[{"delta":{"content":"lo"}}]}"#,
            "data: [DONE]",
            "event: ping",
        ]);
        assert_eq!(full, "Hello");
        assert_eq!(seen, "Hello");
    }

    #[test]
    fn builds_model_endpoints() {
        assert_eq!(
            models_endpoint("https://api.openai.com/v1", None),
            "https://api.openai.com/v1/models"
        );
        assert_eq!(
            models_endpoint("https://api.perplexity.ai/chat/completions", None),
            "https://api.perplexity.ai/models"
        );
        assert_eq!(
            models_endpoint(
                "https://opencode.ai/inference/go/openai/v1",
                Some("https://opencode.ai/inference/go/v1/models")
            ),
            "https://opencode.ai/inference/go/v1/models"
        );
    }

    #[test]
    fn reads_model_ids_and_names_from_both_shapes() {
        let openai = serde_json::json!({
            "data": [
                { "id": "b", "name": "Model B" },
                { "id": "a", "name": "Model A" },
                { "id": "a", "name": "Model A" }
            ]
        });
        let models = model_entries(&openai);
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "a");
        assert_eq!(models[0].name, "Model A");
        assert_eq!(models[1].name, "Model B");

        let plain = serde_json::json!(["m2", "m1"]);
        let models = model_entries(&plain);
        assert_eq!(models[0].id, "m1");
        assert_eq!(models[0].name, "m1");

        assert!(model_entries(&serde_json::json!({ "data": [] })).is_empty());
    }

    #[test]
    fn builds_provider_endpoints() {
        assert_eq!(
            endpoint("https://api.openai.com/v1"),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            endpoint("https://generativelanguage.googleapis.com/v1beta/openai"),
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"
        );
        assert_eq!(
            endpoint("https://api.deepseek.com"),
            "https://api.deepseek.com/v1/chat/completions"
        );
        // A full endpoint is kept as entered.
        assert_eq!(
            endpoint("https://api.perplexity.ai/chat/completions"),
            "https://api.perplexity.ai/chat/completions"
        );
    }

    #[test]
    fn local_urls_need_no_key() {
        assert!(is_local("http://localhost:11434/v1"));
        assert!(is_local("http://127.0.0.1:1234/v1"));
        assert!(is_local("http://[::1]:8080/v1"));
        assert!(!is_local("https://api.openai.com/v1"));
    }

    #[test]
    fn accepts_the_text_field_and_ignores_garbage() {
        let (full, _) = feed(&[
            r#"data: {"choices":[{"text":"plain"}]}"#,
            "data: {not json}",
            ": comment",
        ]);
        assert_eq!(full, "plain");
    }
}
