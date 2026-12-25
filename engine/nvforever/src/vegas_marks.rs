//! What Vegas Shaders' surfaces with a past need by the frame (UNOFFICIAL port of
//! core/FootPrints.cpp, core/WorldSurface.h and Render.cpp `HandBlood`;
//! docs/design/vegas-shaders.md "Marks"): where your feet land and what the soles you wear look
//! like, the blood on your hands, and how high the water stands. nvf_assets vegas_marks.wesl draws
//! them; [`crate::vegas_blood`] adds the blood that flows.
//!
//! Where each kind stands in `VegasFrame::marks` and `::ink` is said once here, and again in
//! vegas_marks.wesl.

use std::collections::{HashSet, VecDeque};

use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use bevy::render::globals::VegasFrame;
use nvf_assets::actor::{mesh_indices_u32, LimbShape};
use nvf_assets::vegas_values::P;
use nvf_play::combat::ImpactFx;
use nvf_play::phys::PhysState;
use nvf_play::player::Player;
use nvf_play::sfx::Sfx;

/// How many of each: prints in sand, bloody prints.
pub const SAND: (usize, usize) = (16, 48);
pub const STEPS: (usize, usize) = (112, 64);
/// The drops on the camera: how many, then two vectors each (vegas_finish.wesl `splashed`).
pub const LENS: (usize, usize) = (400, 24);
/// The soles in the ink: two of 32 by 32 texels, two bytes each.
const SOLES: usize = 1024;
const SOLE: usize = 32;

/// The sole's picture as it is worked out: 64 texels over 40 units, from 14 behind the ankle and
/// 20 to its right.
const GRID: usize = 64;
const SPAN: f32 = 40.0;
const BACK: f32 = -14.0;
const ASIDE: f32 = -20.0;
/// How far the picture tells the way to the outline.
const OUTLINE: f32 = 16.0;

/// A foot this far over its lowest point is lifted, and back within the second it has landed.
const LIFT: f32 = 2.6;
const DOWN: f32 = 1.1;
/// Seconds between two prints of one foot, at least.
const GAP: f32 = 0.16;

const FEET: [&str; 2] = ["Bip01 L Foot", "Bip01 R Foot"];
const TOES: [&str; 2] = ["Bip01 L Toe0", "Bip01 R Toe0"];

/// A foot that landed: the ankle (game space, at the height of the feet) and the way it points,
/// from east toward north.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub at: Vec3,
    pub yaw: f32,
    /// 0 left, 1 right.
    pub foot: usize,
    pub scale: f32,
    pub born: f32,
    pub number: u32,
}

#[derive(Clone, Copy, Debug)]
struct Foot {
    low: f32,
    lifted: bool,
    last: f32,
}

impl Default for Foot {
    fn default() -> Self {
        Self { low: f32::MAX, lifted: false, last: f32::MIN }
    }
}

/// The steps of the player's feet and the shape of their soles.
#[derive(Resource, Default)]
pub struct Steps {
    /// The newest last.
    pub taken: VecDeque<Step>,
    count: u32,
    feet: [Foot; 2],
    from_bones: f32,
    last: Option<Vec3>,
    speed: f32,
    stride: f32,
    next: usize,
    /// Which soles were read, and off which shapes.
    pub soles: [bool; 2],
    read: HashSet<(Entity, AssetId<SkinnedMeshInverseBindposes>)>,
    looked: f32,
    clock: f32,
}

