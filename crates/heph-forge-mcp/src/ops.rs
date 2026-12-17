//! Transport-independent implementations of the `forge.*` tools.
//!
//! Every function takes and returns `serde_json` values so the MCP server,
//! the `heph-forge` CLI (`--json`) and the HTTP preview API share one
//! contract. See `docs/mcp-and-cli-spec.md`.

use heph_forge::assets::{self, BUILTIN_RECIPE_NAMES};
use heph_forge::{ForgeError, ForgeRecipe, ForgedAsset, LOD_COUNT, blake3_hex, build_asset};
use serde_json::{Map, Value, json};
use std::fmt;
use std::path::{Component, Path, PathBuf};

/// Largest `.glb` file accepted by [`inspect_file`] (256 MiB).
pub const MAX_GLB_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// The architecture document served as `forge://docs/architecture`.
pub const ARCHITECTURE_DOC: &str = include_str!("../../../docs/architecture.md");

/// A tool-level failure (invalid arguments, invalid recipe, I/O, ...).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpError(pub String);

impl OpError {
    /// Creates an error from any message.
    pub fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

impl fmt::Display for OpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for OpError {}

impl From<ForgeError> for OpError {
    fn from(e: ForgeError) -> Self {
        Self(e.to_string())
    }
}

impl From<serde_json::Error> for OpError {
    fn from(e: serde_json::Error) -> Self {
        Self(format!("JSON error: {e}"))
    }
}

/// Result alias for tool operations.
pub type OpResult<T> = Result<T, OpError>;

/// One-line human description of a built-in preset.
pub fn preset_description(name: &str) -> &'static str {
    match name {
        "gate_arch" => "Race-track gate arch (SDF subtraction, arrays, mirrors, PBR materials)",
        "kart_chassis" => {
            "Low-poly kart chassis (SDF boolean cut-outs, composition, mirrored wheels)"
        }
        "spatial_pedestal" => {
            "XR spatial interaction pedestal (SDF smooth union, rotational array, glow)"
        }
        _ => "Built-in Heph Forge recipe",
    }
}

/// `forge.presets`: lists built-in presets, optionally filtered to one name,
/// optionally including the full recipe JSON.
pub fn presets(name: Option<&str>, include_recipes: bool) -> OpResult<Value> {
    let names: Vec<&str> = match name {
        Some(n) => {
            assets::builtin_recipe_json(n)?;
            vec![n]
        }
        None => BUILTIN_RECIPE_NAMES.to_vec(),
    };
    let mut list = Vec::with_capacity(names.len());
    for n in names {
        let mut entry = Map::new();
        entry.insert("name".into(), json!(n));
        entry.insert("description".into(), json!(preset_description(n)));
        entry.insert("uri".into(), json!(format!("forge://presets/{n}")));
        if include_recipes {
            let recipe: Value = serde_json::from_str(assets::builtin_recipe_json(n)?)?;
            entry.insert("recipe".into(), recipe);
        }
        list.push(Value::Object(entry));
    }
    Ok(json!({ "presets": list }))
}

/// [`presets`] driven by tool arguments (`name?`, `includeRecipes?`).
pub fn presets_tool(args: &Value) -> OpResult<Value> {
    let name = opt_str(args, "name")?;
    let include = opt_bool(args, "includeRecipes")?.unwrap_or(true);
    presets(name, include)
}

/// Parses (and validates) a recipe given either as a JSON object or as a
/// string containing JSON text.
pub fn parse_recipe_value(value: &Value) -> OpResult<ForgeRecipe> {
    match value {
        Value::String(text) => Ok(ForgeRecipe::from_json(text)?),
        Value::Object(_) => Ok(ForgeRecipe::from_json_value(value.clone())?),
        _ => Err(OpError::new(
            "`recipe` must be a JSON object or a string containing recipe JSON",
        )),
    }
}

/// Resolves exactly one of `recipe` / `preset` from tool arguments.
pub fn resolve_recipe(args: &Value) -> OpResult<ForgeRecipe> {
    let recipe = present(args, "recipe");
    let preset = present(args, "preset");
    match (recipe, preset) {
        (Some(r), None) => parse_recipe_value(r),
        (None, Some(Value::String(p))) => Ok(assets::builtin_recipe(p)?),
        (None, Some(_)) => Err(OpError::new("`preset` must be a string")),
        _ => Err(OpError::new(
            "provide exactly one of `recipe` (object or JSON string) or `preset` (name)",
        )),
    }
}

