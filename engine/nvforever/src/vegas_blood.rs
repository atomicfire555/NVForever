//! Vegas Shaders' flowing blood (UNOFFICIAL port of core/BloodFluid.h with BloodSim, BloodApply
//! and BloodJets.comp; `[Shaders.BloodFluid]`; docs/design/vegas-shaders.md "Blood"): a body that
//! falls in sight bleeds a pool that creeps downhill and dries, stumps spurt, blasts mark the
//! walls and run down them, gore flies, boots carry it off, and a kill close by leaves drops on
//! the camera.
//!
//! Theirs works a pool out on the graphics card, on a floor read back from the depth buffer. Here
//! the processor does, on half as fine a grid and a floor felt with rays; nvf_assets
//! vegas_marks.wesl `vegas_bloodied` lays it on the surfaces before their light. What flies is a
//! mesh ([`draw`]) the world's own lights fall on. All places are in Bevy's space.

use std::collections::{HashMap, HashSet};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::globals::VegasFrame;
use fnv_combat::rng::SplitMix;
use nvf_assets::vegas_values::P;
use nvf_play::combat::ImpactFx;
use nvf_play::dismember::Dismembered;
use nvf_play::phys::PhysState;
use nvf_play::player::Player;
use nvf_play::sfx::Sfx;

use crate::limbs::ActorRig;
use crate::ragdoll::Corpse;
use crate::vegas_marks::{blood_of, Around, Steps, LENS, STEPS};

/// How many the shader takes: where they stand and how many.
const SPLATS: (usize, usize) = (240, 32);
const POOLS: (usize, usize) = (368, 16);
/// How many are kept.
const KEPT_POOLS: usize = 48;
const KEPT_SPLATS: usize = 256;
const KEPT_STEPS: usize = 256;
/// A pool's cells along a side as they are worked out, and their size in game units; the shader
/// has half as many.
const SIDE: usize = 64;
const CELL: f32 = 3.5;
const WIDE: f32 = SIDE as f32 * CELL;
/// The thickest a cell says (vegas_marks.wesl `POOL_THICK`).
const THICK: f32 = 0.12;
/// Rays along a side of a pool's floor.
const FELT: usize = 9;
/// A step over which blood does not climb.
const CURB: f32 = 3.2;
const FALL: f32 = -386.0;
const MOST_BITS: usize = 1600;
/// A blood decal's light against its tint's (BloodFluid.h: what the game's picture leaves of it).
const LEVEL: f32 = 0.146;
/// The game's own human blood (0x0002ED48).
const RED: Vec3 = Vec3::new(170.0 / 255.0, 0.0, 4.0 / 255.0);

fn linear(tint: Vec3) -> Vec3 {
    let l = Color::srgb(tint.x, tint.y, tint.z).to_linear();
    Vec3::new(l.red, l.green, l.blue) * LEVEL
}

/// A dark colour in one number (vegas_marks.wesl `three`).
fn one(c: Vec3) -> f32 {
    let q = |v: f32| (v * 4.0 * 255.0).round().clamp(0.0, 255.0);
    q(c.x) + 256.0 * q(c.y) + 65536.0 * q(c.z)
}

struct Pool {
    /// Its lowest corner in x and z, and the height of its floor in the middle.
    corner: Vec2,
    y: f32,
    lean: Vec2,
    floor: Vec<f32>,
    film: Vec<f32>,
    /// 0 fresh, 1 dry.
    age: f32,
    volume: f32,
    fed: f32,
    colour: Vec3,
    coded: Vec<UVec4>,
}

/// Blood poured on a pool: where, how wide, which way it slides, and how fast it thickens.
#[derive(Clone, Copy, Debug)]
struct Pour {
    at: Vec2,
    wide: f32,
    slide: Vec2,
    rate: f32,
}

impl Pool {
    fn new(at: Vec3, colour: Vec3, clock: f32, mut feel: impl FnMut(f32, f32) -> Option<f32>) -> Self {
        let corner = at.xz() - WIDE * 0.5;
        // The floor at a few places, the unfelt ones level with the body's.
        let felt: Vec<f32> = (0..FELT * FELT)
            .map(|i| {
                let q = corner + Vec2::new((i % FELT) as f32, (i / FELT) as f32) * WIDE / (FELT - 1) as f32;
                feel(q.x, q.y).filter(|h| (h - at.y).abs() < 60.0).unwrap_or(at.y)
            })
            .collect();
        let floor = (0..SIDE * SIDE)
            .map(|i| {
                let q = Vec2::new((i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5) / SIDE as f32 * (FELT - 1) as f32;
                let (x, y) = ((q.x as usize).min(FELT - 2), (q.y as usize).min(FELT - 2));
                let f = q - Vec2::new(x as f32, y as f32);
                let h = |x: usize, y: usize| felt[y * FELT + x];
                let (a, b) = (h(x, y) + (h(x + 1, y) - h(x, y)) * f.x, h(x, y + 1) + (h(x + 1, y + 1) - h(x, y + 1)) * f.x);
                a + (b - a) * f.y
            })
            .collect();
        // The plane the shader takes the floor for: the ground's lean near the middle.
        let mid = FELT / 2;
        let gap = 2.0 * WIDE / (FELT - 1) as f32;
        let lean = Vec2::new(felt[mid * FELT + mid + 1] - felt[mid * FELT + mid - 1], felt[(mid + 1) * FELT + mid] - felt[(mid - 1) * FELT + mid]) / gap;
        Self { corner, y: felt[mid * FELT + mid], lean: lean.clamp(Vec2::splat(-1.0), Vec2::ONE), floor, film: vec![0.0; SIDE * SIDE], age: 0.0, volume: 0.0, fed: clock, colour, coded: vec![UVec4::ZERO; SIDE * SIDE / 64] }
    }

    fn holds(&self, at: Vec3, margin: f32) -> bool {
        let d = at.xz() - self.corner;
        d.cmpge(Vec2::splat(margin)).all() && d.cmple(Vec2::splat(WIDE - margin)).all() && (self.y - at.y).abs() < 58.0
    }

    fn cell(&self, at: Vec2) -> Option<usize> {
        let q = (at - self.corner) / CELL;
        (q.cmpge(Vec2::ZERO).all() && q.cmplt(Vec2::splat(SIDE as f32)).all()).then(|| q.y as usize * SIDE + q.x as usize)
    }

    /// How thick it is at a place, when it is still wet.
    fn wet_at(&self, at: Vec3) -> f32 {
        if self.age > 0.85 || (self.y + self.lean.dot(at.xz() - self.corner - WIDE * 0.5) - at.y).abs() > 28.0 {
            return 0.0;
        }
        self.cell(at.xz()).map_or(0.0, |i| self.film[i])
    }

    /// Blood added at once.
    fn drop(&mut self, at: Vec2, much: f32, clock: f32) {
        if let Some(i) = self.cell(at) {
            self.film[i] += much;
            self.freshen(much, clock);
        }
    }

    fn freshen(&mut self, much: f32, clock: f32) {
        self.age *= self.volume / (self.volume + much).max(1e-6);
        self.volume += much;
        self.fed = clock;
    }

    /// One frame of flow. `treads`: who walks through it, and how fast.
    fn flow(&mut self, dt: f32, clock: f32, pours: &[Pour], treads: &[(Vec2, f32)]) {
        let step = dt.min(0.05) / 2.0;
        let movie = P::BloodMovie.on();
        let (pin, gain) = if movie { (0.042, 3.2) } else { (0.055, 2.8) };
        let thick = P::BloodThick.v();
        let pin = pin * thick;
        // Their cells are half as wide: the same slope is four times the work.
        let ease = P::BloodSpread.v() * 38.0 / 4.0 / thick.max(0.15);
        for _ in 0..2 {
            let fluid = (1.0 - self.age).max(0.0).powf(2.3);
            let mut added = 0.0;
            for p in pours {
                let q = (p.at - self.corner) / CELL;
                let reach = (p.wide / CELL * 1.6).ceil();
                let speed = p.slide.length();
                let way = p.slide.normalize_or_zero();
                for y in (q.y - reach).max(0.0) as usize..((q.y + reach) as usize + 1).min(SIDE) {
                    for x in (q.x - reach).max(0.0) as usize..((q.x + reach) as usize + 1).min(SIDE) {
                        let mut d = self.corner + Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * CELL - p.at;
                        if speed > 2.0 {
                            let along = d.dot(way);
                            d += way * (along / (1.0 + (speed * 0.038).min(0.55)) - along);
                        }
                        let u = 1.0 - d.length_squared() / (p.wide * p.wide);
                        if u > 0.0 {
                            let much = p.rate * u * u * (0.78 + 0.44 * rough(x, y)) * step;
                            self.film[y * SIDE + x] += much;
                            added += much;
                        }
                    }
                }
            }
            if added > 0.0 {
                self.freshen(added, clock);
            }
            // A foot in it pushes it aside.
            let mut head: Vec<f32> = (0..SIDE * SIDE).map(|i| self.floor[i] + self.film[i] * gain).collect();
            if self.age < 0.72 {
                for (at, speed) in treads {
                    for (i, h) in head.iter_mut().enumerate() {
                        let d = self.corner + Vec2::new((i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5) * CELL - at;
                        let near = 1.0 - d.length() / 16.0;
                        if near > 0.0 && self.film[i] > 0.004 {
                            *h += near * near * 0.5 * (speed / 120.0).clamp(0.35, 1.6);
                        }
                    }
                }
            }
            let mut next = self.film.clone();
            let mut edge = |a: usize, b: usize| {
                let (from, to) = if head[a] >= head[b] { (a, b) } else { (b, a) };
                let h = self.film[from];
                if h <= 1e-5 || self.floor[to] - self.floor[from] > CURB {
                    return;
                }
                // Dry floor holds the edge back, here more and there less.
                let t = (self.film[to] / 0.055).clamp(0.0, 1.0);
                let dry = 1.0 - t * t * (3.0 - 2.0 * t);
                let push = (head[from] - head[to] - pin * dry * (0.35 + 1.30 * rough(to % SIDE, to / SIDE))).clamp(0.0, 6.0);
                if push <= 1e-6 {
                    return;
                }
                let thin = h * h / (h * h + 0.015);
                let much = (push * ease * fluid * thin * step).min(0.11 * h).min(0.22 * push / gain);
                next[from] -= much;
                next[to] += much;
            };
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let i = y * SIDE + x;
                    if x + 1 < SIDE {
                        edge(i, i + 1);
                    }
                    if y + 1 < SIDE {
                        edge(i, i + SIDE);
                    }
                }
            }
            // It soaks away at the very rim, so no pool ends in a straight wall.
            for i in 0..SIDE {
                for j in [i, (SIDE - 1) * SIDE + i, i * SIDE, i * SIDE + SIDE - 1] {
                    next[j] *= (-4.0 * step).exp();
                }
            }
            self.film = next;
        }
        self.age = (self.age + dt / P::BloodDry.v().max(10.0)).min(1.0);
        self.code();
    }

