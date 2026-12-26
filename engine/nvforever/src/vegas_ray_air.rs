//! The light in the air by rays (UNOFFICIAL port of Vegas Shaders' `[Shaders.VolumetricLight.RT]`,
//! core/RtFogVisibility.cpp; vegas_ray_air.wesl): while another effect has the scene of
//! vegas_rays.rs traced, what stands between the sun and the air is found there, hills and trees
//! past the shadow maps too. One pass in the place of the page Volumetric Light's first
//! (vegas_light.rs); its smoothing and the rest stay.
use crate::vegas_light::LightPipelines;
use crate::vegas_rays::{RayPipelines, Scene};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::binding_types::texture_storage_2d;
use bevy::render::render_resource::*;
use bevy::render::renderer::RenderDevice;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use nvf_assets::vegas_values::P;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the scene was there to be traced last frame.
static THERE: AtomicBool = AtomicBool::new(false);

/// Whether the light in the air is traced.
pub(crate) fn traced() -> bool {
    P::RayAirOn.on() && P::ShaftsOn.on() && THERE.load(Ordering::Relaxed)
}

/// How much of last frame's stays, for a frame of `dt` seconds in which the picture went by
/// `moved` cells of the original's grid. (The settings are frames at 60 a second.)
pub(crate) fn keeps(moved: f32, dt: f32) -> f32 {
    let (still, moving) = (P::RayAirKeep.v(), P::RayAirKeep.v().min(P::RayAirKeepMoving.v()));
    (still + (moving - still) * moved.clamp(0.0, 1.0)).powf((60.0 * dt).clamp(0.25, 4.0))
}

#[derive(Resource)]
pub(crate) struct Pipelines {
    out: BindGroupLayoutDescriptor,
    ids: HashMap<bool, CachedComputePipelineId>,
}

fn init(mut commands: Commands) {
    let out = BindGroupLayoutDescriptor::new("vegas_ray_air_out_layout", &BindGroupLayoutEntries::single(ShaderStages::COMPUTE, texture_storage_2d(TextureFormat::Rgba16Float, StorageTextureAccess::WriteOnly)));
    commands.insert_resource(Pipelines { out, ids: default() });
}

fn prepare(
    cache: Res<PipelineCache>,
    assets: Res<AssetServer>,
    (light, rays, scene): (Res<LightPipelines>, Option<Res<RayPipelines>>, Option<Res<Scene>>),
    mut pipelines: ResMut<Pipelines>,
    views: Query<&Msaa, With<crate::vegas_light::VegasLight>>,
) {
    let there = scene.is_some_and(|s| s.group().is_some());
    THERE.store(there, Ordering::Relaxed);
    let (Some(rays), true) = (rays, there && traced()) else { return };
    for msaa in &views {
        let multi = msaa.samples() > 1;
        let out = pipelines.out.clone();
        pipelines.ids.entry(multi).or_insert_with(|| {
            let (layouts, base, _) = light.shared();
            let mut defs = base.fragment.as_ref().map_or_else(Vec::new, |f| f.shader_defs.clone());
            defs.push("SHAFTS".into());
            if multi {
                defs.push("MULTISAMPLED".into());
            }
            cache.queue_compute_pipeline(ComputePipelineDescriptor {
                label: Some("vegas_ray_air".into()),
                layout: vec![layouts[usize::from(multi)].clone(), light.lights().clone(), rays.scene().clone(), out],
                shader: assets.load("embedded://nvforever/vegas_ray_air.wesl"),
                shader_defs: defs,
                entry_point: Some("ray_pass".into()),
                ..default()
            })
        });
    }
}

impl Pipelines {
    /// The pass, once it can be run.
    pub(crate) fn ready<'a>(&self, cache: &'a PipelineCache, multi: bool) -> Option<&'a ComputePipeline> {
        traced().then(|| cache.get_compute_pipeline(*self.ids.get(&multi)?)).flatten()
    }

    /// What the rays find, into `to`. `shared`: the light passes' first bind group; `lights`: the
    /// second of the light in the air.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw(
        &self,
        pipeline: &ComputePipeline,
        encoder: &mut CommandEncoder,
        device: &RenderDevice,
        cache: &PipelineCache,
        scene: &BindGroup,
        (shared, at): (&BindGroup, u32),
        (lights, lights_at): (&BindGroup, Option<u32>),
        (to, size): (&TextureView, Extent3d),
    ) {
        let out = device.create_bind_group("vegas_ray_air_out", &cache.get_bind_group_layout(&self.out), &BindGroupEntries::single(to));
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor { label: Some("vegas_ray_air"), timestamp_writes: None });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &**shared, &[at]);
        pass.set_bind_group(1, &**lights, lights_at.as_slice());
        pass.set_bind_group(2, &**scene, &[]);
        pass.set_bind_group(3, &*out, &[]);
        pass.dispatch_workgroups(size.width.div_ceil(8), size.height.div_ceil(8), 1);
    }
}

pub struct VegasRayAirPlugin;

impl Plugin for VegasRayAirPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vegas_ray_air.wesl");
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app.add_systems(RenderStartup, init).add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn less_of_the_last_frame_stays_as_you_move() {
        let sixty = 1.0 / 60.0;
        assert!((keeps(0.0, sixty) - 0.9).abs() < 1e-4 && (keeps(3.0, sixty) - 0.7).abs() < 1e-4);
        // The same fade a second, whatever the frames.
        assert!((keeps(0.0, sixty * 2.0) - 0.81).abs() < 1e-4);
        assert!(!traced(), "nothing is there to be traced");
    }
}
