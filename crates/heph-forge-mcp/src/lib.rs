//! # Heph Forge MCP
//!
//! A Model Context Protocol server that exposes the deterministic Heph Forge
//! modeling kernel to AI agents over stdio (JSON-RPC 2.0, one message per
//! line). stdout carries protocol messages only; diagnostics go to stderr.
//!
//! The crate also hosts the transport-independent tool implementations in
//! [`ops`], which the `heph-forge` CLI and its HTTP preview server reuse so all
//! front-ends return identical JSON.
//!
//! ```
//! use heph_forge_mcp::McpServer;
//! use serde_json::json;
//!
//! let mut server = McpServer::new(std::env::temp_dir());
//! let reply = server
//!     .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
//!     .unwrap();
//! assert_eq!(reply["id"], json!(1));
//! assert_eq!(reply["result"]["tools"].as_array().unwrap().len(), 4);
//! ```

#![forbid(unsafe_code)]

pub mod base64;
pub mod ops;
pub mod server;

pub use ops::OpError;
pub use server::{
    MAX_LINE_BYTES, McpServer, PROTOCOL_VERSION, SERVER_NAME, SUPPORTED_PROTOCOL_VERSIONS,
    run_stdio, run_stdio_with_limit,
};
