//! Vegas Shaders' sun and moon (UNOFFICIAL port of ShaderManager.cpp `computePhysicalSunDir` and
//! Sky.cpp `UpdateMoonlight`: PhysicalSunArc, PhysicalSunAmbientBalance, PhysicalSunWeatherCoupling
//! and PhysicalMoon), the row `vegas-sun`; docs/design/vegas-shaders.md. Under Physical lighting
//! only, which has its own colour and strength of sunlight, sky and moon glow: those stay as they
//! are, nothing is applied twice. Vegas Shaders' own defaults throughout.
use crate::sky::SkyState;
use bevy::prelude::*;
use fnv_world::sky::{day_factor, smoothstep, sun_direction, Climate, ColorType, Weather};
use nvf_assets::vegas_values::P;

const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

/// Unit vector towards the sun in game space: a circle that rises due east, stands `P::SunNoon` degrees over
/// the south at midday and sets due west, from the middle of sunrise to the middle of sunset
/// (ShaderManager.cpp `computePhysicalSunDir`). NVForever's dawn and dusk are timed by the game's own
/// sun, which crosses the horizon at sunrise's begin and sunset's end: so below [`LOW`], where Vegas
/// Shaders holds its light, the sun creeps up from there, and down to there, instead.
pub fn direction(c: &Climate, hour: f32) -> [f32; 3] {
    let (up, south) = P::SunNoon.v().to_radians().sin_cos();
    let [mut east, _, mut height] = sun_direction(c, hour, 0.0);
    if let Some(turned) = by_day(c, hour, (LOW / up).clamp(0.0, 0.5).asin()) {
        (height, east) = turned.sin_cos();
    }
    let (sin, cos) = P::SunTurn.v().to_radians().sin_cos();
    let north = -height * south;
    [east * cos + north * sin, north * cos - east * sin, height * up]
}

/// How high over the horizon (a sine) the light of the sun is at least by day.
const LOW: f32 = 0.08;

/// How far round its circle the sun is by day (0 rising, PI setting); under `low` it goes by the
/// game's own hours. `None` at night, or where the hours are none to go by.
fn by_day(c: &Climate, hour: f32, low: f32) -> Option<f32> {
    use std::f32::consts::PI;
    let (rise, set) = (c.sunrise.0, c.sunset.1);
    let (from, to) = ((rise + c.sunrise.1) * 0.5, (c.sunset.0 + set) * 0.5);
    let hour = hour.rem_euclid(24.0);
    if !(from >= rise && to <= set && to - from > 1.0) || hour < rise || hour > set {
        return None;
    }
    let creep = low / PI * (to - from);
    let (up, down) = (from + creep, to - creep);
    Some(if hour < up {
        low * (hour - rise) / (up - rise)
    } else if hour > down {
        PI - low * (set - hour) / (set - down)
    } else {
        PI * (hour - from) / (to - from)
    })
}

/// Where the sun stands for the sky itself (`PhysicalSunTrue`): on through the horizon at the middle of sunrise and
/// of sunset and up to some twenty degrees under it, while the light on things stays at [`LOW`] until it is gone. So
/// the red of a set sun leaves the sky within the hour, and the night's own colours take over.
pub fn sky_direction(c: &Climate, hour: f32) -> [f32; 3] {
    use std::f32::consts::PI;
    let (from, to) = ((c.sunrise.0 + c.sunrise.1) * 0.5, (c.sunset.0 + c.sunset.1) * 0.5);
    let day = to - from;
    if !(day > 1.0 && day < 23.0) {
        return direction(c, hour);
    }
    let since = (hour - from).rem_euclid(24.0);
    // (Half of the night goes to the evening before, half to the morning after.)
    let since = if since > (day + 24.0) * 0.5 { since - 24.0 } else { since };
    let (height, east) = (PI * (since / day).clamp(-0.18, 1.18)).sin_cos();
    let (up, south) = P::SunNoon.v().to_radians().sin_cos();
    let (sin, cos) = P::SunTurn.v().to_radians().sin_cos();
    let north = -height * south;
    let z = (height * up).max(-0.35);
    let level = Vec2::new(east * cos + north * sin, north * cos - east * sin).normalize_or(Vec2::X) * (1.0 - z * z).max(0.0).sqrt();
    [level.x, level.y, z]
}

