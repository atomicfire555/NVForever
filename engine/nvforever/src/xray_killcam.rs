//! Draws Sniper Elite Killcam's wounds (nvf-play `plugin_ports::xray_killcam`, which has the
//! settings, picks the hits and places the camera).
//!
//! - **The picture** is a layer over the view, as VATS' lit part is (`vats_highlight.rs`): a
//!   camera of its own at the player's ([`LAYER`], the same place and field of view) draws the
//!   bones and organs with their body round them as a dim shell, into a picture whose alpha is
//!   a round window about the wound. So nothing in the world stands in front of it, and the
//!   picture's own smoothing, light and fog do not touch it [design].
//! - **Bones and organs** (`anatomy.rs`) hang on the actor's own nodes, so they fall with it.
//!   The body round them is the shapes it is drawn with, copied into the layer.
//! - **The wound** is a way through the body kept in the frame of the bone it struck
//!   ([`Track`]); the shader opens it as the round comes to it. Splinters come from the bone
//!   it passes through, blood from both ends. An actor keeps its earlier wounds until another
//!   game is loaded [documented: "for the rest of the session"].
//! - All of it is there only while a wound is shown: nothing runs or is drawn otherwise.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat, TextureUsages};
use bevy::shader::ShaderRef;
use bevy::window::PrimaryWindow;
use fnv_combat::rng::SplitMix;
use nvf_assets::actor::LimbShape;
use nvf_play::plugin_ports::xray_killcam::{Blow, Body, Hit, Shown, XRayKillcam};
use nvf_play::{space, RefVisual};
use std::collections::HashMap;
use std::sync::Arc;

use crate::limbs::ActorRig;
use crate::vats_highlight::{copy_draw, mesh_is_skinned, CopyDraw};

mod anatomy;

/// The render layer its camera sees and nothing else does.
pub const LAYER: usize = 16;
/// Wounds of one actor in the picture at most: the newest and the ones before it.
const TRACKS: usize = 4;
/// The round starts this far before the wound, units [design].
const RUN_UP: f32 = 22.0;
/// The share of the time after which the round has left [design].
const FLIGHT: f32 = 0.55;
/// Splinters and drops at most.
const SPLINTERS: usize = 56;
const DROPS: f32 = 40.0;
/// The window's radius as a share of the close-up's distance [design].
const WINDOW: f32 = 0.6;

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct XRayUniform {
    window: Vec4,
    how: Vec4,
    from: [Vec4; TRACKS],
    way: [Vec4; TRACKS],
    side: [Vec4; TRACKS],
    more: [Vec4; TRACKS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Coat {
    /// The far side of the body, behind all the rest.
    Back,
    /// Its near side's rim, added.
    Rim,
    /// Bones and organs, both faces.
    Tissue,
    /// The round, splinters and blood.
    Loose,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(Coat)]
pub struct XRayMaterial {
    #[uniform(0)]
    u: XRayUniform,
    coat: Coat,
}

impl From<&XRayMaterial> for Coat {
    fn from(m: &XRayMaterial) -> Coat {
        m.coat
    }
}

impl Material for XRayMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://nvforever/xray_killcam.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        if self.coat == Coat::Rim {
            AlphaMode::Add
        } else {
            AlphaMode::Opaque
        }
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = match key.bind_group_data {
            Coat::Back => Some(Face::Front),
            Coat::Rim => Some(Face::Back),
            Coat::Tissue | Coat::Loose => None,
        };
        Ok(())
    }
}

/// A way through a body, in the frame of the skeleton node it struck.
#[derive(Clone, Copy, Debug)]
struct Track {
    node: usize,
    from: Vec3,
    way: Vec3,
    side: Vec3,
    radius: f32,
    /// How many times wider a cut is along `side`.
    wide: f32,
    deepest: f32,
    /// How far bone cracks, in radii; a blunt blow breaks and does not pierce.
    crack: f32,
    blunt: bool,
}

/// A thing in flight: a splinter, a drop of blood.
struct Loose {
    entity: Entity,
    /// When the round comes by, seconds of the picture.
    born: f32,
    from: Vec3,
    speed: Vec3,
    axis: Vec3,
    spin: f32,
    size: Vec3,
    /// A drop falls.
    falls: bool,
}

