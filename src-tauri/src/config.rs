//! Git identity.
//!
//! Everything is read and written through `git config`, so includes,
//! conditional includes and the user's own formatting are preserved: the app
//! never rewrites `~/.gitconfig` by hand.
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

const TIMEOUT: Duration = Duration::from_secs(15);

/// Identity as git reports it, for the dialog and the missing-identity banner.
#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct GitIdentity {
    /// Values stored in the user-level config.
    pub global_name: String,
    pub global_email: String,
    /// Values stored in this repository only.
    pub local_name: String,
    pub local_email: String,
    /// What the next commit would actually use.
    pub effective_name: String,
    pub effective_email: String,
    pub has_repo: bool,
}

/// A directory to run git in. Global config does not need a repository, but
/// `git -C` still wants an existing directory.
fn anchor(repo: Option<&str>) -> PathBuf {
    if let Some(repo) = repo.filter(|value| !value.trim().is_empty()) {
        return PathBuf::from(repo);
    }
    for key in ["HOME", "USERPROFILE"] {
        if let Some(value) = std::env::var_os(key) {
            let path = PathBuf::from(value);
            if path.is_dir() {
                return path;
            }
        }
    }
    std::env::temp_dir()
}

async fn run(dir: &Path, args: &[&str]) -> Result<(i32, String, String), String> {
    let mut command = Command::new("git");
    crate::process::hide_console_tokio(&mut command);
    command
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_PAGER", "cat")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = tokio::time::timeout(TIMEOUT, command.output())
        .await
        .map_err(|_| "git config timed out".to_string())?
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                "Git is not installed or not on PATH.".to_string()
            } else {
                format!("could not run git: {error}")
            }
        })?;

    Ok((
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).trim().to_string(),
        String::from_utf8_lossy(&output.stderr).trim().to_string(),
    ))
}

/// Reads one key. A missing key is not an error: git exits with 1.
async fn get(dir: &Path, scope: Option<&str>, key: &str) -> Result<String, String> {
    let mut args = vec!["config"];
    if let Some(scope) = scope {
        args.push(scope);
    }
    args.extend(["--get", key]);

    let (code, stdout, stderr) = run(dir, &args).await?;
    match code {
        0 => Ok(stdout),
        1 => Ok(String::new()),
        _ => Err(if stderr.is_empty() {
            format!("git config {key} failed")
        } else {
            stderr
        }),
    }
}

async fn unset(dir: &Path, scope: &str, key: &str) -> Result<(), String> {
    let (code, _, stderr) = run(dir, &["config", scope, "--unset", key]).await?;
    // 5 is "the key does not exist" and is the state we want anyway.
    if code == 0 || code == 5 {
        Ok(())
    } else if stderr.is_empty() {
        Err(format!("could not unset {key}"))
    } else {
        Err(stderr)
    }
}

fn scope_flag(scope: &str) -> Result<&'static str, String> {
    match scope {
        "global" => Ok("--global"),
        "local" => Ok("--local"),
        _ => Err("scope must be global or local".into()),
    }
}

fn clean_name(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() {
        return Err("Enter a name for Git commits.".into());
    }
    if value.chars().count() > 100 {
        return Err("The name must be 100 characters or fewer.".into());
    }
    if value
        .chars()
        .any(|c| c.is_control() || matches!(c, '<' | '>'))
    {
        return Err("The name contains characters git does not accept (<, >, or control).".into());
    }
    Ok(value.to_string())
}

fn clean_email(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() {
        return Err("Enter an email for Git commits.".into());
    }
    if value.chars().count() > 254 {
        return Err("The email must be 254 characters or fewer.".into());
    }
    if value.chars().any(|c| c.is_whitespace() || c.is_control())
        || value.starts_with('@')
        || value.ends_with('@')
        || !value.contains('@')
    {
        return Err("Enter a valid email address.".into());
    }
    Ok(value.to_string())
}

