//! GitHub releases through the REST API.
use serde::{Deserialize, Serialize};

use super::client;
use super::error::GitHubError;
use super::models::{GitHubHost, GitHubRepo, NewRelease, ReleaseLink};

#[derive(Serialize)]
struct ApiNewRelease<'a> {
    tag_name: &'a str,
    target_commitish: Option<&'a str>,
    name: &'a str,
    body: &'a str,
    draft: bool,
    prerelease: bool,
}

#[derive(Deserialize)]
struct ApiRelease {
    #[serde(default)]
    html_url: String,
}

pub async fn create(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    spec: NewRelease,
) -> Result<ReleaseLink, GitHubError> {
    let tag = spec.tag.trim();
    if tag.is_empty() {
        return Err(GitHubError::Message("the release tag is empty".into()));
    }
    if spec.title.chars().count() > 200 || spec.notes.chars().count() > 60_000 {
        return Err(GitHubError::Message(
            "the release title or notes are too long".into(),
        ));
    }
    let body = ApiNewRelease {
        tag_name: tag,
        target_commitish: spec.target.as_deref().filter(|target| !target.is_empty()),
        name: spec.title.trim(),
        body: &spec.notes,
        draft: spec.draft,
        prerelease: spec.prerelease,
    };

    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::POST,
        format!("{}/repos/{}/releases", host.api_base, repo.path()),
        token,
    )
    .json(&body)
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = client::ensure_success(response).await?;
    let release: ApiRelease = response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read the release: {error}")))?;

    Ok(ReleaseLink {
        url: release.html_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{channel, Receiver};

    fn serve(body: &'static str) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sender, receiver) = channel();

        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut request = Vec::new();
            let mut buffer = [0u8; 2048];
            let header_end = loop {
                let read = stream.read(&mut buffer).unwrap_or(0);
                if read == 0 {
                    return;
                }
                request.extend_from_slice(&buffer[..read]);
                if let Some(index) = request.windows(4).position(|window| window == b"\r\n\r\n") {
                    break index + 4;
                }
            };
            let headers = String::from_utf8_lossy(&request[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    let (key, value) = line.split_once(':')?;
                    if key.eq_ignore_ascii_case("content-length") {
                        value.trim().parse::<usize>().ok()
                    } else {
                        None
                    }
                })
                .unwrap_or(0);
            while request.len() < header_end + length {
                let read = stream.read(&mut buffer).unwrap_or(0);
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..read]);
            }
            let _ = sender.send(String::from_utf8_lossy(&request).to_string());

            let response = format!(
                "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        });

        (format!("http://127.0.0.1:{port}"), receiver)
    }

    #[tokio::test]
    async fn creates_a_release() {
        let (base, request) = serve(r#"{"html_url":"https://github.com/me/repo/releases/v1"}"#);
        let host = GitHubHost {
            host: "github.com".into(),
            web_base: "https://github.com".into(),
            api_base: base,
            graphql_base: None,
        };
        let repo = GitHubRepo {
            owner: "me".into(),
            name: "repo".into(),
        };

        let link = create(
            &host,
            "ghp_test",
            &repo,
            NewRelease {
                tag: "v1.0.0".into(),
                title: "v1.0.0".into(),
                notes: "notes".into(),
                draft: true,
                prerelease: false,
                target: None,
            },
        )
        .await
        .unwrap();

        assert_eq!(link.url, "https://github.com/me/repo/releases/v1");
        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /repos/me/repo/releases"));
        assert!(request.contains("\"tag_name\":\"v1.0.0\""));
        assert!(request.contains("\"draft\":true"));
    }
}