impl Steps {
    fn put(&mut self, at: Vec3, yaw: f32, foot: usize, scale: f32) {
        self.count += 1;
        self.taken.push_back(Step { at, yaw, foot, scale, born: self.clock, number: self.count });
        while self.taken.len() > SAND.1 {
            self.taken.pop_front();
        }
    }

    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// One frame. `bones`: each foot's ankle and toe (game space) and the skeleton's scale.
    fn step(&mut self, feet: Vec3, heading: f32, bones: Option<([Vec3; 2], [Vec3; 2], f32)>, dt: f32) {
        self.clock += dt;
        let facing = std::f32::consts::FRAC_PI_2 - heading;
        let moved = self.last.map_or(0.0, |l| (feet - l).truncate().length());
        if moved > 400.0 {
            // A door, a load, a fast travel.
            self.taken.clear();
            self.feet = Default::default();
            self.speed = 0.0;
        } else if self.last.is_some() && dt > 1e-4 {
            self.speed += 0.2 * (moved / dt - self.speed);
        }
        self.last = Some(feet);
        if let Some((ankles, toes, scale)) = bones {
            for f in 0..2 {
                // The lower of the ankle and the toe, each over where it rests.
                let h = (ankles[f].z - feet.z - 6.0 * scale).min(toes[f].z - feet.z - 1.2 * scale);
                let s = &mut self.feet[f];
                // It rises again slowly: slopes and stairs.
                s.low = (s.low + 0.8 * dt).min(h);
                let over = h - s.low;
                if over > LIFT {
                    s.lifted = true;
                } else if s.lifted && over < DOWN && self.clock - s.last > GAP {
                    s.lifted = false;
                    s.last = self.clock;
                    let way = (toes[f] - ankles[f]).truncate();
                    let yaw = if way.length() > 1.0 { way.y.atan2(way.x) } else { facing };
                    self.put(ankles[f].truncate().extend(feet.z), yaw, f, scale);
                    self.from_bones = self.clock;
                }
            }
        }
        // Legs that do not step while you move (first person without a walking body): a print each
        // stride, pointing the way you face.
        if self.speed > 25.0 && moved < 400.0 && self.clock - self.from_bones > 1.2 {
            self.stride += moved;
            if self.stride >= (self.speed * 0.36).clamp(30.0, 100.0) * 0.5 {
                self.stride = 0.0;
                let f = self.next;
                self.next ^= 1;
                let side = if f == 0 { 5.0 } else { -5.0 };
                self.put(feet + Vec3::new(-facing.sin() * side, facing.cos() * side, 0.0), facing, f, 1.0);
            }
        }
    }

    /// The prints in the ground for the shader.
    fn write(&self, out: &mut VegasFrame) {
        let (fade, deep) = (P::PrintsStay.v(), P::PrintsDeep.v());
        let mut n = 0;
        let mut around = Around::default();
        for s in self.taken.iter().rev() {
            let life = 1.0 - ((self.clock - s.born) / fade).clamp(0.0, 1.0);
            if life <= 0.0 || n == SAND.1 {
                break;
            }
            let at = crate::world::game_to_bevy().transform_point(s.at);
            out.marks[SAND.0 + 2 * n] = at.extend(s.yaw);
            out.marks[SAND.0 + 2 * n + 1] = Vec4::new(s.foot as f32, deep * life * life * (3.0 - 2.0 * life), s.scale, 1.0);
            around.take(at, 30.0 * s.scale);
            n += 1;
        }
        out.marks[0].x = n as f32;
        out.marks[1] = around.ball();
    }
}

/// A ball round what is there, so what is far from all of it is let go at once.
#[derive(Clone, Copy, Debug)]
pub struct Around {
    low: Vec3,
    high: Vec3,
}

impl Default for Around {
    fn default() -> Self {
        Self { low: Vec3::MAX, high: Vec3::MIN }
    }
}

impl Around {
    pub fn take(&mut self, at: Vec3, reach: f32) {
        self.low = self.low.min(at - reach);
        self.high = self.high.max(at + reach);
    }

    pub fn ball(&self) -> Vec4 {
        if self.low.x > self.high.x { Vec4::ZERO } else { ((self.low + self.high) * 0.5).extend((self.high - self.low).length() * 0.5) }
    }
}

/// A foot in a garment's own space: the ankle, and the way to the toe seen from above.
#[derive(Clone, Copy, Debug)]
struct Frame {
    ankle: Vec3,
    toe: Vec3,
    ahead: Vec2,
}

