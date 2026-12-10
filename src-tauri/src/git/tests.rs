//! Git engine tests.
use super::*;

mod basic {
    use super::super::write::{basic_auth_header, redact_secret};
    use super::super::*;
    use std::fs;

    fn sh(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// macOS reports a temporary directory as `/var/...` while git resolves it
    /// through the `/private/var` symlink; compare the real paths.
    fn same_path(left: &str, right: &str) -> bool {
        let resolve = |value: &str| {
            std::fs::canonicalize(value).unwrap_or_else(|_| Path::new(value).to_path_buf())
        };
        resolve(left) == resolve(right)
    }

    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        sh(dir.path(), &["init", "-b", "main"]);
        sh(dir.path(), &["config", "user.name", "Test"]);
        sh(dir.path(), &["config", "user.email", "test@example.com"]);
        dir
    }

    #[test]
    fn encodes_the_push_credential_header() {
        let header = basic_auth_header("x-access-token", "secret");
        let encoded = header
            .strip_prefix("AUTHORIZATION: basic ")
            .expect("basic header");
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .expect("base64");
        assert_eq!(String::from_utf8(decoded).unwrap(), "x-access-token:secret");
    }

    #[tokio::test]
    async fn model_context_reports_real_branch_state() {
        let dir = repo();
        let repo_root = root(&dir);
        fs::write(dir.path().join("a.txt"), "hello\n").unwrap();
        stage(&repo_root, &["a.txt".to_string()]).await.unwrap();
        commit(&repo_root, "feat: add a", false, true)
            .await
            .unwrap();

        let ctx = model_context(&repo_root, false).await.unwrap();
        assert!(ctx.contains("Branch: main"));
        assert!(ctx.contains("Default branch: main"));
        assert!(ctx.contains("Upstream: none"));
        assert!(ctx.contains("Ahead: 0"));
        assert!(ctx.contains("Behind: 0"));
        assert!(ctx.contains("Merge in progress: no"));
        assert!(ctx.contains("Comparison: last fetched upstream"));
        assert!(ctx.contains("Pre-push hook: none"));
        assert!(ctx.contains("core.hooksPath: default"));
        assert!(ctx.contains("Repository statistics"));
        assert!(ctx.contains("Commits: 1"));
        assert!(ctx.contains("Local branches (1): main"));
        assert!(ctx.contains("Tags (0): none"));
        assert!(ctx.contains("Recent commit subjects"));
        assert!(ctx.contains("feat: add a"));
    }

    #[tokio::test]
    async fn pushes_with_a_token_header_to_a_local_remote() {
        let dir = repo();
        let root = dir.path().to_str().unwrap();
        fs::write(dir.path().join("a.txt"), "hello\n").unwrap();
        stage(root, &["a.txt".to_string()]).await.unwrap();
        commit(root, "feat: add a", false, true).await.unwrap();

        let bare = tempfile::tempdir().unwrap();
        sh(bare.path(), &["init", "--bare", "-b", "main"]);
        remote_add(root, "origin", bare.path().to_str().unwrap())
            .await
            .unwrap();

        push_with_token(
            root,
            "origin",
            "main",
            true,
            "github.com",
            "x-access-token",
            "secret",
        )
        .await
        .unwrap();

        let out = std::process::Command::new("git")
            .arg("--git-dir")
            .arg(bare.path())
            .args(["rev-parse", "--verify", "main"])
            .output()
            .unwrap();
        assert!(out.status.success());
    }

    #[test]
    fn redacts_the_token_from_push_errors() {
        let text = redact_secret("failed with abc123 and c2VjcmV0", &["abc123", "c2VjcmV0"]);
        assert!(!text.contains("abc123"));
        assert!(!text.contains("c2VjcmV0"));
        assert!(text.contains("[redacted]"));
    }

    #[test]
    fn explains_a_missing_identity() {
        let hint =
            identity_hint("Committer identity unknown\n\n*** Please tell me who you are.").unwrap();
        assert!(hint.contains("Settings"));
        assert!(identity_hint("merge conflict in a.txt").is_none());
    }

    fn root(dir: &tempfile::TempDir) -> String {
        dir.path().to_str().unwrap().to_string()
    }