/// How the round goes: the time it comes to a depth of the wound, and the other way round.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flight {
    pace: f32,
    /// It comes out here.
    through: f32,
    round: bool,
}

impl Flight {
    fn of(blow: Blow, through: f32, seconds: f32) -> Flight {
        let round = matches!(blow, Blow::Round(_));
        // A round flies through and out of the window; a blade or a club stops in the body.
        let way = if round { RUN_UP + through + 26.0 } else { RUN_UP + through };
        Flight { pace: way / (seconds * if round { FLIGHT } else { 0.14 }).max(0.1), through, round }
    }

    /// How far along the wound its point is after `real` seconds.
    fn front(self, real: f32) -> f32 {
        let f = -RUN_UP + self.pace * real;
        if self.round {
            f
        } else {
            f.min(self.through)
        }
    }

    fn comes(self, along: f32) -> f32 {
        ((along + RUN_UP) / self.pace).max(0.0)
    }
}

/// How thick the body is where it was hit, a person's units [design].
fn thickness(hit: &Hit) -> f32 {
    let part = match hit.location {
        1 | 2 | 13 => 14.0,
        0 => 17.0,
        3..=6 => 7.0,
        _ => 10.0,
    };
    part * match hit.body {
        Body::Mutant => 1.35,
        Body::Behemoth => 2.6,
        _ => 1.0,
    }
}

impl Track {
    /// The wound of `hit` (its place and way in the world, Bevy's axes) struck into the node
    /// that stands at `node`.
    fn of(hit: &Hit, at: Vec3, dir: Vec3, severity: f32, node: usize, node_at: &GlobalTransform) -> Track {
        let more = if hit.died { severity / 1.3 } else { 1.0 };
        let (radius, wide, deepest, crack, blunt) = match hit.blow {
            Blow::Round(r) => (r * 1.7 * more, 1.0, 1000.0, 3.4, false),
            Blow::Cut => (0.32 * more, 9.0, 9.0 * more.min(1.6), 2.4, false),
            Blow::Crush => (2.3 * more.min(1.6), 1.0, 7.0 * more.min(1.6), 3.0, true),
        };
        let back = node_at.affine().inverse();
        let turn = |v: Vec3| back.transform_vector3(v).normalize_or(Vec3::Y);
        // A cut lies aslant across its way.
        let side = (dir.cross(Vec3::Y).normalize_or(Vec3::X) + Vec3::Y * 0.5).reject_from(dir).normalize_or(Vec3::X);
        Track { node, from: back.transform_point3(at), way: turn(dir), side: turn(side), radius, wide, deepest, crack, blunt }
    }

    /// Into the shader's numbers with the node where it is now; `open`: how far it is open.
    fn put(&self, u: &mut XRayUniform, i: usize, node: &GlobalTransform, open: f32) {
        let a = node.affine();
        let turn = |v: Vec3| a.transform_vector3(v).normalize_or(Vec3::Y);
        u.from[i] = a.transform_point3(self.from).extend(self.radius);
        u.way[i] = turn(self.way).extend(open);
        u.side[i] = turn(self.side).extend(self.wide);
        u.more[i] = Vec4::new(self.deepest, self.crack, f32::from(u8::from(self.blunt)), 0.0);
    }
}

type Pieces = Arc<Vec<(usize, Handle<Mesh>, Vec<Vec3>)>>;

/// The camera, its picture and the node the picture is on.
struct View {
    camera: Entity,
    node: Entity,
    image: Handle<Image>,
    size: (u32, u32),
}

/// A wound being shown.
struct Open {
    serial: u32,
    rig: Entity,
    nodes: Vec<Entity>,
    tracks: Vec<Track>,
    flight: Flight,
    round: Option<Entity>,
    loose: Vec<Loose>,
    /// Bones, organs and the body's copies.
    drawn: Vec<Entity>,
    /// The body's copies were made (its shapes may still load).
    body: bool,
}

