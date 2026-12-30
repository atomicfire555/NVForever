//! Vegas Shaders' ambient occlusion, bounce light, light in the air and reflections (UNOFFICIAL port; vegas_light.wesl, docs/
//! design/vegas-shaders.md) in place of NVForever's, each with its switch in the Vegas Shaders
//! menu alone: worked out at half size from the depth and the picture, smoothed, and laid on the
//! picture's linear light before the bloom and the tone mapping. Under Physical lighting only.
//! The light in the air reads the sun's (or the moon's) shadow maps along the view; the reflections
//! read the surfaces' own normals and roughness where the engine keeps them (surface_buffer.rs,
//! asked for at the start) and its live cube of the surroundings. Each keeps some of the last
//! frame's result. The light grid (vegas_grid.rs) goes before them. While one is on, NVForever's Ambient occlusion, Screen-space bounce light or Volumetric light rests
//! (vegas_overlap.rs).
use crate::fly::FlyCam;
use bevy::core_pipeline::core_3d::NvfSurfaceBuffer;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::diagnostic::FrameCount;
use bevy::pbr::{GpuLights, LightMeta, ShadowSamplers, ViewLightsUniformOffset, ViewShadowBindings};
use bevy::light::EnvironmentMapLight;
use bevy::platform::collections::HashMap;
use bevy::camera::CameraProjection;
use bevy::prelude::*;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::globals::{GlobalsBuffer, GlobalsUniform};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_2d_array, texture_depth_2d, texture_cube, texture_depth_2d_multisampled, uniform_buffer};
use bevy::render::render_resource::{
    AddressMode, BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d,
    FilterMode, FragmentState, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline, RenderPipelineDescriptor, Sampler,
    SamplerBindingType, SamplerDescriptor, ShaderStages, ShaderType, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::render_asset::RenderAssets;
use bevy::render::sync_world::RenderEntity;
use bevy::render::texture::{CachedTexture, FallbackImage, FallbackImageZero, GpuImage, TextureCache};
use bevy::render::view::ViewTarget;
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};
use crate::vegas_grid::Grid;
use crate::vegas_ray_mirror::What;
use fnv_world::sky::ColorType;
use nvf_assets::vegas_values::P;

const LIGHT: TextureFormat = TextureFormat::Rgba16Float;
const PASSES: [&[&str]; 16] = [
    &["GATHER"],
    &["BLUR", "ACROSS"],
    &["BLUR"],
    &["KEEP"],
    &["APPLY"],
    &["SHAFTS"],
    &["BLUR", "ACROSS", "SHAFTS"],
    &["BLUR", "SHAFTS"],
    &["KEEP", "SHAFTS"],
    &["SHAFTS", "APPLY"],
    &["MIRROR"],
    &["BLUR", "ACROSS", "MIRROR"],
    &["BLUR", "MIRROR"],
    &["KEEP", "MIRROR"],
    &["MIRROR", "APPLY"],
    &["CLOUDS"],
];
/// The first pass of each effect: the surfaces' light, the air's, the reflections'; and the
/// clouds' shade.
const SURFACES: usize = 0;
const AIR: usize = 5;
const MIRRORS: usize = 10;
const CLOUDS: usize = 15;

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
    pub blur: Vec4,
    pub kept: Vec4,
    pub before: Mat4,
    pub how: Vec4,
    pub day: Vec4,
    pub wide: Vec4,
    pub rays: Vec4,
    pub pools: Vec4,
    pub cube: Vec4,
    pub cube_turn: Vec4,
}

impl VegasLight {
    /// Whether an effect keeps its result for the next frame (0 the surfaces' light, 1 the
    /// reflections, 2 the air), so that there is one to keep from.
    fn keeps(&self, i: usize) -> bool {
        match i {
            0 => (if P::AmbientOn.on() { P::AmbientKeep.on() } else { P::BounceOn.on() && P::BounceKeep.on() }) && self.draws()[0],
            1 => P::MirrorKeep.v() > 0.0 && self.draws()[3],
            _ => P::ShaftsKeep.v() > 0.0 && self.draws()[1],
        }
    }

