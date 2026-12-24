mod mcp;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use ferro_core::importers::{
    import_curl_command, import_insomnia_v4, import_openapi_json, import_postman_v21,
};
use ferro_core::runner::{build_http_client, execute_request};
use ferro_core::{discover_collections, find_request_by_id, load_merged_vars};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "ferrohttp", version, about = "Fast zero-cloud Git-native API client CLI & MCP server")]
struct Cli {
    /// Workspace root containing .http collections and .ferro/env.yaml
    #[arg(long, default_value = ".", global = true)]
    root: PathBuf,
    #[command(subcommand)]
    cmd: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List all discovered .http requests in the repository
    List,
    /// Execute a single request or every .http collection and verify @assert rules
    Run {
        /// Optional request ID or name substring (runs all if omitted)
        target: Option<String>,
        #[arg(long)]
        env: Option<String>,
        #[arg(long)]
        json: bool,
        #[arg(long, default_value_t = 30)]
        timeout: u64,
    },
    /// Convert Postman v2.1, OpenAPI 3.x, Insomnia v4, or cURL into a plain-Git .http file
    Import {
        #[arg(value_parser = ["postman", "openapi", "insomnia", "curl"])]
        kind: String,
        /// Input file path (for postman/openapi/insomnia) or raw cURL string (for curl)
        source: String,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Start the built-in JSON-RPC 2.0 stdio MCP server for coding agents
    Mcp,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run_cli(cli).await {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(2)
        }
    }
}

async fn run_cli(cli: Cli) -> Result<ExitCode> {
    match cli.cmd {
        Commands::List => {
            let (_, cols) = discover_collections(&cli.root)?;
            for col in cols {
                for req in col.requests {
                    println!(
                        "{:6} {:36} {}  ({} asserts)",
                        req.method.as_str(), req.id, req.url, req.assertions.len()
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Run { target, env, json, timeout } => {
            let (fvars, cols) = discover_collections(&cli.root)?;
            let mut vars = load_merged_vars(&cli.root, env.as_deref(), &fvars)?;
            let client = build_http_client(timeout)?;

            let to_run = if let Some(t) = target {
                vec![find_request_by_id(&cols, &t)
                    .with_context(|| format!("Request not found: {t}"))?
                    .clone()]
            } else {
                cols.into_iter().flat_map(|c| c.requests).collect()
            };

            let mut reports = Vec::new();
            let mut failed = 0usize;
            for spec in &to_run {
                let rep = execute_request(&client, spec, &vars).await?;
                vars.extend(rep.captured_vars.clone());
                if !rep.all_passed { failed += 1; }
                if !json {
                    let badge = if rep.all_passed { "PASS" } else { "FAIL" };
                    println!(
                        "[{badge}] {} {} -> {} ({} ms, {} B)",
                        rep.method, rep.resolved_url, rep.status_code, rep.latency_ms, rep.response_bytes
                    );
                    for a in &rep.assertions {
                        println!(
                            "   {} {} (actual={}, expected={})",
                            if a.passed { "ok" } else { "ERR" }, a.raw, a.actual, a.expected
                        );
                    }
                }
                reports.push(rep);
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&reports)?);
            }
            Ok(if failed == 0 { ExitCode::SUCCESS } else { ExitCode::from(1) })
        }
        Commands::Import { kind, source, out } => {
            let http_out = match kind.as_str() {
                "postman" => import_postman_v21(&std::fs::read_to_string(&source)?)?,
                "openapi" => import_openapi_json(&std::fs::read_to_string(&source)?)?,
                "insomnia" => import_insomnia_v4(&std::fs::read_to_string(&source)?)?,
                "curl" => import_curl_command("Imported cURL", &source)?,
                _ => unreachable!(),
            };
            if let Some(out_path) = out {
                if let Some(parent) = out_path.parent() { std::fs::create_dir_all(parent)?; }
                std::fs::write(&out_path, &http_out)?;
                println!("Wrote {}", out_path.display());
            } else {
                print!("{http_out}");
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Mcp => {
            mcp::run_stdio_mcp(&cli.root).await?;
            Ok(ExitCode::SUCCESS)
        }
    }
}
