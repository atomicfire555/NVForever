//! Vegas Shaders' sky (UNOFFICIAL port of SKY.pso.hlsl, Includes/Sky.hlsl, SKYTEX.pso.hlsl's flat
//! clouds and Sky.cpp; docs/design/vegas-shaders.md §20): the weather's own sky colours with the
//! air's light and shade over them ([Shaders.Sky.Physical], brightness matched to the weather's,
//! the air's light from NVForever's `eval_physical_sky`), then the sky's look (TintDay,
//! SaturationDay and the horizon tints) and SkyMultiplier. The menu's Sky page; Physical lighting
//! only. sky.wesl `vegas_sky` draws it from [`Look::packed`]; [`Look::color`] is the same on the
//! CPU for what takes the sky's colour (fog, distant land, clouds, reflections): change one and
//! change the other.
use crate::sky::SkyState;
use bevy::prelude::*;
use fnv_world::sky::{smoothstep, ColorType};
use nvf_assets::vegas_values::P;

/// What the weathers' colours are times (`WeatherMode`): every light's by night, the fog's and
/// the sun's always.
pub fn tint(ty: ColorType, night: impl Fn() -> f32) -> [f32; 3] {
    use P::*;
    if !SkyModeOn.on() {
        return [1.0; 3];
    }
    let night = night();
    let mut out = [SkyModeNightRed, SkyModeNightGreen, SkyModeNightBlue].map(|p| 1.0 + (p.v() - 1.0) * night);
    let more = match ty {
        ColorType::Fog => [SkyModeFogRed, SkyModeFogGreen, SkyModeFogBlue],
        ColorType::Sunlight | ColorType::Sun => [SkyModeSunRed, SkyModeSunGreen, SkyModeSunBlue],
        _ => return out,
    };
    for (o, p) in out.iter_mut().zip(more) {
        *o *= p.v();
    }
    out
}

const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

/// Whether the page is on where it can act.
pub fn on() -> bool {
    P::SkyOn.on() && nvf_assets::authored::physical_pbr()
}

/// The sky now, in linear light of NVForever's picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The weather's sky overhead, low and at the horizon.
    upper: Vec3,
    lower: Vec3,
    horizon: Vec3,
    /// The sun's colour in the sky, brighter as it climbs, with the sunset's.
    sun: Vec3,
    pub sun_dir: Vec3,
    /// How much faster it goes there than the light's own (sky.wesl moves both between two pictures).
    pace: f32,
    /// How thick the air lies at the horizon, how wide the sun's side is, how strong its glow.
    thick: f32,
    wide: f32,
    glow: f32,
    /// How much of the sky is the air's own light, times what, and how much of the weather's hue it keeps.
    air: f32,
    /// The air's light scattered more than once, in the units of `eval_physical_sky`.
    many: Vec3,
    /// Whether what lights the world has the air's own light too.
    lights: bool,
    air_scale: f32,
    air_hue: f32,
    /// How clear the air is, as `eval_physical_sky` takes it.
    pub clearness: f32,
    tint: Vec3,
    horizon_tint: Vec3,
    saturation: f32,
    reach: f32,
    /// What all of it is multiplied by.
    gain: f32,
    /// One of Vegas Shaders' units in NVForever's.
    one: f32,
    /// How much of a day it is.
    day: f32,
    /// The moon's light in the air, w how thick that is (sky.wesl alone: the sky's light on things goes without).
    moon: Vec4,
}

fn rgb(p: [P; 3]) -> Vec3 {
    Vec3::from_array(p.map(P::v))
}

/// How clear the air is for `haze` of Vegas Shaders' (its Mie scattering, 4.0e-3 a km at 1, on
/// atmo_luts.rs `mie_scattering`'s scale).
fn clearness(haze: f32) -> f32 {
    ((18.0 - 3.996 * haze) / (18.0 - 2.7)).clamp(0.01, 1.0)
}

/// Directions over the upper half of the sky with their share of it.
fn dome() -> impl Iterator<Item = (Vec3, f32)> {
    const UP: usize = 6;
    const ROUND: usize = 12;
    (0..UP * ROUND).map(|i| {
        let theta = ((i / ROUND) as f32 + 0.5) / UP as f32 * std::f32::consts::FRAC_PI_2;
        let phi = ((i % ROUND) as f32 + 0.5) / ROUND as f32 * std::f32::consts::TAU;
        let (s, c) = theta.sin_cos();
        (Vec3::new(s * phi.cos(), c.max(0.002), s * phi.sin()), s * std::f32::consts::FRAC_PI_2 / UP as f32 * std::f32::consts::TAU / ROUND as f32)
    })
}