#[derive(Resource)]
struct Picture {
    open: Option<Open>,
    view: Option<View>,
    coats: Option<[Handle<XRayMaterial>; 4]>,
    /// The round, a splinter, a drop.
    things: Option<[Handle<Mesh>; 3]>,
    /// By skeleton.
    pieces: HashMap<String, Pieces>,
    /// Each actor's wounds, oldest first.
    old: HashMap<u32, Vec<Track>>,
    rng: SplitMix,
    shown: u32,
}

impl Default for Picture {
    fn default() -> Self {
        Picture { open: None, view: None, coats: None, things: None, pieces: HashMap::new(), old: HashMap::new(), rng: SplitMix(0x5852_4159), shown: 0 }
    }
}

pub struct XRayKillcamPlugin;

impl Plugin for XRayKillcamPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "xray_killcam.wesl");
        app.add_plugins(MaterialPlugin::<XRayMaterial>::default()).init_resource::<Picture>();
        let wanted = |x: Option<Res<XRayKillcam>>, p: Res<Picture>| p.open.is_some() || p.view.is_some() || x.is_some_and(|x| x.shown.is_some());
        app.add_systems(Update, (open, view).chain().after(nvf_play::PlaySet::Activation).run_if(wanted))
            .add_systems(PostUpdate, draw.after(bevy::transform::TransformSystems::Propagate).run_if(|p: Res<Picture>| p.open.is_some()))
            .add_systems(Last, report);
    }
}

