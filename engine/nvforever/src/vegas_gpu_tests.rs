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
use bevy::render::render_resource::{CachedPipelineState, PipelineCache, TextureFormat, TextureUsages};
use bevy::render::settings::{Backends, WgpuSettings};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::render::RenderApp;
use nvf_assets::nif_material::{NifMaterial, NifMaterialPlugin};
use std::sync::Mutex;

static FAULTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[derive(Resource, Default)]
struct Shot(Option<Image>);

/// Bevy with a Vulkan device and no window, and the rows `on`.
fn device(on: &[&str]) -> App {
    let mut app = App::new();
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
    yard(crate::sky::authored_session_sky(), on, hdr, msaa, indoors)
}

fn yard(mut sky: crate::sky::SkyState, on: &[&str], hdr: bool, msaa: Msaa, indoors: bool) -> App {
    let mut app = device(on);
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
    app.finish();
    app.cleanup();
    app
}

#[derive(Resource)]
struct Target(Handle<Image>);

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
fn take(name: &str, app: &mut App) -> Vec<u8> {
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
    assert_eq!(data.len(), 320 * 180 * 4, "{name}");
    if let Ok(folder) = std::env::var("VEGAS_SHOTS") {
        let file = std::fs::File::create(std::path::Path::new(&folder).join(format!("{name}.png"))).unwrap();
        let mut png = png::Encoder::new(file, 320, 180);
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
        let mut app = yard(crate::vegas_sun::clear_mojave(14.5, 0.0), &[], hdr, msaa, false);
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
