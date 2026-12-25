//! Vegas Shaders' 3D grass (UNOFFICIAL port of core/NewGrass.h and NewGrass.vso.hlsl, its
//! `[Shaders.Grass.GPUGrass]`; docs/design/vegas-shaders.md "3D grass"): in place of the pictures
//! of grass on crossed cards, a clump of curved blades for each tuft, as tall and as wide as the
//! plant on its card and in its colours. The game still says where each tuft stands, how big it
//! is and how bright; grass.rs draws the blades with the records it has for the cards, and
//! grass.wesl thins and widens them with distance.
//!
//! Theirs is written by the graphics card each frame; here a clump is made once for each kind of
//! grass, and each tuft turns and scales it its own way.

use bevy::prelude::*;
use fnv_combat::rng::SplitMix;
use nvf_assets::vegas_values::P;

/// Heights a card's picture is told apart by.
const BANDS: usize = 8;

/// What a card shows: how tall its plant is, how wide at each height (a share of `wide`), its
/// colours from the ground up, and how much of it is plant.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub tall: f32,
    pub wide: f32,
    edge: [f32; BANDS],
    colour: [Vec3; BANDS],
    /// The plant's area on one card, square game units.
    area: f32,
    /// How loose the top is (the model's own sway).
    sway: f32,
}

/// A picture, four bytes a texel, display values.
pub struct Picture<'a> {
    pub size: UVec2,
    pub texels: &'a [u8],
}

impl Picture<'_> {
    fn at(&self, uv: Vec2) -> Option<[f32; 4]> {
        let q = (uv.clamp(Vec2::ZERO, Vec2::splat(0.99999)) * self.size.as_vec2()).as_uvec2();
        let i = (q.y * self.size.x + q.x) as usize * 4;
        self.texels.get(i..i + 4).map(|t| [t[0], t[1], t[2], t[3]].map(|v| f32::from(v) / 255.0))
    }
}

/// Reads a grass model's cards: points all over them, those where the picture is solid.
pub fn read(positions: &[Vec3], uvs: &[[f32; 2]], colours: &[[f32; 4]], indices: &[u32], picture: &Picture, cutoff: f32) -> Option<Card> {
    const STEPS: usize = 28;
    let mut found: Vec<(Vec3, Vec3, f32)> = Vec::new();
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| i as usize);
        let (pa, pb, pc) = (*positions.get(a)?, *positions.get(b)?, *positions.get(c)?);
        let each = (pb - pa).cross(pc - pa).length() * 0.5 / (STEPS * STEPS) as f32;
        for i in 0..STEPS * STEPS {
            // Even over the triangle: the square folded along its middle.
            let (mut u, mut v) = (((i % STEPS) as f32 + 0.5) / STEPS as f32, ((i / STEPS) as f32 + 0.5) / STEPS as f32);
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let w = 1.0 - u - v;
            let uv = Vec2::from(uvs[a]) * w + Vec2::from(uvs[b]) * u + Vec2::from(uvs[c]) * v;
            let Some(q) = picture.at(uv).filter(|q| q[3] > cutoff) else { continue };
            let tint = Vec4::from(colours[a]) * w + Vec4::from(colours[b]) * u + Vec4::from(colours[c]) * v;
            let light = Vec3::new(q[0], q[1], q[2]).powf(2.2) * tint.truncate();
            found.push((pa * w + pb * u + pc * v, light, each));
        }
    }
    let cards = (indices.len() as f32 / 6.0).max(1.0);
    let whole: f32 = indices.as_chunks::<3>().0.iter().map(|t| {
        let [a, b, c] = t.map(|i| positions[i as usize]);
        (b - a).cross(c - a).length() * 0.5
    }).sum();
    let area: f32 = found.iter().map(|f| f.2).sum();
    // Solid models (rocks set out as grass) are not cards.
    if found.len() < 40 || area > whole * 0.97 {
        return None;
    }
    let tall = found.iter().map(|f| f.0.z).fold(1.0f32, f32::max);
    let wide = found.iter().map(|f| f.0.truncate().length()).fold(1.0f32, f32::max);
    let (mut edge, mut colour, mut many) = ([0.0f32; BANDS], [Vec3::ZERO; BANDS], [0.0f32; BANDS]);
    for (p, c, w) in &found {
        let k = ((p.z / tall).clamp(0.0, 0.999) * BANDS as f32) as usize;
        edge[k] = edge[k].max(p.truncate().length() / wide);
        colour[k] += *c * *w;
        many[k] += w;
    }
    for k in 0..BANDS {
        if many[k] > 0.0 {
            colour[k] /= many[k];
        }
    }
    // A height with nothing on it takes its neighbour's.
    for k in 1..BANDS {
        if many[k] == 0.0 {
            (edge[k], colour[k], many[k]) = (edge[k - 1], colour[k - 1], many[k - 1]);
        }
    }
    for k in (0..BANDS - 1).rev() {
        if many[k] == 0.0 {
            (edge[k], colour[k], many[k]) = (edge[k + 1], colour[k + 1], many[k + 1]);
        }
    }
    let top = positions.iter().zip(colours).filter(|(p, _)| p.z > tall * 0.6).map(|(_, c)| c[3]).fold((0.0, 0.0), |(s, n), a| (s + a, n + 1.0));
    Some(Card { tall, wide, edge, colour, area: area / cards, sway: if top.1 > 0.0 { top.0 / top.1 } else { 0.5 } })
}

