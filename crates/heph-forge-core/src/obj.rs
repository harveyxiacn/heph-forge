//! Deterministic Wavefront `.obj` / `.mtl` export.
//!
//! [`export_obj`] writes one `g`/`usemtl` group per submesh with `v`, `vt`,
//! `vn` and `f v/vt/vn` records. All floats use Rust's shortest round-trip
//! formatting (negative zero is normalized), so identical assets produce
//! byte-identical text.

use crate::error::{ForgeError, Result};
use crate::mesh::{Mesh, SubMesh};
use crate::pipeline::{ForgedAsset, LOD_COUNT};
use crate::recipe::MaterialDef;
use std::fmt::Write as _;

/// Formats a finite `f32` deterministically (`-0.0` becomes `0`).
pub(crate) fn fmt_f32(v: f32) -> String {
    if v == 0.0 {
        "0".to_string()
    } else {
        format!("{v}")
    }
}

/// Checks that every float is finite and returns an export error otherwise.
pub(crate) fn check_finite(what: &str, values: &[f32]) -> Result<()> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(ForgeError::Export(format!(
            "{what} contains a non-finite value"
        )))
    }
}

/// Validates the structural invariants every text exporter relies on.
pub(crate) fn check_mesh(mesh: &Mesh, materials: &[MaterialDef]) -> Result<()> {
    if materials.is_empty() {
        return Err(ForgeError::Export(
            "cannot export without materials".to_string(),
        ));
    }
    for (i, sm) in mesh.submeshes.iter().enumerate() {
        let n = sm.positions.len();
        if sm.normals.len() != n || sm.uvs.len() != n {
            return Err(ForgeError::Export(format!(
                "submesh {i} has mismatched attribute counts"
            )));
        }
        if sm.material >= materials.len() {
            return Err(ForgeError::Export(format!(
                "submesh {i} references material {} but only {} exist",
                sm.material,
                materials.len()
            )));
        }
        if sm.indices.len() % 3 != 0 || sm.indices.iter().any(|&ix| ix as usize >= n) {
            return Err(ForgeError::Export(format!(
                "submesh {i} has invalid triangle indices"
            )));
        }
        for p in &sm.positions {
            check_finite("position", p)?;
        }
        for p in &sm.normals {
            check_finite("normal", p)?;
        }
        for p in &sm.uvs {
            check_finite("uv", p)?;
        }
    }
    Ok(())
}

