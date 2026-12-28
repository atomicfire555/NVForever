//! Penetrate and Ricochet (Nexus Mods `newvegas/mods/89149`): bullets go through thin cover
//! and glance off hard surfaces [documented: the mod's page and the author's answers on it,
//! read 2026-12-28; its DLL and source were not opened. Its settings file is not published
//! apart from the names of some keys, so what a key does here follows its name]. Combat asks
//! [`Config::go_on`] when a shot lands on something that is no one (`crate::combat`).
//!
//! - **Which shots** [documented]: those of guns and big guns. A shot whose base damage is
//!   under `DamageThreshold` neither goes through nor glances off [hypothesis: by the name],
//!   which leaves out each pellet of a shotgun. Explosive rounds and rockets stop as before
//!   [not built].
//! - **Kinds** by the ammunition's effect on the target's DT [documented]: armour piercing,
//!   plain, hollow point. Going through a thing or glancing off it makes a round the next
//!   softer kind [documented].
//! - **Through**: the far face within `MaxPenetrateDepth` (48, the author's advice) along the
//!   shot. The thickness counts as thickness ^ (1 + `DepthFactor`) × the material's hardness
//!   ([`hardness`]) [documented: the power; design: the hardness], over `APBuffscale` for
//!   armour piercing rounds and × `HollowBuffScale` for hollow points. The chance is
//!   `BasePenetrateChance`, 1 more for each `SpeedIncreaseStep` of speed over `SpeedThreshold`
//!   and 1 less for each `SpeedDecreaseStep` under it [hypothesis: by the names], less that
//!   thickness; the damage kept falls with it too [design].
//! - **After it**: an armour piercing round keeps its way; others swerve [documented], a little
//!   ([`SWERVE`]) [design]. The far face gets a mark [documented], without a second sound.
//! - **Glancing off**: a round that did not go through, of the plain kind 20% [documented],
//!   hollow points oftener [documented; design: 35%], armour piercing never [documented]; off
//!   stone and metal only, not from a hit nearly square on [design]. It leaves at half the angle
//!   it came in at [documented], with half its damage [design].
//! - At most [`MOST`] of either for one round [design].

use std::sync::RwLock;

use bevy::prelude::*;
use fnv_combat::data::AmmoEffect;
use fnv_combat::projectile::CombatWorld;
use fnv_combat::vec::{self, V3};

use super::{Files, Keys, Watched};
use crate::script::ScriptState;

pub const FILES: Files = Files { dll: "NVSE\\Plugins\\PenetrateAndRicochet.dll", inis: &["NVSE\\Plugins\\PeneAndRicoConfig\\PeneAndRico.ini"] };

/// How often one round goes through or glances off [design].
pub const MOST: u8 = 4;
/// How far beyond the far face the round goes on, units.
const NUDGE: f32 = 1.0;
/// Lengths the far face is looked for at, shares of the greatest depth.
const LOOKS: [f32; 4] = [0.125, 0.35, 0.65, 1.0];
/// The widest swerve of a plain round and a hollow point, radians.
const SWERVE: [f32; 2] = [0.06, 0.14];
/// A thickness that leaves nothing of the damage.
const ALL_DAMAGE: f32 = 80.0;
const LEAST_KEPT: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord)]
pub enum Round {
    Piercing,
    #[default]
    Plain,
    Hollow,
}

impl Round {
    pub fn of<'a>(effects: impl IntoIterator<Item = &'a AmmoEffect>) -> Round {
        for e in effects.into_iter().filter(|e| e.kind.as_deref() == Some("DT Mod")) {
            let by = match e.operation.as_deref() {
                Some("Add") => e.value,
                Some("Subtract") => -e.value,
                _ => e.value - 1.0,
            };
            if by < 0.0 {
                return Round::Piercing;
            } else if by > 0.0 {
                return Round::Hollow;
            }
        }
        Round::Plain
    }

    fn softer(self) -> Round {
        if self == Round::Piercing { Round::Plain } else { Round::Hollow }
    }
}

/// What a round has been through already.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Past {
    /// The share of its damage it has left.
    pub kept: f32,
    pub times: u8,
    /// What it has become; its ammunition's kind until it has been through something.
    pub round: Option<Round>,
}

