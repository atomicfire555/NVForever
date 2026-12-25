//! Vegas Shaders' gun smoke (UNOFFICIAL port of core/GunFX.h, the smoke alone; the
//! `vegas-gun-smoke` row; docs/design/vegas-shaders.md): a burst at the muzzle and at the shell
//! port on each shot, a wisp from a barrel that has fired a lot, and the thin trail after. The
//! puffs live here and drift in the air; vegas_screen.wesl `smoke` draws them.
//!
//! With them the rest of GunFX.h and GunSurface.comp: a barrel that has fired a lot glows and the
//! air over it shimmers, sparks fly from the muzzle, and smoke gathers in a room. Left out: the
//! gun's own shape (smoke does not flow round it) and the flash's light on the gun, which the
//! engine draws itself.
use bevy::prelude::*;
use nvf_assets::vegas_values::P;
use nvf_play::combat::{Combat, ShotFired};

/// The most puffs drawn at once (vegas_screen.wesl `Screen::puffs`).
pub const MOST: usize = 32;
/// The most sparks (vegas_screen.wesl `Screen::sparks`).
pub const SPARKS: usize = 24;
/// The game's gravity on them, units a second squared.
const FALL: f32 = 686.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    /// The burst straight out of the muzzle, and the eddies round it.
    Burst,
    /// The wisp off a hot barrel.
    Wisp,
    /// At the shell port.
    Port,
}

#[derive(Clone, Copy, Debug)]
struct Puff {
    at: Vec3,
    velocity: Vec3,
    radius: f32,
    density: f32,
    age: f32,
    life: f32,
    style: Style,
}

impl Puff {
    /// Drag, lift, growth and largest radius, turbulence.
    fn traits(&self) -> (f32, f32, f32, f32, f32) {
        match self.style {
            Style::Burst => (7.5, 6.2, 4.2, 5.6, 5.5),
            Style::Wisp => (0.85, 12.0, 3.8, 13.5, 10.5),
            Style::Port => (6.2, 8.5, 2.4, 3.0, 5.0),
        }
    }

    fn step(&mut self, dt: f32, clock: f32, wind: Vec3) {
        self.age += dt;
        let share = (self.age / self.life).clamp(0.0, 1.0);
        let (drag, lift, grow, most, stir) = self.traits();
        // Smooth at first, then breaking up.
        let start = if self.style == Style::Wisp { 0.12 } else { 0.08 };
        let t = ((share - start) / 0.48).clamp(0.0, 1.0);
        let broken = t * t * (3.0 - 2.0 * t);
        let (pull, grow) = if self.style == Style::Wisp { (0.14 + 0.72 * broken, 0.35 + grow * broken) } else { (0.55, grow) };
        let p = self.at * 0.18 + Vec3::new(1.1, -1.4, -0.9) * clock;
        let curl = Vec3::new(p.z.cos() - p.y.sin(), (p.x.cos() - p.z.sin()) * 0.65, p.y.cos() - p.x.sin());
        self.velocity = self.velocity * (-drag * dt).exp() + ((wind - self.velocity * Vec3::new(1.0, 0.0, 1.0)) * pull + curl * (stir * broken) + Vec3::Y * (lift * (1.0 - 0.55 * share))) * dt;
        self.at += self.velocity * dt;
        let before = self.radius.max(0.1);
        self.radius = (self.radius + grow * dt).min(most);
        if self.style == Style::Wisp {
            self.density = (self.density * (before / self.radius).powf(0.32)).max(0.05);
        }
    }

    /// How dense it is drawn now: it comes up at once and thins to nothing.
    fn shown(&self) -> f32 {
        let left = 1.0 - (self.age / self.life).clamp(0.0, 1.0);
        self.density * left * (2.0 - left) * (self.age / 0.03).min(1.0)
    }
}

/// A burning grain of powder.
#[derive(Clone, Copy, Debug)]
struct Spark {
    at: Vec3,
    before: Vec3,
    velocity: Vec3,
    radius: f32,
    age: f32,
    life: f32,
}

