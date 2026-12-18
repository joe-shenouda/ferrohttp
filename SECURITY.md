# SECURITY.md
1. Zero Cloud & Zero Telemetry: ferrohttp never phones home, requires no account, and opens network connections strictly to URLs explicitly executed by the user.
2. Secret Isolation: Never commit .ferro/secrets.env (enforced in .gitignore). Sensitive headers (Authorization, Cookie, Set-Cookie, X-Api-Key) are redacted in CLI/MCP output.
3. Pure-Rust TLS: Uses rustls-tls via reqwest with no system OpenSSL dependency.
