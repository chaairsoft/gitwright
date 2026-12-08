# Changelog

## Unreleased

**Setup and identity**

- System check in About: git and gh versions, the detected package manager and the exact
  install command for the platform, with a blocking screen when git is missing.
- A dismissible banner warns when the GitHub CLI is missing and copies the install command;
  local Git work is never blocked.
- Git identity dialog: name and email at the global or repository scope, plus a
  banner that warns before a commit fails for a missing identity. A commit or merge
  that git rejects for a missing identity now points to the dialog.
- The About report now includes the identity and package manager.

**Agent verification**

- Tests execute a real plan (branch, commit, noop) against a temporary repository, and
  check that a protected-branch commit is refused.
- `scripts/mock-llm.py` serves an OpenAI-compatible endpoint for testing the agent without
  a key or a model cost.
- `TESTING.md` is the manual checklist that gates the first public release.

## 0.1.0 — 2026-12-08

First public release.

**Agent**

- Plan and execute with a closed action schema and explicit approval.
- Explain/diagnose mode, multi-turn context, streamed answers and a stop button.
- AI commit messages, pull request descriptions and release notes.
- Repository conventions from `.gitwright/rules.md`.
- Append-only audit log for every write operation.

**Git**

- File and hunk staging, commit and amend, protected-branch guard.
- Branches: create, switch, rename, compare, remote checkout, confirmed force delete.
- Merges with an optional merge commit, branch cleanup and a three-pane conflict window.
- A rejected push becomes fetch → merge `origin/<branch>` → push.
- Tags, stash, remotes, fetch/pull/push, discard, undo via reflog.
- Initialize a repository in any folder.

**Files and editor**

- `.gitignore`-aware worktree browser with a show-ignored toggle.
- Create, rename and delete files and folders.
- CodeMirror editor: highlighting, search, ⌘S, 2 MB/binary limits, open externally.

**GitHub**

- Pull requests: list, details, checks, review, merge strategies, auto-merge, releases.
- Publish a repository (owner, name, description, public/private).
- Resolve pull request conflicts locally; draft detection with mark ready.
- Account, protocol and scope detection.

**Platform**

- English and Arabic UI with RTL, themes, accents and bundled OFL fonts.
- Live refresh through a debounced file watcher, plus refresh on window focus.
- List or tree view for changes, history with unpushed badges.
- Signed auto-update: daily check, background download with cache and cancel, system
  notification, restart.

**Known limitations**

- No rebase, reset, revert or force-push in the UI.
- Conflicts are resolved per conflict, not line by line.
- No worktrees, submodules or LFS management.
- GitHub only; no GitLab, Bitbucket or Gitea yet.
- No E2E suite and no Windows runtime testing.