    /// As the shader reads it: half as many cells, the root of each one's share of [`THICK`].
    fn code(&mut self) {
        const HALF: usize = SIDE / 2;
        for v in &mut self.coded {
            *v = UVec4::ZERO;
        }
        for i in 0..HALF * HALF {
            let (x, y) = (2 * (i % HALF), 2 * (i / HALF));
            let h = (self.film[y * SIDE + x] + self.film[y * SIDE + x + 1] + self.film[(y + 1) * SIDE + x] + self.film[(y + 1) * SIDE + x + 1]) * 0.25;
            let b = ((h / THICK).clamp(0.0, 1.0).sqrt() * 255.0).round() as u32;
            self.coded[i / 16][(i / 4) % 4] |= b << (8 * (i % 4));
        }
    }
}

/// A cell's own roughness, 0 to 1.
fn rough(x: usize, y: usize) -> f32 {
    let n = (x as u32).wrapping_mul(1_597_334_673) ^ (y as u32).wrapping_mul(3_812_015_801);
    (n.wrapping_mul(1_597_334_673) >> 8) as f32 / 16_777_216.0
}

#[derive(Clone, Copy, Debug)]
struct Splat {
    at: Vec3,
    wide: f32,
    way: Vec3,
    /// How far it reaches; how long one on the ground is against its width.
    reach: f32,
    seed: f32,
    strength: f32,
    /// How far it runs down a wall; below 0 on the ground.
    run: f32,
    colour: Vec3,
    born: f32,
}

#[derive(Clone, Copy, Debug)]
struct Print {
    at: Vec3,
    yaw: f32,
    foot: usize,
    /// Below 0: not in the shape of your own soles.
    size: f32,
    wet: f32,
    colour: Vec3,
    born: f32,
}

/// A stump that spurts: a point of the bone it was cut from.
#[derive(Clone, Copy, Debug)]
struct Cut {
    who: u32,
    bone: Entity,
    at: Vec3,
    way: Vec3,
    head: bool,
    since: f32,
    phase: f32,
    speed: f32,
    colour: Vec3,
    owed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Drop,
    Mist,
    /// Meat, or with bone in it.
    Chunk(bool),
}

/// What flies.
#[derive(Clone, Copy, Debug)]
struct Bit {
    kind: Kind,
    at: Vec3,
    speed: Vec3,
    size: Vec3,
    turn: Quat,
    spin: Vec3,
    seed: f32,
    age: f32,
    life: f32,
    floor: f32,
    landed: Option<f32>,
    colour: Vec3,
    /// Leaves a mark on the ground where it lands.
    marks: bool,
}

/// A drop on the camera: where on the picture, how big, how far it has run.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub at: Vec2,
    pub size: f32,
    pub seed: f32,
    pub run: f32,
    pub born: f32,
    pub life: f32,
    pub colour: Vec3,
}

#[derive(Default, Clone, Copy, Debug)]
struct Body {
    colour: Option<Vec3>,
    /// When it died here in sight.
    died: Option<f32>,
    parts: u32,
    first_part: f32,
    gone: bool,
    last: Option<Vec3>,
    speed: Vec3,
    pool: Option<u32>,
    seen: f32,
}

/// Whose boots are bloody.
#[derive(Default, Clone, Copy, Debug)]
struct Boots {
    wet: f32,
    colour: Vec3,
    last: Option<Vec3>,
    gone: f32,
    next: usize,
}

#[derive(Resource)]
pub struct Blood {
    clock: f32,
    pools: Vec<(u32, Pool)>,
    count: u32,
    splats: Vec<Splat>,
    prints: Vec<Print>,
    cuts: Vec<Cut>,
    bits: Vec<Bit>,
    pub lens: Vec<Lens>,
    bodies: HashMap<u32, Body>,
    boots: HashMap<u32, Boots>,
    taken: u32,
    rng: SplitMix,
    space: Option<Option<u32>>,
    last_eye: Option<Vec3>,
    drawn: Option<[Entity; 2]>,
    shown: bool,
}

