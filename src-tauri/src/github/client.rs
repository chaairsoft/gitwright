//! Small HTTP helpers for the GitHub client.
use std::time::Duration;

use serde::de::DeserializeOwned;

use super::error::GitHubError;

const TIMEOUT: Duration = Duration::from_secs(20);

pub fn client() -> Result<reqwest::Client, GitHubError> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(TIMEOUT)
        .build()
        .map_err(|error| GitHubError::Network(error.to_string()))
}

/// A client for large asset downloads: no total request timeout, so a slow
/// connection is not cut off mid-file.
pub fn download_client() -> Result<reqwest::Client, GitHubError> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|error| GitHubError::Network(error.to_string()))
}

pub fn user_agent() -> String {
    format!("Gitwright/{}", env!("CARGO_PKG_VERSION"))
}

/// Maps a provider response to the shared error variants. The body is only
/// kept as a short detail and never contains the token.
pub async fn ensure_success(response: reqwest::Response) -> Result<reqwest::Response, GitHubError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }

    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    let exhausted = response
        .headers()
        .get("x-ratelimit-remaining")
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim() == "0")
        .unwrap_or(false);

    let detail = response
        .text()
        .await
        .unwrap_or_default()
        .chars()
        .take(300)
        .collect::<String>();

    Err(match status.as_u16() {
        401 => GitHubError::Unauthorized,
        403 if exhausted => GitHubError::RateLimited { retry_after },
        403 => GitHubError::Forbidden(detail),
        404 => GitHubError::NotFound(detail),
        409 => GitHubError::Conflict(detail),
        429 => GitHubError::RateLimited { retry_after },
        422 => GitHubError::Message(detail),
        _ => GitHubError::Message(format!("the host answered {status}: {detail}")),
    })
}

/// A request with the GitHub authentication and API version headers.
pub(crate) fn request(
    client: &reqwest::Client,
    method: reqwest::Method,
    url: String,
    token: &str,
) -> reqwest::RequestBuilder {
    client
        .request(method, url)
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", user_agent())
}

/// A GET that maps status codes and parses JSON.
pub(crate) async fn get_json<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: String,
    token: &str,
) -> Result<T, GitHubError> {
    let response = request(client, reqwest::Method::GET, url, token)
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = ensure_success(response).await?;
    response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read the response: {error}")))
}

/// Reads the `rel="next"` target from a GitHub `Link` header.
fn next_link(header: &str) -> Option<String> {
    header.split(',').find_map(|part| {
        let (target, params) = part.trim().split_once(';')?;
        let target = target.trim().strip_prefix('<')?.strip_suffix('>')?;
        let is_next = params.split(';').any(|param| {
            let param = param.trim();
            param == "rel=\"next\"" || param == "rel=next"
        });
        is_next.then(|| target.to_string())
    })
}

/// Fetches every page of a list endpoint, following GitHub's `Link` header.
///
/// Only a `next` URL under the same API base is followed, so a forged header
/// can never send the token to another host. `max_pages` bounds memory and
/// quota use; GitHub returns at most 100 items per page.
pub(crate) async fn get_json_all<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: String,
    token: &str,
    api_base: &str,
    max_pages: usize,
) -> Result<Vec<T>, GitHubError> {
    let base = format!("{}/", api_base.trim_end_matches('/'));
    let mut next = Some(url);
    let mut items = Vec::new();
    let mut pages = 0usize;

    while let Some(page_url) = next {
        if pages >= max_pages.max(1) {
            break;
        }
        pages += 1;

        let response = request(client, reqwest::Method::GET, page_url, token)
            .send()
            .await
            .map_err(|error| GitHubError::Network(error.to_string()))?;
        let response = ensure_success(response).await?;
        let link = response
            .headers()
            .get("link")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let page: Vec<T> = response.json().await.map_err(|error| {
            GitHubError::Message(format!("could not read the response: {error}"))
        })?;
        items.extend(page);

        next = link
            .as_deref()
            .and_then(next_link)
            .filter(|next| next.starts_with(&base));
    }

    Ok(items)
}

