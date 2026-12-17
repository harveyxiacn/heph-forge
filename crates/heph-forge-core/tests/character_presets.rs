//! Character-preset checks for `rust_spider`, `patrol_hound` and `elemental_fox`:
//! grounding on `y = 0`, left/right symmetry, facing `+Z`, battle-scene scale and
//! normalized glow materials.

use heph_forge::assets::{elemental_fox_recipe, patrol_hound_recipe, rust_spider_recipe};
use heph_forge::{ForgeRecipe, ForgedAsset, build_asset};

const CHARACTERS: [&str; 3] = ["rust_spider", "patrol_hound", "elemental_fox"];

fn recipe(name: &str) -> ForgeRecipe {
    match name {
        "rust_spider" => rust_spider_recipe(),
        "patrol_hound" => patrol_hound_recipe(),
        "elemental_fox" => elemental_fox_recipe(),
        other => panic!("unexpected character preset {other}"),
    }
}

fn asset(name: &str) -> ForgedAsset {
    build_asset(&recipe(name)).unwrap_or_else(|e| panic!("{name} failed to build: {e}"))
}

fn submesh_bounds(asset: &ForgedAsset, material: &str) -> ([f32; 3], [f32; 3]) {
    for sm in &asset.lods[0].submeshes {
        if asset.materials[sm.material].name == material {
            assert!(!sm.positions.is_empty(), "{material} submesh is empty");
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for p in &sm.positions {
                for (axis, value) in p.iter().enumerate() {
                    min[axis] = min[axis].min(*value);
                    max[axis] = max[axis].max(*value);
                }
            }
            return (min, max);
        }
    }
    panic!("material {material} has no LOD0 submesh");
}

#[test]
fn character_presets_are_grounded_symmetric_and_battle_scene_sized() {
    for name in CHARACTERS {
        let asset = asset(name);
        let (min, max) = asset.colliders.aabb_bounds();
        let lod0 = asset.lods[0].bounds().expect("LOD0 mesh is not empty");
        assert!(
            (lod0.min.y - min[1]).abs() < 1e-5,
            "{name} AABB vs mesh min y"
        );
        assert!(
            (lod0.max.y - max[1]).abs() < 1e-5,
            "{name} AABB vs mesh max y"
        );

        // Planted on the ground plane: touching y = 0 and never sinking below it.
        assert!(
            min[1] >= -1e-4,
            "{name} sinks below the ground plane: min y = {}",
            min[1]
        );
        assert!(
            min[1] <= 0.02,
            "{name} floats above the ground plane: min y = {}",
            min[1]
        );

        // Strict left/right symmetry about the x = 0 plane.
        assert!(
            (min[0] + max[0]).abs() <= 2e-3,
            "{name} is not symmetric about x = 0: [{}, {}]",
            min[0],
            max[0]
        );
        assert!(max[0] - min[0] > 0.3, "{name} is too thin along x");

        // Battle-scene scale: roughly 0.8 m to 1.5 m overall.
        let extents = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
        let longest = extents.iter().copied().fold(f32::MIN, f32::max);
        assert!(
            (0.8..=1.5).contains(&longest),
            "{name} longest extent {longest} m is outside 0.8..=1.5 m: {extents:?}"
        );
        for (axis, extent) in extents.iter().enumerate() {
            assert!(
                *extent > 0.3,
                "{name} extent along axis {axis} is only {extent} m"
            );
        }
        assert!(
            (0.9..=1.3).contains(&extents[1]),
            "{name} height {} m is outside 0.9..=1.3 m",
            extents[1]
        );
    }
}

