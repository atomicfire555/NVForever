//! Every ported screen pass and look drawn by a real device in a real render world. A wrong
//! binding, format or order ends the game with a render error, which no shader check sees.
//! Needs a Vulkan device (a software one will do), so it is run by name:
//! `cargo test -p nvforever --lib vegas_gpu -- --ignored`. `VEGAS_SHOTS=<folder>` keeps the pictures.
use crate::fly::FlyCam;
use crate::graphics::Graphics;
use crate::vegas_look::VegasLook;
use crate::vegas_screen::VegasScreen;
use bevy::camera::{Hdr, RenderTarget};
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass};
use bevy::prelude::*;
use bevy::render::error_handler::{RenderErrorHandler, RenderErrorPolicy};
use bevy::render::globals::VegasFrame;
use bevy::render::render_resource::{CachedPipelineState, Extent3d, PipelineCache, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::settings::{Backends, WgpuSettings};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::render::RenderApp;
use nvf_assets::nif_material::{NifMaterial, NifMaterialPlugin};
use std::f32::consts::PI;
use std::sync::Mutex;

static FAULTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[derive(Resource, Default)]
struct Shot(Option<Image>);

/// Bevy with a Vulkan device and no window, and the rows `on`.
pub(crate) fn device(on: &[&str]) -> App {
    let mut app = App::new();
    app.add_plugins(crate::vegas_ray_maps::MicromapsInitPlugin { asked: std::env::var_os("VEGAS_MICROMAPS").is_some() });
    app.add_plugins(
        DefaultPlugins
            .build()
            .set(bevy::render::RenderPlugin {
                render_creation: WgpuSettings { backends: Some(Backends::VULKAN), force_fallback_adapter: true, ..default() }.into(),
                synchronous_pipeline_compilation: true,
                ..default()
            })
            .set(WindowPlugin { primary_window: None, exit_condition: bevy::window::ExitCondition::DontExit, close_when_requested: false, ..default() })
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::log::LogPlugin>()
            .disable::<bevy::audio::AudioPlugin>(),
    );
    app.insert_resource(RenderErrorHandler(|error, _, _| {
        FAULTS.lock().unwrap().push(error.description.clone());
        RenderErrorPolicy::StopRendering
    }));
    let keys: Vec<String> = on.iter().map(|k| (*k).into()).collect();
    app.insert_resource(Graphics::only(&keys).expect("known keys"));
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(16)));
    app.init_resource::<Shot>();
    app
}

fn app(on: &[&str], hdr: bool, msaa: Msaa, indoors: bool) -> App {
    yard(crate::sky::authored_session_sky(), on, hdr, msaa, indoors, |_| {})
}

fn yard(mut sky: crate::sky::SkyState, on: &[&str], hdr: bool, msaa: Msaa, indoors: bool, before: impl FnOnce(&mut App)) -> App {
    let mut app = device(on);
    before(&mut app);
    if indoors {
        sky.interior = Some(default());
    }
    app.insert_resource(sky);
    // Wet, with puddles and a little snow, everywhere open.
    app.insert_resource(VegasFrame { wet: Vec4::new(1.0, 0.8, 0.7, 1.0), snow: Vec4::new(0.6, 0.0, 0.0, 0.0), ..default() });
    app.add_plugins((NifMaterialPlugin, crate::vegas_settings::VegasSettingsPlugin, crate::vegas_smoke::VegasSmokePlugin, crate::vegas_screen::VegasScreenPlugin, crate::vegas_look::VegasLookPlugin));
    app.add_plugins((
        crate::vegas_finish::VegasFinishPlugin,
        crate::vegas_tone::VegasTonePlugin,
        crate::vegas_light::VegasLightPlugin,
        crate::vegas_clouds::VegasCloudsPlugin,
        crate::vegas_drops::VegasDropsPlugin,
        crate::vegas_lut::VegasLutPlugin,
    ));
    // As main.rs has it: there when the reflections ask for the surfaces at the start.
    app.add_plugins(crate::surface_buffer::SurfaceBufferPlugin);

    let mut image = Image::new_target_texture(320, 180, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    let (ground, block) = {
        let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
        (meshes.add(Plane3d::default().mesh().size(300_000.0, 300_000.0)), meshes.add(Cuboid::new(120.0, 160.0, 120.0)))
    };
    let mut material = |colour: Color| {
        app.world_mut().resource_mut::<Assets<NifMaterial>>().add(NifMaterial { base: StandardMaterial { base_color: colour, ..default() }, ..default() })
    };
    let (sand, wall) = (material(Color::srgb(0.6, 0.5, 0.35)), material(Color::srgb(0.5, 0.3, 0.25)));
    let world = app.world_mut();
    world.spawn((Mesh3d(ground), MeshMaterial3d(sand)));
    // One near, and hills the fog lies before.
    for (x, z, size) in [(90.0, -420.0, 1.0), (-2500.0, -9000.0, 8.0), (6000.0, -30_000.0, 25.0), (-25_000.0, -90_000.0, 80.0)] {
        world.spawn((Mesh3d(block.clone()), MeshMaterial3d(wall.clone()), Transform::from_xyz(x, 80.0 * size, z).with_scale(Vec3::splat(size))));
    }
    world.spawn((crate::sky::Sun, DirectionalLight { illuminance: 8000.0, shadow_maps_enabled: true, ..default() }, Transform::from_xyz(300.0, 500.0, 200.0).looking_at(Vec3::ZERO, Vec3::Y)));
    world.spawn((PointLight { intensity: 5.0e6, range: 400.0, ..default() }, Transform::from_xyz(-60.0, 90.0, -260.0)));
    let camera = world
        .spawn((
            Camera3d::default(),
            Camera { clear_color: Color::srgb(0.45, 0.6, 0.85).into(), ..default() },
            RenderTarget::Image(target.clone().into()),
            Projection::Perspective(PerspectiveProjection { near: 5.0, far: 200_000.0, ..default() }),
            Transform::from_xyz(0.0, 110.0, 0.0),
            FlyCam { yaw: 0.0, pitch: 0.0, speed: 0.0 },
            msaa,
            (DepthPrepass, NormalPrepass, MotionVectorPrepass),
        ))
        .id();
    if hdr {
        world.entity_mut(camera).insert(Hdr);
    }
    let graphics = *world.resource::<Graphics>();
    if crate::vegas_screen::wanted(&graphics) {
        world.entity_mut(camera).insert(VegasScreen::default());
    }
    if crate::vegas_look::wanted(&graphics) {
        world.entity_mut(camera).insert(VegasLook::default());
    }
    app.insert_resource(Target(target));
    live(&app);
    app.finish();
    app.cleanup();
    app
}

/// With `VEGAS_LIVE` the shaders are those of the source in that folder (or, for `1`, of the source here) as they are
/// now, not as they were built in: one build then draws a picture with an older source's too.
pub(crate) fn live(app: &App) {
    let Some(from) = std::env::var_os("VEGAS_LIVE") else { return };
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let engine = if from == "1" { here.to_owned() } else { std::path::Path::new(&from).join("engine") };
    let (inside, server) = (app.world().resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>(), app.world().resource::<AssetServer>());
    for (folder, crate_name) in [("nvforever/src", "nvforever"), ("nvf-assets/src", "nvf_assets"), ("vendor/bevy_pbr/src/render", "bevy_pbr/render")] {
        for file in std::fs::read_dir(engine.join(folder)).unwrap().flatten() {
            let name = file.file_name().into_string().unwrap();
            if name.ends_with(".wesl") || name.ends_with(".wgsl") {
                inside.insert_asset(file.path(), &std::path::Path::new(crate_name).join(&name), std::fs::read(file.path()).unwrap());
                server.reload(format!("embedded://{crate_name}/{name}"));
            }
        }
    }
}

#[derive(Resource)]
pub(crate) struct Target(pub Handle<Image>);

/// The picture's size, where it is not 320 by 180.
#[derive(Resource, Clone, Copy)]
pub(crate) struct Size(pub usize, pub usize);

/// Some frames with a turn and a shot in them, then the picture.
fn draw(name: &str, on: &[&str], hdr: bool, msaa: Msaa, indoors: bool) -> Vec<u8> {
    let mut app = app(on, hdr, msaa, indoors);
    for i in 0..14 {
        if i == 6 {
            app.world_mut().resource_mut::<crate::vegas_smoke::GunSmoke>().shot(Vec3::new(8.0, 100.0, -60.0), Vec3::NEG_Z);
        }
        let mut cams = app.world_mut().query_filtered::<&mut Transform, With<FlyCam>>();
        for mut t in cams.iter_mut(app.world_mut()) {
            t.rotate_y(-0.004);
        }
        app.update();
    }
    take(name, &mut app)
}

/// The picture `app` has drawn, once nothing went wrong.
pub(crate) fn take(name: &str, app: &mut App) -> Vec<u8> {
    let target = app.world().resource::<Target>().0.clone();
    app.world_mut().spawn(Screenshot::image(target)).observe(|e: On<ScreenshotCaptured>, mut shot: ResMut<Shot>| shot.0 = Some(e.image.clone()));
    for _ in 0..200 {
        app.update();
        if app.world().resource::<Shot>().0.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let faults = std::mem::take(&mut *FAULTS.lock().unwrap());
    assert!(faults.is_empty(), "{name}: {faults:#?}");
    let cache = app.sub_app(RenderApp).world().resource::<PipelineCache>();
    for p in cache.pipelines() {
        if let CachedPipelineState::Err(e) = &p.state {
            panic!("{name}: a pipeline failed: {e}");
        }
    }
    let shot = app.world_mut().resource_mut::<Shot>().0.take().unwrap_or_else(|| panic!("{name}: no picture"));
    let data = shot.data.expect("read back");
    let Size(wide, high) = app.world().get_resource::<Size>().copied().unwrap_or(Size(320, 180));
    assert_eq!(data.len(), wide * high * 4, "{name}");
    if let Ok(folder) = std::env::var("VEGAS_SHOTS") {
        let file = std::fs::File::create(std::path::Path::new(&folder).join(format!("{name}.png"))).unwrap();
        let mut png = png::Encoder::new(file, wide as u32, high as u32);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header().unwrap().write_image_data(&data).unwrap();
    }
    data
}

#[test]
#[ignore = "needs a Vulkan device"]
fn vegas_gpu_every_pass_draws_without_a_render_error() {
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    assert_eq!(nvf_assets::vegas_materials::set_enabled(true, None).0.split(' ').next(), Some("on"));
    const SCREEN: [&str; 6] = ["vegas-sandstorm", "vegas-snow", "vegas-motion-blur", "vegas-fog", "vegas-dust-motes", "vegas-gun-smoke"];
    const LOOKS: [&str; 4] = ["vegas-local-exposure", "vegas-lens-smudges", "vegas-dream", "vegas-body-camera"];
    let plain = draw("plain", &[], true, Msaa::Off, false);
    let differs = |a: &[u8]| a.iter().zip(&plain).filter(|(a, b)| a.abs_diff(**b) > 1).count();
    assert!(plain.iter().step_by(4).any(|&v| v > 20), "a black picture");
    let mut nothing = Vec::new();
    for key in ["vegas-fog", "vegas-dust-motes", "vegas-gun-smoke", "vegas-local-exposure", "vegas-dream", "vegas-body-camera"] {
        let one = draw(key, &[key], true, Msaa::Off, false);
        if differs(&one) < if key == "vegas-dust-motes" { 20 } else { 200 } {
            nothing.push((key, differs(&one)));
        }
    }
    // The body camera once its exposure has caught up.
    use nvf_assets::vegas_values::P;
    (0..3).for_each(|k| P::BodyAuto.set(k, 0.0));
    let settled = draw("vegas-body-camera-settled", &["vegas-body-camera"], true, Msaa::Off, false);
    (0..3).for_each(|k| P::BodyAuto.set(k, P::BodyAuto.get().start[k]));
    // In a steady light it starts as it stays.
    let starts = draw("vegas-body-camera-starts", &["vegas-body-camera"], true, Msaa::Off, false);
    let (a, b) = (mean(&starts, 60..260, 30..150), mean(&settled, 60..260, 30..150));
    assert!((a - b).abs() < 0.12 * b, "the body camera starts at {a:.1} and stays at {b:.1}");
    draw("dust-indoors", &["vegas-dust-motes", "vegas-fog", "vegas-gun-smoke"], true, Msaa::Off, true);
    let all: Vec<&str> = SCREEN.into_iter().chain(LOOKS).collect();
    for (name, hdr, msaa) in [("all-hdr", true, Msaa::Off), ("all-sdr", false, Msaa::Off), ("all-hdr-msaa", true, Msaa::Sample4), ("all-sdr-msaa", false, Msaa::Sample4)] {
        draw(name, &all, hdr, msaa, false);
    }
    assert!(nothing.is_empty(), "drew nothing: {nothing:?}");
}

/// The tests here, one at a time: the menu's values are the whole process's.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The effects the menu alone turns on, each by itself and all together.
#[test]
#[ignore = "needs a Vulkan device"]
fn vegas_gpu_every_page_of_the_menu_draws() {
    use nvf_assets::vegas_values::{ALL, P};
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    let start = || ALL.iter().for_each(|p| (0..p.get().start.len()).for_each(|k| p.set(k, p.get().start[k])));
    let extra = |app: &mut App, under: bool| {
        if under {
            app.insert_resource(crate::underwater::CameraSubmerged(true));
            app.insert_resource(crate::underwater::WaterOver(Some(crate::underwater::OverWater { surface: 400.0, shallow: [70, 90, 80], deep: [20, 40, 45], fog: (0.0, 3000.0) })));
        }
        let to = Transform::from_xyz(14.0, 90.0, 0.0).looking_at(Vec3::new(40.0, 60.0, -400.0), Vec3::Y);
        app.world_mut().spawn((crate::flashlight::PlayerFlashlight, SpotLight { color: Color::srgb(1.0, 0.8, 0.4), intensity: 4.0e7, range: 1000.0, outer_angle: 0.5, inner_angle: 0.25, ..default() }, to));
    };
    let shot = |name: &str, on: &[(P, f32)], hdr: bool, msaa: Msaa| {
        start();
        on.iter().for_each(|(p, v)| (0..p.get().start.len()).for_each(|k| p.set(k, *v)));
        // A clear afternoon.
        let mut app = yard(crate::vegas_sun::clear_mojave(14.5, 0.0), &[], hdr, msaa, false, |_| {});
        extra(&mut app, on.iter().any(|(p, _)| *p == P::UnderOn));
        if name == "look-blood" {
            let mut frame = VegasFrame::default();
            crate::vegas_blood::spilt(Vec3::new(0.0, 110.0, 0.0), Vec3::new(-60.0, 0.0, -340.0), &mut frame);
            app.insert_resource(frame);
        }
        if name == "page-tables" {
            // A table of the player's own that turns red and blue about.
            let home = std::env::temp_dir().join(format!("vegas-luts-{}", std::process::id()));
            std::fs::create_dir_all(home.join("VegasShaders/LUTs")).unwrap();
            let rows: String = (0..8).map(|i| format!("{} {} {}\n", i / 4, i / 2 % 2, i % 2)).collect();
            std::fs::write(home.join("VegasShaders/LUTs/swap.cube"), format!("LUT_3D_SIZE 2\n{rows}")).unwrap();
            let mut settings = app.world_mut().get_resource_or_init::<crate::vegas_settings::VegasSettings>();
            settings.path = Some(home.join("VegasShaders.toml"));
            settings.luts = std::array::from_fn(|_| "swap.cube".to_string());
        }
        // (Nothing shimmers over wet ground.)
        let hot = name.contains("heat");
        if hot {
            app.insert_resource(VegasFrame::default());
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(250)));
        }
        // (The heat comes up over ten seconds.)
        for _ in 0..if hot { 60 } else { 12 } {
            app.update();
        }
        let data = take(name, &mut app);
        start();
        data
    };
    let plain = shot("page-plain", &[], true, Msaa::Off);
    let no_heat = shot("page-heat-off", &[], true, Msaa::Off);
    let on = 1.0;
    // A page's name, what turns it on, and how much of the picture must change.
    type Page<'a> = (&'a str, &'a [(P, f32)], usize);
    let pages: [Page; 20] = [
        ("page-ambient-light", &[(P::AmbientOn, on)], 200),
        ("page-occlusion", &[(P::OccludeOn, on), (P::OccludeRange, 120.0)], 200),
        ("page-bounce", &[(P::BounceOn, on), (P::BounceMuch, 4.0)], 200),
        ("page-shafts", &[(P::ShaftsOn, on), (P::ShaftsThick, 0.1), (P::ShaftsNightThick, 0.1)], 2000),
        ("page-reflections", &[(P::MirrorOn, on), (P::MirrorRain, 2.0)], 2000),
        ("page-clouds", &[(P::CloudOn, on), (P::CloudFair, 0.7)], 2000),
        ("page-drops", &[(P::FallOn, on)], 100),
        ("page-snowflakes", &[(P::FallOn, on), (P::SnowForce, on)], 100),
        ("page-heat", &[(P::HeatOn, on), (P::HeatMuch, 8.0)], 100),
        ("page-under", &[(P::UnderOn, on)], 20_000),
        ("page-torch", &[(P::TorchOn, on), (P::TorchBeam, 3.0)], 500),
        ("page-exposure", &[(P::MeterOn, on), (P::MeterMiddle, 1.0)], 20_000),
        ("page-tables", &[(P::LutOn, on)], 50_000),
        ("page-near-fog", &[(P::NearFogOn, on)], 2000),
        ("page-focus", &[(P::FocusOn, on)], 500),
        ("page-sharp", &[(P::SharpOn, on)], 20),
        ("page-film", &[(P::FilmOn, on)], 2000),
        ("page-coloring", &[(P::ToneOn, on)], 2000),
        ("page-tone-mapping", &[(P::MapOn, on)], 2000),
        ("page-bloom", &[(P::BloomOn, on), (P::BloomBlend, 0.3)], 2000),
    ];
    let mut nothing = Vec::new();
    // Nothing here is pure black or pure white but by a fault (no number, or a wrong one).
    let mut burnt = Vec::new();
    let mut look_over = |name: &str, one: &[u8]| {
        let odd = one.as_chunks::<4>().0.iter().filter(|p| p[..3] == [0; 3] || p[..3] == [255; 3]).count();
        if odd > 1500 {
            burnt.push((name.to_string(), odd));
        }
    };
    for (name, on, least) in pages {
        let one = shot(name, on, true, Msaa::Off);
        look_over(name, &one);
        let changed = one.iter().zip(if name == "page-heat" { &no_heat } else { &plain }).filter(|(a, b)| a.abs_diff(**b) > 1).count();
        println!("{name}: {changed}");
        if changed < least {
            nothing.push((name, changed));
        }
    }
    // What a page has beyond its start: the page without it, with it, and how much must change.
    type Look<'a> = (&'a str, &'a [(P, f32)], &'a [(P, f32)], usize);
    let looks: [Look; 14] = [
        ("look-shade-by-angles", &[(P::OccludeOn, on), (P::OccludeRange, 120.0)], &[(P::OccludeTrue, on)], 100),
        ("look-simple-bounce", &[(P::AmbientOn, on), (P::AmbientBounce, 4.0)], &[(P::AmbientGather, 0.0)], 100),
        ("look-light-grid", &[(P::AmbientOn, on)], &[(P::GridMuch, 20.0)], 100),
        ("look-wide-shafts", &[(P::ShaftsOn, on)], &[(P::WideOn, on)], 2000),
        ("look-mirror-by-materials", &[(P::MirrorOn, on), (P::MirrorKnown, 0.0)], &[(P::MirrorKnown, 2.0)], 200),
        ("look-wet-ground-mirrors", &[], &[(P::PoolMirrorOn, on), (P::PoolMirrorMuch, 2.0)], 200),
        ("look-full-size", &[(P::AmbientOn, on), (P::MirrorOn, on)], &[(P::FullSize, on)], 100),
        ("look-old-bloom", &[], &[(P::OldBloomOn, on)], 200),
        ("look-glare", &[], &[(P::GlareOn, on)], 0),
        ("look-hurt", &[], &[(P::HurtOn, on)], 0),
        ("look-clouds-by-the-sky", &[(P::CloudOn, on), (P::CloudFair, 0.7), (P::SkyOn, on)], &[(P::CloudSky, on)], 0),
        ("look-old-dust", &[], &[(P::AgeOn, on), (P::AgeDustOn, on)], 0),
        ("look-sheen", &[], &[(P::SheenOn, on)], 0),
        ("look-blood", &[], &[(P::BloodOn, on)], 100),
    ];
    for (name, without, more, least) in looks {
        let with: Vec<(P, f32)> = without.iter().chain(more).copied().collect();
        let before = if without.is_empty() { plain.clone() } else { shot(&format!("{name}-without"), without, true, Msaa::Off) };
        let one = shot(name, &with, true, Msaa::Off);
        look_over(name, &one);
        let changed = one.iter().zip(&before).filter(|(a, b)| a.abs_diff(**b) > 1).count();
        println!("{name}: {changed}");
        if changed < least {
            nothing.push((name, changed));
        }
    }
    let every: Vec<(P, f32)> = nvf_assets::vegas_values::PAGES.iter().filter_map(|p| match p.turns { nvf_assets::vegas_values::Turns::Value(p) => Some((p, on)), _ => None }).collect();
    for (name, hdr, msaa) in [("every-hdr", true, Msaa::Off), ("every-sdr", false, Msaa::Off), ("every-hdr-msaa", true, Msaa::Sample4), ("every-sdr-msaa", false, Msaa::Sample4)] {
        look_over(name, &shot(name, &every, hdr, msaa));
    }
    assert!(nothing.is_empty() && burnt.is_empty(), "drew next to nothing: {nothing:?}; black or white: {burnt:?}");
}

