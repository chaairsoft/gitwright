# Contributing

Thanks for helping. Keep changes focused, explain the user-facing effect, and use the issue and
pull request templates.

## Before you start

- Open a discussion or issue before a large feature so the design can be agreed first.
- Use your own GitHub OAuth app in a fork. Never commit `src-tauri/github-client-id.txt`.
- Keep commits focused and write a clear Conventional Commit subject.

## Local checks

Run the checks that cover your change:

```bash
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

CI runs the frontend build, Vitest, `cargo fmt --check` and `cargo test` on Ubuntu. Clippy is a
manual `workflow_dispatch` job, so run it locally before opening a pull request.

## Code and safety

- Never introduce a shell call. Use argv arrays, and pass free text as `--flag=value`.
- New write operations need Rust validation, a UI confirmation and an audit-log line.
- Destructive features need a confirmation and an undo or recovery story.
- Never commit tokens, API keys, credentials, the OAuth client id or unredacted repository
  content. The audit log and error messages must not contain secrets.

## Changelog style

Every user-visible change gets an entry under `## Unreleased` in `CHANGELOG.md`. The release
process moves that section to the version number.

Write for **users**, not maintainers:

- Lead with the benefit and any action the user must take.
- Group entries under **Agent**, **GitHub**, **Interface** or **Privacy**. Add **Git**,
  **Packaging** or **Release** when that is the main area.
- Start every bullet with a bold type: **New**, **Improved**, **Fixed**, **Changed**,
  **Removed** or **Security**. Example:
  `- **Fixed** — The GitHub sign-in button now appears before a repository is open.`
- Say when a setting is optional or off, and whether a token or permission is involved.
- If a change needs a fresh sign-in or a new permission, say so.
- Keep entries short. One or two sentences is usually enough.
- Avoid internal terms such as `noop`, `truncated`, `scope`, `head check`, `immutable`,
  `cached`, `raw refusal` or `approximation`.
- Keep cache durations, step limits and other internal details in the commit or pull request
  unless they change what the user sees.
- Do not describe a change as a fix for a bug the user never saw.

### Examples

Good:

> The Agent can stage all changes and commit in one plan. If nothing is staged, it explains
> how to fix it instead of failing.

Avoid:

> Commit plans with nothing staged return a noop instead of an approximation.

Good:

> GitHub sign-in now asks for permission to update GitHub Actions files. Existing tokens may
> need a fresh sign-in.

Avoid:

> Sign-in requests the workflow scope instead of the raw refusal.

## Pull requests

- Describe the problem and the smallest change that fixes it.
- List the checks you ran.
- Include a changelog entry or explain why the change does not need one.
- Keep unrelated refactors out of the same pull request.