/// Whether the sun goes that way: with the row `on` and its arc (`PhysicalSunArc`), or always
/// (`RealSunPath`).
pub fn arcs(on: bool) -> bool {
    (on && P::SunArc.on()) || P::SunPath.on()
}

/// The line the sun turns about (game space), for the shadow maps (`sky::aim_sun`).
pub fn axis() -> Vec3 {
    let (up, south) = P::SunNoon.v().to_radians().sin_cos();
    let (sin, cos) = P::SunTurn.v().to_radians().sin_cos();
    Vec3::new(up * sin, up * cos, south)
}

/// How overcast a weather is and whether it is a dust storm (`SampleSkyWeatherFactors`).
fn cover(w: &Weather) -> (f32, f32) {
    let overcast = if w.rainy || w.classification & 12 != 0 {
        0.85
    } else if w.classification & 2 != 0 {
        0.48
    } else {
        0.0
    };
    let dusty = w.edid.as_deref().is_some_and(|n| n.to_ascii_lowercase().contains("dust") || n.to_ascii_lowercase().contains("sandstorm"));
    (overcast, f32::from(dusty))
}

/// The weather now, across its fade: overcast and dust, 0 to 1. Thick fog counts as overcast.
fn weather(sky: &SkyState) -> (f32, f32) {
    if !P::SunClouded.on() {
        return (0.0, 0.0);
    }
    let (now, fade) = (cover(&sky.weather), sky.look.fade);
    let (overcast, dust) = match &sky.look.prev {
        Some(p) => {
            let old = cover(p);
            (old.0 + (now.0 - old.0) * fade, old.1 + (now.1 - old.1) * fade)
        }
        None => now,
    };
    let fog = sky.fog().map_or(0.0, |(_, far, strength)| if far > 1.0 { ((22_000f32.ln() - far.ln()) / (22_000f32.ln() - 6_000f32.ln())).clamp(0.0, 1.0) * strength.clamp(0.0, 1.0) } else { 0.0 });
    (overcast.max(fog * 0.65), dust)
}

/// How clear it is: what the cloud leaves of the direct light's effects.
fn clear(overcast: f32, raining: bool) -> f32 {
    let raining = raining && P::SunClouded.on();
    (1.0 - (overcast * 0.72).max(if raining { 0.85 } else { 0.0 })).clamp(0.15, 1.0)
}

/// The air's haze by the menu's sky (1 without its real air).
fn haze() -> f32 {
    if crate::vegas_sky::on() && P::SkyAir.on() { P::SkyAirHaze.v() } else { 1.0 }
}

/// The colour of the sun's or the moon's light on things now, in Vegas Shaders' units before
/// LightingScale (Sky.cpp `UpdateMoonlight`): the weather's sunlight, by day brighter as the sun
/// climbs and redder as it sinks, by night by the moon's phase and height.
pub fn sunlight(sky: &SkyState) -> Vec3 {
    let game = Vec3::from_array(sky.color(ColorType::Sunlight).map(crate::lights::linear_to_display));
    let night_hour = crate::vegas_level::hour(sky).0;
    // MoonBrightness.
    let much = if crate::vegas_sky::on() { 1.0 + (P::SkyMoon.v() - 1.0) * night_hour } else { 1.0 };
    if !sky.vegas_sun {
        return (game * much).powf(2.2);
    }
    let (overcast, dust) = weather(sky);
    let day = day_factor(&sky.climate, sky.sun_light_hour());
    let height = sky.sun_light_dir().y;
    let clear = clear(overcast, sky.weather.rainy);
    let luma = game.dot(LUMA);
    let hue = if luma > 1.0e-4 { game / luma } else { Vec3::ONE };
    let (base, thick) = (haze(), haze() + dust * 3.5 + overcast * 0.8);
    let mut out = game * much;
    let by_day = smoothstep(0.0, 1.0, (day - 0.15) / 0.55) * clear * (luma * 1.4).clamp(0.0, 1.0);
    if by_day > 1.0e-5 {
        let (air, reference) = (through_air(height.clamp(0.02, 1.0), thick), through_air(0.866, base));
        let through = air.dot(LUMA).max(1.0e-4);
        let turned = hue.lerp(air / through, 0.55 * by_day);
        let climb = (through / reference.dot(LUMA).max(1.0e-4)).clamp(0.15, 1.25).powf(0.35);
        let boost = 1.0 + (((1.0 + 0.55 * P::SunStrength.v()) * climb).clamp(0.55, 2.4) - 1.0) * by_day;
        out = (turned * (luma * boost)).clamp(Vec3::ZERO, Vec3::splat(3.0)) * much;
    }
    let night = smoothstep(0.0, 1.0, (0.48 - day) / 0.36);
    // (A night without a moon keeps the light its weather gives.)
    if night > 0.0 && sky.climate.has_moon() && P::MoonOn.on() {
        let moon = moon_now(sky);
        let scale = 1.0 + (moon.scale - 1.0) * night;
        out = out.dot(LUMA) * scale * hue.lerp(moon.hue, moon.lean);
    }
    out.max(Vec3::ZERO).powf(2.2)
}