/// A yard at `hour` under a cloudless sky with the engine's own sun, sky light and Physical
/// lighting: a pillar and its shadow; indoors a wall with a lamp of the model `lamp` before it.
fn lit(name: &str, on: &[&str], hour: f32, days: f32, lamp: Option<&str>) -> Vec<u8> {
    lit_by(name, on, hour, days, lamp, false)
}

/// The same, or with the sky itself and Vegas Shaders' tone mapping and levels (`whole`).
fn lit_by(name: &str, on: &[&str], hour: f32, days: f32, lamp: Option<&str>, whole: bool) -> Vec<u8> {
    use crate::environment_light as env;
    let mut app = device(on);
    let mut sky = crate::vegas_sun::clear_mojave(hour, days);
    if lamp.is_some() {
        sky.interior = Some(fnv_world::lighting::CellLighting { ambient: [40, 40, 40], ..default() });
    }
    app.insert_resource(sky);
    app.init_asset::<crate::sky::SkyMaterial>();
    crate::lights::patch_shaders(&mut app);
    app.add_plugins((
        NifMaterialPlugin,
        crate::vegas_lamps::VegasLampsPlugin,
        crate::physical_ibl::PhysicalIblPlugin,
        env::EnvironmentLightPlugin(env::EnvironmentLightRun { lighting: env::Lighting::Physical, rows: env::Rows { reflections: false, authored: false, scene: false }, reflecting_sets: false, gate: || nvf_assets::reflection_cube::GateState::Pending }),
    ))
    .add_systems(Update, crate::sky::update_sky);
    if whole {
        app.world_mut().resource_mut::<crate::sky::SkyState>().set_vegas_sun(on.contains(&"vegas-sun"));
        app.init_resource::<VegasFrame>();
        app.add_plugins((crate::vegas_settings::VegasSettingsPlugin, crate::vegas_tone::VegasTonePlugin, crate::sky::SkyPlugin, crate::atmo_luts::AtmoLutsPlugin));
        app.add_systems(Startup, crate::sky::setup_plain_dome);
    }
    let mut image = Image::new_target_texture(320, 180, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    let (ground, block) = {
        let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
        (meshes.add(Plane3d::default().mesh().size(20_000.0, 20_000.0)), meshes.add(Cuboid::new(1.0, 1.0, 1.0)))
    };
    let grey = app.world_mut().resource_mut::<Assets<NifMaterial>>().add(NifMaterial { base: StandardMaterial { base_color: Color::srgb(0.5, 0.5, 0.5), perceptual_roughness: 0.8, ..default() }, ..default() });
    let world = app.world_mut();
    let mut put = |at: Vec3, size: Vec3| world.spawn((Mesh3d(block.clone()), MeshMaterial3d(grey.clone()), Transform::from_translation(at).with_scale(size))).id();
    if let Some(lamp) = lamp {
        put(Vec3::new(0.0, 200.0, -320.0), Vec3::new(900.0, 500.0, 10.0));
        let shade = put(Vec3::new(0.0, 225.0, -260.0), Vec3::new(30.0, 10.0, 30.0));
        world.entity_mut(shade).insert(crate::vegas_lamps::LampPart::of(lamp, false, [1.0; 3], 1.0).expect("a lamp"));
        world.spawn((crate::lights::SessionLight::test_stub(), PointLight { intensity: crate::lights::lumens(1.0, crate::sky::light_unit()), range: 500.0, color: crate::lights::display_color([1.0; 3]), ..default() }, Transform::from_xyz(0.0, 200.0, -260.0)));
    } else {
        put(Vec3::new(0.0, 80.0, -350.0), Vec3::new(60.0, 160.0, 60.0));
    }
    world.spawn((Mesh3d(ground), MeshMaterial3d(grey.clone())));
    world.spawn((crate::sky::Sun, DirectionalLight { shadow_maps_enabled: true, ..default() }, Transform::default()));
    world.spawn((
        Camera3d::default(),
        Hdr,
        Camera { clear_color: Color::srgb(0.45, 0.6, 0.85).into(), ..default() },
        RenderTarget::Image(target.clone().into()),
        Projection::Perspective(PerspectiveProjection { near: 5.0, far: 50_000.0, ..default() }),
        Transform::from_xyz(0.0, 180.0, 200.0).looking_at(Vec3::new(0.0, if lamp.is_some() { 180.0 } else { 60.0 }, -350.0), Vec3::Y),
        FlyCam { yaw: 0.0, pitch: 0.0, speed: 0.0 },
        Msaa::Off,
        DistanceFog { color: Color::NONE, ..default() },
    ));
    app.insert_resource(Target(target));
    app.finish();
    app.cleanup();
    for _ in 0..12 {
        app.update();
    }
    take(name, &mut app)
}

/// The mean brightness (0 to 255) of a picture's box.
fn mean(data: &[u8], x: std::ops::Range<usize>, y: std::ops::Range<usize>) -> f32 {
    let n = (x.len() * y.len() * 3) as f32;
    y.flat_map(|y| x.clone().map(move |x| (y * 320 + x) * 4)).map(|i| data[i] as f32 + data[i + 1] as f32 + data[i + 2] as f32).sum::<f32>() / n
}

#[test]
#[ignore = "needs a Vulkan device"]
fn vegas_gpu_the_sun_moon_and_lamps_light_a_yard_and_a_room() {
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    const SUN: &[&str] = &["vegas-sun"];
    const LAMPS: &[&str] = &["vegas-lamps"];
    // Noon and mid-afternoon, then a full and a new moon.
    // Three days a phase: full on day 0, new from day 12.
    let (full, new) = (0.0, 12.0);
    let mut wrong = Vec::new();
    for (name, on, hour, days) in [("noon", SUN, 13.0, full), ("afternoon", SUN, 16.0, full), ("full-moon", SUN, 0.5, full), ("new-moon", SUN, 0.5, new)] {
        let own = lit(&format!("{name}-own"), &[], hour, days, None);
        let vegas = lit(&format!("{name}-vegas"), on, hour, days, None);
        eprintln!("{name}: ground {:.1} -> {:.1}, least {:.1} -> {:.1}", mean(&own, 0..60, 140..180), mean(&vegas, 0..60, 140..180), least(&own), least(&vegas));
        if own == vegas {
            wrong.push(name);
        }
    }
    // Under a hanging lamp the wall is brighter below than above it; the sconce less so.
    let share = |data: &[u8]| mean(data, 130..190, 100..125) / mean(data, 130..190, 30..50);
    let own = share(&lit("hanging-own", &[], 13.0, 0.0, Some("lighthanging01.nif")));
    let hung = share(&lit("hanging-vegas", LAMPS, 13.0, 0.0, Some("lighthanging01.nif")));
    let sconce = share(&lit("sconce-vegas", LAMPS, 13.0, 0.0, Some("sconce01.nif")));
    eprintln!("wall under the lamp against over it: {own:.2}, hanging {hung:.2}, sconce {sconce:.2}");
    assert!(wrong.is_empty(), "nothing changed: {wrong:?}");
    assert!(hung > own * 1.1 && sconce > own * 1.02 && sconce < hung);
}

/// With Vegas Shaders' sky and tone mapping a yard comes out as its own formulas have it: lit grey
/// ground (0.5 as stored) in the sun, and the sky over it.
#[test]
#[ignore = "needs a Vulkan device"]
fn vegas_gpu_light_is_as_bright_as_in_new_vegas() {
    use nvf_assets::vegas_values::P;
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    P::MapOn.set(0, 1.0);
    P::SkyOn.set(0, 1.0);
    let mut wrong = Vec::new();
    for (name, hour, days) in [("level-noon", 13.0, 0.0), ("level-afternoon", 16.5, 0.0), ("level-dusk", 19.2, 0.0), ("level-full-moon", 0.5, 0.0), ("level-new-moon", 0.5, 12.0)] {
        let data = lit_by(name, &["vegas-sun"], hour, days, None, true);
        let mut sky = crate::vegas_sun::clear_mojave(hour, days);
        sky.set_vegas_sun(true);
        let (night, _) = crate::vegas_level::hour(&sky);
        let luma = |v: Vec3| v.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        // DICE at its start is 1 - exp(-light), nearly.
        let shown = |light: Vec3| 255.0 * (1.0 - (-luma(light) * P::MapExposure.at(night, false)).exp()).powf(1.0 / 2.2);
        let sun = crate::vegas_sun::sunlight(&sky) * crate::vegas_level::decoded(P::LightScale.at(night, false)) * sky.sun_light_dir().y.abs();
        // The light all round on level ground: by the cosine.
        let all = crate::vegas_level::Shade::now(&sky).expect("on");
        let round = (0..512).map(|i| {
            let (up, turn) = (1.0 - (i as f32 + 0.5) / 512.0, i as f32 * 2.399_963);
            all.from(Vec3::new((1.0 - up * up).sqrt() * turn.cos(), up, (1.0 - up * up).sqrt() * turn.sin())) * (2.0 * up / 512.0)
        });
        let shade = round.sum::<Vec3>() * crate::vegas_level::unit(night, false);
        let (ground, over) = (shown((sun + shade) * 0.214), shown(crate::vegas_sky::look(&sky).expect("on").shown(Vec3::new(0.0, 0.05, -1.0).normalize()) * crate::vegas_level::unit(night, false)));
        let (g, s) = (mean(&data, 0..60, 140..180), mean(&data, 0..100, 2..8));
        eprintln!("{name}: ground {g:.1} (worked out {ground:.1}), sky {s:.1} ({over:.1})");
        if (g - ground).abs() > 12.0 + ground * 0.12 {
            wrong.push((name, g, ground));
        }
    }
    let room = lit_by("level-room", &["vegas-lamps"], 13.0, 0.0, Some("lighthanging01.nif"), true);
    eprintln!("level-room: wall under the lamp {:.1}, away {:.1}", mean(&room, 130..190, 100..125), mean(&room, 0..30, 60..90));
    P::MapOn.set(0, 0.0);
    P::SkyOn.set(0, 0.0);
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The darkest 4 by 4 block, which is in shade.
fn least(data: &[u8]) -> f32 {
    (0..45).flat_map(|y| (0..80).map(move |x| (x, y))).map(|(x, y)| mean(data, x * 4..x * 4 + 4, y * 4..y * 4 + 4)).fold(f32::MAX, f32::min)
}

/// Starts a value over as it was.
fn back(p: nvf_assets::vegas_values::P) {
    (0..p.get().start.len()).for_each(|k| p.set(k, p.get().start[k]));
}

/// A picture of squares, four by four: two colours, or a colour and holes.
fn squares(app: &mut App, one: [u8; 4], two: [u8; 4]) -> Handle<Image> {
    let data = (0..64 * 64).flat_map(|i| if (i % 64 / 16 + i / 64 / 16) % 2 == 0 { one } else { two }).collect();
    let mut image = Image::new(Extent3d { width: 64, height: 64, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, bevy::asset::RenderAssetUsages::RENDER_WORLD);
    image.sampler = bevy::image::ImageSampler::nearest();
    app.world_mut().resource_mut::<Assets<Image>>().add(image)
}

/// The engine's own sun, sky light and Physical lighting, as `lit` has them.
fn own_light(app: &mut App) {
    use crate::environment_light as env;
    app.init_asset::<crate::sky::SkyMaterial>();
    crate::lights::patch_shaders(app);
    app.add_plugins((
        crate::physical_ibl::PhysicalIblPlugin,
        env::EnvironmentLightPlugin(env::EnvironmentLightRun { lighting: env::Lighting::Physical, rows: env::Rows { reflections: false, authored: false, scene: false }, reflecting_sets: false, gate: || nvf_assets::reflection_cube::GateState::Pending }),
    ))
    .add_systems(Update, crate::sky::update_sky);
}

/// What a mirror before the eye shows of what is behind it, at `hour`, or in a room without a sun (below 0): a red block
/// by a lamp, a glowing green one, one with squares on it and a fence full of holes. `straight`:
/// no mirror, but the eye where the mirror's picture of it would be, the other way about.
fn hall(name: &str, straight: bool, hour: f32) -> Vec<u8> {
    hall_with(name, straight, hour, |_| ())
}

fn hall_with(name: &str, straight: bool, hour: f32, more: impl FnOnce(&mut App)) -> Vec<u8> {
    use nvf_assets::vegas_values::P;
    // Settings to try by hand: `Section|Key=value`, one after another with `;`.
    for set in std::env::var("VEGAS_SET").unwrap_or_default().split(';').filter(|s| !s.is_empty()) {
        let (section, rest) = set.split_once('|').expect("Section|Key=value");
        let (key, v) = rest.split_once('=').expect("Section|Key=value");
        let (p, k) = nvf_assets::vegas_values::P::named(section, key).expect("a setting");
        p.set(k, v.parse().expect("a number"));
    }
    for p in [P::RayIn, P::RayOut] {
        p.set(0, 1.0);
    }
    let mut app = yard(crate::vegas_sun::clear_mojave(hour.max(0.0), 0.0), &[], true, Msaa::Off, hour < 0.0, own_light);
    // (Dry: wet walls are no mirrors.)
    app.insert_resource(VegasFrame::default());
    // (The yard's near block would stand before the straight view.)
    let near: Vec<Entity> = app.world_mut().query_filtered::<(Entity, &Transform), With<Mesh3d>>().iter(app.world()).filter(|t| t.1.translation.z == -420.0).map(|t| t.0).collect();
    near.into_iter().for_each(|e| assert!(app.world_mut().despawn(e)));
    let lamps: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<PointLight>>().iter(app.world()).collect();
    lamps.into_iter().for_each(|e| assert!(app.world_mut().despawn(e)));
    let sun = app.world_mut().query_filtered::<Entity, With<crate::sky::Sun>>().single(app.world()).unwrap();
    if hour < 0.0 {
        app.world_mut().despawn(sun);
    } else {
        app.world_mut().entity_mut(sun).insert(bevy::light::CascadeShadowConfigBuilder { maximum_distance: 3000.0, first_cascade_far_bound: 400.0, ..default() }.build());
    }
    // (The ground gives back no gloss, which a ray's end has none of.)
    let mut materials = app.world_mut().resource_mut::<Assets<NifMaterial>>();
    let all: Vec<_> = materials.ids().collect();
    for id in all {
        let mut m = materials.get_mut(id).unwrap();
        (m.base.reflectance, m.base.perceptual_roughness) = (0.0, 0.55);
    }
    let block = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::new(1.0, 1.0, 1.0));
    let put = |app: &mut App, at: Vec3, size: Vec3, base: StandardMaterial| {
        let material = app.world_mut().resource_mut::<Assets<NifMaterial>>().add(NifMaterial { base, ..default() });
        app.world_mut().spawn((Mesh3d(block.clone()), MeshMaterial3d(material), Transform::from_translation(at).with_scale(size)));
    };
    let plain = |r: f32, g: f32, b: f32| StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: 0.55, reflectance: 0.0, ..default() };
    if straight {
        for mut t in app.world_mut().query_filtered::<&mut Transform, With<FlyCam>>().iter_mut(app.world_mut()) {
            *t = Transform::from_xyz(0.0, 110.0, -396.0).with_rotation(Quat::from_rotation_y(PI));
        }
    } else {
        put(&mut app, Vec3::new(0.0, 110.0, -200.0), Vec3::new(260.0, 200.0, 4.0), StandardMaterial { perceptual_roughness: 0.03, ..plain(0.7, 0.7, 0.7) });
    }
    let (checks, holes) = (squares(&mut app, [230, 200, 60, 255], [40, 60, 160, 255]), squares(&mut app, [200, 200, 200, 255], [200, 200, 200, 0]));
    put(&mut app, Vec3::new(0.0, 90.0, 260.0), Vec3::new(100.0, 180.0, 100.0), plain(0.9, 0.05, 0.05));
    put(&mut app, Vec3::new(-150.0, 60.0, 150.0), Vec3::new(60.0, 120.0, 60.0), StandardMaterial { emissive: LinearRgba::rgb(1.0, 1.0, 1.0), ..plain(0.05, 0.6, 0.05) });
    put(&mut app, Vec3::new(150.0, 60.0, 180.0), Vec3::new(90.0, 120.0, 90.0), StandardMaterial { base_color_texture: Some(checks), ..plain(1.0, 1.0, 1.0) });
    put(&mut app, Vec3::new(110.0, 140.0, 90.0), Vec3::new(90.0, 90.0, 2.0), StandardMaterial { base_color_texture: Some(holes), alpha_mode: AlphaMode::Mask(0.5), ..plain(1.0, 1.0, 1.0) });
    // Someone whose upper half leans, by their bones alone.
    let body = {
        let mut m = Mesh::from(Cuboid::new(24.0, 110.0, 24.0));
        let up: Vec<bool> = m.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).expect("corners").iter().map(|p| p[1] > 0.0).collect();
        m.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, bevy::mesh::VertexAttributeValues::Uint16x4(up.iter().map(|u| [u16::from(*u), 0, 0, 0]).collect()));
        m.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1.0f32, 0.0, 0.0, 0.0]; up.len()]);
        app.world_mut().resource_mut::<Assets<Mesh>>().add(m)
    };
    let binds = app.world_mut().resource_mut::<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>().add(bevy::mesh::skinning::SkinnedMeshInverseBindposes::from(vec![Mat4::IDENTITY, Mat4::IDENTITY]));
    let joints = [Vec3::new(75.0, 55.0, 60.0), Vec3::new(45.0, 75.0, 60.0)].map(|at| app.world_mut().spawn(Transform::from_translation(at)).id());
    let material = app.world_mut().resource_mut::<Assets<NifMaterial>>().add(NifMaterial { base: plain(0.8, 0.2, 0.7), ..default() });
    app.world_mut().spawn((Mesh3d(body), MeshMaterial3d(material), Transform::default(), bevy::mesh::skinning::SkinnedMesh { inverse_bindposes: binds, joints: joints.to_vec() }, bevy::camera::visibility::NoFrustumCulling));
    app.world_mut().spawn((
        PointLight { intensity: crate::lights::lumens(1.0, crate::sky::light_unit()), range: 260.0, color: crate::lights::display_color([1.0, 0.9, 0.7]), ..default() },
        Transform::from_xyz(0.0, 120.0, 130.0),
    ));
    more(&mut app);
    for _ in 0..24 {
        app.update();
    }
    take(name, &mut app)
}

