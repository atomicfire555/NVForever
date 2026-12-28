//! Draws cover that breaks (`nvf_play::cover`, docs/design/breakable-cover.md): the holes,
//! the openings and the parts that fall, cut out of the object's own meshes in its own
//! texture.
//!
//! - **Where the triangles come from**: drawn meshes live on the GPU alone, so the first hit
//!   on a model has a worker thread prepare it again with its arrays kept
//!   (`ModelCtx::model_with_cpu_ready`); its meshes are the same assets as the drawn ones.
//! - **On a worker thread** ([`cut`]): the shapes are put into the object's space, the new
//!   holes cut in (the ones before are in already), the openings cut out of that, and the
//!   falling parts are what the same cut leaves over. The object keeps its last look until
//!   the new meshes are there, a frame or a few later; hits that come meanwhile go into the
//!   next job together.
//! - **Shown** by giving the reference's drawn entities ([`VisualRootCache`]; the full-detail
//!   ring's copies too) the new mesh ([`CutMesh`]). Their material, transform and all else
//!   stay. An entity drawn anew (its cell came in again) gets it at once.
//! - **Falling parts** follow their bodies (`PhysWorld::debris_pose`) and go with them.
//! - Skinned shapes and shapes whose vertices morph are left whole. The distant version of
//!   an object (LOD) is never cut.
//!
//! Log: `cover: <n> meshes cut in <ms> ms on worker threads, slowest <ms>` at the exit.

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::math::{Affine3A, Mat3A, Vec3A};
use bevy::mesh::{Indices, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::tasks::{futures::check_ready, AsyncComputeTaskPool, Task};
use nvf_assets::model::{ModelCtx, PreparedModel};
use nvf_assets::NifMaterial;
use nvf_cover::cover::{Look, SideLook};
use nvf_cover::geom::{Hole, Layout, Soup, V3};
use nvf_play::cover::CoverState;
use nvf_play::phys::PhysState;
use nvf_play::visual_root_cache::VisualRootCache;
use nvf_play::RefVisual;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

/// Objects whose meshes are being cut at once at most [design].
const JOBS_MOST: usize = 6;

pub struct CoverDrawPlugin;

impl Plugin for CoverDrawPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CoverDraw>()
            .add_systems(Update, (follow.run_if(anything_broken), move_pieces, carry).chain().after(nvf_play::cover::BreakCover).after(crate::world::stream).after(nvf_play::PlaySet::Sync).run_if(resource_exists::<CoverState>))
            .add_systems(Last, report);
    }
}

/// Something is broken, or was and has to be drawn whole again: without, [`follow`] and the
/// model stores it takes are left alone.
fn anything_broken(state: Res<CoverState>, draw: Res<CoverDraw>) -> bool {
    !(state.things.is_empty() && draw.things.is_empty())
}

/// An entity drawn with a cut mesh, and the mesh it had.
#[derive(Component)]
struct CutMesh {
    shape: usize,
    whole: Handle<Mesh>,
}

/// A falling part's root: its body.
#[derive(Component)]
struct FallingPart {
    body: u64,
}

#[derive(Resource, Default)]
struct CoverDraw {
    seen: u64,
    things: HashMap<u32, Drawn>,
    /// Parts of models, by path; `None`: it did not load or has nothing to cut.
    parts: HashMap<String, Option<Arc<Parts>>>,
    /// Falling parts given to a job or drawn, with the state they were in (`Piece::revision`).
    pieces: HashMap<u64, u32>,
    /// Parts looked at for what is painted on them, and what goes with a body: by reference,
    /// the thing it was on, the body, and where that began.
    looked: HashSet<u64>,
    carried: HashMap<u32, (u32, u64, Affine3A)>,
    meshes: usize,
    ms: f64,
    slowest: f64,
}

/// What is drawn of one reference.
#[derive(Default)]
struct Drawn {
    /// The state its meshes are of (`Cover::changes`).
    changes: u32,
    /// The state the job under way is of.
    wanted: u32,
    job: Option<Task<Option<Made>>>,
    /// Its shapes in its own space with the first `holes` holes in.
    holed: Option<Arc<Vec<Soup>>>,
    holes: usize,
    /// By shape: the mesh in place of the model's own; `None` while that is untouched.
    meshes: Vec<Option<Handle<Mesh>>>,
}

/// A model's shapes as they can be cut.
struct Parts {
    shapes: Vec<Part>,
    /// Each in the object's space, empty for one left whole.
    soups: Arc<Vec<Soup>>,
}

struct Part {
    mesh: Handle<Mesh>,
    material: Handle<NifMaterial>,
    block: u32,
    /// From its own space to the object's; `None`: it is left whole.
    into_object: Option<Affine3A>,
    /// Its vertices' attributes, in the order of a soup's floats.
    attributes: Vec<MeshVertexAttribute>,
}

/// A falling part to cut out: its body, its patches, its holes, and the box's middle.
struct PieceJob {
    body: u64,
    look: SideLook,
    holes: Arc<Vec<Hole>>,
    middle: V3,
    scale: f32,
}

struct Made {
    holed: Arc<Vec<Soup>>,
    holes: usize,
    /// By shape: its mesh now; `None`: as the model has it.
    meshes: Vec<Option<Mesh>>,
    /// By falling part, its meshes with their shape.
    #[allow(clippy::type_complexity)]
    pieces: Vec<(u64, f32, Vec<(usize, Mesh)>)>,
    ms: f64,
}

