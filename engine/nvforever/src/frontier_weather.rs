//! The falling snow and rain of Fallout: The Frontier (Nexus Mods `newvegas/mods/68009`), our own
//! work from the start (docs/spec-notes/plugin-ports.md): the mod's DLL is not loaded here and was
//! not read for this, nor was anything known from it used.
//!
//! - **What is known**: "Snow, rain, mist and fog." [documented: the mod's page]; snow can fall
//!   anywhere in The Frontier but not all the time, and rain falls round the ruins of Bright Town
//!   and maybe elsewhere [observed: a player of the mod, 2026-12-28].
//! - **Which weathers**: those that the mod's own plugin file brings, by what their records say
//!   ([`read`]): the classification Snow or Rainy [documented: xEdit WTHR DATA]. When it falls and
//!   where is then the game's own weather: the climate's and the regions' rolls and the scripts'.
//!   Only if the plugin classifies none of its weathers so, a word for snow or rain in a weather's
//!   own editor ID or precipitation model counts [hypothesis]. A weather of any other plugin is
//!   left alone, as the original draws nothing for a class by itself (world.md §6).
//! - **The drawing** is vegas_drops.rs': drops and flakes in the world, blown by the weather's
//!   wind, that stop at a roof over you. A precipitation model that the weather names and
//!   `weather_fx.rs` draws takes their place, and so does a code mod's precipitation. The Vegas
//!   Shaders menu's "Drops and Flakes" page has their number, size and pace, and "Without the
//!   game's rain and snow" leaves them out.
//! - **Its clouds**: the mod paints its own on the game's flat layers, the driving snow of its
//!   snowy weathers among them [observed: the cloud textures its records name], so Vegas Shaders'
//!   clouds leave the sky to them in its weathers ([`FrontierWeather::keeps_its_clouds`]), unless
//!   that is switched off on their page of the menu [design].
//! - **Sound**: the weather's own sounds are `weather_fx.rs`'. Rain in a weather that names none
//!   has Honest Hearts' rain loop, if that is there [design].

use std::collections::HashMap;

use bevy::prelude::*;
use fnv_esm::{LoadOrder, Schema};
use fnv_sim::FormId;
use fnv_world::sky::{Weather, WeatherSoundKind};
use nvf_assets::vegas_values::P;
use nvf_play::sfx::{LoopSound, Sfx};

use crate::sky::SkyState;
use crate::weather_fx::{Role, WeatherFx};

/// The mod's plugin file [observed: the load order in a player's NVForever log].
const PLUGIN: &str = "The Frontier.esm";
/// WTHR DATA classification [documented: xEdit].
const RAINY: u8 = 4;
const SNOW: u8 = 8;
/// Seconds in which it starts or stops at the soonest [design].
const EASE: f32 = 4.0;
/// SOUN of HonestHearts.esm.
const RAIN_LOOP: &str = "AMBNVDLC02RainAmb";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Falls {
    Snow,
    Rain,
}

/// A word for snow or rain in a name. "rain" inside another word (terrain, train, drain) is none.
fn named(name: &str) -> Option<Falls> {
    let low = name.to_ascii_lowercase();
    if ["snow", "blizzard"].iter().any(|w| low.contains(w)) {
        return Some(Falls::Snow);
    }
    let begins = |i: usize| i == 0 || name.as_bytes()[i] == b'R' || !b"rtdgbp".contains(&low.as_bytes()[i - 1]);
    low.match_indices("rain").any(|(i, _)| begins(i)).then_some(Falls::Rain)
}

/// What falls in a weather by its classification; snow where it has both.
fn classed(w: &Weather) -> Option<Falls> {
    if w.classification & SNOW != 0 {
        Some(Falls::Snow)
    } else {
        (w.classification & RAINY != 0).then_some(Falls::Rain)
    }
}

