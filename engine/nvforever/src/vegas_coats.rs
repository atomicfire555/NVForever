//! Vegas Shaders' coats (UNOFFICIAL port of core/ClothWalk.h, ClothWeights.h and the worn half of
//! ClothWind.cpp; `[Shaders.Cloth]`; docs/design/vegas-shaders.md "Coats"): the skirt of a duster
//! or a robe hangs from the hips instead of riding the legs like trousers. It trails as its wearer
//! walks, the knees push it, the wind takes it, and it swings and settles.
//!
//! Theirs moves the points in the vertex shader. Here the garment gets a ring of bones round the
//! hips, one for each side of its hem, and its loose points are weighted to them ([`fit`]); the
//! engine skins it like any other shape, with its shadow and its motion. [`sway`] swings the bones
//! ([`Hem::step`], ClothWalk.h's hem). And sleeves are drawn in under the Pip-Boy
//! ([`under_pipboy`], PipboyFit.hlsl), once, as the player's body is built.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::render::globals::VegasFrame;
use nvf_assets::actor::{mesh_indices_u32, skin_weights, LimbShape, PartUse};
use nvf_assets::vegas_values::P;

/// The bones round the hem.
const RING: usize = 12;
/// How far the wearer may be, game units.
const FAR: f32 = 5000.0;
/// A leg's thickness at the thigh, the knee and the ankle, game units.
const LEG: [f32; 3] = [7.6, 5.4, 4.6];

const PELVIS: &str = "Bip01 Pelvis";
const LEGS: [[&str; 3]; 2] = [["Bip01 L Thigh", "Bip01 L Calf", "Bip01 L Foot"], ["Bip01 R Thigh", "Bip01 R Calf", "Bip01 R Foot"]];

/// Whether a garment by its texture is one that hangs: `Some(true)` by name, `None` for its shape to
/// say ([`P::CoatAuto`]), `Some(false)` never.
pub fn hangs(texture: &str) -> Option<bool> {
    let t = texture.replace('\\', "/").to_ascii_lowercase();
    let has = |list: &str| nvf_assets::vegas_values::text("Cloth.Main", list).split(',').map(str::trim).any(|k| !k.is_empty() && t.contains(k));
    let file = t.rsplit('/').next().unwrap_or(&t);
    if has("ForceOff") || has("Exclude") || nvf_assets::vegas_values::text("Cloth.Main", "ExcludeParts").split(',').map(str::trim).any(|k| !k.is_empty() && file.contains(k)) {
        return Some(false);
    }
    has("Keywords").then_some(true)
}

/// One side of the hem as the garment was made: what it hangs from and where it ends.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Side {
    from: Vec3,
    to: Vec3,
}

/// A garment with its ring.
pub struct Fitted {
    pub mesh: Mesh,
    ring: [Side; RING],
}

