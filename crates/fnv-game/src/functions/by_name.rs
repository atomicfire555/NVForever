//! Functions of the original that no script of the masters calls, so the catalogue has no
//! number for them: mods' scripts reach them by name.

use super::{actor, Args, Ctx};
use crate::actor_values::{SKILLS, SPECIALS};
use crate::ext_state::nvse_jip13::PhysRequest;
use crate::game::{event, Game};
use crate::terminal::Asked;
use crate::trace::EventKind;
use fnv_script::vm::{ArgValue, Value, XVal};
use fnv_sim::FormId;

const NAMES: [&str; 18] = [
    "DuplicateAllItems",
    "DuplicateNPCStats",
    "ModFactionRank",
    "ToggleDemigodMode",
    "TDM",
    "DisableAllActors",
    "DisAA",
    "FriendDispositionBoost",
    "PlaceAtMeHealthPercent",
    "PlayMagicEffectVisuals",
    "PME",
    "StopMagicEffectVisuals",
    "SME",
    "SetForceRun",
    "GetForceRun",
    "SetRigidBodyMass",
    "ShowComputersInterface",
    "ShowHackingMiniGame",
];

/// Commands that do nothing in the original either: Cast is a leftover ("does nothing when
/// executed"), ModPCSkill "changes nothing there", ForceTakeCover is "unused in New Vegas"
/// and ResetFallDamageTimer "broken" [documented: the GECK wiki's pages of those names].
const NOTHING: [&str; 4] = ["Cast", "ModPCSkill", "ForceTakeCover", "ResetFallDamageTimer"];

pub(crate) fn handles_source(name: &str) -> bool {
    NAMES.iter().chain(&NOTHING).any(|n| n.eq_ignore_ascii_case(name))
}

/// One of [`NAMES`] called from a script. An explicit empty or unknown receiver fails
/// rather than falling back to `ctx.self_ref`.
pub(crate) fn call_source(g: &mut Game, ctx: &Ctx, receiver: Option<Value>, name: &str, values: &[XVal]) -> Option<Result<XVal, String>> {
    let name = NAMES.iter().chain(&NOTHING).find(|n| n.eq_ignore_ascii_case(name))?;
    Some((|| {
        if NOTHING.contains(name) {
            return Ok(XVal::Num(0.0));
        }
        if matches!(*name, "ToggleDemigodMode" | "TDM") {
            g.toggles.demigod_mode = !g.toggles.demigod_mode;
            return Ok(XVal::Num(f64::from(u8::from(g.toggles.demigod_mode))));
        }
        if matches!(*name, "DisableAllActors" | "DisAA") {
            for r in super::console::loaded_actors(g) {
                super::refs::disable_ref(g, r, false)?;
            }
            return Ok(XVal::Num(0.0));
        }
        let r = match receiver {
            Some(value) => value.as_form().map(FormId).filter(|r| r.0 != 0).ok_or("invalid calling reference")?,
            // As PlayMagicShaderVisuals: the player without one.
            None if matches!(*name, "PlayMagicEffectVisuals" | "PME" | "StopMagicEffectVisuals" | "SME") => ctx.self_ref.unwrap_or(FormId::PLAYER_REF),
            None => ctx.self_ref.ok_or_else(|| format!("{name} requires a calling reference"))?,
        };
        let form = |i: usize| match values.get(i) {
            Some(XVal::Ref(f)) if *f != 0 => Ok(FormId(*f)),
            _ => Err(format!("{name}: argument {} is not a form", i + 1)),
        };
        let number = |i: usize| match values.get(i) {
            Some(XVal::Num(n)) if n.is_finite() => Ok(*n),
            _ => Err(format!("{name}: argument {} is not a number", i + 1)),
        };
        match *name {
            // [documented: GECK wiki SetForceRun, "Turns forced running on or off for the
            // calling actor"; GetForceRun, 1 while it is on]: the walks of its packages are runs.
            "SetForceRun" => g.extra.entry(r).or_default().force_run = number(0)? != 0.0,
            "GetForceRun" => return Ok(XVal::Num(f64::from(u8::from(g.extra.get(&r).is_some_and(|e| e.force_run))))),
            "SetRigidBodyMass" => set_rigid_body_mass(g, r, number(0)?),
            "ShowComputersInterface" => show_terminal(g, r, Asked::Menu),
            "ShowHackingMiniGame" => show_terminal(g, r, Asked::Hacking),
            "ModFactionRank" => mod_faction_rank(g, r, form(0)?, number(1)? as i32),
            "FriendDispositionBoost" => befriend(g, r),
            "PlaceAtMeHealthPercent" => {
                let count = values.get(2).map_or(Ok(1.0), |_| number(2))?;
                let made = place_at_health(g, r, form(0)?, number(1)?, count.clamp(1.0, 100.0) as i32)?;
                return Ok(XVal::Ref(made.map_or(0, |m| m.0)));
            }
            "PlayMagicEffectVisuals" | "PME" => {
                // The effect's own shader, as PlayMagicShaderVisuals plays one; its art object
                // and light are not drawn [design].
                if let Some(shader) = shader_of(g, form(0)?) {
                    let args = [form_arg(shader), ArgValue::Value(Value::Num(number(1).unwrap_or(0.0)))];
                    super::misc::play_magic_shader_visuals(g, &on_ref(ctx, r), &Args(&args))?;
                }
            }
            "StopMagicEffectVisuals" | "SME" => {
                if let Some(shader) = shader_of(g, form(0)?) {
                    super::misc::stop_magic_shader_visuals(g, &on_ref(ctx, r), &Args(&[form_arg(shader)]))?;
                }
            }
            "DuplicateAllItems" => duplicate_all_items(g, r, form(0)?)?,
            _ => duplicate_npc_stats(g, r, form(0)?)?,
        }
        Ok(XVal::Num(0.0))
    })())
}

