//! Independent glTF 2.0 binary (.glb) conformance tests.
//!
//! Uses a standalone parser (`tests/common/mod.rs`) that does not share code
//! with the exporter, alongside the crate's own [`validate_glb`].

mod common;

use common::ParsedGlb;
use heph_forge::{ForgedAsset, assets, build_asset, build_asset_json, validate_glb};
use std::collections::BTreeSet;

fn check_glb(bytes: &[u8], asset: &ForgedAsset, lod: usize) {
    let glb = ParsedGlb::parse(bytes);
    let json = &glb.json;

    // --- asset header & metadata ---------------------------------------
    assert_eq!(json["asset"]["version"].as_str(), Some("2.0"));
    let generator = json["asset"]["generator"].as_str().expect("generator");
    assert!(
        generator.contains("Heph Forge"),
        "generator was `{generator}`"
    );
    let extras = &json["asset"]["extras"];
    assert_eq!(extras["recipe"].as_str(), Some(asset.recipe_name.as_str()));
    assert_eq!(
        extras["contentHash"].as_str(),
        Some(asset.content_hash.as_str())
    );
    assert_eq!(extras["lod"].as_u64(), Some(lod as u64));
    for (i, info) in extras["lods"]
        .as_array()
        .expect("lods extras")
        .iter()
        .enumerate()
    {
        assert_eq!(info["level"].as_u64(), Some(i as u64));
        assert_eq!(
            info["triangles"].as_u64().unwrap() as usize,
            asset.stats.lod_triangles[i]
        );
        assert_eq!(
            info["vertices"].as_u64().unwrap() as usize,
            asset.stats.lod_vertices[i]
        );
        assert_eq!(
            info["submeshes"].as_u64().unwrap() as usize,
            asset.stats.lod_submeshes[i]
        );
    }
    let extras_colliders = &extras["colliders"];
    for (k, axis) in ["x", "y", "z"].iter().enumerate() {
        assert!(
            (extras_colliders["aabbMin"][k].as_f64().unwrap() as f32 - asset.colliders.aabb.min[k])
                .abs()
                < 1e-6
        );
        assert!(
            (extras_colliders["aabbMax"][k].as_f64().unwrap() as f32 - asset.colliders.aabb.max[k])
                .abs()
                < 1e-6
        );
        let _ = axis;
    }
    assert_eq!(
        extras_colliders["hullVertexCount"].as_u64().unwrap() as usize,
        asset.colliders.convex_hull.vertex_count()
    );
    assert_eq!(
        extras_colliders["hullTriangleCount"].as_u64().unwrap() as usize,
        asset.colliders.convex_hull.triangle_count()
    );
    assert_eq!(
        extras_colliders["simplifiedVertices"]
            .as_array()
            .unwrap()
            .len(),
        asset.colliders.simplified_vertices.len()
    );

    // --- scene graph references ----------------------------------------
    assert_eq!(json["scene"].as_u64(), Some(0));
    let scenes = json["scenes"].as_array().expect("scenes");
    assert_eq!(scenes.len(), 1);
    assert_eq!(scenes[0]["name"].as_str(), Some(asset.recipe_name.as_str()));
    let scene_nodes = scenes[0]["nodes"].as_array().expect("scene nodes");
    if asset.skeleton.is_empty() {
        assert_eq!(scene_nodes.len(), 1);
    } else {
        let root_bones = asset.skeleton.iter().filter(|b| b.parent.is_none()).count();
        assert_eq!(scene_nodes.len(), 1 + root_bones);
    }
    let root_node = scene_nodes[0].as_u64().unwrap() as usize;
    assert!(root_node < json["nodes"].as_array().unwrap().len());
    let mesh_index = json["nodes"][root_node]["mesh"].as_u64().unwrap() as usize;
    if !asset.skeleton.is_empty() {
        assert_eq!(json["nodes"][root_node]["skin"].as_u64(), Some(0));
        let skins = json["skins"].as_array().expect("skins");
        assert_eq!(skins.len(), 1);
        assert_eq!(
            skins[0]["joints"].as_array().unwrap().len(),
            asset.skeleton.len()
        );
    }
    assert_eq!(
        json["nodes"][root_node]["name"].as_str(),
        Some(format!("{}_LOD{lod}", asset.recipe_name).as_str())
    );
    let meshes = json["meshes"].as_array().expect("meshes");
    assert_eq!(meshes.len(), 1);
    let mesh_json = &meshes[mesh_index];
    assert_eq!(
        mesh_json["name"].as_str(),
        Some(format!("{}_LOD{lod}", asset.recipe_name).as_str())
    );
    let primitives = mesh_json["primitives"].as_array().expect("primitives");

    // --- materials ------------------------------------------------------
    let materials = json["materials"].as_array().expect("materials");
    assert_eq!(materials.len(), asset.materials.len());
    for (mi, (mat_json, mat_def)) in materials.iter().zip(&asset.materials).enumerate() {
        assert_eq!(mat_json["name"].as_str(), Some(mat_def.name.as_str()));
        let pbr = &mat_json["pbrMetallicRoughness"];
        let base = pbr["baseColorFactor"].as_array().expect("baseColorFactor");
        assert_eq!(base.len(), 4, "material {mi}");
        for (k, slot) in base.iter().enumerate() {
            let v = slot.as_f64().unwrap() as f32;
            assert!((0.0..=1.0).contains(&v));
            assert!((v - mat_def.base_color[k]).abs() < 1e-6);
        }
        let metallic = pbr["metallicFactor"].as_f64().unwrap() as f32;
        let roughness = pbr["roughnessFactor"].as_f64().unwrap() as f32;
        assert!((metallic - mat_def.metallic).abs() < 1e-6);
        assert!((roughness - mat_def.roughness).abs() < 1e-6);
        assert!((0.0..=1.0).contains(&metallic));
        assert!((0.0..=1.0).contains(&roughness));
        let emissive = mat_json["emissiveFactor"]
            .as_array()
            .expect("emissiveFactor");
        assert_eq!(emissive.len(), 3);
        for (k, slot) in emissive.iter().enumerate() {
            let v = slot.as_f64().unwrap() as f32;
            assert!((v - mat_def.emissive[k]).abs() < 1e-6);
            assert!((0.0..=1.0).contains(&v));
        }
        if mat_def.base_color[3] < 1.0 {
            assert_eq!(mat_json["alphaMode"].as_str(), Some("BLEND"));
        } else {
            assert!(mat_json.get("alphaMode").is_none());
        }
        if let Some(strength) = mat_def.emissive_strength
            && strength > 1.0
        {
            let got = mat_json["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"]
                .as_f64()
                .expect("emissiveStrength") as f32;
            assert!((got - strength).abs() < 1e-5);
        }
        if mat_def.pattern.is_some() {
            assert!(pbr.get("baseColorTexture").is_some());
        } else {
            assert!(pbr.get("baseColorTexture").is_none());
        }
    }

    // --- primitives & accessors ----------------------------------------
    let lod_mesh = &asset.lods[lod];
    assert_eq!(primitives.len(), lod_mesh.submeshes.len());
    assert!(!primitives.is_empty());
    let view_count = json["bufferViews"].as_array().unwrap().len();
    let accessor_count = json["accessors"].as_array().unwrap().len();
    let image_count = json
        .get("images")
        .and_then(|v| v.as_array())
        .map_or(0, Vec::len);
    assert_eq!(
        view_count,
        accessor_count + image_count,
        "one unshared bufferView per accessor and embedded image"
    );

    let mut total_tris = 0usize;
    let mut total_verts = 0usize;
    let mut used_materials: BTreeSet<usize> = BTreeSet::new();

    for (pi, prim) in primitives.iter().enumerate() {
        assert_eq!(
            prim["mode"].as_u64(),
            Some(4),
            "primitive {pi} must be TRIANGLES"
        );
        let attrs = prim["attributes"].as_object().expect("attributes");
        assert!(attrs.contains_key("POSITION"));
        assert!(attrs.contains_key("NORMAL"));
        assert!(attrs.contains_key("TEXCOORD_0"));
        if asset.skeleton.is_empty() {
            assert_eq!(attrs.len(), 3, "unexpected extra attribute");
        } else {
            assert!(attrs.contains_key("JOINTS_0"));
            assert!(attrs.contains_key("WEIGHTS_0"));
            assert_eq!(attrs.len(), 5, "unexpected extra attribute on rigged mesh");
        }

        let pos_acc = prim["attributes"]["POSITION"].as_u64().unwrap() as usize;
        let nrm_acc = prim["attributes"]["NORMAL"].as_u64().unwrap() as usize;
        let uv_acc = prim["attributes"]["TEXCOORD_0"].as_u64().unwrap() as usize;
        let idx_acc = prim["indices"].as_u64().expect("indices accessor") as usize;
        assert!(pos_acc < accessor_count && nrm_acc < accessor_count);
        assert!(uv_acc < accessor_count && idx_acc < accessor_count);
        // Separate bufferViews for each accessor in this exporter.
        for other in [nrm_acc, uv_acc, idx_acc] {
            assert_ne!(pos_acc, other);
        }

        let positions = glb.read_f32(pos_acc, "VEC3");
        let normals = glb.read_f32(nrm_acc, "VEC3");
        let uvs = glb.read_f32(uv_acc, "VEC2");
        let indices = glb.read_indices(idx_acc);
        let vertex_count = positions.len();
        assert!(vertex_count > 0);
        assert_eq!(normals.len(), vertex_count);
        assert_eq!(uvs.len(), vertex_count);

        // Accessor boundary validation: declared counts match data and views.
        let pos_json = &json["accessors"][pos_acc];
        let nrm_json = &json["accessors"][nrm_acc];
        let uv_json = &json["accessors"][uv_acc];
        let idx_json = &json["accessors"][idx_acc];
        assert_eq!(pos_json["count"].as_u64().unwrap() as usize, vertex_count);
        assert_eq!(nrm_json["count"].as_u64().unwrap() as usize, vertex_count);
        assert_eq!(uv_json["count"].as_u64().unwrap() as usize, vertex_count);
        assert_eq!(idx_json["count"].as_u64().unwrap() as usize, indices.len());
        assert_eq!(pos_json["componentType"].as_u64(), Some(5126));
        assert_eq!(pos_json["type"].as_str(), Some("VEC3"));
        assert_eq!(nrm_json["componentType"].as_u64(), Some(5126));
        assert_eq!(nrm_json["type"].as_str(), Some("VEC3"));
        assert_eq!(uv_json["componentType"].as_u64(), Some(5126));
        assert_eq!(uv_json["type"].as_str(), Some("VEC2"));
        assert_eq!(idx_json["componentType"].as_u64(), Some(5125));
        assert_eq!(idx_json["type"].as_str(), Some("SCALAR"));
        assert!(nrm_json.get("min").is_none() && nrm_json.get("max").is_none());
        assert!(uv_json.get("min").is_none() && uv_json.get("max").is_none());
        assert!(idx_json.get("min").is_none() && idx_json.get("max").is_none());

        // Every bufferView must be 4-byte aligned and lie within the buffer.
        for acc_idx in [pos_acc, nrm_acc, uv_acc, idx_acc] {
            let view_idx = json["accessors"][acc_idx]["bufferView"].as_u64().unwrap() as usize;
            let view = &json["bufferViews"][view_idx];
            assert!(view["byteOffset"].as_u64().unwrap().is_multiple_of(4));
            assert!(view["byteLength"].as_u64().unwrap().is_multiple_of(4));
            assert_eq!(view["buffer"].as_u64(), Some(0));
        }

        // POSITION min/max must be present, tight and bound every vertex.
        let stated_min = pos_json["min"].as_array().expect("POSITION min");
        let stated_max = pos_json["max"].as_array().expect("POSITION max");
        assert_eq!(stated_min.len(), 3);
        assert_eq!(stated_max.len(), 3);
        let mut actual_min = [f32::INFINITY; 3];
        let mut actual_max = [f32::NEG_INFINITY; 3];
        for p in &positions {
            for k in 0..3 {
                assert!(p[k] >= stated_min[k].as_f64().unwrap() as f32 - 1e-5);
                assert!(p[k] <= stated_max[k].as_f64().unwrap() as f32 + 1e-5);
                actual_min[k] = actual_min[k].min(p[k]);
                actual_max[k] = actual_max[k].max(p[k]);
            }
        }
        for k in 0..3 {
            assert!(
                (stated_min[k].as_f64().unwrap() as f32 - actual_min[k]).abs() < 1e-5,
                "POSITION min not tight on axis {k}"
            );
            assert!(
                (stated_max[k].as_f64().unwrap() as f32 - actual_max[k]).abs() < 1e-5,
                "POSITION max not tight on axis {k}"
            );
        }

        // Normals must be unit length; UVs must be finite (checked on read).
        for (vi, n) in normals.iter().enumerate() {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((len - 1.0).abs() < 2e-3, "normal {vi} length {len}");
        }
        assert!(uvs.iter().all(|uv| uv[0].is_finite() && uv[1].is_finite()));

        // Indices: triangle list with all references in range, no degenerates.
        assert!(indices.len() >= 3 && indices.len().is_multiple_of(3));
        for (ii, &idx) in indices.iter().enumerate() {
            assert!(
                (idx as usize) < vertex_count,
                "primitive {pi} index {ii} = {idx} out of range ({vertex_count})"
            );
        }
        for tri in indices.as_chunks::<3>().0 {
            assert!(tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2]);
            let a = &positions[tri[0] as usize];
            let b = &positions[tri[1] as usize];
            let c = &positions[tri[2] as usize];
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cross = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let area2 = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
            assert!(area2 > 0.0, "degenerate exported triangle");
        }

        // Material assignment.
        let material = prim["material"].as_u64().expect("primitive.material") as usize;
        assert!(material < materials.len());
        used_materials.insert(material);

        // Match the submesh data in memory count-for-count.
        let sm = &lod_mesh.submeshes[pi];
        assert_eq!(sm.material, material);
        assert_eq!(sm.positions.len(), vertex_count);
        assert_eq!(sm.indices, indices);

        total_tris += indices.len() / 3;
        total_verts += vertex_count;
    }

    assert_eq!(total_tris, asset.stats.lod_triangles[lod]);
    assert_eq!(total_verts, asset.stats.lod_vertices[lod]);
    assert_eq!(total_tris, lod_mesh.triangle_count());
    assert_eq!(total_verts, lod_mesh.vertex_count());
    assert!(!used_materials.is_empty());

    // The crate's own validator agrees with the independent parser.
    let info = validate_glb(bytes).expect("crate validator accepts export");
    assert_eq!(info.total_length, bytes.len());
    assert_eq!(info.json_length, glb.json_len);
    assert_eq!(info.bin_length, glb.bin_len);
    assert_eq!(info.triangles, total_tris);
    assert_eq!(info.vertices, total_verts);
    assert_eq!(info.mesh_count, 1);
    assert_eq!(info.material_count, materials.len());
    assert_eq!(info.generator, generator);
}

