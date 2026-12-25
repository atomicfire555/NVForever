//! Vegas Shaders' ambient occlusion, bounce light, light in the air and reflections (UNOFFICIAL port; vegas_light.wesl, docs/
//! design/vegas-shaders.md) in place of NVForever's, each with its switch in the Vegas Shaders
//! menu alone: worked out at half size from the depth and the picture, smoothed, and laid on the
//! picture's linear light before the bloom and the tone mapping. Under Physical lighting only.
//! The light in the air reads the sun's (or the moon's) shadow maps along the view. While one is
//! on, NVForever's Ambient occlusion, Screen-space bounce light or Volumetric light rests
//! (vegas_overlap.rs).
use crate::fly::FlyCam;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::diagnostic::FrameCount;
use bevy::pbr::{GpuLights, LightMeta, ShadowSamplers, ViewLightsUniformOffset, ViewShadowBindings};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::globals::{GlobalsBuffer, GlobalsUniform};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_2d_array, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer};
use bevy::render::render_resource::{
    AddressMode, BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d,
    FilterMode, FragmentState, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, Sampler,
    SamplerBindingType, SamplerDescriptor, ShaderStages, ShaderType, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::render_asset::RenderAssets;
use bevy::render::texture::{CachedTexture, GpuImage, TextureCache};
use bevy::render::view::ViewTarget;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use fnv_world::sky::ColorType;
use nvf_assets::vegas_values::P;

const LIGHT: TextureFormat = TextureFormat::Rgba16Float;
const PASSES: [&[&str]; 9] = [&["GATHER"], &["BLUR", "ACROSS"], &["BLUR"], &["APPLY"], &["SHAFTS"], &["SHAFTS", "APPLY"], &["CLOUDS"], &["MIRROR"], &["MIRROR", "APPLY"]];

/// The passes' values on a camera (vegas_light.wesl `Light`).
#[derive(Component, ExtractComponent, Clone, Copy, Default, Debug, ShaderType)]
#[extract_app(bevy::render::RenderApp)]
pub struct VegasLight {
    pub proj: Vec4,
    pub ambient: Vec4,
    pub shade: Vec4,
    pub bounce: Vec4,
    pub air: Vec4,
    pub sun: Vec4,
    pub sun_light: Vec4,
    pub right: Vec4,
    pub up: Vec4,
    pub back: Vec4,
    pub clouds: Vec4,
    pub sky_top: Vec4,
    pub sky_low: Vec4,
}

impl VegasLight {
    /// Whether the occlusion or the bounce draws, whether the light in the air does, and the
    /// clouds' shade, and the reflections.
    fn draws(&self) -> [bool; 4] {
        [self.shade.x > 0.0 || self.bounce.x > 0.0, self.sun_light.w > 0.001 && self.air.z > 0.0 && (self.air.x > 0.0 || self.air.y > 0.0), self.clouds.w > 0.001, P::MirrorOn.on()]
    }
}

/// The occlusion's and the bounce's numbers (`Light::shade`, `bounce`, `ambient.w`): Ambient
/// Light's when it is on, else each page's own.
fn round_about(night: f32, indoors: bool) -> (Vec4, Vec4, f32) {
    // The ray-traced bounce light of this run lights the rooms already (vegas_overlap.rs).
    let traced = if indoors && crate::rt_settings::choice().any() { 0.0 } else { 1.0 };
    if P::AmbientOn.on() {
        let reach = P::AmbientReach.v();
        return (
            Vec4::new(reach, P::AmbientMuch.v(), P::AmbientLeast.v(), P::AmbientLuma.v()),
            Vec4::new(P::AmbientBounce.v() * 1.5 * traced, reach, P::AmbientFar.v(), 1.0),
            1.0,
        );
    }
    let at = |p: P| p.at(night, indoors);
    let shade = if P::OccludeOn.on() { Vec4::new(at(P::OccludeRange), at(P::OccludeMuch), at(P::OccludeLeast), at(P::OccludeLuma)) } else { Vec4::ZERO };
    let bounce = if P::BounceOn.on() { P::BounceMuch.v() * traced } else { 0.0 };
    (shade, Vec4::new(bounce, P::BounceReach.v(), P::BounceFar.v(), 0.0), P::BounceOff.v())
}

/// Whether any of them is on.
pub fn wanted() -> bool {
    (P::AmbientOn.on() || P::OccludeOn.on() || P::BounceOn.on() || P::ShaftsOn.on() || P::MirrorOn.on() || (P::CloudOn.on() && P::CloudShade.v() > 0.0)) && nvf_assets::authored::physical_pbr()
}

/// The light in the air between the night's values and the day's (VolumetricLight.cpp).
fn air(day: f32) -> (Vec4, f32) {
    let mix = |night: P, by_day: P| night.v() + (by_day.v() - night.v()) * day;
    (
        Vec4::new(mix(P::ShaftsNightMuch, P::ShaftsMuch), mix(P::ShaftsNightDark, P::ShaftsDark), mix(P::ShaftsNightThick, P::ShaftsThick) * 0.001, mix(P::ShaftsNightFar, P::ShaftsFar)),
        mix(P::ShaftsNightPhase, P::ShaftsPhase),
    )
}

#[allow(clippy::type_complexity)]
fn follow(
    mut commands: Commands,
    frames: Res<FrameCount>,
    sky: Option<Res<crate::sky::SkyState>>,
    under: Option<Res<crate::underwater::CameraSubmerged>>,
    suns: Query<(&GlobalTransform, &DirectionalLight), With<crate::sky::Sun>>,
    mut cams: Query<(Entity, &GlobalTransform, &Projection, Option<&mut VegasLight>), With<FlyCam>>,
) {
    for (e, gt, projection, light) in &mut cams {
        let Projection::Perspective(p) = projection else { continue };
        if !wanted() {
            if light.is_some() {
                commands.entity(e).remove::<VegasLight>();
            }
            continue;
        }
        let py = 1.0 / (p.fov * 0.5).tan().max(1e-4);
        let ours = sky.as_deref().map_or(1.0, crate::vegas_level::ours);
        let ambient = ours * sky.as_deref().map_or(Vec3::ZERO, |s| {
            let c = s.interior.as_ref().map_or_else(|| s.color_bytes(ColorType::Ambient), |cell| cell.ambient.map(f32::from));
            Vec3::from(c.map(|b| (b / 255.0).clamp(0.0, 1.0).powf(2.2)))
        });
        let rotation = gt.compute_transform().rotation;
        let eye = gt.translation();
        let (shade, bounce, off) = round_about(0.0, sky.as_deref().is_some_and(|s| s.interior.is_some()));
        let mut now = VegasLight {
            proj: Vec4::new(py / p.aspect_ratio.max(1e-3), py, p.near, (frames.0 % 1024) as f32),
            ambient: ambient.extend(off),
            shade,
            bounce,
            right: (rotation * Vec3::X).extend(eye.x),
            up: (rotation * Vec3::Y).extend(eye.y),
            back: (rotation * Vec3::Z).extend(eye.z),
            ..default()
        };
        if let Some(sky) = sky.as_deref().filter(|s| s.interior.is_none()) {
            let linear = |t: ColorType| Vec3::from(sky.color_bytes(t).map(|b| (b / 255.0).clamp(0.0, 1.0).powf(2.2)));
            let (top, low) = match crate::vegas_sky::look(sky) {
                Some(look) => (look.shown(Vec3::Y), look.shown(Vec3::new(-look.sun_dir.z, 0.1, look.sun_dir.x).normalize_or(Vec3::X))),
                None => (linear(ColorType::SkyUpper) * ours, linear(ColorType::Horizon) * ours),
            };
            (now.sky_top, now.sky_low) = (top.extend(1.0), low.extend(0.0));
        }
        if let (true, Some(sky), Some((at, sun))) = (P::ShaftsOn.on(), sky.as_deref(), suns.iter().next()) {
            if sky.interior.is_none() && !under.as_ref().is_some_and(|u| u.0) && sun.shadow_maps_enabled {
                let day = fnv_world::sky::day_factor(&sky.climate, sky.hour);
                let (air, gathers) = air(day);
                let way: Vec3 = at.back().into();
                let colour = Vec3::from(sky.color_bytes(ColorType::Sunlight).map(|b| (b / 255.0).clamp(0.0, 1.0).powf(2.2))) * ours;
                let rain = if sky.weather.classification & 12 != 0 { P::ShaftsRain.v() } else { 1.0 };
                // Gone as the light sets.
                let fade = rain * (way.y / 0.1).clamp(0.0, 1.0);
                (now.air, now.sun, now.sun_light) = (air, way.extend(gathers), colour.extend(fade));
            }
        }
        if let (true, Some(sky), Some((at, _))) = (P::CloudOn.on(), sky.as_deref(), suns.iter().next()) {
            if sky.interior.is_none() && !under.as_ref().is_some_and(|u| u.0) {
                let day = fnv_world::sky::day_factor(&sky.climate, sky.hour);
                let way: Vec3 = at.back().into();
                let high = ((way.y - 0.08) / 0.27).clamp(0.0, 1.0);
                now.clouds = way.extend(P::CloudShade.v() * (0.3 + 0.7 * day) * high * high * (3.0 - 2.0 * high));
            }
        }
        match light {
            Some(mut l) => *l = now,
            None => {
                commands.entity(e).insert(now);
            }
        }
    }
}

#[derive(Resource)]
struct LightPipelines {
    layouts: [BindGroupLayoutDescriptor; 2],
    sampler: Sampler,
    base: RenderPipelineDescriptor,
    lights: BindGroupLayoutDescriptor,
    clouds: BindGroupLayoutDescriptor,
    ids: HashMap<bool, [CachedRenderPipelineId; 9]>,
}

#[derive(Component)]
struct LightView {
    pipelines: [CachedRenderPipelineId; 9],
    multi: bool,
    half: [CachedTexture; 2],
}

fn init_pipelines(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>, fullscreen: Res<FullscreenShader>) {
    let comparison = sampler(SamplerBindingType::Comparison);
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    let layout = |multi: bool| {
        let depth = if multi { texture_depth_2d_multisampled() } else { texture_depth_2d() };
        BindGroupLayoutDescriptor::new(
            "vegas_light_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (picture(), sampler(SamplerBindingType::Filtering), picture(), depth, uniform_buffer::<GlobalsUniform>(false), uniform_buffer::<VegasLight>(true)),
            ),
        )
    };
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        ..default()
    });
    let layouts = [layout(false), layout(true)];
    let base = RenderPipelineDescriptor {
        label: Some("vegas_light_pipeline".into()),
        layout: vec![layouts[0].clone()],
        vertex: fullscreen.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: assets.load("embedded://nvforever/vegas_light.wesl"),
            entry_point: Some("light_pass".into()),
            shader_defs: vec!["NVF_VEGAS_FRAME".into()],
            targets: vec![Some(ColorTargetState { format: LIGHT, blend: None, write_mask: ColorWrites::ALL })],
            ..default()
        }),
        ..default()
    };
    let lights = BindGroupLayoutDescriptor::new(
        "vegas_light_lights_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (uniform_buffer::<GpuLights>(true), texture_2d_array(TextureSampleType::Depth), comparison),
        ),
    );
    let clouds = BindGroupLayoutDescriptor::new("vegas_light_clouds_layout", &BindGroupLayoutEntries::single(ShaderStages::FRAGMENT, picture()));
    commands.insert_resource(LightPipelines { layouts, sampler, base, lights, clouds, ids: HashMap::default() });
}

