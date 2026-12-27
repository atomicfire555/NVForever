//! How bright Vegas Shaders has the world (UNOFFICIAL port of PBR.hlsl's scales, Sky.cpp's sky light
//! and ISHDRBLENDINSHADERCIN.pso; docs/design/vegas-shaders.md §19), while its tone mapping draws,
//! under Physical lighting.
//!
//! Vegas Shaders lights with the weather's own colours: a surface gets `decoded(sunlight x the image
//! space's Sunlight Dimmer) x decoded(LightingScale)` of the sun (the dimmer: `SkyState::sun_scale`;
//! DeferredSun.h `GameSunColor`), `decoded(ambient x balance) x decoded(AmbientScale)` from
//! every side, and the sky's light over that; the picture is then multiplied by Exposure.
//! NVForever's Physical lighting has strengths of its own. So that a scene ends as bright as in New
//! Vegas with the same settings, while [`on`]:
//!
//! - [`unit`] is what the picture's light is multiplied by before Exposure (vegas_tone.rs): the
//!   lamps come out right by it alone;
//! - [`sunlight`] is the sun's or the moon's colour (`SkyState::physical_sun_color`), and
//!   [`room_light`] a room's directional light's factor;
//! - [`Shade`] is the light all round, in place of the sky cube's (physical_ibl.rs);
//! - [`land`] is what the landscape's own scales make of it (`vegas_settings::packed`).
//!
//! NVForever's eye adaptation rests meanwhile (vegas_overlap.rs): Vegas Shaders has none but its
//! own Exposure effect.
use crate::sky::{SkyState, MOON_SHARE, SUN_SHARE};
use crate::vegas_sky::Look;
use bevy::prelude::*;
use fnv_world::sky::{srgb_to_linear, ColorType};
use nvf_assets::vegas_values::P;

/// What Physical lighting has a lamp's colour times.
const LAMP: f32 = nvf_rtgi::PHYSICAL_LAMP_GAIN;

/// Whether the levels are Vegas Shaders'.
pub fn on() -> bool {
    P::MapOn.on() && nvf_assets::authored::physical_pbr()
}

/// A scale set by eye on stored colours, for linear light (LinearLight.hlsl `LinScale`).
pub fn decoded(scale: f32) -> f32 {
    scale.max(0.0).powf(2.2)
}

/// The hour as the menu's values go by it: 0 by day to 1 at night, and whether indoors.
pub fn hour(sky: &SkyState) -> (f32, bool) {
    let height = crate::sky::sun_height_and_fade(sky).0;
    // (`TransitionCurvePower`: more, and the day comes later and goes earlier.)
    (1.0 - (height * 4.0).clamp(0.0, 1.0).powf(P::DuskPower.v()), sky.interior.is_some())
}

/// What the picture's light is multiplied by to be in Vegas Shaders' units.
pub fn unit(night: f32, indoors: bool) -> f32 {
    decoded(P::LightScale.at(night, indoors)).max(1.0e-3) / LAMP
}

/// The light of the sun or the moon on a surface square to it is `colour x gain x share` in
/// NVForever's units: its colour for `light` of Vegas Shaders', before LightingScale.
pub fn sunlight(light: Vec3, sun_up: bool) -> Vec3 {
    let strength = crate::sky::physical_directional_gain(false, sun_up) * if sun_up { SUN_SHARE } else { MOON_SHARE };
    light * (LAMP / strength)
}

/// What a room's directional light is multiplied by.
pub fn room_light() -> f32 {
    LAMP / crate::sky::physical_directional_gain(true, false)
}

/// What Vegas Shaders' units are times on the picture before its curve: Exposure with the weather's
/// brightness. 0 while the levels are NVForever's. For what is drawn after the tone mapping here
/// and before it there.
pub fn exposed(sky: &SkyState) -> f32 {
    if !on() {
        return 0.0;
    }
    let (night, indoors) = hour(sky);
    P::MapExposure.at(night, indoors) * (1.0 + (sky.cinematic().brightness - 1.0) * P::MapColour.at(night, indoors)).max(0.0)
}

