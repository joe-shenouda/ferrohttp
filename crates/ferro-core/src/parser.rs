
use crate::model::{AssertionSpec, CaptureSpec, EnvFile, HttpMethod, RequestSpec};
use anyhow::{anyhow, Context, Result};
use std::collections::BTreeMap;
use std::path::Path;

pub fn parse_assertion(raw_expr: &str) -> Result<AssertionSpec> {
    let trimmed = raw_expr.trim();
    for op in ["==", "!=", "<=", ">=", "<", ">", " contains "] {
        if let Some((lhs, rhs)) = trimmed.split_once(op) {
            return Ok(AssertionSpec {
                raw: trimmed.to_string(),
                target: lhs.trim().to_string(),
                operator: op.trim().to_string(),
                expected: rhs.trim().trim_matches('"').trim_matches('\'').to_string(),
            });
        }
    }
    Err(anyhow!("Invalid @assert expression: '{trimmed}'"))
}

pub fn parse_capture(raw_expr: &str) -> Result<CaptureSpec> {
    let trimmed = raw_expr.trim();
    let (lhs, rhs) = trimmed
        .split_once('=')
        .ok_or_else(|| anyhow!("Invalid @capture expression: '{trimmed}'"))?;
    let var_name = lhs.trim();
    let target = rhs.trim();
    if var_name.is_empty()
        || (!target.starts_with("json.") && !target.starts_with("header."))
    {
        return Err(anyhow!(
            "Invalid @capture expression (expected '<var> = json.<path>|header.<name>'): '{trimmed}'"
        ));
    }
    Ok(CaptureSpec {
        var_name: var_name.to_string(),
        target: target.to_string(),
    })
}

fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

pub fn parse_http_file(path: &Path, content: &str) -> Result<(BTreeMap<String, String>, Vec<RequestSpec>)> {
    let mut file_vars = BTreeMap::new();
    let mut requests = Vec::new();
    let file_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("req");

    let mut blocks: Vec<(String, Vec<&str>)> = Vec::new();
    let mut cur_name = String::new();
    let mut cur_lines: Vec<&str> = Vec::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("###") {
            if !cur_lines.is_empty() {
                blocks.push((cur_name.clone(), std::mem::take(&mut cur_lines)));
            }
            cur_name = rest.trim().to_string();
        } else {
            cur_lines.push(line);
        }
    }
    if !cur_lines.is_empty() {
        blocks.push((cur_name, cur_lines));
    }

    for (idx, (raw_name, lines)) in blocks.into_iter().enumerate() {
        let mut method_url: Option<(HttpMethod, String)> = None;
        let mut headers = BTreeMap::new();
        let mut assertions = Vec::new();
        let mut captures = Vec::new();
        let mut body_lines: Vec<&str> = Vec::new();
        let mut in_body = false;

        for line in lines {
            let trimmed = line.trim();
            if !in_body {
                if method_url.is_none() {
                    if trimmed.is_empty() {
                        continue;
                    }
                    if let Some(var_def) = trimmed.strip_prefix('@') {
                        if let Some((k, v)) = var_def.split_once('=') {
                            file_vars.insert(k.trim().to_string(), v.trim().to_string());
                            continue;
                        }
                    }
                    if let Some(comment) = trimmed.strip_prefix('#').or_else(|| trimmed.strip_prefix("//")) {
                        let c = comment.trim();
                        if let Some(expr) = c.strip_prefix("@assert") {
                            assertions.push(parse_assertion(expr)?);
                        } else if let Some(expr) = c.strip_prefix("@capture") {
                            captures.push(parse_capture(expr)?);
                        }
                        continue;
                    }
                    let mut parts = trimmed.splitn(2, char::is_whitespace);
                    let m_str = parts.next().unwrap_or("");
                    let u_str = parts.next().unwrap_or("").trim();
                    if let Some(method) = HttpMethod::from_str_ci(m_str) {
                        if u_str.is_empty() {
                            return Err(anyhow!("Missing URL after method {} in {}", m_str, path.display()));
                        }
                        // Strip optional trailing HTTP/1.1 token
                        let clean_url = u_str.split_whitespace().next().unwrap_or(u_str).to_string();
                        method_url = Some((method, clean_url));
                        continue;
                    }
                } else {
                    if trimmed.is_empty() {
                        in_body = true;
                        continue;
                    }
                    if trimmed.starts_with('#') || trimmed.starts_with("//") {
                        continue;
                    }
                    if let Some((k, v)) = line.split_once(':') {
                        headers.insert(k.trim().to_string(), v.trim().to_string());
                    }
                }
            } else {
                body_lines.push(line);
            }
        }

        if let Some((method, url)) = method_url {
            let name = if raw_name.is_empty() {
                format!("{} {}", method.as_str(), url)
            } else {
                raw_name
            };
            let id = format!("{}:{}:{}", file_stem, idx + 1, slugify(&name));
            let body_joined = body_lines.join("\n").trim().to_string();
            requests.push(RequestSpec {
                id,
                name,
                file_path: path.to_path_buf(),
                method,
                url,
                headers,
                body: if body_joined.is_empty() { None } else { Some(body_joined) },
                assertions,
                captures,
            });
        }
    }

    Ok((file_vars, requests))
}

pub fn load_env_vars(workspace_root: &Path, env_name: Option<&str>) -> Result<BTreeMap<String, String>> {
    let mut vars = BTreeMap::new();
    let env_yaml = workspace_root.join(".ferro").join("env.yaml");
    if env_yaml.is_file() {
        let raw = std::fs::read_to_string(&env_yaml)
            .with_context(|| format!("Reading {}", env_yaml.display()))?;
        let parsed: EnvFile = serde_yaml::from_str(&raw)
            .with_context(|| format!("Parsing YAML {}", env_yaml.display()))?;
        let active = env_name
            .map(str::to_string)
            .or(parsed.default)
            .unwrap_or_else(|| "local".to_string());
        if let Some(profile) = parsed.environments.get(&active) {
            vars.extend(profile.clone());
        }
    }

    let secrets_path = workspace_root.join(".ferro").join("secrets.env");
    if secrets_path.is_file() {
        let raw = std::fs::read_to_string(&secrets_path)?;
        for line in raw.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = t.split_once('=') {
                vars.insert(
                    k.trim().to_string(),
                    v.trim().trim_matches('"').trim_matches('\'').to_string(),
                );
            }
        }
    }

    Ok(vars)
}

pub fn interpolate(template: &str, vars: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 2..];
        if let Some(end) = after_start.find("}}") {
            let key = after_start[..end].trim();
            let resolved = if let Some(env_key) = key.strip_prefix("$env.") {
                std::env::var(env_key)
                    .ok()
                    .or_else(|| vars.get(env_key).cloned())
            } else {
                vars.get(key).cloned()
            };
            match resolved {
                Some(val) => out.push_str(&val),
                None => {
                    out.push_str("{{");
                    out.push_str(key);
                    out.push_str("}}");
                }
            }
            rest = &after_start[end + 2..];
        } else {
            out.push_str("{{");
            rest = after_start;
        }
    }
    out.push_str(rest);
    out
}
