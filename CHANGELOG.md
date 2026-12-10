# Changelog

## Unreleased

- Agent plans can stage all changes before committing. A commit plan with nothing staged is
  blocked with a clear prompt instead of failing when it runs.
- Agent plans over 12 steps are rejected instead of being silently truncated.
- Opening a pull request checks the GitHub remote and token before pushing anything.
- Unsupported requests (merge, stash, amend, reset, rebase, force-push, tag pushing) return a
  clear noop instead of an approximation.
- The Agent, Settings and security policy now state that GitHub tokens are never included in
  model prompts; only repository context is sent to the model provider.
- GitHub sign-in requests the `workflow` scope so pushes can update Actions files. An existing
  token without it now gets a clear message instead of the raw refusal.
- Agent answers can include GitHub permissions, branch/tag rulesets, head check status, the
  release environment and immutable-release status. A Settings switch controls it and the
  result is cached for 60 seconds; the token is never included.
- About keeps only app diagnostics; Git version, identity and credentials live in Git status.
- The update dialog hides the release-page download table and renders the notes as Markdown.
- Generated release notes put the highlights before the download table.

## 0.2.0 — 2026-12-09

- Release builds strip the binary (`strip = true`), so Linux packages are smaller.
- Show whether the GitHub repository is public, private or internal in the header.
- Remove the duplicate "Open repository folder" entry from the sidebar; the header
  button stays.
- Settings → Model gains provider presets that fill the OpenAI-compatible base URL for
  OpenAI, Anthropic, Google Gemini, xAI, DeepSeek, Mistral, Groq, OpenRouter, Together,
  Fireworks, Perplexity, OpenCode and OpenCode Go. Ollama and LM Studio work without an
  API key, Custom accepts a full `/chat/completions` URL, versioned compatibility paths are
  built correctly, and OpenCode Go receives a stable session header. The API key field
  comes before the model, and **Load models** fetches the provider's `GET /models` list.
  The pick list shows display names and the request id, not just the raw id.
- Agent answers render as GitHub-flavored Markdown: headings, lists, tables, code
  blocks and links. Raw HTML stays disabled, links open in the OS browser and remote
  images are shown as text.
- Suggestion chips now submit their translated text instead of the translation key,
  and they use the current branch, default branch, changed-file count and upstream.
- The model context adds the default branch, remotes, upstream, ahead/behind, detached
  and merge state, plus the commits and diff introduced since the default branch.
- A pull request opened by a plan without an explicit base uses the repository's real
  default branch instead of a hardcoded `main`.
- Agent context now includes commit, branch, tag, stash and working-tree counts, and the
  example questions adapt to the current branch instead of asking to compare `main` with
  itself.
- The Agent composer places Send and Stop outside the text area instead of overlaying the
  text.
- The Pulls panel distinguishes a missing GitHub remote from a missing token, disables the
  PR and release actions in both cases, and replaces the flat warning with a centered action:
  Publish repository, or open Settings for a token.
- Agent conversations persist per repository in a private `0600` app-data file, capped at
  50 messages / 512 KB. A Settings switch can disable saving, Clear conversation deletes the current
  one, Delete all Agent history removes every stored conversation after a confirmation, and
  an interrupted plan is marked failed instead of being resumed automatically.

## 0.1.0 — 2026-12-09

First public release.

**Agent**

- Plan and execute with a closed action schema and explicit approval.
- Explain/diagnose mode, multi-turn context, streamed answers and a stop button.
- AI commit messages, pull request descriptions and release notes.
- Repository conventions from `.gitwright/rules.md`.
- Append-only audit log for every write operation.
- Verification tests execute a real plan against a temporary repository.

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

- Sign in with GitHub through the OAuth Device Flow. The public client id is
  injected at build time; the token stays in the OS keychain and no secret ships.
- HTTPS clone, fetch, pull and push use the stored token through a private process
  environment. SSH and token-less remotes keep the plain git path.
- Pull requests: list and details with pagination (up to 1000 items and 3000 files),
  checks, review, edit, close/reopen, draft/ready, merge strategies and auto-merge.
- Releases with AI-drafted notes, publishing a repository, and the owner list.
- Git status: the signed-in account, token scopes, core and GraphQL rate limits with
  reset time and a low-quota warning, plus a live `ls-remote` test.
- The Git status panel reports the credential helper git is configured to use; no feature
  runs a helper itself.

**Setup and identity**

- System check: Git version, package manager and the exact install command for the
  platform, with a blocking screen when Git is missing.
- Git identity dialog: name and email at the global or repository scope, plus a
  banner that warns before a commit fails for a missing identity.
- The About report includes the identity and package manager.

**Platform**

- English and Arabic UI with RTL, themes, accents and bundled OFL fonts.
- Live refresh through a debounced file watcher, plus refresh on window focus.
- List or tree view for changes, history with unpushed badges.
- Signed auto-update: daily check, background download with cache and cancel, system
  notification, restart.

**Known limitations**

- No release asset upload, branch protection editor, rebase, reset, revert or
  force-push in the UI.
- Conflicts are resolved per conflict, not line by line.
- No worktrees, submodules or LFS management.
- GitHub only; no GitLab, Bitbucket or Gitea yet.
- Pagination stops at 1000 list items and 3000 pull request files; check runs read
  the first page.
- Fine-grained tokens do not expose scopes, so the scopes row is empty for them.
- No E2E suite and no Windows runtime testing.
