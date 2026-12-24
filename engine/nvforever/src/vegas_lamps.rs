//! Vegas Shaders' lamps (UNOFFICIAL port of PhysicalLights: LampFixtures.h `ClassifyPhysical`,
//! ManyLamps.h, DeferredLamps.comp and PBR.cpp's PhysicalLightsAmbientBalance), the row
//! `vegas-lamps`; docs/design/vegas-shaders.md. A placed light takes after the lamp it hangs at:
//! hooded ones send their light down, the invisible lights a room is filled with hardly shine back
//! from a surface, highlights are as big as the bulb, a flame reddens as it dips, and lamps dim the
//! room's own flat light. Under Physical lighting only, whose falloff stays. Vegas Shaders' own
//! defaults throughout.
use crate::lights::{linear_to_display, MovingLight, SessionLight};
use bevy::camera::primitives::Aabb;
use bevy::ecs::entity::EntityHashMap;
use bevy::pbr::NvfLampShapes;
use bevy::prelude::*;
use fnv_world::sky::smoothstep;
use nvf_assets::vegas_values::P;

/// FixtureDistance: how close to a light a glowing part is its lamp's; a lamp by name counts half
/// as far again.
const REACH: f32 = 48.0;
/// The largest glowing part that is a lamp's (a jukebox or a window is larger).
const MOST_PART: f32 = 48.0;
/// A lamp's light reaches the eye's part of the room within this of it.
const ROOM: f32 = 512.0;

/// What shapes a lamp's light, as [`Lamp::bits`] has it.
const SCONCE: u32 = 1 << 8;
const HOODED: u32 = 2 << 8;
const DIM: u32 = 1 << 10;

/// What a lamp is by its model's file name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fire,
    /// A candle or a torch.
    Flame,
    Hooded,
    Broad,
    Sconce,
    Plain,
}

fn file(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_ascii_lowercase()
}

/// The kind of a model that is a lamp or glows.
pub fn kind(path: &str) -> Kind {
    let name = file(path);
    let any = |words: &[&str]| words.iter().any(|w| name.contains(w));
    if any(&["candle", "torch"]) {
        Kind::Flame
    } else if any(&["fire", "flame", "brazi", "camp", "barrel"]) {
        Kind::Fire
    } else if any(&["street", "hanging", "ceiling", "panel", "fluores", "tube", "hood", "worklight", "desk", "pendant", "spot", "flood", "bwalk", "operat", "overhead"]) {
        Kind::Hooded
    } else if any(&["chandel", "globe", "neon", "sign", "jukebox", "terminal", "monitor", "tv"]) {
        Kind::Broad
    } else if any(&["sconce"]) {
        Kind::Sconce
    } else {
        Kind::Plain
    }
}

/// On a drawn shape of a lamp's model, or one that glows.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct LampPart {
    kind: Kind,
    named: bool,
    glows: bool,
}

impl LampPart {
    /// For a shape of the model `path` with the stored emissive `colour` and `mult`; `light`: the
    /// model of a LIGH.
    pub fn of(path: &str, light: bool, colour: [f32; 3], mult: f32) -> Option<Self> {
        let name = file(path);
        let named = light || ["light", "lamp", "fan", "chandel", "sconce", "bulb", "lantern", "candle", "torch"].iter().any(|w| name.contains(w));
        let glows = Vec3::from_array(colour).dot(Vec3::new(0.2126, 0.7152, 0.0722)) * mult.max(0.0) >= 0.25;
        (named || glows).then(|| Self { kind: kind(path), named, glows })
    }
}

/// How a placed light shines.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lamp {
    radius: f32,
    bits: u32,
    fire: bool,
    /// Whether a lamp was found for it (else it is looked for again as shapes appear).
    found: bool,
}

/// A part near a light: how far its edge is, how big it is.
#[derive(Clone, Copy, Debug)]
struct Near {
    part: LampPart,
    edge: f32,
    radius: f32,
}