/// The node nearest to a wound: the one whose own bones come nearest to its way.
fn struck(pieces: &Pieces, nodes: &[GlobalTransform], at: Vec3, dir: Vec3, deep: f32) -> Option<usize> {
    let near = |p: Vec3| {
        let q = p - at;
        (q - dir * q.dot(dir).clamp(0.0, deep)).length_squared()
    };
    pieces
        .iter()
        .filter_map(|(n, _, points)| {
            let g = nodes.get(*n)?;
            let d = points.iter().step_by(3).map(|p| near(g.transform_point(*p))).fold(f32::INFINITY, f32::min);
            Some((*n, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|n| n.0)
}

type Shapes<'w, 's> = Query<'w, 's, (Entity, &'static RefVisual, &'static LimbShape, Option<&'static SkinnedMesh>, &'static Mesh3d)>;

/// Start and end what is shown: the actor's bones and body into the layer, the round, the
/// splinters and the blood.
#[allow(clippy::too_many_arguments)]
fn open(
    mut commands: Commands,
    x: Option<Res<XRayKillcam>>,
    mut state: ResMut<Picture>,
    rigs: Query<(Entity, &ActorRig)>,
    places: Query<&GlobalTransform>,
    shapes: Shapes,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<XRayMaterial>>,
) {
    let st = &mut *state;
    let shown = x.as_deref().and_then(|x| x.shown);
    if let Some(o) = st.open.as_ref() {
        if shown.is_some_and(|s| s.serial == o.serial) && rigs.contains(o.rig) {
            if !o.body {
                copy_body(&mut commands, st, shown.map_or(0, |s| s.hit.actor), &shapes, &mut meshes);
            }
            return;
        }
        let Some(o) = st.open.take() else { return };
        for e in o.drawn.into_iter().chain(o.round).chain(o.loose.into_iter().map(|l| l.entity)) {
            commands.entity(e).try_despawn();
        }
    }
    let Some((s, c)) = shown.zip(x.as_deref().and_then(XRayKillcam::config)) else { return };
    let Some((root, rig)) = rigs.iter().find(|(_, r)| r.reference == s.hit.actor) else { return };
    let pieces = st
        .pieces
        .entry(rig.skeleton.to_ascii_lowercase())
        .or_insert_with(|| Arc::new(anatomy::build(&rig.skel).into_iter().map(|p| (p.node, meshes.add(p.mesh), p.splinters)).collect()))
        .clone();
    let at_nodes: Vec<GlobalTransform> = rig.nodes.iter().map(|n| places.get(*n).copied().unwrap_or_default()).collect();
    let (at, dir) = (space::to_bevy(s.at.to_array()), space::to_bevy(s.dir.to_array()).normalize_or(Vec3::X));
    let through = thickness(&s.hit);
    let Some(node) = struck(&pieces, &at_nodes, at, dir, through) else { return };
    let coats = st.coats.get_or_insert_with(|| [Coat::Back, Coat::Rim, Coat::Tissue, Coat::Loose].map(|coat| materials.add(XRayMaterial { u: XRayUniform::default(), coat }))).clone();
    let things = st.things.get_or_insert_with(|| [anatomy::round(), anatomy::splinter(), anatomy::drop()].map(|m| meshes.add(m))).clone();
    let layer = || (RenderLayers::layer(LAYER), NoFrustumCulling, NotShadowCaster);

    let track = Track::of(&s.hit, at, dir, c.severity, node, &at_nodes[node]);
    let tracks = st.old.entry(s.hit.actor).or_default();
    tracks.push(track);
    if tracks.len() > TRACKS {
        tracks.remove(0);
    }
    let tracks = tracks.clone();
    let flight = Flight::of(s.hit.blow, through.min(track.deepest), s.seconds);

    let mut drawn = Vec::new();
    for (n, mesh, _) in pieces.iter() {
        let Some(parent) = rig.nodes.get(*n) else { continue };
        // An arm on the near side would hang before a wound of the trunk.
        let name = rig.skel.names.get(*n).cloned().flatten().unwrap_or_default().to_ascii_lowercase();
        if s.hit.location == 0 && *n != node && ["arm", "hand"].iter().any(|a| name.ends_with(a)) {
            continue;
        }
        drawn.push(commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(coats[2].clone()), Transform::IDENTITY, Visibility::Inherited, layer(), ChildOf(*parent))).id());
    }
    let rng = &mut st.rng;
    let mut any = |low: f32, high: f32| low + (high - low) * rng.next_f32();
    let mut loose = Vec::new();
    let put = |commands: &mut Commands, mesh: &Handle<Mesh>| commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(coats[3].clone()), Transform::from_scale(Vec3::ZERO), Visibility::Inherited, layer())).id();
    let round = match s.hit.blow {
        Blow::Round(_) => Some(put(&mut commands, &things[0])),
        _ => None,
    };
    // Splinters: from the bone in the round's way.
    let reach = track.radius * 1.5;
    let mut hits: Vec<(Vec3, f32)> = Vec::new();
    for (n, _, points) in pieces.iter() {
        for p in points {
            let p = at_nodes[*n].transform_point(*p);
            let along = (p - at).dot(dir);
            let off = (p - at).reject_from(dir);
            if (-2.0..=track.deepest.min(60.0)).contains(&along) && off.length() < reach {
                hits.push((p, along));
            }
        }
    }
    let every = (hits.len() / SPLINTERS).max(1);
    for (p, along) in hits.iter().step_by(every).take(SPLINTERS) {
        let out = (*p - at).reject_from(dir).normalize_or(Vec3::Y);
        let wild = Vec3::new(any(-1.0, 1.0), any(-1.0, 1.0), any(-1.0, 1.0));
        let size = track.radius.clamp(0.4, 1.8) * any(0.16, 0.5);
        loose.push(Loose {
            entity: put(&mut commands, &things[1]),
            born: flight.comes(*along),
            from: *p,
            speed: dir * any(2.0, 17.0) + out * any(1.0, 7.0) + wild * 3.0,
            axis: wild.normalize_or(Vec3::X),
            spin: any(-7.0, 7.0),
            size: Vec3::new(size * any(0.5, 1.0), size * any(0.35, 0.8), size * any(0.9, 2.2)),
            falls: false,
        });
    }
    // Blood: a little back out of the way in, most of it out of the other side.
    let drops = (DROPS * c.blood) as usize;
    for i in 0..drops {
        let back = i % 4 == 0 || !flight.round;
        let wild = Vec3::new(any(-1.0, 1.0), any(-1.0, 1.0), any(-1.0, 1.0));
        let from = at + if back { Vec3::ZERO } else { dir * through } + wild * track.radius * 0.6;
        let pace = if back { -any(3.0, 15.0) } else { any(6.0, 34.0) };
        let size = any(0.07, 0.24) * (0.7 + 0.3 * track.radius);
        loose.push(Loose {
            entity: put(&mut commands, &things[2]),
            born: flight.comes(if back { 0.0 } else { through }) + any(0.0, 0.35),
            from,
            speed: dir * pace + wild * any(1.0, 6.0),
            axis: Vec3::X,
            spin: 0.0,
            size: Vec3::splat(size),
            falls: true,
        });
    }
    let bones = hits.len();
    st.open = Some(Open { serial: s.serial, rig: root, nodes: rig.nodes.clone(), tracks, flight, round, loose, drawn, body: false });
    st.shown += 1;
    copy_body(&mut commands, st, s.hit.actor, &shapes, &mut meshes);
    info!(
        "x-ray killcam: {:08X} {:?} at part {}, {} on {}{}, {} bone points in its way",
        s.hit.actor,
        s.hit.blow,
        s.hit.location,
        if s.hit.died { "dead" } else { "alive" },
        rig.skel.names.get(node).cloned().flatten().unwrap_or_default(),
        if s.hit.critical { ", critical" } else { "" },
        bones
    );
}