    /// Whether the occlusion or the bounce draws, whether the light in the air does, and the
    /// clouds' shade, and the reflections.
    fn draws(&self) -> [bool; 4] {
        [self.shade.x > 0.0 || self.bounce.x > 0.0 || (P::RoofOn.on() && self.day.w >= 0.0), self.sun_light.w > 0.001 && self.air.z > 0.0 && (self.air.x > 0.0 || self.air.y > 0.0), self.clouds.w > 0.001, self.rays.x > 0.0]
    }
}

/// How the reflections look for things (`Light::rays`, `pools`): everything's by the page
/// Reflections, else wet ground's by the page Rain and Wetness; none without either.
fn rays(wet: bool) -> Option<(Vec4, Vec4)> {
    if P::MirrorOn.on() {
        return Some((
            Vec4::new(P::MirrorFar.v(), P::MirrorSteps.v().max(4.0), P::MirrorSeen.v(), 16.0 * P::MirrorThick.v()),
            Vec4::new(1.0, P::MirrorRain.v(), 2.0, 1.0 / 12.0),
        ));
    }
    (P::PoolMirrorOn.on() && wet).then(|| {
        (
            Vec4::new(P::PoolMirrorFar.v(), P::PoolMirrorSteps.v().max(4.0), P::PoolMirrorSeen.v(), P::PoolMirrorThick.v()),
            Vec4::new(0.0, P::PoolMirrorMuch.v(), P::PoolMirrorRough.v(), P::PoolMirrorEdge.v().max(0.01)),
        )
    })
}

/// Whether the surfaces' normals and roughness are asked for at the start (surface_buffer.rs):
/// the reflections read them.
pub fn wants_surfaces() -> bool {
    (P::MirrorOn.on() && P::MirrorKnown.v() > 0.5) || P::PoolMirrorOn.on()
}

/// The occlusion's and the bounce's numbers (`Light::shade`, `bounce`, `ambient.w`): Ambient
/// Light's when it is on, else each page's own.
fn round_about(night: f32, indoors: bool) -> (Vec4, Vec4, f32) {
    // The ray-traced bounce light of this run lights the rooms already (vegas_overlap.rs).
    let traced = if indoors && crate::rt_settings::choice().any() { 0.0 } else { 1.0 };
    // What rays work out in their place (vegas_ray_mirror.rs `What::Round`).
    let rays = nvf_assets::authored::physical_pbr() && crate::vegas_rays::wanted();
    let much = |screen: f32| if rays && P::RayBounceOn.on() { P::RayBounceMuch.v() } else { screen };
    if P::AmbientOn.on() {
        let reach = P::AmbientReach.v();
        return (
            Vec4::new(reach, P::AmbientMuch.v(), P::AmbientLeast.v(), P::AmbientLuma.v()),
            Vec4::new(much(P::AmbientBounce.v() * 1.5 * traced), reach, P::AmbientFar.v(), 1.0),
            1.0,
        );
    }
    let at = |p: P| p.at(night, indoors);
    let shade = if P::OccludeOn.on() && at(P::OccludeHere) > 0.5 { Vec4::new(at(P::OccludeRange), at(P::OccludeMuch), at(P::OccludeLeast), at(P::OccludeLuma)) } else if rays && P::RayOpenOn.on() { Vec4::new(P::RayOpenFar.v(), 1.0, 0.0, 1.0) } else { Vec4::ZERO };
    let bounce = much(if P::BounceOn.on() { P::BounceMuch.v() * traced } else { 0.0 });
    (shade, Vec4::new(bounce, P::BounceReach.v(), P::BounceFar.v(), 0.0), P::BounceOff.v())
}

/// Whether any of them is on.
pub fn wanted() -> bool {
    (P::AmbientOn.on() || P::OccludeOn.on() || P::BounceOn.on() || P::ShaftsOn.on() || P::MirrorOn.on() || P::PoolMirrorOn.on() || P::RoofOn.on() || (P::CloudOn.on() && P::CloudShade.v() > 0.0)) && nvf_assets::authored::physical_pbr() || crate::vegas_rays::wanted()
}

