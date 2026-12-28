//! Hit Reactions (Nexus Mods `newvegas/mods/97307`): people flinch where they are hit, and the
//! newly dead twitch [documented: the mod's page and the comments of `HitReactionNVSE.ini`,
//! version 1.1.0, read 2026-12-28; its source and developer notes were not opened]. This
//! file holds the settings, the hits and the arithmetic; nvforever's `hit_reactions.rs` turns
//! the bones.
//!
//! - **Drawn only**: the bones turn on top of the pose the animation gave, so aim, hit volumes
//!   and animations are as they were.
//! - **Which parts** [documented: head and limbs only, since 1.1.0]: the part struck turns most
//!   and the others follow by their `Passive` share, the head by `fHeadFollow` ([`BONES`]).
//! - **How far**: the weapon's base damage against `fRefDmg` or the share of health it took
//!   (health counted to `fHPCap`), the larger [design], no less than `fHPFloor` and no more
//!   than 1; less by `fArmorAbsorb` of the share the armour stopped; times a draw from
//!   `fRandomMin` to `fRandomMax`.
//! - **How it moves**: each bone is a damped spring (`fStiffness`, `fDamping`) kicked by
//!   `fImpulse` × [`KICK`] degrees a second [design: the scale] around the axis the shot would
//!   swing it, the parts of that axis weighted by `fPitchScale`, `fRollScale` and `fYawScale`,
//!   faded by `fDecay` and held to `fMaxDeg` (`fMaxHeadDeg` for the head).
//! - **Which hits**: `fReactionChance`; a weak one (under `fSkipThreshold` of the health) is
//!   skipped by `fSkipChance` or `fHeadSkipChance`; none within `fHitCooldown`.
//! - **After death**: for `fDeathTremorDuration` the ragdoll's head, hands and feet jerk, less
//!   and less; those who died of no hit take the `PostDeath` settings.
//! - Not built: the player's own reactions (`bAffectPlayer`, off in the mod) and the hunched
//!   posture (`bEnablePosture`, off in the mod); a torso hit's `fPelvisHit`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use bevy::prelude::*;

use super::{Files, Keys, Watched};
use crate::script::ScriptState;

pub const FILES: Files = Files { dll: "NVSE\\Plugins\\HitReactionNVSE.dll", inis: &["Config\\HitReactionNVSE.ini"] };

/// Degrees a second of turn for one of `fImpulse` [design: a full blow on an arm, at the mod's
/// own figures, reaches `fMaxDeg`].
const KICK: f32 = 6.0;
/// The most hits kept for one frame.
const MOST: usize = 64;

/// What of the body a hit struck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Torso,
    Head,
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
}

impl Part {
    /// By `GetHitLocation`'s number (`fnv_combat::data::BODY_LOCATIONS`).
    pub fn of(location: i32) -> Part {
        match location {
            1 | 2 | 13 => Part::Head,
            3 | 4 => Part::LeftArm,
            5 | 6 | 14 => Part::RightArm,
            7..=9 => Part::LeftLeg,
            10..=12 => Part::RightLeg,
            _ => Part::Torso,
        }
    }
}

