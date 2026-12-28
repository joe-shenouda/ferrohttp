<div align="center">

# ferrohttp

**Ditch bloated Electron API clients and forced cloud logins.**

A blazing-fast, **native Rust + GPUI** desktop API client, headless CI assertion runner, and built-in **stdio MCP server** that stores every request as plain Git-tracked `.http` files—zero cloud accounts, zero telemetry, 100% offline by default.

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/joe-shenouda/ferrohttp/actions/workflows/ci.yml/badge.svg)](https://github.com/joe-shenouda/ferrohttp/actions/workflows/ci.yml)
[![OpenSSF Scorecard](https://api.securityscorecards.dev/projects/github.com/joe-shenouda/ferrohttp/badge)](https://securityscorecards.dev/viewer/?uri=github.com/joe-shenouda/ferrohttp)
[![Rust stable](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Zero cloud](https://img.shields.io/badge/cloud%20accounts-0-brightgreen.svg)](#security)
[![M8ven Score](https://m8ven.ai/badge/mcp/joe-shenouda/ferrohttp)](https://m8ven.ai/mcp/joe-shenouda/ferrohttp?s=readme)
[![ferrohttp MCP server](https://mcprush.com/badge/ferrohttp-mcp/compact.svg)](https://mcprush.com/to/ferrohttp-mcp?ref=badge)
[![Privacy policy](https://img.shields.io/badge/privacy-policy-0d8f7d.svg)](PRIVACY.md)
[![Project page](https://img.shields.io/badge/project%20page-shenouda.nl-0d8f7d.svg)](https://www.shenouda.nl/ferrohttp/)

**Project page:** [www.shenouda.nl/ferrohttp/](https://www.shenouda.nl/ferrohttp/)

![ferrohttp demo](docs/assets/demo.gif)

</div>

---

## Why ferrohttp Exists

Modern API clients turned a simple job—sending HTTP requests and sharing collections with your team—into a 1 GB Electron app that demands a cloud login, traps requests in proprietary databases, and lags every time you launch it.

**ferrohttp** ships three tools powered by one fast Rust engine (`ferro-core`):

1. **A Native GPU Desktop Client (`ferrohttp-ui`):** Drawn directly on Metal / DirectX / Vulkan with **GPUI** (the GPU UI framework powering Zed)—no Chromium, no WebView, no login screen.
2. **A Headless CI Test Runner (`ferrohttp run`):** Run the exact same `.http` files in GitHub Actions or your terminal with inline `# @assert` checks (`status`, `latency_ms`, `json.path`, `header`, `body`).
3. **A Built-In MCP Server (`ferrohttp mcp`):** Let Claude Code, Codex CLI, Cursor, or Windsurf execute your saved requests and verify real endpoints—with `Authorization`, `Cookie`, and `X-Api-Key` headers automatically redacted.

---

## How ferrohttp Compares

| Capability | Postman | Bruno / Hoppscotch | **ferrohttp** |
| :--- | :--- | :--- | :--- |
| **UI Runtime** | Electron (Chromium) | Electron / Web | **Native Rust + GPUI (zero WebView)** |
| **Cloud Account Required** | Yes (core sync) | Optional | **Never (100% offline)** |
| **Collection Format** | Proprietary cloud/JSON | Custom `.bru` / JSON | **Standard Git-tracked `.http` + YAML** |
| **CI Assertion Runner** | Separate CLI (Newman) | Separate CLI | **Same binary (`ferrohttp run`)** |
| **AI Coding Agent MCP** | No | No | **Built-in (`ferrohttp mcp`, 4 tools)** |
| **TLS Stack** | Node / OpenSSL | Node / OpenSSL | **Pure-Rust `rustls` (zero OpenSSL)** |

---

## Quick Start (60 Seconds)

### 1. Download or Build
Download a prebuilt binary from [Releases](https://github.com/joe-shenouda/ferrohttp/releases), or build locally with stable Rust.

**Windows installer:** download ferrohttp-setup-v0.2.1.exe from [Releases](https://github.com/joe-shenouda/ferrohttp/releases/latest) and run it: it installs ferrohttp-ui.exe and ferrohttp.exe with Start Menu and optional desktop shortcuts. The installer includes `requests/00-starter.http` with ready-to-send public sample requests, and the desktop app falls back to built-in starter samples if no `.http` files are found in the workspace. The portable .tar.gz archives remain available. Installers are unsigned while code-signing certificate secrets are not configured, so Windows SmartScreen may show an "Unknown publisher" warning; verify the SHA-256 against the release checksums.

```bash
git clone https://github.com/joe-shenouda/ferrohttp.git
cd ferrohttp
cargo build --release -p ferro-cli
```

### 2. Write & Run Plain-Git Requests
Every collection is plain text you can review in Git pull requests (`requests/example.http`):

```http
### Health Check
# @assert status == 200
# @assert json.status == ok
# @assert latency_ms < 500
GET {{base_url}}/api/{{api_version}}/health
Accept: application/json

### Create Item
# @assert status == 201
# @assert json.created == true
POST {{base_url}}/api/{{api_version}}/items
Content-Type: application/json
Authorization: Bearer {{$env.API_TOKEN}}

{
  "name": "ferro-widget",
  "enabled": true
}
```

Execute from your terminal or CI (`0` = all assertions passed, `1` = assertion failed, `2` = config/transport error):

```bash
# List every discovered .http request in your repository
./target/release/ferrohttp list --root .

# Run one request or every collection against an environment
./target/release/ferrohttp run "Health Check" --root . --env local
./target/release/ferrohttp run --root . --env local --json
```

### 3. Chain a Captured Value into the Next Request

```http
### Login
# @capture token = json.access_token
# @capture trace = header.x-trace-id
POST https://api.example.com/login

### Profile
GET https://api.example.com/me
Authorization: Bearer {{token}}
X-Parent: {{trace}}
```

`ferrohttp run "Profile" --root .` resolves `{{token}}` and `{{trace}}` from the earlier response; captured values live only in memory. The desktop client pretty-prints JSON responses and offers secret-safe Copy as cURL (`Ctrl/Cmd+Shift+C`).

### 4. Migrate Off Postman, OpenAPI, or cURL in One Command

```bash
ferrohttp import postman collection.json -o requests/postman.http
ferrohttp import openapi openapi.json -o requests/openapi.http
ferrohttp import insomnia insomnia-export.json -o requests/insomnia.http
ferrohttp import curl 'curl -X POST https://example.com/items -H "Content-Type: application/json" -d "{\"ok\":true}"' -o requests/item.http
```

### 5. Launch the Native GPUI Desktop Client

```bash
cargo run --release -p ferro-ui -- .
```

**What `v0.1.0` includes visually:** Sidebar collection tree with color-coded HTTP method badges, top URL bar, keyboard-driven execution (`Ctrl/Cmd+Enter` sends, `Ctrl/Cmd+R` reloads `.http` edits from disk, `Up/Down` switches requests, `Ctrl/Cmd+Q` quits), live HTTP status/latency/byte metrics, inline PASS/FAIL assertion badges, and response viewer.

<details>
<summary><strong>Linux GPUI build dependencies (Debian/Ubuntu)</strong></summary>

```bash
sudo apt-get update && sudo apt-get install -y \
  libasound2-dev libfontconfig1-dev libwayland-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libxcb1-dev libx11-dev libvulkan-dev \
  libegl1-mesa-dev libgl1-mesa-dev
```

</details>

---

## Connect Your AI Coding Agent via MCP

Point Claude Code, Codex CLI, Cursor, or Windsurf at `ferrohttp mcp` so your coding agent can verify real endpoints instead of guessing whether its patch works:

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

| MCP Tool | Arguments | Behavior |
| :--- | :--- | :--- |
| `list_requests` | `{}` | Lists discovered `.http` request IDs, methods, URLs, and assertion counts. |
| `run_request` | `{"id": "...", "env": "local"}` | Runs one request and returns status, latency, redacted headers, body, and assertion results. |
| `run_collection` | `{"env": "local"}` | Runs every request in the workspace and returns a pass/fail summary. |
| `import_curl` | `{"name": "...", "curl": "..."}` | Converts a raw cURL string into formatted `.http` syntax. |

All four tools declare explicit MCP annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`, and `openWorldHint`): `list_requests` and `import_curl` are read-only local tools, while `run_request` and `run_collection` may execute arbitrary saved requests against external hosts and are annotated accordingly. Every tool is covered by black-box stdio tests.

Stdout is strictly reserved for JSON-RPC 2.0 frames; diagnostics go to stderr.

---

## Environments & Secret Hygiene

Commit non-secret hostnames in `.ferro/env.yaml`:

```yaml
default: local
environments:
  local:
    base_url: "http://127.0.0.1:8080"
    api_version: "v1"
```

Keep real credentials out of Git:
* Store local secrets in gitignored `.ferro/secrets.env` (`API_TOKEN=...`) or export them in your shell.
* Reference them via `{{$env.API_TOKEN}}`.
* **Precedence:** OS environment (`$env.`) > `.ferro/secrets.env` > active `.ferro/env.yaml` profile > file-local `@var`.
* **Automatic redaction:** `Authorization`, `Cookie`, `Set-Cookie`, `X-Api-Key`, and `Proxy-Authorization` headers are masked as `[REDACTED]` in reports and MCP tool responses.

---

<details>
<summary><strong>Workspace Architecture & Testing</strong> (click to expand)</summary>

| Crate | Type | Responsibility |
| :--- | :--- | :--- |
| `ferro-core` | Library | `.http` parser, variable/secret interpolation, `reqwest`/`rustls` executor, assertion engine, Postman/cURL/OpenAPI importers. |
| `ferro-cli` | Binary (`ferrohttp`) | Headless CI test runner, importers, and JSON-RPC 2.0 stdio MCP server (zero GPU/display deps). |
| `ferro-ui` | Binary (`ferrohttp-ui`) | Native GPUI desktop client (Metal / DirectX / Vulkan). |

Run tests (includes live local `TcpListener` HTTP mock server tests):

```bash
cargo test -p ferro-core -p ferro-cli
cargo check -p ferro-ui
```

</details>

<details>
<summary><strong>Assertions, CLI Reference & Project Layout</strong> (click to expand)</summary>

Requests in a file are separated by `### Name` headers. Supported assertion targets are `status`, `latency_ms`, `body`, `header.<name>`, and `json.<dot.path>`; supported operators are `==`, `!=`, `<`, `<=`, `>`, `>=`, and `contains`.

`--root` is global and may be placed before or after the subcommand. CLI subcommands: `list`, `run [target]`, `import postman|openapi|curl`, and `mcp`.

```text
ferrohttp/
├── Cargo.toml
├── AGENTS.md
├── CONTRIBUTING.md
├── CHANGELOG.md
├── SECURITY.md
├── docs/assets/demo.gif
├── .ferro/env.yaml
├── requests/example.http
├── .github/
│   ├── workflows/{ci,release,dependabot-auto-merge,scorecard}.yml
│   ├── dependabot.yml
│   ├── CODEOWNERS
│   ├── PULL_REQUEST_TEMPLATE.md
│   └── ISSUE_TEMPLATE/
└── crates/
    ├── ferro-core/src/{lib,model,parser,runner,importers}.rs
    ├── ferro-core/tests/integration.rs
    ├── ferro-cli/src/{main,mcp}.rs
    └── ferro-ui/src/main.rs
```

</details>

## Roadmap & Contributing

- [x] Plain-Git `.http` parser, variable/secret resolution, and `# @assert` engine
- [x] Postman v2.1, OpenAPI 3.x, and cURL importers
- [x] Built-in 4-tool stdio MCP server with automatic header redaction
- [x] Native Rust + GPUI desktop client (`v0.1.0`)
- [x] Request chaining via `# @capture <var> = json.<path>|header.<name>` across sequential requests
- [x] Insomnia v4 JSON importer (`ferrohttp import insomnia <file>`)
- [x] Two-space JSON pretty-printing and secret-safe Copy as cURL (`Ctrl/Cmd+Shift+C`) in `ferro-ui`
- [x] Root `SKILL.md` Agent Skill manifest (`npx skills add joe-shenouda/ferrohttp`)

See [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md), and [CHANGELOG.md](CHANGELOG.md). Licensed under **MIT**.