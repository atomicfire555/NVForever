//! Vegas Shaders' grass bending (UNOFFICIAL port of `[Shaders.Grass.Interaction]`,
//! GrassShaders::UpdateConstants, after There Stands The Grass NVSE): grass leans away from
//! the player's feet and springs back. This file eases the centre and the push; grass.wesl
//! `bent` moves the blades (`NVF_VEGAS_FRAME`, with the `vegas-materials` row). Defaults as
//! Vegas Shaders ships them; the reach (100 units) is in grass.wesl.
use bevy::prelude::*;
use bevy::render::globals::VegasFrame;
use nvf_assets::vegas_values::P;
use nvf_play::player::Player;

/// Faster than this (units per second) is a teleport or a load.
const TELEPORT: f32 = 2000.0;

#[derive(Default, Clone, Copy, Debug)]
struct Bend {
    centre: Vec3,
    push: f32,
    last: Option<Vec3>,
    held: bool,
}

impl Bend {
    /// One frame. `feet` in game space, `None` indoors or with no player.
    fn step(&mut self, feet: Option<Vec3>, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let mut target = 0.0;
        if let Some(p) = feet {
            let speed = self.last.map_or(0.0, |l| (p - l).truncate().length() / dt);
            let jumped = speed > TELEPORT;
            let standing = P::GrassStanding.v();
            target = standing + (P::GrassRunning.v() - standing) * (if jumped { 0.0 } else { speed / P::GrassSpeed.v() }).min(1.0);
            if !self.held || jumped {
                self.centre = p;
                self.held = true;
            }
            self.centre += (p - self.centre) * (dt / P::GrassLag.v().max(1e-3)).min(1.0);
        }
        self.last = feet;
        if self.held {
            self.push += (target - self.push) * (dt / P::GrassBack.v()).min(1.0);
            if feet.is_none() && self.push < 0.05 {
                *self = Self::default();
            }
        }
    }

    /// What the shader takes: the centre (Bevy space) and the push per unit of height.
    fn uniform(&self) -> Vec4 {
        crate::world::game_to_bevy().transform_point(self.centre).extend(if self.held { self.push / 90.0 * 0.5 } else { 0.0 })
    }
}

fn follow(time: Res<Time>, player: Option<Res<Player>>, sky: Option<Res<crate::sky::SkyState>>, mut bend: Local<Bend>, mut out: ResMut<VegasFrame>) {
    let feet = player.as_deref().filter(|_| P::GrassBends.on() && sky.as_deref().is_some_and(|s| s.interior.is_none())).map(|p| Vec3::from(p.feet));
    out.bend_before = out.bend;
    bend.step(feet, time.delta_secs());
    out.bend = bend.uniform();
}

pub struct VegasGrassPlugin;

impl Plugin for VegasGrassPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VegasFrame>();
        if nvf_assets::vegas_materials::enabled() {
            app.add_systems(PostUpdate, follow);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_push_grows_with_speed_and_springs_back() {
        let mut b = Bend::default();
        for _ in 0..600 {
            b.step(Some(Vec3::ZERO), 1.0 / 60.0);
        }
        assert!((b.push - 120.0).abs() < 0.1);
        assert!((b.uniform().w - 120.0 / 180.0).abs() < 1e-3);
        for i in 0..600 {
            b.step(Some(Vec3::X * i as f32 * 10.0), 1.0 / 60.0);
        }
        assert!((b.push - 150.0).abs() < 0.1);
        for _ in 0..600 {
            b.step(None, 1.0 / 60.0);
        }
        assert_eq!(b.uniform().w, 0.0);
    }

    #[test]
    fn a_teleport_takes_the_centre_along() {
        let mut b = Bend::default();
        b.step(Some(Vec3::ZERO), 1.0 / 60.0);
        b.step(Some(Vec3::X * 9000.0), 1.0 / 60.0);
        assert_eq!(b.centre, Vec3::X * 9000.0);
    }
}