impl Default for Blood {
    fn default() -> Self {
        Self {
            clock: 0.0, pools: Vec::new(), count: 0, splats: Vec::new(), prints: Vec::new(), cuts: Vec::new(), bits: Vec::new(), lens: Vec::new(),
            bodies: HashMap::new(), boots: HashMap::new(), taken: 0, rng: SplitMix(0xB100D), space: None, last_eye: None, drawn: None, shown: false,
        }
    }
}

impl Blood {
    /// 0 to 1.
    fn r(&mut self) -> f32 {
        self.rng.next_f32()
    }

    fn within(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.r()
    }

    fn round(&mut self) -> Vec3 {
        let a = self.r() * std::f32::consts::TAU;
        Vec3::new(a.cos(), 0.0, a.sin())
    }

    fn splat(&mut self, s: Splat) {
        if self.splats.len() == KEPT_SPLATS {
            self.splats.remove(0);
        }
        self.splats.push(s);
    }

    fn bit(&mut self, b: Bit) {
        if self.bits.len() < MOST_BITS {
            self.bits.push(b);
        }
    }

    /// The pool a place lies in, or a new one there.
    fn pool(&mut self, at: Vec3, margin: f32, colour: Vec3, eye: Vec3, feel: &mut impl FnMut(Vec3, f32) -> Option<f32>) -> u32 {
        if let Some((n, _)) = self.pools.iter().rev().find(|(_, p)| p.holds(at, margin) && p.colour.distance(colour) < 0.02) {
            return *n;
        }
        if self.pools.len() == KEPT_POOLS {
            // The farthest of the older half goes.
            let old = (0..KEPT_POOLS / 2).max_by(|a, b| {
                let far = |i: &usize| (self.pools[*i].1.corner + WIDE * 0.5).distance(eye.xz());
                far(a).total_cmp(&far(b))
            });
            self.pools.remove(old.unwrap_or(0));
        }
        self.count += 1;
        let high = at.y + 40.0;
        self.pools.push((self.count, Pool::new(at, colour, self.clock, |x, z| feel(Vec3::new(x, high, z), 90.0))));
        self.count
    }

    /// Blood thrown on the walls round `at`, away from `eye` (`SpawnWallBlasts`).
    fn blasts(&mut self, at: Vec3, eye: Vec3, strength: f32, movie: f32, cut: bool, colour: Vec3) {
        let away = (at - eye).with_y(0.0).try_normalize().unwrap_or_else(|| self.round());
        let size = P::BloodWallSize.v();
        let many = match (cut, movie > 1.2) {
            (true, true) => 4,
            (true, false) => 3,
            (false, true) => 2,
            (false, false) => 1,
        };
        for i in 0..many {
            let turn = (self.r() - 0.5) * if i == 0 { 0.55 } else { 2.9 };
            let up = if i == 2 { self.within(0.75, 1.15) } else { self.within(-0.12, 0.30) };
            let way = (Quat::from_rotation_y(turn) * away + Vec3::Y * up).normalize();
            let s = Splat {
                at: at + Vec3::Y * if i == 1 { 20.0 } else { 6.0 },
                wide: self.within(48.0, 76.0) * size * movie,
                way,
                reach: self.within(135.0, 200.0) * size * (0.90 + 0.30 * movie),
                seed: self.r() * 100.0,
                strength: strength * if i == 0 { 1.15 } else { 0.92 } * (0.95 + 0.25 * movie),
                run: self.within(64.0, 130.0) * size * movie,
                colour,
                born: self.clock,
            };
            self.splat(s);
        }
    }

    fn on_floor(&mut self, at: Vec3, wide: f32, way: Vec3, colour: Vec3) {
        let s = Splat { at, wide, way, reach: self.within(1.25, 2.2), seed: self.r() * 200.0, strength: self.within(1.05, 1.4), run: -1.0, colour, born: self.clock };
        self.splat(s);
    }

    /// Gore and mist (`SpawnGibBurstAndLens`).
    fn burst(&mut self, at: Vec3, floor: f32, eye: Vec3, cut: bool, whole: bool, colour: Vec3) {
        let movie = P::BloodMovie.on();
        let more = if movie { 1.25 } else { 1.0 };
        let away = (at - eye).with_y(0.0).normalize_or_zero();
        if P::BloodBursts.on() {
            for _ in 0..if whole { 8 } else if cut { 2 } else { 1 } + i32::from(movie) {
                let way = self.round();
                let off = self.within(14.0, if whole { 110.0 } else { 48.0 });
                let wide = self.within(11.0, 25.0) * more;
                self.on_floor((at + way * off).with_y(floor), wide, way, colour);
            }
            let drops = (if whole { 260.0 } else if cut { 110.0 } else { 50.0 } * more) as usize;
            for _ in 0..drops {
                let side = self.round();
                let fast = self.within(40.0, if cut || whole { 245.0 } else { 185.0 }) * more;
                let up = self.within(-20.0, 230.0);
                let size = self.within(0.25, if cut || whole { 1.15 } else { 0.8 });
                let marks = self.r() < 0.05;
                let b = Bit {
                    kind: Kind::Drop,
                    at: at + Vec3::Y * 8.0 + side * 4.0,
                    speed: side * fast * 0.7 + away * fast * 0.55 + Vec3::Y * up,
                    size: Vec3::splat(size),
                    turn: Quat::IDENTITY,
                    spin: Vec3::ZERO,
                    seed: self.r(),
                    age: 0.0,
                    life: 3.0,
                    floor,
                    landed: None,
                    colour,
                    marks,
                };
                self.bit(b);
            }
            for _ in 0..if whole { 18 } else if cut { 10 } else { 6 } {
                let side = self.round();
                let up = self.within(8.0, 70.0);
                let size = self.within(7.0, 15.0) * more;
                let speed = side * self.within(15.0, 80.0) + away * 30.0 + Vec3::Y * up;
                let b = Bit { kind: Kind::Mist, at: at + Vec3::Y * 10.0, speed, size: Vec3::splat(size), turn: Quat::IDENTITY, spin: Vec3::ZERO, seed: self.r(), age: 0.0, life: if cut { 1.05 } else { 0.78 }, floor, landed: None, colour, marks: false };
                self.bit(b);
            }
            if cut || whole {
                for i in 0..if whole { 26 } else if movie { 12 } else { 7 } {
                    let side = self.round();
                    let fast = self.within(95.0, 230.0) * if movie { 1.2 } else { 1.0 };
                    let up = self.within(135.0, 285.0);
                    let size = self.within(1.15, 2.3) * if whole { 1.4 } else { 1.0 };
                    let b = Bit {
                        kind: Kind::Chunk(i % 3 == 0),
                        at: at + side * 6.0 + Vec3::Y * 14.0,
                        speed: side * fast + away * 45.0 + Vec3::Y * up,
                        size: size * Vec3::new(self.within(1.0, 1.55), self.within(0.7, 1.1), self.within(0.55, 0.9)),
                        turn: Quat::from_euler(EulerRot::XYZ, self.r() * std::f32::consts::TAU, self.r() * std::f32::consts::TAU, self.r() * std::f32::consts::TAU),
                        spin: Vec3::new(self.r() - 0.5, self.r() - 0.5, self.r() - 0.5) * 18.0,
                        seed: self.r(),
                        age: 0.0,
                        life: self.within(1.4, if whole { 6.0 } else { 2.6 }),
                        floor,
                        landed: None,
                        colour,
                        marks: self.r() > 0.25,
                    };
                    self.bit(b);
                }
            }
        }
        // On the camera, more toward its rim.
        let reach = if movie { 440.0 } else { 275.0 };
        let far = at.distance(eye);
        if P::BloodLens.on() && far < reach {
            for _ in 0..if cut || whole { 4 } else { 2 } + if movie { 2 } else { 0 } {
                let a = self.r() * std::f32::consts::TAU;
                let ring = self.within(0.27, 0.48);
                let drop = Lens {
                    at: Vec2::new((0.5 + a.cos() * ring * 1.15).clamp(0.05, 0.95), (0.5 + a.sin() * ring * 0.95).clamp(0.06, 0.86)),
                    size: self.within(0.007, 0.015) * (0.72 + 0.35 * (1.0 - far / reach)) * if movie { 1.12 } else { 0.95 },
                    seed: self.r() * 50.0,
                    run: self.within(0.04, 0.11),
                    born: self.clock,
                    life: self.within(3.8, 6.4) * if movie { 1.3 } else { 1.0 },
                    colour,
                };
                if self.lens.len() == LENS.1 {
                    self.lens.remove(0);
                }
                self.lens.push(drop);
            }
        }
    }

