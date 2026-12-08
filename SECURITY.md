# Security policy

Gitwright runs entirely on your machine. It talks to your Git repositories through `git`, to
GitHub through `gh`, and to the model endpoint you configure. It never uploads repository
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

Only the latest published release receives security fixes. Releases before 0.1.0 were never
published.

## What is in scope

- Command injection or path escape through repository content, file names, branch names or
  model output (the app uses argv arrays, never a shell).
- Signature bypass of the updater, or installation of an unsigned package.
- Credential leakage: the model API key, Git credentials, `gh` tokens, or secret content in
  prompts or logs.
- Reading or writing files outside the opened repository.

## What is not in scope

- A malicious repository that you chose to open: hooks run normally, and the app warns that
  you approve every commit.
- Content you send to the model provider; its handling is governed by that provider.
- The heuristic secret redaction missing an unusual secret. It is a safety net, not a
  guarantee — review what you send.
- The OS warning shown for unsigned binaries (the updater payload itself is signed).

## Design notes

- The model API key lives in the OS keychain, with a `0600` file only as a fallback.
- Every write operation is appended to the audit log in the app config directory.
- The updater verifies a minisign signature against the public key embedded in
  `src-tauri/tauri.conf.json` before installing anything.
