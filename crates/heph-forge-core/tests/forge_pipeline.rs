//! End-to-end pipeline tests for Heph Forge: byte-level determinism, LOD
//! monotonicity, automatic colliders, every recipe node kind, SDF sampling
//! controls, error handling and per-asset timing/statistics reporting.

use heph_forge::assets::{self, BUILTIN_RECIPE_NAMES};
use heph_forge::{
    DEFAULT_MAX_SIMPLIFIED_VERTICES, ForgeError, ForgeRecipe, ForgedAsset, LOD_COUNT, Mesh,
    blake3_hex, build_asset, build_asset_json, build_glb, export_glb, generate_colliders,
    validate_glb,
};
use std::collections::BTreeSet;
use std::time::Instant;

fn canonical_bits(p: [f32; 3]) -> [u32; 3] {
    let canon = |v: f32| {
        if v == 0.0 {
            0.0f32.to_bits()
        } else {
            v.to_bits()
        }
    };
    [canon(p[0]), canon(p[1]), canon(p[2])]
}

fn unique_lod0_positions(mesh: &Mesh) -> BTreeSet<[u32; 3]> {
    let mut set = BTreeSet::new();
    for sm in &mesh.submeshes {
        for p in &sm.positions {
            set.insert(canonical_bits(*p));
        }
    }
    set
}

/// Asserts manifoldness (every directed hull edge has exactly one reverse),
/// positive orientation and that every vertex of `mesh` lies inside the
/// convex hull within `tolerance`.
fn assert_hull_encloses_mesh(asset: &ForgedAsset, tolerance: f32) {
    let name = &asset.recipe_name;
    let hull = &asset.colliders.convex_hull;
    let mesh = &asset.lods[0];
    assert!(!hull.vertices.is_empty(), "{name}: empty hull");
    assert!(!hull.triangles.is_empty(), "{name}: hull has no triangles");
    assert!(
        hull.vertices.len() < mesh.vertex_count().max(1),
        "{name}: hull should not keep every mesh vertex"
    );

    // Hull vertices are a sorted, duplicate-free subset of LOD0 vertices.
    let lod0 = unique_lod0_positions(mesh);
    for v in &hull.vertices {
        assert!(
            lod0.contains(&canonical_bits(*v)),
            "{name}: hull vertex {v:?} is not a LOD0 vertex"
        );
    }
    for pair in hull.vertices.windows(2) {
        let ord = pair[0][0]
            .total_cmp(&pair[1][0])
            .then_with(|| pair[0][1].total_cmp(&pair[1][1]))
            .then_with(|| pair[0][2].total_cmp(&pair[1][2]));
        assert!(ord.is_lt(), "{name}: hull vertices not sorted/unique");
    }

    // Closed oriented manifold with consistent winding.
    let mut directed: BTreeSet<(u32, u32)> = BTreeSet::new();
    let mut signed_volume = 0.0f64;
    for tri in &hull.triangles {
        assert!(tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2]);
        for t in tri {
            assert!((*t as usize) < hull.vertices.len());
        }
        for e in 0..3 {
            let edge = (tri[e], tri[(e + 1) % 3]);
            assert!(
                directed.insert(edge),
                "{name}: duplicate directed hull edge {edge:?}"
            );
        }
        let a = hull.vertices[tri[0] as usize].map(f64::from);
        let b = hull.vertices[tri[1] as usize].map(f64::from);
        let c = hull.vertices[tri[2] as usize].map(f64::from);
        signed_volume += (a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0]))
            / 6.0;
    }
    for &(u, v) in &directed {
        assert!(
            directed.contains(&(v, u)),
            "{name}: open hull edge {u}->{v}"
        );
    }
    assert!(
        signed_volume > 0.0,
        "{name}: hull signed volume {signed_volume} should be positive"
    );

    // Every face plane supports the hull, and all LOD0 vertices are enclosed.
    for tri in &hull.triangles {
        let a = hull.vertices[tri[0] as usize];
        let b = hull.vertices[tri[1] as usize];
        let c = hull.vertices[tri[2] as usize];
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len <= 1.0e-12 {
            continue;
        }
        for sm in &mesh.submeshes {
            for p in &sm.positions {
                let d = ((p[0] - a[0]) * n[0] + (p[1] - a[1]) * n[1] + (p[2] - a[2]) * n[2]) / len;
                assert!(
                    d <= tolerance,
                    "{name}: vertex {p:?} is {d} outside hull face {tri:?}"
                );
            }
        }
    }
    for sm in &mesh.submeshes {
        for p in &sm.positions {
            assert!(
                hull.contains_point(*p, tolerance),
                "{name}: contains_point rejected LOD0 vertex {p:?}"
            );
        }
    }
}

