//! Deathclaws and people with heavy melee weapons break through cover to their target
//! (`nvf_play::cover`, docs/design/breakable-cover.md §6), for players who have the mod NV
//! Destruction: "deathclaws' swings break cover"; "a deathclaw with no way to its target
//! tears straight through what breakable stands between them"; "people with a weapon that
//! breaks cover in your hands … do the same" [documented: its settings file, `[Creatures]`;
//! how it is done is ours: design].
//!
//! - **Who** ([`Hands`]): a creature whose skeleton or name has one of `sModels`'s words and
//!   that strikes with its own body: its swing counts as `iWeapon`'s; a person with a heavy
//!   melee weapon drawn (`nvf_play::cover::heavy`): as that weapon's.
//! - **When** ([`Breaker::step`]): in combat, outdoors, its target within `fLook` and about
//!   as high as it stands, and no nearer to it for `fStallSecs`. What lies straight ahead is
//!   then felt out with nine rays as wide and as high as its body ([`ahead`]).
//! - **What it does**: it goes straight at the cover, off the navmesh
//!   (`PostKind::Breach`), strikes it every `fSwingSecs` where it is in the way, the blow
//!   landing at its clip's `Hit` key, and once the way is clear as wide as it is goes
//!   straight through. Something that does not break in the way, or [`PATIENCE`] seconds
//!   without a gap, and it leaves it for a while ([`REST`]).
//! - A blow of theirs at a target out of reach hits the cover in front of it too
//!   (`npc_combat`'s missed blows, [`Fighters::missed_blows`]).
//!
//! Log lines: `cover: <name> breaks through <model> to <target>`, `… is through`,
//! `… gives up on …`.

use crate::attack_anims::{AttackTimes, Move, PlayAttack, SwingPick, DEFAULT_HIT};
use crate::limbs::ActorRig;
use crate::npc_combat::{facing_off, Fighters, MissedBlow, Striker};
use crate::weapons::HeldWeapon;
use crate::world::bevy_to_game;
use bevy::prelude::*;
use fnv_combat::vec::{self, V3};
use fnv_combat::CombatForms;
use fnv_phys::{Filter, Owner};
use fnv_sim::FormId;
use nvf_assets::GameData;
use nvf_cover::settings::Settings;
use nvf_play::combat::Combat;
use nvf_play::cover::CoverState;
use nvf_play::phys::{LoadCtx, PhysState};
use nvf_play::script::{with_world, ScriptState};
use nvf_play::sim::SimState;
use nvf_play::PlayWorld;
use std::collections::HashMap;

/// Seconds between two looks at what lies ahead [design].
const LOOK_EVERY: f32 = 0.12;
/// A person's half width and height, game units (a deathclaw's are the settings') [design].
const PERSON: (f32, f32) = (20.0, 118.0);
/// It gives up after this long with no gap, and leaves cover alone this long after.
const PATIENCE: f32 = 40.0;
const REST: f32 = 15.0;
/// A target this much higher or lower is not behind cover but on something.
const LEVEL: f32 = 140.0;
/// It strikes only what it faces, radians.
const FACING: f32 = 0.7;

pub struct CoverBreakersPlugin;

impl Plugin for CoverBreakersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Breakers>().add_systems(
            Update,
            breach
                .after(nvf_play::PlaySet::Scripts)
                .before(crate::npc_combat::fight)
                .run_if(resource_exists::<Combat>)
                .run_if(resource_exists::<PhysState>)
                .run_if(resource_exists::<PlayWorld>)
                .run_if(resource_exists::<CoverState>)
                .run_if(resource_exists::<Fighters>),
        );
    }
}

#[derive(Resource, Default)]
struct Breakers(HashMap<u32, Breaker>);

/// What an actor breaks cover with.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hands {
    /// The weapon its swing counts as.
    weapon: FormId,
    /// How far it reaches, half its width, its height.
    reach: f32,
    half: f32,
    tall: f32,
}

