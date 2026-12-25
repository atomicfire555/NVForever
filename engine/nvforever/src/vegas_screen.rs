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
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::globals::{GlobalsBuffer, GlobalsUniform, VegasFrame};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer};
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
    pub horizon: Vec4,
    pub motes: Vec4,
    pub motes_eye: Vec4,
    pub smoke: Vec4,
    pub smoke_ball: Vec4,
    pub flash: Vec4,
    pub gun: Vec4,
    pub gun_out: Vec4,
    pub gun_air: Vec4,
    pub lamps: [Vec4; LAMPS],
    pub lamp_light: [Vec4; LAMPS],
    pub puffs: [Vec4; crate::vegas_smoke::MOST],
    pub puff_look: [Vec4; crate::vegas_smoke::MOST],
    pub sparks: [Vec4; crate::vegas_smoke::SPARKS],
    pub spark_from: [Vec4; crate::vegas_smoke::SPARKS],
}

impl VegasScreen {
    fn draws(&self) -> bool {
        self.amount.xyz().max_element() > 0.0 || self.turn.xy() != Vec2::ZERO || self.fog.x + self.fog.y > 0.0 || self.motes.z > 0.0 || self.smoke.xyz().max_element() > 0.01 || self.gun.w > 0.004 || self.gun_air.xy().max_element() > 0.02
    }
}

/// Whether the look the graphics rows ask for has a part in the pass at all.
pub fn wanted(g: &Graphics) -> bool {
    nvf_assets::vegas_materials::enabled() || g.vegas_sandstorm || g.vegas_snow || g.vegas_motion_blur || g.vegas_fog || g.vegas_dust_motes || g.vegas_gun_smoke
}

/// A sandstorm by its editor id: Vegas Shaders' two words, in any case.
fn storms(w: &Weather) -> bool {
    w.edid.as_deref().is_some_and(|id| {
        let id = id.to_ascii_lowercase();
        id.contains("sandstorm") || id.contains("duststorm")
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

/// Vegas Shaders' fog density by the hour (BaseDensity, a share of it gone at noon), and what
/// is even in it: its thickening while the sun rises or sets (SunriseSunsetBoost) and its
/// share of the weather's fog (near, far; WeatherImpact). `day` 0 night to 1 day.
fn fog_density(hour: f32, day: f32, weather: Option<(f32, f32)>) -> (f32, f32) {
    let noon = 1.0 - ((hour - 12.0).abs() / 6.0).min(1.0);
    let end = crate::sky::SKY_DEPTH_FROM;
    let hazy = weather.map_or(0.0, |(near, far)| (((1.0 - far / end).clamp(0.0, 1.0) + (1.0 - near / end).clamp(0.0, 1.0)) / 2.0).powi(2) / 2.0);
    let day = day.clamp(0.0, 1.0);
    let night = 1.0 + (P::FogNightThick.v() - 1.0) * (1.0 - day);
    (P::FogBase.v() * (1.0 - P::FogNoon.v() * noon) * night, (P::FogDawn.v() * (day * std::f32::consts::PI).sin().max(0.0) + P::FogWeather.v() * hazy) * night)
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
    mut frame: Option<ResMut<VegasFrame>>,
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
    }
    let snow = if outdoors && graphics.vegas_snow { forced(P::SnowForce, share(&sky, |w| w.classification & SNOW != 0)) } else { 0.0 };
    let rain = frame.as_deref().map_or(0.0, |f| f.wet.z);
    // Drops and flakes in the world itself take the place of these (vegas_drops.rs).
    let (rain, snow) = if P::FallOn.on() { (0.0, 0.0) } else { (rain, snow) };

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
    let sunlight = linear(sky.color_bytes(ColorType::Sunlight));
    let ambient = match &sky.interior {
        Some(cell) => linear(cell.ambient.map(f32::from)),
        None => linear(sky.color_bytes(ColorType::Ambient)),
    };
    let fog = linear(sky.color_bytes(ColorType::Fog));
    // The fog, outdoors. `day` rises while the sun climbs its first 15 degrees.
    let day = (sun_height * 4.0).clamp(0.0, 1.0);
    let (density, thicker) = if outdoors && graphics.vegas_fog { fog_density(sky.hour, day, sky.fog().map(|(near, far, _)| (near, far))) } else { (0.0, 0.0) };
    // The sky at the horizon as it is drawn, in Vegas Shaders' units.
    let horizon = crate::vegas_sky::look(&sky).map_or_else(|| linear(sky.color_bytes(ColorType::Horizon)), |l| l.shown(Vec3::new(-l.sun_dir.z, 0.07, l.sun_dir.x).normalize_or(Vec3::X)) / crate::vegas_level::ours(&sky));
    let overcast = share(&sky, |w| w.rainy || w.classification & (CLOUDY | RAINY) != 0);
    // Dust in the lamps' light: the air moves about 5 units a second, a little upward.
    let (mut lamps, mut lamp_light, mut lit) = ([Vec4::ZERO; LAMPS], [Vec4::ZERO; LAMPS], 0);
    let (drawn, flash) = smoke.as_deref().map(|s| s.draw()).unwrap_or_default();
    let motes = graphics.vegas_dust_motes && if outdoors { P::MotesOut.on() } else { P::MotesIn.on() };
    if motes {
        let pace = P::MotesDrift.v() * dt;
        st.drift = (st.drift + Vec3::new(4.2, 1.5, 2.4) * pace).rem_euclid(Vec3::splat(MOTES_WRAP));
        st.clock = (st.clock + pace / 40.0).fract();
    }
    if motes || !drawn.is_empty() {
        // A lamp behind the eye lights the air before it too. (`ViewVisibility` is cleared at
        // some point of this schedule and not yet set again.)
        let near = points.iter().filter(|(_, l, seen)| l.intensity > 0.0 && seen.is_none_or(|v| v.get()));
        let near = near.map(|(g, l, _)| {
            let c = l.color.to_linear();
            (g.translation() - eye, l.range, Vec3::new(c.red, c.green, c.blue))
        });
        (lamps, lamp_light, lit) = nearest(near.collect(), P::MotesFar.v());
    }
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
        proj: Vec4::new(py / p.aspect_ratio.max(1e-3), py, crate::sky::SKY_DEPTH_FROM, time.elapsed_secs_wrapped()),
        right: (rotation * Vec3::X).extend(eye.x),
        up: (rotation * Vec3::Y).extend(eye.y),
        back: (rotation * Vec3::Z).extend(eye.z),
        turn: Vec4::new(blur.x, blur.y, P::StormCalm.v() + (P::StormSpeed.v() - P::StormCalm.v()) * wind.w.clamp(0.0, 1.0), 5.0 * wide.v() * wide.v()),
        wind: level.extend(0.0),
        sun: sky.sun_dir().normalize_or(Vec3::Y).extend(if outdoors { day } else { 0.0 }),
        sun_light: sunlight.extend(0.0),
        ambient: (fog * 0.6 + ambient * 0.4).extend(0.0),
        snow: ambient.max(sunlight).extend(0.0),
        fog: Vec4::new(density, thicker, overcast, day),
        fog_colour: ((fog + horizon) * 0.5).extend(0.0),
        horizon: horizon.extend(crate::vegas_level::exposed(&sky)),
        motes: Vec4::new(if motes { P::MotesMany.v() } else { 0.0 }, st.clock, lit as f32, 2.0 / (py * size.y)),
        motes_eye: (eye - st.drift).rem_euclid(Vec3::splat(MOTES_WRAP)).extend(0.0),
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
}

#[derive(Resource)]
struct ScreenPipelines {
    /// With a single-sampled and a multisampled depth.
    layouts: [BindGroupLayoutDescriptor; 2],
    sampler: Sampler,
    base: RenderPipelineDescriptor,
    ids: HashMap<(TextureFormat, bool), CachedRenderPipelineId>,
}

#[derive(Component)]
struct ScreenView {
    pipeline: CachedRenderPipelineId,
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
    commands.insert_resource(ScreenPipelines { layouts, sampler, base, ids: HashMap::default() });
}

fn prepare(mut commands: Commands, cache: Res<PipelineCache>, mut pipelines: ResMut<ScreenPipelines>, views: Query<(Entity, &ExtractedView, &Msaa), With<VegasScreen>>) {
    for (entity, view, msaa) in &views {
        let multi = msaa.samples() > 1;
        let format = view.target_format;
        let pipeline = match pipelines.ids.get(&(format, multi)) {
            Some(id) => *id,
            None => {
                let mut d = pipelines.base.clone();
                d.layout = vec![pipelines.layouts[multi as usize].clone()];
                if let Some(f) = d.fragment.as_mut() {
                    f.targets = vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })];
                    if multi {
                        f.shader_defs.push("MULTISAMPLED".into());
                    }
                }
                let id = cache.queue_render_pipeline(d);
                pipelines.ids.insert((format, multi), id);
                id
            }
        };
        commands.entity(entity).insert(ScreenView { pipeline, multi, format });
    }
}