/// Runs a GraphQL mutation/query and surfaces GitHub's `errors` array.
pub(crate) async fn graphql(
    url: &str,
    token: &str,
    query: &str,
    variables: serde_json::Value,
) -> Result<serde_json::Value, GitHubError> {
    let client = client()?;
    let body = serde_json::json!({ "query": query, "variables": variables });
    let response = request(&client, reqwest::Method::POST, url.to_string(), token)
        .json(&body)
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = ensure_success(response).await?;
    let value: serde_json::Value = response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read the response: {error}")))?;
    if let Some(errors) = value.get("errors").and_then(|errors| errors.as_array()) {
        if let Some(message) = errors
            .first()
            .and_then(|error| error.get("message"))
            .and_then(|message| message.as_str())
        {
            return Err(GitHubError::Message(message.to_string()));
        }
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{channel, Receiver};

    #[test]
    fn parses_the_next_link() {
        let header = r#"<https://api.github.com/items?page=2>; rel="next", <https://api.github.com/items?page=9>; rel="last""#;
        assert_eq!(
            next_link(header).as_deref(),
            Some("https://api.github.com/items?page=2")
        );
        assert_eq!(
            next_link(r#"<https://api.github.com/items?page=9>; rel="last""#),
            None
        );
        assert_eq!(next_link(""), None);
    }

    /// Serves one response per (extra headers, body) pair. The closure gets the
    /// server base so a `Link` header can point back at it.
    fn serve_pages(
        pages: impl FnOnce(String) -> Vec<(String, String)>,
    ) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let base = format!("http://127.0.0.1:{port}");
        let pages = pages(base.clone());
        let (sender, receiver) = channel();

        std::thread::spawn(move || {
            for (extra, body) in pages {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut request = Vec::new();
                let mut buffer = [0u8; 2048];
                loop {
                    let read = stream.read(&mut buffer).unwrap_or(0);
                    if read == 0 {
                        break;
                    }
                    request.extend_from_slice(&buffer[..read]);
                    if request.windows(4).any(|window| window == b"\r\n\r\n") {
                        break;
                    }
                }
                let _ = sender.send(String::from_utf8_lossy(&request).to_string());
                let link = if extra.is_empty() {
                    String::new()
                } else {
                    format!("Link: {extra}\r\n")
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{link}Connection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });

        (base, receiver)
    }

    #[tokio::test]
    async fn follows_next_pages() {
        let (base, requests) = serve_pages(|base| {
            vec![
                (
                    format!("<{base}/items?page=2>; rel=\"next\""),
                    "[1,2]".to_string(),
                ),
                (String::new(), "[3]".to_string()),
            ]
        });

        let client = client().unwrap();
        let items: Vec<u32> = get_json_all(
            &client,
            format!("{base}/items?page=1"),
            "ghp_test",
            &base,
            10,
        )
        .await
        .unwrap();

        assert_eq!(items, vec![1, 2, 3]);
        assert!(requests.recv().unwrap().contains("page=1"));
        assert!(requests.recv().unwrap().contains("page=2"));
    }

    #[tokio::test]
    async fn refuses_a_foreign_next_page() {
        let (base, _requests) = serve_pages(|_| {
            vec![(
                "<https://evil.test/items?page=2>; rel=\"next\"".to_string(),
                "[1]".to_string(),
            )]
        });

        let client = client().unwrap();
        let items: Vec<u32> = get_json_all(&client, format!("{base}/items"), "ghp_test", &base, 10)
            .await
            .unwrap();
        assert_eq!(items, vec![1]);
    }

    #[tokio::test]
    async fn stops_at_the_page_cap() {
        let (base, _requests) = serve_pages(|base| {
            let link = format!("<{base}/items?page=2>; rel=\"next\"");
            vec![(link.clone(), "[1]".to_string()), (link, "[2]".to_string())]
        });

        let client = client().unwrap();
        let items: Vec<u32> = get_json_all(&client, format!("{base}/items"), "ghp_test", &base, 1)
            .await
            .unwrap();
        assert_eq!(items, vec![1]);
    }
}