/// The light of the sun or the moon as every effect of Vegas Shaders' takes it (`TESR_SunColor`, which `UpdateMoonlight`
/// scales with the world's own light): [`sunlight`] outdoors, a room's own light as it is.
pub fn effects_light(sky: &SkyState) -> Vec3 {
    if sky.interior.is_none() && nvf_assets::authored::physical_pbr() {
        return sunlight(sky);
    }
    Vec3::from(sky.color_bytes(ColorType::Sunlight).map(|b| (b / 255.0).clamp(0.0, 1.0).powf(2.2)))
}

/// The moon's own light in the air round it (SKY.pso.hlsl `TESR_MoonAtmo`); w: how thick the air is.
pub fn sky_glow(sky: &SkyState) -> Vec4 {
    let moon = moon_now(sky);
    let (overcast, dust) = weather(sky);
    (moon.hue * (0.045 * moon.seen * P::MoonGlow.v())).extend((haze() + dust * 3.5 + overcast * 0.8).clamp(0.5, 6.0))
}

/// What the air leaves of light from height `y` (the sine of its elevation).
fn through_air(y: f32, haze: f32) -> Vec3 {
    use crate::atmo_luts::{ATMO_H0, ATMO_RE};
    crate::sky::physical_sun_transmittance(ATMO_RE + ATMO_H0, y, crate::sky::physical_mie_coeff(1.0) * 1.11 * haze)
}

/// The moon now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moon {
    /// The strength of the sun's light by day, and of the moon's against the game's by night.
    pub strength: f32,
    /// What its colour leans to (luminance 1), and how far.
    pub hue: Vec3,
    pub lean: f32,
    /// Vegas Shaders' own factor on the night's stored light: 0.08 without a moon to about 1.4.
    scale: f32,
    /// How much moonlight there is, 0 to 1, for the balance.
    seen: f32,
    /// The disc's own tint.
    pub disc: Vec3,
}

/// The moon at height `y` in the sky, `lit` of it lit, with `day` 0 at night to 1 by day.
fn moon(y: f32, lit: f32, day: f32, overcast: f32, dust: f32, raining: bool) -> Moon {
    let night = smoothstep(0.0, 1.0, (0.48 - day) / 0.36);
    let risen = smoothstep(0.0, 1.0, (y + 0.02) / 0.16);
    let (air, reference) = (through_air(y.clamp(0.02, 1.0), 1.0 + dust * 3.5 + overcast * 0.8), through_air(0.866, 1.0));
    // Red near the horizon, silver high up.
    let cool = ((y - 0.12) / 0.35).clamp(0.0, 1.0);
    let hue = air * Vec3::ONE.lerp(Vec3::new(0.94, 0.99, 1.08), cool);
    let hue = hue / hue.dot(LUMA).max(1e-4);
    let height = (air.dot(LUMA) / reference.dot(LUMA).max(1e-4)).clamp(0.18, 1.25).powf(0.38);
    let seen = lit.clamp(0.0, 1.0).powf(1.85) * risen * clear(overcast, raining);
    let strength = 0.08 + (((0.85 + 0.55) * height).clamp(0.45, 2.2) - 0.08) * seen;
    let scale = 0.08 + (((0.85 + 0.55 * P::MoonStrength.v()) * height).clamp(0.45, 2.2) - 0.08) * seen;
    let disc = Vec3::ONE.lerp(hue, 0.75 * risen * night);
    let by_day = P::SunStrength.v();
    Moon { strength: by_day + (strength * P::MoonStrength.v() - by_day) * night, hue, lean: 0.65 * night * risen, scale, seen: seen * night, disc: disc / disc.dot(LUMA).max(1e-4) }
}

