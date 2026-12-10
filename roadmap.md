# Roadmap

Every feature of Gitwright with its current status, updated for v0.2.0. For the
user-facing overview, see [README.md](README.md). Arabic version:
[roadmap-ar.md](roadmap-ar.md).

**Status**

- ✅ **Available now** — shipped and covered by tests where it matters
- 🚧 **Coming next** — designed and planned, not started or in progress
- 💤 **Later** — wanted, but after the next list

Effort estimates are not published; they change and are not release commitments.

Limitations listed in the README that can be closed appear here as planned work. Inherent
constraints, such as repository hooks running normally, and cost-bound items, such as platform
code signing, stay in the README.

## Agent

| Feature | Status |
| --- | --- |
| Plan and run actions with explicit approval; the Agent can only use a fixed set of actions | ✅ |
| Explain/diagnose mode, multi-turn context, streamed answers and a stop button | ✅ |
| AI commit messages, PR descriptions and release notes | ✅ |
| Repository conventions from `.gitwright/rules.md` | ✅ |
| Append-only audit log for every write operation | ✅ |
| Optional "run approved checks after the plan" step | 🚧 |
| Prompt templates per task, and an in-app `.gitwright/rules.md` editor | 🚧 |
| GitHub context in Plan and Explain: permissions, branch protection and CI checks | ✅ |
| Optional toggle and short-lived cache for the GitHub context | ✅ |
| Explain a failed check from its output and annotations | 🚧 |
| Repository statistics in context: commits, branches, tags, stashes and working tree | ✅ |
| Per-repository conversation history with a clear action | ✅ |
| Dockable Agent side panel beside Changes and PRs, with a tab fallback on narrow screens | 🚧 |

## Git

| Feature | Status |
| --- | --- |
| Stage whole files or parts of a file; commit/amend; protected-branch guard | ✅ |
| Branches: create, switch, rename, delete (with a confirmed force for unmerged), compare, check out remote branches | ✅ |
| Merge with an optional merge commit, branch cleanup, a three-pane conflict window, abort and completion | ✅ |
| A rejected push can be fetched, merged and pushed again | ✅ |
| Resolve pull-request conflicts locally after fetching the base branch | ✅ |
| Tags: create, list, delete, push one, see remote status, and open the attached release | ✅ |
| Stash: push (incl. untracked), list, apply, pop, drop | ✅ |
| Remotes: add, edit URL, remove, multiple remotes | ✅ |
| Fetch, pull, push, upstream setup, ahead/behind counts | ✅ |
| Discard changes, undo the last commit via reflog | ✅ |
| Initialize a repository in any folder | ✅ |
| Minimum Git version check at startup with a clear message | 🚧 |
| Selective stash (chosen files, or stash into a new branch) | 🚧 |
| Command history with one-click undo of the last write | 🚧 |
| Merge a remote-tracking branch (`origin/x`) from the UI | 🚧 |
| Revert a commit and soft/mixed reset, with confirmation | 🚧 |
| Non-interactive rebase onto the upstream branch, with abort | 🚧 |
| Push all tags, and an optional guard when merging into a protected branch | 🚧 |
| Force-push with explicit confirmation and a reflog recovery hint | 💤 |
| History pagination beyond the newest 60 commits | 🚧 |
| Interactive rebase (squash / fixup / reorder) | 💤 |
| Worktrees, submodule and LFS status | 💤 |
| Commit signing (GPG/SSH) and verification badges | 💤 |

## Files and editor

| Feature | Status |
| --- | --- |
| File tree that respects `.gitignore`, with a show-ignored toggle | ✅ |
| Create, rename and delete files and folders | ✅ |
| Built-in editor: highlighting, search, ⌘S, 2 MB/binary read-only limits | ✅ |
| Open the repository or a file in the default app | ✅ |
| Line-level three-way conflict editor with a base pane | 💤 |
| Language server support and inline diagnostics in the editor | 💤 |

## GitHub and review

| Feature | Status |
| --- | --- |
| PR list, details, checks and review state | ✅ |
| Approve / request changes / comment, edit, close/reopen, draft toggle | ✅ |
| Merge (squash / merge / rebase), auto-merge, delete the head branch | ✅ |
| Releases, with AI-drafted notes | ✅ |
| Release details from a tag, with notes and asset links | ✅ |
| Download release assets inside the app with progress and cancel | 🚧 |
| Release asset upload with progress and cancel | 🚧 |
| Branch protection and rulesets | 🚧 |
| Repository permissions (admin, maintain, push, triage, pull) | 🚧 |
| Branch protection summary from rulesets and classic protection | 🚧 |
| Check-run output, annotations and failed-step detail | 🚧 |
| Publish a repository (owner, name, description, public/private) | ✅ |
| Repository visibility badge (public, private, internal) in the header | ✅ |
| Resolve PR conflicts locally from the merge dialog | ✅ |
| Draft detection and "mark ready for review" | ✅ |
| Sign in with GitHub; token in the OS keychain | ✅ |
| Account, token permissions, rate limits, reset time and low-quota warning | ✅ |
| Token-aware HTTPS clone, fetch, pull and push | ✅ |
| List pagination up to 1000 items (3000 pull request files) | ✅ |
| PR diffs, inline comments, threads and resolve | 🚧 |
| Re-run CI checks and show the full logs | 🚧 |
| Clear messages when the token lacks Actions or admin access | 🚧 |
| Read-only file viewer in commit and PR details, wired to blame and history | 🚧 |
| Fork-aware PR creation and checkout | 💤 |
| GitHub Enterprise and SSO-aware error handling | 💤 |
| GitLab merge requests, approvals and pipelines | 💤 |
| Bitbucket, Gitea and Azure DevOps providers | 💤 |

