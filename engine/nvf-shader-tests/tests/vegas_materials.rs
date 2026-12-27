//! The Vegas Shaders materials block of nif_material.wesl (`NVF_VEGAS_MATERIALS`,
//! nvf-assets vegas_materials.rs; docs/design/vegas-shaders.md): it compiles wherever the game may
//! give it the def, and a shape without the def composes to the same module as before.

use crate::support::Compiler;

/// Every kind of object pipeline the def reaches: opaque and cut-out, held in the hand, plus
/// the terrain blend, the reflection cube and ambient occlusion. The harness supplies UVs.
#[test]
fn the_block_compiles_in_every_object_pipeline() {
    for pairing in [false, true] {
        let mut compiler = if pairing { Compiler::with_physical_pbr_and_pairing() } else { Compiler::with_physical_pbr() };
        for shape in [&[][..], &["MAY_DISCARD"][..], &["FIRST_PERSON_DEPTH"][..], &["FIRST_PERSON_DEPTH", "SHADE_LIGHT"][..], &["NIF_SURFACE_BLEND", "MESH_TERRAIN_BLEND"][..]] {
            for lights in [&[][..], &["ENVIRONMENT_MAP"][..], &["ENVIRONMENT_MAP", "NVF_AMBIENT_OCCLUSION"][..]] {
                let mut defs = vec!["NVF_PHYSICAL_PBR", "NVF_VEGAS_MATERIALS", "DISTANCE_FOG"];
                defs.extend_from_slice(shape);
                defs.extend_from_slice(lights);
                defs.push(if pairing { "NVF_PBR_REFLECT" } else { "NVF_PBR_METAL" });
                let compiled = compiler.compile("nvf_assets/nif_material.wesl", &defs);
                assert!(compiled.module.entry_points.iter().any(|e| e.stage == naga::ShaderStage::Fragment), "{defs:?}");
            }
        }
    }
}

/// Vegas Shaders' ground compiles with every mix of the landscape's own switches, folded into one
/// draw or drawn layer by layer, and leaves the baked colour copy alone.
#[test]
fn the_ground_compiles_with_every_landscape_switch() {
    let mut compiler = Compiler::with_physical_pbr();
    for mix in 0..8u32 {
        let on: Vec<&str> = ["TERRAIN_HEIGHT_BLEND", "TERRAIN_ANTI_TILING", "TERRAIN_PARALLAX"].into_iter().enumerate().filter(|(i, _)| mix >> i & 1 != 0).map(|(_, d)| d).collect();
        let mut defs = vec!["NVF_PHYSICAL_PBR", "NVF_VEGAS_MATERIALS", "DISTANCE_FOG"];
        defs.extend_from_slice(&on);
        let ground = compiler.compile("nvforever/terrain.wesl", &defs);
        assert!(ground.wgsl.contains("vegas_ground_gloss"), "{defs:?}");
        let mut plain = defs.clone();
        plain.retain(|d| *d != "NVF_VEGAS_MATERIALS");
        assert!(!compiler.compile("nvforever/terrain.wesl", &plain).wgsl.contains("vegas_"), "{plain:?}");
        defs.push("SURFACE_BAKE");
        assert!(!compiler.compile("nvforever/terrain.wesl", &defs).wgsl.contains("vegas_ground_gloss"), "{defs:?}: the bake copy");
    }
    for own in [&["TERRAIN_SEPARATE", "TERRAIN_LAYER", "NVF_TERRAIN_MACRO"][..], &["TERRAIN_SEPARATE", "TERRAIN_ANTI_TILING", "NVF_TERRAIN_MACRO"][..]] {
        let mut defs = vec!["NVF_PHYSICAL_PBR", "NVF_VEGAS_MATERIALS", "DISTANCE_FOG"];
        defs.extend_from_slice(own);
        let layer = compiler.compile("nvf_assets/nif_material.wesl", &defs);
        assert_eq!(layer.wgsl.contains("terrain_base_gloss"), own.contains(&"TERRAIN_ANTI_TILING"), "{defs:?}");
    }
}