/// How a picture's part differs from another's mirrored one: the mean of it, and the share of
/// pixels that are quite another colour.
fn mirrored(a: &[u8], b: &[u8], x: std::ops::Range<usize>, y: std::ops::Range<usize>) -> (f32, f32) {
    let (mut sum, mut off, mut n) = (0.0, 0.0, 0.0);
    for y in y {
        for x in x.clone() {
            let (i, j) = ((y * 320 + x) * 4, (y * 320 + 319 - x) * 4);
            let apart = (0..3).map(|k| f32::from(a[i + k].abs_diff(b[j + k]))).sum::<f32>() / 3.0;
            sum += apart;
            off += f32::from(apart > 30.0);
            n += 1.0;
        }
    }
    (sum / n, off / n)
}

/// A mirror shows by rays what stands behind the eye, and nothing of it by the screen alone.
#[test]
#[ignore = "needs a Vulkan device that traces rays"]
fn vegas_gpu_rays_show_what_is_behind_you_in_a_mirror() {
    use nvf_assets::vegas_values::P;
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    let straight = hall("mirror-straight", true, 16.0);
    // (Only the smooth is a mirror: the slab.)
    for (p, v) in [(P::MirrorOn, 1.0), (P::MirrorKnown, 2.0), (P::MirrorMuch, 1.0), (P::MirrorRough, 0.02)] {
        p.set(0, v);
    }
    let screen = hall("mirror-screen", false, 16.0);
    P::RayMirrorOn.set(0, 1.0);
    let rays = hall("mirror-rays", false, 16.0);
    [P::MirrorOn, P::MirrorKnown, P::MirrorMuch, P::MirrorRough, P::RayMirrorOn].into_iter().for_each(back);
    // (Inside the mirror, but for its rim and the sky, which is not drawn here.)
    let (by_screen, by_rays) = (mirrored(&screen, &straight, 24..296, 93..172), mirrored(&rays, &straight, 24..296, 93..172));
    eprintln!("the mirror against what it shows: by the screen {by_screen:.3?}, by rays {by_rays:.3?}");
    assert!(by_rays.0 < 20.0 && by_rays.1 < 0.15, "the rays show something else: {by_rays:?}");
    assert!(by_screen.0 > 2.0 * by_rays.0, "the screen alone cannot have it: {by_screen:?}");
}

