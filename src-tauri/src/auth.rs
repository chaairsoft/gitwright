//! Read-only discovery of how Git authenticates on this machine.
//!
//! Gitwright never asks for or stores Git hosting credentials. `git` resolves
//! them itself through `credential.helper` (for HTTPS) or the SSH agent. This
//! module reports what git *would* use, so a failed clone can be diagnosed from
//! the UI instead of by guessing.
//!
//! Rules:
//!  * nothing here writes settings, and no token is ever returned — helper
//!    commands and git error text are masked before leaving the process;
//!  * every probe is a plain argv call with a timeout, never a shell;
//!  * a missing tool is reported as "not available", not as an error.
use serde::Serialize;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

use crate::git;

const PROBE_TIMEOUT: Duration = Duration::from_secs(20);
const TEST_TIMEOUT: Duration = Duration::from_secs(45);
const MAX_HELPERS: usize = 24;
const MAX_DETAIL_CHARS: usize = 800;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HelperInfo {
    /// Configuration file the value came from, e.g. `/home/me/.gitconfig`.
    pub origin: String,
    /// URL the value is scoped to; empty means it applies to every host.
    pub target: Option<String>,
    /// Masked command, safe to display.
    pub command: String,
    /// "gh" | "store" | "cache" | "manager" | "osxkeychain" | "libsecret"
    /// | "custom" | "reset" | "other"
    pub kind: String,
    /// False for the empty value that clears previously configured helpers.
    pub active: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct SshAgent {
    /// `SSH_AUTH_SOCK` (or the Windows named pipe) is set.
    pub socket: bool,
    /// Keys currently loaded in the agent.
    pub identities: u32,
    /// The agent answered at all (true even when it holds no keys).
    pub reachable: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct GhAuth {
    pub installed: bool,
    pub authenticated: bool,
    pub account: Option<String>,
    pub scopes: Vec<String>,
    /// "https" | "ssh" | other value reported by gh.
    pub protocol: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GitAuthInfo {
    pub git_version: Option<String>,
    pub helpers: Vec<HelperInfo>,
    /// Effective masked helper for `https://github.com`.
    pub github_helper: Option<String>,
    /// An HTTPS helper is configured, so private HTTPS clones can succeed.
    pub https_ready: bool,
    /// `~/.git-credentials` exists (contents are never read).
    pub credential_file: bool,
    /// `GIT_ASKPASS`/`SSH_ASKPASS` is set; the app disables prompts regardless.
    pub askpass: bool,
    pub ssh: SshAgent,
    pub gh: GhAuth,
    /// "https" | "ssh" | "none" — the path git will most likely take.
    pub recommended: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AuthTest {
    pub ok: bool,
    pub target: String,
    pub branch_count: u32,
    /// Success note or masked git error, ready to display.
    pub detail: String,
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

async fn run(program: &str, args: &[&str], limit: Duration) -> Result<Out, String> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = match tokio::time::timeout(limit, cmd.output()).await {
        Err(_) => return Err(format!("{program} timed out")),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!("`{program}` was not found on PATH"))
        }
        Ok(Err(e)) => return Err(format!("could not run {program}: {e}")),
        Ok(Ok(o)) => o,
    };

    Ok(Out {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}

/// Marks a secret-looking command as unsafe to display.
///
/// A helper is normally a path plus arguments, but it can also be an inline
/// shell snippet that embeds a password. Anything matching looks like a secret
/// is reported as `<hidden>` instead.
fn mask_command(command: &str) -> String {
    const MARKERS: &[&str] = &[
        "password",
        "passwd",
        "token",
        "secret",
        "apikey",
        "api_key",
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "sk-",
        "begin",
        "private_key",
    ];
    let lower = command.to_ascii_lowercase();
    if MARKERS.iter().any(|m| lower.contains(m)) {
        return match command.split_whitespace().next() {
            Some(head) if !head.starts_with('!') && head.len() <= 60 => format!("{head} …<hidden>"),
            _ => "<hidden>".to_string(),
        };
    }
    let mut text: String = command.chars().take(200).collect();
    if command.chars().count() > 200 {
        text.push('…');
    }
    text
}

fn helper_kind(command: &str) -> &'static str {
    let lower = command.to_ascii_lowercase();
    // `cache --timeout=3600` must still count as `cache`.
    let first = lower.split_whitespace().next().unwrap_or("");
    if command.trim().is_empty() {
        "reset"
    } else if lower.contains("gh auth git-credential") {
        "gh"
    } else if lower.contains("osxkeychain") {
        "osxkeychain"
    } else if lower.contains("manager") {
        "manager"
    } else if lower.contains("libsecret") || lower.contains("gnome-keyring") {
        "libsecret"
    } else if first == "store" || lower.ends_with("git-credential-store") {
        "store"
    } else if first == "cache" || lower.ends_with("git-credential-cache") {
        "cache"
    } else if command.trim_start().starts_with('!') {
        "custom"
    } else {
        "other"
    }
}

async fn read_helpers() -> Vec<HelperInfo> {
    let out = match run(
        "git",
        &["config", "--show-origin", "--get-regexp", r"^credential\."],
        PROBE_TIMEOUT,
    )
    .await
    {
        Ok(out) => out,
        Err(_) => return Vec::new(),
    };

    let mut helpers = Vec::new();
    for line in out.stdout.lines().take(MAX_HELPERS) {
        let (origin, rest) = line.split_once('\t').unwrap_or(("", line));
        let mut parts = rest.splitn(2, ' ');
        let key = parts.next().unwrap_or("").trim();
        let value = parts.next().unwrap_or("").trim();

        // Only `credential.helper` and `credential.<url>.helper` matter here.
        let Some(scoped) = key
            .strip_prefix("credential.")
            .and_then(|k| k.strip_suffix(".helper"))
        else {
            continue;
        };

        helpers.push(HelperInfo {
            origin: origin.trim_start_matches("file:").to_string(),
            target: Some(scoped.to_string()).filter(|s| !s.is_empty()),
            command: mask_command(value),
            kind: helper_kind(value).to_string(),
            active: !value.is_empty(),
        });
    }
    helpers
}

/// The helper git would actually use for GitHub over HTTPS.
async fn github_helper() -> Option<String> {
    let out = run(
        "git",
        &[
            "config",
            "--get-urlmatch",
            "credential.helper",
            "https://github.com",
        ],
        PROBE_TIMEOUT,
    )
    .await
    .ok()?;
    let value = out.stdout.trim();
    if out.code != 0 || value.is_empty() {
        None
    } else {
        Some(mask_command(value))
    }
}

fn home_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
}

async fn ssh_agent() -> SshAgent {
    let mut agent = SshAgent {
        socket: std::env::var_os("SSH_AUTH_SOCK").is_some(),
        identities: 0,
        reachable: false,
    };

    // Exit 0 lists keys, 1 means "the agent has no identities", 2 means the
    // agent is unreachable — a useful distinction for the UI.
    if let Ok(out) = run("ssh-add", &["-l"], PROBE_TIMEOUT).await {
        agent.reachable = out.code == 0 || out.code == 1;
        if out.code == 0 {
            agent.identities = out.stdout.lines().filter(|l| !l.trim().is_empty()).count() as u32;
        }
    }
    agent
}

fn gh_output_after<'a>(text: &'a str, marker: &str) -> Option<&'a str> {
    text.lines()
        .find(|line| line.contains(marker))
        .and_then(|line| line.split_once(':'))
        .map(|(_, rest)| rest.trim())
}