    #[test]
    fn parses_porcelain_v2_records() {
        let raw = "1 .M N... 100644 100644 100644 abc abc src/a.rs\0\
                   2 R. N... 100644 100644 100644 abc abc R100 new.rs\0old.rs\0\
                   ? untracked dir/file.txt\0";
        let files = parse_status(raw);
        assert_eq!(files.len(), 3);
        let renamed = files.iter().find(|f| f.path == "new.rs").unwrap();
        assert_eq!(renamed.orig_path.as_deref(), Some("old.rs"));
        assert!(
            renamed.staged && !renamed.unstaged,
            "R. must be staged-only"
        );
        let modified = files.iter().find(|f| f.path == "src/a.rs").unwrap();
        assert!(
            !modified.staged && modified.unstaged,
            ".M must be worktree-only"
        );
        let untracked = files
            .iter()
            .find(|f| f.path == "untracked dir/file.txt")
            .unwrap();
        assert!(untracked.untracked);
    }

    #[tokio::test]
    async fn stages_commits_and_branches() {
        let dir = repo();
        let root = root(&dir);
        fs::write(dir.path().join("a.txt"), "hello\n").unwrap();

        let st = state(&root).await.unwrap();
        assert!(st.files.iter().any(|f| f.path == "a.txt" && f.untracked));
        assert!(st.summary.protected_branch);

        let st = stage(&root, &["a.txt".to_string()]).await.unwrap();
        assert!(st.files.iter().any(|f| f.path == "a.txt" && f.staged));

        let err = commit(&root, "feat: add a", false, false)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("protected branch"), "unexpected: {err}");

        let res = commit(&root, "feat: add a", false, true).await.unwrap();
        assert_eq!(res.state.commits.len(), 1);

        let st = create_branch(&root, "feat/x", true).await.unwrap();
        assert_eq!(st.summary.branch, "feat/x");
        assert!(!st.summary.protected_branch);

