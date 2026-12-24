//! Which still things move in the wind like cloth, and how loose each of their corners is
//! (UNOFFICIAL port of Vegas Shaders' cloth wind, its still cloth alone: ClothWind.h, ClothWind.
//! hlsl; docs/design/vegas-shaders.md): flags, banners, curtains and tarps by their texture's
//! name, as there. The weight is baked into the mesh's second texture place (`UV_1`), which no
//! such shape uses for anything else: 0 where it hangs, 1 at its loose end. The vertex shader
//! (vendored bevy_pbr mesh_functions.wesl `nvf_cloth`) moves it by that, the same way in every
//! pass. Read once at the start: the weights are made as models are read.
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// The vertex shader's switch.
pub const DEF: &str = "NVF_CLOTH_WIND";

static RUN: AtomicBool = AtomicBool::new(false);

/// Whether cloth moves in this run.
pub fn enabled() -> bool {
    RUN.load(Ordering::Relaxed)
}

pub fn set_run(on: bool) {
    RUN.store(on, Ordering::Relaxed);
}

/// Vegas Shaders' Keywords for still things; a texture path with one of these is cloth…
const CLOTH: [&str; 7] = ["flag", "banner", "curtain", "drape", "tarp", "tent", "cloth"];
/// …but for its Exclude list, and clothes and bodies, which move with who wears them.
const NOT: [&str; 13] = ["content", "intent", "extent", "patent", "potent", "latent", "flagpole", "flagstone", "pole", "stone", "clothes", "armor", "characters"];

/// Whether a shape with this diffuse texture is cloth.
pub fn is_cloth(texture: &str) -> bool {
    let t = texture.to_ascii_lowercase();
    CLOTH.iter().any(|k| t.contains(k)) && !NOT.iter().any(|k| t.contains(k))
}

/// Bakes how loose each corner of `mesh` is (z up, as the models are). A tent is held at its
/// ridge and at the ground; anything else hangs from its top. Whether it wrote.
pub fn bake(mesh: &mut Mesh, texture: &str) -> bool {
    if mesh.attribute(Mesh::ATTRIBUTE_UV_1).is_some() {
        return false;
    }
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return false };
    let (lo, hi) = at.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[2]), hi.max(p[2])));
    // Lying flat, or too small to see it move.
    if !(hi - lo).is_finite() || hi - lo < 12.0 {
        return false;
    }
    let tent = texture.to_ascii_lowercase().contains("tent");
    let loose: Vec<[f32; 2]> = at
        .iter()
        .map(|p| {
            let down = (hi - p[2]) / (hi - lo);
            [if tent { (4.0 * down * (1.0 - down)).powf(1.5) * 0.6 } else { down.powf(1.4) }, 0.0]
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, loose);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::PrimitiveTopology;

    #[test]
    fn cloth_is_told_by_its_texture() {
        for yes in [r"textures\clutter\flags\NCRFlag01.dds", r"textures\architecture\tents\tent01.dds", "textures/dungeons/vault/curtain.dds"] {
            assert!(is_cloth(yes), "{yes}");
        }
        for no in [r"textures\clutter\flagpole.dds", r"textures\armor\tentacle\a.dds", r"textures\landscape\flagstone01.dds", r"textures\weapons\content.dds"] {
            assert!(!is_cloth(no), "{no}");
        }
    }

    #[test]
    fn a_flag_hangs_from_its_top() {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 0.0, 100.0], [0.0, 0.0, 50.0], [9.0, 0.0, 0.0]]);
        assert!(bake(&mut m, "flag") && !bake(&mut m, "flag"));
        let Some(VertexAttributeValues::Float32x2(w)) = m.attribute(Mesh::ATTRIBUTE_UV_1) else { panic!() };
        assert!(w[0][0] == 0.0 && w[1][0] > 0.2 && w[1][0] < 0.5 && w[2][0] == 1.0);
        let mut flat = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3]);
        assert!(!bake(&mut flat, "tarp"));
    }
}
