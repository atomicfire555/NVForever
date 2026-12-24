//! The wind that moves flags, banners, curtains, tarps and tents (UNOFFICIAL port of Vegas
//! Shaders' cloth wind, ClothWind.cpp; docs/design/vegas-shaders.md): which shapes and how loose
//! they are is nvf_assets `cloth_wind`; here the weather's wind and the waves' phases are handed
//! to the vertex shader (`VegasFrame::more`, bevy_pbr mesh_functions.wesl `nvf_cloth`). The switch
//! is in the Vegas Shaders menu and takes effect at the next start; the numbers act at once.
use bevy::prelude::*;
use bevy::render::globals::VegasFrame;
use nvf_assets::vegas_values::P;

/// The three waves' phases, wrapped, so that they never jump when the wind changes.
#[derive(Default)]
struct Phases(Vec3);

fn follow(time: Res<Time<Virtual>>, sky: Option<Res<crate::sky::SkyState>>, mut st: Local<Phases>, mut out: ResMut<VegasFrame>) {
    if !nvf_assets::cloth_wind::enabled() {
        return;
    }
    let wind = sky.as_deref().filter(|s| s.interior.is_none()).map_or(Vec4::ZERO, crate::tree::wind_vector);
    let long = P::ClothLong.v().max(16.0);
    let dt = time.delta_secs();
    st.0 = (st.0 + Vec3::new(P::ClothSpeed.v() / long, 0.11, P::ClothFlutter.v()) * dt).map(f32::fract);
    // From a breath of air in a calm to a gale (CalmFactor to 1.7).
    let calm = P::ClothCalm.v();
    let much = if wind.w > 0.0 || sky.is_some_and(|s| s.interior.is_none()) { P::ClothMuch.v() * (calm + (1.7 - calm) * wind.w) } else { 0.0 };
    out.more[0] = Vec4::new(wind.x, wind.z, much, 1.0 / long);
    out.more[1] = st.0.extend(P::ClothRippleSize.v());
    out.more[2] = Vec4::new(P::ClothRipple.v(), P::ClothFlutterMuch.v(), 0.0, 0.0);
}

pub struct VegasClothPlugin;

impl Plugin for VegasClothPlugin {
    fn build(&self, app: &mut App) {
        nvf_assets::cloth_wind::set_run(P::ClothOn.on());
        app.add_systems(PostUpdate, follow);
    }
}
