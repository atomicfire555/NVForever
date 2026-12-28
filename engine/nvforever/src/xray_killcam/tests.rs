use super::*;
use nvf_assets::actor::{spawn_actor, PreparedSkeleton};
use nvf_play::plugin_ports::xray_killcam::Config;
use nvf_play::plugin_ports::Keys;

const WHO: u32 = 0x0100_0042;

fn hit(location: i32, at: [f32; 3], dir: [f32; 3]) -> Hit {
    Hit { actor: WHO, body: Body::Person, location, at, dir, blow: Blow::Round(0.6), died: true, crippled: false, critical: true }
}

/// Someone standing at the origin of the game's world.
fn stand(app: &mut App, skel: &Arc<PreparedSkeleton>) -> Vec<Entity> {
    let world = app.world_mut();
    let parent = world.spawn((crate::world::game_to_bevy(), Visibility::default())).id();
    let mut commands = world.commands();
    let rig = spawn_actor(&mut commands, parent, Transform::IDENTITY, skel, &[]);
    commands.entity(rig.root).insert(ActorRig { reference: WHO, base: 1, body: 1, skeleton: "made\\up.nif".into(), skel: skel.clone(), nodes: rig.nodes.clone(), base_scale: 1.0 });
    let nodes = rig.nodes.clone();
    world.flush();
    nodes
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(TransformPlugin)
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<XRayMaterial>>()
        .init_resource::<Picture>()
        .insert_resource(XRayKillcam::of(Config::read(&Keys::default())))
        .add_systems(Update, open)
        .add_systems(PostUpdate, draw.after(bevy::transform::TransformSystems::Propagate));
    app
}

#[test]
fn a_shot_through_the_head_opens_on_the_skull_goes_with_it_and_leaves_nothing_behind() {
    let mut app = app();
    let skel = Arc::new(anatomy::tests::person());
    let nodes = stand(&mut app, &skel);
    app.update();
    let before = app.world_mut().query::<Entity>().iter(app.world()).count();
    // From the front, into the forehead: the head bone stands at 114.
    let start = [0.0, 9.0, 121.0];
    app.world_mut().resource_mut::<XRayKillcam>().start(hit(1, start, [0.0, -1.0, 0.0]), 1.0);
    app.update();
    {
        let st = app.world().resource::<Picture>();
        let o = st.open.as_ref().expect("open");
        assert_eq!(o.tracks.len(), 1);
        assert_eq!(o.tracks[0].node, skel.by_name["Bip01 Head"]);
        assert!(o.round.is_some() && o.drawn.len() > 15);
        let chips = o.loose.iter().filter(|l| !l.falls).count();
        assert!((10..=SPLINTERS).contains(&chips), "{chips}");
        assert!(o.loose.iter().filter(|l| l.falls).count() > 30);
    }
    let at = |app: &App| app.world().resource::<XRayKillcam>().shown.unwrap().at;
    assert!(at(&app).distance(Vec3::from_array(start)) < 1e-2);
    // The head falls back: the wound goes with it.
    app.world_mut().get_mut::<Transform>(nodes[skel.by_name["Bip01 Head"]]).unwrap().translation.y -= 30.0;
    app.world_mut().resource_mut::<XRayKillcam>().step(1.0);
    app.update();
    assert!(at(&app).distance(Vec3::new(0.0, -21.0, 121.0)) < 1e-2, "{:?}", at(&app));
    // The round is on its way through and the shader knows how far.
    let st = app.world().resource::<Picture>();
    let u = app.world().resource::<Assets<XRayMaterial>>().get(&st.coats.as_ref().unwrap()[2]).unwrap().u;
    let front = st.open.as_ref().unwrap().flight.front(1.0);
    assert!(front > 0.0 && (u.way[0].w - front).abs() < 1e-3 && u.how.z == 1.0 && u.how.y == 1.0);
    // Its time is over.
    app.world_mut().resource_mut::<XRayKillcam>().step(3.1);
    app.update();
    app.update();
    assert!(app.world().resource::<Picture>().open.is_none());
    assert_eq!(app.world_mut().query::<Entity>().iter(app.world()).count(), before);
}

