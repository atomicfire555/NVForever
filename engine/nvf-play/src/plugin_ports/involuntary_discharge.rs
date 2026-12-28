//! Involuntary Discharge (Nexus Mods `newvegas/mods/97308`): a gun that falls out of a dead
//! or disarmed actor's hand may go off as it lands [documented: the mod's page, readme and
//! the comments of `InvoluntaryDischargeNVSE.ini`, version 1.0.1, read 2026-12-28].
//!
//! - **Which guns**: a weapon with a projectile and ammunition that left a hand by death or
//!   disarming ([`WeaponBroken`] with its reference). What the player drops from the inventory
//!   never fires [documented: `bIgnorePlayerDrops`, on by default]; with that off it still does
//!   not here, and neither does a script's drop [not built].
//! - **When**: at its body's first touch of anything but the one who dropped it [documented].
//! - **The odds** [documented: a worn weapon likelier, a high Luck less, `fLuckWeight` how much
//!   Luck matters; design: the figures, 25% for a perfect gun rising to 75% for a ruined one,
//!   less `fLuckWeight` points for each point of Luck over 5]. `bGuaranteedFire`: every one, and
//!   actors always drop their weapon at death ([`always_drops`], read by `crate::combat`).
//! - **The shots**: one, an automatic 1 to `iBurstCap` (never more than its magazine holds)
//!   `iShotSpacingMs` apart, whatever the game's time does [documented]. Each is an ordinary shot
//!   of the dropper's ([`ActorFire`]) out of the gun's `ProjectileNode` the way it points at that
//!   moment, so its sound, flash, bullet, damage and who hears it are the engine's own.
//! - **The kick**: `fBaseKick` + `fKickPerAmmoWeight` × the round's weight against the shot
//!   [documented; design: read as the gun's change of speed in units a second].
//! - A guest's game in co-op fires none: the weapon is the host's ([`WeaponBroken::dropped`] is
//!   empty there).

use std::sync::atomic::{AtomicBool, Ordering};

use bevy::prelude::*;
use fnv_combat::rng::SplitMix;
use fnv_phys::Owner;
use fnv_sim::FormId;

use super::{Files, Keys, Watched};
use crate::combat::{actor_av, ActorFire, Combat, ShotsLeaveSpace, TakeScriptChanges, Taken, WeaponBroken};
use crate::phys::PhysState;
use crate::script::{with_world, ScriptState};
use crate::sim::SimState;

pub const FILES: Files = Files { dll: "NVSE\\Plugins\\InvoluntaryDischargeNVSE.dll", inis: &["Config\\InvoluntaryDischargeNVSE.ini"] };

/// How long a dropped gun is watched for its landing, seconds [design].
const WATCH: f32 = 8.0;
/// How long it has left the hand before a touch counts [design].
const CLEAR: f32 = 0.08;
/// The most speed a kick gives, units a second [design].
const MOST_KICK: f32 = 400.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub combat_only: bool,
    pub guaranteed: bool,
    pub burst_cap: u32,
    pub spacing: f32,
    pub base_kick: f32,
    pub kick_per_weight: f32,
    pub luck_weight: f32,
}

impl Config {
    pub fn read(k: &Keys) -> Config {
        Config {
            combat_only: k.on("Main", "bCombatOnly", false),
            guaranteed: k.on("Main", "bGuaranteedFire", false),
            burst_cap: k.int("Main", "iBurstCap", 8).clamp(1, 255) as u32,
            spacing: (k.float("Main", "iShotSpacingMs", 100.0) / 1000.0).clamp(0.01, 10.0),
            base_kick: k.float("Main", "fBaseKick", 85.0).max(0.0),
            kick_per_weight: k.float("Main", "fKickPerAmmoWeight", 10.0).max(0.0),
            luck_weight: k.float("Main", "fLuckWeight", 1.9),
        }
    }

    /// The chance, 0 to 1, that a gun of `condition` (0 to 1) dropped by someone of `luck` fires.
    pub fn chance(&self, condition: f32, luck: f32) -> f32 {
        if self.guaranteed {
            return 1.0;
        }
        ((25.0 + 50.0 * (1.0 - condition.clamp(0.0, 1.0)) - self.luck_weight * (luck - 5.0)) / 100.0).clamp(0.0, 1.0)
    }

