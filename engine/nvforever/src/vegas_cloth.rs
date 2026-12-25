//! The wind that moves flags, banners, curtains, tarps and tents, desert plants and the grass
//! (UNOFFICIAL port of Vegas Shaders' ClothWind.cpp, GrassWind.h and PlantWind.h;
//! docs/design/vegas-shaders.md "Wind"). Which shapes move and how loose they are is nvf_assets
//! `cloth_wind`; here the weather's wind, the waves' phases and the gusts' clock are handed to the
//! vertex shaders (`VegasFrame::more`):
//!
//! - `more[0]`: the wind's way (x, z), how far it moves cloth, one over the length of a billow;
//! - `more[1]`: the billow's, the gusts' and the flutter's phases, the ripples' size;
//! - `more[2]`: how much cloth billows out and flutters, the height plants are stiffer from, and
//!   the way (radians) the field wind blows;
//! - `more[3]`: 2 pi over the distance between gusts, their clock (0 to 8 pi), how far one leans a
//!   plant's top for each 100 units of it, the quiver's share of that.
//!
//! The switches take effect at the next start (the weights are made as models are read); the
//! numbers act at once.
use bevy::prelude::*;
use bevy::render::globals::VegasFrame;
use nvf_assets::vegas_values::P;
use std::f32::consts::{PI, TAU};

/// The three waves' phases, wrapped, so that they never jump when the wind changes, and the gusts'
/// clock.
#[derive(Default)]
struct Phases(Vec3, f32);

/// From dead calm to a gale, how fast gusts roll and how far they lean things.
fn pace(wind: f32) -> f32 {
    0.4 + 1.2 * wind.clamp(0.0, 1.0)
}

/// The way of `Direction`, degrees from north toward east, as world x and z.
fn way_of(degrees: f32) -> Vec2 {
    let a = degrees.to_radians();
    Vec2::new(a.sin(), -a.cos())
}

fn follow(time: Res<Time<Virtual>>, sky: Option<Res<crate::sky::SkyState>>, mut st: Local<Phases>, mut out: ResMut<VegasFrame>) {
    let outdoors = sky.as_deref().is_some_and(|s| s.interior.is_none());
    let weather = sky.as_deref().filter(|_| outdoors).map_or(Vec4::ZERO, crate::tree::wind_vector);
    let dt = time.delta_secs();
    // Cloth: the weather's wind, or its own; in rooms a breath of its own (`Cloth.Interiors`).
    let own = Vec3::new(P::ClothWayX.v(), P::ClothWayZ.v(), -P::ClothWayY.v()).normalize_or(Vec3::X);
    let wind = if P::ClothWeather.on() && outdoors { weather } else { Vec4::new(own.x, own.y, own.z, if outdoors { 0.5 } else { 0.0 }) };
    let rooms = !outdoors && P::ClothRoomOn.on();
    let pick = |out: P, room: P| if rooms { room.v() } else { out.v() };
    let long = pick(P::ClothLong, P::ClothRoomWave).max(16.0);
    st.0 = (st.0 + Vec3::new(pick(P::ClothSpeed, P::ClothRoomSpeed) / long, 0.11, pick(P::ClothFlutter, P::ClothRoomQuick)) * dt).map(f32::fract);
    // From a breath of air in a calm to a gale (CalmFactor to 1.7).
    let calm = P::ClothCalm.v();
    let cloth = nvf_assets::cloth_wind::enabled();
    let much = if !cloth {
        0.0
    } else if rooms {
        P::ClothRoomWind.v() * P::ClothRoomMuch.v()
    } else if outdoors {
        P::ClothMuch.v() * (calm + (1.7 - calm) * wind.w)
    } else {
        0.0
    };
    out.more[0] = Vec4::new(wind.x, wind.z, much, 1.0 / long);
    out.more[1] = st.0.extend(P::ClothRippleSize.v());
    // The field's gusts, for the grass and the plants alike.
    let field = if P::FieldWeather.on() { Vec2::new(weather.x, weather.z) } else { way_of(P::FieldWay.v()) };
    let field = if field.length_squared() > 1e-6 { field } else { Vec2::X };
    let size = P::FieldSize.v().max(50.0);
    let rate = 4.0 * TAU * P::FieldSpeed.v() * pace(weather.w) / size;
    st.1 = (st.1 + rate * dt).rem_euclid(8.0 * PI);
    let clock = (st.1 + P::FieldAhead.v() * rate).rem_euclid(8.0 * PI);
    let lean = if outdoors && P::BushOn.on() { P::BushBend.v() * pace(weather.w) } else { 0.0 };
    out.more[2] = Vec4::new(pick(P::ClothRipple, P::ClothRoomRipple), pick(P::ClothFlutterMuch, P::ClothRoomQuiver), P::BushStiff.v(), field.y.atan2(field.x));
    out.more[3] = Vec4::new(TAU / size, clock, lean, P::BushQuiver.v());
}

pub struct VegasClothPlugin;

impl Plugin for VegasClothPlugin {
    fn build(&self, app: &mut App) {
        nvf_assets::cloth_wind::set_run(P::ClothOn.on(), P::BushOn.on());
        app.add_systems(PostUpdate, follow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direction_is_read_from_north_toward_east() {
        assert!(way_of(0.0).abs_diff_eq(Vec2::NEG_Y, 1e-6) && way_of(90.0).abs_diff_eq(Vec2::X, 1e-6));
        assert!((pace(0.0) - 0.4).abs() < 1e-6 && (pace(1.0) - 1.6).abs() < 1e-6);
    }

    #[test]
    fn the_gusts_run_on_without_a_jump() {
        let mut app = App::new();
        app.init_resource::<VegasFrame>().init_resource::<Time<Virtual>>().insert_resource(crate::vegas_sun::clear_mojave(12.0, 0.0)).add_systems(Update, follow);
        let mut last = None;
        for _ in 0..200 {
            app.world_mut().resource_mut::<Time<Virtual>>().advance_by(std::time::Duration::from_millis(16));
            app.update();
            let m = app.world().resource::<VegasFrame>().more;
            assert!(m.iter().all(|v| v.is_finite()) && (0.0..8.0 * PI).contains(&m[3].y));
            if let Some(l) = last {
                let step: f32 = (m[3].y - l + 8.0 * PI) % (8.0 * PI);
                assert!(step < 0.2, "{step}");
            }
            last = Some(m[3].y);
        }
    }
}
