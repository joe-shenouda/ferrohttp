# AGENTS.md
- Run core + CLI tests: cargo test -p ferro-core -p ferro-cli
- Check GPUI desktop app: cargo check -p ferro-ui
- Rules: Keep ferro-core 100% free of GPUI/display imports; never log to stdout in crates/ferro-cli/src/mcp.rs (stdout is JSON-RPC 2.0 only); add integration tests for every new assertion operator, importer, or MCP tool.