#[test]
fn earlier_wounds_stay_and_the_newest_is_the_one_that_opens() {
    let mut app = app();
    let skel = Arc::new(anatomy::tests::person());
    stand(&mut app, &skel);
    app.update();
    for n in 0..6 {
        app.world_mut().resource_mut::<XRayKillcam>().start(hit(0, [n as f32 - 3.0, 12.0, 95.0], [0.0, -1.0, 0.0]), 1.0);
        app.update();
    }
    let st = app.world().resource::<Picture>();
    assert_eq!(st.open.as_ref().unwrap().tracks.len(), TRACKS);
    let u = app.world().resource::<Assets<XRayMaterial>>().get(&st.coats.as_ref().unwrap()[2]).unwrap().u;
    assert_eq!(u.how.z, TRACKS as f32);
    // The newest is closed as yet, the ones before it open.
    assert!((u.from[0].x - 2.0).abs() < 1e-3 && u.way[0].w < 0.0 && u.way[1].w > 100.0);
}

#[test]
fn a_round_flies_through_and_a_club_stops_in_the_body() {
    let r = Flight::of(Blow::Round(0.5), 14.0, 4.0);
    assert!(r.front(0.0) == -RUN_UP && r.front(4.0 * FLIGHT) > 14.0 + 25.0);
    assert!((r.front(r.comes(7.0)) - 7.0).abs() < 1e-3);
    let c = Flight::of(Blow::Crush, 6.0, 4.0);
    assert_eq!(c.front(4.0), 6.0);
}

/// The shader with a skinned body's and the bones' vertex data.
#[test]
fn the_shader_validates_for_bones_and_for_a_plain_mesh() {
    use crate::mesh_blend_shader_tests::{compose, nif_defs, vendored_modules};
    let mut modules = vendored_modules();
    modules.push(("embedded://nvforever/xray_killcam.wesl".into(), include_str!("../xray_killcam.wesl").into()));
    for vertex in [&[][..], &["VERTEX_COLORS", "VERTEX_UVS_A", "VERTEX_UVS_B"]] {
        let mut defs = nif_defs(true, false, false, false, nvf_assets::nif_surface_blend::HeightLayout::STORED);
        defs.retain(|d| !matches!(d, bevy::shader::ShaderDefVal::Bool(n, _) if n == "VERTEX_COLORS" || n == "VERTEX_UVS_A" || n == "VERTEX_TANGENTS"));
        defs.extend(vertex.iter().map(|d| bevy::shader::ShaderDefVal::from(*d)));
        let source = compose(&modules, "embedded://nvforever/xray_killcam.wesl", &defs);
        assert!(source.contains("fn fragment"));
    }
}

