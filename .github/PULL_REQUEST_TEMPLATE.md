## What changed

<!-- Describe the problem and the smallest change that fixes it. -->

## Testing

- [ ] `npm test`
- [ ] `npm run build`
- [ ] `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`
- [ ] `cargo test --manifest-path src-tauri/Cargo.toml`
- [ ] `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` (manual CI job)
- [ ] Manually checked the affected workflow in the app

## Safety

- [ ] No shell call was added; free text uses `--flag=value`.
- [ ] New write operations validate in Rust, confirm in the UI, and write an audit line.
- [ ] Destructive actions have a confirmation and a recovery path.
- [ ] No token, API key, OAuth client id or unredacted repository content is included.
- [ ] The change follows the existing structure, naming and style.

## Notes

<!-- Screenshots, follow-ups, or anything reviewers should know. -->
