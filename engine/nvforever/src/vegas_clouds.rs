//! Vegas Shaders' volumetric clouds (UNOFFICIAL port; vegas_clouds.wesl, docs/design/vegas-
//! shaders.md) in place of the engine's own clouds, with their switch in the Vegas Shaders menu
//! alone: a layer of cloud marched into a small picture that is kept from frame to frame, laid
//! on the sky by its dome drawn in a little ([`CloudShow`]), and a picture from above of the shade it
//! throws, which vegas_light.rs lays on the ground. How much of the sky they fill follows the
//! weather's class (pleasant, cloudy, rainy, snow), eased as the weather turns; the wind carries
//! them, by the game's clock too when you wait or sleep. The engine's flat layers, volumetric
//! clouds and cloud shadows rest meanwhile (`Graphics::volume`, `flat_shade`).
//!
//! The four noise pictures are Vegas Shaders' own (its tools/cloud_noise.cpp; assets/vegas).
use crate::fly::FlyCam;
use crate::sky::{CloudLayer, SkyState};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::diagnostic::FrameCount;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::math::DVec3;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::prelude::*;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::globals::{GlobalsBuffer, GlobalsUniform};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_3d, uniform_buffer};
use bevy::render::render_resource::{
    AddressMode, AsBindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d,
    FilterMode, FragmentState, MipmapFilterMode, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, Sampler,
    SamplerBindingType, SamplerDescriptor, ShaderStages, ShaderType, SpecializedMeshPipelineError, TextureDataOrder, TextureDimension, TextureFormat,
    TextureSampleType, TextureUsages, TextureView,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::GpuImage;
use bevy::render::{RenderApp, RenderStartup};
use bevy::shader::ShaderRef;
use fnv_world::sky::{day_factor, ColorType, Weather};
use bevy::platform::collections::HashMap;
use bevy::tasks::{futures::check_ready, Task};
use nvf_assets::vegas_values::P;
use nvf_assets::GameData;

const LIGHT: TextureFormat = TextureFormat::Rgba16Float;
const METRES: f32 = 1.0 / 70.0;
/// Seconds over which the clouds follow a change of weather.
const EASE: f32 = 20.0;

/// The passes' values on a camera (vegas_clouds.wesl `Clouds`, the same fields in order).
#[derive(Component, ExtractComponent, Clone, Copy, Default, Debug, ShaderType)]
#[extract_app(bevy::render::RenderApp)]
pub struct VegasClouds {
    pub proj: Vec4,
    pub right: Vec4,
    pub up: Vec4,
    pub back: Vec4,
    pub was_right: Vec4,
    pub was_up: Vec4,
    pub was_back: Vec4,
    pub eye: Vec4,
    pub sun: Vec4,
    pub sun_light: Vec4,
    pub top: Vec4,
    pub low: Vec4,
    pub wind: Vec4,
    pub tint: Vec4,
    pub turn: Vec4,
    pub tower: Vec4,
}

/// The pictures: the noise's four, this frame's march, the kept one, the next, and the shade.
#[derive(Resource, ExtractResource, Clone)]
#[extract_app(bevy::render::RenderApp)]
pub struct VegasCloudPictures {
    noise: [Handle<Image>; 4],
    fresh: Handle<Image>,
    kept: Handle<Image>,
    next: Handle<Image>,
    pub shade: Handle<Image>,
    size: UVec2,
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct Show {
    sun: Vec4,
    look: Vec4,
    right: Vec4,
    up: Vec4,
    back: Vec4,
}

/// The clouds on the sky (vegas_clouds_show.wesl).
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct CloudShow {
    #[texture(0)]
    #[sampler(1)]
    clouds: Handle<Image>,
    #[uniform(2)]
    show: Show,
}

impl Material for CloudShow {
    fn fragment_shader() -> ShaderRef {
        "embedded://nvforever/vegas_clouds_show.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// After the sky's own parts and before everything else that is see-through.
    fn depth_bias(&self) -> f32 {
        crate::sky::SKY_SORT_BIAS + 20.0
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// What the clouds are shown on, and the sky dome it was made from.
#[derive(Component)]
struct CloudSphere(AssetId<Mesh>);

/// Where they are shown: the sky's own dome drawn in ([`crate::sky::CLOUD_INSET`]), whatever its form. The game's
/// is half as high as it is wide: a round sphere stood out through its top, and there were no clouds overhead.
fn shown_at(dome: &Transform, eye: Vec3) -> Transform {
    Transform { translation: eye, rotation: dome.rotation, scale: dome.scale * crate::sky::CLOUD_INSET }
}

/// How many pixels a side the shade they throw has.
fn shade_side() -> u32 {
    (P::CloudShadeSide.v() as u32).clamp(128, 2048).next_power_of_two()
}

/// Whether the clouds are on.
pub fn wanted() -> bool {
    P::CloudOn.on()
}

/// Whether these clouds leave the sky to the weather's own now (The Frontier's, frontier_weather.rs).
#[derive(Resource, Debug, Default, PartialEq, Eq)]
pub struct CloudsAside(pub bool);

/// Whether the game's flat clouds are off the picture for these.
fn in_their_place(on: bool, flat_off: bool, aside: &CloudsAside) -> bool {
    on && flat_off && !aside.0
}

/// Seen by every pass that asks whether these clouds are there ([`CloudsAside`]).
fn leave_the_sky(mut aside: ResMut<CloudsAside>, sky: Option<Res<SkyState>>, frontier: Option<Res<crate::frontier_weather::FrontierWeather>>) {
    let now = sky.zip(frontier).is_some_and(|(sky, f)| f.keeps_its_clouds(&sky));
    if aside.0 != now {
        info!("Vegas Shaders' clouds: {}", if now { "the sky is The Frontier's own" } else { "no longer set aside for The Frontier's own" });
        aside.0 = now;
    }
}

/// How a weather looks: how much of the sky is cloud, how rainy, and flat (below 0) or heaped: by
/// its class, and by how much of the sky its own flat clouds fill where that is known (`WeatherLook`).
/// Rain and snow never get less than their class has.
fn look_of(w: &Weather, fill: Option<f32>) -> Vec3 {
    let look = match w.classification {
        c if c & 8 != 0 => Vec3::new(P::CloudSnowy.v(), 1.0, -0.4),
        c if c & 4 != 0 => Vec3::new(P::CloudRainy.v(), 1.0, -0.4),
        c if c & 2 != 0 => Vec3::new(P::CloudCloudy.v(), 0.0, 0.0),
        _ => Vec3::new(P::CloudFair.v(), 0.0, 0.2),
    };
    let Some(fill) = fill else { return look };
    let along = |points: &[(f32, f32)]| {
        points.windows(2).find(|w| fill <= w[1].0).map_or(points[points.len() - 1].1, |w| w[0].1 + (w[1].1 - w[0].1) * ((fill - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0))
    };
    let fair = P::CloudFair.v();
    let mut shown = Vec3::new(along(&[(0.0, fair * 0.5), (0.13, fair), (0.5, P::CloudCloudy.v()), (0.85, P::CloudRainy.v())]), look.y, along(&[(0.13, 0.2), (0.5, 0.0), (0.85, -0.4)]));
    if look.y > 0.0 {
        (shown.x, shown.z) = (shown.x.max(look.x), shown.z.min(look.z));
    }
    look.lerp(shown, P::CloudOwnMaps.v())
}

/// How much of the sky each weather's own flat clouds fill, as their textures say (`LearnWeatherFill`):
/// read once, off the main thread.
#[derive(Default)]
struct Fills {
    known: HashMap<u32, Option<f32>>,
    reading: Option<(u32, Task<Option<f32>>)>,
}

impl Fills {
    fn of(&mut self, w: &Weather, data: Option<&GameData>) -> Option<f32> {
        if P::CloudOwnMaps.v() <= 0.0 {
            return None;
        }
        if let Some(fill) = self.known.get(&w.form_id) {
            return *fill;
        }
        if let Some((id, task)) = &mut self.reading {
            let (id, fill) = (*id, check_ready(task)?);
            self.known.insert(id, fill);
            self.reading = None;
            return if id == w.form_id { fill } else { None };
        }
        let data = data?.clone();
        let paths: Vec<String> = w.cloud_textures.iter().flatten().cloned().collect();
        let task = nvf_assets::read_pool::read_pool().spawn(async move { stacked(paths.iter().map(|p| cloudy(&data, p))) });
        self.reading = Some((w.form_id, task));
        None
    }
}

/// How much of one layer is cloud: its texture's mean alpha; none without an alpha to read.
fn cloudy(data: &GameData, path: &str) -> Option<f32> {
    if path.replace('/', "\\").to_ascii_lowercase().ends_with("sky\\alpha.dds") {
        return Some(0.0);
    }
    let bytes = data.read(&nvf_assets::texture::resolved_path(path, |q| data.vfs.exists(q)))?;
    let dds = fnv_dds::Dds::parse(&bytes).ok()?;
    if dds.format == fnv_dds::Format::Dxt1 {
        return None;
    }
    let map = nvf_assets::texture::alpha_map_of(&dds)?;
    Some((map.alpha.iter().map(|&a| u64::from(a)).sum::<u64>() as f64 / (map.alpha.len().max(1) as f64 * 255.0)) as f32)
}

/// Layers one over the other; none when those that can be read are empty and some cannot.
fn stacked(layers: impl Iterator<Item = Option<f32>>) -> Option<f32> {
    let (mut clear, mut dumb) = (1.0, false);
    for layer in layers {
        match layer {
            Some(a) => clear *= 1.0 - a.clamp(0.0, 1.0),
            None => dumb = true,
        }
    }
    let fill = 1.0 - clear;
    (!dumb || fill > 0.0).then_some(fill)
}

/// Real seconds the clock jumped by between two hours of the day (waiting, sleeping): none for
/// its own steps. A game day is 48 minutes (the time scale of 30).
fn jumped(from: f32, to: f32) -> f32 {
    let hours = (to - from).rem_euclid(24.0);
    if (0.25..23.75).contains(&hours) { hours * 3600.0 / 30.0 } else { 0.0 }
}

fn noise(images: &mut Assets<Image>) -> [Handle<Image>; 4] {
    let mut make = |bytes: &[u8], size: [u32; 3], mips: u32, dimension, format| {
        let mut img = Image::new_uninit(Extent3d { width: size[0], height: size[1], depth_or_array_layers: size[2] }, dimension, format, RenderAssetUsages::RENDER_WORLD);
        img.texture_descriptor.mip_level_count = mips;
        img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        img.data_order = TextureDataOrder::MipMajor;
        img.data = Some(bytes.to_vec());
        images.add(img)
    };
    use TextureDimension::{D2, D3};
    use TextureFormat::{R8Unorm, Rgba8Unorm};
    [
        make(include_bytes!("../assets/vegas/cloud_weather.bin"), [512, 512, 1], 10, D2, Rgba8Unorm),
        make(include_bytes!("../assets/vegas/cloud_shape.bin"), [128; 3], 8, D3, R8Unorm),
        make(include_bytes!("../assets/vegas/cloud_detail.bin"), [32; 3], 6, D3, R8Unorm),
        make(include_bytes!("../assets/vegas/cloud_noise.bin"), [64; 3], 7, D3, Rgba8Unorm),
    ]
}

fn pictures(images: &mut Assets<Image>, size: UVec2, noise: [Handle<Image>; 4]) -> VegasCloudPictures {
    let mut make = |size: UVec2| {
        let mut img = Image::new_uninit(Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 }, TextureDimension::D2, LIGHT, RenderAssetUsages::RENDER_WORLD);
        img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC | TextureUsages::COPY_DST;
        images.add(img)
    };
    VegasCloudPictures { noise, fresh: make(size / 2), kept: make(size), next: make(size), shade: make(UVec2::splat(shade_side())), size }
}

/// The kept picture's size for a view of `view` pixels: half each way, at most 1920 across.
fn kept_size(view: UVec2) -> UVec2 {
    let kind = P::CloudPixels.v() as usize;
    let share = if kind == 0 && P::CloudHalf.on() { 1.0 } else { [0.5, 1.0, 2.0, 3.0, 4.0, 6.0][kind.min(5)] };
    let half = view.as_vec2() * share;
    let shrink = ([1920.0, 3840.0, 7680.0][kind.min(2)] / half.x.max(1.0)).min(1.0);
    // Even, so that each march pixel stands for four.
    (half * shrink / 2.0).as_uvec2().max(UVec2::ONE) * 2
}

#[derive(Default)]
struct Follow {
    look: Option<Vec3>,
    /// Metres the wind has carried them, z how far their shapes have changed.
    wind: DVec3,
    hour: f32,
    was: Option<(Mat3, Vec2)>,
    frame: u32,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn follow(
    mut commands: Commands,
    (time, frames): (Res<Time<Virtual>>, Res<FrameCount>),
    sky: Option<Res<SkyState>>,
    under: Option<Res<crate::underwater::CameraSubmerged>>,
    curve: (Option<Res<crate::tone_presets::TonePresets>>, Option<Res<nvf_play::creator::CreatorMenu>>),
    suns: Query<&GlobalTransform, (With<crate::sky::Sun>, With<DirectionalLight>)>,
    mut cams: Query<(Entity, &GlobalTransform, &Projection, &Camera, Option<&mut VegasClouds>), With<FlyCam>>,
    (spheres, dome): (Query<(Entity, &MeshMaterial3d<CloudShow>, &Transform, &CloudSphere)>, Query<(&Mesh3d, &Transform), (With<crate::sky::SkyDome>, Without<CloudSphere>)>),
    made: Option<Res<VegasCloudPictures>>,
    (mut images, mut meshes, mut materials): (ResMut<Assets<Image>>, ResMut<Assets<Mesh>>, ResMut<Assets<CloudShow>>),
    (data, aside): (Option<Res<GameData>>, Res<CloudsAside>),
    (mut st, mut fills): (Local<Follow>, Local<Fills>),
) {
    let cam = cams.iter_mut().next();
    let outdoors = sky.as_deref().is_some_and(|s| s.interior.is_none()) && !under.is_some_and(|u| u.0);
    let (Some(sky), Some((e, gt, Projection::Perspective(p), view, clouds)), true) = (sky.as_deref(), cam, wanted() && outdoors && !aside.0) else {
        if !spheres.is_empty() || made.is_some() {
            for (e, ..) in &spheres {
                commands.entity(e).despawn();
            }
            for (e, .., clouds) in &cams {
                if clouds.is_some() {
                    commands.entity(e).remove::<VegasClouds>();
                }
            }
            // The noise is kept while the switch is on: indoors and back is no reload.
            if !wanted() {
                commands.remove_resource::<VegasCloudPictures>();
                st.look = None;
            }
            st.was = None;
        }
        return;
    };
    let size = kept_size(view.physical_viewport_size().unwrap_or(UVec2::new(1920, 1080)));
    let made = match made.as_deref() {
        Some(m) if m.size == size && images.get(&m.shade).is_none_or(|i| i.width() == shade_side()) => m.clone(),
        other => {
            let noise = other.map_or_else(|| noise(&mut images), |m| m.noise.clone());
            let m = pictures(&mut images, size, noise);
            commands.insert_resource(m.clone());
            st.was = None;
            m
        }
    };

    // The weather's look, eased.
    let dt = time.delta_secs();
    let now = look_of(&sky.weather, fills.of(&sky.weather, data.as_deref()));
    let target = sky.look.prev.as_ref().map_or(now, |p| look_of(p, fills.known.get(&p.form_id).copied().flatten()).lerp(now, sky.look.fade.clamp(0.0, 1.0)));
    let jump = if st.look.is_some() && P::CloudClock.on() { jumped(st.hour, sky.hour) } else { 0.0 };
    st.hour = sky.hour;
    let look = match st.look {
        Some(l) if jump == 0.0 => l + (target - l) * (1.0 - (-dt / EASE).exp()),
        _ => target,
    };
    st.look = Some(look);

    let wind = crate::tree::wind_vector(sky);
    let pace = (P::CloudWind.v() * (15.0 + 45.0 * wind.w)) as f64;
    let secs = (dt + jump) as f64;
    // (The noise is read the other way, so that the clouds go with the wind.)
    let step = DVec3::new(-wind.x as f64 * pace, -wind.z as f64 * pace, P::CloudEvolve.v() as f64) * secs;
    st.wind = (st.wind + step) % 900_000.0;

    let rotation = Mat3::from_quat(gt.compute_transform().rotation);
    let py = 1.0 / (p.fov * 0.5).tan().max(1e-4);
    let scales = Vec2::new(py / p.aspect_ratio.max(1e-3), py);
    let eye = gt.translation() * METRES;
    let light: Vec3 = suns.iter().next().map_or(sky.sun_dir(), |t| t.back().into());
    let ours = crate::vegas_level::ours(sky);
    let linear = |t: ColorType| Vec3::from(sky.color_bytes(t).map(|b| (b / 255.0).clamp(0.0, 1.0).powf(2.2))) * ours;
    let day = day_factor(&sky.climate, sky.hour);
    let settled = 1.0 - ((look.x - 0.6) / 0.3).clamp(0.0, 1.0);
    let towering = P::CloudTower.v() * settled * settled * (3.0 - 2.0 * settled);
    // The weather's own colour of cloud, its brightness left out.
    let layers: Vec3 = (0..4).filter(|i| sky.weather.cloud_textures[*i].is_some()).map(|i| Vec3::from(sky.cloud_color_for(&sky.weather, i))).sum();
    let bright = layers.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let tint = if bright > 1e-4 { (layers / bright).min(Vec3::splat(2.0)) } else { Vec3::ONE };
    // The sky's light on them as it is drawn (`PhysicalSkyLight`).
    let air = P::CloudSky.on().then(|| crate::vegas_sky::look(sky)).flatten().map(|l| (l.shown(Vec3::Y), l.shown(Vec3::new(-l.sun_dir.z, 0.1, l.sun_dir.x).normalize_or(Vec3::X))));
    let had = st.was.replace((rotation, scales));
    let (was, was_scales) = had.unwrap_or((rotation, scales));
    st.frame = (st.frame + 1) % 4;
    let turn = [Vec2::ZERO, Vec2::ONE, Vec2::X, Vec2::Y][st.frame as usize];
    let next = VegasClouds {
        proj: Vec4::new(scales.x, scales.y, if P::CloudCalm.on() { 0.0 } else { (frames.0 % 1024) as f32 }, if P::CloudMoon.on() { 1.0 } else { day }),
        right: rotation.x_axis.extend(0.0),
        up: rotation.y_axis.extend(0.0),
        back: rotation.z_axis.extend(0.0),
        was_right: was.x_axis.extend(was_scales.x),
        was_up: was.y_axis.extend(was_scales.y),
        was_back: was.z_axis.extend(0.0),
        eye: Vec4::new(eye.x, eye.z, eye.y, f32::from(had.is_some() && jump == 0.0)),
        sun: Vec4::new(light.x, light.z, light.y, look.y),
        sun_light: (crate::vegas_sun::effects_light(sky) * ours).extend(look.x),
        top: air.map_or_else(|| linear(ColorType::SkyUpper), |a| a.0).extend(look.z),
        low: air.map_or_else(|| linear(ColorType::Horizon), |a| a.1).extend(0.0),
        wind: st.wind.as_vec3().extend(0.0),
        tint: tint.extend(P::CloudTint.v()),
        turn: Vec4::new(turn.x, turn.y, step.x as f32, step.y as f32),
        tower: Vec4::new(1.0 / (1.0 + (P::CloudTowerHigh.v() - 1.0) * towering), towering, 0.0, 0.0),
    };
    match clouds {
        Some(mut c) => *c = next,
        None => {
            commands.entity(e).insert(next);
        }
    }

    // The dome they are shown on goes with the eye.
    let in_studio = curve.1.as_deref().is_some_and(nvf_play::creator::CreatorMenu::in_studio);
    let curve = if nvf_assets::authored::physical_pbr() { -1.0 } else { crate::lights::active_tone_curve(curve.0.as_deref(), in_studio).code() };
    let show = Show { sun: light.extend(curve), look: Vec4::new(P::CloudBright.v(), 0.0, 0.0, 0.0), right: gt.right().extend(1.0 / ((p.fov * 0.5).tan() * p.aspect_ratio).max(1e-4)), up: gt.up().extend(1.0 / (p.fov * 0.5).tan().max(1e-4)), back: gt.back().extend(P::CloudMirror.v()) };
    let Some((dome, dome_at)) = dome.iter().next() else { return };
    let at = shown_at(dome_at, gt.translation());
    // Another worldspace may have another dome.
    for (e, .., of) in &spheres {
        if of.0 != dome.id() {
            commands.entity(e).despawn();
        }
    }
    if let Some((sphere, material, place, _)) = spheres.iter().find(|s| s.3.0 == dome.id()) {
        if *place != at {
            commands.entity(sphere).insert(at);
        }
        let changed = materials.get(&material.0).is_some_and(|m| {
            m.clouds != made.kept || m.show.sun.distance(show.sun) > 1e-3 || m.show.look != show.look || m.show.right != show.right || m.show.up != show.up || m.show.back != show.back
        });
        if changed {
            if let Some(mut m) = materials.get_mut(&material.0) {
                (m.clouds, m.show) = (made.kept.clone(), show);
            }
        }
        return;
    }
    let Some(mesh) = meshes.get(&dome.0).and_then(crate::volumetric_clouds::proxy_mesh) else { return };
    info!("Vegas Shaders' clouds: a {}x{} picture, {:.0}% of the sky", size.x, size.y, look.x * 100.0);
    commands.spawn((
        Name::new("Vegas Shaders' clouds"),
        CloudSphere(dome.id()),
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(CloudShow { clouds: made.kept.clone(), show })),
        at,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

/// The engine's flat cloud layers, off the picture while these clouds are on (as
/// volumetric_clouds.rs `hide_flat_layers` does for its own, which agrees).
#[allow(clippy::type_complexity)]
fn hide_flat_layers(mut commands: Commands, aside: Res<CloudsAside>, mut hidden: Local<bool>, flat: Query<(Entity, Has<bevy::camera::visibility::RenderLayers>), With<CloudLayer>>) {
    use bevy::camera::visibility::RenderLayers;
    let wanted = || in_their_place(wanted(), P::CloudFlat.on(), &aside);
    if !wanted() && !*hidden {
        return;
    }
    for (e, off) in &flat {
        if wanted() && !off {
            commands.entity(e).insert(RenderLayers::layer(crate::volumetric_clouds::FLAT_CLOUD_LAYER));
        } else if !wanted() && off {
            commands.entity(e).remove::<RenderLayers>();
        }
    }
    *hidden = wanted();
}

#[derive(Resource)]
struct CloudPipelines {
    layout: BindGroupLayoutDescriptor,
    wrap: Sampler,
    clamped: Sampler,
    /// MARCH, KEEP, SHADE.
    ids: [CachedRenderPipelineId; 3],
}

fn init_pipelines(mut commands: Commands, device: Res<RenderDevice>, cache: Res<PipelineCache>, assets: Res<AssetServer>, fullscreen: Res<FullscreenShader>) {
    let flat = || texture_2d(TextureSampleType::Float { filterable: true });
    let deep = || texture_3d(TextureSampleType::Float { filterable: true });
    let filtering = || sampler(SamplerBindingType::Filtering);
    let layout = BindGroupLayoutDescriptor::new(
        "vegas_clouds_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (uniform_buffer::<VegasClouds>(true), uniform_buffer::<GlobalsUniform>(false), flat(), deep(), deep(), deep(), filtering(), flat(), flat(), filtering()),
        ),
    );
    let smooth = SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() };
    let repeat = AddressMode::Repeat;
    let wrap = device.create_sampler(&SamplerDescriptor { mipmap_filter: MipmapFilterMode::Linear, address_mode_u: repeat, address_mode_v: repeat, address_mode_w: repeat, ..smooth.clone() });
    let clamped = device.create_sampler(&smooth);
    let ids = ["MARCH", "KEEP", "SHADE"].map(|pass| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("vegas_clouds_pipeline".into()),
            layout: vec![layout.clone()],
            vertex: fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: assets.load("embedded://nvforever/vegas_clouds.wesl"),
                entry_point: Some("clouds_pass".into()),
                shader_defs: vec!["NVF_VEGAS_FRAME".into(), pass.into()],
                targets: vec![Some(ColorTargetState { format: LIGHT, blend: None, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        })
    });
    commands.insert_resource(CloudPipelines { layout, wrap, clamped, ids });
}

#[allow(clippy::too_many_arguments)]
fn clouds_pass(
    view: ViewQuery<&DynamicUniformIndex<VegasClouds>>,
    pictures: Option<Res<VegasCloudPictures>>,
    images: Res<RenderAssets<GpuImage>>,
    pipelines: Res<CloudPipelines>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<VegasClouds>>,
    globals: Res<GlobalsBuffer>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let index = view.into_inner().index();
    let Some(p) = pictures else { return };
    let ready = pipelines.ids.map(|id| cache.get_render_pipeline(id));
    let [Some(march), Some(keep), Some(shade)] = ready else { return };
    let [weather, shape, detail, noise] = p.noise.each_ref().map(|h| images.get(h));
    let (Some(weather), Some(shape), Some(detail), Some(noise)) = (weather, shape, detail, noise) else { return };
    let (Some(fresh), Some(kept), Some(next), Some(shaded)) = (images.get(&p.fresh), images.get(&p.kept), images.get(&p.next), images.get(&p.shade)) else { return };
    let (Some(binding), Some(globals)) = (uniforms.uniforms().binding(), globals.buffer.binding()) else { return };
    let layout = cache.get_bind_group_layout(&pipelines.layout);
    let mut draw = |pipeline, fresh: &TextureView, to: &TextureView| {
        let group = device.create_bind_group(
            "vegas_clouds_bind_group",
            &layout,
            &BindGroupEntries::sequential((
                binding.clone(),
                globals.clone(),
                &weather.texture_view,
                &shape.texture_view,
                &detail.texture_view,
                &noise.texture_view,
                &pipelines.wrap,
                fresh,
                &kept.texture_view,
                &pipelines.clamped,
            )),
        );
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("vegas_clouds_pass"),
            color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations::default() })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[index]);
        pass.draw(0..3, 0..1);
    };
    // (The march and the shade read no fresh picture: the kept one stands in.)
    draw(march, &kept.texture_view, &fresh.texture_view);
    draw(keep, &fresh.texture_view, &next.texture_view);
    draw(shade, &kept.texture_view, &shaded.texture_view);
    let size = Extent3d { width: p.size.x, height: p.size.y, depth_or_array_layers: 1 };
    ctx.command_encoder().copy_texture_to_texture(next.texture.as_image_copy(), kept.texture.as_image_copy(), size);
}

pub struct VegasCloudsPlugin;

impl Plugin for VegasCloudsPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vegas_clouds.wesl");
        bevy::asset::embedded_asset!(app, "vegas_clouds_show.wesl");
        app.add_plugins((
            MaterialPlugin::<CloudShow>::default(),
            ExtractResourcePlugin::<VegasCloudPictures>::default(),
            ExtractComponentPlugin::<VegasClouds>::default(),
            UniformComponentPlugin::<VegasClouds>::default(),
        ))
        .init_resource::<CloudsAside>()
        .add_systems(Update, leave_the_sky.after(crate::frontier_weather::follow))
        .add_systems(PostUpdate, (follow, hide_flat_layers).after(bevy::transform::TransformSystems::Propagate).before(bevy::asset::AssetEventSystems));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .add_systems(RenderStartup, init_pipelines)
            .add_systems(Core3d, clouds_pass.after(Core3dSystems::Prepass).before(Core3dSystems::MainPass));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_leave_the_sky_to_the_frontiers_own() {
        let hidden = |aside| in_their_place(true, true, &CloudsAside(aside));
        assert_eq!((hidden(false), hidden(true)), (true, false));
        // The passes hear of it, and of its end in a weather that is not the mod's.
        let mut app = App::new();
        app.init_resource::<CloudsAside>().add_systems(Update, leave_the_sky);
        app.update();
        assert!(!app.world().resource::<CloudsAside>().0, "no sky yet");
        let mut sky = crate::sky::authored_session_sky();
        sky.weather = Weather { form_id: 0x0500_0801, cloud_textures: [Some("sky\\MadeUp.dds".into()), None, None, None], ..default() };
        app.insert_resource(sky).insert_resource(crate::frontier_weather::FrontierWeather::at(5));
        app.update();
        assert!(app.world().resource::<CloudsAside>().0);
        app.world_mut().resource_mut::<SkyState>().weather.form_id = 0x0000_0801;
        app.update();
        assert!(!app.world().resource::<CloudsAside>().0);
    }

    #[test]
    fn the_noise_fills_its_pictures() {
        let bytes = |side: u32, layers: u32, mips: u32, each: u32| (0..mips).map(|m| (side >> m).max(1).pow(2) * (layers >> m).max(1) * each).sum::<u32>() as usize;
        assert_eq!(include_bytes!("../assets/vegas/cloud_weather.bin").len(), bytes(512, 1, 10, 4));
        assert_eq!(include_bytes!("../assets/vegas/cloud_shape.bin").len(), bytes(128, 128, 8, 1));
        assert_eq!(include_bytes!("../assets/vegas/cloud_detail.bin").len(), bytes(32, 32, 6, 1));
        assert_eq!(include_bytes!("../assets/vegas/cloud_noise.bin").len(), bytes(64, 64, 7, 4));
    }

    #[test]
    fn the_weather_and_the_clock_move_the_clouds() {
        let of = |classification| look_of(&Weather { classification, ..default() }, None);
        assert!(of(1).x < of(2).x && of(2).x < of(4).x && of(4).y == 1.0 && of(8).z < 0.0);
        // A fair weather whose own textures are nearly full is as cloudy as a rainy one, but dry;
        // rain does not clear by its textures.
        let by = |classification, fill| look_of(&Weather { classification, ..default() }, Some(fill));
        assert_eq!((by(1, 0.9).x, by(1, 0.9).y, by(4, 0.0)), (of(4).x, 0.0, of(4)));
        assert!((by(1, 0.13).x - of(1).x).abs() < 1e-5 && by(1, 0.0).x < of(1).x);
        assert_eq!((stacked([Some(0.5), Some(0.5)].into_iter()), stacked([None, Some(0.0)].into_iter()), stacked([None, Some(0.2)].into_iter())), (Some(0.75), None, Some(0.19999999)));
        assert_eq!((jumped(9.0, 9.01), jumped(23.0, 1.0)), (0.0, 240.0), "its own steps; two hours past midnight");
        assert_eq!((kept_size(UVec2::new(1920, 1080)), kept_size(UVec2::new(3840, 2160)), kept_size(UVec2::new(5120, 1440)).x), (UVec2::new(960, 540), UVec2::new(1920, 1080), 1920));
        assert!(!wanted());
    }
}
