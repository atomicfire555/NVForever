//! Functions of the original that no script of the masters calls, so the catalogue has no
//! number for them: mods' scripts reach them by name.

use super::{actor, Ctx};
use crate::actor_values::{SKILLS, SPECIALS};
use crate::game::{event, Game};
use crate::trace::EventKind;
use fnv_script::vm::{Value, XVal};
use fnv_sim::FormId;

const NAMES: [&str; 5] = ["DuplicateAllItems", "DuplicateNPCStats", "ModFactionRank", "ToggleDemigodMode", "TDM"];

pub(crate) fn handles_source(name: &str) -> bool {
    NAMES.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// One of [`NAMES`] called from a script. An explicit empty or unknown receiver fails
/// rather than falling back to `ctx.self_ref`.
pub(crate) fn call_source(g: &mut Game, ctx: &Ctx, receiver: Option<Value>, name: &str, values: &[XVal]) -> Option<Result<XVal, String>> {
    let name = NAMES.iter().find(|n| n.eq_ignore_ascii_case(name))?;
    Some((|| {
        if matches!(*name, "ToggleDemigodMode" | "TDM") {
            g.toggles.demigod_mode = !g.toggles.demigod_mode;
            return Ok(XVal::Num(f64::from(u8::from(g.toggles.demigod_mode))));
        }
        let r = match receiver {
            Some(value) => value.as_form().map(FormId).filter(|r| r.0 != 0).ok_or("invalid calling reference")?,
            None => ctx.self_ref.ok_or_else(|| format!("{name} requires a calling reference"))?,
        };
        let form = |i: usize| match values.get(i) {
            Some(XVal::Ref(f)) if *f != 0 => Ok(FormId(*f)),
            _ => Err(format!("{name}: argument {} is not a form", i + 1)),
        };
        match *name {
            "ModFactionRank" => {
                let by = match values.get(1) {
                    Some(XVal::Num(n)) if n.is_finite() => *n as i32,
                    _ => return Err("ModFactionRank: argument 2 is not a number".into()),
                };
                mod_faction_rank(g, r, form(0)?, by);
            }
            "DuplicateAllItems" => duplicate_all_items(g, r, form(0)?)?,
            _ => duplicate_npc_stats(g, r, form(0)?)?,
        }
        Ok(XVal::Num(0.0))
    })())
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

