//! Library half of the `heph-forge` CLI: argument definitions, command
//! implementations and the embedded HTTP preview server ([`web`]).

#![forbid(unsafe_code)]

pub mod web;

use clap::{Parser, Subcommand};
use heph_forge::assets::{self, BUILTIN_RECIPE_NAMES};
use heph_forge::{ForgeRecipe, MaterialDef, Node};
use heph_forge_mcp::ops;
use serde_json::{Value, json};
use std::error::Error;
use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

/// Default port of `heph-forge serve`.
pub const DEFAULT_PORT: u16 = 47710;

/// Result type of CLI commands.
pub type CliResult = Result<(), Box<dyn Error + Send + Sync>>;

/// Heph Forge: deterministic AI-native procedural 3D modeling.
#[derive(Debug, Parser)]
#[command(name = "heph-forge", version, about, long_about = None)]
pub struct Cli {
    /// Command to run.
    #[command(subcommand)]
    pub command: Command,
}

/// `heph-forge` subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// List built-in presets.
    Presets {
        /// Print machine-readable JSON (includes full recipes).
        #[arg(long)]
        json: bool,
    },
    /// Create a new recipe file (a starter cube, or a copy of a preset).
    New {
        /// Recipe file to create, e.g. `crate.forge.json`.
        file: PathBuf,
        /// Start from this built-in preset.
        #[arg(long)]
        preset: Option<String>,
        /// Overwrite an existing file.
        #[arg(long)]
        force: bool,
    },
    /// Build a recipe (or preset) into a glTF 2.0 binary.
    Build {
        /// Recipe JSON file.
        #[arg(required_unless_present = "preset", conflicts_with = "preset")]
        recipe: Option<PathBuf>,
        /// Build a built-in preset instead of a file.
        #[arg(long)]
        preset: Option<String>,
        /// Output `.glb` path.
        #[arg(long, short)]
        out: PathBuf,
        /// LOD level to export.
        #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u8).range(0..=2))]
        lod: u8,
        /// Print the build summary as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Validate a .glb file and print its statistics.
    Inspect {
        /// `.glb` file to inspect.
        file: PathBuf,
        /// Print machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Benchmark building presets and verify byte-identical output.
    Bench {
        /// Builds per preset.
        #[arg(long, short = 'n', default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..=10_000))]
        iterations: u32,
        /// Only benchmark this preset.
        #[arg(long)]
        preset: Option<String>,
        /// Print machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Run the MCP server on stdio (same as the `heph-forge-mcp` binary).
    Mcp,
    /// Serve the HTTP API and the interactive Three.js preview page.
    Serve {
        /// TCP port to listen on.
        #[arg(long, short, default_value_t = DEFAULT_PORT)]
        port: u16,
        /// Address to bind (use 0.0.0.0 to expose on the network).
        #[arg(long, default_value = "127.0.0.1")]
        host: IpAddr,
    },
}

/// Executes a parsed command, writing human/JSON output to `out`.
pub fn run(cli: Cli, out: &mut dyn Write) -> CliResult {
    match cli.command {
        Command::Presets { json } => cmd_presets(out, json),
        Command::New {
            file,
            preset,
            force,
        } => cmd_new(out, &file, preset.as_deref(), force),
        Command::Build {
            recipe,
            preset,
            out: out_path,
            lod,
            json,
        } => cmd_build(
            out,
            recipe.as_deref(),
            preset.as_deref(),
            &out_path,
            lod,
            json,
        ),
        Command::Inspect { file, json } => cmd_inspect(out, &file, json),
        Command::Bench {
            iterations,
            preset,
            json,
        } => cmd_bench(out, iterations, preset.as_deref(), json),
        Command::Mcp => {
            let base = std::env::current_dir()?;
            let mut server = heph_forge_mcp::McpServer::new(base);
            let stdin = std::io::stdin();
            heph_forge_mcp::run_stdio(&mut server, stdin.lock(), out)?;
            Ok(())
        }
        Command::Serve { port, host } => {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?;
            runtime.block_on(web::serve(SocketAddr::new(host, port)))?;
            Ok(())
        }
    }
}

fn print_json(out: &mut dyn Write, value: &Value) -> CliResult {
    writeln!(out, "{}", serde_json::to_string_pretty(value)?)?;
    Ok(())
}

fn cmd_presets(out: &mut dyn Write, as_json: bool) -> CliResult {
    let v = ops::presets(None, as_json)?;
    if as_json {
        return print_json(out, &v);
    }
    for name in BUILTIN_RECIPE_NAMES {
        writeln!(out, "{name:<18} {}", ops::preset_description(name))?;
    }
    Ok(())
}

/// Derives a recipe name from a file name (`crate.forge.json` -> `crate`).
pub fn recipe_name_from_path(path: &Path) -> String {
    let file = path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = file
        .strip_suffix(".forge.json")
        .or_else(|| file.strip_suffix(".json"))
        .unwrap_or(&file);
    let name: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if name.is_empty() {
        "untitled".to_string()
    } else {
        name
    }
}

/// The starter recipe written by `heph-forge new` without `--preset`.
pub fn starter_recipe(name: &str) -> ForgeRecipe {
    ForgeRecipe {
        name: name.to_string(),
        version: 1,
        materials: vec![MaterialDef {
            name: "base".to_string(),
            base_color: [0.8, 0.8, 0.82, 1.0],
            metallic: 0.0,
            roughness: 0.6,
            emissive: [0.0; 3],
            emissive_strength: None,
            pattern: None,
        }],
        surface: Default::default(),
        skeleton: Vec::new(),
        root: Node::Box {
            size: [1.0, 1.0, 1.0],
            material: Some("base".to_string()),
        },
    }
}

fn cmd_new(out: &mut dyn Write, file: &Path, preset: Option<&str>, force: bool) -> CliResult {
    if file.exists() && !force {
        return Err(format!(
            "`{}` already exists (use --force to overwrite)",
            file.display()
        )
        .into());
    }
    let mut text = match preset {
        Some(p) => assets::builtin_recipe_json(p)?.trim_start().to_string(),
        None => {
            let recipe = starter_recipe(&recipe_name_from_path(file));
            recipe.validate()?;
            recipe.to_json_pretty()?
        }
    };
    if !text.ends_with('\n') {
        text.push('\n');
    }
    std::fs::write(file, text)?;
    writeln!(
        out,
        "created {} ({})",
        file.display(),
        preset.map_or("starter cube".to_string(), |p| format!("preset {p}"))
    )?;
    Ok(())
}

fn load_recipe(
    recipe: Option<&Path>,
    preset: Option<&str>,
) -> Result<ForgeRecipe, Box<dyn Error + Send + Sync>> {
    match (recipe, preset) {
        (Some(path), None) => {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("cannot read `{}`: {e}", path.display()))?;
            let parsed =
                ForgeRecipe::from_json(&text).map_err(|e| format!("`{}`: {e}", path.display()))?;
            Ok(parsed)
        }
        (None, Some(name)) => {
            let parsed = assets::builtin_recipe(name)?;
            Ok(parsed)
        }
        _ => Err("provide exactly one of <RECIPE> or --preset".into()),
    }
}

fn cmd_build(
    out: &mut dyn Write,
    recipe: Option<&Path>,
    preset: Option<&str>,
    out_path: &Path,
    lod: u8,
    as_json: bool,
) -> CliResult {
    let recipe = load_recipe(recipe, preset)?;
    let built = ops::build_recipe(&recipe, lod as usize)?;
    std::fs::write(out_path, &built.glb)
        .map_err(|e| format!("cannot write `{}`: {e}", out_path.display()))?;
    let mut summary = built.summary;
    summary["written"] = json!(out_path.display().to_string());
    if as_json {
        return print_json(out, &summary);
    }
    let stats = &summary["stats"];
    writeln!(
        out,
        "built {} LOD{lod}: {} triangles, {} vertices, {} materials, {} bytes in {:.2} ms",
        summary["name"].as_str().unwrap_or_default(),
        stats["lodTriangles"][lod as usize],
        stats["lodVertices"][lod as usize],
        stats["materials"],
        summary["glbBytes"],
        summary["timingsMs"]["total"].as_f64().unwrap_or_default(),
    )?;
    writeln!(out, "  LOD triangles: {}", stats["lodTriangles"])?;
    writeln!(out, "  content hash:  {}", built.content_hash)?;
    writeln!(out, "  glb hash:      {}", built.glb_hash)?;
    writeln!(out, "  wrote {}", out_path.display())?;
    Ok(())
}

fn cmd_inspect(out: &mut dyn Write, file: &Path, as_json: bool) -> CliResult {
    let info = ops::inspect_file(file)?;
    if as_json {
        return print_json(out, &info);
    }
    writeln!(out, "{}: valid glTF 2.0 binary", file.display())?;
    writeln!(
        out,
        "  generator:  {}",
        info["generator"].as_str().unwrap_or("?")
    )?;
    writeln!(
        out,
        "  size:       {} bytes (JSON {}, BIN {})",
        info["totalLength"], info["jsonLength"], info["binLength"]
    )?;
    writeln!(
        out,
        "  geometry:   {} triangles, {} vertices, {} meshes, {} materials",
        info["triangles"], info["vertices"], info["meshCount"], info["materialCount"]
    )?;
    writeln!(
        out,
        "  blake3:     {}",
        info["blake3"].as_str().unwrap_or("?")
    )?;
    if let Some(hash) = info["assetExtras"]["contentHash"].as_str() {
        writeln!(out, "  content:    {hash}")?;
    }
    Ok(())
}

/// Timing statistics (milliseconds) of one benchmarked preset.
fn bench_one(name: &str, iterations: u32) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let recipe = assets::builtin_recipe(name)?;
    let mut times = Vec::with_capacity(iterations as usize);
    let mut reference: Option<(String, Vec<u8>, Value)> = None;
    let mut deterministic = true;
    for _ in 0..iterations {
        let asset = heph_forge::build_asset(&recipe)?;
        times.push(asset.build_ms());
        match &reference {
            None => {
                reference = Some((
                    asset.content_hash.clone(),
                    asset.glb.clone(),
                    serde_json::to_value(&asset.stats)?,
                ));
            }
            Some((hash, glb, _)) => {
                if *hash != asset.content_hash || *glb != asset.glb {
                    deterministic = false;
                }
            }
        }
    }
    let (hash, glb, stats) = reference.ok_or("no iterations were run")?;
    times.sort_by(f64::total_cmp);
    let median = if !times.len().is_multiple_of(2) {
        times[times.len() / 2]
    } else {
        (times[times.len() / 2 - 1] + times[times.len() / 2]) / 2.0
    };
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    Ok(json!({
        "name": name,
        "iterations": iterations,
        "deterministic": deterministic,
        "contentHash": hash,
        "glbBytes": glb.len(),
        "stats": stats,
        "ms": {
            "min": times[0],
            "median": median,
            "mean": mean,
            "max": times[times.len() - 1],
        },
    }))
}

