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
