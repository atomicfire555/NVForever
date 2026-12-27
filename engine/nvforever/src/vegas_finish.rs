//! Vegas Shaders' camera and film effects over the finished picture (UNOFFICIAL port;
//! vegas_finish.wesl, docs/design/vegas-shaders.md): the near fog, god rays, the sun's glare,
//! depth of field, sharpening, water on the lens, low health, Coloring, Cinema and ImageAdjust.
//! Each has its switch in the Vegas Shaders menu alone (vegas_menu.rs), all off to start with.
//! Up to four full-screen passes, and three at half size that draw the rays out, between the engine's own
//! grade and vegas_look.rs's camera looks; a pass with nothing on does not run, and with none on the camera
//! carries nothing.
use crate::fly::FlyCam;
use crate::sky::SkyState;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::core_pipeline::fullscreen_material::fullscreen_material_system;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::globals::{GlobalsBuffer, GlobalsUniform};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_3d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer};
use bevy::render::render_resource::{
    AddressMode, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState, ColorWrites, FilterMode,
    FragmentState, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, Sampler, SamplerBindingType,
    Extent3d, SamplerDescriptor, ShaderStages, ShaderType, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::view::ViewTarget;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::render::render_asset::RenderAssets;
use bevy::render::texture::{GpuImage, TextureCache};
use fnv_world::sky::{day_factor, ColorType};
use bevy::render::globals::VegasFrame;
use nvf_assets::vegas_values::P;

/// The passes in their order, by the shader's names.
const PASSES: [&[&str]; 9] = [&["AIR"], &["SUN"], &["LENS"], &["GRADE"], &["MASK"], &["SUN", "EARLY"], &["RAYS", "FROM_MASK"], &["RAYS", "FINER"], &["RAYS"]];

/// The passes that come before Vegas Shaders' curve while the port draws it: the sun's rays and glare are light that its
/// exposure, bloom and curve then take, which is what makes a low sun blaze.
const EARLY: usize = 4;
/// The sun's rays, drawn out of the mask in three goes of ten steps each, a tenth as long as the go before (GodRays.fx.hlsl
/// Blur1 to Blur3): a thousand steps, at half the picture's size, before the pass that lays them on it.
const RAYS: usize = 6;
const RAY: TextureFormat = TextureFormat::R16Float;
/// How long water runs off the lens (seconds).
const DRIPS: f32 = 1.5;

/// The passes' values on a camera (vegas_finish.wesl `Finish`, the same fields in order), and
/// which passes draw.
#[derive(Component, ExtractComponent, Clone, Copy, Default, ShaderType)]
#[extract_app(bevy::render::RenderApp)]
pub struct VegasFinish {
    pub proj: Vec4,
    pub right: Vec4,
    pub up: Vec4,
    pub back: Vec4,
    pub sun: Vec4,
    pub sun_light: Vec4,
    pub fog: Vec4,
    pub rays: Vec4,
    pub glare: Vec4,
    pub lens: Vec4,
    pub hurt: Vec4,
    pub air: Vec4,
    pub deep: Vec4,
    pub shallow: Vec4,
    pub torch: Vec4,
    pub torch_way: Vec4,
    pub torch_light: Vec4,
    pub hour: Vec4,
    /// Depth of field in this view: sharp beyond, blur, bright spots, nothing nearer.
    pub focus: Vec4,
    /// Where the far blur starts and is full, how wide it is; w: 1 when there is any.
    pub focus_far: Vec4,
    /// The highlights' shape: sides, threshold, brightness, size (0: none).
    pub bokeh: Vec4,
    /// x: drops of blood on the lens; y: the highlights' turn (radians), z: the most of them.
    pub blood: Vec4,
    /// The body camera's soft foreground (x, y); w: Vegas Shaders' light in the picture's units before its curve.
    pub near: Vec4,
    /// The sunset's own colour.
    pub sunset: Vec4,
}

impl VegasFinish {
    /// Whether the sun has rays or a glare.
    fn sunny(&self) -> bool {
        self.rays.w > 0.0 || self.glare.w > 0.0
    }

    /// Whether pass `i` has something to draw.
    fn draws(&self, i: usize) -> bool {
        match i {
            0 => (self.fog.w > 0.0001 && self.hour.z <= 0.0) || self.air.x > 0.0 || self.air.y > 0.0 || self.torch.w > 0.0 || self.draws(1),
            1 => self.sunny() && self.hour.z <= 0.0,
            4 => (self.sunny() || self.fog.w > 0.0001) && self.hour.z > 0.0,
            5 => self.sunny() && self.hour.z > 0.0,
            6.. => self.rays.w > 0.0,
            2 => self.lens.x > 0.0 || self.hurt.xyz().max_element() > 0.0 || P::SharpOn.on() || self.focus_far.w > 0.0 || self.blood.x > 0.0 || self.near.x > 0.0,
            _ => P::FilmOn.on() || P::ToneOn.on() || P::AdjustOn.on() || P::DitherOn.on() || P::LutOn.on() || P::SteadyOn.on(),
        }
    }
}

/// Whether any of the effects is on.
pub fn wanted() -> bool {
    use P::*;
    [NearFogOn, RaysOn, GlareOn, FocusOn, SharpOn, DripOn, HurtOn, FilmOn, ToneOn, AdjustOn, HeatOn, UnderOn, TorchOn, DitherOn, LutOn, BloodOn, SteadyOn].iter().any(|p| p.on()) || crate::vegas_look::filming()
}

fn attach(mut commands: Commands, cams: Query<(Entity, Has<VegasFinish>), With<FlyCam>>) {
    for (e, has) in &cams {
        match (wanted(), has) {
            (true, false) => {
                commands.entity(e).insert(VegasFinish::default());
            }
            (false, true) => {
                commands.entity(e).remove::<VegasFinish>();
            }
            _ => {}
        }
    }
}

/// `v` between two bounds, 0 to 1.
fn ramp(from: f32, to: f32, v: f32) -> f32 {
    ((v - from) / (to - from)).clamp(0.0, 1.0)
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// LowHF.cpp at `share` of the player's health: grey, blur (of the picture's width), dark edges,
/// and the least brightness they leave.
fn low_health(share: f32, fatigue: f32) -> Vec4 {
    let limit = P::HurtBelow.v();
    if !P::HurtOn.on() || share <= 0.0 {
        return Vec4::ZERO;
    }
    if share >= limit {
        // Exhausted: grey alone.
        let tired = P::HurtTired.v();
        return if fatigue < tired { Vec4::new(((1.0 - fatigue / tired) * P::HurtGrey.v()).min(1.0), 0.0, 0.0, 0.0) } else { Vec4::ZERO };
    }
    let k = 1.0 - share / limit;
    Vec4::new((k * P::HurtGrey.v()).min(1.0), k * 0.01 * P::HurtBlur.v(), k * 20.0 * P::HurtDark.v(), (1.0 - k) * P::HurtFloor.v())
}

/// The shape of the picture between Cinema's black bars, 0 without them (Cinema.cpp): `talking` to
/// someone. The original's own persuasion screen (Mode 3) is never seen in New Vegas.
fn bars(talking: bool) -> f32 {
    let shown = match P::FilmBarsWhen.v() as i32 {
        0 => true,
        1 => !talking,
        2 | 4 => talking,
        _ => false,
    };
    if P::FilmOn.on() && shown && P::FilmBars.v() > 1.0 { P::FilmBars.v() } else { 0.0 }
}

/// The sun's colour the rays and the glare take, brighter and redder as it sets.
pub(crate) fn beam(sun: Vec3, height: f32, day: f32) -> Vec3 {
    sun * (1.0 + height) + sunset() * ((1.0 - height).powi(8) * day)
}

/// The Sky page's colour of a sunset.
fn sunset() -> Vec3 {
    if P::SkyColorLook.on() { Vec3::new(P::SkySunsetR.v(), P::SkySunsetG.v(), P::SkySunsetB.v()).powf(2.2) } else { Vec3::ZERO }
}

/// The glare's strength with the sun at `height` (the sine).
fn glare(height: f32, day: f32) -> f32 {
    let low = (1.0 - height / 0.35).clamp(0.0, 1.0);
    P::GlareMuch.v() * (height / 0.06).min(1.0) * (1.0 + (P::GlareLow.v() - 1.0) * low * low) * (day * 2.0 - 1.0).clamp(0.0, 1.0)
}

/// HeatHaze.cpp: none before the sun is up, most at the hottest hour, gone by sunset.
fn day_heat(hour: f32, sunrise_end: f32, sunset_begin: f32) -> f32 {
    let peak = P::HeatHour.v().min(sunset_begin - 1.0).max(sunrise_end + 1.0);
    if hour < peak { smooth(ramp(sunrise_end, peak, hour)) } else { 1.0 - smooth(ramp(peak, sunset_begin, hour)) }
}

#[derive(Default)]
struct Follow {
    heat: f32,
    focus: f32,
    drip: f32,
    under: bool,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn follow(
    time: Res<Time<Virtual>>,
    sky: Option<Res<SkyState>>,
    under: Option<Res<crate::underwater::CameraSubmerged>>,
    (health, talk): (Option<Res<nvf_play::hud::HudView>>, Option<Res<nvf_play::dialogue_zoom::DialogueZoom>>),
    aim: Option<Res<nvf_play::activate::Target>>,
    (control, vanity): (Option<Res<nvf_play::control::PlayerControl>>, Option<Res<nvf_play::vanity::Vanity>>),
    (over, frame, torch): (Option<Res<crate::underwater::WaterOver>>, Option<Res<VegasFrame>>, Query<(&Transform, &SpotLight), With<crate::flashlight::PlayerFlashlight>>),
    mut cams: Query<(&GlobalTransform, &Projection, &mut VegasFinish), With<FlyCam>>,
    mut st: Local<Follow>,
) {
    let (Some(sky), Ok((gt, Projection::Perspective(p), mut out))) = (sky, cams.single_mut()) else {
        *st = Follow::default();
        return;
    };
    let dt = time.delta_secs();
    let under = under.is_some_and(|u| u.0);
    let outdoors = sky.interior.is_none() && !under;
    let rotation = gt.compute_transform().rotation;
    let eye = gt.translation();
    let linear = |t: ColorType| Vec3::from(sky.color_bytes(t).map(|b| (b / 255.0).clamp(0.0, 1.0).powf(2.2)));
    let sun_dir = sky.sun_dir().normalize_or(Vec3::Y);
    let height = sun_dir.y.max(0.0);
    let day = day_factor(&sky.climate, sky.hour);
    let sun = crate::vegas_sun::effects_light(&sky);
    let up = outdoors && sun_dir.y > 0.0;

    // The near fog: thicker in thick weather, thinner by night, the weather's own colour.
    let (fog, opacity) = if P::NearFogOn.on() && outdoors {
        let foggy = if sky.weather.rainy { 1.0 } else { sky.fog().map_or(0.0, |(_, far, _)| 1.0 - ramp(12_000.0, 26_000.0, far)) };
        let share = P::NearFogClear.v() + (P::NearFogFoggy.v() - P::NearFogClear.v()) * foggy;
        let colour = linear(ColorType::Fog) * 0.6 + linear(ColorType::Ambient) * 0.4;
        let grey = Vec3::splat(colour.dot(Vec3::new(0.2126, 0.7152, 0.0722)));
        (grey.lerp(colour, P::NearFogColour.v()).max(Vec3::ZERO), (P::NearFogMuch.v() * share * (P::NearFogNight.v() + (1.0 - P::NearFogNight.v()) * day)).min(0.85))
    } else {
        (Vec3::ZERO, 0.0)
    };

    let beams = beam(sun, height, day);
    // Vegas Shaders adds the rays before its curve, and so does the port while it draws that curve
    // ([`EARLY`]). After NVForever's own they are held down (0.4).
    let exposed = crate::vegas_level::exposed(&sky);
    let held = if exposed > 0.0 { 1.0 } else { 0.4 };
    let rays = if P::RaysOn.on() && up {
        let by_time = if P::RaysTime.on() { 0.2 + 3.8 * (1.0 - height).powi(4) } else { 1.0 };
        held * (P::RaysNight.v() + (P::RaysDay.v() - P::RaysNight.v()) * smooth(day)) * by_time
    } else {
        0.0
    };
    let own = Vec3::new(P::RaysRed.v(), P::RaysGreen.v(), P::RaysBlue.v()).powf(2.2);
    let glares = if P::GlareOn.on() && up { glare(height, day) } else { 0.0 };

    // Water runs off as the eye comes up; a load starts nothing.
    if dt >= 0.5 || under {
        st.drip = 0.0;
    } else if st.under {
        st.drip = 1.0;
    } else {
        st.drip = (st.drip - dt / DRIPS).max(0.0);
    }
    st.under = under;
    // Which view it is, and whether the focus is worked in it.
    let view = if vanity.as_deref().is_some_and(|v| v.on.is_some() || v.key.is_some()) { 2 } else { u32::from(control.as_deref().is_some_and(|c| c.third_person_view())) };
    nvf_assets::vegas_values::set_view(view);
    let of = |p: P| p.at(0.0, false);
    let talking = talk.as_deref().is_some_and(|z| z.face().is_some());
    let focuses = P::FocusOn.on() && of(P::FocusHere) > 0.5 && match of(P::FocusWhen) as i32 { 1 => !talking, 2 => talking, _ => true };
    // The focus follows what the crosshair is on; else the shader's middle of the picture.
    let hyper = of(P::FocusReach) * 1000.0;
    let on = aim.as_deref().and_then(|t| t.0.as_ref()).map(|t| t.distance.clamp(1.0, hyper));
    st.focus = match on {
        Some(d) if st.focus > 0.0 && dt < 0.5 => st.focus + (d - st.focus) * (1.0 - (-6.0 * dt).exp()),
        Some(d) => d,
        None => 0.0,
    };

    // The heat: full in clear weather, less in cloudy, none in rain or on wet ground, eased.
    let heat = if P::HeatOn.on() && outdoors {
        let share = if sky.weather.classification & 12 != 0 { 0.0 } else if sky.weather.classification & 2 != 0 { P::HeatCloudy.v() } else { 1.0 } * (1.0 - frame.as_deref().map_or(0.0, |w| w.wet.x.clamp(0.0, 1.0)));
        st.heat = if dt >= 0.5 { share } else { st.heat + (share - st.heat) * (dt / 10.0).min(1.0) };
        st.heat * day_heat(sky.hour, sky.climate.sunrise.1, sky.climate.sunset.0)
    } else {
        0.0
    };
    let bytes = |c: [u8; 3]| Vec3::from(c.map(|b| (f32::from(b) / 255.0).powf(2.2)));
    let water = over.and_then(|o| o.0).filter(|_| under && P::UnderOn.on());
    let bright = if sky.interior.is_some() { 0.3 } else { sun.dot(Vec3::new(0.2126, 0.7152, 0.0722)) } * if exposed > 0.0 { exposed } else { 1.0 };
    let beam_on = torch.iter().next().filter(|_| P::TorchOn.on() && P::TorchBeam.v() > 0.0);

    nvf_play::hud_needs::watch_fatigue(P::HurtOn.on() && P::HurtTired.v() > 0.0);
    let py = 1.0 / (p.fov * 0.5).tan().max(1e-4);
    *out = VegasFinish {
        proj: Vec4::new(py / p.aspect_ratio.max(1e-3), py, p.near, time.elapsed_secs_wrapped()),
        right: (rotation * Vec3::X).extend(eye.x),
        up: (rotation * Vec3::Y).extend(eye.y),
        back: (rotation * Vec3::Z).extend(eye.z),
        sun: sun_dir.extend(1.0 - height),
        sun_light: sun.extend(day),
        fog: if water.is_some() { linear(ColorType::Ambient).extend(0.0) } else { fog.extend(opacity) },
        air: Vec4::new(heat, f32::from(water.is_some()), water.map_or(0.0, |w| w.surface), bright),
        deep: water.map_or(Vec4::ZERO, |w| bytes(w.deep).extend(w.fog.0)),
        shallow: water.map_or(Vec4::ZERO, |w| bytes(w.shallow).extend(w.fog.1)),
        torch: beam_on.map_or(Vec4::ZERO, |(t, l)| (t.translation - eye).extend(l.range)),
        torch_way: beam_on.map_or(Vec4::ZERO, |(t, l)| t.forward().extend(l.outer_angle.cos())),
        torch_light: beam_on.map_or(Vec4::ZERO, |(_, l)| {
            let c = l.color.to_linear().to_vec3() * P::TorchMuch.v();
    let lum = c.dot(Vec3::new(0.2126, 0.7152, 0.0722)).max(1e-4);
            (c / lum * (lum.sqrt() * 1.35).min(2.5)).extend(l.inner_angle.cos())
        }),
        rays: beams.lerp(own, P::RaysTint.v()).extend(rays),
        glare: beams.extend(glares),
        lens: Vec4::new(
            if P::DripOn.on() { P::DripMuch.v() * st.drip } else { 0.0 },
            st.focus,
            if of(P::FocusFar) > 0.5 && outdoors { of(P::FocusFarMuch) } else { 0.0 },
            f32::from((rays > 0.0 || glares > 0.0) && exposed <= 0.0),
        ),
        hour: Vec4::new(day, f32::from(sky.interior.is_some()), exposed, bars(talking)),
        hurt: health.as_deref().map_or(Vec4::ZERO, |h| low_health(h.health, nvf_play::hud_needs::fatigue_part())),
        focus: Vec4::new(of(P::FocusReach) * 1000.0, of(P::FocusMuch), of(P::FocusBright), of(P::FocusNear)),
        focus_far: Vec4::new(of(P::FocusFarFrom), of(P::FocusFarTo), of(P::FocusFarWide), f32::from(focuses)),
        bokeh: Vec4::new(P::BokehSides.v(), P::BokehFrom.v(), P::BokehMuch.v(), if P::BokehOn.on() { P::BokehSize.v() } else { 0.0 }),
        blood: Vec4::new(frame.as_deref().map_or(0.0, |f| f.marks[crate::vegas_marks::LENS.0].x), P::BokehTurn.v().to_radians(), P::BokehMost.v(), 0.0),
        near: if crate::vegas_look::filming() { Vec4::new(P::BodyNear.now(), P::BodyNearAt.now().max(1.0), 0.0, 0.0) } else { Vec4::ZERO }.with_w(crate::vegas_level::ours(&sky)),
        sunset: sunset().extend(0.0),
    };
}

#[derive(Resource)]
pub(crate) struct FinishPipelines {
    layouts: [BindGroupLayoutDescriptor; 2],
    sampler: Sampler,
    base: RenderPipelineDescriptor,
    /// The colour tables, for GRADE.
    tables: BindGroupLayoutDescriptor,
    /// The drawn-out rays, for SUN.
    rays: BindGroupLayoutDescriptor,
    ids: HashMap<(TextureFormat, bool), [CachedRenderPipelineId; 9]>,
}

#[derive(Component)]
pub(crate) struct FinishView {
    pipelines: [CachedRenderPipelineId; 9],
    /// The rays' two pictures.
    rays: [TextureView; 2],
    multi: bool,
    format: TextureFormat,
    draws: [bool; 9],
}

fn init_pipelines(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>, fullscreen: Res<FullscreenShader>) {
    let layout = |multi: bool| {
        let depth = if multi { texture_depth_2d_multisampled() } else { texture_depth_2d() };
        BindGroupLayoutDescriptor::new(
            "vegas_finish_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    uniform_buffer::<VegasFinish>(true),
                    depth,
                    uniform_buffer::<GlobalsUniform>(false),
                ),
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
        label: Some("vegas_finish_pipeline".into()),
        layout: vec![layouts[0].clone()],
        vertex: fullscreen.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: assets.load("embedded://nvforever/vegas_finish.wesl"),
            entry_point: Some("finish".into()),
            shader_defs: vec!["NVF_VEGAS_FRAME".into()],
            ..default()
        }),
        ..default()
    };
    let table = || texture_3d(TextureSampleType::Float { filterable: true });
    let tables = BindGroupLayoutDescriptor::new(
        "vegas_finish_tables_layout",
        &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (table(), table())),
    );
    let rays = BindGroupLayoutDescriptor::new("vegas_finish_rays_layout", &BindGroupLayoutEntries::single(ShaderStages::FRAGMENT, texture_2d(TextureSampleType::Float { filterable: true })));
    commands.insert_resource(FinishPipelines { layouts, sampler, base, tables, rays, ids: HashMap::default() });
}

