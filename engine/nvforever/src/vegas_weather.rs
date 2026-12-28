//! Vegas Shaders' rain wetness, the weather's side (UNOFFICIAL port of WetnessEffects.cpp
//! `TickWeather`, Puddles.cpp `UpdateConstants` and HudRaindrops.cpp): how wet things are, how
//! full the puddles, how hard it rains, and a map of what is under a roof. The shader's side is
//! nvf_assets terrain_pbr.wesl `vegas_wet` and `vegas_drops`, with the `vegas-materials` row;
//! docs/design/vegas-shaders.md. The numbers are the menu's (`P`).
use bevy::math::UVec4;
use bevy::prelude::*;
use bevy::render::globals::{VegasFrame, RAIN_COVER_SIDE as SIDE};
use nvf_assets::vegas_values::P;
use nvf_play::phys::PhysState;
use nvf_play::player::Player;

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
        // WeatherTransitionSpeed is a share per 20 seconds of three.
        let (rate, wets, night) = (P::WetSpeed.v() / 60.0, P::DropsTime.v(), P::PuddleNight.v());
        self.wetness = approach(self.wetness, rain, rate * dt);
        self.raining = approach(self.raining, rain, rate * 4.0 * dt);
        self.objects = (self.objects + if rain > 0.0 { rain * dt / wets } else { -dt / wets }).clamp(0.0, 1.0);
        self.level = (self.level + if rain > 0.0 { rain * hours / P::PuddleFill.v() } else { -hours / P::PuddleDry.v() * (night + (1.0 - night) * sun) }).clamp(0.0, 1.0);
    }

    fn dry(&self) -> bool {
        *self == Self::default()
    }
}

/// How deep the snow lies after `hours` more, `falling` or not.
fn lying(snow: f32, falling: bool, hours: f32) -> f32 {
    (snow + if falling { hours / P::SnowGrow.v() } else { -hours / P::SnowThaw.v() }).clamp(0.0, 1.0)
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

/// How the weather lies on the arms and the gun (GearWeather.h `Step`): wet, frosted, dusty and
/// muddy, each 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Gear {
    on: Vec4,
    moving: f32,
    feet: Option<Vec3>,
}

/// What the weather does to them now.
#[derive(Clone, Copy, Debug, Default)]
struct Blows {
    rain: f32,
    ground: f32,
    snow: f32,
    storm: f32,
    wind: f32,
    outdoors: bool,
    under: bool,
}

impl Gear {
    /// `dt` seconds: each layer builds up while its weather is on, and goes at a rate of its own.
    fn step(&mut self, b: Blows, dt: f32, pace: f32) {
        let t = dt.clamp(0.0, 0.5) * pace.max(0.0);
        let out = b.outdoors && !b.under;
        let of = |v: f32| if out { v.clamp(0.0, 1.0) } else { 0.0 };
        let (rain, snow, storm) = (of(b.rain), of(b.snow), of(b.storm));
        let dust = if rain <= 0.01 { of((b.wind - 0.5) * 2.0) } else { 0.0 };
        let splash = of(b.ground) * self.moving;
        let go = |under: f32, room: f32, rest: f32| if b.under { -1.0 / under } else if !b.outdoors { -1.0 / room } else { -1.0 / rest };
        let rate = Vec4::new(
            if b.under { 2.0 } else if rain > 0.01 { rain / 20.0 } else { go(1.0, 90.0, 180.0) },
            if snow > 0.01 { snow / 60.0 } else { go(5.0, 45.0, if rain > 0.01 { 30.0 } else { 240.0 }) },
            if storm > 0.01 || dust > 0.01 { storm / 30.0 + dust / 180.0 } else if b.under { -0.2 } else if rain > 0.01 { -1.0 / 40.0 } else { go(5.0, 600.0, 300.0) },
            if splash > 0.01 { splash / 45.0 } else { go(5.0, 360.0, 600.0) },
        );
        self.on = (self.on + rate * t).clamp(Vec4::ZERO, Vec4::ONE);
    }

