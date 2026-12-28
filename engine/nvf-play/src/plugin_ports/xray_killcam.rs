//! Sniper Elite Killcam (`XRayKillcamNVSE`): the player's kills, and some of the player's
//! criticals and cripples, show the wound in a slowed close-up with the bones and organs in it
//! [documented: the mod's page, read 2026-12-28]. This module has the settings, picks the hits
//! and holds the camera's place; `crate::kill_cam` runs it as one of its cameras, so the clock,
//! the hidden HUD, the held controls and the cancel key are that module's. nvforever's
//! `xray_killcam.rs` draws the picture.
//!
//! - Only the player's own hits count, never a blast's [documented].
//! - `Kills`, `Cripples`, `Criticals` and `EveryHit`: a chance in percent each (100, 50, 25,
//!   0) [documented]; the page says that they were switches before 1.1.0, so 1 is always
//!   [hypothesis]. The page gives no section names, so a key counts in any section.
//! - `Torso`, `Legs`, `Arms`; the head always. `FeralGhouls`, `SuperMutants`: nightkin are
//!   super mutants; a behemoth opens on the head and the legs alone [documented]. Any other
//!   creature has the engine's ordinary kill camera.
//! - `Duration` (4 s), `ImpactSpeed` (0.3), `CloseUpDistance` (28 units), `CloseUpOrbit` (20
//!   degrees a second), `KillSeverity` (1.8), `BloodSpray`, `BloodAmount` (1.5) [documented].
//! - The drawing's own shapes are made in code: the mod's anatomy files are not read.
//! - Left out: the bullet camera of 1.1.0 (`crate::kill_cam` has the masters' own shots), the
//!   mod's sound folders, the small extra view, horses.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use bevy::prelude::*;

use super::{Files, Keys, Watched};
use crate::script::ScriptState;

pub const FILES: Files = Files { dll: "NVSE\\Plugins\\XRayKillcamNVSE.dll", inis: &["Config\\XRayKillcamNVSE.ini", "NVSE\\Plugins\\XRayKillcamNVSE.ini"] };

/// Hits kept for a frame at most.
const MOST: usize = 32;

/// Who was hit, as far as the picture goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    Person,
    Ghoul,
    Mutant,
    Behemoth,
    Other,
}

impl Body {
    /// From a creature's type (CREA DATA), `None` for a person.
    pub fn of(creature_type: Option<i64>) -> Body {
        match creature_type {
            None => Body::Person,
            Some(4) => Body::Mutant,
            Some(5) => Body::Ghoul,
            Some(7) => Body::Behemoth,
            Some(_) => Body::Other,
        }
    }
}

/// What made the wound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Blow {
    /// A round of this radius, game units.
    Round(f32),
    /// A blade.
    Cut,
    /// A club or a fist.
    Crush,
}

/// The round's radius for a hit's damage: a pistol's to a big rifle's, twice as large as life
/// so that it is seen [design].
pub fn round_radius(damage: f32) -> f32 {
    (0.35 + damage.max(0.0) / 160.0).min(1.0)
}

/// Whether a melee weapon cuts, by what its editor ID calls it [design].
pub fn cuts(name: &str) -> bool {
    const BLADES: [&str; 17] = ["blade", "sword", "katana", "machete", "knife", "spear", "axe", "chainsaw", "claw", "gladius", "cleaver", "razor", "lance", "shishkebab", "ripper", "hatchet", "bumper"];
    let name = name.to_ascii_lowercase();
    BLADES.iter().any(|b| name.contains(b))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub actor: u32,
    pub body: Body,
    /// `GetHitLocation`'s number.
    pub location: i32,
    /// Where it struck and which way it went (game space).
    pub at: [f32; 3],
    pub dir: [f32; 3],
    pub blow: Blow,
    pub died: bool,
    pub crippled: bool,
    pub critical: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    /// Chances, 0 to 1.
    pub kills: f32,
    pub cripples: f32,
    pub criticals: f32,
    pub every_hit: f32,
    pub melee: bool,
    pub torso: bool,
    pub legs: bool,
    pub arms: bool,
    pub ghouls: bool,
    pub mutants: bool,
    /// 0: none.
    pub blood: f32,
    pub severity: f32,
    pub cinematic: bool,
    pub seconds: f32,
    pub clock: f32,
    pub close_up: bool,
    pub distance: f32,
    /// Degrees a second.
    pub orbit: f32,
}