/// `own`: the kind of the light form's own model. `flags` and `colour`: the LIGH's.
fn classify(own: Option<Kind>, flags: u32, colour: [f32; 3], range: f32, near: impl Iterator<Item = Near>) -> Lamp {
    let (mut glow, mut named): (Option<Near>, Option<Near>) = (None, None);
    let closer = |a: &Option<Near>, b: &Near| a.is_none_or(|a| b.edge < a.edge);
    for n in near {
        if n.part.glows && n.radius <= MOST_PART && n.edge <= REACH && closer(&glow, &n) {
            glow = Some(n);
        }
        if n.part.named && n.edge < REACH * 1.5 && closer(&named, &n) {
            named = Some(n);
        }
    }
    let kind = own.or(glow.map(|g| g.part.kind)).or(named.map(|n| n.part.kind));
    let part = glow.map_or(0.0, |g| g.radius);
    let size = |share: f32, without: f32, least: f32, most: f32| if part > 0.0 { part * share } else { without }.clamp(least, most);
    // Flicker, flicker slow, pulse, pulse slow.
    let warm = flags & 0x1C8 != 0 && colour[0] > colour[2] * 1.35;
    let (radius, bits, fire) = match kind {
        Some(Kind::Flame) => (3.5, 0, true),
        Some(Kind::Fire) => (12.0, 0, true),
        _ if warm => (12.0, 0, true),
        None => ((0.30 * range).clamp(12.0, 48.0), DIM, false),
        Some(Kind::Hooded) => (size(0.65, 14.0, 6.0, 24.0), HOODED, false),
        Some(Kind::Broad) => (size(0.70, 16.0, 8.0, 24.0), 0, false),
        Some(Kind::Sconce) => (size(0.50, 5.0, 3.0, 9.0), SCONCE, false),
        Some(Kind::Plain) => (size(0.50, 5.0, 3.0, 9.0), 0, false),
    };
    Lamp { radius: radius.min(0.35 * range), bits, fire, found: kind.is_some() }
}

/// A flame's `colour` (display values) at `ratio` of its peak: redder as it dips, as bright as before.
fn blackbody(colour: Vec3, ratio: f32) -> Vec3 {
    const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);
    let d = (1.0 - ratio.clamp(0.25, 1.0)) * P::LampFire.v();
    let was = Vec3::from_array(colour.to_array().map(display_to_linear));
    let now = was * Vec3::new(1.0 + 0.25 * d, 1.0 - 0.12 * d, 1.0 - 0.45 * d);
    Vec3::from_array((now * (was.dot(LUMA) / now.dot(LUMA).max(1e-5))).to_array().map(linear_to_display))
}

/// The inverse of `linear_to_display`.
fn display_to_linear(v: f32) -> f32 {
    let v = v.max(0.0);
    if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// What `lit` of 1 (lamps all round) leaves of a room's flat light.
pub fn room_balance(lit: f32) -> f32 {
    1.0 + (P::LampBalance.v() - 1.0) * lit.clamp(0.0, 1.0)
}

/// The bits of `NvfLampShapes` (bits 8 to 15 of the light's flags; lights/display_shader.rs) for a
/// lamp: Vegas Shaders' cone 0.35 or 0.8 times PhysicalLightsConeShaping, in steps of 0.0375, and
/// how much an invisible light's highlights are held back, in sixths of 0.85.
fn shape(bits: u32) -> u32 {
    let cone = match bits & (HOODED | SCONCE) {
        HOODED => 0.8,
        SCONCE => 0.35,
        _ => 0.0,
    } * P::LampCone.v();
    let dim = if bits & DIM != 0 { P::LampFill.v() / 0.85 * 6.0 } else { 0.0 };
    ((cone / 0.0375).round() as u32).min(31) << 8 | (dim.round() as u32).min(7) << 13
}

#[derive(Default)]
struct State {
    on: bool,
    lamps: EntityHashMap<Known>,
    lit: f32,
    logged: usize,
}

struct Known {
    lamp: Lamp,
    /// A flame's brightest lately; its colour before the reddening and what was written over it.
    peak: f32,
    colour: Option<(Color, Color)>,
}

type Lights<'a> = (Entity, &'a GlobalTransform, &'a SessionLight, &'a mut PointLight, Has<MovingLight>, Has<crate::lights::ModelDrivenLight>, Has<crate::emittance::LightEmittance>);
type NewParts = (With<LampPart>, Or<(Added<LampPart>, Added<Aabb>)>);

