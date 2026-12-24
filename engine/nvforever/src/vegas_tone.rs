//! Vegas Shaders' bloom and tone mapping (UNOFFICIAL port; vegas_tone.wesl, docs/design/
//! vegas-shaders.md) in place of NVForever's, each with its switch in the Vegas Shaders menu
//! alone. Under Physical lighting only, whose picture is linear light up to the tone mapping.
//!
//! The passes run right before Bevy's tone mapping. While Vegas Shaders' is on, the camera's
//! [`Tonemapping`] is `None` and its grading plain ([`hold`]), so the picture passes on as it is;
//! turned off, the visual preset is laid on the camera again. The eye adaptation stays: its
//! exposure is in the view's uniform, which the shader reads.
use crate::fly::FlyCam;
use bevy::core_pipeline::tonemapping::{tonemapping, Tonemapping};
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::globals::{GlobalsBuffer, GlobalsUniform};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer};
use bevy::render::render_resource::{
    AddressMode, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d,
    FilterMode, FragmentState, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, Sampler,
    SamplerBindingType, SamplerDescriptor, ShaderStages, ShaderType, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::{ColorGrading, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use nvf_assets::vegas_values::P;

const LIGHT: TextureFormat = TextureFormat::Rgba16Float;
/// The most bloom levels.
const LEVELS: usize = 8;
/// The passes by the shader's names: the first level, the others, up again, the tone.
const PASSES: [&[&str]; 4] = [&["DOWN", "FIRST"], &["DOWN"], &["UP"], &["TONE"]];
/// What Vegas Shaders' own exposure is here at its start: DICE, its curve, shows a middle grey
/// (0.18 of the light) as Tony McMapface does, so switching changes the colour and the bright end
/// rather than how bright the world is.
const GAIN: f32 = 1.03;

/// The passes' values on a camera (vegas_tone.wesl `Tone`).
#[derive(Component, ExtractComponent, Clone, Copy, Default, Debug, ShaderType)]
#[extract_app(bevy::render::RenderApp)]
pub struct VegasTone {
    pub levels: Vec4,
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

/// The exposure by the hour: Vegas Shaders' against its start, about the engine's.
fn exposure(night: f32, indoors: bool) -> f32 {
    let p = P::MapExposure;
    let start = p.get().start;
    let part = |k: usize| p.part(k) / start[k];
    GAIN * if indoors { part(2) } else { part(0) + (part(1) - part(0)) * night.clamp(0.0, 1.0) }
}

/// Whether either is on.
pub fn wanted() -> bool {
    (P::MapOn.on() || P::BloomOn.on()) && nvf_assets::authored::physical_pbr()
}

#[derive(Default)]
struct Held {
    map: bool,
}

type Cams<'a> = (Entity, Option<&'a mut VegasTone>, &'a mut Tonemapping, &'a mut ColorGrading, Option<&'a mut Bloom>);

fn hold(
    mut commands: Commands,
    sky: Option<Res<crate::sky::SkyState>>,
    presets: Option<ResMut<crate::tone_presets::TonePresets>>,
    mut cams: Query<Cams, With<FlyCam>>,
    mut held: Local<Held>,
) {
    let map = P::MapOn.on() && wanted();
    let (indoors, night) = sky.as_deref().map_or((false, 0.0), |s| (s.interior.is_some(), 1.0 - (crate::sky::sun_height_and_fade(s).0 * 4.0).clamp(0.0, 1.0)));
    for (e, tone, mut curve, mut grading, bloom) in &mut cams {
        if !wanted() {
            if tone.is_some() {
                commands.entity(e).remove::<VegasTone>();
            }
            continue;
        }
        let (each, one) = weights(levels(night, indoors), P::BloomSpread.at(night, indoors));
        // Blended rather than added, the levels need no share.
        let one = if P::BloomMix.at(night, indoors) > 0.0 { 1.0 } else { one };
        let now = VegasTone { levels: Vec4::new(each, one, exposure(night, indoors), levels(night, indoors) as f32) };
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
        if let Some(mut b) = bloom.filter(|_| P::BloomOn.on()) {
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
struct TonePipelines {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    ids: [CachedRenderPipelineId; 4],
}

#[derive(Component)]
struct ToneView {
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
            (picture(), sampler(SamplerBindingType::Filtering), picture(), uniform_buffer::<GlobalsUniform>(false), uniform_buffer::<VegasTone>(true), uniform_buffer::<ViewUniform>(true)),
        ),
    );
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        ..default()
    });
    let ids = PASSES.map(|defs| {
        let mut shader_defs = vec!["NVF_VEGAS_FRAME".into()];
        shader_defs.extend(defs.iter().map(|d| (*d).into()));
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("vegas_tone_pipeline".into()),
            layout: vec![layout.clone()],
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
    commands.insert_resource(TonePipelines { layout, sampler, ids });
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
        let n = if P::BloomOn.on() { (tone.levels.w as usize).clamp(2, LEVELS) } else { 1 };
        // (One small picture stands in for the bloom while it is off.)
        let (levels, up) = ((0..n).map(|k| make("vegas_bloom_down", k)).collect(), (0..n.saturating_sub(1).max(1)).map(|k| make("vegas_bloom_up", k)).collect());
        commands.entity(entity).insert(ToneView { levels, up });
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn tone_pass(
    view: ViewQuery<(&ViewTarget, &DynamicUniformIndex<VegasTone>, &ToneView, &ViewUniformOffset)>,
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
    let (Some(first), Some(down), Some(up), Some(tone)) = (ready[0], ready[1], ready[2], ready[3]) else { return };
    let (Some(binding), Some(globals), Some(view)) = (uniforms.uniforms().binding(), globals.buffer.binding(), views.uniforms.binding()) else { return };
    let layout = cache.get_bind_group_layout(&pipelines.layout);
    let mut draw = |pipeline, source: &TextureView, other: &TextureView, to: &TextureView| {
        let group = device.create_bind_group("vegas_tone_bind_group", &layout, &BindGroupEntries::sequential((source, &pipelines.sampler, other, globals.clone(), binding.clone(), view.clone())));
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
        pass.draw(0..3, 0..1);
    };
    let n = tv.levels.len();
    let post = target.post_process_write();
    if n > 1 {
        // `other` is not read on the way down: any other picture will do.
        draw(first, post.source, &tv.up[0].default_view, &tv.levels[0].default_view);
        for k in 1..n {
            draw(down, &tv.levels[k - 1].default_view, &tv.up[0].default_view, &tv.levels[k].default_view);
        }
        for k in (0..n - 1).rev() {
            let wider = if k == n - 2 { &tv.levels[n - 1] } else { &tv.up[k + 1] };
            draw(up, &wider.default_view, &tv.levels[k].default_view, &tv.up[k].default_view);
        }
    }
    draw(tone, post.source, &tv.up[0].default_view, post.destination);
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
    fn the_exposure_is_the_engines_to_start_with() {
        assert_eq!([exposure(0.0, false), exposure(1.0, false), exposure(0.5, true)], [GAIN; 3]);
        // DICE at its start: a middle grey stays where Tony McMapface has it (0.15 as 0.147).
        let dice = |v: f32| 0.01 + 0.99 * (1.0 - (-(v * GAIN - 0.01) / 0.99).exp());
        assert!((dice(0.18) - 0.17).abs() < 0.01, "{}", dice(0.18));
        assert!(!wanted());
    }
}
