//! Integration tests for Heph Forge v0.2 features:
//! 1. HDR emissive extension (`KHR_materials_emissive_strength`)
//! 2. Pure-Rust procedural PBR texture baking (`TexturePattern`)
//! 3. Skeleton hierarchy & automatic 4-influence skinning (`BoneDef` / `skins`)
//! 4. 151 creature genome prototyper (`CreatureGenome`) & 10 new built-in presets.

use heph_forge::assets::{
    BUILTIN_RECIPE_NAMES, ash_trainer_recipe, bulbasaur_recipe, charizard_recipe,
    charmander_recipe, charmeleon_recipe, pallet_house_recipe, pidgey_recipe, pikachu_recipe,
    rattata_recipe, squirtle_recipe,
};
use heph_forge::{
    BodyPlan, CreatureGenome, ForgeError, ForgeRecipe, TexturePattern, build_asset,
    build_asset_json, generate_creature_recipe, validate_glb,
};

#[test]
fn hdr_emissive_strength_extension_emits_only_above_one_and_validates_range() {
    let hdr_json = r#"{
      "name": "hdr_probe",
      "materials": [
        { "name": "dim", "baseColor": [0.2, 0.2, 0.2, 1.0], "emissive": [1.0, 0.5, 0.0], "emissiveStrength": 0.8 },
        { "name": "bright", "baseColor": [0.2, 0.2, 0.2, 1.0], "emissive": [1.0, 0.5, 0.0], "emissiveStrength": 6.5 }
      ],
      "root": {
        "kind": "group",
        "children": [
          { "kind": "box", "size": [1.0, 1.0, 1.0], "material": "dim" },
          { "kind": "transform", "translation": [2.0, 0.0, 0.0], "child": { "kind": "box", "size": [1.0, 1.0, 1.0], "material": "bright" } }
        ]
      }
    }"#;
    let asset = build_asset_json(hdr_json).unwrap();
    let info = validate_glb(&asset.glb).unwrap();
    let used = info.json["extensionsUsed"]
        .as_array()
        .expect("extensionsUsed");
    assert_eq!(used.len(), 1);
    assert_eq!(used[0].as_str(), Some("KHR_materials_emissive_strength"));
    let mats = info.json["materials"].as_array().unwrap();
    assert!(mats[0].get("extensions").is_none());
    let strength = mats[1]["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"]
        .as_f64()
        .unwrap();
    assert!((strength - 6.5).abs() < 1e-5);

    // Out-of-range emissiveStrength (> 20.0 or < 0.0) is rejected.
    let too_high = r#"{
      "name": "too_high",
      "materials": [{ "name": "m", "emissive": [1.0, 1.0, 1.0], "emissiveStrength": 25.0 }],
      "root": { "kind": "box", "material": "m" }
    }"#;
    assert!(matches!(
        ForgeRecipe::from_json(too_high),
        Err(ForgeError::InvalidRecipe(_))
    ));
    let negative = r#"{
      "name": "neg",
      "materials": [{ "name": "m", "emissive": [1.0, 1.0, 1.0], "emissiveStrength": -0.5 }],
      "root": { "kind": "box", "material": "m" }
    }"#;
    assert!(matches!(
        ForgeRecipe::from_json(negative),
        Err(ForgeError::InvalidRecipe(_))
    ));
}

#[test]
fn all_six_procedural_patterns_bake_into_valid_glb_textures() {
    let patterns = [
        ("checker", TexturePattern::Checker),
        ("bricks", TexturePattern::Bricks),
        ("stripes", TexturePattern::Stripes),
        ("spots", TexturePattern::Spots),
        ("shell_hex", TexturePattern::ShellHex),
        ("wood", TexturePattern::Wood),
    ];
    for (name, expected) in patterns {
        let json = format!(
            r#"{{
              "name": "tex_{name}",
              "materials": [
                {{ "name": "mat", "baseColor": [0.8, 0.7, 0.6, 1.0], "pattern": "{name}" }}
              ],
              "root": {{ "kind": "box", "size": [1.0, 1.0, 1.0], "material": "mat" }}
            }}"#
        );
        let recipe = ForgeRecipe::from_json(&json).unwrap();
        assert_eq!(recipe.materials[0].pattern, Some(expected));
        let asset = build_asset(&recipe).unwrap();
        let info = validate_glb(&asset.glb).unwrap();
        assert_eq!(info.json["images"].as_array().unwrap().len(), 1);
        assert_eq!(info.json["textures"].as_array().unwrap().len(), 1);
        assert_eq!(info.json["samplers"].as_array().unwrap().len(), 1);
        assert_eq!(
            info.json["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["index"].as_u64(),
            Some(0)
        );
        // Byte-identical determinism.
        let again = build_asset(&recipe).unwrap();
        assert_eq!(asset.glb, again.glb);
    }
}

