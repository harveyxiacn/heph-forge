//! Syntax, consistency and determinism tests for the OBJ/MTL/USDA exporters
//! plus end-to-end checks for all nine built-in recipes.

use heph_forge::assets::{self, BUILTIN_RECIPE_NAMES};
use heph_forge::{ForgeError, LOD_COUNT, build_asset, export_obj, export_usda, validate_glb};
use std::collections::BTreeSet;

fn forge(name: &str) -> heph_forge::ForgedAsset {
    build_asset(&assets::builtin_recipe(name).unwrap()).unwrap()
}

/// Strict structural parse of an OBJ/MTL pair; returns (vertices, faces).
fn check_obj(obj: &str, mtl: &str, name: &str) -> (usize, usize) {
    let mut mtls = BTreeSet::new();
    for line in mtl.lines() {
        if let Some(n) = line.strip_prefix("newmtl ") {
            assert!(!n.contains(' '));
            assert!(mtls.insert(n.to_string()), "duplicate material {n}");
        }
    }
    assert!(!mtls.is_empty());
    for key in ["Kd ", "Ke ", "Ns ", "d ", "illum "] {
        assert_eq!(
            mtl.lines().filter(|l| l.starts_with(key)).count(),
            mtls.len()
        );
    }
    assert!(obj.contains(&format!("mtllib {name}.mtl\n")));
    let (mut v, mut vt, mut vn, mut f) = (0usize, 0usize, 0usize, 0usize);
    let mut current: Option<String> = None;
    for line in obj.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            None | Some("#") | Some("mtllib") | Some("o") | Some("g") => {}
            Some("usemtl") => {
                let m = it.next().unwrap();
                assert!(mtls.contains(m), "usemtl {m} not defined in mtl");
                current = Some(m.to_string());
            }
            Some("v") | Some("vn") => {
                let vals: Vec<f32> = it.map(|x| x.parse().unwrap()).collect();
                assert_eq!(vals.len(), 3);
                assert!(vals.iter().all(|x| x.is_finite()));
                if line.starts_with("vn") {
                    vn += 1
                } else {
                    v += 1
                }
            }
            Some("vt") => {
                let vals: Vec<f32> = it.map(|x| x.parse().unwrap()).collect();
                assert_eq!(vals.len(), 2);
                vt += 1;
            }
            Some("f") => {
                assert!(current.is_some(), "face before usemtl");
                let idx: Vec<Vec<usize>> = it
                    .map(|c| c.split('/').map(|n| n.parse().unwrap()).collect())
                    .collect();
                assert_eq!(idx.len(), 3);
                for c in idx {
                    assert_eq!(c.len(), 3);
                    assert!(c[0] >= 1 && c[0] <= v);
                    assert!(c[1] >= 1 && c[1] <= vt);
                    assert!(c[2] >= 1 && c[2] <= vn);
                }
                f += 1;
            }
            Some(other) => panic!("unexpected OBJ record `{other}`"),
        }
    }
    assert_eq!(v, vt);
    assert_eq!(v, vn);
    assert!(!obj.contains("-0 ") && !obj.contains("NaN") && !obj.contains("inf"));
    (v, f)
}

/// Checks bracket balance (outside string literals) and returns the text.
fn check_balanced(text: &str) {
    let mut stack = Vec::new();
    let mut in_str = false;
    for c in text.chars() {
        match c {
            '"' => in_str = !in_str,
            '{' | '[' | '(' if !in_str => stack.push(c),
            '}' | ']' | ')' if !in_str => {
                let open = stack.pop().expect("unbalanced closer");
                assert_eq!(
                    (open, c),
                    match c {
                        '}' => ('{', '}'),
                        ']' => ('[', ']'),
                        _ => ('(', ')'),
                    }
                );
            }
            _ => {}
        }
    }
    assert!(stack.is_empty() && !in_str);
}

fn list_len(line: &str) -> usize {
    let body = line.split_once(" = [").unwrap().1;
    let body = &body[..body.rfind(']').unwrap()];
    if body.trim().is_empty() {
        0
    } else if body.starts_with('(') {
        body.matches('(').count()
    } else {
        body.split(", ").count()
    }
}