/// The weathers `plugin` brings (not those it changes of another's) in which something falls.
fn read(lo: &LoadOrder, schema: &Schema, plugin: &str) -> HashMap<u32, Falls> {
    let Some(pi) = index_of(lo, plugin) else { return HashMap::new() };
    let ids = lo.records[pi].iter().filter(|r| &r.header.sig == b"WTHR").filter_map(|r| lo.to_global(pi, r.header.form_id)).filter(|id| (id >> 24) as usize == pi);
    let mut own: Vec<Weather> = ids.filter_map(|id| fnv_world::sky::weather(lo, schema, id)).collect();
    own.sort_by_key(|w| w.form_id);
    let name = |w: &Weather| w.edid.clone().unwrap_or_else(|| format!("{:08X}", w.form_id));
    let by_class = own.iter().any(|w| classed(w).is_some());
    let falls = |w: &Weather| if by_class { classed(w) } else { w.edid.as_deref().and_then(named).or_else(|| w.precipitation_model.as_deref().and_then(named)) };
    let found: HashMap<u32, Falls> = own.iter().filter_map(|w| Some((w.form_id, falls(w)?))).collect();
    let list = |f: Falls| own.iter().filter(|w| found.get(&w.form_id) == Some(&f)).map(name).collect::<Vec<_>>().join(", ");
    if found.is_empty() {
        // What to go by instead, for the next log.
        let all: Vec<String> = own.iter().map(|w| format!("{} (class {}, model {:?}, {} sounds)", name(w), w.classification, w.precipitation_model, w.sounds.len())).collect();
        warn!("the Frontier's weather: none of its {} weathers says that it snows or rains: {}", own.len(), all.join(", "));
    } else {
        info!("the Frontier's weather: of its {} weathers, by {}: snow in {}; rain in {}", own.len(), if by_class { "their class" } else { "their names" }, list(Falls::Snow), list(Falls::Rain));
    }
    found
}

/// How much falls of a weather's snow or rain in `role`, over its own precipitation fade bytes
/// (`weather_fx::fade_share_on` has them; here it thickens and thins between).
fn share(w: &Weather, role: Role) -> f32 {
    let (begin, end) = (f32::from(w.precipitation_fade.0) / 255.0, f32::from(w.precipitation_fade.1) / 255.0);
    let much = match role {
        Role::Steady => 1.0,
        Role::Incoming(p) => (p - begin) / (1.0 - begin).max(0.05),
        Role::Outgoing(p) => 1.0 - p / end.max(0.05),
    };
    much.clamp(0.0, 1.0)
}

/// What falls now.
#[derive(Resource, Debug, Default)]
pub struct FrontierWeather {
    /// The mod's weathers, once read.
    of: Option<HashMap<u32, Falls>>,
    /// The mod's place in the load order.
    index: Option<u8>,
    falls: Option<Falls>,
    much: f32,
    /// The rain loop, looked up once, and whether it plays.
    rain_loop: Option<Option<FormId>>,
    sounding: bool,
    /// It was outdoors a frame ago.
    outdoors: bool,
}

impl FrontierWeather {
    /// How much falls (above 0, to 1), and whether it is snow.
    pub fn now(&self) -> Option<(f32, bool)> {
        self.falls.filter(|_| self.much > 0.01).map(|f| (self.much, f == Falls::Snow))
    }

    /// Whether the weather shown is one of the mod's own, with clouds of its own to show.
    pub fn keeps_its_clouds(&self, sky: &SkyState) -> bool {
        let w = &sky.weather;
        P::CloudFrontier.on() && self.index.is_some_and(|i| w.form_id >> 24 == u32::from(i)) && w.cloud_textures.iter().flatten().any(|t| !t.to_ascii_lowercase().ends_with("alpha.dds"))
    }

    /// Whether anything can fall in the weather shown or the one fading out.
    fn wanted(&self, sky: &SkyState) -> Option<(Falls, f32)> {
        let of = self.of.as_ref().filter(|o| !o.is_empty())?;
        let fade = sky.look.fade.clamp(0.0, 1.0);
        let prev = sky.look.prev.as_ref();
        let now = (&sky.weather, if prev.is_some() { Role::Incoming(fade) } else { Role::Steady });
        let mut much = [0.0f32; 2];
        for (w, role) in std::iter::once(now).chain(prev.map(|p| (p, Role::Outgoing(fade)))) {
            if let Some(f) = of.get(&w.form_id) {
                much[*f as usize] += share(w, role);
            }
        }
        let falls = if much[0] >= much[1] { Falls::Snow } else { Falls::Rain };
        (much[falls as usize] > 0.0).then_some((falls, much[falls as usize].min(1.0)))
    }