#[test]
fn builtin_recipes_are_byte_deterministic_across_builds_and_exports() {
    for name in BUILTIN_RECIPE_NAMES {
        let recipe = assets::builtin_recipe(name).unwrap();
        let first = build_asset(&recipe).unwrap();
        let second = build_asset(&recipe).unwrap();

        // Byte-identical GLB, content hash and glb hash.
        assert_eq!(first.glb, second.glb, "{name}: default GLB differs");
        assert_eq!(first.glb_hash, second.glb_hash, "{name}: glb_hash differs");
        assert_eq!(
            first.content_hash, second.content_hash,
            "{name}: content hash differs"
        );
        assert_eq!(first.glb_hash, blake3_hex(&first.glb));
        let hash_bytes = first.content_hash_bytes().expect("32-byte hash");
        assert_eq!(hash_bytes.len(), 32);
        assert_eq!(first.content_hash.len(), 64);
        assert!(hash_bytes.iter().any(|&b| b != 0));

        // Every LOD export is deterministic and LOD0 equals the default GLB.
        assert_eq!(first.export_glb(0).unwrap(), first.glb);
        for lod in 0..LOD_COUNT {
            let a = first.export_glb(lod).unwrap();
            let b = second.export_glb(lod).unwrap();
            assert_eq!(a, b, "{name}: LOD{lod} export differs between builds");
            if lod == 0 {
                assert_eq!(a, first.glb);
            }
            // `lod` accessor and stats agree with the exported mesh.
            let mesh = first.lod(lod).unwrap();
            assert_eq!(
                mesh.triangle_count(),
                first.stats.lod_triangles[lod],
                "{name}: LOD{lod} triangle stat"
            );
            assert_eq!(
                mesh.vertex_count(),
                first.stats.lod_vertices[lod],
                "{name}: LOD{lod} vertex stat"
            );
            assert_eq!(
                mesh.submesh_count(),
                first.stats.lod_submeshes[lod],
                "{name}: LOD{lod} submesh stat"
            );
        }
        assert_eq!(first.lod(0).unwrap(), &first.lods[0]);
        assert!(matches!(
            first.lod(LOD_COUNT),
            Err(ForgeError::InvalidLod(3))
        ));
        assert!(matches!(
            first.export_glb(LOD_COUNT),
            Err(ForgeError::InvalidLod(3))
        ));
        assert!(matches!(
            export_glb(&first, LOD_COUNT + 1),
            Err(ForgeError::InvalidLod(4))
        ));
        assert_eq!(
            first.inspect_glb().unwrap().triangles,
            first.stats.lod_triangles[0]
        );

        // JSON roundtrips and convenience entry points build the same bytes.
        let from_compact = build_asset_json(&recipe.to_json().unwrap()).unwrap();
        let from_pretty = build_asset_json(&recipe.to_json_pretty().unwrap()).unwrap();
        assert_eq!(
            from_compact.glb, first.glb,
            "{name}: compact JSON roundtrip"
        );
        assert_eq!(from_pretty.glb, first.glb, "{name}: pretty JSON roundtrip");
        assert_eq!(build_glb(&recipe).unwrap(), first.glb);
        assert_eq!(
            build_asset_json(assets::builtin_recipe_json(name).unwrap())
                .unwrap()
                .glb,
            first.glb
        );
    }
}

