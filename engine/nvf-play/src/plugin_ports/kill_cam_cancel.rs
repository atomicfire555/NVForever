//! X-Ray Killcam - Cancel Key: a key that ends a running kill camera [documented: the mod's
//! readme and the comments of its `XRayKillcamCancel.ini`, read 2026-12-28].
//!
//! - `Key` and `Key2` are DirectInput codes (256 and up: mouse buttons), `ControllerButtons`
//!   XInput bits that must all be held. The camera and the clock go back the normal way.
//! - `CinematicKillcams` 0 leaves the cameras outside VATS alone, `UseVatsExitKey` 0 those of
//!   VATS. The original needs Stewie's Tweaks for the VATS ones; here the engine ends both
//!   itself [design].
//! - `IgnoreFirstMs`: presses this soon after a camera starts do nothing.
//! - The key also does what it always does [documented].

use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::prelude::*;

use super::{Files, Keys, Watched};
use crate::script::ScriptState;

pub const FILES: Files = Files { dll: "NVSE\\Plugins\\XRayKillcamCancel.dll", inis: &["Config\\XRayKillcamCancel.ini"] };

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    pub keys: [u16; 2],
    pub pad: u32,
    pub outside_vats: bool,
    pub in_vats: bool,
    pub ignore_first: f32,
}

impl Config {
    pub fn read(k: &Keys) -> Option<Config> {
        let code = |key: &str, default: i32| u16::try_from(k.int("Cancel", key, default)).unwrap_or(0);
        k.on("Cancel", "Enabled", true).then(|| Config {
            keys: [code("Key", 45), code("Key2", 0)],
            pad: k.text("Cancel", "ControllerButtons").and_then(bits).unwrap_or(0),
            outside_vats: k.on("Cancel", "CinematicKillcams", true),
            in_vats: k.on("StewieTweaks", "UseVatsExitKey", true),
            ignore_first: k.float("Cancel", "IgnoreFirstMs", 0.0).max(0.0) / 1000.0,
        })
    }
}

/// A number, `0x` hexadecimal or decimal.
fn bits(text: &str) -> Option<u32> {
    let t = text.trim().to_ascii_lowercase();
    t.strip_prefix("0x").map_or_else(|| t.parse().ok(), |h| u32::from_str_radix(h, 16).ok())
}

const XINPUT: [(u32, GamepadButton); 14] = [
    (0x0001, GamepadButton::DPadUp),
    (0x0002, GamepadButton::DPadDown),
    (0x0004, GamepadButton::DPadLeft),
    (0x0008, GamepadButton::DPadRight),
    (0x0010, GamepadButton::Start),
    (0x0020, GamepadButton::Select),
    (0x0040, GamepadButton::LeftThumb),
    (0x0080, GamepadButton::RightThumb),
    (0x0100, GamepadButton::LeftTrigger),
    (0x0200, GamepadButton::RightTrigger),
    (0x1000, GamepadButton::South),
    (0x2000, GamepadButton::East),
    (0x4000, GamepadButton::West),
    (0x8000, GamepadButton::North),
];

/// Whether the key was pressed this frame, for `crate::kill_cam`.
#[derive(Resource, Default)]
pub struct CancelKey {
    config: Watched<Config>,
    pressed: bool,
}

impl CancelKey {
    /// End the camera that has played for `played` seconds, in VATS or not.
    pub fn ends(&self, in_vats: bool, played: f32) -> bool {
        self.pressed && self.config.config.is_some_and(|c| (if in_vats { c.in_vats } else { c.outside_vats }) && played >= c.ignore_first)
    }
}

pub struct KillCamCancelPlugin;

impl Plugin for KillCamCancelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CancelKey>().add_systems(PreUpdate, read.after(bevy::input::InputSystems).after(crate::script_input::publish_virtual_controls));
    }
}

fn read(script: Option<Res<ScriptState>>, keys: Option<Res<ButtonInput<KeyCode>>>, mouse: Option<Res<ButtonInput<MouseButton>>>, pads: Query<&Gamepad>, mut state: ResMut<CancelKey>) {
    let state = state.bypass_change_detection();
    state.config.refresh(script.as_deref(), "kill camera cancel key", |f| FILES.keys(f).and_then(|k| Config::read(&k)));
    let Some(c) = state.config.config else {
        state.pressed = false;
        return;
    };
    let tapped = |code: u16| match code {
        0 => false,
        1..=255 => crate::bindings::dik_key(code as u8).is_some_and(|k| keys.as_ref().is_some_and(|i| i.just_pressed(k))),
        256..=260 => {
            let b = [MouseButton::Left, MouseButton::Right, MouseButton::Middle, MouseButton::Back, MouseButton::Forward][usize::from(code - 256)];
            mouse.as_ref().is_some_and(|i| i.just_pressed(b))
        }
        _ => false,
    };
    state.pressed = c.keys.into_iter().any(tapped) || (c.pad != 0 && pads.iter().any(|p| chord(c.pad, |b| p.pressed(b), |b| p.just_pressed(b))));
}

/// Every button of `mask` held, the last of them pressed now.
fn chord(mask: u32, held: impl Fn(GamepadButton) -> bool, now: impl Fn(GamepadButton) -> bool) -> bool {
    let mut of = XINPUT.iter().filter(|(bit, _)| mask & bit != 0).map(|(_, b)| *b).peekable();
    of.peek().is_some() && of.clone().all(held) && of.any(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_say_which_cameras_and_when() {
        let key = |text: &str, pressed: bool| CancelKey { config: Watched { config: Config::read(&Keys::parse(text)), stamp: None }, pressed };
        let plain = key("[Cancel]\nKey = 45", true);
        assert!(plain.ends(false, 0.0) && plain.ends(true, 0.0));
        assert!(!key("", false).ends(false, 5.0));
        assert!(!key("[Cancel]\nEnabled=0", true).ends(false, 5.0));
        let k = key("[Cancel]\nIgnoreFirstMs=500\n[StewieTweaks]\nUseVatsExitKey=0", true);
        assert!(!k.ends(true, 1.0) && !k.ends(false, 0.4) && k.ends(false, 0.6));
    }

    #[test]
    fn a_pad_chord_needs_every_button() {
        assert_eq!(bits("0x0020"), Some(0x20));
        assert_eq!(bits("48"), Some(48));
        let held = [GamepadButton::Start, GamepadButton::Select];
        let on = |b: GamepadButton| held.contains(&b);
        assert!(chord(0x30, on, |b| b == GamepadButton::Start));
        assert!(!chord(0x31, on, |_| true));
        assert!(!chord(0, on, |_| true));
    }
}