/// Weights a garment's hanging part to a ring of bones that come after its own. `share`: the least
/// part of it (percent) that must hang.
pub fn fit(mesh: &Mesh, bones: &[String], binds: &[Mat4], share: f32) -> Option<Fitted> {
    let find = |name: &str| bones.iter().position(|b| b.eq_ignore_ascii_case(name));
    let place = |name: &str| find(name).and_then(|i| binds.get(i)).map(|m| m.inverse().w_axis.truncate());
    let _ = find(PELVIS)?;
    let legs: Vec<[Vec3; 3]> = LEGS
        .iter()
        .filter_map(|l| {
            let (thigh, calf) = (place(l[0])?, place(l[1])?);
            Some([thigh, calf, place(l[2]).unwrap_or(calf + (calf - thigh))])
        })
        .collect();
    let [left, right] = legs.as_slice() else { return None };
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    let (joints, weights) = skin_weights(mesh)?;
    let hip = left[0].z.max(right[0].z);
    let axis = (left[0] + right[0]).truncate() * 0.5;
    let arm: Vec<bool> = bones.iter().map(|b| {
        let b = b.to_ascii_lowercase();
        ["arm", "fore", "hand", "finger", "thumb", "clavicle"].iter().any(|k| b.contains(k))
    }).collect();
    // How far off the legs each point stands.
    let (gap, fade) = (P::CoatGap.v(), P::CoatFade.v().max(0.1));
    // Or by height alone (`UseSkeleton` off; `SkinMask`): over the feet, or of the garment's own.
    let bones_say = P::CoatBones.on();
    let (from, over) = if P::CoatMask.v() > 1.5 {
        let (low, high) = at.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[2]), h.max(p[2])));
        let tall = (high - low).max(1.0);
        (high - P::CoatPin.v() * tall, (1.0 - P::CoatPin.v()) * tall)
    } else {
        (P::CoatTop.v(), if P::CoatTop.v() > P::CoatLow.v() { P::CoatTop.v() - P::CoatLow.v() } else { 1.0 })
    };
    let still = if P::CoatMask.v() > 1.5 { -1.0e6 } else { P::CoatLegs.v() };
    let loose_at = |i: usize| -> f32 {
        let p = Vec3::from(at[i]);
        if bones_say && p.z >= hip + 2.0 {
            return 0.0;
        }
        let held: f32 = (0..4).filter(|&c| arm.get(joints[i][c] as usize).copied().unwrap_or(false)).map(|c| weights[i][c]).sum();
        if held > 0.3 {
            return 0.0;
        }
        if !bones_say {
            return ((from - p.z) / over).clamp(0.0, 1.0) * ((p.z - still) / 10.0).clamp(0.0, 1.0);
        }
        let off = legs.iter().flat_map(|l| [(l[0], l[1], LEG[0], LEG[1]), (l[1], l[2], LEG[1], LEG[2])]).map(|(a, b, ra, rb)| {
            let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-4)).clamp(0.0, 1.0);
            (p - a.lerp(b, t)).length() - (ra + (rb - ra) * t)
        }).fold(f32::MAX, f32::min);
        ((off - gap) / fade).clamp(0.0, 1.0)
    };
    let mut loose: Vec<f32> = (0..at.len()).map(loose_at).collect();
    // The two sides of a seam and a coat's shell and lining move as one: the looser wins near by.
    let cell = |p: Vec3, size: f32| (p / size).round().as_ivec3();
    let mut near: HashMap<IVec3, f32> = HashMap::new();
    for (i, l) in loose.iter().enumerate() {
        let e = near.entry(cell(at[i].into(), 2.5)).or_default();
        *e = e.max(*l);
    }
    for (i, l) in loose.iter_mut().enumerate() {
        if *l > 0.0 {
            *l = near[&cell(at[i].into(), 2.5)];
        }
    }
    // Evened out over the cloth, seams closed.
    let index = mesh_indices_u32(mesh);
    let mut same: HashMap<IVec3, u32> = HashMap::new();
    let one: Vec<usize> = (0..at.len()).map(|i| *same.entry(cell(at[i].into(), 0.02)).or_insert(i as u32) as usize).collect();
    for _ in 0..3 {
        let (mut sum, mut many) = (loose.clone(), vec![1.0f32; at.len()]);
        for t in index.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| one.get(i as usize).copied().unwrap_or(0));
            for (x, y) in [(a, b), (b, c), (c, a)] {
                sum[x] += loose[y];
                sum[y] += loose[x];
                many[x] += 1.0;
                many[y] += 1.0;
            }
        }
        for i in 0..at.len() {
            loose[i] = sum[one[i]] / many[one[i]];
        }
    }
    // (What lies over the hips stays the body's whatever hangs next to it.)
    if bones_say {
        for (l, p) in loose.iter_mut().zip(at) {
            if p[2] >= hip + 2.0 {
                *l = 0.0;
            }
        }
    }
    let low = (0..at.len()).filter(|&i| loose[i] > 0.4).map(|i| at[i][2]).fold(f32::MAX, f32::min);
    // It must reach well under the hips, and enough of it must hang.
    if low > hip - 14.0 {
        return None;
    }
    let area = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| Vec3::from(at[i as usize]));
        (b - a).cross(c - a).length()
    };
    let (mut whole, mut hanging) = (0.0, 0.0);
    for t in index.as_chunks::<3>().0 {
        let a = area(t);
        whole += a;
        if t.iter().all(|&i| loose[i as usize] > 0.5) {
            hanging += a;
        }
    }
    if hanging <= whole * share / 100.0 {
        return None;
    }
    // The hem, side by side: the lowest loose points there.
    let around = |p: Vec3| (p.truncate() - axis).to_angle().rem_euclid(TAU) / TAU * RING as f32;
    let mut sides: [Option<(f32, f32)>; RING] = [None; RING];
    for (k, side) in sides.iter_mut().enumerate() {
        let mut here: Vec<(f32, f32)> = (0..at.len()).filter(|&i| {
            let d = (around(at[i].into()) - k as f32).rem_euclid(RING as f32);
            loose[i] > 0.4 && d.min(RING as f32 - d) < 0.75
        }).map(|i| (at[i][2], (Vec2::new(at[i][0], at[i][1]) - axis).length())).collect();
        if here.len() < 2 {
            continue;
        }
        here.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = (here.len() / 6).max(1);
        *side = Some((here[..n].iter().map(|h| h.0).sum::<f32>() / n as f32, here[..n].iter().map(|h| h.1).sum::<f32>() / n as f32));
    }
    let ring = std::array::from_fn(|k| {
        // An open front takes its neighbours' hem.
        let (z, r) = (0..RING / 2 + 1).find_map(|d| sides[(k + d) % RING].or(sides[(k + RING - d) % RING])).unwrap_or((low, 12.0));
        let way = Vec2::from_angle(k as f32 / RING as f32 * TAU);
        Side { from: (axis + way * r * 0.5).extend(hip), to: (axis + way * r).extend(z.min(hip - 8.0)) }
    });
    let mut out = mesh.clone();
    let first = bones.len() as u16;
    let (mut new_joints, mut new_weights) = (joints.to_vec(), weights.to_vec());
    for i in 0..at.len() {
        let l = loose[i];
        if l < 0.01 {
            continue;
        }
        let u = around(at[i].into());
        let (k, f) = (u as usize % RING, u.fract());
        // Its own two strongest bones keep the rest.
        let mut own: Vec<(u16, f32)> = (0..4).map(|c| (joints[i][c], weights[i][c])).collect();
        own.sort_by(|a, b| b.1.total_cmp(&a.1));
        let left = (own[0].1 + own[1].1).max(1e-4);
        new_joints[i] = [first + k as u16, first + ((k + 1) % RING) as u16, own[0].0, own[1].0];
        new_weights[i] = [l * (1.0 - f), l * f, (1.0 - l) * own[0].1 / left, (1.0 - l) * own[1].1 / left];
    }
    out.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(new_joints));
    out.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, new_weights);
    let _ = out.generate_skinned_mesh_bounds();
    Some(Fitted { mesh: out, ring })
}