#[test]
fn rigged_recipe_exports_standard_gltf_skin_hierarchy_and_weights() {
    let json = r#"{
      "name": "rig_probe",
      "skeleton": [
        { "name": "root", "head": [0.0, 0.0, 0.0], "tail": [0.0, 0.5, 0.0] },
        { "name": "spine", "parent": 0, "head": [0.0, 0.5, 0.0], "tail": [0.0, 1.0, 0.0] },
        { "name": "head", "parent": 1, "head": [0.0, 1.0, 0.0], "tail": [0.0, 1.4, 0.0] }
      ],
      "root": {
        "kind": "transform", "translation": [0.0, 0.7, 0.0],
        "child": { "kind": "cylinder", "radius": 0.25, "height": 1.4, "segments": 16 }
      }
    }"#;
    let asset = build_asset_json(json).unwrap();
    let info = validate_glb(&asset.glb).unwrap();
    let skins = info.json["skins"].as_array().expect("skins");
    assert_eq!(skins.len(), 1);
    assert_eq!(skins[0]["joints"].as_array().unwrap().len(), 3);
    assert_eq!(info.json["nodes"].as_array().unwrap().len(), 4);
    assert_eq!(info.json["nodes"][0]["skin"].as_u64(), Some(0));
    // Child linkage: root (node 1) -> spine (node 2) -> head (node 3).
    assert_eq!(info.json["nodes"][1]["children"], serde_json::json!([2]));
    assert_eq!(info.json["nodes"][2]["children"], serde_json::json!([3]));
    let attrs = info.json["meshes"][0]["primitives"][0]["attributes"]
        .as_object()
        .unwrap();
    assert!(attrs.contains_key("JOINTS_0"));
    assert!(attrs.contains_key("WEIGHTS_0"));
}

#[test]
fn creature_genome_prototyper_covers_all_archetypes_deterministically() {
    assert_eq!(BodyPlan::ALL.len(), 9);
    for plan in BodyPlan::ALL {
        let genome = CreatureGenome {
            name: format!("proto_{plan:?}").to_lowercase(),
            body_plan: plan,
            scale: 1.1,
            has_tail: true,
            has_wings: true,
            has_horns: true,
            ..CreatureGenome::default()
        };
        let recipe = generate_creature_recipe(&genome);
        let a = build_asset(&recipe).unwrap();
        let b = build_asset(&recipe).unwrap();
        assert_eq!(a.glb, b.glb, "{plan:?} not deterministic");
        let info = validate_glb(&a.glb).unwrap();
        assert_eq!(info.json["skins"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn ten_new_v2_presets_exercise_hdr_textures_and_skeletons() {
    assert_eq!(BUILTIN_RECIPE_NAMES.len(), 19);

    // 9 rigged presets have skeletons.
    for recipe in [
        ash_trainer_recipe(),
        pikachu_recipe(),
        charmander_recipe(),
        charmeleon_recipe(),
        charizard_recipe(),
        squirtle_recipe(),
        bulbasaur_recipe(),
        pidgey_recipe(),
        rattata_recipe(),
    ] {
        assert!(
            !recipe.skeleton.is_empty(),
            "{} should include a skeleton",
            recipe.name
        );
        let asset = build_asset(&recipe).unwrap();
        let info = validate_glb(&asset.glb).unwrap();
        assert_eq!(info.json["skins"].as_array().unwrap().len(), 1);
        let (min, _) = asset.colliders.aabb_bounds();
        assert!(
            min[1] >= -0.05,
            "{} sinks below ground: min y = {}",
            recipe.name,
            min[1]
        );
    }

    // Specific v0.2 feature checks on headline presets.
    let pika = build_asset(&pikachu_recipe()).unwrap();
    let pika_info = validate_glb(&pika.glb).unwrap();
    assert!(
        pika_info.json["extensionsUsed"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "KHR_materials_emissive_strength")
    );

    let squirtle = squirtle_recipe();
    assert!(
        squirtle
            .materials
            .iter()
            .any(|m| m.pattern == Some(TexturePattern::ShellHex))
    );

    let bulbasaur = bulbasaur_recipe();
    assert!(
        bulbasaur
            .materials
            .iter()
            .any(|m| m.pattern == Some(TexturePattern::Spots))
    );

    let house = build_asset(&pallet_house_recipe()).unwrap();
    let house_info = validate_glb(&house.glb).unwrap();
    assert!(house_info.json["textures"].as_array().unwrap().len() >= 2);
    assert!(
        house_info.json["extensionsUsed"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "KHR_materials_emissive_strength")
    );
}