/// The pictures of a few wounds, on a real device: nothing fails, the window shows bones and the
/// view round it stays. `VEGAS_SHOTS=<folder>` keeps them.
#[test]
#[ignore = "needs a Vulkan device"]
fn xray_gpu_wounds_are_drawn_over_the_view() {
    use crate::vegas_gpu_tests::{device, live, take, Size, Target};
    let blows = [
        ("head", 1, [0.4, 11.0, 122.5], [0.05, -1.0, -0.06], Blow::Round(0.5)),
        ("chest", 0, [-3.0, 12.0, 98.0], [0.1, -1.0, 0.0], Blow::Round(0.6)),
        ("belly", 0, [2.0, 12.0, 80.0], [-0.1, -1.0, 0.05], Blow::Round(0.8)),
        ("arm", 3, [-16.5, 7.0, 84.0], [0.2, -1.0, 0.0], Blow::Round(0.4)),
        ("leg", 7, [6.4, 8.0, 48.0], [0.0, -1.0, 0.0], Blow::Round(0.6)),
        ("cut", 0, [3.0, 10.0, 99.0], [-0.2, -1.0, -0.1], Blow::Cut),
        ("crush", 1, [4.0, 9.0, 124.0], [-0.4, -1.0, 0.0], Blow::Crush),
    ];
    for (name, location, at, dir, blow) in blows {
        let mut app = device(&[]);
        app.insert_resource(XRayKillcam::of(Config::read(&Keys::default()))).add_plugins(XRayKillcamPlugin);
        live(&app);
        let size = Size(640, 360);
        let mut image = Image::new_target_texture(size.0 as u32, size.1 as u32, TextureFormat::Rgba8UnormSrgb, None);
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        app.insert_resource(Target(target.clone())).insert_resource(size);
        let eye = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Camera { clear_color: Color::srgb(0.45, 0.5, 0.55).into(), ..default() },
                RenderTarget::Image(target.into()),
                Projection::Perspective(PerspectiveProjection { near: 1.0, far: 10_000.0, ..default() }),
                Transform::default(),
                nvf_play::PlayerCamera,
                bevy::ui::IsDefaultUiCamera,
            ))
            .id();
        app.world_mut().spawn((DirectionalLight::default(), Transform::from_xyz(1.0, 2.0, 1.0).looking_at(Vec3::ZERO, Vec3::Y)));
        let skel = Arc::new(anatomy::tests::person());
        let nodes = stand(&mut app, &skel);
        flesh(&mut app, &skel, &nodes);
        app.finish();
        app.cleanup();
        app.update();
        let blow = Hit { blow, ..hit(location, at, dir) };
        app.world_mut().resource_mut::<XRayKillcam>().start(blow, if name == "leg" { -1.0 } else { 1.0 });
        for (n, wait) in [0.5f32, 0.7, 1.3].into_iter().enumerate() {
            app.world_mut().resource_mut::<XRayKillcam>().step(wait);
            app.update();
            let (from, to) = app.world().resource::<XRayKillcam>().close_up().unwrap();
            let look = Transform::from_translation(space::to_bevy(from.to_array())).looking_at(space::to_bevy(to.to_array()), Vec3::Y);
            *app.world_mut().get_mut::<Transform>(eye).unwrap() = look;
            for _ in 0..3 {
                app.update();
            }
            let data = take(&format!("xray_{name}_{n}"), &mut app);
            let at = |x: usize, y: usize| data[(y * size.0 + x) * 4..][..3].to_vec();
            // The corner is the view's, the middle the picture's.
            assert!(at(3, 3).iter().zip([115, 128, 140]).all(|(a, b)| a.abs_diff(b) < 4), "{name}: {:?}", at(3, 3));
            let bright = (0..size.1).step_by(4).flat_map(|y| (0..size.0).step_by(4).map(move |x| (x, y))).filter(|&(x, y)| at(x, y)[0] > 150).count();
            assert!(bright > 40 || std::env::var_os("VEGAS_SHOTS").is_some(), "{name}: {bright} bright spots");
        }
    }
}

/// Plain limbs round the made-up skeleton, as an actor's drawn shapes are.
fn flesh(app: &mut App, skel: &Arc<PreparedSkeleton>, nodes: &[Entity]) {
    let grey = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(Color::srgb(0.4, 0.36, 0.3));
    for (bone, radius, long, middle) in [
        ("Bip01 Head", 7.0, 5.0, Vec3::new(0.0, 1.0, 7.0)),
        ("Bip01 Spine1", 12.0, 28.0, Vec3::new(0.0, 0.0, 6.0)),
        ("Bip01 L UpperArm", 4.0, 16.0, Vec3::new(-2.0, 0.0, -9.0)),
        ("Bip01 R UpperArm", 4.0, 16.0, Vec3::new(2.0, 0.0, -9.0)),
        ("Bip01 L Thigh", 6.5, 26.0, Vec3::new(0.0, 0.0, -14.0)),
        ("Bip01 R Thigh", 6.5, 26.0, Vec3::new(0.0, 0.0, -14.0)),
    ] {
        let cpu = Mesh::from(Capsule3d::new(radius, long)).rotated_by(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)).translated_by(middle);
        let drawn = app.world_mut().resource_mut::<Assets<Mesh>>().add(cpu.clone());
        let shape = LimbShape { cap: false, partitions: default(), cpu: Arc::new(cpu), shaped: None, bones: vec![bone.into()], binds: None, texture: None };
        app.world_mut().spawn((Mesh3d(drawn), MeshMaterial3d(grey.clone()), RefVisual(WHO), shape, Transform::IDENTITY, Visibility::Inherited, ChildOf(nodes[skel.by_name[bone]])));
    }
}
