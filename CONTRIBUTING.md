# Contributing to ferrohttp

Thanks for helping improve ferrohttp. The project is 100% local-first, uses pure-Rust TLS and stores every request as plain-Git `.http` and YAML files; contributions must keep it that way.

## Development setup

```bash
cargo test -p ferro-core -p ferro-cli
cargo build --release -p ferro-cli
cargo check -p ferro-ui
cargo run --release -p ferro-ui -- .
```

Requires a stable Rust toolchain. On Debian/Ubuntu the GPUI desktop crate needs the Wayland/X11/Vulkan and font/audio development libraries:

```bash
sudo apt-get update && sudo apt-get install -y \
  libasound2-dev libfontconfig1-dev libwayland-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libxcb1-dev libx11-dev libvulkan-dev \
  libegl1-mesa-dev libgl1-mesa-dev
```

## Ground rules

- Keep `ferro-core` 100% free of GPUI/display imports; it must stay usable headlessly in CI.
- Never log to stdout in `crates/ferro-cli/src/mcp.rs`; stdout is reserved for JSON-RPC 2.0 frames and diagnostics go to stderr.
- Add integration tests in `crates/ferro-core/tests/integration.rs` for every new assertion operator or importer, and black-box stdio tests in `crates/ferro-cli/tests/mcp_tools.rs` for every new or changed MCP tool.
- Keep zero cloud accounts, zero telemetry and 100% offline-by-default behaviour: network connections happen only to URLs explicitly executed by the user.
- Never commit `.ferro/secrets.env`; credentials are resolved with `{{$env.NAME}}` from the OS environment or the gitignored secrets file.
- Sensitive response headers (`Authorization`, `Cookie`, `Set-Cookie`, `X-Api-Key`, `Proxy-Authorization`) must stay redacted as `[REDACTED]` in CLI and MCP reports.
- New behaviour needs tests; run `cargo test -p ferro-core -p ferro-cli` and `cargo check -p ferro-ui` before opening a PR.

## Adding an assertion operator or importer

1. Update `crates/ferro-core/src/parser.rs`, `runner.rs` or `importers.rs`.
2. Add focused tests to `crates/ferro-core/tests/integration.rs`.
3. Update the README and CHANGELOG.md where behaviour or syntax changes.

## Pull requests

- Keep PRs focused and describe what changed and how you tested it.
- CI must pass on Ubuntu and Windows with the stable Rust toolchain: `cargo test -p ferro-core -p ferro-cli`, the release CLI build, CLI smoke check and `cargo check -p ferro-ui` (macOS also passed the initial matrix run).
- Report security issues privately as described in SECURITY.md rather than opening a public issue.
