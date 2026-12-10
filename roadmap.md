# Roadmap

Every feature of Gitwright with its current status, updated for v0.2.0. For the
user-facing overview, see [README.md](README.md). Arabic version:
[roadmap-ar.md](roadmap-ar.md).

**Status**

- ✅ **Available now** — shipped and covered by tests where it matters
- 🚧 **Coming next** — designed and planned, not started or in progress
- 💤 **Later** — wanted, but after the next list

**Effort** for pending work: S (days), M (1–2 weeks), L (a month), XL (a project).

Limitations listed in the README that can be closed appear here as planned work. Inherent
constraints, such as repository hooks running normally, and cost-bound items, such as platform
code signing, stay in the README.

## Agent

| Feature | Status | Effort |
|---|---|---|
| Plan and execute with a closed action schema and explicit approval | ✅ | — |
| Explain/diagnose mode, multi-turn context, streamed answers and a stop button | ✅ | — |
| AI commit messages, PR descriptions and release notes | ✅ | — |
| Repository conventions from `.gitwright/rules.md` | ✅ | — |
| Append-only audit log for every write operation | ✅ | — |
| Optional "run approved checks after the plan" step | 🚧 | M |
| Prompt templates per task, and an in-app `.gitwright/rules.md` editor | 🚧 | S |
| GitHub context in Plan and Explain: permissions, branch protection and CI checks | ✅ | — |
| Optional toggle and short-lived cache for the GitHub context | ✅ | — |
| Explain a failed check from its output and annotations | 🚧 | M |
| Repository statistics in context: commits, branches, tags, stashes and working tree | ✅ | — |
| Per-repository conversation history with a clear action | ✅ | — |
| Dockable Agent side panel beside Changes and PRs, with a tab fallback on narrow screens | 🚧 | M |

## Git

| Feature | Status | Effort |
|---|---|---|
| File and hunk staging, commit/amend, protected-branch guard | ✅ | — |
| Branches: create, switch, rename, delete (with a confirmed force for unmerged), compare, check out remote branches | ✅ | — |
| Merge with an optional merge commit, branch cleanup, a three-pane conflict window, abort and completion | ✅ | — |
| A rejected push becomes fetch → merge `origin/<branch>` → push | ✅ | — |
| Remote-tracking base merges for pull-request conflicts, after a fetch and head sync | ✅ | — |
| Tags: create, list, delete, push one | ✅ | — |
| Stash: push (incl. untracked), list, apply, pop, drop | ✅ | — |
| Remotes: add, edit URL, remove, multiple remotes | ✅ | — |
| Fetch, pull, push, upstream setup, ahead/behind counts | ✅ | — |
| Discard changes, undo the last commit via reflog | ✅ | — |
| Initialize a repository in any folder | ✅ | — |
| Minimum Git version check at startup with a clear message | 🚧 | S |
| Selective stash (chosen files, or stash into a new branch) | 🚧 | S |
| Command history with one-click undo of the last write | 🚧 | M |
| Merge a remote-tracking branch (`origin/x`) from the UI | 🚧 | S |
| Revert a commit and soft/mixed reset, with confirmation | 🚧 | M |
| Non-interactive rebase onto the upstream branch, with abort | 🚧 | M |
| Push all tags, and an optional guard when merging into a protected branch | 🚧 | S |
| Force-push with explicit confirmation and a reflog recovery hint | 💤 | M |
| History pagination beyond the newest 60 commits | 🚧 | S |
| Interactive rebase (squash / fixup / reorder) | 💤 | L |
| Worktrees, submodule and LFS status | 💤 | L |
| Commit signing (GPG/SSH) and verification badges | 💤 | M |

## Files and editor

| Feature | Status | Effort |
|---|---|---|
| `.gitignore`-aware worktree tree, with a show-ignored toggle | ✅ | — |
| Create, rename and delete files and folders | ✅ | — |
| CodeMirror editor: highlighting, search, ⌘S, 2 MB/binary read-only limits | ✅ | — |
| Open the repository or a file in the default app | ✅ | — |
| Line-level three-way conflict editor with a base pane | 💤 | L |
| Language server support and inline diagnostics in the editor | 💤 | L |

## GitHub and review

| Feature | Status | Effort |
|---|---|---|
| PR list, details, checks and review state | ✅ | — |
| Approve / request changes / comment, edit, close/reopen, draft toggle | ✅ | — |
| Merge (squash / merge / rebase), auto-merge, delete the head branch | ✅ | — |
| Releases, with AI-drafted notes | ✅ | — |
| Release asset upload with progress and cancel | 🚧 | M |
| Branch protection and rulesets | 🚧 | M |
| Repository permissions (admin, maintain, push, triage, pull) | 🚧 | S |
| Branch protection summary from rulesets and classic protection | 🚧 | M |
| Check-run output, annotations and failed-step detail | 🚧 | M |
| Publish a repository (owner, name, description, public/private) | ✅ | — |
| Repository visibility badge (public, private, internal) in the header | ✅ | — |
| Resolve PR conflicts locally from the merge dialog | ✅ | — |
| Draft detection and "mark ready for review" | ✅ | — |
| Sign in with GitHub through the OAuth Device Flow; token in the OS keychain | ✅ | — |
| Account, token scopes, rate limits, reset time and low-quota warning | ✅ | — |
| Token-aware HTTPS clone, fetch, pull and push | ✅ | — |
| List pagination up to 1000 items (3000 pull request files) | ✅ | — |
| PR diffs, inline comments, threads and resolve | 🚧 | L |
| Re-run CI checks and show the full logs | 🚧 | S |
| Clear 403/404 handling when the token lacks actions or admin access | 🚧 | S |
| Read-only file viewer in commit and PR details, wired to blame and history | 🚧 | M |
| Fork-aware PR creation and checkout | 💤 | M |
| GitHub Enterprise and SSO-aware error handling | 💤 | M |
| GitLab merge requests, approvals and pipelines | 💤 | L |
| Bitbucket, Gitea and Azure DevOps providers | 💤 | L |

