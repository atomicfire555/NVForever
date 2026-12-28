//! Player Physics (Nexus Mods `newvegas/mods/99081`): Quake-style movement for the player
//! [documented: the mod's page, readme, preset files and the comments of `PlayerPhysics.ini`,
//! version 1.0.3, read 2026-12-28; the rules of ground friction, acceleration and air
//! acceleration are Quake's, as commonly published].
//!
//! - **On the ground**: friction takes `fFriction` of the speed a second, but never less than
//!   it would at `fStopSpeed`; the keys add up to `fAcceleration` × the pace a second towards
//!   the pace they ask for ([`Physics::ground`]).
//! - **In the air**: no friction; a step adds no more than `fAirSpeed` of the pace along the
//!   keys' direction ([`Physics::air`]), so turning with a sideways key held gains speed.
//! - **Landing** leaves S ÷ (S + impact) of the speed, S being `fLandingPenaltyImpactSpeed50`
//!   (at S, half) [documented: the half; design: the curve]. A jump on the step that would take
//!   it pays nothing, so hops chain.
//! - **Gravity** × `fGravityMult`. A jump leaves the ground as fast as ever, so it is lower and
//!   shorter with more [documented].
//! - **Knockback**: a push is a change of speed that friction then takes out, not the game's
//!   slide of a set length. `fKnockbackScale` 12, the mod's own figure, leaves its strength as
//!   the blow gave it [design]; the result is held to `fKnockbackMaxSpeed` unless the player was
//!   already faster [documented].
//! - **Units** [hypothesis: only the knockback's ceiling is said to be in game units]:
//!   `fStopSpeed` and the landing's S are read as the original physics' units, 7 game units each
//!   ([`HAVOK`]). That puts the stop speed at the game's walking pace, and "landings keep most
//!   of your momentum" after a plain jump.
//! - **It stands down** [documented] in water, in VATS, held by furniture, while a script or an
//!   animation moves the player, and while a script says another mod does
//!   (`PPBeginInteraction` … `PPEndInteraction`, counted, let go after 30 s:
//!   `fnv_game::ext_state::nvse_small::Interactions`). It also takes the place of our own
//!   Movement Inertia on the ground [design].
//! - Not needed here: `bAllowJumpWhileAiming` and `bBunnyhopGroundCollision` (both are so in
//!   this engine), `bKeepGroundZVelocity` (patches the original's code), `bSpecialIdleFallback`
//!   (its script layer runs here).

use bevy::prelude::*;
use fnv_phys::movement_mod::{BlendOp, ModLayer, ModLayerKey};
use fnv_phys::Character;

use super::{Files, Keys, Watched};
use crate::script::ScriptState;

pub const FILES: Files = Files { dll: "NVSE\\Plugins\\PlayerPhysics.dll", inis: &["Config\\PlayerMovement\\PlayerPhysics.ini", "NVSE\\Plugins\\PlayerPhysics.ini"] };

/// Game units in one unit of the original's physics.
const HAVOK: f32 = 7.0;
/// `fKnockbackScale` as the mod ships it.
const PLAIN_KNOCKBACK: f32 = 12.0;
const OWNER: &str = "plugin_ports";
const GRAVITY: &str = "player_physics";

/// The nine values a preset replaces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    pub friction: f32,
    pub stop_speed: f32,
    pub acceleration: f32,
    pub air_acceleration: f32,
    pub air_speed: f32,
    pub gravity: f32,
    pub knockback: f32,
    pub knockback_max: f32,
    pub landing: f32,
}

const RESPONSIVE: Tuning =
    Tuning { friction: 8.0, stop_speed: 11.0, acceleration: 10.0, air_acceleration: 1.5, air_speed: 1.3, gravity: 1.8, knockback: 12.0, knockback_max: 1000.0, landing: 160.0 };
const GROUNDED: Tuning =
    Tuning { friction: 7.0, stop_speed: 9.5, acceleration: 8.5, air_acceleration: 1.35, air_speed: 1.2, gravity: 1.85, knockback: 11.0, knockback_max: 950.0, landing: 140.0 };