    /// How fast you go, a share of 250 units a second.
    fn walk(&mut self, feet: Vec3, dt: f32) {
        if let (Some(was), true) = (self.feet, dt > 0.0) {
            let speed = feet.distance(was) / dt;
            let to = if speed > 1000.0 { 0.0 } else { (speed / 250.0).min(1.0) };
            self.moving += (to - self.moving) * (dt * 4.0).min(1.0);
        }
        self.feet = Some(feet);
    }

    /// What the shader gets (vegas_marks.wesl `vegas_gear`): the layers, and a clock with the snow
    /// and the sand that blow now, and how much bare skin takes.
    fn shown(&self, b: Blows, clock: f32) -> (Vec4, Vec4) {
        if !P::GearOn.on() {
            return (Vec4::ZERO, Vec4::ZERO);
        }
        let force = P::GearForce.v() as i32;
        let on = match force {
            1..=4 => Vec4::from_array(std::array::from_fn(|i| f32::from(i as i32 == force - 1))),
            5 => Vec4::splat(0.6),
            _ => self.on,
        };
        let out = b.outdoors && !b.under;
        let now = match force {
            2 => (1.0, 0.0),
            3 => (0.0, 1.0),
            5 => (0.6, 0.6),
            1 | 4 => (0.0, 0.0),
            _ if out => (b.snow, b.storm),
            _ => (0.0, 0.0),
        };
        let all = P::GearMuch.v();
        let (frost, sand) = (P::GearFrost.v(), P::GearSand.v());
        let one = |v: f32| v.clamp(0.0, 1.0);
        let on = on * all * Vec4::new(P::GearWet.v(), frost, sand, P::GearMud.v());
        (on.clamp(Vec4::ZERO, Vec4::ONE), Vec4::new(clock, one(now.0 * all * frost), one(now.1 * all * sand), P::GearSkin.v()))
    }
}

#[derive(Default)]
struct State {
    gear: Gear,
    wet: Wet,
    snow: f32,
    hour: Option<f32>,
    cover: Cover,
    drifts: Drifts,
}