/// What the shader draws of the gun itself: the muzzle with the barrel's heat (0 to 1), the way it
/// points with the glow's reach back along it, and the shimmer and the shot's ripple (pixels at
/// 1080 lines) with the ripple's reach.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gun {
    pub muzzle: Vec4,
    pub out: Vec4,
    pub shimmer: Vec4,
}

/// The smoke in the air, the barrel's heat and the last flash.
#[derive(Resource, Default)]
pub struct GunSmoke {
    puffs: Vec<Puff>,
    heat: f32,
    since_shot: f32,
    since_wisp: f32,
    blast: f32,
    clock: f32,
    seed: u32,
    flash: Option<(Vec3, f32)>,
    sparks: Vec<Spark>,
    /// How thick the smoke of a room is, 0 to 1.
    room: f32,
    barrel: Option<(Vec3, Vec3)>,
    /// Shots the player fired this frame (vegas_look.rs jolts its body camera by them).
    pub fired: u32,
}

impl GunSmoke {
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    fn add(&mut self, style: Style, at: Vec3, velocity: Vec3, radius: f32, density: f32, life: f32) {
        // Full: the one nearest its end goes.
        if self.puffs.len() >= MOST {
            let old = (0..self.puffs.len()).max_by(|&a, &b| (self.puffs[a].age / self.puffs[a].life).total_cmp(&(self.puffs[b].age / self.puffs[b].life)));
            self.puffs.swap_remove(old.unwrap_or(0));
        }
        self.puffs.push(Puff { at, velocity, radius, density, age: 0.0, life, style });
    }

    /// Sparks out of `muzzle` along `out`: five, or three in full automatic fire.
    fn throw_sparks(&mut self, muzzle: Vec3, out: Vec3) {
        for _ in 0..if self.since_shot < 0.1 { 3 } else { 5 } {
            let stray = Vec3::new(self.random() - 0.5, self.random() - 0.35, self.random() - 0.5) * 0.55;
            let velocity = (out + stray) * (190.0 + 180.0 * self.random());
            let (radius, life) = (0.42 + 0.25 * self.random(), 0.16 + 0.18 * self.random());
            if self.sparks.len() >= SPARKS {
                self.sparks.remove(0);
            }
            self.sparks.push(Spark { at: muzzle, before: muzzle, velocity, radius, age: 0.0, life });
        }
    }