/// Turns arbitrary text into a `[A-Za-z0-9_]+` identifier that never starts
/// with a digit. Empty input becomes `fallback`.
pub(crate) fn sanitize_ident(text: &str, fallback: &str) -> String {
    let mut out: String = text
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if out.is_empty() {
        out = fallback.to_string();
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

/// Unique, sanitized identifier per material (collisions get an index suffix).
pub(crate) fn material_idents(materials: &[MaterialDef]) -> Vec<String> {
    let mut used: Vec<String> = Vec::with_capacity(materials.len());
    for (i, m) in materials.iter().enumerate() {
        let mut id = sanitize_ident(&m.name, "material");
        if used.contains(&id) {
            id = format!("{id}_{i}");
        }
        used.push(id);
    }
    used
}

fn write_mtl(materials: &[MaterialDef], idents: &[String]) -> String {
    let mut s = String::new();
    s.push_str("# Heph Forge .mtl (deterministic)\n");
    for (m, id) in materials.iter().zip(idents) {
        let _ = writeln!(s, "\nnewmtl {id}");
        let [r, g, b, a] = m.base_color;
        // Specular color: dielectric 4% F0 blended towards base color by metalness.
        let spec = |c: f32| 0.04 + (c - 0.04) * m.metallic;
        let shininess = (1.0 - m.roughness).clamp(0.0, 1.0);
        let _ = writeln!(s, "Ka 0 0 0");
        let _ = writeln!(s, "Kd {} {} {}", fmt_f32(r), fmt_f32(g), fmt_f32(b));
        let _ = writeln!(
            s,
            "Ks {} {} {}",
            fmt_f32(spec(r)),
            fmt_f32(spec(g)),
            fmt_f32(spec(b))
        );
        let _ = writeln!(
            s,
            "Ke {} {} {}",
            fmt_f32(m.emissive[0]),
            fmt_f32(m.emissive[1]),
            fmt_f32(m.emissive[2])
        );
        let _ = writeln!(s, "Ns {}", fmt_f32(shininess * shininess * 1000.0));
        let _ = writeln!(s, "d {}", fmt_f32(a));
        let _ = writeln!(s, "illum 2");
        // Physically based extension understood by modern importers.
        let _ = writeln!(s, "Pr {}", fmt_f32(m.roughness));
        let _ = writeln!(s, "Pm {}", fmt_f32(m.metallic));
    }
    s
}

fn write_submesh(out: &mut String, sm: &SubMesh, ident: &str, index: usize, base: usize) {
    let _ = writeln!(out, "g sub{index}_{ident}");
    let _ = writeln!(out, "usemtl {ident}");
    for p in &sm.positions {
        let _ = writeln!(
            out,
            "v {} {} {}",
            fmt_f32(p[0]),
            fmt_f32(p[1]),
            fmt_f32(p[2])
        );
    }
    for t in &sm.uvs {
        let _ = writeln!(out, "vt {} {}", fmt_f32(t[0]), fmt_f32(t[1]));
    }
    for n in &sm.normals {
        let _ = writeln!(
            out,
            "vn {} {} {}",
            fmt_f32(n[0]),
            fmt_f32(n[1]),
            fmt_f32(n[2])
        );
    }
    let (tris, _) = sm.indices.as_chunks::<3>();
    for tri in tris {
        let a = tri[0] as usize + base + 1;
        let b = tri[1] as usize + base + 1;
        let c = tri[2] as usize + base + 1;
        let _ = writeln!(out, "f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}");
    }
}

/// Exports LOD `lod` (`0..=2`) as Wavefront OBJ text plus its MTL library.
///
/// Returns `(obj, mtl)`. The OBJ references the library as
/// `mtllib <recipe>.mtl`, where `<recipe>` is the sanitized recipe name.
pub fn export_obj(asset: &ForgedAsset, lod: usize) -> Result<(String, String)> {
    if lod >= LOD_COUNT {
        return Err(ForgeError::InvalidLod(lod));
    }
    let mesh = asset.lod(lod)?;
    check_mesh(mesh, &asset.materials)?;
    let idents = material_idents(&asset.materials);
    let name = sanitize_ident(&asset.recipe_name, "asset");

    let mut obj = String::new();
    let _ = writeln!(obj, "# Heph Forge .obj (deterministic)");
    let _ = writeln!(
        obj,
        "# recipe: {name}  lod: {lod}  hash: {}",
        asset.content_hash
    );
    let _ = writeln!(obj, "mtllib {name}.mtl");
    let _ = writeln!(obj, "o {name}");
    let mut base = 0usize;
    for (i, sm) in mesh.submeshes.iter().enumerate() {
        write_submesh(&mut obj, sm, &idents[sm.material], i, base);
        base += sm.positions.len();
    }
    Ok((obj, write_mtl(&asset.materials, &idents)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_handles_edge_cases() {
        assert_eq!(sanitize_ident("my mat-1", "x"), "my_mat_1");
        assert_eq!(sanitize_ident("1abc", "x"), "_1abc");
        assert_eq!(sanitize_ident("", "x"), "x");
    }

    #[test]
    fn float_format_normalizes_negative_zero() {
        assert_eq!(fmt_f32(-0.0), "0");
        assert_eq!(fmt_f32(0.5), "0.5");
        assert_eq!(fmt_f32(-1.25), "-1.25");
    }

    #[test]
    fn duplicate_material_names_get_unique_idents() {
        let a = MaterialDef {
            name: "m a".into(),
            ..Default::default()
        };
        let b = MaterialDef {
            name: "m_a".into(),
            ..Default::default()
        };
        let ids = material_idents(&[a, b]);
        assert_eq!(ids, vec!["m_a".to_string(), "m_a_1".to_string()]);
    }

    #[test]
    fn invalid_lod_is_rejected() {
        let asset = crate::build_asset(&crate::assets::gate_arch_recipe()).unwrap();
        assert!(matches!(
            export_obj(&asset, 3),
            Err(ForgeError::InvalidLod(3))
        ));
    }
}
