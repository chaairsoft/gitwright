//! Minimal OpenAI-compatible chat client.
//!
//! Only Rust talks to the network: the webview never sees the key and the CSP
//! does not have to allow any external origin.
use serde_json::{json, Value};
use std::time::Duration;

pub struct LlmCfg {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

/// Accepts `https://host`, `https://host/v1`, or a full chat-completions URL.
fn endpoint(base: &str) -> String {
    let b = base.trim().trim_end_matches('/');
    if b.ends_with("/chat/completions") {
        b.to_string()
    } else if b.ends_with("/v1") {
        format!("{b}/chat/completions")
    } else {
        format!("{b}/v1/chat/completions")
    }
}

pub async fn complete(cfg: &LlmCfg, system: &str, user: &str) -> Result<String, String> {
    if cfg.api_key.trim().is_empty() {
        return Err("No API key configured. Open Settings and add one.".into());
    }
    if cfg.base_url.trim().is_empty() {
        return Err("No API base URL configured. Open Settings and add one.".into());
    }
    if cfg.model.trim().is_empty() {
        return Err("No model configured. Open Settings and add a model id.".into());
    }

    let body = json!({
        "model": cfg.model,
        "temperature": 0.2,
        "stream": false,
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user }
        ]
    });

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| format!("could not create http client: {e}"))?;

    let resp = client
        .post(endpoint(&cfg.base_url))
        .bearer_auth(cfg.api_key.trim())
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("request failed: {e}"))?;

    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| format!("could not read response: {e}"))?;

    if !status.is_success() {
        let snippet: String = text.chars().take(600).collect();
        return Err(format!(
            "LLM request failed ({}): {}",
            status.as_u16(),
            snippet
        ));
    }

    let value: Value =
        serde_json::from_str(&text).map_err(|_| "LLM returned a non-JSON response".to_string())?;

    let content = value
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "LLM response did not contain choices[0].message.content".to_string())?;

    Ok(content.trim().to_string())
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