/// What lies straight ahead as wide and as high as the actor is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ahead {
    Clear,
    /// Cover that breaks, this near; where to strike it.
    Cover { object: u32, at: V3, normal: V3, away: f32 },
    /// Something that does not.
    Blocked,
}

/// What a ray met: the reference, whether it breaks, how far, where and which way it faces.
#[derive(Debug, Clone, Copy)]
struct Met {
    object: u32,
    breaks: bool,
    away: f32,
    at: V3,
    normal: V3,
}

/// An actor on its way through.
#[derive(Debug, Clone, Default)]
struct Breaker {
    target: u32,
    /// The nearest it has come to its target, and when.
    best: f32,
    since: f32,
    /// When it set about the cover before it.
    began: Option<f32>,
    /// It has broken something and is on its way through the gap.
    through: bool,
    look_at: f32,
    swing_at: f32,
    /// Its swing under way: when it lands, on what, and which way it goes.
    blow: Option<(f32, u32, V3, V3, V3)>,
    rest_until: f32,
    post: Option<V3>,
}

/// What an actor does about it this frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Step {
    /// It begins a swing.
    swing: bool,
    /// Its swing lands: on this, there, facing so, going that way.
    lands: Option<(u32, V3, V3, V3)>,
    /// It has just set about this.
    begins: Option<u32>,
    through: bool,
    gives_up: bool,
}

/// Where it stands and what it is after.
#[derive(Debug, Clone, Copy)]
struct Stand {
    feet: V3,
    target: u32,
    target_feet: V3,
    /// Its target is in its ordinary reach: the fight's own blows do the rest.
    near: bool,
    /// It faces its target near enough to strike.
    faces: bool,
    /// Seconds from the start of a swing to its blow.
    hit: f32,
}

impl Breaker {
    fn leave(&mut self) {
        (self.began, self.post, self.blow, self.through) = (None, None, None, false);
    }

    fn step(&mut self, now: f32, s: &Settings, h: &Hands, w: &Stand, look: impl FnOnce(f32) -> Ahead) -> Step {
        let mut out = Step::default();
        let to = vec::sub(w.target_feet, w.feet);
        let away = to[0].hypot(to[1]);
        if self.target != w.target || away < self.best - 12.0 || self.since == 0.0 {
            if self.target != w.target {
                self.leave();
            }
            (self.target, self.best, self.since) = (w.target, away, now);
        }
        if let Some((due, object, at, normal, dir)) = self.blow {
            if now >= due {
                self.blow = None;
                out.lands = Some((object, at, normal, dir));
                // The gap is looked at again as soon as it is there.
                self.look_at = now + 0.05;
            }
        }
        // A target that has moved off is chased as any is.
        if self.best < away - 400.0 {
            (self.best, self.since) = (away, now);
        }
        if w.near || away > s.look || to[2].abs() > LEVEL || now < self.rest_until {
            self.leave();
            return out;
        }
        if self.began.is_none() && now - self.since < s.stall_secs {
            return out;
        }
        if now < self.look_at || self.blow.is_some() {
            return out;
        }
        self.look_at = now + LOOK_EVERY;
        match look(away) {
            Ahead::Clear => {
                // Only through what it broke itself, or what stands open on its line: with a
                // clear way and no wall broken the chase goes by the navmesh again.
                if self.began.is_none() {
                    self.since = now;
                    return out;
                }
                if !self.through {
                    self.through = true;
                    out.through = true;
                }
                let dir = [to[0] / away.max(1.0), to[1] / away.max(1.0)];
                let far = (away - h.reach * 0.5).max(0.0);
                self.post = Some([w.feet[0] + dir[0] * far, w.feet[1] + dir[1] * far, w.target_feet[2]]);
            }
            Ahead::Cover { object, at, normal, away: wall } => {
                if self.began.is_none() {
                    self.began = Some(now);
                    out.begins = Some(object);
                }
                self.through = false;
                let dir = [to[0] / away.max(1.0), to[1] / away.max(1.0)];
                if wall > h.reach * 0.6 {
                    let far = wall - h.reach * 0.4;
                    self.post = Some([w.feet[0] + dir[0] * far, w.feet[1] + dir[1] * far, w.feet[2]]);
                } else {
                    // Near enough: it stands and strikes.
                    self.post = Some(w.feet);
                }
                if wall <= h.reach && w.faces && now >= self.swing_at {
                    self.swing_at = now + s.swing_secs;
                    self.blow = Some((now + w.hit.min(s.swing_secs * 0.9), object, at, normal, [dir[0], dir[1], 0.0]));
                    out.swing = true;
                }
            }
            Ahead::Blocked => {
                out.gives_up = self.began.is_some();
                self.leave();
                self.rest_until = now + REST * 0.2;
            }
        }
        if self.began.is_some_and(|b| now - b.max(self.since) > PATIENCE) {
            out.gives_up = true;
            self.leave();
            self.rest_until = now + REST;
        }
        out
    }
}

