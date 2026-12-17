//! MCP over stdio: JSON-RPC 2.0 messages framed one per line.

use crate::ops::{self, ARCHITECTURE_DOC, OpResult};
use heph_forge::assets::{self, BUILTIN_RECIPE_NAMES};
use serde_json::{Map, Value, json};
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;

/// Preferred MCP protocol revision.
pub const PROTOCOL_VERSION: &str = "2025-06-18";

/// Protocol revisions this server can speak (newest first).
pub const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

/// `serverInfo.name` reported by `initialize`.
pub const SERVER_NAME: &str = "heph-forge-mcp";

/// URI of the architecture document resource.
pub const ARCHITECTURE_URI: &str = "forge://docs/architecture";

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const RESOURCE_NOT_FOUND: i64 = -32002;

struct RpcError {
    code: i64,
    message: String,
}

impl RpcError {
    fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

type RpcResult = Result<Value, RpcError>;

/// A stateless-per-request MCP server. File paths in tool arguments are
/// resolved relative to `base_dir` (the process working directory for the
/// `heph-forge-mcp` binary).
#[derive(Clone, Debug)]
pub struct McpServer {
    base_dir: PathBuf,
}

impl McpServer {
    /// Creates a server resolving relative paths against `base_dir`.
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }

    /// Handles one line of input. Returns the response to write, or `None`
    /// for notifications, client responses and blank lines.
    pub fn handle_line(&mut self, line: &str) -> Option<Value> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return None;
        }
        match serde_json::from_str::<Value>(trimmed) {
            Ok(msg) => self.handle_message(msg),
            Err(e) => Some(error_response(
                Value::Null,
                PARSE_ERROR,
                format!("parse error: {e}"),
            )),
        }
    }

    /// Handles one decoded JSON-RPC message.
    pub fn handle_message(&mut self, msg: Value) -> Option<Value> {
        let Value::Object(obj) = msg else {
            return Some(error_response(
                Value::Null,
                INVALID_REQUEST,
                "invalid request: expected a single JSON-RPC object (batches are not supported)",
            ));
        };
        let id = obj.get("id").cloned();
        if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Some(error_response(
                id.unwrap_or(Value::Null),
                INVALID_REQUEST,
                "invalid request: `jsonrpc` must be \"2.0\"",
            ));
        }
        let method = obj.get("method").and_then(Value::as_str);
        match (id, method) {
            (None, Some(method)) => {
                self.handle_notification(method);
                None
            }
            (Some(id), Some(method)) => {
                if !(id.is_string() || id.is_i64() || id.is_u64()) {
                    return Some(error_response(
                        Value::Null,
                        INVALID_REQUEST,
                        "invalid request: `id` must be a string or an integer",
                    ));
                }
                let params = obj
                    .get("params")
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                Some(match self.handle_request(method, &params) {
                    Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                    Err(e) => error_response(id, e.code, e.message),
                })
            }
            (id, None) => {
                if obj.contains_key("result") || obj.contains_key("error") {
                    // A response to a server-initiated request; we send none.
                    None
                } else {
                    Some(error_response(
                        id.unwrap_or(Value::Null),
                        INVALID_REQUEST,
                        "invalid request: missing `method`",
                    ))
                }
            }
        }
    }

    fn handle_notification(&mut self, method: &str) {
        match method {
            "notifications/initialized" => log("client initialized"),
            "notifications/cancelled" => {}
            other => log(&format!("ignoring notification `{other}`")),
        }
    }

    fn handle_request(&mut self, method: &str, params: &Value) -> RpcResult {
        match method {
            "initialize" => Ok(initialize(params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tool_definitions() })),
            "tools/call" => self.call_tool(params),
            "resources/list" => Ok(json!({ "resources": resource_list() })),
            "resources/templates/list" => Ok(json!({
                "resourceTemplates": [{
                    "uriTemplate": "forge://presets/{name}",
                    "name": "forge-preset",
                    "title": "Heph Forge built-in recipe",
                    "description": "Recipe JSON of a built-in preset",
                    "mimeType": "application/json",
                }]
            })),
            "resources/read" => read_resource(params),
            other => Err(RpcError::new(
                METHOD_NOT_FOUND,
                format!("method not found: `{other}`"),
            )),
        }
    }

    fn call_tool(&mut self, params: &Value) -> RpcResult {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return Err(RpcError::new(
                INVALID_PARAMS,
                "`params.name` must be a tool name string",
            ));
        };
        let args = match params.get("arguments") {
            None | Some(Value::Null) => Value::Object(Map::new()),
            Some(v @ Value::Object(_)) => v.clone(),
            Some(_) => {
                return Err(RpcError::new(
                    INVALID_PARAMS,
                    "`params.arguments` must be an object",
                ));
            }
        };
        let outcome: OpResult<Value> = match name {
            "forge.presets" => ops::presets_tool(&args),
            "forge.recipe.validate" => ops::validate_tool(&args),
            "forge.build" => ops::build_tool(&args, &self.base_dir),
            "forge.inspect" => ops::inspect_tool(&args, &self.base_dir),
            other => {
                return Err(RpcError::new(
                    INVALID_PARAMS,
                    format!("unknown tool `{other}`"),
                ));
            }
        };
        Ok(match outcome {
            Ok(value) => {
                let text = serde_json::to_string_pretty(&value).unwrap_or_default();
                json!({
                    "content": [{ "type": "text", "text": text }],
                    "structuredContent": value,
                    "isError": false,
                })
            }
            Err(e) => {
                log(&format!("tool `{name}` failed: {e}"));
                json!({
                    "content": [{ "type": "text", "text": e.to_string() }],
                    "isError": true,
                })
            }
        })
    }
}