impl Look {
    /// The weather's sky toward `dir` (Sky.hlsl `GetSkyColorLin`).
    fn weather(&self, dir: Vec3) -> Vec3 {
        let up = (dir.y * 0.5 + 0.5).powi(3);
        let air = (1.0 - up).abs().powi(8) * self.thick;
        let side = (dir.dot(self.sun_dir) * 0.5 + 0.5).abs().powf(1.0 / self.wide.max(0.01));
        let sky = self.lower.lerp(self.upper, up).lerp(self.horizon, (air * (0.5 + side * 0.5)).clamp(0.0, 1.0));
        sky + self.sun * (side * air * self.glow)
    }

    /// The sky toward `dir`, where the air's own light is `phys`.
    pub fn color(&self, dir: Vec3, phys: Vec3) -> Vec3 {
        let mut c = self.weather(dir);
        if self.air > 0.0 {
            let phys = (phys + self.many * (1.0 - 0.45 * dir.y.max(0.0))) * self.air_scale;
            let hue = (c / c.dot(LUMA).max(1.0e-4)).min(Vec3::splat(4.0));
            c = c.lerp(phys.lerp(hue * phys.dot(LUMA), self.air_hue), self.air);
        }
        let grey = Vec3::splat(c.dot(LUMA));
        let c = (grey + (c - grey) * self.saturation).max(Vec3::ZERO);
        c * self.tint * self.horizon_tint.lerp(Vec3::ONE, smoothstep(0.0, self.reach.max(0.001), dir.y)) * self.gain
    }

    /// As sky.wesl takes it (`SkyLight::look`).
    pub fn packed(&self) -> [Vec4; LOOK] {
        [
            self.tint.extend(self.saturation),
            self.horizon_tint.extend(self.reach.max(0.001)),
            self.upper.extend(self.air_scale),
            self.lower.extend(self.air_hue),
            self.horizon.extend(self.air),
            self.sun.extend(self.thick),
            Vec4::new(self.gain, self.glow, 1.0 / self.wide.max(0.01), self.clearness),
            // The flat clouds' brightness and opacity, the stars' and the moon's factors: NVForever
            // has the stars at 1.35 of a quarter and the moon's disc at 4.5 of their pictures; Vegas Shaders
            // has both as they are (SKYSHORIZFADE.pso.hlsl; the stars' strength is on stored values).
            Vec4::new(P::SkyCloudLight.v() * self.gain, 1.0 / P::SkyCloudSeen.v().max(0.05), P::SkyStars.v().max(0.0).powf(2.2) * self.one / (1.35 * crate::sky::STAR_STRENGTH), P::SkyMoon.v() * self.one / 4.5),
            Vec4::new(P::SkyTwinkle.v(), 1.0 / P::SkyGlare.v().max(0.1), self.day, 1.0),
            self.many.extend(f32::from(P::CloudBump.on())),
            self.moon,
            self.sun_dir.extend(self.pace),
        ]
    }
}

/// How many vectors sky.wesl takes; all zero without the page.
pub const LOOK: usize = 12;

/// The sky as the menu has it now, outdoors, with the page on.
pub fn look(sky: &SkyState) -> Option<Look> {
    if !on() || sky.interior.is_some() {
        return None;
    }
    let mut look = weathers(sky);
    look.moon = crate::vegas_sun::sky_glow(sky);
    // The air's light comes in as the sun does, so twilight and night stay the weather's.
    let air = if P::SkyAir.on() { smoothstep(-0.105, 0.04, look.sun_dir.y) } else { 0.0 };
    if air > 0.0 {
        if P::SkyMany.on() {
            // Light the air scatters more than once, and what the land sends back up: paler than the
            // sky's own, and strongest low down (Hillaire 2020, after its even average).
            let mean = dome().fold(Vec3::ZERO, |sum, (dir, share)| sum + crate::sky::eval_physical_sky(dir, look.sun_dir, look.clearness) * share) / std::f32::consts::TAU;
            let land = P::SkyLand.v() * look.sun_dir.y.max(0.0);
            look.many = mean.lerp(Vec3::splat(mean.dot(LUMA)), 0.35) * (0.22 + 0.6 * land);
        }
        look.air_scale = P::SkyAirMuch.v() * matched(&look);
        look.air = air;
    }
    let night = 1.0 - look.day;
    if crate::vegas_level::on() {
        look.one = 1.0 / crate::vegas_level::unit(night, false);
        // SkyMultiplier goes with the tone mapping, as there.
        look.gain = P::MapSky.at(night, false) * look.one;
    }
    Some(look)
}