#[allow(clippy::type_complexity)]
fn screen_pass(
    view: ViewQuery<(&ViewTarget, &DynamicUniformIndex<VegasScreen>, &VegasScreen, &ScreenView, &ViewPrepassTextures)>,
    pipelines: Res<ScreenPipelines>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<VegasScreen>>,
    globals: Res<GlobalsBuffer>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, index, screen, sv, prepass) = view.into_inner();
    if !screen.draws() || crate::ssao::depth_multisampled(prepass) != Some(sv.multi) || !crate::ssao::format_matches(target, sv.format) {
        return;
    }
    let Some(depth) = prepass.depth_only_view() else { return };
    let Some(pipeline) = cache.get_render_pipeline(sv.pipeline) else { return };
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
            screen_pass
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
        assert!(!VegasScreen { amount: Vec4::new(0.0, 0.0, 0.0, 10.0), ..default() }.draws());
        assert!(VegasScreen { amount: Vec4::new(0.0, 0.2, 0.0, 10.0), ..default() }.draws());
        assert!(VegasScreen { smoke: Vec4::X, ..default() }.draws() && VegasScreen { fog: Vec4::X, ..default() }.draws());
        assert!(VegasScreen { turn: Vec4::new(0.0, 0.01, 0.0, 0.0), ..default() }.draws());
    }

    #[test]
    fn the_fog_thins_at_noon_and_thickens_at_dawn() {
        let (noon, still) = fog_density(12.0, 1.0, None);
        let (night, _) = fog_density(0.0, 0.0, None);
        assert!((noon - 0.1).abs() < 1e-6 && (night - 0.2).abs() < 1e-6 && still.abs() < 1e-6);
        assert!((fog_density(6.5, 0.5, None).1 - 0.3).abs() < 1e-6);
        // A clear weather's fog begins far off, a thick one's near.
        let hazy = |far: f32| fog_density(12.0, 1.0, Some((0.0, far))).1;
        assert!((hazy(200_000.0) - 0.0625).abs() < 1e-3 && hazy(10_000.0) > 0.2);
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