    /// What flies falls, bounces and lands.
    fn fly(&mut self, dt: f32) {
        let clock = self.clock;
        let mut bits = std::mem::take(&mut self.bits);
        for b in &mut bits {
            b.age += dt;
            match b.kind {
                Kind::Mist => {
                    b.speed *= (-3.2 * dt).exp();
                    b.speed.y -= 24.0 * dt;
                    b.size += Vec3::splat(9.0 * dt);
                    b.at += b.speed * dt;
                    if b.age > b.life {
                        b.landed = Some(clock);
                    }
                }
                Kind::Drop => {
                    b.speed.y += FALL * dt;
                    b.at += b.speed * dt;
                    if b.at.y <= b.floor || b.age > b.life {
                        b.landed = Some(clock);
                        if b.at.y <= b.floor {
                            let at = b.at.with_y(b.floor);
                            if let Some((_, p)) = self.pools.iter_mut().rev().find(|(_, p)| p.holds(at, 4.0)) {
                                p.drop(at.xz(), 0.0035 * b.size.x * b.size.x * P::BloodPool.v(), clock);
                            }
                            if b.marks {
                                let way = b.speed.with_y(0.0).normalize_or(Vec3::X);
                                self.on_floor(at, 4.0 + 7.0 * b.seed, way, b.colour);
                            }
                        }
                    }
                }
                Kind::Chunk(_) => {
                    if b.landed.is_none() {
                        b.speed.y += FALL * 1.6 * dt;
                        b.at += b.speed * dt;
                        b.turn = (Quat::from_scaled_axis(b.spin * dt) * b.turn).normalize();
                        let rest = b.floor + b.size.min_element() * 0.6;
                        if b.at.y < rest {
                            b.at.y = rest;
                            if b.marks {
                                b.marks = false;
                                let way = b.speed.with_y(0.0).normalize_or(Vec3::X);
                                self.on_floor(b.at.with_y(b.floor), 3.0 + 4.0 * b.size.x, way, b.colour);
                            }
                            if b.speed.y < -60.0 {
                                b.speed = Vec3::new(b.speed.x * 0.55, -b.speed.y * 0.28, b.speed.z * 0.55);
                                b.spin *= 0.6;
                            } else {
                                b.landed = Some(clock);
                            }
                        }
                        if b.age > 8.0 {
                            b.landed = Some(clock);
                        }
                    }
                }
            }
        }
        bits.retain(|b| match (b.kind, b.landed) {
            (_, None) => true,
            (Kind::Chunk(_), Some(at)) => clock - at < b.life + 0.6,
            _ => false,
        });
        bits.append(&mut self.bits);
        self.bits = bits;
    }

    /// What the shader takes.
    fn write(&self, eye: Vec3, indoors: bool, out: &mut VegasFrame) {
        let far = P::BloodFar.v();
        let level = if indoors { P::BloodIn.v() } else { P::BloodOut.v() };
        let mut around = Around::default();
        let near = |at: Vec3, reach: f32| at.distance(eye) < far + reach;
        let mut pools: Vec<&Pool> = self.pools.iter().map(|p| &p.1).filter(|p| p.volume > 0.0 && near((p.corner + WIDE * 0.5).extend(p.y).xzy(), WIDE)).collect();
        pools.sort_by(|a, b| (a.corner + WIDE * 0.5).distance_squared(eye.xz()).total_cmp(&(b.corner + WIDE * 0.5).distance_squared(eye.xz())));
        pools.truncate(POOLS.1);
        for (i, p) in pools.iter().enumerate() {
            out.marks[POOLS.0 + 2 * i] = Vec4::new(p.corner.x, p.y, p.corner.y, p.age);
            out.marks[POOLS.0 + 2 * i + 1] = Vec4::new(p.lean.x, p.lean.y, one(p.colour * level), 0.0);
            out.ink[64 * i..64 * (i + 1)].copy_from_slice(&p.coded);
            around.take((p.corner + WIDE * 0.5).extend(p.y).xzy(), WIDE * 0.75);
        }
        let mut splats: Vec<&Splat> = self.splats.iter().filter(|s| near(s.at, s.reach)).collect();
        splats.sort_by(|a, b| a.at.distance_squared(eye).total_cmp(&b.at.distance_squared(eye)));
        splats.truncate(SPLATS.1);
        for (i, s) in splats.iter().enumerate() {
            let k = SPLATS.0 + 4 * i;
            out.marks[k] = s.at.extend(s.wide);
            out.marks[k + 1] = s.way.extend(s.reach);
            out.marks[k + 2] = Vec4::new(self.clock - s.born, s.seed, s.strength, s.run);
            out.marks[k + 3] = (s.colour * level).extend(0.0);
            around.take(s.at, if s.run < 0.0 { s.wide * s.reach * 1.5 } else { s.reach + s.wide + s.run });
        }
        let mut prints: Vec<&Print> = self.prints.iter().rev().filter(|p| near(p.at, 0.0)).collect();
        prints.sort_by(|a, b| a.at.distance_squared(eye).total_cmp(&b.at.distance_squared(eye)));
        prints.truncate(STEPS.1);
        for (i, p) in prints.iter().enumerate() {
            out.marks[STEPS.0 + 2 * i] = p.at.extend(p.yaw);
            out.marks[STEPS.0 + 2 * i + 1] = Vec4::new(if p.foot == 0 { p.wet } else { -p.wet }, self.clock - p.born, one(p.colour * level), p.size);
            around.take(p.at, 30.0);
        }
        out.marks[LENS.0].x = self.lens.len() as f32;
        for (i, l) in self.lens.iter().enumerate() {
            out.marks[LENS.0 + 1 + 2 * i] = l.at.extend(l.size).extend(l.seed);
            out.marks[LENS.0 + 2 + 2 * i] = Vec4::new((self.clock - l.born) / l.life, l.run, one(l.colour), 0.0);
        }
        out.marks[0] = Vec4::new(out.marks[0].x, prints.len() as f32, splats.len() as f32, pools.len() as f32);
        out.marks[3] = around.ball();
        out.marks[8].z = P::BloodMuch.v();
        out.marks[8].w = far;
        out.marks[9] = Vec4::new(if indoors { P::BloodSheenIn.v() } else { P::BloodSheenOut.v() }, P::BloodRim.v(), 1.0, P::BloodDry.v());
    }
}