/// The weather's own sky with the menu's colours over it (none with the page off), without the air's
/// light: what lights the world (LightsObjects off).
pub fn weathers(sky: &SkyState) -> Look {
    let night = crate::vegas_level::hour(sky).0;
    let day = 1.0 - night;
    let page = on();
    let linear = |c: ColorType| Vec3::from_array(sky.color(c));
    let sun_dir = sky.sky_sun_dir();
    let height = sun_dir.y.max(0.0);
    let coloured = page && P::SkyColorLook.on();
    let thick = P::SkyThick.v();
    let low = (1.0 - height).powi(8).clamp(0.0, 1.0) * day;
    let sunset = if coloured { rgb([P::SkySunsetR, P::SkySunsetG, P::SkySunsetB]).powf(2.2) } else { Vec3::ZERO };
    let own = linear(if P::SkyDisk.on() { ColorType::Sun } else { ColorType::Sunlight });
    let even = |c: Vec3| if P::SkyTintKeep.on() { c / c.dot(LUMA).max(1.0e-4) } else { c };
    let by_hour = |a: [P; 3], b: [P; 3]| if coloured { even(rgb(a).lerp(rgb(b), night)) } else { Vec3::ONE };
    Look {
        upper: linear(ColorType::SkyUpper),
        lower: linear(ColorType::SkyLower),
        horizon: linear(ColorType::Horizon),
        sun: own * (1.0 + height) + sunset * (low * thick),
        sun_dir,
        pace: pace(sky),
        thick,
        wide: P::SkyWide.v(),
        glow: P::SkySunMuch.v() * (1.0 - height) * smoothstep(0.0, 0.5, day),
        air: 0.0,
        many: Vec3::ZERO,
        lights: false,
        air_scale: 1.0,
        air_hue: P::SkyAirWeather.v(),
        clearness: clearness(P::SkyAirHaze.v()),
        tint: by_hour([P::SkyDayR, P::SkyDayG, P::SkyDayB], [P::SkyNightR, P::SkyNightG, P::SkyNightB]),
        horizon_tint: by_hour([P::SkyLowDayR, P::SkyLowDayG, P::SkyLowDayB], [P::SkyLowNightR, P::SkyLowNightG, P::SkyLowNightB]),
        saturation: if coloured { P::SkyColourDay.v() + (P::SkyColourNight.v() - P::SkyColourDay.v()) * night } else { 1.0 },
        reach: P::SkyReach.v(),
        gain: 1.0,
        one: 1.0,
        day,
        moon: Vec4::ZERO,
    }
}

/// How many times as fast as the light's own sun the sky's goes.
fn pace(sky: &SkyState) -> f32 {
    if !crate::vegas_sun::arcs(sky.vegas_sun) {
        return 1.0;
    }
    let way = |of: fn(&fnv_world::sky::Climate, f32) -> [f32; 3]| Vec3::from_array(of(&sky.climate, sky.hour)).distance(Vec3::from_array(of(&sky.climate, sky.hour + 0.01)));
    (way(crate::vegas_sun::sky_direction) / way(crate::vegas_sun::direction).max(1.0e-6)).clamp(0.0, 4.0)
}

/// What makes the air's light as bright over the whole sky as the weather's own is. Kept until the
/// sky changes: the sky's colour is asked for many times a frame.
fn matched(look: &Look) -> f32 {
    static KEPT: std::sync::Mutex<Option<(Look, f32)>> = std::sync::Mutex::new(None);
    let key = Look { air_scale: 1.0, air: 0.0, gain: 1.0, one: 1.0, tint: Vec3::ONE, horizon_tint: Vec3::ONE, saturation: 1.0, moon: Vec4::ZERO, pace: 1.0, ..*look };
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, scale)) = kept.as_ref().filter(|(k, _)| *k == key) {
        return *scale;
    }
    let (mut own, mut phys) = (0.0, 0.0);
    for (dir, share) in dome() {
        own += look.weather(dir).dot(LUMA) * share;
        phys += (crate::sky::eval_physical_sky(dir, look.sun_dir, look.clearness) + look.many * (1.0 - 0.45 * dir.y.max(0.0))).dot(LUMA) * share;
    }
    let scale = if phys > 1.0e-4 { (own / phys).clamp(0.0, 32.0) } else { 0.0 };
    *kept = Some((key, scale));
    scale
}