impl Config {
    pub fn read(k: &Keys) -> Config {
        let sections = k.sections();
        // A key in any section, with or without its type's letter.
        let find = |key: &str| {
            sections.iter().find_map(|s| ["", "b", "f", "i"].iter().find_map(|p| k.text(s, &format!("{p}{key}")).and_then(super::number)))
        };
        let num = |key: &str, default: f32, (low, high): (f32, f32)| find(key).unwrap_or(default).clamp(low, high);
        let on = |key: &str| find(key).is_none_or(|v| v != 0.0);
        let chance = |key: &str, default: f32| match find(key) {
            Some(v) if v == 1.0 => 1.0,
            v => (v.unwrap_or(default) / 100.0).clamp(0.0, 1.0),
        };
        Config {
            kills: chance("Kills", 100.0),
            cripples: chance("Cripples", 50.0),
            criticals: chance("Criticals", 25.0),
            every_hit: chance("EveryHit", 0.0),
            melee: on("Melee"),
            torso: on("Torso"),
            legs: on("Legs"),
            arms: on("Arms"),
            ghouls: on("FeralGhouls"),
            mutants: on("SuperMutants"),
            blood: if on("BloodSpray") { num("BloodAmount", 1.5, (0.0, 4.0)) } else { 0.0 },
            severity: num("KillSeverity", 1.8, (1.0, 3.0)),
            cinematic: find("Cinematic").or_else(|| ["Enabled", "bEnabled"].iter().find_map(|e| k.text("Cinematic", e)).and_then(super::number)).is_none_or(|v| v != 0.0),
            seconds: num("Duration", 4.0, (0.5, 10.0)),
            clock: num("ImpactSpeed", 0.3, (0.05, 1.0)),
            close_up: on("CloseUp"),
            distance: num("CloseUpDistance", 28.0, (12.0, 120.0)),
            orbit: num("CloseUpOrbit", 20.0, (-180.0, 180.0)),
        }
    }

    /// Whether this hit shows its wound; `roll`: a draw from 0 to 1.
    pub fn shows(&self, h: &Hit, roll: f32) -> bool {
        let head = matches!(h.location, 1 | 2 | 13);
        let part = match h.location {
            1 | 2 | 13 => true,
            0 => self.torso,
            3..=6 => self.arms,
            7..=12 => self.legs,
            _ => false,
        };
        let body = match h.body {
            Body::Person => true,
            Body::Ghoul => self.ghouls,
            Body::Mutant => self.mutants,
            Body::Behemoth => self.mutants && (head || matches!(h.location, 7..=12)),
            Body::Other => false,
        };
        let kind = matches!(h.blow, Blow::Round(_)) || self.melee;
        // The best of the chances it has.
        let chance = [(h.died, self.kills), (h.crippled, self.cripples), (h.critical, self.criticals), (true, self.every_hit)]
            .into_iter()
            .filter(|c| c.0)
            .fold(0.0f32, |a, c| a.max(c.1));
        part && body && kind && roll < chance
    }
}

static ON: AtomicBool = AtomicBool::new(false);
static HITS: Mutex<Vec<Hit>> = Mutex::new(Vec::new());

/// Whether the mod is installed: combat asks before it works a hit out.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Combat's word of a hit of the player's (`crate::combat`).
pub fn note(hit: Hit) {
    if on() {
        if let Ok(mut h) = HITS.lock() {
            if h.len() < MOST {
                h.push(hit);
            }
        }
    }
}

/// The wound shown now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    pub hit: Hit,
    /// Counts the wounds shown.
    pub serial: u32,
    /// Real seconds it has been shown, of so many.
    pub real: f32,
    pub seconds: f32,
    /// Where the wound is now and which way it runs (game space): the drawing moves them with
    /// the bone it is in.
    pub at: Vec3,
    pub dir: Vec3,
    /// The side the camera stands on, 1 or -1.
    pub side: f32,
}

#[derive(Resource, Default)]
pub struct XRayKillcam {
    config: Watched<Config>,
    pub shown: Option<Shown>,
    serial: u32,
}

impl XRayKillcam {
    /// `None` without the mod.
    pub fn config(&self) -> Option<&Config> {
        self.config.config.as_ref()
    }

    /// Installed with these settings (tests).
    #[doc(hidden)]
    pub fn of(config: Config) -> XRayKillcam {
        XRayKillcam { config: Watched { config: Some(config), ..Watched::default() }, ..default() }
    }

    /// The first of the hits since the last call that shows its wound; a kill before others.
    /// `roll` draws from 0 to 1.
    pub fn pick(&self, mut roll: impl FnMut() -> f32) -> Option<Hit> {
        let mut hits = HITS.lock().map(|mut h| std::mem::take(&mut *h)).unwrap_or_default();
        let c = self.config()?;
        hits.sort_by_key(|h| !h.died);
        hits.into_iter().find(|h| c.shows(h, roll()))
    }

    /// Show this wound from now on.
    pub fn start(&mut self, hit: Hit, side: f32) {
        let Some(c) = self.config() else { return };
        let seconds = c.seconds;
        self.serial += 1;
        self.shown = Some(Shown { hit, serial: self.serial, real: 0.0, seconds, at: Vec3::from_array(hit.at), dir: Vec3::from_array(hit.dir).normalize_or(Vec3::Y), side });
    }

    /// `dt` real seconds more; over after its time.
    pub fn step(&mut self, dt: f32) {
        if let Some(s) = self.shown.as_mut() {
            s.real += dt;
            if s.real >= s.seconds {
                self.shown = None;
            }
        }
    }

    /// Where the close-up stands and what it looks at (game space): beside the wound's way,
    /// going round it.
    pub fn close_up(&self) -> Option<(Vec3, Vec3)> {
        let (c, s) = (self.config()?, self.shown.as_ref()?);
        c.close_up.then(|| close_up(c, s))
    }
}