const HEAVY: Tuning =
    Tuning { friction: 3.0, stop_speed: 5.0, acceleration: 4.0, air_acceleration: 0.7, air_speed: 0.8, gravity: 2.4, knockback: 7.0, knockback_max: 750.0, landing: 70.0 };

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    pub tuning: Tuning,
    pub scale_by_slope: bool,
    pub yield_in_interaction: bool,
}

impl Config {
    /// `None` with `bEnabled` off.
    pub fn read(k: &Keys) -> Option<Config> {
        const S: &str = "Physics";
        let own = |key: &str, default: f32| k.float(S, key, default).max(0.0);
        let r = RESPONSIVE;
        k.on(S, "bEnabled", true).then(|| Config {
            tuning: match k.int(S, "iPreset", 1) {
                1 => RESPONSIVE,
                2 => GROUNDED,
                3 => HEAVY,
                _ => Tuning {
                    friction: own("fFriction", r.friction),
                    stop_speed: own("fStopSpeed", r.stop_speed),
                    acceleration: own("fAcceleration", r.acceleration),
                    air_acceleration: own("fAirAcceleration", r.air_acceleration),
                    air_speed: own("fAirSpeed", r.air_speed),
                    gravity: own("fGravityMult", r.gravity).clamp(0.05, 10.0),
                    knockback: own("fKnockbackScale", r.knockback),
                    knockback_max: own("fKnockbackMaxSpeed", r.knockback_max),
                    landing: own("fLandingPenaltyImpactSpeed50", r.landing),
                },
            },
            scale_by_slope: k.on(S, "bScaleFrictionBySlope", false),
            yield_in_interaction: k.on(S, "bYieldMovementDuringInteraction", true),
        })
    }
}

/// The player's own movement while the mod is in charge. Velocities are the ground part, game
/// units a second.
#[derive(Resource, Default)]
pub struct Physics {
    config: Watched<Config>,
    /// Another mod moves the player now.
    yielding: bool,
    velocity: [f32; 2],
    /// The fall speed of a landing not paid for yet.
    landed: Option<f32>,
    /// The gravity layer is on the character.
    heavier: bool,
}

/// Speed along `wish` raised towards `cap`, by no more than `most`.
fn accelerate(v: [f32; 2], wish: [f32; 2], cap: f32, most: f32) -> [f32; 2] {
    let add = (cap - (v[0] * wish[0] + v[1] * wish[1])).min(most);
    if add <= 0.0 { v } else { [v[0] + wish[0] * add, v[1] + wish[1] * add] }
}

/// The keys' direction and pace.
fn split(key: [f32; 2]) -> ([f32; 2], f32) {
    let pace = key[0].hypot(key[1]);
    if pace > 1e-3 { ([key[0] / pace, key[1] / pace], pace) } else { ([0.0; 2], 0.0) }
}

impl Tuning {
    pub fn ground(&self, v: [f32; 2], key: [f32; 2], grip: f32, dt: f32) -> [f32; 2] {
        let speed = v[0].hypot(v[1]);
        let drop = speed.max(self.stop_speed * HAVOK) * self.friction * grip * dt;
        let kept = if speed > drop { (speed - drop) / speed } else { 0.0 };
        let (wish, pace) = split(key);
        accelerate([v[0] * kept, v[1] * kept], wish, pace, self.acceleration * pace * grip * dt)
    }

    pub fn air(&self, v: [f32; 2], key: [f32; 2], dt: f32) -> [f32; 2] {
        let (wish, pace) = split(key);
        accelerate(v, wish, self.air_speed * pace, self.air_acceleration * pace * dt)
    }

    /// The share of the speed a landing at `impact` (game units a second) leaves.
    pub fn landing_share(&self, impact: f32) -> f32 {
        let half = self.landing * HAVOK;
        if half <= 0.0 { 1.0 } else { half / (half + impact.max(0.0)) }
    }