/// Light of Vegas Shaders' in the picture's units before the tone mapping (as it is while the
/// levels are NVForever's).
pub fn ours(sky: &SkyState) -> f32 {
    if !on() {
        return 1.0;
    }
    let (night, indoors) = hour(sky);
    1.0 / unit(night, indoors)
}

/// The light that the tone mapping makes `c` of, for what is drawn before it here and after it
/// there.
pub fn before_curve(sky: &SkyState, c: Vec3) -> Vec3 {
    let e = exposed(sky);
    if e <= 0.0 {
        return c;
    }
    let y = c.dot(Vec3::new(0.2126, 0.7152, 0.0722)).max(1.0e-5);
    c * (-(1.0 - y.min(0.98)).ln() / (y * e) * ours(sky))
}

/// The light of the sun on things times this is the weather's own sunlight (`TESR_SunColor`), which Vegas Shaders'
/// effects take: without the image space's dimmer, and with `LightingScale` or without.
pub fn undimmed(sky: &SkyState, scaled: bool) -> f32 {
    if !on() || sky.interior.is_some() {
        return 1.0;
    }
    let scale = if scaled { 1.0 } else { decoded(P::LightScale.at(hour(sky).0, false)) };
    1.0 / (sky.sun_scale() * scale).max(1.0e-3)
}

/// The landscape's own light and ambient light against the objects'.
pub fn land(night: f32, indoors: bool) -> [f32; 2] {
    let of = |land: P, all: P| decoded(land.at(night, indoors)) / decoded(all.at(night, indoors)).max(1.0e-3);
    // The light all round is made for objects ([`Shade`]): the land has shares of its own of the
    // weather's light and of the sky's.
    let sky = f32::from_bits(SKY_SHARE.load(std::sync::atomic::Ordering::Relaxed));
    let whole = |ambient: P, open: P| decoded(ambient.at(night, indoors)) + sky * decoded(open.at(night, indoors));
    [of(P::LandLight, P::LightScale), whole(P::LandAmbient, P::LandSkyLight) / whole(P::AmbientScale, P::SkyLightScale).max(1.0e-3)]
}

/// How bright the sky's light is against the weather's ambient light, before the menu's scales.
static SKY_SHARE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The light all round, in NVForever's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade {
    /// The weather's or the room's ambient light, the same from every side.
    flat: Vec3,
    /// The weather's sky, how much of its light things get, and how colourful.
    open: Option<(Look, f32, f32)>,
    /// The sky as it is drawn, for reflections, and the ground's own light under it.
    shown: Option<Look>,
    ground: Vec3,
}