/// Traced shadows lie where the shadow maps have them, and lamps without a map cast some too.
#[test]
#[ignore = "needs a Vulkan device that traces rays"]
fn vegas_gpu_rays_cast_the_suns_and_the_lamps_shadows() {
    use nvf_assets::vegas_values::P;
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    let maps = hall("shade-maps", true, 16.0);
    P::RaySunOn.set(0, 1.0);
    let sun = hall("shade-sun", true, 16.0);
    for p in [P::RayLampOn, P::RayLampOut] {
        p.set(0, 1.0);
    }
    // In a room the lamp's alone.
    let lamp = hall("shade-lamp", true, -1.0);
    P::RayLampOn.set(0, 0.0);
    let none = hall("shade-none", true, -1.0);
    [P::RaySunOn, P::RayLampOn, P::RayLampOut].into_iter().for_each(back);
    let apart = |a: &[u8], b: &[u8]| {
        let far = a.chunks(4).zip(b.chunks(4)).map(|(a, b)| (0..3).map(|k| f32::from(a[k].abs_diff(b[k]))).sum::<f32>() / 3.0);
        (far.clone().sum::<f32>() / (320.0 * 180.0), far.filter(|d| *d > 24.0).count())
    };
    let (by_sun, by_lamp) = (apart(&maps, &sun), apart(&none, &lamp));
    eprintln!("the sun's shadows by rays against the maps' {by_sun:?}; with the lamp's {by_lamp:?}");
    assert!(by_sun.0 < 3.0 && by_sun.1 < 150, "{by_sun:?}");
    assert!(by_lamp.1 > 25, "the lamp casts none: {by_lamp:?}");
}

/// Which small triangle a place lies in: Vulkan's own reference code (VK_EXT_opacity_micromap,
/// "BarycentricsToSpaceFillingCurveIndex"), as Vegas Shaders has it (NvrRtOmmMath.h `OmmCurveIndex`).
fn curve(u: f32, v: f32, level: u32) -> u32 {
    let n = 1u32 << level;
    let (fu, fv) = (u.clamp(0.0, 1.0) * n as f32, v.clamp(0.0, 1.0) * n as f32);
    let (mut iu, mut iv) = (fu as u32, fv as u32);
    let (uf, vf) = (fu - iu as f32, fv - iv as f32);
    (iu, iv) = (iu.min(n - 1), iv.min(n - 1));
    let iuv = iu + iv;
    if iuv >= n {
        iu -= iuv - n + 1;
    }
    let mut iw = !(iu + iv);
    if uf + vf >= 1.0 && iuv < n - 1 {
        iw = iw.wrapping_sub(1);
    }
    let b0 = !(iu ^ iw) & (n - 1);
    let t = (iu ^ iv) & b0;
    let f = [1, 2, 4, 8].iter().fold(t, |f, s| f ^ (f >> s));
    let b1 = ((f ^ iu) & !b0) | t;
    let spread = |b: u32| (0..16).fold(0, |out, k| out | ((b >> k & 1) << (2 * k)));
    spread(b0) | spread(b1) << 1
}

/// The curve goes through every small triangle once, from each to one that touches it, and stays within
/// each of the coarser one's until it is through.
#[test]
fn the_micromaps_curve_goes_through_every_small_triangle() {
    // The first splitting: by corner 0, the middle, by corner 1, by corner 2.
    assert_eq!([(0.1, 0.1), (0.35, 0.35), (0.8, 0.1), (0.1, 0.8)].map(|(u, v)| curve(u, v, 1)), [0, 1, 2, 3]);
    for level in 1..6 {
        let n = 1u32 << level;
        let mut middles = vec![None; (n * n) as usize];
        for (x, y) in (0..n).flat_map(|x| (0..n - x).map(move |y| (x, y))) {
            for turned in [false, true] {
                if turned && x + y + 2 > n {
                    continue;
                }
                let part = if turned { 2.0 / 3.0 } else { 1.0 / 3.0 };
                let at = Vec2::new((x as f32 + part) / n as f32, (y as f32 + part) / n as f32);
                let i = curve(at.x, at.y, level);
                assert!(middles[i as usize].replace(at).is_none(), "level {level}: {i} twice");
                assert_eq!(i >> 2, if level > 1 { curve(at.x, at.y, level - 1) } else { 0 }, "level {level}: {at}");
            }
        }
        // Two whose middles are no further apart than a small triangle's side share an edge or a corner.
        for pair in middles.windows(2) {
            let d = (pair[1].unwrap() - pair[0].unwrap()) * n as f32 * 3.0;
            let steps = [d.x.round() as i32, d.y.round() as i32, -(d.x + d.y).round() as i32].map(i32::abs);
            assert!(steps.iter().all(|s| *s <= 3), "level {level}: {pair:?}");
        }
    }
}