    /// For the shader: each spark's place and size, and where it was with what is left of it.
    pub fn sparks(&self) -> impl Iterator<Item = (Vec4, Vec4)> + '_ {
        self.sparks.iter().map(|s| (s.at.extend(s.radius), s.before.extend((1.0 - s.age / s.life).clamp(0.0, 1.0))))
    }

    /// How thick the smoke of the room is, 0 to 1.
    pub fn room(&self) -> f32 {
        if P::GunRoom.on() { (self.room * P::GunThick.v()).min(2.0) } else { 0.0 }
    }

    /// The gun's own glow and the air over it.
    pub fn gun(&self) -> Gun {
        let Some((muzzle, out)) = self.barrel else { return Gun::default() };
        // GunFX.h `VisualHeat` and `VisualHaze`: nothing before some twenty quick shots.
        let glow = if P::GunGlow.on() { ((self.heat - 2.6) / 9.5).clamp(0.0, 1.15).powf(1.35) } else { 0.0 };
        let much = P::GunHazeMuch.v();
        let shimmer = if P::GunHaze.on() { 3.2 * much * ((self.heat - 0.65) / 7.5).clamp(0.0, 1.0) } else { 0.0 };
        let blast = if P::GunBlast.on() && self.blast > 0.02 { 10.5 * much * self.blast } else { 0.0 };
        Gun {
            muzzle: muzzle.extend(glow),
            out: out.extend(4.0 + 12.0 * (self.heat / 8.0).clamp(0.0, 1.0)),
            shimmer: Vec4::new(shimmer, blast, 135.0, 0.0),
        }
    }

    /// A shot out of `muzzle` along `out`.
    pub(crate) fn shot(&mut self, muzzle: Vec3, out: Vec3) {
        let recent = self.puffs.last_mut().filter(|p| p.style == Style::Burst && p.age < 0.052);
        if let Some(p) = recent {
            // Full automatic: the last burst takes this one in.
            p.density = (p.density + 0.06).min(0.78);
            p.radius = (p.radius + 0.14).min(4.2);
        } else {
            for (ahead, speed, radius, density, life) in [(1.5, 40.0, 1.1, 0.54, 0.72), (2.8, 48.0, 1.4, 0.48, 0.85)] {
                let stray = Vec3::new(self.random() - 0.5, 0.0, self.random() - 0.5) * 5.0;
                let v = out * (speed + 10.0 * self.random()) + stray + Vec3::Y * 3.0;
                let density = density + 0.06 * self.random();
                self.add(Style::Burst, muzzle + out * ahead, v, radius, density, life);
            }
            let (right, up) = out.any_orthonormal_pair();
            let turn = self.random() * std::f32::consts::TAU;
            for k in 0..3 {
                let (s, c) = (turn + k as f32 * std::f32::consts::TAU / 3.0).sin_cos();
                let side = right * c + up * s;
                let v = out * (18.0 + 12.0 * self.random()) + side * (14.0 + 8.0 * self.random()) + Vec3::Y * 2.5;
                let (radius, density, life) = (0.9 + 0.28 * self.random(), 0.36 + 0.09 * self.random(), 0.78 + 0.24 * self.random());
                self.add(Style::Burst, muzzle + out * 1.4 + side * 0.55, v, radius, density, life);
            }
        }
        self.flash = Some((muzzle, 1.0));
    }

    /// The player's own shot heats the barrel, less a round the faster they come.
    fn heated(&mut self) {
        let pace = (self.since_shot / 0.18).clamp(0.2, 1.0);
        self.heat = (self.heat + P::GunHeat.v() * 0.14 * pace / (1.0 + 0.06 * self.heat)).min(15.0);
        self.since_shot = 0.0;
        self.blast = 1.0;
        self.fired += 1;
    }

    /// One frame. `barrel`: the muzzle and the way it points, while a gun is held.
    fn step(&mut self, dt: f32, wind: Vec3, barrel: Option<(Vec3, Vec3)>) {
        self.clock = (self.clock + dt).rem_euclid(1000.0);
        self.since_shot += dt;
        self.since_wisp += dt;
        self.blast *= (-dt / 0.055).exp();
        self.barrel = barrel;
        // A room's smoke thins out over half a minute.
        self.room *= (-dt / 14.0).exp();
        for s in &mut self.sparks {
            s.age += dt;
            s.before = s.at;
            s.velocity = s.velocity * (-2.5 * dt).exp() - Vec3::Y * (FALL * 0.65 * dt);
            s.at += s.velocity * dt;
        }
        self.sparks.retain(|s| s.age < s.life);
        let clock = self.clock;
        for p in &mut self.puffs {
            p.step(dt, clock, wind);
        }
        self.puffs.retain(|p| p.age < p.life);
        self.heat = (self.heat - (0.14 + 0.095 * self.heat + 0.006 * self.heat * self.heat) * P::GunCool.v() * dt).max(0.0);
        self.flash = self.flash.map(|(at, f)| (at, f * (-dt / 0.03).exp())).filter(|(_, f)| *f > 0.02);
        if let Some((muzzle, out)) = barrel.filter(|_| self.since_wisp >= 0.12 && P::GunTrail.on() && P::GunWisp.on() && P::GunSmoke.on()) {
            let hot = ((self.heat - 0.45) / 6.5).clamp(0.0, 1.0);
            if hot > 0.0 {
                self.since_wisp = 0.0;
                let sway = Vec3::new((clock * 7.0).sin(), 0.0, (clock * 5.3).cos()) * 1.65;
                let firing = self.since_shot < 0.55;
                let life = if firing { 2.6 } else { 3.6 };
                self.add(Style::Wisp, muzzle + out * 0.6, sway + Vec3::Y * 9.0, 0.6 + 0.3 * hot, 0.2 + 0.3 * hot, life);
            }
        }
    }

    /// For the shader: each puff's place and radius, and its density, age (a share of its life)
    /// and whether it is a wisp; the flash's place and strength.
    pub fn draw(&self) -> (Vec<(Vec4, Vec4)>, Vec4) {
        let puffs = self.puffs.iter().map(|p| (p.at.extend(p.radius), Vec4::new(p.shown() * P::GunThick.v(), (p.age / p.life).min(1.0), f32::from(p.style == Style::Wisp), 0.0))).collect();
        (puffs, self.flash.map_or(Vec4::ZERO, |(at, f)| at.extend(f * P::GunFlash.v())))
    }
}

