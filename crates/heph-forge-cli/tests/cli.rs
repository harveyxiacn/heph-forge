//! Integration tests for the `heph-forge` binary.

use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_heph-forge"))
}

fn work_dir(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("cli-{tag}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_ok(cmd: &mut Command) -> Output {
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "command failed: {cmd:?}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

fn stdout_json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).expect("stdout is JSON")
}

#[test]
fn presets_lists_names_and_json() {
    let out = run_ok(bin().arg("presets"));
    let text = String::from_utf8(out.stdout).unwrap();
    for name in ["gate_arch", "kart_chassis", "spatial_pedestal"] {
        assert!(text.contains(name), "{text}");
    }
    let v = stdout_json(&run_ok(bin().args(["presets", "--json"])));
    assert_eq!(
        v["presets"].as_array().unwrap().len(),
        heph_forge::assets::BUILTIN_RECIPE_NAMES.len()
    );
    assert_eq!(v["presets"][1]["recipe"]["name"], "kart_chassis");
}

#[test]
fn new_build_inspect_round_trip() {
    let dir = work_dir("roundtrip");
    let recipe = dir.join("crate.forge.json");
    run_ok(bin().arg("new").arg(&recipe));
    let text = std::fs::read_to_string(&recipe).unwrap();
    let parsed: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed["name"], "crate");

    // Refuses to overwrite without --force.
    let again = bin().arg("new").arg(&recipe).output().unwrap();
    assert!(!again.status.success());
    run_ok(
        bin()
            .arg("new")
            .arg(&recipe)
            .args(["--preset", "gate_arch", "--force"]),
    );
    let parsed: Value = serde_json::from_str(&std::fs::read_to_string(&recipe).unwrap()).unwrap();
    assert_eq!(parsed["name"], "gate_arch");

    let glb = dir.join("gate.glb");
    let summary = stdout_json(&run_ok(
        bin()
            .arg("build")
            .arg(&recipe)
            .arg("--out")
            .arg(&glb)
            .arg("--json"),
    ));
    assert_eq!(summary["lod"], 0);
    let bytes = std::fs::read(&glb).unwrap();
    assert_eq!(&bytes[..4], b"glTF");
    assert_eq!(bytes.len() as u64, summary["glbBytes"].as_u64().unwrap());

    let info = stdout_json(&run_ok(bin().arg("inspect").arg(&glb).arg("--json")));
    assert_eq!(info["valid"], true);
    assert_eq!(info["blake3"], summary["glbHash"]);
    assert_eq!(info["triangles"], summary["stats"]["lodTriangles"][0]);
    assert_eq!(info["assetExtras"]["contentHash"], summary["contentHash"]);

    let human = run_ok(bin().arg("inspect").arg(&glb));
    let human = String::from_utf8(human.stdout).unwrap();
    assert!(human.contains("valid glTF 2.0 binary"), "{human}");
}

#[test]
fn build_preset_lods_are_deterministic_and_decreasing() {
    let dir = work_dir("lods");
    let mut tris = Vec::new();
    let mut hashes = Vec::new();
    for lod in 0..3 {
        let out = dir.join(format!("kart{lod}.glb"));
        let v = stdout_json(&run_ok(
            bin()
                .args([
                    "build",
                    "--preset",
                    "kart_chassis",
                    "--lod",
                    &lod.to_string(),
                    "--json",
                    "--out",
                ])
                .arg(&out),
        ));
        let info = stdout_json(&run_ok(bin().arg("inspect").arg(&out).arg("--json")));
        tris.push(info["triangles"].as_u64().unwrap());
        hashes.push(v["contentHash"].clone());
    }
    assert!(tris[0] > tris[1] && tris[1] > tris[2], "{tris:?}");
    assert!(hashes.iter().all(|h| *h == hashes[0]));

    // A second build is byte-identical.
    let again = dir.join("kart0_again.glb");
    run_ok(
        bin()
            .args(["build", "--preset", "kart_chassis", "--out"])
            .arg(&again),
    );
    assert_eq!(
        std::fs::read(dir.join("kart0.glb")).unwrap(),
        std::fs::read(&again).unwrap()
    );

    let human = run_ok(
        bin()
            .args(["build", "--preset", "gate_arch", "--lod", "1", "--out"])
            .arg(dir.join("gate1.glb")),
    );
    assert!(String::from_utf8_lossy(&human.stdout).contains("built gate_arch LOD1"));
}

#[test]
fn build_rejects_bad_inputs() {
    let dir = work_dir("bad");
    let out = dir.join("x.glb");
    let lod3 = bin()
        .args(["build", "--preset", "gate_arch", "--lod", "3", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(!lod3.status.success());

    let unknown = bin()
        .args(["build", "--preset", "nope", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(!unknown.status.success());
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("unknown built-in recipe"));

    let bad_recipe = dir.join("bad.forge.json");
    std::fs::write(
        &bad_recipe,
        r#"{"name":"bad","root":{"kind":"sphere","radius":-2}}"#,
    )
    .unwrap();
    let invalid = bin()
        .arg("build")
        .arg(&bad_recipe)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid recipe"));
    assert!(!out.exists());

    let junk = dir.join("junk.glb");
    std::fs::write(&junk, b"definitely not glb").unwrap();
    let inspect = bin().arg("inspect").arg(&junk).output().unwrap();
    assert!(!inspect.status.success());
}

#[test]
fn bench_runs_and_reports_determinism() {
    let v = stdout_json(&run_ok(bin().args([
        "bench",
        "--iterations",
        "2",
        "--preset",
        "spatial_pedestal",
        "--json",
    ])));
    assert_eq!(v["deterministic"], true);
    assert_eq!(v["results"][0]["name"], "spatial_pedestal");
    assert_eq!(v["results"][0]["iterations"], 2);

    let human = run_ok(bin().args(["bench", "-n", "1"]));
    let text = String::from_utf8(human.stdout).unwrap();
    for name in ["gate_arch", "kart_chassis", "spatial_pedestal"] {
        assert!(text.contains(name), "{text}");
    }
    assert!(
        !bin()
            .args(["bench", "-n", "0"])
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn mcp_subcommand_speaks_json_rpc_on_stdout() {
    let mut child = bin()
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        for msg in [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"forge.recipe.validate","arguments":{"recipe":{"name":"c","root":{"kind":"cone"}}}}}),
        ] {
            writeln!(stdin, "{msg}").unwrap();
        }
    }
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let lines: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "heph-forge-mcp");
    assert_eq!(lines[1]["result"]["structuredContent"]["valid"], true);
}

#[test]
fn version_and_help() {
    let v = run_ok(bin().arg("--version"));
    assert!(String::from_utf8_lossy(&v.stdout).starts_with("heph-forge "));
    let h = run_ok(bin().arg("--help"));
    let text = String::from_utf8_lossy(&h.stdout);
    for cmd in [
        "presets", "new", "build", "inspect", "bench", "mcp", "serve",
    ] {
        assert!(text.contains(cmd), "{text}");
    }
}