#[test]
fn builtin_glbs_are_spec_conformant_for_all_lods() {
    for name in assets::BUILTIN_RECIPE_NAMES {
        let recipe = assets::builtin_recipe(name).unwrap();
        let asset = build_asset(&recipe).unwrap();
        check_glb(&asset.glb, &asset, 0);
        assert_eq!(asset.export_glb(0).unwrap(), asset.glb);
        for lod in 1..3 {
            let bytes = asset.export_glb(lod).unwrap();
            check_glb(&bytes, &asset, lod);
        }
    }
}

#[test]
fn builtins_use_every_declared_material_in_lod0() {
    for name in assets::BUILTIN_RECIPE_NAMES {
        let asset = build_asset(&assets::builtin_recipe(name).unwrap()).unwrap();
        let glb = ParsedGlb::parse(&asset.glb);
        let prims = glb.json["meshes"][0]["primitives"].as_array().unwrap();
        let used: BTreeSet<usize> = prims
            .iter()
            .map(|p| p["material"].as_u64().unwrap() as usize)
            .collect();
        assert_eq!(
            used.len(),
            asset.materials.len(),
            "{name}: every material should own at least one submesh at LOD0"
        );
        // Materials referenced by primitives are ordered by material index.
        let order: Vec<usize> = prims
            .iter()
            .map(|p| p["material"].as_u64().unwrap() as usize)
            .collect();
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(order, sorted);
    }
}