/// A kill's blood on the ground before an eye, for vegas_gpu_tests.rs: a pool, what flew and
/// landed round it, and boot marks leaving it.
#[cfg(test)]
pub(crate) fn spilt(eye: Vec3, at: Vec3, out: &mut VegasFrame) {
    let mut st = Blood::default();
    let colour = Vec3::new(0.05, 0.004, 0.003);
    st.pool(at, 10.0, colour, Vec3::ZERO, &mut |_, _| None);
    st.burst(at + Vec3::Y * 50.0, at.y, at + Vec3::new(0.0, 60.0, 200.0), true, false, colour);
    for _ in 0..600 {
        let dt = 1.0 / 60.0;
        st.clock += dt;
        let clock = st.clock;
        st.fly(dt);
        let pour = Pour { at: at.xz(), wide: 7.6, slide: Vec2::ZERO, rate: 0.6 * (-clock / 6.0).exp() };
        st.pools.iter_mut().for_each(|p| p.1.flow(dt, clock, &[Pour { ..pour }], &[]));
    }
    st.pools.iter_mut().for_each(|p| p.1.code());
    st.lens.clear();
    st.write(eye, false, out);
}

/// Where on a skeleton a body bleeds from.
const MIDDLE: [&str; 4] = ["Bip01 Spine1", "Bip01 Spine", "Bip01 Spine2", "Bip01 Pelvis"];

