//! Vegas Shaders' camera looks over the graded picture (UNOFFICIAL port; vegas_look.wesl,
//! docs/design/vegas-shaders.md): local exposure, lens smudges, the dream and the body camera,
//! each a row of its own, all off by default as in Vegas Shaders. A sixteenth-size picture is
//! measured first; then one full-screen pass draws the first three and one the body camera,
//! each keeping its picture for its next frame. Nothing runs while all four are off. Their
//! numbers are the menu's (nvf_assets vegas_values.rs).
use crate::fly::FlyCam;
use crate::graphics::Graphics;
use crate::sky::SkyState;
use bevy::core_pipeline::fullscreen_material::fullscreen_material_system;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer};
use bevy::render::render_resource::{
    AddressMode, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d,
    FilterMode, FragmentState, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, Sampler,
    SamplerBindingType, SamplerDescriptor, ShaderStages, ShaderType, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::ViewTarget;
use bevy::render::globals::{GlobalsBuffer, GlobalsUniform};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use nvf_assets::vegas_values::P;

const KEPT: TextureFormat = TextureFormat::Rgba16Float;


/// The passes' values on a camera (vegas_look.wesl `Look`, the same fields in order).
#[derive(Component, ExtractComponent, Clone, Copy, Default, Debug, ShaderType)]
#[extract_app(bevy::render::RenderApp)]
pub struct VegasLook {
    pub on: Vec4,
    pub size: Vec4,
    pub lens: Vec4,
    pub dream: Vec4,
    pub trails: Vec4,
    pub melt: Vec4,
    pub finish: Vec4,
    pub grid: Vec4,
    pub tone: Vec4,
    pub sensor: Vec4,
    pub mount: Vec4,
    pub turn: Vec4,
    pub shot: Vec4,
    pub video: Vec4,
    pub osd: Vec4,
    pub text: [UVec4; 4],
}

impl VegasLook {
    /// Whether the first pass (0) or the body camera's (1) draws.
    fn draws(&self, pass: usize) -> bool {
        if pass == 0 { self.on.xyz().max_element() > 0.0 } else { self.on.w > 0.0 }
    }
}

/// Whether any of the looks is chosen.
pub fn wanted(g: &Graphics) -> bool {
    g.vegas_local_exposure || g.vegas_lens_smudges || g.vegas_dream || g.vegas_body_camera
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// How far a value goes toward its goal in `dt` with a time constant of `tau` seconds.
fn ease(dt: f32, tau: f32) -> f32 {
    1.0 - (-dt / tau).exp()
}

/// A small generator: the looks' chances are for the eye alone.
#[derive(Clone, Copy, Debug)]
struct Chance(u32);

impl Default for Chance {
    fn default() -> Self {
        Chance(0x5eed)
    }
}

impl Chance {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

/// Dream.cpp `UpdateConstants`.
#[derive(Clone, Copy, Debug)]
struct Dream {
    clock: f64,
    breath: f32,
    still: f32,
    stare: f32,
    next_melt: f64,
    melt_from: f64,
    melt_holds: f64,
    melt_set: f32,
    next_glitch: f64,
    glitch_until: f64,
    chance: Chance,
}

impl Default for Dream {
    fn default() -> Self {
        Self { clock: 0.0, breath: 0.0, still: 0.0, stare: 0.0, next_melt: -1.0, melt_from: -1.0e9, melt_holds: 0.0, melt_set: 1.0, next_glitch: -1.0, glitch_until: -1.0, chance: Chance(7) }
    }
}

const MELT_IN: f64 = 4.0;
const MELT_OUT: f64 = 3.5;

impl Dream {
    /// One frame; `still`: the view neither turns nor walks; `health`: the player's, 0 to 1.
    fn step(&mut self, dt: f32, still: bool, health: f32, out: &mut VegasLook) {
        self.clock += f64::from(dt);
        self.breath += dt * P::DreamPace.v();
        let (now, t, b) = (self.clock, self.clock as f32, self.breath);
        let breath = if P::DreamBreathes.on() { (0.05 + 0.1 * P::DreamLevel.v()) * (0.65 * (b * 0.23).sin() + 0.35 * (b * 0.61 + 1.7).sin()) } else { 0.0 };
        let hurt = P::DreamHurt.v() * smooth((0.5 - health) / 0.4);
        let level = (P::DreamLevel.v() + breath + hurt).clamp(0.0, 1.0);
        let (melts, glitches) = (f64::from(P::DreamMeltEvery.v()) * 60.0, f64::from(P::DreamGlitchEvery.v()));
        let mut chance = self.chance;
        let mut wait = |mean: f64, low: f64, span: f64| mean * (low + span * f64::from(chance.next())) / (1.0 + f64::from(level));
        // None while its wait is 0; a wait changed in the menu starts anew.
        if melts <= 0.0 {
            self.next_melt = -1.0;
        } else if self.next_melt < 0.0 || self.next_melt > now + melts * 1.5 {
            self.next_melt = now + wait(melts, 0.5714, 0.8571);
        }
        if glitches <= 0.0 {
            self.next_glitch = -1.0;
        } else if self.next_glitch < 0.0 || self.next_glitch > now + glitches * 1.5 {
            self.next_glitch = now + wait(glitches, 0.53, 0.94);
        }
        if melts > 0.0 && now >= self.next_melt {
            self.melt_from = now;
            self.next_melt = now + wait(melts, 0.5714, 0.8571);
            self.melt_holds = 2.0 + 2.0 * f64::from(chance.next());
            self.melt_set = 1.0 + (chance.next() * 4.0).floor();
        }
        if glitches > 0.0 && now >= self.next_glitch {
            self.glitch_until = now + 0.4 + 1.4 * f64::from(chance.next());
            let mut wait = |mean: f64, low: f64, span: f64| mean * (low + span * f64::from(chance.next())) / (1.0 + f64::from(level));
            self.next_glitch = now + wait(glitches, 0.53, 0.94);
        }
        self.chance = chance;
        let since = now - self.melt_from;
        let (mut melt, mut zoom) = (0.0, 1.0);
        if (0.0..=MELT_IN + self.melt_holds + MELT_OUT).contains(&since) {
            let k = if since < MELT_IN { since / MELT_IN } else { 1.0 - ((since - MELT_IN - self.melt_holds) / MELT_OUT).max(0.0) };
            melt = smooth(smooth(k as f32)) * P::DreamMelt.v();
            zoom = (0.42 * (since - MELT_IN * 0.5).max(0.0) as f32).exp();
        }
        self.still = if still && P::DreamTunnel.v() > 0.0 { self.still + dt } else { 0.0 };
        let stare = smooth((self.still - P::DreamDelay.v()) / 20.0);
        self.stare = if stare >= self.stare { stare } else { stare.max(self.stare - dt * 0.4) };
        let glitch = f32::from(now < self.glitch_until);
        let (square, fade) = (level * level, (level * 4.0).min(1.0));
        let deep = level.powf(1.5);
        out.dream = Vec4::new((now % 3600.0) as f32, deep * 1.2 * (t * 0.07).sin() * P::DreamHue.v(), square * P::DreamWarp.v(), (0.0008 * fade + square * 0.004) * P::DreamSplit.v());
        out.trails = Vec4::new((0.6 * deep * P::DreamTrails.v()).min(0.95), self.stare * P::DreamTunnel.v(), glitch * 0.3 * P::DreamMosh.v(), glitch * 0.22 * P::DreamBlocks.v());
        out.melt = Vec4::new(melt, self.melt_set, zoom, 0.0);
        out.finish = Vec4::new(0.55 * fade * P::DreamDark.v(), fade * P::DreamDither.v(), 0.8 * level * P::DreamColour.v(), 0.0);
        let pixels = P::DreamPixels.v();
        let coarse = if pixels > 0.0 { pixels.max(1.0) } else { (out.size.y / 240.0).max(1.0) };
        out.grid = Vec4::new(out.size.x / coarse, out.size.y / coarse, ((now * 13.0).floor() % 991.0) as f32, ((now * 9.0).floor() % 991.0) as f32);
    }
}

/// Bodycam.cpp's mount and sensor.
#[derive(Clone, Copy, Debug, Default)]
struct Body {
    clock: f32,
    turn: [Vec2; 2],
    moving: f32,
    step: f32,
    stride: f32,
    lean: f32,
    inertia: (Vec3, Vec3),
    jolt: (Vec3, Vec3),
    flash: f32,
    dip: f32,
    since_frame: f32,
    /// Seconds since a picture was last shown anew.
    since_shown: f32,
    frame: u32,
    /// Seconds a hiccup has left, and whether it is a frozen picture.
    hiccup: (f32, bool),
    chance: Chance,
    /// How far away it is focused, and how long ago that changed.
    focus: (f32, f32),
}

impl Body {
    /// One frame. `turned`: how far the picture moved (its own widths and heights); `speed`:
    /// units a second over the ground; `of`: a value by the hour.
    #[allow(clippy::too_many_arguments)]
    fn step(&mut self, dt: f32, turned: Vec2, speed: f32, shots: u32, ahead: Option<f32>, of: impl Fn(P) -> f32, out: &mut VegasLook) {
        self.clock = (self.clock + dt).rem_euclid(3600.0);
        let t = self.clock;
        let pace = (turned / dt).clamp(Vec2::splat(-8.0), Vec2::splat(8.0));
        self.turn[0] += (pace - self.turn[0]) * ease(dt, 0.045);
        self.turn[1] += (self.turn[0] - self.turn[1]) * ease(dt, 0.055);
        let turn = self.turn[1];
        let speed = if speed < 2000.0 { speed } else { 0.0 };
        let level = (turn.length() * 0.5 + speed / 600.0).clamp(0.0, 1.5);
        self.moving = if level > self.moving { level } else { self.moving + (level - self.moving) * ease(dt, 0.3) };
        // The chest: a sway a stride, a dip a step, breath at rest, a lean into turns.
        let walks = speed > 15.0;
        self.step += (if walks { (speed / 300.0).min(1.0) } else { 0.0 } - self.step) * ease(dt, 0.25);
        self.stride = (self.stride + if walks { dt * (0.45 + speed / 450.0) } else { 0.0 }).fract();
        let s = self.stride * std::f32::consts::TAU;
        let bob = Vec3::new(s.sin() * 0.004, (0.5 - 0.5 * (s * 2.0).cos()) * 0.006, s.sin() * 0.012) * (self.step * of(P::BodyBounce));
        self.lean += ((-turn.x * 0.02).clamp(-0.03, 0.03) - self.lean) * ease(dt, 0.16);
        let breath = Vec3::new(
            ((t * 0.57 + 1.1).sin() * 0.6 + (t * 1.13).cos() * 0.4) * 0.0014,
            ((t * 1.63).sin() * 0.7 + (t * 0.71).sin() * 0.3) * 0.0022,
            (t * 0.83 + 0.4).sin() * 0.0032,
        ) * (of(P::BodyBreath) * (1.0 - (self.step * 0.7).min(1.0)));
        for _ in 0..shots.min(10) {
            self.jolt.1 += Vec3::new(0.06, -0.45, -0.15) * of(P::BodyJolt);
            (self.flash, self.dip) = (1.0, 1.0);
        }
        let goal = Vec3::new((-turn.x * 0.0075).clamp(-0.014, 0.014), (-turn.y * 0.0075).clamp(-0.014, 0.014), (-turn.x * 0.02).clamp(-0.025, 0.025)) * of(P::BodyLag);
        let spring = |(at, v): &mut (Vec3, Vec3), goal: Vec3, hertz: f32, damp: f32| {
            let w = std::f32::consts::TAU * hertz;
            let mut left = dt;
            while left > 0.0 {
                let h = left.min(1.0 / 240.0);
                *v += ((goal - *at) * (w * w) - *v * (2.0 * damp * w)) * h;
                *at += *v * h;
                left -= h;
            }
        };
        spring(&mut self.inertia, goal, 3.8, 0.72);
        spring(&mut self.jolt, Vec3::ZERO, 7.0, 0.35);
        self.flash *= (-dt / 0.06).exp();
        self.dip *= (-dt / 0.4).exp();
        let mount = bob + breath + self.inertia.0.clamp(Vec3::new(-0.016, -0.016, -0.03), Vec3::new(0.016, 0.016, 0.03)) + self.jolt.0;
        // Zoomed in by as much as the mount may sway, so that no edge comes into the picture.
        let room = 0.035 * of(P::BodyBounce) + 0.02 * of(P::BodyJolt) + 0.006 * of(P::BodyBreath) + 0.022 * of(P::BodyLag);
        out.mount = Vec3::new(mount.x, mount.y, mount.z + self.lean * of(P::BodyBounce)).extend(1.0 + room);
        // Each video frame holds until the next is due.
        let hold = if of(P::BodyFps) >= 1.0 { 1.0 / of(P::BodyFps) } else { 0.0 };
        self.since_frame += dt;
        let due = self.frame == 0 || self.since_frame >= hold;
        if due {
            self.since_frame = (self.since_frame - hold).clamp(0.0, hold);
            self.frame = self.frame % 997 + 1;
        }
        // Now and then the recorder stumbles, more often while moving.
        self.hiccup.0 = (self.hiccup.0 - dt).max(0.0);
        if self.hiccup.0 <= 0.0 && self.chance.next() < of(P::BodyHiccups) * dt * (0.05 + 0.2 * self.moving) {
            self.hiccup = (0.08 + 0.25 * self.chance.next(), self.chance.next() < 0.45);
        }
        let stuck = self.hiccup.0 > 0.0;
        out.video.x = f32::from(!due || stuck && self.hiccup.1);
        out.video.z = if stuck && !self.hiccup.1 { of(P::BodyHiccups).max(0.3) } else { 0.0 };
        // The exposure's way to what it should be since the last picture shown: two thirds of it in
        // so many seconds.
        self.since_shown += dt;
        out.video.w = ease(self.since_shown, of(P::BodyAutoSpeed).max(0.05));
        if out.video.x == 0.0 {
            self.since_shown = 0.0;
        }
        out.finish.w = of(P::BodyAuto);
        // It hunts for focus when what is in the middle is suddenly much nearer or farther.
        if let Some(d) = ahead {
            if (d.max(20.0) / self.focus.0.max(20.0)).ln().abs() > 0.7 {
                self.focus = (d, 0.0);
            }
        }
        self.focus.1 = (self.focus.1 + dt).min(10.0);
        let since = self.focus.1;
        out.video.y = 9.0 * of(P::BodyFocus) * (-since / 0.28).exp() * (since * 14.0).cos().abs();
        let shutter = turn * (0.03 * of(P::BodyShutter));
        let smear = turned * of(P::BodyBlur);
        out.turn = Vec4::new(smear.x, smear.y, shutter.x.clamp(-0.15, 0.15), shutter.y.clamp(-0.15, 0.15));
        // (`moving` at ten times Breakup, which vegas_look.wesl takes a tenth of.)
        out.shot = Vec4::new(self.flash * of(P::BodyFlash), self.dip * of(P::BodyFlash), self.moving * 10.0 * of(P::BodyBreakup), self.frame as f32);
    }
}

/// The letter's number in the shader's font.
fn letter(c: char) -> u32 {
    let c = c.to_ascii_uppercase();
    "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ:/-. *".find(c).unwrap_or(40) as u32
}

/// Two lines of 32 letters, a byte each.
fn letters(lines: [&str; 2], wide: usize) -> [UVec4; 4] {
    let mut out = [UVec4::splat(0x2828_2828); 4];
    for (row, line) in lines.into_iter().enumerate() {
        let line: String = line.chars().take(32).collect();
        // Against the right edge.
        let from = wide.saturating_sub(line.len());
        for (i, c) in line.chars().enumerate() {
            let at = row * 32 + from + i;
            let word = &mut out[at / 16][(at / 4) % 4];
            let shift = 8 * (at % 4);
            *word = (*word & !(255 << shift)) | (letter(c) << shift);
        }
    }
    out
}

/// The game's date and time as the camera writes it (`Text`, `TextSize`, `OsdStyle`).
fn written(sim: Option<&nvf_play::sim::SimState>, much: f32) -> (Vec4, [UVec4; 4]) {
    let Some(c) = sim.and_then(|s| s.world.calendar().ok()).filter(|_| much > 0.0) else { return (Vec4::ZERO, [UVec4::ZERO; 4]) };
    let style = P::BodyTextStyle.v();
    let (hour, minute) = (c.hour as u32 % 24, (c.hour.fract() * 60.0) as u32);
    let second = (c.hour.fract() * 3600.0) as u32 % 60;
    let date = format!("{:02}/{:02}/{}", c.month as u32 + 1, c.day as u32, c.year as u32);
    let time = format!("{hour:02}:{minute:02}:{second:02}");
    let lines = match style as u32 {
        1 => ["NCR BODY CAM 7".to_string(), format!("{date} {time}")],
        2 => [format!("{}-{:02}-{:02} T{time}Z", c.year as u32, c.month as u32 + 1, c.day as u32), "BODY 3 X81090115".to_string()],
        3 => [time, String::new()],
        _ => [date, time],
    };
    let wide = lines.iter().map(|l| l.len()).max().unwrap_or(0).min(32);
    let size = P::BodyTextSize.v() * if style == 3.0 { 0.6 } else { 1.0 };
    (Vec4::new(much, size, style, wide as f32), letters([&lines[0], &lines[1]], wide))
}

/// Whether the body camera films.
static FILMING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn filming() -> bool {
    FILMING.load(std::sync::atomic::Ordering::Relaxed)
}

/// The body camera's own field of view, sound and quiet HUD, while it is on.
fn worn(
    graphics: Res<Graphics>,
    args: Option<Res<crate::Args>>,
    zoom: Option<Res<nvf_play::aim_zoom::AimZoom>>,
    view: Option<Res<nvf_play::hud::HudView>>,
    mut cams: Query<&mut Projection, With<FlyCam>>,
    mut wide: Local<bool>,
) {
    let on = graphics.vegas_body_camera;
    FILMING.store(on, std::sync::atomic::Ordering::Relaxed);
    nvf_play::vegas_mic::set(on);
    // Shown when hurt, or with a weapon out.
    let needed = P::BodyHudAuto.on() && view.is_some_and(|v| v.health < 0.6 || v.action_points < 0.6);
    nvf_play::hud::set_quiet(on && P::BodyHud.on() && !needed);
    let asked = P::BodyView.v();
    let widens = on && asked >= 60.0;
    if !widens && !*wide {
        return;
    }
    // Not while sights or a scope are up.
    let zoomed = zoom.is_some_and(|z| z.blend > 0.0);
    let Ok(mut proj) = cams.single_mut() else { return };
    let Projection::Perspective(p) = &mut *proj else { return };
    if widens && !zoomed {
        p.fov = nvf_play::free_cam::vertical_fov(asked.clamp(60.0, 150.0));
        *wide = true;
    } else if !widens {
        if let Some(a) = args {
            p.fov = nvf_play::free_cam::vertical_fov(a.fov);
        }
        *wide = false;
    }
}

#[derive(Default)]
struct Follow {
    dream: Dream,
    body: Body,
    last: Option<(Vec3, Quat)>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn follow(
    time: Res<Time<Virtual>>,
    graphics: Res<Graphics>,
    sky: Option<Res<SkyState>>,
    smoke: Option<Res<crate::vegas_smoke::GunSmoke>>,
    health: Option<Res<nvf_play::hud::HudView>>,
    sim: Option<Res<nvf_play::sim::SimState>>,
    mut phys: Option<ResMut<nvf_play::phys::PhysState>>,
    mut cams: Query<(&GlobalTransform, &Projection, &Camera, &mut VegasLook), With<FlyCam>>,
    mut st: Local<Follow>,
) {
    let Ok((gt, Projection::Perspective(p), camera, mut out)) = cams.single_mut() else {
        *st = Follow::default();
        return;
    };
    let st = &mut *st;
    let dt = time.delta_secs().min(0.1);
    let size = camera.physical_viewport_size().map_or(Vec2::new(1920.0, 1080.0), |s| s.as_vec2()).max(Vec2::ONE);
    let (indoors, night) = sky.as_deref().map_or((false, 0.0), |s| (s.interior.is_some(), 1.0 - (crate::sky::sun_height_and_fade(s).0 * 4.0).clamp(0.0, 1.0)));
    let on = |b: bool| f32::from(b);
    let mut look = VegasLook {
        on: Vec4::new(on(graphics.vegas_local_exposure && if indoors { P::ExposeIn.on() } else { P::ExposeOut.on() }), on(graphics.vegas_lens_smudges), on(graphics.vegas_dream), on(graphics.vegas_body_camera)),
        size: Vec4::new(size.x, size.y, size.x / size.y, 1.0),
        lens: Vec4::new(P::LensStrength.at(night, indoors), P::LensReach.at(night, indoors), P::LensSmudge.at(night, indoors), 0.0),
        // Paused or between frames: as it was.
        ..*out
    };
    let place = (gt.translation(), gt.compute_transform().rotation);
    let (walked, turned) = st.last.map_or((Vec3::ZERO, Vec2::ZERO), |(at, was)| {
        // Where last frame's middle is on this frame's picture, in its widths and heights.
        let v = place.1.inverse() * (was * Vec3::NEG_Z);
        let up = 1.0 / (p.fov * 0.5).tan().max(1.0e-4);
        let shift = if v.z < -0.2 { Vec2::new(up / p.aspect_ratio.max(1.0e-3) * v.x, -up * v.y) / -v.z * 0.5 } else { Vec2::ZERO };
        (place.0 - at, shift)
    });
    st.last = Some(place);
    if dt > 0.0 {
        let speed = walked.length() / dt;
        if graphics.vegas_dream {
            let still = turned.length() / dt < 0.08 && speed < 20.0;
            let share = health.as_deref().map_or(1.0, |h| h.health);
            st.dream.step(dt, still, share, &mut look);
        } else {
            st.dream = Dream::default();
        }
        if !graphics.vegas_body_camera {
            st.body = Body::default();
        }
        if graphics.vegas_body_camera {
            let of = |p: P| p.at(night, indoors);
            look.tone = Vec4::new(of(P::BodyExposure), of(P::BodyContrast), of(P::BodyColour), of(P::BodyLift));
            look.sensor = Vec4::new(of(P::BodyCool), of(P::BodyGrain), of(P::BodyLow), of(P::BodyVeil));
            let level = Vec2::new(walked.x, walked.z).length() / dt;
            // How far away what is in the middle is.
            let ahead = phys.as_deref_mut().and_then(|phys| {
                let turn = crate::world::bevy_to_game;
                let (from, way) = (turn(place.0), turn(place.1 * Vec3::NEG_Z));
                phys.world.queries().ray(from.into(), way.into(), 20_000.0, &crate::shot_fx::casing_filter()).map(|h| Vec3::from(h.point).distance(from))
            });
            st.body.step(dt, turned, level, smoke.as_deref().map_or(0, |s| s.fired), ahead, of, &mut look);
            (look.osd, look.text) = written(sim.as_deref(), P::BodyText.at(night, indoors));
        }
    }
    *out = look;
}

#[derive(Resource)]
pub(crate) struct LookPipelines {
    measure_layout: BindGroupLayoutDescriptor,
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    measure: CachedRenderPipelineId,
    base: RenderPipelineDescriptor,
    by_format: HashMap<TextureFormat, [CachedRenderPipelineId; 2]>,
}

/// Which of a pass's two kept pictures holds the last frame, and its size once drawn.
#[derive(Default, Clone, Copy)]
pub(crate) struct Kept {
    second: bool,
    drawn: Option<Extent3d>,
}

#[derive(Resource, Default)]
pub(crate) struct Pictures(HashMap<Entity, [Kept; 2]>);

#[derive(Component)]
pub(crate) struct LookView {
    pipelines: [CachedRenderPipelineId; 2],
    format: TextureFormat,
    small: CachedTexture,
    kept: [Option<[CachedTexture; 2]>; 2],
    /// The passes' values with "last frame may be read" as each pass has it.
    valid: [bool; 2],
}

fn init_pipelines(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>, fullscreen: Res<FullscreenShader>, cache: Res<PipelineCache>) {
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    let measure_layout = BindGroupLayoutDescriptor::new(
        "vegas_measure_layout",
        &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (picture(), sampler(SamplerBindingType::Filtering), uniform_buffer::<VegasLook>(true))),
    );
    let layout = BindGroupLayoutDescriptor::new(
        "vegas_look_layout",
        &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (picture(), sampler(SamplerBindingType::Filtering), uniform_buffer::<VegasLook>(true), picture(), picture(), uniform_buffer::<GlobalsUniform>(false))),
    );
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        ..default()
    });
    let shader = assets.load("embedded://nvforever/vegas_look.wesl");
    let pipeline = |label: &'static str, layout: &BindGroupLayoutDescriptor, entry: &'static str| RenderPipelineDescriptor {
        label: Some(label.into()),
        layout: vec![layout.clone()],
        vertex: fullscreen.to_vertex_state(),
        fragment: Some(FragmentState { shader: shader.clone(), entry_point: Some(entry.into()), shader_defs: vec!["NVF_VEGAS_FRAME".into()], ..default() }),
        ..default()
    };
    let mut measure = pipeline("vegas_measure_pipeline", &measure_layout, "measure");
    if let Some(f) = measure.fragment.as_mut() {
        f.shader_defs.push("MEASURE".into());
        f.targets = vec![Some(ColorTargetState { format: KEPT, blend: None, write_mask: ColorWrites::ALL })];
    }
    let measure = cache.queue_render_pipeline(measure);
    let base = pipeline("vegas_look_pipeline", &layout, "look");
    commands.insert_resource(LookPipelines { measure_layout, layout, sampler, measure, base, by_format: HashMap::default() });
}

