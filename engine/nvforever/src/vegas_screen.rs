//! Vegas Shaders' weather and camera effects over the finished picture (UNOFFICIAL port;
//! vegas_screen.wesl, docs/design/vegas-shaders.md): rain with the `vegas-materials` row, and
//! rows of their own for the fog, dust motes, gun smoke (vegas_smoke.rs), the sandstorm, falling
//! snow and motion blur, all off by default. One full-screen pass where the heat haze's runs, only while one of them
//! has something to draw.
use crate::fly::FlyCam;
use crate::graphics::Graphics;
use crate::sky::SkyState;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::tonemapping::tonemapping;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::pbr::{GpuLights, LightMeta, ShadowSamplers, ViewLightsUniformOffset, ViewShadowBindings};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::globals::{GlobalsBuffer, GlobalsUniform, VegasFrame};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_2d_array, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer};
use bevy::render::render_resource::{
    AddressMode, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState, ColorWrites, FilterMode,
    FragmentState, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, Sampler, SamplerBindingType,
    SamplerDescriptor, ShaderStages, ShaderType, TextureFormat, TextureSampleType,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use fnv_world::sky::{ColorType, Weather};
use nvf_assets::vegas_values::P;

/// WTHR DATA classification: Cloudy, Rainy, Snow.
const CLOUDY: u8 = 2;
const RAINY: u8 = 4;
const SNOW: u8 = 8;
/// The lamps that light the dust, and how far from the eye one may be.
const LAMPS: usize = 8;
const LAMP_REACH: f32 = 1500.0;
/// The motes' cells wrap at 64 of 40 units (vegas_screen.wesl `motes`).
const MOTES_WRAP: f32 = 64.0 * 40.0;

/// The pass's values on a camera (vegas_screen.wesl `Screen`, the same fields in order).
#[derive(Component, ExtractComponent, Clone, Copy, Default, ShaderType)]
#[extract_app(bevy::render::RenderApp)]
pub struct VegasScreen {
    pub amount: Vec4,
    pub proj: Vec4,
    pub right: Vec4,
    pub up: Vec4,
    pub back: Vec4,
    pub turn: Vec4,
    pub wind: Vec4,
    pub sun: Vec4,
    pub sun_light: Vec4,
    pub ambient: Vec4,
    pub snow: Vec4,
    pub fog: Vec4,
    pub fog_colour: Vec4,
    /// The sun as the fog glows round it (`GetSunColor` of its own disc); w: Vegas Shaders' light in the picture's units.
    pub fog_sun: Vec4,
    pub horizon: Vec4,
    pub motes: Vec4,
    pub motes_eye: Vec4,
    pub smoke: Vec4,
    pub smoke_ball: Vec4,
    pub flash: Vec4,
    pub gun: Vec4,
    pub gun_out: Vec4,
    pub gun_air: Vec4,
    pub air: [Vec4; AIR],
    pub lamps: [Vec4; LAMPS],
    pub lamp_light: [Vec4; LAMPS],
    pub puffs: [Vec4; crate::vegas_smoke::MOST],
    pub puff_look: [Vec4; crate::vegas_smoke::MOST],
    pub sparks: [Vec4; crate::vegas_smoke::SPARKS],
    pub spark_from: [Vec4; crate::vegas_smoke::SPARKS],
}

impl VegasScreen {
    fn draws(&self, early: bool) -> bool {
        // The fog is light that Vegas Shaders' exposure, bloom and curve take: while the port draws that curve, it comes before.
        let fog = self.fog.x > 0.0 && (self.horizon.w > 0.0) == early;
        if early {
            return fog;
        }
        self.amount.xyz().max_element() > 0.0 || self.turn.xy() != Vec2::ZERO || fog || self.motes.z > 0.0 || self.smoke.xyz().max_element() > 0.01 || self.gun.w > 0.004 || self.gun_air.xy().max_element() > 0.02
    }
}

/// Whether the look the graphics rows ask for has a part in the pass at all.
pub fn wanted(g: &Graphics) -> bool {
    nvf_assets::vegas_materials::enabled() || g.vegas_sandstorm || g.vegas_snow || g.vegas_motion_blur || g.vegas_fog || g.vegas_dust_motes || g.vegas_gun_smoke
}

/// A sandstorm by its editor id: one that holds one of the words of `Sandstorm.Main` Keyword.
fn storms(w: &Weather) -> bool {
    w.edid.as_deref().is_some_and(|id| {
        let id = id.to_ascii_lowercase();
        nvf_assets::vegas_values::text("Sandstorm.Main", "Keyword").to_ascii_lowercase().split(',').map(str::trim).any(|k| !k.is_empty() && id.contains(k))
    })
}

/// How much of the drawn sky a weather test holds for, across a fade.
fn share(sky: &SkyState, test: impl Fn(&Weather) -> bool) -> f32 {
    let now = f32::from(test(&sky.weather));
    sky.look.prev.as_ref().map_or(now, |p| {
        let before = f32::from(test(p));
        before + (now - before) * sky.look.fade.clamp(0.0, 1.0)
    })
}

/// What the light of the sun on things is times for grass and for the leaves of trees. New Vegas hands those the
/// weather's own sunlight (`TESR_SunColor`; GpuDrivenWorld.cpp's frame of the grass), without the Sunlight Dimmer that
/// it has on everything else, three times and more as stored, and with dimmers of their own: grass's a plain number
/// (GRASS23x000.vso `AddlParams`), leaves' decoded with their light (STLEAF001.vso `SunScale`, Leaf.hlsl).
pub(crate) fn plants(sky: &SkyState) -> [f32; 2] {
    use fnv_world::imagespace::{HDR_GRASS_DIMMER, HDR_TREE_DIMMER};
    if sky.interior.is_some() || !crate::vegas_level::on() {
        return [1.0; 2];
    }
    let own = |which| sky.dimmer(which).unwrap_or(1.0).clamp(0.0, 8.0);
    [own(HDR_GRASS_DIMMER), crate::vegas_level::decoded(own(HDR_TREE_DIMMER))].map(|k| k * crate::vegas_level::undimmed(sky, true))
}

/// The turn (degrees a 60th of a second; yaw, pitch) the blur takes from a frame's: one under
/// `cut` (squared) is left alone.
fn turn_step(turn: Vec2, dt: f32, cut: f32) -> Vec2 {
    if dt <= 0.0 {
        return Vec2::ZERO;
    }
    let t = turn / (dt * 60.0);
    if t.length_squared() < cut { Vec2::ZERO } else { t }
}

/// A 0..255 display colour as linear light.
fn linear(bytes: [f32; 3]) -> Vec3 {
    Vec3::from(bytes.map(|b| (b / 255.0).clamp(0.0, 1.0).powf(2.2)))
}

/// How much of the game's own fog is drawn under Vegas Shaders' (its `GameFogFloor`; the effect takes
/// the place of the game's outdoors), and where it starts instead of the weather's own place.
static GAME_FOG: [std::sync::atomic::AtomicU32; 2] = [std::sync::atomic::AtomicU32::new(0x3f80_0000), std::sync::atomic::AtomicU32::new(0xbf80_0000)];

/// (sky.rs `apply_cell_fog_scaled`): the share of the game's fog to draw, and its start.
pub fn game_fog() -> (f32, Option<f32>) {
    let [share, from] = [0, 1].map(|i| f32::from_bits(GAME_FOG[i].load(std::sync::atomic::Ordering::Relaxed)));
    (share, (from >= 0.0).then_some(from))
}

fn set_game_fog(share: f32, from: f32) {
    GAME_FOG[0].store(share.clamp(0.0, 1.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
    GAME_FOG[1].store(from.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

const AIR: usize = 15;

/// What the fog is made for: the hour, how much of a day it is, the weather's fog (start, end, power)
/// and whether it hides the sky; the colours, linear.
#[derive(Clone, Copy)]
struct Hour {
    outdoors: bool,
    clock: f32,
    day: f32,
    weather: Option<(f32, f32, f32)>,
    overcast: f32,
    fog: Vec3,
    sky: Vec3,
    moon: f32,
    seconds: f32,
    eye: f32,
    /// How many lamps the haze has.
    lamps: usize,
    /// How far off the game's picture ends ([`picture_end`]).
    end: f32,
    /// The weather's sun glare ([`crate::sky::SkyState::sun_glare`]).
    glare: f32,
}

/// How far off New Vegas' picture ends, by which Vegas Shaders measures its fog (`TESR_CameraData.y`): its far plane
/// outdoors [observed: the logs of Vegas Shaders 1.1.8 in the player's game, "farZ 353840"], and in a room whose fog
/// has a clip distance that, which the camera here has too (`far`).
fn picture_end(far: f32, outdoors: bool) -> f32 {
    const FAR: f32 = 353_840.0;
    if outdoors { FAR } else { far.clamp(1.0, FAR) }
}

/// The fog's values as vegas_screen.wesl `fog` takes them (VolumetricFog.cpp `UpdateConstants`).
fn air(h: &Hour) -> ([Vec4; AIR], Vec4) {
    let smooth = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let pick = |out: P, room: P| if h.outdoors { out.v() } else { room.v() };
    let end = h.end;
    let night = if h.outdoors { 1.0 - h.day } else { 0.0 };
    let by_night = |scale: P| 1.0 + (scale.v() - 1.0) * night;
    let (near, far, power) = h.weather.unwrap_or((end, end, 1.0));
    // The weather's own fog as a density, and how much this one follows it: more in foggy weather.
    let hazy = if h.weather.is_some() { (((1.0 - far / end).clamp(0.0, 1.0) + (1.0 - near / end).clamp(0.0, 1.0)) / 2.0).powi(2) / (power + 1.0) } else { 0.0 };
    let mut follows = pick(P::FogWeather, P::FogRoomCell);
    if h.outdoors && P::FogFoggy.v() >= 0.0 {
        let foggy = P::FogFoggyFar.v().max(100.0);
        let clear = P::FogClearFar.v().max(foggy + 100.0);
        follows = mix(follows, P::FogFoggy.v(), smooth(0.0, 1.0, (clear.ln() - far.max(1.0).ln()) / (clear.ln() - foggy.ln())));
    }
    let noon = 1.0 - ((h.clock - 12.0).abs() / 6.0).min(1.0);
    let base = pick(P::FogBase, P::FogRoomBase) * if h.outdoors { (1.0 - P::FogNoon.v() * noon) * by_night(P::FogNightThick) } else { 1.0 };
    let dawn = if h.outdoors { P::FogDawn.v() * (h.day * std::f32::consts::PI).sin().max(0.0) } else { 0.0 };
    let bent = mix(1.0, power, follows.clamp(0.0, 1.0));
    let mut start = pick(P::FogStart, P::FogRoomStart);
    if h.outdoors && P::FogNightStart.v() >= 0.0 {
        start = mix(start, P::FogNightStart.v(), night);
    }
    let toward = pick(P::FogWind, P::FogRoomWind).to_radians();
    let drift = Vec2::new(toward.cos(), -toward.sin()) * (40.0 * pick(P::FogSpeed, P::FogRoomSpeed) * by_night(P::FogNightSpeed) * h.seconds);
    let kind = if P::FogOld.on() || P::FogOldest.on() { 3.0 } else if P::FogKind.v() > 0.5 { 2.0 } else { 1.0 };
    let layer = h.outdoors && kind < 1.5 && P::FogLayer.on();
    let layer_at = P::FogLayerAt.v() + if P::FogLayerEye.on() { h.eye } else { 0.0 };
    let ground = -10_000.0 + 1000.0 * (pick(P::FogGround, P::FogRoomGround) + if h.outdoors { P::FogNightGround.v() * night } else { 0.0 });
    let bend = 1.5 / (bent * (pick(P::FogHigh, P::FogRoomHigh) * by_night(P::FogNightHigh)).max(0.01)) * 1.0e-4;
    let hides = pick(P::FogHides, P::FogRoomHides) * by_night(P::FogNightHides);
    let glows = pick(P::FogGlows, P::FogRoomGlows) * by_night(P::FogNightGlows);
    let tint = Vec3::ONE.lerp(Vec3::new(P::FogNightRed.v(), P::FogNightGreen.v(), P::FogNightBlue.v()), night);
    let amount = pick(P::FogAmount, P::FogRoom) * by_night(P::FogNightAmount);
    // The glow round the sun: by the weather's own glare, about a fifth in New Vegas, and today's fog has a quarter of
    // that under clouds and in rain.
    let glow = if kind > 2.5 {
        h.glare * P::FogOldSun.v()
    } else {
        h.glare * P::LightScale.at(night, !h.outdoors) * if kind > 1.5 { 1.0 } else { P::FogSun.v() * mix(1.0, 0.25, h.overcast) * P::MapSky.at(night, false) }
    };
    // How much of the sky it goes over: all of it under an overcast that is let, else what is dark of it.
    let covers = mix(h.overcast, 1.0, night * f32::from(P::FogNightSky.on()));
    let gather = mix(8.0, 1.0, P::FogGather.v());
    // The air's light: the sky's, no darker at night than the moon's in it.
    let sky = h.sky.max(Vec3::new(0.55, 0.7, 1.0) * (0.01 * h.moon * P::FogNightLight.v() * night));
    let ambient = sky.lerp(h.sky.lerp(h.fog, if kind > 1.5 { 0.0 } else { P::FogHue.v() }), follows.clamp(0.0, 1.0));
    let share = |at: P, by: f32| if at.v() >= 0.0 { (at.v() / end).clamp(0.0, 0.999) } else { by };
    let own = Vec3::new(P::FogTintRed.v(), P::FogTintGreen.v(), P::FogTintBlue.v()).powf(2.2);
    let away = (sky * 2.0).lerp(own, P::FogTintOwn.v());
    let away_day = smooth(0.1, P::FogTintDay.v().max(0.11), h.day);
    // The old fog.
    let old = {
        let weak = P::FogOldest.on();
        let sunset = if h.outdoors { (h.day * std::f32::consts::PI).sin().max(0.0) * 0.001 } else { 0.0 };
        let strength = pick(P::FogOldBase, P::FogRoomOldBase) + follows * hazy + sunset;
        let dark = if h.outdoors { 1.0 - smooth(0.1, 0.6, h.day) } else { 0.0 };
        let curve = power * follows.clamp(0.0, 1.0) + (1.0 - follows.clamp(0.0, 1.0));
        let curve = curve / mix(pick(P::FogOldRoll, P::FogRoomOldRoll), 1.0 / P::FogOldNight.v().max(0.001), dark).max(0.01);
        [
            Vec4::new(strength, (pick(P::FogGlows, P::FogRoomGlows) * 0.1 + sunset) * 1.0, pick(P::FogHides, P::FogRoomHides) * 0.1, curve),
            Vec4::new(pick(P::FogPlainHigh, P::FogRoomPlainHigh) * 1.5, pick(P::FogPlainMuch, P::FogRoomPlainMuch), if h.outdoors { P::FogPlainSky.v() } else { 0.0 }, pick(P::FogColour, P::FogRoomColour)),
            Vec4::new(
                pick(P::FogOldThick, P::FogRoomOldThick) * if weak { 0.001 } else { 1.0 },
                pick(P::FogOldFall, P::FogRoomOldFall).max(0.001),
                pick(P::FogOldHigh, P::FogRoomOldHigh),
                pick(P::FogOldDist, P::FogRoomOldDist).max(0.001),
            ),
            Vec4::new(
                if weak { pick(P::FogColour, P::FogRoomColour) } else { pick(P::FogOldColour, P::FogRoomOldColour) },
                0.1 * if weak { pick(P::FogGlows, P::FogRoomGlows) } else { pick(P::FogOldGlow, P::FogRoomOldGlow) },
                if h.outdoors { 2.0 * P::FogOldSky.v() } else { 0.0 },
                pick(P::FogOldMuch, P::FogRoomOldMuch),
            ),
        ]
    };
    let out = [
        Vec4::new(base, dawn + follows * hazy, pick(P::FogPatches, P::FogRoomPatches) * by_night(P::FogNightPatches), pick(P::FogScale, P::FogRoomScale) / 1500.0),
        Vec4::new(drift.x, drift.y, start.max(0.0), bent),
        Vec4::new(pick(P::FogBends, P::FogRoomBends), bend, ground, if h.outdoors { P::FogLeast.v() } else { 0.0 }),
        Vec4::new(layer_at, if layer { 1.0 / P::FogLayerThin.v().max(50.0) } else { 0.0 }, hides, glows),
        tint.extend(amount.clamp(0.0, 1.0)),
        Vec4::new(pick(P::FogColour, P::FogRoomColour), covers, gather, if h.outdoors { P::FogEdge.v() } else { 0.0 }),
        away.extend(P::FogTint.v() * away_day),
        Vec4::new(share(P::FogTintAt, P::FogTintFrom.v().min(0.999)), share(P::FogFarAt, (-4.0 * P::FogFar.v().clamp(1.0e-8, 1.0)).exp()), if h.outdoors { P::FogFarBlend.v() } else { 0.0 }, P::FogFarHigh.v()),
        h.fog.extend(kind),
        Vec4::new(h.glare, 0.0, glow, f32::from(h.outdoors)),
        Vec4::new(if !h.outdoors && P::HazeOn.on() { P::HazeMuch.v() } else { 0.0 }, P::HazeCore.v(), P::HazeForward.v(), h.lamps as f32),
        old[0],
        old[1],
        old[2],
        old[3],
    ];
    (out, ambient.extend(0.0))
}

/// The lamps nearest the eye whose light comes within `far` of it, as the shader takes them:
/// from the eye with their reach, and their colour at its brightest channel 1.
fn nearest(mut lamps: Vec<(Vec3, f32, Vec3)>, far: f32) -> ([Vec4; LAMPS], [Vec4; LAMPS], usize) {
    lamps.retain(|(at, reach, light)| *reach > 0.0 && light.max_element() > 0.0 && at.length() - reach < far && at.length() < LAMP_REACH);
    lamps.sort_by(|a, b| a.0.length_squared().total_cmp(&b.0.length_squared()));
    lamps.truncate(LAMPS);
    let mut out = ([Vec4::ZERO; LAMPS], [Vec4::ZERO; LAMPS], lamps.len());
    for (i, (at, reach, light)) in lamps.into_iter().enumerate() {
        out.0[i] = at.extend(reach);
        out.1[i] = (light / light.max_element()).extend(0.0);
    }
    out
}

/// How much the lamps `nearest` chose light a puff `at` (from the eye).
fn lamplight(at: Vec3, lamps: &[Vec4; LAMPS], light: &[Vec4; LAMPS]) -> f32 {
    let one = |(l, c): (&Vec4, &Vec4)| {
        let x = (at.distance(l.truncate()) / l.w.max(1.0)).min(1.0);
        (1.0 - x * x).powi(2) * c.truncate().dot(Vec3::new(0.2126, 0.7152, 0.0722))
    };
    (lamps.iter().zip(light).map(one).sum::<f32>() * 0.35).min(0.6)
}

/// A ball round every puff.
fn ball(puffs: &[(Vec4, Vec4)]) -> Vec4 {
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for (p, _) in puffs {
        lo = lo.min(p.truncate() - p.w * 1.45);
        hi = hi.max(p.truncate() + p.w * 1.45);
    }
    if puffs.is_empty() { Vec4::ZERO } else { ((lo + hi) * 0.5).extend((hi - lo).length() * 0.5) }
}

#[derive(Default)]
pub(crate) struct Follow {
    /// How far the motes' air has drifted, and their clock.
    drift: Vec3,
    clock: f32,
    storm: f32,
    /// Last frame's yaw and pitch, and the last two turns.
    angles: Option<Vec2>,
    turns: [Vec2; 2],
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn follow(
    sky: Option<Res<SkyState>>,
    time: Res<Time<Virtual>>,
    graphics: Res<Graphics>,
    control: Option<Res<nvf_play::control::PlayerControl>>,
    (mut frame, frontier): (Option<ResMut<VegasFrame>>, Option<Res<crate::frontier_weather::FrontierWeather>>),
    smoke: Option<Res<crate::vegas_smoke::GunSmoke>>,
    points: Query<(&GlobalTransform, &PointLight, Option<&InheritedVisibility>)>,
    mut cams: Query<(&GlobalTransform, &Projection, &Camera, &mut VegasScreen), With<FlyCam>>,
    mut st: Local<Follow>,
) {
    let (Some(sky), Ok((gt, Projection::Perspective(p), camera, mut out))) = (sky, cams.single_mut()) else {
        *st = Follow::default();
        return;
    };
    let dt = time.delta_secs();
    let rotation = gt.compute_transform().rotation;
    let outdoors = sky.interior.is_none();
    let forced = |p: P, by: f32| if p.on() { 1.0 } else { by };
    let to = if outdoors && graphics.vegas_sandstorm { forced(P::StormForce, share(&sky, storms)) } else { 0.0 };
    let fade = P::StormFade.v() * dt;
    st.storm = if outdoors { st.storm + (to - st.storm).clamp(-fade, fade) } else { 0.0 };
    if let Some(f) = frame.as_deref_mut() {
        f.air.x = st.storm;
        f.air.z = crate::vegas_level::undimmed(&sky, false);
        [f.air.y, f.air.w] = plants(&sky);
    }
    let snow = if outdoors && graphics.vegas_snow { forced(P::SnowForce, share(&sky, |w| w.classification & SNOW != 0)) } else { 0.0 };
    let rain = frame.as_deref().map_or(0.0, |f| f.wet.z);
    // Drops and flakes in the world itself take the place of these (vegas_drops.rs).
    let (rain, snow) = if P::FallOn.on() || frontier.is_some_and(|f| f.now().is_some()) { (0.0, 0.0) } else { (rain, if crate::vegas_drops::flakes(graphics.vegas_snow) { 0.0 } else { snow }) };

    // The mean of this turn and the two before, as texels of the picture.
    let (yaw, pitch, _) = rotation.to_euler(EulerRot::YXZ);
    let angles = Vec2::new(yaw, pitch).map(f32::to_degrees);
    let first_person = control.as_deref().is_some_and(|c| !c.third_person_view());
    let mut turn = st.angles.map_or(Vec2::ZERO, |last| {
        let t = last - angles;
        Vec2::new((t.x + 180.0).rem_euclid(360.0) - 180.0, t.y)
    });
    let [blurs, scale, cut, most, wide] = if first_person {
        [P::BlurFirst, P::BlurFirstScale, P::BlurFirstCut, P::BlurFirstMost, P::BlurFirstWide]
    } else {
        [P::BlurThird, P::BlurThirdScale, P::BlurThirdCut, P::BlurThirdMost, P::BlurThirdWide]
    };
    turn = if graphics.vegas_motion_blur && blurs.on() { turn_step(turn, dt, cut.v()) } else { Vec2::ZERO };
    let mean = (turn + st.turns[0] + st.turns[1]) / 3.0;
    st.turns = [turn, st.turns[0]];
    st.angles = Some(angles);
    let size = camera.physical_viewport_size().map_or(Vec2::new(1920.0, 1080.0), |s| s.as_vec2()).max(Vec2::ONE);
    let blur = mean.clamp(Vec2::splat(-most.v()), Vec2::splat(most.v())) * scale.v() / size;

    let py = 1.0 / (p.fov * 0.5).tan().max(1e-4);
    let eye = gt.translation();
    let wind = crate::tree::wind_vector(&sky);
    let level = Vec3::new(wind.x, 0.0, wind.z).try_normalize().unwrap_or(Vec3::X);
    let sun_height = crate::sky::sun_height_and_fade(&sky).0;
    let sunlight = crate::vegas_sun::effects_light(&sky);
    let ambient = match &sky.interior {
        Some(cell) => linear(cell.ambient.map(f32::from)),
        None => linear(sky.color_bytes(ColorType::Ambient)),
    };
    let fog = linear(sky.color_bytes(ColorType::Fog));
    // The fog, outdoors. `day` rises while the sun climbs its first 15 degrees.
    let day = (sun_height * 4.0).clamp(0.0, 1.0);
    // The sky at the horizon as it is drawn, in Vegas Shaders' units.
    let horizon = crate::vegas_sky::look(&sky).map_or_else(|| linear(sky.color_bytes(ColorType::Horizon)), |l| l.shown(Vec3::new(-l.sun_dir.z, 0.07, l.sun_dir.x).normalize_or(Vec3::X)) / crate::vegas_level::ours(&sky));
    // Dust in the lamps' light: the air moves about 5 units a second, a little upward.
    let (mut lamps, mut lamp_light, mut lit) = ([Vec4::ZERO; LAMPS], [Vec4::ZERO; LAMPS], 0);
    let (drawn, flash) = smoke.as_deref().map(|s| s.draw()).unwrap_or_default();
    let hazy = graphics.vegas_fog && !outdoors && P::HazeOn.on() && P::HazeMuch.v() > 0.0;
    let motes = graphics.vegas_dust_motes && if outdoors { P::MotesOut.on() } else { P::MotesIn.on() };
    if motes {
        let pace = P::MotesDrift.v() * dt;
        st.drift = (st.drift + Vec3::new(4.2, 1.5, 2.4) * pace).rem_euclid(Vec3::splat(MOTES_WRAP));
        st.clock = (st.clock + pace / 40.0).fract();
    }
    let stormy = st.storm > 0.0 && P::StormLamps.v() > 0.0;
    if motes || hazy || stormy || !drawn.is_empty() {
        // A lamp behind the eye lights the air before it too. (`ViewVisibility` is cleared at
        // some point of this schedule and not yet set again.)
        let near = points.iter().filter(|(_, l, seen)| l.intensity > 0.0 && seen.is_none_or(|v| v.get()));
        let near = near.map(|(g, l, _)| {
            let c = l.color.to_linear();
            (g.translation() - eye, l.range, Vec3::new(c.red, c.green, c.blue))
        });
        (lamps, lamp_light, lit) = nearest(near.collect(), if hazy || stormy { P::MotesFar.v().max(4000.0) } else { P::MotesFar.v() });
    }
    let storm_lamps = if stormy { lit } else { 0 };
    // The fog, and how much of the game's own is drawn under it.
    let night_floor = 1.0 + (P::FogNightFloor.v() - 1.0) * (1.0 - day);
    match (graphics.vegas_fog, outdoors) {
        (true, true) => set_game_fog(P::FogFloor.v() * night_floor, P::FogFloorFrom.v()),
        (true, false) => set_game_fog(P::FogRoomFloor.v(), P::FogRoomFloorFrom.v()),
        _ => set_game_fog(1.0, -1.0),
    }
    let phase = if outdoors { crate::vegas_sun::moon_share(&sky) } else { 0.0 };
    let hour = Hour {
        outdoors,
        clock: sky.hour,
        day,
        weather: match &sky.interior {
            Some(cell) => (cell.fog_far > cell.fog_near.max(0.0) + 1.0).then_some((cell.fog_near, cell.fog_far, cell.fog_power)),
            None => sky.fog().map(|(near, far, _)| (near, far, sky.fog_power())),
        },
        overcast: share(&sky, |w| w.rainy && P::FogRainSky.on() || w.classification & RAINY != 0 && P::FogRainSky.on() || w.classification & CLOUDY != 0 && P::FogCloudSky.on()),
        fog: match &sky.interior {
            Some(cell) => linear(cell.fog_color.map(f32::from)),
            None => fog,
        },
        sky: if outdoors { horizon } else { ambient },
        moon: phase,
        seconds: time.elapsed_secs_wrapped(),
        eye: eye.y,
        lamps: if hazy { lit.min(P::HazeLamps.v() as usize) } else { 0 },
        end: picture_end(p.far, outdoors),
        glare: sky.sun_glare(),
    };
    let lit = if motes { lit } else { 0 };
    let (mut puffs, mut puff_look) = ([Vec4::ZERO; crate::vegas_smoke::MOST], [Vec4::ZERO; crate::vegas_smoke::MOST]);
    for (i, (at, look)) in drawn.iter().enumerate().take(crate::vegas_smoke::MOST) {
        (puffs[i], puff_look[i]) = (*at, look.truncate().extend(lamplight(at.truncate() - eye, &lamps, &lamp_light)));
    }
    let (mut sparks, mut spark_from, mut many) = ([Vec4::ZERO; crate::vegas_smoke::SPARKS], [Vec4::ZERO; crate::vegas_smoke::SPARKS], 0);
    let (mut gun, mut room) = (crate::vegas_smoke::Gun::default(), 0.0);
    if let Some(s) = smoke.as_deref().filter(|_| graphics.vegas_gun_smoke) {
        for (i, (at, from)) in s.sparks().enumerate().take(sparks.len()) {
            (sparks[i], spark_from[i], many) = (at, from, i + 1);
        }
        (gun, room) = (s.gun(), s.room());
    }
    *out = VegasScreen {
        amount: Vec4::new(st.storm, rain, snow, p.near),
        proj: Vec4::new(py / p.aspect_ratio.max(1e-3), py, picture_end(p.far, outdoors), time.elapsed_secs_wrapped()),
        right: (rotation * Vec3::X).extend(eye.x),
        up: (rotation * Vec3::Y).extend(eye.y),
        back: (rotation * Vec3::Z).extend(eye.z),
        turn: Vec4::new(blur.x, blur.y, P::StormCalm.v() + (P::StormSpeed.v() - P::StormCalm.v()) * wind.w.clamp(0.0, 1.0), 5.0 * wide.v() * wide.v()),
        wind: level.extend(0.0),
        sun: sky.sun_dir().normalize_or(Vec3::Y).extend(if outdoors { day } else { 0.0 }),
        sun_light: sunlight.extend(0.0),
        ambient: (fog * 0.6 + ambient * 0.4).extend(0.0),
        snow: ambient.max(sunlight).extend(0.0),
        fog: Vec4::new(f32::from(graphics.vegas_fog), day, 0.0, 0.0),
        fog_colour: Vec4::ZERO,
        fog_sun: (crate::vegas_finish::beam(linear(sky.color_bytes(if P::SkyDisk.on() { ColorType::Sun } else { ColorType::Sunlight })), sky.sun_dir().y.max(0.0), day)).extend(crate::vegas_level::ours(&sky)),
        air: Default::default(),
        horizon: horizon.extend(crate::vegas_level::exposed(&sky)),
        motes: Vec4::new(if motes { P::MotesMany.v() } else { 0.0 }, st.clock, lit as f32, 2.0 / (py * size.y)),
        motes_eye: (eye - st.drift).rem_euclid(Vec3::splat(MOTES_WRAP)).extend(storm_lamps as f32),
        smoke: Vec4::new(drawn.len().min(crate::vegas_smoke::MOST) as f32, room, many as f32, 0.0),
        smoke_ball: ball(&drawn),
        flash,
        gun: gun.muzzle,
        gun_out: gun.out,
        gun_air: gun.shimmer,
        lamps,
        lamp_light,
        puffs,
        puff_look,
        sparks,
        spark_from,
    };
    if graphics.vegas_fog {
        (out.air, out.fog_colour) = air(&hour);
    }
}

#[derive(Resource)]
pub(crate) struct ScreenPipelines {
    /// With a single-sampled and a multisampled depth.
    layouts: [BindGroupLayoutDescriptor; 2],
    sampler: Sampler,
    base: RenderPipelineDescriptor,
    /// The sun's shadow maps, for its light in the fog.
    lights: BindGroupLayoutDescriptor,
    /// Without the sun's shadow maps and with them, then the fog alone before Vegas Shaders' curve, likewise.
    ids: HashMap<(TextureFormat, bool), [CachedRenderPipelineId; 4]>,
}

#[derive(Component)]
pub(crate) struct ScreenView {
    pipelines: [CachedRenderPipelineId; 4],
    multi: bool,
    format: TextureFormat,
}

fn init_pipelines(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>, fullscreen: Res<FullscreenShader>) {
    let layout = |multi: bool| {
        let depth = if multi { texture_depth_2d_multisampled() } else { texture_depth_2d() };
        BindGroupLayoutDescriptor::new(
            "vegas_screen_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    uniform_buffer::<VegasScreen>(true),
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
        label: Some("vegas_screen_pipeline".into()),
        layout: vec![layouts[0].clone()],
        vertex: fullscreen.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: assets.load("embedded://nvforever/vegas_screen.wesl"),
            entry_point: Some("vegas_screen".into()),
            shader_defs: vec!["NVF_VEGAS_FRAME".into()],
            ..default()
        }),
        ..default()
    };
    let comparison = bevy::render::render_resource::binding_types::sampler(SamplerBindingType::Comparison);
    let lights = BindGroupLayoutDescriptor::new(
        "vegas_screen_lights_layout",
        &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (uniform_buffer::<GpuLights>(true), texture_2d_array(TextureSampleType::Depth), comparison)),
    );
    commands.insert_resource(ScreenPipelines { layouts, sampler, base, lights, ids: HashMap::default() });
}

fn prepare(mut commands: Commands, cache: Res<PipelineCache>, mut pipelines: ResMut<ScreenPipelines>, views: Query<(Entity, &ExtractedView, &Msaa), With<VegasScreen>>) {
    for (entity, view, msaa) in &views {
        let multi = msaa.samples() > 1;
        let format = view.target_format;
        let ids = match pipelines.ids.get(&(format, multi)) {
            Some(ids) => *ids,
            None => {
                let ids = [(false, false), (true, false), (false, true), (true, true)].map(|(shadows, early)| {
                    let mut d = pipelines.base.clone();
                    d.layout = vec![pipelines.layouts[multi as usize].clone()];
                    if shadows {
                        d.layout.push(pipelines.lights.clone());
                    }
                    if let Some(f) = d.fragment.as_mut() {
                        f.targets = vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })];
                        if multi {
                            f.shader_defs.push("MULTISAMPLED".into());
                        }
                        if early {
                            f.shader_defs.push("EARLY".into());
                        }
                        if shadows {
                            f.shader_defs.push("SUN_SHADOWS".into());
                        }
                    }
                    cache.queue_render_pipeline(d)
                });
                pipelines.ids.insert((format, multi), ids);
                ids
            }
        };
        commands.entity(entity).insert(ScreenView { pipelines: ids, multi, format });
    }
}

/// `BEFORE` Vegas Shaders' curve, or after the tone mapping.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn screen_pass<const BEFORE: bool>(
    view: ViewQuery<(
        &ViewTarget,
        &DynamicUniformIndex<VegasScreen>,
        &VegasScreen,
        &ScreenView,
        &ViewPrepassTextures,
        Option<&ViewShadowBindings>,
        Option<&ViewLightsUniformOffset>,
    )>,
    (light_meta, samplers): (Option<Res<LightMeta>>, Option<Res<ShadowSamplers>>),
    pipelines: Res<ScreenPipelines>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<VegasScreen>>,
    globals: Res<GlobalsBuffer>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, index, screen, sv, prepass, shadows, offset) = view.into_inner();
    if !screen.draws(BEFORE) || crate::ssao::depth_multisampled(prepass) != Some(sv.multi) || !crate::ssao::format_matches(target, sv.format) {
        return;
    }
    let Some(depth) = prepass.depth_only_view() else { return };
    // The sun's shadow maps, where the fog's sunlight asks for them.
    let lights = match (shadows, offset, samplers.as_deref(), light_meta.as_deref().and_then(|m| m.view_gpu_lights.binding())) {
        (Some(shadows), Some(offset), Some(samplers), Some(lights)) if (screen.horizon.w > 0.0) == BEFORE && screen.fog.x > 0.0 && P::FogShadow.v() > 0.0 => {
            let layout = cache.get_bind_group_layout(&pipelines.lights);
            let entries = &BindGroupEntries::sequential((lights, &shadows.directional_light_depth_texture_view, &samplers.directional_light_comparison_sampler));
            cache.get_render_pipeline(sv.pipelines[1 + 2 * usize::from(BEFORE)]).map(|p| (p, device.create_bind_group("vegas_screen_lights_bind_group", &layout, entries), offset.offset))
        }
        _ => None,
    };
    let Some(pipeline) = lights.as_ref().map(|l| l.0).or_else(|| cache.get_render_pipeline(sv.pipelines[2 * usize::from(BEFORE)])) else { return };
    let (Some(binding), Some(globals)) = (uniforms.uniforms().binding(), globals.buffer.binding()) else { return };
    let post = target.post_process_write();
    let layout = cache.get_bind_group_layout(&pipelines.layouts[sv.multi as usize]);
    let bind_group = device.create_bind_group("vegas_screen_bind_group", &layout, &BindGroupEntries::sequential((post.source, &pipelines.sampler, binding, depth, globals)));
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("vegas_screen_pass"),
        color_attachments: &[Some(RenderPassColorAttachment { view: post.destination, depth_slice: None, resolve_target: None, ops: Operations::default() })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind_group, &[index.index()]);
    if let Some((_, group, offset)) = &lights {
        pass.set_bind_group(1, group, &[*offset]);
    }
    pass.draw(0..3, 0..1);
}

