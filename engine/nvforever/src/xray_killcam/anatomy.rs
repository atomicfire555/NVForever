//! Bones and organs for a skeleton, made in code [design]: plain shapes laid along the
//! skeleton's own nodes in its rest pose, so that they fit whoever has it, and hung on those
//! nodes, so that they move with them. No model or anatomy file is read.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use nvf_assets::actor::PreparedSkeleton;
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

const BONE: [f32; 4] = [0.80, 0.75, 0.62, 1.0];
const TEETH: [f32; 4] = [0.88, 0.87, 0.80, 1.0];
const BRAIN: [f32; 4] = [0.72, 0.42, 0.40, 0.5];
const EYE: [f32; 4] = [0.82, 0.80, 0.78, 0.5];
const HEART: [f32; 4] = [0.52, 0.05, 0.05, 0.5];
const VESSEL: [f32; 4] = [0.60, 0.08, 0.07, 0.5];
const LUNG: [f32; 4] = [0.66, 0.33, 0.33, 0.5];
const LIVER: [f32; 4] = [0.33, 0.09, 0.06, 0.5];
const STOMACH: [f32; 4] = [0.68, 0.42, 0.32, 0.5];
const KIDNEY: [f32; 4] = [0.40, 0.08, 0.07, 0.5];
const GUT: [f32; 4] = [0.70, 0.38, 0.33, 0.5];

/// What hangs on one node.
pub struct Piece {
    pub node: usize,
    pub mesh: Mesh,
    /// Points on its bones, in the node's own frame: where splinters come from.
    pub splinters: Vec<Vec3>,
}

/// Shapes in the skeleton's rest space, by node.
#[derive(Default)]
struct Shapes {
    of: BTreeMap<usize, Shape>,
}

