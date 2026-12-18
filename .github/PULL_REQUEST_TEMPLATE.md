## What does this PR change?

<!-- One or two sentences: what changed and why? -->

## Checklist

- [ ] ferro-core stays free of GPUI/display imports
- [ ] No stdout logging added in crates/ferro-cli/src/mcp.rs (stdout is JSON-RPC 2.0 only)
- [ ] No cloud accounts, telemetry or background network calls added
- [ ] Tests added or updated for new behaviour (cargo test -p ferro-core -p ferro-cli)
- [ ] GPUI desktop crate still checks: cargo check -p ferro-ui
- [ ] README / SECURITY.md / CHANGELOG.md updated where relevant