impl Shade {
    pub fn now(sky: &SkyState) -> Option<Shade> {
        if !on() {
            return None;
        }
        let (night, indoors) = hour(sky);
        let one = 1.0 / unit(night, indoors);
        let flat = decoded(P::AmbientScale.at(night, indoors)) * decoded(sky.light_balance()) * one;
        if let Some(room) = sky.interior {
            return Some(Shade { flat: Vec3::from_array(room.ambient.map(srgb_to_linear)) * flat, open: None, shown: None, ground: Vec3::ZERO });
        }
        // The weather's own sky, or the sky as it is drawn (`Sky.Physical` LightsObjects).
        let lights = if P::SkyLights.on() { crate::vegas_sky::look(sky).map(|l| l.lighting()) } else { None }.unwrap_or_else(|| crate::vegas_sky::weathers(sky));
        let luma = Vec3::new(0.2126, 0.7152, 0.0722);
        let share = lights.lit(Vec3::new(0.7, 0.714, 0.0), 1.0, 1.0).dot(luma) / (Vec3::from_array(sky.color(ColorType::Ambient)).dot(luma) * decoded(sky.light_balance())).max(1.0e-4);
        SKY_SHARE.store(share.clamp(0.0, 100.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
        let open = (lights, decoded(P::SkyLightScale.at(night, false)) * one, P::SkyLightColour.at(night, false));
        let mut shade = Shade { flat: Vec3::from_array(sky.color(ColorType::Ambient)) * flat, open: Some(open), shown: crate::vegas_sky::look(sky), ground: Vec3::ZERO };
        let sun_up = sky.sun_dir().y >= 0.0;
        // Half of the ground in the sun: what stands on it throws shadows.
        let sun = Vec3::from_array(sky.physical_sun_color()) * (sky.sun_scale() * crate::sky::physical_directional_gain(false, sun_up) * SUN_SHARE * 0.5 * sky.sun_dir().y.abs());
        shade.ground = (shade.flat + open.0.lit(Vec3::new(0.7, 0.714, 0.0), open.1, open.2) + sun) * crate::atmo_luts::MOJAVE_GROUND_ALBEDO;
        Some(shade)
    }

    /// The light from `dir` as a surface takes it: nothing but the ambient light from below.
    pub fn from(&self, dir: Vec3) -> Vec3 {
        self.flat + self.open.filter(|_| dir.y > 0.0).map_or(Vec3::ZERO, |(sky, much, colour)| sky.lit(dir, much, colour))
    }

    /// What a mirror shows toward `dir`, where the engine's own sky is `sky`.
    pub fn mirrored(&self, dir: Vec3, sky: impl Fn(Vec3) -> Vec3) -> Vec3 {
        if self.open.is_none() {
            return self.flat * (0.68 + 0.38 * fnv_world::sky::smoothstep(-1.0, 1.0, dir.y));
        }
        let above = Vec3::new(dir.x, dir.y.max(0.01), dir.z).normalize_or(Vec3::Y);
        let shown = self.shown.map_or_else(|| sky(above), |l| l.shown(above));
        if dir.y >= 0.0 { shown } else { shown.lerp(self.ground, fnv_world::sky::smoothstep(0.0, 1.0, (-dir.y).powf(0.55))) }
    }

    /// Whether the cubes need making again after `was`.
    pub fn differs(&self, was: &Shade) -> bool {
        let far = |a: Vec3, b: Vec3| (a - b).abs().max_element() > 0.004;
        let look = |a: &Look, b: &Look| a.sun_dir.dot(b.sun_dir) < 0.9985 || a.packed().iter().zip(b.packed()).any(|(a, b)| !a.abs_diff_eq(b, 0.008));
        let both = |a: Option<&Look>, b: Option<&Look>| match (a, b) {
            (Some(a), Some(b)) => look(a, b),
            (a, b) => a.is_some() != b.is_some(),
        };
        far(self.flat, was.flat)
            || far(self.ground, was.ground)
            || both(self.shown.as_ref(), was.shown.as_ref())
            || both(self.open.as_ref().map(|o| &o.0), was.open.as_ref().map(|o| &o.0))
            || self.open.zip(was.open).is_some_and(|(a, b)| (a.1 - b.1).abs() > 0.004 || (a.2 - b.2).abs() > 0.02)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

    fn at(hour: f32, days: f32) -> SkyState {
        let mut sky = crate::vegas_sun::clear_mojave(hour, days);
        sky.set_vegas_sun(true);
        sky
    }

    #[test]
    fn a_white_surface_in_the_sun_is_as_bright_as_in_new_vegas() {
        let sky = at(13.0, 0.0);
        let light = crate::vegas_sun::sunlight(&sky);
        // NVForever: the colour by its gain and share; then the unit and Exposure 2.5.
        let ours = sunlight(light, true) * crate::sky::physical_directional_gain(false, true) * SUN_SHARE * unit(0.0, false);
        assert!(ours.abs_diff_eq(light * decoded(1.15), 1e-4), "{ours} {light}");
        // Sunlit sand (0.5 as stored, 0.21 decoded) at 45 degrees comes near white.
        assert!(ours.dot(LUMA) * 2.5 * 0.21 * 0.7 > 0.7, "{ours}");
        assert!((room_light() - 1.1 / 0.85).abs() < 1e-4);
    }

    #[test]
    fn the_land_goes_with_the_objects_until_it_is_set() {
        assert_eq!(land(0.0, false), [1.0, 1.0]);
        assert!(!on() && Shade::now(&at(13.0, 0.0)).is_none());
    }

    #[test]
    fn the_scales_are_stored_colours() {
        assert!((decoded(0.5) - 0.2176).abs() < 1e-3 && decoded(1.0) == 1.0 && decoded(-1.0) == 0.0);
    }
}