/// What lies ahead of `feet` along `dir` (flat, unit) for `most`, as wide (`half` each way)
/// and as high as the actor is: nine rays. `ray`: from a place along the way for so far.
fn ahead(feet: V3, dir: V3, most: f32, h: &Hands, mut ray: impl FnMut(V3, V3, f32) -> Option<Met>) -> Ahead {
    let side = [dir[1], -dir[0], 0.0];
    let mut met: Vec<(u8, Met)> = Vec::new();
    // From the middle outwards, so that the first of the nearest is struck in the middle.
    for (rank, z) in [0.45f32, 0.2, 0.85].into_iter().enumerate() {
        for (k, x) in [0.0f32, -0.85, 0.85].into_iter().enumerate() {
            let from = vec::add(feet, vec::add(vec::scale(side, x * h.half), [0.0, 0.0, (z * h.tall).max(22.0)]));
            if let Some(m) = ray(from, dir, most) {
                met.push(((rank * 3 + k) as u8, m));
            }
        }
    }
    let Some(near) = met.iter().map(|m| m.1.away).min_by(f32::total_cmp) else { return Ahead::Clear };
    // What is on the way in the first wall's depth; past it is looked at when it is there.
    let first = met.iter().filter(|m| m.1.away <= near + 60.0);
    if first.clone().any(|m| !m.1.breaks) {
        return Ahead::Blocked;
    }
    first.min_by_key(|m| m.0).map_or(Ahead::Clear, |(_, m)| Ahead::Cover { object: m.object, at: m.at, normal: m.normal, away: near })
}

/// What a fighter breaks cover with, if it does.
fn hands(s: &Settings, forms: &CombatForms, f: &Striker, skeleton: &str, name: &str, scale: f32) -> Option<Hands> {
    match f.weapon {
        None if f.creature => {
            let (skeleton, name) = (skeleton.to_ascii_lowercase(), name.to_ascii_lowercase());
            let one = s.claws && s.claw_models.iter().any(|w| skeleton.contains(w.as_str()) || name.contains(w.as_str()));
            one.then_some(Hands { weapon: FormId(s.claw_weapon.0), reach: s.claw_reach, half: s.body_half * scale, tall: s.body_tall * scale })
        }
        Some(w) if s.people && !f.creature => {
            let heavy = forms.weapons.get(&w).is_some_and(nvf_play::cover::heavy);
            heavy.then_some(Hands { weapon: w, reach: s.people_reach, half: PERSON.0 * scale, tall: PERSON.1 * scale })
        }
        _ => None,
    }
}

/// Its damage, for the cover (`nvf_play::cover::Struck::blow_by`).
fn damage(c: &Combat, w: FormId) -> f32 {
    // The super sledge's, when a mod has taken it out of its place.
    c.forms.weapons.get(&w).map_or(70.0, |w| w.base_damage as f32)
}