/// A faded or cloaked copy of a shape with a `_rmaos` map: the block is off, the map's red is
/// still its roughness.
#[test]
fn the_traced_shadows_compile_in_the_light_loops() {
    // Under Physical lighting alone, never on the gun in your hands.
    let mut compiler = Compiler::with_physical_pbr();
    for shader in ["nvf_assets/nif_material.wesl", "nvforever/terrain.wesl"] {
        let compiled = compiler.compile(shader, &["NVF_PHYSICAL_PBR", "NVF_VEGAS_FRAME", "NVF_RT_VEGAS"]);
        assert!(compiled.wgsl.contains("ray_lamp") && compiled.wgsl.contains("ray_sun"), "{shader}");
        let held = compiler.compile(shader, &["NVF_PHYSICAL_PBR", "NVF_VEGAS_FRAME", "NVF_RT_VEGAS", "FIRST_PERSON_DEPTH"]);
        assert!(!held.wgsl.contains("ray_lamp") && !held.wgsl.contains("ray_sun"), "{shader}: in your hands");
    }
}

#[test]
fn a_copy_with_a_map_compiles_without_the_block() {
    let mut compiler = Compiler::with_physical_pbr();
    for shape in [&[][..], &["MAY_DISCARD"][..], &["BLEND_MULTIPLY"][..], &["NIF_SURFACE_BLEND", "MESH_TERRAIN_BLEND"][..]] {
        let mut defs = vec!["NVF_PHYSICAL_PBR", "NVF_VEGAS_MAP_ONLY", "DISTANCE_FOG"];
        defs.extend_from_slice(shape);
        let compiled = compiler.compile("nvf_assets/nif_material.wesl", &defs);
        assert!(compiled.wgsl.contains("vegas_map_texel"), "{defs:?}");
    }
}

// WESL can emit independent imports in different orders on successive compilations.
// Its WGSL printer separates declarations by blank lines. Keep each body, its attributes
// and duplicate declarations intact. Fail explicitly if a block ever spans a separator.
fn declarations(wgsl: &str) -> Vec<&str> {
    let mut parts: Vec<_> = wgsl.trim().split("\n\n").collect();
    for part in &parts {
        assert_eq!(part.matches('{').count(), part.matches('}').count(), "split WGSL block: {part}");
    }
    parts.sort_unstable();
    parts
}

/// The def acts only under Physical lighting, and takes the desert calibration's place there.
#[test]
fn the_def_changes_nothing_without_physical_lighting() {
    let size = |c: &crate::support::Compiled| c.module.functions.iter().map(|(_, f)| f.expressions.len()).sum::<usize>();
    let mut plain = Compiler::with_ambient_occlusion_hook();
    let (off, on) = (plain.compile("nvf_assets/nif_material.wesl", &[]), plain.compile("nvf_assets/nif_material.wesl", &["NVF_VEGAS_MATERIALS"]));
    let before = declarations(&off.wgsl);
    let after = declarations(&on.wgsl);
    assert_eq!(before.len(), after.len());
    for (a, b) in before.iter().zip(&after) {
        assert_eq!(a, b, "Vegas changed a declaration without Physical lighting");
    }
    let mut physical = Compiler::with_physical_pbr();
    let (off, on) = (physical.compile("nvf_assets/nif_material.wesl", &["NVF_PHYSICAL_PBR"]), physical.compile("nvf_assets/nif_material.wesl", &["NVF_PHYSICAL_PBR", "NVF_VEGAS_MATERIALS"]));
    assert_ne!(size(&off), size(&on));
}