#[allow(clippy::too_many_arguments)]
fn follow(
    time: Res<Time>,
    graphics: Res<crate::graphics::Graphics>,
    sky: Option<ResMut<crate::sky::SkyState>>,
    eye: Query<&GlobalTransform, (With<Camera3d>, With<crate::fly::FlyCam>)>,
    mut lights: Query<Lights>,
    parts: Query<(&GlobalTransform, &Aabb, &LampPart)>,
    new_parts: Query<(), NewParts>,
    mut shapes: ResMut<NvfLampShapes>,
    mut st: Local<State>,
) {
    let st = &mut *st;
    let on = graphics.vegas_lamps && nvf_assets::authored::physical_pbr();
    if !on && !st.on {
        return;
    }
    if st.on != on {
        info!("Vegas Shaders: lamps {}", if on { "on" } else { "off" });
        st.on = on;
    }
    if !on {
        // As they were.
        for (e, _, _, mut p, ..) in &mut lights {
            if let Some(known) = st.lamps.remove(&e) {
                p.radius = 0.0;
                if let Some((was, _)) = known.colour.filter(|(_, wrote)| *wrote == p.color) {
                    p.color = was;
                }
            }
        }
        *st = State::default();
        shapes.0.clear();
        if let Some(mut sky) = sky {
            sky.vegas_room = 0.0;
        }
        return;
    }
    if !new_parts.is_empty() {
        for known in st.lamps.values_mut().filter(|k| !k.lamp.found) {
            known.lamp.radius = -1.0;
        }
    }
    let dt = time.delta_secs();
    let at = eye.iter().next().map(GlobalTransform::translation);
    let (mut bits, mut near_eye) = (EntityHashMap::default(), 0);
    for (e, place, session, mut p, moving, driven, scaled) in &mut lights {
        let here = place.translation();
        let look = |range: f32| {
            let near = parts.iter().map(|(t, aabb, part)| {
                let (scale, _, _) = t.to_scale_rotation_translation();
                let radius = (Vec3::from(aabb.half_extents) * scale.abs()).length();
                Near { part: *part, edge: (t.transform_point(Vec3::from(aabb.center)).distance(here) - radius).max(0.0), radius }
            });
            classify(session.model_kind(), session.flags(), session.shown(), range, near)
        };
        let known = st.lamps.entry(e).or_insert_with(|| Known { lamp: look(p.range), peak: 0.0, colour: None });
        if known.lamp.radius < 0.0 {
            known.lamp = look(p.range);
        }
        if p.radius != known.lamp.radius {
            p.radius = known.lamp.radius;
        }
        if known.lamp.bits != 0 {
            bits.insert(e, shape(known.lamp.bits));
        }
        // The colour of a light its model or its emittance drives is written elsewhere each frame.
        if known.lamp.fire && moving && !driven && !scaled && p.intensity > 0.0 {
            let was = known.colour.filter(|(_, wrote)| *wrote == p.color).map_or(p.color, |(was, _)| was);
            known.peak = p.intensity.max(p.intensity + (known.peak - p.intensity) * (-0.48 * dt).exp());
            let c = was.to_linear();
            let to = blackbody(Vec3::new(c.red, c.green, c.blue), p.intensity / known.peak);
            let to = Color::LinearRgba(LinearRgba::new(to.x, to.y, to.z, c.alpha));
            known.colour = Some((was, to));
            p.color = to;
        }
        near_eye += usize::from(p.intensity > 0.0 && at.is_some_and(|a| a.distance(here) < p.range + ROOM));
    }
    if st.lamps.len() > 512 {
        st.lamps.retain(|e, _| lights.contains(*e));
    }
    if shapes.0 != bits {
        shapes.0 = bits;
    }
    let to = smoothstep(0.0, 1.0, near_eye as f32 / 3.0);
    st.lit = if (to - st.lit).abs() < 0.002 { to } else { st.lit + (to - st.lit) * (1.0 - (-2.0 * dt).exp()) };
    if let Some(mut sky) = sky {
        let lit = if sky.interior.is_some() { st.lit } else { 0.0 };
        if sky.vegas_room != lit {
            sky.vegas_room = lit;
        }
    }
    if st.logged != st.lamps.len() {
        st.logged = st.lamps.len();
        let count = |f: fn(&Lamp) -> bool| st.lamps.values().filter(|k| f(&k.lamp)).count();
        debug!("Vegas Shaders: {} lamps, {} hooded, {} flames, {} without a lamp", st.logged, count(|l| l.bits & (HOODED | SCONCE) != 0), count(|l| l.fire), count(|l| !l.found));
    }
}

pub struct VegasLampsPlugin;

/// How much of the sun's or the moon's light comes through its shadows (Vegas Shaders' Darkness,
/// less at night without a moon), out of 255.
fn through(day: f32, moon: f32) -> u8 {
    let night = P::ShadeNight.v() + (P::ShadeDark.v() - P::ShadeNight.v()).max(0.0) * moon;
    let dark = night + (P::ShadeDark.v() - night) * day;
    ((1.0 - dark.clamp(0.0, 1.0)) * 255.0).round() as u8
}

fn follow_shade(sky: Option<Res<crate::sky::SkyState>>, mut shapes: ResMut<NvfLampShapes>) {
    let share = match sky.filter(|s| P::ShadeOn.on() && s.interior.is_none()) {
        Some(sky) => through(fnv_world::sky::day_factor(&sky.climate, sky.sun_light_hour()), crate::night_sky::lit_share(sky.moon_phase())),
        None => 0,
    };
    if shapes.1 != share {
        shapes.1 = share;
    }
}