/// Bodies that bleed unless a hit said otherwise: people. A creature's blood is known from the
/// first hit that drew some; a robot's never comes.
fn person(rig: &ActorRig) -> bool {
    rig.skeleton.to_ascii_lowercase().replace('/', "\\").contains("characters\\_")
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn bleed(
    time: Res<Time>,
    (player, body, steps): (Option<Res<Player>>, Option<Res<crate::player_body::PlayerBody>>, Option<Res<Steps>>),
    sfx: Option<Res<Sfx>>,
    combat: Option<Res<nvf_play::combat::Combat>>,
    sky: Option<Res<crate::sky::SkyState>>,
    mut phys: Option<ResMut<PhysState>>,
    (mut landed, mut cut): (MessageReader<ImpactFx>, MessageReader<Dismembered>),
    rigs: Query<(&ActorRig, &GlobalTransform, Option<&Corpse>, Option<&crate::limbs::LimbRig>)>,
    nodes: Query<&GlobalTransform>,
    mut st: ResMut<Blood>,
    mut out: ResMut<VegasFrame>,
) {
    let st = &mut *st;
    if !P::BloodOn.on() {
        landed.clear();
        cut.clear();
        if st.clock > 0.0 {
            let drawn = st.drawn;
            *st = Blood { drawn, shown: true, ..Default::default() };
        }
        out.marks[0] = Vec4::new(out.marks[0].x, 0.0, 0.0, 0.0);
        out.marks[LENS.0].x = 0.0;
        return;
    }
    let (Some(player), Some(phys)) = (player, phys.as_deref_mut()) else { return };
    let dt = time.delta_secs().min(0.1);
    st.clock += dt;
    let game = crate::world::game_to_bevy();
    let eye = game.transform_point(Vec3::from(player.eye()));
    let interior = sky.as_deref().map(|s| s.interior.as_ref().map(|_| 1));
    let indoors = interior.flatten().is_some();
    // Through a door the blood stays behind; a leap outdoors keeps what lies.
    if st.space.is_some_and(|s| Some(s) != interior && interior.is_some()) || (indoors && st.last_eye.is_some_and(|l| l.distance(eye) > 2500.0)) {
        let (drawn, clock) = (st.drawn, st.clock);
        *st = Blood { drawn, clock, shown: true, ..Default::default() };
    } else if st.last_eye.is_some_and(|l| l.distance(eye) > 2500.0) {
        st.bits.clear();
        st.cuts.clear();
        st.lens.clear();
    }
    if interior.is_some() {
        st.space = interior;
    }
    st.last_eye = Some(eye);

    let filter = crate::shot_fx::casing_filter();
    let queries = phys.world.queries();
    let mut feel = |from: Vec3, reach: f32| queries.ray(crate::world::bevy_to_game(from).into(), [0.0, 0.0, -1.0], reach, &filter).map(|h| h.point[2]);

    let movie = P::BloodMovie.on();
    let more = if movie { 1.85 } else { 1.0 };
    let volume = P::BloodPool.v() * more;
    let far = P::BloodFar.v();

    if let Some(sfx) = sfx.as_deref() {
        for hit in landed.read() {
            if let (Some(who), Some(tint)) = (hit.actor, blood_of(sfx, hit)) {
                st.bodies.entry(who).or_default().colour = Some(linear(tint));
            }
        }
    }

    // What was cut off since the last frame.
    let parts: Vec<Dismembered> = cut.read().copied().collect();
    for d in &parts {
        let Some((rig, at, _, limb)) = rigs.iter().find(|r| r.0.reference == d.form_id) else { continue };
        let known = st.bodies.get(&d.form_id).and_then(|b| b.colour).or_else(|| person(rig).then(|| linear(RED)));
        let Some(colour) = known else { continue };
        let clock = st.clock;
        let b = st.bodies.entry(d.form_id).or_default();
        b.colour = Some(colour);
        if clock - b.first_part > 1.0 {
            (b.parts, b.first_part) = (0, clock);
        }
        b.parts += 1;
        let whole = b.parts >= 4 && !b.gone;
        b.gone |= whole;
        let first = b.parts == 1;
        let stump = combat.as_deref().and_then(|c| crate::dismember::stump(c, rig, limb, d.location));
        let place = stump.and_then(|(bone, part)| Some((*rig.nodes.get(bone)?, nodes.get(*rig.nodes.get(bone)?).ok()?, nodes.get(*rig.nodes.get(part)?).ok()?)));
        let middle = place.map_or(at.translation() + Vec3::Y * 40.0, |p| p.2.translation());
        if middle.distance(eye) > far {
            continue;
        }
        let floor = feel(middle + Vec3::Y * 10.0, 200.0).unwrap_or(at.translation().y);
        if let Some((bone, from, part)) = place.filter(|_| P::BloodJets.on() && !whole && P::BloodPress.v() > 0.05) {
            let inverse = from.affine().inverse();
            let local = inverse.transform_point3(part.translation());
            let head = matches!(d.location, 1 | 2);
            let speed = if head { 225.0 } else { 170.0 } * P::BloodPress.v() * if movie { 1.45 } else { 1.0 } * st.within(0.88, 1.12);
            let phase = st.r() * std::f32::consts::TAU;
            st.cuts.push(Cut { who: d.form_id, bone, at: local, way: local.normalize_or(Vec3::Y), head, since: clock, phase, speed, colour, owed: 0.0 });
        }
        if whole {
            st.cuts.retain(|c| c.who != d.form_id);
        }
        if P::BloodWalls.on() && (first || whole) {
            st.blasts(middle, eye, 1.2, if movie { 1.45 } else { 1.0 }, true, colour);
        }
        if first || whole {
            st.burst(middle, floor, eye, true, whole, colour);
        }
    }

    // The dead, and what they spill.
    let mut pours: HashMap<u32, Vec<Pour>> = HashMap::new();
    let mut here = HashSet::new();
    for (rig, root, corpse, _) in &rigs {
        let who = rig.reference;
        let Some(corpse) = corpse else { continue };
        here.insert(who);
        let middle = MIDDLE.iter().find_map(|n| rig.skel.by_name.get(*n)).and_then(|&n| nodes.get(*rig.nodes.get(n)?).ok()).unwrap_or(root).translation();
        if middle.distance(eye) > far {
            continue;
        }
        let clock = st.clock;
        let b = st.bodies.entry(who).or_default();
        let fresh = b.seen == 0.0;
        b.seen = clock;
        let Some(colour) = b.colour.or_else(|| person(rig).then(|| linear(RED))) else { continue };
        b.colour = Some(colour);
        if fresh && corpse.fell_here {
            b.died = Some(clock);
        }
        let Some(floor) = feel(middle + Vec3::Y * 12.0, 260.0) else { continue };
        if fresh && corpse.fell_here && b.parts == 0 {
            if P::BloodWalls.on() {
                st.blasts(middle, eye, 1.0, if movie { 1.35 } else { 1.0 }, false, colour);
            }
            st.burst(middle, floor, eye, false, false, colour);
        }
        let b = st.bodies.entry(who).or_default();
        let moved = b.last.map_or(Vec3::ZERO, |l| (middle - l) / dt.max(1e-3));
        b.speed += (moved - b.speed) * (1.0 - (-12.0 * dt).exp());
        b.last = Some(middle);
        let slide = b.speed.xz();
        let Some(died) = b.died else { continue };
        let age = clock - died;
        if age >= 34.0 {
            continue;
        }
        let over = (middle.y - floor).max(0.0);
        let near_floor = (1.0 - (over - 20.0).max(0.0) / 36.0).clamp(0.08, 1.0);
        let at = middle.with_y(floor);
        let rate = 0.68 * volume * (0.65 * (-age / 4.8).exp() + 0.20 * (-age / 19.0).exp()) * near_floor;
        if rate <= 0.002 {
            continue;
        }
        let n = match st.bodies[&who].pool.filter(|n| st.pools.iter().any(|(m, p)| m == n && p.holds(at, 32.0))) {
            Some(n) => n,
            None => st.pool(at, 32.0, colour, eye, &mut feel),
        };
        st.bodies.entry(who).or_default().pool = Some(n);
        let into = pours.entry(n).or_default();
        into.push(Pour { at: at.xz(), wide: 7.6, slide: Vec2::ZERO, rate });
        let speed = slide.length();
        if P::BloodDrag.on() && speed > 12.0 && over < 34.0 {
            let fast = speed.min(140.0);
            into.push(Pour { at: at.xz(), wide: 5.2, slide: slide.normalize_or_zero() * (fast * 0.25).min(20.0), rate: (0.34 + 0.30 * fast / 140.0) * volume * (-age / 22.0).exp() });
        }
    }
    st.bodies.retain(|who, b| b.seen == 0.0 || here.contains(who) || st.clock - b.seen < 5.0);

    // Stumps bleed and spurt.
    let life = if movie { 15.0 } else { 10.0 };
    for mut c in std::mem::take(&mut st.cuts) {
        let age = st.clock - c.since;
        let Ok(bone) = nodes.get(c.bone) else { continue };
        if age >= 24.0 {
            continue;
        }
        let at = bone.transform_point(c.at);
        let way = (bone.affine().transform_vector3(c.way).normalize_or(Vec3::Y) + Vec3::Y * if c.head { 0.8 } else { 0.35 }).normalize();
        let floor = feel(at + Vec3::Y * 10.0, 260.0).unwrap_or(at.y - 6.0);
        if at.distance(eye) < far {
            let near_floor = (1.0 - ((at.y - floor).max(0.0) - 18.0).max(0.0) / 34.0).clamp(0.12, 1.0);
            let rate = 0.48 * P::BloodStump.v() * volume * (-age / 7.2).exp() * near_floor;
            if rate > 0.002 {
                let n = st.pool(at.with_y(floor), 10.0, c.colour, eye, &mut feel);
                pours.entry(n).or_default().push(Pour { at: at.xz(), wide: 4.8, slide: Vec2::ZERO, rate });
            }
            if age < life && P::BloodJets.on() {
                // A heart that beats and gives out.
                let press = (1.0 - age / life).powf(0.72);
                let beat = 0.45 + 0.55 * (age * 7.4 + c.phase).sin().max(0.0).powf(1.5);
                c.owed += dt * 150.0 * press * (0.35 + beat);
                let sway = (age * 4.5 + c.phase).sin() * 0.14;
                let fast = c.speed * (0.45 + 0.55 * press) * (0.55 + 0.45 * beat);
                let way = way + Vec3::new(way.z, 0.0, -way.x) * sway;
                let lands = {
                    let t = (way.y * fast + ((way.y * fast).powi(2) - 2.0 * FALL * (at.y - floor).max(0.0)).max(0.0).sqrt()) / -FALL;
                    at + way * fast * t.clamp(0.08, 1.4)
                };
                let under = feel(lands.with_y(at.y + 10.0), 200.0).unwrap_or(floor);
                while c.owed >= 1.0 {
                    c.owed -= 1.0;
                    let off = Vec3::new(st.r() - 0.5, st.r() - 0.5, st.r() - 0.5);
                    let size = st.within(0.45, if c.head { 1.35 } else { 1.0 }) * if movie { 1.35 } else { 1.0 };
                    let ahead = st.r() * dt;
                    let speed = way * fast * st.within(0.90, 1.08) + off * 26.0;
                    let marks = st.r() < 0.02;
                    let b = Bit { kind: Kind::Drop, at: at + off * 1.2 + speed * ahead, speed, size: Vec3::splat(size), turn: Quat::IDENTITY, spin: Vec3::ZERO, seed: st.r(), age: 0.0, life: 3.0, floor: under, landed: None, colour: c.colour, marks };
                    st.bit(b);
                }
                // The pool it feeds is there before the drops are.
                st.pool(lands.with_y(under), 10.0, c.colour, eye, &mut feel);
            }
        }
        st.cuts.push(c);
    }

    // Boots in it.
    let mut treads: Vec<(Vec3, f32)> = Vec::new();
    if !st.pools.is_empty() {
        let feet = game.transform_point(Vec3::from(player.feet));
        let own = body.as_deref().and_then(|b| b.third_rig()).map(|r| r.1.reference);
        let mut walk = vec![(FormIdOf::You, feet, 0.0, 1.0)];
        walk.extend(rigs.iter().filter(|r| r.2.is_none() && Some(r.0.reference) != own).map(|(rig, at, ..)| {
            let ahead = at.affine().transform_vector3(Vec3::Y);
            (FormIdOf::Them(rig.reference), at.translation(), (-ahead.z).atan2(ahead.x), 0.95 * at.scale().x)
        }));
        let clock = st.clock;
        for (who, at, facing, scale) in walk {
            if at.distance(eye) > far {
                continue;
            }
            let key = if let FormIdOf::Them(r) = who { r } else { 0x14 };
            let wet = st.pools.iter().filter(|(_, p)| p.holds(at, 0.0) && p.wet_at(at) > 0.0025).map(|(_, p)| p.colour).next();
            if wet.is_none() && !st.boots.contains_key(&key) {
                continue;
            }
            let b = st.boots.entry(key).or_default();
            let moved = b.last.map_or(0.0, |l| (at - l).xz().length());
            b.last = Some(at);
            if moved > 80.0 {
                continue;
            }
            if let Some(c) = wet {
                (b.wet, b.colour) = (1.0, c);
                if moved > 0.35 {
                    treads.push((at, moved / dt.max(1e-3)));
                }
            }
            if !P::BloodFeet.on() || b.wet <= 0.08 {
                continue;
            }
            let less = if movie { 0.90 } else { 0.84 };
            if matches!(who, FormIdOf::You) {
                if let Some(steps) = steps.as_deref().filter(|_| P::PrintsOn.on()) {
                    let mut b = *b;
                    for s in steps.taken.iter().filter(|s| s.number > st.taken && steps.clock() - s.born < 0.5) {
                        if b.wet > 0.08 {
                            st.prints.push(Print { at: game.transform_point(s.at), yaw: s.yaw, foot: s.foot, size: s.scale, wet: b.wet, colour: b.colour, born: clock });
                            if wet.is_none() {
                                b.wet *= less;
                            }
                        }
                    }
                    st.taken = steps.taken.back().map_or(st.taken, |s| s.number);
                    st.boots.insert(key, b);
                    continue;
                }
            }
            b.gone += moved;
            if b.gone >= 44.0 * scale {
                b.gone = 0.0;
                let foot = b.next;
                b.next ^= 1;
                let yaw = if matches!(who, FormIdOf::You) { std::f32::consts::FRAC_PI_2 - player.heading } else { facing };
                let left = Vec3::new(-yaw.sin(), 0.0, -yaw.cos()) * if foot == 0 { 7.2 } else { -7.2 } * scale;
                let print = Print { at: at + left, yaw, foot, size: -scale, wet: b.wet, colour: b.colour, born: clock };
                if wet.is_none() {
                    b.wet *= less;
                }
                st.prints.push(print);
            }
        }
        let extra = st.prints.len().saturating_sub(KEPT_STEPS);
        st.prints.drain(..extra);
    }

    st.fly(dt);
    let clock = st.clock;
    for (n, p) in &mut st.pools {
        let mine = pours.remove(n).unwrap_or_default();
        let in_it: Vec<(Vec2, f32)> = treads.iter().filter(|t| p.holds(t.0, 0.0)).map(|t| (t.0.xz(), t.1)).collect();
        // Still a while after the last of it came, it only dries.
        if !mine.is_empty() || !in_it.is_empty() || clock - p.fed < 12.0 {
            p.flow(dt, clock, &mine, &in_it);
        } else {
            p.age = (p.age + dt / P::BloodDry.v().max(10.0)).min(1.0);
        }
    }
    st.lens.retain(|l| clock - l.born < l.life);
    st.write(eye, indoors, &mut out);
}

enum FormIdOf {
    You,
    Them(u32),
}

/// The shapes a mesh of bits is made of.
#[derive(Default)]
struct Shapes {
    at: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    colour: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    index: Vec<u32>,
}

/// An eight-sided drop's corners and faces.
const CORNERS: [Vec3; 6] = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];
const FACES: [[u32; 3]; 8] = [[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]];