fn count_nodes(node: &Value) -> usize {
    let mut n = 1;
    if let Some(child) = node.get("child") {
        n += count_nodes(child);
    }
    if let Some(Value::Array(children)) = node.get("children") {
        n += children.iter().map(count_nodes).sum::<usize>();
    }
    n
}

/// `forge.recipe.validate`: never fails for an invalid recipe; instead it
/// reports `{ "valid": false, "error": ... }`.
pub fn validate_tool(args: &Value) -> OpResult<Value> {
    let Some(value) = present(args, "recipe") else {
        return Err(OpError::new("missing required argument `recipe`"));
    };
    match parse_recipe_value(value) {
        Ok(recipe) => {
            let root = serde_json::to_value(&recipe.root)?;
            Ok(json!({
                "valid": true,
                "name": recipe.name,
                "version": recipe.version,
                "materials": recipe.effective_materials().iter().map(|m| m.name.clone()).collect::<Vec<_>>(),
                "rootKind": recipe.root.kind_name(),
                "nodeCount": count_nodes(&root),
            }))
        }
        Err(e) => Ok(json!({ "valid": false, "error": e.0 })),
    }
}

/// Parsed parameters shared by every build front-end.
#[derive(Clone, Debug)]
pub struct BuildParams {
    /// Validated recipe.
    pub recipe: ForgeRecipe,
    /// LOD to export (`0..=2`).
    pub lod: usize,
    /// Whether to inline the `.glb` as base64 in the response.
    pub include_glb_base64: bool,
}

/// Parses `recipe|preset`, `lod?` and `includeGlbBase64?` from arguments.
pub fn parse_build_params(args: &Value) -> OpResult<BuildParams> {
    if !args.is_object() {
        return Err(OpError::new("arguments must be a JSON object"));
    }
    let recipe = resolve_recipe(args)?;
    let lod = match present(args, "lod") {
        None => 0,
        Some(v) => match v.as_u64() {
            Some(l) if (l as usize) < LOD_COUNT => l as usize,
            _ => return Err(OpError::new("`lod` must be an integer in 0..=2")),
        },
    };
    let include_glb_base64 = opt_bool(args, "includeGlbBase64")?.unwrap_or(false);
    Ok(BuildParams {
        recipe,
        lod,
        include_glb_base64,
    })
}

/// A finished build: the JSON summary and the exported `.glb` bytes.
#[derive(Clone, Debug)]
pub struct BuildOutput {
    /// JSON summary (see [`build_summary`]).
    pub summary: Value,
    /// Exported `.glb` bytes for the requested LOD.
    pub glb: Vec<u8>,
    /// Content hash of the asset (independent of LOD).
    pub content_hash: String,
    /// BLAKE3 hash of [`BuildOutput::glb`].
    pub glb_hash: String,
}

/// Builds a recipe and exports the requested LOD.
pub fn build_recipe(recipe: &ForgeRecipe, lod: usize) -> OpResult<BuildOutput> {
    let asset = build_asset(recipe)?;
    let glb = if lod == 0 {
        asset.glb.clone()
    } else {
        asset.export_glb(lod)?
    };
    let glb_hash = blake3_hex(&glb);
    let summary = build_summary(&asset, lod, &glb, &glb_hash);
    Ok(BuildOutput {
        summary,
        content_hash: asset.content_hash.clone(),
        glb_hash,
        glb,
    })
}

/// Builds from [`BuildParams`], inlining base64 when requested.
pub fn build_params(params: &BuildParams) -> OpResult<BuildOutput> {
    let mut out = build_recipe(&params.recipe, params.lod)?;
    if params.include_glb_base64 {
        let b64 = crate::base64::encode(&out.glb);
        if let Value::Object(map) = &mut out.summary {
            map.insert("glbBase64".into(), json!(b64));
        }
    }
    Ok(out)
}

