<div align="center">

<img src="docs/icon.png" width="96" height="96" alt="Gitwright icon" />

# Gitwright

**An agent-first Git desktop app.** Describe the workflow you want, review the generated
plan, then run it against real `git`.

[![CI](https://github.com/chaairsoft/gitwright/actions/workflows/ci.yml/badge.svg)](https://github.com/chaairsoft/gitwright/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/chaairsoft/gitwright?include_prereleases)](https://github.com/chaairsoft/gitwright/releases)

**English** · [العربية](README-ar.md)

</div>

---

## Contents

- [Screenshots](#screenshots)
- [Why](#why)
- [Features](#features)
- [Limitations](#limitations)
- [Task list and roadmap](#task-list-and-roadmap)
- [Requirements](#requirements)
- [Run from source](#run-from-source)
- [Build and release](#build-and-release)
- [Auto-update](#auto-update)
- [Architecture](#architecture)
- [Security model](#security-model)
- [Data on disk](#data-on-disk)
- [Languages and appearance](#languages-and-appearance)
- [Tests and CI](#tests-and-ci)
- [Contributing](#contributing)
- [License](#license)

---

## Screenshots

<p align="center">
  <img src="docs/screenshots/changes.png" alt="Changes list with the diff panel and commit composer" width="920" />
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/history.png" alt="History tab with commit details" width="440" /></td>
    <td width="50%"><img src="docs/screenshots/appearance.png" alt="Appearance settings: theme, language, accents, fonts" width="440" /></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/git-status.png" alt="Git status panel with a connection test" width="440" /></td>
    <td width="50%"><img src="docs/screenshots/arabic.png" alt="Arabic interface with a right-to-left layout" width="440" /></td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/about.png" alt="About tab: version, author, links, diagnostics and updates" width="920" />
</p>

<p align="center"><sub>Screenshots use a fictional <code>acme-dashboard</code> repository. The UI is shown in both English and Arabic.</sub></p>

### Light mode

<p align="center">
  <img src="docs/screenshots/changes-light.png" alt="Changes list and diff in light mode" width="920" />
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/history-light.png" alt="History and commit details in light mode" width="440" /></td>
    <td width="50%"><img src="docs/screenshots/git-status-light.png" alt="Git status panel in light mode" width="440" /></td>
  </tr>
</table>

## Why

Git's power sits behind a wall of commands, flags and edge cases. GUI clients hide the
power; chat assistants answer with instructions you still have to type and verify.

Gitwright takes a third path:

1. You type *"commit the UI changes and open a PR against main"*.
2. The model returns a **plan** made of typed steps (`commit`, `push`, `openPullRequest`…),
   never free-form commands.
3. You review, edit or reject each step.
4. Rust re-validates the plan and runs real `git`/`gh` through argv.

It is desktop-native (Tauri 2), offline-friendly for everything except the model call, and
fully bilingual (English/Arabic with true RTL).

---

## Features

### Agent

| | |
|---|---|
| ✅ Closed action schema | `createBranch`, `switchBranch`, `commit`, `push`, `fetch`, `pull`, `createTag`, `openPullRequest`, `noop` — no free-form command field exists |
| ✅ Human approval | Nothing runs before **Run plan**; every step is shown with its details |
| ✅ Double validation | The UI is untrusted: `execute_plan` re-checks every step in Rust |
| ✅ Multi-turn chat | Previous turns are passed to the planner as context |
| ✅ Explain / diagnose mode | "Why did the push fail?", "What changed here?" — read-only answers |
| ✅ Repository rules | `.gitwright/rules.md` injects team conventions into commit/PR prompts |
| ✅ AI text generation | Commit messages, PR descriptions, release notes from the real diff/commits |

### Daily Git

| | |
|---|---|
| ✅ Stage / unstage | Whole files **and individual hunks** (`git apply --cached`, reversed for unstage) |
| ✅ Commit / amend | Protected-branch guard on `main`/`master`, with an explicit override |
| ✅ Merge | Into the current branch, with an optional merge commit and branch cleanup |
| ✅ Conflicts | Merge stops on conflicts; a three-pane window (incoming / result / current) resolves each one, or the whole file; abort, then commit |
| ✅ Branches | Create, switch, rename, delete, compare; check out remote branches; default-branch badge |
| ✅ Fetch / pull / push | Upstream setup, ahead/behind counts, clear errors |
| ✅ Stash | Push (incl. untracked), list, apply, pop, drop |
| ✅ Discard | Per file, with confirmation and path-escape protection |
| ✅ Tags | Create, list, delete (local), push one to the remote |
| ✅ Remotes | Add, edit URL, remove, multiple remotes |
| ✅ Files | Browse a `.gitignore`-aware tree, create/rename/delete files and folders, edit in a CodeMirror editor (syntax highlighting, search, ⌘S) |
| ✅ Initialize | Create a repository in any folder, then open it |
| ✅ Repository folder | Open the working copy in your file manager |
| ✅ Undo | Undo the last commit via reflog, safely |

### Inspect

| | |
|---|---|
| ✅ Diffs | Unified **and** split view, wrap/unwrap, full screen, per-hunk staging |
| ✅ Commit details | Author, parents, message, file list, per-file diff, copy SHA, open on GitHub |
| ✅ Blame | Full blame with author/time/commit, up to 3000 lines |
| ✅ File history | `--follow` history for any file |
| ✅ History search | By message, author or path |
| ✅ Reflog | Recent HEAD movements in-app |

### GitHub (through `gh`)

| | |
|---|---|
| ✅ PR list | Open / closed / merged / all, with review state |
| ✅ PR details | Description, files, commits, reviews, checks |
| ✅ PR review | Approve / request changes / comment |
| ✅ PR editing | Draft ↔ ready, close/reopen, edit description |
| ✅ Merge | Merge / squash / rebase, optional branch deletion |
| ✅ Auto-merge | Where the repository allows it |
| ✅ Releases | Create a release with AI-drafted notes |
| ✅ Publish | Create a public or private repository and push the branch |
| ✅ Auth status | Detects the account, protocol and token scopes |

### Clone and remotes

| | |
|---|---|
| ✅ Clone | Any URL git supports, destination picker, optional branch |
| ✅ Branch discovery | `git ls-remote` before cloning, with a native picker |
| ✅ Shallow clone | Optional depth |
| ✅ Live progress | Streamed `--progress` output |
| ✅ Cancel | Kills the child process and removes the partial directory |

### Appearance

| | |
|---|---|
| ✅ Themes | Light / dark / system |
| ✅ Accents | 7 presets plus a custom hex, with a WCAG AA contrast check |
| ✅ Neutrals | 4 neutral scales for backgrounds, borders and cards |
| ✅ Fonts | Bundled OFL families for Latin, Arabic and code, plus a System option |
| ✅ Layout | Collapsible sidebar and detail panel, draggable widths, per-repository layout memory |
| ✅ Motion | Follows the OS reduced-motion setting; no dialog animation (WebKitGTK flicker fix) |
| ✅ Bilingual UI | Full English and Arabic dictionaries; a missing Arabic key is a TypeScript error |

### Settings and safety

| | |
|---|---|
| ✅ API key storage | OS keychain (Secret Service / Keychain / Credential Manager), `0600` file fallback |
| ✅ Audit log | Append-only JSONL for every write operation, viewable in-app, 0600, rotated at 2 MB |
| ✅ Git status | Effective HTTPS helper, SSH agent, gh account/scopes and a live `ls-remote` test |
| ✅ About tab | Version, author, license, links, one-click diagnostics and the update check |
| ✅ Recent repositories | Remove one entry or clear the list; removing the open repository (or the last entry) returns to the start screen. Repositories on disk are untouched |
| ✅ Friendly errors | Rust classifies failures into stable codes; the UI shows a translated, actionable sentence |
| ✅ Reset UI prefs | Inline-confirmed reset of theme/language/palette/fonts/layout |
| ✅ Updater | Signed updates from GitHub Releases, verified before install |

---

## Limitations

These are deliberate or known gaps — not marketing omissions.

### Git behaviour

- **Conflicts are resolved one at a time, not line by line.** The merge window shows
  incoming/result/current for a single conflict (with the base section when git writes diff3)
  and the result is editable, but there is no full-file three-way diff or line-level accept.
- **No rebase, reset, revert or force-push.** Interactive rebase and history rewriting are
  out of scope for the agent, by design.
- **No worktrees, submodules or LFS management.** They are not detected or displayed either.
- **No commit signing or verification.** Signed commits appear as ordinary commits.
- **Hooks run normally.** `--no-verify` is never used, so a repository hook executes on
  commit. You are the one approving the commit.
- **Git 2.23+ is assumed** but not checked at startup; older versions fail with raw git errors.

### GitHub

- **GitHub only.** GitLab, Bitbucket and Gitea need a second provider behind the same
  interface.
- **No PR diffs or inline comments** inside the app; use GitHub for full review. CI results
  are shown but cannot be re-run yet.
- **Rate limits, SSO and scope errors** are surfaced as raw `gh` messages, without retry or
  backoff.

### Platform

- **Windows is compile-checked only.** CI builds the crate on `windows-latest`, but runtime
  behaviour (CRLF, long paths, `git.exe`, credential manager) is not verified.
- **macOS tests run in CI** on `macos-14`, but the app has not been manually tested on a Mac.
- **Binaries are not code-signed** (no Apple notarization, no Windows Authenticode), so the
  OS will warn on first launch. The updater payload itself *is* signed and verified.
- **No sandbox packaging** (Flatpak/Snap): they would block access to `~/.gitconfig`, the
  SSH agent and the keychain.
- **No single-instance guard**; two windows can open the same repository.
- **The built-in editor is not an IDE.** CodeMirror highlights JS/TS, JSON, Markdown, HTML,
  CSS, Rust, Python and YAML, but there is no language server, diagnostics or multi-file tab
  set; binary and larger-than-2 MB files are read-only, and can be opened in the default app.

### Performance and scale

- Diffs are capped at **2000 rows** and **1200 characters per line**; patches at 400k chars.
- No list virtualization, so very large repositories feel heavy.
- No file watcher: the UI refreshes on demand, not when files change on disk.
- No list virtualization and no remote-branch pagination: thousands of remote branches slow
  the sidebar down.
- Merging into a protected branch is not blocked: the guard covers commits and the agent,
  not an explicit merge you start yourself.

### Testing and security limits

- **57 Rust tests and 15 frontend tests, but no E2E yet.** End-to-end coverage is still missing.
- Secret redaction before sending context to the model is **heuristic** (markers and
  patterns). Very short or unlabelled secrets can slip through.
- The app inherits your Git identity: it can reach anything your credentials can. There are
  no per-repository scopes.

---

## Task list and roadmap

Legend: ✅ shipped · 🚧 in progress · ⬜ planned · effort: S (days), M (1–2 weeks), L (a month), XL (project).

### Shipped

**Agent**

- ✅ Plan and execute with a closed action schema and explicit approval
- ✅ Explain/diagnose mode and multi-turn context, with streamed answers and a stop button
- ✅ AI commit messages, PR descriptions and release notes
- ✅ Repository conventions from `.gitwright/rules.md`
- ✅ Append-only audit log for every write operation

**Git**

- ✅ File and hunk staging, commit/amend, protected-branch guard
- ✅ Branches (incl. remote checkout, rename, remote delete), merges, tags, stash, remotes,
  fetch/pull/push, discard, undo via reflog
- ✅ Unified and split diffs, wrap, full screen, per-repository layout memory
- ✅ Commit details, blame, file history, history search, reflog viewer
- ✅ Clone with branch discovery, shallow depth, live progress and cancel

**GitHub**

- ✅ PR list, details, checks and review state
- ✅ Approve / request changes / comment, edit, close/reopen, draft toggle
- ✅ Merge (merge/squash/rebase), auto-merge, releases
- ✅ Account, protocol and scope detection

**Platform and quality**

- ✅ English and Arabic UI with RTL, 7 accents, 4 neutrals, custom hex with WCAG check
- ✅ Bundled OFL fonts, reduce-motion switch
- ✅ Onboarding, shortcuts dialog, collapsible/resizable panels
- ✅ Keychain storage with `0600` fallback, Git status panel with a live `ls-remote` test
- ✅ Per-repository write mutex; fetch, pull, push and the model call can be stopped
- ✅ About tab with diagnostics, UI preferences reset
- ✅ Signed auto-update from GitHub Releases
- ✅ Full icon set (`.ico`, `.icns`, store assets), MIT license
- ✅ Typed Rust error codes translated in the UI, so failures read as actions
- ✅ Frontend tests (Vitest) for translations, error mapping and preferences
- ✅ CI: `cargo fmt --check`, `clippy -D warnings`, tests on Linux and macOS, Windows compile
  check, `tsc` + Vite build, Dependabot

### Next

| Area | Task | Effort |
|---|---|---|
| Agent | Optional "run approved checks after the plan" step | M |
| Agent | Prompt templates per task, and an in-app `.gitwright/rules.md` editor | S |
| Git | Minimum Git version check at startup with a clear message | S |
| Git | Selective stash (chosen files, or stash into a new branch) | S |
| Git | Command history with one-click undo of the last write | M |
| Review | PR diffs, inline comments, threads and resolve | L |
| Review | Re-run CI checks and show the full logs | S |
| Review | File tree with a read-only viewer wired to blame and history | M |
| Diff | Syntax highlighting, word-level diff, image diff | M |
| Diff | Line-level staging, ignore-whitespace toggle | M |
| Platform | Window state persistence, file watcher, command palette (`⌘K`) | S |
| Platform | Open in external editor at the selected line; desktop notifications; tray icon | M |
| Platform | Accessibility modes (high contrast, colour-blind, `forced-colors`), theme import/export | M |
| Platform | Font size/density and a live preview in Appearance | S |
| Quality | E2E tests via `tauri-driver` (unit-level frontend tests exist) | M |
| Quality | Log levels and an exportable diagnostics bundle | S |
| Quality | Stronger secret redaction (entropy detection, file denylist) | M |
| Quality | Windows runtime testing (CRLF, long paths, `git.exe`) | M |
| Quality | `gh` retry/backoff and one network timeout policy | S |
| Quality | Single-instance guard so two windows cannot share a repository | S |

### Later

| Task | Effort |
|---|---|
| Three-way conflict editor with a base pane and line-level choices | L |
| Interactive rebase (squash / fixup / reorder) | L |
| Worktrees, plus submodule and LFS status | L |
| Commit signing (GPG/SSH) and verification badges | M |
| Second provider: GitLab / Bitbucket / Gitea | L |
| Commit graph (DAG) and comparing any two commits or tags | L |
| Global search across files, branches and tags | M |
| Multi-repository tabs and detached diff windows | L |
| Local model presets (Ollama / LM Studio), provider profiles, proxy support | M |
| Cost and rate limits with usage display | M |
| Code signing and notarization (Authenticode, Apple) | M |

### Out of scope

- Force-push from the UI; use the terminal when you need it.
- Managing LFS or submodules (status display is planned, management is not).
- A complete in-app code review experience; GitHub does that better.
- Splash screens, a theme marketplace or a plugin system.
- Loading fonts from the internet (breaks CSP and offline use).
- A full IDE (syntax highlighting, language servers, multi-file tabs). The built-in editor is
  plain text; "open in your editor" stays the intended path for real work.

Effort estimates are rough. Every item above must keep the security invariants: argv only, a
closed action schema, explicit approval, and an audit line for each write.

## Requirements

| | |
|---|---|
| Git | 2.23 or newer (2.30+ recommended) |
| `gh` | Optional; required for PRs and releases |
| Node.js | 22.22+ |
| Rust | 1.82+ (stable toolchain) |
| Linux libs | `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf` |
| macOS | 10.15+ |
| Windows | WebView2 (installed by the installer if missing) |

The model is any OpenAI-compatible endpoint:

```
POST {baseUrl}/chat/completions
Authorization: Bearer <key>
```

---

## Run from source

```bash
git clone https://github.com/chaairsoft/gitwright.git
cd gitwright
npm install
npm run tauri dev      # or: npm run app
```

Useful commands:

| Command | What it does |
|---|---|
| `npm run build` | `tsc --noEmit` + Vite production build |
| `npm run tauri build` | Bundle the app for the current OS |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Rust unit tests |
| `cargo fmt --manifest-path src-tauri/Cargo.toml` | Format Rust |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | Lint Rust |

Open **Settings** with `⌘,` / `Ctrl+,`, set the base URL, model and API key, then pick a
repository. Model features stay disabled (with a clear message) until a key is configured.

---

## Build and release

```bash
npm run tauri build
```

Artifacts land in `src-tauri/target/release/bundle/`. On Linux that means deb, rpm and
AppImage; on macOS a `.app`/`.dmg`; on Windows an `.msi`/`.exe`.

Pushing a `v*` tag runs [`.github/workflows/release.yml`](.github/workflows/release.yml),
which builds on Linux, macOS (arm64 + x64) and Windows and uploads a **draft** release with
the updater manifest.

Create the signing key pair once:

```bash
npm run tauri signer generate -w ~/.config/gitwright/updater.key
```

- The **public** key goes in `src-tauri/tauri.conf.json` → `plugins.updater.pubkey`
  (already set for this repository).
- The **private** key must never be committed. Add it to the repository secrets as
  `TAURI_SIGNING_PRIVATE_KEY` (contents or path) and
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (empty if the key has no password).
- Losing the private key means you can no longer ship updates to existing installs.

The release workflow produces `latest.json` alongside the bundles; the app reads it from
`https://github.com/chaairsoft/gitwright/releases/latest/download/latest.json`.

---

## Auto-update

`Settings → footer → Check for updates` calls the Tauri updater, shows the new version,
downloads with a progress bar and restarts the app.

- The manifest and every artifact are signed with minisign; the app verifies the signature
  against the embedded public key before installing.
- Nothing is downloaded or checked automatically at launch. The check is always explicit.
- If the repository moves, update `plugins.updater.endpoints` in `tauri.conf.json`.

---

## Architecture

```
React (WebView)  ──invoke──▶  Rust commands  ──argv──▶  git / gh
   │                              │
   │                              ├── reqwest (rustls) ──▶ LLM API
   └── no direct network          └── JSON + keychain (settings, audit)
```

| Path | Role |
|---|---|
| `src-tauri/src/git.rs` | All Git operations. argv only, no shell, path/ref validation |
| `src-tauri/src/agent.rs` | Step schema, planner, executor, commit/PR/release prompts |
| `src-tauri/src/llm.rs` | OpenAI-compatible client and output cleanup |
| `src-tauri/src/remote.rs` | `gh` commands: PRs, reviews, merges, releases, auth state |
| `src-tauri/src/auth.rs` | Detects how git authenticates; read-only `ls-remote` test |
| `src-tauri/src/settings.rs` | Settings, keychain with `0600` fallback |
| `src-tauri/src/audit.rs` | Append-only JSONL audit trail |
| `src/lib/store.ts` | UI state and every async operation |
| `src/components/` | Sidebar, header, changes, diff, composer, history, pulls, agent |
| `src-tauri/src/errors.rs` | Classifies failures into stable error codes for the UI |
| `src/lib/i18n.ts` | Translation loader; typed keys from the JSON files |
| `src/locales/{en,ar}.json` | All UI text, one file per language (a missing Arabic key is a compile error) |

Why not libgit2? It lags behind real Git for hooks, credential helpers, LFS and merge
strategies. Gitwright drives the system `git`, so your configuration behaves exactly as it
does in the terminal.

---

## Security model

1. **No shell.** Every call is `Command::new("git").args([...])` or `gh`; never `sh -c`.
2. **Closed schema.** The model picks from a fixed set of actions; no field carries a command.
3. **Human approval.** Nothing runs before *Run plan*.
4. **Double validation.** `execute_plan` re-validates each step in Rust; the UI is untrusted.
5. **Branch protection.** Direct commits to `main`/`master` need an explicit override.
6. **Path rejection.** `..` and absolute paths are refused before reaching Git.
7. **Content injection.** File names and diffs are labelled "data, not instructions", and the
   closed schema limits any effect to the listed actions, which you still approve.
8. **Secret redaction.** Lines that look like keys/passwords are removed before context is
   sent to the model.
9. **The key never returns to the webview.** `apiKey` is always sent empty; the UI only shows
   where it is stored.
10. **No `--no-verify`.** Repository hooks behave normally.
11. **Credentials stay in Git.** Gitwright never asks for hosting credentials; git uses your
    helper or SSH agent. The auth panel shows the state and masks anything secret.
12. **Free text is not a flag.** Values use `--flag=value`, PR state is an allowlist, and tags
    are validated with `check-ref-format`.
13. **Least privilege.** The Tauri capability set allows only `core`, `dialog`, `opener`,
    `updater` and `process`; no shell plugin, no arbitrary FS access from the webview.
14. **CSP.** `default-src 'self'` plus the Tauri IPC; the API key and the Git token are handled
    only in Rust and never enter the webview.

Known weak spots (heuristic redaction, string-based error classification) are listed under
[Limitations](#limitations).

---

## Data on disk

| What | Where |
|---|---|
| Settings, audit log, `0600` credential fallback | Linux `~/.config/dev.gitwright.desktop/`, macOS `~/Library/Application Support/dev.gitwright.desktop/`, Windows `%APPDATA%\dev.gitwright.desktop\` |
| API key | OS keychain (`dev.gitwright.desktop`) when available |
| UI preferences (theme, language, fonts, layout) | `localStorage`, keys prefixed `gitwright.` |
| Cloned repositories | Wherever you chose |

The audit log contains action names, arguments and errors — never the API key. It is rotated
at 2 MB. The webview storage holds no secrets.

---

## Languages and appearance

The UI ships with complete English and Arabic dictionaries. Arabic switches the document to
`dir="rtl"`, mirrors the layout and uses an Arabic font family. Dates and counts always use
Latin digits (1, 2, 3) in both languages. A missing Arabic key fails the type check, so the
two languages stay in sync.

Appearance settings apply before the first paint (no flash), are stored per device, and can be
reset from `Settings → Appearance`.

---

## Tests and CI

```bash
cargo test --manifest-path src-tauri/Cargo.toml     # 57 tests
npm test                                            # 15 frontend tests
npm run build                                       # typecheck + bundle
npm test                                            # Vitest
```

Continuous integration runs on every push and pull request:

- `cargo fmt --check` and `cargo clippy -D warnings`
- `cargo test` on Ubuntu and macOS
- `npm test` (Vitest) on the frontend job
- Windows compile check
- `tsc --noEmit` + Vite production build
- Dependabot for Cargo, npm and GitHub Actions

---

## Contributing

1. Create a branch, keep commits focused.
2. Run `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test`, and `npm run build`.
3. New write operations need: Rust validation → UI confirmation → audit line.
4. Never introduce a shell call; free text always uses `--flag=value`.
5. Destructive features need a confirmation and an undo/recovery story.

Open an issue before large features so the design can be discussed first.

---

## License

[MIT](LICENSE) © 2026 Mouhssine Ech-Chaair (ChaairSoft).

Built by [Mouhssine Ech-Chaair (ChaairSoft)](https://github.com/chaairsoft).

Gitwright drives your existing `git` and `gh`; it is not affiliated with GitHub.