/// What the micromaps of the cut-outs say (vegas_ray_maps.wgsl) is what their picture has, on every part
/// of every triangle; and the shader of the first trial is one the card takes.
#[test]
#[ignore = "needs a Vulkan device"]
fn vegas_gpu_micromaps_say_what_the_picture_has() {
    use bevy::render::render_resource::*;
    use bevy::render::renderer::{RenderDevice, RenderQueue};
    use wgpu::util::DeviceExt;
    let _alone = alone();
    let mut app = device(&[]);
    app.finish();
    app.cleanup();
    let render = app.sub_app(bevy::render::RenderApp).world();
    let (device, queue) = (render.resource::<RenderDevice>().clone(), render.resource::<RenderQueue>().clone());
    // A picture of blots, soft at their rims, with a field of noise in a corner.
    const SIDE: usize = 64;
    let alpha: Vec<u8> = (0..SIDE * SIDE)
        .map(|i| {
            let (x, y) = ((i % SIDE) as f32, (i / SIDE) as f32);
            if x > 48.0 && y > 48.0 {
                return (i as u32).wrapping_mul(2_654_435_761).to_le_bytes()[3];
            }
            let blot = (x / 9.0).sin() * (y / 7.0).cos() + 0.3;
            ((blot * 4.0 + 0.5).clamp(0.0, 1.0) * 255.0) as u8
        })
        .collect();
    let cut = 0.42;
    let texel = |x: i32, y: i32| f32::from(alpha[(y.rem_euclid(SIDE as i32) as usize) * SIDE + x.rem_euclid(SIDE as i32) as usize]) / 255.0;
    let shown = |uv: Vec2| {
        let p = uv * SIDE as f32 - 0.5;
        let (i, f) = (p.floor(), p - p.floor());
        let (x, y) = (i.x as i32, i.y as i32);
        let across = |y| texel(x, y) * (1.0 - f.x) + texel(x + 1, y) * f.x;
        across(y) * (1.0 - f.y) + across(y + 1) * f.y
    };
    // Triangles over a part of the picture, over all of it, past its edge, and thin as a hair.
    let uvs = [
        [[0.0f32, 0.0], [0.5, 0.0], [0.0, 0.5]],
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
        [[0.75, 0.75], [1.5, 0.8], [0.9, 1.6]],
        [[0.2, 0.2], [0.2001, 0.9], [0.25, 0.3]],
        [[-1.0, 2.0], [-0.5, 2.5], [-0.75, 1.5]],
    ];
    let half = |v: f32| u32::from(half_of(v));
    let words: Vec<u32> = uvs.iter().flat_map(|t| t.iter().map(|c| half(c[0]) | half(c[1]) << 16).chain([0; 6]).collect::<Vec<_>>()).collect();
    let bytes = |v: &[u32]| v.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
    let gpu = device.wgpu_device();
    let shader = gpu.create_shader_module(ShaderModuleDescriptor { label: None, source: ShaderSource::Wgsl(include_str!("vegas_ray_maps.wgsl").into()) });
    let picture = gpu.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 2 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::R8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        TexelCopyTextureInfo { texture: &picture, mip_level: 0, origin: Origin3d { x: 0, y: 0, z: 1 }, aspect: TextureAspect::All },
        &alpha,
        TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIDE as u32), rows_per_image: None },
        Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 1 },
    );
    let tiled = gpu.create_sampler(&SamplerDescriptor { address_mode_u: AddressMode::Repeat, address_mode_v: AddressMode::Repeat, mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() });
    let count = uvs.len() as u32;
    // The thing lays its picture a little turned and moved, as many do.
    let (turned, shift) = (Mat2::from_cols(Vec2::new(0.9, 0.1), Vec2::new(-0.1, 0.95)), Vec2::new(0.13, -0.4));
    let half_uv = |c: [f32; 2]| turned * Vec2::from(c.map(|v| half::f16::from_f32(v).to_f32())) + shift;
    for level in [1u32, 3, 5] {
        let small = 1u32 << (2 * level);
        let each = (2 * small).max(8);
        let (list, numbers) = ((count * each).div_ceil(32), (count * each).div_ceil(32) + 2 * count);
        let counts = numbers + count;
        for says in 1u32..4 {
            let f = f32::to_bits;
            let job = [0, count, level, 1, f(0.9), f(0.1), f(-0.1), f(0.95), f(shift.x), f(shift.y), f(cut), says, 0, list, numbers, counts, 65536, level, 0, 0];
            let size = 4 * u64::from(counts + 4);
            let made = |contents: &[u8], usage| gpu.create_buffer_init(&BufferInitDescriptor { label: None, contents, usage });
            let work = gpu.create_buffer(&BufferDescriptor { label: None, size, usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC, mapped_at_creation: false });
            let out = gpu.create_buffer(&BufferDescriptor { label: None, size, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false });
            let (job, triangles) = (made(&bytes(&job), BufferUsages::UNIFORM), made(&bytes(&words), BufferUsages::STORAGE));
            let view = picture.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
            let mut encoder = gpu.create_command_encoder(&CommandEncoderDescriptor::default());
            for (entry, threads) in [("list", count), ("states", 2 * small * count), ("check", 65536)] {
                let pipeline = gpu.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &shader, entry_point: Some(entry), compilation_options: default(), cache: None });
                let all = [
                    wgpu::BindGroupEntry { binding: 0, resource: job.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: triangles.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 3, resource: BindingResource::Sampler(&tiled) },
                    wgpu::BindGroupEntry { binding: 4, resource: work.as_entire_binding() },
                ];
                // (Each entry's own layout has only what it reads.)
                let reads: &[usize] = match entry {
                    "list" => &[0, 4],
                    "states" => &[0, 1, 2, 4],
                    _ => &[0, 1, 2, 3, 4],
                };
                let entries: Vec<_> = reads.iter().map(|k| all[*k].clone()).collect();
                let group = gpu.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(0), entries: &entries });
                let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(threads.div_ceil(64), 1, 1);
            }
            encoder.copy_buffer_to_buffer(&work, 0, &out, 0, size);
            queue.submit([encoder.finish()]);
            out.slice(..).map_async(MapMode::Read, |r| r.unwrap());
            gpu.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let got: Vec<u32> = out.slice(..).get_mapped_range().unwrap().as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
            let state = |t: u32, i: u32| got[((t * each + 2 * i) / 32) as usize] >> ((t * each + 2 * i) % 32) & 3;
            for t in 0..count {
                assert_eq!(got[(list + 2 * t) as usize..][..2], [t * each / 8, level | 2 << 16]);
                assert_eq!(got[(numbers + t) as usize], t);
            }
            // Every place that a state speaks for has what it says; and most do speak.
            let mut known = [0u32; 4];
            for t in 0..count {
                (0..small).for_each(|i| known[state(t, i) as usize] += 1);
                let corners = uvs[t as usize].map(half_uv);
                for (a, b) in (0..200).flat_map(|a| (0..200 - a).map(move |b| ((a as f32 + 0.31) / 200.0, (b as f32 + 0.27) / 200.0))) {
                    let solid = shown(corners[0] * (1.0 - a - b) + corners[1] * a + corners[2] * b) >= cut;
                    match state(t, curve(a, b, level)) {
                        1 => assert!(solid, "level {level}, triangle {t} at {a} {b}: a hole is said to be solid"),
                        0 => assert!(!solid, "level {level}, triangle {t} at {a} {b}: what is solid is said to be open"),
                        2 => panic!("no such state is written"),
                        _ => {}
                    }
                }
            }
            eprintln!("level {level}, {says} said: open {}, solid {}, not known {}; {} of {} places wrong by the card's own look", known[0], known[1], known[3], got[counts as usize + 3], got[counts as usize + 2]);
            assert_eq!((known[1], known[0]), (got[counts as usize], got[counts as usize + 1]));
            assert_eq!((got[counts as usize + 2], got[counts as usize + 3]), (65536, 0));
            assert!((says & 1 != 0 || known[0] == 0) && (says & 2 != 0 || known[1] == 0));
            assert!(level < 5 || (says & 2 == 0 || known[1] > count * small / 6) && (says & 1 == 0 || known[0] > count * small / 6), "{known:?}");
        }
    }
    let probe = gpu.create_shader_module(ShaderModuleDescriptor { label: None, source: ShaderSource::Wgsl(include_str!("vegas_ray_maps_probe.wgsl").into()) });
    let _takes = gpu.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &probe, entry_point: Some("ask"), compilation_options: default(), cache: None });
    assert!(FAULTS.lock().unwrap().is_empty(), "{:?}", FAULTS.lock().unwrap());
}

fn half_of(v: f32) -> u16 {
    half::f16::from_f32(v).to_bits()
}

/// Grass and a tree's leaf, as rays know them, for `hall_with`.
fn green(grass: bool, leaves: bool) -> impl FnOnce(&mut App) {
    move |app: &mut App| {
        // Upright: the game's up is z.
        let up = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        let holes = squares(app, [90, 160, 60, 255], [90, 160, 60, 0]);
        let base = StandardMaterial { base_color_texture: Some(holes), alpha_mode: AlphaMode::Mask(0.5), cull_mode: None, ..default() };
        if grass {
            let card = app.world_mut().resource_mut::<Assets<Mesh>>().add(Mesh::from(Cuboid::new(30.0, 0.5, 40.0)).translated_by(Vec3::Z * 20.0));
            let places = (0..5).map(|i| bevy::math::Affine3A::from_rotation_translation(up, Vec3::new(120.0 - 50.0 * i as f32, 0.0, -80.0))).collect();
            let tuft = crate::vegas_rays::Tuft::new(card, &base, places).expect("a cut-out");
            app.world_mut().resource_mut::<crate::vegas_rays::Tufts>().set(vec![tuft]);
            // (Its material keeps its picture, as the grass's own does.)
            let kept = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(base.clone());
            app.world_mut().spawn(MeshMaterial3d(kept));
        }
        if leaves {
            // One leaf as large as a bush, kept as tree.rs keeps them.
            let mut kept = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default());
            kept.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32, 0.0, 60.0]; 4]);
            kept.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 0.0, 1.0]; 4]);
            kept.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[1.0f32, 1.0], [0.0, 1.0], [0.0, 0.0], [1.0, 0.0]]);
            kept.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[40.0f32, -40.0], [-40.0, -40.0], [-40.0, 40.0], [40.0, 40.0]]);
            app.init_asset::<crate::tree::LeafMaterial>();
            let material = app.world_mut().resource_mut::<Assets<crate::tree::LeafMaterial>>().add(crate::tree::LeafMaterial { base, extension: default() });
            let drawn = app.world_mut().resource_mut::<Assets<Mesh>>().add(kept.clone().with_inserted_indices(bevy::mesh::Indices::U32(vec![0, 1, 2])));
            app.world_mut().spawn((Mesh3d(drawn), MeshMaterial3d(material), Transform::from_xyz(-120.0, 0.0, -20.0).with_rotation(up), crate::tree::LeavesKept(std::sync::Arc::new(kept))));
        }
    }
}

/// The picture is the same with micromaps and without, over things that move, stand and come in one by one.
/// With `VEGAS_MICROMAPS` set, on a card that has them or under vegas/checks/micromap-layer, which looks
/// through what is given to the card.
#[test]
#[ignore = "needs opacity micromaps, or the layer that stands in for them"]
fn vegas_gpu_micromaps_leave_the_picture_as_it_is() {
    use nvf_assets::vegas_values::P;
    if std::env::var_os("VEGAS_MICROMAPS").is_none() {
        eprintln!("not run: VEGAS_MICROMAPS is not set");
        return;
    }
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    for (p, v) in [(P::RaySunOn, 1.0), (P::RayLeaves, 2.0), (P::RayOpenOn, 1.0), (P::RayOpenCuts, 2.0)] {
        p.set(0, v);
    }
    let without = hall_with("maps-off", true, 16.0, green(true, true));
    P::RayMaps.set(0, 1.0);
    let with = hall_with("maps-on", true, 16.0, green(true, true));
    let word = crate::vegas_ray_maps::word();
    // Corners traced as if nothing had holes: no hole may be said to be open.
    P::RayOpenCuts.set(0, 1.0);
    let _whole = hall_with("maps-whole", true, 16.0, green(true, true));
    [P::RayMaps, P::RaySunOn, P::RayLeaves, P::RayOpenOn, P::RayOpenCuts].into_iter().for_each(back);
    let far = without.iter().zip(&with).filter(|(a, b)| a.abs_diff(**b) > 8).count();
    eprintln!("{far} values differ;{word}");
    assert!(word.contains("on for ") && far < 60, "{far};{word}");
}

/// Grass and the leaves of trees, which rays only know by what stands in their place, cast shadows.
#[test]
#[ignore = "needs a Vulkan device that traces rays"]
fn vegas_gpu_rays_meet_grass_and_leaves() {
    use nvf_assets::vegas_values::P;
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    for (p, v) in [(P::RaySunOn, 1.0), (P::RayLeaves, 2.0)] {
        p.set(0, v);
    }
    let bare = hall("green-none", true, 16.0);
    let grass = hall_with("green-grass", true, 16.0, green(true, false));
    let leaves = hall_with("green-leaves", true, 16.0, green(false, true));
    [P::RaySunOn, P::RayLeaves].into_iter().for_each(back);
    let darker = |a: &[u8]| bare.chunks(4).zip(a.chunks(4)).filter(|(b, a)| b[0] > a[0].saturating_add(24)).count();
    eprintln!("darker by the grass: {}, by the leaves: {}", darker(&grass), darker(&leaves));
    assert!(darker(&grass) > 60 && darker(&leaves) > 60, "{} {}", darker(&grass), darker(&leaves));
}

/// The traced light in the air is cut where the shadow maps have it cut.
#[test]
#[ignore = "needs a Vulkan device that traces rays"]
fn vegas_gpu_rays_cut_the_light_in_the_air() {
    use nvf_assets::vegas_values::P;
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    // Thick air, and the sun low before the eye; the rays' scene is there for the sun's shadows.
    P::RaySunOn.set(0, 1.0);
    let none = hall("air-none", true, 17.5);
    for (p, v) in [(P::ShaftsOn, 1.0), (P::ShaftsMuch, 1.0), (P::ShaftsThick, 1.0), (P::RayAirOn, 0.0), (P::RayAirWide, 0.0)] {
        p.set(0, v);
    }
    let maps = hall("air-maps", true, 17.5);
    P::RayAirOn.set(0, 1.0);
    let rays = hall("air-rays", true, 17.5);
    P::RayAirWide.set(0, 1.0);
    let _ = hall("air-wide", true, 17.5);
    [P::RaySunOn, P::ShaftsOn, P::ShaftsMuch, P::ShaftsThick, P::RayAirOn, P::RayAirWide].into_iter().for_each(back);
    let apart = |a: &[u8], b: &[u8]| a.chunks(4).zip(b.chunks(4)).map(|(a, b)| (0..3).map(|k| f32::from(a[k].abs_diff(b[k]))).sum::<f32>() / 3.0).sum::<f32>() / (320.0 * 180.0);
    let (air, by_rays) = (apart(&none, &maps), apart(&maps, &rays));
    eprintln!("the light in the air changes the picture by {air}, the rays' by {by_rays} more or less");
    assert!(air > 4.0 && by_rays < 0.25 * air, "{air} {by_rays}");
}