#[allow(clippy::too_many_arguments)]
fn follow(
    time: Res<Time>,
    player: Option<Res<Player>>,
    sky: Option<Res<crate::sky::SkyState>>,
    mut phys: Option<ResMut<PhysState>>,
    graphics: Res<crate::graphics::Graphics>,
    code_mods: Res<bevy::render::globals::SurfaceWeather>,
    (under, frontier): (Option<Res<crate::underwater::CameraSubmerged>>, Option<Res<crate::frontier_weather::FrontierWeather>>),
    mut st: Local<State>,
    mut out: ResMut<VegasFrame>,
) {
    let st = &mut *st;
    let Some(sky) = sky.as_deref() else { return };
    let hours = hours_gone(st.hour, sky.hour);
    st.hour = Some(sky.hour);
    // The weather on the arms and the gun, indoors and out.
    let classes = sky.weather.classification | sky.look.prev.as_ref().map_or(0, |p| p.classification);
    let outdoors = sky.interior.is_none();
    let blows = Blows {
        rain: f32::from(outdoors && (P::RainForce.on() || sky.rain_on_water())),
        ground: st.wet.wetness.max(st.wet.level),
        snow: f32::from(P::SnowForce.on() || classes & 8 != 0),
        storm: out.air.x,
        wind: f32::from(sky.weather.wind_speed) / 255.0,
        outdoors,
        under: under.is_some_and(|u| u.0),
    };
    if let Some(p) = player.as_deref() {
        st.gear.walk(Vec3::from(p.feet), time.delta_secs());
    }
    st.gear.step(blows, time.delta_secs(), P::GearPace.v());
    (out.marks[450], out.marks[451]) = st.gear.shown(blows, time.elapsed_secs() % 3600.0);
    // The gamma of the textures (over 2.2, which is how they are read; 0: as they are) and which
    // way surfaces look for the sky's light (0: all round, else 1 and how far to their own).
    let night = crate::vegas_level::hour(sky).0;
    let (day_gamma, night_gamma) = (P::TintGamma.v(), P::TintGammaNight.v());
    let day_gamma = if day_gamma <= 1.0 { 2.2 } else { day_gamma };
    let gamma = if night_gamma < 1.0 || !outdoors { day_gamma } else { day_gamma + (night_gamma - day_gamma) * night };
    let along = if P::SkyAlong.on() { 1.0 + P::SkyAlongBy.at(night, !outdoors).clamp(1.0e-3, 1.0) } else { 0.0 };
    let land = if P::SkyAlong.on() { 1.0 + P::SkyAlongLand.at(night, false).clamp(1.0e-3, 1.0) } else { 0.0 };
    let colour = P::LandSkyColour.at(night, false) / P::SkyLightColour.at(night, false).max(1.0e-3) - 1.0;
    out.marks[449] = Vec4::new(if (gamma - 2.2).abs() > 1.0e-3 { gamma / 2.2 } else { 0.0 }, land, colour, along);
    if sky.interior.is_some() {
        // No weather indoors: the puddles hold, the rest dries (what is drawn there is dry).
        let level = st.wet.level;
        st.wet.step(0.0, time.delta_secs(), 0.0, 0.0);
        st.wet.level = level;
        out.wet = Vec4::ZERO;
        out.snow.x = 0.0;
        return;
    }
    let (height, fade) = crate::sky::sun_height_and_fade(sky);
    let sun = if height > 0.0 { fade } else { 0.0 } * if sky.weather.rainy || sky.weather.classification & 6 != 0 { 0.4 } else { 1.0 };
    let rain = P::RainForce.on() || sky.rain_on_water();
    st.wet.step(f32::from(rain), time.delta_secs(), hours, sun);
    // A code mod's wetness (`SurfaceWeather`: two 16-bit shares) wets things as the rain does.
    let (asked, asked_rain) = ((code_mods.0 & 0xffff) as f32 / 65535.0, (code_mods.0 >> 16) as f32 / 65535.0);
    // The falling snow keeps out from under roofs too, with or without the wetness.
    let snowing = (graphics.vegas_snow || P::FallOn.on()) && (P::SnowForce.on() || (sky.weather.classification | sky.look.prev.as_ref().map_or(0, |p| p.classification)) & 8 != 0);
    // Forced, to try it in dry weather (`WetnessEffects.Debug`, `Puddles.Debug`; -1: by the weather).
    let forced = |p: P, by: f32| if p.v() >= 0.0 { p.v() } else { by };
    let mut w = st.wet;
    (w.wetness, w.raining) = (forced(P::ForceWet, w.wetness), forced(P::ForceRain, w.raining));
    w.objects = forced(P::ForceWet, w.objects);
    w.level = forced(P::ForcePuddles, forced(P::ForcePools, w.level));
    let wet = (nvf_assets::vegas_materials::enabled() || P::MirrorOn.on() || P::FallOn.on()) && (!w.dry() || asked > 0.0);
    out.wet = if wet { Vec4::new(w.wetness.max(asked), w.level.max(((asked - 0.25) / 0.75).max(0.0)), w.raining.max(asked_rain), w.objects.max(asked)) } else { Vec4::ZERO };
    st.snow = if graphics.vegas_snow { lying(st.snow, snowing, hours) } else { 0.0 };
    out.snow.x = st.snow;
    let kept = graphics.vegas_snow && P::SnowKept.on();
    if !kept {
        st.drifts = Drifts::default();
        out.marks[7] = Vec4::ZERO;
    }
    // (Vegas Shaders' shade under roofs reads the cover too, and so do The Frontier's snow and rain.)
    let roofs = P::RoofOn.on();
    if !(roofs || wet || snowing || frontier.is_some_and(|f| f.now().is_some()) || st.snow > 0.0 || st.drifts.most > 0.0) {
        return;
    }
    if let (Some(p), Some(phys)) = (player.as_deref(), phys.as_deref_mut()) {
        let at = crate::world::game_to_bevy().transform_point(Vec3::from(p.feet));
        let filter = crate::shot_fx::casing_filter();
        let queries = phys.world.queries();
        st.cover.look(at, |x, z| queries.ray([x, -z, at.y + ABOVE], [0.0, 0.0, -1.0], ABOVE + BELOW, &filter).map(|h| h.point[2]));
        st.cover.write(at, &mut out);
        if kept {
            let toward = if height > 0.0 { sky.sun_dir().normalize_or(Vec3::Y) } else { Vec3::Y };
            let light = if height > 0.0 { sun } else { 0.0 };
            let top = |x: f32, z: f32| queries.ray([x, -z, at.y + ABOVE], [0.0, 0.0, -1.0], ABOVE + BELOW, &filter).map(|h| h.point[2]);
            // Bevy's way to the sun as the game has it (x east, y north, z up).
            let lit = |p: Vec3| queries.ray([p.x, -p.z, p.y + 12.0], [toward.x, -toward.z, toward.y], 6000.0, &filter).is_none();
            st.drifts.look(at, st.snow, top, lit);
            st.drifts.step(snowing, hours, light);
            st.drifts.write(st.snow, &mut out);
            out.snow.x = st.snow.max(st.drifts.most);
        }
    }
}