/// How deep in the body the close-up looks, units along the wound's way [design].
const LOOK_DEEP: f32 = 5.0;

/// Where the close-up of a wound would begin and what it looks at, on `side`.
pub fn stands(c: &Config, hit: &Hit, side: f32) -> (Vec3, Vec3) {
    let dir = Vec3::from_array(hit.dir).normalize_or(Vec3::Y);
    close_up(c, &Shown { hit: *hit, serial: 0, real: c.seconds * 0.5, seconds: c.seconds, at: Vec3::from_array(hit.at), dir, side })
}

fn close_up(c: &Config, s: &Shown) -> (Vec3, Vec3) {
    let look = s.at + s.dir * LOOK_DEEP;
    // Level, across the way the hit went; a hit from straight above is seen from the south.
    let across = s.dir.cross(Vec3::Z).normalize_or(-Vec3::Y) * s.side;
    // Half of the turn before the middle of the time, half after, so it is square on then.
    let turn = (c.orbit * (s.real - s.seconds * 0.5)).to_radians();
    let way = Quat::from_rotation_z(turn) * across;
    (look + (way + Vec3::Z * 0.22).normalize() * c.distance, look)
}

pub struct XRayKillcamPlugin;

impl Plugin for XRayKillcamPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<XRayKillcam>().add_systems(Update, settings.in_set(crate::PlaySet::Ui));
    }
}

fn settings(script: Option<Res<ScriptState>>, mut state: ResMut<XRayKillcam>) {
    if state.bypass_change_detection().config.refresh(script.as_deref(), "x-ray killcam", |f| FILES.keys(f).map(|k| Config::read(&k))) {
        ON.store(state.config.config.is_some(), Ordering::Relaxed);
        if state.config.config.is_none() {
            state.shown = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(location: i32) -> Hit {
        Hit { actor: 1, body: Body::Person, location, at: [0.0; 3], dir: [0.0, 1.0, 0.0], blow: Blow::Round(0.5), died: true, crippled: false, critical: false }
    }

    #[test]
    fn kills_always_show_and_cripples_and_criticals_by_chance() {
        let c = Config::read(&Keys::default());
        assert!(c.shows(&hit(1), 0.99) && c.shows(&hit(0), 0.99) && c.shows(&hit(8), 0.0));
        let alive = |crippled, critical| Hit { died: false, crippled, critical, ..hit(4) };
        assert!(c.shows(&alive(true, false), 0.49) && !c.shows(&alive(true, false), 0.51));
        assert!(c.shows(&alive(false, true), 0.24) && !c.shows(&alive(false, true), 0.26));
        assert!(!c.shows(&alive(false, false), 0.0));
        // Nothing for the weapon in a hand or no part at all.
        assert!(!c.shows(&hit(14), 0.0) && !c.shows(&hit(-1), 0.0));
    }

    #[test]
    fn blades_cut_and_clubs_do_not() {
        assert!(cuts("WeapNVMachete") && cuts("WeapCombatKnife") && !cuts("WeapBaseballBat") && !cuts("WeapPowerFist"));
    }

    #[test]
    fn creatures_and_parts_go_by_their_switches() {
        let of = |body, location| Hit { body, ..hit(location) };
        let c = Config::read(&Keys::default());
        assert!(c.shows(&of(Body::of(Some(5)), 0), 0.0) && c.shows(&of(Body::of(Some(4)), 0), 0.0));
        assert!(!c.shows(&of(Body::of(Some(7)), 0), 0.0) && c.shows(&of(Body::of(Some(7)), 9), 0.0));
        assert!(!c.shows(&of(Body::of(Some(2)), 1), 0.0));
        let c = Config::read(&Keys::parse("[Creatures]\nFeralGhouls=0\n[Parts]\nbTorso=0\n[Triggers]\nMelee=0\nKills=1"));
        assert!(!c.shows(&of(Body::Ghoul, 1), 0.0) && !c.shows(&hit(0), 0.0) && c.shows(&hit(1), 0.99));
        assert!(!c.shows(&Hit { blow: Blow::Cut, ..hit(1) }, 0.0));
    }

    #[test]
    fn the_close_up_goes_round_the_wound_at_its_distance() {
        let mut x = XRayKillcam::of(Config::read(&Keys::default()));
        x.start(Hit { at: [100.0, 50.0, 90.0], ..hit(0) }, 1.0);
        let (a, look) = x.close_up().unwrap();
        assert!((a.distance(look) - 28.0).abs() < 1e-3 && look == Vec3::new(100.0, 55.0, 90.0));
        x.step(2.0);
        let (b, _) = x.close_up().unwrap();
        // Square on in the middle of its time: across the way the round went.
        assert!((b - look).y.abs() < 1e-3, "{b:?}");
        assert!((a - look).truncate().angle_to((b - look).truncate()).to_degrees().abs() > 39.0);
        x.step(2.1);
        assert!(x.shown.is_none() && x.close_up().is_none());
    }
}