    /// How many rounds go: one, or an automatic's burst by `roll` (0 to 1).
    pub fn rounds(&self, automatic: bool, clip: u32, roll: f32) -> u32 {
        if !automatic {
            return 1;
        }
        let most = self.burst_cap.min(clip.max(1));
        1 + ((roll * most as f32) as u32).min(most - 1)
    }

    pub fn kick(&self, ammo_weight: f32) -> f32 {
        (self.base_kick + self.kick_per_weight * ammo_weight.max(0.0)).min(MOST_KICK)
    }
}

static ALWAYS_DROPS: AtomicBool = AtomicBool::new(false);

/// Whether the mod has every actor drop its weapon at death (`bGuaranteedFire`).
pub fn always_drops() -> bool {
    ALWAYS_DROPS.load(Ordering::Relaxed)
}

/// A gun on its way to the ground, or going off.
#[derive(Debug, Clone)]
struct Falling {
    gun: FormId,
    weapon: FormId,
    dropper: FormId,
    age: f32,
    /// Shots still to come and the time to the next; `None` until it has landed.
    firing: Option<(u32, f32)>,
}

#[derive(Default)]
struct Dropped {
    guns: Vec<Falling>,
    rng: Option<SplitMix>,
}

pub struct InvoluntaryDischargePlugin;

impl Plugin for InvoluntaryDischargePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Discharge>()
            .add_systems(Update, settings.in_set(crate::PlaySet::Ui))
            // After the frame's physics and what combat takes from the scripts, before the
            // actors' shots are read.
            .add_systems(
                Update,
                go_off.after(crate::PlaySet::Physics).after(TakeScriptChanges::BeforeAttacks(Taken::Armor)).after(ShotsLeaveSpace).before(crate::combat::CombatSteps).run_if(crate::coop_hold::world_steps).run_if(crate::seamless::world_runs).run_if(resource_exists::<Combat>).run_if(resource_exists::<PhysState>),
            );
    }
}

#[derive(Resource, Default)]
struct Discharge(Watched<Config>);

fn settings(script: Option<Res<ScriptState>>, mut state: ResMut<Discharge>) {
    if state.bypass_change_detection().0.refresh(script.as_deref(), "involuntary discharge", |f| FILES.keys(f).map(|k| Config::read(&k))) {
        ALWAYS_DROPS.store(state.0.config.as_ref().is_some_and(|c| c.guaranteed), Ordering::Relaxed);
    }
}

