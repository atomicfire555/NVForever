//! Power Armor Voice (Nexus Mods `newvegas/mods/101257`): whoever talks inside a power
//! armour helmet sounds as in Fallout 4, a light overdrive and then a 1,000 Hz high-pass
//! [documented: the mod's page, readme and the comments of `PowerArmorVoice.ini`, versions 1
//! and 1.2, read 2026-12-28].
//!
//! - **Who** [documented]: the wearer of a helmet that has the Power Armor flag and covers
//!   the head or the hair, or that `sExtraHelmets` names (full FormIDs; the NCR Salvaged
//!   Power Helmet by default). Other headgear keeps the game's own filter
//!   ([`crate::voice_filter`]).
//! - **The overdrive** (`[Overdrive]`): the input gain, a curve that is straight up to the low
//!   threshold and bends to the high one, the output gain [documented: the four settings, and
//!   that more input gain distorts more; design: the curve, a hyperbolic tangent between the
//!   two].
//! - **The filter** (`[Filter]`): high-pass, low-pass, band-pass or notch at `fFrequency` (20 to
//!   3,500 Hz) and `fQ` (0.5 to 20) [documented; design: the Audio EQ Cookbook's sections].
//! - **The level** [design]: the default gains add up to 14.5 dB less, which would leave the
//!   helmeted speaker hard to hear beside the others; that much is given back, so the default
//!   keeps a line about as loud as it was.
//! - A change holds from the next line on [documented].

use std::sync::RwLock;

use bevy::prelude::*;
use fnv_sim::FormId;

use super::{Files, Keys, Watched};
use crate::script::ScriptState;
use crate::sim::SimState;

pub const FILES: Files = Files { dll: "NVSE\\Plugins\\PowerArmorVoice.dll", inis: &["NVSE\\Plugins\\PowerArmorVoice.ini"] };

/// The biped slots Head and Hair [documented: xEdit wbBMDT, bits 0 and 1].
const HEAD_OR_HAIR: u32 = 0b11;
/// What is given back of the default gains (module notes), in dB.
const LEVEL_DB: f32 = 14.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    HighPass,
    LowPass,
    BandPass,
    Notch,
}

/// The effect's settings, all a playing sound needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effect {
    pub input_db: f32,
    pub output_db: f32,
    pub high_db: f32,
    pub low_db: f32,
    pub mode: Mode,
    pub hz: f32,
    pub q: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub enabled: bool,
    pub effect: Effect,
    pub extra: Vec<u32>,
}

impl Config {
    pub fn read(k: &Keys) -> Config {
        Config {
            enabled: k.on("General", "bEnabled", true),
            effect: Effect {
                input_db: k.float("Overdrive", "fInputGainDB", -16.5).clamp(-60.0, 40.0),
                output_db: k.float("Overdrive", "fOutputGainDB", 2.0).clamp(-60.0, 40.0),
                high_db: k.float("Overdrive", "fHighThresholdDB", -1.0).clamp(-60.0, 0.0),
                low_db: k.float("Overdrive", "fLowThresholdDB", -17.0).clamp(-60.0, 0.0),
                mode: match k.int("Filter", "iMode", 0) {
                    1 => Mode::LowPass,
                    2 => Mode::BandPass,
                    3 => Mode::Notch,
                    _ => Mode::HighPass,
                },
                hz: k.float("Filter", "fFrequency", 1000.0).clamp(20.0, 3500.0),
                q: k.float("Filter", "fQ", 1.8).clamp(0.5, 20.0),
            },
            extra: k.text("General", "sExtraHelmets").unwrap_or("0013316B").split(',').filter_map(|s| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()).collect(),
        }
    }

    /// Whether `item` is a power armour helmet to the mod (module notes).
    pub fn helmet(&self, id: FormId, item: &fnv_sim::forms::Item) -> bool {
        (item.power_armor && item.slots.is_some_and(|s| s & HEAD_OR_HAIR != 0)) || self.extra.contains(&id.0)
    }
}

/// The settings in use; a line's sound takes them as it starts.
static CONFIG: RwLock<Option<Config>> = RwLock::new(None);

/// The effect `speaker`'s line goes through: `None` without the mod or the helmet.
pub fn effect(sim: &SimState, speaker: FormId) -> Option<Effect> {
    let config = CONFIG.read().ok()?;
    let c = config.as_ref().filter(|c| c.enabled)?;
    sim.world.equipment(speaker)?.iter().any(|&i| sim.forms.item(i).is_some_and(|it| c.helmet(i, &it))).then_some(c.effect)
}