/// A mesh's vertices as rows of floats, with what they are. `None` for a mesh that is not
/// plain (skinned, morphing, strips).
fn soup_of(mesh: &Mesh, t: Affine3A) -> Option<(Soup, Vec<MeshVertexAttribute>)> {
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList || mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX).is_some() {
        return None;
    }
    let VertexAttributeValues::Float32x3(positions) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)? else { return None };
    let n = positions.len();
    let mut kinds: Vec<MeshVertexAttribute> = vec![Mesh::ATTRIBUTE_POSITION];
    let mut rows: Vec<Vec<f32>> = positions.iter().map(|p| t.transform_point3a(Vec3A::from_array(*p)).to_array().to_vec()).collect();
    let turn = turn(t);
    let mut layout = Layout::default();
    for (a, v) in mesh.attributes() {
        if a.id == Mesh::ATTRIBUTE_POSITION.id {
            continue;
        }
        if v.len() != n {
            return None;
        }
        let at = rows.first().map_or(3, Vec::len);
        match v {
            VertexAttributeValues::Float32x2(v) => {
                if a.id == Mesh::ATTRIBUTE_UV_0.id {
                    layout.uv = Some(at);
                }
                rows.iter_mut().zip(v).for_each(|(r, v)| r.extend(v));
            }
            VertexAttributeValues::Float32x3(v) if a.id == Mesh::ATTRIBUTE_NORMAL.id => {
                layout.normal = Some(at);
                rows.iter_mut().zip(v).for_each(|(r, v)| r.extend((turn * Vec3A::from_array(*v)).to_array()));
            }
            VertexAttributeValues::Float32x3(v) => rows.iter_mut().zip(v).for_each(|(r, v)| r.extend(v)),
            VertexAttributeValues::Float32x4(v) if a.id == Mesh::ATTRIBUTE_TANGENT.id => {
                layout.tangent = Some(at);
                rows.iter_mut().zip(v).for_each(|(r, v)| {
                    r.extend((turn * Vec3A::new(v[0], v[1], v[2])).to_array());
                    r.push(v[3]);
                });
            }
            VertexAttributeValues::Float32x4(v) => rows.iter_mut().zip(v).for_each(|(r, v)| r.extend(v)),
            VertexAttributeValues::Float32(v) => rows.iter_mut().zip(v).for_each(|(r, v)| r.push(*v)),
            _ => return None,
        }
        kinds.push(*a);
    }
    let tris: Vec<[u32; 3]> = match mesh.indices() {
        Some(i) => i.iter().map(|i| i as u32).collect::<Vec<_>>().as_chunks::<3>().0.to_vec(),
        None => (0..n as u32 / 3).map(|k| [k * 3, k * 3 + 1, k * 3 + 2]).collect(),
    };
    if tris.is_empty() || tris.iter().flatten().any(|&i| i as usize >= n) {
        return None;
    }
    let stride = rows.first().map_or(3, Vec::len);
    let tags = vec![0; tris.len()];
    Some((Soup { stride, layout, verts: rows.concat(), tris, tags }, kinds))
}

/// The turn of directions under `t` (a turn and one scale).
fn turn(t: Affine3A) -> Mat3A {
    let s = t.matrix3.x_axis.length().max(1e-6);
    Mat3A::from_cols(t.matrix3.x_axis / s, t.matrix3.y_axis / s, t.matrix3.z_axis / s)
}

/// The other way: a mesh of `s`, its places put through `t`.
fn mesh_of(s: &Soup, kinds: &[MeshVertexAttribute], t: Affine3A) -> Mesh {
    let mut s = s.clone();
    s.compact();
    if s.tris.is_empty() {
        // Nothing of it is left: one triangle of no size, as a mesh with no vertex is not
        // something every renderer takes.
        s.verts = vec![0.0; s.stride];
        if let Some(n) = s.layout.normal {
            s.verts[n + 2] = 1.0;
        }
        if let Some(t) = s.layout.tangent {
            (s.verts[t], s.verts[t + 3]) = (1.0, 1.0);
        }
        s.tris = vec![[0, 0, 0]];
    }
    let turn = turn(t);
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    let mut at = 0;
    for &a in kinds {
        let rows = s.verts.chunks_exact(s.stride);
        let v3 = |r: &[f32]| Vec3A::new(r[at], r[at + 1], r[at + 2]);
        let (values, width) = match a.format.size() / 4 {
            1 => (VertexAttributeValues::Float32(rows.map(|r| r[at]).collect()), 1),
            2 => (VertexAttributeValues::Float32x2(rows.map(|r| [r[at], r[at + 1]]).collect()), 2),
            3 if at == 0 => (VertexAttributeValues::Float32x3(rows.map(|r| t.transform_point3a(v3(r)).to_array()).collect()), 3),
            3 if s.layout.normal == Some(at) => (VertexAttributeValues::Float32x3(rows.map(|r| (turn * v3(r)).normalize_or(Vec3A::Z).to_array()).collect()), 3),
            3 => (VertexAttributeValues::Float32x3(rows.map(|r| v3(r).to_array()).collect()), 3),
            _ if s.layout.tangent == Some(at) => (
                VertexAttributeValues::Float32x4(
                    rows.map(|r| {
                        let d = (turn * v3(r)).normalize_or(Vec3A::X);
                        [d.x, d.y, d.z, r[at + 3]]
                    })
                    .collect(),
                ),
                4,
            ),
            _ => (VertexAttributeValues::Float32x4(rows.map(|r| [r[at], r[at + 1], r[at + 2], r[at + 3]]).collect()), 4),
        };
        mesh.insert_attribute(a, values);
        at += width;
    }
    mesh.insert_indices(Indices::U32(s.tris.concat()));
    mesh
}

