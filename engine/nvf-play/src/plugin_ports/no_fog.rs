//! Simple Fog Remover (Nexus Mods `newvegas/mods/77735`, which gives its plugin the name
//! `ExteriorFogRemover`): no distance fog outdoors [documented: the mod's page, read
//! 2026-12-28; it has no settings; hypothesis: outdoors only, by that name].
//!
//! nvforever's sky clears the weather's fog while this is on (`sky.rs` `update_sky`)
//! and leaves out the engine's own desert haze and aerial perspective. The Vegas Shaders
//! look's fog is not the game's and stays, as in the original.

use std::sync::atomic::{AtomicBool, Ordering};

use bevy::prelude::*;

use super::{Files, Watched};
use crate::script::ScriptState;

pub const FILES: Files = Files { dll: "NVSE\\Plugins\\SimpleFogRemover.dll", inis: &[] };

static ON: AtomicBool = AtomicBool::new(false);

/// Whether the fog outdoors is removed.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

pub struct NoFogPlugin;

impl Plugin for NoFogPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, settings.in_set(crate::PlaySet::Ui));
    }
}

fn settings(script: Option<Res<ScriptState>>, mut state: Local<Watched<()>>) {
    if state.refresh(script.as_deref(), "fog remover", |f| FILES.keys(f).map(|_| ())) {
        ON.store(state.config.is_some(), Ordering::Relaxed);
    }
}