fn go_off(
    state: Res<Discharge>,
    real: Res<Time<Real>>,
    c: Res<Combat>,
    (mut sim, mut script, mut phys): (ResMut<SimState>, Option<ResMut<ScriptState>>, ResMut<PhysState>),
    mut dropped: MessageReader<WeaponBroken>,
    mut fire: MessageWriter<ActorFire>,
    mut d: Local<Dropped>,
) {
    let Some(config) = state.0.config.as_ref() else {
        dropped.clear();
        d.guns.clear();
        return;
    };
    for w in dropped.read() {
        let Some(gun) = w.dropped else { continue };
        let is_gun = c.forms.weapons.get(&w.weapon).is_some_and(|s| s.ammo.is_some()) && sim.forms.item(w.weapon).is_some_and(|i| !i.thrown) && c.forms.chain(w.weapon, None).is_some_and(|x| x.projectile.is_some());
        let dropper = FormId(w.form_id);
        let fighting = || script.as_deref().and_then(|s| s.rt.as_ref()).is_some_and(|rt| rt.game.player_in_combat() || rt.game.fighting_target_of(dropper).is_some());
        if is_gun && (!config.combat_only || fighting()) {
            d.guns.push(Falling { gun, weapon: w.weapon, dropper, age: 0.0, firing: None });
        }
    }
    if d.guns.is_empty() {
        return;
    }
    // Wall-clock time [documented]; a hitch counts as a tenth of a second.
    let dt = real.delta_secs().min(0.1);
    let d = &mut *d;
    let rng = d.rng.get_or_insert(SplitMix(0x1D15_C4A6));
    d.guns.retain_mut(|g| {
        g.age += dt;
        // Taken, or in a place that is no longer loaded.
        if sim.world.peek(g.gun).is_none_or(|s| s.deleted()) || (g.age > WATCH && g.firing.is_none()) {
            return false;
        }
        if g.firing.is_none() {
            if g.age < CLEAR || !lands(&phys, g.gun, g.dropper) {
                return true;
            }
            let condition = sim.world.peek(g.gun).and_then(|s| s.extra.condition).unwrap_or(1.0);
            let luck = actor_av(script.as_deref_mut(), &mut sim, g.dropper, fnv_game::actor_values::LUCK).unwrap_or(5.0);
            let chance = config.chance(condition, luck);
            if rng.next_f32() >= chance {
                debug!("involuntary discharge: {} lands and stays quiet ({:.0}%)", g.gun, chance * 100.0);
                return false;
            }
            let rounds = c.forms.weapons.get(&g.weapon).map_or(1, |w| config.rounds(w.automatic, w.clip_size, rng.next_f32()));
            info!("involuntary discharge: {} lands and fires {rounds} (chance {:.0}%)", g.gun, chance * 100.0);
            g.firing = Some((rounds, 0.0));
        }
        let Some((left, wait)) = g.firing.as_mut() else { return false };
        *wait -= dt;
        if *wait > 0.0 {
            return true;
        }
        *wait = config.spacing;
        *left -= 1;
        let more = *left > 0;
        let place = script.as_deref_mut().and_then(|s| s.rt.as_mut()).and_then(|rt| with_world(rt, &mut sim, |rt| fnv_game::nif_blocks::node_place(&mut rt.game, g.gun, "ProjectileNode", true)));
        // A model without the node has no barrel to fire from.
        let Some((origin, m)) = place else { return false };
        let aim = fnv_combat::vec::normalize([m[0][1], m[1][1], m[2][1]]);
        fire.write(ActorFire { shooter: g.dropper, weapon: g.weapon, origin, aim, cone: 0.0, muzzle: None, harmless: false, sure: None });
        let weight = c.forms.ammo_for(g.weapon, |_| false).and_then(|a| c.forms.ammo.get(&a)).map_or(0.0, |a| a.weight);
        let mass = phys.world.ref_mass(g.gun.0).unwrap_or(1.0);
        phys.world.push_ref(g.gun.0, origin, aim.map(|v| -v * config.kick(weight) * mass), MOST_KICK);
        more
    });
}

/// Whether the gun touches anything but its dropper's body.
fn lands(phys: &PhysState, gun: FormId, dropper: FormId) -> bool {
    phys.world.ref_contacts(gun.0).iter().any(|(_, owner, gap)| {
        *gap <= 0.5
            && match owner {
                Some(Owner::Actor { form_id, .. }) => *form_id != dropper.0,
                Some(Owner::Character { id }) => *id != dropper.0,
                Some(_) => true,
                None => false,
            }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worn_gun_fires_oftener_and_a_lucky_hand_seldomer() {
        let c = Config::read(&Keys::default());
        assert!((c.chance(1.0, 5.0) - 0.25).abs() < 1e-6 && (c.chance(0.0, 5.0) - 0.75).abs() < 1e-6);
        assert!(c.chance(0.5, 10.0) < c.chance(0.5, 5.0) && c.chance(0.5, 1.0) > c.chance(0.5, 5.0));
        let sure = Config::read(&Keys::parse("[Main]\nbGuaranteedFire = 1"));
        assert_eq!(sure.chance(1.0, 10.0), 1.0);
    }

    #[test]
    fn an_automatic_fires_a_burst_within_the_cap_and_the_magazine() {
        let c = Config::read(&Keys::default());
        assert_eq!((c.rounds(false, 30, 0.99), c.rounds(true, 30, 0.0), c.rounds(true, 30, 0.999), c.rounds(true, 3, 0.999), c.rounds(true, 0, 0.5)), (1, 1, 8, 3, 1));
    }

    #[test]
    fn the_kick_grows_with_the_round_and_is_bounded() {
        let c = Config::read(&Keys::default());
        assert_eq!((c.kick(0.0), c.kick(0.5)), (85.0, 90.0));
        assert_eq!(c.kick(1000.0), MOST_KICK);
    }
}