fn prepare(mut commands: Commands, cache: Res<PipelineCache>, mut pipelines: ResMut<FinishPipelines>, (mut kept, device): (ResMut<TextureCache>, Res<RenderDevice>), views: Query<(Entity, &ViewTarget, &Msaa, &VegasFinish)>, stale: Query<Entity, (With<FinishView>, Without<VegasFinish>)>) {
    for e in &stale {
        commands.entity(e).remove::<FinishView>();
    }
    for (entity, target, msaa, finish) in &views {
        let (multi, format) = (msaa.samples() > 1, target.main_texture_format());
        let ids = match pipelines.ids.get(&(format, multi)) {
            Some(ids) => *ids,
            None => {
                let ids = PASSES.map(|pass| {
                    let mut d = pipelines.base.clone();
                    d.layout = vec![pipelines.layouts[multi as usize].clone()];
                    if pass.contains(&"GRADE") {
                        d.layout.push(pipelines.tables.clone());
                    }
                    if pass.contains(&"SUN") {
                        d.layout.push(pipelines.rays.clone());
                    }
                    if let Some(f) = d.fragment.as_mut() {
                        f.targets = vec![Some(ColorTargetState { format: if pass.contains(&"RAYS") { RAY } else { format }, blend: None, write_mask: ColorWrites::ALL })];
                        f.shader_defs.extend(pass.iter().map(|p| (*p).into()));
                        if multi {
                            f.shader_defs.push("MULTISAMPLED".into());
                        }
                    }
                    cache.queue_render_pipeline(d)
                });
                pipelines.ids.insert((format, multi), ids);
                ids
            }
        };
        let draws = std::array::from_fn(|i| finish.draws(i));
        // (One pixel while there are none: the pass that lays them on needs a picture all the same.)
        let whole = target.main_texture().size();
        let half = if draws[RAYS] { Extent3d { width: (whole.width / 2).max(1), height: (whole.height / 2).max(1), depth_or_array_layers: 1 } } else { default() };
        let rays = [0, 1].map(|_| {
            let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
            kept.get(&device, TextureDescriptor { label: Some("vegas_finish_rays"), size: half, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: RAY, usage, view_formats: &[] }).default_view
        });
        commands.entity(entity).insert(FinishView { pipelines: ids, rays, multi, format, draws });
    }
}