/// One playing line's effect.
#[derive(Debug, Clone)]
pub struct Chain {
    gain_in: f32,
    gain_out: f32,
    low: f32,
    high: f32,
    b: [f32; 3],
    a: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}

fn amplitude(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

impl Chain {
    pub fn new(e: Effect, rate: u32) -> Chain {
        let w = std::f32::consts::TAU * (e.hz / rate.max(1) as f32).min(0.49);
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * e.q);
        let a0 = 1.0 + alpha;
        let b = match e.mode {
            Mode::HighPass => [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0],
            Mode::LowPass => [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0],
            Mode::BandPass => [alpha, 0.0, -alpha],
            Mode::Notch => [1.0, -2.0 * cos, 1.0],
        };
        let low = amplitude(e.low_db);
        Chain {
            gain_in: amplitude(e.input_db),
            gain_out: amplitude(e.output_db + LEVEL_DB),
            low,
            high: amplitude(e.high_db).max(low),
            b: b.map(|v| v / a0),
            a: [-2.0 * cos / a0, (1.0 - alpha) / a0],
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }

    /// The overdrive's curve: straight to the low threshold, bending to the high one.
    fn drive(&self, x: f32) -> f32 {
        let v = x.abs();
        let room = self.high - self.low;
        if v <= self.low {
            x
        } else if room <= 1e-6 {
            self.low.copysign(x)
        } else {
            (self.low + room * ((v - self.low) / room).tanh()).copysign(x)
        }
    }

    pub fn run(&mut self, x: f32) -> f32 {
        let x = self.drive(x * self.gain_in);
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        (y * self.gain_out).clamp(-1.0, 1.0)
    }
}

pub struct PowerArmorVoicePlugin;

impl Plugin for PowerArmorVoicePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, settings.in_set(crate::PlaySet::Ui));
    }
}

fn settings(script: Option<Res<ScriptState>>, mut state: Local<Watched<Config>>) {
    if state.refresh(script.as_deref(), "power armor voice", |f| FILES.keys(f).map(|k| Config::read(&k))) {
        if let Ok(mut c) = CONFIG.write() {
            c.clone_from(&state.config);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fnv_sim::forms::{Item, ItemKind};

    /// A sine's level through the effect, over its level before.
    fn response(e: Effect, hz: f32, level: f32) -> f32 {
        let rate = 44100u32;
        let mut c = Chain::new(e, rate);
        let (mut before, mut after) = (0.0f32, 0.0f32);
        for i in 0..rate {
            let x = level * (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin();
            let y = c.run(x);
            if i > rate / 2 {
                before += x * x;
                after += y * y;
            }
        }
        (after / before).sqrt()
    }

    #[test]
    fn the_low_voice_is_taken_away_and_the_high_one_keeps_its_level() {
        let e = Config::read(&Keys::default()).effect;
        assert!(response(e, 200.0, 0.3) < 0.1, "{}", response(e, 200.0, 0.3));
        let high = response(e, 3000.0, 0.3);
        assert!((0.8..1.3).contains(&high), "{high}");
        // The other way round as a low-pass.
        let low = Effect { mode: Mode::LowPass, ..e };
        assert!(response(low, 200.0, 0.3) > 0.9 && response(low, 6000.0, 0.3) < 0.1);
    }

    #[test]
    fn more_input_gain_flattens_loud_parts_more_than_quiet_ones() {
        let e = Config::read(&Keys::default()).effect;
        let squeezed = |e: Effect| response(e, 3000.0, 0.6) / response(e, 3000.0, 0.01);
        assert!(squeezed(e) > 0.98, "by default it barely distorts: {}", squeezed(e));
        let hot = Effect { input_db: 6.0, output_db: -20.0, ..e };
        assert!(squeezed(hot) < 0.9, "{}", squeezed(hot));
    }

    #[test]
    fn a_power_armour_helmet_is_the_flag_and_the_head_or_a_name_on_the_list() {
        let c = Config::read(&Keys::default());
        let item = |power_armor, slots| Item { power_armor, slots: Some(slots), ..Item::minimal(ItemKind::Armor, None, None) };
        assert!(c.helmet(FormId(1), &item(true, 0b10)));
        assert!(!c.helmet(FormId(1), &item(true, 0b100)), "the suit is no helmet");
        assert!(!c.helmet(FormId(1), &item(false, 0b1)), "a gas mask keeps the game's filter");
        assert!(c.helmet(FormId(0x0013_316B), &item(false, 0b1)));
        let c = Config::read(&Keys::parse("[General]\nsExtraHelmets=00ABCDEF, 0x01000800\nbEnabled=0"));
        assert_eq!((c.extra.clone(), c.enabled), (vec![0x00AB_CDEF, 0x0100_0800], false));
    }
}