fn filter() -> Filter {
    Filter { no_terrain: true, no_dynamic: true, no_actors: true, ..Filter::default() }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn breach(
    time: Res<Time>,
    mut b: ResMut<Breakers>,
    mut fighters: ResMut<Fighters>,
    (mut cover, mut c, mut phys): (ResMut<CoverState>, ResMut<Combat>, ResMut<PhysState>),
    (d, mut sim, mut script, data): (Res<PlayWorld>, ResMut<SimState>, Option<ResMut<ScriptState>>, Option<Res<GameData>>),
    actors: Query<(&ActorRig, &GlobalTransform)>,
    held: Query<&HeldWeapon>,
    times: Res<AttackTimes>,
    mut anims: MessageWriter<PlayAttack>,
) {
    fighters.breach.clear();
    let missed = std::mem::take(&mut fighters.missed_blows);
    let on = cover.settings().filter(|s| s.enabled && (s.claws || s.people)).cloned();
    let (Some(s), false) = (on, phys.location().interior.is_some()) else {
        b.0.clear();
        return;
    };
    let strikers: Vec<Striker> = fighters.strikers().collect();
    b.0.retain(|id, _| strikers.iter().any(|f| f.id == *id));
    if strikers.is_empty() && missed.is_empty() {
        return;
    }
    let Some(rt) = script.as_deref_mut().and_then(|s| s.rt.as_mut()) else { return };
    if rt.game.time_held() || rt.game.loading {
        return;
    }
    let now = time.elapsed_secs();
    let drawn: HashMap<u32, FormId> = held.iter().map(|h| (h.reference, h.weapon)).collect();
    let mut who: Vec<(Striker, Hands, Stand, String)> = Vec::new();
    with_world(rt, &mut sim, |rt| {
        for f in &strikers {
            let Some((rig, global)) = actors.iter().find(|(r, _)| r.reference == f.id) else { continue };
            let scale = global.affine().transform_vector3(Vec3::Z).length().max(0.1);
            let name = rt.game.data.name(FormId(f.id)).to_string();
            let Some(h) = hands(&s, &c.forms, f, &rig.skeleton, &name, scale) else { continue };
            let feet = bevy_to_game(global.translation()).to_array();
            let target_feet = if f.target == FormId::PLAYER_REF {
                phys.player.as_ref().map(|p| p.feet)
            } else {
                actors.iter().find(|(r, _)| r.reference == f.target.0).map(|(_, g)| bevy_to_game(g.translation()).to_array())
            };
            let Some(target_feet) = target_feet else { continue };
            // One that runs from its target breaks nothing down to get to it.
            if rt.game.awareness.tactics.flights.contains_key(&FormId(f.id)) {
                continue;
            }
            let stand = Stand { feet, target: f.target.0, target_feet, near: f.near, faces: facing_off(global, feet, target_feet) <= FACING, hit: times.hit.get(&f.id).copied().unwrap_or(DEFAULT_HIT) };
            who.push((*f, h, stand, name));
        }
    });
    let rt = &*rt;
    let ctx = LoadCtx { d: &d, sim: &sim, data: data.as_deref() };
    // (One ray's answer: what stands there, and whether it breaks.)
    let mut met = |phys: &mut PhysState, from: V3, dir: V3, most: f32| -> Option<Met> {
        let hit = phys.world.queries_no_hitvol().ray(from, dir, most, &filter())?;
        let Owner::Ref { form_id, .. } = hit.owner else { return Some(Met { object: 0, breaks: false, away: hit.distance, at: hit.point, normal: hit.normal }) };
        let breaks = cover.breaks(phys, &ctx, rt.game.is_destructible(FormId(form_id)), form_id);
        Some(Met { object: form_id, breaks, away: hit.distance, at: hit.point, normal: hit.normal })
    };
    let mut blows: Vec<(Met, V3, f32)> = Vec::new();
    // "a claw that meets no one hits what is in front of it as the weapon below would".
    for MissedBlow { actor, from, dir } in missed {
        let Some((_, h, ..)) = who.iter().find(|w| w.0.id == actor) else { continue };
        if let Some(m) = met(&mut phys, from, dir, h.reach).filter(|m| m.breaks) {
            blows.push((m, dir, damage(&c, h.weapon)));
        }
    }
    if s.break_through {
        for (f, h, stand, name) in &who {
            let x = b.0.entry(f.id).or_default();
            let step = x.step(now, &s, h, stand, |away| {
                let to = vec::sub(stand.target_feet, stand.feet);
                let dir = vec::normalize([to[0], to[1], to[2].clamp(-away * 0.5, away * 0.5)]);
                ahead(stand.feet, dir, away, h, |from, dir, most| met(&mut phys, from, dir, most))
            });
            if let Some(o) = step.begins {
                info!("cover: {name} {:08X} goes through {o:08X} for its target {}", f.id, f.target);
            }
            if step.through {
                info!("cover: {name} {:08X} has its way clear", f.id);
            }
            if step.gives_up {
                info!("cover: {name} {:08X} gives up on the cover in its way", f.id);
            }
            if step.swing {
                anims.write(PlayAttack { actor: f.id, weapon: drawn.get(&f.id).copied(), melee: true, sights: false, kind: Move::Attack, power: None, swing: Some(SwingPick { next: None, rolls: [0.5, 0.5], turn: None }) });
            }
            if let Some((object, at, normal, dir)) = step.lands {
                blows.push((Met { object, breaks: true, away: 0.0, at, normal }, dir, damage(&c, h.weapon)));
            }
            if let Some(at) = x.post {
                fighters.breach.insert(f.id, at);
            }
        }
    }
    for (m, dir, damage) in blows {
        c.cover.blow_by(m.object, m.at, m.normal, dir, damage);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLAW: Hands = Hands { weapon: FormId(0x4352), reach: 220.0, half: 38.0, tall: 156.0 };

    fn stand(x: f32) -> Stand {
        Stand { feet: [x, 0.0, 0.0], target: 0x14, target_feet: [1000.0, 0.0, 0.0], near: false, faces: true, hit: 0.3 }
    }

    /// A wall at x = 500 with a gap `gap` wide about y = 0, `high` high.
    fn wall(gap: f32, high: f32, breaks: bool) -> impl Fn(V3, V3, f32) -> Option<Met> {
        move |from, _, most| {
            let away = 500.0 - from[0];
            let open = from[1].abs() < gap * 0.5 && from[2] < high;
            (away > 0.0 && away <= most && !open).then_some(Met { object: 7, breaks, away, at: [500.0, from[1], from[2]], normal: [-1.0, 0.0, 0.0] })
        }
    }

    #[test]
    fn a_way_is_clear_only_as_wide_and_as_high_as_the_body() {
        let look = |gap, high| ahead([0.0; 3], [1.0, 0.0, 0.0], 1000.0, &CLAW, wall(gap, high, true));
        assert_eq!(look(100.0, 200.0), Ahead::Clear);
        // Struck in the middle first, then where it still stands.
        assert!(matches!(look(0.0, 0.0), Ahead::Cover { object: 7, at, away, .. } if at[1] == 0.0 && away == 500.0));
        assert!(matches!(look(40.0, 200.0), Ahead::Cover { at, .. } if at[1].abs() > 30.0));
        assert!(matches!(look(100.0, 100.0), Ahead::Cover { at, .. } if at[2] > 100.0));
        assert_eq!(ahead([0.0; 3], [1.0, 0.0, 0.0], 1000.0, &CLAW, wall(0.0, 0.0, false)), Ahead::Blocked);
        // Nothing past its target counts.
        assert_eq!(ahead([0.0; 3], [1.0, 0.0, 0.0], 400.0, &CLAW, wall(0.0, 0.0, true)), Ahead::Clear);
    }

    /// Run a breaker for `secs` from `x`; the wall is gone after `blows` blows. Where it
    /// ends, what it did.
    fn run(x: &mut f32, b: &mut Breaker, secs: f32, blows: usize, breaks: bool) -> Vec<Step> {
        let s = Settings::default();
        let mut done: Vec<Step> = Vec::new();
        let n = (secs * 60.0) as usize;
        for k in 0..n {
            let landed = done.iter().filter(|s| s.lands.is_some()).count();
            let gap = if landed >= blows { 1e4 } else { 0.0 };
            let w = stand(*x);
            let step = b.step(1.0 + k as f32 / 60.0, &s, &CLAW, &w, |away| ahead(w.feet, [1.0, 0.0, 0.0], away, &CLAW, wall(gap, 1e4, breaks)));
            // It runs to its post, and no farther than the wall lets it.
            if let Some(p) = b.post {
                let most = if gap > 0.0 { 1e4 } else { 470.0 };
                *x = (*x + (p[0] - *x).clamp(-6.0, 6.0)).min(most);
            }
            if step != Step::default() {
                done.push(step);
            }
        }
        done
    }

    #[test]
    fn it_waits_until_it_is_stalled_then_breaks_the_wall_and_goes_through() {
        let (mut x, mut b) = (100.0, Breaker::default());
        let done = run(&mut x, &mut b, 0.6, 3, true);
        assert!(done.is_empty() && b.post.is_none(), "not stalled yet: {done:?}");
        let mut b = Breaker::default();
        let done = run(&mut x, &mut b, 12.0, 3, true);
        assert_eq!(done.iter().filter(|s| s.begins.is_some()).count(), 1);
        assert_eq!(done.iter().filter(|s| s.swing).count(), 3);
        assert_eq!(done.iter().filter(|s| s.lands.is_some()).count(), 3);
        assert_eq!(done.iter().filter(|s| s.through).count(), 1);
        assert!(x > 850.0, "it is through: {x}");
    }

    #[test]
    fn it_leaves_what_does_not_break_and_what_takes_too_long() {
        let (mut x, mut b) = (100.0, Breaker::default());
        let done = run(&mut x, &mut b, 5.0, 3, false);
        assert!(done.is_empty() && x == 100.0);
        let (mut x, mut b) = (400.0, Breaker::default());
        let done = run(&mut x, &mut b, 60.0, usize::MAX, true);
        assert_eq!(done.iter().filter(|s| s.gives_up).count(), 1);
        assert!(done.iter().filter(|s| s.swing).count() > 30);
    }

    #[test]
    fn near_its_target_or_with_a_free_way_it_fights_as_any_does() {
        let s = Settings::default();
        let mut b = Breaker::default();
        let near = Stand { near: true, ..stand(100.0) };
        for k in 0..600 {
            assert_eq!(b.step(1.0 + k as f32 / 60.0, &s, &CLAW, &near, |_| unreachable!()), Step::default());
        }
        let mut b = Breaker::default();
        for k in 0..600 {
            assert_eq!(b.step(1.0 + k as f32 / 60.0, &s, &CLAW, &stand(100.0), |_| Ahead::Clear), Step::default());
        }
        assert!(b.post.is_none());
        // On a roof over it is not behind a wall.
        let up = Stand { target_feet: [1000.0, 0.0, 400.0], ..stand(100.0) };
        let mut b = Breaker::default();
        for k in 0..600 {
            assert_eq!(b.step(1.0 + k as f32 / 60.0, &s, &CLAW, &up, |_| unreachable!()), Step::default());
        }
    }

    #[test]
    fn claws_go_by_the_settings_words_and_people_by_their_weapon() {
        let s = Settings::default();
        let c = CombatForms::default();
        let claw = Striker { id: 1, target: FormId::PLAYER_REF, weapon: None, creature: true, near: false };
        assert_eq!(hands(&s, &c, &claw, "creatures\\DeathClaw\\skeleton.nif", "x", 1.0), Some(CLAW));
        assert_eq!(hands(&s, &c, &claw, "creatures\\gecko\\skeleton.nif", "Gecko", 1.0), None);
        assert_eq!(hands(&s, &c, &claw, "a.nif", "Mother Deathclaw", 1.5).map(|h| h.half), Some(57.0));
        assert_eq!(hands(&Settings { claws: false, ..s.clone() }, &c, &claw, "deathclaw", "", 1.0), None);
        // Fists, and a weapon nobody knows, break nothing.
        let man = Striker { creature: false, ..claw };
        assert_eq!(hands(&s, &c, &man, "deathclaw", "", 1.0), None);
        assert_eq!(hands(&s, &c, &Striker { weapon: Some(FormId(9)), ..man }, "", "", 1.0), None);
    }
}