impl Shapes {
    /// A lump: an eight-sided solid with each side cut in four, pushed out to `size` and dented.
    fn lump(&mut self, at: Vec3, turn: Quat, size: Vec3, seed: f32, dents: f32, colour: impl Fn(Vec3) -> Vec3) {
        for f in FACES {
            let first = self.at.len() as u32;
            let [a, b, c] = f.map(|i| CORNERS[i as usize]);
            for p in [a, b, c, (a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5] {
                let n = p.normalize();
                let dent = 1.0 + dents * ((n.x * 5.1 + seed * 40.0).sin() * (n.y * 4.3 + seed * 17.0).cos() + (n.z * 6.7 + seed * 91.0).sin()) * 0.5;
                self.at.push((at + turn * (n * size * dent)).into());
                self.normal.push((turn * (n / size)).normalize().into());
                self.colour.push(colour(n).extend(1.0).into());
                self.uv.push([0.5, 0.5]);
            }
            self.index.extend([0, 3, 5, 3, 1, 4, 5, 4, 2, 3, 4, 5].map(|i| first + i));
        }
    }

    fn drop(&mut self, at: Vec3, turn: Quat, size: Vec3, colour: Vec3) {
        let first = self.at.len() as u32;
        for n in CORNERS {
            self.at.push((at + turn * (n * size)).into());
            self.normal.push((turn * n).into());
            self.colour.push(colour.extend(1.0).into());
            self.uv.push([0.5, 0.5]);
        }
        self.index.extend(FACES.iter().flatten().map(|i| first + i));
    }

    fn puff(&mut self, at: Vec3, across: Vec3, up: Vec3, colour: Vec4) {
        let first = self.at.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            self.at.push((at + across * x + up * y).into());
            self.normal.push([0.0, 1.0, 0.0]);
            self.colour.push(colour.into());
            self.uv.push([x * 0.5 + 0.5, y * 0.5 + 0.5]);
        }
        self.index.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }

    fn into(self, mesh: &mut Mesh) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.at);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colour);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        mesh.insert_indices(Indices::U32(self.index));
    }
}

/// The two meshes of what flies: drops and gore, and mist.
fn shapes(bits: &[Bit], clock: f32, across: Vec3, up: Vec3) -> [Shapes; 2] {
    let mut out = [Shapes::default(), Shapes::default()];
    for b in bits {
        match b.kind {
            Kind::Drop => {
                let speed = b.speed.length();
                // Drawn out along its way, thinner for it.
                let long = (1.0 + speed * 0.011).min(4.5);
                let turn = Quat::from_rotation_arc(Vec3::X, b.speed.normalize_or(Vec3::NEG_Y));
                out[0].drop(b.at, turn, b.size * Vec3::new(long, long.sqrt().recip(), long.sqrt().recip()), b.colour * 1.25);
            }
            Kind::Chunk(bone) => {
                let gone = b.landed.map_or(0.0, |t| ((clock - t - b.life) / 0.6).clamp(0.0, 1.0));
                let meat = b.colour * 1.4 + Vec3::splat(0.004);
                out[0].lump(b.at - Vec3::Y * gone * b.size.min_element(), b.turn, b.size * (1.0 - 0.9 * gone), b.seed, 0.35, |n| if bone && n.x > 0.72 { Vec3::new(0.52, 0.43, 0.32) } else { meat * (0.75 + 0.5 * (n.y * 7.0 + b.seed * 30.0).sin().abs()) });
            }
            Kind::Mist => {
                let t = (b.age / b.life).clamp(0.0, 1.0);
                let seen = 0.34 * (t * 12.0).min(1.0) * (1.0 - t) * (1.0 - t);
                let turn = Quat::from_axis_angle(across.cross(up).normalize_or(Vec3::Z), b.seed * std::f32::consts::TAU);
                out[1].puff(b.at, turn * across * b.size.x, turn * up * b.size.x, (b.colour * 1.6).extend(seen));
            }
        }
    }
    out
}