/// The two feet of a skinned shape, from its bones' places as it was made.
fn frames(bones: &[String], binds: &[Mat4]) -> [Option<Frame>; 2] {
    let place = |name: &str| bones.iter().position(|b| b.eq_ignore_ascii_case(name)).and_then(|i| binds.get(i)).map(|m| m.inverse().w_axis.truncate());
    std::array::from_fn(|f| {
        let ankle = place(FEET[f])?;
        let toe = place(TOES[f]).unwrap_or(ankle + Vec3::new(0.0, 11.6, -5.9));
        let way = (toe - ankle).truncate();
        Some(Frame { ankle, toe, ahead: if way.length() < 1.0 { Vec2::Y } else { way.normalize() } })
    })
}

/// The lowest point over each texel under the two feet.
struct Under {
    low: [Vec<f32>; 2],
    lowest: [f32; 2],
}

impl Default for Under {
    fn default() -> Self {
        Self { low: [vec![f32::MAX; GRID * GRID], vec![f32::MAX; GRID * GRID]], lowest: [f32::MAX; 2] }
    }
}

impl Under {
    fn shape(&mut self, mesh: &Mesh, feet: &[Option<Frame>; 2]) {
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
        for t in mesh_indices_u32(mesh).as_chunks::<3>().0 {
            let Some(v) = t.iter().map(|&i| p.get(i as usize).map(|p| Vec3::from(*p))).collect::<Option<Vec<_>>>() else { continue };
            let mid = (v[0] + v[1] + v[2]) / 3.0;
            let lowest = v[0].z.min(v[1].z).min(v[2].z);
            // The foot it belongs to: the nearer one, when it is below that ankle.
            let near = feet.iter().enumerate().filter_map(|(f, frame)| {
                let q = frame.filter(|q| lowest <= q.ankle.z + 1.0)?;
                let (a, b) = (q.ankle.truncate(), q.toe.truncate());
                let along = ((mid.truncate() - a).dot(b - a) / (b - a).length_squared().max(1e-4)).clamp(0.0, 1.0);
                Some((f, q, (mid.truncate() - a.lerp(b, along)).length()))
            });
            let Some((f, q, d)) = near.min_by(|a, b| a.2.total_cmp(&b.2)) else { continue };
            if d > 14.0 {
                continue;
            }
            let flat = |v: Vec3| {
                let d = (v - q.ankle).truncate();
                Vec2::new((d.dot(q.ahead) - BACK) * GRID as f32 / SPAN - 0.5, (d.dot(q.ahead.perp()) - ASIDE) * GRID as f32 / SPAN - 0.5)
            };
            let at = [flat(v[0]), flat(v[1]), flat(v[2])];
            self.lowest[f] = self.lowest[f].min(lowest);
            triangle(&mut self.low[f], at, [v[0].z, v[1].z, v[2].z]);
        }
    }
}

/// One triangle into a foot's grid, the lowest height kept.
fn triangle(grid: &mut [f32], at: [Vec2; 3], z: [f32; 3]) {
    let last = GRID as f32 - 1.0;
    let (lo, hi) = (at[0].min(at[1]).min(at[2]).floor().max(Vec2::ZERO), at[0].max(at[1]).max(at[2]).ceil().min(Vec2::splat(last)));
    let area = (at[1] - at[0]).perp_dot(at[2] - at[0]);
    if area.abs() < 1e-6 {
        // Edge on from below, a boot's wall: its lowest point where its corners are.
        for p in at {
            let p = p.round();
            if p.x >= 0.0 && p.y >= 0.0 && p.x <= last && p.y <= last {
                let cell = &mut grid[p.y as usize * GRID + p.x as usize];
                *cell = cell.min(z[0].min(z[1]).min(z[2]));
            }
        }
        return;
    }
    let mut y = lo.y;
    while y <= hi.y {
        let mut x = lo.x;
        while x <= hi.x {
            let p = Vec2::new(x, y);
            let a = (at[1] - p).perp_dot(at[2] - p) / area;
            let b = (at[2] - p).perp_dot(at[0] - p) / area;
            let c = 1.0 - a - b;
            // A hair more than the triangle, so that seams leave no holes.
            if a >= -0.02 && b >= -0.02 && c >= -0.02 {
                let cell = &mut grid[y as usize * GRID + x as usize];
                *cell = cell.min(a * z[0] + b * z[1] + c * z[2]);
            }
            x += 1.0;
        }
        y += 1.0;
    }
}