/// The light in the air between the night's values and the day's (VolumetricLight.cpp).
fn air(day: f32) -> (Vec4, f32) {
    let mix = |night: P, by_day: P| night.v() + (by_day.v() - night.v()) * day;
    (
        Vec4::new(mix(P::ShaftsNightMuch, P::ShaftsMuch), mix(P::ShaftsNightDark, P::ShaftsDark), mix(P::ShaftsNightThick, P::ShaftsThick) * 0.001, mix(P::ShaftsNightFar, P::ShaftsFar)),
        mix(P::ShaftsNightPhase, P::ShaftsPhase),
    )
}

/// The wide look of the light in the air (`VolumetricLight.RT` Expanded): the air's numbers and
/// `Light::wide`. The night scales its density as it does the plain look's.
fn wide(plain: Vec4, clouds: bool) -> (Vec4, Vec4) {
    if !P::WideOn.on() && !(P::RayAirWide.on() && crate::vegas_ray_air::traced()) {
        return (plain, Vec4::ZERO);
    }
    let by_day = P::ShaftsThick.v() * 0.001;
    let scale = if by_day > 1.0e-9 { plain.z / by_day } else { 1.0 };
    let high = P::WideHigh.v();
    (
        Vec4::new(plain.x, plain.y, P::WideThick.v() * scale * 0.001, P::WideFar.v()),
        Vec4::new(if high > 0.0 { 1.0 / high } else { 0.0 }, P::WideGlow.v(), P::WideTight.v(), if clouds && P::WideClouds.on() { 1.0 } else { 0.0 }),
    )
}

/// How far apart each smoothing's samples lie, 1 at Vegas Shaders' own settings, and how deep a
/// gap it smooths across.
fn smoothing(at: impl Fn(P) -> f32) -> Vec4 {
    let surfaces = if P::AmbientOn.on() {
        P::AmbientBlur.v()
    } else if P::OccludeOn.on() {
        at(P::OccludeBlur) * 0.5
    } else {
        P::BounceBlur.v() / 1.5
    };
    let deep = if P::OccludeOn.on() && !P::AmbientOn.on() { at(P::OccludeDrop) / 8.0 } else { 1.0 };
    Vec4::new(surfaces, P::MirrorBlur.v() / 8.0, P::ShaftsBlur.v() * 0.25, deep)
}

/// What a camera saw last: its picture's place in clip space for a place relative to its eye, and
/// the eye.
#[derive(Default)]
struct Seen(Option<(u32, Mat4, Vec3)>);