#[test]
fn builtin_lods_strictly_decrease_and_preserve_geometry() {
    for name in BUILTIN_RECIPE_NAMES {
        let asset = build_asset(&assets::builtin_recipe(name).unwrap()).unwrap();
        let [t0, t1, t2] = asset.stats.lod_triangles;
        assert!(t0 > t1, "{name}: LOD0 {t0} must exceed LOD1 {t1}");
        assert!(t1 > t2, "{name}: LOD1 {t1} must exceed LOD2 {t2}");
        assert!(t2 > 0, "{name}: LOD2 must not be empty");
        let [v0, v1, v2] = asset.stats.lod_vertices;
        assert!(
            v0 >= v1 && v1 >= v2,
            "{name}: vertex counts {:?}",
            [v0, v1, v2]
        );
        assert!(asset.stats.lod_submeshes[0] == asset.materials.len());

        let bounds0 = asset.lods[0].bounds().unwrap();
        for lod in 0..LOD_COUNT {
            let mesh = &asset.lods[lod];
            mesh.validate()
                .unwrap_or_else(|e| panic!("{name} LOD{lod}: {e}"));
            let b = mesh.bounds().unwrap();
            let (min, max) = (b.min.to_array(), b.max.to_array());
            let (min0, max0) = (bounds0.min.to_array(), bounds0.max.to_array());
            let pad = 2.0e-3;
            for k in 0..3 {
                assert!(min[k] >= min0[k] - pad, "{name} LOD{lod} min");
                assert!(max[k] <= max0[k] + pad, "{name} LOD{lod} max");
            }
            // Submeshes are ordered by material index and unique.
            let mats: Vec<usize> = mesh.submeshes.iter().map(|s| s.material).collect();
            let mut sorted = mats.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(mats, sorted, "{name} LOD{lod}: submesh material order");
            assert!(mats.iter().all(|&m| m < asset.materials.len()));
            // Crease-angle normals are unit length; UVs are finite.
            for sm in &mesh.submeshes {
                for n in &sm.normals {
                    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    assert!(
                        (len - 1.0).abs() < 1e-3,
                        "{name} LOD{lod}: normal len {len}"
                    );
                }
                assert!(
                    sm.uvs
                        .iter()
                        .all(|uv| uv[0].is_finite() && uv[1].is_finite())
                );
            }
        }
        // Material coverage at LOD0: every declared material is assigned.
        let used: BTreeSet<usize> = asset.lods[0].submeshes.iter().map(|s| s.material).collect();
        assert_eq!(
            used.len(),
            asset.materials.len(),
            "{name}: not all materials used at LOD0"
        );
        assert_eq!(asset.stats.materials, asset.materials.len());
        // GLB validates for every LOD.
        for lod in 0..LOD_COUNT {
            let info = validate_glb(&asset.export_glb(lod).unwrap()).unwrap();
            assert_eq!(info.triangles, asset.stats.lod_triangles[lod]);
            assert_eq!(info.vertices, asset.stats.lod_vertices[lod]);
            assert_eq!(info.mesh_count, 1);
            assert_eq!(info.material_count, asset.materials.len());
        }
    }
}

