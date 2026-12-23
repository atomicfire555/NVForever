//! The Vegas Shaders materials block of nif_material.wesl (`NVF_VEGAS_MATERIALS`,
//! nvf-assets vegas_materials.rs; docs/design/vegas-shaders.md): it compiles wherever the game may
//! give it the def, and a shape without the def composes to the same module as before.

mod support;
use support::Compiler;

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
    let size = |c: &support::Compiled| c.module.functions.iter().map(|(_, f)| f.expressions.len()).sum::<usize>();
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
        for shape in [&[][..], &["MAY_DISCARD"][..], &["FIRST_PERSON_DEPTH"][..], &["SKINNED"][..], &["SKINNED", "NVF_OUTFIT"][..], &["SKINNED", "NVF_HAIR"][..], &["SKINNED", "NVF_EYE"][..], &["TERRAIN_SEPARATE", "TERRAIN_LAYER", "NVF_TERRAIN_MACRO"][..], &["NIF_SURFACE_BLEND", "MESH_TERRAIN_BLEND"][..], &["NVF_VEGAS_MATERIALS"][..]] {
            let mut defs = vec!["NVF_PHYSICAL_PBR", "NVF_SURFACE_WEATHER", "NVF_VEGAS_FRAME", "DISTANCE_FOG", "ENVIRONMENT_MAP"];
            defs.extend_from_slice(shape);
            if pairing {
                defs.push("NVF_PBR_REFLECT");
            }
            let wet = compiler.compile("nvf_assets/nif_material.wesl", &defs).wgsl.clone();
            assert_eq!(wet.contains("vegas_wet"), !shape.contains(&"NVF_EYE"), "{defs:?}");
            assert_eq!(wet.contains("vegas_drops"), !shape.iter().any(|d| ["NVF_EYE", "NVF_HAIR", "TERRAIN_LAYER"].contains(d)), "{defs:?}");
            assert!(!wet.contains("wet_ground"), "{defs:?}");
        }
    }
    let mut compiler = Compiler::with_physical_pbr();
    let mut defs = vec!["NVF_PHYSICAL_PBR", "NVF_VEGAS_MATERIALS", "NVF_SURFACE_WEATHER", "NVF_VEGAS_FRAME", "DISTANCE_FOG"];
    let ground = compiler.compile("nvforever/terrain.wesl", &defs).wgsl.clone();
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
    for (name, shader, defs, entry) in [
        ("screen", "nvforever/vegas_screen.wesl", &["NVF_VEGAS_FRAME"][..], "vegas_screen"),
        ("screen_multisampled", "nvforever/vegas_screen.wesl", &["NVF_VEGAS_FRAME", "MULTISAMPLED"][..], "vegas_screen"),
        ("measure", "nvforever/vegas_look.wesl", &["MEASURE"][..], "measure"),
        ("look", "nvforever/vegas_look.wesl", &[][..], "look"),
        ("body", "nvforever/vegas_look.wesl", &["BODY_CAMERA"][..], "look"),
    ] {
        let pass = compiler.compile(shader, defs);
        assert!(pass.module.entry_points.iter().any(|e| e.name.contains(entry)), "{name}");
        // `VEGAS_DUMP=<folder>` keeps the composed shader, for looking at it drawn.
        if let Some(to) = std::env::var_os("VEGAS_DUMP") {
            std::fs::write(std::path::Path::new(&to).join(format!("{name}.wgsl")), &pass.wgsl).unwrap();
        }
    }
}