#[derive(Default)]
struct Shape {
    positions: Vec<Vec3>,
    colours: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Shapes {
    /// A closed grid of rings: `rings` of `sides` points each, the first and the last closed
    /// to a point by the caller's radii.
    fn rings(&mut self, node: usize, rings: Vec<Vec<Vec3>>, colour: [f32; 4]) {
        let s = self.of.entry(node).or_default();
        let sides = rings[0].len() as u32;
        let first = s.positions.len() as u32;
        let count = rings.len() as u32;
        for p in rings.into_iter().flatten() {
            s.positions.push(p);
            s.colours.push(colour);
        }
        for r in 0..count - 1 {
            for i in 0..sides {
                let j = (i + 1) % sides;
                let (a, b) = (first + r * sides, first + (r + 1) * sides);
                s.indices.extend([a + i, a + j, b + i, a + j, b + j, b + i]);
            }
        }
    }

    /// A tube along `path`, as thick as `radius` says for each share of its length.
    fn tube(&mut self, node: usize, path: &[Vec3], sides: usize, colour: [f32; 4], radius: impl Fn(f32) -> f32) {
        let n = path.len();
        let along = |i: usize| (path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Z);
        // One side carried along the path, so that the tube does not twist.
        let mut u = along(0).any_orthonormal_vector();
        let mut rings = Vec::with_capacity(n + 2);
        for i in 0..n {
            let t = along(i);
            u = (u - t * u.dot(t)).normalize_or(t.any_orthonormal_vector());
            let v = t.cross(u);
            let r = radius(i as f32 / (n - 1) as f32);
            let ring = |r: f32, c: Vec3| (0..sides).map(|k| c + (u * (k as f32 / sides as f32 * TAU).cos() + v * (k as f32 / sides as f32 * TAU).sin()) * r).collect::<Vec<_>>();
            if i == 0 {
                rings.push(ring(r * 0.02, path[0] - t * r * 0.6));
            }
            rings.push(ring(r, path[i]));
            if i == n - 1 {
                rings.push(ring(r * 0.02, path[i] + t * r * 0.6));
            }
        }
        self.rings(node, rings, colour);
    }

    /// A long bone from `a` to `b`: a shaft with a knob at each end.
    fn long_bone(&mut self, node: usize, a: Vec3, b: Vec3, r: f32) {
        let path: Vec<Vec3> = (0..=22).map(|i| a.lerp(b, i as f32 / 22.0)).collect();
        self.tube(node, &path, 12, BONE, |t| {
            let end = (t.min(1.0 - t) / 0.16).min(1.0);
            r * (1.0 + 0.85 * (1.0 - end).powi(2) - 0.35 * (1.0 - (t.min(1.0 - t) / 0.03).min(1.0)))
        });
    }

    /// A ball of `radii` in the frame `turn`, pushed in and out by `shape` (1: not at all).
    #[allow(clippy::too_many_arguments)]
    fn blob(&mut self, node: usize, middle: Vec3, radii: Vec3, turn: Mat3, detail: usize, colour: [f32; 4], shape: impl Fn(Vec3) -> f32) {
        let (up, round) = (detail, detail * 2);
        let rings = (0..=up)
            .map(|i| {
                // From below up, as a tube along its axis goes, so that the outside is the front.
                let a = (1.0 - i as f32 / up as f32).clamp(0.004, 0.996) * PI;
                (0..round)
                    .map(|k| {
                        let b = k as f32 / round as f32 * TAU;
                        let d = Vec3::new(a.sin() * b.cos(), a.sin() * b.sin(), a.cos());
                        middle + turn * (d * radii * shape(d))
                    })
                    .collect()
            })
            .collect();
        self.rings(node, rings, colour);
    }

    fn finish(self, rest: &[Affine]) -> Vec<Piece> {
        self.of
            .into_iter()
            .map(|(node, s)| {
                let back = rest[node].inverse();
                let positions: Vec<Vec3> = s.positions.iter().map(|p| back.transform_point3(*p)).collect();
                let mut normals = vec![Vec3::ZERO; positions.len()];
                for t in s.indices.as_chunks::<3>().0 {
                    let [a, b, c] = t.map(|i| positions[i as usize]);
                    let n = (b - a).cross(c - a);
                    for i in t {
                        normals[*i as usize] += n;
                    }
                }
                let splinters = positions.iter().zip(&s.colours).filter(|(_, c)| c[3] > 0.75).step_by(5).map(|(p, _)| *p).collect();
                let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
                mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals.iter().map(|n| n.normalize_or(Vec3::Z).to_array()).collect::<Vec<_>>());
                // Its own place, for the shader's grain and cracks.
                mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, positions.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>());
                mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, positions.iter().map(|p| [p.z, 0.0]).collect::<Vec<_>>());
                mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, s.colours);
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.iter().map(|p| p.to_array()).collect::<Vec<_>>());
                mesh.insert_indices(Indices::U32(s.indices));
                Piece { node, mesh, splinters }
            })
            .collect()
    }
}

type Affine = bevy::math::Affine3A;

/// Each node's rest place under the skeleton's root.
pub fn rest(skel: &PreparedSkeleton) -> Vec<Affine> {
    let mut out: Vec<Affine> = Vec::with_capacity(skel.locals.len());
    for (i, local) in skel.locals.iter().enumerate() {
        let own = local.compute_affine();
        let up = skel.parents.get(i).copied().flatten().filter(|p| *p < i);
        out.push(up.map_or(own, |p| out[p] * own));
    }
    out
}

fn dent(d: Vec3, at: Vec3, wide: f32) -> f32 {
    let a = d.dot(at.normalize()).clamp(-1.0, 1.0).acos();
    let x = (1.0 - a / wide).max(0.0);
    x * x * (3.0 - 2.0 * x)
}