impl Parts {
    fn of(model: &PreparedModel) -> Option<Parts> {
        let mut soups = Vec::new();
        let shapes: Vec<Part> = model
            .shapes
            .iter()
            .map(|s| {
                let cut = s.cpu.as_deref().filter(|_| s.skin.is_none()).and_then(|m| soup_of(m, s.transform));
                let can = cut.is_some();
                let (soup, attributes) = cut.unwrap_or_default();
                soups.push(soup);
                Part { mesh: s.mesh.clone(), material: s.material.clone(), block: s.block, into_object: can.then_some(s.transform), attributes }
            })
            .collect();
        shapes.iter().any(|s| s.into_object.is_some()).then(|| Parts { shapes, soups: Arc::new(soups) })
    }
}

/// Cut a reference's meshes as `look` has it, from what was cut before.
fn cut(parts: &Parts, before: Option<(Arc<Vec<Soup>>, usize)>, look: &Look, pieces: &[PieceJob]) -> Made {
    let started = Instant::now();
    let (mut holed, from) = before.filter(|b| b.1 <= look.holes.len()).unwrap_or_else(|| (parts.soups.clone(), 0));
    if from < look.holes.len() {
        let soups: &mut Vec<Soup> = Arc::make_mut(&mut holed);
        look.holed(soups, from);
    }
    let opened = look.opened(&holed);
    let back = |i: usize| parts.shapes[i].into_object.map(|t| t.inverse());
    let meshes = opened.iter().enumerate().map(|(i, s)| back(i).filter(|_| *s != parts.soups[i]).map(|t| mesh_of(s, &parts.shapes[i].attributes, t))).collect();
    let pieces = pieces
        .iter()
        .map(|p| {
            // With the holes it had as it went: those that came later are in what is left.
            let mine;
            let of = if Arc::ptr_eq(&p.holes, &look.holes) {
                &*holed
            } else {
                let mut h = (*parts.soups).clone();
                Look { holes: p.holes.clone(), ..Look::default() }.holed(&mut h, 0);
                mine = h;
                &mine
            };
            let f = &p.look.frame;
            // Into the body's space: its side's directions, from the box's middle.
            let turn = Mat3A::from_cols(Vec3A::from_array(f.u), Vec3A::from_array(f.v), Vec3A::from_array(f.n)).transpose();
            let t = Affine3A { matrix3: turn, translation: -(turn * Vec3A::from_array(p.middle)) };
            let out = p.look.cut(of, true).iter().enumerate().filter(|(i, s)| !s.tris.is_empty() && parts.shapes[*i].into_object.is_some()).map(|(i, s)| (i, mesh_of(s, &parts.shapes[i].attributes, t))).collect();
            (p.body, p.scale, out)
        })
        .collect();
    Made { holes: look.holes.len(), holed, meshes, pieces, ms: started.elapsed().as_secs_f64() * 1000.0 }
}

