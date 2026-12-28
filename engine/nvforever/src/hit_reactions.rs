//! Draws the Hit Reactions mod's flinches and tremors (nvf-play `plugin_ports::hit_reactions`,
//! which has the settings and the rules): turns bones on top of the animation's pose through
//! `BoneOverrides`, so that only the picture moves, and jerks fresh ragdolls. Nothing runs
//! without the mod, and with it only the actors struck within the last second or two cost
//! anything.

use crate::limbs::{ActorRig, CreatureBody};
use crate::ragdoll::Corpse;
use bevy::prelude::*;
use fnv_combat::rng::SplitMix;
use nvf_assets::actor::LiveSkeleton;
use nvf_assets::bone_overrides::{BoneOverridePlugin, BoneOverrideSystems, BoneOverrides};
use nvf_play::combat::ActorHit;
use nvf_play::phys::PhysState;
use nvf_play::plugin_ports::hit_reactions::{take, HitReactions, Part, Spring, BONES};
use nvf_play::DrawOnly;
use std::collections::HashMap;

const NAME: &str = "nvforever:hit_reactions";
/// Under the code mods' own layers, which win.
const ORDER: usize = 0;
/// Seconds between a tremor's jerks [design].
const JERK_EVERY: f32 = 0.07;
/// Units a second a jerk gives for one of `fDeathTremorStrength` [design].
const JERK: f32 = 7.0;
/// The most reactions and tremors at once: the oldest go first.
const MOST: usize = 24;

pub struct HitReactionsPlugin;

impl Plugin for HitReactionsPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<BoneOverridePlugin>() {
            app.add_plugins(BoneOverridePlugin);
        }
        app.init_resource::<Flinches>()
            .add_systems(Update, (take_hits, tremble).chain().after(nvf_play::PlaySet::Activation).run_if(|c: Option<Res<HitReactions>>| c.is_some_and(|c| c.config().is_some())))
            .add_systems(PostUpdate, turn.in_set(BoneOverrideSystems::Visual));
    }
}

/// An actor flinching.
struct Flinch {
    root: Entity,
    /// Per [`BONES`]: its index in the skeleton, its far end's, and its spring.
    bones: Vec<(u32, Option<u32>, usize, Spring)>,
    /// Kicks waiting for the pose: where the hit was, which way it went, how hard.
    kicks: Vec<(Part, Vec3, f32)>,
    /// Seconds since the last hit that counted.
    since: f32,
}

struct Trembling {
    delay: f32,
    age: f32,
    seconds: f32,
    strength: f32,
    next: f32,
}

#[derive(Resource)]
struct Flinches {
    actors: HashMap<u32, Flinch>,
    dead: HashMap<u32, Trembling>,
    rng: SplitMix,
    applied: bool,
}

impl Default for Flinches {
    fn default() -> Self {
        Flinches { actors: HashMap::new(), dead: HashMap::new(), rng: SplitMix(0x4849_5452), applied: false }
    }
}