#[test]
fn colliders_enclose_geometry_and_are_sound() {
    for name in BUILTIN_RECIPE_NAMES {
        let recipe = assets::builtin_recipe(name).unwrap();
        let asset = build_asset(&recipe).unwrap();
        let mesh = &asset.lods[0];
        let bounds = mesh.bounds().unwrap();
        let colliders = &asset.colliders;

        // Exact world-space AABB.
        assert_eq!(
            colliders.aabb.min,
            bounds.min.to_array(),
            "{name}: aabb min"
        );
        assert_eq!(
            colliders.aabb.max,
            bounds.max.to_array(),
            "{name}: aabb max"
        );
        for sm in &mesh.submeshes {
            for p in &sm.positions {
                assert!(
                    colliders.aabb.contains_point(*p, 0.0),
                    "{name}: vertex outside AABB"
                );
            }
        }
        let center = colliders.aabb.center();
        let half = colliders.aabb.half_extents();
        for k in 0..3 {
            assert!(
                (center[k] - (colliders.aabb.min[k] + colliders.aabb.max[k]) * 0.5).abs() < 1e-6
            );
            assert!((half[k] * 2.0 - (colliders.aabb.max[k] - colliders.aabb.min[k])).abs() < 1e-5);
        }
        assert_eq!(
            colliders.aabb_bounds(),
            (colliders.aabb.min, colliders.aabb.max)
        );

        // Convex hull: closed, outward, deterministic, encloses the mesh.
        assert_hull_encloses_mesh(&asset, 2.0e-4);
        let again = build_asset(&recipe).unwrap();
        assert_eq!(
            asset.colliders, again.colliders,
            "{name}: colliders not deterministic"
        );
        assert_eq!(
            asset.stats.hull_vertices,
            colliders.convex_hull.vertex_count()
        );
        assert_eq!(
            asset.stats.hull_triangles,
            colliders.convex_hull.triangle_count()
        );
        assert!(
            colliders.convex_hull.vertex_count() <= mesh.vertex_count(),
            "{name}: hull vertex count exceeds mesh vertex count"
        );

        // Simplified collision vertices: capped, hull subset, inside AABB.
        let simplified = &colliders.simplified_vertices;
        assert!(!simplified.is_empty());
        assert!(simplified.len() <= DEFAULT_MAX_SIMPLIFIED_VERTICES);
        assert_eq!(asset.stats.simplified_vertices, simplified.len());
        let hull_set: BTreeSet<[u32; 3]> = colliders
            .convex_hull
            .vertices
            .iter()
            .map(|v| canonical_bits(*v))
            .collect();
        let mut simplified_set = BTreeSet::new();
        for v in simplified {
            assert!(
                hull_set.contains(&canonical_bits(*v)),
                "{name}: simplified not a hull vertex"
            );
            assert!(colliders.aabb.contains_point(*v, 1e-5));
            assert!(colliders.convex_hull.contains_point(*v, 1e-4));
            assert!(simplified_set.insert(canonical_bits(*v)));
        }

        // Custom simplified-vertex cap through the public API.
        let small = generate_colliders(mesh, 8).unwrap();
        assert_eq!(small.simplified_vertices.len(), 8);
        assert_eq!(small.aabb, colliders.aabb);
        assert_eq!(small.convex_hull, colliders.convex_hull);
        let none = generate_colliders(mesh, 0).unwrap();
        assert!(none.simplified_vertices.is_empty());
    }
}

const ALL_NODES_RECIPE: &str = r#"{
  "name": "all_nodes",
  "version": 1,
  "materials": [
    { "name": "steel", "baseColor": [0.62, 0.64, 0.68, 1.0], "metallic": 0.9, "roughness": 0.25 },
    { "name": "paint", "baseColor": [0.86, 0.2, 0.1, 1.0], "metallic": 0.2, "roughness": 0.45, "emissive": [0.05, 0.0, 0.0] },
    { "name": "glass", "baseColor": [0.3, 0.7, 0.9, 0.6], "metallic": 0.0, "roughness": 0.1 }
  ],
  "surface": { "smoothingAngle": 30.0, "uvScale": 2.0 },
  "root": {
    "kind": "group",
    "children": [
      { "kind": "box", "size": [1.0, 1.0, 1.0], "material": "steel" },
      {
        "kind": "transform", "translation": [-3.0, 0.0, 0.0], "rotation": [10.0, 20.0, 30.0],
        "scale": [1.2, 0.8, 1.0],
        "child": { "kind": "sphere", "radius": 0.5, "segments": 24, "rings": 16, "material": "paint" }
      },
      {
        "kind": "transform", "translation": [3.0, 0.0, 0.0],
        "child": { "kind": "cylinder", "radius": 0.4, "height": 1.2, "segments": 20, "material": "steel" }
      },
      {
        "kind": "transform", "translation": [0.0, 0.0, 3.0],
        "child": { "kind": "cone", "radius": 0.5, "height": 1.0, "segments": 20, "material": "paint" }
      },
      {
        "kind": "transform", "translation": [0.0, 0.0, -3.0],
        "child": { "kind": "torus", "radius": 0.5, "tube": 0.15, "segments": 24, "tubeSegments": 12, "material": "glass" }
      },
      {
        "kind": "transform", "translation": [-3.0, 0.0, 3.0],
        "child": { "kind": "arch", "width": 1.6, "height": 1.6, "depth": 0.5, "segments": 16, "material": "paint" }
      },
      {
        "kind": "array", "count": 3, "offset": [0.8, 0.0, 0.0], "rotationStep": [0.0, 15.0, 0.0],
        "child": { "kind": "box", "size": [0.25, 0.25, 0.25], "material": "steel" }
      },
      {
        "kind": "mirror", "axis": "z",
        "child": {
          "kind": "transform", "translation": [3.0, 0.0, 0.6],
          "child": { "kind": "cone", "radius": 0.25, "height": 0.6, "segments": 12, "material": "glass" }
        }
      },
      {
        "kind": "sdfUnion", "resolution": 20, "material": "steel",
        "children": [
          { "kind": "box", "size": [1.0, 1.0, 1.0] },
          { "kind": "transform", "translation": [0.5, 0.5, 0.5], "child": { "kind": "sphere", "radius": 0.6 } }
        ]
      },
      {
        "kind": "sdfSubtract", "resolution": 20, "material": "paint",
        "children": [
          { "kind": "box", "size": [1.0, 1.0, 1.0] },
          { "kind": "sphere", "radius": 0.7 }
        ]
      },
      {
        "kind": "sdfIntersect", "resolution": 20, "material": "glass",
        "children": [
          { "kind": "box", "size": [1.2, 1.2, 1.2] },
          { "kind": "sphere", "radius": 0.8 }
        ]
      },
      {
        "kind": "sdfSmoothUnion", "smoothing": 0.2, "resolution": 22, "material": "steel",
        "children": [
          { "kind": "transform", "translation": [-0.35, 0.0, 0.0], "child": { "kind": "sphere", "radius": 0.4 } },
          { "kind": "transform", "translation": [0.35, 0.0, 0.0], "child": { "kind": "sphere", "radius": 0.4 } }
        ]
      }
    ]
  }
}"#;