/// Vegas Shaders' rain wetness and drops compile on every shape the def reaches, with and
/// without the class block, and take the place of the engine's puddles.
#[test]
fn the_rain_wetness_compiles_on_every_shape() {
    for pairing in [false, true] {
        let mut compiler = if pairing { Compiler::with_physical_pbr_and_pairing() } else { Compiler::with_physical_pbr() };
        for shape in [&[][..], &["MAY_DISCARD"][..], &["FIRST_PERSON_DEPTH"][..], &["SKINNED"][..], &["SKINNED", "NVF_OUTFIT"][..], &["SKINNED", "NVF_HAIR"][..], &["SKINNED", "NVF_EYE"][..], &["TERRAIN_SEPARATE", "TERRAIN_LAYER", "NVF_TERRAIN_MACRO"][..], &["NIF_SURFACE_BLEND", "MESH_TERRAIN_BLEND"][..], &["NVF_VEGAS_MATERIALS"][..], &["NVF_VEGAS_FAR_LAND", "NVF_TERRAIN_MACRO"][..], &["NVF_VEGAS_MATERIALS", "VERTEX_UVS_A"][..]] {
            let mut defs = vec!["NVF_PHYSICAL_PBR", "NVF_SURFACE_WEATHER", "NVF_VEGAS_FRAME", "DISTANCE_FOG", "ENVIRONMENT_MAP"];
            defs.extend_from_slice(shape);
            if pairing {
                defs.push("NVF_PBR_REFLECT");
            }
            let wet = compiler.compile("nvf_assets/nif_material.wesl", &defs).wgsl.clone();
            assert_eq!(wet.contains("vegas_wet"), !shape.contains(&"NVF_EYE"), "{defs:?}");
            assert_eq!(wet.contains("vegas_drops"), !shape.iter().any(|d| ["NVF_EYE", "NVF_HAIR", "TERRAIN_LAYER"].contains(d)), "{defs:?}");
            assert!(!wet.contains("wet_ground"), "{defs:?}");
            assert_eq!(wet.contains("vegas_far_land"), shape.contains(&"NVF_VEGAS_FAR_LAND"), "{defs:?}");
            assert!(wet.contains("nvf_coated") && wet.contains("nvf_lamp_pool"), "{defs:?}");
            // Weathering and blood on the still world, footprints on the land, blood on what is held.
            let still = !shape.iter().any(|d| ["SKINNED", "FIRST_PERSON_DEPTH"].contains(d));
            assert_eq!((wet.contains("vegas_weathered"), wet.contains("vegas_bloodied")), (still, still), "{defs:?}");
            assert_eq!(wet.contains("vegas_hands"), shape.contains(&"FIRST_PERSON_DEPTH"), "{defs:?}");
        }
    }
    let mut compiler = Compiler::with_physical_pbr();
    let mut defs = vec!["NVF_PHYSICAL_PBR", "NVF_VEGAS_MATERIALS", "NVF_SURFACE_WEATHER", "NVF_VEGAS_FRAME", "DISTANCE_FOG"];
    let ground = compiler.compile("nvforever/terrain.wesl", &defs).wgsl.clone();
    assert!(ground.contains("vegas_weathered") && ground.contains("vegas_prints") && ground.contains("vegas_bloodied"));
    assert!(ground.contains("vegas_ground_relief") && ground.contains("vegas_wet") && ground.contains("vegas_snow"));
    defs.push("SURFACE_BAKE");
    assert!(!compiler.compile("nvforever/terrain.wesl", &defs).wgsl.contains("vegas_wet"));
    // Skin takes the film as skin does; the grass bends in every pass (depth_invariance.rs).
    let mut skin = Compiler::with_sss(true);
    for shape in [&["NVF_SKIN_SSS"][..], &["NVF_SKIN_SSS", "SKINNED"][..], &["NVF_SKIN_SSS", "SKINNED", "ENVIRONMENT_MAP"][..]] {
        let mut defs = vec!["NVF_PHYSICAL_PBR", "NVF_SURFACE_WEATHER", "NVF_VEGAS_FRAME", "DISTANCE_FOG"];
        defs.extend_from_slice(shape);
        assert!(skin.compile("nvf_assets/nif_material.wesl", &defs).wgsl.contains("vegas_wet"), "{defs:?}");
    }
}