fn initialize(params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    let version = requested
        .filter(|v| SUPPORTED_PROTOCOL_VERSIONS.contains(v))
        .unwrap_or(PROTOCOL_VERSION);
    json!({
        "protocolVersion": version,
        "capabilities": {
            "tools": { "listChanged": false },
            "resources": { "subscribe": false, "listChanged": false },
        },
        "serverInfo": {
            "name": SERVER_NAME,
            "title": "Heph Forge",
            "version": env!("CARGO_PKG_VERSION"),
        },
        "instructions": "Heph Forge is a deterministic procedural 3D modeling kernel. \
            Start with forge.presets to see example recipes, check edits with \
            forge.recipe.validate, then call forge.build (optionally with `out`) to \
            produce a glTF 2.0 .glb; forge.inspect summarizes any .glb file.",
    })
}

fn recipe_input_schema() -> Value {
    json!({
        "description": "Recipe as a JSON object or a string containing recipe JSON",
        "type": ["object", "string"],
    })
}

/// JSON definitions returned by `tools/list`.
pub fn tool_definitions() -> Value {
    json!([
        {
            "name": "forge.presets",
            "title": "List Forge presets",
            "description": "List built-in Heph Forge presets and (by default) their full recipe JSON, \
                usable as starting points for new recipes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "enum": BUILTIN_RECIPE_NAMES, "description": "Only return this preset" },
                    "includeRecipes": { "type": "boolean", "default": true, "description": "Include recipe JSON" }
                },
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
        },
        {
            "name": "forge.recipe.validate",
            "title": "Validate a Forge recipe",
            "description": "Parse and validate a recipe without building it. Returns {valid:true,...} \
                or {valid:false,error}.",
            "inputSchema": {
                "type": "object",
                "properties": { "recipe": recipe_input_schema() },
                "required": ["recipe"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
        },
        {
            "name": "forge.build",
            "title": "Build a Forge asset",
            "description": "Build a recipe or preset into a glTF 2.0 binary: returns deterministic stats, \
                content/GLB BLAKE3 hashes and timings. Optional `out` writes the .glb (relative to the \
                server working directory); optional `includeGlbBase64` inlines it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "recipe": recipe_input_schema(),
                    "preset": { "type": "string", "enum": BUILTIN_RECIPE_NAMES },
                    "lod": { "type": "integer", "minimum": 0, "maximum": 2, "default": 0 },
                    "out": { "type": "string", "description": "Output path ending in .glb; its directory must exist" },
                    "includeGlbBase64": { "type": "boolean", "default": false }
                },
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": false }
        },
        {
            "name": "forge.inspect",
            "title": "Inspect a .glb file",
            "description": "Structurally validate any .glb file and report its triangle/vertex/mesh/material \
                counts, chunk sizes, generator and BLAKE3 hash.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path to a .glb file (relative to the server working directory)" }
                },
                "required": ["path"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
        }
    ])
}

