//! End-to-end MCP stdio round trip against the real `heph-forge-mcp` binary.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::Duration;

/// Generous per-message deadline so a hung server fails fast instead of
/// blocking CI until the job timeout, while tolerating slow loaded runners.
const RECV_TIMEOUT: Duration = Duration::from_secs(120);

struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    stdout_thread: JoinHandle<()>,
    stderr_thread: JoinHandle<String>,
}

impl Session {
    fn start(cwd: &PathBuf) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_heph-forge-mcp"))
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn heph-forge-mcp");
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().unwrap();
        let mut stderr = child.stderr.take().unwrap();
        let (tx, lines) = channel();
        let stdout_thread = std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut line = String::new();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if tx.send(line).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        let stderr_thread = std::thread::spawn(move || {
            let mut text = String::new();
            stderr.read_to_string(&mut text).ok();
            text
        });
        Self {
            child,
            stdin,
            lines,
            stdout_thread,
            stderr_thread,
        }
    }

    fn send(&mut self, msg: &Value) {
        let stdin = self.stdin.as_mut().unwrap();
        writeln!(stdin, "{msg}").unwrap();
        stdin.flush().unwrap();
    }

    fn recv(&mut self) -> Value {
        let line = self
            .lines
            .recv_timeout(RECV_TIMEOUT)
            .expect("no response from server (timed out or stdout closed)");
        assert!(line.ends_with('\n'), "responses must be newline framed");
        serde_json::from_str(&line).expect("stdout must contain only JSON-RPC")
    }

    fn request(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let resp = self.recv();
        assert_eq!(resp["jsonrpc"], "2.0");
        assert_eq!(resp["id"], id);
        resp
    }

    fn finish(mut self) -> (std::process::ExitStatus, String, String) {
        drop(self.stdin.take());
        let status = self.child.wait().unwrap();
        self.stdout_thread.join().unwrap();
        let rest: String = self.lines.try_iter().collect();
        let stderr = self.stderr_thread.join().unwrap();
        (status, rest, stderr)
    }
}

fn work_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mcp-stdio-roundtrip");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn full_mcp_session_over_stdio() {
    let dir = work_dir();
    let out_file = dir.join("roundtrip_kart.glb");
    std::fs::remove_file(&out_file).ok();

    let mut s = Session::start(&dir);
    let init = s.request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "roundtrip-test", "version": "0"}
        }),
    );
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "heph-forge-mcp");
    s.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));

    let tools = s.request(2, "tools/list", json!({}));
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 4);

    let presets = s.request(
        3,
        "tools/call",
        json!({"name": "forge.presets", "arguments": {"includeRecipes": false}}),
    );
    assert_eq!(presets["result"]["isError"], false);

    let valid = s.request(
        4,
        "tools/call",
        json!({"name": "forge.recipe.validate", "arguments": {
            "recipe": {"name": "probe", "root": {"kind": "torus"}}
        }}),
    );
    assert_eq!(valid["result"]["structuredContent"]["valid"], true);

    let build = s.request(
        5,
        "tools/call",
        json!({"name": "forge.build", "arguments": {
            "preset": "kart_chassis", "lod": 1, "out": "roundtrip_kart.glb"
        }}),
    );
    let summary = &build["result"]["structuredContent"];
    assert_eq!(build["result"]["isError"], false, "{build}");
    assert!(out_file.is_file());
    assert_eq!(
        std::fs::metadata(&out_file).unwrap().len(),
        summary["glbBytes"].as_u64().unwrap()
    );

    let inspect = s.request(
        6,
        "tools/call",
        json!({"name": "forge.inspect", "arguments": {"path": "roundtrip_kart.glb"}}),
    );
    let info = &inspect["result"]["structuredContent"];
    assert_eq!(info["valid"], true);
    assert_eq!(info["blake3"], summary["glbHash"]);
    assert_eq!(info["triangles"], summary["stats"]["lodTriangles"][1]);

    let res = s.request(
        7,
        "resources/read",
        json!({"uri": "forge://presets/gate_arch"}),
    );
    assert_eq!(res["result"]["contents"][0]["mimeType"], "application/json");

    // Garbage input yields a parse error but keeps the session alive.
    s.stdin
        .as_mut()
        .unwrap()
        .write_all(b"this is not json\n")
        .unwrap();
    let err = s.recv();
    assert_eq!(err["error"]["code"], -32700);
    let pong = s.request(8, "ping", json!({}));
    assert_eq!(pong["result"], json!({}));

    let (status, rest, stderr) = s.finish();
    assert!(status.success(), "exit status {status:?}; stderr: {stderr}");
    assert!(rest.is_empty(), "unexpected trailing stdout: {rest}");
    assert!(stderr.contains("heph-forge-mcp"), "logs belong on stderr");
}

#[test]
fn version_flag_prints_version() {
    let out = Command::new(env!("CARGO_BIN_EXE_heph-forge-mcp"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("heph-forge-mcp "));
    let bad = Command::new(env!("CARGO_BIN_EXE_heph-forge-mcp"))
        .arg("--bogus")
        .output()
        .unwrap();
    assert!(!bad.status.success());
}
