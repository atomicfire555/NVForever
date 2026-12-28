//! Vegas Shaders' rain and snow as single drops and flakes in the world (UNOFFICIAL port of its
//! GPU particles; vegas_drops.wesl, docs/design/vegas-shaders.md), with their switch in the Vegas
//! Shaders menu alone: one mesh of many squares that the vertex shader places, so that nothing is
//! worked out for them on the CPU. They land on what is under them and leave a splash. While they
//! fall, the streaks and flakes drawn over the picture (vegas_screen.rs) rest.
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::globals::VegasFrame;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use fnv_world::sky::ColorType;
use nvf_assets::vegas_values::P;

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct Drops {
    colour: Vec4,
    fall: Vec4,
    /// How far they are seen, their size, how solid, whether they splash.
    look: Vec4,
    /// Their pace, how far gusts carry them.
    how: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct VegasDrops {
    #[uniform(0)]
    drops: Drops,
}

impl Material for VegasDrops {
    fn vertex_shader() -> ShaderRef {
        "embedded://nvforever/vegas_drops.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://nvforever/vegas_drops.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?];
        descriptor.vertex.shader_defs.push("NVF_VEGAS_FRAME".into());
        if let Some(f) = descriptor.fragment.as_mut() {
            f.shader_defs.push("NVF_VEGAS_FRAME".into());
        }
        Ok(())
    }
}

/// The Frontier's snow and rain against the menu's numbers: how many times as many, how many times as
/// large [design: its snow is known as thick; a mod exists to make it "less blinding", Nexus Mods
/// `newvegas/mods/70887`].
const FRONTIER_SNOW: [f32; 2] = [2.5, 1.7];
const FRONTIER_RAIN: [f32; 2] = [1.5, 1.0];

/// How many squares its mesh has.
#[derive(Component)]
struct Falling(u32);

/// `n` squares: each corner's place in its square, and the square's number.
fn squares(n: u32) -> Mesh {
    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0f32]];
    let positions: Vec<[f32; 3]> = (0..n).flat_map(|i| corners.map(|c| [c[0], c[1], i as f32])).collect();
    let indices: Vec<u32> = (0..n).flat_map(|i| [0, 1, 2, 0, 2, 3].map(|k| i * 4 + k)).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions).with_inserted_indices(Indices::U32(indices))
}

/// Whether the falling snow keeps its place in the world (`Snow.Main` WorldSpace) instead of being
/// drawn over the picture.
pub fn flakes(row: bool) -> bool {
    row && P::FlakeWorld.on()
}

/// What falls now: how much (0 to 1), and whether it is snow. `snow`: whether the snow is on
/// (the Graphics row). `frontier`: what The Frontier's own weather lets fall (frontier_weather.rs).
pub fn falling(sky: &crate::sky::SkyState, raining: f32, snow: bool, frontier: Option<(f32, bool)>) -> Option<(f32, bool)> {
    if sky.interior.is_some() {
        return None;
    }
    if frontier.is_some() {
        return frontier;
    }
    if !P::FallOn.on() && !(flakes(snow) && (P::SnowForce.on() || sky.weather.classification & 8 != 0)) {
        return None;
    }
    let snows = P::SnowForce.on() || sky.weather.classification & 8 != 0;
    let much = if snows { sky.look.prev.as_ref().map_or(1.0, |_| sky.look.fade.clamp(0.0, 1.0)) } else { raining };
    (much > 0.01).then_some((much, snows))
}

#[allow(clippy::too_many_arguments)]
fn follow(
    mut commands: Commands,
    sky: Option<Res<crate::sky::SkyState>>,
    frame: Option<Res<VegasFrame>>,
    under: Option<Res<crate::underwater::CameraSubmerged>>,
    graphics: Res<crate::graphics::Graphics>,
    frontier: Option<Res<crate::frontier_weather::FrontierWeather>>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<VegasDrops>>),
    drawn: Query<(Entity, &Falling, &MeshMaterial3d<VegasDrops>)>,
) {
    let frontier = frontier.and_then(|f| f.now());
    let now = sky.as_deref().filter(|_| !under.is_some_and(|u| u.0)).and_then(|s| falling(s, frame.map_or(0.0, |f| f.wet.z), graphics.vegas_snow, frontier).map(|f| (s, f)));
    let Some((sky, (much, snow))) = now else {
        for (e, ..) in &drawn {
            commands.entity(e).despawn();
        }
        return;
    };
    let wind = crate::tree::wind_vector(sky);
    let own = snow && flakes(graphics.vegas_snow);
    let blow = wind.xyz() * wind.w * if own { 170.0 * P::FlakeWind.v() } else if snow { 120.0 } else { 260.0 };
    let linear = |t: ColorType| Vec3::from(sky.color_bytes(t).map(|b| (b / 255.0).clamp(0.0, 1.0).powf(2.2)));
    let light = linear(ColorType::Ambient) + crate::vegas_sun::effects_light(sky) * 0.3 + linear(ColorType::Fog) * 0.4;
    let [many, large] = if frontier.is_none() { [1.0; 2] } else if snow { FRONTIER_SNOW } else { FRONTIER_RAIN };
    // About as many as his grid holds at its fullest.
    let count = if own { (28_000.0 * P::FlakeMany.v() * (P::FlakeFar.v() / 1200.0).powi(2)) as u32 } else { (P::FallCount.v() * many) as u32 };
    let (look, how) = if own {
        (Vec4::new(P::FlakeFar.v(), P::FlakeSize.v(), P::FlakeSolid.v(), P::FlakeMarks.v()), Vec4::new(1.0, P::FlakeGusts.v(), 0.0, 0.0))
    } else {
        (Vec4::new(P::FallRadius.v(), P::FallSize.v() * large, P::FallOpacity.v(), P::FallSplash.v()), Vec4::new(P::FallSpeed.v(), 0.0, 0.0, 0.0))
    };
    if count == 0 {
        return;
    }
    // In steps, so that the material is not made again every frame of a changing weather.
    let step = |v: f32| (v * 50.0).round() / 50.0;
    let light = Vec3::new(step(light.x), step(light.y), step(light.z)) * if snow { 1.0 } else { 0.8 };
    let light = crate::vegas_level::before_curve(sky, light);
    let drops = Drops { colour: light.extend(step(much)), fall: Vec4::new(blow.x.round(), f32::from(snow), blow.z.round(), count as f32), look, how };
    if let Some((e, was, material)) = drawn.iter().next() {
        if was.0 == count {
            if materials.get(&material.0).is_some_and(|m| m.drops != drops) {
                if let Some(mut m) = materials.get_mut(&material.0) {
                    m.drops = drops;
                }
            }
            return;
        }
        commands.entity(e).despawn();
    }
    info!("Vegas Shaders' {}: {count} in the air", if snow { "snowflakes" } else { "raindrops" });
    commands.spawn((
        Name::new("Vegas Shaders' rain and snow"),
        Falling(count),
        Mesh3d(meshes.add(squares(count))),
        MeshMaterial3d(materials.add(VegasDrops { drops })),
        Transform::default(),
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

pub struct VegasDropsPlugin;

impl Plugin for VegasDropsPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vegas_drops.wesl");
        app.add_plugins(MaterialPlugin::<VegasDrops>::default()).add_systems(Update, follow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drop_is_a_square_of_its_own_number() {
        let m = squares(3);
        assert_eq!((m.count_vertices(), m.indices().map(|i| i.len())), (12, Some(18)));
        assert!(!P::FallOn.on());
    }
}