    /// One frame of `dt` seconds. `held`: something else draws the precipitation, or none is wanted.
    fn step(&mut self, sky: &SkyState, held: bool, dt: f32) {
        if sky.interior.is_some() {
            (self.falls, self.much, self.outdoors) = (None, 0.0, false);
            return;
        }
        let want = self.wanted(sky).filter(|_| !held);
        if !std::mem::replace(&mut self.outdoors, true) {
            // Out of a door or a loaded game: it falls already.
            (self.falls, self.much) = want.map_or((None, 0.0), |(f, m)| (Some(f), m));
            return;
        }
        // The one stops before the other starts.
        let to = want.filter(|(f, _)| self.much <= 0.0 || self.falls == Some(*f));
        if let Some((f, _)) = to {
            self.falls = Some(f);
        }
        let (to, step) = (to.map_or(0.0, |(_, m)| m), dt / EASE);
        self.much += (to - self.much).clamp(-step, step);
        if self.much <= 0.0 {
            self.falls = None;
        }
    }
}

/// Whether the weather shown has a sound of its own that may be the rain's.
fn sounds(w: &Weather) -> bool {
    w.sounds.iter().any(|s| matches!(s.kind, WeatherSoundKind::Precipitation | WeatherSoundKind::Default))
}

pub(crate) fn follow(
    mut now: ResMut<FrontierWeather>,
    sky: Res<SkyState>,
    fx: Res<WeatherFx>,
    world: Option<Res<nvf_play::PlayWorld>>,
    sfx: Option<Res<Sfx>>,
    time: Res<Time>,
    mut loops: MessageWriter<LoopSound>,
) {
    let now = &mut *now;
    if now.of.is_none() {
        let Some(w) = world else { return };
        now.index = index_of(w.lo, PLUGIN).and_then(|i| u8::try_from(i).ok());
        now.of = Some(read(w.lo, w.schema, PLUGIN));
    }
    if now.of.as_ref().is_none_or(HashMap::is_empty) {
        return;
    }
    let held = P::NoFalling.on() || fx.draws_a_model() || sky.codemod_override.as_deref().and_then(|o| o.precipitation).is_some();
    let was = now.falls;
    now.step(&sky, held, time.delta_secs());
    if now.falls != was {
        let name = sky.weather.edid.as_deref().unwrap_or("?");
        match now.falls {
            Some(f) => info!("the Frontier's weather: {f:?} falls in {name}"),
            None => info!("the Frontier's weather: {:?} over in {name}", was.unwrap_or(Falls::Snow)),
        }
    }
    let Some(sfx) = sfx else { return };
    let find = || sfx.forms.sounds.iter().find(|(_, s)| s.edid.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(RAIN_LOOP))).map(|(id, _)| *id);
    let Some(sound) = *now.rain_loop.get_or_insert_with(find) else { return };
    let on = now.falls == Some(Falls::Rain) && !sounds(&sky.weather);
    if on != now.sounding {
        loops.write(LoopSound { sound, on });
        now.sounding = on;
    }
}

fn index_of(lo: &LoadOrder, plugin: &str) -> Option<usize> {
    lo.plugins.iter().position(|p| p.name.eq_ignore_ascii_case(plugin))
}

#[cfg(test)]
impl FrontierWeather {
    /// For a drawing test: this falls, fully.
    pub(crate) fn falling(falls: Falls) -> Self {
        FrontierWeather { falls: Some(falls), much: 1.0, ..Default::default() }
    }

