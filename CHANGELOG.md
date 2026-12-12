# Changelog

<!--
Changelog style: write for users, not maintainers. Group entries under Agent, GitHub,
Interface, Privacy, Git, Packaging or Release as relevant; start each bullet with a bold type
(**New**, **Improved**, **Fixed**, **Changed**, **Removed** or **Security**); lead with the
benefit and any action the user must take; avoid internal terms such as noop, truncated, scope,
head check, immutable, cached or raw refusal. See CONTRIBUTING.md.
-->

## Unreleased

### GitHub

- **Fixed** — Draft releases are now found in the release details window, so Publish draft
  appears for a release created by the workflow.
- **Improved** — Each tag shows whether its release is Draft or Published, and a draft can be
  published from the tag row.
- **New** — A new Actions tab lists workflow runs with live jobs and steps, filters, search,
  pagination, cancel, re-run and re-run failed.
- **New** — Run a workflow manually with a branch or tag and optional JSON inputs.
- **New** — Inspect and download run artifacts and logs.
- **New** — Approve or reject deployments that are waiting for a reviewer.
- **New** — Re-run a single failed job.
- **New** — Get an in-app toast and a desktop notification when a workflow run finishes.
- **Improved** — Filter runs by actor, and see the active run count on the Actions tab.
- **New** — Tags show the release workflow status, and Publish draft waits until that workflow
  succeeds.

### Interface

- **Improved** — Publish draft sits before the release status, so Draft and Published line
  up; On remote stays next to the status and delete remains last.
- **Improved** — Publishing a draft from the tag row now asks in a small confirmation window
  instead of opening the full release details window.

## 0.2.4 — 2026-12-11

### GitHub

- **Fixed** — The GitHub sign-in button now appears in Settings → Git status before a
  repository is open, so you can connect first and clone afterwards.
- **Improved** — Fetch, pull and push are disabled when a GitHub HTTPS remote has no
  connected account and Git is still choosing a credential helper. Hovering explains how to
  connect GitHub in Settings → Git status or switch the remote to SSH.

### Interface

- **New** — The file editor now highlights Vue, XML, SQL, Java, C/C++, PHP, Go, Sass, TOML,
  `.env`, INI, shell, Dockerfile, diff, Ruby, Perl, Swift, Lua, Haskell, Clojure, PowerShell,
  Protobuf, Verilog, VHDL, Visual Basic and Stylus.
- **Fixed** — Opening a repository folder or a file in the default app no longer fails on
  Windows when the repository is outside your home folder.

## 0.2.3 — 2026-12-11

### Windows

- Opening the app no longer creates a console window for every Git command. Git now runs
  hidden on Windows.

### Agent

- The Agent can push an existing tag to the default remote, and create and push a tag in one
  plan.
- Suggestions now include release prompts: create and push a version tag, suggest the next
  version, see what changed since the last tag, and ask for a release checklist.
- When you name a version, the Agent uses it exactly. When you do not, it proposes the next
  patch tag, and you can edit the tag name on the plan before running it.
- The Agent can create a draft GitHub release for a tag that is already on the remote. The
  plan shows the release notes before anything runs, and the release stays a draft.
- The Agent can publish an existing draft only after you switch on an explicit confirmation.
  The plan warns that publishing cannot be undone and that assets may become read-only.

### GitHub

- A draft release can now be published from the release details window, with the same
  confirmation and warning as the Agent.

### Release

- Repo → Tags now has a Prepare release dialog. It finds version files in any project
  (npm, Cargo, Python, Composer, Pub, .NET, Gradle, Ruby, Helm and others), previews every
  edit, and updates only the files you select. It also moves the changelog out of Unreleased.
  Nothing is committed, tagged, pushed or published.
- Files that mention the current version but are not a known manifest can be included with
  one checkbox. They are off by default.
- The scan uses Git's file list, so each project's own `.gitignore` decides what is ignored;
  there is no hardcoded list of build folders.
- Version files whose current version differs from the detected one are left unchecked, so a
  committed vendored package is not changed by accident.
- The detected current version is read-only; it is only editable when no version file was
  found. The optional other-files search now explains itself and leaves every extra match
  unchecked.

### Git

- Tags now show whether they are already on the remote, so push only appears when it is
  needed, and delete stays visible.
- Each tag now has a release details button that opens its GitHub release notes and asset list.
- Release assets download directly in the app with progress, cancel and Show in folder.
- The New release button now lives in Repo → Tags, next to the tag field.

## 0.2.1 — 2026-12-10

### Agent

- The Agent can now stage all changes and commit in one plan. If nothing is staged, it
  explains how to fix it instead of failing.
- The Agent refuses a plan that is too long instead of running only part of it.
- If you ask for something the Agent cannot do yet (merge, stash, amend, reset, rebase,
  force-push or pushing tags), it says so and points to the right screen instead of trying a
  different action.
- Opening a pull request now checks your GitHub connection first, so it does not push a branch
  and then fail.
- The Agent can use GitHub permissions, branch/tag protection, CI status and release
  protection to explain blocked pushes and releases. Turn this off in Settings → Model; your
  GitHub token is never included.
