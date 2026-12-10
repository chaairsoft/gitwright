# Security policy

Gitwright runs entirely on your machine. It talks to your Git repositories through `git`, to
GitHub through its API, and to the model endpoint you configure. It never uploads repository
content on its own.

## Reporting a vulnerability

Please **do not open a public issue**. Use GitHub's private reporting:

1. Open the repository's **Security** tab.
2. Choose **Report a vulnerability**.
3. Include the version (`Settings → About`), your OS, and the steps to reproduce.

If private reporting is unavailable, email the address in the most recent commits with the
same details. We aim to acknowledge a report within 7 days and to ship a fix or a mitigation
plan within 30 days.

## Supported versions

Only the latest published minor line receives security fixes. Releases before 0.1.0 were
never published.

## What is in scope

- Command injection or path escape through repository content, file names, branch names or
  model output (the app uses argv arrays, never a shell).
- Signature bypass of the updater, or installation of an unsigned package.
- Credential leakage: the model API key, Git credentials, GitHub tokens, or secret content in
  prompts or logs.
- Reading or writing files outside the opened repository.

## What is not in scope

- A malicious repository that you chose to open: hooks run normally, and the app warns that
  you approve every commit.
- Content you send to the model provider; its handling is governed by that provider.
- The heuristic secret redaction missing an unusual secret. It is a safety net, not a
  guarantee — review what you send.
- The OS warning shown for unsigned binaries (the updater payload itself is signed).
- A fork that reuses the upstream public OAuth `client_id`: it cannot obtain tokens without
  user consent, but it may confuse users about which app they authorize. Official builds are
  published from this repository, and updater payloads are signed.

## Design notes

- The model API key and GitHub tokens live in the OS keychain, with a `0600` file only as a
  fallback.
- The GitHub token is never included in model prompts. The model receives repository context
  (file names, diffs, recent commits) but no credentials. The model API key authenticates the
  request to the provider and is not part of the prompt content.
- No telemetry or analytics are sent anywhere.
- When the Agent GitHub context setting is on, repository permissions, branch protection,
  rulesets, head check status and release protection metadata are sent to the model provider.
  The GitHub token is never included.
- If you configure a local OpenAI-compatible endpoint such as Ollama or LM Studio, model
  requests stay on this machine. GitHub API operations still go to GitHub when you run them.
- GitHub sign-in uses the OAuth Device Flow. The `client_id` is public by design; no
  `client_secret` is shipped. The requested scopes are `repo`, `read:org` and `workflow`
  (needed to push changes to GitHub Actions files), and sign-out deletes the local token.
  Tokens are never returned to the webview or written to logs.
- The official `client_id` is injected at build time and is not committed. It is still
  extractable from a released binary (public clients cannot hide it); forks should build with
  their own `GITHUB_CLIENT_ID`. Keeping it out of the repository prevents accidental reuse.
- HTTPS clone/fetch/pull/push pass the token through `GIT_CONFIG_*` in the child process. Git
  hooks can read that environment; the app already trusts hooks in repositories you open, and
  it redacts the token from push errors.
- Every write operation is appended to the audit log in the app config directory.
- Agent conversations are stored per repository in the app config directory with `0600`,
  capped at 50 messages / 512 KB. Saving can be disabled, and all history can be deleted from
  Settings.
- The updater verifies a minisign signature against the public key embedded in
  `src-tauri/tauri.conf.json` before installing anything. The private signing key is never
  committed.
