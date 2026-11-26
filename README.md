<div align="center">

# Gitwright

**An agent-first Git desktop app.** Describe the workflow you want, review the generated
plan, then run it against real `git`.

[![CI](https://github.com/chaairsoft/gitwright/actions/workflows/ci.yml/badge.svg)](https://github.com/chaairsoft/gitwright/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/chaairsoft/gitwright?include_prereleases)](https://github.com/chaairsoft/gitwright/releases)

**English** · [العربية](README-ar.md)

</div>

> **The core idea:** the model never writes shell commands. It emits JSON that matches a
> closed action schema, so prompt injection cannot turn into command execution. You see the
> plan step by step and approve it before anything touches your repository.

---

## Contents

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
| ✅ Model routing | A cheap model for commit messages, a stronger one for planning |
| ✅ AI text generation | Commit messages, PR descriptions, release notes from the real diff/commits |

### Daily Git

| | |
|---|---|
| ✅ Stage / unstage | Whole files **and individual hunks** (`git apply --cached`, reversed for unstage) |
| ✅ Commit / amend | Protected-branch guard on `main`/`master`, with an explicit override |
| ✅ Branches | Create, switch, delete, compare; default-branch badge |
| ✅ Fetch / pull / push | Upstream setup, ahead/behind counts, clear errors |
| ✅ Stash | Push (incl. untracked), list, apply, pop, drop |
| ✅ Discard | Per file, with confirmation and path-escape protection |
| ✅ Tags | Create, list, delete (local) |
| ✅ Remotes | Add, edit URL, remove, multiple remotes |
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
| ✅ Numerals | Latin or Arabic-Indic digits in dates and relative times |
| ✅ Layout | Collapsible sidebar and detail panel, draggable widths, per-repository layout memory |
| ✅ Motion | Reduce-motion switch, no dialog animation (WebKitGTK flicker fix) |
| ✅ Bilingual UI | Full English and Arabic dictionaries; a missing Arabic key is a TypeScript error |

### Settings and safety

| | |
|---|---|
| ✅ API key storage | OS keychain (Secret Service / Keychain / Credential Manager), `0600` file fallback |
| ✅ Audit log | Append-only JSONL for every write operation, viewable in-app, 0600, rotated at 2 MB |
| ✅ Git auth panel | Shows the effective HTTPS helper, SSH agent, gh account/scopes; live `ls-remote` test |
| ✅ Diagnostics | One-click copy of app/git/gh/OS versions |
| ✅ Reset UI prefs | Inline-confirmed reset of theme/language/palette/fonts/layout |
| ✅ Updater | Signed updates from GitHub Releases, verified before install |

---

## Limitations

These are deliberate or known gaps — not marketing omissions.

### Git behaviour

- **No conflict resolution.** Conflicted files are marked `U`; resolving happens in your
  editor or terminal. A three-way merge UI is the largest remaining feature.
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

### Performance and scale

- Diffs are capped at **2000 rows** and **1200 characters per line**; patches at 400k chars.
- No list virtualization, so very large repositories feel heavy.
- No file watcher: the UI refreshes on demand, not when files change on disk.
- No per-repository mutex: two concurrent commands can race. The UI serialises most actions,
  but the backend does not enforce it.

### Testing and security limits

- **45 Rust tests, zero frontend tests, no E2E.** This is the largest regression risk.
- Secret redaction before sending context to the model is **heuristic** (markers and
  patterns). Very short or unlabelled secrets can slip through.
- The app inherits your Git identity: it can reach anything your credentials can. There are
  no per-repository scopes.

---

## Task list and roadmap

Legend: ✅ done · 🚧 in progress · ⬜ planned

### Shipped

- ✅ Agent plan/execute with a closed schema and human approval
- ✅ Explain mode, multi-turn context, model routing
- ✅ File and hunk staging, commit/amend, protected branches
- ✅ Branches, tags, stash, remotes, fetch/pull/push, discard, undo via reflog
- ✅ Diffs (unified/split/wrap/fullscreen), commit details, blame, file history, search
- ✅ GitHub PRs: list, details, review, edit, merge, auto-merge, releases
- ✅ Clone with branch discovery, shallow depth, live progress and cancel
- ✅ Repo rules from `.gitwright/rules.md`
- ✅ Audit log, keychain storage with `0600` fallback, diagnostics
- ✅ Appearance: 7 accents, 4 neutrals, custom hex with WCAG check, bundled fonts, RTL, numerals
- ✅ Resizable/collapsible layout with per-repository memory, shortcuts dialog
- ✅ Git authentication panel with a real connection test
- ✅ Signed auto-update from GitHub Releases
- ✅ CI: fmt, clippy (`-D warnings`), Rust tests on Linux + macOS, Windows compile check, frontend build
- ✅ English and Arabic READMEs, MIT license, full icon set (`.ico`, `.icns`)

### Next

- ⬜ Frontend tests (Vitest + Testing Library) for prefs, i18n and diff formatting
- ⬜ Structured IPC errors (codes + translated messages) instead of raw English strings
- ⬜ Per-repository mutex and cancellation for every long operation
- ⬜ `gh` retry/backoff, and a minimum Git version check at startup
- ⬜ Streaming model responses with a cancel button
- ⬜ File tree and read-only file viewer connected to blame/history
- ⬜ Remote branch checkout and local branch rename
- ⬜ Syntax highlighting, word-level diff, image diff, ignore-whitespace toggle
- ⬜ Window state persistence, file watcher, command palette (`⌘K`)
- ⬜ PR diffs and inline comments, CI re-run, check logs
- ⬜ E2E tests via `tauri-driver`

### Later

- ⬜ Conflict resolution with a three-way merge editor (XL)
- ⬜ Interactive rebase (squash / fixup / reorder)
- ⬜ Worktrees, submodule and LFS status
- ⬜ Commit signing (GPG/SSH) and verification badges
- ⬜ GitLab / Bitbucket / Gitea provider
- ⬜ Multi-repository tabs, tray icon, desktop notifications
- ⬜ Typed actions for reset/revert (behind explicit confirmation)
- ⬜ Local model presets (Ollama / LM Studio), provider profiles, proxy support
- ⬜ High-contrast and colour-blind modes, theme import/export
- ⬜ Code signing and notarization for macOS/Windows

The detailed, maintained list lives in [ROADMAP.md](ROADMAP.md) (Arabic).

---

## Requirements

| | |
|---|---|
| Git | 2.23 or newer (2.30+ recommended) |
| `gh` | Optional; required for PRs and releases |
| Node.js | 20+ (22 recommended) |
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
| `src/lib/i18n.ts` | Typed en/ar dictionaries (missing Arabic key = compile error) |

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
   closed schema stops any effect even if the model is persuaded.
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
14. **CSP.** `default-src 'self'`; the webview cannot reach the network, so the API key and the
    Git token never travel through JavaScript.

See [ROADMAP.md](ROADMAP.md) for known weak spots (redaction is heuristic, no per-repo mutex).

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
`dir="rtl"`, mirrors the layout, uses an Arabic font family, and can render dates with
Arabic-Indic digits. A missing key is a TypeScript error, so the two languages cannot drift
silently.

Appearance settings apply before the first paint (no flash), are stored per device, and can be
reset from `Settings → Appearance`.

---

## Tests and CI

```bash
cargo test --manifest-path src-tauri/Cargo.toml     # 45 tests
npm run build                                       # typecheck + bundle
```

Continuous integration runs on every push and pull request:

- `cargo fmt --check` and `cargo clippy -D warnings`
- `cargo test` on Ubuntu and macOS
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

[MIT](LICENSE) © 2026 Gitwright contributors.

Gitwright drives your existing `git` and `gh`; it is not affiliated with GitHub.