impl Default for Past {
    fn default() -> Self {
        Past { kept: 1.0, times: 0, round: None }
    }
}

/// A shot as it lands.
#[derive(Debug, Clone, Copy)]
pub struct Landed {
    pub point: V3,
    pub dir: V3,
    pub normal: V3,
    /// Its impact material (`fnv_combat::fx::impact_material`).
    pub material: &'static str,
    /// The base damage of one round, and its speed.
    pub damage: f32,
    pub speed: f32,
    pub round: Round,
    pub past: Past,
}

/// How it goes on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Onward {
    pub from: V3,
    pub dir: V3,
    pub past: Past,
    /// Where it came out of the thing and that face's normal; `None` when it glanced off.
    pub out: Option<(V3, V3)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    pub ricochets: bool,
    pub damage: f32,
    pub speed: f32,
    pub speed_up_step: f32,
    pub speed_down_step: f32,
    pub chance: f32,
    pub depth_factor: f32,
    pub depth: f32,
    pub piercing: f32,
    pub hollow: f32,
}

impl Config {
    pub fn read(k: &Keys) -> Config {
        let sections = k.sections();
        // The file's sections are not published: a key counts wherever it stands.
        let v = |key: &str, default: f32| sections.iter().find(|s| k.text(s, key).is_some()).map_or(default, |s| k.float(s, key, default));
        Config {
            ricochets: v("EnableRicochet", 1.0) != 0.0,
            damage: v("DamageThreshold", 12.0),
            speed: v("SpeedThreshold", 21760.0),
            speed_up_step: v("SpeedIncreaseStep", 1000.0).max(1.0),
            speed_down_step: v("SpeedDecreaseStep", 500.0).max(1.0),
            chance: v("BasePenetrateChance", 75.0),
            depth_factor: v("DepthFactor", 0.1).clamp(-0.9, 5.0),
            depth: v("MaxPenetrateDepth", 48.0).clamp(0.0, 512.0),
            piercing: v("APBuffscale", 1.5).max(0.01),
            hollow: v("HollowBuffScale", 1.5).max(0.01),
        }
    }

    /// Whether and how the shot goes on. `roll` gives draws from 0 to 1.
    pub fn go_on(&self, s: &Landed, world: &dyn CombatWorld, roll: &mut dyn FnMut() -> f32) -> Option<Onward> {
        if s.past.times >= MOST || s.damage * s.past.kept < self.damage {
            return None;
        }
        self.through(s, world, roll).or_else(|| self.glance(s, roll))
    }

    fn through(&self, s: &Landed, world: &dyn CombatWorld, roll: &mut dyn FnMut() -> f32) -> Option<Onward> {
        let hard = hardness(s.material)?;
        let (thick, normal) = LOOKS.iter().find_map(|share| far_face(world, s.point, s.dir, share * self.depth))?;
        let counts = thick.powf(1.0 + self.depth_factor)
            * hard
            * match s.round {
                Round::Piercing => 1.0 / self.piercing,
                Round::Plain => 1.0,
                Round::Hollow => self.hollow,
            };
        let over = s.speed - self.speed;
        // A speed of 0: found at once, as fast as any.
        let by_speed = if s.speed <= 0.0 { 0.0 } else { over / if over > 0.0 { self.speed_up_step } else { self.speed_down_step } };
        if roll() * 100.0 >= self.chance + by_speed - counts {
            return None;
        }
        let swerve = match s.round {
            Round::Piercing => 0.0,
            Round::Plain => SWERVE[0],
            Round::Hollow => SWERVE[1],
        };
        let out = vec::add(s.point, vec::scale(s.dir, thick));
        Some(Onward {
            from: vec::add(out, vec::scale(s.dir, NUDGE)),
            dir: swerved(s.dir, swerve * roll(), std::f32::consts::TAU * roll()),
            past: Past { kept: s.past.kept * (1.0 - counts / ALL_DAMAGE).clamp(LEAST_KEPT, 1.0), times: s.past.times + 1, round: Some(s.round.softer()) },
            out: Some((out, normal)),
        })
    }

