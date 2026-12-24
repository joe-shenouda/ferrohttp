use anyhow::{anyhow, Context, Result};
use serde_json::Value;

fn format_http_block(name: &str, method: &str, url: &str, headers: &[(String, String)], body: Option<&str>) -> String {
    let mut out = format!("### {name}\n{} {url}\n", method.to_ascii_uppercase());
    for (k, v) in headers {
        out.push_str(&format!("{k}: {v}\n"));
    }
    if let Some(b) = body {
        let trimmed = b.trim();
        if !trimmed.is_empty() {
            out.push('\n');
            out.push_str(trimmed);
            out.push('\n');
        }
    }
    out.push('\n');
    out
}

fn collect_postman_items(items: &[Value], prefix: &str, out: &mut String) {
    for item in items {
        let name = item.get("name").and_then(Value::as_str).unwrap_or("Unnamed");
        let full_name = if prefix.is_empty() { name.to_string() } else { format!("{prefix} / {name}") };
        if let Some(children) = item.get("item").and_then(Value::as_array) {
            collect_postman_items(children, &full_name, out);
            continue;
        }
        let Some(req) = item.get("request") else { continue };
        let method = req.get("method").and_then(Value::as_str).unwrap_or("GET");
        let url = match req.get("url") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Object(obj)) => obj.get("raw").and_then(Value::as_str).unwrap_or("").to_string(),
            _ => String::new(),
        };
        if url.is_empty() { continue; }
        let mut headers = Vec::new();
        if let Some(h_arr) = req.get("header").and_then(Value::as_array) {
            for h in h_arr {
                if h.get("disabled").and_then(Value::as_bool) == Some(true) { continue; }
                if let (Some(k), Some(v)) = (h.get("key").and_then(Value::as_str), h.get("value").and_then(Value::as_str)) {
                    headers.push((k.to_string(), v.to_string()));
                }
            }
        }
        let body = req.get("body").and_then(|b| b.get("raw")).and_then(Value::as_str);
        out.push_str(&format_http_block(&full_name, method, &url, &headers, body));
    }
}

/// Convert a Postman Collection v2.1 JSON document into a plain-Git .http file.
pub fn import_postman_v21(json_text: &str) -> Result<String> {
    let root: Value = serde_json::from_str(json_text).context("Invalid Postman JSON")?;
    let items = root.get("item").and_then(Value::as_array)
        .ok_or_else(|| anyhow!("Postman collection missing top-level 'item' array"))?;
    let mut out = String::new();
    collect_postman_items(items, "", &mut out);
    Ok(out)
}

fn tokenize_shell(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some('\'') => cur.push(ch),
            Some('"') => {
                if ch == '\\' {
                    if let Some(n) = chars.next() { cur.push(n); }
                } else {
                    cur.push(ch);
                }
            }
            Some(_) => cur.push(ch),
            None => match ch {
                '\'' | '"' => quote = Some(ch),
                '\\' => {
                    if let Some(n) = chars.next() {
                        if n != '\n' { cur.push(n); }
                    }
                }
                c if c.is_whitespace() => {
                    if !cur.is_empty() { tokens.push(std::mem::take(&mut cur)); }
                }
                _ => cur.push(ch),
            },
        }
    }
    if !cur.is_empty() { tokens.push(cur); }
    tokens
}