/// Traced occlusion darkens where things meet, and traced bounce light carries a red block's colour
/// onto the ground beside it, neither anywhere else.
#[test]
#[ignore = "needs a Vulkan device that traces rays"]
fn vegas_gpu_rays_shade_corners_and_carry_colour() {
    use nvf_assets::vegas_values::P;
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    let plain = hall("round-plain", true, 16.0);
    P::RayOpenOn.set(0, 1.0);
    let open = hall("round-open", true, 16.0);
    P::RayOpenOn.set(0, 0.0);
    P::RayBounceOn.set(0, 1.0);
    let bounce = hall("round-bounce", true, 16.0);
    [P::RayOpenOn, P::RayBounceOn].into_iter().for_each(back);
    // By the red block's foot, and on open ground.
    let at = |data: &[u8], x: std::ops::Range<usize>, y: std::ops::Range<usize>| {
        let n = (x.len() * y.len()) as f32;
        [0, 1, 2].map(|k| y.clone().flat_map(|y| x.clone().map(move |x| (y * 320 + x) * 4 + k)).map(|i| f32::from(data[i])).sum::<f32>() / n)
    };
    let (foot, away) = ((145..175, 131..134), (20..60, 150..170));
    let seen = [&plain, &open, &bounce].map(|d| (at(d, foot.0.clone(), foot.1.clone()), at(d, away.0.clone(), away.1.clone())));
    eprintln!("foot and open ground: plain {:.1?}, occlusion {:.1?}, bounce {:.1?}", seen[0], seen[1], seen[2]);
    let [plain, open, bounce] = seen;
    assert!(open.0[0] < 0.99 * plain.0[0] && (open.1[0] - plain.1[0]).abs() < 3.0, "occlusion");
    assert!(bounce.0[0] - plain.0[0] > 2.0 && bounce.0[0] / bounce.0[1] > plain.0[0] / plain.0[1], "the red does not reach the ground");
}

/// Noise that is the same every time: smooth, 0 to 1, by whole steps of `at`.
fn bumps(at: Vec2) -> f32 {
    let of = |c: Vec2| {
        let v = (c.x * 127.1 + c.y * 311.7).sin() * 43_758.547;
        v - v.floor()
    };
    let (c, f) = (at.floor(), at - at.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let row = |y: f32| of(c + Vec2::new(0.0, y)).lerp(of(c + Vec2::new(1.0, y)), f.x);
    row(0.0).lerp(row(1.0), f.y)
}

/// Several sizes of it at once.
fn hills(at: Vec2) -> f32 {
    (0..5).map(|i| bumps(at * 2.0f32.powi(i) + i as f32 * 17.3) * 0.5f32.powi(i + 1)).sum()
}

/// Whether [`valley`] has the wide view of the player's picture of 2026-12-27 as well: bare trees near by, a ridge in
/// the middle distance and mountains 220,000 units off, where the distant land of the game still is (1; 2 without trees).
static WIDE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// A bare tree about 300 units high: a trunk, and thin twigs lying every way in three clouds of them.
fn bare_tree() -> Mesh {
    let of = |i: u32, k: f32| bumps(Vec2::new(i as f32 * 5.31 + k, k * 7.7) + 0.5);
    let mut tree = Mesh::from(Cuboid::new(16.0, 190.0, 16.0)).translated_by(Vec3::Y * 95.0);
    for i in 0..900 {
        let cloud = [Vec3::new(-70.0, 190.0, 10.0), Vec3::new(60.0, 230.0, -20.0), Vec3::new(5.0, 290.0, 5.0)][i as usize % 3];
        let at = cloud + (Vec3::new(of(i, 1.0), of(i, 2.0), of(i, 3.0)) * 2.0 - 1.0) * Vec3::new(80.0, 34.0, 80.0);
        let turn = Quat::from_euler(EulerRot::YXZ, of(i, 4.0) * 6.3, of(i, 5.0) * 1.4 - 0.7, of(i, 6.0) * 6.3);
        tree.merge(&Mesh::from(Cuboid::new(34.0, 2.2, 2.2)).transformed_by(Transform::from_translation(at).with_rotation(turn))).unwrap();
    }
    tree
}

/// A yucca about 130 units high: stiff flat leaves round the top of its trunk, the dead ones hanging down below. Their
/// normals look up and out of the plant, but every other leaf shows its back there, as the game's own do. The dead ones
/// are on the near side (+Z) alone, so that only the crown shades them.
fn yucca() -> Mesh {
    let of = |i: i32, k: f32| bumps(Vec2::new(i as f32 * 5.31 + k, k * 7.7) + 0.5);
    let mut plant = Mesh::from(Cuboid::new(9.0, 80.0, 9.0)).translated_by(Vec3::Y * 40.0);
    for i in 0..90i32 {
        let mut leaf = Mesh::from(Plane3d::new(Vec3::Y, Vec2::new(2.2, 24.0))).translated_by(Vec3::Z * 27.0);
        if i % 2 == 1 {
            leaf.invert_winding().unwrap();
        }
        let turn = if i < 40 {
            Quat::from_euler(EulerRot::YXZ, of(i, 7.0) * 25.0, of(i, 8.0) - 1.0, 0.0)
        } else {
            Quat::from_euler(EulerRot::YXZ, (i - 65) as f32 * 0.045, 0.85 + 0.4 * of(i, 8.0), 0.0)
        };
        plant.merge(&leaf.transformed_by(Transform::from_xyz(0.0, 78.0, 0.0).with_rotation(turn))).unwrap();
    }
    plant
}

/// Hills in a ring round the eye, `from` to `to` units off and at most `high`.
fn far_hills(from: f32, to: f32, high: f32) -> Mesh {
    const ROUND: usize = 720;
    const DEEP: usize = 40;
    let at = |i: usize| {
        let (way, out) = ((i % ROUND) as f32 / (ROUND - 1) as f32 * std::f32::consts::TAU, (i / ROUND) as f32 / (DEEP - 1) as f32);
        let r = from + (to - from) * out;
        let flat = Vec2::new(way.sin(), -way.cos()) * r;
        Vec3::new(flat.x, hills(flat / (0.16 * from) + 40.0) * (out * std::f32::consts::PI).sin() * high - 900.0, flat.y)
    };
    let mut ring = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default());
    ring.insert_attribute(Mesh::ATTRIBUTE_POSITION, (0..ROUND * DEEP).map(at).collect::<Vec<_>>());
    ring.insert_attribute(Mesh::ATTRIBUTE_UV_0, (0..ROUND * DEEP).map(|i| Vec2::new(at(i).x, at(i).z) / 9000.0).collect::<Vec<_>>());
    let quads = (0..(ROUND - 1) * (DEEP - 1)).map(|q| (q / (ROUND - 1) * ROUND + q % (ROUND - 1)) as u32);
    ring.insert_indices(bevy::mesh::Indices::U32(quads.flat_map(|a| [a, a + 1, a + ROUND as u32, a + 1, a + ROUND as u32 + 1, a + ROUND as u32]).collect()));
    ring.compute_smooth_normals();
    ring
}