impl Look {
    /// The same, `much` times as bright and `colour` times as colourful, toward `dir`.
    pub fn lit(&self, dir: Vec3, much: f32, colour: f32) -> Vec3 {
        let c = if self.lights { self.shown(dir) } else { self.color(dir, Vec3::ZERO) };
        let grey = Vec3::splat(c.dot(LUMA));
        (grey + (c - grey) * colour).max(Vec3::ZERO) * much
    }

    /// This sky as what lights the world, the air's light with it, in the weather's own units.
    pub fn lighting(self) -> Look {
        Look { lights: true, gain: 1.0, ..self }
    }

    /// The sky toward `dir` with the air's own light.
    pub fn shown(&self, dir: Vec3) -> Vec3 {
        self.color(dir, if self.air > 0.0 { crate::sky::eval_physical_sky(dir, self.sun_dir, self.clearness) } else { Vec3::ZERO })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Look {
        let sky = crate::vegas_sun::clear_mojave(13.0, 0.0);
        let linear = |c: ColorType| Vec3::from_array(sky.color(c));
        Look {
            upper: linear(ColorType::SkyUpper),
            lower: linear(ColorType::SkyLower),
            horizon: linear(ColorType::Horizon),
            sun: Vec3::ONE,
            sun_dir: Vec3::Y,
            pace: 1.0,
            thick: 2.0,
            many: Vec3::ZERO,
            lights: false,
            wide: 1.0,
            glow: 0.0,
            air: 0.0,
            air_scale: 1.0,
            air_hue: 0.35,
            clearness: 0.9,
            tint: Vec3::ONE,
            horizon_tint: Vec3::ONE,
            saturation: 1.0,
            reach: 0.3,
            gain: 1.0,
            one: 1.0,
            day: 1.0,
            moon: Vec4::ZERO,
        }
    }

    #[test]
    fn a_plain_look_is_the_weathers_sky() {
        let look = plain();
        assert!(look.color(Vec3::Y, Vec3::ZERO).distance(look.upper) < 1e-3);
        let low = look.color(Vec3::X, Vec3::ZERO);
        assert!(low.dot(LUMA) > look.upper.dot(LUMA), "paler at the horizon");
    }

    #[test]
    fn the_tint_changes_the_colour_and_not_the_brightness_by_much() {
        let blue = Vec3::new(0.55, 0.78, 1.0);
        let look = Look { tint: blue / blue.dot(LUMA), saturation: 1.6, ..plain() };
        let (was, now) = (plain().color(Vec3::Y, Vec3::ZERO), look.color(Vec3::Y, Vec3::ZERO));
        assert!(now.z / now.x > was.z / was.x * 1.5, "{was} {now}");
        assert!((now.dot(LUMA) / was.dot(LUMA) - 1.0).abs() < 0.35, "{was} {now}");
    }

    #[test]
    fn the_air_has_the_weathers_brightness() {
        let look = Look { sun_dir: crate::vegas_sun::clear_mojave(13.0, 0.0).sun_dir(), ..plain() };
        let own: f32 = dome().map(|(dir, share)| look.weather(dir).dot(LUMA) * share).sum();
        let look = Look { air: 1.0, air_scale: matched(&look), ..look };
        let shown: f32 = dome().map(|(d, s)| look.shown(d).dot(LUMA) * s).sum();
        assert!((shown / own - 1.0).abs() < 0.05, "{shown} {own}");
        assert!((dome().map(|(_, s)| s).sum::<f32>() - std::f32::consts::TAU).abs() < 0.1);
    }

    #[test]
    fn the_haze_is_on_the_engines_scale() {
        assert!((clearness(1.0) - 0.915).abs() < 0.01 && clearness(0.0) == 1.0 && clearness(10.0) == 0.01);
    }
}