/// Parses `.usda` meshes: topology consistency and valid material bindings.
fn check_usda(usda: &str, name: &str) -> usize {
    assert!(usda.starts_with("#usda 1.0\n"));
    assert!(usda.contains(&format!("defaultPrim = \"{name}\"")));
    assert!(usda.contains("upAxis = \"Y\""));
    assert!(usda.contains(&format!("def Xform \"{name}\"")));
    check_balanced(usda);
    let materials: BTreeSet<String> = usda
        .lines()
        .filter_map(|l| l.trim().strip_prefix("def Material \""))
        .map(|r| r.trim_end_matches('"').to_string())
        .collect();
    assert!(!materials.is_empty());
    assert_eq!(
        usda.matches("uniform token info:id = \"UsdPreviewSurface\"")
            .count(),
        materials.len()
    );
    let mut meshes = 0;
    let (mut counts, mut pts, mut nrm, mut st) = (0, 0, 0, 0);
    for line in usda.lines().map(str::trim) {
        if line.starts_with("def Mesh ") {
            meshes += 1;
        } else if line.starts_with("int[] faceVertexCounts") {
            counts = list_len(line);
            assert!(
                line.split_once(" = [")
                    .unwrap()
                    .1
                    .split(", ")
                    .all(|t| t.trim_end_matches(']') == "3")
            );
        } else if line.starts_with("int[] faceVertexIndices") {
            assert_eq!(list_len(line), counts * 3);
        } else if line.starts_with("point3f[] points") {
            pts = list_len(line);
        } else if line.starts_with("normal3f[] normals") {
            nrm = list_len(line);
            assert_eq!(nrm, pts);
        } else if line.starts_with("texCoord2f[] primvars:st") {
            st = list_len(line);
            assert_eq!(st, pts);
        } else if let Some(r) = line.strip_prefix("rel material:binding = </") {
            let m = r.trim_end_matches('>').rsplit('/').next().unwrap();
            assert!(materials.contains(m), "binding to missing material {m}");
            assert!(r.starts_with(&format!("{name}/Materials/")));
        }
    }
    assert!(meshes > 0 && counts > 0 && st > 0 && nrm > 0);
    meshes
}

#[test]
fn all_builtin_recipes_are_registered() {
    assert_eq!(BUILTIN_RECIPE_NAMES.len(), 19);
    for n in [
        "sci_fi_crate",
        "medieval_tower",
        "mech_drone",
        "rust_spider",
        "patrol_hound",
        "elemental_fox",
        "ash_trainer",
        "pikachu",
        "charmander",
        "charmeleon",
        "charizard",
        "squirtle",
        "bulbasaur",
        "pidgey",
        "rattata",
        "pallet_house",
    ] {
        assert!(BUILTIN_RECIPE_NAMES.contains(&n));
        assert_eq!(assets::builtin_recipe(n).unwrap().name, n);
    }
}

#[test]
fn all_builtins_build_with_valid_lods_colliders_and_glb() {
    for name in BUILTIN_RECIPE_NAMES {
        let asset = forge(name);
        let t = asset.stats.lod_triangles;
        assert!(
            t[0] > t[1] && t[1] > t[2] && t[2] > 0,
            "{name} LODs not decreasing: {t:?}"
        );
        assert!(
            asset.colliders.convex_hull.vertices.len() >= 4,
            "{name} hull"
        );
        assert!(
            asset.stats.simplified_vertices > 0,
            "{name} simplified collider"
        );
        assert!(
            asset.colliders.aabb.max[0] > asset.colliders.aabb.min[0],
            "{name} aabb"
        );
        let info = validate_glb(&asset.glb).unwrap();
        assert_eq!(info.triangles, t[0]);
        for (lod, &tris) in t.iter().enumerate() {
            let glb = asset.export_glb(lod).unwrap();
            assert_eq!(
                validate_glb(&glb).unwrap().triangles,
                tris,
                "{name} lod{lod}"
            );
        }
    }
}