impl Plugin for VegasLampsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NvfLampShapes>()
            .add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<NvfLampShapes>::default())
            .add_systems(Update, (crate::vegas_sun::follow.before(crate::sky::update_sky), follow_shade))
            .add_systems(PostUpdate, follow.after(crate::lights::sync_preset_point_lights).after(bevy::transform::TransformSystems::Propagate).before(bevy::light::SimulationLightSystems::AssignLightsToClusters));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [f32; 3] = [1.0; 3];

    fn near(path: &str, edge: f32, radius: f32, glow: f32) -> Near {
        Near { part: LampPart::of(path, false, [glow; 3], 1.0).unwrap(), edge, radius }
    }

    #[test]
    fn some_of_the_sun_comes_through_its_shadows() {
        assert_eq!((through(1.0, 0.0), through(0.0, 1.0), through(0.0, 0.0)), (64, 64, 89));
    }

    #[test]
    fn lamps_are_told_by_name() {
        for (path, is) in [
            (r"clutter\lamps\offrmlighthanging01.nif", Kind::Hooded),
            (r"dungeons\vault\lightceilingvaultr02on.nif", Kind::Hooded),
            (r"clutter\neoclassicalsconce.nif", Kind::Sconce),
            (r"lamplightchandelier.nif", Kind::Broad),
            (r"clutter\candle01.nif", Kind::Flame),
            (r"effects\fxfirebarrel.nif", Kind::Fire),
            // The folder does not count.
            (r"dungeons\hangingcaves\lamp01.nif", Kind::Plain),
        ] {
            assert_eq!(kind(path), is, "{path}");
        }
        assert_eq!(LampPart::of(r"clutter\chair01.nif", false, [0.0; 3], 1.0), None);
        assert!(LampPart::of(r"clutter\chair01.nif", false, [0.5; 3], 1.0).is_some_and(|p| p.glows && !p.named));
        assert!(LampPart::of(r"clutter\chair01.nif", false, [0.5; 3], 0.0).is_none(), "a multiplier of 0 glows not at all");
    }

    #[test]
    fn a_light_takes_after_the_lamp_it_hangs_at() {
        let at = |n: &[Near]| classify(None, 0, WHITE, 400.0, n.iter().copied());
        // Under a hanging lamp: down, as big as its shade.
        let hung = at(&[near("officelighthanging01.nif", 40.0, 20.0, 1.0)]);
        assert_eq!((hung.bits, hung.radius, hung.fire, hung.found), (HOODED, 13.0, false, true));
        // The nearest glowing part wins over a lamp further off; a large one is no lamp.
        assert_eq!(at(&[near("lightceiling.nif", 60.0, 10.0, 0.0), near("sconce01.nif", 10.0, 8.0, 1.0)]).bits, SCONCE);
        assert!(!at(&[near("window01.nif", 0.0, 120.0, 1.0)]).found);
        // Nothing near: an invisible light, looked for again.
        let fill = at(&[near("officelighthanging01.nif", 73.0, 20.0, 1.0)]);
        assert_eq!((fill.bits, fill.radius, fill.found), (DIM, 48.0, false));
        assert_eq!([shape(HOODED), shape(SCONCE), shape(DIM), shape(0)], [16 << 8, 7 << 8, 6 << 13, 0]);
        assert_eq!([HOODED, SCONCE, DIM].map(shape).into_iter().fold(0, |a, b| a | b) & !bevy::pbr::NVF_LAMP_SHAPE_BITS, 0);
        // Its own model comes first, and a small light has a small bulb.
        assert_eq!(classify(Some(Kind::Flame), 0, WHITE, 400.0, std::iter::empty()), Lamp { radius: 3.5, bits: 0, fire: true, found: true });
        assert_eq!(classify(None, 0, WHITE, 20.0, std::iter::empty()).radius, 7.0);
        // A warm flicker is a fire; a white one is a broken lamp.
        assert!(classify(None, 0x8, [1.0, 0.6, 0.3], 400.0, std::iter::empty()).fire);
        assert!(!classify(None, 0x8, WHITE, 400.0, std::iter::empty()).fire);
    }

    #[test]
    fn a_dipping_flame_reddens_and_keeps_its_brightness() {
        let c = Vec3::new(1.0, 0.7, 0.4);
        assert!(blackbody(c, 1.0).distance(c) < 1e-4);
        let low = blackbody(c, 0.3);
        assert!(low.x > c.x && low.y < c.y && low.z < c.z, "{low}");
        let luma = |c: Vec3| Vec3::from_array(c.to_array().map(display_to_linear)).dot(Vec3::new(0.2126, 0.7152, 0.0722));
        assert!((luma(low) - luma(c)).abs() < 1e-3);
        assert_eq!((room_balance(0.0), room_balance(1.0)), (1.0, 0.72));
    }
}