/// How much moonlight there is now, 0 to 1.
pub fn moon_share(sky: &SkyState) -> f32 {
    moon_now(sky).seen
}

/// The moon over `sky` now.
pub fn moon_now(sky: &SkyState) -> Moon {
    // A night without a moon keeps the light its weather gives (Vegas Shaders leaves 0.08 of it).
    if !sky.climate.has_moon() || !P::MoonOn.on() {
        let night = smoothstep(0.0, 1.0, (0.48 - day_factor(&sky.climate, sky.sun_light_hour())) / 0.36);
        return Moon { strength: P::SunStrength.v() + (P::MoonStrength.v() - P::SunStrength.v()) * night, hue: Vec3::ONE, lean: 0.0, scale: 1.0, seen: 0.0, disc: Vec3::ONE };
    }
    let (overcast, dust) = weather(sky);
    let lit = crate::night_sky::lit_share(sky.moon_phase());
    moon(-sky.sun_light_dir().y, lit, day_factor(&sky.climate, sky.sun_light_hour()), overcast, dust, sky.weather.rainy)
}

/// `colour` (linear) leaning toward the moon's own, as bright as before.
pub fn moonlit(colour: Vec3, moon: Moon) -> Vec3 {
    let luma = colour.dot(LUMA);
    colour.lerp(moon.hue * luma, moon.lean)
}

/// What the sky's light is dimmed to by `day` (0 at night, 1 by day) under sunlight of `sunlight`
/// (display luminance): full sun and moonlight stand out against it.
fn balance(day: f32, sunlight: f32, overcast: f32, raining: bool, moonlight: f32) -> f32 {
    let sun = smoothstep(0.0, 1.0, (day - 0.15) / 0.55) * clear(overcast, raining) * (sunlight * 1.4).clamp(0.0, 1.0);
    let (sunny, moony) = (P::SunBalance.v(), P::MoonBalance.v());
    let by_day = sunny + (1.0 - sunny) * overcast * 0.75;
    let by_night = moony + (1.0 - moony) * overcast * 0.65;
    (1.0 + (by_day - 1.0) * sun) * (1.0 + (by_night - 1.0) * moonlight)
}

/// The balance over `sky` now (outdoors).
pub fn balance_now(sky: &SkyState) -> f32 {
    let (overcast, _) = weather(sky);
    let sunlight = Vec3::from_array(sky.color(ColorType::Sunlight).map(crate::lights::linear_to_display)).dot(LUMA);
    balance(day_factor(&sky.climate, sky.sun_light_hour()), sunlight, overcast, sky.weather.rainy, moon_now(sky).seen)
}

/// Hand the row to the sky, and have it drawn again when the menu's values change.
pub fn follow(graphics: Res<crate::graphics::Graphics>, settings: Option<Res<crate::vegas_settings::VegasSettings>>, sky: Option<ResMut<SkyState>>, mut seen: Local<u32>) {
    let Some(mut sky) = sky else { return };
    let on = graphics.vegas_sun && nvf_assets::authored::physical_pbr();
    let changes = settings.map_or(0, |s| s.changes);
    let tuned = std::mem::replace(&mut *seen, changes) != changes;
    if sky.vegas_sun != on {
        info!("Vegas Shaders: sun and moon {}", if on { "on" } else { "off" });
        sky.set_vegas_sun(on);
    } else if on && tuned {
        sky.redraw();
    }
}