/// An entity that may draw a shape of a broken thing.
type Shown = (&'static Mesh3d, Option<&'static CutMesh>, Option<&'static MeshMaterial3d<NifMaterial>>);

/// Cut what changed, and give the entities their meshes.
#[allow(clippy::too_many_arguments)]
fn follow(
    mut commands: Commands,
    mut draw: ResMut<CoverDraw>,
    state: Res<CoverState>,
    mut models: ModelCtx,
    cache: Option<Res<VisualRootCache>>,
    shown: Query<Shown>,
    new: Query<&RefVisual, (Added<RefVisual>, With<Mesh3d>)>,
    cuts: Query<(Entity, &RefVisual, &CutMesh)>,
    roots: Query<(Entity, &FallingPart)>,
) {
    let draw = &mut *draw;
    let Some(cache) = cache else { return };
    if draw.seen != state.revision {
        draw.seen = state.revision;
        // Whole again.
        let whole: Vec<u32> = draw.things.keys().copied().filter(|r| !state.things.contains_key(r)).collect();
        for r in whole {
            draw.things.remove(&r);
            for (e, _, c) in cuts.iter().filter(|(_, v, _)| v.0 == r) {
                commands.entity(e).insert(Mesh3d(c.whole.clone())).remove::<CutMesh>();
            }
        }
        draw.pieces.retain(|b, _| state.pieces.iter().any(|p| p.body == *b));
        for (&r, t) in &state.things {
            // One made whole and hit again since the last look starts anew.
            if t.cover.touched() && draw.things.get(&r).is_none_or(|d| t.cover.changes < d.changes.max(d.wanted)) {
                draw.things.insert(r, Drawn::default());
            }
        }
    }
    let mut fresh: HashSet<u32> = new.iter().map(|v| v.0).filter(|r| draw.things.contains_key(r)).collect();
    // What the workers have done.
    for (&r, d) in &mut draw.things {
        let Some(job) = d.job.as_mut() else { continue };
        let Some(made) = check_ready(job) else { continue };
        d.job = None;
        d.changes = d.wanted;
        let Some(made) = made else { continue };
        draw.ms += made.ms;
        draw.slowest = draw.slowest.max(made.ms);
        draw.meshes += made.meshes.iter().flatten().count();
        (d.holed, d.holes) = (Some(made.holed), made.holes);
        d.meshes = made.meshes.into_iter().map(|m| m.map(|m| models.meshes.add(m))).collect();
        fresh.insert(r);
        let Some(Some(parts)) = state.things.get(&r).and_then(|t| draw.parts.get(&t.path)) else { continue };
        for (body, scale, meshes) in made.pieces {
            if !state.pieces.iter().any(|p| p.body == body) || meshes.is_empty() {
                continue;
            }
            // In place of what it looked like before.
            for (e, _) in roots.iter().filter(|(_, p)| p.body == body) {
                commands.entity(e).despawn();
            }
            let root = commands.spawn((FallingPart { body }, Transform::from_scale(Vec3::splat(scale)), Visibility::Hidden)).id();
            for (i, m) in meshes {
                // The material the reference has it in now (another texture, a glow).
                let material = cache.entities(r).iter().filter_map(|&e| shown.get(e).ok()).find(|(m, c, _)| part_of(parts, &models, m, *c) == Some(i)).and_then(|s| s.2).map_or_else(|| parts.shapes[i].material.clone(), |m| m.0.clone());
                commands.spawn((Mesh3d(models.meshes.add(m)), MeshMaterial3d(material), ChildOf(root)));
            }
        }
    }
    // Entities that draw another mesh now.
    for r in fresh {
        let (Some(d), Some(t)) = (draw.things.get(&r), state.things.get(&r)) else { continue };
        let Some(Some(parts)) = draw.parts.get(&t.path) else { continue };
        for &e in cache.entities(r) {
            let Ok((mesh, c, _)) = shown.get(e) else { continue };
            let Some(i) = part_of(parts, &models, mesh, c) else { continue };
            let whole = c.map_or_else(|| mesh.0.clone(), |c| c.whole.clone());
            match d.meshes.get(i) {
                Some(Some(m)) if mesh.0 != *m => {
                    commands.entity(e).try_insert((Mesh3d(m.clone()), CutMesh { shape: i, whole }));
                }
                Some(None) if c.is_some() => {
                    commands.entity(e).try_insert(Mesh3d(whole)).try_remove::<CutMesh>();
                }
                _ => {}
            }
        }
    }
    // New work.
    let mut busy = draw.things.values().filter(|d| d.job.is_some()).count();
    let Some(settings) = state.settings() else { return };
    let changed: HashSet<u32> = state.pieces.iter().filter(|p| draw.pieces.get(&p.body) != Some(&p.revision)).map(|p| p.reference).collect();
    for (&r, d) in &mut draw.things {
        let Some(t) = state.things.get(&r) else { continue };
        if busy >= JOBS_MOST {
            break;
        }
        if d.job.is_some() || (d.changes == t.cover.changes && !changed.contains(&r)) {
            continue;
        }
        let parts = match draw.parts.get(&t.path) {
            Some(p) => p.clone(),
            None => {
                let Some(m) = models.model_with_cpu_ready(&t.path) else { continue };
                let p = m.and_then(|m| Parts::of(&m)).map(Arc::new);
                if p.is_none() {
                    info!("cover: {}: nothing of it can be cut to be drawn", t.path);
                }
                draw.parts.insert(t.path.clone(), p.clone());
                p
            }
        };
        d.wanted = t.cover.changes;
        let Some(parts) = parts else {
            d.changes = d.wanted;
            continue;
        };
        let look = t.look(settings);
        let before = d.holed.clone().map(|h| (h, d.holes));
        let pieces: Vec<PieceJob> = state
            .pieces
            .iter()
            .filter(|p| p.reference == r && draw.pieces.insert(p.body, p.revision) != Some(p.revision))
            .map(|p| PieceJob { body: p.body, look: p.look.clone(), holes: p.holes.clone(), middle: p.middle, scale: p.scale })
            .collect();
        // A panic on bad data leaves the thing drawn as it was.
        d.job = Some(AsyncComputeTaskPool::get().spawn(async move { std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cut(&parts, before, &look, &pieces))).ok() }));
        busy += 1;
    }
}

/// Which of the model's shapes an entity draws: known, or by its mesh, the same asset for
/// every variant of a model that draws the same arrays, else by its block in the file.
fn part_of(parts: &Parts, models: &ModelCtx, mesh: &Mesh3d, cut: Option<&CutMesh>) -> Option<usize> {
    if let Some(c) = cut {
        return Some(c.shape);
    }
    let of = |i: usize| parts.shapes[i].into_object.map(|_| i);
    if let Some(i) = parts.shapes.iter().position(|s| s.mesh == mesh.0) {
        return of(i);
    }
    let id = mesh.0.id();
    let block = models.cache.sources(&HashSet::from([id])).remove(&id)??.block;
    parts.shapes.iter().position(|s| s.block == block).and_then(of)
}

/// Falling parts where their bodies are; gone with them.
fn move_pieces(mut commands: Commands, state: Res<CoverState>, phys: Option<Res<PhysState>>, mut parts: Query<(Entity, &FallingPart, &mut Transform, &mut Visibility)>) {
    if parts.is_empty() {
        return;
    }
    let live: HashSet<u64> = state.pieces.iter().map(|p| p.body).collect();
    for (e, p, mut t, mut v) in &mut parts {
        let pose = phys.as_deref().filter(|_| live.contains(&p.body)).and_then(|w| w.world.debris_pose(p.body));
        let Some((pos, q)) = pose else {
            commands.entity(e).despawn();
            continue;
        };
        let at = Transform { translation: nvf_play::space::to_bevy(pos), rotation: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2) * Quat::from_array(q), scale: t.scale };
        // One at rest costs nothing.
        if at != *t {
            *t = at;
        }
        v.set_if_neq(Visibility::Inherited);
    }
}

/// A placed thing's entity that moves with a body: what was painted on a part that fell, or
/// rested on what went.
#[derive(Component)]
struct Carried {
    reference: u32,
    body: u64,
    /// Its place seen from the body, and the way from the world to its parent.
    on_body: Affine3A,
    out_of_world: Affine3A,
    home: Transform,
}

fn pose((pos, q): (V3, [f32; 4])) -> Affine3A {
    Affine3A::from_rotation_translation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2) * Quat::from_array(q), nvf_play::space::to_bevy(pos))
}