type People<'w, 's> = Query<'w, 's, (Entity, &'static ActorRig, &'static LiveSkeleton, &'static GlobalTransform), (Without<DrawOnly>, Without<CreatureBody>, Without<Corpse>)>;

fn take_hits(
    config: Res<HitReactions>,
    mut state: ResMut<Flinches>,
    mut died: MessageReader<ActorHit>,
    people: People,
    cameras: Query<&GlobalTransform, crate::fly::WorldCamera>,
    mut overrides: ResMut<BoneOverrides>,
) {
    let Some(c) = config.config() else { return };
    let state = &mut *state;
    let hits = take();
    for d in died.read().filter(|d| d.died) {
        let struck = hits.iter().any(|h| h.actor == d.form_id);
        let t = if struck { c.tremor } else { c.late_tremor };
        if !t.on || t.seconds <= 0.0 || (struck && state.rng.next_f32() >= c.tremor_chance) {
            continue;
        }
        let delay = c.tremor_delay[0] + (c.tremor_delay[1] - c.tremor_delay[0]) * state.rng.next_f32();
        if state.dead.len() < MOST {
            state.dead.insert(d.form_id, Trembling { delay, age: 0.0, seconds: t.seconds, strength: t.strength, next: 0.0 });
        }
    }
    if hits.is_empty() {
        return;
    }
    let eye = cameras.iter().next().map(GlobalTransform::translation);
    for h in hits.iter().filter(|h| !h.died) {
        if state.actors.get(&h.actor).is_some_and(|f| f.since < c.cooldown) {
            continue;
        }
        let roll = [state.rng.next_f32(), state.rng.next_f32(), state.rng.next_f32()];
        let Some(strength) = c.strength(h, roll) else { continue };
        let Some((root, _, skeleton, at)) = people.iter().find(|(_, rig, ..)| rig.reference == h.actor) else { continue };
        if eye.is_some_and(|e| nvf_play::space::to_game(e - at.translation()).iter().map(|v| v * v).sum::<f32>() > c.cull * c.cull) {
            continue;
        }
        let Some(dir) = nvf_play::space::to_bevy(h.dir).try_normalize() else { continue };
        if !state.actors.contains_key(&h.actor) {
            if state.actors.len() >= MOST {
                continue;
            }
            let bones = find_bones(skeleton);
            // Someone without a person's limbs.
            if bones.len() < BONES.len() {
                continue;
            }
            state.actors.insert(h.actor, Flinch { root, bones, kicks: Vec::new(), since: f32::MAX });
        }
        overrides.track_actor(root);
        if let Some(f) = state.actors.get_mut(&h.actor) {
            f.kicks.push((Part::of(h.location), dir, strength));
            f.since = 0.0;
        }
    }
}

fn find_bones(skeleton: &LiveSkeleton) -> Vec<(u32, Option<u32>, usize, Spring)> {
    let find = |name: &str| skeleton.bones().find(|(_, b)| b.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(name))).map(|(i, _)| i);
    BONES.iter().enumerate().filter_map(|(i, (_, _, name, end))| Some((find(name)?, find(end), i, Spring::default()))).collect()
}

/// Move the springs and turn the bones.
fn turn(time: Res<Time>, config: Option<Res<HitReactions>>, roots: Query<&GlobalTransform, (With<LiveSkeleton>, Without<Corpse>)>, mut state: ResMut<Flinches>, mut overrides: ResMut<BoneOverrides>) {
    let state = &mut *state;
    if state.applied {
        overrides.clear_mod(NAME);
        state.applied = false;
    }
    let Some(c) = config.as_deref().and_then(HitReactions::config) else {
        state.actors.clear();
        return;
    };
    let dt = time.delta_secs();
    let applied = &mut state.applied;
    state.actors.retain(|_, f| {
        // Gone, dead or drawn anew.
        let Ok(at) = roots.get(f.root) else { return false };
        f.since += dt;
        // The actor's own axes are the game's: x right, y forward, z up.
        let own = at.rotation();
        for (part, dir, strength) in std::mem::take(&mut f.kicks) {
            let dir = own.inverse() * dir;
            for (bone, end, i, spring) in &mut f.bones {
                let (of, segment, ..) = BONES[*i];
                let weight = c.weight(part, of, segment) * strength;
                let along = match *end {
                    Some(end) => overrides.world_transform(f.root, end).zip(overrides.world_transform(f.root, *bone)).and_then(|(e, b)| (own.inverse() * (e.translation - b.translation)).try_normalize()),
                    None => Some(Vec3::Z),
                };
                if let Some(along) = along {
                    spring.speed += c.kick(along, dir, weight);
                }
            }
        }
        let mut moving = f.since < c.cooldown;
        for (bone, _, i, spring) in &mut f.bones {
            spring.step(c, dt);
            if spring.still() {
                *spring = Spring::default();
                continue;
            }
            moving = true;
            let turn = own * Quat::from_scaled_axis(spring.turn.clamp_length_max(c.most(BONES[*i].1))) * own.inverse();
            if let (Some(local), Some(world)) = (overrides.local_transform(f.root, *bone), overrides.world_transform(f.root, *bone)) {
                overrides.set_local_override(NAME, ORDER, f.root, *bone, turned(local, world.rotation, turn));
                *applied = true;
            }
        }
        moving
    });
}