/// `Ref.SetRigidBodyMass mass`: how much an object moves when bumped or hit, 0 to 100, where
/// 100 does not move at all [documented: GECK wiki SetRigidBodyMass]. Every moving body of its
/// model takes the number as kilograms, 0 as the lightest and 100 as too heavy to shift
/// [design]; gravity still acts on it.
fn set_rigid_body_mass(g: &mut Game, r: FormId, mass: f64) {
    const LIGHTEST: f32 = 0.01;
    const UNMOVED: f32 = 1.0e6;
    let value = if mass >= 100.0 { UNMOVED } else { (mass as f32).max(LIGHTEST) };
    let bodies: Vec<usize> = g.view(r).map(|v| v.bodies.iter().enumerate().filter(|(_, b)| b.dynamic).map(|(i, _)| i).collect()).unwrap_or_default();
    for body in bodies {
        g.other.jip13.requests.push(PhysRequest::Property { r, body, property: 7, value });
    }
}

/// ShowComputersInterface and ShowHackingMiniGame on a placed terminal: it opens at once, at
/// its menu ("a locked terminal skips the hacking minigame") or at the hacking game
/// [documented: the GECK wiki's pages of those names]. Its script's OnActivate does not run
/// [hypothesis: nothing activates it]. Any other reference opens nothing.
fn show_terminal(g: &mut Game, r: FormId, asked: Asked) {
    if super::base_of(g, r).is_some_and(|b| g.data.terminals.contains_key(&b)) {
        g.terminals.asked = Some((r, asked));
        g.emit(EventKind::TerminalAsked { reference: r });
    }
}

fn form_arg(f: FormId) -> ArgValue {
    ArgValue::Value(Value::Ref(f.0))
}

/// The call's own context with `r` as its calling reference.
fn on_ref(ctx: &Ctx, r: FormId) -> Ctx {
    Ctx { on: Some(r), ..ctx.clone() }
}

fn shader_of(g: &Game, effect: FormId) -> Option<FormId> {
    g.data.magic_effects.get(&effect).and_then(|e| e.shader)
}

/// `actor.FriendDispositionBoost`: its disposition towards the player reaches friend level
/// [documented: GECK wiki FriendDispositionBoost]; one already there keeps its own.
fn befriend(g: &mut Game, r: FormId) {
    if actor::disposition(g, r, FormId::PLAYER_REF) < actor::FRIEND_DISPOSITION {
        g.extra.entry(r).or_default().dispositions.insert(FormId::PLAYER_REF, actor::FRIEND_DISPOSITION);
    }
}