impl Seen {
    /// From a place relative to this frame's eye to last frame's clip space, if there was one.
    fn step(&mut self, frame: u32, clip_from_eye: Mat4, eye: Vec3) -> Option<Mat4> {
        let old = self.0.filter(|(f, _, at)| f.wrapping_add(1) == frame && at.distance(eye) < 2000.0);
        self.0 = Some((frame, clip_from_eye, eye));
        old.map(|(_, clip, at)| clip * Mat4::from_translation(eye - at))
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn follow(
    mut commands: Commands,
    mut seen: Local<Seen>,
    frame: Option<Res<bevy::render::globals::VegasFrame>>,
    images: Res<Assets<Image>>,
    (frames, time): (Res<FrameCount>, Res<Time>),
    (sky, aside): (Option<Res<crate::sky::SkyState>>, Option<Res<crate::vegas_clouds::CloudsAside>>),
    under: Option<Res<crate::underwater::CameraSubmerged>>,
    suns: Query<(&GlobalTransform, &DirectionalLight), With<crate::sky::Sun>>,
    mut cams: Query<(Entity, &GlobalTransform, &Projection, Option<&mut VegasLight>, Option<&EnvironmentMapLight>, Option<&bevy::camera::Exposure>), With<FlyCam>>,
) {
    // No shade of clouds that are not there.
    let clouds_on = P::CloudOn.on() && !aside.is_some_and(|a| a.0);
    for (e, gt, projection, light, surroundings, exposure) in &mut cams {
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
        let indoors = sky.as_deref().is_some_and(|s| s.interior.is_some());
        let night = sky.as_deref().map_or(0.0, |s| 1.0 - fnv_world::sky::day_factor(&s.climate, s.hour));
        let (shade, bounce, off) = round_about(night, indoors);
        let at = |p: P| p.at(night, indoors);
        let wet = frame.as_deref().is_some_and(|f| f.wet.x > 0.0);
        let (rays, pools) = rays(wet).unwrap_or_default();
        let ambient_on = P::AmbientOn.on();
        let balanced = ambient_on && if indoors { P::AmbientRooms.on() } else { P::AmbientOut.on() };
        let kind = if ambient_on { 2.0 } else if P::OccludeTrue.on() { 1.0 } else { 0.0 };
        // Bevy's own way: a place before the eye has a negative z there.
        let clip_from_eye = p.get_clip_from_view() * Mat4::from_quat(rotation.inverse());
        let before = seen.step(frames.0, clip_from_eye, eye);
        // How far the picture's middle went, in cells of the original's grid of the air (16 pixels).
        let moved = before.map_or(0.0, |before| {
            let was = before * (rotation * Vec3::NEG_Z * 2000.0).extend(1.0);
            (was.truncate().truncate() / was.w.max(1.0e-3) * Vec2::new(60.0, 34.0)).length()
        });
        let air_keep = if crate::vegas_ray_air::traced() { crate::vegas_ray_air::keeps(moved, time.delta_secs()) } else { P::ShaftsKeep.v() };
        let keep = |on: bool, much: f32| if on && before.is_some() { much } else { 0.0 };
        // The engine's cube of the surroundings, as its own shading reads it.
        let cube = surroundings.and_then(|light| {
            let levels = images.get(&light.specular_map)?.texture_descriptor.mip_level_count;
            let exposure = exposure.map_or_else(|| bevy::camera::Exposure::default().exposure(), |e| e.exposure());
            Some((Vec4::new(light.intensity * exposure, levels.saturating_sub(1) as f32, 1.0, 0.0), Vec4::from(light.rotation.inverse())))
        });
        let (cube, cube_turn) = cube.unwrap_or((Vec4::ZERO, Vec4::W));
        let mut now = VegasLight {
            proj: Vec4::new(py / p.aspect_ratio.max(1e-3), py, p.near, (frames.0 % 1024) as f32),
            ambient: ambient.extend(off),
            shade,
            bounce,
            right: (rotation * Vec3::X).extend(eye.x),
            up: (rotation * Vec3::Y).extend(eye.y),
            back: (rotation * Vec3::Z).extend(eye.z),
            blur: smoothing(at),
            kept: Vec4::new(
                keep(if ambient_on { P::AmbientKeep.on() } else { P::BounceOn.on() && P::BounceKeep.on() }, 0.9),
                keep(true, P::MirrorKeep.v()),
                keep(true, air_keep),
                0.0,
            ),
            before: before.unwrap_or_default(),
            how: Vec4::new(at(P::OccludeBias), kind, 0.0, if balanced { 1.0 } else { 0.0 }),
            day: Vec4::new(0.0, 1.0, 0.0, -1.0),
            rays,
            pools,
            cube,
            cube_turn,
            ..default()
        };
        if let Some(sky) = sky.as_deref().filter(|s| s.interior.is_none()) {
            let linear = |t: ColorType| Vec3::from(sky.color_bytes(t).map(|b| (b / 255.0).clamp(0.0, 1.0).powf(2.2)));
            let (top, low) = match crate::vegas_sky::look(sky) {
                Some(look) => (look.shown(Vec3::Y), look.shown(Vec3::new(-look.sun_dir.z, 0.1, look.sun_dir.x).normalize_or(Vec3::X))),
                None => (linear(ColorType::SkyUpper) * ours, linear(ColorType::Horizon) * ours),
            };
            (now.sky_top, now.sky_low) = (top.extend(1.0), low.extend(0.0));
            if let Some((at, sun)) = suns.iter().next() {
                let way: Vec3 = at.back().into();
                let light = crate::vegas_sun::effects_light(sky) * ours * (way.y / 0.1).clamp(0.0, 1.0);
                now.day = way.extend(if sun.illuminance > 0.0 { light.dot(Vec3::new(0.2126, 0.7152, 0.0722)) } else { 0.0 });
            }
        }
        if let (true, Some(sky), Some((at, sun))) = (P::ShaftsOn.on(), sky.as_deref(), suns.iter().next()) {
            if sky.interior.is_none() && !under.as_ref().is_some_and(|u| u.0) && sun.shadow_maps_enabled {
                let day = fnv_world::sky::day_factor(&sky.climate, sky.hour);
                let (air, gathers) = air(day);
                let (air, look) = wide(air, clouds_on && P::CloudShade.v() > 0.0);
                now.wide = look;
                let way: Vec3 = at.back().into();
                let colour = crate::vegas_sun::effects_light(sky) * ours;
                let rain = if sky.weather.classification & 12 != 0 { P::ShaftsRain.v() } else { 1.0 };
                // Gone as the light sets.
                let fade = rain * (way.y / 0.1).clamp(0.0, 1.0);
                (now.air, now.sun, now.sun_light) = (air, way.extend(gathers), colour.extend(fade));
            }
        }
        if let (true, Some(sky), Some((at, _))) = (clouds_on, sky.as_deref(), suns.iter().next()) {
            if sky.interior.is_none() && !under.as_ref().is_some_and(|u| u.0) {
                let day = fnv_world::sky::day_factor(&sky.climate, sky.hour);
                let way: Vec3 = at.back().into();
                let high = ((way.y - 0.08) / 0.27).clamp(0.0, 1.0);
                now.clouds = way.extend(if P::CloudShadeReal.on() { 1.0 } else { P::CloudShade.v() } * (0.3 + 0.7 * day) * high * high * (3.0 - 2.0 * high));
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
pub(crate) struct LightPipelines {
    layouts: [BindGroupLayoutDescriptor; 2],
    sampler: Sampler,
    base: RenderPipelineDescriptor,
    lights: BindGroupLayoutDescriptor,
    clouds: BindGroupLayoutDescriptor,
    mirrors: BindGroupLayoutDescriptor,
    ids: HashMap<bool, [CachedRenderPipelineId; 16]>,
}

impl LightPipelines {
    /// The passes' first bind group's layout, their shader and its sampler, for the light grid's.
    pub(crate) fn shared(&self) -> (&[BindGroupLayoutDescriptor; 2], &RenderPipelineDescriptor, &Sampler) {
        (&self.layouts, &self.base, &self.sampler)
    }

    /// The reflections' second bind group's layout, for the traced ones'.
    pub(crate) fn mirrors(&self) -> &BindGroupLayoutDescriptor {
        &self.mirrors
    }

    /// The second bind group's of the light in the air.
    pub(crate) fn lights(&self) -> &BindGroupLayoutDescriptor {
        &self.lights
    }
}

#[derive(Component)]
pub(crate) struct LightView {
    pipelines: [CachedRenderPipelineId; 16],
    multi: bool,
    half: [CachedTexture; 2],
    /// What each effect keeps from frame to frame: last frame's, and this frame's to be.
    kept: [Option<[CachedTexture; 2]>; 3],
}

fn init_pipelines(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>, fullscreen: Res<FullscreenShader>) {
    let comparison = sampler(SamplerBindingType::Comparison);
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    let layout = |multi: bool| {
        let depth = if multi { texture_depth_2d_multisampled() } else { texture_depth_2d() };
        BindGroupLayoutDescriptor::new(
            "vegas_light_layout",
            // (The traced reflections read them in a compute pass.)
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT | ShaderStages::COMPUTE,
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
            ShaderStages::FRAGMENT | ShaderStages::COMPUTE,
            (uniform_buffer::<GpuLights>(true), texture_2d_array(TextureSampleType::Depth), comparison, picture()),
        ),
    );
    let clouds = BindGroupLayoutDescriptor::new("vegas_light_clouds_layout", &BindGroupLayoutEntries::single(ShaderStages::FRAGMENT, picture()));
    let mirrors = BindGroupLayoutDescriptor::new(
        "vegas_light_mirrors_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT | ShaderStages::COMPUTE,
            (picture(), picture(), texture_cube(TextureSampleType::Float { filterable: true }), picture(), picture(), uniform_buffer::<Grid>(false)),
        ),
    );
    commands.insert_resource(LightPipelines { layouts, sampler, base, lights, clouds, mirrors, ids: HashMap::default() });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn prepare(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    mut pipelines: ResMut<LightPipelines>,
    mut textures: ResMut<TextureCache>,
    frames: Res<FrameCount>,
    views: Query<(Entity, &ViewTarget, &Msaa, &VegasLight)>,
    stale: Query<Entity, (With<LightView>, Without<VegasLight>)>,
) {
    for e in &stale {
        commands.entity(e).remove::<LightView>();
    }
    for (entity, target, msaa, light) in &views {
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
                        ["MIRROR"] | ["MIRROR", "APPLY"] => d.layout.push(pipelines.mirrors.clone()),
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
        let small = if P::FullSize.on() { 1 } else { 2 };
        let mut half = |label| {
            textures.get(
                &device,
                TextureDescriptor {
                    label: Some(label),
                    size: Extent3d { width: full.width.div_ceil(small), height: full.height.div_ceil(small), depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: LIGHT,
                    // (The traced light in the air is written by a compute pass.)
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
                    view_formats: &[],
                },
            )
        };
        let pictures = ["vegas_light_a", "vegas_light_b"].map(&mut half);
        let labels = [["vegas_light_kept_a", "vegas_light_kept_b"], ["vegas_mirror_kept_a", "vegas_mirror_kept_b"], ["vegas_air_kept_a", "vegas_air_kept_b"]];
        let mut kept = [None, None, None];
        for (i, labels) in labels.into_iter().enumerate() {
            // (One frame turns to the next: this frame's of the last is last frame's now.)
            if light.keeps(i) {
                let [a, b] = labels.map(&mut half);
                kept[i] = Some(if frames.0 & 1 == 0 { [a, b] } else { [b, a] });
            }
        }
        commands.entity(entity).insert(LightView { pipelines: ids, multi, half: pictures, kept });
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn light_pass(
    view: ViewQuery<(
        &ViewTarget,
        &VegasLight,
        &DynamicUniformIndex<VegasLight>,
        &LightView,
        &ViewPrepassTextures,
        Option<&ViewShadowBindings>,
        Option<&ViewLightsUniformOffset>,
        Option<&NvfSurfaceBuffer>,
        Option<&crate::vegas_grid::GridView>,
        Option<&Surroundings>,
        Option<&crate::vegas_ray_mirror::RayMirrorView>,
    )>,
    (light_meta, samplers): (Res<LightMeta>, Option<Res<ShadowSamplers>>),
    (scene, traced, air_rays): (Option<Res<crate::vegas_rays::Scene>>, Option<Res<crate::vegas_ray_mirror::Pipelines>>, Option<Res<crate::vegas_ray_air::Pipelines>>),
    (clouds, images, (blank, black)): (Option<Res<crate::vegas_clouds::VegasCloudPictures>>, Res<RenderAssets<GpuImage>>, (Res<FallbackImage>, Res<FallbackImageZero>)),
    pipelines: Res<LightPipelines>,
    cache: Res<PipelineCache>,
    (uniforms, grid_uniform): (Res<ComponentUniforms<VegasLight>>, Res<crate::vegas_grid::GridUniform>),
    globals: Res<GlobalsBuffer>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, light, index, lv, prepass, shadows, offset, surfaces, grid, surroundings, rays) = view.into_inner();
    if target.main_texture_format() != LIGHT || crate::ssao::depth_multisampled(prepass) != Some(lv.multi) {
        return;
    }
    let ready = lv.pipelines.map(|id| cache.get_render_pipeline(id));
    if ready.iter().any(|p| p.is_none()) {
        return;
    }
    let ready = ready.map(|p| p.expect("asked just above"));
    let (Some(depth), Some(binding), Some(globals)) = (prepass.depth_only_view(), uniforms.uniforms().binding(), globals.buffer.binding()) else { return };
    let layout = cache.get_bind_group_layout(&pipelines.layouts[lv.multi as usize]);
    let shade = clouds.and_then(|c| images.get(&c.shade)).map(|i| &i.texture_view);
    // The sun's shadow maps, for the light in the air.
    let lights = match (shadows, offset, samplers.as_deref(), light_meta.view_gpu_lights.binding()) {
        (Some(shadows), Some(offset), Some(samplers), Some(lights)) => Some((
            device.create_bind_group(
                "vegas_light_lights_bind_group",
                &cache.get_bind_group_layout(&pipelines.lights),
                &BindGroupEntries::sequential((
                    lights,
                    &shadows.directional_light_depth_texture_view,
                    &samplers.directional_light_comparison_sampler,
                    shade.unwrap_or(&blank.d2.texture_view),
                )),
            ),
            Some(offset.offset),
        )),
        _ => None,
    };
    let shade = shade.map(|view| (device.create_bind_group("vegas_light_clouds_bind_group", &cache.get_bind_group_layout(&pipelines.clouds), &BindGroupEntries::single(view)), None));
    let draw = |ctx: &mut RenderContext, pipeline: &RenderPipeline, picture: &TextureView, gathered: &TextureView, to: &TextureView, with: Option<&(BindGroup, Option<u32>)>| {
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
    let [on_surfaces, air, clouds, mirrors] = light.draws();
    if let (true, Some(shade)) = (clouds, &shade) {
        let post = target.post_process_write();
        draw(&mut ctx, ready[CLOUDS], post.source, a, post.destination, Some(shade));
    }
    let shared = |device: &RenderDevice, picture: &TextureView, gathered: &TextureView| {
        device.create_bind_group("vegas_light_bind_group", &layout, &BindGroupEntries::sequential((picture, &pipelines.sampler, gathered, depth, globals.clone(), binding.clone())))
    };
    // An effect's five passes from `first`: worked out, smoothed twice, with last frame's, laid on.
    // (The first reads no gathered picture but the last frame's, for light that bounces again; the
    // other half-size one stands in where there is none.)
    let effect = |ctx: &mut RenderContext, first: usize, kept: &Option<[CachedTexture; 2]>, with: [Option<&(BindGroup, Option<u32>)>; 2]| {
        let post = target.post_process_write();
        let by_rays = (first == AIR).then(|| Some((air_rays.as_deref()?, scene.as_deref()?.group()?, with[0]?))).flatten();
        if let Some((rays, scene, lights, pipeline)) = by_rays.and_then(|(r, s, l)| Some((r, s, l, r.ready(&cache, lv.multi)?))) {
            rays.draw(pipeline, ctx.command_encoder(), &device, &cache, scene, (&shared(&device, post.source, b), index.index()), (&lights.0, lights.1), (a, lv.half[0].texture.size()));
        } else {
            draw(ctx, ready[first], post.source, kept.as_ref().map_or(b, |k| &k[0].default_view), a, with[0]);
        }
        draw(ctx, ready[first + 1], post.source, a, b, None);
        draw(ctx, ready[first + 2], post.source, b, a, None);
        let done = match kept {
            Some([old, new]) => {
                draw(ctx, ready[first + 3], a, &old.default_view, &new.default_view, None);
                &new.default_view
            }
            None => a,
        };
        draw(ctx, ready[first + 4], post.source, done, post.destination, with[1]);
    };
    let round_by_rays = rays.and_then(|r| r.of(What::Round)).is_some();
    // What the traced passes need beside the pictures: the scene and their own pipelines.
    let trace = |what: What| {
        let (rays, scene, own) = (rays?.of(what)?, scene.as_deref()?.group()?, traced.as_deref()?);
        Some((rays, scene, own, rays.ready(&cache)?))
    };
    let with = grid_uniform.0.binding().filter(|_| mirrors || round_by_rays).map(|uniform| {
        let black = &black.texture_view;
        let kept = surfaces.and_then(|s| Some((s.reader_view(0)?, s.reader_view(1)?)));
        let cube = surroundings.and_then(|s| images.get(s.0)).map_or(&blank.cube.texture_view, |i| &i.texture_view);
        let group = device.create_bind_group(
            "vegas_light_mirrors_bind_group",
            &cache.get_bind_group_layout(&pipelines.mirrors),
            &BindGroupEntries::sequential((
                kept.map_or(black, |k| k.0),
                kept.map_or(black, |k| k.1),
                cube,
                grid.map_or(black, |g| g.light()),
                grid.map_or(black, |g| g.colour()),
                uniform,
            )),
        );
        (group, None)
    });
    if on_surfaces {
        if let (Some((rays, scene, own, ready_rays)), Some(with)) = (trace(What::Round), &with) {
            let post = target.post_process_write();
            // What of the two is not traced comes from the screen as before.
            draw(&mut ctx, ready[SURFACES], post.source, lv.kept[0].as_ref().map_or(b, |k| &k[0].default_view), a, None);
            let done = rays.draw(ready_rays, ctx.command_encoder(), &device, &cache, own, scene, (&shared(&device, post.source, a), index.index()), &with.0, b);
            draw(&mut ctx, ready[SURFACES + 4], post.source, done, post.destination, None);
        } else {
            effect(&mut ctx, SURFACES, &lv.kept[0], [None, None]);
        }
    }
    if let (true, Some(with)) = (mirrors, &with) {
        if let Some((rays, scene, own, ready_rays)) = trace(What::Mirrors) {
            let post = target.post_process_write();
            let done = rays.draw(ready_rays, ctx.command_encoder(), &device, &cache, own, scene, (&shared(&device, post.source, b), index.index()), &with.0, a);
            draw(&mut ctx, ready[MIRRORS + 4], post.source, done, post.destination, Some(with));
        } else {
            effect(&mut ctx, MIRRORS, &lv.kept[1], [Some(with), Some(with)]);
        }
    }
    if air && lights.is_some() {
        effect(&mut ctx, AIR, &lv.kept[2], [lights.as_ref(), None]);
    }
}

/// The engine's cube of the surroundings on the world camera's view.
#[derive(Component)]
pub(crate) struct Surroundings(AssetId<Image>);

#[allow(clippy::type_complexity)]
fn extract_surroundings(mut commands: Commands, cams: Extract<Query<(RenderEntity, &EnvironmentMapLight), (With<FlyCam>, With<VegasLight>)>>) {
    for (e, light) in &cams {
        commands.entity(e).insert(Surroundings(light.specular_map.id()));
    }
}

pub struct VegasLightPlugin;

impl Plugin for VegasLightPlugin {
    fn build(&self, app: &mut App) {
        // (Kept as a library: the traced reflections read it too.)
        bevy::shader::load_shader_library!(app, "vegas_light.wesl");
        app.add_plugins((crate::vegas_grid::VegasGridPlugin, crate::vegas_rays::VegasRaysPlugin, crate::vegas_ray_air::VegasRayAirPlugin));
        app.add_plugins((ExtractComponentPlugin::<VegasLight>::default(), UniformComponentPlugin::<VegasLight>::default())).add_systems(PostUpdate, follow);
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .add_systems(RenderStartup, init_pipelines)
            .add_systems(ExtractSchedule, extract_surroundings)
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