/// `local` turned by `turn`, a rotation in the world, where the bone's own is `world`.
fn turned(local: Transform, world: Quat, turn: Quat) -> Transform {
    let parent = (world * local.rotation.inverse()).normalize();
    Transform { rotation: (parent.inverse() * turn * parent * local.rotation).normalize(), ..local }
}

/// Jerk the ragdolls of the newly dead.
fn tremble(time: Res<Time>, phys: Option<ResMut<PhysState>>, corpses: Query<&ActorRig, (With<Corpse>, Without<CreatureBody>)>, mut state: ResMut<Flinches>) {
    let state = &mut *state;
    if state.dead.is_empty() {
        return;
    }
    let Some(mut phys) = phys else { return };
    let dt = time.delta_secs();
    let rng = &mut state.rng;
    state.dead.retain(|id, t| {
        t.age += dt;
        if t.age < t.delay {
            return true;
        }
        let gone = t.age - t.delay;
        if gone > t.seconds {
            return false;
        }
        t.next -= dt;
        if t.next > 0.0 {
            return true;
        }
        t.next = JERK_EVERY * (0.5 + rng.next_f32());
        // Once its body fell: a person's, not a creature's.
        if !phys.world.has_ragdoll(*id) || !corpses.iter().any(|r| r.reference == *id) {
            return gone < 1.0;
        }
        let parts = phys.world.ragdoll_body_centers(*id);
        let Some(middle) = phys.world.ragdoll_center(*id) else { return false };
        // One of the three parts farthest from the middle: head, hands and feet by turns.
        let mut far: Vec<([f32; 3], f32)> = parts.iter().map(|p| (*p, (0..3).map(|a| (p[a] - middle[a]).powi(2)).sum::<f32>())).collect();
        far.sort_by(|a, b| b.1.total_cmp(&a.1));
        far.truncate(5);
        if far.is_empty() {
            return false;
        }
        let (at, _) = far[(rng.next_f32() * far.len() as f32) as usize % far.len()];
        let speed = t.strength * JERK * (1.0 - gone / t.seconds);
        let mut way = || (rng.next_f32() * 2.0 - 1.0) * speed;
        let dv = [way(), way(), way().abs() * 0.5];
        phys.world.push_ragdoll(*id, at, dv);
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use nvf_assets::actor::{spawn_actor, PreparedSkeleton};
    use std::sync::Arc;

    #[test]
    fn a_turn_in_the_world_is_the_same_turn_under_any_parent() {
        let parent = Quat::from_euler(EulerRot::XYZ, 0.4, -1.1, 2.0);
        let local = Transform { translation: Vec3::new(1.0, 2.0, 3.0), rotation: Quat::from_rotation_y(0.7), scale: Vec3::splat(1.1) };
        let world = parent * local.rotation;
        let turn = Quat::from_axis_angle(Vec3::new(0.0, 0.6, 0.8), 0.3);
        let out = turned(local, world, turn);
        assert!((parent * out.rotation).angle_between(turn * world) < 1e-3);
        assert_eq!((out.translation, out.scale), (local.translation, local.scale));
    }

    #[test]
    fn no_turn_leaves_the_pose() {
        let local = Transform::from_rotation(Quat::from_rotation_x(0.5));
        assert!(turned(local, Quat::from_rotation_z(1.0), Quat::IDENTITY).rotation.angle_between(local.rotation) < 1e-3);
    }

    /// A person's limbs in game axes: hanging arms, standing legs, facing forward (y).
    fn person() -> PreparedSkeleton {
        let nodes: [(&str, Option<usize>, Vec3); 16] = [
            ("Bip01", None, Vec3::ZERO),
            ("Bip01 Spine2", Some(0), Vec3::new(0.0, 0.0, 95.0)),
            ("Bip01 Head", Some(1), Vec3::new(0.0, 0.0, 20.0)),
            ("Bip01 L Clavicle", Some(1), Vec3::new(-3.0, 0.0, 10.0)),
            ("Bip01 L UpperArm", Some(3), Vec3::new(-12.0, 0.0, 0.0)),
            ("Bip01 L Forearm", Some(4), Vec3::new(0.0, 0.0, -20.0)),
            ("Bip01 L Hand", Some(5), Vec3::new(0.0, 0.0, -18.0)),
            ("Bip01 R Clavicle", Some(1), Vec3::new(3.0, 0.0, 10.0)),
            ("Bip01 R UpperArm", Some(7), Vec3::new(12.0, 0.0, 0.0)),
            ("Bip01 R Forearm", Some(8), Vec3::new(0.0, 0.0, -20.0)),
            ("Bip01 R Hand", Some(9), Vec3::new(0.0, 0.0, -18.0)),
            ("Bip01 L Thigh", Some(0), Vec3::new(-7.0, 0.0, 65.0)),
            ("Bip01 L Calf", Some(11), Vec3::new(0.0, 0.0, -30.0)),
            ("Bip01 L Foot", Some(12), Vec3::new(0.0, 0.0, -30.0)),
            ("Bip01 R Thigh", Some(0), Vec3::new(7.0, 0.0, 65.0)),
            ("Bip01 R Calf", Some(14), Vec3::new(0.0, 0.0, -30.0)),
        ];
        let foot = ("Bip01 R Foot", Some(15), Vec3::new(0.0, 0.0, -30.0));
        let nodes: Vec<_> = nodes.into_iter().chain([foot]).collect();
        PreparedSkeleton {
            names: nodes.iter().map(|n| Some(n.0.to_string())).collect(),
            parents: nodes.iter().map(|n| n.1).collect(),
            locals: nodes.iter().map(|n| Transform::from_translation(n.2)).collect(),
            by_name: nodes.iter().enumerate().map(|(i, n)| (n.0.to_string(), i)).collect(),
            ..default()
        }
    }

    /// The whole way: a shot from behind through the left arm of someone facing east swings
    /// that hand forward, the other arm a little, and both hang as before a few seconds on.
    #[test]
    fn a_shot_arm_swings_with_the_shot_and_comes_back() {
        use nvf_play::plugin_ports::{hit_reactions as rules, Keys};
        const WHO: u32 = 0x0100_0099;
        let mut app = App::new();
        app.add_plugins((TransformPlugin, HitReactionsPlugin)).init_resource::<Time>().add_message::<ActorHit>();
        // Every hit counts, with no luck in it.
        let text = "[Variation]\nfReactionChance=1.1\nfRandomMin=1\nfRandomMax=1";
        app.insert_resource(HitReactions::of(rules::Config::read(&Keys::parse(text))));
        let skel = Arc::new(person());
        let world = app.world_mut();
        let facing = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
        let place = crate::world::game_to_bevy() * Transform::from_xyz(500.0, 0.0, 0.0).with_rotation(facing);
        let parent = world.spawn(place).id();
        let rig = {
            let mut commands = world.commands();
            let rig = spawn_actor(&mut commands, parent, Transform::IDENTITY, &skel, &[]);
            commands.entity(rig.root).insert(ActorRig { reference: WHO, base: 1, body: 1, skeleton: String::new(), skel: skel.clone(), nodes: rig.nodes.clone(), base_scale: 1.0 });
            rig
        };
        world.flush();
        app.update();
        let hand = |app: &App, name: &str| {
            let node = rig.nodes[skel.by_name[name]];
            Vec3::from_array(nvf_play::space::to_game(app.world().get::<GlobalTransform>(node).unwrap().translation()))
        };
        let (left, right) = (hand(&app, "Bip01 L Hand"), hand(&app, "Bip01 R Hand"));
        rules::note(rules::Hit { actor: WHO, location: 3, dir: [1.0, 0.0, 0.0], base: 50.0, dealt: 50.0, max_health: 100.0, died: false });
        let mut most = (0.0f32, 0.0f32);
        for frame in 0..240 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
            app.update();
            if frame < 12 {
                most.0 = most.0.max(hand(&app, "Bip01 L Hand").x - left.x);
                most.1 = most.1.max(hand(&app, "Bip01 R Hand").x - right.x);
            }
        }
        assert!(most.0 > 8.0 && most.0 < 40.0, "{most:?}");
        assert!(most.1 > 1.0 && most.1 < most.0, "{most:?}");
        assert!(hand(&app, "Bip01 L Hand").distance(left) < 0.05);
        assert!(app.world().resource::<Flinches>().actors.is_empty());
    }
}
