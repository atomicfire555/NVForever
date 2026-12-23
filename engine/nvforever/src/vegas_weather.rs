//! Vegas Shaders' rain wetness, the weather's side (UNOFFICIAL port of WetnessEffects.cpp
//! `TickWeather`, Puddles.cpp `UpdateConstants` and HudRaindrops.cpp): how wet things are, how
//! full the puddles, how hard it rains, and a map of what is under a roof. The shader's side is
//! nvf_assets terrain_pbr.wesl `vegas_wet` and `vegas_drops`, with the `vegas-materials` row;
//! docs/design/vegas-shaders.md. Vegas Shaders' own defaults throughout.
use bevy::math::UVec4;
use bevy::prelude::*;
use bevy::render::globals::{VegasFrame, RAIN_COVER_SIDE as SIDE};
use nvf_play::phys::PhysState;
use nvf_play::player::Player;

/// WeatherTransitionSpeed 3 (a share per 20 seconds).
const RATE: f32 = 3.0 / 60.0;
/// Game hours of rain that fill the puddles, and of sun that dry them.
const FILL_HOURS: f32 = 0.5;
const DRY_HOURS: f32 = 3.0;
/// How fast they dry at night, as a share of the day's.
const NIGHT_DRYING: f32 = 0.35;
/// Game hours of snowfall that cover the ground, and that clear it.
const SNOW_HOURS: f32 = 0.3;
const THAW_HOURS: f32 = 12.0;
/// Seconds of rain that wet an object through, and that dry it.
const DROP_TIME: f32 = 20.0;
/// A cell of the rain cover (game units), as terrain_pbr.wesl `vegas_open_sky`.
const CELL: f32 = 48.0;
/// How far over and under the player a cell's ray looks.
const ABOVE: f32 = 3000.0;
const BELOW: f32 = 1500.0;
/// Rays a frame: into cells new to the window, and over again in the others (a door, a wreck).
const NEW_RAYS: usize = 96;
const AGAIN_RAYS: usize = 8;
/// The heights kept, over and under the player: a cell's 16 bits are a share of twice this.
const REACH: f32 = 4096.0;
/// No surface: far under everything.
const OPEN: f32 = f32::MIN;

/// How the wetness stands.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
struct Wet {
    wetness: f32,
    level: f32,
    raining: f32,
    objects: f32,
}

fn approach(at: f32, to: f32, step: f32) -> f32 {
    at + (to - at).clamp(-step, step)
}

impl Wet {
    /// One frame outdoors: `rain` 0 to 1, `dt` seconds, `hours` of game time gone by, `sun` 0 (night)
    /// to 1 (a clear day).
    fn step(&mut self, rain: f32, dt: f32, hours: f32, sun: f32) {
        self.wetness = approach(self.wetness, rain, RATE * dt);
        self.raining = approach(self.raining, rain, RATE * 4.0 * dt);
        self.objects = (self.objects + if rain > 0.0 { rain * dt / DROP_TIME } else { -dt / DROP_TIME }).clamp(0.0, 1.0);
        self.level = (self.level + if rain > 0.0 { rain * hours / FILL_HOURS } else { -hours / DRY_HOURS * (NIGHT_DRYING + (1.0 - NIGHT_DRYING) * sun) }).clamp(0.0, 1.0);
    }

    fn dry(&self) -> bool {
        *self == Self::default()
    }
}

/// How deep the snow lies after `hours` more, `falling` or not.
fn lying(snow: f32, falling: bool, hours: f32) -> f32 {
    (snow + if falling { hours / SNOW_HOURS } else { -hours / THAW_HOURS }).clamp(0.0, 1.0)
}

/// Game hours from `last` to `now` on the clock; none for a jump back or a load.
fn hours_gone(last: Option<f32>, now: f32) -> f32 {
    let gone = last.map_or(0.0, |l| (now - l).rem_euclid(24.0));
    if gone > 23.0 { 0.0 } else { gone }
}

/// The highest surface over each cell round the player, kept by the cell's place in the world so
/// that nothing is read twice as the window moves.
struct Cover {
    /// Each slot's cell (Bevy x and z, in cells) and height; `None` before its ray.
    slots: Vec<Option<([i32; 2], f32)>>,
    next: usize,
}

impl Default for Cover {
    fn default() -> Self {
        Self { slots: vec![None; SIDE * SIDE], next: 0 }
    }
}

fn slot(cell: [i32; 2]) -> usize {
    let side = SIDE as i32;
    (cell[0].rem_euclid(side) + side * cell[1].rem_euclid(side)) as usize
}

