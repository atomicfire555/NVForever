//! Every system of the Vegas Shaders port, and of the engine's own parts it changed, as the game
//! starts them (docs/design/vegas-shaders.md). Bevy looks at what a system asks for when its
//! schedule is first run, not before: one that asks twice for the same thing ends the game there, and
//! a test that only calls its functions never sees it.
use bevy::ecs::schedule::Schedules;
use bevy::prelude::*;
use bevy::render::settings::WgpuSettings;
use bevy::render::RenderApp;
use std::sync::Mutex;

static FAULTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn there<T: Plugin>(app: &App, _: &T) -> bool {
    app.is_plugin_added::<T>()
}

fn said(e: &Box<dyn std::any::Any + Send>) -> String {
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(ToString::to_string)).unwrap_or_default()
}

/// The schedules of `world`, each made ready to run.
fn ready(world: &mut World, whose: &str) -> Vec<String> {
    let labels: Vec<_> = world.resource::<Schedules>().iter().map(|(_, s)| s.label()).collect();
    let mut wrong = Vec::new();
    for label in labels {
        let Some(mut schedule) = world.resource_mut::<Schedules>().remove(label) else { continue };
        // (One that fails is told and the rest looked at too.)
        for _ in 0..40 {
            let told = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| schedule.initialize(world))) {
                Ok(Ok(_)) => break,
                Ok(Err(e)) => e.to_string(schedule.graph(), world),
                Err(e) => said(&e),
            };
            let told = format!("{whose} {label:?}: {told}");
            if wrong.contains(&told) {
                break;
            }
            wrong.push(told);
        }
        world.resource_mut::<Schedules>().insert(schedule);
    }
    wrong
}

/// (In a process of its own: what it switches on is on for the whole process.)
#[test]
fn every_system_of_the_port_starts() {
    let run = std::process::Command::new(std::env::current_exe().expect("this program"))
        .args(["vegas_start_tests::all_of_it", "--exact", "--ignored", "--nocapture", "--test-threads=1"])
        .output()
        .expect("started again");
    let told = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    assert!(run.status.success() && told.contains("1 passed"), "{told}");
}

#[test]
#[ignore = "switches things on for the whole process: every_system_of_the_port_starts runs it"]
fn all_of_it() {
    nvf_assets::authored::set_physical_pbr(true);
    // (On from the start, as with the row: some of it is only there then.)
    let _ = nvf_assets::vegas_materials::set_enabled(true, None);
    assert!(nvf_assets::vegas_materials::enabled());
    let mut app = App::new();
    // No card is asked for; the render world is there all the same, for what adds systems to it.
    let mut drawing = SubApp::new();
    drawing.world_mut().init_resource::<bevy::render::MainWorld>();
    app.insert_sub_app(RenderApp, drawing);
    app.add_plugins(
        DefaultPlugins
            .build()
            .set(bevy::render::RenderPlugin { render_creation: WgpuSettings { backends: None, ..default() }.into(), ..default() })
            .set(WindowPlugin { primary_window: None, exit_condition: bevy::window::ExitCondition::DontExit, close_when_requested: false, ..default() })
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::log::LogPlugin>()
            .disable::<bevy::audio::AudioPlugin>(),
    );
    app.insert_resource(crate::vegas_sun::clear_mojave(13.0, 0.0));
    // The port's own, then the engine's that hold the rest of it, or that it changed.
    let mut wrong = Vec::new();
    macro_rules! start {
        ($($plugin:expr),* $(,)?) => {$(
            let plugin = $plugin;
            // (Some come with another.)
            if !there(&app, &plugin) {
                let name = plugin.name().to_string();
                if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { app.add_plugins(plugin); })) {
                    wrong.push(format!("{name}: {}", said(&e)));
                }
            }
        )*};
    }
    start!(
        crate::tool_panel::ToolPanelPlugin,
        crate::vegas_settings::VegasSettingsPlugin,
        crate::vegas_cloth::VegasClothPlugin,
        crate::vegas_grass::VegasGrassPlugin,
        crate::vegas_weather::VegasWeatherPlugin,
        crate::vegas_marks::VegasMarksPlugin,
        crate::vegas_blood::VegasBloodPlugin,
        crate::vegas_coats::VegasCoatsPlugin,
        crate::vegas_menu::VegasMenuPlugin,
        crate::imagespace::ImageSpacePlugin,
        crate::sky::SkyPlugin,
        crate::cloud_shadows::CloudShadowsPlugin,
        crate::volumetric_clouds::VolumetricCloudsPlugin,
        crate::graphics::GraphicsPlugin(crate::graphics::Graphics::only(&[]).expect("no keys"), Msaa::Off, None),
        crate::physical_ibl::PhysicalIblPlugin,
        crate::tone_presets::TonePresetsPlugin,
        crate::sun_visibility::SunVisibilityPlugin,
        crate::sss::SssPlugin,
        crate::surface_buffer::SurfaceBufferPlugin,
        crate::water::WaterPlugin,
        crate::underwater_caustics::UnderwaterCausticsPlugin,
        crate::tree::TreePlugin,
        crate::terrain::TerrainPlugin,
        crate::flashlight::FlashlightPlugin,
        crate::grass::GrassPlugin(crate::grass::GrassConfig { enabled: true, fade_start: 7000.0, fade_range: 1000.0, light: (1.0, 1.0), generate: default() }),
    );
    app.add_systems(Update, (crate::sky::update_sky, crate::sky::update_clouds, crate::sky::update_night_sky));
    wrong.extend(ready(app.world_mut(), "the game"));
    wrong.extend(ready(app.sub_app_mut(RenderApp).world_mut(), "the drawing"));
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    // And run: what a system asks for has to be there too.
    app.set_error_handler(|e, about| FAULTS.lock().unwrap().push(format!("{}: {e}", about.name())));
    for _ in 0..3 {
        app.main_mut().run_default_schedule();
    }
    let faults: Vec<String> = FAULTS.lock().unwrap().iter().filter(|f| f.contains("vegas_") || f.contains("for_rays")).cloned().collect();
    assert!(faults.is_empty(), "{}", faults.join("\n\n"));
}
