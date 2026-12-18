pub mod importers;
pub mod model;
pub mod parser;
pub mod runner;

use anyhow::Result;
use model::{CollectionFile, RequestSpec};
use parser::{load_env_vars, parse_http_file};
use std::collections::BTreeMap;
use std::path::Path;
use walkdir::WalkDir;

pub fn discover_collections(root: &Path) -> Result<(BTreeMap<String, String>, Vec<CollectionFile>)> {
    let mut merged_file_vars = BTreeMap::new();
    let mut collections = Vec::new();

    for entry in WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !matches!(name.as_ref(), ".git" | "target" | "node_modules" | ".venv")
        })
        .flatten()
    {
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("http") {
            let content = std::fs::read_to_string(path)?;
            let (file_vars, requests) = parse_http_file(path, &content)?;
            merged_file_vars.extend(file_vars);
            if !requests.is_empty() {
                collections.push(CollectionFile {
                    path: path.to_path_buf(),
                    requests,
                });
            }
        }
    }

    collections.sort_by(|a, b| a.path.cmp(&b.path));
    Ok((merged_file_vars, collections))
}

pub fn load_merged_vars(
    workspace_root: &Path,
    env_name: Option<&str>,
    file_vars: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    let mut merged = file_vars.clone();
    merged.extend(load_env_vars(workspace_root, env_name)?);
    Ok(merged)
}

pub fn find_request_by_id<'a>(collections: &'a [CollectionFile], id_or_name: &str) -> Option<&'a RequestSpec> {
    let needle = id_or_name.to_ascii_lowercase();
    for col in collections {
        for req in &col.requests {
            if req.id.eq_ignore_ascii_case(id_or_name)
                || req.name.eq_ignore_ascii_case(id_or_name)
                || req.id.to_ascii_lowercase().contains(&needle)
                || req.name.to_ascii_lowercase().contains(&needle)
            {
                return Some(req);
            }
        }
    }
    None
}