/// The snow kept spot by spot in a map round the player (SnowAccumulation.cpp `Persistent`): it melts
/// first where the sun is, and gathers in hollows.
struct Drifts {
    /// By the cell's place in the world, so that nothing moves as the map does.
    cells: Vec<Spot>,
    /// The cell at the map's corner.
    corner: IVec2,
    next: usize,
    /// The most that lies anywhere in the map.
    most: f32,
}

#[derive(Clone, Copy, Default)]
struct Spot {
    cell: Option<IVec2>,
    lies: f32,
    /// The height of what is there, and whether the sun reaches it.
    top: Option<f32>,
    lit: bool,
    /// 0.5 on level ground, more in a hollow, less on an edge.
    hollow: f32,
}

const DRIFTS: i32 = 64;

impl Default for Drifts {
    fn default() -> Self {
        Drifts { cells: vec![Spot::default(); (DRIFTS * DRIFTS) as usize], corner: IVec2::MAX, next: 0, most: 0.0 }
    }
}

impl Drifts {
    fn size() -> f32 {
        P::SnowMapSize.v() / DRIFTS as f32
    }

    fn slot(cell: IVec2) -> usize {
        (cell.x.rem_euclid(DRIFTS) + DRIFTS * cell.y.rem_euclid(DRIFTS)) as usize
    }

