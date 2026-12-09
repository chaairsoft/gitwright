//! Creating a GitHub repository and the first authenticated push.
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::git;

use super::client;
use super::error::GitHubError;
use super::models::{GitHubHost, GitHubRepo, NewRepository, PublishResult};
use super::token;

#[derive(Serialize)]
struct ApiNewRepository<'a> {
    name: &'a str,
    description: &'a str,
    private: bool,
    auto_init: bool,
}

#[derive(Deserialize)]
struct ApiRepository {
    html_url: String,
    clone_url: String,
    full_name: String,
}

/// A repository created by this app, before the first push.
#[derive(Clone, Debug)]
pub struct CreatedRepository {
    pub url: String,
    pub clone_url: String,
    pub full_name: String,
}

/// What GitHub reports about a repository's visibility.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryVisibility {
    pub private: bool,
    /// "public" | "private" | "internal"
    pub visibility: String,
    pub url: String,
}

#[derive(Deserialize)]
struct ApiVisibility {
    private: bool,
    #[serde(default)]
    visibility: String,
    #[serde(default)]
    html_url: String,
}

fn repo_name_error(name: &str) -> Option<String> {
    if name.is_empty() || name.len() > 100 {
        return Some("Repository names must be 1-100 characters.".into());
    }
    if name.starts_with('.') || name.starts_with('-') || name.ends_with('.') {
        return Some("A repository name cannot start with '.' or '-' or end with '.'.".into());
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Some("Use letters, numbers, '-', '_' and '.' only.".into());
    }
    None
}

fn owner_error(owner: &str) -> Option<String> {
    if owner.is_empty() {
        return None;
    }
    if owner.len() > 39 {
        return Some("Owner names must be 1-39 characters.".into());
    }
    if !owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Some("An owner name uses letters, numbers and '-' only.".into());
    }
    if owner.starts_with('-') || owner.ends_with('-') {
        return Some("An owner name cannot start or end with '-'.".into());
    }
    None
}

/// Creates an empty repository under the user or an organization.
pub async fn create(
    host: &GitHubHost,
    token: &str,
    owner: &str,
    spec: &NewRepository,
) -> Result<CreatedRepository, GitHubError> {
    let owner = owner.trim();
    let url = if owner.is_empty() {
        format!("{}/user/repos", host.api_base)
    } else {
        format!("{}/orgs/{owner}/repos", host.api_base)
    };
    let body = ApiNewRepository {
        name: spec.name.trim(),
        description: spec.description.trim(),
        private: spec.private,
        auto_init: false,
    };

    let client = client::client()?;
    let response = client::request(&client, reqwest::Method::POST, url, token)
        .json(&body)
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = client::ensure_success(response).await?;
    let repo: ApiRepository = response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read the repository: {error}")))?;

    Ok(CreatedRepository {
        url: repo.html_url,
        clone_url: repo.clone_url,
        full_name: repo.full_name,
    })
}

/// Creates the repository, adds origin and pushes the current branch.
/// Reads whether the repository is public, private or internal.
pub async fn visibility(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
) -> Result<RepositoryVisibility, GitHubError> {
    let client = client::client()?;
    let raw: ApiVisibility = client::get_json(
        &client,
        format!("{}/repos/{}", host.api_base, repo.path()),
        token,
    )
    .await?;
    let visibility = if raw.visibility.is_empty() {
        if raw.private { "private" } else { "public" }.to_string()
    } else {
        raw.visibility
    };
    Ok(RepositoryVisibility {
        private: raw.private,
        visibility,
        url: raw.html_url,
    })
}