/// A soft round picture for the mist.
fn soft() -> Image {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    const N: u32 = 48;
    let data = (0..N * N)
        .flat_map(|i| {
            let p = Vec2::new((i % N) as f32 + 0.5, (i / N) as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let ragged = 0.12 * ((p.y.atan2(p.x) * 5.0).sin() + (p.y.atan2(p.x) * 9.0 + 1.0).sin());
            let a = (1.0 - p.length() * (1.0 + ragged)).clamp(0.0, 1.0);
            [255, 255, 255, (a * a * (3.0 - 2.0 * a) * 255.0) as u8]
        })
        .collect();
    Image::new(Extent3d { width: N, height: N, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    mut st: ResMut<Blood>,
    cameras: Query<&GlobalTransform, With<nvf_play::PlayerCamera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut drawn: Query<(&Mesh3d, &mut Visibility)>,
) {
    if st.bits.is_empty() && !st.shown {
        return;
    }
    let Some(ids) = st.drawn else {
        if st.bits.is_empty() {
            st.shown = false;
            return;
        }
        let empty = || Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        let wet = StandardMaterial { perceptual_roughness: 0.28, reflectance: 0.5, ..Default::default() };
        let air = StandardMaterial { base_color_texture: Some(images.add(soft())), perceptual_roughness: 1.0, reflectance: 0.0, alpha_mode: AlphaMode::Blend, cull_mode: None, double_sided: true, ..Default::default() };
        let ids = [wet, air].map(|m| {
            commands.spawn((Name::new("Vegas Shaders' blood"), Mesh3d(meshes.add(empty())), MeshMaterial3d(materials.add(m)), Transform::IDENTITY, Visibility::Hidden, NoFrustumCulling, NotShadowCaster, NotShadowReceiver)).id()
        });
        st.drawn = Some(ids);
        return;
    };
    let view = cameras.iter().next();
    let (across, up) = view.map_or((Vec3::X, Vec3::Y), |v| (Vec3::from(v.right()), Vec3::from(v.up())));
    let made = shapes(&st.bits, st.clock, across, up);
    for (id, s) in ids.into_iter().zip(made) {
        let Ok((mesh, mut seen)) = drawn.get_mut(id) else {
            st.drawn = None;
            return;
        };
        let want = if s.index.is_empty() { Visibility::Hidden } else { Visibility::Inherited };
        seen.set_if_neq(want);
        if want == Visibility::Inherited {
            if let Some(mut m) = meshes.get_mut(&mesh.0) {
                s.into(&mut m);
            }
        }
    }
    st.shown = !st.bits.is_empty();
}

/// Whether the game's own blood on the ground and the walls is left out (`HideVanillaDecals`).
pub fn hides(sfx: &Sfx, hit: &ImpactFx) -> bool {
    P::BloodOn.on() && P::BloodNoDecals.on() && hit.actor.is_none() && blood_of(sfx, hit).is_some()
}

pub struct VegasBloodPlugin;

impl Plugin for VegasBloodPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VegasFrame>().init_resource::<Blood>();
        // (The game's own to add; there without a game played too.)
        app.add_message::<ImpactFx>().add_message::<Dismembered>();
        if nvf_assets::vegas_materials::enabled() {
            app.add_systems(PostUpdate, (bleed, draw).chain().after(crate::vegas_marks::MarksSet));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn poured(lean: f32, seconds: f32) -> Pool {
        let mut p = Pool::new(Vec3::new(0.0, 10.0, 0.0), Vec3::X * 0.05, 0.0, |x, _| Some(10.0 + lean * x));
        let mut t = 0.0;
        while t < seconds {
            p.flow(DT, t, &[Pour { at: Vec2::ZERO, wide: 7.6, slide: Vec2::ZERO, rate: 0.68 * (0.65 * (-t / 4.8).exp() + 0.20 * (-t / 19.0).exp()) }], &[]);
            t += DT;
        }
        p
    }

    fn spread(p: &Pool) -> (f32, Vec2) {
        let wet: Vec<Vec2> = (0..SIDE * SIDE).filter(|i| p.film[*i] > 0.0015).map(|i| p.corner + Vec2::new((i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5) * CELL).collect();
        (wet.len() as f32 * CELL * CELL, wet.iter().sum::<Vec2>() / wet.len().max(1) as f32)
    }

    #[test]
    fn a_pool_grows_round_and_stops() {
        let (a, _) = spread(&poured(0.0, 4.0));
        let p = poured(0.0, 20.0);
        let (b, mid) = spread(&p);
        assert!(b > a * 1.2, "{a} {b}");
        // Between a third of a metre and two across, in units of 1.43 cm.
        let across = 2.0 * (b / std::f32::consts::PI).sqrt();
        assert!((25.0..140.0).contains(&across), "{across}");
        assert!(mid.length() < 8.0, "{mid}");
        assert!(p.film.iter().all(|h| *h >= 0.0 && h.is_finite()));
    }

    #[test]
    fn it_runs_downhill() {
        let (_, mid) = spread(&poured(0.2, 20.0));
        assert!(mid.x < -4.0, "{mid}");
    }

    #[test]
    fn a_foot_pushes_it_aside_and_none_is_lost() {
        let mut p = poured(0.0, 8.0);
        let before: f32 = p.film.iter().sum();
        let at = p.cell(Vec2::ZERO).unwrap();
        let h = p.film[at];
        for i in 0..30 {
            p.flow(DT, 8.0 + i as f32 * DT, &[], &[(Vec2::ZERO, 200.0)]);
        }
        assert!(p.film[at] < h, "{h} {}", p.film[at]);
        let after: f32 = p.film.iter().sum();
        assert!((after - before).abs() < before * 0.02, "{before} {after}");
    }

    #[test]
    fn the_shader_reads_half_the_cells() {
        let mut p = Pool::new(Vec3::ZERO, Vec3::X, 0.0, |_, _| None);
        for i in [0, 1, SIDE, SIDE + 1] {
            p.film[i] = THICK;
        }
        p.film[2 * SIDE + 2] = THICK;
        p.code();
        assert_eq!(p.coded[0].x & 255, 255);
        // The cell at 1, 1: a quarter of it, by its root.
        assert_eq!((p.coded[33 / 16][(33 / 4) % 4] >> 8) & 255, 128);
    }

    #[test]
    fn a_kill_throws_blood_that_lands() {
        let mut st = Blood::default();
        st.blasts(Vec3::new(0.0, 50.0, -100.0), Vec3::Y * 60.0, 1.0, 1.0, true, Vec3::X * 0.05);
        assert_eq!(st.splats.len(), 3);
        // Away from the eye, the first almost straight.
        assert!(st.splats[0].way.z < -0.7, "{}", st.splats[0].way);
        st.burst(Vec3::new(0.0, 50.0, -100.0), 0.0, Vec3::Y * 60.0, true, false, Vec3::X * 0.05);
        assert!(st.bits.iter().any(|b| matches!(b.kind, Kind::Chunk(_))) && !st.lens.is_empty());
        for _ in 0..720 {
            st.clock += DT;
            st.fly(DT);
        }
        assert!(st.bits.is_empty(), "{}", st.bits.len());
        assert!(st.splats.len() > 5);
    }

    #[test]
    fn what_flies_makes_two_whole_meshes() {
        let mut st = Blood::default();
        st.burst(Vec3::ZERO, -50.0, Vec3::X * 100.0, true, false, Vec3::X * 0.05);
        for s in shapes(&st.bits, 0.0, Vec3::X, Vec3::Y) {
            assert!(!s.index.is_empty() && s.index.iter().all(|i| (*i as usize) < s.at.len()));
            assert!(s.at.len() == s.normal.len() && s.at.len() == s.colour.len() && s.at.len() == s.uv.len());
            assert!(s.at.iter().flatten().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn a_colour_goes_in_one_number() {
        let c = Vec3::new(0.0587, 0.0088, 0.2);
        let n = one(c) as u32;
        let back = Vec3::new((n & 255) as f32, ((n >> 8) & 255) as f32, ((n >> 16) & 255) as f32) * 0.25 / 255.0;
        assert!((back - c).abs().max_element() < 0.0006);
        assert!(one(Vec3::ONE) < 16_777_216.0);
    }

    #[test]
    fn the_nearest_go_to_the_shader() {
        let mut st = Blood::default();
        for i in 0..60 {
            st.on_floor(Vec3::X * (i as f32 * 20.0), 10.0, Vec3::X, Vec3::X * 0.05);
        }
        let n = st.pool(Vec3::ZERO, 10.0, Vec3::X * 0.05, Vec3::ZERO, &mut |_, _| None);
        assert_eq!(n, st.pool(Vec3::X * 40.0, 10.0, Vec3::X * 0.05, Vec3::ZERO, &mut |_, _| None));
        st.pools[0].1.drop(Vec2::ZERO, 0.1, 0.0);
        st.pools[0].1.code();
        let mut out = VegasFrame::default();
        out.marks[0].x = 7.0;
        st.write(Vec3::ZERO, true, &mut out);
        assert_eq!(out.marks[0], Vec4::new(7.0, 0.0, SPLATS.1 as f32, 1.0));
        assert!(out.ink[..64].iter().any(|v| *v != UVec4::ZERO));
        assert!(out.marks[3].w > 100.0);
    }
}
