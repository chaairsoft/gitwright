<div align="center">

<img src="docs/icon.png" width="96" height="96" alt="Gitwright icon" />

# Gitwright

**An agent-first, human-approved Git desktop app.** Describe the workflow you want, review
the generated plan, then run it against real `git`.

The Agent is optional: without a model key, Gitwright still works as a full Git client. Every
plan is shown for review before it runs.

[![CI](https://github.com/chaairsoft/gitwright/actions/workflows/ci.yml/badge.svg)](https://github.com/chaairsoft/gitwright/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/chaairsoft/gitwright?include_prereleases)](https://github.com/chaairsoft/gitwright/releases)

**English** · [العربية](README-ar.md)

</div>

> **Project status:** Gitwright is under active development. Features and interfaces may
> change. If you find a bug or want a feature, please
> [open a new issue](https://github.com/chaairsoft/gitwright/issues/new/choose).

---

## Contents

- [Download](#download)
- [Screenshots](#screenshots)
- [Why](#why)
- [Features](#features)
- [Limitations](#limitations)
- [Roadmap](roadmap.md)
- [Requirements](#requirements)
- [Run from source](#run-from-source)
- [Build and release](#build-and-release)
- [Auto-update](#auto-update)
- [Architecture](#architecture)
- [Security model](#security-model)
- [What leaves your machine](#what-leaves-your-machine)
- [Data on disk](#data-on-disk)
- [Languages and appearance](#languages-and-appearance)
- [Tests and CI](#tests-and-ci)
- [Community](#community)
- [Contributing](#contributing)
- [License](#license)

---

## Download

Installers are attached to the [latest release](https://github.com/chaairsoft/gitwright/releases/latest):

| System | Package |
|---|---|
| Linux, Debian/Ubuntu | `.deb` |
| Linux, Fedora/RHEL | `.rpm` |
| Linux, any distribution | `.AppImage` |
| Windows 10/11, 64-bit | `.exe` (NSIS) or `.msi` |
| macOS, Apple Silicon | `aarch64.dmg` |
| macOS, Intel | `x64.dmg` |

The AppImage needs `chmod +x` before the first run. Files ending in `.sig`, `.app.tar.gz`
and `latest.json` belong to the automatic updater, not to installation.

### Why the OS warns

Gitwright is open source (MIT), and every release is built by CI from the tagged commit.
The installers are **not code-signed**, so the operating system may warn on first launch:

- **Windows** may show *"Windows protected your PC"* or an unknown-publisher warning from
  SmartScreen.
- **macOS** may show *"cannot be opened because the developer cannot be verified"* or a
  Gatekeeper warning.

Code signing requires paid certificates and accounts that this project does not currently
budget for; it is not a malware signal:

- A Windows Authenticode certificate must be bought from a certificate authority and renewed
  every year. EV certificates cost more.
- macOS signing and notarization require a paid Apple Developer Program membership.

Only bypass the warning for a file downloaded from the official
[Releases](https://github.com/chaairsoft/gitwright/releases) page. On macOS, move the app to
Applications, then right-click it and choose **Open**, or allow it in
**System Settings → Privacy & Security**. On Windows, choose **More info → Run anyway** only
if you trust the download. Never disable SmartScreen or Gatekeeper system-wide. The automatic
updater payloads are signed separately with minisign and verified before installation.

If you prefer not to trust an unsigned binary, build from source: the code is open and CI
builds every release from the tagged commit.

Third-party notices, the LGPL source offer and the full LGPL-2.1 text are in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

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

<p align="center"><sub>Screenshots use a sample repository. The UI is shown in both English and Arabic.</sub></p>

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
2. The model returns a **plan** made of clear steps (commit, push, open a pull request…),
   never free-form commands.
3. You review, edit or reject each step.
4. Rust re-validates the plan and runs real `git` or a validated GitHub request.

It is desktop-native (Tauri 2), works offline for local Git, needs the network only for the
model and GitHub, and is fully bilingual (English/Arabic with true RTL).

---

## Features

### Agent

| | |
|---|---|
| ✅ Fixed action set | Branch, stage, commit, push, fetch, pull, tag, push tag, draft/publish release and pull-request actions only — no free-form command field |
| ✅ Human approval | Nothing runs before **Run plan**; every step is shown with its details |
| ✅ Double validation | Every step is checked again in Rust before it runs |
| ✅ Multi-turn chat | Previous turns are passed to the planner as context |
| ✅ Explain / diagnose mode | "Why did the push fail?", "What changed here?" — read-only answers |
| ✅ Repository rules | `.gitwright/rules.md` injects team conventions into commit/PR prompts |
| ✅ AI text generation | Commit messages, PR descriptions, release notes from the real diff/commits |
| ✅ Formatted answers | GitHub-flavored Markdown: headings, lists, tables, code blocks and safe links |
| ✅ Real context | Branch, remotes, upstream, ahead/behind, diff, recent commits, repository counts, and GitHub permissions/protection/check status when enabled |
| ✅ Live examples | Suggestion buttons use the current branch, base and upstream, and send the text you see |
| ✅ Conversation history | Per repository, private local file capped at 50 messages / 512 KB; disable or delete all in Settings |

### Daily Git

| | |
|---|---|
| ✅ Stage / unstage | Whole files **and parts of a file (hunks)** |
| ✅ Commit / amend | Protected-branch guard on `main`/`master`, with an explicit override |
| ✅ Merge | Into the current branch, with an optional merge commit and branch cleanup |
| ✅ Conflicts | Merge stops on conflicts; a three-pane window (incoming / result / current) resolves each one, or the whole file; abort, then commit |
| ✅ Branches | Create, switch, rename, delete (with a confirmed force for unmerged), compare; check out remote branches |
| ✅ Fetch / pull / push | Upstream setup, ahead/behind counts, clear errors |
| ✅ Stash | Push (incl. untracked), list, apply, pop, drop |
| ✅ Discard | Per file, with confirmation and protection against paths outside the repository |
| ✅ Tags | Create, list, delete (local), push one to the remote, see whether it is already on the remote, open its GitHub release notes, download its assets, create a release, and see or publish a draft from the tag row |
| ✅ Release prep | Find version files in any project (npm, Cargo, Python, Composer, Pub, .NET, Gradle, Ruby, Helm and more) using the project `.gitignore`, preview each edit, update only what you select, and move the changelog out of Unreleased. Nothing is committed, tagged or published |
| ✅ Remotes | Add, edit URL, remove, multiple remotes |
| ✅ Files | Browse files while respecting `.gitignore`, create/rename/delete files and folders, and edit in the built-in editor with syntax highlighting for JS/TS, JSON, HTML, CSS, Markdown, YAML, XML, Vue, Rust, Python, Go, C/C++, Java, PHP, SQL, Shell, TOML, `.env`, Dockerfile and more, plus search and ⌘S |
| ✅ Initialize | Create a repository in any folder, then open it |
| ✅ Live refresh | External edits, commits and checkouts refresh the app automatically |
| ✅ Repository folder | Open the working copy in your file manager |
| ✅ Undo | Undo the last commit safely |

### Inspect

| | |
|---|---|
| ✅ Changes | Staged and unstaged groups, as a flat list or a collapsible tree |
| ✅ Diffs | Unified **and** split view, wrap/unwrap, full screen, per-hunk staging |
| ✅ Commit details | Author, parents, message, file list, per-file diff, copy SHA, open on GitHub |
| ✅ Blame | Full blame with author/time/commit, up to 3000 lines |
| ✅ File history | `--follow` history for any file |
| ✅ History search | By message, author or path |
| ✅ Reflog | Recent branch movements in-app |

### GitHub

| | |
|---|---|
| ✅ PR list | Open / closed / merged / all, with review state |
| ✅ PR details | Description, files, commits, reviews, checks |
| ✅ PR review | Approve / request changes / comment |
| ✅ PR editing | Draft ↔ ready, close/reopen, edit description |
| ✅ Merge | Merge / squash / rebase, optional branch deletion |
| ✅ Auto-merge | Where the repository allows it |
| ✅ Releases | Create a release with AI-drafted notes, and publish a draft with a clear confirmation |
| ✅ Actions | Workflow runs with live jobs and steps, filters, actor, search, pagination, cancel, re-run, re-run failed, per-job re-run, deployment approvals, completion notifications, manual dispatch, artifacts, logs and open on GitHub |
| ✅ Release workflow | Tags show the release workflow status, and Publish draft waits for it to succeed |
| ✅ Publish | Create a public or private repository and push the branch |
| ✅ Visibility | Public, private or internal badge in the header |
| ✅ GitHub session | Account, token permissions, rate limits and reset time, with a live connection test |
| ✅ Pagination | Paginated lists up to 1000 items, with 3000 files per pull request |

### Clone and remotes

| | |
|---|---|
| ✅ Clone | Any URL git supports, destination picker, optional branch |
| ✅ Branch discovery | Discover branches before cloning, with a native picker |
| ✅ Shallow clone | Optional depth |
| ✅ Live progress | Streamed `--progress` output |
| ✅ Cancel | Stops the clone and removes the partial folder |

### Appearance

| | |
|---|---|
| ✅ Themes | Light / dark / system |
| ✅ Accents | 7 presets plus a custom color, with a WCAG AA contrast check |
| ✅ Neutrals | 4 neutral scales for backgrounds, borders and cards |
| ✅ Fonts | Bundled open-source fonts for Latin, Arabic and code, plus a System option |
| ✅ Layout | Collapsible sidebar and detail panel, draggable widths, per-repository layout memory |
| ✅ Motion | Follows the OS reduced-motion setting |
| ✅ Bilingual UI | Full English and Arabic translations; missing Arabic text fails the build |

### Settings and safety

| | |
|---|---|
| ✅ API key storage | OS keychain (Secret Service / Keychain / Credential Manager), with a private local file fallback |
| ✅ Audit log | A read-only activity log records every write, viewable in-app, stored privately, rotated at 2 MB |
| ✅ Git status | Shows how Git signs in, your GitHub account, token permissions and a live connection test |
| ✅ GitHub sign-in | Sign in with GitHub; the token stays in the OS keychain and no client secret ships |
| ✅ Git detection | A blocking install guide when Git is missing; version, identity and credentials in Git status |
| ✅ Git identity | Name and email globally or per repository; a banner warns before a commit can fail |
| ✅ About tab | Version, author, license, links, one-click diagnostics and the update check |
| ✅ Recent repositories | Remove one entry or clear the list; removing the open repository (or the last entry) returns to the start screen. Repositories on disk are untouched |
| ✅ Friendly errors | Failures become clear, translated sentences with a suggested next step |
| ✅ Reset UI prefs | Inline-confirmed reset of theme/language/palette/fonts/layout |
| ✅ Updater | Signed updates from GitHub Releases, verified before install |

---

## Limitations

These are deliberate or known gaps — not marketing omissions.

### Git behaviour

- **Conflicts are resolved one at a time, not line by line.** The merge window shows
  incoming/result/current for a single conflict (with the base section when Git provides it)
  and the result is editable, but there is no full-file three-way diff or line-level accept.
- **No general rebase, reset, revert or force-push yet.** Undo last commit is the only
  history rewrite (a safe soft reset of `HEAD`); the rest are not in the agent's action
  schema, and history rewriting stays out of the agent by design. The roadmap covers them
  as manual Git actions.
- **No worktrees, submodules or LFS management.** They are not detected or displayed either.
- **No commit signing or verification.** Signed commits appear as ordinary commits.
- **Hooks run normally.** `--no-verify` is never used, so a repository hook executes on
  commit. You are the one approving the commit.
- **Git 2.23+ is assumed.** The app checks that Git exists, but not its version; older
  versions fail with raw git errors.

### GitHub

- **GitHub only for now.** Repository, publish, pull requests, reviews, drafts, auto-merge and
  releases use the GitHub API with a token stored in the OS keychain. GitLab, Bitbucket, Gitea and
  Azure DevOps are not implemented yet; GitLab is the next provider after GitHub parity.
- **No PR diffs, inline comments or review threads** inside the app; use GitHub for full
  review. CI results are shown (the first page of checks), but workflow runs, job/step logs
  and re-running checks are not available yet.
- **Release assets and branch protection are read-only.** A release can be created with
  generated notes, but assets cannot be uploaded and branch protection/rulesets cannot be
  edited from the app.
- **Rate limits, SSO and permission errors** come from the GitHub API as actionable messages;
  retries and backoff are not automatic yet. Fine-grained tokens do not report permissions, so
  that row is empty for them.
- HTTPS clone, fetch, pull and push use the stored GitHub token when one exists; SSH remains
  available and no token is required for local operations.

### Platform

- **Windows and macOS are release-build-only.** Continuous integration runs on Ubuntu; the
  release workflow compiles macOS 15 (Apple Silicon and Intel) and Windows packages, but
  those builds are not exercised at runtime. Windows CRLF, long paths, `git.exe` and the
  credential manager remain unverified, and the app has not been manually tested on a Mac.
- **Binaries are not code-signed** (no Apple notarization, no Windows Authenticode), so the
  OS will warn on first launch. [Download](#download) explains the warning and the signing
  constraints; the updater payload itself *is* signed and verified.
- **No sandbox packaging** (Flatpak/Snap): they would block access to `~/.gitconfig`, the
  SSH agent and the keychain.
- **No single-instance guard**; two windows can open the same repository.
- **The built-in editor is not an IDE.** The editor highlights JS/TS, JSON, Markdown, HTML,
  CSS, Rust, Python and YAML, but there is no language server, diagnostics or multi-file tab
  set; binary and larger-than-2 MB files are read-only, and can be opened in the default app.

### Performance and scale

- Diffs are capped at **2000 rows** and **1200 characters per line**; patches at 400k chars.
- No list virtualization and no remote-branch pagination: thousands of remote branches slow
  the sidebar down.
- Merging into a protected branch is not blocked: the guard covers commits and the agent,
  not an explicit merge you start yourself.

### Testing and security limits

- **131 Rust tests and 30 frontend tests, but no E2E yet.** End-to-end coverage is still missing.
- Secret redaction before sending context to the model is **heuristic** (markers and
  patterns). Very short or unlabelled secrets can slip through.
- The app inherits your Git identity: it can reach anything your credentials can. There are
  no per-repository scopes.

---

## Roadmap

What is shipped, what comes next and what is later lives in
[roadmap.md](roadmap.md) ([العربية](roadmap-ar.md)).

## Requirements

| | |
|---|---|
| Git | 2.23 or newer (2.30+ recommended) |
| Linux | WebKitGTK 4.1 (the `.deb`/`.rpm` depend on it; the AppImage bundles it) |
| macOS | 10.15+ |
| Windows | WebView2 (installed by the installer if missing) |
| GitHub | Optional; needed for GitHub features |

Gitwright checks that Git is available on launch and in **Settings → Git status → Refresh**.
If Git is missing, a blocking screen shows the install command for the package manager it
finds (apt, dnf, pacman, zypper, winget, brew).

The model is any OpenAI-compatible endpoint:

```
POST {baseUrl}/chat/completions
Authorization: Bearer <key>
```

**Settings → Model** has presets that fill the base URL for OpenAI, Anthropic
(OpenAI compatibility), Google Gemini (OpenAI compatibility), xAI, DeepSeek, Mistral,
Groq, OpenRouter, Together, Fireworks, Perplexity, OpenCode and OpenCode Go. **Ollama** and **LM Studio** are
local presets and need no API key; **Custom** keeps a manual URL, including a full
`/chat/completions` endpoint. Providers with a different protocol, such as Azure's
`api-key` header, need a custom gateway for now.

The API key field comes before the model field so **Load models** can call the provider's
`GET /models` endpoint and fill a pick list. The list shows the provider's display name and
keeps the request id next to it; you can still type any id by hand. The HTTP
client honours `HTTP_PROXY`, `HTTPS_PROXY` and `NO_PROXY` from the environment.

---

## Run from source

```bash
git clone https://github.com/chaairsoft/gitwright.git
cd gitwright
npm install
npm run tauri dev      # or: npm run app
```

Source builds also need Node.js 22.22+, Rust 1.82+ (stable toolchain) and, on Linux,
`libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev` and `patchelf`.

Useful commands:

| Command | What it does |
|---|---|
| `npm run build` | `tsc --noEmit` + Vite production build |
| `npm run tauri build` | Bundle the app for the current OS |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Rust unit tests |
| `cargo fmt --manifest-path src-tauri/Cargo.toml` | Format Rust |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | Lint Rust |

The official builds inject the public GitHub OAuth client id at build time. A source build
without it hides the **Sign in with GitHub** button; use a personal access token, or run:

```bash
GITHUB_CLIENT_ID=<client-id> npm run tauri dev
```

The alternative is a git-ignored `src-tauri/github-client-id.txt`. The client id is not a
secret, but keeping it out of the repository avoids forks accidentally reusing the official
OAuth app.

Open **Settings** with `⌘,` / `Ctrl+,`, pick a provider (or Custom), set the model and API
key, then pick a repository. Model features stay disabled (with a clear message) until a
provider is configured; local endpoints do not need a key.

---

## Build and release

```bash
npm run tauri build
```

Artifacts land in `src-tauri/target/release/bundle/`. On Linux that means deb, rpm and
AppImage; on macOS a `.app`/`.dmg`; on Windows an `.msi`/`.exe`.

Official releases get the public build-time `GITHUB_CLIENT_ID` from the
`GITWRIGHT_CLIENT_ID` repository variable (GitHub rejects variable names that start with
`GITHUB_`). This is not a secret, but it is injected at build time so forks do not reuse the
official OAuth app by accident. A build without it simply hides the GitHub sign-in button.

Pushing a `v*` tag runs [`.github/workflows/release.yml`](.github/workflows/release.yml),
which builds on Linux, macOS (arm64 + x64) and Windows and uploads a **draft** release with
the updater manifest. The release environment only accepts `v*` tags and waits five minutes,
so re-run a failed release from its tag run rather than a manual dispatch. Review the assets
and publish the draft; while it stays a draft, `latest.json` is not served and the app reports
"unpublished" instead of failing.

Create the signing key pair once:

```bash
npm run tauri -- signer generate -w ~/.config/gitwright/updater.key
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

The app checks GitHub Releases for a signed `latest.json` once a day (Settings → About can
switch it off) and offers the update in a dialog: release notes, a signed download with
progress, and a restart once it is installed. A small **Update x.y.z** button appears in the
header while an update waits, and **Settings → About → Check now** runs the same check.

- The updater manifest and its payloads are signed with minisign; the signature is verified
  against the embedded public key before anything is installed.
- The download runs in Rust and is cached on disk after verification: closing the dialog or
  switching tabs does not stop it, a verified package is reused after a restart, and a
  system notification plus a toast announce that it is ready. It can be cancelled while it
  downloads.
- The updater endpoint is public, so the repository and its releases must be public. GitHub
  write actions still use the OAuth token from the OS keychain; the updater itself does not
  send it, and errors are masked.
- Development builds skip checks; the updater only runs in a real bundle.
- If the repository moves, update `plugins.updater.endpoints` in `tauri.conf.json`.

---

## Architecture

```
React (WebView)  ──invoke──▶  Rust commands  ──argv/HTTP──▶  git / GitHub API
   │                              │
   │                              ├── reqwest (rustls) ──▶ LLM API, GitHub API
   └── no direct network          └── JSON + keychain (settings, audit)
```

| Path | Role |
|---|---|
| `src-tauri/src/git/` | Git operations in modules (`status/read` core, `write`, `files`, `stash`, `history`, `blame`, `details`, `clone`) |
| `src-tauri/src/agent.rs` | Step schema, planner, executor, commit/PR/release prompts |
| `src-tauri/src/agent_history.rs` | Private per-repository conversation files (only you can read them, 50 messages / 512 KB) |
| `src-tauri/src/llm.rs` | OpenAI-compatible client and output cleanup |
| `src-tauri/src/github/` | GitHub API client, tokens, repositories, pull requests, releases |
| `src-tauri/src/auth.rs` | Detects how git authenticates; read-only connection test |
| `src-tauri/src/settings.rs` | Settings, keychain with a private local-file fallback |
| `src-tauri/src/audit.rs` | Read-only activity log |
| `src/lib/store.ts` | UI state and every async operation |
| `src/components/` | Sidebar, header, changes, diff, composer, history, pulls, agent |
| `src-tauri/src/errors.rs` | Classifies failures into stable error codes for the UI |
| `src/lib/i18n.ts` | Translation loader; typed keys from the JSON files |
| `src/locales/{en,ar}.json` | All UI text, one file per language (missing Arabic text fails the build) |

Why not libgit2? It lags behind real Git for hooks, credential helpers, LFS and merge
strategies. Gitwright drives the system `git`, so your configuration behaves exactly as it
does in the terminal.

---

## Security model

1. **No shell.** Every process call uses an argv array (`git`, a read-only `ssh-add -l` probe,
   or a package-manager `--version` check) and every network call is a typed request; never
   `sh -c`.
2. **Closed schema.** The model picks from a fixed set of actions; no field carries a command.
3. **Human approval.** Nothing runs before *Run plan*.
4. **Double validation.** Every step is checked again in Rust before it runs; the UI cannot
   bypass that check.
5. **Branch protection.** Direct commits to `main`/`master` need an explicit override.
6. **Path rejection.** `..` and absolute paths are refused before reaching Git.
7. **Content injection.** File names and diffs are labelled "data, not instructions", and the
   closed schema limits any effect to the listed actions, which you still approve.
8. **Secret redaction.** Lines that look like keys/passwords are removed before context is
   sent to the model.
9. **The key never returns to the webview.** `apiKey` is always sent empty; the UI only shows
   where it is stored.
10. **No `--no-verify`.** Repository hooks behave normally.
11. **Credentials stay in the OS keychain.** GitHub tokens live there and reach git only
    through a private process environment; they never enter the webview or logs. Git can
    still use your own helper or SSH agent. The GitHub token is never included in model
    prompts; only repository context is sent to the model provider.
12. **Free text is not a flag.** Values use `--flag=value`, PR state is an allowlist, and tags
    are validated with `check-ref-format`.
13. **Least privilege.** The Tauri capability set allows only `core`, `dialog`, `opener`,
    `notification`, `updater` and `process`; there is no shell plugin and no filesystem
    plugin. The opener is limited to `$HOME` and the temp directory.
14. **CSP.** `default-src 'self'` plus the Tauri IPC; the API key and the Git token are handled
    only in Rust and never enter the webview.

Known weak spots (heuristic redaction, string-based error classification) are listed under
[Limitations](#limitations).

---

## What leaves your machine

| Destination | What is sent |
|---|---|
| Remote model provider | Your prompt, repository context (branch names, remotes, file names, diffs, recent commits) and the generated answer. When the Agent GitHub context setting is on, repository permissions, protection rules, check status and release protection are also included. The GitHub token is never included. |
| Local model (Ollama, LM Studio) | Model requests stay on this machine. No prompt, repository content or GitHub metadata is sent to an AI provider. GitHub API operations still go to GitHub when you run them. |
| GitHub | Only the API requests and git operations you run, authenticated with the token from the OS keychain. |
| GitHub Releases | Update checks and signed update downloads. |
| Anywhere else | Nothing. No telemetry, analytics or background upload. |

The model API key authenticates the request to the provider; it is not part of the prompt.
Git credentials stay in the OS keychain, and the GitHub token is never sent to the model
provider. With **Ollama** or **LM Studio**, the model endpoint is local, so nothing is sent to
an AI company.

---

## Data on disk

| What | Where |
|---|---|
| Settings, audit log, private credential fallback | Linux `~/.config/com.chaairsoft.gitwright/`, macOS `~/Library/Application Support/com.chaairsoft.gitwright/`, Windows `%APPDATA%\com.chaairsoft.gitwright\` |
| API key | OS keychain (`com.chaairsoft.gitwright`) when available |
| Agent conversation history | `<config dir>/agent/<hash>.json`, private (`0600`, only you can read it), one file per repository, last 50 messages / 512 KB |
| Verified update package | `<cache dir>/updates/Gitwright-<version>.pkg`, reused after a restart |
| UI preferences (theme, language, fonts, layout) | `localStorage`, keys prefixed `gitwright.` |
| Cloned repositories | Wherever you chose |

The audit log contains action names, arguments and errors — never the API key. It is rotated
at 2 MB. The webview storage holds no secrets.

---

## Languages and appearance

The UI ships with complete English and Arabic dictionaries. Arabic switches the document to
`dir="rtl"`, mirrors the layout and uses an Arabic font family. Dates and counts always use
Latin digits (1, 2, 3) in both languages. Missing Arabic text fails the build, so the two
languages stay in sync.

Appearance settings apply before the first paint (no flash), are stored per device, and can be
reset from `Settings → Appearance`.

---

## Tests and CI

```bash
cargo test --manifest-path src-tauri/Cargo.toml     # 131 Rust tests
npm test                                            # 30 frontend tests (Vitest)
npm run build                                       # typecheck + production bundle
```

Continuous integration runs on Ubuntu for every push to `main` and every pull request:

- `tsc --noEmit` + Vite production build
- `npm test` (Vitest)
- `cargo fmt --check`
- `cargo test`

Clippy runs on demand through `workflow_dispatch`. Installers are built separately by the
release workflow when a `v*` tag is pushed.

---

## Community

Questions, ideas and setup showcases belong in
[GitHub Discussions](https://github.com/chaairsoft/gitwright/discussions). Reproducible bugs belong
in Issues. Security problems use the private reporting path in [SECURITY.md](SECURITY.md); never
post a token, API key or an unredacted diff.

## Contributing

1. Create a branch, keep commits focused.
2. Run `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test`, and `npm run build`.
3. New write operations need: Rust validation → UI confirmation → audit line.
4. Never introduce a shell call; free text always uses `--flag=value`.
5. Destructive features need a confirmation and an undo/recovery story.
6. Forks must use their own GitHub OAuth app. Never commit `src-tauri/github-client-id.txt`.

Use the issue and pull request templates: they ask for the version, your OS, the tests you
ran and the safety checks. See [CONTRIBUTING.md](CONTRIBUTING.md) for the full guide, including
the changelog style. Open a discussion or issue before large features so the design can be
discussed first.

---

## License

[MIT](LICENSE) © 2026 Mouhssine Ech-Chaair (ChaairSoft).

Built by [Mouhssine Ech-Chaair (ChaairSoft)](https://github.com/chaairsoft).

Gitwright drives your existing `git` and the GitHub API; it is not affiliated with GitHub.
