//! Collision of cover that was shot or blown open (`crate::cover`): it stands in place of
//! its model's for as long as the cover is open, whichever way the reference is added (its
//! cell loads again, a script moves it), in the current place's state and a staged one's.

use super::prepare::{self, RefShapes};
use super::{LoadCtx, LoadTimes, PhysState};
use fnv_collide::CollisionObject;
use fnv_phys::{PreparedRef, RefPose};
use fnv_world::placed::base_object;
use fnv_world::Placement;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// By reference: what it collides as now; no object: nothing of it is left.
pub type CutRefs = Arc<RwLock<HashMap<u32, Arc<Vec<CollisionObject>>>>>;

impl PhysState {
    /// Put a cut reference's own collision in place of what its model gives. Not for one
    /// that moves (a door, a sequence, a loose thing): none of those is ever cut.
    pub(super) fn cut_open(&self, pl: &Placement, made: &mut RefShapes) {
        if made.prepared.is_none() || made.door.is_some() || made.animated.is_some() || made.dynamic_local.is_some() {
            return;
        }
        let Some(objects) = self.cut.read().ok().and_then(|c| c.get(&pl.form_id).cloned()) else { return };
        made.prepared = (!objects.is_empty()).then(|| PreparedRef::new(&self.world.params, &RefPose::from_placement(pl), &objects));
        // Its drawn floors are the whole model's.
        made.drawn = None;
    }

    /// Give reference `r` the collision `objects` (none in it: nothing is left), or its
    /// model's again with `None`. At once when it is in the world, and whenever it is
    /// added from here on.
    pub fn set_cut(&mut self, ctx: &LoadCtx, r: u32, objects: Option<Vec<CollisionObject>>) {
        if let Ok(mut cut) = self.cut.write() {
            match objects {
                Some(o) => {
                    cut.insert(r, Arc::new(o));
                }
                None => {
                    if cut.remove(&r).is_none() {
                        return;
                    }
                }
            }
        }
        if !self.ref_cell.contains_key(&r) {
            return;
        }
        self.drawn.remove(&r);
        self.world.remove_ref(r);
        self.add_ref(ctx, r);
        self.world.not_arrived(r);
    }

    /// The references that are cut now.
    pub fn cut_refs(&self) -> Vec<u32> {
        self.cut.read().map(|c| c.keys().copied().collect()).unwrap_or_default()
    }

    /// Whether `r` is one whose collision stays where it was placed: loaded, and no door,
    /// nothing a sequence moves and nothing loose.
    pub fn stands_still(&self, r: u32) -> bool {
        self.ref_cell.contains_key(&r) && !self.placed_dynamic.contains_key(&r) && !self.doors.contains_key(&r) && !self.animated.contains_key(&r) && !self.built_models.contains_key(&r)
    }

    /// Where a placed reference stands, as its collision was added: its placement, or where
    /// a script moved it, at the scale it has.
    pub fn standing_place(&self, ctx: &LoadCtx, r: u32) -> Option<Placement> {
        let mut pl = prepare::at_pose(ctx.d.index.placement(ctx.d.lo, ctx.d.schema, r)?, ctx.sim.moved_pose(r));
        if let Some(s) = ctx.sim.script_scale(r) {
            pl.scale = s;
        }
        Some(pl)
    }

    /// The collision objects of a placed reference's own model, as its file has them, with
    /// the model's path and its base record's type.
    pub fn model_collision(&self, ctx: &LoadCtx, pl: &Placement) -> Option<(String, [u8; 4], Arc<Vec<CollisionObject>>)> {
        let base = base_object(ctx.d.lo, ctx.d.schema, pl.base?)?;
        let path = base.world_model_path()?;
        let objects = self.models.objects(ctx.data?, &path, &mut LoadTimes::default()).ok()?;
        Some((path, base.sig, objects))
    }
}
