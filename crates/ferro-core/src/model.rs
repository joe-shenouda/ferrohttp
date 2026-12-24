use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
}

impl HttpMethod {
    pub fn from_str_ci(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "GET" => Some(Self::Get),
            "POST" => Some(Self::Post),
            "PUT" => Some(Self::Put),
            "PATCH" => Some(Self::Patch),
            "DELETE" => Some(Self::Delete),
            "HEAD" => Some(Self::Head),
            "OPTIONS" => Some(Self::Options),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Head => "HEAD",
            Self::Options => "OPTIONS",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssertionSpec {
    pub raw: String,
    pub target: String,   // e.g. "status", "latency_ms", "json.user.id", "header.content-type", "body"
    pub operator: String, // "==", "!=", "<", "<=", ">", ">=", "contains"
    pub expected: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CaptureSpec {
    pub var_name: String,
    pub target: String, // e.g. "json.access_token" or "header.x-request-id"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestSpec {
    pub id: String,
    pub name: String,
    pub file_path: PathBuf,
    pub method: HttpMethod,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub body: Option<String>,
    pub assertions: Vec<AssertionSpec>,
    #[serde(default)]
    pub captures: Vec<CaptureSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssertionResult {
    pub raw: String,
    pub passed: bool,
    pub actual: String,
    pub expected: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionReport {
    pub request_id: String,
    pub request_name: String,
    pub method: String,
    pub resolved_url: String,
    pub status_code: u16,
    pub latency_ms: u64,
    pub response_bytes: usize,
    pub response_headers: BTreeMap<String, String>,
    pub response_body: String,
    pub assertions: Vec<AssertionResult>,
    pub all_passed: bool,
    #[serde(default)]
    pub captured_vars: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnvFile {
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub environments: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionFile {
    pub path: PathBuf,
    pub requests: Vec<RequestSpec>,
}
