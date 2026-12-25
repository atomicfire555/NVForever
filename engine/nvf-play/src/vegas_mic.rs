//! Vegas Shaders' body camera microphone (UNOFFICIAL port of BodycamMic.cpp; `[Shaders.Bodycam.Main]`
//! Mic...): all the game's sound as a small camera picks it up, on its way out of the mix
//! (audio_out.rs `MixBus`): a narrow band, an automatic gain, a preamp that clips, fewer bits and
//! samples, and hiss.

use crate::audio_out::RATE;
use nvf_assets::vegas_values::P;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the body camera draws (nvforever vegas_look.rs).
static ON: AtomicBool = AtomicBool::new(false);

pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// The microphone's state from sample to sample.
#[derive(Default)]
pub(crate) struct Mic {
    /// The band's two low cuts and two high cuts.
    low: [f32; 2],
    high: [f32; 2],
    level: f32,
    held: f32,
    phase: f32,
    seed: u32,
}

impl Mic {
    /// One stereo frame.
    pub(crate) fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let much = P::BodyMic.v();
        if much <= 0.0 || !ON.load(Ordering::Relaxed) || !(l.is_finite() && r.is_finite()) {
            return (l, r);
        }
        let rate = RATE as f32;
        let one = |hertz: f32| 1.0 - (-std::f32::consts::TAU * hertz / rate).exp();
        let tone = P::BodyMicTone.v();
        // A small capsule: nothing below a few hundred hertz nor far above three thousand.
        let bottom = one(40.0 + 360.0 * tone);
        let top = one(16_000.0 * (0.19f32).powf(tone));
        let mut x = 0.5 * (l + r);
        for cut in &mut self.low {
            *cut += (x - *cut) * bottom;
            x -= *cut;
        }
        for cut in &mut self.high {
            *cut += (x - *cut) * top;
            x = *cut;
        }
        // Quiet sounds up and loud ones down, slower to let go than to grab.
        let loud = x.abs();
        self.level += (loud - self.level) * if loud > self.level { one(35.0) } else { one(0.6) };
        let held = P::BodyMicLevel.v();
        x *= (0.16 / self.level.max(0.012)).clamp(0.25, 7.0).powf(held);
        x *= 10.0f32.powf(P::BodyMicGain.v() / 20.0);
        // Hiss of the preamp, then it clips.
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        x += (self.seed as f32 / u32::MAX as f32 - 0.5) * 0.024 * P::BodyMicHiss.v();
        x = (x * 1.4).tanh() * 0.72;
        // The recorder's samples and bits.
        let samples = P::BodyMicRate.v();
        if samples >= 500.0 && samples < rate {
            self.phase += samples / rate;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                self.held = x;
            }
            x = self.held;
        }
        let bits = P::BodyMicBits.v();
        if bits >= 2.0 {
            let steps = 2.0f32.powf(bits - 1.0);
            x = (x * steps).round() / steps;
        }
        (l + (x - l) * much, r + (x - r) * much)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_microphone_that_is_off_changes_nothing() {
        let mut m = Mic::default();
        assert_eq!(m.process(0.25, -0.5), (0.25, -0.5));
    }
}