#[allow(clippy::type_complexity)]
fn prepare(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    mut pipelines: ResMut<LightPipelines>,
    mut textures: ResMut<TextureCache>,
    views: Query<(Entity, &ViewTarget, &Msaa), With<VegasLight>>,
    stale: Query<Entity, (With<LightView>, Without<VegasLight>)>,
) {
    for e in &stale {
        commands.entity(e).remove::<LightView>();
    }
    for (entity, target, msaa) in &views {
        let multi = msaa.samples() > 1;
        let ids = match pipelines.ids.get(&multi) {
            Some(ids) => *ids,
            None => {
                let ids = PASSES.map(|defs| {
                    let mut d = pipelines.base.clone();
                    d.layout = vec![pipelines.layouts[multi as usize].clone()];
                    match defs {
                        ["SHAFTS"] => d.layout.push(pipelines.lights.clone()),
                        ["CLOUDS"] => d.layout.push(pipelines.clouds.clone()),
                        _ => {}
                    }
                    if let Some(f) = d.fragment.as_mut() {
                        f.shader_defs.extend(defs.iter().map(|d| (*d).into()));
                        if multi {
                            f.shader_defs.push("MULTISAMPLED".into());
                        }
                    }
                    cache.queue_render_pipeline(d)
                });
                pipelines.ids.insert(multi, ids);
                ids
            }
        };
        let full = target.main_texture_other().size();
        let half = ["vegas_light_a", "vegas_light_b"].map(|label| {
            textures.get(
                &device,
                TextureDescriptor {
                    label: Some(label),
                    size: Extent3d { width: full.width.div_ceil(2), height: full.height.div_ceil(2), depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: LIGHT,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
            )
        });
        commands.entity(entity).insert(LightView { pipelines: ids, multi, half });
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn light_pass(
    view: ViewQuery<(&ViewTarget, &VegasLight, &DynamicUniformIndex<VegasLight>, &LightView, &ViewPrepassTextures, Option<&ViewShadowBindings>, Option<&ViewLightsUniformOffset>)>,
    (light_meta, samplers): (Res<LightMeta>, Option<Res<ShadowSamplers>>),
    (clouds, images): (Option<Res<crate::vegas_clouds::VegasCloudPictures>>, Res<RenderAssets<GpuImage>>),
    pipelines: Res<LightPipelines>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<VegasLight>>,
    globals: Res<GlobalsBuffer>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, light, index, lv, prepass, shadows, offset) = view.into_inner();
    if target.main_texture_format() != LIGHT || crate::ssao::depth_multisampled(prepass) != Some(lv.multi) {
        return;
    }
    let ready = lv.pipelines.map(|id| cache.get_render_pipeline(id));
    let [Some(gather), Some(across), Some(down), Some(apply), Some(shafts), Some(shafts_apply), Some(cloud_shade), Some(mirror), Some(mirror_apply)] = ready else { return };
    let (Some(depth), Some(binding), Some(globals)) = (prepass.depth_only_view(), uniforms.uniforms().binding(), globals.buffer.binding()) else { return };
    let layout = cache.get_bind_group_layout(&pipelines.layouts[lv.multi as usize]);
    // The sun's shadow maps, for the light in the air.
    let lights = match (shadows, offset, samplers.as_deref(), light_meta.view_gpu_lights.binding()) {
        (Some(shadows), Some(offset), Some(samplers), Some(lights)) => Some((
            device.create_bind_group(
                "vegas_light_lights_bind_group",
                &cache.get_bind_group_layout(&pipelines.lights),
                &BindGroupEntries::sequential((lights, &shadows.directional_light_depth_texture_view, &samplers.directional_light_comparison_sampler)),
            ),
            Some(offset.offset),
        )),
        _ => None,
    };
    let shade = clouds.and_then(|c| images.get(&c.shade)).map(|i| {
        (device.create_bind_group("vegas_light_clouds_bind_group", &cache.get_bind_group_layout(&pipelines.clouds), &BindGroupEntries::single(&i.texture_view)), None)
    });
    let mut draw = |pipeline, picture: &TextureView, gathered: &TextureView, to: &TextureView, with: Option<&(BindGroup, Option<u32>)>| {
        let group = device.create_bind_group("vegas_light_bind_group", &layout, &BindGroupEntries::sequential((picture, &pipelines.sampler, gathered, depth, globals.clone(), binding.clone())));
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("vegas_light_pass"),
            color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations::default() })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[index.index()]);
        if let Some((group, offset)) = with {
            pass.set_bind_group(1, group, offset.as_slice());
        }
        pass.draw(0..3, 0..1);
    };
    let [a, b] = [&lv.half[0].default_view, &lv.half[1].default_view];
    // (The first pass of each reads no gathered picture: the other one stands in.)
    let [surfaces, air, clouds, mirrors] = light.draws();
    if let (true, Some(shade)) = (clouds, &shade) {
        let post = target.post_process_write();
        draw(cloud_shade, post.source, a, post.destination, Some(shade));
    }
    if surfaces {
        let post = target.post_process_write();
        draw(gather, post.source, b, a, None);
        draw(across, post.source, a, b, None);
        draw(down, post.source, b, a, None);
        draw(apply, post.source, a, post.destination, None);
    }
    if mirrors {
        let post = target.post_process_write();
        draw(mirror, post.source, b, a, None);
        draw(across, post.source, a, b, None);
        draw(down, post.source, b, a, None);
        draw(mirror_apply, post.source, a, post.destination, None);
    }
    if air && lights.is_some() {
        let post = target.post_process_write();
        draw(shafts, post.source, b, a, lights.as_ref());
        draw(across, post.source, a, b, None);
        draw(down, post.source, b, a, None);
        draw(shafts_apply, post.source, a, post.destination, None);
    }
}

pub struct VegasLightPlugin;

impl Plugin for VegasLightPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vegas_light.wesl");
        app.add_plugins((ExtractComponentPlugin::<VegasLight>::default(), UniformComponentPlugin::<VegasLight>::default())).add_systems(PostUpdate, follow);
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .add_systems(RenderStartup, init_pipelines)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(Core3d, light_pass.in_set(Core3dSystems::PostProcess).before(bevy::post_process::bloom::bloom).before(bevy::core_pipeline::tonemapping::tonemapping));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_air_blends_between_the_night_and_the_day() {
        let (day, gathers) = air(1.0);
        assert!(day.xyw() == Vec3::new(0.3, 0.4, 5000.0) && (day.z - 9.63391e-7).abs() < 1e-10 && gathers == 0.5);
        assert_eq!(air(0.0).0.x, 0.09);
        assert_eq!(round_about(0.0, false), (Vec4::ZERO, Vec4::new(0.0, 150.0, 6000.0, 0.0), 1.0));
        assert!(!wanted() && VegasLight::default().draws() == [false; 4], "nothing is on to start with");
    }
}
