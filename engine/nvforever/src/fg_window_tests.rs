//! FSR 3.1 frame generation in a window of its own, from the camera to the presents: the frames
//! made, their order and their spacing, with the presenter's thread and the pipelined renderer
//! as the game has them. Needs a display and a Vulkan device (a software one will do), so it is
//! run by name: `xvfb-run cargo test -p nvforever --lib fg_window -- --ignored --test-threads 1`.
//! `FG_WINDOW_FRAMES=<1 to 3>` asks for that many between real ones; `NVF_FRAME_GEN_CAPTURE_DIR`
//! keeps pictures of the frames (frame_gen.rs `Capture`).
use super::*;
use crate::fsr::{FsrQuality, FsrUpscaling};
use crate::upscaler::{UpscaleQuality, UpscalerChoice};
use bevy::render::error_handler::{RenderErrorHandler, RenderErrorPolicy};
use bevy::render::settings::{Backends, WgpuSettings};
use std::sync::Mutex as StdMutex;

static FAULTS: StdMutex<Vec<String>> = StdMutex::new(Vec::new());

/// What one run came to.
#[derive(Resource, Clone, Default)]
struct Came(std::sync::Arc<StdMutex<Found>>);

#[derive(Clone, Copy, Default, Debug)]
struct Found {
    supported: bool,
    usable: bool,
    real: u64,
    generated: u64,
    dropped: u64,
    failed: bool,
}

#[derive(Component)]
struct Moves;

/// Plays `seconds` in a window with `frames` generated ones asked for.
fn play(frames: u32, seconds: f32) -> Found {
    FAULTS.lock().unwrap().clear();
    let came = Came::default();
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .build()
            .set(bevy::render::RenderPlugin {
                render_creation: WgpuSettings { backends: Some(Backends::VULKAN), force_fallback_adapter: true, ..default() }.into(),
                synchronous_pipeline_compilation: true,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window { resolution: (480, 270).into(), present_mode: bevy::window::PresentMode::Fifo, ..default() }),
                ..default()
            })
            .set(bevy::winit::WinitPlugin { run_on_any_thread: true })
            .disable::<bevy::log::LogPlugin>()
            .disable::<bevy::audio::AudioPlugin>(),
    );
    app.insert_resource(bevy::winit::WinitSettings::continuous());
    app.insert_resource(RenderErrorHandler(|error, _, _| {
        FAULTS.lock().unwrap().push(error.description.clone());
        RenderErrorPolicy::StopRendering
    }));
    let mut graphics = crate::graphics::Graphics::only(&[]).expect("no keys");
    graphics.upscaler = UpscalerChoice::Fsr(UpscaleQuality::NativeAa);
    app.insert_resource(graphics);
    app.add_plugins((crate::upscaler::prep::PrepPlugin, crate::fsr::FsrPlugin))
        .add_plugins(crate::frame_pace::FramePacePlugin(crate::frame_pace::FramePace { sync: crate::frame_pace::DisplaySync::Vsync, cap: 0 }))
        .add_plugins(crate::anti_lag::AntiLagPlugin(false))
        .add_plugins(FrameGenPlugin(FrameGenKind::Fsr))
        .insert_resource(DlssgFrames(frames))
        .insert_resource(came.clone())
        .add_systems(Update, crate::upscaler::follow_request)
        .add_systems(Startup, |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>| {
            commands.spawn((Mesh3d(meshes.add(Cuboid::new(2.0, 2.0, 2.0))), MeshMaterial3d(materials.add(Color::srgb(0.9, 0.3, 0.1))), Transform::default(), Moves));
            commands.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(60.0, 60.0))), MeshMaterial3d(materials.add(Color::srgb(0.3, 0.5, 0.3))), Transform::from_xyz(0.0, -2.0, 0.0)));
            commands.spawn((DirectionalLight::default(), Transform::from_xyz(3.0, 6.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y)));
            commands.spawn((
                Camera3d::default(),
                Msaa::Off,
                FsrUpscaling { quality: FsrQuality::NativeAa, ..default() },
                Transform::from_xyz(0.0, 1.5, 9.0).looking_at(Vec3::ZERO, Vec3::Y),
            ));
        })
        .add_systems(Update, move |time: Res<Time<Real>>, mut moving: Query<&mut Transform, With<Moves>>, support: Res<FrameGenSupport>, usable: Res<FrameGenUsable>, came: Res<Came>, mut exit: MessageWriter<AppExit>| {
            for mut at in &mut moving {
                at.translation.x = (time.elapsed_secs() * 1.5).sin() * 4.0;
            }
            let mut found = came.0.lock().unwrap();
            (found.supported, found.usable) = (support.0, usable.0);
            if time.elapsed_secs() > seconds || !FAULTS.lock().unwrap().is_empty() {
                exit.write(AppExit::Success);
            }
        });
    let into = came.clone();
    app.sub_app_mut(RenderApp).add_systems(
        RenderGraph,
        (move |stats: Res<Stats>, presenters: Res<Presenters>| {
            let mut found = into.0.lock().unwrap();
            (found.real, found.generated, found.failed) = (stats.real.load(Ordering::Relaxed), stats.generated.load(Ordering::Relaxed), presenters.failed);
            found.dropped = presenters.running.iter().map(|p| p.1.shared().dropped.load(Ordering::Relaxed)).sum();
        })
        .after(RenderGraphSystems::Finish),
    );
    app.run();
    assert_eq!(*FAULTS.lock().unwrap(), Vec::<String>::new());
    let found = *came.0.lock().unwrap();
    eprintln!("{frames} asked for: {found:?}");
    found
}

/// Two, three and four times the frames: each real one brings the frames asked for, and the
/// presenter goes on to the end.
#[test]
#[ignore = "needs a display and a Vulkan device"]
fn fg_window_every_multiple_presents() {
    // (One process holds one event loop: which multiple is asked for from outside.)
    let frames = std::env::var("FG_WINDOW_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
    let found = play(frames, 7.0);
    assert!(found.supported, "this device cannot");
    assert!(found.usable && !found.failed, "{found:?}");
    // (The first frames have none before them to go from. A software device draws a few a second.)
    let whole = found.generated / u64::from(frames);
    assert!(found.real > 8 && found.generated.is_multiple_of(u64::from(frames)), "{found:?}");
    assert!(whole + 10 >= found.real && whole <= found.real, "{whole} real frames had theirs: {found:?}");
}