/// The bones that turn: the part each is of, its name, and the bone its far end is at.
pub const BONES: [(Part, Segment, &str, &str); 11] = [
    (Part::Head, Segment::Head, "Bip01 Head", ""),
    (Part::LeftArm, Segment::Clavicle, "Bip01 L Clavicle", "Bip01 L UpperArm"),
    (Part::LeftArm, Segment::Upper, "Bip01 L UpperArm", "Bip01 L Forearm"),
    (Part::LeftArm, Segment::Lower, "Bip01 L Forearm", "Bip01 L Hand"),
    (Part::RightArm, Segment::Clavicle, "Bip01 R Clavicle", "Bip01 R UpperArm"),
    (Part::RightArm, Segment::Upper, "Bip01 R UpperArm", "Bip01 R Forearm"),
    (Part::RightArm, Segment::Lower, "Bip01 R Forearm", "Bip01 R Hand"),
    (Part::LeftLeg, Segment::Upper, "Bip01 L Thigh", "Bip01 L Calf"),
    (Part::LeftLeg, Segment::Lower, "Bip01 L Calf", "Bip01 L Foot"),
    (Part::RightLeg, Segment::Upper, "Bip01 R Thigh", "Bip01 R Calf"),
    (Part::RightLeg, Segment::Lower, "Bip01 R Calf", "Bip01 R Foot"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment {
    Head,
    Clavicle,
    Upper,
    Lower,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tremor {
    pub on: bool,
    pub seconds: f32,
    pub strength: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub impulse: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub decay: f32,
    /// Pitch, roll, yaw.
    pub axes: [f32; 3],
    pub max: f32,
    pub max_head: f32,
    pub arm: f32,
    /// Upper arm and forearm, not struck; then clavicle, upper arm and forearm, struck.
    pub arm_passive: [f32; 2],
    pub arm_hit: [f32; 3],
    pub leg: f32,
    pub leg_passive: [f32; 2],
    pub leg_hit: [f32; 2],
    pub knee: f32,
    pub head_follow: f32,
    pub cull: f32,
    pub chance: f32,
    pub skip: f32,
    pub head_skip: f32,
    pub weak: f32,
    pub cooldown: f32,
    pub floor: f32,
    pub random: [f32; 2],
    pub absorb: f32,
    pub full_damage: f32,
    pub health_cap: f32,
    pub tremor: Tremor,
    pub tremor_chance: f32,
    pub tremor_delay: [f32; 2],
    /// Those who died of no hit.
    pub late_tremor: Tremor,
}

impl Config {
    pub fn read(k: &Keys) -> Config {
        let g = |key: &str, default: f32| k.float("General", key, default);
        let v = |key: &str, default: f32| k.float("Variation", key, default);
        let d = |key: &str, default: f32| k.float("Death", key, default);
        let strength = d("fDeathTremorStrength", 5.0).clamp(0.0, 50.0);
        let (lo, delay) = (v("fRandomMin", 0.55).max(0.0), d("fDeathTremorDelayMin", 0.16).max(0.0));
        Config {
            impulse: g("fImpulse", 50.0).clamp(0.0, 1000.0),
            stiffness: g("fStiffness", 156.0).clamp(1.0, 2000.0),
            damping: g("fDamping", 8.0).clamp(0.0, 200.0),
            decay: g("fDecay", 3.0).max(0.1),
            axes: [g("fPitchScale", 1.0), g("fRollScale", 0.7), g("fYawScale", 0.3)],
            max: g("fMaxDeg", 25.0).clamp(0.0, 90.0),
            max_head: g("fMaxHeadDeg", 35.0).clamp(0.0, 90.0),
            arm: g("fArmMult", 2.0),
            arm_passive: [g("fArmPassive", 0.4), g("fForearmPassive", 0.7)],
            arm_hit: [g("fClavicleHit", 0.7), g("fArmHit", 1.3), g("fForearmHit", 1.6)],
            leg: g("fLegMult", 2.0),
            leg_passive: [g("fThighPassive", 0.2), g("fCalfPassive", 0.1)],
            leg_hit: [g("fThighHit", 1.25), g("fCalfHit", 0.9)],
            knee: g("fKneeBuckleMult", 1.25),
            head_follow: g("fHeadFollow", 0.2),
            cull: g("fCullDist", 4096.0),
            chance: v("fReactionChance", 0.98),
            skip: v("fSkipChance", 0.35),
            head_skip: v("fHeadSkipChance", 0.10),
            weak: v("fSkipThreshold", 0.10),
            cooldown: v("fHitCooldown", 0.18).max(0.0),
            floor: v("fHPFloor", 0.20).clamp(0.0, 1.0),
            random: [lo, v("fRandomMax", 1.40).max(lo)],
            absorb: v("fArmorAbsorb", 0.5).clamp(0.0, 1.0),
            full_damage: v("fRefDmg", 50.0).max(1.0),
            health_cap: v("fHPCap", 200.0).max(1.0),
            tremor: Tremor { on: k.on("Death", "bEnableDeathTremor", true), seconds: d("fDeathTremorDuration", 2.4).clamp(0.0, 30.0), strength },
            tremor_chance: d("fDeathTremorChance", 1.0),
            tremor_delay: [delay, d("fDeathTremorDelayMax", 0.24).max(delay)],
            late_tremor: Tremor {
                on: k.on("Death", "bEnablePostDeathTremor", true),
                seconds: d("fPostDeathTremorDuration", 2.4).clamp(0.0, 30.0),
                strength: strength * d("fPostDeathTremorMult", 1.0).clamp(0.0, 10.0),
            },
        }
    }

    /// How much of a full kick this hit gives, `None` for a hit that is skipped. `roll`:
    /// three draws from 0 to 1.
    pub fn strength(&self, h: &Hit, roll: [f32; 3]) -> Option<f32> {
        let share = h.dealt / h.max_health.clamp(1.0, self.health_cap);
        let skip = if Part::of(h.location) == Part::Head { self.head_skip } else { self.skip };
        if roll[0] >= self.chance || (h.dealt / h.max_health.max(1.0) < self.weak && roll[1] < skip) {
            return None;
        }
        let size = (h.base / self.full_damage).max(share).clamp(self.floor, 1.0);
        let stopped = if h.base > 0.0 { (1.0 - h.dealt / h.base).clamp(0.0, 1.0) } else { 0.0 };
        Some(size * (1.0 - self.absorb * stopped) * (self.random[0] + (self.random[1] - self.random[0]) * roll[2]))
    }

    /// How much a bone takes of a hit on `struck`.
    pub fn weight(&self, struck: Part, of: Part, segment: Segment) -> f32 {
        let hit = struck == of;
        match (of, segment) {
            (Part::Head, _) => if hit { 1.0 } else { self.head_follow },
            (Part::LeftArm | Part::RightArm, Segment::Clavicle) => if hit { self.arm * self.arm_hit[0] } else { 0.0 },
            (Part::LeftArm | Part::RightArm, Segment::Upper) => self.arm * if hit { self.arm_hit[1] } else { self.arm_passive[0] },
            (Part::LeftArm | Part::RightArm, _) => self.arm * if hit { self.arm_hit[2] } else { self.arm_passive[1] },
            (Part::LeftLeg | Part::RightLeg, Segment::Upper) => self.leg * if hit { self.leg_hit[0] } else { self.leg_passive[0] },
            (Part::LeftLeg | Part::RightLeg, _) => self.leg * if hit { self.leg_hit[1] * self.knee } else { self.leg_passive[1] },
            (Part::Torso, _) => 0.0,
        }
    }

    /// The kick (radians a second, in the actor's own axes: x right, y forward, z up) that a
    /// blow along `dir` gives a bone reaching along `bone`, both unit vectors in those axes.
    pub fn kick(&self, bone: Vec3, dir: Vec3, weight: f32) -> Vec3 {
        bone.cross(dir) * Vec3::from_array(self.axes) * (weight * self.impulse * KICK).to_radians()
    }

    /// The most a bone turns, radians.
    pub fn most(&self, segment: Segment) -> f32 {
        (if segment == Segment::Head { self.max_head } else { self.max }).to_radians()
    }
}

/// One bone's turn away from its pose, as a rotation vector.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spring {
    pub turn: Vec3,
    pub speed: Vec3,
}

impl Spring {
    pub fn step(&mut self, c: &Config, dt: f32) {
        // Steps short enough for the stiffest spring the settings allow.
        const LONGEST: f32 = 1.0 / 120.0;
        let steps = (dt.clamp(0.0, 0.1) / LONGEST).ceil().max(1.0);
        let h = dt.clamp(0.0, 0.1) / steps;
        for _ in 0..steps as u32 {
            self.speed += (-c.stiffness * self.turn - c.damping * self.speed) * h;
            self.turn += self.speed * h;
        }
        let kept = (-c.decay * dt).exp();
        self.speed *= kept;
        self.turn *= kept;
    }

    pub fn still(&self) -> bool {
        self.turn.length_squared() < 1e-6 && self.speed.length_squared() < 1e-3
    }
}

/// A hit on someone, for nvforever's `hit_reactions.rs`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub actor: u32,
    /// `GetHitLocation`'s number.
    pub location: i32,
    /// Which way it went (game space).
    pub dir: [f32; 3],
    pub base: f32,
    pub dealt: f32,
    pub max_health: f32,
    pub died: bool,
}

static ON: AtomicBool = AtomicBool::new(false);
static HITS: Mutex<Vec<Hit>> = Mutex::new(Vec::new());

/// Combat's word of a hit (`crate::combat`); forgotten without the mod.
pub fn note(hit: Hit) {
    if ON.load(Ordering::Relaxed) {
        if let Ok(mut h) = HITS.lock() {
            if h.len() < MOST {
                h.push(hit);
            }
        }
    }
}

/// The hits since the last call.
pub fn take() -> Vec<Hit> {
    HITS.lock().map(|mut h| std::mem::take(&mut *h)).unwrap_or_default()
}

#[derive(Resource, Default)]
pub struct HitReactions(Watched<Config>);

impl HitReactions {
    /// `None` without the mod.
    pub fn config(&self) -> Option<&Config> {
        self.0.config.as_ref()
    }

    /// Installed with these settings (tests).
    #[doc(hidden)]
    pub fn of(config: Config) -> HitReactions {
        ON.store(true, Ordering::Relaxed);
        HitReactions(Watched { config: Some(config), ..Watched::default() })
    }
}

pub struct HitReactionsPlugin;

impl Plugin for HitReactionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HitReactions>().add_systems(Update, settings.in_set(crate::PlaySet::Ui));
    }
}

