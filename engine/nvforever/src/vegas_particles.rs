//! Vegas Shaders' lit particles (UNOFFICIAL port of NoLightTexVC's `ParticleLight`; docs/design/
//! vegas-shaders.md): smoke, dust, blood and debris take the light where they are, so that they
//! are dark at night and in dark rooms, and glow toward the sun. Their switch is in the Vegas
//! Shaders menu alone. The light is worked out for each particle from the room's or the sky's,
//! the nearest lamps' and the sun's, with no shadows, and multiplied into its colour as its
//! square is built (particles.rs `rebuild`). What glows by itself (flames, sparks, flashes: drawn
//! by adding) is left as it is, and fading where a particle meets a wall is the engine's own.
use crate::fly::FlyCam;
use bevy::prelude::*;
use fnv_world::sky::ColorType;
use nvf_assets::vegas_values::P;
use std::sync::{Arc, RwLock};

/// The most lamps that count, and how far from the eye they may be.
const LAMPS: usize = 24;
const FAR: f32 = 4096.0;

/// The light particles take now, in display values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParticleLight {
    ambient: Vec3,
    sun: Vec3,
    sun_way: Vec3,
    eye: Vec3,
    /// Where each lamp is and its reach, and its colour.
    lamps: Vec<(Vec4, Vec3)>,
    /// What Vegas Shaders' light is times here (vegas_level.rs `ours`).
    ours: f32,
}

static LIGHT: RwLock<Option<Arc<ParticleLight>>> = RwLock::new(None);

/// The light now, `None` while the switch is off.
pub fn light() -> Option<Arc<ParticleLight>> {
    LIGHT.read().ok()?.clone()
}

impl ParticleLight {
    /// What a particle at `at` multiplies its linear colour by.
    pub fn at(&self, at: Vec3) -> [f32; 3] {
        let g = P::PuffPhase.v();
        let c = (at - self.eye).normalize_or_zero().dot(self.sun_way);
        let phase = (1.0 - g * g) / (1.0 + g * g - 2.0 * g * c).max(1e-4).powf(1.5);
        let lamps: Vec3 = self
            .lamps
            .iter()
            .map(|(l, colour)| {
                let x = (at.distance_squared(l.truncate()) / (l.w * l.w).max(1.0)).min(1.0);
                *colour * (1.0 - x)
            })
            .sum();
        let lit = self.ambient + lamps + self.sun * (P::PuffSun.v() * phase);
        // Display values, as the game lights: then linear, as the colour is.
        Vec3::ONE.lerp(lit.clamp(Vec3::ZERO, Vec3::splat(1.5)).powf(2.2) * self.ours, P::PuffMuch.v()).to_array()
    }
}

fn follow(
    sky: Option<Res<crate::sky::SkyState>>,
    cams: Query<&GlobalTransform, With<FlyCam>>,
    points: Query<(&GlobalTransform, &PointLight, Option<&InheritedVisibility>)>,
    mut was: Local<bool>,
) {
    let on = P::PuffOn.on();
    if !on && !*was {
        return;
    }
    *was = on;
    let now = match (on, sky, cams.iter().next()) {
        (true, Some(sky), Some(eye)) => {
            let eye = eye.translation();
            let shown = |b: [f32; 3]| Vec3::from(b) / 255.0;
            let (ambient, sun) = match &sky.interior {
                Some(cell) => (shown(cell.ambient.map(f32::from)), Vec3::ZERO),
                None => (shown(sky.color_bytes(ColorType::Ambient)), shown(sky.color_bytes(ColorType::Sunlight))),
            };
            let mut lamps: Vec<(Vec4, Vec3)> = points
                .iter()
                .filter(|(t, l, seen)| l.intensity > 0.0 && seen.is_none_or(|v| v.get()) && t.translation().distance(eye) < FAR + l.range)
                .map(|(t, l, _)| {
                    let c = l.color.to_srgba();
                    (t.translation().extend(l.range), Vec3::new(c.red, c.green, c.blue))
                })
                .collect();
            lamps.sort_by(|a, b| (a.0.truncate().distance(eye) - a.0.w).total_cmp(&(b.0.truncate().distance(eye) - b.0.w)));
            lamps.truncate(LAMPS);
            Some(Arc::new(ParticleLight { ambient, sun, sun_way: sky.sun_light_dir(), eye, lamps, ours: crate::vegas_level::ours(&sky) }))
        }
        _ => None,
    };
    if let Ok(mut l) = LIGHT.write() {
        *l = now;
    }
}

pub struct VegasParticlesPlugin;

impl Plugin for VegasParticlesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreUpdate, follow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_is_dark_at_night_and_glows_toward_the_sun() {
        let night = ParticleLight { ambient: Vec3::splat(0.1), sun_way: Vec3::X, ours: 1.0, ..default() };
        assert!(night.at(Vec3::X)[0] < 0.01);
        let day = ParticleLight { ambient: Vec3::splat(0.4), sun: Vec3::splat(0.8), sun_way: Vec3::X, ours: 1.0, ..default() };
        assert!(day.at(Vec3::X)[0] > 2.0 * day.at(Vec3::NEG_X)[0]);
        let lamp = ParticleLight { lamps: vec![(Vec3::ZERO.extend(100.0), Vec3::X)], ours: 1.0, ..default() };
        assert!(lamp.at(Vec3::Y)[0] > 0.9 && lamp.at(Vec3::Y)[1] == 0.0 && lamp.at(Vec3::Y * 200.0)[0] == 0.0);
    }
}