/// The bones and organs of a skeleton; empty for one without a person's spine and head.
pub fn build(skel: &PreparedSkeleton) -> Vec<Piece> {
    let rest = rest(skel);
    let node = |name: &str| skel.names.iter().position(|n| n.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(name)));
    let at = |name: &str| node(name).map(|i| (i, Vec3::from(rest[i].translation)));
    let first = |names: &[&str]| names.iter().find_map(|n| at(n));
    let (Some((pelvis, hips)), Some((chest, _)), Some((_, neck)), Some((head, skull))) =
        (first(&["Bip01 Pelvis", "Bip01"]), first(&["Bip01 Spine2", "Bip01 Spine1", "Bip01 Spine"]), first(&["Bip01 Neck", "Bip01 Neck1", "Bip01 Head"]), at("Bip01 Head"))
    else {
        return Vec::new();
    };
    let belly = first(&["Bip01 Spine", "Bip01 Spine1"]).map_or(pelvis, |b| b.0);
    let long = neck.distance(hips);
    if !(long > 1.0 && long.is_finite()) {
        return Vec::new();
    }
    // A person's trunk is 40 units from hips to neck [design].
    let u = long / 40.0;
    let up = (neck - hips).normalize();
    let right = match (at("Bip01 R UpperArm"), at("Bip01 L UpperArm")) {
        (Some((_, r)), Some((_, l))) if r.distance(l) > 0.1 => (r - l - up * (r - l).dot(up)).normalize_or(Vec3::X),
        _ => Vec3::X,
    };
    let ahead = up.cross(right);
    let trunk = Mat3::from_cols(right, ahead, up);
    // A place in the trunk: right, ahead, and up from the neck, in the person's units.
    let inside = |x: f32, y: f32, z: f32| neck + trunk * (Vec3::new(x, y, z) * u);
    let mut s = Shapes::default();

    // The spine, vertebra by vertebra, each on the node below it.
    let chain: Vec<(usize, Vec3)> = ["Bip01 Pelvis", "Bip01 Spine", "Bip01 Spine1", "Bip01 Spine2", "Bip01 Neck", "Bip01 Neck1", "Bip01 Head"].iter().filter_map(|n| at(n)).collect();
    for w in chain.windows(2) {
        let ((n, a), (_, b)) = (w[0], w[1]);
        let d = b - a;
        let count = (d.length() / (1.95 * u)).round().max(1.0) as usize;
        let way = d.normalize_or(up);
        for i in 0..count {
            let p = a + d * ((i as f32 + 0.5) / count as f32) - ahead * 1.6 * u;
            // Smaller towards the head.
            let k = u * (0.72 + 0.5 * ((neck - p).dot(up) / long).clamp(0.0, 1.0));
            s.tube(n, &[p - way * 0.72 * k, p - way * 0.45 * k, p + way * 0.45 * k, p + way * 0.72 * k], 12, BONE, |t| 1.55 * k * if (0.2..0.8).contains(&t) { 0.86 } else { 1.0 });
            s.tube(n, &[p - ahead * 1.2 * k, p - ahead * 3.4 * k - way * 1.1 * k], 6, BONE, |t| (0.55 - 0.2 * t) * k);
            s.tube(n, &[p - right * 2.6 * k - ahead * 0.9 * k, p + right * 2.6 * k - ahead * 0.9 * k], 6, BONE, |_| 0.42 * k);
        }
    }

    // Ribs and breastbone.
    const WIDE: [f32; 10] = [4.4, 6.2, 7.3, 8.0, 8.5, 8.8, 8.9, 8.7, 8.2, 7.4];
    const DEEP: [f32; 10] = [3.6, 4.8, 5.7, 6.3, 6.7, 6.9, 6.9, 6.7, 6.2, 5.6];
    for i in 0..10 {
        let top = -2.4 - 1.75 * i as f32;
        // The lower ones end before the breastbone.
        let end = if i < 7 { 1.36 } else { 1.36 - 0.42 * (i as f32 - 6.0) };
        for side in [-1.0, 1.0] {
            let path: Vec<Vec3> = (0..=26)
                .map(|k| {
                    let t = k as f32 / 26.0;
                    let a = -1.45 + (end + 1.45) * t;
                    let drop = 3.6 * t.powf(0.8) - if i < 7 { 2.6 * ((t - 0.75).max(0.0) * 4.0).powi(2) * 0.8 } else { 0.0 };
                    inside(side * WIDE[i] * a.cos(), 0.9 + DEEP[i] * a.sin(), top - drop)
                })
                .collect();
            s.tube(chest, &path, 7, BONE, |t| u * (0.52 - 0.08 * t));
        }
    }
    s.blob(chest, inside(0.0, 6.9, -8.6), Vec3::new(1.5, 0.55, 5.4) * u, trunk, 12, BONE, |d| 1.0 + 0.12 * (d.z * 9.0).cos());

    // What the ribs hold.
    for side in [-1.0, 1.0] {
        s.blob(chest, inside(side * 4.4, 1.0, -9.6), Vec3::new(3.1, 4.3, 7.0) * u, trunk, 20, LUNG, |d| 1.0 - 0.3 * (d.z.max(0.0)).powi(2) - 0.22 * (-side * d.x).max(0.0));
    }
    let heart = trunk * Mat3::from_rotation_y(0.55) * Mat3::from_rotation_x(-0.3);
    s.blob(chest, inside(-1.1, 3.3, -10.6), Vec3::new(2.5, 2.2, 3.4) * u, heart, 20, HEART, |d| 1.0 + 0.16 * d.z - 0.12 * dent(d, Vec3::Z, 0.5) + 0.05 * (d.x * 5.0 + d.z * 4.0).sin());
    let arch: Vec<Vec3> = (0..=16)
        .map(|k| {
            let a = k as f32 / 16.0 * 3.6;
            inside(-0.4 - 0.9 * a.sin(), 2.6 - 1.9 * (1.0 - a.cos()), -8.0 + 2.6 * a.sin())
        })
        .collect();
    s.tube(chest, &arch, 9, VESSEL, |_| 0.72 * u);
    s.tube(chest, &[inside(0.9, 2.4, -8.6), inside(1.0, 2.2, -5.0), inside(0.9, 1.6, -1.5)], 8, VESSEL, |_| 0.55 * u);

    // The belly's.
    s.blob(belly, inside(2.9, 2.0, -19.6), Vec3::new(5.0, 3.7, 2.9) * u, trunk * Mat3::from_rotation_y(0.28), 18, LIVER, |d| 1.0 - 0.25 * (-d.x).max(0.0));
    s.blob(belly, inside(-3.3, 2.0, -20.6), Vec3::new(2.7, 2.4, 3.6) * u, trunk * Mat3::from_rotation_y(-0.5), 16, STOMACH, |d| 1.0 + 0.1 * (d.z * 6.0).sin());
    for side in [-1.0, 1.0] {
        s.blob(belly, inside(side * 3.4, -1.6, -23.6), Vec3::new(1.4, 1.2, 2.4) * u, trunk, 12, KIDNEY, |d| 1.0 - 0.3 * dent(d, Vec3::new(-side, 0.0, 0.0), 0.7));
    }
    let deep = (long / u - 25.0).max(4.0);
    let gut: Vec<Vec3> = (0..=150)
        .map(|k| {
            let t = k as f32 / 150.0;
            let row = t * 7.0;
            let swing = (row * PI).cos();
            inside(4.3 * swing.signum() * swing.abs().powf(0.6), 2.4 + 0.9 * (row * PI * 2.0 + 0.7).sin(), -25.0 - deep * t)
        })
        .collect();
    s.tube(belly, &gut, 9, GUT, |t| u * (1.12 + 0.1 * (t * 230.0).sin()));

    // Hips.
    for side in [-1.0, 1.0] {
        let wing = trunk * Mat3::from_rotation_z(side * 0.75) * Mat3::from_rotation_y(side * 0.38);
        s.blob(pelvis, hips + trunk * (Vec3::new(side * 4.6, -0.6, 1.6) * u), Vec3::new(3.6, 0.75, 4.6) * u, wing, 16, BONE, |d| 1.0 + 0.1 * (d.x * 3.0).sin());
        let ring: Vec<Vec3> = (0..=14)
            .map(|k| {
                let a = k as f32 / 14.0 * PI;
                hips + trunk * (Vec3::new(side * (0.5 + 4.2 * a.sin()), -3.2 + 6.6 * (1.0 - a.cos()) * 0.5, -1.0 - 3.6 * (a * 0.8).sin()) * u)
            })
            .collect();
        s.tube(pelvis, &ring, 9, BONE, |_| 0.95 * u);
    }
    s.blob(pelvis, hips + trunk * (Vec3::new(0.0, -3.0, 0.4) * u), Vec3::new(2.4, 0.9, 3.6) * u, trunk, 12, BONE, |d| 1.0 - 0.35 * (-d.z).max(0.0));

    // The head stands upright whatever the trunk does.
    let turn = Mat3::from_cols(right, Vec3::Z.cross(right).normalize_or(ahead), right.cross(Vec3::Z.cross(right)).normalize_or(up));
    let middle = skull + turn * (Vec3::new(0.0, 1.5, 5.3) * u);
    let face = |x: f32, y: f32, z: f32| middle + turn * (Vec3::new(x, y, z) * u);
    s.blob(head, middle, Vec3::new(4.05, 5.2, 4.7) * u, turn, 44, BONE, |d| {
        let mut r = 1.0;
        for side in [-1.0, 1.0] {
            r -= 0.46 * dent(d, Vec3::new(side * 0.40, 0.86, -0.20), 0.36);
            r += 0.10 * dent(d, Vec3::new(side * 0.62, 0.70, -0.52), 0.34);
            r -= 0.09 * dent(d, Vec3::new(side * 0.92, 0.42, 0.0), 0.5);
        }
        r -= 0.36 * dent(d, Vec3::new(0.0, 0.88, -0.56), 0.2);
        r += 0.05 * dent(d, Vec3::new(0.0, 0.95, 0.18), 0.5);
        // Narrower below, and cut off under the back of the head.
        r - 0.22 * (-d.z - 0.45).max(0.0) - 0.18 * dent(d, Vec3::new(0.0, -0.5, -0.9), 0.8)
    });
    s.blob(head, face(0.0, -0.3, 0.7), Vec3::new(3.2, 4.2, 3.3) * u, turn, 36, BRAIN, |d| {
        let folds = (d.x * 17.0 + 3.0 * (d.y * 9.0).sin()).sin() * (d.z * 15.0 + 3.0 * (d.y * 11.0 + d.x * 4.0).sin()).sin();
        1.0 + 0.045 * folds - 0.09 * (1.0 - (d.x.abs() * 9.0).min(1.0)) * d.z.max(0.0)
    });
    for side in [-1.0, 1.0] {
        s.blob(head, face(side * 1.65, 3.45, -0.75), Vec3::splat(1.0) * u, turn, 10, EYE, |_| 1.0);
    }
    // Cheekbones.
    for side in [-1.0, 1.0] {
        let bow: Vec<Vec3> = [(3.75, -0.6, -1.7), (4.1, 0.9, -1.9), (4.0, 2.4, -2.1), (3.3, 3.6, -2.3), (2.3, 4.3, -2.6)].map(|(x, y, z)| face(side * x, y, z)).to_vec();
        s.tube(head, &bow, 8, BONE, |t| u * (0.34 + 0.3 * t));
    }
    let jaw: Vec<Vec3> = (0..=24)
        .map(|k| {
            let a = (k as f32 / 24.0 - 0.5) * 2.0;
            let back = ((a.abs() - 0.62) / 0.38).max(0.0);
            face(3.35 * (a * 1.45).sin().signum() * (a * 1.45).sin().abs().powf(0.85), 5.0 * (a * 1.3).cos().max(0.0).powf(0.9) - 0.4 - 0.7 * back, -5.7 + 3.4 * back + 0.5 * a.abs())
        })
        .collect();
    s.tube(head, &jaw, 10, BONE, |t| u * (0.62 + 0.16 * (1.0 - (2.0 * t - 1.0).abs())));
    for (z, high) in [(-3.95, 0.0), (-4.75, 0.3)] {
        let row: Vec<Vec3> = (0..=84)
            .map(|k| {
                let a = (k as f32 / 84.0 - 0.5) * 2.3;
                face(2.45 * a.sin(), 4.75 * a.cos().powf(0.8) - 0.1 - high, z)
            })
            .collect();
        s.tube(head, &row, 6, TEETH, |t| u * (0.24 + 0.17 * (t * 14.0 * PI).sin().abs()));
    }

    // Shoulders, arms and legs.
    for (l, side) in [("L", -1.0), ("R", 1.0)] {
        let part = |name: &str| at(&format!("Bip01 {l} {name}"));
        let arm = part("UpperArm");
        if let Some((_, shoulder)) = arm {
            let on = part("Clavicle").map_or(chest, |c| c.0);
            let root = inside(side * 1.0, 5.4, -2.6);
            let bow = root.lerp(shoulder, 0.5) + up * 0.6 * u + ahead * 0.6 * u;
            s.tube(on, &(0..=10).map(|k| k as f32 / 10.0).map(|t| root.lerp(bow, t).lerp(bow.lerp(shoulder, t), t)).collect::<Vec<_>>(), 8, BONE, |t| u * (0.62 + 0.25 * (2.0 * t - 1.0).powi(2)));
            let blade = shoulder + trunk * (Vec3::new(-side * 4.0, -3.4, -3.6) * u);
            s.blob(on, blade, Vec3::new(3.2, 0.5, 4.8) * u, trunk * Mat3::from_rotation_z(-side * 0.35) * Mat3::from_rotation_y(side * 0.2), 14, BONE, |d| 1.0 - 0.45 * (-d.z).max(0.0) * d.x.abs());
        }
        let fore = part("Forearm").or_else(|| part("ForeArm"));
        let hand = part("Hand");
        if let (Some((n, a)), Some((_, b))) = (arm, fore) {
            s.long_bone(n, a, b, 0.82 * u);
        }
        if let (Some((n, a)), Some((_, b))) = (fore, hand) {
            let off = (b - a).cross(ahead).normalize_or(right) * 0.75 * u;
            s.long_bone(n, a + off, b + off, 0.52 * u);
            s.long_bone(n, a - off, b - off, 0.46 * u);
            if let Some((h, _)) = hand {
                fan(&mut s, h, b, (b - a).normalize_or(-up), ahead, u, 6.0);
            }
        }
        let (thigh, calf, foot) = (part("Thigh"), part("Calf"), part("Foot"));
        if let (Some((n, a)), Some((_, b))) = (thigh, calf) {
            s.long_bone(n, a, b, 1.12 * u);
            s.blob(n, a, Vec3::splat(1.75) * u, trunk, 10, BONE, |_| 1.0);
            if let Some((c, _)) = calf {
                s.blob(c, b + ahead * 2.1 * u, Vec3::new(1.3, 0.65, 1.5) * u, trunk, 9, BONE, |_| 1.0);
            }
        }
        if let (Some((n, a)), Some((_, b))) = (calf, foot) {
            s.long_bone(n, a, b, 0.95 * u);
            let off = right * side * 1.5 * u - ahead * 0.5 * u;
            s.long_bone(n, a + off - up * 1.5 * u, b + off, 0.42 * u);
            if let Some((f, _)) = foot {
                fan(&mut s, f, b - up * 1.5 * u, part("Toe0").map_or(ahead, |t| (t.1 - b).normalize_or(ahead)), right, u, 8.0);
                s.blob(f, b - ahead * 1.8 * u - up * 2.0 * u, Vec3::new(1.4, 2.0, 1.4) * u, trunk, 9, BONE, |_| 1.0);
            }
        }
    }
    s.finish(&rest)
}

