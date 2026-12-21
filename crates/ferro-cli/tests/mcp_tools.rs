use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const BIN: &str = env!("CARGO_BIN_EXE_ferrohttp");

struct TempWorkspace {
    path: PathBuf,
}

impl TempWorkspace {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ferrohttp-mcp-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(path.join("requests")).unwrap();
        std::fs::create_dir_all(path.join(".ferro")).unwrap();
        Self { path }
    }

    fn write(&self, relative: &str, content: &str) {
        let full = self.path.join(relative);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(full, content).unwrap();
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

struct MockServer {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl MockServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            for incoming in listener.incoming() {
                if stop_flag.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(mut stream) = incoming {
                    handle_connection(&mut stream);
                }
            }
        });
        Self {
            addr,
            stop,
            handle: Some(handle),
        }
    }

    fn base_url(&self) -> String {
        format!("http://{}", self.addr)
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Wake the blocking accept loop so it can observe the stop flag and exit.
        let _ = TcpStream::connect(self.addr);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn handle_connection(stream: &mut TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let body = r#"{"status":"ok","tool":"mock"}"#;
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nSet-Cookie: session=secret-mcp\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn run_mcp(workspace: &Path, frames: &[Value]) -> Vec<Value> {
    let input = frames
        .iter()
        .map(|frame| serde_json::to_string(frame).unwrap())
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let mut child = Command::new(BIN)
        .args(["mcp", "--root"])
        .arg(workspace)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn ferrohttp mcp");
    child
        .stdin
        .take()
        .expect("piped stdin")
        .write_all(input.as_bytes())
        .expect("write JSON-RPC frames");
    let output = child.wait_with_output().expect("wait for ferrohttp mcp");
    assert!(
        output.status.success(),
        "ferrohttp mcp exited with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("valid JSON-RPC response frame"))
        .collect()
}

fn tool_call(id: u64, name: &str, arguments: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments }
    })
}

fn tool_text(response: &Value) -> &str {
    response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("missing text content in response: {response}"))
}

fn seed_workspace(workspace: &TempWorkspace, base_url: &str) {
    workspace.write(
        ".ferro/env.yaml",
        &format!(
            "default: local\nenvironments:\n  local:\n    base_url: \"{base_url}\"\n    api_version: \"v1\"\n"
        ),
    );
    workspace.write(
        "requests/health.http",
        "### Health Check\n# @assert status == 200\n# @assert json.status == ok\nGET {{base_url}}/api/{{api_version}}/health\nAccept: application/json\n",
    );
    workspace.write(
        "requests/ping.http",
        "### Ping\n# @assert status == 200\n# @assert json.tool == mock\nGET {{base_url}}/api/{{api_version}}/ping\n",
    );
}

#[test]
fn tools_list_declares_explicit_annotations_for_every_tool() {
    let workspace = TempWorkspace::new("annotations");
    let responses = run_mcp(
        workspace.path(),
        &[
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        ],
    );
    assert_eq!(responses.len(), 2);
    assert_eq!(
        responses[0]["result"]["serverInfo"]["name"],
        "ferrohttp-mcp"
    );

    let tools = responses[1]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 4);

    let expected = [
        ("list_requests", true, false, true, false),
        ("run_request", false, true, false, true),
        ("run_collection", false, true, false, true),
        ("import_curl", true, false, true, false),
    ];
    for (name, read_only, destructive, idempotent, open_world) in expected {
        let tool = tools
            .iter()
            .find(|tool| tool["name"] == name)
            .unwrap_or_else(|| panic!("missing tool {name}"));
        assert!(tool["title"].is_string(), "{name} must declare a title");
        let annotations = tool["annotations"]
            .as_object()
            .unwrap_or_else(|| panic!("{name} is missing annotations"));
        for (key, want) in [
            ("readOnlyHint", read_only),
            ("destructiveHint", destructive),
            ("idempotentHint", idempotent),
            ("openWorldHint", open_world),
        ] {
            let value = annotations
                .get(key)
                .unwrap_or_else(|| panic!("{name} is missing {key}"));
            assert!(value.is_boolean(), "{name}.{key} must be a boolean");
            assert_eq!(value.as_bool(), Some(want), "{name}.{key}");
        }
    }
}

#[test]
fn list_requests_returns_discovered_workspace_requests() {
    let workspace = TempWorkspace::new("list");
    seed_workspace(&workspace, "http://127.0.0.1:9");
    let responses = run_mcp(
        workspace.path(),
        &[tool_call(1, "list_requests", json!({}))],
    );
    let list: Value = serde_json::from_str(tool_text(&responses[0])).unwrap();
    let requests = list.as_array().unwrap();
    assert_eq!(requests.len(), 2);
    let health = requests
        .iter()
        .find(|request| request["name"] == "Health Check")
        .expect("health request listed");
    assert_eq!(health["method"], "GET");
    assert_eq!(health["assertions"], 2);
    assert!(health["url"]
        .as_str()
        .unwrap()
        .contains("/api/{{api_version}}/health"));
    assert!(health["id"].as_str().unwrap().contains("health-check"));
}

#[test]
fn run_request_executes_saved_request_and_redacts_sensitive_headers() {
    let server = MockServer::start();
    let workspace = TempWorkspace::new("run-one");
    seed_workspace(&workspace, &server.base_url());
    let responses = run_mcp(
        workspace.path(),
        &[tool_call(
            1,
            "run_request",
            json!({"id": "Health Check", "env": "local"}),
        )],
    );
    assert_eq!(responses[0]["result"]["isError"], false);
    let report: Value = serde_json::from_str(tool_text(&responses[0])).unwrap();
    assert_eq!(report["status_code"], 200);
    assert_eq!(report["all_passed"], true);
    assert_eq!(report["response_headers"]["set-cookie"], "[REDACTED]");
}

#[test]
fn run_collection_executes_all_requests_and_returns_summary() {
    let server = MockServer::start();
    let workspace = TempWorkspace::new("run-all");
    seed_workspace(&workspace, &server.base_url());
    let responses = run_mcp(
        workspace.path(),
        &[tool_call(1, "run_collection", json!({"env": "local"}))],
    );
    assert_eq!(
        responses[0]["result"]["isError"], false,
        "unexpected run_collection response: {}",
        responses[0]
    );
    let summary: Value = serde_json::from_str(tool_text(&responses[0])).unwrap();
    assert_eq!(summary["all_passed"], true);
    assert_eq!(summary["count"], 2);
    let reports = summary["reports"].as_array().unwrap();
    assert_eq!(reports.len(), 2);
    for report in reports {
        assert_eq!(report["all_passed"], true);
        assert_eq!(report["response_headers"]["set-cookie"], "[REDACTED]");
    }
}

#[test]
fn import_curl_converts_command_into_http_block() {
    let workspace = TempWorkspace::new("curl");
    let curl = r#"curl -X POST https://api.example.com/v1/items -H "Content-Type: application/json" -H "Authorization: Bearer $API_TOKEN" -d '{"ok":true}'"#;
    let responses = run_mcp(
        workspace.path(),
        &[tool_call(
            1,
            "import_curl",
            json!({"name": "Create Item", "curl": curl}),
        )],
    );
    let block = tool_text(&responses[0]);
    assert!(block.starts_with("### Create Item\nPOST https://api.example.com/v1/items\n"));
    assert!(block.contains("Content-Type: application/json"));
    assert!(block.contains("Authorization: Bearer $API_TOKEN"));
    assert!(block.contains(r#"{"ok":true}"#));
}