pub struct VegasScreenPlugin;

impl Plugin for VegasScreenPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vegas_screen.wesl");
        app.add_plugins((ExtractComponentPlugin::<VegasScreen>::default(), UniformComponentPlugin::<VegasScreen>::default()))
            .add_systems(PostUpdate, follow.after(bevy::camera::CameraUpdateSystems).after(bevy::transform::TransformSystems::Propagate));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app.add_systems(RenderStartup, init_pipelines).add_systems(Render, prepare.in_set(RenderSystems::PrepareResources)).add_systems(
            Core3d,
            screen_pass::<true>
                .in_set(Core3dSystems::PostProcess)
                .after(crate::vegas_light::light_pass)
                .before(crate::vegas_finish::finish_pass::<true>),
        );
        render_app.add_systems(
            Core3d,
            screen_pass::<false>
                .in_set(Core3dSystems::PostProcess)
                .after(tonemapping)
                .after(crate::ssao::ao_pass)
                .after(crate::taa::taa_pass)
                .after(bevy::anti_alias::fxaa::fxaa)
                .after(bevy::anti_alias::smaa::smaa)
                .after(crate::shafts::shafts_pass)
                .after(crate::heat_haze::heat_pass)
                .before(crate::post::post_pass)
                .before(crate::imagespace::blur_pass),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_storm_goes_by_its_name() {
        let named = |id: &str| Weather { edid: Some(id.into()), ..default() };
        assert!(storms(&named("HVDustStorm")) && storms(&named("NVWastelandSandstorm")));
        assert!(!storms(&named("NVWastelandClear")) && !storms(&Weather::default()));
    }

    #[test]
    fn only_a_fast_turn_blurs_and_the_frame_rate_does_not_matter() {
        assert_eq!(turn_step(Vec2::new(3.0, 0.0), 1.0 / 60.0, 15.0), Vec2::ZERO);
        let slow = turn_step(Vec2::new(10.0, 0.0), 1.0 / 30.0, 15.0);
        let fast = turn_step(Vec2::new(2.5, 0.0), 1.0 / 120.0, 15.0);
        assert!((slow - fast).length() < 1e-3 && (slow.x - 5.0).abs() < 1e-3);
        assert_eq!(turn_step(Vec2::X, 0.0, 15.0), Vec2::ZERO);
    }

    #[test]
    fn the_pass_runs_only_with_something_to_draw() {
        assert!(!VegasScreen { amount: Vec4::new(0.0, 0.0, 0.0, 10.0), ..default() }.draws(false));
        assert!(VegasScreen { amount: Vec4::new(0.0, 0.2, 0.0, 10.0), ..default() }.draws(false));
        assert!(VegasScreen { smoke: Vec4::X, ..default() }.draws(false) && VegasScreen { fog: Vec4::X, ..default() }.draws(false));
        let early = VegasScreen { fog: Vec4::X, horizon: Vec4::W, ..default() };
        assert!(early.draws(true) && !early.draws(false), "the fog comes before Vegas Shaders' curve");
        assert!(VegasScreen { turn: Vec4::new(0.0, 0.01, 0.0, 0.0), ..default() }.draws(false));
    }

    fn at(clock: f32, day: f32, weather: Option<(f32, f32, f32)>) -> [Vec4; AIR] {
        air(&Hour { outdoors: true, clock, day, weather, overcast: 0.0, fog: Vec3::splat(0.3), sky: Vec3::splat(0.5), moon: 0.0, seconds: 0.0, eye: 0.0, lamps: 0, end: 353_840.0, glare: 0.0 }).0
    }

    #[test]
    fn the_fog_thins_at_noon_and_thickens_at_dawn() {
        let (noon, night) = (at(12.0, 1.0, None), at(0.0, 0.0, None));
        assert!((noon[0].x - 0.1).abs() < 1e-6 && (night[0].x - 0.2).abs() < 1e-6 && noon[0].y.abs() < 1e-6);
        assert!((at(6.5, 0.5, None)[0].y - 0.3).abs() < 1e-6);
        // A clear weather's fog begins far off, a thick one's near.
        let hazy = |far: f32| at(12.0, 1.0, Some((0.0, far, 1.0)))[0].y;
        assert!((hazy(200_000.0) - 0.129).abs() < 1e-2 && hazy(10_000.0) > 0.2, "{} {}", hazy(200_000.0), hazy(10_000.0));
        // The height curve over the Mojave, and the horizon softened from 3 percent of the way on.
        assert!((noon[2].y - 3.0e-6).abs() < 1e-9 && noon[2].z == -7000.0 && (noon[7].y - 0.0273).abs() < 1e-3);
        // Indoors its own.
        let room = air(&Hour { outdoors: false, clock: 12.0, day: 1.0, weather: None, overcast: 0.0, fog: Vec3::ZERO, sky: Vec3::ONE, moon: 0.0, seconds: 0.0, eye: 0.0, lamps: 3, end: 353_840.0, glare: 0.0 }).0;
        assert!((room[0].x - 0.3).abs() < 1e-6 && room[7].z == 0.0 && room[10].x == 0.0 && (room[4].w - 0.25).abs() < 1e-6);
    }

    #[test]
    fn the_glow_round_the_sun_is_by_the_weathers_glare() {
        let hour = |glare: f32, overcast: f32| Hour { outdoors: true, clock: 9.0, day: 1.0, weather: None, overcast, fog: Vec3::splat(0.3), sky: Vec3::splat(0.5), moon: 0.0, seconds: 0.0, eye: 0.0, lamps: 0, end: 353_840.0, glare };
        let glow = |glare: f32, overcast: f32| air(&hour(glare, overcast)).0[9].z;
        let clear = glow(54.0 / 255.0, 0.0);
        // About a fifth of the page's own strength in New Vegas' weathers, a quarter of that under clouds.
        assert!(clear > 0.0 && clear < 0.5 * P::FogSun.v(), "{clear}");
        assert!((glow(54.0 / 255.0, 1.0) / clear - 0.25).abs() < 1e-3 && (glow(108.0 / 255.0, 0.0) / clear - 2.0).abs() < 1e-3);
        assert_eq!(glow(0.0, 0.0), 0.0);
        // The fog is measured by the game's far plane outdoors, whatever the camera's is here.
        assert_eq!((picture_end(400_000.0, true), picture_end(5000.0, false)), (353_840.0, 5000.0));
    }

    #[test]
    fn the_dust_takes_the_nearest_lamps() {
        let lamps = (0..20).map(|i| (Vec3::X * (20 - i) as f32 * 10.0, 300.0, Vec3::new(0.5, 0.25, 0.0))).chain([(Vec3::X * 900.0, 100.0, Vec3::ONE), (Vec3::X, 0.0, Vec3::ONE)]);
        let (at, light, n) = nearest(lamps.collect(), 250.0);
        assert_eq!((n, at[0].x, at[7].x), (8, 10.0, 80.0));
        assert_eq!(light[0], Vec4::new(1.0, 0.5, 0.0, 0.0));
        assert_eq!(nearest(vec![(Vec3::X * 900.0, 100.0, Vec3::ONE)], 250.0).2, 0, "its light ends far off");
    }

    #[test]
    fn a_lamp_lights_the_smoke_in_its_reach() {
        let (at, light, _) = nearest(vec![(Vec3::X * 100.0, 200.0, Vec3::ONE)], 250.0);
        let near = lamplight(Vec3::X * 100.0, &at, &light);
        assert!((near - 0.35).abs() < 1e-3 && lamplight(Vec3::ZERO, &at, &light) < near);
        assert_eq!(lamplight(Vec3::X * -200.0, &at, &light), 0.0);
        assert_eq!(lamplight(Vec3::ZERO, &[Vec4::ZERO; LAMPS], &[Vec4::ZERO; LAMPS]), 0.0);
    }

    #[test]
    fn the_ball_holds_every_puff() {
        let puffs = [(Vec4::new(0.0, 0.0, 0.0, 2.0), Vec4::ONE), (Vec4::new(10.0, 4.0, -3.0, 5.0), Vec4::ONE)];
        let b = ball(&puffs);
        assert!(puffs.iter().all(|(p, _)| p.truncate().distance(b.truncate()) + p.w * 1.45 <= b.w + 1e-3));
        assert_eq!(ball(&[]), Vec4::ZERO);
    }
}