/// A sole as the shader reads it: how hard each texel presses and the way to its outline, or
/// nothing when there is no sole there.
fn sole(low: &[f32], lowest: f32) -> Option<Vec<[u8; 2]>> {
    let texel = SPAN / GRID as f32;
    // Hard at its lowest, not at all 3 units up.
    let press: Vec<f32> = low.iter().map(|z| if *z > 1e8 { 0.0 } else { (1.0 - (z - lowest - 0.6) / 2.4).clamp(0.0, 1.0) }).collect();
    let inside: Vec<bool> = press.iter().map(|p| *p > 0.5).collect();
    if inside.iter().filter(|i| **i).count() as f32 * texel * texel <= 20.0 {
        return None;
    }
    let edge: Vec<Vec2> = (0..GRID * GRID)
        .filter(|&i| {
            let (x, y) = (i % GRID, i / GRID);
            inside[i] && [(x > 0).then(|| i - 1), (x + 1 < GRID).then(|| i + 1), (y > 0).then(|| i - GRID), (y + 1 < GRID).then(|| i + GRID)].into_iter().flatten().any(|j| !inside[j])
        })
        .map(|i| Vec2::new((i % GRID) as f32, (i / GRID) as f32))
        .collect();
    let way: Vec<f32> = (0..GRID * GRID)
        .map(|i| {
            let p = Vec2::new((i % GRID) as f32, (i / GRID) as f32);
            let near = edge.iter().map(|e| e.distance_squared(p)).fold(f32::MAX, f32::min).sqrt();
            if inside[i] { -(near - 0.5).max(0.0) * texel } else { ((near + 0.5) * texel).min(OUTLINE) }
        })
        .collect();
    // Half as fine for the shader.
    let half = |v: &[f32], x: usize, y: usize| (v[2 * y * GRID + 2 * x] + v[2 * y * GRID + 2 * x + 1] + v[(2 * y + 1) * GRID + 2 * x] + v[(2 * y + 1) * GRID + 2 * x + 1]) * 0.25;
    Some((0..SOLE * SOLE).map(|i| [(half(&press, i % SOLE, i / SOLE) * 255.0).round() as u8, ((0.5 - half(&way, i % SOLE, i / SOLE) / OUTLINE).clamp(0.0, 1.0) * 255.0).round() as u8]).collect())
}