/// `ref.PlaceAtMeHealthPercent form health [count]`: PlaceAtMe with the actors hurt down to
/// that share of their Health [documented: GECK wiki PlaceAtMeHealthPercent, "a given
/// fraction of full health"]. An item is placed whole and the distance and direction are not
/// read [design]. Returns the last reference.
fn place_at_health(g: &mut Game, at: FormId, base: FormId, health: f64, count: i32) -> Result<Option<FormId>, String> {
    let ctx = Ctx { unit: std::sync::Arc::from("PlaceAtMeHealthPercent"), opcode: 0, on: Some(at), self_ref: None, action_ref: None, quest: None, inst: None, in_condition: false };
    let mut last = None;
    for _ in 0..count {
        let made = super::objects::place_at_me(g, &ctx, &Args(&[form_arg(base), ArgValue::Value(Value::Num(1.0))]))?;
        last = made.as_form().map(FormId).filter(|r| r.0 != 0);
        let Some(r) = last.filter(|_| g.data.actors.contains_key(&base) || g.world.forms.leveled(base).is_some()) else { continue };
        let full = actor::actor_value(g, r, crate::combat::HEALTH).unwrap_or(0.0);
        let loss = full * (1.0 - health.clamp(0.0, 1.0));
        if loss > 0.0 {
            let args = [ArgValue::Enum(crate::combat::HEALTH), ArgValue::Value(Value::Num(loss))];
            actor::damage_actor_value(g, &on_ref(&ctx, r), &Args(&args))?;
        }
    }
    Ok(last)
}

/// `actor.ModFactionRank faction by`: the actor's rank there changes by `by`. Somebody
/// outside it counts from -1, so 2 makes a member of rank 1 [observed: 2026-11-25, FNV
/// 1.4.0.525, `w6d8_27_faction_rank_bounds_mod_remove_samefaction`: `non0=-1 modNon=1`,
/// and 0 and 3 give `rk3=3`; the GECK wiki says that nothing happens to one outside].
/// A member's rank stays at 0 or above [documented: GECK wiki ModFactionRank]. The
/// reference's rank alone changes [hypothesis: as AddToFaction's].
fn mod_faction_rank(g: &mut Game, r: FormId, faction: FormId, by: i32) {
    let now = actor::faction_rank(g, r, faction);
    let floor = if now >= 0 { 0 } else { now };
    let rank = now.saturating_add(by).clamp(floor, i32::from(i8::MAX));
    if rank != now {
        actor::set_reference_rank(g, r, faction, rank as i8);
    }
}

/// `holder.DuplicateAllItems target`: the target gets a copy of what the holder has, and
/// the holder keeps its own [observed: 2026-11-25, FNV 1.4.0.525,
/// `w6d9_33_container_removeall_duplicateall_showoff_and_reset`: `dup(s=4,d=4)`]. What
/// RemoveAllItems leaves with its holder is not copied, and nothing arrives worn [design].
fn duplicate_all_items(g: &mut Game, from: FormId, to: FormId) -> Result<(), String> {
    if from == to {
        return Ok(());
    }
    let copied = g.world.copy_all(from, to).map_err(|e| e.to_string())?;
    for &(item, count) in &copied {
        g.emit(EventKind::ItemAdded { to, item, count, silent: true });
    }
    for (item, _) in copied {
        g.item_event(to, item, event::ON_ADD, Some(Value::Ref(to.0)));
    }
    Ok(())
}

/// `actor.DuplicateNPCStats other`: the calling actor takes the other's stats [documented:
/// GECK wiki DuplicateNPCStats, "including class and level", skills and attributes
/// recalculated]. Here its level, its attributes and its skills, as their base values are
/// now [hypothesis]; the class itself stays, since a class belongs to the base here and
/// others may stand on it (class-stats.md) [design].
fn duplicate_npc_stats(g: &mut Game, r: FormId, other: FormId) -> Result<(), String> {
    if r == FormId::PLAYER_REF {
        return Ok(());
    }
    let level = g.actor_level(other).round().max(1.0) as i32;
    for code in SPECIALS.chain(SKILLS) {
        let (from, to) = (actor::base(g, other, code)?, actor::base(g, r, code)?);
        if from != to {
            actor::shift_base(g, r, code, from - to)?;
        }
    }
    g.extra.entry(r).or_default().level = Some(level);
    Ok(())
}