/// The passes before the curve (`BEFORE`) or after it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn finish_pass<const BEFORE: bool>(
    view: ViewQuery<(&ViewTarget, &VegasFinish, &DynamicUniformIndex<VegasFinish>, &FinishView, &ViewPrepassTextures)>,
    (luts, images): (Option<Res<crate::vegas_lut::VegasLuts>>, Res<RenderAssets<GpuImage>>),
    pipelines: Res<FinishPipelines>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<VegasFinish>>,
    globals: Res<GlobalsBuffer>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, finish, index, fv, prepass) = view.into_inner();
    if crate::ssao::depth_multisampled(prepass) != Some(fv.multi) || target.main_texture_format() != fv.format {
        return;
    }
    let (Some(depth), Some(binding), Some(globals)) = (prepass.depth_only_view(), uniforms.uniforms().binding(), globals.buffer.binding()) else { return };
    let ready = fv.pipelines.map(|id| cache.get_render_pipeline(id));
    // The mask of the first is in the picture's alpha until the second takes it out: both or none.
    let first = if BEFORE { EARLY } else { 0 };
    let sun = ready[first].is_some() && ready[first + 1..=first + 1].iter().chain(&ready[RAYS..]).all(Option::is_some);
    let layout = cache.get_bind_group_layout(&pipelines.layouts[fv.multi as usize]);
    // Indoors one table, outdoors the night's and the day's.
    let luts = luts.and_then(|l| {
        let [day, night, room] = l.0.each_ref().map(|h| images.get(h));
        if finish.hour.y > 0.5 { Some((room?, room?)) } else { Some((night?, day?)) }
    });
    let tables = luts.map(|(a, b)| device.create_bind_group("vegas_finish_tables_bind_group", &cache.get_bind_group_layout(&pipelines.tables), &BindGroupEntries::sequential((&a.texture_view, &b.texture_view))));
    let ray_layout = cache.get_bind_group_layout(&pipelines.rays);
    for (i, pipeline) in ready.into_iter().enumerate().take(RAYS) {
        if (i >= EARLY) != BEFORE {
            continue;
        }
        let (true, Some(pipeline)) = (fv.draws[i] && (i > first + 1 || sun), pipeline) else { continue };
        if i == 3 && tables.is_none() {
            continue;
        }
        // The rays first, from the mask that the pass before left in the picture's alpha.
        let on_rays = (i == first + 1).then(|| {
            for (k, ray) in ready[RAYS..].iter().enumerate().filter(|_| fv.draws[RAYS]) {
                let Some(ray) = ray else { continue };
                let from = if k == 0 { target.main_texture_view() } else { &fv.rays[(k + 1) % 2] };
                let group = device.create_bind_group("vegas_finish_rays_bind_group", &layout, &BindGroupEntries::sequential((from, &pipelines.sampler, binding.clone(), depth, globals.clone())));
                let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
                    label: Some("vegas_finish_rays"),
                    color_attachments: &[Some(RenderPassColorAttachment { view: &fv.rays[k % 2], depth_slice: None, resolve_target: None, ops: Operations::default() })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(ray);
                pass.set_bind_group(0, &group, &[index.index()]);
                pass.draw(0..3, 0..1);
            }
            device.create_bind_group("vegas_finish_drawn_rays_bind_group", &ray_layout, &BindGroupEntries::single(&fv.rays[0]))
        });
        let post = target.post_process_write();
        let (source, to) = (post.source, post.destination);
        let bind_group = device.create_bind_group("vegas_finish_bind_group", &layout, &BindGroupEntries::sequential((source, &pipelines.sampler, binding.clone(), depth, globals.clone())));
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("vegas_finish_pass"),
            color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations::default() })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind_group, &[index.index()]);
        if let Some(tables) = tables.as_ref().filter(|_| i == 3) {
            pass.set_bind_group(1, tables, &[]);
        }
        if let Some(rays) = &on_rays {
            pass.set_bind_group(1, rays, &[]);
        }
        pass.draw(0..3, 0..1);
    }
}