- A suggestions bar stays visible after the first message, with commit, branch, push, fetch,
  pull and pull-request prompts.
- Explain answers can use the last failed plan's error, so questions like "why did my push
  fail?" are answered from the real error.

### GitHub

- GitHub sign-in now asks for permission to update GitHub Actions files. If your existing
  token lacks it, the app explains how to fix the push instead of showing GitHub's raw error.
- Existing tokens may need a fresh sign-in to pick up the new permission.

### Interface

- About now shows version and diagnostics only. Git version, identity and credentials live in
  Git status.
- The update dialog shows only what's new, formatted for reading, instead of the release
  page's download table.
- GitHub release pages show what's new before the download links.

### Privacy

- The Agent, Settings and security policy now state that your GitHub token is never sent to
  the model. Only repository context and, if enabled, GitHub metadata are shared.
- Ollama and LM Studio keep model requests on your machine.

## 0.2.0 — 2026-12-09

### Agent

- Agent answers now render headings, lists, tables, code blocks and links. Links open in your
  browser, remote images are shown as text, and raw HTML is not rendered.
- Suggestion buttons now send the text you see and adapt to the current branch, default branch,
  changed files and upstream.
- The Agent sees the default branch, remotes, upstream, ahead/behind, detached/merge state, and
  the commits and diff since the default branch.
- Pull requests opened by a plan use the repository's real default branch when no base is given.
- The Agent context includes commit, branch, tag, stash and working-tree counts, and its example
  questions adapt to the current branch.
- Conversations are saved per repository in a private local file, up to 50 messages / 512 KB.
  You can disable saving, clear the current conversation, or delete all history in Settings. An
  interrupted plan is marked failed instead of resuming by itself.

### GitHub

- The header shows whether the repository is public, private or internal.
- The Pulls panel now explains whether a GitHub remote or a token is missing, disables PR and
  release actions, and offers Publish repository or Settings.

### Interface

- Removed the duplicate "Open repository folder" entry from the sidebar; the header button
  stays.
- Settings → Model now has presets for OpenAI, Anthropic, Google Gemini, xAI, DeepSeek, Mistral,
  Groq, OpenRouter, Together, Fireworks, Perplexity, OpenCode and OpenCode Go. Ollama and LM
  Studio work without a key, and Custom accepts a full URL. Load models fetches the provider's
  list and shows display names with the request id.
- Send and Stop now sit outside the text area instead of covering it.

### Packaging

- Linux packages are smaller because release builds remove debug symbols.

## 0.1.0 — 2026-12-09

First public release.

### Agent

- Plan and run Git actions with your approval; the Agent can only use a fixed set of actions.
- Explain/diagnose mode, multi-turn context, streamed answers and a stop button.
- AI commit messages, pull request descriptions and release notes.
- Repository conventions from `.gitwright/rules.md`.
- A read-only activity log records every write operation.

### Git

- Stage whole files or parts of a file (hunks); commit, amend and a protected-branch guard.
- Branches: create, switch, rename, compare, check out remote branches and delete with
  confirmation.
- Merge with an optional merge commit, branch cleanup and a three-pane conflict window.
- A rejected push can be fetched, merged and pushed again.
- Tags, stash, remotes, fetch/pull/push, discard, and undo the last commit.
- Initialize a repository in any folder.

### Files and editor

- Browse files while respecting `.gitignore`, with a show-ignored toggle.
- Create, rename and delete files and folders.
- Built-in editor with syntax highlighting, search, ⌘S, a 2 MB limit for large or binary files,
  and open externally.

### GitHub

- Sign in with GitHub; the token stays in the OS keychain and no client secret is shipped.
- HTTPS clone, fetch, pull and push use the stored token; SSH and token-less remotes keep using
  Git as before.
- Pull requests: list and details, checks, review, edit, close/reopen, draft/ready, merge
  strategies and auto-merge, with up to 1000 items and 3000 files.
- Releases with AI-drafted notes, publishing a repository, and the owner list.
- Git status shows your account, token permissions, API limits and a live connection test.
- Git status shows which credential helper Git is configured to use.

### Setup and identity

- If Git is missing, a blocking screen shows the install command for your platform.
- Git identity dialog for name and email, globally or per repository, with a warning before a
  commit fails for a missing identity.
- Diagnostics include your Git identity and package manager.

### Platform

- English and Arabic UI with RTL, themes, accents and bundled open-source fonts.
- The app refreshes automatically after external edits and when the window regains focus.
- List or tree view for changes, and history with unpushed badges.
- Signed auto-update: daily check, background download with cancel, notification and restart.

### Known limitations

- The app cannot upload release assets, edit branch protection, rebase, reset, revert or
  force-push.
- Conflicts are resolved per conflict, not line by line.
- No worktrees, submodules or LFS management.
- GitHub only; no GitLab, Bitbucket or Gitea yet.
- Lists stop at 1000 items and 3000 pull-request files; checks show the first page.
- Fine-grained GitHub tokens do not report permissions, so that row is empty.
- No end-to-end tests yet, and Windows has not been tested at runtime.