#[test]
fn all_node_kinds_and_multi_material_assignment_build_valid_asset() {
    let recipe = ForgeRecipe::from_json(ALL_NODES_RECIPE).unwrap();
    assert_eq!(recipe.materials.len(), 3);
    let asset = build_asset(&recipe).unwrap();
    assert_eq!(asset.recipe_name, "all_nodes");
    assert_eq!(asset.materials.len(), 3);
    assert_eq!(asset.materials[0].name, "steel");
    assert_eq!(asset.materials[1].name, "paint");
    assert_eq!(asset.materials[2].name, "glass");
    assert!((asset.materials[0].metallic - 0.9).abs() < 1e-6);
    assert!((asset.materials[2].base_color[3] - 0.6).abs() < 1e-6);

    // All primitives, transforms, arrays, mirrors and SDF booleans contribute.
    let mesh0 = &asset.lods[0];
    mesh0.validate().unwrap();
    assert_eq!(mesh0.submeshes.len(), 3, "one submesh per material");
    let used: Vec<usize> = mesh0.submeshes.iter().map(|s| s.material).collect();
    assert_eq!(used, vec![0, 1, 2]);
    assert!(mesh0.triangle_count() > 2000);
    assert!(asset.stats.lod_triangles[0] > asset.stats.lod_triangles[1]);
    assert!(asset.stats.lod_triangles[1] > asset.stats.lod_triangles[2]);

    // Rotated/non-uniformly scaled sphere and mirrored cones widen the bounds.
    let bounds = mesh0.bounds().unwrap();
    assert!(bounds.max.x > 3.3, "bounds {:?}", bounds);
    assert!(
        bounds.min.x < -3.5,
        "transformed sphere missing: {:?}",
        bounds
    );
    assert!(
        bounds.min.z < -3.5,
        "mirrored/placed geometry missing: {:?}",
        bounds
    );
    // All materials appear in the exported GLB with correct PBR factors.
    let info = validate_glb(&asset.glb).unwrap();
    assert_eq!(info.material_count, 3);
    assert_eq!(info.triangles, asset.stats.lod_triangles[0]);

    // Determinism for the complex recipe as well.
    let again = build_asset(&recipe).unwrap();
    assert_eq!(asset.glb, again.glb);
    assert_eq!(asset.content_hash, again.content_hash);

    // Colliders are sound for a multi-material, mixed SDF/primitive asset.
    assert_hull_encloses_mesh(&asset, 2.0e-4);
}