/// The passes over the picture: the weather's (vegas_screen.rs), with a single-sampled and a
/// multisampled depth, and the camera looks' three (vegas_look.rs).
#[test]
fn the_screen_passes_compile() {
    let mut compiler = Compiler::with_physical_pbr();
    compiler.register(
        "bevy_core_pipeline/fullscreen_vertex_shader.wesl",
        "struct FullscreenVertexOutput {\n    @builtin(position) position: vec4<f32>,\n    @location(0) uv: vec2<f32>,\n};\n".into(),
    );
    let shared = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../nvf-assets/src");
    for file in ["vegas_values.wesl", "first_person_depth.wesl", "sky_from.wesl", "surface_buffer.wesl"] {
        compiler.register(&format!("nvf_assets/{file}"), std::fs::read_to_string(shared.join(file)).unwrap());
    }
    let ours = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../nvforever/src");
    compiler.register("nvforever/vegas_grid.wesl", std::fs::read_to_string(ours.join("vegas_grid.wesl")).unwrap());
    for (name, shader, defs, entry) in [
        ("screen", "nvforever/vegas_screen.wesl", &["NVF_VEGAS_FRAME"][..], "vegas_screen"),
        ("screen_multisampled", "nvforever/vegas_screen.wesl", &["NVF_VEGAS_FRAME", "MULTISAMPLED"][..], "vegas_screen"),
        ("screen_shadows", "nvforever/vegas_screen.wesl", &["NVF_VEGAS_FRAME", "SUN_SHADOWS"][..], "vegas_screen"),
        ("air", "nvforever/vegas_finish.wesl", &["NVF_VEGAS_FRAME", "AIR"][..], "finish"),
        ("sun", "nvforever/vegas_finish.wesl", &["NVF_VEGAS_FRAME", "SUN", "MULTISAMPLED"][..], "finish"),
        ("lens", "nvforever/vegas_finish.wesl", &["NVF_VEGAS_FRAME", "LENS"][..], "finish"),
        ("lens_multisampled", "nvforever/vegas_finish.wesl", &["NVF_VEGAS_FRAME", "LENS", "MULTISAMPLED"][..], "finish"),
        ("grade", "nvforever/vegas_finish.wesl", &["NVF_VEGAS_FRAME", "GRADE"][..], "finish"),
        ("bloom_first", "nvforever/vegas_tone.wesl", &["NVF_VEGAS_FRAME", "DOWN", "FIRST"][..], "tone_pass"),
        ("bloom_down", "nvforever/vegas_tone.wesl", &["NVF_VEGAS_FRAME", "DOWN"][..], "tone_pass"),
        ("bloom_up", "nvforever/vegas_tone.wesl", &["NVF_VEGAS_FRAME", "UP"][..], "tone_pass"),
        ("dither_only", "nvforever/vegas_finish.wesl", &["NVF_VEGAS_FRAME", "GRADE", "MULTISAMPLED"][..], "finish"),
        ("meter", "nvforever/vegas_tone.wesl", &["NVF_VEGAS_FRAME", "METER"][..], "tone_pass"),
        ("gather", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "GATHER"][..], "light_pass"),
        ("blur_across", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "BLUR", "ACROSS"][..], "light_pass"),
        ("blur_down", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "BLUR", "MULTISAMPLED"][..], "light_pass"),
        ("apply", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "APPLY"][..], "light_pass"),
        ("shafts", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "SHAFTS", "MULTISAMPLED"][..], "light_pass"),
        ("shafts_apply", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "SHAFTS", "APPLY"][..], "light_pass"),
        ("cloud_shade", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "CLOUDS"][..], "light_pass"),
        ("mirror", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "MIRROR"][..], "light_pass"),
        ("mirror_apply", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "MIRROR", "APPLY", "MULTISAMPLED"][..], "light_pass"),
        ("keep", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "KEEP"][..], "light_pass"),
        ("keep_mirror", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "KEEP", "MIRROR"][..], "light_pass"),
        ("keep_shafts", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "KEEP", "SHAFTS", "MULTISAMPLED"][..], "light_pass"),
        ("blur_mirror", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "BLUR", "ACROSS", "MIRROR"][..], "light_pass"),
        ("blur_shafts", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "BLUR", "SHAFTS"][..], "light_pass"),
        ("grid_screen", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "GRID", "SCREEN"][..], "light_pass"),
        ("grid_screen_multisampled", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "GRID", "SCREEN", "MULTISAMPLED"][..], "light_pass"),
        ("grid_inject", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "GRID", "INJECT"][..], "light_pass"),
        ("grid_first", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "GRID", "SPREAD", "FIRST"][..], "light_pass"),
        ("grid_spread", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "GRID", "SPREAD"][..], "light_pass"),
        ("grid_apply", "nvforever/vegas_light.wesl", &["NVF_VEGAS_FRAME", "GRID", "APPLY"][..], "light_pass"),
        ("drops_vertex", "nvforever/vegas_drops.wesl", &["NVF_VEGAS_FRAME"][..], "vertex"),
        ("drops_fragment", "nvforever/vegas_drops.wesl", &["NVF_VEGAS_FRAME"][..], "fragment"),
        ("clouds_march", "nvforever/vegas_clouds.wesl", &["NVF_VEGAS_FRAME", "MARCH"][..], "clouds_pass"),
        ("clouds_keep", "nvforever/vegas_clouds.wesl", &["NVF_VEGAS_FRAME", "KEEP"][..], "clouds_pass"),
        ("clouds_shade", "nvforever/vegas_clouds.wesl", &["NVF_VEGAS_FRAME", "SHADE"][..], "clouds_pass"),
        ("clouds_show", "nvforever/vegas_clouds_show.wesl", &[][..], "fragment"),
        ("tone", "nvforever/vegas_tone.wesl", &["NVF_VEGAS_FRAME", "TONE"][..], "tone_pass"),
        ("tone_tables", "nvforever/vegas_tone.wesl", &["NVF_VEGAS_FRAME", "TONE", "TABLES"][..], "tone_pass"),
        ("measure", "nvforever/vegas_look.wesl", &["NVF_VEGAS_FRAME", "MEASURE"][..], "measure"),
        ("look", "nvforever/vegas_look.wesl", &["NVF_VEGAS_FRAME"][..], "look"),
        ("body", "nvforever/vegas_look.wesl", &["NVF_VEGAS_FRAME", "BODY_CAMERA"][..], "look"),
    ] {
        let pass = compiler.compile(shader, defs);
        assert!(pass.module.entry_points.iter().any(|e| e.name.contains(entry)), "{name}");
        // `VEGAS_DUMP=<folder>` keeps the composed shader, for looking at it drawn.
        if let Some(to) = std::env::var_os("VEGAS_DUMP") {
            std::fs::write(std::path::Path::new(&to).join(format!("{name}.wgsl")), &pass.wgsl).unwrap();
        }
    }
}

/// The water with Vegas Shaders' own look in it (nvforever water.wesl `vegas_waves`).
#[test]
fn the_water_compiles() {
    let mut compiler = Compiler::with_physical_pbr_pairing_and_rtgi();
    for extra in [&[][..], &["DEPTH_PREPASS"][..], &["DEPTH_PREPASS", "MULTISAMPLED"][..]] {
        let mut defs = vec!["NVF_VEGAS_FRAME", "NVF_WATER_PHYSICAL", "NVF_PHYSICAL_PBR", "DISTANCE_FOG", "VIEW_TRANSMISSION_TEXTURE"];
        defs.extend(extra);
        assert!(compiler.compile("nvforever/water.wesl", &defs).module.entry_points.iter().any(|e| e.name.contains("fragment")));
    }
}