        fs::write(dir.path().join("a.txt"), "hello world\n").unwrap();
        let diff = file_diff(&root, "a.txt", false).await.unwrap();
        assert_eq!(diff.additions, 1);
        assert_eq!(diff.deletions, 1);
    }

    #[tokio::test]
    async fn rejects_path_traversal_and_bad_refs() {
        let dir = repo();
        let root = root(&dir);
        assert!(stage(&root, &["../escape".to_string()]).await.is_err());
        assert!(stage(&root, &["/etc/passwd".to_string()]).await.is_err());
        assert!(create_branch(&root, "bad branch name", true).await.is_err());
    }

    #[tokio::test]
    async fn initializes_a_repository_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_str().unwrap().to_string();
        fs::write(dir.path().join("notes.txt"), "hello\n").unwrap();

        let st = init_repo(&path).await.unwrap();
        assert_eq!(st.summary.branch, "main");
        assert!(!st.summary.has_commits);
        assert!(st
            .files
            .iter()
            .any(|f| f.path == "notes.txt" && f.untracked));
        assert!(Path::new(&path).join(".git").is_dir());

        // Calling it again opens the same repository instead of nesting one.
        let again = init_repo(&path).await.unwrap();
        assert!(same_path(&again.summary.root, &path));

        // A folder inside another repository gets its own repository, which is
        // what an explicit "initialize here" means.
        let nested = dir.path().join("nested");
        fs::create_dir(&nested).unwrap();
        let nested_state = init_repo(nested.to_str().unwrap()).await.unwrap();
        assert!(same_path(
            &nested_state.summary.root,
            nested.to_str().unwrap()
        ));
        assert!(nested.join(".git").is_dir());

        let file = dir.path().join("notes.txt");
        assert!(init_repo(file.to_str().unwrap()).await.is_err());
    }

    #[tokio::test]
    async fn browses_and_edits_files() {
        let dir = repo();
        let root = root(&dir);

        let st = write_file(&root, "src/app.js", "export const a = 1;\n")
            .await
            .unwrap();
        assert!(st
            .files
            .iter()
            .any(|f| f.path == "src/app.js" && f.untracked));

        let text = read_file(&root, "src/app.js").unwrap();
        assert_eq!(text.text, "export const a = 1;\n");
        assert!(!text.binary);
        assert!(!text.truncated);

        let top = list_dir(&root, None, false).await.unwrap();
        assert!(top.entries.iter().any(|e| e.name == "src" && e.is_dir));
        assert!(!top.truncated);
        assert_eq!(top.total, top.entries.len());
        let inner = list_dir(&root, Some("src"), false).await.unwrap();
        assert!(inner
            .entries
            .iter()
            .any(|e| e.name == "app.js" && !e.is_dir));

        // Ignored paths are hidden by default and shown on request.
        fs::write(dir.path().join(".gitignore"), "logs/\nignored.txt\n").unwrap();
        fs::write(dir.path().join("kept.txt"), "x\n").unwrap();
        fs::write(dir.path().join("ignored.txt"), "x\n").unwrap();
        create_dir(&root, "logs").await.unwrap();
        fs::write(dir.path().join("logs").join("a.txt"), "x\n").unwrap();

        let hidden = list_dir(&root, None, false).await.unwrap();
        assert!(hidden.entries.iter().any(|e| e.name == "kept.txt"));
        assert!(!hidden.entries.iter().any(|e| e.name == "ignored.txt"));
        assert!(!hidden.entries.iter().any(|e| e.name == "logs"));

        let all = list_dir(&root, None, true).await.unwrap();
        assert!(all.entries.iter().any(|e| e.name == "ignored.txt"));
        assert!(all.entries.iter().any(|e| e.name == "logs" && e.is_dir));

        create_dir(&root, "docs").await.unwrap();
        rename_path(&root, "src/app.js", "docs/app.js")
            .await
            .unwrap();
        assert!(dir.path().join("docs/app.js").exists());
        delete_path(&root, "docs").await.unwrap();
        assert!(!dir.path().join("docs").exists());

        // Escapes, `.git` and the repository root are refused.
        assert!(write_file(&root, "../escape.txt", "x").await.is_err());
        assert!(write_file(&root, ".git/config", "x").await.is_err());
        assert!(read_file(&root, "../Cargo.toml").is_err());
        assert!(delete_path(&root, "").await.is_err());
        assert!(delete_path(&root, ".").await.is_err());

        // Binary content is reported and never round-tripped as text.
        fs::write(dir.path().join("logo.bin"), [0u8, 1, 2]).unwrap();
        let bin = read_file(&root, "logo.bin").unwrap();
        assert!(bin.binary);
        assert!(bin.text.is_empty());
    }

    #[tokio::test]
    async fn unstages_without_losing_the_file() {
        let dir = repo();
        let root = root(&dir);
        fs::write(dir.path().join("b.txt"), "x\n").unwrap();
        stage(&root, &["b.txt".to_string()]).await.unwrap();
        let st = unstage(&root, &["b.txt".to_string()]).await.unwrap();
        assert!(st.files.iter().any(|f| f.path == "b.txt" && f.untracked));
        assert!(dir.path().join("b.txt").exists());
    }

    #[test]
    fn redacts_credential_like_lines() {
        let out = redact_secrets("api_key = super-secret\nnormal line\n");
        assert!(!out.contains("super-secret"));
        assert!(out.contains("normal line"));
    }
}

mod clone {

    use super::super::*;
    use std::fs;

    fn sh(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn source_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        sh(dir.path(), &["init", "-b", "main"]);
        sh(dir.path(), &["config", "user.name", "Test"]);
        sh(dir.path(), &["config", "user.email", "test@example.com"]);
        fs::write(
            dir.path().join("a.txt"),
            "one
",
        )
        .unwrap();
        sh(dir.path(), &["add", "."]);
        sh(dir.path(), &["commit", "-m", "feat: first"]);
        dir
    }

    #[tokio::test]
    async fn clones_into_a_new_folder() {
        let src = source_repo();
        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("cloned");

        let st = clone_repo(src.path().to_str().unwrap(), dest.to_str().unwrap(), None)
            .await
            .unwrap();

        assert!(dest.join("a.txt").exists());
        assert_eq!(st.summary.name, "cloned");
        assert_eq!(st.commits.len(), 1);
    }