    /// Reads a few cells: how high they are and whether the sun is on them. A cell new to the map has
    /// as much snow as there is all over.
    fn look(&mut self, at: Vec3, snow: f32, top: impl Fn(f32, f32) -> Option<f32>, lit: impl Fn(Vec3) -> bool) {
        let size = Self::size();
        self.corner = (Vec2::new(at.x, at.z) / size).floor().as_ivec2() - DRIFTS / 2;
        for y in 0..DRIFTS {
            for x in 0..DRIFTS {
                let cell = self.corner + IVec2::new(x, y);
                let spot = &mut self.cells[Self::slot(cell)];
                if spot.cell != Some(cell) {
                    *spot = Spot { cell: Some(cell), lies: snow, top: None, lit: true, hollow: 0.5 };
                }
            }
        }
        for _ in 0..16 {
            // Nearer ones no oftener: a whole turn takes four seconds or so.
            self.next = (self.next + 1201) % self.cells.len();
            let i = self.next;
            let Some(cell) = self.cells[i].cell else { continue };
            let mid = (cell.as_vec2() + 0.5) * size;
            let high = top(mid.x, mid.y);
            let near = |d: IVec2| self.cells[Self::slot(cell + d)].top.filter(|_| self.cells[Self::slot(cell + d)].cell == Some(cell + d));
            let round: Vec<f32> = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y].into_iter().filter_map(near).collect();
            let hollow = high.filter(|_| round.len() > 1).map_or(0.5, |h| {
                let mean = round.iter().map(|r| r.clamp(h - size, h + size)).sum::<f32>() / round.len() as f32;
                (0.5 + (mean - h) / size).clamp(0.0, 1.0)
            });
            let sunny = high.is_none_or(|h| lit(Vec3::new(mid.x, h, mid.y)));
            let spot = &mut self.cells[i];
            (spot.top, spot.lit, spot.hollow) = (high, sunny, hollow);
        }
    }

    fn step(&mut self, falling: bool, hours: f32, light: f32) {
        let drifts = P::SnowDrifts.v();
        let shade = P::SnowShade.v();
        self.most = 0.0;
        for s in &mut self.cells {
            if falling {
                s.lies += hours / P::SnowGrow.v() * (1.0 + drifts * (s.hollow - 0.5) * 1.6);
            } else {
                let sun = if s.lit { shade + (1.0 - shade) * light } else { shade };
                s.lies -= hours / P::SnowThaw.v() * sun * (1.0 - drifts * (s.hollow - 0.5) * 0.8);
            }
            // A hollow holds more than a ridge.
            s.lies = s.lies.clamp(0.0, 1.0 - drifts * (0.5 - s.hollow).max(0.0));
            self.most = self.most.max(s.lies);
        }
    }

    /// `marks[7]`: the corner's cell, one over a cell's size, 1 + how much lies beyond the map; the
    /// cells a byte each from `ink[1280]`.
    fn write(&self, snow: f32, out: &mut VegasFrame) {
        out.marks[7] = Vec4::new(self.corner.x as f32, self.corner.y as f32, 1.0 / Self::size(), 1.0 + snow);
        let byte = |i: i32| {
            let cell = self.corner + IVec2::new(i % DRIFTS, i / DRIFTS);
            (self.cells[Self::slot(cell)].lies * 255.0).round() as u8
        };
        crate::vegas_marks::ink(out, 1280 * 16, (0..DRIFTS * DRIFTS).map(byte));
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
    fn kept_snow_melts_in_the_sun_first_and_fills_hollows() {
        let mut d = Drifts::default();
        // A pit in the middle, a wall's shade over the west half.
        let top = |x: f32, z: f32| Some(if x.abs() < 200.0 && z.abs() < 200.0 { -100.0 } else { 0.0 });
        let lit = |p: Vec3| p.x > 0.0;
        for _ in 0..1200 {
            d.look(Vec3::ZERO, 0.0, top, lit);
        }
        for _ in 0..200 {
            d.step(true, 0.01, 0.0);
        }
        let at = |d: &Drifts, x: f32, z: f32| d.cells[Drifts::slot((Vec2::new(x, z) / Drifts::size()).floor().as_ivec2())];
        assert!(at(&d, 170.0, 100.0).hollow > at(&d, 900.0, 900.0).hollow, "at the pit's side");
        assert!(at(&d, 900.0, 900.0).lies > 0.1, "{:?}", at(&d, 900.0, 900.0).lies);
        for _ in 0..60 {
            d.step(false, 0.01, 1.0);
        }
        assert!(at(&d, 900.0, 900.0).lies < at(&d, -900.0, 900.0).lies, "the shade keeps it");
        let mut out = VegasFrame::default();
        d.write(0.25, &mut out);
        assert!((out.marks[7].w - 1.25).abs() < 1e-6 && out.ink[1280..1536].iter().any(|w| *w != UVec4::ZERO));
        // Far off, the map starts anew.
        d.look(Vec3::X * 1.0e5, 0.1, top, lit);
        assert!(d.cells.iter().all(|c| (c.lies - 0.1).abs() < 1e-6));
    }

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

    #[test]
    fn the_weather_gathers_on_the_gear_and_goes_again() {
        let mut g = Gear::default();
        let rain = Blows { rain: 1.0, ground: 1.0, outdoors: true, ..default() };
        for i in 0..40 {
            g.walk(Vec3::X * i as f32 * 125.0, 0.5);
            g.step(rain, 0.5, 1.0);
        }
        assert!(g.on.x > 0.99 && g.on.w > 0.3 && g.on.y == 0.0, "wet in 20 seconds, muddy from walking: {:?}", g.on);
        let was = g.on;
        g.step(Blows::default(), 0.5, 1.0);
        assert!(g.on.x < was.x && g.on.w < was.w);
        assert_eq!(g.shown(rain, 0.0), (Vec4::ZERO, Vec4::ZERO), "off to start with");
    }
}
