# Privacy Policy

Last updated: 21 December 2026

**ferrohttp** (the native `ferrohttp` desktop API client, the headless `ferrohttp` CLI runner and the `ferrohttp mcp` stdio MCP server) is a local-first developer tool published by Joseph Shenouda at https://github.com/joe-shenouda/ferrohttp. It runs on your machine and does not collect, transmit, or sell personal data.

## What ferrohttp does not do

- No telemetry, analytics, crash reporting, or usage tracking.
- No developer-operated servers, cloud sync, or remote storage: every request is stored as a plain `.http` file in the Git repository you choose to keep it in.
- No user accounts, sign-in, authentication tokens, or third-party service integrations.
- It does not upload your request files, environment variables, response bodies, or test results anywhere on its own.

## Network activity

ferrohttp sends HTTP requests only when you run them, and only to the endpoints defined in your own `.http` files. The traffic goes directly from your machine to that endpoint; it does not pass through any service operated by the author. Secret values you keep in local environment files stay on your machine and are not logged.

## Data on your machine

- Request collections, variables and environments live in files you control (typically inside your Git repository); the desktop client stores its settings locally.
- The MCP server (`ferrohttp mcp`) speaks JSON-RPC 2.0 over stdin/stdout, exposes four annotated tools (listing requests, running a request or a collection and importing a cURL command), and never opens a network listener. Its only outbound traffic is the requests you ask it to run.

## Distribution

Prebuilt binaries and source are published on GitHub releases. The MCP server manifest is published on the official MCP Registry. Those platforms process downloads under their own privacy policies.

## Data retention and deletion

Nothing is stored on any server operated by the author. Local settings and files can be removed by deleting them or uninstalling the client.

## Contact

Questions about this policy: Joseph Shenouda, info@shenouda.nl, or open an issue at https://github.com/joe-shenouda/ferrohttp/issues.
