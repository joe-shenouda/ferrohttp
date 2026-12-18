use crate::model::{AssertionResult, AssertionSpec, ExecutionReport, HttpMethod, RequestSpec};
use crate::parser::interpolate;
use anyhow::{Context, Result};
use reqwest::{Client, Method};
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const REDACTED_HEADERS: &[&str] = &[
    "authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "proxy-authorization",
];

pub fn build_http_client(timeout_secs: u64) -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent("ferrohttp/0.1.0")
        .build()
        .context("Failed to initialize rustls HTTP client")
}

fn to_reqwest_method(m: &HttpMethod) -> Method {
    match m {
        HttpMethod::Get => Method::GET,
        HttpMethod::Post => Method::POST,
        HttpMethod::Put => Method::PUT,
        HttpMethod::Patch => Method::PATCH,
        HttpMethod::Delete => Method::DELETE,
        HttpMethod::Head => Method::HEAD,
        HttpMethod::Options => Method::OPTIONS,
    }
}

fn json_path_lookup<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    let mut cur = root;
    for seg in path.split('.') {
        if let Ok(idx) = seg.parse::<usize>() {
            cur = cur.get(idx)?;
        } else {
            cur = cur.get(seg)?;
        }
    }
    Some(cur)
}

fn value_to_scalar(val: &Value) -> String {
    match val {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        other => other.to_string(),
    }
}

fn compare_values(actual: &str, op: &str, expected: &str) -> bool {
    match op {
        "==" => actual == expected,
        "!=" => actual != expected,
        "contains" => actual.contains(expected),
        "<" | "<=" | ">" | ">=" => {
            let (Ok(a), Ok(e)) = (actual.parse::<f64>(), expected.parse::<f64>()) else {
                return false;
            };
            match op {
                "<" => a < e,
                "<=" => a <= e,
                ">" => a > e,
                ">=" => a >= e,
                _ => false,
            }
        }
        _ => false,
    }
}

pub fn evaluate_assertion(
    spec: &AssertionSpec,
    status_code: u16,
    latency_ms: u64,
    headers: &BTreeMap<String, String>,
    body: &str,
    parsed_json: Option<&Value>,
) -> AssertionResult {
    let actual = if spec.target == "status" {
        status_code.to_string()
    } else if spec.target == "latency_ms" {
        latency_ms.to_string()
    } else if spec.target == "body" {
        body.to_string()
    } else if let Some(h_name) = spec.target.strip_prefix("header.") {
        let lower = h_name.to_ascii_lowercase();
        headers
            .iter()
            .find(|(k, _)| k.to_ascii_lowercase() == lower)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| "<missing>".to_string())
    } else if let Some(j_path) = spec.target.strip_prefix("json.") {
        parsed_json
            .and_then(|root| json_path_lookup(root, j_path))
            .map(value_to_scalar)
            .unwrap_or_else(|| "<missing>".to_string())
    } else {
        "<unsupported_target>".to_string()
    };

    let passed = compare_values(&actual, &spec.operator, &spec.expected);
    let actual_preview = match actual.char_indices().nth(120) {
        Some((cut, _)) => format!("{}...", &actual[..cut]),
        None => actual,
    };
    AssertionResult {
        raw: spec.raw.clone(),
        passed,
        actual: actual_preview,
        expected: spec.expected.clone(),
    }
}

pub async fn execute_request(
    client: &Client,
    spec: &RequestSpec,
    vars: &BTreeMap<String, String>,
) -> Result<ExecutionReport> {
    let resolved_url = interpolate(&spec.url, vars);
    let mut builder = client.request(to_reqwest_method(&spec.method), &resolved_url);

    for (k, v) in &spec.headers {
        let resolved_val = interpolate(v, vars);
        builder = builder.header(k, resolved_val);
    }
    if let Some(body_tpl) = &spec.body {
        builder = builder.body(interpolate(body_tpl, vars));
    }

    let started = Instant::now();
    let resp = builder
        .send()
        .await
        .with_context(|| format!("HTTP {} {} failed", spec.method.as_str(), resolved_url))?;
    let status_code = resp.status().as_u16();

    let mut response_headers = BTreeMap::new();
    for (k, v) in resp.headers() {
        let key_str = k.as_str().to_string();
        let val_str = if REDACTED_HEADERS.contains(&key_str.to_ascii_lowercase().as_str()) {
            "[REDACTED]".to_string()
        } else {
            v.to_str().unwrap_or("<binary>").to_string()
        };
        response_headers.insert(key_str, val_str);
    }

    let bytes = resp.bytes().await.context("Reading response body")?;
    let latency_ms = started.elapsed().as_millis() as u64;
    let response_bytes = bytes.len();
    let response_body = String::from_utf8_lossy(&bytes).to_string();
    let parsed_json: Option<Value> = serde_json::from_str(&response_body).ok();

    let assertions: Vec<AssertionResult> = spec
        .assertions
        .iter()
        .map(|a| {
            evaluate_assertion(
                a,
                status_code,
                latency_ms,
                &response_headers,
                &response_body,
                parsed_json.as_ref(),
            )
        })
        .collect();
    let all_passed = assertions.iter().all(|a| a.passed);

    Ok(ExecutionReport {
        request_id: spec.id.clone(),
        request_name: spec.name.clone(),
        method: spec.method.as_str().to_string(),
        resolved_url,
        status_code,
        latency_ms,
        response_bytes,
        response_headers,
        response_body,
        assertions,
        all_passed,
    })
}