async fn gh_auth() -> GhAuth {
    let mut gh = GhAuth::default();
    if run("gh", &["--version"], PROBE_TIMEOUT).await.is_err() {
        return gh;
    }
    gh.installed = true;

    let Ok(out) = run("gh", &["auth", "status"], PROBE_TIMEOUT).await else {
        return gh;
    };
    // gh writes the report to stderr and exits non-zero when logged out.
    let text = if out.stderr.trim().is_empty() {
        out.stdout.clone()
    } else {
        out.stderr.clone()
    };
    gh.authenticated = out.code == 0;

    gh.account = text
        .split(" account ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .map(|s| s.trim_matches(|c: char| c == '(' || c == ')').to_string());

    gh.protocol = gh_output_after(&text, "Git operations protocol").map(|s| s.to_string());

    if let Some(scopes) = gh_output_after(&text, "Token scopes") {
        gh.scopes = scopes
            .split(',')
            .map(|s| s.trim().trim_matches('\'').to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
    gh
}

pub async fn info() -> GitAuthInfo {
    let git_version = run("git", &["--version"], PROBE_TIMEOUT)
        .await
        .ok()
        .map(|out| out.stdout.trim().to_string())
        .filter(|s| !s.is_empty());

    let helpers = read_helpers().await;
    let github_helper = github_helper().await;
    let ssh = ssh_agent().await;
    let gh = gh_auth().await;

    let credential_file = home_dir()
        .map(|home| home.join(".git-credentials").is_file())
        .unwrap_or(false);
    let askpass = ["GIT_ASKPASS", "SSH_ASKPASS"].iter().any(|key| {
        std::env::var_os(key)
            .map(|v| !v.is_empty())
            .unwrap_or(false)
    });

    let https_ready = github_helper.is_some();
    let recommended = if https_ready {
        "https"
    } else if ssh.identities > 0 {
        "ssh"
    } else {
        "none"
    };

    GitAuthInfo {
        git_version,
        helpers,
        github_helper,
        https_ready,
        credential_file,
        askpass,
        ssh,
        gh,
        recommended: recommended.to_string(),
    }
}

fn clean_detail(text: &str) -> String {
    let masked = git::redact_secrets(text);
    let trimmed = masked.trim();
    trimmed.chars().take(MAX_DETAIL_CHARS).collect()
}

/// Asks git to list a remote's branches with the same credentials a clone would
/// use. Returns `ok: false` with a masked message instead of an error so the UI
/// can render both outcomes the same way.
pub async fn test(url: &str) -> Result<AuthTest, String> {
    let url = url.trim();
    if url.is_empty() {
        return Err("enter a repository URL to test".into());
    }
    git::validate_remote_url(url).map_err(|e| e.to_string())?;

    match run(
        "git",
        &["ls-remote", "--heads", "--", url],
        TEST_TIMEOUT,
    )
    .await
    {
        Err(e) => Ok(AuthTest {
            ok: false,
            target: url.to_string(),
            branch_count: 0,
            detail: clean_detail(&e),
        }),
        Ok(out) if out.code == 0 => {
            let branch_count = out
                .stdout
                .lines()
                .filter(|line| line.contains("refs/heads/"))
                .count() as u32;
            Ok(AuthTest {
                ok: true,
                target: url.to_string(),
                branch_count,
                detail: String::new(),
            })
        }
        Ok(out) => {
            let detail = if out.stderr.trim().is_empty() {
                out.stdout
            } else {
                out.stderr
            };
            Ok(AuthTest {
                ok: false,
                target: url.to_string(),
                branch_count: 0,
                detail: clean_detail(&detail),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_inline_secrets() {
        // A normal helper path stays readable.
        assert_eq!(
            mask_command("!/usr/bin/gh auth git-credential"),
            "!/usr/bin/gh auth git-credential"
        );
        // Inline snippets that embed a secret are hidden.
        assert_eq!(mask_command("!f() { echo token=abc; }; f"), "<hidden>");
        let masked = mask_command("!helper --password=hunter2");
        assert!(!masked.contains("hunter2"));
        assert!(masked.contains("<hidden>"));
    }

    #[test]
    fn classifies_helpers() {
        assert_eq!(helper_kind(""), "reset");
        assert_eq!(helper_kind("!/usr/bin/gh auth git-credential"), "gh");
        assert_eq!(helper_kind("store"), "store");
        assert_eq!(helper_kind("cache --timeout=3600"), "cache");
        assert_eq!(helper_kind("manager-core"), "manager");
        assert_eq!(helper_kind("libsecret"), "libsecret");
        assert_eq!(helper_kind("!/x/y"), "custom");
        assert_eq!(helper_kind("/usr/lib/git-core/git-credential-foo"), "other");
    }

    #[test]
    fn redacts_git_errors() {
        let detail = clean_detail("fatal: could not read Password for 'https://ghp_abc@github.com'");
        assert!(!detail.contains("ghp_abc"));
    }

    #[tokio::test]
    async fn rejects_blank_and_option_like_urls() {
        assert!(test("   ").await.is_err());
        assert!(test("-upload-pack=evil").await.is_err());
        assert!(test("ext::sh -c touch% /tmp/pwned").await.is_err());
    }

    #[tokio::test]
    async fn lists_branches_of_a_local_remote() {
        let dir = std::env::temp_dir().join(format!("gitwright-auth-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let ok = std::process::Command::new("git")
            .args(["init", "-q", "--bare", "remote.git"])
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(ok.status.success());

        let url = dir.join("remote.git").to_string_lossy().to_string();
        let result = test(&url).await.unwrap();
        assert!(result.ok, "{}", result.detail);
        assert_eq!(result.branch_count, 0);

        let missing = dir.join("nope.git").to_string_lossy().to_string();
        let result = test(&missing).await.unwrap();
        assert!(!result.ok);
        assert!(!result.detail.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}