/// A hand's or a foot's bones: five rays from the wrist.
fn fan(s: &mut Shapes, node: usize, from: Vec3, way: Vec3, across: Vec3, u: f32, long: f32) {
    let across = (across - way * across.dot(way)).normalize_or(way.any_orthonormal_vector());
    for k in 0..5 {
        let x = k as f32 - 2.0;
        let a = from + across * x * 0.55 * u + way * 0.8 * u;
        s.long_bone(node, a, a + (way + across * x * 0.13).normalize() * long * (1.0 - 0.06 * x.abs()) * u, 0.36 * u);
    }
}

/// A mesh of its own in its own frame.
fn alone(make: impl FnOnce(&mut Shapes)) -> Mesh {
    let mut s = Shapes::default();
    make(&mut s);
    s.finish(&[Affine::IDENTITY]).remove(0).mesh
}

/// A round of radius 1, its point at the origin, flying along +Z.
pub fn round() -> Mesh {
    alone(|s| {
        let path: Vec<Vec3> = (0..=16).map(|k| Vec3::Z * (k as f32 / 16.0 * 5.2 - 5.2)).collect();
        s.tube(0, &path, 18, [0.62, 0.36, 0.16, 1.0], |t| if t < 0.5 { 0.9 + 0.2 * t.min(0.5) } else { (1.0 - ((t - 0.5) * 1.96).powi(2)).max(0.0).sqrt() });
    })
}

