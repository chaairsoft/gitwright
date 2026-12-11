//! GitHub releases through the REST API.
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;

use super::client;
use super::error::GitHubError;
use super::models::{GitHubHost, GitHubRepo, NewRelease, ReleaseLink};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseAsset {
    pub id: u64,
    pub name: String,
    pub size: u64,
    pub download_url: String,
    #[serde(default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub download_count: u64,
}

/// A release as shown in the tag list. Drafts are included when the token
/// has push access.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseSummary {
    pub tag_name: String,
    pub name: String,
    pub draft: bool,
    pub prerelease: bool,
    pub html_url: String,
    #[serde(default)]
    pub published_at: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseDetails {
    pub id: u64,
    pub tag_name: String,
    pub name: String,
    pub body: String,
    pub html_url: String,
    pub draft: bool,
    pub prerelease: bool,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Deserialize)]
struct ApiReleaseDetails {
    #[serde(default)]
    id: u64,
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    author: Option<ApiReleaseAuthor>,
    #[serde(default)]
    assets: Vec<ApiReleaseAsset>,
}

#[derive(Deserialize)]
struct ApiReleaseAuthor {
    #[serde(default)]
    login: String,
}

#[derive(Deserialize)]
struct ApiReleaseAsset {
    #[serde(default)]
    id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    browser_download_url: String,
    #[serde(default)]
    content_type: Option<String>,
    #[serde(default)]
    download_count: u64,
}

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

/// True when the tag ref exists on GitHub. Used before creating a release so
/// the release is never attached to a tag that was only created locally.
pub async fn tag_exists(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    tag: &str,
) -> Result<bool, GitHubError> {
    let tag = tag.trim();
    if tag.is_empty() {
        return Err(GitHubError::Message("the tag name is empty".into()));
    }
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::GET,
        format!(
            "{}/repos/{}/git/ref/tags/{}",
            host.api_base,
            repo.path(),
            encode_segment(tag)
        ),
        token,
    )
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(false);
    }
    client::ensure_success(response).await?;
    Ok(true)
}

/// Publishes a draft release. With immutable releases enabled on the
/// repository, this is the point of no return: assets can no longer change.
pub async fn publish(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    id: u64,
) -> Result<ReleaseLink, GitHubError> {
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::PATCH,
        format!("{}/repos/{}/releases/{id}", host.api_base, repo.path()),
        token,
    )
    .json(&serde_json::json!({ "draft": false }))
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

/// Lists the latest releases for the tag list. The endpoint includes drafts
/// for tokens with push access.
pub async fn list(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
) -> Result<Vec<ReleaseSummary>, GitHubError> {
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::GET,
        format!(
            "{}/repos/{}/releases?per_page=100",
            host.api_base,
            repo.path()
        ),
        token,
    )
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = client::ensure_success(response).await?;
    let raw: Vec<ApiReleaseDetails> = response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read the releases: {error}")))?;
    Ok(raw
        .into_iter()
        .map(|release| {
            let tag = release.tag_name;
            ReleaseSummary {
                name: if release.name.is_empty() {
                    tag.clone()
                } else {
                    release.name
                },
                tag_name: tag,
                draft: release.draft,
                prerelease: release.prerelease,
                html_url: release.html_url,
                published_at: release.published_at,
            }
        })
        .collect())
}

/// Reads the release attached to a tag. A tag without a release returns None.
///
/// The `/releases/tags/{tag}` endpoint does not return draft releases, so a
/// 404 falls back to the release list. Drafts are only visible to tokens with
/// push access, which is exactly the token this app uses.
pub async fn by_tag(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    tag: &str,
) -> Result<Option<ReleaseDetails>, GitHubError> {
    let tag = tag.trim();
    if tag.is_empty() {
        return Err(GitHubError::Message("the tag name is empty".into()));
    }
    let client = client::client()?;

    let response = client::request(
        &client,
        reqwest::Method::GET,
        format!(
            "{}/repos/{}/releases/tags/{}",
            host.api_base,
            repo.path(),
            encode_segment(tag)
        ),
        token,
    )
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;

    if response.status() != reqwest::StatusCode::NOT_FOUND {
        let response = client::ensure_success(response).await?;
        let raw: ApiReleaseDetails = response.json().await.map_err(|error| {
            GitHubError::Message(format!("could not read the release: {error}"))
        })?;
        return Ok(Some(details_from_api(raw, tag)));
    }

    // Draft releases are omitted by the tag endpoint. Find it in the list.
    let response = client::request(
        &client,
        reqwest::Method::GET,
        format!(
            "{}/repos/{}/releases?per_page=100",
            host.api_base,
            repo.path()
        ),
        token,
    )
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = client::ensure_success(response).await?;
    let raw: Vec<ApiReleaseDetails> = response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read the releases: {error}")))?;
    Ok(raw
        .into_iter()
        .find(|release| release.tag_name == tag)
        .map(|release| details_from_api(release, tag)))
}

