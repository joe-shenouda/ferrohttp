---
name: ferrohttp
description: Local-first Git-native API client CLI, assertion runner, importer (Postman/OpenAPI/Insomnia/cURL), and stdio MCP server backed by plain-text .http files. Use to run chained API requests with @capture/@assert rules or inspect collections offline.
---

# ferrohttp

Native Rust + GPUI desktop API client, headless CI assertion runner, and 4-tool stdio MCP server backed by plain-Git `.http` collections.

## Common Commands

- **List discovered requests:** `ferrohttp list`
- **Run all requests with `# @capture` chaining and `# @assert` checks:** `ferrohttp run --env local --json`
- **Import collections into plain `.http` files:**
  - `ferrohttp import postman collection.json -o requests/postman.http`
  - `ferrohttp import openapi openapi.json -o requests/api.http`
  - `ferrohttp import insomnia insomnia.json -o requests/insomnia.http`
  - `ferrohttp import curl "curl -X GET https://api.example.com/health" -o requests/health.http`
- **Start stdio MCP server:** `ferrohttp mcp` (`list_requests`, `import_curl`, `run_request`, `run_collection`)