/// How a clump is to look: the menu's values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    blades: usize,
    clumps: usize,
    extra: f32,
    cover: f32,
    tall: f32,
    short: f32,
    reach: f32,
    spread: f32,
    bend: f32,
    kink: f32,
    droop: f32,
    vary: f32,
    tip: f32,
    colour: f32,
}

impl Look {
    pub fn now(far: bool) -> Self {
        let blades = if far { P::BladeManyFar } else { P::BladeMany }.v().max(1.0) as usize;
        Self {
            blades,
            clumps: P::BladeDense.v().round().max(1.0) as usize,
            extra: P::BladeExtra.v(),
            cover: P::BladeCover.v(),
            tall: P::BladeTall.v(),
            short: P::BladeShort.v(),
            reach: P::BladeReach.v(),
            spread: P::BladeSpread.v(),
            bend: P::BladeBend.v(),
            kink: P::BladeKink.v(),
            droop: P::BladeDroop.v(),
            vary: P::BladeVary.v(),
            tip: P::BladeTip.v(),
            colour: P::BladeColour.v(),
        }
    }
}

/// A clump as grass.wesl's records: (the blade's middle, how loose), (its turn to go as the tufts
/// are farther off, how far up it is, half its width across x, y), (its colour, half its width
/// across z); and the triangles.
pub struct Clump {
    pub records: Vec<[f32; 12]>,
    pub indices: Vec<u32>,
    /// How far it reaches and how tall it is: the tuft's bounds grow by it.
    pub reach: f32,
}

fn band(v: &[f32; BANDS], at: f32) -> f32 {
    let q = (at * BANDS as f32 - 0.5).clamp(0.0, BANDS as f32 - 1.001);
    let k = q as usize;
    v[k] + (v[k + 1] - v[k]) * q.fract()
}

/// Makes a clump of `card`'s plant. `curved`: five triangles a blade, else one.
pub fn clump(card: &Card, look: &Look, curved: bool) -> Clump {
    let mut rng = SplitMix(0x06B1_ADE5);
    let mut out = Clump { records: Vec::new(), indices: Vec::new(), reach: 0.0 };
    let n = look.blades * look.clumps;
    // A blade's width, so that together they cover what the plant does on its card.
    let long = card.tall * look.tall * (look.short + 1.0) * 0.5;
    let width = (look.cover * card.area / (look.blades as f32 * long * 0.66)).clamp(0.12, card.wide * 0.6);
    let levels: &[f32] = if curved { &[0.0, 0.34, 0.68, 1.0] } else { &[0.0, 1.0] };
    for i in 0..n {
        let mut r = || rng.next_f32();
        let (h1, h2, h3, h4, h5, h6) = (r(), r(), r(), r(), r(), r());
        // The first clump stands where the tuft does, the others round it.
        let c = i % look.clumps;
        let foot = if c == 0 {
            Vec2::ZERO
        } else {
            let mut q = SplitMix(c as u64 * 7919);
            Vec2::from_angle(q.next_f32() * std::f32::consts::TAU) * look.extra * q.next_f32().sqrt()
        };
        let len = look.short + (1.0 - look.short) * h1;
        let height = card.tall * look.tall * len;
        let tip = card.wide * band(&card.edge, len) * look.reach * (0.5 + 0.5 * h3);
        let away = Vec2::from_angle(h2 * std::f32::consts::TAU);
        let side = away.perp();
        let base = foot + away * (card.wide * look.spread * h4);
        // The tip of a blade that leans far drops.
        let drop = look.droop * (tip / height.max(1.0) - 0.5).clamp(0.0, 1.0) * height;
        let (p0, p1, p2) = (base.extend(0.0), (base + away * (tip * look.bend)).extend(height * 0.6), (base + away * tip).extend(height - drop));
        let wide = width * (0.6 + 0.6 * h4) * 0.5;
        // Which are left as the tuft is farther off: any of them, so the clump keeps its shape.
        let turn = (i / look.clumps) as f32 / look.blades as f32;
        let first = out.records.len() as u32;
        for (k, &t) in levels.iter().enumerate() {
            let u = 1.0 - t;
            let bent = p0 * (u * u) + p1 * (2.0 * u * t) + p2 * (t * t);
            let kinked = bent + side.extend(0.0) * (look.kink * wide * 2.2 * (t * 9.0 + h5 * std::f32::consts::TAU).sin() * t * u * 2.0);
            let up = t * len;
            let q = (up * BANDS as f32 - 0.5).clamp(0.0, BANDS as f32 - 1.001);
            let c = card.colour[q as usize].lerp(card.colour[q as usize + 1], q.fract());
            let grey = Vec3::splat(c.dot(Vec3::new(0.2126, 0.7152, 0.0722)));
            let c = grey.lerp(c, look.colour).max(Vec3::ZERO) * (1.0 + (h6 * 2.0 - 1.0) * look.vary) * (Vec3::ONE + Vec3::new(1.15, 1.0, 0.7) * (look.tip * t * t));
            let loose = card.sway * (kinked.z / card.tall).clamp(0.0, 1.2).powf(1.5);
            let half = side.extend(0.0) * (wide * (1.0 - t * t));
            let mut put = |half: Vec3| out.records.push([kinked.x, kinked.y, kinked.z, loose, turn, t, half.x, half.y, c.x, c.y, c.z, half.z]);
            if t < 1.0 {
                put(-half);
                put(half);
            } else {
                put(Vec3::ZERO);
            }
            out.reach = out.reach.max(kinked.truncate().length() + wide);
            if k > 0 {
                let a = first + 2 * k as u32 - 2;
                if t < 1.0 {
                    out.indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
                } else {
                    out.indices.extend([a, a + 1, a + 2]);
                }
            }
        }
    }
    out
}

