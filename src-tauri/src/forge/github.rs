//! GitHub REST adapter. Only the endpoints the publish flow needs so far.
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::error::ForgeError;
use super::http;
use super::model::{ForgeKind, HostProfile, PublishSpec};
use super::service;

#[derive(Serialize)]
struct NewRepo<'a> {
    name: &'a str,
    description: &'a str,
    private: bool,
    auto_init: bool,
}

#[derive(Deserialize)]
struct ApiRepo {
    html_url: String,
    clone_url: String,
    full_name: String,
}

#[derive(Deserialize)]
struct ApiOrg {
    login: String,
}

/// A repository created by this app, before the first push.
#[derive(Clone, Debug)]
pub struct CreatedRepo {
    pub url: String,
    pub clone_url: String,
    pub full_name: String,
}

fn api_base(profile: &HostProfile) -> Result<&str, ForgeError> {
    if profile.kind != ForgeKind::GitHub {
        return Err(ForgeError::Unsupported);
    }
    profile.api_base.as_deref().ok_or(ForgeError::Unsupported)
}

fn request(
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
        .header("User-Agent", http::user_agent())
}

async fn get_json<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: String,
    token: &str,
) -> Result<T, ForgeError> {
    let response = request(client, reqwest::Method::GET, url, token)
        .send()
        .await
        .map_err(|error| ForgeError::Network(error.to_string()))?;
    let response = http::ensure_success(response).await?;
    response
        .json()
        .await
        .map_err(|error| ForgeError::Message(format!("could not read the response: {error}")))
}

/// Accounts the user can publish under: themselves first, then organizations.
/// A missing organization scope is not fatal: the account still works.
pub async fn owners(profile: &HostProfile, token: &str) -> Result<Vec<String>, ForgeError> {
    let base = api_base(profile)?;
    let account = service::viewer(profile, token).await?;
    let mut owners = vec![account.login];

    let client = http::client()?;
    if let Ok(orgs) =
        get_json::<Vec<ApiOrg>>(&client, format!("{base}/user/orgs?per_page=100"), token).await
    {
        for org in orgs {
            if !owners.iter().any(|owner| owner == &org.login) {
                owners.push(org.login);
            }
        }
    }
    Ok(owners)
}

/// Creates an empty repository, under the user or under an organization.
pub async fn create_repo(
    profile: &HostProfile,
    token: &str,
    owner: &str,
    spec: &PublishSpec,
) -> Result<CreatedRepo, ForgeError> {
    let base = api_base(profile)?;
    let owner = owner.trim();
    let url = if owner.is_empty() {
        format!("{base}/user/repos")
    } else {
        format!("{base}/orgs/{owner}/repos")
    };

    let body = NewRepo {
        name: spec.name.trim(),
        description: spec.description.trim(),
        private: spec.private,
        auto_init: false,
    };

    let client = http::client()?;
    let response = request(&client, reqwest::Method::POST, url, token)
        .json(&body)
        .send()
        .await
        .map_err(|error| ForgeError::Network(error.to_string()))?;
    let response = http::ensure_success(response).await?;
    let repo: ApiRepo = response
        .json()
        .await
        .map_err(|error| ForgeError::Message(format!("could not read the repository: {error}")))?;

    Ok(CreatedRepo {
        url: repo.html_url,
        clone_url: repo.clone_url,
        full_name: repo.full_name,
    })
}

#[cfg(test)]
mod tests {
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

            let reason = if status == 201 { "Created" } else { "Error" };
            let response = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        });

        (format!("http://127.0.0.1:{port}"), receiver)
    }

    fn profile(base: String) -> HostProfile {
        HostProfile {
            host: "example.test".into(),
            kind: ForgeKind::GitHub,
            web_base: "https://example.test".into(),
            api_base: Some(base),
            graphql_base: None,
        }
    }

    fn spec() -> PublishSpec {
        PublishSpec {
            name: "demo".into(),
            owner: String::new(),
            description: "a demo".into(),
            private: true,
        }
    }

    #[tokio::test]
    async fn creates_an_empty_repository_for_the_user() {
        let body = r#"{"html_url":"https://example.test/me/demo","clone_url":"https://example.test/me/demo.git","full_name":"me/demo"}"#;
        let (base, request) = serve(201, body);

        let repo = create_repo(&profile(base), "ghp_test", "", &spec())
            .await
            .unwrap();

        assert_eq!(repo.full_name, "me/demo");
        assert_eq!(repo.clone_url, "https://example.test/me/demo.git");

        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /user/repos"));
        assert!(request
            .to_lowercase()
            .contains("authorization: bearer ghp_test"));
        assert!(request.contains("\"auto_init\":false"));
        assert!(request.contains("\"name\":\"demo\""));
        assert!(request.contains("\"private\":true"));
    }

    #[tokio::test]
    async fn creates_under_an_organization() {
        let body = r#"{"html_url":"https://example.test/acme/demo","clone_url":"https://example.test/acme/demo.git","full_name":"acme/demo"}"#;
        let (base, request) = serve(201, body);

        let mut spec = spec();
        spec.owner = "acme".into();
        create_repo(&profile(base), "ghp_test", "acme", &spec)
            .await
            .unwrap();

        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /orgs/acme/repos"));
    }
}