    fn glance(&self, s: &Landed, roll: &mut dyn FnMut() -> f32) -> Option<Onward> {
        let chance = match s.round {
            Round::Piercing => return None,
            Round::Plain => 0.2,
            Round::Hollow => 0.35,
        };
        if !self.ricochets || !matches!(s.material, "stone" | "metal" | "hollow_metal") {
            return None;
        }
        // The angle between the shot and the surface, 0 along it.
        let into = -vec::dot(s.dir, s.normal);
        if !(0.0..0.85).contains(&into) || roll() >= chance {
            return None;
        }
        let along = vec::normalize(vec::add(s.dir, vec::scale(s.normal, into)));
        let angle = into.asin() * 0.5;
        let dir = vec::normalize(vec::add(vec::scale(along, angle.cos()), vec::scale(s.normal, angle.sin())));
        Some(Onward {
            from: vec::add(s.point, vec::scale(s.normal, NUDGE)),
            dir,
            past: Past { kept: s.past.kept * 0.5, times: s.past.times + 1, round: Some(s.round.softer()) },
            out: None,
        })
    }
}

/// How hard a material is to go through; `None`: not at all [design].
fn hardness(material: &str) -> Option<f32> {
    match material {
        "glass" | "cloth" | "grass" => Some(0.3),
        "organic" | "organic_bug" => Some(0.5),
        "wood" => Some(0.6),
        "hollow_metal" => Some(0.8),
        "dirt" => Some(1.5),
        "stone" => Some(1.7),
        "metal" => Some(2.2),
        _ => None,
    }
}

/// The face the shot would come out of, looked for from `reach` beyond where it went in: how
/// far through, and its normal. `None` when nothing but the near face is there (inside a
/// thicker thing, or the ground).
fn far_face(world: &dyn CombatWorld, point: V3, dir: V3, reach: f32) -> Option<(f32, V3)> {
    let beyond = vec::add(point, vec::scale(dir, reach));
    // From inside a solid shape the ray meets it where it starts.
    let h = world.cover_ray(beyond, point).filter(|h| h.distance > 0.05)?;
    let thick = reach - h.distance;
    (thick > 0.2 && vec::dot(h.normal, dir) > 0.0).then_some((thick, h.normal))
}

/// `dir` turned by `angle` towards the side `around` picks.
fn swerved(dir: V3, angle: f32, around: f32) -> V3 {
    let up = if dir[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let side = vec::normalize(cross(dir, up));
    let other = cross(side, dir);
    let to = vec::add(vec::scale(side, around.cos()), vec::scale(other, around.sin()));
    vec::normalize(vec::add(vec::scale(dir, angle.cos()), vec::scale(to, angle.sin())))
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

static CONFIG: RwLock<Option<Config>> = RwLock::new(None);

/// The settings, `None` without the mod.
pub fn config() -> Option<Config> {
    CONFIG.read().ok().and_then(|c| *c)
}

pub struct PenetratePlugin;

impl Plugin for PenetratePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, settings.in_set(crate::PlaySet::Ui));
    }
}