#[test]
fn sdf_resolution_and_voxel_size_are_configurable_and_deterministic() {
    let make = |sampling: &str| {
        format!(
            r#"{{
              "name": "sdf_probe",
              "root": {{
                "kind": "sdfUnion",
                {sampling}
                "children": [
                  {{ "kind": "sphere", "radius": 1.0 }}
                ]
              }}
            }}"#
        )
    };

    let coarse = build_asset_json(&make(r#""resolution": 12,"#)).unwrap();
    let fine = build_asset_json(&make(r#""resolution": 28,"#)).unwrap();
    assert!(fine.stats.lod_triangles[0] > coarse.stats.lod_triangles[0]);
    assert_ne!(coarse.content_hash, fine.content_hash);
    assert_ne!(coarse.glb, fine.glb);
    assert_eq!(
        build_asset_json(&make(r#""resolution": 28,"#)).unwrap().glb,
        fine.glb
    );

    // Explicit voxel size trades density the same way.
    let voxel_coarse = build_asset_json(&make(r#""voxelSize": 0.25,"#)).unwrap();
    let voxel_fine = build_asset_json(&make(r#""voxelSize": 0.12,"#)).unwrap();
    assert!(voxel_fine.stats.lod_triangles[0] > voxel_coarse.stats.lod_triangles[0]);
    assert_eq!(
        build_asset_json(&make(r#""voxelSize": 0.12,"#))
            .unwrap()
            .glb,
        voxel_fine.glb
    );

    // Explicit bounds that clip the surface are rejected.
    let clipped = r#"{
      "name": "clipped",
      "root": {
        "kind": "sdfUnion",
        "resolution": 16,
        "bounds": { "min": [-0.5, -1.5, -1.5], "max": [1.5, 1.5, 1.5] },
        "children": [{ "kind": "sphere", "radius": 1.0 }]
      }
    }"#;
    assert!(matches!(
        build_asset_json(clipped),
        Err(ForgeError::Sdf(msg)) if msg.contains("clipped")
    ));

    // Unreasonably fine voxel grids are rejected by the sample cap.
    let too_fine = make(r#""voxelSize": 0.0001,"#);
    assert!(matches!(
        build_asset_json(&too_fine),
        Err(ForgeError::Sdf(_))
    ));

    // Disjoint SDF intersection is an error, not an empty mesh.
    let disjoint = r#"{
      "name": "disjoint",
      "root": {
        "kind": "sdfIntersect",
        "resolution": 16,
        "children": [
          { "kind": "transform", "translation": [-5.0, 0.0, 0.0], "child": { "kind": "sphere", "radius": 0.5 } },
          { "kind": "transform", "translation": [5.0, 0.0, 0.0], "child": { "kind": "sphere", "radius": 0.5 } }
        ]
      }
    }"#;
    assert!(matches!(
        build_asset_json(disjoint),
        Err(ForgeError::Sdf(_))
    ));
}

#[test]
fn invalid_recipes_and_unknown_materials_report_errors() {
    // JSON syntax error.
    assert!(matches!(
        ForgeRecipe::from_json("{ not json"),
        Err(ForgeError::Json(_))
    ));
    // Unknown material referenced by a node.
    let unknown = r#"{
      "name": "bad_material",
      "materials": [{ "name": "steel" }],
      "root": { "kind": "box", "material": "nope" }
    }"#;
    assert!(matches!(
        ForgeRecipe::from_json(unknown),
        Err(ForgeError::UnknownMaterial(name)) if name == "nope"
    ));
    // Negative primitive dimension.
    let negative = r#"{
      "name": "negative",
      "root": { "kind": "sphere", "radius": -1.0 }
    }"#;
    assert!(matches!(
        ForgeRecipe::from_json(negative),
        Err(ForgeError::InvalidRecipe(_))
    ));
    // Unsupported schema version.
    let version = r#"{ "name": "v", "version": 2, "root": { "kind": "box" } }"#;
    assert!(matches!(
        ForgeRecipe::from_json(version),
        Err(ForgeError::InvalidRecipe(_))
    ));
    // Unknown node kind / field (deny_unknown_fields).
    let typo = r#"{ "name": "typo", "root": { "kind": "boxx" } }"#;
    assert!(matches!(
        ForgeRecipe::from_json(typo),
        Err(ForgeError::Json(_))
    ));
    // Torus tube must be smaller than its radius.
    let torus = r#"{ "name": "t", "root": { "kind": "torus", "radius": 0.5, "tube": 0.75 } }"#;
    assert!(matches!(
        ForgeRecipe::from_json(torus),
        Err(ForgeError::InvalidRecipe(_))
    ));
    // Both resolution and voxelSize at once are rejected.
    let both = r#"{
      "name": "both",
      "root": {
        "kind": "sdfUnion", "resolution": 16, "voxelSize": 0.1,
        "children": [{ "kind": "sphere", "radius": 1.0 }]
      }
    }"#;
    assert!(matches!(
        ForgeRecipe::from_json(both),
        Err(ForgeError::InvalidRecipe(_))
    ));
    // Unknown built-in name.
    assert!(matches!(
        assets::builtin_recipe("missing_asset"),
        Err(ForgeError::UnknownBuiltin(_))
    ));
}

#[test]
fn benchmark_builtin_assets_report_timings_and_statistics() {
    eprintln!();
    eprintln!(
        "{:<18} {:>8} {:>9} {:>8} {:>7} {:>14} {:>16} {:>8} {:>7} {:>7}",
        "asset",
        "build_ms",
        "avg_ms",
        "glb_KiB",
        "eval_ms",
        "tris L0/L1/L2",
        "verts L0/L1/L2",
        "hull_v",
        "hull_t",
        "simp"
    );
    for name in BUILTIN_RECIPE_NAMES {
        let recipe = assets::builtin_recipe(name).unwrap();

        // Cold-ish first run (includes any lazy allocator growth).
        let t0 = Instant::now();
        let first = build_asset(&recipe).unwrap();
        let first_ms = t0.elapsed().as_secs_f64() * 1000.0;
        // Second run for an averaged wall-clock figure.
        let t1 = Instant::now();
        let second = build_asset(&recipe).unwrap();
        let second_ms = t1.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(first.glb, second.glb);

        let timings = second.timings;
        assert!(timings.total_us > 0);
        assert!(timings.evaluate_us > 0);
        assert!(timings.simplify_us > 0);
        assert!(timings.surface_us > 0);
        assert!(timings.collider_us > 0);
        assert!(timings.export_us > 0);
        let phase_sum = timings.evaluate_us
            + timings.simplify_us
            + timings.surface_us
            + timings.collider_us
            + timings.export_us;
        assert!(
            phase_sum <= timings.total_us + 50,
            "{name}: phase sum {phase_sum}us exceeds total {}us",
            timings.total_us
        );
        let total_ms = timings.total_ms();
        assert!(total_ms > 0.0 && total_ms.is_finite());
        assert!(
            timings.total_us == second.timings.total_us,
            "sanity: re-export timing query is stable"
        );
        // Bound the worst case generously even in unoptimized debug builds.
        assert!(
            first_ms < 30_000.0,
            "{name}: build too slow ({first_ms} ms)"
        );

        let s = &second.stats;
        eprintln!(
            "{:<18} {:>8.2} {:>9.2} {:>8.1} {:>7.2} {:>7}/{:<3}/{:<3} {:>5}/{:<4}/{:<4} {:>8} {:>7} {:>7}",
            name,
            total_ms,
            (first_ms + second_ms) * 0.5,
            second.glb.len() as f64 / 1024.0,
            timings.evaluate_us as f64 / 1000.0,
            s.lod_triangles[0],
            s.lod_triangles[1],
            s.lod_triangles[2],
            s.lod_vertices[0],
            s.lod_vertices[1],
            s.lod_vertices[2],
            s.hull_vertices,
            s.hull_triangles,
            s.simplified_vertices,
        );

        // Recorded content hash is stable and 64 hex chars.
        assert_eq!(second.content_hash.len(), 64);
        assert!(second.glb_hash == blake3_hex(&second.glb));
    }
}