#[allow(clippy::too_many_arguments)]
fn prepare(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    mut pipelines: ResMut<LookPipelines>,
    mut textures: ResMut<TextureCache>,
    mut pictures: ResMut<Pictures>,
    views: Query<(Entity, &ViewTarget, &VegasLook)>,
    stale: Query<Entity, (With<LookView>, Without<VegasLook>)>,
) {
    for e in &stale {
        commands.entity(e).remove::<LookView>();
    }
    for (entity, target, look) in &views {
        let format = target.main_texture_format();
        let ids = *pipelines.by_format.entry(format).or_insert_with_key(|_| [CachedRenderPipelineId::INVALID; 2]);
        let ids = if ids[0] == CachedRenderPipelineId::INVALID {
            let made = [false, true].map(|body| {
                let mut d = pipelines.base.clone();
                if let Some(f) = d.fragment.as_mut() {
                    f.targets = [format, KEPT].map(|format| Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })).to_vec();
                    if body {
                        f.shader_defs.push("BODY_CAMERA".into());
                    }
                }
                cache.queue_render_pipeline(d)
            });
            pipelines.by_format.insert(format, made);
            made
        } else {
            ids
        };
        // Both of the target's pictures are one size, and so is what is kept beside them.
        let full = target.main_texture_other().size();
        let mut texture = |label: &'static str, size: Extent3d| {
            textures.get(
                &device,
                TextureDescriptor {
                    label: Some(label),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: KEPT,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
            )
        };
        let full = Extent3d { depth_or_array_layers: 1, ..full };
        let small = texture("vegas_small", Extent3d { width: full.width.div_ceil(16), height: full.height.div_ceil(16), depth_or_array_layers: 1 });
        let state = pictures.0.entry(entity).or_default();
        let mut valid = [false; 2];
        let mut kept = [None, None];
        for pass in 0..2 {
            if !look.draws(pass) {
                state[pass] = Kept::default();
                continue;
            }
            let label = [["vegas_look_a", "vegas_look_b"], ["vegas_body_a", "vegas_body_b"]][pass];
            let two = label.map(|l| texture(l, full));
            valid[pass] = state[pass].drawn == Some(full);
            kept[pass] = Some(if state[pass].second { { let [a, b] = two; [b, a] } } else { two });
        }
        commands.entity(entity).insert(LookView { pipelines: ids, format, small, kept, valid });
    }
    pictures.0.retain(|e, _| views.contains(*e));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn look_pass(
    view: ViewQuery<(Entity, &ViewTarget, &DynamicUniformIndex<VegasLook>, &VegasLook, &LookView)>,
    pipelines: Res<LookPipelines>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<VegasLook>>,
    globals: Res<GlobalsBuffer>,
    device: Res<RenderDevice>,
    mut pictures: ResMut<Pictures>,
    mut ctx: RenderContext,
) {
    let (entity, target, index, look, lv) = view.into_inner();
    if !(look.draws(0) || look.draws(1)) || target.main_texture_format() != lv.format {
        return;
    }
    let (Some(measure), Some(binding), Some(globals)) = (cache.get_render_pipeline(pipelines.measure), uniforms.uniforms().binding(), globals.buffer.binding()) else { return };
    let drawn = lv.pipelines.map(|id| cache.get_render_pipeline(id));
    let attach = |view| Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: Operations::default() });
    for pass in 0..2 {
        let (true, Some(pipeline), Some([read, write])) = (look.draws(pass), drawn[pass], lv.kept[pass].as_ref()) else { continue };
        let post = target.post_process_write();
        for (label, pipeline, layout, small) in [("vegas_measure", measure, &pipelines.measure_layout, true), ("vegas_look", pipeline, &pipelines.layout, false)] {
            let layout = cache.get_bind_group_layout(layout);
            let bind_group = if small {
                device.create_bind_group(label, &layout, &BindGroupEntries::sequential((post.source, &pipelines.sampler, binding.clone())))
            } else {
                // The first frame has no last one: it looks back at itself.
                let last = if lv.valid[pass] { &read.default_view } else { post.source };
                device.create_bind_group(label, &layout, &BindGroupEntries::sequential((post.source, &pipelines.sampler, binding.clone(), &lv.small.default_view, last, globals.clone())))
            };
            let small_to = [attach(&lv.small.default_view)];
            let full_to = [attach(post.destination), attach(&write.default_view)];
            let mut draw = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
                label: Some(label),
                color_attachments: if small { &small_to } else { &full_to },
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            draw.set_pipeline(pipeline);
            draw.set_bind_group(0, &bind_group, &[index.index()]);
            draw.draw(0..3, 0..1);
        }
        if let Some(state) = pictures.0.get_mut(&entity) {
            state[pass] = Kept { second: !state[pass].second, drawn: Some(write.texture.size()) };
        }
    }
}