fn details_from_api(raw: ApiReleaseDetails, tag: &str) -> ReleaseDetails {
    ReleaseDetails {
        id: raw.id,
        tag_name: raw.tag_name,
        name: if raw.name.is_empty() {
            tag.to_string()
        } else {
            raw.name
        },
        body: raw.body,
        html_url: raw.html_url,
        draft: raw.draft,
        prerelease: raw.prerelease,
        published_at: raw.published_at,
        author: raw
            .author
            .map(|author| author.login)
            .filter(|login| !login.is_empty()),
        assets: raw
            .assets
            .into_iter()
            .map(|asset| ReleaseAsset {
                id: asset.id,
                name: asset.name,
                size: asset.size,
                download_url: asset.browser_download_url,
                content_type: asset.content_type,
                download_count: asset.download_count,
            })
            .collect(),
    }
}

fn encode_segment(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | '~') {
                character.to_string()
            } else {
                format!("%{:02X}", character as u32)
            }
        })
        .collect()
}

#[derive(Serialize, Clone, Debug)]
#[serde(
    tag = "event",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AssetProgress {
    Started { total: Option<u64> },
    Progress { received: u64, total: Option<u64> },
    Finished { path: String },
}

/// Downloads one release asset from the API. The browser URL is not used: the
/// API asset endpoint works for private repositories and returns a signed
/// redirect, so the token stays on the first request.
pub async fn download_asset<F>(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    asset_id: u64,
    destination: &str,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(), GitHubError>
where
    F: FnMut(AssetProgress),
{
    if destination.trim().is_empty() {
        return Err(GitHubError::Message("the destination path is empty".into()));
    }
    let client = client::download_client()?;
    let response = client
        .get(format!(
            "{}/repos/{}/releases/assets/{asset_id}",
            host.api_base,
            repo.path()
        ))
        .bearer_auth(token)
        .header("Accept", "application/octet-stream")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", client::user_agent())
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    let mut response = client::ensure_success(response).await?;
    let total = response.content_length();

    let destination = Path::new(destination);
    let temp = destination.with_extension(format!(
        "{}part",
        destination
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| format!("{extension}."))
            .unwrap_or_default()
    ));
    let mut file = tokio::fs::File::create(&temp)
        .await
        .map_err(|error| GitHubError::Message(format!("could not create the file: {error}")))?;

    on_progress(AssetProgress::Started { total });
    let mut received = 0u64;
    loop {
        if cancel.load(Ordering::SeqCst) {
            drop(file);
            let _ = tokio::fs::remove_file(&temp).await;
            return Err(GitHubError::Message("download cancelled".into()));
        }
        match tokio::time::timeout(Duration::from_secs(60), response.chunk()).await {
            Ok(Ok(Some(chunk))) => {
                file.write_all(&chunk).await.map_err(|error| {
                    GitHubError::Message(format!("could not write the file: {error}"))
                })?;
                received += chunk.len() as u64;
                on_progress(AssetProgress::Progress { received, total });
            }
            Ok(Ok(None)) => break,
            Ok(Err(error)) => {
                drop(file);
                let _ = tokio::fs::remove_file(&temp).await;
                return Err(GitHubError::Network(error.to_string()));
            }
            Err(_) => {
                drop(file);
                let _ = tokio::fs::remove_file(&temp).await;
                return Err(GitHubError::Network("the asset download timed out".into()));
            }
        }
    }
    file.flush()
        .await
        .map_err(|error| GitHubError::Message(format!("could not flush the file: {error}")))?;
    drop(file);
    let _ = tokio::fs::remove_file(destination).await;
    tokio::fs::rename(&temp, destination)
        .await
        .map_err(|error| GitHubError::Message(format!("could not finish the download: {error}")))?;
    on_progress(AssetProgress::Finished {
        path: destination.to_string_lossy().to_string(),
    });
    Ok(())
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