#[test]
fn character_presets_face_positive_z() {
    // Each character reaches forward (+Z) with its head, eyes and glow accents and
    // extends backward (-Z) with its tail, exhausts or rear armor.
    let spider = asset("rust_spider");
    let (min, max) = spider.colliders.aabb_bounds();
    assert!(
        max[2] > 0.5 && min[2] < -0.4,
        "rust_spider depth [{}, {}]",
        min[2],
        max[2]
    );
    let (lens_min, _) = submesh_bounds(&spider, "spider_lens");
    assert!(
        lens_min[2] > 0.4,
        "spider_lens should sit on the front face, got z >= {}",
        lens_min[2]
    );
    let (_, glow_max) = submesh_bounds(&spider, "spider_glow");
    assert!(
        glow_max[2] > 0.55,
        "rust_spider mono-eye glow should bulge forward, got z <= {}",
        glow_max[2]
    );

    let hound = asset("patrol_hound");
    let (min, max) = hound.colliders.aabb_bounds();
    assert!(
        max[2] > 0.75 && min[2] < -0.5,
        "patrol_hound depth [{}, {}]",
        min[2],
        max[2]
    );
    let (eyes_min, eyes_max) = submesh_bounds(&hound, "hound_lens");
    assert!(
        eyes_min[2] > 0.6 && eyes_max[2] > 0.65,
        "hound diamond eye sockets should sit on the front of the head, got z [{}, {}]",
        eyes_min[2],
        eyes_max[2]
    );
    let (_, glow_max) = submesh_bounds(&hound, "hound_glow");
    assert!(
        glow_max[2] > 0.68,
        "hound glow eyes should face +Z, got z <= {}",
        glow_max[2]
    );
    let (brass_min, brass_max) = submesh_bounds(&hound, "hound_brass");
    assert!(
        brass_min[2] > 0.1,
        "hound brass shoulder bearings belong to the front half, got z [{}, {}]",
        brass_min[2],
        brass_max[2]
    );

    let fox = asset("elemental_fox");
    let (min, max) = fox.colliders.aabb_bounds();
    assert!(
        max[2] > 0.6 && min[2] < -0.6,
        "elemental_fox depth [{}, {}]",
        min[2],
        max[2]
    );
    let (eyes_min, eyes_max) = submesh_bounds(&fox, "fox_eye");
    assert!(
        eyes_min[2] > 0.5 && eyes_max[2] > 0.65,
        "fox eyes and nose should sit on the front of the head, got z [{}, {}]",
        eyes_min[2],
        eyes_max[2]
    );
    let (gem_min, _) = submesh_bounds(&fox, "fox_spark");
    assert!(
        gem_min[2] > 0.45,
        "fox forehead gem should face +Z, got z >= {}",
        gem_min[2]
    );
    let (ear_min, _) = submesh_bounds(&fox, "fox_inner_ear");
    assert!(
        ear_min[2] > 0.35,
        "fox inner ears should open toward +Z, got z >= {}",
        ear_min[2]
    );
}

#[test]
fn character_presets_use_every_material_and_normalized_glow() {
    let cases: [(&str, &str, [f32; 3], usize); 3] = [
        ("rust_spider", "spider_glow", [1.0, 0.2333, 0.05], 6),
        ("patrol_hound", "hound_glow", [1.0, 0.25, 0.03125], 5),
        ("elemental_fox", "fox_spark", [0.35, 0.85, 1.0], 5),
    ];
    for (name, glow, expected_emissive, material_count) in cases {
        let recipe = recipe(name);
        assert_eq!(
            recipe.materials.len(),
            material_count,
            "{name} material count"
        );

        let glow_mat = recipe
            .materials
            .iter()
            .find(|m| m.name == glow)
            .unwrap_or_else(|| panic!("{name} is missing glow material {glow}"));
        for (got, want) in glow_mat.emissive.iter().zip(expected_emissive) {
            assert!(
                (got - want).abs() <= 1e-4,
                "{name} {glow} emissive {got} != {want}"
            );
        }
        for m in &recipe.materials {
            assert!(
                m.emissive.iter().all(|c| (0.0..=1.0).contains(c)),
                "{name} {} emissive outside [0, 1]: {:?}",
                m.name,
                m.emissive
            );
            assert!(
                m.base_color.iter().all(|c| (0.0..=1.0).contains(c)),
                "{name} {} base color outside [0, 1]",
                m.name
            );
        }

        // Every declared material owns a non-degenerate LOD0 submesh.
        let built = build_asset(&recipe).unwrap();
        assert_eq!(built.stats.materials, material_count, "{name}");
        assert_eq!(built.stats.lod_submeshes[0], material_count, "{name}");
        for m in &recipe.materials {
            let (min, max) = submesh_bounds(&built, &m.name);
            let volume = (max[0] - min[0]) * (max[1] - min[1]) * (max[2] - min[2]);
            assert!(
                volume > 0.0,
                "{name} material {} is degenerate: bounds {min:?}..{max:?}",
                m.name
            );
        }
    }
}