/// The JSON summary of a build. Everything except `timingsMs` is
/// deterministic for a given recipe and LOD.
pub fn build_summary(asset: &ForgedAsset, lod: usize, glb: &[u8], glb_hash: &str) -> Value {
    let t = asset.timings;
    let ms = |us: u64| us as f64 / 1000.0;
    json!({
        "name": asset.recipe_name,
        "lod": lod,
        "contentHash": asset.content_hash,
        "glbHash": glb_hash,
        "glbBytes": glb.len(),
        "materials": asset.materials.iter().map(|m| m.name.clone()).collect::<Vec<_>>(),
        "stats": asset.stats,
        "aabb": { "min": asset.colliders.aabb.min, "max": asset.colliders.aabb.max },
        "timingsMs": {
            "total": ms(t.total_us),
            "evaluate": ms(t.evaluate_us),
            "simplify": ms(t.simplify_us),
            "surface": ms(t.surface_us),
            "collider": ms(t.collider_us),
            "export": ms(t.export_us),
        },
    })
}

/// Joins a user-supplied path onto `root`, rejecting absolute paths, drive
/// prefixes and `..` so tool arguments cannot leave the server root.
pub fn confine_path(root: &Path, user: &str) -> OpResult<PathBuf> {
    let rel = Path::new(user);
    if rel
        .components()
        .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(OpError::new(format!(
            "path `{user}` must be relative to the server working directory and must not contain `..`"
        )));
    }
    Ok(root.join(rel))
}

/// Checks that an existing `path` still lies under `root` after resolving
/// symlinks/junctions.
fn ensure_within(root: &Path, path: &Path) -> OpResult<()> {
    let canon_root = root
        .canonicalize()
        .map_err(|e| OpError::new(format!("cannot resolve `{}`: {e}", root.display())))?;
    let canon = path
        .canonicalize()
        .map_err(|e| OpError::new(format!("cannot resolve `{}`: {e}", path.display())))?;
    if canon.starts_with(&canon_root) {
        Ok(())
    } else {
        Err(OpError::new(format!(
            "`{}` resolves outside the server working directory",
            path.display()
        )))
    }
}

/// Resolves an output path inside `base_dir` and checks it names a `.glb`
/// file inside an existing directory.
pub fn resolve_output_path(base_dir: &Path, out: &str) -> OpResult<PathBuf> {
    if out.trim().is_empty() {
        return Err(OpError::new("`out` must not be empty"));
    }
    let path = confine_path(base_dir, out)?;
    let is_glb = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("glb"));
    if !is_glb {
        return Err(OpError::new("`out` must end with `.glb`"));
    }
    let parent = path.parent().unwrap_or(base_dir);
    if !parent.is_dir() {
        return Err(OpError::new(format!(
            "output directory `{}` does not exist",
            parent.display()
        )));
    }
    ensure_within(base_dir, parent)?;
    if path.exists() {
        ensure_within(base_dir, &path)?;
    }
    Ok(std::path::absolute(&path).unwrap_or(path))
}

/// `forge.build`: builds and optionally writes the `.glb` to `out`
/// (resolved relative to `base_dir`).
pub fn build_tool(args: &Value, base_dir: &Path) -> OpResult<Value> {
    let params = parse_build_params(args)?;
    let out_path = match present(args, "out") {
        None => None,
        Some(Value::String(s)) => Some(resolve_output_path(base_dir, s)?),
        Some(_) => return Err(OpError::new("`out` must be a string path")),
    };
    let BuildOutput {
        mut summary, glb, ..
    } = build_params(&params)?;
    if let Some(path) = out_path {
        std::fs::write(&path, &glb)
            .map_err(|e| OpError::new(format!("failed to write `{}`: {e}", path.display())))?;
        if let Value::Object(map) = &mut summary {
            map.insert("written".into(), json!(path.display().to_string()));
        }
    }
    Ok(summary)
}

/// `forge.inspect` on in-memory bytes.
pub fn inspect_bytes(bytes: &[u8]) -> OpResult<Value> {
    let info = heph_forge::validate_glb(bytes)?;
    let mut v = json!({
        "valid": true,
        "totalLength": info.total_length,
        "jsonLength": info.json_length,
        "binLength": info.bin_length,
        "generator": info.generator,
        "triangles": info.triangles,
        "vertices": info.vertices,
        "meshCount": info.mesh_count,
        "materialCount": info.material_count,
        "blake3": blake3_hex(bytes),
    });
    if let Some(extras) = info.json.get("asset").and_then(|a| a.get("extras")) {
        v["assetExtras"] = extras.clone();
    }
    Ok(v)
}