fn resource_list() -> Value {
    let mut list: Vec<Value> = BUILTIN_RECIPE_NAMES
        .iter()
        .map(|n| {
            json!({
                "uri": format!("forge://presets/{n}"),
                "name": format!("preset-{n}"),
                "title": format!("Preset recipe: {n}"),
                "description": ops::preset_description(n),
                "mimeType": "application/json",
            })
        })
        .collect();
    list.push(json!({
        "uri": ARCHITECTURE_URI,
        "name": "architecture",
        "title": "Heph Forge architecture",
        "description": "Feasibility study and architecture of Heph Forge",
        "mimeType": "text/markdown",
    }));
    Value::Array(list)
}

fn read_resource(params: &Value) -> RpcResult {
    let Some(uri) = params.get("uri").and_then(Value::as_str) else {
        return Err(RpcError::new(
            INVALID_PARAMS,
            "`params.uri` must be a string",
        ));
    };
    let (mime, text) = if uri == ARCHITECTURE_URI {
        ("text/markdown", ARCHITECTURE_DOC)
    } else if let Some(name) = uri.strip_prefix("forge://presets/") {
        match assets::builtin_recipe_json(name) {
            Ok(text) => ("application/json", text),
            Err(_) => {
                return Err(resource_not_found(uri));
            }
        }
    } else {
        return Err(resource_not_found(uri));
    };
    Ok(json!({ "contents": [{ "uri": uri, "mimeType": mime, "text": text }] }))
}

fn resource_not_found(uri: &str) -> RpcError {
    RpcError::new(RESOURCE_NOT_FOUND, format!("resource not found: `{uri}`"))
}

fn error_response(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message.into() },
    })
}

fn log(msg: &str) {
    eprintln!("[{SERVER_NAME}] {msg}");
}

/// Largest accepted message line (16 MiB); longer lines are discarded with a
/// `-32600` error.
pub const MAX_LINE_BYTES: u64 = 16 * 1024 * 1024;

/// Runs the server over a line-framed transport until EOF. Each response is
/// written as a single line of compact JSON and flushed immediately.
pub fn run_stdio<R: BufRead, W: Write>(
    server: &mut McpServer,
    reader: R,
    writer: W,
) -> io::Result<()> {
    run_stdio_with_limit(server, reader, writer, MAX_LINE_BYTES)
}