/// `VEGAS_DIMMER` for the tests that set it themselves (the bits of an `f32`; 0: none).
#[cfg(test)]
pub(crate) static DIMMER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A clear day in the Mojave for the tests here and vegas_gpu_tests.rs: its climate's hours and
/// moon. Its sunlight and its sky overhead by day are the game's own (docs/spec-notes/world.md), the sky lower down
/// is the Capital Wasteland's clear weather's, and the rest stands in.
#[cfg(test)]
pub(crate) fn clear_mojave(hour: f32, days: f32) -> SkyState {
    let mut sky = crate::sky::authored_session_sky();
    (sky.climate.sunrise, sky.climate.sunset, sky.climate.moons) = ((6.0, 8.0), (18.0, 20.0), 131);
    (sky.hour, sky.days_passed) = (hour, days);
    let mut colors = vec![vec![[0u8; 3]; 6]; fnv_world::sky::COLOR_TYPES];
    // Sunrise, day, sunset, night, high noon, midnight.
    for (ty, at) in [
        (ColorType::SkyUpper, [[60, 70, 140], [50, 71, 135], [60, 70, 140], [8, 12, 28], [72, 91, 159], [8, 12, 28]]),
        (ColorType::SkyLower, [[150, 120, 120], [123, 156, 242], [160, 110, 90], [12, 16, 32], [123, 156, 242], [12, 16, 32]]),
        (ColorType::Horizon, [[200, 150, 110], [162, 194, 204], [210, 130, 80], [16, 20, 36], [162, 194, 204], [16, 20, 36]]),
        (ColorType::Ambient, [[80, 80, 100], [100, 105, 115], [80, 75, 90], [30, 36, 56], [100, 105, 115], [30, 36, 56]]),
        (ColorType::Sunlight, [[255, 157, 111], [255, 227, 170], [255, 173, 83], [60, 70, 110], [255, 227, 170], [50, 60, 100]]),
        (ColorType::Stars, [[255, 255, 255]; 6]),
        (ColorType::Sun, [[255, 200, 150], [255, 196, 136], [255, 190, 130], [60, 70, 110], [255, 196, 136], [50, 60, 100]]),
    ] {
        // (`VEGAS_NIGHT`: the night's colours of the sky and the light all round times that, for a darker weather.)
        let night = std::env::var("VEGAS_NIGHT").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
        colors[ty as usize] = at.to_vec();
        if !matches!(ty, ColorType::Sunlight | ColorType::Sun) {
            [3, 5].iter().for_each(|i| colors[ty as usize][*i] = at[*i].map(|v: u8| (f32::from(v) * night) as u8));
        }
    }
    // (`VEGAS_DIMMER`: a weather mod's clear day, its sunlight pale and that many times as strong, as in the log in the tests
    // below.)
    let dimmer = f32::from_bits(DIMMER.load(std::sync::atomic::Ordering::Relaxed));
    if let Some(dimmer) = std::env::var("VEGAS_DIMMER").ok().and_then(|v| v.parse::<f32>().ok()).or((dimmer > 0.0).then_some(dimmer)) {
        colors[ColorType::Sunlight as usize][1] = [255, 248, 238];
        colors[ColorType::SkyUpper as usize] = [[171, 164, 216], [62, 138, 214], [130, 176, 214], [0, 0, 0], [62, 138, 214], [0, 0, 0]].to_vec();
        let mut space = fnv_world::imagespace::Cinematic::default();
        space.hdr.v[fnv_world::imagespace::HDR_SUNLIGHT_DIMMER] = dimmer;
        space.hdr.v[fnv_world::imagespace::HDR_GRASS_DIMMER] = 1.0;
        sky.image_space = Some(space);
    }
    sky.weather = Weather { classification: 1, fog: [5_000.0, 120_000.0, 5_000.0, 120_000.0, 1.0, 1.0], colors, ..Default::default() };
    sky
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sunlight_is_vegas_shaders() {
        let at = |hour: f32, days: f32, on: bool| {
            let mut sky = clear_mojave(hour, days);
            sky.set_vegas_sun(on);
            sunlight(&sky)
        };
        let (noon, plain) = (at(13.0, 0.0, true), at(13.0, 0.0, false));
        // About half as strong again on the stored colour at midday (PhysicalSunStrength 1).
        assert!((noon.dot(LUMA) / plain.dot(LUMA)).powf(1.0 / 2.2) > 1.4 && noon.dot(LUMA) < 3.2, "{noon} {plain}");
        let dusk = at(18.5, 0.0, true);
        assert!(dusk.x / dusk.z > noon.x / noon.z, "{dusk}");
        let (full, new) = (at(0.5, 0.0, true), at(0.5, 12.0, true));
        assert!(full.dot(LUMA) > 0.05 && new.dot(LUMA) < 0.01, "{full} {new}");
    }

    /// The sun on things in New Vegas itself, from a player's log of Vegas Shaders 1.1.8 (`DeferredSun: sun colour
    /// from the light`, `sun step`) one clear morning at Goodsprings: how high it stood, and its colour. Its strength is the
    /// weather's own dimmer's, 3 at eight and less toward noon, so that only has to fall slowly here.
    #[test]
    fn the_sun_is_as_in_a_log_of_new_vegas() {
        for (hour, height) in [(7.85, 0.156), (8.38, 0.250), (9.13, 0.374), (10.83, 0.596), (17.21, 0.320)] {
            let y = direction(&sky(hour).climate, hour)[2];
            assert!((y - height).abs() < 0.003, "{hour}: {y} against {height}");
        }
        let mut before = 3.1;
        for (hour, theirs) in [(8.0, [4.709, 3.714, 2.777]), (8.31, [4.712, 3.981, 3.186]), (9.25, [4.497, 4.050, 3.491]), (10.83, [4.102, 3.824, 3.450])] {
            let mut sky = sky(hour);
            sky.weather.colors[ColorType::Sunlight as usize] = vec![[255, 248, 238]; 6];
            let (ours, theirs) = (sunlight(&sky).powf(1.0 / 2.2), Vec3::from_array(theirs));
            let dimmer = theirs / ours;
            assert!((dimmer / dimmer.x - 1.0).abs().max_element() < 0.04, "{hour}: {ours} against {theirs}");
            assert!(dimmer.x > 2.5 && dimmer.x < before + 0.03, "{hour}: {dimmer}");
            before = dimmer.x;
        }
    }

    /// The sky's own sun goes with the light's by day, is on the horizon in the middle of sunrise and of sunset, and is
    /// so far under it by the end of either that the sky has nothing left of its light.
    #[test]
    fn the_sky_is_done_with_a_set_sun_before_the_light_is() {
        let c = sky(12.0).climate;
        let (sky_at, light_at) = (|h: f32| Vec3::from_array(sky_direction(&c, h)), |h: f32| Vec3::from_array(direction(&c, h)));
        for h in [8.0, 10.0, 13.0, 16.0, 18.0] {
            assert!(sky_at(h).distance(light_at(h)) < 1.0e-3, "{h}: {} {}", sky_at(h), light_at(h));
        }
        assert!(sky_at(7.0).z.abs() < 1.0e-3 && sky_at(19.0).z.abs() < 1.0e-3, "{} {}", sky_at(7.0), sky_at(19.0));
        assert!(sky_at(19.65).z < -0.105 && light_at(19.65).z > 0.0, "{} {}", sky_at(19.65), light_at(19.65));
        for i in 0..480 {
            let (now, next) = (sky_at(i as f32 * 0.05), sky_at(i as f32 * 0.05 + 0.05));
            assert!((now.length() - 1.0).abs() < 1.0e-3 && (now.z < -0.3 || now.distance(next) < 0.03), "{i}: {now} {next}");
        }
    }

    /// By the hour the sun only climbs and only sinks, and is over the horizon from sunrise's begin to sunset's end.
    #[test]
    fn the_sun_has_no_jumps() {
        let c = sky(12.0).climate;
        let at = |i: i32| Vec3::from_array(direction(&c, i as f32 * 0.05));
        for i in 0..480 {
            let (now, next) = (at(i), at(i + 1));
            assert!(now.distance(next) < 0.03, "{i}: {now} {next}");
            assert!((now.length() - 1.0).abs() < 1.0e-3);
            assert_eq!(now.z > 0.0, i > 120 && i < 400, "{i}: {now}");
        }
    }

    fn sky(hour: f32) -> SkyState {
        let mut sky = clear_mojave(hour, 0.0);
        sky.set_vegas_sun(true);
        sky
    }

    #[test]
    fn the_sun_rises_east_stands_south_at_noon_and_sets_west() {
        let c = sky(12.0).climate;
        let (rise, set) = (c.sunrise.0, c.sunset.1);
        let at = |h: f32| Vec3::from_array(direction(&c, h));
        assert!(at(rise).distance(Vec3::X) < 1e-4 && at(set).distance(Vec3::NEG_X) < 1e-4);
        let noon = at((rise + set) * 0.5);
        assert!((noon.z.asin().to_degrees() - 45.0).abs() < 1e-3 && noon.y < 0.0 && noon.x.abs() < 1e-4, "{noon}");
        for i in 0..96 {
            let h = i as f32 * 0.25;
            let d = at(h);
            // A unit vector, square to the axis, and over the horizon exactly when the game's own is.
            assert!((d.length() - 1.0).abs() < 1e-5 && d.dot(axis()).abs() < 1e-5, "{h}: {d}");
            let own = sun_direction(&c, h, 9f32.to_radians())[2];
            assert!(own.abs() < 1e-3 || (own > 0.0) == (d.z > 0.0), "{h}");
        }
    }

    #[test]
    fn the_sky_uses_the_path_only_while_the_row_is_on() {
        let mut s = sky(13.0);
        assert!(s.sun_elevation() < 45.0 + 0.01 && s.sun_elevation() > 45.0 - 3.0, "{}", s.sun_elevation());
        assert!(Vec3::from_array(s.sun_dir_game()).distance(Vec3::from_array(direction(&s.climate, 13.0))) < 1e-6);
        // What people see (detection) stays the game's own.
        assert_eq!(s.real_sun_dir_game(), sun_direction(&s.climate, s.real_hour(), 9f32.to_radians()));
        s.set_vegas_sun(false);
        assert_eq!(s.sun_dir_game(), sun_direction(&s.climate, 13.0, 9f32.to_radians()));
        assert_eq!(s.light_balance(), 1.0);
    }

    #[test]
    fn a_full_moon_lights_the_night_and_a_new_one_hardly() {
        let high = |lit: f32, over: f32| moon(0.7, lit, 0.0, over, 0.0, false);
        assert!(high(1.0, 0.0).strength > 1.2 && (high(0.0, 0.0).strength - 0.08).abs() < 1e-6);
        assert!(high(0.5, 0.0).strength < 0.6 && high(1.0, 0.85).strength < high(1.0, 0.0).strength);
        // By day nothing of it.
        let day = moon(0.7, 1.0, 1.0, 0.0, 0.0, false);
        assert_eq!((day.strength, day.lean, day.seen, day.disc), (1.0, 0.0, 0.0, Vec3::ONE / Vec3::ONE.dot(LUMA)));
        // Low it is red, high it is silver; the light keeps its brightness.
        let low = moon(0.08, 1.0, 0.0, 0.0, 0.0, false);
        let blue = |m: Moon| m.hue.z / m.hue.x;
        assert!(blue(low) < 0.5 && blue(high(1.0, 0.0)) > 1.5 * blue(low), "{low:?}");
        let c = Vec3::new(0.02, 0.03, 0.06);
        assert!((moonlit(c, low).dot(LUMA) - c.dot(LUMA)).abs() < 1e-5);
    }

    #[test]
    fn full_sun_dims_the_skys_light_and_cloud_gives_it_back() {
        assert!((balance(1.0, 0.9, 0.0, false, 0.0) - 0.60).abs() < 1e-5);
        assert!(balance(1.0, 0.9, 0.85, true, 0.0) > 0.95);
        assert_eq!(balance(0.0, 0.9, 0.0, false, 0.0), 1.0);
        assert!((balance(0.0, 0.1, 0.0, false, 1.0) - 0.75).abs() < 1e-5);
        for h in 0..24 {
            let b = sky(h as f32).light_balance();
            assert!((0.55..=1.0).contains(&b), "{h}: {b}");
        }
        assert!(sky(13.0).light_balance() < 0.65 && sky(6.5).light_balance() > 0.9);
    }
}