#[test]
fn new_presets_use_multiple_materials_and_report_timings() {
    for name in [
        "sci_fi_crate",
        "medieval_tower",
        "mech_drone",
        "rust_spider",
        "patrol_hound",
        "elemental_fox",
    ] {
        let asset = forge(name);
        assert!(asset.materials.len() >= 3, "{name}");
        assert!(asset.lods[0].submesh_count() >= 3, "{name}");
        eprintln!(
            "preset {name}: {:.2} ms, tris {:?}, verts {:?}",
            asset.build_ms(),
            asset.stats.lod_triangles,
            asset.stats.lod_vertices
        );
    }
}

#[test]
fn obj_and_mtl_are_syntactically_valid_for_every_builtin_and_lod() {
    for name in BUILTIN_RECIPE_NAMES {
        let asset = forge(name);
        for lod in 0..LOD_COUNT {
            let (obj, mtl) = export_obj(&asset, lod).unwrap();
            let (_, faces) = check_obj(&obj, &mtl, name);
            assert_eq!(faces, asset.stats.lod_triangles[lod], "{name} lod{lod}");
            let verts = obj.lines().filter(|l| l.starts_with("v ")).count();
            assert_eq!(verts, asset.stats.lod_vertices[lod]);
            let groups = obj.lines().filter(|l| l.starts_with("usemtl ")).count();
            assert_eq!(groups, asset.stats.lod_submeshes[lod]);
        }
    }
}

#[test]
fn usda_is_syntactically_valid_for_every_builtin_and_lod() {
    for name in BUILTIN_RECIPE_NAMES {
        let asset = forge(name);
        for lod in 0..LOD_COUNT {
            let usda = export_usda(&asset, lod).unwrap();
            let meshes = check_usda(&usda, name);
            assert_eq!(meshes, asset.stats.lod_submeshes[lod]);
            let tris: usize = usda
                .lines()
                .filter(|l| l.trim().starts_with("int[] faceVertexCounts"))
                .map(|l| list_len(l.trim()))
                .sum();
            assert_eq!(tris, asset.stats.lod_triangles[lod], "{name} lod{lod}");
        }
    }
}

#[test]
fn exporters_are_byte_deterministic_across_independent_builds() {
    for name in BUILTIN_RECIPE_NAMES {
        let a = forge(name);
        let b = forge(name);
        assert_eq!(a.content_hash, b.content_hash, "{name}");
        for lod in 0..LOD_COUNT {
            assert_eq!(export_obj(&a, lod).unwrap(), export_obj(&b, lod).unwrap());
            assert_eq!(export_usda(&a, lod).unwrap(), export_usda(&b, lod).unwrap());
            assert_eq!(a.export_glb(lod).unwrap(), b.export_glb(lod).unwrap());
            // Repeat export from the same asset is stable too.
            assert_eq!(export_usda(&a, lod).unwrap(), export_usda(&a, lod).unwrap());
        }
    }
}

#[test]
fn exporters_reject_invalid_lod() {
    let asset = forge("mech_drone");
    assert!(matches!(
        export_obj(&asset, LOD_COUNT),
        Err(ForgeError::InvalidLod(3))
    ));
    assert!(matches!(
        export_usda(&asset, 7),
        Err(ForgeError::InvalidLod(7))
    ));
}

#[test]
fn material_names_are_sanitized_into_valid_identifiers() {
    let json = r#"{
      "name": "9 weird name!",
      "version": 1,
      "materials": [ { "name": "my mat", "baseColor": [1,0,0,1] }, { "name": "my_mat" } ],
      "root": { "kind": "group", "children": [
        { "kind": "box", "material": "my mat" },
        { "kind": "transform", "translation": [2,0,0], "child": { "kind": "box", "material": "my_mat" } }
      ] }
    }"#;
    let asset = heph_forge::build_asset_json(json).unwrap();
    let (obj, mtl) = export_obj(&asset, 0).unwrap();
    assert!(mtl.contains("newmtl my_mat\n") && mtl.contains("newmtl my_mat_1\n"));
    assert!(obj.contains("mtllib _9_weird_name_.mtl"));
    let usda = export_usda(&asset, 0).unwrap();
    check_usda(&usda, "_9_weird_name_");
}