pub async fn publish(
    app: &AppHandle,
    root: &str,
    host: &GitHubHost,
    spec: NewRepository,
) -> Result<PublishResult, GitHubError> {
    let name = spec.name.trim();
    if let Some(error) = repo_name_error(name) {
        return Err(GitHubError::Message(error));
    }
    if spec.description.trim().chars().count() > 350 {
        return Err(GitHubError::Message(
            "Keep the description under 350 characters.".into(),
        ));
    }
    let owner = spec.owner.trim();
    if let Some(error) = owner_error(owner) {
        return Err(GitHubError::Message(error));
    }

    let before = git::state(root)
        .await
        .map_err(|error| GitHubError::Git(error.to_string()))?;
    if before.summary.detached {
        return Err(GitHubError::Message(
            "Check out a branch before publishing.".into(),
        ));
    }
    if !before.summary.has_commits {
        return Err(GitHubError::Message(
            "Commit something before publishing: GitHub needs at least one commit.".into(),
        ));
    }
    if before
        .summary
        .remotes
        .iter()
        .any(|remote| remote == "origin")
    {
        return Err(GitHubError::Message(
            "This repository already has an `origin` remote. Use Push, or remove it in Repo → Remotes first."
                .into(),
        ));
    }

    let token = token::read(app, &host.host).ok_or(GitHubError::NoToken)?;
    let created = create(host, &token, owner, &spec).await?;

    if let Err(error) = git::remote_add(root, "origin", &created.clone_url).await {
        return Err(GitHubError::Message(format!(
            "The repository was created at {}, but adding the origin remote failed: {error}. Add it manually, then push.",
            created.url
        )));
    }

    if let Err(error) = git::push_with_token(
        root,
        "origin",
        &before.summary.branch,
        true,
        &host.host,
        "x-access-token",
        &token,
    )
    .await
    {
        return Err(GitHubError::Message(format!(
            "The repository was created at {}, but the first push failed: {error}. Fix the token or the connection, then retry Push.",
            created.url
        )));
    }

    let state = git::state(root)
        .await
        .map_err(|error| GitHubError::Git(error.to_string()))?;
    Ok(PublishResult {
        url: created.url,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_valid_name_and_owner() {
        assert!(repo_name_error("repo").is_none());
        assert!(repo_name_error("Repo.repo_2").is_none());
        assert!(owner_error("team").is_none());
        assert!(owner_error("").is_none());
    }

    #[test]
    fn rejects_bad_names_and_owners() {
        assert!(repo_name_error("").is_some());
        assert!(repo_name_error(".hidden").is_some());
        assert!(repo_name_error("repo name").is_some());
        assert!(owner_error("-team").is_some());
        assert!(owner_error("team org").is_some());
    }
}

#[cfg(test)]
mod api_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{channel, Receiver};

    fn serve(status: u16, body: &'static str) -> (String, Receiver<String>) {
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

            let reason = if status == 201 { "Created" } else { "OK" };
            let response = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        });

        (format!("http://127.0.0.1:{port}"), receiver)
    }

    fn host(base: String) -> GitHubHost {
        GitHubHost {
            host: "github.com".into(),
            web_base: "https://github.com".into(),
            api_base: base,
            graphql_base: None,
        }
    }

    fn spec() -> NewRepository {
        NewRepository {
            name: "repo".into(),
            owner: String::new(),
            description: "a repository".into(),
            private: true,
        }
    }

    #[tokio::test]
    async fn creates_for_the_user() {
        let body = r#"{"html_url":"https://example.test/me/repo","clone_url":"https://example.test/me/repo.git","full_name":"me/repo"}"#;
        let (base, request) = serve(201, body);

        let repo = create(&host(base), "ghp_test", "", &spec()).await.unwrap();

        assert_eq!(repo.full_name, "me/repo");
        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /user/repos"));
        assert!(request.contains("\"auto_init\":false"));
        assert!(request.contains("\"private\":true"));
    }

    #[tokio::test]
    async fn reads_repository_visibility() {
        let body =
            r#"{"private":true,"visibility":"private","html_url":"https://github.com/me/repo"}"#;
        let (base, request) = serve(200, body);
        let repo = GitHubRepo {
            owner: "me".into(),
            name: "repo".into(),
        };

        let info = visibility(&host(base), "ghp_test", &repo).await.unwrap();
        assert!(info.private);
        assert_eq!(info.visibility, "private");
        assert_eq!(info.url, "https://github.com/me/repo");

        let request = request.recv().unwrap();
        assert!(request.starts_with("GET /repos/me/repo"));
    }

    #[tokio::test]
    async fn creates_for_an_organization() {
        let body = r#"{"html_url":"https://example.test/team/repo","clone_url":"https://example.test/team/repo.git","full_name":"team/repo"}"#;
        let (base, request) = serve(201, body);

        let mut spec = spec();
        spec.owner = "team".into();
        create(&host(base), "ghp_test", "team", &spec)
            .await
            .unwrap();

        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /orgs/team/repos"));
    }
}
