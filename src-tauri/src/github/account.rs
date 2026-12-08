//! The signed-in account and the accounts available for publishing.
use serde::Deserialize;

use super::client;
use super::error::GitHubError;
use super::models::{GitHubAccount, GitHubHost};

#[derive(Deserialize)]
struct GitHubUser {
    login: String,
    name: Option<String>,
    html_url: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct ApiOrg {
    login: String,
}

/// Reads `/user`, validating the token and returning the account.
pub async fn viewer(host: &GitHubHost, token: &str) -> Result<GitHubAccount, GitHubError> {
    if token.trim().is_empty() {
        return Err(GitHubError::Unauthorized);
    }
    let client = client::client()?;
    let user: GitHubUser =
        client::get_json(&client, format!("{}/user", host.api_base), token.trim()).await?;

    Ok(GitHubAccount {
        host: host.host.clone(),
        login: user.login,
        name: user.name,
        url: user.html_url,
        avatar_url: user.avatar_url,
    })
}

/// Accounts the user can publish under: themselves first, then organizations.
/// A missing organization scope is not fatal.
pub async fn owners(host: &GitHubHost, token: &str) -> Result<Vec<String>, GitHubError> {
    let account = viewer(host, token).await?;
    let mut owners = vec![account.login];
    let client = client::client()?;

    if let Ok(orgs) = client::get_json::<Vec<ApiOrg>>(
        &client,
        format!("{}/user/orgs?per_page=100", host.api_base),
        token.trim(),
    )
    .await
    {
        for org in orgs {
            if !owners.iter().any(|owner| owner == &org.login) {
                owners.push(org.login);
            }
        }
    }
    Ok(owners)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{channel, Receiver};

    fn serve_once(status: u16, body: &'static str) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sender, receiver) = channel();

        std::thread::spawn(move || {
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

            let reason = if status == 200 { "OK" } else { "Error" };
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

    #[tokio::test]
    async fn reads_the_account_and_sends_the_token() {
        let body = r#"{"login":"octocat","name":"The Octocat","html_url":"https://github.com/octocat","avatar_url":null}"#;
        let (base, request) = serve_once(200, body);

        let account = viewer(&host(base), "ghp_test").await.unwrap();
        assert_eq!(account.login, "octocat");

        let request = request.recv().unwrap();
        assert!(request.contains("GET /user"));
        assert!(request
            .to_lowercase()
            .contains("authorization: bearer ghp_test"));
    }

    #[tokio::test]
    async fn maps_a_rejected_token() {
        let (base, _request) = serve_once(401, r#"{"message":"Bad credentials"}"#);
        let result = viewer(&host(base), "wrong").await;
        assert!(matches!(result, Err(GitHubError::Unauthorized)));
    }
}