#[test]
fn custom_multi_material_recipe_exports_pbr_and_alpha_mode() {
    let json = r#"{
      "name": "pbr_probe",
      "materials": [
        { "name": "metal", "baseColor": [0.2, 0.4, 0.8, 1.0], "metallic": 1.0, "roughness": 0.15 },
        { "name": "glass", "baseColor": [0.9, 0.95, 1.0, 0.5], "metallic": 0.0, "roughness": 0.05, "emissive": [0.1, 0.2, 0.3] }
      ],
      "root": {
        "kind": "group",
        "children": [
          { "kind": "box", "size": [1.0, 1.0, 1.0], "material": "metal" },
          { "kind": "transform", "translation": [2.0, 0.0, 0.0], "child": { "kind": "sphere", "radius": 0.5, "material": "glass" } }
        ]
      }
    }"#;
    let asset = build_asset_json(json).unwrap();
    assert_eq!(asset.materials.len(), 2);
    assert_eq!(asset.lods[0].submeshes.len(), 2);
    check_glb(&asset.glb, &asset, 0);
    let glb = ParsedGlb::parse(&asset.glb);
    let mats = glb.json["materials"].as_array().unwrap();
    assert!(mats[0].get("alphaMode").is_none());
    assert_eq!(mats[1]["alphaMode"].as_str(), Some("BLEND"));
    let prims = glb.json["meshes"][0]["primitives"].as_array().unwrap();
    assert_eq!(prims[0]["material"].as_u64(), Some(0));
    assert_eq!(prims[1]["material"].as_u64(), Some(1));
    // Box first primitive: 12 triangles, 24 hard-normal vertices.
    let idx0 = prims[0]["indices"].as_u64().unwrap() as usize;
    let pos0 = prims[0]["attributes"]["POSITION"].as_u64().unwrap() as usize;
    assert_eq!(glb.read_indices(idx0).len(), 36);
    assert_eq!(glb.read_f32(pos0, "VEC3").len(), 24);
}

#[test]
fn corrupted_glb_variants_are_rejected() {
    let asset = build_asset(&assets::gate_arch_recipe()).unwrap();
    let glb = &asset.glb;
    assert!(validate_glb(glb).is_ok());

    let mut wrong_version = glb.clone();
    wrong_version[4] = 1;
    assert!(validate_glb(&wrong_version).is_err());

    let mut misaligned = glb.clone();
    let json_len = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
    assert!(json_len.is_multiple_of(4));
    // Shrink JSON chunk length by one to break alignment.
    misaligned[12..16].copy_from_slice(&((json_len - 1) as u32).to_le_bytes());
    assert!(validate_glb(&misaligned).is_err());

    assert!(validate_glb(&glb[..12]).is_err());
    assert!(validate_glb(&[]).is_err());
}