pub struct VegasFinishPlugin;

impl Plugin for VegasFinishPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vegas_finish.wesl");
        app.add_plugins((ExtractComponentPlugin::<VegasFinish>::default(), UniformComponentPlugin::<VegasFinish>::default()))
            .add_systems(Update, attach)
            .add_systems(PostUpdate, follow.after(bevy::camera::CameraUpdateSystems).after(bevy::transform::TransformSystems::Propagate));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app.add_systems(RenderStartup, init_pipelines).add_systems(Render, prepare.in_set(RenderSystems::PrepareResources)).add_systems(
            Core3d,
            (
                finish_pass::<false>
                    .after(crate::post::post_pass)
                    .after(fullscreen_material_system::<crate::imagespace::ImageSpaceGrade>)
                    .before(crate::vegas_look::look_pass),
                finish_pass::<true>
                    .after(crate::vegas_light::light_pass)
                    .before(bevy::post_process::bloom::bloom)
                    .before(crate::vegas_tone::tone_pass),
            )
                .in_set(Core3dSystems::PostProcess),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_on_to_start_with() {
        assert!(!wanted() && (0..9).all(|i| !VegasFinish::default().draws(i)));
        assert_eq!(low_health(0.1, 1.0), Vec4::ZERO, "its switch is off");
        assert!(VegasFinish { rays: Vec4::W, ..default() }.draws(0), "the rays need the first pass's mask");
        let early = VegasFinish { rays: Vec4::W, hour: Vec4::Z, ..default() };
        assert_eq!([0, 1, 4, 5].map(|i| early.draws(i)), [false, false, true, true], "before Vegas Shaders' curve");
    }

    /// The sky's dome has a depth of its own: what these effects take for the sky has to start where it does.
    #[test]
    fn the_shaders_know_where_the_sky_starts() {
        let text = include_str!("../../nvf-assets/src/sky_from.wesl");
        let from = text.split("const SKY_OVERHEAD: f32 = ").nth(1).and_then(|t| t.split(';').next()).and_then(|t| t.parse::<f32>().ok());
        assert_eq!(from, Some(crate::sky::SKY_DEPTH_FROM));
        for (name, text) in [("vegas_finish", include_str!("vegas_finish.wesl")), ("vegas_light", include_str!("vegas_light.wesl")), ("vegas_screen", include_str!("vegas_screen.wesl"))] {
            assert!(text.contains("sky_from(") && !text.contains("157500"), "{name}");
        }
        // Everything of a dome 350,000 units off at the horizon and 175,000 overhead is the sky, round (as the game's) or a
        // cone; and mountains 260,000 units off at the horizon are not.
        for i in 0..=90 {
            let (up, level) = (i as f32).to_radians().sin_cos();
            let round = 1.0 / ((level / 350_000.0).powi(2) + (up / 175_000.0).powi(2)).sqrt();
            let cone = 1.0 / (level / 350_000.0 + up / 175_000.0);
            let from = crate::sky::sky_from(up);
            assert!(from <= round.min(cone) * 0.901 && from >= crate::sky::SKY_DEPTH_FROM * 0.89, "{i}: {from}, {round}, {cone}");
        }
        assert!(crate::sky::sky_from(0.05) > 260_000.0);
    }

    #[test]
    fn the_glare_fades_at_the_horizon_and_at_night() {
        assert!((glare(0.7, 1.0) - 1.5).abs() < 1e-5 && glare(0.0, 1.0) == 0.0 && glare(0.5, 0.4) == 0.0);
        assert!(glare(0.1, 1.0) < glare(0.5, 1.0));
    }

    #[test]
    fn the_air_is_hottest_in_the_afternoon() {
        assert_eq!((day_heat(6.0, 7.0, 19.0), day_heat(14.5, 7.0, 19.0), day_heat(20.0, 7.0, 19.0)), (0.0, 1.0, 0.0));
        assert!(day_heat(12.0, 7.0, 19.0) > day_heat(9.0, 7.0, 19.0) && day_heat(17.0, 7.0, 19.0) < 1.0);
    }

    #[test]
    fn a_setting_sun_gives_redder_beams() {
        let warm = |v: Vec3| v.x / v.z;
        let sun = Vec3::new(1.0, 0.9, 0.8);
        assert!(warm(beam(sun, 0.02, 1.0)) > warm(beam(sun, 0.8, 1.0)));
        assert_eq!(beam(sun, 1.0, 1.0), sun * 2.0);
    }
}
