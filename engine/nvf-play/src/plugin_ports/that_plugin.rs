//! ThatPlugin NVSE (Nexus Mods `newvegas/mods/96976`): fixes and features around ammunition
//! [documented: the mod's page, readme and the comments of `ThatPlugin.ini`, version 0.4.6,
//! read 2026-12-28; its source was not opened]. Built are the parts it has on by default:
//!
//! - **`BallisticMelee`**: a melee or unarmed weapon with ammunition assigned spends its Ammo
//!   Use when a blow lands on someone or something, an automatic one at every blow, and the
//!   ammunition's effects count for the blow [documented]. The rounds come straight from the
//!   pack, without a magazine to reload, and without any the blow is a plain one [design]. The
//!   player's only [not built: others'].
//! - **`BottomlessClip`**: a gun whose record says a clip size of 0 has all the rounds carried
//!   ready, with no reload [documented].
//! - **`BetterRegenAmmo`**: a recharging gun is full when it is drawn from the pack
//!   (`bRegenFullChargeOnEquip`), and the "Regenerate Ammo (shots)" mod's own value says which
//!   shot is free, not always the fourth (`bFixRegenAmmoCount`) [documented].
//! - **`FixAutoFireSpin`** needs nothing: an empty automatic stops here already.
//!
//! Off in the mod and not built: `BetterCounter`, `GuidedProjectiles`, `PersistReferenceScale`,
//! `NoAmmoSwapWithoutReload`; a log line names those the file turns on.

use std::sync::RwLock;

use bevy::prelude::*;
use fnv_combat::attack::Cycle;
use fnv_combat::damage::AttackKind;
use fnv_combat::data::WeaponStats;

use super::{Files, Keys, Watched};
use crate::combat::Combat;
use crate::script::ScriptState;

pub const FILES: Files = Files { dll: "NVSE\\Plugins\\ThatPlugin-NVSE.dll", inis: &["NVSE\\Plugins\\ThatPlugin.ini"] };

/// The clip size a gun with none gets: more than anyone carries.
pub const BOTTOMLESS: u32 = 1_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub ballistic_melee: bool,
    pub bottomless: bool,
    pub full_on_equip: bool,
    pub regen_count: bool,
    /// What the file asks for that is not built.
    pub missing: Vec<&'static str>,
}

impl Config {
    pub fn read(k: &Keys) -> Config {
        let regen = k.on("BetterRegenAmmo", "bEnabled", true);
        Config {
            ballistic_melee: k.on("BallisticMelee", "bEnabled", true),
            bottomless: k.on("BottomlessClip", "bEnabled", true),
            full_on_equip: regen && k.on("BetterRegenAmmo", "bRegenFullChargeOnEquip", true),
            regen_count: regen && k.on("BetterRegenAmmo", "bFixRegenAmmoCount", true),
            missing: ["BetterCounter", "GuidedProjectiles", "PersistReferenceScale", "NoAmmoSwapWithoutReload"].into_iter().filter(|s| k.on(s, "bEnabled", false)).collect(),
        }
    }

    /// The player equips `w`, whose cycle is new; `kept`: its magazine was carried over.
    pub fn equip(&self, w: &WeaponStats, cycle: &mut Cycle, kept: bool) {
        if self.full_on_equip && cycle.regen.is_some() && !kept {
            cycle.magazine = cycle.clip_size;
        }
        if self.regen_count && w.free_shot_value >= 1.0 {
            cycle.free_every = w.free_shot_value.round() as u32;
        }
    }
}

static CONFIG: RwLock<Option<Config>> = RwLock::new(None);

/// What `read` makes of the settings; `None` without the mod.
pub fn with<R>(read: impl FnOnce(&Config) -> R) -> Option<R> {
    CONFIG.read().ok().and_then(|c| c.as_ref().map(read))
}

/// A bottomless gun's magazine is all that is carried.
pub fn magazine(magazine: u32, clip_size: u32, carried: u32) -> u32 {
    if clip_size >= BOTTOMLESS { carried } else { magazine }
}