pub async fn identity(repo: Option<&str>) -> Result<GitIdentity, String> {
    let dir = anchor(repo);
    if !dir.is_dir() {
        return Err("the repository path does not exist".into());
    }
    let has_repo = repo.is_some();

    let global_name = get(&dir, Some("--global"), "user.name").await?;
    let global_email = get(&dir, Some("--global"), "user.email").await?;
    let local_name = if has_repo {
        get(&dir, Some("--local"), "user.name").await?
    } else {
        String::new()
    };
    let local_email = if has_repo {
        get(&dir, Some("--local"), "user.email").await?
    } else {
        String::new()
    };
    let (effective_name, effective_email) = if has_repo {
        (
            get(&dir, None, "user.name").await?,
            get(&dir, None, "user.email").await?,
        )
    } else {
        (global_name.clone(), global_email.clone())
    };
    Ok(GitIdentity {
        global_name,
        global_email,
        local_name,
        local_email,
        effective_name,
        effective_email,
        has_repo,
    })
}

/// Writes name and email at one scope. Sending both values empty removes them.
pub async fn set_identity(
    repo: Option<&str>,
    scope: &str,
    name: &str,
    email: &str,
) -> Result<(), String> {
    let flag = scope_flag(scope)?;
    if scope == "local" && repo.filter(|value| !value.trim().is_empty()).is_none() {
        return Err("open a repository before setting a repository identity".into());
    }
    let dir = anchor(repo);
    if !dir.is_dir() {
        return Err("the repository path does not exist".into());
    }

    if name.trim().is_empty() && email.trim().is_empty() {
        unset(&dir, flag, "user.name").await?;
        unset(&dir, flag, "user.email").await?;
        return Ok(());
    }

    let name = clean_name(name)?;
    let email = clean_email(email)?;
    let (code, _, stderr) = run(&dir, &["config", flag, "user.name", &name]).await?;
    if code != 0 {
        return Err(if stderr.is_empty() {
            "could not save user.name".into()
        } else {
            stderr
        });
    }
    let (code, _, stderr) = run(&dir, &["config", flag, "user.email", &email]).await?;
    if code != 0 {
        return Err(if stderr.is_empty() {
            "could not save user.email".into()
        } else {
            stderr
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn validates_names_and_emails() {
        assert!(clean_name(" ").is_err());
        assert!(clean_name("A <b>").is_err());
        assert_eq!(clean_name(" A ").unwrap(), "A");
        assert!(clean_email("nope").is_err());
        assert!(clean_email("@x").is_err());
        assert!(clean_email("a b@x").is_err());
        assert_eq!(clean_email(" a@x.dev ").unwrap(), "a@x.dev");
    }

    #[tokio::test]
    async fn sets_and_clears_a_local_identity() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        sh(dir.path(), &["init", "-b", "main"]);

        set_identity(Some(root), "local", "Test", "test@example.com")
            .await
            .unwrap();
        let found = identity(Some(root)).await.unwrap();
        assert_eq!(found.local_name, "Test");
        assert_eq!(found.local_email, "test@example.com");
        assert_eq!(found.effective_name, "Test");
        assert_eq!(found.effective_email, "test@example.com");
        assert!(found.has_repo);

        // Empty values remove the pair, falling back to the global config.
        set_identity(Some(root), "local", "", "").await.unwrap();
        let found = identity(Some(root)).await.unwrap();
        assert_eq!(found.local_name, "");
        assert_eq!(found.local_email, "");
    }

    #[tokio::test]
    async fn reads_the_user_level_identity_without_a_repository() {
        let found = identity(None).await.unwrap();
        assert!(!found.has_repo);
        assert_eq!(found.local_name, "");
        assert_eq!(found.local_email, "");
        assert_eq!(found.effective_name, found.global_name);
        assert_eq!(found.effective_email, found.global_email);
    }

    #[tokio::test]
    async fn refuses_a_local_scope_without_a_repository() {
        assert!(set_identity(None, "local", "Test", "t@example.com")
            .await
            .is_err());
        assert!(set_identity(Some(""), "local", "Test", "t@example.com")
            .await
            .is_err());
    }
}