/// A leg now: the thigh, the knee and the ankle.
type Leg = [Vec3; 3];

/// The hem's points as they swing.
#[derive(Clone, Copy, Debug, Default)]
struct Hem {
    at: [Vec3; RING],
    speed: [Vec3; RING],
    rest: Option<[Vec3; RING]>,
    /// The old way (`WalkSim` off): one offset for the whole hem, and how far has been walked.
    trail: Vec3,
    trail_speed: Vec3,
    walked: f32,
    /// Its lag behind a turn (`TurnLag`): the way it faced, how fast that turns, the lag and its speed.
    faced: Option<f32>,
    turning: f32,
    turn: f32,
    turn_speed: f32,
}

impl Hem {
    /// One frame. `from` and `rest`: what each side hangs from and where it would hang; `legs`: where
    /// they are; `sits`: how much the thighs are raised. Returns where the points are.
    fn step(&mut self, from: &[Vec3; RING], rest: &[Vec3; RING], legs: &[Leg], sits: f32, dt: f32) -> [Vec3; RING] {
        let before = self.rest.replace(*rest);
        let jumped = before.is_none_or(|b| b[0].distance(rest[0]) > 120.0);
        if jumped || dt <= 0.0 {
            if jumped {
                (self.at, self.speed) = (*rest, [Vec3::ZERO; RING]);
            }
            return self.at;
        }
        let before = before.unwrap_or(*rest);
        let steps = (dt * 120.0).ceil().clamp(1.0, 12.0);
        let h = dt / steps;
        let pull = TAU * P::CoatWalkSpring.v();
        let hold = 2.0 * P::CoatWalkDamp.v() * pull;
        let air = P::CoatWalkDrag.v();
        let cap = P::CoatCap.v().max(1.0);
        let margin = P::CoatMargin.v();
        let most = (P::CoatAngle.v() + 75.0 * sits).to_radians();
        for s in 1..=steps as usize {
            let t = s as f32 / steps;
            for k in 0..RING {
                let spot = before[k].lerp(rest[k], t);
                let carried = (rest[k] - before[k]) / dt;
                let (p, v) = (self.at[k], self.speed[k]);
                // The air's hold stops growing past a brisk walk.
                let fast = v.length();
                let blown = if fast > 1e-3 { v * ((fast / cap).tanh() * cap / fast) } else { v };
                let held = (v - carried) * (1.0 - air.min(1.0)) + blown * air;
                let v = v + ((spot - p) * pull * pull - held * hold) * h;
                let mut p = p + v * h;
                // Kept off the legs; the knee pushes the cloth over it too.
                for l in legs {
                    for (a, b, ra, rb) in [(l[0], l[1], LEG[0], LEG[1]), (l[1], l[2], LEG[1], LEG[2])] {
                        let along = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-4)).clamp(0.0, 1.0);
                        let near = a.lerp(b, along);
                        let least = ra + (rb - ra) * along + margin;
                        let d = p - near;
                        if d.length() < least {
                            // Out, and never through to the other side.
                            let out = d.with_y(0.0).normalize_or((spot - from[k]).with_y(0.0).normalize_or(Vec3::X));
                            p = near + (d.normalize_or(out) + out * 0.5).normalize_or(out) * least;
                        }
                    }
                    let (hang, knee) = (p - from[k], l[1]);
                    let along = ((knee - from[k]).dot(hang) / hang.length_squared().max(1e-4)).clamp(0.0, 1.0);
                    let off = knee - (from[k] + hang * along);
                    let side = (spot - from[k]).with_y(0.0).normalize_or_zero();
                    let least = LEG[1] + margin;
                    if along > 0.2 && off.length() < least && side.dot((knee - from[k]).with_y(0.0)) > 0.0 {
                        p += side * ((least - off.length()) / along).min(12.0);
                    }
                }
                // No farther off straight than so, and no longer than the cloth is.
                let (long, now) = ((spot - from[k]).length(), p - from[k]);
                let straight = (spot - from[k]).normalize_or(Vec3::NEG_Y);
                let mut way = now.normalize_or(straight);
                let turned = straight.angle_between(way);
                if turned > most {
                    way = Quat::from_rotation_arc(straight, way).slerp(Quat::IDENTITY, 1.0 - most / turned) * straight;
                }
                let kept = from[k] + way * long;
                self.speed[k] = (v + (kept - (self.at[k] + v * h)) / h * 0.35).clamp_length_max(600.0);
                self.at[k] = kept;
            }
        }
        let mut moved: [Vec3; RING] = std::array::from_fn(|k| self.at[k] - rest[k]);
        // One piece of cloth: its lean and its turn stay, sharp folds go.
        let even = P::CoatSmooth.v();
        if even > 0.0 {
            let turn = |k: usize| Vec2::from_angle(k as f32 / RING as f32 * TAU);
            let mean = moved.iter().sum::<Vec3>() / RING as f32;
            let (mut c, mut s) = (Vec3::ZERO, Vec3::ZERO);
            for (k, m) in moved.iter().enumerate() {
                c += *m * turn(k).x * 2.0 / RING as f32;
                s += *m * turn(k).y * 2.0 / RING as f32;
            }
            for (k, m) in moved.iter_mut().enumerate() {
                let waves = c * turn(k).x + s * turn(k).y;
                let rest_of = *m - mean - waves;
                *m = m.lerp(mean + waves * 0.75 + rest_of * 0.3, even);
            }
        }
        let limit = (P::CoatSwing.v() + 40.0 * sits).max(0.1);
        std::array::from_fn(|k| {
            let m = moved[k];
            let l = m.length();
            rest[k] + if l > 1e-3 { m * ((l / limit).tanh() * limit / l) } else { m }
        })
    }

    /// The old way: the whole hem trails behind (`MotionDrag`...), and swishes with the steps.
    fn trails(&mut self, rest: &[Vec3; RING], right: Vec3, dt: f32) -> [Vec3; RING] {
        let before = self.rest.replace(*rest);
        let speed = before.filter(|b| b[0].distance(rest[0]) < 120.0 && dt > 1e-4).map_or(Vec3::ZERO, |b| (rest.iter().sum::<Vec3>() - b.iter().sum::<Vec3>()) / (RING as f32 * dt)).with_y(0.0);
        let most = P::CoatMost.v().max(0.1);
        let want = speed.length() * P::CoatDrag.v();
        let want = -speed.normalize_or_zero() * (want / most).tanh() * most;
        let pull = TAU * P::CoatSpring.v();
        self.trail_speed += ((want - self.trail) * pull * pull - self.trail_speed * 2.0 * P::CoatDamp.v() * pull) * dt;
        self.trail = (self.trail + self.trail_speed * dt).clamp_length_max(most * 1.5);
        self.walked = (self.walked + speed.length() * dt) % P::CoatStep.v().max(1.0);
        let swish = right * ((self.walked / P::CoatStep.v().max(1.0) * TAU).sin() * P::CoatStride.v() * (speed.length() / 350.0).min(1.0));
        let faces = (-right.z).atan2(right.x);
        let turned = self.faced.replace(faces).map_or(0.0, |f| (faces - f + PI).rem_euclid(TAU) - PI);
        self.turning += (turned / dt.max(1e-3) - self.turning) * (dt * 12.0).min(1.0);
        let want = (-self.turning * P::CoatTurn.v()).clamp(-0.5, 0.5);
        self.turn_speed += ((want - self.turn) * pull * pull - self.turn_speed * 2.0 * P::CoatDamp.v() * pull) * dt;
        self.turn = (self.turn + self.turn_speed * dt).clamp(-0.6, 0.6);
        let middle = rest.iter().sum::<Vec3>() / RING as f32;
        let lag = Quat::from_rotation_y(self.turn);
        rest.map(|r| middle + lag * (r - middle) + self.trail + swish)
    }
}