/// A chip of bone about 1 across.
pub fn splinter() -> Mesh {
    alone(|s| s.blob(0, Vec3::ZERO, Vec3::new(0.5, 0.35, 0.6), Mat3::IDENTITY, 3, [0.80, 0.72, 0.58, 1.0], |d| 1.0 + 0.5 * (d.x * 7.0 + d.y * 5.0 + d.z * 3.0).sin()))
}

/// A drop of blood of radius 1.
pub fn drop() -> Mesh {
    alone(|s| s.blob(0, Vec3::ZERO, Vec3::ONE, Mat3::IDENTITY, 6, [0.36, 0.01, 0.01, 0.5], |_| 1.0))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A person's skeleton in game axes, made up.
    pub(crate) fn person() -> PreparedSkeleton {
        let mut nodes: Vec<(String, Option<usize>, Vec3)> = [
            ("Bip01", None, Vec3::ZERO),
            ("Bip01 Pelvis", Some(0), Vec3::new(0.0, 0.0, 68.0)),
            ("Bip01 Spine", Some(1), Vec3::new(0.0, 0.0, 7.0)),
            ("Bip01 Spine1", Some(2), Vec3::new(0.0, 0.0, 9.0)),
            ("Bip01 Spine2", Some(3), Vec3::new(0.0, 0.0, 9.0)),
            ("Bip01 Neck", Some(4), Vec3::new(0.0, -0.5, 15.0)),
            ("Bip01 Head", Some(5), Vec3::new(0.0, 1.0, 6.0)),
        ]
        .into_iter()
        .map(|(n, p, v)| (n.to_string(), p, v))
        .collect();
        for (l, s) in [("L", -1.0), ("R", 1.0)] {
            let first = nodes.len();
            for (n, p, v) in [
                ("Clavicle", 4, Vec3::new(s * 2.0, 0.0, 11.0)),
                ("UpperArm", first, Vec3::new(s * 9.5, -0.5, -0.5)),
                ("Forearm", first + 1, Vec3::new(s * 5.0, 0.0, -18.0)),
                ("Hand", first + 2, Vec3::new(s * 4.0, 1.5, -16.0)),
                ("Thigh", 1, Vec3::new(s * 6.0, 0.0, -2.0)),
                ("Calf", first + 4, Vec3::new(s * 0.5, 0.0, -30.0)),
                ("Foot", first + 5, Vec3::new(0.0, -1.0, -30.0)),
            ] {
                nodes.push((format!("Bip01 {l} {n}"), Some(p), v));
            }
        }
        PreparedSkeleton {
            names: nodes.iter().map(|n| Some(n.0.clone())).collect(),
            parents: nodes.iter().map(|n| n.1).collect(),
            locals: nodes.iter().map(|n| Transform::from_translation(n.2)).collect(),
            by_name: nodes.iter().enumerate().map(|(i, n)| (n.0.clone(), i)).collect(),
            ..default()
        }
    }

    fn points(p: &Piece, rest: &[Affine]) -> Vec<Vec3> {
        let v = p.mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        v.iter().map(|v| rest[p.node].transform_point3(Vec3::from_array(*v))).collect()
    }

    #[test]
    fn every_part_of_a_person_has_its_bones_and_they_lie_in_the_body() {
        let skel = person();
        let rest = rest(&skel);
        let pieces = build(&skel);
        let on = |n: &str| pieces.iter().find(|p| p.node == skel.by_name[n]).unwrap_or_else(|| panic!("nothing on {n}"));
        for n in ["Bip01 Head", "Bip01 Spine2", "Bip01 Spine", "Bip01 Pelvis", "Bip01 L UpperArm", "Bip01 R Forearm", "Bip01 L Thigh", "Bip01 R Calf", "Bip01 R Foot", "Bip01 L Hand"] {
            assert!(!on(n).splinters.is_empty(), "{n}");
        }
        let mut triangles = 0;
        for p in &pieces {
            triangles += p.mesh.indices().unwrap().len() / 3;
            for v in points(p, &rest) {
                assert!(v.is_finite() && v.x.abs() < 24.0 && v.y.abs() < 14.0 && (-6.0..127.0).contains(&v.z), "{v:?} on {:?}", skel.names[p.node]);
            }
        }
        assert!((20_000..90_000).contains(&triangles), "{triangles}");
        // The skull is a head's size, over the neck.
        let head = points(on("Bip01 Head"), &rest);
        let (low, high) = head.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v.z), b.max(v.z)));
        assert!(high - low > 9.0 && high - low < 15.0, "{low} to {high}");
        let wide = head.iter().fold(0.0f32, |a, v| a.max(v.x.abs()));
        assert!((3.5..5.0).contains(&wide), "{wide}");
    }

    /// What is seen from outside is a shape's front: the shader draws the inside of a bone as
    /// broken.
    #[test]
    fn a_ball_and_a_tube_face_outward() {
        for mesh in [drop(), splinter(), round()] {
            let v = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let middle = v.iter().map(|p| Vec3::from_array(*p)).sum::<Vec3>() / v.len() as f32;
            let index: Vec<usize> = mesh.indices().unwrap().iter().collect();
            let out = index.as_chunks::<3>().0.iter().map(|t| [t[0], t[1], t[2]].map(|i| Vec3::from_array(v[i]) - middle)).map(|[a, b, c]| a.dot((b - a).cross(c - a))).sum::<f32>();
            assert!(out > 0.0, "{out}");
        }
    }

    #[test]
    fn a_bigger_skeleton_has_bigger_bones_and_a_radroach_none() {
        let small = person();
        let mut big = person();
        for t in &mut big.locals {
            t.translation *= 1.5;
        }
        let size = |s: &PreparedSkeleton| {
            let rest = rest(s);
            build(s).iter().flat_map(|p| points(p, &rest)).fold(0.0f32, |a, v| a.max(v.z))
        };
        assert!((size(&big) / size(&small) - 1.5).abs() < 0.02);
        let bug = PreparedSkeleton { names: vec![Some("Bip01".into())], parents: vec![None], locals: vec![Transform::IDENTITY], ..default() };
        assert!(build(&bug).is_empty());
    }
}