/// The thickness, the way across it and the longest half extent of a drawn thing that is
/// flat, in game units; `None` for one that is not.
fn flat(at: &Affine3A, b: &Aabb) -> Option<(Vec3, f32)> {
    let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|a| at.transform_vector3(a));
    let half: [f32; 3] = std::array::from_fn(|k| axes[k].length() * b.half_extents[k]);
    let k = (0..3).min_by(|&a, &b| half[a].total_cmp(&half[b]))?;
    let long = half[0].max(half[1]).max(half[2]);
    // A sign's thickness; graffiti has none.
    (half[k] <= 2.5 && long <= 130.0 && long > 3.0).then(|| (axes[k].normalize_or_zero(), long))
}

/// Move what is painted on a part that falls, and what rested on what went, with its body; put
/// it back when the thing it was on is whole again.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn carry(
    mut commands: Commands,
    mut draw: ResMut<CoverDraw>,
    state: Res<CoverState>,
    phys: Option<Res<PhysState>>,
    cache: Option<Res<VisualRootCache>>,
    things: Query<(&RefVisual, &GlobalTransform, &Aabb), With<Mesh3d>>,
    fixed: Query<(&GlobalTransform, &Transform, Ref<RefVisual>), Without<Carried>>,
    parents: Query<&ChildOf>,
    mut moving: Query<(Entity, &Carried, &mut Transform)>,
) {
    let draw = &mut *draw;
    if state.pieces.is_empty() && state.riders.is_empty() && draw.carried.is_empty() && moving.is_empty() {
        draw.looked.clear();
        return;
    }
    let (Some(cache), Some(phys)) = (cache, phys) else { return };
    for r in &state.riders {
        draw.carried.entry(r.reference).or_insert_with(|| (r.owner, r.body, pose(r.from).inverse()));
    }
    // What is painted on the parts that came off since.
    if state.settings().is_some_and(|s| s.paint_follows) {
        let new: Vec<_> = state.pieces.iter().filter(|p| draw.looked.insert(p.body)).filter(|p| p.revision == 0).collect();
        if !new.is_empty() {
            for (v, at, b) in &things {
                if draw.carried.contains_key(&v.0) || state.things.contains_key(&v.0) {
                    continue;
                }
                let at = at.affine();
                let Some((face, long)) = flat(&at, b) else { continue };
                let mid = nvf_play::space::to_game(at.transform_point3(Vec3::from(b.center)));
                let face = nvf_play::space::to_game(face);
                if let Some(p) = new.iter().find(|p| p.carries(mid, face, long)) {
                    draw.carried.insert(v.0, (p.reference, p.body, pose(p.from).inverse()));
                }
            }
        }
    }
    draw.looked.retain(|b| state.pieces.iter().any(|p| p.body == *b));
    draw.carried.retain(|r, c| state.things.contains_key(&c.0) || state.riders.iter().any(|x| x.reference == *r));
    // Its entities, those its cell brought back too, once they are where they belong.
    for (&reference, &(_, body, from)) in &draw.carried {
        for &e in cache.entities(reference) {
            let Ok((at, t, seen)) = fixed.get(e) else { continue };
            // One inside another of the same reference moves with that.
            if seen.is_added() || parents.get(e).is_ok_and(|p| cache.entities(reference).contains(&p.parent())) {
                continue;
            }
            let at = at.affine();
            let out_of_world = t.compute_affine() * at.inverse();
            commands.entity(e).try_insert(Carried { reference, body, on_body: from * at, out_of_world, home: *t });
        }
    }
    for (e, c, mut t) in &mut moving {
        if !draw.carried.contains_key(&c.reference) {
            *t = c.home;
            commands.entity(e).try_remove::<Carried>();
            continue;
        }
        let to = match phys.world.debris_pose(c.body) {
            Some(p) => Transform::from_matrix(Mat4::from(c.out_of_world * pose(p) * c.on_body)),
            // Its part is gone (there is a most of them): out of sight.
            None => Transform { translation: c.home.translation - Vec3::Y * 1.0e5, ..c.home },
        };
        if (to.translation - t.translation).length_squared() > 1e-4 || to.rotation.dot(t.rotation).abs() < 0.999_999 {
            *t = to;
        }
    }
}