fn settings(script: Option<Res<ScriptState>>, mut state: Local<Watched<Config>>) {
    if state.refresh(script.as_deref(), "penetrate and ricochet", |f| FILES.keys(f).map(|k| Config::read(&k))) {
        if let Ok(mut c) = CONFIG.write() {
            *c = state.config;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fnv_combat::projectile::{ActorId, WorldHit};

    /// A wall across y from 0 to `thick`; solid shapes stop a ray at its start inside them.
    struct Wall {
        thick: f32,
        solid: bool,
    }

    impl CombatWorld for Wall {
        fn ray(&self, from: V3, to: V3, _: &[ActorId]) -> Option<WorldHit> {
            let hit = |y: f32, n: f32| WorldHit { point: [0.0, y, 0.0], normal: [0.0, n, 0.0], distance: (from[1] - y).abs(), actor: None, part: None, object: None, small_transparent: false, material: None };
            let inside = from[1] > 0.0 && from[1] < self.thick;
            if inside && self.solid {
                return Some(hit(from[1], 1.0));
            }
            if from[1] >= self.thick && to[1] < self.thick {
                return Some(hit(self.thick, 1.0));
            }
            (from[1] > 0.0 && to[1] <= 0.0).then(|| hit(0.0, -1.0))
        }

        fn actors_near(&self, _: V3, _: f32) -> Vec<(ActorId, V3)> {
            Vec::new()
        }
    }

    fn shot(material: &'static str, round: Round) -> Landed {
        Landed { point: [0.0; 3], dir: [0.0, 1.0, 0.0], normal: [0.0, -1.0, 0.0], material, damage: 40.0, speed: 0.0, round, past: Past::default() }
    }

    fn plain() -> Config {
        Config::read(&Keys::default())
    }

    #[test]
    fn a_plank_is_gone_through_and_costs_some_damage() {
        for solid in [false, true] {
            let on = plain().go_on(&shot("wood", Round::Plain), &Wall { thick: 4.0, solid }, &mut || 0.0).expect("through");
            assert!(on.from[1] > 4.0 && on.from[1] < 6.0, "{on:?}");
            assert_eq!(on.out, Some(([0.0, 4.0, 0.0], [0.0, 1.0, 0.0])));
            assert!(on.past.kept > 0.8 && on.past.kept < 1.0);
            assert_eq!(on.past.round, Some(Round::Hollow));
        }
    }

    #[test]
    fn a_thick_wall_the_ground_and_a_weak_round_stop_it() {
        let c = plain();
        for solid in [false, true] {
            assert_eq!(c.go_on(&shot("stone", Round::Plain), &Wall { thick: 200.0, solid }, &mut || 0.0), None);
        }
        assert_eq!(c.go_on(&Landed { damage: 6.0, ..shot("wood", Round::Plain) }, &Wall { thick: 4.0, solid: true }, &mut || 0.0), None);
        let worn = Past { times: MOST, ..Past::default() };
        assert_eq!(c.go_on(&Landed { past: worn, ..shot("wood", Round::Plain) }, &Wall { thick: 4.0, solid: true }, &mut || 0.0), None);
    }

    #[test]
    fn piercing_rounds_go_deeper_and_straight_on() {
        let c = plain();
        let wall = Wall { thick: 16.0, solid: true };
        let kept = |r| c.go_on(&shot("stone", r), &wall, &mut || 0.0).map(|o| o.past.kept);
        assert!(kept(Round::Piercing) > kept(Round::Plain) && kept(Round::Plain) > kept(Round::Hollow));
        let on = c.go_on(&shot("wood", Round::Piercing), &wall, &mut || 0.3).unwrap();
        assert_eq!(on.dir, [0.0, 1.0, 0.0]);
        assert_ne!(c.go_on(&shot("wood", Round::Plain), &wall, &mut || 0.3).unwrap().dir, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_grazing_shot_leaves_stone_at_half_its_angle() {
        let c = plain();
        let (sin, cos) = 0.5f32.sin_cos();
        let s = Landed { dir: [cos, sin, 0.0], ..shot("stone", Round::Plain) };
        let wall = Wall { thick: 500.0, solid: true };
        let on = c.go_on(&s, &wall, &mut || 0.1).expect("glances off");
        assert!(((-on.dir[1]).asin() - 0.25).abs() < 1e-3, "{on:?}");
        assert!(on.out.is_none() && on.dir[0] > 0.0);
        assert_eq!(c.go_on(&s, &wall, &mut || 0.5), None, "one in five");
        assert_eq!(c.go_on(&Landed { round: Round::Piercing, ..s }, &wall, &mut || 0.1), None);
        assert_eq!(c.go_on(&Landed { material: "wood", ..s }, &wall, &mut || 0.1), None);
        assert_eq!(c.go_on(&shot("stone", Round::Plain), &wall, &mut || 0.1), None, "square on");
    }

    #[test]
    fn the_kind_is_the_ammunitions_effect_on_dt() {
        let e = |kind, op, v| AmmoEffect::from_numeric(kind, op, v);
        assert_eq!(Round::of(&[e(2, 2, 15.0)]), Round::Piercing);
        assert_eq!(Round::of(&[e(0, 1, 1.75), e(2, 1, 3.0)]), Round::Hollow);
        assert_eq!(Round::of(&[e(0, 1, 1.15)]), Round::Plain);
        assert_eq!(Round::of(&[]), Round::Plain);
    }

    #[test]
    fn settings_count_in_any_section() {
        let c = Config::read(&Keys::parse("[PenetrateGeneral]\nMaxPenetrateDepth=20\n[Whatever]\nBasePenetrateChance=50"));
        assert_eq!((c.depth, c.chance, c.damage), (20.0, 50.0, 12.0));
    }
}
