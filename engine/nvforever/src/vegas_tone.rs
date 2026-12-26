//! Vegas Shaders' bloom and tone mapping (UNOFFICIAL port; vegas_tone.wesl, docs/design/
//! vegas-shaders.md) in place of NVForever's, each with its switch in the Vegas Shaders menu
//! alone. Under Physical lighting only, whose picture is linear light up to the tone mapping.
//!
//! The passes run right before Bevy's tone mapping. While Vegas Shaders' is on, the camera's
//! [`Tonemapping`] is `None` and its grading plain ([`hold`]), so the picture passes on as it is;
//! turned off, the visual preset is laid on the camera again. The picture is brought to Vegas
//! Shaders' own units first (vegas_level.rs), so that its settings mean here what they mean there,
//! and the weather's brightness and colours are laid on before the curve, as there
//! (`imagespace::update_grade` leaves them out meanwhile). Its Exposure effect measures and acts
//! here too.
use crate::fly::FlyCam;
use bevy::core_pipeline::tonemapping::{tonemapping, Tonemapping};
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::globals::{GlobalsBuffer, GlobalsUniform};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_3d, uniform_buffer};
use bevy::render::render_resource::{
    AddressMode, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d,
    FilterMode, FragmentState, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, Sampler,
    SamplerBindingType, SamplerDescriptor, ShaderStages, ShaderType, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView, TextureViewDescriptor,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::{ColorGrading, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use nvf_assets::vegas_values::P;
use std::sync::atomic::{AtomicUsize, Ordering};

const LIGHT: TextureFormat = TextureFormat::Rgba16Float;
/// The most bloom levels.
const LEVELS: usize = 8;
/// The passes by the shader's names: the first level, the others, up again, the tone, the measuring,
/// and the tone with the colour tables before it.
const PASSES: [&[&str]; 6] = [&["DOWN", "FIRST"], &["DOWN"], &["UP"], &["TONE"], &["METER"], &["TONE", "TABLES"]];
const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

/// The passes' values on a camera (vegas_tone.wesl `Tone`).
#[derive(Component, ExtractComponent, Clone, Copy, Default, Debug, ShaderType)]
#[extract_app(bevy::render::RenderApp)]
pub struct VegasTone {
    pub levels: Vec4,
    pub grade: Vec4,
    pub tint: Vec4,
    pub look: Vec4,
    /// The eye's: the weather's light and how bright the sky is; its limit, the sky's weight, how
    /// much of the exposure and of the light's colour; the light's tint and the day's share.
    pub lights: Vec4,
    pub eye: Vec4,
    pub tables: Vec4,
}

/// The colour of a light as the eye weighs it (GT7Adaptation.hlsl).
fn xyz(c: Vec3) -> Vec3 {
    Mat3::from_cols(Vec3::new(0.412_456_4, 0.212_672_9, 0.019_333_9), Vec3::new(0.357_576_1, 0.715_152_2, 0.119_192), Vec3::new(0.180_437_5, 0.072_175, 0.950_304_1)) * c
}

/// How far a light's colour lies off the line of glowing bodies, toward green (up to 0.005).
fn tint_of(light: Vec3) -> f32 {
    let sum = light + Vec3::new(0.95045, 1.0, 1.08905) * 0.02;
    let xy = (sum.truncate() / sum.element_sum()).lerp(Vec2::new(0.31271, 0.32902), 0.30);
    let n = (xy.x - 0.3320) / (0.1858 - xy.y);
    let t = (((449.0 * n + 3525.0) * n + 6823.3) * n + 5520.33).clamp(2500.0, 10_000.0);
    let line = |t: f32| Vec2::new((0.860_117_73 + 1.541_182_4e-4 * t + 1.286_412e-7 * t * t) / (1.0 + 8.424_202e-4 * t + 7.081_451_4e-7 * t * t), (0.317_398_73 + 4.228_062_2e-5 * t + 4.204_817e-8 * t * t) / (1.0 - 2.897_418e-5 * t + 1.614_560_4e-7 * t * t));
    let along = (line(t * 1.01) - line(t * 0.99)).normalize_or_zero();
    let off = if along.x < 0.0 { Vec2::new(along.y, -along.x) } else { Vec2::new(-along.y, along.x) };
    let d = -2.0 * xy.x + 12.0 * xy.y + 3.0;
    (Vec2::new(4.0 * xy.x, 6.0 * xy.y) / d - line(t)).dot(off).clamp(-0.005, 0.005)
}

/// What the eye needs (GT7Adaptation.hlsl, its fallback without shadow maps to read): `ahead` is
/// how much of the picture is sky.
fn eye(sky: Option<&crate::sky::SkyState>, night: f32, indoors: bool, ahead: f32) -> (Vec4, Vec4, f32) {
    use fnv_world::sky::ColorType;
    let limit = -1.68 - P::MapExposure.at(night, indoors).max(0.01).log2();
    let much = |p: P| p.at(night, indoors).clamp(0.0, 1.0);
    let (mut lights, mut bright, mut weight) = (Vec3::ZERO, -100.0, 0.0);
    if let Some(sky) = sky {
        let of = |t: ColorType| Vec3::from_array(sky.color_bytes(t).map(|b| (b / 255.0).clamp(0.0, 1.0).powf(2.2)));
        lights = (xyz(crate::vegas_sun::effects_light(sky)) * 0.45 * sky.sun_dir().y.clamp(0.0, 1.0) + xyz(of(ColorType::SkyUpper)) * 0.20 + xyz(of(ColorType::Ambient)) * 0.10) * much(P::EyeWeather);
        if !indoors {
            bright = of(ColorType::SkyUpper).lerp(of(ColorType::SkyLower), 0.5).dot(LUMA).max(1.0e-4).log2();
            weight = 0.5 * (ahead / 0.15).clamp(0.0, 1.0);
        }
    }
    (lights.extend(bright), Vec4::new(limit, weight, much(P::EyeMuch), much(P::EyeWhite)), tint_of(lights))
}

/// How many bloom levels the menu asks for.
fn levels(night: f32, indoors: bool) -> usize {
    (P::BloomSteps.at(night, indoors).round() as usize).clamp(2, LEVELS)
}

/// How much each wider level counts, and one over their sum (Bloom.cpp).
fn weights(steps: usize, spread: f32) -> (f32, f32) {
    let each = 1.0 + spread;
    let total: f32 = (0..steps as i32).map(|k| each.powi(k)).sum();
    (each, 1.0 / total.max(1.0e-3))
}

/// What the picture's light is times to be in Vegas Shaders' units: as vegas_level.rs has it, or,
/// while NVForever's own tone mapping draws, so that a middle grey (0.18 there, before a day's
/// exposure here) is the same.
fn unit(night: f32, indoors: bool) -> f32 {
    if crate::vegas_level::on() { crate::vegas_level::unit(night, indoors) } else { 1.0 / P::MapExposure.at(night, indoors).max(0.05) }
}

/// How bright the scene's own light is, in Vegas Shaders' units (Bloom.cpp `BloomSceneLight`).
fn scene_light(sky: &crate::sky::SkyState) -> f32 {
    use fnv_world::sky::ColorType;
    let [ambient, direct] = match sky.interior {
        Some(room) => [room.ambient, room.directional].map(|c| Vec3::from_array(c.map(|b| b as f32 / 255.0))),
        None => [ColorType::Ambient, ColorType::Sunlight].map(|c| Vec3::from_array(sky.color(c).map(crate::lights::linear_to_display))),
    };
    (ambient + direct).powf(2.2).dot(LUMA)
}

/// The weather's look over the light (ISHDRBLENDINSHADERCIN.pso): its colour, contrast and
/// brightness by `much` ("Colour"), the tint in linear light.
fn weathers(c: &fnv_world::imagespace::Cinematic, night: f32, indoors: bool) -> [Vec4; 2] {
    let much = P::MapColour.at(night, indoors);
    let tint = Vec3::from_array(c.tint).max(Vec3::ZERO).powf(P::MapIn.at(night, indoors));
    [
        Vec4::new(c.saturation * much, much * P::MapWeatherContrast.at(night, indoors), c.contrast, (1.0 + (c.brightness - 1.0) * much).max(0.0)),
        tint.extend((c.tint_amount * P::MapTint.at(night, indoors)).clamp(0.0, 1.0)),
    ]
}

/// Whether bright things glow: its bloom, or its older one (`BloomLegacy`), which rests while the
/// other is on.
pub fn blooms() -> bool {
    P::BloomOn.on() || P::OldBloomOn.on()
}

/// Whether any of the three is on.
pub fn wanted() -> bool {
    (P::MapOn.on() || blooms() || P::MeterOn.on() || (P::LutOn.on() && P::LutBefore.on())) && nvf_assets::authored::physical_pbr()
}

#[derive(Default)]
struct Held {
    map: bool,
}

type Cams<'a> = (Entity, &'a GlobalTransform, Option<&'a mut VegasTone>, &'a mut Tonemapping, &'a mut ColorGrading, Option<&'a mut Bloom>);

fn hold(
    mut commands: Commands,
    sky: Option<Res<crate::sky::SkyState>>,
    presets: Option<ResMut<crate::tone_presets::TonePresets>>,
    screen: Option<Res<crate::imagespace::ScreenModifiers>>,
    mut cams: Query<Cams, With<FlyCam>>,
    mut held: Local<Held>,
) {
    let map = P::MapOn.on() && wanted();
    let mut presets = presets;
    if let Some(p) = presets.as_mut().filter(|p| p.aside != map) {
        p.aside = map;
    }
    let (night, indoors) = sky.as_deref().map_or((0.0, false), crate::vegas_level::hour);
    let unit = unit(night, indoors);
    let [grade, tint] = weathers(&screen.as_deref().and_then(|s| s.for_vegas).unwrap_or_default(), night, indoors);
    let glows = P::BloomFrom.v() * sky.as_deref().map_or(1.0, scene_light) / unit;
    let look = |contrast_about: f32| Vec4::new(contrast_about, glows.max(0.002), P::MapExposure.at(night, indoors), 0.0);
    let about = screen.as_deref().and_then(|s| s.for_vegas).map_or(0.5, |c| c.contrast_avg_lum);
    for (e, at, tone, mut curve, mut grading, bloom) in &mut cams {
        if !wanted() {
            if tone.is_some() {
                commands.entity(e).remove::<VegasTone>();
            }
            continue;
        }
        let (each, one) = weights(levels(night, indoors), P::BloomSpread.at(night, indoors));
        // Blended rather than added, the levels need no share.
        let one = if P::BloomMix.at(night, indoors) > 0.0 { 1.0 } else { one };
        // The share of the picture over the horizon, seen some 30 degrees either way.
        let ahead = (at.forward().y.asin() / 1.0 + 0.5).clamp(0.0, 1.0);
        let (lights, eye, off) = eye(sky.as_deref(), night, indoors, ahead);
        let day = sky.as_deref().map_or(1.0, |s| fnv_world::sky::day_factor(&s.climate, s.hour));
        let now = VegasTone { levels: Vec4::new(each, one, unit, levels(night, indoors) as f32), grade, tint, look: look(about), lights, eye, tables: Vec4::new(off, day, 0.0, 0.0) };
        match tone {
            Some(mut t) => *t = now,
            None => {
                commands.entity(e).insert(now);
            }
        }
        if map {
            if *curve != Tonemapping::None {
                *curve = Tonemapping::None;
            }
            if *grading != ColorGrading::default() {
                *grading = ColorGrading::default();
            }
        }
        if let Some(mut b) = bloom.filter(|_| blooms()) {
            b.intensity = 0.0;
        }
    }
    if held.map && !map {
        // The visual preset's own again (tone_presets.rs `apply_preset`, as after a pick).
        if let Some(mut p) = presets {
            p.set_changed();
        }
        for (.., mut curve, _, _) in &mut cams {
            *curve = Tonemapping::TonyMcMapface;
        }
    }
    held.map = map;
}

#[derive(Resource)]
pub(crate) struct TonePipelines {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    /// The colour tables' (as vegas_finish.rs `tables`).
    tables: BindGroupLayoutDescriptor,
    ids: [CachedRenderPipelineId; 6],
    /// The measured brightness: this frame's and the last's, by turns.
    metered: [TextureView; 2],
    turn: AtomicUsize,
}

#[derive(Component)]
pub(crate) struct ToneView {
    levels: Vec<CachedTexture>,
    /// The same sizes, for the way up.
    up: Vec<CachedTexture>,
}

fn init_pipelines(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>, fullscreen: Res<FullscreenShader>, cache: Res<PipelineCache>) {
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    let layout = BindGroupLayoutDescriptor::new(
        "vegas_tone_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (picture(), sampler(SamplerBindingType::Filtering), picture(), uniform_buffer::<GlobalsUniform>(false), uniform_buffer::<VegasTone>(true), uniform_buffer::<ViewUniform>(true), picture()),
        ),
    );
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        ..default()
    });
    let table = || texture_3d(TextureSampleType::Float { filterable: true });
    let tables = BindGroupLayoutDescriptor::new("vegas_tone_tables_layout", &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (table(), table())));
    let ids = PASSES.map(|defs| {
        let layouts = if defs.contains(&"TABLES") { vec![layout.clone(), tables.clone()] } else { vec![layout.clone()] };
        let mut shader_defs = vec!["NVF_VEGAS_FRAME".into()];
        shader_defs.extend(defs.iter().map(|d| (*d).into()));
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("vegas_tone_pipeline".into()),
            layout: layouts,
            vertex: fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: assets.load("embedded://nvforever/vegas_tone.wesl"),
                entry_point: Some("tone_pass".into()),
                shader_defs,
                targets: vec![Some(ColorTargetState { format: LIGHT, blend: None, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        })
    });
    // (wgpu clears them: alpha 0 says that nothing was measured yet.)
    let metered = [0, 1].map(|_| {
        let t = device.create_texture(&TextureDescriptor {
            label: Some("vegas_metered"),
            size: Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: LIGHT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        t.create_view(&TextureViewDescriptor::default())
    });
    commands.insert_resource(TonePipelines { layout, sampler, tables, ids, metered, turn: AtomicUsize::new(0) });
}

fn prepare(mut commands: Commands, device: Res<RenderDevice>, mut textures: ResMut<TextureCache>, views: Query<(Entity, &ViewTarget, &VegasTone)>, stale: Query<Entity, (With<ToneView>, Without<VegasTone>)>) {
    for e in &stale {
        commands.entity(e).remove::<ToneView>();
    }
    for (entity, target, tone) in &views {
        let full = target.main_texture_other().size();
        let mut make = |label: &'static str, k: usize| {
            let part = |v: u32| (v >> (k + 1)).max(1);
            textures.get(
                &device,
                TextureDescriptor {
                    label: Some(label),
                    size: Extent3d { width: part(full.width), height: part(full.height), depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: LIGHT,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
            )
        };
        let n = if blooms() { (tone.levels.w as usize).clamp(2, LEVELS) } else { 1 };
        // (One small picture stands in for the bloom while it is off, and where none is read.)
        let (levels, up) = ((0..n).map(|k| make("vegas_bloom_down", k)).collect(), (0..n.saturating_sub(1).max(1)).map(|k| make("vegas_bloom_up", k)).collect());
        commands.entity(entity).insert(ToneView { levels, up });
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn tone_pass(
    view: ViewQuery<(&ViewTarget, &DynamicUniformIndex<VegasTone>, &ToneView, &ViewUniformOffset)>,
    (luts, images, frame): (Option<Res<crate::vegas_lut::VegasLuts>>, Res<bevy::render::render_asset::RenderAssets<bevy::render::texture::GpuImage>>, Res<bevy::render::globals::VegasFrame>),
    pipelines: Res<TonePipelines>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<VegasTone>>,
    views: Res<ViewUniforms>,
    globals: Res<GlobalsBuffer>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, index, tv, offset) = view.into_inner();
    if target.main_texture_format() != LIGHT {
        return;
    }
    let ready = pipelines.ids.map(|id| cache.get_render_pipeline(id));
    let [Some(first), Some(down), Some(up), Some(tone), Some(meter), with_tables] = ready else { return };
    let (Some(binding), Some(globals), Some(view)) = (uniforms.uniforms().binding(), globals.buffer.binding(), views.uniforms.binding()) else { return };
    let layout = cache.get_bind_group_layout(&pipelines.layout);
    // Indoors one table, outdoors the night's and the day's.
    let tables = with_tables.filter(|_| P::LutOn.on() && P::LutBefore.on()).zip(luts.and_then(|l| {
        let [day, night, room] = l.0.each_ref().map(|h| images.get(h));
        let (a, b) = if frame.snow.z > 0.5 { (room?, room?) } else { (night?, day?) };
        Some(device.create_bind_group("vegas_tone_tables_bind_group", &cache.get_bind_group_layout(&pipelines.tables), &BindGroupEntries::sequential((&a.texture_view, &b.texture_view))))
    }));
    let mut draw = |pipeline: &bevy::render::render_resource::RenderPipeline, source: &TextureView, other: &TextureView, metered: &TextureView, to: &TextureView| {
        let group = device.create_bind_group("vegas_tone_bind_group", &layout, &BindGroupEntries::sequential((source, &pipelines.sampler, other, globals.clone(), binding.clone(), view.clone(), metered)));
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("vegas_tone_pass"),
            color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations::default() })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[index.index(), offset.offset]);
        if let Some((_, t)) = tables.as_ref().filter(|(p, _)| std::ptr::eq::<bevy::render::render_resource::RenderPipeline>(*p, pipeline)) {
            pass.set_bind_group(1, t, &[]);
        }
        pass.draw(0..3, 0..1);
    };
    let n = tv.levels.len();
    let none = &tv.up[0].default_view;
    if P::MeterOn.on() {
        let turn = pipelines.turn.fetch_add(1, Ordering::Relaxed);
        draw(meter, target.main_texture_view(), none, &pipelines.metered[turn % 2], &pipelines.metered[(turn + 1) % 2]);
    }
    let metered = &pipelines.metered[pipelines.turn.load(Ordering::Relaxed) % 2];
    let post = target.post_process_write();
    if n > 1 {
        // `other` is not read on the way down: any other picture will do.
        draw(first, post.source, none, metered, &tv.levels[0].default_view);
        for k in 1..n {
            draw(down, &tv.levels[k - 1].default_view, none, metered, &tv.levels[k].default_view);
        }
        for k in (0..n - 1).rev() {
            let wider = if k == n - 2 { &tv.levels[n - 1] } else { &tv.up[k + 1] };
            draw(up, &wider.default_view, &tv.levels[k].default_view, metered, &tv.up[k].default_view);
        }
    }
    draw(tables.as_ref().map_or(tone, |t| t.0), post.source, none, metered, post.destination);
}

pub struct VegasTonePlugin;

impl Plugin for VegasTonePlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vegas_tone.wesl");
        app.add_plugins((ExtractComponentPlugin::<VegasTone>::default(), UniformComponentPlugin::<VegasTone>::default()))
            .add_systems(PostUpdate, hold.after(crate::tone_presets::apply_preset).after(crate::post::image_space_glow));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app.add_systems(RenderStartup, init_pipelines).add_systems(Render, prepare.in_set(RenderSystems::PrepareResources)).add_systems(
            Core3d,
            tone_pass.in_set(Core3dSystems::PostProcess).after(bevy::post_process::bloom::bloom).before(tonemapping),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levels_count_the_same_to_start_with() {
        let (each, one) = weights(8, 0.0);
        assert!(each == 1.0 && (one - 0.125).abs() < 1e-6);
        let (wide, less) = weights(8, 1.0);
        assert!(wide == 2.0 && less < one);
        assert_eq!((levels(0.0, false), levels(1.0, true)), (8, 8));
    }

    #[test]
    fn the_eye_stops_at_daylight_and_reads_the_lights_colour() {
        let sky = crate::vegas_sun::clear_mojave(13.0, 0.0);
        let (lights, eye, off) = eye(Some(&sky), 0.0, false, 0.5);
        // Its limit is a fixed brightness on the screen, whatever the exposure is.
        assert!((eye.x + 1.68 + 2.5f32.log2()).abs() < 1e-4 && eye.y == 0.5);
        assert!(lights.y > 0.0 && lights.w > -8.0 && off.abs() <= 0.005);
        let (none, room, _) = super::eye(Some(&sky), 0.0, true, 1.0);
        assert!(none.truncate() == Vec3::ZERO && room.y == 0.0);
        // White light has no tint.
        assert!(tint_of(xyz(Vec3::ONE)).abs() < 0.004);
    }

    #[test]
    fn the_weathers_look_goes_on_the_light() {
        let look = fnv_world::imagespace::Cinematic { saturation: 0.8, contrast: 1.2, brightness: 1.3, tint: [0.5, 1.0, 1.0], tint_amount: 0.4, ..Default::default() };
        let [grade, tint] = weathers(&look, 0.0, false);
        assert!(grade.abs_diff_eq(Vec4::new(0.8, 0.0, 1.2, 1.3), 1e-5), "{grade}");
        assert!((tint.x - 0.5f32.powf(2.2)).abs() < 1e-4 && tint.y == 1.0 && (tint.w - 0.4).abs() < 1e-6);
        let [plain, none] = weathers(&fnv_world::imagespace::Cinematic::default(), 1.0, false);
        assert!(plain == Vec4::new(1.0, 0.0, 1.0, 1.0) && none.w == 0.0);
        assert!(!wanted());
        // Off, a day's middle grey counts as Vegas Shaders has it before its exposure.
        assert!((unit(0.0, false) - 0.4).abs() < 1e-6);
        let sky = crate::vegas_sun::clear_mojave(13.0, 0.0);
        assert!(scene_light(&sky) > 1.5 && scene_light(&sky) < 2.5, "{}", scene_light(&sky));
    }
}
