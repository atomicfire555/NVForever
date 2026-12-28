//! Debug Lockpick (Nexus Mods `newvegas/mods/66316`): every lockpicking menu shows where the
//! sweet spot is [documented: the mod's page, read 2026-12-28; it has no settings]. The menu
//! file has that display already (`crate::lockpick::LockpickDebug`), so this only turns it on.

use bevy::prelude::*;

use super::{Files, Watched};
use crate::lockpick::LockpickDebug;
use crate::script::ScriptState;

pub const FILES: Files = Files { dll: "NVSE\\Plugins\\nvse_debug_lockpick.dll", inis: &[] };

pub struct LockpickDebugPlugin;

impl Plugin for LockpickDebugPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, settings.in_set(crate::PlaySet::Ui));
    }
}

fn settings(script: Option<Res<ScriptState>>, debug: Option<ResMut<LockpickDebug>>, mut state: Local<Watched<()>>) {
    if state.refresh(script.as_deref(), "debug lockpick", |f| FILES.keys(f).map(|_| ())) {
        if let Some(mut debug) = debug {
            debug.0 = state.config.is_some();
        }
    }
}