fn cmd_bench(
    out: &mut dyn Write,
    iterations: u32,
    preset: Option<&str>,
    as_json: bool,
) -> CliResult {
    let names: Vec<&str> = match preset {
        Some(p) => {
            assets::builtin_recipe_json(p)?;
            vec![p]
        }
        None => BUILTIN_RECIPE_NAMES.to_vec(),
    };
    let mut results = Vec::with_capacity(names.len());
    for name in names {
        results.push(bench_one(name, iterations)?);
    }
    let all_deterministic = results.iter().all(|r| r["deterministic"] == true);
    if as_json {
        print_json(
            out,
            &json!({ "iterations": iterations, "deterministic": all_deterministic, "results": results }),
        )?;
    } else {
        writeln!(
            out,
            "{:<18} {:>8} {:>8} {:>8} {:>9} {:>9} {:>9}  det",
            "preset", "LOD0", "LOD1", "LOD2", "min ms", "median ms", "max ms"
        )?;
        for r in &results {
            let tris = &r["stats"]["lodTriangles"];
            writeln!(
                out,
                "{:<18} {:>8} {:>8} {:>8} {:>9.2} {:>9.2} {:>9.2}  {}",
                r["name"].as_str().unwrap_or_default(),
                tris[0],
                tris[1],
                tris[2],
                r["ms"]["min"].as_f64().unwrap_or_default(),
                r["ms"]["median"].as_f64().unwrap_or_default(),
                r["ms"]["max"].as_f64().unwrap_or_default(),
                if r["deterministic"] == true {
                    "yes"
                } else {
                    "NO"
                },
            )?;
        }
        writeln!(out, "{iterations} build(s) per preset")?;
    }
    if !all_deterministic {
        return Err(
            "non-deterministic output detected (content hash or .glb bytes differed)".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn clap_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn build_args_parse() {
        let cli = Cli::try_parse_from([
            "heph-forge",
            "build",
            "--preset",
            "gate_arch",
            "--out",
            "a.glb",
            "--lod",
            "2",
        ])
        .unwrap();
        assert!(matches!(cli.command, Command::Build { lod: 2, .. }));
        assert!(Cli::try_parse_from(["heph-forge", "build", "--out", "a.glb"]).is_err());
        assert!(
            Cli::try_parse_from([
                "heph-forge",
                "build",
                "r.json",
                "--preset",
                "gate_arch",
                "--out",
                "a.glb"
            ])
            .is_err()
        );
        assert!(
            Cli::try_parse_from([
                "heph-forge",
                "build",
                "--preset",
                "gate_arch",
                "--out",
                "a.glb",
                "--lod",
                "3"
            ])
            .is_err()
        );
        let cli = Cli::try_parse_from(["heph-forge", "serve"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Serve {
                port: DEFAULT_PORT,
                ..
            }
        ));
    }

    #[test]
    fn recipe_names_from_paths() {
        assert_eq!(
            recipe_name_from_path(Path::new("dir/crate.forge.json")),
            "crate"
        );
        assert_eq!(recipe_name_from_path(Path::new("my rock.json")), "my_rock");
        assert_eq!(recipe_name_from_path(Path::new("model")), "model");
        assert_eq!(recipe_name_from_path(Path::new("")), "untitled");
    }

    #[test]
    fn starter_recipe_builds() {
        let recipe = starter_recipe("starter");
        let asset = heph_forge::build_asset(&recipe).unwrap();
        assert_eq!(asset.stats.lod_triangles[0], 12);
    }

    #[test]
    fn bench_reports_determinism() {
        let r = bench_one("gate_arch", 2).unwrap();
        assert_eq!(r["deterministic"], true);
        assert!(r["ms"]["min"].as_f64().unwrap() <= r["ms"]["max"].as_f64().unwrap());
    }
}