/// The actor's drawn shapes once more in the layer, as its far side and its near side's rim.
fn copy_body(commands: &mut Commands, st: &mut Picture, actor: u32, shapes: &Shapes, meshes: &mut Assets<Mesh>) {
    let (Some(o), Some(coats)) = (st.open.as_mut(), st.coats.as_ref()) else { return };
    for (e, r, shape, skin, drawn) in shapes {
        if r.0 != actor || shape.cap {
            continue;
        }
        // As `vats_highlight::put_copy`: a skin exactly when the mesh is skinned (#7627).
        let seen = meshes.get(&drawn.0).filter(|m| m.asset_usage.contains(RenderAssetUsages::MAIN_WORLD)).unwrap_or(&shape.cpu);
        let how = copy_draw(Some(mesh_is_skinned(seen)), skin.map(|s| s.joints.len()));
        if matches!(how, CopyDraw::Skip | CopyDraw::Unskinned) {
            continue;
        }
        for coat in &coats[..2] {
            let mut c = commands.spawn((Mesh3d(drawn.0.clone()), MeshMaterial3d(coat.clone()), Transform::IDENTITY, Visibility::Inherited, RenderLayers::layer(LAYER), NoFrustumCulling, NotShadowCaster, ChildOf(e)));
            if let (CopyDraw::Skinned, Some(skin)) = (how, skin) {
                c.insert(skin.clone());
            }
            o.drawn.push(c.id());
        }
        o.body = true;
    }
}