/// Whether a projectile leaves powder smoke: a muzzle flash, and not a beam, a flame or (with
/// EnergyWeapons off, as it starts) an energy bolt.
fn smokes(p: &fnv_combat::data::ProjectileStats) -> bool {
    let beam = p.kind.as_deref().is_some_and(|k| k.contains("Beam") || k.contains("Flame"));
    let named = [p.edid.as_deref(), p.model.as_deref(), p.muzzle_flash_model.as_deref()].into_iter().flatten().map(str::to_ascii_lowercase);
    p.has("Muzzle Flash") && (P::GunEnergy.on() || !beam && !named.into_iter().any(|n| ["laser", "plasma", "energy", "pulse", "tesla", "alien"].iter().any(|w| n.contains(w))))
}

#[allow(clippy::too_many_arguments)]
fn follow(
    time: Res<Time<Virtual>>,
    graphics: Res<crate::graphics::Graphics>,
    mut fired: MessageReader<ShotFired>,
    combat: Option<Res<Combat>>,
    body: Option<Res<crate::player_body::PlayerBody>>,
    sky: Option<Res<crate::sky::SkyState>>,
    muzzles: Query<(&crate::weapons::Muzzle, &GlobalTransform)>,
    places: Query<&GlobalTransform>,
    mut smoke: ResMut<GunSmoke>,
) {
    smoke.fired = 0;
    let on = graphics.vegas_gun_smoke;
    let indoors = sky.as_deref().is_some_and(|s| s.interior.is_some());
    // A muzzle node's +y is the way the barrel points (shot_fx.rs).
    let aim = |g: &GlobalTransform| (g.translation(), Vec3::from(g.affine().matrix3.y_axis).normalize_or(Vec3::NEG_Z));
    let barrel = body.as_deref().and_then(|b| b.muzzle_entity()).and_then(|e| places.get(e).ok()).map(aim);
    let port = body.as_deref().and_then(|b| b.casing_entity()).and_then(|e| places.get(e).ok()).map(GlobalTransform::translation);
    for shot in fired.read() {
        let player = shot.shooter == fnv_sim::FormId::PLAYER_REF;
        let powder = combat.as_deref().and_then(|c| c.forms.projectiles.get(&shot.projectile)).is_some_and(smokes);
        if player {
            smoke.heated();
        }
        if !(on && powder) {
            continue;
        }
        let from = if player {
            barrel
        } else {
            muzzles.iter().find(|(m, _)| m.reference == shot.shooter.0).map(|(_, g)| aim(g)).or_else(|| {
                let turn = crate::world::game_to_bevy();
                shot.at.zip(shot.dir).map(|(at, dir)| (turn.transform_point(at.into()), (turn.rotation * Vec3::from(dir)).normalize_or(Vec3::NEG_Z)))
            })
        };
        let Some((muzzle, out)) = from else { continue };
        if player && P::GunSparks.on() {
            smoke.throw_sparks(muzzle, out);
        }
        if !P::GunSmoke.on() {
            continue;
        }
        if indoors {
            smoke.room = (smoke.room + 0.03).min(1.0);
        }
        if !P::GunPuff.on() {
            continue;
        }
        smoke.shot(muzzle, out);
        if let Some(port) = port.filter(|_| player && P::GunPort.on()) {
            let side = out.cross(Vec3::Y).normalize_or(Vec3::X);
            let v = side * (18.0 + 6.0 * smoke.random()) + Vec3::Y * 4.5;
            let hot = 1.0 + (smoke.heat / 10.0).min(1.0) * 0.5;
            smoke.add(Style::Port, port, v, 0.85 * hot, (0.44 * hot).min(0.52), 0.8);
        }
    }
    let wind = sky.as_deref().filter(|s| s.interior.is_none()).map_or(Vec3::ZERO, |s| {
        let w = crate::tree::wind_vector(s);
        w.truncate() * w.w * 30.0
    });
    if !on {
        smoke.puffs.clear();
        smoke.sparks.clear();
    }
    if !on || !indoors {
        smoke.room = 0.0;
    }
    smoke.step(time.delta_secs().min(0.1), wind, barrel.filter(|_| on));
}