fn report(mut exit: MessageReader<AppExit>, draw: Res<CoverDraw>) {
    if exit.read().next().is_some() && draw.meshes > 0 {
        info!("cover: {} meshes cut in {:.0} ms on worker threads, slowest {:.1} ms", draw.meshes, draw.ms, draw.slowest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nvf_cover::cover::Cover;
    use nvf_cover::geom::{box_mesh, ray_all};
    use nvf_cover::kinds::{Form, Kind, Make, Stuff};
    use nvf_cover::settings::Settings;
    use nvf_cover::tables::Round;
    use fnv_collide::Iso;

    /// A made-up board, 200 by 8 by 120, in a space of its own twice as big and turned, with
    /// every attribute a drawn mesh has.
    fn board() -> (Mesh, Affine3A) {
        let place = Affine3A::from_scale_rotation_translation(Vec3::splat(2.0), Quat::from_rotation_z(0.6), Vec3::new(5.0, -3.0, 9.0));
        let (v, t) = box_mesh([100.0, 4.0, 60.0]);
        let back = place.inverse();
        // Faces with corners of their own, as an exporter writes them.
        let (mut p, mut n) = (Vec::new(), Vec::new());
        for t in &t {
            let c = t.map(|i| Vec3::from_array(v[i as usize]));
            let normal = (c[1] - c[0]).cross(c[2] - c[0]).normalize();
            for c in c {
                p.push(back.transform_point3(c).to_array());
                n.push((turn(back) * Vec3A::from(normal)).to_array());
            }
        }
        let count = p.len();
        let uv: Vec<[f32; 2]> = p.iter().map(|p| [p[0] / 100.0, p[2] / 60.0]).collect();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0f32, 0.0, 0.0, -1.0]; count])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32, 0.5, 0.25, 1.0]; count])
            .with_inserted_indices(Indices::U32((0..count as u32).collect()));
        (mesh, place)
    }

    fn parts() -> Parts {
        let (mesh, place) = board();
        let (soup, attributes) = soup_of(&mesh, place).unwrap();
        let part = Part { mesh: Handle::default(), material: Handle::default(), block: 3, into_object: Some(place), attributes };
        // And a shape beside it that is left whole.
        let whole = Part { mesh: Handle::default(), material: Handle::default(), block: 4, into_object: None, attributes: Vec::new() };
        Parts { shapes: vec![part, whole], soups: Arc::new(vec![soup, Soup::default()]) }
    }

    fn cover() -> Cover {
        let (v, t) = box_mesh([100.0, 4.0, 60.0]);
        let make = Make { kind: Kind::Wood, stuff: Stuff::Wood, form: Form::Panel, tough: 1.0 };
        Cover::new(make, Arc::new(Soup::positions(&v, &t, vec![9; t.len()])), 1.0, [0.0, 0.0, -1.0], 5).unwrap()
    }

    fn shoot(c: &mut Cover, x: f32, z: f32) -> Vec<nvf_cover::cover::Fallen> {
        let r = Round { energy_j: 3000.0, width_mm: 7.8, class: 4, heat: false };
        c.round([x, -4.0, z], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], &r, true, &Settings::default()).fallen
    }

    /// A sheet that is dented bends as drawn, in every attribute, and one that fell is whole
    /// in its piece.
    #[test]
    fn a_dent_bends_what_is_drawn_and_a_fallen_sheet_is_one_piece() {
        let p = parts();
        let (v, t) = box_mesh([100.0, 4.0, 60.0]);
        let make = Make { kind: Kind::Shelf, stuff: Stuff::SheetMetal, form: Form::Built, tough: 1.0 };
        let mut c = Cover::new(make, Arc::new(Soup::positions(&v, &t, vec![17; t.len()])), 1.0, [0.0, 0.0, -1.0], 5).unwrap();
        let s = Settings::default();
        let mut hit = |dmg: f32| c.blow([20.0, -4.0, 0.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], dmg, false, &s);
        let d = hit(20.0);
        assert!(d.drawn && !d.open);
        let before = cut(&p, None, &c.look(&s), &[]);
        let bent = before.holed[0].clone();
        assert_eq!(bent.stride, p.soups[0].stride);
        let deep = |m: &Soup, x: f32| ray_all(m, [x, -100.0, 0.0], [0.0, 1.0, 0.0], 200.0)[0] - 96.0;
        assert!(deep(&bent, 20.0) > 1.5 && deep(&bent, -60.0).abs() < 0.01, "{}", deep(&bent, 20.0));
        assert!(before.meshes[0].as_ref().is_some_and(|m| m.count_vertices() > p.soups[0].vertex_count()));
        let fell = c.blow([20.0, -4.0, 0.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 70.0, false, &s).fallen;
        assert_eq!(fell.len(), 1);
        let look = c.piece_look(&fell[0], &s);
        let middle = look.frame.world([0, 1, 2].map(|k| (fell[0].lo[k] + fell[0].hi[k]) * 0.5));
        let job = PieceJob { body: 1, look, holes: c.holes().clone(), middle, scale: 1.0 };
        let made = cut(&p, Some((before.holed, before.holes)), &c.look(&s), &[job]);
        assert_eq!(made.meshes[0].as_ref().map(Mesh::count_vertices), Some(1), "nothing of it is left standing");
        assert!(made.pieces[0].2[0].1.count_vertices() >= p.soups[0].vertex_count());
    }

    #[test]
    fn a_mesh_goes_into_the_objects_space_and_back_with_all_it_has() {
        let (mesh, place) = board();
        let (soup, kinds) = soup_of(&mesh, place).unwrap();
        assert_eq!((soup.stride, kinds.len()), (3 + 3 + 2 + 4 + 4, 5));
        let (lo, hi) = soup.bounds().unwrap();
        for k in 0..3 {
            assert!((hi[k] - [100.0, 4.0, 60.0][k]).abs() < 1e-3 && (lo[k] + hi[k]).abs() < 1e-3, "{lo:?} {hi:?}");
        }
        let out = mesh_of(&soup, &kinds, place.inverse());
        for (a, v) in mesh.attributes() {
            let got = out.attribute(a.id).unwrap();
            assert_eq!(v.len(), got.len());
            let flat = |v: &VertexAttributeValues| -> Vec<f32> {
                match v {
                    VertexAttributeValues::Float32x2(v) => v.concat(),
                    VertexAttributeValues::Float32x3(v) => v.concat(),
                    VertexAttributeValues::Float32x4(v) => v.concat(),
                    _ => panic!("none of these here"),
                }
            };
            assert!(flat(v).iter().zip(flat(got)).all(|(a, b)| (a - b).abs() < 1e-3), "{}", a.name);
        }
        assert_eq!(out.indices().unwrap().len(), mesh.indices().unwrap().len());
        // Skinned and morphing shapes, and strips, are left whole.
        assert!(soup_of(&mesh.clone().with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(vec![[0; 4]; 36])), place).is_none());
        assert!(soup_of(&Mesh::new(PrimitiveTopology::TriangleStrip, RenderAssetUsages::default()), place).is_none());
    }

    #[test]
    fn what_is_cut_step_by_step_is_what_is_cut_at_once() {
        let (parts, s) = (parts(), Settings::default());
        let mut c = cover();
        shoot(&mut c, 10.0, 5.0);
        let first = cut(&parts, None, &c.look(&s), &[]);
        assert_eq!(first.holes, 1);
        assert!(first.meshes[0].is_some() && first.meshes[1].is_none(), "the shape left whole keeps its mesh");
        for k in 0..12 {
            shoot(&mut c, -50.0 + k as f32 * 9.0, 20.0);
            shoot(&mut c, 12.0, 6.0);
        }
        let look = c.look(&s);
        let on = cut(&parts, Some((first.holed, first.holes)), &look, &[]);
        let once = cut(&parts, None, &look, &[]);
        assert_eq!(on.holed, once.holed);
        assert_eq!((on.holes, on.meshes[0].as_ref().unwrap().count_vertices()), (once.holes, once.meshes[0].as_ref().unwrap().count_vertices()));
        // The opening is open in the drawn mesh.
        assert!(c.gone_share() > 0.0);
        let (drawn, _) = soup_of(on.meshes[0].as_ref().unwrap(), parts.shapes[0].into_object.unwrap()).unwrap();
        assert!(ray_all(&drawn, [12.0, -50.0, 6.0], [0.0, 1.0, 0.0], 100.0).is_empty());
        assert!(!ray_all(&drawn, [-80.0, -50.0, -40.0], [0.0, 1.0, 0.0], 100.0).is_empty());
    }

    #[test]
    fn a_falling_part_is_drawn_about_its_bodys_middle_with_the_holes_it_had() {
        let (parts, s) = (parts(), Settings::default());
        let mut c = cover();
        let mut fell = Vec::new();
        for k in 0..600 {
            fell = shoot(&mut c, -99.0 + (k % 50) as f32 * 4.0, -38.0);
            if !fell.is_empty() {
                break;
            }
        }
        let f = fell.iter().max_by_key(|f| f.patches.len()).expect("the wall comes down");
        let look = c.piece_look(f, &s);
        let middle = look.frame.world([0, 1, 2].map(|k| (f.lo[k] + f.hi[k]) / 2.0));
        let made = cut(&parts, None, &c.look(&s), &[PieceJob { body: 9, look, holes: c.holes().clone(), middle, scale: 1.5 }]);
        let (body, scale, meshes) = &made.pieces[0];
        assert_eq!((*body, *scale, meshes.len(), meshes[0].0), (9, 1.5, 1, 0));
        let (piece, _) = soup_of(&meshes[0].1, Affine3A::IDENTITY).unwrap();
        let (lo, hi) = piece.bounds().unwrap();
        for k in 0..3 {
            let half = (f.hi[k] - f.lo[k]) / 2.0;
            assert!(hi[k] <= half + 0.1 && lo[k] >= -half - 0.1 && hi[k] - lo[k] > half, "{lo:?} {hi:?} {half}");
        }
        // Nothing of it is left on the wall.
        let (wall, _) = soup_of(made.meshes[0].as_ref().unwrap(), parts.shapes[0].into_object.unwrap()).unwrap();
        assert!(ray_all(&wall, [0.0, -50.0, 40.0], [0.0, 1.0, 0.0], 100.0).is_empty());
    }

    #[test]
    fn nothing_left_is_still_a_mesh_the_gpu_takes() {
        let (mesh, place) = board();
        let (soup, kinds) = soup_of(&mesh, place).unwrap();
        let out = mesh_of(&Soup { stride: soup.stride, layout: soup.layout, ..Soup::default() }, &kinds, place.inverse());
        assert_eq!((out.count_vertices(), out.indices().unwrap().len(), out.attributes().count()), (1, 3, 5));
    }

    /// The reference's drawn shapes take the cut meshes, those drawn anew too, and have
    /// their own again once it is whole; a part that fell is drawn in the material the
    /// reference has.
    #[test]
    fn a_sign_moves_with_the_part_it_is_on_and_a_box_with_its_own_body_and_both_come_back() {
        use nvf_play::cover::{CoverState, Rider};
        use nvf_play::phys::PhysState;
        let mut app = App::new();
        app.add_plugins(TransformPlugin).init_resource::<CoverDraw>();
        nvf_play::visual_root_cache::install(&mut app);
        let mut phys = PhysState::default();
        let q = [0.0, 0.0, 0.0, 1.0];
        let up = Iso::IDENTITY.rotation;
        let sheet = phys.world.spawn_debris_part([100.0, 0.0, 50.0], &up, [60.0, 60.0, 2.0], [0.0; 3], [0.0; 3], 900.0, false).unwrap();
        let crate_body = phys.world.spawn_debris_part([400.0, 0.0, 90.0], &up, [10.0; 3], [0.0; 3], [0.0; 3], 350.0, false).unwrap();
        let mut state = CoverState::default();
        let whole = cover();
        let mut c = whole.clone();
        let s = Settings::default();
        let mut fell = Vec::new();
        for _ in 0..40 {
            fell.extend(c.blow([-60.0 + 30.0 * (fell.len() % 5) as f32, -4.0, -40.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 200.0, false, &s).fallen);
            if !fell.is_empty() {
                break;
            }
        }
        let mut f = fell.remove(0);
        f.metal = true;
        state.put_for_test(7, "bus.nif", c, &[f], sheet);
        state.box_for_test(0, [60.0, 60.0, 2.0], ([100.0, 0.0, 50.0], q));
        state.riders.push(Rider { reference: 60, owner: 7, body: crate_body, from: ([400.0, 0.0, 90.0], q) });
        app.insert_resource(state).insert_resource(phys).add_systems(Update, carry);
        // Game units: a sign flat on the sheet, one far away, and a crate, under a parent of
        // their own.
        let parent = app.world_mut().spawn((Transform::from_xyz(7.0, 1.0, -2.0), Visibility::default())).id();
        let mut place = |r: u32, at: [f32; 3], half: Vec3| {
            let t = Transform::from_translation(nvf_play::space::to_bevy(at) - Vec3::new(7.0, 1.0, -2.0));
            app.world_mut().spawn((RefVisual(r), Mesh3d::default(), t, Aabb { center: Vec3A::ZERO, half_extents: half.into() }, ChildOf(parent))).id()
        };
        // (Bevy's y is up.)
        let sign = place(50, [110.0, 10.0, 53.0], Vec3::new(20.0, 0.1, 10.0));
        let far = place(51, [900.0, 10.0, 53.0], Vec3::new(20.0, 0.1, 10.0));
        let boxed = place(60, [400.0, 0.0, 90.0], Vec3::splat(10.0));
        for _ in 0..3 {
            app.update();
        }
        let at = |app: &App, e: Entity| nvf_play::space::to_game(app.world().get::<GlobalTransform>(e).unwrap().translation());
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.05);
        assert!(near(at(&app, sign), [110.0, 10.0, 53.0]) && near(at(&app, boxed), [400.0, 0.0, 90.0]), "{:?}", at(&app, sign));
        for _ in 0..60 {
            app.world_mut().resource_mut::<PhysState>().world.step();
        }
        app.update();
        app.update();
        let body = |app: &App, b: u64| app.world().resource::<PhysState>().world.debris_pose(b).unwrap().0;
        let (sheet_at, box_at) = (body(&app, sheet), body(&app, crate_body));
        assert!(sheet_at[2] < 0.0 && near(at(&app, boxed), box_at), "{box_at:?} {:?}", at(&app, boxed));
        assert!((at(&app, sign)[2] - sheet_at[2] - 3.0).abs() < 0.2 && near(at(&app, far), [900.0, 10.0, 53.0]));
        // The thing is whole again: all as it was.
        let mut state = app.world_mut().resource_mut::<CoverState>();
        state.things.clear();
        state.pieces.clear();
        state.riders.clear();
        for _ in 0..3 {
            app.update();
        }
        assert!(near(at(&app, sign), [110.0, 10.0, 53.0]) && near(at(&app, boxed), [400.0, 0.0, 90.0]));
        assert!(app.world().resource::<CoverDraw>().carried.is_empty() && app.world().get::<Carried>(sign).is_none());
    }

    #[test]
    fn the_drawn_entities_take_the_cut_meshes_and_give_them_back() {
        const PATH: &str = "meshes\\made\\up.nif";
        let mut app = App::new();
        crate::particles::model_ctx_resources(app.world_mut());
        app.add_plugins(MinimalPlugins)
            .init_resource::<CoverState>()
            .init_resource::<CoverDraw>()
            .add_systems(Update, follow);
        nvf_play::visual_root_cache::install(&mut app);
        let w = app.world_mut();
        let (board, whole) = (w.resource_mut::<Assets<Mesh>>().add(board().0), w.resource_mut::<Assets<Mesh>>().add(board().0));
        let paint = w.resource::<Assets<NifMaterial>>().reserve_handle();
        let mut p = parts();
        (p.shapes[0].mesh, p.shapes[1].mesh) = (board.clone(), whole.clone());
        w.resource_mut::<CoverDraw>().parts.insert(PATH.into(), Some(Arc::new(p)));
        let stand = |w: &mut World| [&board, &whole].map(|m| w.spawn((RefVisual(7), Mesh3d(m.clone()), MeshMaterial3d(paint.clone()))).id());
        let [a, b] = stand(w);
        let mut c = cover();
        let mut fell = Vec::new();
        for k in 0..600 {
            fell = shoot(&mut c, -99.0 + (k % 50) as f32 * 4.0, -38.0);
            if !fell.is_empty() {
                break;
            }
        }
        w.resource_mut::<CoverState>().put_for_test(7, PATH, c, &fell, 100);
        let settle = |app: &mut App| {
            for _ in 0..2000 {
                app.update();
                let d = app.world().resource::<CoverDraw>();
                if d.seen == app.world().resource::<CoverState>().revision && d.things.values().all(|d| d.job.is_none()) {
                    app.update();
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            panic!("the worker never came back");
        };
        settle(&mut app);
        let mesh = |app: &App, e: Entity| app.world().get::<Mesh3d>(e).unwrap().0.clone();
        assert_ne!(mesh(&app, a), board);
        assert_eq!(app.world().get::<CutMesh>(a).unwrap().whole, board);
        assert_eq!(mesh(&app, b), whole, "the shape that cannot be cut keeps its mesh");
        let w = app.world_mut();
        let drawn: Vec<(Entity, u64)> = w.query::<(Entity, &FallingPart)>().iter(w).map(|(e, p)| (e, p.body)).collect();
        assert_eq!(drawn.len(), fell.len());
        let child = w.get::<Children>(drawn[0].0).unwrap()[0];
        assert_eq!(w.get::<MeshMaterial3d<NifMaterial>>(child).unwrap().0, paint);
        // Its cell came in again.
        w.despawn(a);
        w.despawn(b);
        let cut = w.resource::<CoverDraw>().things[&7].meshes[0].clone().unwrap();
        let [a, _] = stand(w);
        settle(&mut app);
        assert_eq!(mesh(&app, a), cut);
        // Whole again.
        let mut s = app.world_mut().resource_mut::<CoverState>();
        s.things.clear();
        s.pieces.clear();
        s.revision += 1;
        settle(&mut app);
        assert_eq!(mesh(&app, a), board);
        assert!(app.world().get::<CutMesh>(a).is_none() && app.world().resource::<CoverDraw>().things.is_empty());
    }
}
