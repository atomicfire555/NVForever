//! The work of xNVSE plugins the player has installed, done by the engine itself.
//! NVForever loads no plugin's DLL (docs/design/extender-compat.md §2), so a mod that is a
//! DLL and nothing else did nothing here. Each module below is our own version of one of
//! them, written from what its author publishes: the mod page, the readme and the settings
//! file with its comments (docs/spec-notes/plugin-ports.md). No DLL and no source of any of
//! them was read (LEGAL.md).
//!
//! - **The mod is the switch** [design, as `crate::floating_subtitles`]: a module works while
//!   the plugin's DLL or its settings file is in Data and does nothing without, so there is no
//!   row of ours and a game without these mods is as it was.
//! - **Its settings file is its settings**: read from Data (a Mod Organizer 2 mod folder too)
//!   and read again when a script writes it, which is how the mods' own menus change it
//!   ([`fnv_game::mod_files::ModFiles::files_stamp`]).

use std::collections::HashMap;
use std::fmt::Debug;

use bevy::prelude::*;
use fnv_game::mod_files::ModFiles;

use crate::script::ScriptState;

pub mod hit_reactions;
pub mod involuntary_discharge;
pub mod kill_cam_cancel;
pub mod lockpick_debug;
pub mod no_fog;
pub mod penetrate;
pub mod player_physics;
pub mod power_armor_voice;
pub mod that_plugin;
pub mod xray_killcam;

/// Every module's systems.
pub struct PluginPortsPlugin;

impl Plugin for PluginPortsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((power_armor_voice::PowerArmorVoicePlugin, involuntary_discharge::InvoluntaryDischargePlugin, player_physics::PlayerPhysicsPlugin, kill_cam_cancel::KillCamCancelPlugin, lockpick_debug::LockpickDebugPlugin, no_fog::NoFogPlugin, hit_reactions::HitReactionsPlugin, penetrate::PenetratePlugin, that_plugin::ThatPluginPlugin, xray_killcam::XRayKillcamPlugin));
    }
}

/// An INI file's keys by section, in any case.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Keys(HashMap<(String, String), String>);

impl Keys {
    /// `key = value` lines under `[section]` lines. A `;` starts a comment, also after a
    /// value, except inside quotes; the last of two equal keys wins.
    pub fn parse(text: &str) -> Keys {
        let mut section = String::new();
        let mut keys = HashMap::new();
        for line in text.lines() {
            let line = uncommented(line.trim_start_matches('\u{feff}')).trim();
            if let Some(s) = line.strip_prefix('[').and_then(|s| s.split(']').next()) {
                section = s.trim().to_ascii_lowercase();
            } else if let Some((k, v)) = line.split_once('=') {
                keys.insert((section.clone(), k.trim().to_ascii_lowercase()), v.trim().trim_matches('"').to_string());
            }
        }
        Keys(keys)
    }

    /// A key's words, `None` when it is missing.
    pub fn text(&self, section: &str, key: &str) -> Option<&str> {
        self.0.get(&(section.to_ascii_lowercase(), key.to_ascii_lowercase())).map(String::as_str)
    }

    /// A number; `default` when it is missing or no number.
    pub fn float(&self, section: &str, key: &str, default: f32) -> f32 {
        self.text(section, key).and_then(number).unwrap_or(default)
    }

    pub fn int(&self, section: &str, key: &str, default: i32) -> i32 {
        self.float(section, key, default as f32) as i32
    }

    pub fn on(&self, section: &str, key: &str, default: bool) -> bool {
        self.text(section, key).and_then(number).map_or(default, |v| v != 0.0)
    }

    /// The keys of `over` on top of these (a second file that wins).
    pub fn merge(&mut self, over: Keys) {
        self.0.extend(over.0);
    }

    /// The sections there are, lower case, sorted.
    pub fn sections(&self) -> Vec<String> {
        let mut all: Vec<String> = self.0.keys().map(|(s, _)| s.clone()).collect();
        all.sort();
        all.dedup();
        all
    }
}

fn number(v: &str) -> Option<f32> {
    match v.trim().to_ascii_lowercase().as_str() {
        "true" => Some(1.0),
        "false" => Some(0.0),
        v => v.parse::<f32>().ok().filter(|v| v.is_finite()),
    }
}

/// The line up to its comment.
fn uncommented(line: &str) -> &str {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

/// A plugin's files: its DLL, and where its settings file may be (the first found is read).
#[derive(Debug, Clone, Copy)]
pub struct Files {
    pub dll: &'static str,
    pub inis: &'static [&'static str],
}

impl Files {
    /// The plugin's settings, `None` when neither its DLL nor its settings file is in Data.
    /// Without a settings file every key is missing, so the plugin's defaults hold.
    pub fn keys(&self, files: &ModFiles) -> Option<Keys> {
        match self.inis.iter().find_map(|p| files.data_text(p)) {
            Some(text) => Some(Keys::parse(&text)),
            None => fnv_game::mod_files::exists(self.dll).then(Keys::default),
        }
    }
}

/// A plugin's settings as its module reads them, kept until one of the mods' files changes.
#[derive(Debug)]
pub struct Watched<T> {
    /// `None`: the plugin is not installed.
    pub config: Option<T>,
    stamp: Option<(u64, u64, u64)>,
}

impl<T> Default for Watched<T> {
    fn default() -> Self {
        Watched { config: None, stamp: None }
    }
}

impl<T: PartialEq + Debug> Watched<T> {
    /// Read the settings again if a file may have changed. True when they are new; the log
    /// says so by `name`.
    pub fn refresh(&mut self, script: Option<&ScriptState>, name: &str, read: impl FnOnce(&ModFiles) -> Option<T>) -> bool {
        let Some(rt) = script.and_then(|s| s.rt.as_ref()) else { return false };
        let stamp = rt.game.mod_files.files_stamp();
        if self.stamp == Some(stamp) {
            return false;
        }
        self.stamp = Some(stamp);
        let config = read(&rt.game.mod_files);
        if config == self.config {
            return false;
        }
        match &config {
            Some(c) => info!("{name}: on ({c:?})"),
            None => info!("{name}: off"),
        }
        self.config = config;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_read_by_section_in_any_case_without_their_comments() {
        let k = Keys::parse("\u{feff}; top\r\n[General]\r\nfImpulse=50.0            ;base\r\nbOn = true\r\nsSep = \"a;b\" ; tail\r\n[Death]\r\nfImpulse=2\r\nbad=x\r\n");
        assert_eq!((k.float("general", "FIMPULSE", 0.0), k.float("Death", "fImpulse", 0.0)), (50.0, 2.0));
        assert!(k.on("General", "bOn", false));
        assert_eq!(k.text("General", "sSep"), Some("a;b"));
        assert_eq!((k.float("Death", "bad", 7.0), k.int("Death", "gone", 3)), (7.0, 3));
        assert_eq!(k.sections(), vec!["death", "general"]);
    }

    #[test]
    fn a_second_file_wins_key_by_key() {
        let mut k = Keys::parse("[A]\nx=1\ny=2");
        k.merge(Keys::parse("[a]\nX=5"));
        assert_eq!((k.int("a", "x", 0), k.int("a", "y", 0)), (5, 2));
    }
}