pub struct VegasSmokePlugin;

impl Plugin for VegasSmokePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GunSmoke>().add_message::<ShotFired>().add_systems(PostUpdate, follow.after(bevy::transform::TransformSystems::Propagate).before(crate::vegas_screen::follow));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    #[test]
    fn a_shot_smokes_drifts_ahead_and_clears() {
        let mut s = GunSmoke::default();
        s.shot(Vec3::ZERO, Vec3::X);
        assert_eq!(s.draw().0.len(), 5);
        for _ in 0..20 {
            s.step(FRAME, Vec3::ZERO, None);
        }
        let (puffs, flash) = s.draw();
        assert!(puffs.iter().all(|(p, d)| p.is_finite() && p.x > 1.0 && p.x < 14.0 && d.x > 0.0));
        assert_eq!(flash, Vec4::ZERO, "the flash is over");
        for _ in 0..60 {
            s.step(FRAME, Vec3::ZERO, None);
        }
        assert!(s.draw().0.is_empty());
    }

    #[test]
    fn only_a_barrel_that_fired_a_lot_trails_smoke() {
        let barrel = Some((Vec3::ZERO, Vec3::X));
        let mut s = GunSmoke::default();
        s.heated();
        s.step(0.2, Vec3::ZERO, barrel);
        assert!(s.draw().0.is_empty(), "one shot leaves it cold");
        for i in 0..60 * 6 {
            if i % 6 == 0 {
                s.shot(Vec3::ZERO, Vec3::X);
                s.heated();
            }
            s.step(FRAME, Vec3::ZERO, barrel);
            assert!(s.draw().0.len() <= MOST);
        }
        for _ in 0..90 {
            s.step(FRAME, Vec3::ZERO, barrel);
        }
        let wisps = s.draw().0;
        assert!(!wisps.is_empty() && wisps.iter().all(|(_, d)| d.z == 1.0), "the trail after the firing");
        for _ in 0..60 * 60 {
            s.step(FRAME, Vec3::ZERO, barrel);
        }
        assert!(s.draw().0.is_empty() && s.heat < 0.45);
    }

    #[test]
    fn energy_weapons_leave_none() {
        let p = |kind: &str, edid: &str| {
            let mut p = fnv_combat::data::ProjectileStats::default();
            (p.kind, p.edid, p.flags) = (Some(kind.into()), Some(edid.into()), vec!["Muzzle Flash".into()]);
            p
        };
        assert!(smokes(&p("Missile", "10mmBulletProjectile")));
        assert!(!smokes(&p("Beam", "LaserPistolBeam")) && !smokes(&p("Missile", "PlasmaRifleProjectile")) && !smokes(&p("Flame", "FlamerProjectile")));
        assert!(!smokes(&fnv_combat::data::ProjectileStats::default()));
    }
}