/// Puts bytes into the ink from byte `from` on.
pub fn ink(out: &mut VegasFrame, from: usize, bytes: impl Iterator<Item = u8>) {
    for (i, b) in bytes.enumerate() {
        let i = from + i;
        let word = &mut out.ink[i / 16][(i / 4) % 4];
        let shift = 8 * (i % 4);
        *word = (*word & !(255 << shift)) | (u32::from(b) << shift);
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn walk(
    time: Res<Time>,
    player: Option<Res<Player>>,
    body: Option<Res<crate::player_body::PlayerBody>>,
    nodes: Query<&GlobalTransform>,
    shapes: Query<(Entity, &LimbShape, &SkinnedMesh)>,
    binds: Res<Assets<SkinnedMeshInverseBindposes>>,
    mut st: ResMut<Steps>,
    mut out: ResMut<VegasFrame>,
) {
    // Tracks in the snow that is kept (`SnowAccumulation.Main` PersistentFootprints).
    let treads = if out.snow.x > 0.0 && P::SnowKept.on() { P::SnowTracks.v() } else { 0.0 };
    if !P::PrintsOn.on() && treads <= 0.0 {
        if !st.taken.is_empty() {
            *st = Steps::default();
        }
        out.marks[0].x = 0.0;
        out.marks[6] = Vec4::ZERO;
        return;
    }
    let Some(player) = player else { return };
    let rig = body.as_deref().and_then(|b| b.third_rig()).map(|r| r.1);
    let named = |name: &str| {
        let rig = rig.as_ref()?;
        let i = rig.skel.by_name.get(name).copied().or_else(|| rig.skel.names.iter().position(|n| n.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(name))))?;
        nodes.get(*rig.nodes.get(i)?).ok().map(|g| (crate::world::bevy_to_game(g.translation()), g.scale().x))
    };
    let bones = (|| {
        let (l, r) = (named(FEET[0])?, named(FEET[1])?);
        let (lt, rt) = (named(TOES[0])?, named(TOES[1])?);
        let feet = Vec3::from(player.feet);
        // A body that is not kept where the player is (first person without one) does not step.
        ((l.0 - feet).length() < 120.0).then_some(([l.0, r.0], [lt.0, rt.0], if (0.2..5.0).contains(&l.1) { l.1 } else { 1.0 }))
    })();
    st.step(Vec3::from(player.feet), player.heading, bones, time.delta_secs());
    // The soles, twice a second at most, when what is worn has changed.
    if P::PrintsShape.on() && st.clock - st.looked > 0.5 {
        st.looked = st.clock;
        if let Some(rig) = &rig {
            let own: HashSet<Entity> = rig.nodes.iter().copied().collect();
            let worn: Vec<_> = shapes.iter().filter(|(_, s, k)| !s.cap && k.joints.iter().any(|j| own.contains(j))).collect();
            let now: HashSet<_> = worn.iter().map(|(e, _, k)| (*e, k.inverse_bindposes.id())).collect();
            if now != st.read {
                let mut under = Under::default();
                for (_, shape, skin) in &worn {
                    let Some(inverse) = binds.get(&skin.inverse_bindposes) else { continue };
                    let feet = frames(&shape.bones, inverse);
                    if feet.iter().any(Option::is_some) {
                        under.shape(&shape.cpu, &feet);
                    }
                }
                for f in 0..2 {
                    let read = sole(&under.low[f], under.lowest[f]);
                    st.soles[f] = read.is_some();
                    if let Some(s) = read {
                        ink(&mut out, SOLES * 16 + f * SOLE * SOLE * 2, s.into_iter().flatten());
                    }
                }
                debug!("Vegas Shaders' footprints: soles read off {} worn shapes (left {}, right {})", worn.len(), st.soles[0], st.soles[1]);
                st.read = now;
            }
        }
    }
    let shaped = |f: usize| f32::from(P::PrintsShape.on() && st.soles[f]);
    out.marks[6].x = shaped(0);
    out.marks[6].y = shaped(1);
    out.marks[6].z = f32::from(P::PrintsOn.on() && P::PrintsSand.on());
    out.marks[6].w = treads;
    if P::PrintsSand.on() || treads > 0.0 {
        st.write(&mut out);
    } else {
        out.marks[0].x = 0.0;
    }
}

/// The blood on the gloves and the weapon in view.
#[derive(Default, Clone, Copy, Debug)]
struct Hands {
    much: f32,
    wet: f32,
    seed: f32,
    since: f32,
    tint: Option<Vec3>,
    kind: u32,
}

/// The game's blood's colour, as its decals' own tint gives it, by this much of its light.
const DECAL_SHADE: f32 = 0.12;

impl Hands {
    /// Blood landed `far` units from the eye.
    fn hit(&mut self, far: f32) {
        let reach = P::HandsReach.v();
        if far >= reach {
            return;
        }
        if self.much < 0.02 {
            // Clean: a new pattern.
            self.kind = self.kind.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            self.seed = (self.kind >> 16) as f32 % 997.0;
        }
        self.much = (self.much + P::HandsHit.v() * (0.35 + 0.65 * (1.0 - far / reach))).min(1.0);
        self.wet = 1.0;
        self.since = 0.0;
    }

    fn step(&mut self, dt: f32, washed: bool) {
        self.wet = (self.wet - dt / P::HandsDry.v()).max(0.0);
        if P::HandsFade.v() > 0.0 {
            self.much *= (-dt / P::HandsFade.v()).exp();
        }
        if washed || self.much < 0.003 {
            self.much = 0.0;
        }
        self.since += dt;
    }

    fn marks(&self) -> [Vec4; 2] {
        let show = P::HandsShow.on();
        let colour = self.tint.map_or(Vec3::new(P::HandsRed.v(), P::HandsGreen.v(), P::HandsBlue.v()), |t| t * DECAL_SHADE) * P::HandsLight.v();
        let run = P::HandsRun.v() * if show { 1.0 } else { 1.0 - (-self.since / P::HandsRunTime.v()).exp() };
        [
            Vec4::new(if show { 1.0 } else { self.much }, if show { 1.0 } else { self.wet }, P::HandsCell.v(), self.seed),
            colour.clamp(Vec3::ZERO, Vec3::ONE).extend(run),
        ]
    }
}

/// Whether an impact's mark is blood, and its tint (display values, 0 to 1).
pub fn blood_of(sfx: &Sfx, hit: &ImpactFx) -> Option<Vec3> {
    let impact = sfx.forms.impacts.get(&hit.impact)?;
    let (set, data) = sfx.forms.decal(impact)?;
    let bloody = set.diffuse.as_deref().is_some_and(|d| d.to_ascii_lowercase().contains("blood"));
    bloody.then(|| Vec3::from(data.color.map(|c| f32::from(c) / 255.0)))
}

/// A lamp's pool (LampFalloff.hlsl): one over the bright part squared, and how strong it is so that
/// the whole pool holds as much light as the same lamp does falling with the square of the distance,
/// both ending at its reach.
fn pool(wide: f32) -> Vec4 {
    let sharp = 1.0 / (wide * wide);
    const N: usize = 64;
    let part = |x: f32| {
        let window = 1.0 - x.powi(4);
        window * window * x * x / (1.0 + x * x * sharp)
    };
    let whole = (0..N).map(|i| part((i as f32 + 0.5) / N as f32)).sum::<f32>() / N as f32;
    // The integral of (1 - x^4)^2 from 0 to 1.
    Vec4::new(sharp, 32.0 / 45.0 / whole, 1.0, 0.0)
}

#[allow(clippy::too_many_arguments)]
fn stain(
    time: Res<Time>,
    player: Option<Res<Player>>,
    sfx: Option<Res<Sfx>>,
    over: Option<Res<crate::underwater::WaterOver>>,
    sky: Option<Res<crate::sky::SkyState>>,
    mut phys: Option<ResMut<PhysState>>,
    mut landed: MessageReader<ImpactFx>,
    eyes: Query<&GlobalTransform, With<nvf_play::PlayerCamera>>,
    mut hands: Local<Hands>,
    mut out: ResMut<VegasFrame>,
) {
    let indoors = sky.as_deref().is_some_and(|s| s.interior.is_some());
    // Where the camera is, for the passes whose own view is a light's.
    if let Some(eye) = eyes.iter().next() {
        out.marks[11] = eye.translation().extend(0.0);
    }
    // Lamps' pools of light (pbr_lighting.wesl `nvf_lamp_pool`): as much light in all as each has now.
    let pools = if indoors { P::PoolIn } else { P::PoolOut };
    out.marks[12] = if pools.on() { pool(P::PoolWide.v()) * Vec4::new(1.0, P::PoolMuch.v(), 1.0, 0.0) } else { Vec4::ZERO };
    // The flashlight's form (`Flashlight` Falloff, NearFade, HotspotLimit, Cookie, SoftEdges).
    let mut soft = 0.0;
    if P::TorchOn.on() {
        let here = |all: P, room: P| if indoors && room.v() >= 0.0 { room.v() } else { all.v() };
        let form = pool(1.0 / P::TorchFall.v().max(1.0e-4).sqrt());
        out.marks[15] = Vec4::new(form.x, form.y, here(P::TorchNear, P::TorchRoomNear), here(P::TorchSpot, P::TorchRoomSpot));
        out.marks[12].w = 1.0 + P::TorchLens.v();
        soft = f32::from(P::TorchSoft.on());
    }
    out.marks[13].w = soft;
    // The sky low down and overhead, for the shine on surfaces (vegas_marks.wesl `vegas_sheen`).
    if let Some(sky) = sky.as_deref().filter(|s| P::SheenOn.on() && s.interior.is_none()) {
        let look = crate::vegas_sky::weathers(sky);
        let low = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].iter().map(|d| look.shown((*d + Vec3::Y * 0.08).normalize())).sum::<Vec3>() / 4.0;
        out.marks[13] = low.extend(soft);
        out.marks[14] = look.shown(Vec3::Y).extend(0.0);
    }
    let feet = player.as_deref().map(|p| p.feet);
    if P::HandsOn.on() {
        if let (Some(p), Some(sfx)) = (player.as_deref(), sfx.as_deref()) {
            let eye = Vec3::from(p.eye());
            for hit in landed.read().filter(|h| !h.no_decal) {
                if let Some(tint) = blood_of(sfx, hit) {
                    hands.tint = Some(tint);
                    hands.hit(Vec3::from(hit.point).distance(eye));
                }
            }
        }
        hands.step(time.delta_secs(), over.is_some_and(|o| o.0.is_some()));
        [out.marks[4], out.marks[5]] = hands.marks();
    } else {
        landed.clear();
        *hands = Hands::default();
        out.marks[4] = Vec4::ZERO;
    }
    let ages = P::AgeOn.on() && P::AgeMuch.v() > 0.0 && (!indoors || P::AgeRooms.on());
    out.marks[10].x = f32::from(ages);
    if ages && P::AgeWaterOn.on() {
        let water = phys.as_deref_mut().zip(feet).and_then(|(phys, f)| phys.world.water_surface_for(f));
        out.marks[8].x = water.unwrap_or(0.0);
        out.marks[8].y = f32::from(water.is_some());
    } else {
        out.marks[8].y = 0.0;
    }
}