/// A valley of sand and rocks seen from a ledge, a crag at the right with its shadow, posts and grass near by:
/// what the player's two pictures of the real game show, as far as it can be had without the game's files.
/// `heading`: degrees from north toward east, as the compass has it.
fn valley(name: &str, on: &[&str], hour: f32, days: f32, heading: f32, pitch: f32, grass: bool) -> Vec<u8> {
    use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
    let size = Size(960, 540);
    let mut app = device(on);
    app.insert_resource(size);
    let mut sky = crate::vegas_sun::clear_mojave(hour, days);
    sky.set_vegas_sun(on.contains(&"vegas-sun"));
    app.insert_resource(sky);
    app.init_resource::<VegasFrame>();
    if let Some((falls, roof)) = *FALLS.lock().unwrap() {
        app.insert_resource(crate::frontier_weather::FrontierWeather::falling(falls));
        if roof {
            // As vegas_weather.rs writes it: the highest thing is far over the eye, all round it.
            let half = bevy::render::globals::RAIN_COVER_SIDE as f32 * 0.5;
            let mut frame = VegasFrame { cover_at: Vec4::new(-half, -half, 0.0, 1.0), ..default() };
            frame.cover.iter_mut().for_each(|c| *c = bevy::math::UVec4::MAX);
            app.insert_resource(frame);
        }
    }
    own_light(&mut app);
    app.add_plugins((NifMaterialPlugin, crate::vegas_settings::VegasSettingsPlugin, crate::vegas_smoke::VegasSmokePlugin, crate::vegas_screen::VegasScreenPlugin, crate::vegas_look::VegasLookPlugin));
    app.add_plugins((
        crate::sky::SkyPlugin,
        crate::atmo_luts::AtmoLutsPlugin,
        crate::vegas_lamps::VegasLampsPlugin,
        crate::vegas_finish::VegasFinishPlugin,
        crate::vegas_tone::VegasTonePlugin,
        crate::vegas_light::VegasLightPlugin,
        crate::vegas_clouds::VegasCloudsPlugin,
        crate::vegas_drops::VegasDropsPlugin,
        crate::vegas_lut::VegasLutPlugin,
        crate::surface_buffer::SurfaceBufferPlugin,
    ));
    app.add_systems(Startup, crate::sky::setup_plain_dome).add_systems(Update, crate::sky::update_night_sky);
    if grass {
        crate::grass::plant_a_field(&mut app, ground_at);
    }
    let mut image = Image::new_target_texture(size.0 as u32, size.1 as u32, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);

    let sand = {
        let data = (0..256 * 256).flat_map(|i| {
            let at = Vec2::new((i % 256) as f32, (i / 256) as f32);
            let v = 0.72 + 0.35 * hills(at / 16.0) - 0.14 * bumps(at / 2.0);
            [196.0, 168.0, 138.0].map(|c| (c * v).clamp(0.0, 255.0) as u8).into_iter().chain([255])
        });
        let mut image = Image::new(Extent3d { width: 256, height: 256, depth_or_array_layers: 1 }, TextureDimension::D2, data.collect(), TextureFormat::Rgba8UnormSrgb, bevy::asset::RenderAssetUsages::RENDER_WORLD);
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() });
        app.world_mut().resource_mut::<Assets<Image>>().add(image)
    };
    let (land, rock, post) = {
        let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
        const SIDE: usize = 360;
        const STEP: f32 = 110.0;
        let at = |i: usize| {
            let (x, z) = ((i % SIDE) as f32 - SIDE as f32 * 0.5, (i / SIDE) as f32 - SIDE as f32 * 0.5);
            Vec3::new(x * STEP, ground_at(x * STEP, z * STEP), z * STEP)
        };
        let mut land = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default());
        land.insert_attribute(Mesh::ATTRIBUTE_POSITION, (0..SIDE * SIDE).map(at).collect::<Vec<_>>());
        land.insert_attribute(Mesh::ATTRIBUTE_UV_0, (0..SIDE * SIDE).map(|i| Vec2::new(at(i).x, at(i).z) / 700.0).collect::<Vec<_>>());
        let quads = (0..(SIDE - 1) * (SIDE - 1)).map(|q| (q / (SIDE - 1) * SIDE + q % (SIDE - 1)) as u32);
        land.insert_indices(bevy::mesh::Indices::U32(quads.flat_map(|a| [a, a + SIDE as u32, a + 1, a + 1, a + SIDE as u32, a + SIDE as u32 + 1]).collect()));
        land.compute_smooth_normals();
        let mut rock = Sphere::new(1.0).mesh().ico(24).unwrap();
        if let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) = rock.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
            for p in points {
                let v = Vec3::from_array(*p);
                *p = (v * (0.62 + 0.75 * hills(Vec2::new(v.x + v.y * 0.7, v.z - v.y * 0.6) * 1.6 + 4.0))).to_array();
            }
        }
        rock.duplicate_vertices();
        rock.compute_flat_normals();
        (meshes.add(land), meshes.add(rock), meshes.add(Cuboid::new(1.0, 1.0, 1.0)))
    };
    let mut material = |base: StandardMaterial| app.world_mut().resource_mut::<Assets<NifMaterial>>().add(NifMaterial { base, ..default() });
    let ground = material(StandardMaterial { base_color_texture: Some(sand.clone()), perceptual_roughness: 0.95, reflectance: 0.2, ..default() });
    let (wide, wooded) = match WIDE.load(std::sync::atomic::Ordering::Relaxed) {
        0 => (false, false),
        n => (true, n == 1),
    };
    let wide = wide.then(|| {
        // As the game's own are drawn: by the class of their texture, with the highlight that their shape asks for.
        let mut classed = |path: &str, highlight: bool, base: StandardMaterial| {
            let vegas_rule = nvf_assets::vegas_materials::rule_for_tests(path, highlight);
            assert!(vegas_rule > 0.0);
            app.world_mut().resource_mut::<Assets<NifMaterial>>().add(NifMaterial { base, extension: nvf_assets::nif_material::NifSurface { vegas_rule, ..default() } })
        };
        let bark = classed("textures\\landscape\\trees\\bark.dds", true, StandardMaterial { base_color: Color::srgb(0.52, 0.45, 0.37), perceptual_roughness: 0.64, double_sided: true, cull_mode: None, ..default() });
        let rocks = classed("textures\\landscape\\rocks\\rock.dds", true, StandardMaterial { base_color_texture: Some(sand.clone()), perceptual_roughness: 0.64, ..default() });
        let far = classed("textures\\landscape\\rocks\\rock.dds", false, StandardMaterial { base_color_texture: Some(sand.clone()), perceptual_roughness: 0.95, ..default() });
        let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
        ((meshes.add(bare_tree()), meshes.add(yucca())), meshes.add(far_hills(45_000.0, 90_000.0, 9_000.0)), meshes.add(far_hills(200_000.0, 270_000.0, 52_000.0)), bark, rocks, far)
    });
    let mut material = |base: StandardMaterial| app.world_mut().resource_mut::<Assets<NifMaterial>>().add(NifMaterial { base, ..default() });
    let wood = material(StandardMaterial { base_color: Color::srgb(0.36, 0.27, 0.2), perceptual_roughness: 0.9, reflectance: 0.2, ..default() });
    let world = app.world_mut();
    world.spawn((Mesh3d(land), MeshMaterial3d(ground.clone())));
    let stony = wide.as_ref().map_or_else(|| ground.clone(), |w| w.4.clone());
    let mut stone = |x: f32, z: f32, size: Vec3, turn: f32| {
        world.spawn((Mesh3d(rock.clone()), MeshMaterial3d(stony.clone()), Transform::from_xyz(x, ground_at(x, z) + size.y * 0.25, z).with_scale(size).with_rotation(Quat::from_rotation_y(turn))));
    };
    // The crag before the sun, then the valley's own.
    stone(1500.0, -780.0, Vec3::new(620.0, 1050.0, 520.0), 0.4);
    for i in 0..70 {
        let of = |k: f32| bumps(Vec2::new(i as f32 * 3.7 + k, k * 5.1) + 0.5);
        let (way, far) = ((of(1.0) * 200.0 - 65.0).to_radians(), 1500.0 + of(2.0) * of(3.0) * 14_000.0);
        let big = (110.0 + 420.0 * of(4.0)) * (0.6 + far / 7000.0);
        stone(far * way.sin(), -far * way.cos(), Vec3::new(big, big * (0.45 + 0.5 * of(5.0)), big * 0.9), of(6.0) * 6.0);
    }
    for (x, z) in [(60.0, -420.0), (150.0, -400.0), (30.0, -900.0), (110.0, -890.0)] {
        world.spawn((Mesh3d(post.clone()), MeshMaterial3d(wood.clone()), Transform::from_xyz(x, ground_at(x, z) + 60.0, z).with_scale(Vec3::new(9.0, 190.0, 9.0))));
    }
    if let Some(((tree, yucca), ridge, mountains, bark, _, far)) = &wide {
        for i in (0..26).filter(|_| wooded) {
            let of = |k: f32| bumps(Vec2::new(i as f32 * 2.9 + k, k * 3.3) + 0.5);
            let (way, off) = (i as f32 / 26.0 * std::f32::consts::TAU, 500.0 + 1700.0 * of(1.0));
            let (x, z) = (off * way.sin(), -off * way.cos());
            world.spawn((Mesh3d(tree.clone()), MeshMaterial3d(bark.clone()), Transform::from_xyz(x, ground_at(x, z), z).with_rotation(Quat::from_rotation_y(of(2.0) * 6.0)).with_scale(Vec3::splat(0.7 + 0.6 * of(3.0)))));
        }
        // (These near the eye, before the sun of the morning.)
        for (what, way, off, down) in [(tree, 100f32, 560.0, 260.0), (yucca, 128.0, 260.0, 110.0), (yucca, 112.0, 330.0, 105.0)].into_iter().filter(|_| wooded) {
            let way = way.to_radians();
            world.spawn((Mesh3d(what.clone()), MeshMaterial3d(bark.clone()), Transform::from_xyz(off * way.sin(), ground_at(0.0, 0.0) + 700.0 - down, -off * way.cos()).with_rotation(Quat::from_rotation_y(-way))));
        }
        for hills in [ridge, mountains] {
            world.spawn((Mesh3d(hills.clone()), MeshMaterial3d(far.clone()), bevy::light::NotShadowCaster));
        }
    }
    world.spawn((
        crate::sky::Sun,
        // (With the game's own bias, by which a leaf's far side takes the light that falls on its near one.)
        DirectionalLight { shadow_maps_enabled: true, shadow_depth_bias: if wide.is_some() { crate::sky::SUN_DEPTH_BIAS } else { DirectionalLight::DEFAULT_SHADOW_DEPTH_BIAS }, ..default() },
        Transform::default(),
        bevy::light::CascadeShadowConfigBuilder { maximum_distance: 14_000.0, first_cascade_far_bound: 900.0, ..default() }.build(),
    ));
    let camera = world
        .spawn((
            Camera3d::default(),
            Hdr,
            RenderTarget::Image(target.clone().into()),
            Projection::Perspective(PerspectiveProjection { fov: 50f32.to_radians(), near: 5.0, far: 400_000.0, ..default() }),
            Transform::from_xyz(0.0, ground_at(0.0, 0.0) + if wide.is_some() { 700.0 } else { 125.0 }, 0.0).with_rotation(Quat::from_euler(EulerRot::YXZ, -heading.to_radians(), pitch.to_radians(), 0.0)),
            FlyCam { yaw: -heading.to_radians(), pitch: pitch.to_radians(), speed: 0.0 },
            Msaa::Off,
            crate::sky::initial_fog(),
            (DepthPrepass, NormalPrepass, MotionVectorPrepass),
        ))
        .id();
    let graphics = *world.resource::<Graphics>();
    if crate::vegas_screen::wanted(&graphics) {
        world.entity_mut(camera).insert(VegasScreen::default());
    }
    if crate::vegas_look::wanted(&graphics) {
        world.entity_mut(camera).insert(VegasLook::default());
    }
    app.insert_resource(Target(target));
    live(&app);
    app.finish();
    app.cleanup();
    // (The clouds and the light on the screen come together over some frames.)
    for _ in 0..28 {
        app.update();
    }
    take(name, &mut app)
}

/// The valley's floor: a ledge under the eye, sand below it, and hills far off.
fn ground_at(x: f32, z: f32) -> f32 {
    let from = Vec2::new(x, z).length();
    let ledge = 1.0 - ((from - 260.0) / 700.0).clamp(0.0, 1.0);
    let ledge = ledge * ledge * (3.0 - 2.0 * ledge);
    let far = ((from - 6000.0) / 9000.0).clamp(0.0, 1.0);
    let at = Vec2::new(x, z);
    hills(at / 1900.0) * 420.0 - 620.0 + ledge * 640.0 + far * far * hills(at / 3300.0 + 9.0) * 3400.0 + bumps(at / 130.0) * 14.0
}

/// How a picture's colours lie: the mean brightness and colourfulness of a box of it (shares of its size), 0 to 1.
fn tone_of(data: &[u8], x: std::ops::Range<f32>, y: std::ops::Range<f32>) -> (f32, f32) {
    let (wide, high) = (960usize, 540usize);
    let span = |r: std::ops::Range<f32>, n: usize| (r.start * n as f32) as usize..(r.end * n as f32) as usize;
    let (mut light, mut colour, mut n) = (0.0f32, 0.0f32, 0.0f32);
    for y in span(y, high) {
        for x in span(x.clone(), wide) {
            let c: [f32; 3] = std::array::from_fn(|k| f32::from(data[(y * wide + x) * 4 + k]) / 255.0);
            let (lo, hi) = (c.iter().fold(1.0f32, |m, v| m.min(*v)), c.iter().fold(0.0f32, |m, v| m.max(*v)));
            light += 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            colour += if hi > 0.0 { (hi - lo) / hi } else { 0.0 };
            n += 1.0;
        }
    }
    (light / n, colour / n)
}

/// The rows of NVForever's page that Vegas Shaders 1.1.8 has on as it comes.
const ROWS: [&str; 4] = ["vegas-sun", "vegas-lamps", "vegas-fog", "vegas-gun-smoke"];