pub struct ThatPluginPlugin;

impl Plugin for ThatPluginPlugin {
    fn build(&self, app: &mut App) {
        // Before any system of `Update` reads the guns.
        app.add_systems(First, settings.after(crate::script_input::tell_magazine).run_if(resource_exists::<Combat>));
    }
}

fn settings(script: Option<Res<ScriptState>>, mut combat: ResMut<Combat>, mut state: Local<Watched<Config>>) {
    // New guns (a game just started) need the clips too.
    let new = combat.is_added();
    if !state.refresh(script.as_deref(), "that plugin", |f| FILES.keys(f).map(|k| Config::read(&k))) && !new {
        return;
    }
    let on = state.config.as_ref().is_some_and(|c| c.bottomless);
    let changed = clips(combat.forms.weapons.values_mut(), on);
    if changed > 0 {
        info!("that plugin: {changed} guns with a clip size of 0 {}", if on { "need no reload" } else { "as they were" });
    }
    if let Some(c) = state.config.as_ref().filter(|c| !c.missing.is_empty()) {
        info!("that plugin: not built here: {}", c.missing.join(", "));
    }
    if let Ok(mut c) = CONFIG.write() {
        c.clone_from(&state.config);
    }
}

/// Give guns with a clip size of 0 a bottomless one, or take it away again.
fn clips<'a>(weapons: impl Iterator<Item = &'a mut WeaponStats>, on: bool) -> usize {
    let (from, to) = if on { (0, BOTTOMLESS) } else { (BOTTOMLESS, 0) };
    weapons.filter(|w| w.clip_size == from && w.ammo.is_some() && AttackKind::of(w) == AttackKind::Gun).map(|w| w.clip_size = to).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fnv_combat::attack::{ClipTiming, Timing};
    use fnv_combat::tuning::CombatTuning;
    use fnv_sim::FormId;

    fn cycle(w: &WeaponStats, carried: u32) -> Cycle {
        Cycle::new(w, Timing::of(w, &ClipTiming::default(), &CombatTuning::default()), false, carried)
    }

    #[test]
    fn the_files_own_defaults_are_the_parts_built() {
        let c = Config::read(&Keys::default());
        assert!(c.ballistic_melee && c.bottomless && c.full_on_equip && c.regen_count && c.missing.is_empty());
        let c = Config::read(&Keys::parse("[BetterRegenAmmo]\nbEnabled=0\n[GuidedProjectiles]\nbEnabled=1"));
        assert!(!c.full_on_equip && !c.regen_count);
        assert_eq!(c.missing, ["GuidedProjectiles"]);
    }

    #[test]
    fn a_recharging_gun_is_full_when_taken_up_but_not_when_a_mod_goes_on() {
        let c = Config::read(&Keys::default());
        let w = WeaponStats { clip_size: 20, regen_rate: 1.0, ..Default::default() };
        let mut cy = cycle(&w, 0);
        c.equip(&w, &mut cy, true);
        assert_eq!(cy.magazine, 0);
        c.equip(&w, &mut cy, false);
        assert_eq!((cy.magazine, cy.free_every), (20, 4));
        let w = WeaponStats { free_shot_value: 3.0, ..w };
        c.equip(&w, &mut cy, false);
        assert_eq!(cy.free_every, 3);
    }

    #[test]
    fn only_guns_without_a_clip_become_bottomless_and_go_back() {
        let ammo = Some(FormId(5));
        let mut all = [WeaponStats { clip_size: 0, ammo, ..Default::default() }, WeaponStats { clip_size: 6, ammo, ..Default::default() }, WeaponStats { clip_size: 0, ..Default::default() }];
        assert_eq!(clips(all.iter_mut(), true), 1);
        assert_eq!(magazine(3, all[0].clip_size, 80), 80);
        assert_eq!(magazine(3, all[1].clip_size, 80), 3);
        assert_eq!(clips(all.iter_mut(), false), 1);
        assert_eq!(all[0].clip_size, 0);
    }
}