## GitHub Actions and workflows

| Feature | Status |
| --- | --- |
| List workflow runs with branch, status and actor filters | 🚧 |
| Jobs and steps with conclusions and durations | 🚧 |
| Failed annotations and check output inside the run view | 🚧 |
| Open a run or its logs on GitHub | 🚧 |
| Re-run failed jobs or the whole run | 🚧 |
| Cancel an in-progress run | 🚧 |
| Agent context: summarise failing jobs and annotations | 🚧 |
| Workflow dispatch with typed inputs and explicit confirmation | 💤 |
| Enable or disable a workflow | 💤 |
| Download run artifacts | 💤 |
| In-app log viewer with redaction and size limits | 💤 |
| Create or edit workflow files with a reviewable diff | 💤 |

## Diffs and inspection

| Feature | Status |
| --- | --- |
| Changes as a flat list or a collapsible tree, grouped by staged/unstaged | ✅ |
| Unified and split diffs, wrap, full screen, per-repository layout memory | ✅ |
| Commit details, blame, file history, history search, reflog viewer | ✅ |
| History marks commits that are not pushed yet | ✅ |
| Syntax highlighting, word-level diff and image diff | 🚧 |
| Line-level staging and an ignore-whitespace toggle | 🚧 |
| Incremental loading for very large diffs instead of fixed row limits | 💤 |
| Commit graph and comparing any two commits or tags | 💤 |
| Global search across files, branches and tags | 💤 |

## Platform

| Feature | Status |
| --- | --- |
| English and Arabic UI with RTL, 7 accents, 4 neutrals, custom hex with WCAG check | ✅ |
| Bundled open-source fonts, reduce-motion switch | ✅ |
| Onboarding, shortcuts dialog, collapsible/resizable panels | ✅ |
| Keychain storage with a private local-file fallback, and a Git status panel with a live connection test | ✅ |
| Writes are serialized per repository; fetch, pull, push and the model call can be stopped | ✅ |
| About tab with diagnostics, UI preferences reset | ✅ |
| Signed auto-update: daily check, background download with cache/cancel, notification and restart | ✅ |
| Full icon set (`.ico`, `.icns`, store assets), MIT license | ✅ |
| Clear translated error messages | ✅ |
| File watcher that refreshes after external edits, commits and checkouts | ✅ |
| Window state persistence and command palette (`⌘K`) | 🚧 |
| Open in external editor at the selected line; desktop notifications; tray icon | 🚧 |
| Accessibility modes (high contrast, colour-blind, `forced-colors`), theme import/export | 🚧 |
| Font size/density and a live preview in Appearance | 🚧 |
| List virtualization and remote-branch pagination for very large repositories | 🚧 |
| Git detection at startup with a blocking install guide and per-platform commands | ✅ |
| Git identity editor (name, email) with a missing-identity banner | ✅ |
| Single-instance guard so two windows cannot share a repository | 🚧 |
| Multi-repository tabs and detached diff windows | 💤 |
| Provider presets that fill the base URL, including local Ollama and LM Studio | ✅ |
| Local endpoints without an API key | ✅ |
| Environment proxy support (`HTTP(S)_PROXY`, `NO_PROXY`) | ✅ |
| Fetch the model list from `GET /models` and pick an id | ✅ |
| Multiple saved provider profiles with separate keys | 🚧 |
| Per-repository Git credential and token selection | 💤 |
| Additional UI languages on top of English and Arabic | 💤 |
| Cost and rate limits with usage display | 💤 |

## Community

| Feature | Status |
| --- | --- |
| GitHub Discussions with a welcome guide and posting rules | ✅ |
| Discord community after 100–300 active users | 💤 |

## Quality and release

| Feature | Status |
| --- | --- |
| Frontend tests (Vitest) for translations, error mapping and preferences | ✅ |
| Agent tests that execute a real plan and honour the protected-branch guard | ✅ |
| CI: frontend build, Vitest, `cargo fmt --check` and `cargo test` on Ubuntu; clippy on demand | ✅ |
| Automatic update checks with release notes, progress and restart | ✅ |
| E2E tests via `tauri-driver` | 🚧 |
| Log levels and an exportable diagnostics bundle | 🚧 |
| Stronger secret redaction (entropy detection, file denylist) | 🚧 |
| Windows runtime testing (CRLF, long paths, `git.exe`) and a manual macOS pass | 🚧 |
| GitHub request retry/backoff and one network timeout policy | 🚧 |
| Pin Node and Rust toolchains | 🚧 |
| Issue and pull request templates | ✅ |
| Publish v0.2.0 | ✅ |
| Make the repository public so the updater can serve it | 🚧 |
| Sandboxed packaging (Flatpak/Snap) that still reaches git config, the SSH agent and the keychain | 💤 |