/// Keep the picture's camera while a wound is shown, at the player's eye.
fn view(
    mut commands: Commands,
    mut state: ResMut<Picture>,
    windows: Query<&Window, With<PrimaryWindow>>,
    player: Query<(Entity, &Projection), With<nvf_play::PlayerCamera>>,
    mut own: Query<&mut Projection, Without<nvf_play::PlayerCamera>>,
    mut images: ResMut<Assets<Image>>,
) {
    let st = &mut *state;
    if st.open.is_none() {
        if let Some(v) = st.view.take() {
            commands.entity(v.camera).try_despawn();
            commands.entity(v.node).try_despawn();
        }
        return;
    }
    let Ok((eye, projection)) = player.single() else { return };
    let size = windows.single().map_or((1280, 720), |w| (w.physical_width().max(1), w.physical_height().max(1)));
    let extent = Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 };
    if let Some(v) = st.view.as_mut() {
        if v.size != size {
            if let Some(mut image) = images.get_mut(&v.image) {
                image.resize(extent);
            }
            v.size = size;
        }
        if let Ok(mut p) = own.get_mut(v.camera) {
            *p = projection.clone();
        }
        return;
    }
    let mut image = Image::new_fill(extent, TextureDimension::D2, &[0, 0, 0, 0], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::COPY_SRC | TextureUsages::RENDER_ATTACHMENT;
    let image = images.add(image);
    let camera = commands
        .spawn((
            Name::new("X-ray killcam camera"),
            Camera3d::default(),
            Camera { order: -5, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
            RenderTarget::Image(ImageRenderTarget::from(image.clone())),
            projection.clone(),
            Tonemapping::None,
            DebandDither::Disabled,
            Msaa::Off,
            Transform::IDENTITY,
            RenderLayers::layer(LAYER),
            ChildOf(eye),
        ))
        .id();
    let whole = Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
    let node = commands.spawn((Name::new("X-ray killcam"), whole, ImageNode::new(image.clone()), GlobalZIndex(-1), bevy::picking::Pickable::IGNORE)).id();
    st.view = Some(View { camera, node, image, size });
}

/// How much of the picture shows: in at once, out at the end [design].
fn strength(s: &Shown) -> f32 {
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    ease(s.real / 0.18) * ease((s.seconds - s.real) / 0.3)
}

/// Every frame, with the bones where they are now: the wound's place for the camera, the
/// round, the splinters and the blood, and the shader's numbers.
fn draw(mut state: ResMut<Picture>, x: Option<ResMut<XRayKillcam>>, mut places: Query<(&mut Transform, &mut GlobalTransform)>, mut materials: ResMut<Assets<XRayMaterial>>) {
    let st = &mut *state;
    let Some(mut x) = x else { return };
    let Some(distance) = x.config().map(|c| c.distance) else { return };
    let (Some(o), Some(s), Some(coats)) = (st.open.as_mut(), x.shown.as_mut(), st.coats.as_ref()) else { return };
    let node = |t: &Track| o.nodes.get(t.node).and_then(|n| places.get(*n).ok()).map(|p| *p.1);
    let front = o.flight.front(s.real);
    let mut u = XRayUniform::default();
    let mut count = 0;
    let last = o.tracks.len().saturating_sub(1);
    let mut now = None;
    // The newest first: it is never the one left out.
    for (i, t) in o.tracks.iter().enumerate().rev() {
        let Some(g) = node(t) else { continue };
        t.put(&mut u, count, &g, if i == last { front } else { 1000.0 });
        if i == last {
            now = Some((u.from[count].truncate(), u.way[count].truncate()));
        }
        count += 1;
    }
    let Some((at, dir)) = now else { return };
    (s.at, s.dir) = (Vec3::from_array(space::to_game(at)), Vec3::from_array(space::to_game(dir)));
    u.window = (at + dir * (o.flight.through * 0.4)).extend(distance * WINDOW);
    let mut move_to = |e: Entity, to: Transform| {
        if let Ok((mut t, mut g)) = places.get_mut(e) {
            *t = to;
            // The frame's transforms are already handed down.
            *g = GlobalTransform::from(to);
        }
    };
    if let (Some(e), Blow::Round(r)) = (o.round, s.hit.blow) {
        let turn = Quat::from_rotation_arc(Vec3::Z, dir) * Quat::from_rotation_z(s.real * 9.0);
        move_to(e, Transform { translation: at + dir * front, rotation: turn, scale: Vec3::splat(r) });
    }
    for l in &o.loose {
        let age = s.real - l.born;
        let to = if age <= 0.0 {
            Transform::from_scale(Vec3::ZERO)
        } else {
            // Slowed by what it flies through.
            let gone = (1.0 - (-1.9 * age).exp()) / 1.9;
            let fall = if l.falls { Vec3::NEG_Y * 5.0 * age * age } else { Vec3::NEG_Y * 0.8 * age * age };
            let stretch = if l.falls { Vec3::new(1.0, 1.0, 1.0 + 1.6 * (-2.0 * age).exp()) } else { Vec3::ONE };
            let turn = if l.falls { Quat::from_rotation_arc(Vec3::Z, l.speed.normalize_or(Vec3::Z)) } else { Quat::from_axis_angle(l.axis, l.spin * gone) };
            Transform { translation: l.from + l.speed * gone + fall, rotation: turn, scale: l.size * stretch }
        };
        move_to(l.entity, to);
    }
    for (i, coat) in coats.iter().enumerate() {
        if let Some(mut m) = materials.get_mut(coat) {
            m.u = XRayUniform { how: Vec4::new(i as f32, strength(s), count as f32, 0.0), ..u };
        }
    }
}

fn report(mut exit: MessageReader<AppExit>, st: Res<Picture>) {
    if exit.read().next().is_some() && st.shown > 0 {
        info!("x-ray killcam summary: {} shown", st.shown);
    }
}

#[cfg(test)]
#[path = "xray_killcam/tests.rs"]
mod tests;