/// Which clump a chunk of tufts is drawn with, by how far its nearest one is: 0 the cards, 1 the
/// whole clump, 2 the thin one.
pub fn level(near: f32) -> u8 {
    if !P::BladeOn.on() || near > P::BladeFar.v() {
        0
    } else if near < P::BladeThin.v() {
        1
    } else {
        2
    }
}

/// Whether the blades of the nearest tufts bow.
pub fn curved() -> bool {
    P::BladeCurves.v() > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two crossed cards 40 wide and 60 tall, their picture solid in its middle half and up to
    /// three quarters of its height, green below and yellow above.
    fn crossed() -> Card {
        let mut positions = Vec::new();
        for side in [Vec3::X, Vec3::Y] {
            positions.extend([-side * 20.0, side * 20.0, side * 20.0 + Vec3::Z * 60.0, -side * 20.0 + Vec3::Z * 60.0]);
        }
        let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]].repeat(2);
        let colours: Vec<[f32; 4]> = positions.iter().map(|p| [1.0, 1.0, 1.0, if p.z > 0.0 { 0.8 } else { 0.0 }]).collect();
        let indices = [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];
        let texels: Vec<u8> = (0..32 * 32).flat_map(|i| {
            let (x, y) = (i % 32, i / 32);
            let solid = (8..24).contains(&x) && y >= 8;
            [if y < 20 { 200 } else { 40 }, 180, 30, if solid { 255 } else { 0 }]
        }).collect();
        read(&positions, &uvs, &colours, &indices, &Picture { size: UVec2::splat(32), texels: &texels }, 0.5).unwrap()
    }

    #[test]
    fn a_card_is_read() {
        let c = crossed();
        assert!((c.tall - 45.0).abs() < 2.0 && (c.wide - 10.0).abs() < 1.0, "{c:?}");
        // The solid part of one card: 20 by 45.
        assert!((c.area - 900.0).abs() < 60.0, "{}", c.area);
        assert!(c.colour[0].x < c.colour[BANDS - 1].x && c.sway > 0.75);
        // A solid model is no card.
        let solid = vec![255u8; 16 * 16 * 4];
        let quad = [Vec3::ZERO, Vec3::X * 9.0, Vec3::new(9.0, 0.0, 9.0), Vec3::Z * 9.0];
        assert!(read(&quad, &[[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], &[[1.0; 4]; 4], &[0, 1, 2, 0, 2, 3], &Picture { size: UVec2::splat(16), texels: &solid }, 0.5).is_none());
    }

    #[test]
    fn a_clump_is_as_big_as_its_plant() {
        let card = crossed();
        let look = Look::now(false);
        let c = clump(&card, &look, true);
        assert_eq!((c.records.len(), c.indices.len()), (64 * 7, 64 * 15));
        assert!(c.indices.iter().all(|i| (*i as usize) < c.records.len()));
        let top = c.records.iter().map(|r| r[2]).fold(0.0f32, f32::max);
        assert!((card.tall * 0.75..=card.tall).contains(&top), "{top}");
        assert!(c.reach < card.wide * 1.4, "{} {}", c.reach, card.wide);
        assert!(c.records.iter().flatten().all(|v| v.is_finite()));
        // Together they cover about what the card's plant does.
        let covered: f32 = c.indices.as_chunks::<3>().0.iter().map(|t| {
            let [a, b, c] = t.map(|i| {
                let r = c.records[i as usize];
                Vec3::new(r[0] + r[6], r[1] + r[7], r[2] + r[11])
            });
            (b - a).cross(c - a).length() * 0.5
        }).sum();
        assert!((0.6..1.8).contains(&(covered / card.area)), "{}", covered / card.area);
        // The thin one has an eighth of the blades, each wider, a triangle each.
        let thin = clump(&card, &Look::now(true), false);
        assert_eq!((thin.records.len(), thin.indices.len()), (8 * 3, 8 * 3));
    }

    #[test]
    fn cards_while_it_is_off() {
        assert_eq!(level(10.0), 0);
        P::BladeOn.set(0, 1.0);
        assert_eq!([level(10.0), level(4000.0), level(9000.0)], [1, 2, 0]);
        P::BladeOn.set(0, 0.0);
    }
}
