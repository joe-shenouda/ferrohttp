# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.1] - 2026-12-28

### Fixed

- Windows desktop app no longer opens to an empty "No .http files found" screen: the installer ships `requests/00-starter.http` plus `.ferro/env.yaml`, shortcuts start in the install folder, and `ferrohttp-ui` falls back to the embedded starter requests when no `.http` files exist.
- `ferrohttp-ui` now resolves its workspace from the current folder or the executable folder, and shows an actionable empty state with the workspace path and reload hint.
- Windows installer smoke test now verifies the installed starter requests are discovered by `ferrohttp list --root`.

## [0.2.0] - 2026-12-28

### Added

- Request chaining via `# @capture <var> = json.<path>|header.<name>` directives parsed in `ferro-core` and propagated across sequential requests in `ferro-cli` and `ferro-ui` (#6).
- Insomnia v4 JSON export importer (`ferrohttp import insomnia <file>`) in `ferro-core` and `ferro-cli` (#5).
- Two-space JSON response pretty-printing (with raw fallback) and secret-safe Copy-as-cURL (`Ctrl/Cmd+Shift+C`) preserving `{{$env.*}}` placeholders in `ferro-core` and `ferro-ui` (#7).
- Root `SKILL.md` Agent Skill manifest for `npx skills add joe-shenouda/ferrohttp`.
- Explicit MCP tool annotations (`title`, `readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`) on `list_requests`, `run_request`, `run_collection`, and `import_curl`.
- Black-box stdio MCP integration tests covering tool discovery, annotations, and all four tools by name.
- M8ven trust badge in the README.
- Dedicated project page at https://www.shenouda.nl/ferrohttp/ (source in `docs/shenouda-page/index.html`), with the Cargo/workspace Homepage now pointing there while Repository stays on GitHub.

### Changed

- Moved the macOS GPUI desktop check into its own macOS GPUI Desktop Check workflow (runs on PRs, main pushes and tags) so macOS runner queue cancellations no longer block the required ci-ok check on Ubuntu + Windows.

### Fixed

- Hardened the aggregate `ci-ok` job: it now always runs (`if: always()`) and fails unless every required job succeeded, so skipped or failed jobs can no longer satisfy branch protection or Dependabot auto-merge.

## [0.1.1] - 2026-12-18

### Changed

- Rewrote README with why-it-exists, comparison table, Quick Start, MCP/env sections and collapsed reference details; fixed the @host/base_url mismatch.
- CI now also builds and checks on macOS so Metal GPUI builds stay covered.
- Dependabot auto-merge now matches the real fetch-metadata update-type values and only auto-merges patch and minor updates (never major).

### Added

- Release workflow publishing prebuilt ferrohttp CLI and GPUI desktop archives for Linux x86_64, macOS arm64 and Windows x86_64.

## [0.1.0] - 2026-12-18

### Added

- Initial release: native Rust workspace with `ferro-core`, `ferro-cli` (`ferrohttp`) and the GPUI desktop client `ferro-ui` (`ferrohttp-ui`).
- `.http` parser, `{{var}}` / `{{$env.NAME}}` interpolation, plain-Git collection discovery, assertion engine (status, latency_ms, body, header.<name>, json.<path>; ==, !=, <, <=, >, >=, contains) and reqwest/rustls executor with redacted sensitive headers.
- Importers for Postman v2.1 JSON, OpenAPI 3.x JSON and raw cURL commands.
- Headless CLI (`list`, `run`, `import`, `mcp`) and JSON-RPC 2.0 stdio MCP server exposing `list_requests`, `run_request`, `run_collection` and `import_curl`.
- Cross-platform CI (Ubuntu and Windows) covering core/CLI tests, release CLI build and GPUI desktop check; 4 integration tests.
