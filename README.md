<div align="center">

# ferrohttp

**A blazing-fast, native Rust + GPUI desktop API client, headless CLI test runner, and built-in stdio MCP server that stores every request as plain Git-tracked `.http` and YAML files.**

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/joe-shenouda/ferrohttp/actions/workflows/ci.yml/badge.svg)](https://github.com/joe-shenouda/ferrohttp/actions/workflows/ci.yml)
[![OpenSSF Scorecard](https://api.securityscorecards.dev/projects/github.com/joe-shenouda/ferrohttp/badge)](https://securityscorecards.dev/viewer/?uri=github.com/joe-shenouda/ferrohttp)
[![Rust stable](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Zero cloud](https://img.shields.io/badge/cloud%20accounts-0-brightgreen.svg)](#security)

![ferrohttp CLI listing requests, running assertions, importing Postman and starting the MCP server](docs/assets/demo.gif)

</div>

---

- **Zero cloud accounts, zero telemetry, 100% offline by default.**
- **Zero Electron/WebView overhead** — the desktop client is drawn natively with GPUI.
- **Pure-Rust TLS** via `reqwest` + `rustls-tls` (no system OpenSSL dependency).
- **Plain-Git storage** — every collection is a human-readable, diffable `.http` file.

## Workspace

| Crate | Type | Responsibility |
| :--- | :--- | :--- |
| `ferro-core` | Library | `.http` parser, variable/secret interpolation, reqwest/rustls executor, assertion engine, Postman v2.1 / cURL / OpenAPI 3.x importers. |
| `ferro-cli` | Binary (`ferrohttp`) | Headless CI test runner, collection listing, importers, and JSON-RPC 2.0 stdio MCP server. |
| `ferro-ui` | Binary (`ferrohttp-ui`) | Native GPUI desktop client: collection sidebar, request view, Send shortcut, response/assertion inspector. |

```text
ferrohttp/
├── Cargo.toml
├── AGENTS.md
├── CONTRIBUTING.md
├── CHANGELOG.md
├── SECURITY.md
├── LICENSE
├── docs/assets/demo.gif
├── .ferro/env.yaml
├── requests/example.http
├── .github/
│   ├── workflows/
│   │   ├── ci.yml
│   │   ├── dependabot-auto-merge.yml
│   │   └── scorecard.yml
│   ├── dependabot.yml
│   ├── CODEOWNERS
│   ├── PULL_REQUEST_TEMPLATE.md
│   └── ISSUE_TEMPLATE/
└── crates/
    ├── ferro-core/
    │   ├── src/{lib,model,parser,runner,importers}.rs
    │   └── tests/integration.rs
    ├── ferro-cli/src/{main,mcp}.rs
    └── ferro-ui/src/main.rs
```

## Build & test

```bash
cargo test -p ferro-core -p ferro-cli
cargo build --release -p ferro-cli
cargo check -p ferro-ui
cargo run --release -p ferro-ui -- .
```

On Debian/Ubuntu the GPUI desktop crate needs the Wayland/X11/Vulkan and font/audio development libraries:

```bash
sudo apt-get update && sudo apt-get install -y \
  libasound2-dev libfontconfig1-dev libwayland-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libxcb1-dev libx11-dev libvulkan-dev \
  libegl1-mesa-dev libgl1-mesa-dev
```

CI runs `cargo test -p ferro-core -p ferro-cli`, the release CLI build, the CLI smoke check and `cargo check -p ferro-ui` on Ubuntu and Windows with the stable Rust toolchain; macOS also passed the initial matrix run.

## CLI

```bash
# List every discovered .http request
cargo run -p ferro-cli -- list --root .

# Run one request (or all requests when target is omitted)
cargo run -p ferro-cli -- run "Health Check" --root . --env local
cargo run -p ferro-cli -- run --root . --env local --json

# Import Postman v2.1 JSON, OpenAPI 3.x JSON, or a raw cURL command
cargo run -p ferro-cli -- import postman collection.json -o requests/postman.http
cargo run -p ferro-cli -- import openapi openapi.json -o requests/openapi.http
cargo run -p ferro-cli -- import curl 'curl -X POST https://example.com/items -H "Content-Type: application/json" -d "{\"ok\":true}"'
```

`--root` is global and may be placed before or after the subcommand. `run` exits `0` when every assertion passes, `1` when an assertion fails, and `2` on a configuration or transport error.

### Plain-Git format

```http
@host = http://127.0.0.1:8080

### Health Check
# @assert status == 200
# @assert json.status == ok
# @assert latency_ms < 500
GET {{host}}/api/{{api_version}}/health
Accept: application/json
```

Requests in a file are separated by `### Name` headers. Supported assertion targets are `status`, `latency_ms`, `body`, `header.<name>`, and `json.<dot.path>`; supported operators are `==`, `!=`, `<`, `<=`, `>`, `>=`, and `contains`.

### Environments & secrets

`.ferro/env.yaml` is committed and holds non-secret values per environment:

```yaml
default: local
environments:
  local:
    base_url: "http://127.0.0.1:8080"
    api_version: "v1"
```

Keep credentials out of Git:

- `.ferro/secrets.env` is gitignored and read automatically (`API_TOKEN=...`).
- `{{$env.API_TOKEN}}` resolves from the OS environment first, then `.ferro/secrets.env`.
- Precedence: OS environment via explicit `$env.` > `.ferro/secrets.env` > active `.ferro/env.yaml` profile > file-local `@var`.

`Authorization`, `Cookie`, `Set-Cookie`, `X-Api-Key`, and `Proxy-Authorization` response headers are redacted as `[REDACTED]` in reports.

## MCP server

`ferrohttp mcp --root .` speaks JSON-RPC 2.0 over stdin/stdout and exposes four tools to coding agents:

| Tool | Arguments | Behavior |
| :--- | :--- | :--- |
| `list_requests` | `{}` | Lists request IDs, names, methods, URLs and assertion counts. |
| `run_request` | `{"id":"...","env":"local"}` | Runs one request and returns status, latency, redacted headers, body and assertion results. |
| `run_collection` | `{"env":"local"}` | Runs every request and returns a pass/fail summary. |
| `import_curl` | `{"name":"...","curl":"..."}` | Converts a cURL command into a `.http` block. |

Example MCP client configuration:

```json
{
  "mcpServers": {
    "ferrohttp": {
      "command": "/absolute/path/to/ferrohttp",
      "args": ["mcp", "--root", "/absolute/path/to/your/requests-repo"]
    }
  }
}
```

Stdout is reserved for JSON-RPC frames; diagnostics go to stderr.

## Desktop client

```bash
cargo run --release -p ferro-ui -- .
```

Shortcuts: `Ctrl/Cmd+Enter` sends the selected request, `Ctrl/Cmd+R` reloads the workspace, `Up`/`Down` change selection, and `Ctrl/Cmd+Q` quits.

## Security

See [SECURITY.md](SECURITY.md). Never commit `.ferro/secrets.env`.

## Contributing

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup, ground rules and the pull-request checklist. Release history lives in [CHANGELOG.md](CHANGELOG.md), and questions or ideas are welcome in [Discussions](https://github.com/joe-shenouda/ferrohttp/discussions).

## License

MIT © Joe Shenouda