/// `forge.inspect` on a file path (resolved relative to `base_dir`).
pub fn inspect_file(path: &Path) -> OpResult<Value> {
    let meta = std::fs::metadata(path)
        .map_err(|e| OpError::new(format!("cannot read `{}`: {e}", path.display())))?;
    if !meta.is_file() {
        return Err(OpError::new(format!("`{}` is not a file", path.display())));
    }
    if meta.len() > MAX_GLB_FILE_BYTES {
        return Err(OpError::new(format!(
            "`{}` is {} bytes, larger than the {} byte inspection limit",
            path.display(),
            meta.len(),
            MAX_GLB_FILE_BYTES
        )));
    }
    let bytes = std::fs::read(path)
        .map_err(|e| OpError::new(format!("cannot read `{}`: {e}", path.display())))?;
    let mut v = inspect_bytes(&bytes)?;
    v["path"] = json!(path.display().to_string());
    Ok(v)
}

/// [`inspect_file`] driven by tool arguments (`path`, confined to `base_dir`).
pub fn inspect_tool(args: &Value, base_dir: &Path) -> OpResult<Value> {
    match present(args, "path") {
        Some(Value::String(p)) if !p.trim().is_empty() => {
            let path = confine_path(base_dir, p)?;
            if path.exists() {
                ensure_within(base_dir, &path)?;
            }
            inspect_file(&path)
        }
        _ => Err(OpError::new("missing required string argument `path`")),
    }
}

fn present<'a>(args: &'a Value, key: &str) -> Option<&'a Value> {
    args.get(key).filter(|v| !v.is_null())
}

fn opt_str<'a>(args: &'a Value, key: &str) -> OpResult<Option<&'a str>> {
    match present(args, key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(OpError::new(format!("`{key}` must be a string"))),
    }
}