/// Convert a raw `curl ...` command string into a .http request block.
pub fn import_curl_command(name: &str, curl_cmd: &str) -> Result<String> {
    let tokens = tokenize_shell(curl_cmd);
    let mut method: Option<String> = None;
    let mut url: Option<String> = None;
    let mut headers: Vec<(String, String)> = Vec::new();
    let mut body: Option<String> = None;

    let mut i = 0;
    while i < tokens.len() {
        let tok = tokens[i].as_str();
        match tok {
            "curl" => {}
            "-X" | "--request" => {
                i += 1;
                if let Some(m) = tokens.get(i) { method = Some(m.clone()); }
            }
            "-H" | "--header" => {
                i += 1;
                if let Some(h) = tokens.get(i) {
                    if let Some((k, v)) = h.split_once(':') {
                        headers.push((k.trim().to_string(), v.trim().to_string()));
                    }
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" => {
                i += 1;
                if let Some(d) = tokens.get(i) {
                    body = Some(d.clone());
                    if method.is_none() { method = Some("POST".to_string()); }
                }
            }
            t if t.starts_with("http://") || t.starts_with("https://") => url = Some(t.to_string()),
            _ => {}
        }
        i += 1;
    }

    let final_url = url.ok_or_else(|| anyhow!("No http(s) URL found in cURL command"))?;
    let final_method = method.unwrap_or_else(|| "GET".to_string());
    Ok(format_http_block(name, &final_method, &final_url, &headers, body.as_deref()))
}

/// Convert an OpenAPI 3.0 / 3.1 JSON specification into a .http collection file.
pub fn import_openapi_json(json_text: &str) -> Result<String> {
    let root: Value = serde_json::from_str(json_text).context("Invalid OpenAPI JSON")?;
    let base = root.get("servers").and_then(Value::as_array)
        .and_then(|s| s.first()).and_then(|s| s.get("url")).and_then(Value::as_str)
        .unwrap_or("{{base_url}}");
    let paths = root.get("paths").and_then(Value::as_object)
        .ok_or_else(|| anyhow!("OpenAPI spec missing 'paths' object"))?;

    let mut out = format!("@base_url = {base}\n\n");
    for (path_key, item) in paths {
        let Some(methods_obj) = item.as_object() else { continue };
        for (method, op) in methods_obj {
            if !["get", "post", "put", "patch", "delete"].contains(&method.as_str()) { continue; }
            let summary = op.get("summary").or_else(|| op.get("operationId"))
                .and_then(Value::as_str).unwrap_or(path_key);
            let url = format!("{{{{base_url}}}}{path_key}");
            let mut headers = vec![("Accept".to_string(), "application/json".to_string())];
            let body = if ["post", "put", "patch"].contains(&method.as_str()) {
                headers.push(("Content-Type".to_string(), "application/json".to_string()));
                Some("{}")
            } else {
                None
            };
            out.push_str(&format_http_block(summary, method, &url, &headers, body));
        }
    }
    Ok(out)
}

/// Convert an Insomnia v4 JSON export into a plain-Git .http collection file.
pub fn import_insomnia_v4(json_text: &str) -> Result<String> {
    let root: Value = serde_json::from_str(json_text).context("Invalid Insomnia v4 JSON")?;
    let resources = root
        .get("resources")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("Insomnia v4 export missing top-level 'resources' array"))?;

    let mut out = String::new();
    for res in resources {
        if res.get("_type").and_then(Value::as_str) == Some("environment") {
            if let Some(data) = res.get("data").and_then(Value::as_object) {
                for (k, v) in data {
                    if let Some(val_str) = v.as_str() {
                        out.push_str(&format!("@{k} = {val_str}\n"));
                    }
                }
            }
        }
    }
    if !out.is_empty() {
        out.push('\n');
    }

    for res in resources {
        if res.get("_type").and_then(Value::as_str) != Some("request") {
            continue;
        }
        let name = res
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Unnamed Request");
        let method = res.get("method").and_then(Value::as_str).unwrap_or("GET");
        let url = res.get("url").and_then(Value::as_str).unwrap_or("");
        if url.is_empty() {
            continue;
        }
        let mut headers = Vec::new();
        if let Some(h_arr) = res.get("headers").and_then(Value::as_array) {
            for h in h_arr {
                if h.get("disabled").and_then(Value::as_bool) == Some(true) {
                    continue;
                }
                if let (Some(k), Some(v)) = (
                    h.get("name").and_then(Value::as_str),
                    h.get("value").and_then(Value::as_str),
                ) {
                    if !k.is_empty() {
                        headers.push((k.to_string(), v.to_string()));
                    }
                }
            }
        }
        let body = res
            .get("body")
            .and_then(|b| b.get("text"))
            .and_then(Value::as_str);
        out.push_str(&format_http_block(name, method, url, &headers, body));
    }

    Ok(out)
}