/// When the marks are written; the blood comes after.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MarksSet;

pub struct VegasMarksPlugin;

impl Plugin for VegasMarksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VegasFrame>().init_resource::<Steps>();
        // (The game's own to add; there without a game played too.)
        app.add_message::<ImpactFx>();
        if nvf_assets::vegas_materials::enabled() {
            app.add_systems(PostUpdate, (walk, stain).chain().in_set(MarksSet).after(TransformSystems::Propagate));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Two feet walking north at 100 units a second, each up for half of the time.
    fn walked(seconds: f32, turned: bool) -> Steps {
        let mut st = Steps::default();
        let mut t = 0.0;
        while t < seconds {
            let feet = Vec3::new(1000.0, 5000.0 + 100.0 * t, 50.0);
            let foot = |f: usize| {
                let swing = (t * 2.0 + f as f32 * 0.5).fract();
                feet + Vec3::new(if f == 0 { -5.0 } else { 5.0 }, 0.0, 6.0 + (swing * std::f32::consts::TAU).sin().max(0.0) * 8.0)
            };
            let ankles = [foot(0), foot(1)];
            let way = if turned { Vec3::new(0.0, -11.0, -4.8) } else { Vec3::new(0.0, 11.0, -4.8) };
            st.step(feet, 0.0, Some((ankles, ankles.map(|a| a + way), 1.0)), DT);
            t += DT;
        }
        st
    }

    #[test]
    fn a_pool_holds_the_lamps_light() {
        for wide in [0.05, 0.25, 1.0] {
            let p = pool(wide);
            let n = 2000;
            let sum = (0..n).map(|i| (i as f32 + 0.5) / n as f32).map(|x| p.y * (1.0 - x.powi(4)).powi(2) / (1.0 + x * x * p.x) * x * x).sum::<f32>() / n as f32;
            assert!((sum - 32.0 / 45.0).abs() < 0.01, "{wide}: {sum}");
        }
    }

    #[test]
    fn a_print_falls_where_each_foot_lands() {
        let st = walked(4.0, false);
        // Two steps a second for each foot.
        let of = |f: usize| st.taken.iter().filter(|s| s.foot == f).count();
        assert!((7..=9).contains(&of(0)) && (7..=9).contains(&of(1)), "{} {}", of(0), of(1));
        for s in &st.taken {
            assert!((s.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-3 && s.at.z == 50.0);
            assert_eq!(s.at.x < 1000.0, s.foot == 0);
        }
    }

    #[test]
    fn walking_backward_the_prints_still_point_as_the_feet_do() {
        assert!(walked(2.0, true).taken.iter().all(|s| (s.yaw + std::f32::consts::FRAC_PI_2).abs() < 1e-3));
    }

    #[test]
    fn without_legs_a_print_a_stride() {
        let mut st = Steps::default();
        for i in 0..300 {
            st.step(Vec3::Y * i as f32 * 3.0, 0.0, None, DT);
        }
        assert!(st.taken.len() > 6, "{}", st.taken.len());
        // Left ones to the left of the way north.
        assert!(st.taken.iter().all(|s| (s.at.x < 0.0) == (s.foot == 0)));
        st.step(Vec3::X * 90_000.0, 0.0, None, DT);
        assert!(st.taken.is_empty());
    }

    #[test]
    fn a_sole_is_read_off_a_boot() {
        // A block 24 long and 8 wide, its bottom at 0, the ankle 7 units over it.
        let (a, b) = (Vec3::new(-4.0, -6.0, 0.0), Vec3::new(4.0, 18.0, 9.0));
        let mesh = Mesh::from(Cuboid::from_corners(a, b));
        let bones = vec![FEET[0].to_string(), TOES[0].to_string()];
        let binds = [Mat4::from_translation(-Vec3::new(0.0, 0.0, 7.0)), Mat4::from_translation(-Vec3::new(0.0, 11.0, 1.0))];
        let feet = frames(&bones, &binds);
        assert!(feet[0].is_some() && feet[1].is_none());
        let mut under = Under::default();
        under.shape(&mesh, &feet);
        assert!(sole(&under.low[1], under.lowest[1]).is_none());
        let s = sole(&under.low[0], under.lowest[0]).unwrap();
        let at = |along: f32, left: f32| s[((left - ASIDE) / 1.25) as usize * SOLE + ((along - BACK) / 1.25) as usize];
        assert_eq!(at(5.0, 0.0)[0], 255);
        assert_eq!(at(5.0, 8.0)[0], 0);
        assert_eq!(at(22.0, 0.0)[0], 0);
        assert!(at(5.0, 0.0)[1] > 160 && at(5.0, 12.0)[1] < 80);
    }

    #[test]
    fn hands_take_blood_dry_and_wear_clean() {
        let mut h = Hands::default();
        h.hit(500.0);
        assert_eq!(h.much, 0.0);
        h.hit(20.0);
        assert!((0.30..0.35).contains(&h.much) && h.wet == 1.0);
        h.step(45.0, false);
        assert!((h.wet - 0.5).abs() < 1e-3 && h.much > 0.29);
        h.step(1.0, true);
        assert_eq!(h.much, 0.0);
    }

    #[test]
    fn the_ink_holds_bytes_in_order() {
        let mut out = VegasFrame::default();
        ink(&mut out, 17, [1, 2, 3, 4].into_iter());
        assert_eq!(out.ink[1], UVec4::new(0x0302_0100, 4, 0, 0));
    }

    #[test]
    fn a_ball_holds_all_it_took() {
        let mut a = Around::default();
        assert_eq!(a.ball(), Vec4::ZERO);
        a.take(Vec3::ZERO, 1.0);
        a.take(Vec3::X * 100.0, 1.0);
        let b = a.ball();
        assert!((b.x - 50.0).abs() < 1e-3 && b.w >= 51.0);
    }
}