fn opt_bool(args: &Value, key: &str) -> OpResult<Option<bool>> {
    match present(args, key) {
        None => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(OpError::new(format!("`{key}` must be a boolean"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("heph-forge-mcp-ops-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn presets_list_all_with_recipes() {
        let v = presets(None, true).unwrap();
        let list = v["presets"].as_array().unwrap();
        assert_eq!(list.len(), BUILTIN_RECIPE_NAMES.len());
        assert_eq!(list[0]["name"], "gate_arch");
        assert_eq!(list[0]["uri"], "forge://presets/gate_arch");
        assert_eq!(list[0]["recipe"]["name"], "gate_arch");
    }

    #[test]
    fn presets_filter_and_unknown() {
        let v = presets_tool(&json!({"name": "kart_chassis", "includeRecipes": false})).unwrap();
        let list = v["presets"].as_array().unwrap();
        assert_eq!(list.len(), 1);
        assert!(list[0].get("recipe").is_none());
        assert!(presets(Some("nope"), true).is_err());
        assert!(presets_tool(&json!({"name": 5})).is_err());
    }

    #[test]
    fn validate_reports_valid_and_invalid() {
        let ok = validate_tool(&json!({
            "recipe": {"name": "cube", "root": {"kind": "box", "size": [1, 1, 1]}}
        }))
        .unwrap();
        assert_eq!(ok["valid"], true);
        assert_eq!(ok["rootKind"], "box");
        assert_eq!(ok["nodeCount"], 1);

        let text = assets::builtin_recipe_json("gate_arch").unwrap();
        let ok = validate_tool(&json!({ "recipe": text })).unwrap();
        assert_eq!(ok["valid"], true);
        assert!(ok["nodeCount"].as_u64().unwrap() > 5);

        let bad = validate_tool(&json!({
            "recipe": {"name": "bad", "root": {"kind": "sphere", "radius": -1.0}}
        }))
        .unwrap();
        assert_eq!(bad["valid"], false);
        assert!(bad["error"].as_str().unwrap().contains("invalid recipe"));

        assert!(validate_tool(&json!({})).is_err());
    }

    #[test]
    fn build_params_validation() {
        assert!(parse_build_params(&json!({})).is_err());
        assert!(parse_build_params(&json!({"preset": "gate_arch", "recipe": {}})).is_err());
        assert!(parse_build_params(&json!({"preset": "gate_arch", "lod": 3})).is_err());
        assert!(parse_build_params(&json!({"preset": "gate_arch", "lod": -1})).is_err());
        assert!(parse_build_params(&json!([1])).is_err());
        let p =
            parse_build_params(&json!({"preset": "gate_arch", "lod": 2, "recipe": null})).unwrap();
        assert_eq!(p.lod, 2);
        assert!(!p.include_glb_base64);
    }

    #[test]
    fn build_tool_writes_glb_and_inspects_it() {
        let dir = tmp_dir("build");
        let v = build_tool(
            &json!({"preset": "spatial_pedestal", "lod": 1, "out": "pedestal.glb"}),
            &dir,
        )
        .unwrap();
        assert_eq!(v["lod"], 1);
        assert_eq!(v["contentHash"].as_str().unwrap().len(), 64);
        let written = PathBuf::from(v["written"].as_str().unwrap());
        assert!(written.is_file());
        let bytes = std::fs::read(&written).unwrap();
        assert_eq!(bytes.len() as u64, v["glbBytes"].as_u64().unwrap());
        assert_eq!(blake3_hex(&bytes), v["glbHash"].as_str().unwrap());

        let info = inspect_tool(&json!({"path": "pedestal.glb"}), &dir).unwrap();
        assert_eq!(info["valid"], true);
        assert_eq!(info["triangles"], v["stats"]["lodTriangles"][1]);
        assert_eq!(info["blake3"], v["glbHash"]);
        assert_eq!(info["assetExtras"]["lod"], 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn build_is_deterministic_apart_from_timings() {
        let a = build_recipe(&assets::kart_chassis_recipe(), 0).unwrap();
        let b = build_recipe(&assets::kart_chassis_recipe(), 0).unwrap();
        assert_eq!(a.glb, b.glb);
        assert_eq!(a.content_hash, b.content_hash);
        let strip = |mut v: Value| {
            v.as_object_mut().unwrap().remove("timingsMs");
            v
        };
        assert_eq!(strip(a.summary), strip(b.summary));
    }

    #[test]
    fn base64_inline_matches_glb() {
        let p =
            parse_build_params(&json!({"preset": "gate_arch", "includeGlbBase64": true})).unwrap();
        let out = build_params(&p).unwrap();
        assert_eq!(
            out.summary["glbBase64"].as_str().unwrap(),
            crate::base64::encode(&out.glb)
        );
    }

    #[test]
    fn output_path_rules() {
        let dir = tmp_dir("paths");
        assert!(resolve_output_path(&dir, "").is_err());
        assert!(resolve_output_path(&dir, "model.gltf").is_err());
        assert!(resolve_output_path(&dir, "missing/sub/model.glb").is_err());
        assert!(resolve_output_path(&dir, "model.GLB").is_ok());
        assert!(resolve_output_path(&dir, "../escape.glb").is_err());
        assert!(resolve_output_path(&dir, "./ok.glb").is_ok());
        let abs = std::env::temp_dir().join("abs.glb");
        assert!(resolve_output_path(&dir, abs.to_str().unwrap()).is_err());
        assert!(inspect_tool(&json!({"path": "../x.glb"}), &dir).is_err());
        assert!(build_tool(&json!({"preset": "gate_arch", "out": 3}), &dir).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn inspect_rejects_bad_input() {
        let dir = tmp_dir("inspect");
        assert!(inspect_tool(&json!({}), &dir).is_err());
        assert!(inspect_tool(&json!({"path": "absent.glb"}), &dir).is_err());
        std::fs::write(dir.join("junk.glb"), b"not a glb file at all").unwrap();
        let err = inspect_tool(&json!({"path": "junk.glb"}), &dir).unwrap_err();
        assert!(err.0.contains("invalid GLB"), "{err}");
        assert!(inspect_tool(&json!({"path": "."}), &dir).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
