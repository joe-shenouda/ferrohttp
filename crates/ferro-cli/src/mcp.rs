use anyhow::Result;
use ferro_core::importers::import_curl_command;
use ferro_core::runner::{build_http_client, execute_request};
use ferro_core::{discover_collections, find_request_by_id, load_merged_vars};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::Path;

pub async fn handle_mcp_request(root: &Path, req: &Value) -> Option<Value> {
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let id = req.get("id").cloned();

    // Notifications carry no "id" and receive no response
    let req_id = id?;

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "ferrohttp-mcp", "version": env!("CARGO_PKG_VERSION") }
        })),
        "tools/list" => Ok(json!({
            "tools": [
                {
                    "name": "list_requests",
                    "title": "List Requests",
                    "description": "List all Git-tracked .http API requests in the workspace",
                    "inputSchema": { "type": "object", "properties": {} },
                    "annotations": {
                        "readOnlyHint": true,
                        "destructiveHint": false,
                        "idempotentHint": true,
                        "openWorldHint": false
                    }
                },
                {
                    "name": "run_request",
                    "title": "Run Request",
                    "description": "Execute a saved .http request by id or name and evaluate its @assert rules",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "id": { "type": "string" },
                            "env": { "type": "string" }
                        },
                        "required": ["id"]
                    },
                    "annotations": {
                        "readOnlyHint": false,
                        "destructiveHint": true,
                        "idempotentHint": false,
                        "openWorldHint": true
                    }
                },
                {
                    "name": "run_collection",
                    "title": "Run Collection",
                    "description": "Execute all .http requests in the workspace and return pass/fail summary",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "env": { "type": "string" } }
                    },
                    "annotations": {
                        "readOnlyHint": false,
                        "destructiveHint": true,
                        "idempotentHint": false,
                        "openWorldHint": true
                    }
                },
                {
                    "name": "import_curl",
                    "title": "Import cURL",
                    "description": "Convert a raw cURL command into a clean .http request block",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string" },
                            "curl": { "type": "string" }
                        },
                        "required": ["name", "curl"]
                    },
                    "annotations": {
                        "readOnlyHint": true,
                        "destructiveHint": false,
                        "idempotentHint": true,
                        "openWorldHint": false
                    }
                }
            ]
        })),
        "tools/call" => dispatch_tool_call(root, req.get("params").unwrap_or(&Value::Null)).await,
        _ => Err(format!("Unsupported MCP method: {method}")),
    };

    Some(match result {
        Ok(val) => json!({ "jsonrpc": "2.0", "id": req_id, "result": val }),
        Err(msg) => json!({ "jsonrpc": "2.0", "id": req_id, "error": { "code": -32602, "message": msg } }),
    })
}

async fn dispatch_tool_call(root: &Path, params: &Value) -> std::result::Result<Value, String> {
    let tool = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params.get("arguments").unwrap_or(&Value::Null);

    match tool {
        "list_requests" => {
            let (_, cols) = discover_collections(root).map_err(|e| e.to_string())?;
            let list: Vec<Value> = cols.iter().flat_map(|c| &c.requests).map(|r| json!({
                "id": r.id, "name": r.name, "method": r.method.as_str(),
                "url": r.url, "assertions": r.assertions.len(), "file": r.file_path
            })).collect();
            let text = serde_json::to_string_pretty(&list).unwrap_or_default();
            Ok(json!({ "content": [{ "type": "text", "text": text }] }))
        }
        "run_request" => {
            let id = args.get("id").and_then(Value::as_str).ok_or("Missing 'id'")?;
            let env = args.get("env").and_then(Value::as_str);
            let (fvars, cols) = discover_collections(root).map_err(|e| e.to_string())?;
            let spec = find_request_by_id(&cols, id).ok_or_else(|| format!("Request not found: {id}"))?;
            let vars = load_merged_vars(root, env, &fvars).map_err(|e| e.to_string())?;
            let client = build_http_client(30).map_err(|e| e.to_string())?;
            let report = execute_request(&client, spec, &vars).await.map_err(|e| e.to_string())?;
            let text = serde_json::to_string_pretty(&report).unwrap_or_default();
            Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": !report.all_passed }))
        }
        "run_collection" => {
            let env = args.get("env").and_then(Value::as_str);
            let (fvars, cols) = discover_collections(root).map_err(|e| e.to_string())?;
            let vars = load_merged_vars(root, env, &fvars).map_err(|e| e.to_string())?;
            let client = build_http_client(30).map_err(|e| e.to_string())?;
            let mut reports = Vec::new();
            for req in cols.iter().flat_map(|c| &c.requests) {
                reports.push(execute_request(&client, req, &vars).await.map_err(|e| e.to_string())?);
            }
            let all_ok = reports.iter().all(|r| r.all_passed);
            let text = serde_json::to_string_pretty(&json!({ "all_passed": all_ok, "count": reports.len(), "reports": reports })).unwrap_or_default();
            Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": !all_ok }))
        }
        "import_curl" => {
            let name = args.get("name").and_then(Value::as_str).unwrap_or("Imported Request");
            let curl = args.get("curl").and_then(Value::as_str).ok_or("Missing 'curl'")?;
            let http_block = import_curl_command(name, curl).map_err(|e| e.to_string())?;
            Ok(json!({ "content": [{ "type": "text", "text": http_block }] }))
        }
        _ => Err(format!("Unknown MCP tool: {tool}")),
    }
}

pub async fn run_stdio_mcp(root: &Path) -> Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() { continue; }
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            eprintln!("[ferrohttp-mcp] Ignored malformed JSON-RPC frame");
            continue;
        };
        if let Some(resp) = handle_mcp_request(root, &req).await {
            writeln!(stdout, "{}", serde_json::to_string(&resp)?)?;
            stdout.flush()?;
        }
    }
    Ok(())
}