impl Cover {
    fn corner(at: Vec3) -> [i32; 2] {
        let half = SIDE as i32 / 2;
        [(at.x / CELL).floor() as i32 - half, (at.z / CELL).floor() as i32 - half]
    }

    /// Cast this frame's rays for the window round `at` (Bevy space). `ray` gives the highest
    /// surface at a Bevy x and z.
    fn look(&mut self, at: Vec3, mut ray: impl FnMut(f32, f32) -> Option<f32>) {
        let corner = Self::corner(at);
        let side = SIDE as i32;
        let mut read = |slots: &mut Vec<Option<([i32; 2], f32)>>, cell: [i32; 2]| {
            let top = ray((cell[0] as f32 + 0.5) * CELL, (cell[1] as f32 + 0.5) * CELL).unwrap_or(OPEN);
            slots[slot(cell)] = Some((cell, top));
        };
        let mut left = NEW_RAYS;
        // Nearest the middle first, ring by ring.
        'rings: for ring in 0..side / 2 + 1 {
            for z in (side / 2 - ring).max(0)..(side / 2 + ring).min(side) {
                for x in (side / 2 - ring).max(0)..(side / 2 + ring).min(side) {
                    let cell = [corner[0] + x, corner[1] + z];
                    if self.slots[slot(cell)].is_none_or(|(c, _)| c != cell) {
                        read(&mut self.slots, cell);
                        left -= 1;
                        if left == 0 {
                            break 'rings;
                        }
                    }
                }
            }
        }
        if left == NEW_RAYS {
            for _ in 0..AGAIN_RAYS {
                self.next = (self.next + 1) % (SIDE * SIDE);
                read(&mut self.slots, [corner[0] + (self.next % SIDE) as i32, corner[1] + (self.next / SIDE) as i32]);
            }
        }
    }

    /// The map as the shader reads it.
    fn write(&self, at: Vec3, out: &mut VegasFrame) {
        let corner = Self::corner(at);
        let base = at.y.round();
        let height = |i: usize| -> u32 {
            let wanted = |c: [i32; 2]| (0..SIDE as i32).contains(&(c[0] - corner[0])) && (0..SIDE as i32).contains(&(c[1] - corner[1]));
            let top = self.slots[i].filter(|(c, _)| wanted(*c)).map_or(OPEN, |(_, h)| h);
            (((top - base + REACH) / (2.0 * REACH)).clamp(0.0, 1.0) * 65535.0).round() as u32
        };
        for (w, word) in out.cover.iter_mut().enumerate() {
            let pair = |k: usize| height(w * 8 + 2 * k) | (height(w * 8 + 2 * k + 1) << 16);
            *word = UVec4::new(pair(0), pair(1), pair(2), pair(3));
        }
        out.cover_at = Vec4::new(corner[0] as f32, corner[1] as f32, base, 1.0);
    }
}

#[derive(Default)]
struct State {
    wet: Wet,
    snow: f32,
    hour: Option<f32>,
    cover: Cover,
}

#[allow(clippy::too_many_arguments)]
fn follow(
    time: Res<Time>,
    player: Option<Res<Player>>,
    sky: Option<Res<crate::sky::SkyState>>,
    mut phys: Option<ResMut<PhysState>>,
    graphics: Res<crate::graphics::Graphics>,
    code_mods: Res<bevy::render::globals::SurfaceWeather>,
    mut st: Local<State>,
    mut out: ResMut<VegasFrame>,
) {
    let st = &mut *st;
    let Some(sky) = sky.as_deref() else { return };
    let hours = hours_gone(st.hour, sky.hour);
    st.hour = Some(sky.hour);
    if sky.interior.is_some() {
        // No weather indoors: the puddles hold, the rest dries (what is drawn there is dry).
        let level = st.wet.level;
        st.wet.step(0.0, time.delta_secs(), 0.0, 0.0);
        st.wet.level = level;
        out.wet = Vec4::ZERO;
        out.snow = Vec4::ZERO;
        return;
    }
    let (height, fade) = crate::sky::sun_height_and_fade(sky);
    let sun = if height > 0.0 { fade } else { 0.0 } * if sky.weather.rainy || sky.weather.classification & 6 != 0 { 0.4 } else { 1.0 };
    st.wet.step(f32::from(sky.rain_on_water()), time.delta_secs(), hours, sun);
    // A code mod's wetness (`SurfaceWeather`: two 16-bit shares) wets things as the rain does.
    let (asked, asked_rain) = ((code_mods.0 & 0xffff) as f32 / 65535.0, (code_mods.0 >> 16) as f32 / 65535.0);
    // The falling snow keeps out from under roofs too, with or without the wetness.
    let snowing = graphics.vegas_snow && (sky.weather.classification | sky.look.prev.as_ref().map_or(0, |p| p.classification)) & 8 != 0;
    let wet = nvf_assets::vegas_materials::enabled() && (!st.wet.dry() || asked > 0.0);
    let w = st.wet;
    out.wet = if wet { Vec4::new(w.wetness.max(asked), w.level.max(((asked - 0.25) / 0.75).max(0.0)), w.raining.max(asked_rain), w.objects.max(asked)) } else { Vec4::ZERO };
    st.snow = if graphics.vegas_snow { lying(st.snow, snowing, hours) } else { 0.0 };
    out.snow = Vec4::new(st.snow, 0.0, 0.0, 0.0);
    if !(wet || snowing || st.snow > 0.0) {
        return;
    }
    if let (Some(p), Some(phys)) = (player.as_deref(), phys.as_deref_mut()) {
        let at = crate::world::game_to_bevy().transform_point(Vec3::from(p.feet));
        let filter = crate::shot_fx::casing_filter();
        let queries = phys.world.queries();
        st.cover.look(at, |x, z| queries.ray([x, -z, at.y + ABOVE], [0.0, 0.0, -1.0], ABOVE + BELOW, &filter).map(|h| h.point[2]));
        st.cover.write(at, &mut out);
    }
}