/// The look that the first start sets (vegas_first.rs), whole: as the mod comes, and with the settings that the
/// player this port is made for has in the real game (their log of 2026-12-15: volumetric clouds, a lower exposure).
/// Beside each the port with nothing on, for the eye; `VEGAS_SHOTS` keeps them.
#[test]
#[ignore = "needs a Vulkan device"]
fn vegas_gpu_the_whole_look() {
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    const THEIRS: &str = "[_Unofficial]\nSettingsVersion = 110\n[_Main.Main.RayTracing]\nRTExteriors = true\n[_Shaders.Tonemapping.Main]\nExposure = 1.8\n[_Shaders.VolumetricClouds.Main]\nResolution = 1\nSteps = 64\n[_Shaders.VolumetricClouds.Status]\nEnabled = true\n";
    let mut settings = crate::vegas_settings::VegasSettings::default();
    let all: Vec<_> = nvf_assets::vegas_values::ALL.to_vec();
    let only = std::env::var("VEGAS_ONLY").unwrap_or_default();
    let mut wrong = Vec::new();
    // Name, hour, day, heading, pitch: the low sun at the right, the sun in view, noon, evening, and the moon.
    for (scene, hour, days, heading, pitch) in [("morning", 7.3, 0.0, 62.0, 4.0), ("to-the-sun", 8.0, 0.0, 78.0, 6.0), ("noon", 13.0, 0.0, 33.0, 4.0), ("evening", 17.8, 0.0, 300.0, 6.0), ("moon", 0.5, 4.0, 180.0, 28.0)] {
        if !scene.contains(only.as_str()) {
            continue;
        }
        all.iter().copied().for_each(back);
        let plain = valley(&format!("whole-{scene}-0-nothing-on"), &[], hour, days, heading, pitch, true);
        crate::vegas_first::set_values(&mut settings, None).unwrap();
        let ships = valley(&format!("whole-{scene}-1-as-it-comes"), &ROWS, hour, days, heading, pitch, true);
        crate::vegas_first::set_values(&mut settings, Some(THEIRS)).unwrap();
        assert!(nvf_assets::vegas_values::P::CloudOn.on());
        let theirs = valley(&format!("whole-{scene}-2-the-players"), &ROWS, hour, days, heading, pitch, true);
        for (what, data) in [("nothing on", &plain), ("as it comes", &ships), ("the player's", &theirs)] {
            let (middle, corner) = (tone_of(data, 0.4..0.6, 0.05..0.12), tone_of(data, 0.0..0.06, 0.0..0.08));
            let (sky, land) = (tone_of(data, 0.1..0.6, 0.05..0.3), tone_of(data, 0.1..0.6, 0.65..0.9));
            eprintln!("{scene}, {what}: sky {sky:.2?}, land {land:.2?}, corner over middle {:.2}", corner.0 / middle.0.max(1.0e-3));
            if what != "nothing on" && corner.0 > middle.0 * 0.85 {
                wrong.push(format!("{scene}, {what}: no dark corners"));
            }
        }
    }
    all.into_iter().for_each(back);
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The whole look with some values changed, to find what a picture owes to which effect. `VEGAS_TRY` names the
/// pictures: `name hour day heading pitch Value=number ...`, one after a `;` each.
#[test]
#[ignore = "needs a Vulkan device, and VEGAS_TRY"]
fn vegas_gpu_try() {
    use nvf_assets::vegas_values::ALL;
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    let mut settings = crate::vegas_settings::VegasSettings::default();
    WIDE.store(std::env::var_os("VEGAS_WIDE").is_some() as u8, std::sync::atomic::Ordering::Relaxed);
    for one in std::env::var("VEGAS_TRY").unwrap_or_default().split(';').filter(|t| !t.trim().is_empty()) {
        crate::vegas_first::set_values(&mut settings, None).unwrap();
        let mut words = one.split_whitespace();
        let name = words.next().unwrap();
        let at: [f32; 4] = std::array::from_fn(|_| words.next().unwrap().parse().unwrap());
        for word in words {
            let (id, v) = word.split_once('=').unwrap();
            let p = *ALL.iter().find(|p| p.get().id == id).unwrap_or_else(|| panic!("no value {id}"));
            (0..p.get().start.len()).for_each(|k| p.set(k, v.parse().unwrap()));
        }
        let data = valley(&format!("try-{name}"), &ROWS, at[0], at[1], at[2], at[3], true);
        eprintln!("{name}: sky {:.2?}, land {:.2?}", tone_of(&data, 0.1..0.6, 0.05..0.3), tone_of(&data, 0.1..0.6, 0.65..0.9));
    }
    WIDE.store(0, std::sync::atomic::Ordering::Relaxed);
    ALL.iter().copied().for_each(back);
}

/// Dry grass against a low sun is no brighter than the sand it stands on: it came out white, by the engine's
/// general reflection and its light through and round the blades (the player's picture of 2026-12-25).
#[test]
#[ignore = "needs a Vulkan device"]
fn vegas_gpu_grass_against_the_sun_does_not_glow() {
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    nvf_assets::authored::set_sss_enabled(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    let all: Vec<_> = nvf_assets::vegas_values::ALL.to_vec();
    all.iter().copied().for_each(back);
    // With the light as in New Vegas, but nothing after it that would hide or add to it.
    for p in [nvf_assets::vegas_values::P::MapOn, nvf_assets::vegas_values::P::SkyOn] {
        p.set(0, 1.0);
    }
    let bare = valley("grass-none", &["vegas-sun"], 8.0, 0.0, 88.0, -9.0, false);
    let grown = valley("grass-against-the-sun", &["vegas-sun"], 8.0, 0.0, 88.0, -9.0, true);
    all.into_iter().for_each(back);
    // The near ground: how bright its brightest twentieth is.
    let bright = |data: &[u8]| {
        let mut v: Vec<u32> = (330..540).flat_map(|y| (0..960).map(move |x| (y * 960 + x) * 4)).map(|i| data[i] as u32 * 2 + data[i + 1] as u32 * 7 + data[i + 2] as u32).collect();
        v.sort_unstable();
        v[v.len() * 95 / 100] as f32 / 2550.0
    };
    let changed = bare.chunks(4).zip(grown.chunks(4)).filter(|(a, b)| a[1].abs_diff(b[1]) > 6).count();
    eprintln!("the brightest of the near ground: bare {:.2}, with grass {:.2}; {changed} pixels are grass", bright(&bare), bright(&grown));
    assert!(changed > 6000, "no grass was drawn");
    assert!(bright(&grown) < bright(&bare) + 0.05);
}

/// A weather whose image space has the sun three times as strong on things leaves the grass as bright as it was, as
/// in New Vegas (vegas_screen.rs `plants`): with that light on it too, every tuft was white by day (the player's
/// pictures of 2026-12-27). And it is as bright drawn by the instance as merged.
#[test]
#[ignore = "needs a Vulkan device"]
fn vegas_gpu_grass_keeps_the_weathers_own_sunlight() {
    use std::sync::atomic::Ordering::Relaxed;
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    let all: Vec<_> = nvf_assets::vegas_values::ALL.to_vec();
    all.iter().copied().for_each(back);
    for p in [nvf_assets::vegas_values::P::MapOn, nvf_assets::vegas_values::P::SkyOn] {
        p.set(0, 1.0);
    }
    // The light of the pixels that are grass, near the eye.
    let light = |name: &str, dimmer: f32, merged: bool, heading: f32| {
        crate::vegas_sun::DIMMER.store(dimmer.to_bits(), Relaxed);
        crate::grass::MERGED_FIELD.store(merged, Relaxed);
        let bare = valley(&format!("{name}-bare"), &["vegas-sun"], 10.0, 0.0, heading, -9.0, false);
        let grown = valley(name, &["vegas-sun"], 10.0, 0.0, heading, -9.0, true);
        let of = |p: &[u8]| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32).map(|v| (v / 255.0).powf(2.2)).dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let mut v: Vec<f32> = bare.chunks(4).zip(grown.chunks(4)).skip(960 * 330).filter(|(a, b)| a[1].abs_diff(b[1]) > 12 || a[2].abs_diff(b[2]) > 12).map(|(_, b)| of(b)).collect();
        assert!(v.len() > 4000, "{name}: no grass was drawn");
        v.sort_by(f32::total_cmp);
        (v.iter().sum::<f32>() / v.len() as f32, v[v.len() * 9 / 10])
    };
    let mut wrong = Vec::new();
    for heading in [100.0, 280.0] {
        let plain = light(&format!("grass-own-{heading}"), 1.0, false, heading);
        let strong = light(&format!("grass-strong-{heading}"), 3.0, false, heading);
        let merged = light(&format!("grass-merged-{heading}"), 3.0, true, heading);
        eprintln!("{heading}: mean and brightest tenth {plain:.3?}, in a stronger sun {strong:.3?}, merged {merged:.3?}");
        if strong.0 > plain.0 * 1.6 || strong.1 > plain.1 * 1.6 || (merged.0 / strong.0 - 1.0).abs() > 0.3 {
            wrong.push(heading);
        }
    }
    crate::vegas_sun::DIMMER.store(0, Relaxed);
    crate::grass::MERGED_FIELD.store(false, Relaxed);
    all.into_iter().for_each(back);
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Bare trees and yuccas before a morning sun, in a weather that has it three times as strong on things, are dark with
/// bright edges, not white all over. The backs of leaves had their normals turned to the sun behind the plant, where
/// the game lights them as they were made; and by the engine's own sum everything rough blazed at a low angle, where
/// Vegas Shaders lets it shine no more than its smoothness leaves over (nif_material.wesl, pbr_lighting.wesl
/// `nvf_vegas_shine`; the player's pictures of 2026-12-27).
#[test]
#[ignore = "needs a Vulkan device"]
fn vegas_gpu_bare_trees_are_not_white_against_the_sun() {
    use std::sync::atomic::Ordering::Relaxed;
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    let all: Vec<_> = nvf_assets::vegas_values::ALL.to_vec();
    all.iter().copied().for_each(back);
    for p in [nvf_assets::vegas_values::P::MapOn, nvf_assets::vegas_values::P::SkyOn] {
        p.set(0, 1.0);
    }
    crate::vegas_sun::DIMMER.store(3f32.to_bits(), Relaxed);
    let drawn = |name: &str, wide: u8| {
        WIDE.store(wide, Relaxed);
        valley(name, &["vegas-sun"], 9.27, 0.0, 118.0, -6.0, false)
    };
    let (bare, wooded) = (drawn("trees-none", 2), drawn("trees-against-the-sun", 1));
    WIDE.store(0, Relaxed);
    crate::vegas_sun::DIMMER.store(0, Relaxed);
    all.into_iter().for_each(back);
    let light = |p: &[u8]| (p[0] as f32 * 0.2126 + p[1] as f32 * 0.7152 + p[2] as f32 * 0.0722) / 255.0;
    let of = |x: std::ops::Range<usize>, y: std::ops::Range<usize>| -> Vec<f32> {
        let at = y.flat_map(|y| x.clone().map(move |x| (y * 960 + x) * 4));
        at.map(|i| (&bare[i..i + 4], &wooded[i..i + 4])).filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > 12)).map(|(_, b)| light(b)).collect()
    };
    let lit = |v: &[f32]| v.iter().filter(|l| **l > 0.5).count() as f32 / v.len() as f32;
    // The nearest yucca's dead leaves below its crown, which hang on the side away from the sun, and the bare twigs.
    let (hanging, twigs) = (of(500..660, 300..395), of(190..420, 120..330));
    eprintln!("lit: {:.3} of {} pixels of hanging leaves, {:.3} of {} of twigs", lit(&hanging), hanging.len(), lit(&twigs), twigs.len());
    assert!(hanging.len() > 1500 && twigs.len() > 6000, "no trees were drawn");
    assert!(lit(&hanging) < 0.1 && lit(&twigs) < 0.1);
}

/// What stands farther off is paler in the fog, toward the sun too, up to the farthest mountains: those were taken for
/// the sky and had none, while the land before them was washed out (the player's picture of 2026-12-27).
#[test]
#[ignore = "needs a Vulkan device"]
fn vegas_gpu_far_mountains_stand_in_the_fog() {
    use std::sync::atomic::Ordering::Relaxed;
    let _alone = alone();
    nvf_assets::authored::set_physical_pbr(true);
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    let all: Vec<_> = nvf_assets::vegas_values::ALL.to_vec();
    all.iter().copied().for_each(back);
    for p in [nvf_assets::vegas_values::P::MapOn, nvf_assets::vegas_values::P::SkyOn] {
        p.set(0, 1.0);
    }
    WIDE.store(2, Relaxed);
    crate::vegas_sun::DIMMER.store(2.4f32.to_bits(), Relaxed);
    let clear = valley("far-clear", &["vegas-sun"], 8.3, 0.0, 105.0, -9.0, false);
    let foggy = valley("far-in-the-fog", &["vegas-sun", "vegas-fog"], 8.3, 0.0, 105.0, -9.0, false);
    WIDE.store(0, Relaxed);
    crate::vegas_sun::DIMMER.store(0, Relaxed);
    all.into_iter().for_each(back);
    // A bit of the mountains and of the ridge before them, both in their own shade, under the sun.
    let at = |data: &[u8], x: std::ops::Range<usize>, y: std::ops::Range<usize>| {
        let n = (x.len() * y.len()) as f32;
        y.flat_map(|y| x.clone().map(move |x| (y * 960 + x) * 4)).map(|i| Vec3::new(data[i] as f32, data[i + 1] as f32, data[i + 2] as f32) / 255.0).sum::<Vec3>() / n
    };
    let light = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let (mountain, ridge) = ((190..230, 100..115), (150..230, 170..190));
    let [m0, m1] = [&clear, &foggy].map(|d| at(d, mountain.0.clone(), mountain.1.clone()));
    let [r0, r1] = [&clear, &foggy].map(|d| at(d, ridge.0.clone(), ridge.1.clone()));
    eprintln!("the mountains {m0:.3} and in the fog {m1:.3}; the ridge {r0:.3} and {r1:.3}");
    assert!(light(m1) > light(m0) + 0.05, "no fog on the mountains");
    assert!(light(m1) > light(r1), "the ridge is paler than the mountains behind it");
}

/// What falls in the valley (frontier_weather.rs), and whether a roof is over it.
static FALLS: std::sync::Mutex<Option<(crate::frontier_weather::Falls, bool)>> = std::sync::Mutex::new(None);

/// The Frontier's snow and rain, with and without the Vegas Shaders look, in the open and under a roof.
#[test]
#[ignore = "needs a Vulkan device"]
fn vegas_gpu_the_frontiers_snow_and_rain_fall() {
    use crate::frontier_weather::Falls;
    let _alone = alone();
    let look: &[&str] = &["vegas-sun", "vegas-fog", "vegas-snow"];
    for (name, on) in [("plain", &[][..]), ("look", look)] {
        // (One to warm up on, not looked at.)
        valley("frontier-warm-up", on, 11.0, 0.0, 330.0, -4.0, false);
        let picture = |what: &str, falls| {
            *FALLS.lock().unwrap() = falls;
            let data = valley(&format!("frontier-{name}-{what}"), on, 11.0, 0.0, 330.0, -4.0, false);
            *FALLS.lock().unwrap() = None;
            data
        };
        let (snow, rain, roof) = (picture("snow", Some((Falls::Snow, false))), picture("rain", Some((Falls::Rain, false))), picture("under-a-roof", Some((Falls::Snow, true))));
        // (Last: the first picture of a run was seen without its sky.)
        let bare = picture("bare", None);
        // The share of the picture that is not as it is without.
        let other = |data: &[u8]| data.chunks(4).zip(bare.chunks(4)).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 6)).count() as f32 / (960.0 * 540.0);
        let [snow, rain, roof] = [&snow, &rain, &roof].map(|d| other(d));
        eprintln!("{name}: snow on {snow:.4} of the picture, rain on {rain:.4}, under a roof {roof:.4}");
        assert!(snow > 0.004 && snow < 0.5 && rain > 0.004 && rain < 0.5, "{name}: snow {snow}, rain {rain}");
        assert!(roof < snow * 0.2, "{name}: {roof} under a roof");
    }
}