    #[tokio::test]
    async fn streams_clone_progress() {
        let src = source_repo();
        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("streamed");
        let lines: Arc<std::sync::Mutex<Vec<String>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink_lines = lines.clone();
        let sink: ProgressSink = Arc::new(move |line| {
            sink_lines.lock().unwrap().push(line);
        });

        clone_repo_stream(
            src.path().to_str().unwrap(),
            dest.to_str().unwrap(),
            None,
            None,
            sink,
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();

        let captured = lines.lock().unwrap().clone();
        assert!(
            captured
                .iter()
                .any(|l| l.to_lowercase().contains("cloning")),
            "expected a cloning line, got {:?}",
            captured
        );
    }

    #[tokio::test]
    async fn clones_a_specific_branch() {
        let src = source_repo();
        sh(src.path(), &["branch", "dev"]);
        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("dev-clone");

        let st = clone_repo_stream(
            src.path().to_str().unwrap(),
            dest.to_str().unwrap(),
            None,
            Some("dev".into()),
            Arc::new(|_| {}),
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();

        assert_eq!(st.summary.branch, "dev");
    }

    #[tokio::test]
    async fn lists_and_checks_out_remote_branches() {
        let src = source_repo();
        let bare = tempfile::tempdir().unwrap();
        sh(bare.path(), &["init", "--bare", "-b", "main"]);
        let bare_url = bare.path().to_str().unwrap().to_string();
        sh(src.path(), &["remote", "add", "origin", &bare_url]);
        sh(src.path(), &["push", "-q", "-u", "origin", "main"]);
        sh(src.path(), &["branch", "dev"]);
        sh(src.path(), &["push", "-q", "origin", "dev"]);

        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("remote-clone");
        let st = clone_repo(&bare_url, dest.to_str().unwrap(), None)
            .await
            .unwrap();
        let root = dest.to_str().unwrap().to_string();

        // A clone only creates the default branch locally.
        assert_eq!(st.branches.len(), 1);
        let dev = st
            .remote_branches
            .iter()
            .find(|b| b.branch == "dev")
            .expect("dev should be listed as a remote branch");
        assert_eq!(dev.remote, "origin");
        assert!(!dev.has_local);
        assert!(
            st.remote_branches.iter().all(|b| b.branch != "HEAD"),
            "origin/HEAD is a symbolic ref and must be skipped"
        );

        let st = checkout_remote_branch(&root, "origin", "dev")
            .await
            .unwrap();
        assert_eq!(st.summary.branch, "dev");
        assert_eq!(st.summary.upstream.as_deref(), Some("origin/dev"));
        assert!(
            st.remote_branches
                .iter()
                .find(|b| b.branch == "dev")
                .unwrap()
                .has_local
        );

        // Calling it again switches to the local branch instead of failing.
        let st = checkout_remote_branch(&root, "origin", "dev")
            .await
            .unwrap();
        assert_eq!(st.summary.branch, "dev");

        assert!(checkout_remote_branch(&root, "origin", "missing")
            .await
            .is_err());
        assert!(checkout_remote_branch(&root, "nope", "main").await.is_err());
    }

    #[tokio::test]
    async fn merges_renames_and_pushes_tags_and_branch_deletes() {
        let src = source_repo();
        let bare = tempfile::tempdir().unwrap();
        sh(bare.path(), &["init", "--bare", "-b", "main"]);
        let bare_url = bare.path().to_str().unwrap().to_string();
        sh(src.path(), &["remote", "add", "origin", &bare_url]);
        sh(src.path(), &["push", "-q", "-u", "origin", "main"]);

        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("work");
        clone_repo(&bare_url, dest.to_str().unwrap(), None)
            .await
            .unwrap();
        let root = dest.to_str().unwrap().to_string();
        // A merge commit needs a committer identity; CI has no global config.
        sh(Path::new(&root), &["config", "user.name", "Test"]);
        sh(
            Path::new(&root),
            &["config", "user.email", "test@example.com"],
        );

        // A feature branch with one commit, merged back with a merge commit.
        sh(Path::new(&root), &["switch", "-q", "-c", "feat/x"]);
        fs::write(Path::new(&root).join("b.txt"), "two\n").unwrap();
        sh(Path::new(&root), &["add", "."]);
        sh(Path::new(&root), &["commit", "-q", "-m", "feat: add b"]);
        sh(Path::new(&root), &["switch", "-q", "main"]);

        let merged = merge_branch(&root, "feat/x", true, None, false)
            .await
            .unwrap();
        assert!(!merged.deleted);
        let st = merged.state;
        assert_eq!(st.summary.branch, "main");
        assert!(Path::new(&root).join("b.txt").exists());
        // Initial commit, the feature commit, and the --no-ff merge commit.
        assert_eq!(st.commits.len(), 3);

        // Renaming keeps the branch and switches the HEAD when it is current.
        let st = rename_branch(&root, "feat/x", "feat/y").await.unwrap();
        assert!(st.branches.iter().any(|b| b.name == "feat/y"));
        assert!(!st.branches.iter().any(|b| b.name == "feat/x"));

        // Tags and remote branches travel through the remote.
        sh(Path::new(&root), &["tag", "v9.9.9"]);
        push_tag(&root, "origin", "v9.9.9").await.unwrap();
        sh(Path::new(&root), &["push", "-q", "origin", "feat/y"]);
        let st = delete_remote_branch(&root, "origin", "feat/y")
            .await
            .unwrap();
        assert!(!st.remote_branches.iter().any(|b| b.branch == "feat/y"));

        assert!(merge_branch(&root, "missing", false, None, false)
            .await
            .is_err());
        assert!(rename_branch(&root, "feat/y", "bad name").await.is_err());
        assert!(delete_remote_branch(&root, "nope", "feat/y").await.is_err());
    }

    #[tokio::test]
    async fn merge_conflicts_stay_open_until_resolved() {
        let src = source_repo();
        let root = src.path().to_str().unwrap().to_string();

        sh(src.path(), &["switch", "-q", "-c", "topic"]);
        fs::write(src.path().join("a.txt"), "theirs\n").unwrap();
        sh(src.path(), &["commit", "-q", "-am", "topic: change a"]);

        sh(src.path(), &["switch", "-q", "main"]);
        fs::write(src.path().join("a.txt"), "ours\n").unwrap();
        sh(src.path(), &["commit", "-q", "-am", "main: change a"]);

        let out = merge_branch(&root, "topic", false, None, true)
            .await
            .unwrap();
        assert_eq!(out.conflicts, 1);
        assert!(!out.deleted);
        assert!(out.state.summary.merging);
        assert!(out.state.summary.merge_message.is_some());
        assert!(src.path().join(".git/MERGE_HEAD").exists());

        // Take our whole file: resolved, but the merge is still open.
        let st = resolve_side(&root, "a.txt", "ours").await.unwrap();
        assert!(st.files.iter().all(|file| !file.conflicted));
        assert!(st.summary.merging);
        assert_eq!(
            fs::read_to_string(src.path().join("a.txt")).unwrap(),
            "ours\n"
        );

        // Abort restores the pre-merge state.
        let st = abort_merge(&root).await.unwrap();
        assert!(!st.summary.merging);
        assert!(!src.path().join(".git/MERGE_HEAD").exists());

        // Resolve the other way and let the normal commit finish the merge.
        let out = merge_branch(&root, "topic", false, None, false)
            .await
            .unwrap();
        assert_eq!(out.conflicts, 1);
        let st = resolve_side(&root, "a.txt", "theirs").await.unwrap();
        assert!(st
            .files
            .iter()
            .any(|file| file.path == "a.txt" && file.staged));
        let done = commit(&root, "Merge branch 'topic'", false, true)
            .await
            .unwrap();
        assert!(!done.state.summary.merging);
        assert_eq!(
            fs::read_to_string(src.path().join("a.txt")).unwrap(),
            "theirs\n"
        );

        assert!(resolve_side(&root, "a.txt", "ours").await.is_err());
        assert!(resolve_side(&root, "a.txt", "mine").await.is_err());
    }

    #[tokio::test]
    async fn merges_then_deletes_the_branch_when_asked() {
        let src = source_repo();
        sh(src.path(), &["switch", "-q", "-c", "topic"]);
        fs::write(src.path().join("b.txt"), "two\n").unwrap();
        sh(src.path(), &["add", "."]);
        sh(src.path(), &["commit", "-q", "-m", "feat: add b"]);
        sh(src.path(), &["switch", "-q", "main"]);

        let root = src.path().to_str().unwrap().to_string();
        let out = merge_branch(&root, "topic", true, None, true)
            .await
            .unwrap();
        assert!(out.deleted);
        assert!(!out.state.branches.iter().any(|b| b.name == "topic"));
        assert!(src.path().join("b.txt").exists());
    }

    #[tokio::test]
    async fn delete_branch_requires_force_when_unmerged() {
        let src = source_repo();
        let root = src.path().to_str().unwrap().to_string();
        sh(src.path(), &["switch", "-q", "-c", "topic"]);
        fs::write(src.path().join("b.txt"), "two\n").unwrap();
        sh(src.path(), &["add", "."]);
        sh(src.path(), &["commit", "-q", "-m", "feat: add b"]);
        sh(src.path(), &["switch", "-q", "main"]);

        let err = delete_branch(&root, "topic", false)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("not fully merged"), "unexpected: {err}");

        let st = delete_branch(&root, "topic", true).await.unwrap();
        assert!(!st.branches.iter().any(|branch| branch.name == "topic"));
    }

    #[tokio::test]
    async fn cancel_stops_the_clone_and_cleans_up() {
        let src = source_repo();
        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("cancelled");

        let err = clone_repo_stream(
            src.path().to_str().unwrap(),
            dest.to_str().unwrap(),
            None,
            None,
            Arc::new(|_| {}),
            Arc::new(AtomicBool::new(true)),
        )
        .await
        .unwrap_err()
        .to_string();

        assert!(err.contains("cancelled"), "unexpected: {err}");
        assert!(!dest.exists(), "partial clone directory should be removed");
    }

    #[tokio::test]
    async fn refuses_non_empty_destination() {
        let src = source_repo();
        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("taken");
        fs::create_dir(&dest).unwrap();
        fs::write(dest.join("x.txt"), "x").unwrap();

        let err = clone_repo(src.path().to_str().unwrap(), dest.to_str().unwrap(), None)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("not empty"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn refuses_command_transport_urls() {
        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("evil");
        let err = clone_repo("ext::sh -c 'echo pwned'", dest.to_str().unwrap(), None)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("not allowed"), "unexpected: {err}");
    }
}

#[cfg(test)]
mod tests_remote_branches {
    use super::*;
    use std::fs;

    fn sh(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[tokio::test]
    async fn lists_remote_heads() {
        let dir = tempfile::tempdir().unwrap();
        sh(dir.path(), &["init", "-b", "main"]);
        sh(dir.path(), &["config", "user.name", "Test"]);
        sh(dir.path(), &["config", "user.email", "test@example.com"]);
        fs::write(
            dir.path().join("a.txt"),
            "one
",
        )
        .unwrap();
        sh(dir.path(), &["add", "."]);
        sh(dir.path(), &["commit", "-m", "feat: first"]);
        sh(dir.path(), &["branch", "dev"]);
        sh(dir.path(), &["branch", "feat/ui"]);

        let branches = remote_branches(dir.path().to_str().unwrap()).await.unwrap();
        let names: Vec<&str> = branches.iter().map(|b| b.name.as_str()).collect();
        assert!(names.contains(&"main"), "got {names:?}");
        assert!(names.contains(&"dev"), "got {names:?}");
        assert!(names.contains(&"feat/ui"), "got {names:?}");
    }

    #[tokio::test]
    async fn rejects_command_transports() {
        assert!(remote_branches("ext::sh -c 'echo pwned'").await.is_err());
    }
}

#[cfg(test)]
mod tests_phase3 {
    use super::*;
    use std::fs;

    fn sh(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        sh(dir.path(), &["init", "-b", "main"]);
        sh(dir.path(), &["config", "user.name", "Test"]);
        sh(dir.path(), &["config", "user.email", "test@example.com"]);
        fs::write(
            dir.path().join("a.txt"),
            "one
",
        )
        .unwrap();
        sh(dir.path(), &["add", "."]);
        sh(dir.path(), &["commit", "-m", "feat: first"]);
        fs::write(
            dir.path().join("b.txt"),
            "bee
",
        )
        .unwrap();
        fs::write(
            dir.path().join("a.txt"),
            "one
two
",
        )
        .unwrap();
        sh(dir.path(), &["add", "."]);
        sh(
            dir.path(),
            &[
                "commit",
                "-m",
                "feat: second

body line",
            ],
        );
        dir
    }

    fn root(dir: &tempfile::TempDir) -> String {
        dir.path().to_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn commit_details_lists_files_and_body() {
        let dir = repo();
        let root = root(&dir);
        let head = run_ok(&root, &["rev-parse", "HEAD"])
            .await
            .unwrap()
            .trim()
            .to_string();
        let details = commit_details(&root, &head).await.unwrap();
        assert_eq!(details.subject, "feat: second");
        assert_eq!(details.body, "body line");
        assert_eq!(details.files.len(), 2);
        assert_eq!(details.additions, 2);
        assert_eq!(details.deletions, 0);
        assert_eq!(details.parents.len(), 1);
        assert!(!details.is_merge);
    }

    #[tokio::test]
    async fn commit_file_diff_returns_that_file_only() {
        let dir = repo();
        let root = root(&dir);
        let head = run_ok(&root, &["rev-parse", "HEAD"])
            .await
            .unwrap()
            .trim()
            .to_string();
        let diff = commit_file_diff(&root, &head, "a.txt").await.unwrap();
        assert!(diff.patch.contains("+two"));
        assert!(!diff.patch.contains("bee"), "must not include b.txt");
    }

    #[tokio::test]
    async fn root_commit_has_no_parent_and_works() {
        let dir = repo();
        let root = root(&dir);
        let first = run_ok(&root, &["rev-list", "--max-parents=0", "HEAD"])
            .await
            .unwrap();
        let details = commit_details(&root, first.trim()).await.unwrap();
        assert!(details.parents.is_empty());
        assert_eq!(details.files.len(), 1);
    }
}

#[cfg(test)]
mod tests_phase2 {
    use super::*;
    use std::fs;

    fn sh(dir: &Path, args: &[&str], name: &str) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", name)
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", name)
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        sh(dir.path(), &["init", "-b", "main"], "First");
        sh(dir.path(), &["config", "user.name", "First"], "First");
        sh(
            dir.path(),
            &["config", "user.email", "test@example.com"],
            "First",
        );
        fs::write(dir.path().join("a.txt"), "one\ntwo\n").unwrap();
        sh(dir.path(), &["add", "."], "First");
        sh(dir.path(), &["commit", "-m", "feat: first"], "First");
        fs::write(dir.path().join("a.txt"), "one\ntwo\nthree\n").unwrap();
        sh(dir.path(), &["add", "."], "Second");
        sh(dir.path(), &["commit", "-m", "feat: second"], "Second");
        dir
    }

    fn root(dir: &tempfile::TempDir) -> String {
        dir.path().to_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn blame_reports_the_author_of_each_line() {
        let dir = repo();
        let root = root(&dir);
        let result = blame(&root, "a.txt", None).await.unwrap();
        assert_eq!(result.lines.len(), 3);
        assert_eq!(result.lines[0].author, "First");
        assert_eq!(result.lines[2].author, "Second");
        assert_eq!(result.lines[2].content, "three");
        assert_eq!(result.lines[2].line_no, 3);
        assert!(result.lines[0].summary.contains("first"));
    }

    #[tokio::test]
    async fn blame_rejects_traversal_and_missing_files() {
        let dir = repo();
        let root = root(&dir);
        assert!(blame(&root, "../outside", None).await.is_err());
        assert!(blame(&root, "nope.txt", None).await.is_err());
    }

    #[test]
    fn parses_line_porcelain() {
        let sample = "aaaa000000000000000000000000000000000000 1 1 1\nauthor Layla\nauthor-time 1700000000\nsummary feat: x\n\thello\nbbbb111111111111111111111111111111111111 2 2 1\nauthor Omar\nauthor-time 1700000100\nsummary fix: y\n\tworld\n";
        let parsed = parse_blame(sample, "a.txt".into(), None);
        assert_eq!(parsed.lines.len(), 2);
        assert_eq!(parsed.lines[0].short_oid, "aaaa000");
        assert_eq!(parsed.lines[1].author, "Omar");
        assert_eq!(parsed.lines[1].content, "world");
    }
}

#[cfg(test)]
mod tests_phase1 {
    use super::*;
    use std::fs;

    fn sh(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn repo_with_commit() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        sh(dir.path(), &["init", "-b", "main"]);
        sh(dir.path(), &["config", "user.name", "Test"]);
        sh(dir.path(), &["config", "user.email", "test@example.com"]);
        fs::write(dir.path().join("a.txt"), "one\n").unwrap();
        sh(dir.path(), &["add", "."]);
        sh(dir.path(), &["commit", "-m", "feat: add a"]);
        dir
    }

    fn root(dir: &tempfile::TempDir) -> String {
        dir.path().to_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn discards_tracked_and_untracked_files() {
        let dir = repo_with_commit();
        let root = root(&dir);
        fs::write(dir.path().join("a.txt"), "changed\n").unwrap();
        fs::write(dir.path().join("scratch.txt"), "temp\n").unwrap();

        let st = discard(&root, &["a.txt".to_string(), "scratch.txt".to_string()])
            .await
            .unwrap();

        assert!(
            st.files.is_empty(),
            "worktree should be clean: {:?}",
            st.files
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("a.txt")).unwrap(),
            "one\n"
        );
        assert!(!dir.path().join("scratch.txt").exists());
    }

    #[tokio::test]
    async fn refuses_to_discard_outside_the_repository() {
        let dir = repo_with_commit();
        let root = root(&dir);
        let err = discard(&root, &["../outside.txt".to_string()])
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("unsafe path"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn stash_roundtrip() {
        let dir = repo_with_commit();
        let root = root(&dir);
        fs::write(dir.path().join("a.txt"), "changed\n").unwrap();
        fs::write(dir.path().join("new.txt"), "untracked\n").unwrap();

        let st = stash_push(&root, Some("work in progress".into()))
            .await
            .unwrap();
        assert!(st.files.is_empty());

        let list = stash_list(&root).await.unwrap();
        assert_eq!(list.len(), 1);
        assert!(list[0].message.contains("work in progress"));

        let st = stash_pop(&root, 0).await.unwrap();
        assert!(st.files.iter().any(|f| f.path == "a.txt"));
        assert!(st.files.iter().any(|f| f.path == "new.txt" && f.untracked));
        assert!(stash_list(&root).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn hunk_patch_stages_then_unstages() {
        let dir = repo_with_commit();
        let root = root(&dir);
        fs::write(dir.path().join("a.txt"), "two\n").unwrap();

        let unstaged = file_diff(&root, "a.txt", false).await.unwrap();
        assert!(unstaged.patch.contains("@@"));
        let st = apply_patch(&root, "a.txt", &unstaged.patch, false)
            .await
            .unwrap();
        let file = st.files.iter().find(|f| f.path == "a.txt").unwrap();
        assert!(file.staged && !file.unstaged);

        let staged = file_diff(&root, "a.txt", true).await.unwrap();
        let st = apply_patch(&root, "a.txt", &staged.patch, true)
            .await
            .unwrap();
        let file = st.files.iter().find(|f| f.path == "a.txt").unwrap();
        assert!(!file.staged && file.unstaged);
    }

    #[tokio::test]
    async fn rejects_a_patch_for_another_file() {
        let dir = repo_with_commit();
        let root = root(&dir);
        fs::write(dir.path().join("a.txt"), "two\n").unwrap();
        fs::write(dir.path().join("b.txt"), "bee\n").unwrap();
        sh(dir.path(), &["add", "b.txt"]);

        let diff = file_diff(&root, "b.txt", true).await.unwrap();
        let err = apply_patch(&root, "a.txt", &diff.patch, false)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("does not match"), "unexpected: {err}");
    }

    #[test]
    fn stash_refs_are_formatted() {
        assert_eq!(stash_ref(0), "stash@{0}");
        assert_eq!(stash_ref(12), "stash@{12}");
    }
}