pub struct VegasLookPlugin;

impl Plugin for VegasLookPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vegas_look.wesl");
        app.add_plugins((ExtractComponentPlugin::<VegasLook>::default(), UniformComponentPlugin::<VegasLook>::default()))
            .add_systems(PostUpdate, worn.before(bevy::camera::CameraUpdateSystems))
            .add_systems(PostUpdate, follow.after(bevy::camera::CameraUpdateSystems).after(bevy::transform::TransformSystems::Propagate).after(crate::vegas_screen::follow));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .init_resource::<Pictures>()
            .add_systems(RenderStartup, init_pipelines)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(Core3d, look_pass.in_set(Core3dSystems::PostProcess).after(crate::post::post_pass).after(fullscreen_material_system::<crate::imagespace::ImageSpaceGrade>));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn blank() -> VegasLook {
        VegasLook { size: Vec4::new(1920.0, 1080.0, 16.0 / 9.0, 1.0), ..default() }
    }

    #[test]
    fn each_pass_draws_for_its_own_looks() {
        let on = |on: Vec4| VegasLook { on, ..default() };
        assert!(!blank().draws(0) && !blank().draws(1));
        assert!(on(Vec4::Y).draws(0) && !on(Vec4::Y).draws(1));
        assert!(!on(Vec4::W).draws(0) && on(Vec4::W).draws(1));
    }

    #[test]
    fn staring_opens_the_tunnel_and_moving_closes_it() {
        let (mut d, mut out) = (Dream::default(), blank());
        for _ in 0..60 * 3 {
            d.step(FRAME, true, 1.0, &mut out);
        }
        assert_eq!(out.trails.y, 0.0);
        for _ in 0..60 * 25 {
            d.step(FRAME, true, 1.0, &mut out);
        }
        assert_eq!(out.trails.y, 1.0);
        for _ in 0..60 * 3 {
            d.step(FRAME, false, 1.0, &mut out);
        }
        assert_eq!(out.trails.y, 0.0);
    }

    #[test]
    fn the_dream_melts_and_glitches_now_and_then() {
        let (mut d, mut out) = (Dream::default(), blank());
        let (mut melted, mut glitched) = (0u32, 0u32);
        for _ in 0..60 * 60 * 30 {
            d.step(FRAME, false, 1.0, &mut out);
            assert!(out.dream.is_finite() && out.melt.is_finite() && (0.0..=1.0).contains(&out.melt.x));
            melted += u32::from(out.melt.x > 0.0);
            glitched += u32::from(out.trails.w > 0.0);
        }
        // Half an hour: some melts of about ten seconds, some bursts of about one.
        assert!((60 * 10..60 * 120).contains(&melted), "{melted}");
        assert!((60 * 5..60 * 90).contains(&glitched), "{glitched}");
    }

    #[test]
    fn the_body_camera_settles_and_holds_each_video_frame() {
        let (mut b, mut out) = (Body::default(), blank());
        let mut fresh = 0;
        for i in 0..240 {
            b.step(FRAME, Vec2::ZERO, 300.0, u32::from(i == 10), None, |p: P| p.v(), &mut out);
            assert!(out.mount.is_finite() && out.mount.xyz().abs().max_element() < 0.05, "frame {i}: {}", out.mount);
            fresh += u32::from(out.video.x == 0.0);
            if i == 10 {
                assert!(out.shot.x > 0.5);
            }
        }
        // Thirty a second, but for those a hiccup drops.
        assert!((100..=121).contains(&fresh), "{fresh} video frames in four seconds");
        assert!(out.shot.x < 1.0e-3);
    }
}
