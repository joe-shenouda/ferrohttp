use ferro_core::find_request_by_id;
use ferro_core::importers::{import_curl_command, import_openapi_json, import_postman_v21};
use ferro_core::model::{AssertionSpec, CollectionFile};
use ferro_core::parser::{interpolate, parse_http_file};
use ferro_core::runner::{build_http_client, evaluate_assertion, execute_request};
use std::collections::BTreeMap;
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[test]
fn parses_http_file_and_interpolates_variables() {
    let raw = r#"
@host = http://127.0.0.1:9000

### Get Users
# @assert status == 200
# @assert json.count == 2
GET {{host}}/users
Accept: application/json
"#;
    let (vars, reqs) = parse_http_file(Path::new("users.http"), raw).unwrap();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].name, "Get Users");
    assert_eq!(reqs[0].assertions.len(), 2);
    assert_eq!(interpolate(&reqs[0].url, &vars), "http://127.0.0.1:9000/users");
}

#[tokio::test]
async fn executes_live_http_request_and_verifies_assertions_and_redaction() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf).await;
            let body = r#"{"status":"ok","items":[10,20]}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nSet-Cookie: session=secret123\r\nContent-Length: {}\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = sock.write_all(resp.as_bytes()).await;
        }
    });

    let raw = format!(
        "### Health\n# @assert status == 200\n# @assert json.status == ok\n# @assert json.items.1 == 20\n# @assert latency_ms < 2000\nGET http://{addr}/health\n"
    );
    let (_, reqs) = parse_http_file(Path::new("health.http"), &raw).unwrap();
    let client = build_http_client(5).unwrap();
    let report = execute_request(&client, &reqs[0], &BTreeMap::new()).await.unwrap();

    assert!(report.all_passed, "Assertions failed: {:?}", report.assertions);
    assert_eq!(report.status_code, 200);
    assert_eq!(report.response_headers.get("set-cookie").map(String::as_str), Some("[REDACTED]"));
}

#[test]
fn converts_postman_curl_and_openapi_to_valid_http() {
    let postman = r#"{"item":[{"name":"List","request":{"method":"GET","url":"https://api.example.com/v1/list"}}]}"#;
    let p_http = import_postman_v21(postman).unwrap();
    let (_, p_reqs) = parse_http_file(Path::new("p.http"), &p_http).unwrap();
    assert_eq!(p_reqs.len(), 1);

    let curl = r#"curl -X POST https://api.example.com/v1/items -H "Content-Type: application/json" -d '{"ok":true}'"#;
    let c_http = import_curl_command("Create", curl).unwrap();
    let (_, c_reqs) = parse_http_file(Path::new("c.http"), &c_http).unwrap();
    assert_eq!(c_reqs[0].method.as_str(), "POST");
    assert_eq!(c_reqs[0].body.as_deref(), Some(r#"{"ok":true}"#));

    let openapi = r#"{"servers":[{"url":"https://api.example.com"}],"paths":{"/ping":{"get":{"summary":"Ping"}}}}"#;
    let o_http = import_openapi_json(openapi).unwrap();
    let (_, o_reqs) = parse_http_file(Path::new("o.http"), &o_http).unwrap();
    assert_eq!(o_reqs[0].name, "Ping");
}

#[test]
fn unicode_preview_is_char_safe_and_lookup_matches_name_substring() {
    let spec = AssertionSpec {
        raw: "body contains needle".to_string(),
        target: "body".to_string(),
        operator: "contains".to_string(),
        expected: "needle".to_string(),
    };
    let long_body = format!("{}needle", "é".repeat(200));
    let result = evaluate_assertion(&spec, 200, 10, &BTreeMap::new(), &long_body, None);
    assert!(result.passed);
    assert!(result.actual.ends_with("..."));
    assert!(result.actual.is_char_boundary(result.actual.len() - 3));

    let (_, reqs) = parse_http_file(
        Path::new("lookup.http"),
        "### Create Item\nPOST https://example.com/items\n",
    )
    .unwrap();
    let cols = vec![CollectionFile {
        path: Path::new("lookup.http").to_path_buf(),
        requests: reqs,
    }];
    assert_eq!(
        find_request_by_id(&cols, "create").map(|r| r.name.as_str()),
        Some("Create Item")
    );
}