/// A worn coat: its ring as made, the bones that swing it, and what they hang from.
#[derive(Component)]
struct Coat {
    ring: [Side; RING],
    bones: [Entity; RING],
    pelvis: (Entity, Mat4),
    legs: [[Option<Entity>; 3]; 2],
    hem: Hem,
}

/// What a garment's points came to: `None` for one that does not hang.
type Known = Option<(Handle<Mesh>, Arc<Mesh>, Handle<SkinnedMeshInverseBindposes>, [Side; RING])>;

#[allow(clippy::type_complexity)]
fn dress(
    mut commands: Commands,
    mut worn: Query<(Entity, &mut LimbShape, &mut Mesh3d, &mut SkinnedMesh), (Added<LimbShape>, Without<Coat>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut known: Local<HashMap<usize, (Arc<Mesh>, Known)>>,
) {
    if !P::ClothOn.on() || !P::CoatWalk.on() && P::CoatDrag.v() <= 0.0 {
        return;
    }
    for (e, mut shape, mut mesh, mut skin) in &mut worn {
        if shape.cap || shape.bones.len() + RING > 255 {
            continue;
        }
        let share = match hangs(shape.texture.as_deref().unwrap_or_default()) {
            Some(false) => continue,
            Some(true) => 0.5,
            None if P::CoatAuto.on() => P::CoatShare.v(),
            None => continue,
        };
        if known.len() > 400 {
            known.clear();
        }
        let key = Arc::as_ptr(&shape.cpu) as usize;
        let made = &known
            .entry(key)
            .or_insert_with(|| {
                let made = binds.get(&skin.inverse_bindposes).map(|b| b.to_vec()).and_then(|own| {
                    let f = fit(&shape.cpu, &shape.bones, &own, share)?;
                    let all: Vec<Mat4> = own.into_iter().chain(f.ring.iter().map(|s| Mat4::from_translation(-s.from))).collect();
                    let cpu = Arc::new(f.mesh);
                    Some((meshes.add((*cpu).clone()), cpu, binds.add(SkinnedMeshInverseBindposes::from(all)), f.ring))
                });
                if let Some(t) = shape.texture.as_deref().filter(|_| made.is_some()) {
                    info!("Vegas Shaders' cloth: a coat hangs free ({t})");
                }
                (shape.cpu.clone(), made)
            })
            .1;
        let Some((drawn, cpu, all, ring)) = made else { continue };
        let joint = |name: &str| shape.bones.iter().position(|b| b.eq_ignore_ascii_case(name)).and_then(|i| skin.joints.get(i).copied().map(|j| (i, j)));
        let Some((i, pelvis)) = joint(PELVIS) else { continue };
        let Some(inverse) = binds.get(&skin.inverse_bindposes).and_then(|b| b.get(i).copied()) else { continue };
        let legs = LEGS.map(|l| l.map(|n| joint(n).map(|j| j.1)));
        let bones = std::array::from_fn(|_| commands.spawn((Transform::IDENTITY, ChildOf(e))).id());
        mesh.0 = drawn.clone();
        skin.inverse_bindposes = all.clone();
        skin.joints.extend(bones);
        // What takes the body apart reads these (dismember.rs): the ring goes with it.
        shape.cpu = cpu.clone();
        shape.bones.extend((0..RING).map(|k| format!("Vegas coat {k}")));
        shape.binds = Some(all.clone());
        commands.entity(e).insert(Coat { ring: *ring, bones, pelvis: (pelvis, inverse), legs, hem: Hem::default() });
    }
}

#[allow(clippy::type_complexity)]
fn sway(
    time: Res<Time<Virtual>>,
    eye: Query<Entity, With<nvf_play::PlayerCamera>>,
    sky: Option<Res<crate::sky::SkyState>>,
    frame: Res<VegasFrame>,
    mut coats: Query<&mut Coat>,
    mut globals: ParamSet<(Query<&GlobalTransform>, Query<&mut GlobalTransform>)>,
) {
    let dt = time.delta_secs().min(0.1);
    let from = eye.iter().next().and_then(|e| globals.p0().get(e).ok().map(GlobalTransform::translation));
    let indoors = sky.as_deref().is_some_and(|s| s.interior.is_some());
    let mut put: Vec<(Entity, GlobalTransform)> = Vec::new();
    for mut coat in &mut coats {
        let all = globals.p0();
        let Ok(hips) = all.get(coat.pelvis.0) else { continue };
        if from.is_some_and(|f| f.distance(hips.translation()) > FAR) {
            continue;
        }
        let place = hips.to_matrix() * coat.pelvis.1;
        let hung = coat.ring.map(|s| place.transform_point3(s.from));
        let rest = coat.ring.map(|s| place.transform_point3(s.to));
        let legs: Vec<Leg> = coat.legs.iter().filter_map(|l| {
            let p = |e: Option<Entity>| e.and_then(|e| all.get(e).ok()).map(|g| g.translation());
            let (a, b) = (p(l[0])?, p(l[1])?);
            Some([a, b, p(l[2]).unwrap_or(b + (b - a))])
        }).collect();
        // Raised thighs: it sits or crouches, and the coat lies over them.
        let sits = legs.iter().map(|l| ((l[1] - l[0]).normalize_or(Vec3::NEG_Y).y + 0.75).clamp(0.0, 1.0)).fold(0.0, f32::max).min(1.0) / 0.6;
        let hem = if P::CoatWalk.on() && (!indoors || P::CoatRooms.on()) {
            coat.hem.step(&hung, &rest, &legs, sits.clamp(0.0, 1.0), dt)
        } else if !indoors || P::CoatRooms.on() {
            let right = place.transform_vector3(Vec3::X).normalize_or(Vec3::X);
            coat.hem.trails(&rest, right, dt)
        } else {
            rest
        };
        let share = if P::CoatWalk.on() { P::CoatHang.v() } else { 1.0 };
        // The weather's wind, or the rooms' own breath (vegas_cloth.rs).
        let wind = Vec3::new(frame.more[0].x, 0.0, frame.more[0].y) * frame.more[0].z * 0.7;
        let wave = |k: usize| {
            let at = rest[k].dot(Vec3::new(frame.more[0].x, 0.0, frame.more[0].y)) * frame.more[0].w - frame.more[1].x;
            0.55 + 0.45 * (at * TAU).sin() + frame.more[2].y * 0.4 * ((frame.more[1].z + k as f32 * 0.37) * TAU).sin()
        };
        for k in 0..RING {
            let straight = rest[k] - hung[k];
            let now = rest[k].lerp(hem[k], share) + wind * wave(k) - hung[k];
            let swing = Quat::from_rotation_arc(straight.normalize_or(Vec3::NEG_Y), now.normalize_or(Vec3::NEG_Y));
            let mut m = Mat4::from_quat(swing) * Mat4::from_mat3(Mat3::from_mat4(place));
            m.w_axis = hung[k].extend(1.0);
            put.push((coat.bones[k], GlobalTransform::from(m)));
        }
    }
    let mut all = globals.p1();
    for (e, g) in put {
        if let Ok(mut to) = all.get_mut(e) {
            *to = g;
        }
    }
}

/// Draws a sleeve in under the Pip-Boy (PipboyFit.hlsl): what of the left forearm lies outside the
/// casing's inside is eased within it. `bind`: the inverse bind pose of `Bip01 L ForeTwist`.
fn squeeze(mesh: &mut Mesh, bones: &[String], bind: Mat4) -> bool {
    let arm: Vec<bool> = bones.iter().map(|b| ["Bip01 L ForeTwist", "Bip01 L Forearm", "Bip01 L Hand"].iter().any(|n| b.eq_ignore_ascii_case(n))).collect();
    let Some((joints, weights)) = skin_weights(mesh).map(|(j, w)| (j.to_vec(), w.to_vec())) else { return false };
    let back = bind.inverse();
    let axis = P::FitAxis.v() as usize % 3;
    let (start, end, fall) = (P::FitFrom.v(), P::FitTo.v(), P::FitFall.v().max(1e-4));
    let (knee, mid, wide) = (P::FitKnee.v().clamp(0.0, 0.99), Vec2::new(P::FitMidY.v(), P::FitMidZ.v()), Vec2::new(P::FitWideY.v(), P::FitWideZ.v()));
    let smooth = |a: f32, b: f32, v: f32| {
        let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) else { return false };
    let mut any = false;
    for (i, p) in at.iter_mut().enumerate() {
        let on_arm: f32 = (0..4).filter(|&c| arm.get(joints[i][c] as usize).copied().unwrap_or(false)).map(|c| weights[i][c]).sum();
        if on_arm <= 0.0 {
            continue;
        }
        let local = bind.transform_point3(Vec3::from(*p));
        // Along the forearm, and across it.
        let along = local[axis];
        let across = Vec2::new(local[(axis + 1) % 3], local[(axis + 2) % 3]) - mid;
        let inside = wide * (1.0 + (P::FitWrist.v() - 1.0) * smooth(end - 4.0, end, along));
        let e = (across / inside).length().max(1e-5);
        if e <= knee {
            continue;
        }
        // Past the knee it comes ever nearer to the casing and never through it.
        let to = knee + (1.0 - knee) * ((e - knee) / (1.0 - knee).max(1e-4)).tanh();
        let much = P::FitMuch.v() * smooth(start - fall, start, along) * (1.0 - smooth(end, end + fall, along)) * on_arm.clamp(0.0, 1.0);
        let d = across * (to / e - 1.0) * much;
        if d.length() < 1e-3 {
            continue;
        }
        let mut moved = local;
        moved[(axis + 1) % 3] += d.x;
        moved[(axis + 2) % 3] += d.y;
        *p = back.transform_point3(moved).into();
        any = true;
    }
    any
}

/// The player's sleeves as drawn, fitted under the Pip-Boy (`[Shaders.PipboyFit]`): before the body
/// is spawned (player_body.rs `build_rig`).
pub fn under_pipboy(uses: &mut [PartUse], first_person: bool, power_armor: bool, meshes: &mut Assets<Mesh>, binds: &Assets<SkinnedMeshInverseBindposes>) {
    if !nvf_assets::vegas_materials::enabled() || !P::FitOn.on() || P::FitMuch.v() <= 0.0 || (!first_person && !P::FitThird.on()) || (power_armor && !P::FitPower.on()) {
        return;
    }
    let left_out: Vec<String> = nvf_assets::vegas_values::text("PipboyFit.Main", "Exclude").split(',').map(|k| k.trim().to_ascii_lowercase()).filter(|k| !k.is_empty()).collect();
    for u in uses {
        for si in 0..u.part.shapes.len() {
            let s = &u.part.shapes[si];
            let name = s.name.as_deref().unwrap_or_default().to_ascii_lowercase();
            if s.cap || u.hidden_indices.contains(&si) || left_out.iter().any(|k| name.contains(k)) {
                continue;
            }
            let Some((b, bones)) = &s.skin else { continue };
            let Some(bind) = bones.iter().position(|b| b.eq_ignore_ascii_case("Bip01 L ForeTwist")).and_then(|i| binds.get(b)?.get(i).copied()) else { continue };
            let drawn = u.meshes.get(si).and_then(|h| h.as_ref()).and_then(|h| meshes.get(h)).unwrap_or(&s.cpu);
            let mut fitted = drawn.clone();
            if squeeze(&mut fitted, bones, bind) {
                if u.meshes.len() < u.part.shapes.len() {
                    u.meshes.resize(u.part.shapes.len(), None);
                }
                u.meshes[si] = Some(meshes.add(fitted));
            }
        }
    }
}

pub struct VegasCoatsPlugin;

impl Plugin for VegasCoatsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VegasFrame>();
        if nvf_assets::vegas_materials::enabled() {
            app.add_systems(PostUpdate, (dress, sway).chain().after(TransformSystems::Propagate));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};

    const DT: f32 = 1.0 / 60.0;

    fn bones() -> (Vec<String>, Vec<Mat4>) {
        let places = [
            (PELVIS, Vec3::new(0.0, 0.0, 68.0)),
            (LEGS[0][0], Vec3::new(-6.0, 0.0, 65.0)),
            (LEGS[0][1], Vec3::new(-6.0, 1.0, 36.0)),
            (LEGS[0][2], Vec3::new(-6.0, 0.0, 7.0)),
            (LEGS[1][0], Vec3::new(6.0, 0.0, 65.0)),
            (LEGS[1][1], Vec3::new(6.0, 1.0, 36.0)),
            (LEGS[1][2], Vec3::new(6.0, 0.0, 7.0)),
        ];
        (places.iter().map(|p| p.0.to_string()).collect(), places.iter().map(|p| Mat4::from_translation(-p.1)).collect())
    }

    /// A skirt round the hips, `wide` at the hem and down to `low`, every point on the left thigh.
    fn skirt(wide: f32, low: f32) -> Mesh {
        const N: usize = 36;
        const ROWS: usize = 12;
        let (mut at, mut index) = (Vec::new(), Vec::new());
        for r in 0..=ROWS {
            let t = r as f32 / ROWS as f32;
            for i in 0..N {
                let a = i as f32 / N as f32 * TAU;
                let w = 14.0 + (wide - 14.0) * t;
                at.push([a.cos() * w, a.sin() * w, 70.0 + (low - 70.0) * t]);
                if r > 0 {
                    let (a, b, c, d) = (((r - 1) * N + i) as u32, ((r - 1) * N + (i + 1) % N) as u32, (r * N + i) as u32, (r * N + (i + 1) % N) as u32);
                    index.extend([a, b, c, b, d, c]);
                }
            }
        }
        let n = at.len();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(vec![[1, 0, 0, 0]; n]))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1.0f32, 0.0, 0.0, 0.0]; n])
            .with_inserted_indices(Indices::U32(index))
    }

    #[test]
    fn a_skirt_hangs_and_trousers_do_not() {
        let (names, binds) = bones();
        let f = fit(&skirt(26.0, 20.0), &names, &binds, 2.0).unwrap();
        let (j, w) = skin_weights(&f.mesh).unwrap();
        // The hem is the ring's, the waist its own.
        let last = w.len() - 1;
        assert!(w[last][0] + w[last][1] > 0.9 && j[last][0] >= names.len() as u16, "{:?} {:?}", w[last], j[last]);
        assert_eq!((j[0], w[0]), ([1, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]));
        assert!(w.iter().all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 1e-3));
        for (k, s) in f.ring.iter().enumerate() {
            assert!((s.to.z - 20.0).abs() < 6.0 && s.from.z == 65.0, "{s:?}");
            assert!((s.to.truncate().to_angle().rem_euclid(TAU) - k as f32 / RING as f32 * TAU).abs() < 0.01 || k == 0);
        }
        // Tight round one leg: nothing hangs.
        let mut tight = skirt(9.0, 10.0);
        if let Some(VertexAttributeValues::Float32x3(at)) = tight.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
            for p in at {
                let a = p[1].atan2(p[0]);
                (p[0], p[1]) = (-6.0 + a.cos() * 7.0, a.sin() * 7.0);
            }
        }
        assert!(fit(&tight, &names, &binds, 2.0).is_none());
        // A short jacket neither.
        assert!(fit(&skirt(20.0, 60.0), &names, &binds, 2.0).is_none());
    }

    fn hung() -> ([Vec3; RING], [Vec3; RING]) {
        let way = |k: usize| Vec3::new((k as f32 / RING as f32 * TAU).cos(), 0.0, (k as f32 / RING as f32 * TAU).sin());
        (std::array::from_fn(|k| way(k) * 10.0 + Vec3::Y * 65.0), std::array::from_fn(|k| way(k) * 20.0 + Vec3::Y * 20.0))
    }

    #[test]
    fn a_hem_trails_and_settles() {
        let (from, rest) = hung();
        let mut hem = Hem::default();
        let legs = [[Vec3::new(-6.0, 65.0, 0.0), Vec3::new(-6.0, 36.0, 0.0), Vec3::new(-6.0, 7.0, 0.0)], [Vec3::new(6.0, 65.0, 0.0), Vec3::new(6.0, 36.0, 0.0), Vec3::new(6.0, 7.0, 0.0)]];
        let mut at = 0.0;
        let mut now = rest;
        let on = |v: [Vec3; RING], d: f32| v.map(|p| p + Vec3::X * d);
        for _ in 0..240 {
            at += 120.0 * DT;
            now = hem.step(&on(from, at), &on(rest, at), &legs.map(|l| l.map(|p| p + Vec3::X * at)), 0.0, DT);
        }
        let mean = |now: &[Vec3; RING], at: f32| (0..RING).map(|k| (now[k] - rest[k]).x - at).sum::<f32>() / RING as f32;
        let behind = mean(&now, at);
        assert!((-20.0..-1.0).contains(&behind), "{behind}");
        // At a run no more than so many units and degrees.
        for _ in 0..240 {
            at += 400.0 * DT;
            now = hem.step(&on(from, at), &on(rest, at), &legs.map(|l| l.map(|p| p + Vec3::X * at)), 0.0, DT);
        }
        assert!(now.iter().zip(rest).all(|(n, r)| (*n - r - Vec3::X * at).length() <= P::CoatSwing.v() + 0.1));
        for _ in 0..600 {
            now = hem.step(&on(from, at), &on(rest, at), &legs.map(|l| l.map(|p| p + Vec3::X * at)), 0.0, DT);
        }
        assert!(mean(&now, at).abs() < 1.0, "{}", mean(&now, at));
        assert!(now.iter().all(|p| p.is_finite()));
    }

    #[test]
    fn a_knee_pushes_the_front() {
        let (from, rest) = hung();
        let mut hem = Hem::default();
        // A leg stepping toward side 0 (east).
        let legs = [[Vec3::new(0.0, 65.0, 0.0), Vec3::new(20.0, 42.0, 0.0), Vec3::new(18.0, 12.0, 0.0)]];
        let mut now = rest;
        for _ in 0..60 {
            now = hem.step(&from, &rest, &legs, 0.0, DT);
        }
        assert!(now[0].x > rest[0].x + 2.0, "{} {}", now[0], rest[0]);
        assert!((now[RING / 2] - rest[RING / 2]).length() < 8.0);
    }

    #[test]
    fn a_sleeve_goes_in_under_the_casing() {
        let names = vec!["Bip01 L ForeTwist".to_string(), "Bip01 L UpperArm".to_string()];
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[10.0, 5.1, 0.4], [10.0, 0.6, 0.4], [30.0, 5.1, 0.4], [10.0, 5.1, 0.4]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(vec![[0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [1, 0, 0, 0]]))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1.0f32, 0.0, 0.0, 0.0]; 4]);
        assert!(squeeze(&mut m, &names, Mat4::IDENTITY));
        let Some(VertexAttributeValues::Float32x3(at)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        // 5 units off the middle goes within the casing's 2.6; what is inside, past the wrist, or
        // the upper arm's stays.
        assert!((at[0][1] - 0.1) < 2.61 && (at[0][1] - 0.1) > 2.0, "{:?}", at[0]);
        assert_eq!((at[1], at[2], at[3]), ([10.0, 0.6, 0.4], [30.0, 5.1, 0.4], [10.0, 5.1, 0.4]));
    }

    #[test]
    fn a_coat_is_told_by_its_texture() {
        assert_eq!(hangs(r"textures\armor\NCRDuster\duster.dds"), Some(true));
        assert_eq!(hangs(r"textures\armor\combatranger\outfitm.dds"), Some(true));
        assert_eq!(hangs(r"textures\armor\cloak\hat01.dds"), Some(false));
        assert_eq!(hangs(r"textures\armor\leather\outfitm.dds"), None);
    }

    #[test]
    fn nothing_swings_past_half_a_turn() {
        assert!(P::CoatAngle.get().high.to_radians() + 75.0f32.to_radians() < PI);
    }
}