    /// `v` after a push of `speed` along `dir`.
    pub fn pushed(&self, v: [f32; 2], dir: [f32; 2], speed: f32) -> [f32; 2] {
        let by = speed * self.knockback / PLAIN_KNOCKBACK;
        let to = [v[0] + dir[0] * by, v[1] + dir[1] * by];
        let (was, is) = (v[0].hypot(v[1]), to[0].hypot(to[1]));
        let most = if self.knockback_max > 0.0 { self.knockback_max.max(was) } else { f32::MAX };
        if is > most { [to[0] * most / is, to[1] * most / is] } else { to }
    }
}

impl Physics {
    /// Whether it moves the player this step: `free` when nothing else does.
    pub fn takes(&mut self, c: &mut Character, free: bool) -> bool {
        let on = free && self.config.config.is_some_and(|k| !(self.yielding && k.yield_in_interaction)) && !c.swimming;
        self.weigh(c, on);
        if !on {
            self.velocity = c.velocity;
            self.landed = None;
        }
        on
    }

    /// The player's gravity, put on or taken off the character.
    fn weigh(&mut self, c: &mut Character, on: bool) {
        if on == self.heavier {
            return;
        }
        self.heavier = on;
        match self.config.config.filter(|_| on) {
            Some(k) => {
                let layer = ModLayer { priority: 0, load_ordinal: 0, weight: 1.0, mode: BlendOp::Multiply, value: k.tuning.gravity };
                c.modifiers.gravity_scale.set(ModLayerKey::new(OWNER, GRAVITY), layer);
            }
            None => {
                c.modifiers.gravity_scale.clear_layer(OWNER, GRAVITY);
            }
        }
    }

    /// The jump height that leaves the ground as fast as without the mod's gravity.
    pub fn jump_height(&self, plain: f32) -> f32 {
        match self.config.config.filter(|_| self.heavier) {
            Some(k) => plain / k.tuning.gravity,
            None => plain,
        }
    }

    /// The velocity for this step from the keys' velocity.
    pub fn step(&mut self, c: &Character, key: [f32; 2], jump: bool, dt: f32) -> [f32; 2] {
        let Some(k) = self.config.config else { return key };
        let t = k.tuning;
        self.velocity = if c.grounded && !jump {
            if let Some(share) = self.landed.take().map(|v| t.landing_share(v)) {
                self.velocity = self.velocity.map(|v| v * share);
            }
            let grip = if k.scale_by_slope { c.ground_info.slope_angle_deg.to_radians().cos().clamp(0.0, 1.0) } else { 1.0 };
            t.ground(self.velocity, key, grip, dt)
        } else {
            self.landed = None;
            t.air(self.velocity, key, dt)
        };
        self.velocity
    }

    /// A blow's or blast's push.
    pub fn push(&mut self, dir: [f32; 2], speed: f32) {
        if let Some(k) = self.config.config {
            self.velocity = k.tuning.pushed(self.velocity, dir, speed);
        }
    }

    /// After the step: what the walls left of the velocity, less what else carried the player
    /// (`with`), and a landing's fall speed. `fast`: how much faster than the world's clock the
    /// player moves (Turbo).
    pub fn after(&mut self, c: &Character, fast: f32, with: [f32; 2], landed: Option<f32>) {
        self.velocity = if c.velocity == [0.0; 2] && with == [0.0; 2] {
            // Stopped dead, by a wall or by nothing: on level ground the controller now and
            // then loses a whole step, and the same speed asked again from the same place is
            // lost again (57.33 units/s with this gravity, found by the test below). Half of
            // it kept asks for another speed the next time.
            self.velocity.map(|v| v * 0.5)
        } else {
            [c.velocity[0] / fast - with[0], c.velocity[1] / fast - with[1]]
        };
        if c.grounded {
            self.landed = landed.or(self.landed);
        }
    }
}

pub struct PlayerPhysicsPlugin;

impl Plugin for PlayerPhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Physics>().add_systems(Update, settings.in_set(crate::PlaySet::Ui));
    }
}