    /// For a test: the mod stands there in the load order.
    pub(crate) fn at(index: u8) -> Self {
        FrontierWeather { index: Some(index), ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fnv_esm::raw::{write_subrecords, Subrecord};
    use fnv_esm::Plugin;

    const CLEAR: u32 = 0x0100_0801;
    const FLURRY: u32 = 0x0100_0802;
    const SHOWER: u32 = 0x0100_0803;
    const BOTH: u32 = 0x0100_0804;

    fn record(sig: &[u8; 4], id: u32, subs: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let subs: Vec<Subrecord> = subs.iter().map(|(sig, data)| Subrecord { sig: **sig, data: data.clone(), extended: false }).collect();
        let body = write_subrecords(&subs);
        [&sig[..], &(body.len() as u32).to_le_bytes(), &[0; 4], &id.to_le_bytes(), &[0; 4], &15u16.to_le_bytes(), &[0; 2], &body].concat()
    }

    fn plugin(name: &str, master: Option<&str>, weathers: &[(u32, &str, u8)]) -> Plugin {
        let mut head = vec![(b"HEDR", [1.34f32.to_le_bytes(), 0u32.to_le_bytes(), 0x1000u32.to_le_bytes()].concat())];
        if let Some(m) = master {
            head.push((b"MAST", [m.as_bytes(), &[0]].concat()));
            head.push((b"DATA", vec![0; 8]));
        }
        let body: Vec<u8> = weathers
            .iter()
            .flat_map(|(id, edid, class)| {
                let mut data = vec![0; 15];
                data[11] = *class;
                record(b"WTHR", *id, &[(b"EDID", [edid.as_bytes(), &[0]].concat()), (b"DATA", data)])
            })
            .collect();
        let group = [&b"GRUP"[..], &((24 + body.len()) as u32).to_le_bytes(), b"WTHR", &0i32.to_le_bytes(), &[0; 8], &body].concat();
        Plugin::parse(&[record(b"TES4", 0, &head), group].concat(), name.into()).unwrap()
    }

    fn found(frontier: &[(u32, &str, u8)], name: &str) -> HashMap<u32, Falls> {
        // The base's own snowy weather, which the mod's file changes too, is not the mod's.
        let plugins = [plugin("Base.esm", None, &[(0x801, "BaseSnow", 8)]), plugin(name, Some("Base.esm"), frontier)];
        let lo = LoadOrder::new(&plugins).unwrap();
        let schema = Schema::load_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/fnv")).unwrap();
        read(&lo, &schema, PLUGIN)
    }

    #[test]
    fn the_mods_own_weathers_are_found_by_their_class() {
        let all = [(0x801, "BaseSnow", 8), (CLEAR, "MadeUpSnowlessClear", 1), (FLURRY, "MadeUpOne", 8), (SHOWER, "MadeUpTwo", 4 | 2), (BOTH, "MadeUpThree", 12)];
        assert_eq!(found(&all, "The Frontier.esm"), HashMap::from([(FLURRY, Falls::Snow), (SHOWER, Falls::Rain), (BOTH, Falls::Snow)]));
        assert_eq!(found(&all, "Another.esm"), HashMap::new(), "another mod's are left alone");
    }

    #[test]
    fn without_any_class_their_names_count() {
        let all = [(CLEAR, "MadeUpTerrainClear", 1), (FLURRY, "MadeUpBlizzard", 0), (SHOWER, "MadeUpNightRain", 2)];
        assert_eq!(found(&all, "the frontier.ESM"), HashMap::from([(FLURRY, Falls::Snow), (SHOWER, Falls::Rain)]));
        for (name, falls) in [("rainy", Some(Falls::Rain)), ("coldrain", None), ("ColdRain", Some(Falls::Rain)), ("oldtrainyard", None), ("LightSnow", Some(Falls::Snow)), ("", None)] {
            assert_eq!(named(name), falls, "{name}");
        }
    }

    fn weather(id: u32) -> Weather {
        Weather { form_id: id, precipitation_fade: (51, 204), ..Default::default() }
    }

    fn state() -> (FrontierWeather, SkyState) {
        let mut sky = crate::sky::authored_session_sky();
        (sky.interior, sky.look.prev, sky.look.fade) = (None, None, 1.0);
        sky.weather = weather(CLEAR);
        (FrontierWeather { of: Some(HashMap::from([(FLURRY, Falls::Snow), (SHOWER, Falls::Rain)])), ..Default::default() }, sky)
    }

    #[test]
    fn it_comes_and_goes_with_the_weather() {
        let (mut f, mut sky) = state();
        f.step(&sky, false, 0.1);
        assert_eq!(f.now(), None, "a clear weather");
        // Snow comes: from its own share of the change on, thicker as it goes.
        (sky.look.prev, sky.weather, sky.look.fade) = (Some(weather(CLEAR)), weather(FLURRY), 0.1);
        f.step(&sky, false, 10.0);
        assert_eq!(f.now(), None, "before 51 / 255 of the change");
        sky.look.fade = 0.6;
        f.step(&sky, false, 10.0);
        assert!(f.now().is_some_and(|(m, snow)| snow && (m - 0.5).abs() < 1e-4), "{f:?}");
        (sky.look.prev, sky.look.fade) = (None, 1.0);
        f.step(&sky, false, 1.0);
        assert!(f.now().is_some_and(|(m, _)| (m - 0.75).abs() < 1e-4), "no faster than over {EASE} seconds");
        f.step(&sky, false, 10.0);
        assert_eq!(f.now(), Some((1.0, true)));
        // Then rain: the snow ends first.
        sky.weather = weather(SHOWER);
        f.step(&sky, false, 2.0);
        assert_eq!(f.now(), Some((0.5, true)));
        f.step(&sky, false, 2.0);
        assert_eq!(f.now(), None);
        f.step(&sky, false, 4.0);
        assert_eq!(f.now(), Some((1.0, false)));
        // And it clears, past 204 / 255 of the change.
        (sky.look.prev, sky.weather, sky.look.fade) = (Some(weather(SHOWER)), weather(CLEAR), 0.4);
        f.step(&sky, false, 10.0);
        assert!(f.now().is_some_and(|(m, snow)| !snow && (m - 0.5).abs() < 1e-4), "{f:?}");
        sky.look.fade = 0.8;
        f.step(&sky, false, 10.0);
        assert_eq!((f.now(), f.falls), (None, None));
    }

    #[test]
    fn its_own_weathers_keep_their_clouds() {
        let painted = |id| Weather { cloud_textures: [Some("sky\\MadeUp.dds".into()), Some("sky\\Alpha.dds".into()), None, None], ..weather(id) };
        let (mut f, mut sky) = state();
        sky.weather = painted(CLEAR);
        assert!(!f.keeps_its_clouds(&sky), "the mod is not there");
        f.index = Some(1);
        assert!(f.keeps_its_clouds(&sky));
        sky.weather = painted(0x0000_0801);
        assert!(!f.keeps_its_clouds(&sky), "the base game's");
        sky.weather = Weather { cloud_textures: [Some("sky\\alpha.dds".into()), None, None, None], ..weather(CLEAR) };
        assert!(!f.keeps_its_clouds(&sky), "none painted");
    }

    #[test]
    fn two_snowy_weathers_run_on_without_a_gap() {
        let (mut f, mut sky) = state();
        f.of.as_mut().unwrap().insert(BOTH, Falls::Snow);
        let through = |id| Weather { precipitation_fade: (0, 255), ..weather(id) };
        (sky.look.prev, sky.weather) = (Some(through(FLURRY)), through(BOTH));
        for i in 0..=10 {
            sky.look.fade = i as f32 / 10.0;
            f.step(&sky, false, 1.0);
            assert!(f.now().is_some_and(|(m, _)| m > 0.999), "{i}: {f:?}");
        }
    }

    #[test]
    fn none_indoors_and_all_of_it_at_the_door() {
        let (mut f, mut sky) = state();
        sky.weather = weather(FLURRY);
        f.step(&sky, false, 0.016);
        assert_eq!(f.now(), Some((1.0, true)), "a loaded game's snow falls already");
        sky.interior = Some(Default::default());
        f.step(&sky, false, 0.016);
        assert_eq!(f.now(), None);
        sky.interior = None;
        f.step(&sky, false, 0.016);
        assert_eq!(f.now(), Some((1.0, true)));
        // Something else draws it: ours goes.
        f.step(&sky, true, 10.0);
        assert_eq!(f.now(), None);
    }

    /// From the plugin's file to what falls, by the system as the game runs it.
    #[test]
    fn the_system_reads_the_plugin_and_lets_it_snow() {
        let plugins: &'static [Plugin] = Box::leak(vec![plugin("Base.esm", None, &[]), plugin(PLUGIN, Some("Base.esm"), &[(CLEAR, "MadeUpClear", 1), (FLURRY, "MadeUpOne", 8)])].into_boxed_slice());
        let lo: &'static LoadOrder<'static> = Box::leak(Box::new(LoadOrder::new(plugins).unwrap()));
        let schema: &'static Schema = Box::leak(Box::new(Schema::load_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/fnv")).unwrap()));
        let world = nvf_play::PlayData { lo, schema, index: Box::leak(Box::default()), world: 0, interior: None, eye: [0.0; 3], heading_deg: 0.0, pitch_deg: 0.0, auto_walk: 0.0, start_at_cell_spot: false, packages: false };
        let mut sky = state().1;
        sky.weather = fnv_world::sky::weather(lo, schema, FLURRY).unwrap();
        let mut app = App::new();
        app.insert_resource(sky).insert_resource(WeatherFx::quiet()).insert_resource(nvf_play::PlayWorld(world)).init_resource::<FrontierWeather>().init_resource::<Time>();
        app.add_message::<LoopSound>().add_systems(Update, follow);
        app.update();
        assert_eq!(app.world().resource::<FrontierWeather>().now(), Some((1.0, true)));
        app.world_mut().resource_mut::<SkyState>().weather = fnv_world::sky::weather(lo, schema, CLEAR).unwrap();
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs(5));
        app.update();
        assert_eq!(app.world().resource::<FrontierWeather>().now(), None);
    }
}
