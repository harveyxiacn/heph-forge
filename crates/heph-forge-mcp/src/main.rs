//! `heph-forge-mcp`: Heph Forge MCP server over stdio.
//!
//! stdout carries JSON-RPC messages only (one per line); logs go to stderr.

#![forbid(unsafe_code)]

use heph_forge_mcp::{McpServer, PROTOCOL_VERSION, run_stdio};
use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(arg) = args.first() {
        match arg.as_str() {
            "--version" | "-V" => {
                println!("heph-forge-mcp {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--help" | "-h" => {
                println!(
                    "heph-forge-mcp {}\n\nHeph Forge MCP server (JSON-RPC 2.0 over stdio, protocol {PROTOCOL_VERSION}).\n\
                     Reads one JSON-RPC message per line from stdin and writes responses to stdout.\n\
                     Relative file paths in tool arguments resolve against the working directory.\n\n\
                     Usage: heph-forge-mcp [--help | --version]",
                    env!("CARGO_PKG_VERSION")
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("heph-forge-mcp: unknown argument `{other}` (see --help)");
                return ExitCode::from(2);
            }
        }
    }
    let base_dir = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("heph-forge-mcp: cannot determine working directory: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut server = McpServer::new(base_dir);
    let stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    let result = run_stdio(&mut server, stdin, &mut stdout);
    let _ = stdout.flush();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("heph-forge-mcp: I/O error: {e}");
            ExitCode::FAILURE
        }
    }
}