fn settings(script: Option<Res<ScriptState>>, mut state: ResMut<Physics>) {
    let state = state.bypass_change_detection();
    if state.config.refresh(script.as_deref(), "player physics", |f| FILES.keys(f).and_then(|k| Config::read(&k))) {
        // Its gravity again from the new settings.
        state.heavier = false;
    }
    if state.config.config.is_some() {
        state.yielding = script.as_deref().and_then(|s| s.rt.as_ref()).is_some_and(|rt| rt.game.small.interactions.any(rt.game.small.real_seconds));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const RUN: [f32; 2] = [0.0, 344.0];

    fn speed(v: [f32; 2]) -> f32 {
        v[0].hypot(v[1])
    }

    fn after(t: &Tuning, mut v: [f32; 2], key: [f32; 2], secs: f32) -> [f32; 2] {
        for _ in 0..(secs / DT).round() as u32 {
            v = t.ground(v, key, 1.0, DT);
        }
        v
    }

    #[test]
    fn every_preset_reaches_the_pace_and_stops() {
        for t in [RESPONSIVE, GROUNDED, HEAVY] {
            let v = after(&t, [0.0; 2], RUN, 3.0);
            assert!((speed(v) - 344.0).abs() < 2.0, "{t:?}: {v:?}");
            assert_eq!(after(&t, v, [0.0; 2], 3.0), [0.0; 2], "{t:?}");
        }
        // Responsive is nearly there at once, Heavy still on its way.
        assert!(speed(after(&RESPONSIVE, [0.0; 2], RUN, 0.25)) > 300.0);
        assert!(speed(after(&HEAVY, [0.0; 2], RUN, 0.25)) < 300.0);
        // And Heavy glides on longer.
        assert!(speed(after(&RESPONSIVE, RUN, [0.0; 2], 0.3)) < speed(after(&HEAVY, RUN, [0.0; 2], 0.3)));
    }

    #[test]
    fn the_air_keeps_speed_and_strafing_adds_to_it() {
        let t = RESPONSIVE;
        assert_eq!(t.air(RUN, [0.0; 2], DT), RUN);
        assert!(speed(t.air(RUN, [344.0, 0.0], DT)) > 344.0);
        // Not faster than the cap by holding forward alone.
        let mut v = [0.0, 344.0];
        for _ in 0..600 {
            v = t.air(v, RUN, DT);
        }
        assert!(speed(v) <= 344.0 * 1.3 + 0.1);
    }

    #[test]
    fn a_landing_costs_half_at_its_setting_and_a_push_has_a_ceiling() {
        let t = RESPONSIVE;
        assert!((t.landing_share(160.0 * HAVOK) - 0.5).abs() < 1e-6);
        assert!(t.landing_share(291.0) > 0.75);
        assert_eq!(Tuning { landing: 0.0, ..t }.landing_share(5000.0), 1.0);
        assert!((speed(t.pushed([0.0; 2], [1.0, 0.0], 9000.0)) - 1000.0).abs() < 0.01);
        // Speed already carried is never taken away.
        assert!(speed(t.pushed([1500.0, 0.0], [1.0, 0.0], 100.0)) >= 1499.9);
        assert_eq!(Tuning { knockback: 0.0, ..t }.pushed([10.0, 0.0], [1.0, 0.0], 100.0), [10.0, 0.0]);
    }

    /// Two seconds on level ground, as `crate::player`'s step drives it: `keys` a second, a
    /// jump at `jump`; the way gone, the highest the feet came, and the speed at the end.
    fn walk(text: &str, keys: impl Fn(f32) -> [f32; 2], jump: Option<f32>, push: Option<f32>) -> (f32, f32, f32) {
        use fnv_phys::{CharacterInput, CharacterParams, PhysParams, PhysWorld};
        let mut world = PhysWorld::new(PhysParams::default());
        let e = 5000.0;
        world.add_static_trimesh(1, &[[-e, -e, 0.0], [e, -e, 0.0], [e, e, 0.0], [-e, e, 0.0]], &[[0, 1, 2], [0, 2, 3]]);
        world.step();
        let mut c = world.add_character(7, CharacterParams::default(), [0.0, 0.0, 1.0]);
        let mut q = Physics { config: Watched { config: Config::read(&Keys::parse(text)), stamp: None }, ..Default::default() };
        for _ in 0..30 {
            world.move_character(&mut c, CharacterInput::default());
            world.step();
        }
        let (from, mut top) = (c.feet, 0.0f32);
        for i in 0..120 {
            let at = i as f32 * DT;
            assert!(q.takes(&mut c, true));
            let now = |t: Option<f32>| t.is_some_and(|t| (at - t).abs() < DT / 2.0);
            if now(push) {
                q.push([0.0, 1.0], 400.0);
            }
            let jumps = now(jump);
            let v = q.step(&c, keys(at), jumps, DT);
            let plain = c.params.jump_height;
            c.params.jump_height = q.jump_height(plain);
            let s = world.move_character(&mut c, CharacterInput { velocity: v, override_velocity: v.map(Some), jump: jumps, ..Default::default() });
            c.params.jump_height = plain;
            q.after(&c, 1.0, [0.0; 2], s.landed_speed);
            world.step();
            top = top.max(c.feet[2] - from[2]);
        }
        (c.feet[1] - from[1], top, speed(q.velocity))
    }

    #[test]
    fn on_the_ground_the_player_runs_at_the_pace_and_stops() {
        let (far, _, now) = walk("", |_| RUN, None, None);
        assert!((now - 344.0).abs() < 3.0 && far > 600.0 && far < 690.0, "{far} {now}");
        let (far, _, now) = walk("", |t| if t < 1.0 { RUN } else { [0.0; 2] }, None, None);
        assert!(now == 0.0 && far > 300.0 && far < 420.0, "{far} {now}");
    }

    #[test]
    fn heavier_gravity_makes_the_jump_lower_by_as_much() {
        let (_, light, _) = walk("[Physics]\niPreset=0\nfGravityMult=1", |_| [0.0; 2], Some(0.5), None);
        let (_, heavy, _) = walk("[Physics]\niPreset=0\nfGravityMult=2", |_| [0.0; 2], Some(0.5), None);
        assert!((light - 61.6).abs() < 3.0, "{light}");
        assert!((heavy - light / 2.0).abs() < 3.0, "{light} {heavy}");
    }

    #[test]
    fn a_push_moves_a_standing_player_and_dies_out() {
        let (far, _, now) = walk("", |_| [0.0; 2], None, Some(0.2));
        assert!(far > 20.0 && far < 100.0 && now == 0.0, "{far} {now}");
        assert_eq!(walk("[Physics]\niPreset=0\nfKnockbackScale=0", |_| [0.0; 2], None, Some(0.2)).0, 0.0);
    }

    #[test]
    fn it_stands_down_and_takes_its_gravity_off() {
        let mut world = fnv_phys::PhysWorld::new(fnv_phys::PhysParams::default());
        let mut c = world.add_character(7, fnv_phys::CharacterParams::default(), [0.0; 3]);
        let mut q = Physics { config: Watched { config: Config::read(&Keys::default()), stamp: None }, ..Default::default() };
        assert!(q.takes(&mut c, true) && !c.modifiers.is_empty());
        q.yielding = true;
        assert!(!q.takes(&mut c, true) && c.modifiers.is_empty());
        q.yielding = false;
        assert!(!q.takes(&mut c, false));
        q.config.config = None;
        assert!(!q.takes(&mut c, true) && c.modifiers.is_empty());
    }

    #[test]
    fn a_preset_replaces_the_files_values_and_the_switch_turns_it_off() {
        let k = |t: &str| Config::read(&Keys::parse(t));
        assert_eq!(k("").unwrap().tuning, RESPONSIVE);
        assert_eq!(k("[Physics]\niPreset=3\nfFriction=1").unwrap().tuning, HEAVY);
        assert_eq!(k("[Physics]\niPreset=0\nfFriction=1").unwrap().tuning, Tuning { friction: 1.0, ..RESPONSIVE });
        assert_eq!(k("[Physics]\nbEnabled=0"), None);
    }
}