## GitHub Actions and workflows

| Feature | Status | Effort |
|---|---|---|
| List workflow runs with branch, status and actor filters | 🚧 | M |
| Jobs and steps with conclusions and durations | 🚧 | M |
| Failed annotations and check output inside the run view | 🚧 | S |
| Open a run or its logs on GitHub | 🚧 | S |
| Re-run failed jobs or the whole run | 🚧 | S |
| Cancel an in-progress run | 🚧 | S |
| Agent context: summarise failing jobs and annotations | 🚧 | M |
| Workflow dispatch with typed inputs and explicit confirmation | 💤 | M |
| Enable or disable a workflow | 💤 | S |
| Download run artifacts | 💤 | M |
| In-app log viewer with redaction and size limits | 💤 | L |
| Create or edit workflow files with a reviewable diff | 💤 | M |

## Diffs and inspection

| Feature | Status | Effort |
|---|---|---|
| Changes as a flat list or a collapsible tree, grouped by staged/unstaged | ✅ | — |
| Unified and split diffs, wrap, full screen, per-repository layout memory | ✅ | — |
| Commit details, blame, file history, history search, reflog viewer | ✅ | — |
| History marks commits that are not pushed yet | ✅ | — |
| Syntax highlighting, word-level diff and image diff | 🚧 | M |
| Line-level staging and an ignore-whitespace toggle | 🚧 | M |
| Incremental loading for very large diffs instead of fixed row limits | 💤 | M |
| Commit graph (DAG) and comparing any two commits or tags | 💤 | L |
| Global search across files, branches and tags | 💤 | M |

## Platform

| Feature | Status | Effort |
|---|---|---|
| English and Arabic UI with RTL, 7 accents, 4 neutrals, custom hex with WCAG check | ✅ | — |
| Bundled OFL fonts, reduce-motion switch | ✅ | — |
| Onboarding, shortcuts dialog, collapsible/resizable panels | ✅ | — |
| Keychain storage with `0600` fallback, Git status panel with a live `ls-remote` test | ✅ | — |
| Per-repository write mutex; fetch, pull, push and the model call can be stopped | ✅ | — |
| About tab with diagnostics, UI preferences reset | ✅ | — |
| Signed auto-update: daily check, background download with cache/cancel, notification and restart | ✅ | — |
| Full icon set (`.ico`, `.icns`, store assets), MIT license | ✅ | — |
| Typed Rust error codes translated in the UI | ✅ | — |
| File watcher that refreshes after external edits, commits and checkouts | ✅ | — |
| Window state persistence and command palette (`⌘K`) | 🚧 | S |
| Open in external editor at the selected line; desktop notifications; tray icon | 🚧 | M |
| Accessibility modes (high contrast, colour-blind, `forced-colors`), theme import/export | 🚧 | M |
| Font size/density and a live preview in Appearance | 🚧 | S |
| List virtualization and remote-branch pagination for very large repositories | 🚧 | M |
| Git detection at startup with a blocking install guide and per-platform commands | ✅ | — |
| Git identity editor (name, email) with a missing-identity banner | ✅ | — |
| Single-instance guard so two windows cannot share a repository | 🚧 | S |
| Multi-repository tabs and detached diff windows | 💤 | L |
| Provider presets that fill the base URL, including local Ollama and LM Studio | ✅ | — |
| Local endpoints without an API key | ✅ | — |
| Environment proxy support (`HTTP(S)_PROXY`, `NO_PROXY`) | ✅ | — |
| Fetch the model list from `GET /models` and pick an id | ✅ | — |
| Multiple saved provider profiles with separate keys | 🚧 | M |
| Per-repository Git credential and token selection | 💤 | L |
| Additional UI languages on top of English and Arabic | 💤 | M |
| Cost and rate limits with usage display | 💤 | M |

## Community

| Feature | Status | Effort |
|---|---|---|
| GitHub Discussions with a welcome guide and posting rules | ✅ | — |
| Discord community after 100–300 active users | 💤 | M |

## Quality and release

| Feature | Status | Effort |
|---|---|---|
| Frontend tests (Vitest) for translations, error mapping and preferences | ✅ | — |
| Agent tests that execute a real plan and honour the protected-branch guard | ✅ | — |
| CI: frontend build, Vitest, `cargo fmt --check` and `cargo test` on Ubuntu; clippy on demand | ✅ | — |
| Automatic update checks with release notes, progress and restart | ✅ | — |
| E2E tests via `tauri-driver` | 🚧 | M |
| Log levels and an exportable diagnostics bundle | 🚧 | S |
| Stronger secret redaction (entropy detection, file denylist) | 🚧 | M |
| Windows runtime testing (CRLF, long paths, `git.exe`) and a manual macOS pass | 🚧 | M |
| GitHub request retry/backoff and one network timeout policy | 🚧 | S |
| Pin Node and Rust toolchains | 🚧 | S |
| Issue and pull request templates | ✅ | — |
| Publish v0.2.0 | ✅ | — |
| Make the repository public so the updater can serve it | 🚧 | S |
| Sandboxed packaging (Flatpak/Snap) that still reaches git config, the SSH agent and the keychain | 💤 | L |