fn settings(script: Option<Res<ScriptState>>, mut state: ResMut<HitReactions>) {
    if state.bypass_change_detection().0.refresh(script.as_deref(), "hit reactions", |f| FILES.keys(f).map(|k| Config::read(&k))) {
        ON.store(state.0.config.is_some(), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Config {
        Config::read(&Keys::default())
    }

    fn hit(location: i32, base: f32, dealt: f32) -> Hit {
        Hit { actor: 1, location, dir: [0.0, 1.0, 0.0], base, dealt, max_health: 100.0, died: false }
    }

    #[test]
    fn stronger_weapons_and_thinner_armour_turn_more() {
        let c = plain();
        let s = |h: Hit| c.strength(&h, [0.0, 0.99, 0.5]).unwrap();
        assert!(s(hit(3, 50.0, 50.0)) > s(hit(3, 20.0, 20.0)));
        assert!(s(hit(3, 50.0, 50.0)) > s(hit(3, 50.0, 10.0)));
        // Never nothing, never without end.
        assert!(s(hit(3, 0.5, 0.5)) >= 0.2 * 0.9);
        assert!(s(hit(3, 5000.0, 5000.0)) <= 1.4);
    }

    #[test]
    fn weak_hits_are_skipped_by_chance_and_strong_ones_are_not() {
        let c = plain();
        assert_eq!(c.strength(&hit(0, 5.0, 5.0), [0.0, 0.2, 0.5]), None);
        assert!(c.strength(&hit(1, 5.0, 5.0), [0.0, 0.2, 0.5]).is_some(), "the head's chance is lower");
        assert!(c.strength(&hit(0, 50.0, 50.0), [0.0, 0.0, 0.5]).is_some());
        assert_eq!(c.strength(&hit(0, 50.0, 50.0), [0.99, 0.9, 0.5]), None);
    }

    #[test]
    fn the_part_struck_turns_most() {
        let c = plain();
        for (of, segment, name, _) in BONES {
            assert!(c.weight(of, of, segment) > c.weight(Part::Torso, of, segment), "{name}");
        }
    }

    #[test]
    fn a_full_blow_swings_the_arm_with_it_and_it_settles_back() {
        let c = plain();
        // An arm hanging down, struck from behind: its lower end swings forward.
        let kick = c.kick(Vec3::NEG_Z, Vec3::Y, c.weight(Part::LeftArm, Part::LeftArm, Segment::Upper));
        let mut s = Spring { speed: kick, ..Spring::default() };
        let mut most = 0.0f32;
        for i in 0..240 {
            s.step(&c, 1.0 / 60.0);
            if i < 5 {
                assert!((Quat::from_scaled_axis(s.turn) * Vec3::NEG_Z).y > 0.0);
            }
            most = most.max(s.turn.length());
        }
        assert!(most.to_degrees() > 15.0, "{}", most.to_degrees());
        assert!(s.still(), "{s:?}");
        // The same at 30 frames a second, near enough.
        let mut slow = Spring { speed: kick, ..Spring::default() };
        slow.step(&c, 1.0 / 30.0);
        let mut fast = Spring { speed: kick, ..Spring::default() };
        fast.step(&c, 1.0 / 60.0);
        fast.step(&c, 1.0 / 60.0);
        assert!((slow.turn - fast.turn).length() < 0.05);
    }

    #[test]
    fn the_stiffest_settings_do_not_run_away() {
        let c = Config { stiffness: 2000.0, damping: 200.0, ..plain() };
        let mut s = Spring { speed: Vec3::X * 50.0, ..Spring::default() };
        for _ in 0..600 {
            s.step(&c, 0.1);
            assert!(s.turn.is_finite() && s.turn.length() < 10.0);
        }
    }
}
