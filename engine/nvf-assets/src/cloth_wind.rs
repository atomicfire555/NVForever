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
static PLANTS: AtomicBool = AtomicBool::new(false);

/// Whether cloth moves in this run.
pub fn enabled() -> bool {
    RUN.load(Ordering::Relaxed)
}

/// Whether desert plants do (`[Shaders.Plants.Wind]`).
pub fn plants() -> bool {
    PLANTS.load(Ordering::Relaxed)
}

pub fn set_run(on: bool, plants: bool) {
    RUN.store(on, Ordering::Relaxed);
    PLANTS.store(plants, Ordering::Relaxed);
}

/// Whether a shape with this diffuse texture is a plant that bends: Vegas Shaders' own lists of
/// words (`Plants.Wind` Keywords and Exclude).
pub fn is_plant(texture: &str) -> bool {
    let t = texture.to_ascii_lowercase();
    let has = |key: &str| crate::vegas_values::text("Plants.Wind", key).to_ascii_lowercase().split(',').map(str::trim).any(|k| !k.is_empty() && t.contains(k));
    has("Keywords") && !has("Exclude")
}

/// A plant as high as this bends as far as its height alone says; lower, less.
const ROOTED: f32 = 80.0;

/// Bakes how high each corner of a plant stands over its root (z up). A plant's shapes are models of
/// their own, so each corner says where it is, not how far up its own shape: the trunk and the
/// leaves on it then move as one. Whether it wrote.
pub fn bake_plant(mesh: &mut Mesh) -> bool {
    if mesh.attribute(Mesh::ATTRIBUTE_UV_1).is_some() {
        return false;
    }
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return false };
    if !at.iter().any(|p| p[2] > 12.0) {
        return false;
    }
    let high: Vec<[f32; 2]> = at.iter().map(|p| p[2].max(0.0)).map(|z| [2.0 + (z / ROOTED).min(1.0), z]).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, high);
    true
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

/// The corners of what in a shape is a pole or a rope rather than cloth (`StillWeights`): each piece
/// of it that hangs together and is narrow both ways.
fn rods(mesh: &Mesh, at: &[[f32; 3]]) -> Vec<bool> {
    use std::collections::HashMap;
    let mut same: HashMap<[i32; 3], usize> = HashMap::new();
    let mut of: Vec<usize> = (0..at.len()).map(|i| *same.entry(at[i].map(|v| (v * 50.0).round() as i32)).or_insert(i)).collect();
    fn root(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    let index: Vec<usize> = mesh.indices().map_or_else(|| (0..at.len()).collect(), |ix| ix.iter().collect());
    for t in index.as_chunks::<3>().0 {
        if t.iter().any(|&i| i >= at.len()) {
            continue;
        }
        let [a, b, c] = t.map(|i| root(&mut of, i));
        let low = a.min(b).min(c);
        (of[a], of[b], of[c]) = (low, low, low);
    }
    let mut size: HashMap<usize, (Vec3, Vec3)> = HashMap::new();
    let roots: Vec<usize> = (0..at.len()).map(|i| root(&mut of, i)).collect();
    for (r, p) in roots.iter().zip(at) {
        let e = size.entry(*r).or_insert((Vec3::MAX, Vec3::MIN));
        (e.0, e.1) = (e.0.min((*p).into()), e.1.max((*p).into()));
    }
    roots.iter().map(|r| {
        let (lo, hi) = size[r];
        let mut d = (hi - lo).to_array();
        d.sort_by(f32::total_cmp);
        d[1] < 8.0
    }).collect()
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
    let still = if crate::vegas_values::P::CoatStill.on() { rods(mesh, at) } else { Vec::new() };
    let loose: Vec<[f32; 2]> = at
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if still.get(i).copied().unwrap_or(false) {
                return [0.0, 0.0];
            }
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
    fn a_pole_stays_still_and_plants_bend_by_their_height() {
        // A flag 40 wide by its pole, 2 thick.
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[2.0, 0.0, 100.0], [42.0, 0.0, 100.0], [42.0, 0.0, 60.0], [0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 110.0]],
        );
        assert!(bake(&mut m, "flag"));
        let Some(VertexAttributeValues::Float32x2(w)) = m.attribute(Mesh::ATTRIBUTE_UV_1) else { panic!() };
        assert!(w[2][0] > 0.2 && w[3][0] == 0.0 && w[5][0] == 0.0, "{w:?}");
        assert!(is_plant(r"textures\landscape\plants\creosote01.dds") && !is_plant(r"textures\landscape\plants\deadjoshstump.dds"));
        let mut tall = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 0.0, -3.0], [0.0, 0.0, 40.0], [9.0, 0.0, 200.0]]);
        assert!(bake_plant(&mut tall));
        let Some(VertexAttributeValues::Float32x2(w)) = tall.attribute(Mesh::ATTRIBUTE_UV_1) else { panic!() };
        assert_eq!(w, &vec![[2.0, 0.0], [2.5, 40.0], [3.0, 200.0]]);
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