pub struct VegasWeatherPlugin;

impl Plugin for VegasWeatherPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VegasFrame>().init_resource::<bevy::render::globals::SurfaceWeather>().add_systems(PostUpdate, follow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_wets_and_the_sun_dries() {
        let mut w = Wet::default();
        for _ in 0..60 * 30 {
            w.step(1.0, 1.0 / 60.0, 1.0 / 3600.0, 0.0);
        }
        assert!(w.wetness == 1.0 && w.raining == 1.0 && w.objects == 1.0 && w.level > 0.999);
        w.level = 1.0;
        // The puddles outlast the rain: a clear day's three hours, or longer by night.
        w.step(0.0, 60.0, 1.5, 1.0);
        assert!(w.wetness == 0.0 && (w.level - 0.5).abs() < 1e-4);
        w.step(0.0, 60.0, 1.5, 0.0);
        assert!((w.level - 0.325).abs() < 1e-4);
        w.step(0.0, 60.0, 3.0, 1.0);
        assert!(w.dry());
    }

    #[test]
    fn a_load_dries_nothing() {
        assert_eq!(hours_gone(None, 5.0), 0.0);
        assert!((hours_gone(Some(23.5), 0.5) - 1.0).abs() < 1e-5);
        assert_eq!(hours_gone(Some(5.0), 4.9), 0.0);
    }

    #[test]
    fn snow_settles_fast_and_melts_slowly() {
        assert!((lying(0.0, true, 0.15) - 0.5).abs() < 1e-5);
        assert_eq!(lying(0.9, true, 1.0), 1.0);
        assert!((lying(1.0, false, 6.0) - 0.5).abs() < 1e-5);
    }

    /// What the shader reads back at a cell (terrain_pbr.wesl `vegas_cover_cell`).
    fn read(out: &VegasFrame, cell: [i32; 2]) -> f32 {
        let i = slot(cell);
        let word = out.cover[i / 8][(i / 2) % 4];
        (if i & 1 == 1 { word >> 16 } else { word & 0xffff }) as f32 / 65535.0 * 2.0 * REACH - REACH + out.cover_at.z
    }

    #[test]
    fn the_cover_holds_the_roofs_as_the_window_moves() {
        let roof = |x: f32, _z: f32| Some(if (0.0..480.0).contains(&x) { 9_200.0 } else { 9_000.0 });
        let mut c = Cover::default();
        let mut out = VegasFrame::default();
        for at in [Vec3::new(-70.0, 9_000.0, 130.0), Vec3::new(700.0, 9_010.0, -900.0)] {
            for _ in 0..SIDE * SIDE / NEW_RAYS + 1 {
                c.look(at, roof);
            }
            c.write(at, &mut out);
            let corner = [out.cover_at.x as i32, out.cover_at.y as i32];
            for z in 0..SIDE as i32 {
                for x in 0..SIDE as i32 {
                    let cell = [corner[0] + x, corner[1] + z];
                    let want = roof((cell[0] as f32 + 0.5) * CELL, 0.0).unwrap();
                    assert!((read(&out, cell) - want).abs() < 1.0, "{cell:?}");
                }
            }
        }
    }
}