/// [`run_stdio`] with a custom maximum line length in bytes.
pub fn run_stdio_with_limit<R: BufRead, W: Write>(
    server: &mut McpServer,
    mut reader: R,
    mut writer: W,
    max_line_bytes: u64,
) -> io::Result<()> {
    log(&format!(
        "v{} ready on stdio (protocol {PROTOCOL_VERSION})",
        env!("CARGO_PKG_VERSION")
    ));
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let n = reader
            .by_ref()
            .take(max_line_bytes)
            .read_until(b'\n', &mut buf)?;
        if n == 0 {
            break;
        }
        let oversized = n as u64 == max_line_bytes && buf.last() != Some(&b'\n');
        let response = if oversized {
            // Discard the rest of the oversized line.
            loop {
                buf.clear();
                let m = reader
                    .by_ref()
                    .take(64 * 1024)
                    .read_until(b'\n', &mut buf)?;
                if m == 0 || buf.last() == Some(&b'\n') {
                    break;
                }
            }
            Some(error_response(
                Value::Null,
                INVALID_REQUEST,
                format!("invalid request: message exceeds {max_line_bytes} bytes"),
            ))
        } else {
            match std::str::from_utf8(&buf) {
                Ok(line) => server.handle_line(line),
                Err(_) => Some(error_response(
                    Value::Null,
                    PARSE_ERROR,
                    "parse error: input is not valid UTF-8",
                )),
            }
        };
        if let Some(resp) = response {
            let mut text = serde_json::to_string(&resp).map_err(io::Error::other)?;
            text.push('\n');
            writer.write_all(text.as_bytes())?;
            writer.flush()?;
        }
    }
    log("stdin closed, exiting");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> McpServer {
        McpServer::new(std::env::temp_dir())
    }

    fn call(s: &mut McpServer, id: i64, method: &str, params: Value) -> Value {
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let resp = s.handle_line(&msg.to_string()).expect("response");
        assert_eq!(resp["jsonrpc"], "2.0");
        assert_eq!(resp["id"], id);
        resp
    }

    #[test]
    fn initialize_negotiates_protocol_version() {
        let mut s = server();
        let r = call(
            &mut s,
            1,
            "initialize",
            json!({"protocolVersion": "2025-03-26"}),
        );
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(r["result"]["serverInfo"]["name"], SERVER_NAME);
        assert!(r["result"]["capabilities"]["tools"].is_object());
        assert!(r["result"]["capabilities"]["resources"].is_object());
        let r = call(
            &mut s,
            2,
            "initialize",
            json!({"protocolVersion": "1999-01-01"}),
        );
        assert_eq!(r["result"]["protocolVersion"], PROTOCOL_VERSION);
    }

    #[test]
    fn notifications_and_responses_produce_no_output() {
        let mut s = server();
        assert!(
            s.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
                .is_none()
        );
        assert!(
            s.handle_line(r#"{"jsonrpc":"2.0","id":9,"result":{}}"#)
                .is_none()
        );
        assert!(s.handle_line("   ").is_none());
    }

    #[test]
    fn protocol_errors() {
        let mut s = server();
        let r = s.handle_line("{not json").unwrap();
        assert_eq!(r["error"]["code"], PARSE_ERROR);
        assert_eq!(r["id"], Value::Null);
        let r = s.handle_line("[1,2]").unwrap();
        assert_eq!(r["error"]["code"], INVALID_REQUEST);
        let r = s.handle_line(r#"{"id":1,"method":"ping"}"#).unwrap();
        assert_eq!(r["error"]["code"], INVALID_REQUEST);
        assert_eq!(r["id"], 1);
        let r = s
            .handle_line(r#"{"jsonrpc":"2.0","id":{"x":1},"method":"ping"}"#)
            .unwrap();
        assert_eq!(r["error"]["code"], INVALID_REQUEST);
        let r = call(&mut s, 3, "no/such", json!({}));
        assert_eq!(r["error"]["code"], METHOD_NOT_FOUND);
        let r = call(&mut s, 4, "ping", json!({}));
        assert_eq!(r["result"], json!({}));
    }

    #[test]
    fn tools_list_has_four_tools_with_schemas() {
        let mut s = server();
        let r = call(&mut s, 1, "tools/list", json!({}));
        let tools = r["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(
            names,
            [
                "forge.presets",
                "forge.recipe.validate",
                "forge.build",
                "forge.inspect"
            ]
        );
        for t in tools {
            assert_eq!(t["inputSchema"]["type"], "object");
            assert!(!t["description"].as_str().unwrap().is_empty());
        }
    }

    #[test]
    fn tools_call_success_and_tool_errors() {
        let mut s = server();
        let r = call(
            &mut s,
            1,
            "tools/call",
            json!({"name": "forge.build", "arguments": {"preset": "gate_arch", "lod": 2}}),
        );
        let result = &r["result"];
        assert_eq!(result["isError"], false);
        assert_eq!(result["structuredContent"]["lod"], 2);
        assert_eq!(result["structuredContent"]["name"], "gate_arch");
        let text: Value =
            serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(text, result["structuredContent"]);

        let r = call(
            &mut s,
            2,
            "tools/call",
            json!({"name": "forge.build", "arguments": {"preset": "missing"}}),
        );
        assert_eq!(r["result"]["isError"], true);
        assert!(
            r["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("missing")
        );

        let r = call(&mut s, 3, "tools/call", json!({"name": "forge.nope"}));
        assert_eq!(r["error"]["code"], INVALID_PARAMS);
        let r = call(&mut s, 4, "tools/call", json!({"arguments": {}}));
        assert_eq!(r["error"]["code"], INVALID_PARAMS);
        let r = call(
            &mut s,
            5,
            "tools/call",
            json!({"name": "forge.presets", "arguments": [1]}),
        );
        assert_eq!(r["error"]["code"], INVALID_PARAMS);
        let r = call(&mut s, 6, "tools/call", json!({"name": "forge.presets"}));
        assert_eq!(r["result"]["isError"], false);
        assert_eq!(
            r["result"]["structuredContent"]["presets"]
                .as_array()
                .unwrap()
                .len(),
            BUILTIN_RECIPE_NAMES.len()
        );
    }

    #[test]
    fn resources_list_and_read() {
        let mut s = server();
        let r = call(&mut s, 1, "resources/list", json!({}));
        let uris: Vec<&str> = r["result"]["resources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["uri"].as_str().unwrap())
            .collect();
        assert!(uris.contains(&"forge://presets/kart_chassis"));
        assert!(uris.contains(&ARCHITECTURE_URI));

        let r = call(
            &mut s,
            2,
            "resources/read",
            json!({"uri": "forge://presets/kart_chassis"}),
        );
        let content = &r["result"]["contents"][0];
        assert_eq!(content["mimeType"], "application/json");
        let recipe: Value = serde_json::from_str(content["text"].as_str().unwrap()).unwrap();
        assert_eq!(recipe["name"], "kart_chassis");

        let r = call(
            &mut s,
            3,
            "resources/read",
            json!({"uri": ARCHITECTURE_URI}),
        );
        assert_eq!(r["result"]["contents"][0]["mimeType"], "text/markdown");
        assert_eq!(r["result"]["contents"][0]["text"], ARCHITECTURE_DOC);
        assert!(!ARCHITECTURE_DOC.is_empty());

        let r = call(
            &mut s,
            4,
            "resources/read",
            json!({"uri": "forge://presets/x"}),
        );
        assert_eq!(r["error"]["code"], RESOURCE_NOT_FOUND);
        let r = call(&mut s, 5, "resources/read", json!({}));
        assert_eq!(r["error"]["code"], INVALID_PARAMS);
        let r = call(&mut s, 6, "resources/templates/list", json!({}));
        assert_eq!(
            r["result"]["resourceTemplates"][0]["uriTemplate"],
            "forge://presets/{name}"
        );
    }

    #[test]
    fn run_stdio_frames_one_response_per_line() {
        let mut s = server();
        let input = concat!(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "\n",
            "\n",
            r#"{"jsonrpc":"2.0","id":"two","method":"tools/list"}"#,
            "\n",
        );
        let mut out = Vec::new();
        run_stdio(&mut s, input.as_bytes(), &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        let first: Value = serde_json::from_str(lines[0]).unwrap();
        let second: Value = serde_json::from_str(lines[1]).unwrap();
        assert_eq!(first["id"], 1);
        assert_eq!(second["id"], "two");

        let mut out = Vec::new();
        run_stdio(&mut s, &b"\xff\xfe\n"[..], &mut out).unwrap();
        let resp: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(resp["error"]["code"], PARSE_ERROR);

        let long = format!(
            "{}\n{}\n",
            "x".repeat(100),
            r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#
        );
        let mut out = Vec::new();
        run_stdio_with_limit(&mut s, long.as_bytes(), &mut out, 48).unwrap();
        let text = String::from_utf8(out).unwrap();
        let lines: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["error"]["code"], INVALID_REQUEST);
        assert_eq!(lines[1]["id"], 7);
    }
}
