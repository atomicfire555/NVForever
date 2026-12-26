//! The Vegas Shaders port's adjustable values (UNOFFICIAL; docs/design/vegas-shaders.md "The
//! menu"): the table is nvf_assets `vegas_values`, the panel vegas_menu.rs. This file keeps them
//! in `VegasShaders.toml` in NVForever's folder, under Vegas Shaders' own sections and keys, and
//! hands them to the shaders each frame.
//!
//! - **The file is Vegas Shaders' own kind** [design]: sections start with an underscore there
//!   (`[_Shaders.Sandstorm.Main]`), and either way is read. A player's old file can be laid in the
//!   folder as it is. Saving changes only the lines of values that differ from what the file says,
//!   and adds the ones it lacks that are not at their start: comments and everything the port does
//!   not know stay as they were.
//! - **A file from before Vegas Shaders' newer defaults is brought up to them as Vegas Shaders does
//!   it** ([`brought_up`], its SettingMigrations.cpp steps 79 and 80): a look left as it was gets the
//!   new daylight look, one that was changed keeps its own.
//! - Which effects are on is the Graphics rows' to keep, not this file's; `Enabled` under an
//!   effect's `Status` in an old file is told by [`switches`] when it is brought in.
use bevy::prelude::*;
use bevy::render::globals::{VegasFrame, VEGAS_FOURS};
use nvf_assets::vegas_values::{said, say, Kind, P, ALL, ENGINES, FOURS, PARTS, WORDS};
#[cfg(test)]
use nvf_assets::vegas_values::{Turns, PAGES};
use std::path::{Path, PathBuf};

pub const FILE: &str = "VegasShaders.toml";

/// Stands in a file of this menu's whose Exposure is in Vegas Shaders' own units. Until 2026-12-25
/// it was a factor on NVForever's brightness, and a number set then means nothing now.
const LEVELS: &str = "# Light levels: as in New Vegas.";

const _: () = assert!(FOURS == VEGAS_FOURS);

/// Where the values are kept, and what of them the file has.
#[derive(Resource, Default)]
pub struct VegasSettings {
    pub path: Option<PathBuf>,
    /// The values as last read or written.
    kept: Vec<[f32; PARTS]>,
    /// The colour tables' files (vegas_lut.rs): by day, by night, indoors.
    pub luts: [String; 3],
    kept_luts: [String; 3],
    /// The words (`vegas_values::WORDS`) as last read or written.
    kept_words: Vec<String>,
    /// Counts the menu's changes: the values are looked at again only then.
    pub changes: u32,
}

/// Where the file names the colour tables.
const LUTS: (&str, [&str; 3]) = ("LUT.Main", ["DayLUT", "NightLUT", "InteriorLUT"]);

/// Every value now, by part.
fn now() -> Vec<[f32; PARTS]> {
    ALL.iter().map(|p| std::array::from_fn(|k| p.part(k))).collect()
}

/// The words now.
fn words() -> Vec<String> {
    (0..WORDS.len()).map(said).collect()
}

impl VegasSettings {
    /// Kept at `path`; nothing read yet.
    pub fn at(path: PathBuf) -> VegasSettings {
        VegasSettings { path: Some(path), ..default() }
    }

    /// Whether something differs from the file.
    pub fn dirty(&self) -> bool {
        !self.kept.is_empty() && (self.kept != now() || self.luts != self.kept_luts || self.kept_words != words())
    }

    /// Back to what the file has.
    pub fn revert(&mut self) {
        for (p, kept) in ALL.iter().zip(&self.kept) {
            (0..p.get().start.len()).for_each(|k| p.set(k, kept[k]));
        }
        self.luts = self.kept_luts.clone();
        self.kept_words.iter().enumerate().for_each(|(i, w)| say(i, w));
        self.changes += 1;
    }

    /// Writes what differs. An error is a line for the player.
    pub fn save(&mut self) -> Result<(), String> {
        let path = self.path.clone().ok_or("no NVForever folder")?;
        let before = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e.to_string()),
        };
        let mut after = write(&before, |p, k| p.part(k));
        if !after.contains(LEVELS) {
            after = format!("{LEVELS}{}{after}", if after.contains("\r\n") { "\r\n" } else { "\n" });
        }
        for (key, name) in LUTS.1.iter().zip(&self.luts).filter(|(k, n)| text_of(&before, LUTS.0, k).unwrap_or_default() != **n) {
            after = put_text(&after, LUTS.0, key, name);
        }
        for (i, w) in WORDS.iter().enumerate() {
            let now = said(i);
            if text_of(&before, w.section, w.key).unwrap_or_else(|| w.start.to_string()) != now {
                after = put_text(&after, w.section, w.key, &now);
            }
        }
        if after != before {
            // Whole or not at all: a file cut short would lose the player's values.
            let beside = path.with_extension("toml.new");
            std::fs::write(&beside, &after).and_then(|()| std::fs::rename(&beside, &path)).map_err(|e| e.to_string())?;
        }
        (self.kept, self.kept_luts, self.kept_words) = (now(), self.luts.clone(), words());
        info!("Vegas Shaders: settings saved to {}", path.display());
        Ok(())
    }

    /// Reads the file at `path` into the values; how many it set.
    pub fn read(&mut self, path: &Path) -> Result<usize, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let own = version(&text).is_none();
        let n = self.take_in(&text, false)?;
        if own && !text.contains(LEVELS) {
            let exposure = P::MapExposure;
            (0..3).for_each(|k| exposure.set(k, exposure.get().start[k]));
            // The Sky page is new, and goes with the tone mapping.
            P::SkyOn.set(0, P::MapOn.v());
            info!("Vegas Shaders: brightness is as in New Vegas now: Tone Mapping's Exposure is back at its start");
        }
        Ok(n)
    }

    /// Takes a settings file's values; how many. `theirs`: it is Vegas Shaders' own, whatever its age.
    pub fn take_in(&mut self, text: &str, theirs: bool) -> Result<usize, String> {
        let mut found = read(text)?;
        if let Some(age) = version(text).or(theirs.then_some(0)) {
            brought_up(age, &mut found);
        }
        for (p, k, v) in &found {
            p.set(*k, *v);
        }
        for (key, name) in LUTS.1.iter().zip(&mut self.luts) {
            if let Some(t) = text_of(text, LUTS.0, key) {
                *name = t;
            }
        }
        for (i, w) in WORDS.iter().enumerate() {
            if let Some(t) = text_of(text, w.section, w.key) {
                say(i, &t);
            }
        }
        self.changes += 1;
        Ok(found.len())
    }
}

/// How new a file of Vegas Shaders' own is (`[_Unofficial] SettingsVersion`).
fn version(text: &str) -> Option<u32> {
    let table: toml::Table = text.trim_start_matches('\u{feff}').parse().ok()?;
    u32::try_from(table.get("_Unofficial")?.get("SettingsVersion")?.as_integer()?).ok()
}

/// Brings `found`, the values of a file as old as `age`, up to now as Vegas Shaders does
/// (SettingMigrations.cpp, steps 79 and 80; the only ones on values the port has).
fn brought_up(age: u32, found: &mut Vec<(P, usize, f32)>) {
    let get = |found: &[(P, usize, f32)], p: P, k: usize| found.iter().find(|f| (f.0, f.1) == (p, k)).map(|f| f.2);
    let same = |a: f32, b: f32| (a - b).abs() < 1.0e-4;
    if age < 79 {
        for (p, rain) in [(P::LightScale, 3), (P::LandLight, 2)] {
            let dry = get(found, p, 0).unwrap_or(0.725);
            found.iter_mut().filter(|f| (f.0, f.1) == (p, rain) && same(f.2, 1.0) && dry < 1.0).for_each(|f| f.2 = 0.725);
        }
    }
    if age < 80 {
        // The day's look and what it was before.
        const LOOK: [(P, usize, f32); 11] = [
            (P::SkyDayR, 0, 1.0),
            (P::SkyDayG, 0, 1.0),
            (P::SkyDayB, 0, 1.0),
            (P::SkyColourDay, 0, 1.0),
            (P::MapExposure, 0, 1.5),
            (P::MapSky, 0, 1.0),
            (P::LightScale, 0, 0.725),
            (P::LandLight, 0, 0.725),
            (P::LightScale, 3, 0.725),
            (P::LandLight, 2, 0.725),
            (P::GrassLight, 0, 1.0),
        ];
        let touched = LOOK.iter().any(|(p, k, old)| get(found, *p, *k).is_some_and(|v| !same(v, *old)));
        for (p, k, old) in LOOK {
            match (touched, get(found, p, k)) {
                // A look of the player's own keeps the old look's values where it has none.
                (true, None) => found.push((p, k, old)),
                (false, Some(_)) => found.iter_mut().filter(|f| (f.0, f.1) == (p, k)).for_each(|f| f.2 = p.get().start[k]),
                _ => {}
            }
        }
    }
}

/// Which half of the file a section stands in, and its name there: a `~` before its name is the
/// original's own `Main` settings', the rest are its effects'.
fn head_of(section: &str) -> (&'static str, &str) {
    match section.strip_prefix('~') {
        Some(name) => ("Main", name),
        None => ("Shaders", section),
    }
}

/// The table's name for a section of the file (without its first `_`), `head_of` the other way.
fn section_in(name: &str) -> Option<String> {
    let name = name.trim().trim_start_matches('_');
    name.strip_prefix("Shaders.").map(str::to_string).or_else(|| name.strip_prefix("Main.").map(|n| format!("~{n}")))
}

/// The words a settings file has for `key` in `section`.
fn text_of(text: &str, section: &str, key: &str) -> Option<String> {
    let table: toml::Table = text.trim_start_matches('\u{feff}').parse().ok()?;
    let (head, section) = head_of(section);
    let mut at = table.get(&format!("_{head}")).or_else(|| table.get(head))?;
    for name in section.split('.') {
        at = at.get(name)?;
    }
    at.get(key)?.as_str().map(str::to_string)
}

/// `text` with `key` in `section` saying `value`, the rest as it was.
fn put_text(text: &str, section: &str, key: &str, value: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let line = format!("{key} = '{}'", value.replace(['\'', '\n', '\r'], ""));
    let (mut here, mut end) = (false, None);
    for i in 0..lines.len() {
        let t = lines[i].trim();
        if let Some(name) = t.strip_prefix('[').and_then(|t| t.split(']').next()) {
            let (head, own) = head_of(section);
            here = name.trim().trim_start_matches('_').strip_prefix(head).and_then(|n| n.strip_prefix('.')) == Some(own);
        } else if here && !t.starts_with('#') && t.split_once('=').is_some_and(|(k, _)| k.trim() == key) {
            lines[i] = line;
            return lines.join(nl) + nl;
        }
        if here && !t.is_empty() {
            end = Some(i + 1);
        }
    }
    match end {
        Some(at) => lines.insert(at, line),
        None => lines.extend([String::new(), { let (head, own) = head_of(section); format!("[_{head}.{own}]") }, line]),
    }
    lines.join(nl) + nl
}

/// Every number and switch of a settings file: its section without the leading underscore, its
/// key, its value (a switch 0 or 1).
fn numbers(text: &str) -> Result<Vec<(String, String, f32)>, String> {
    let table: toml::Table = text.trim_start_matches('\u{feff}').parse().map_err(|e: toml::de::Error| e.message().to_string())?;
    let mut out = Vec::new();
    let mut left: Vec<(String, &toml::Table)> = vec![(String::new(), &table)];
    while let Some((path, t)) = left.pop() {
        for (key, v) in t {
            let number = match v {
                toml::Value::Table(t) => {
                    let name = if path.is_empty() { key.trim_start_matches('_').to_string() } else { format!("{path}.{key}") };
                    left.push((name, t));
                    continue;
                }
                toml::Value::Float(f) => *f as f32,
                toml::Value::Integer(i) => *i as f32,
                toml::Value::Boolean(b) => f32::from(*b),
                _ => continue,
            };
            out.push((path.clone(), key.clone(), number));
        }
    }
    Ok(out)
}

/// The table's values in a settings file, as they are here.
pub(crate) fn read(text: &str) -> Result<Vec<(P, usize, f32)>, String> {
    let ours = |(section, key, v): (String, String, f32)| {
        let (p, k) = P::named(&section_in(&section)?, &key)?;
        v.is_finite().then_some((p, k, v))
    };
    Ok(numbers(text)?.into_iter().filter_map(ours).collect())
}

/// Which Graphics rows an old Vegas Shaders file would have on or off, by its effects' `Status`.
pub fn switches(text: &str) -> Result<Vec<(&'static str, bool)>, String> {
    const STATUS: [(&str, &str); 11] = [
        ("Sandstorm", "vegas-sandstorm"),
        ("Snow", "vegas-snow"),
        ("MotionBlur", "vegas-motion-blur"),
        ("VolumetricFog", "vegas-fog"),
        ("DustMotes", "vegas-dust-motes"),
        ("GunFX", "vegas-gun-smoke"),
        ("LocalExposure", "vegas-local-exposure"),
        ("Lens", "vegas-lens-smudges"),
        ("Dream", "vegas-dream"),
        ("Bodycam", "vegas-body-camera"),
        ("PBR", "vegas-materials"),
    ];
    let all = numbers(text)?;
    let find = |section: &str, key: &str| all.iter().find(|(s, k, _)| s == section && k == key).map(|(_, _, v)| *v > 0.5);
    let mut out: Vec<_> = STATUS.iter().filter_map(|(effect, row)| find(&format!("Shaders.{effect}.Status"), "Enabled").map(|on| (*row, on))).collect();
    out.extend(find("Shaders.ShadowsExteriors.Deferred", "PhysicalSun").map(|on| ("vegas-sun", on)));
    out.extend(find("Shaders.ShadowsInteriors.Deferred", "PhysicalLights").map(|on| ("vegas-lamps", on)));
    Ok(out)
}

/// `v` as the file writes it.
fn written(p: P, v: f32) -> String {
    match p.get().kind {
        Kind::Switch => (v > 0.5).to_string(),
        Kind::Whole => format!("{}", v.round() as i32),
        // Four places, more for a tiny number, without the zeros at the end but always with a point.
        Kind::Number => {
            let t = if v.abs() < 0.01 { format!("{v:.8}") } else { format!("{v:.4}") };
            let t = t.trim_end_matches('0');
            if t.ends_with('.') { format!("{t}0") } else { t.to_string() }
        }
    }
}

/// `text`, a settings file, with the values `of` gives.
fn write(text: &str, of: impl Fn(P, usize) -> f32) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    if lines.is_empty() {
        lines.push("# Vegas Shaders for NVForever (unofficial): what you set in the menu (O).".into());
    }
    let mut place: Vec<Option<usize>> = vec![None; ALL.len() * PARTS];
    let mut ends = std::collections::BTreeMap::new();
    let mut section = String::new();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if let Some(name) = t.strip_prefix('[').and_then(|t| t.split(']').next()) {
            section = section_in(name).unwrap_or_default();
            ends.insert(section.clone(), i);
        } else if !t.is_empty() && !t.starts_with('#') {
            if let Some((p, k)) = t.split_once('=').and_then(|(key, _)| P::named(&section, key.trim())) {
                place[p as usize * PARTS + k] = Some(i);
            }
            ends.insert(section.clone(), i);
        }
    }
    let mut add: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for p in ALL {
        let q = p.get();
        for k in 0..q.start.len() {
            let (v, text) = (of(*p, k), written(*p, of(*p, k)));
            match place[*p as usize * PARTS + k] {
                Some(i) => {
                    let (key, rest) = lines[i].split_once('=').expect("read above");
                    let old = rest.split('#').next().unwrap_or("").trim();
                    let same = old.parse::<f32>().ok().or(match old { "true" => Some(1.0), "false" => Some(0.0), _ => None }).is_some_and(|o| written(*p, o) == text);
                    if !same {
                        // The comment stays where it stood.
                        let note = rest.find('#').map_or("", |at| &rest[at..]);
                        let width = rest.find('#').unwrap_or(0).saturating_sub(1);
                        lines[i] = format!("{key}= {text:<width$}{note}", width = width.max(text.len() + usize::from(!note.is_empty()))).trim_end().to_string();
                    }
                }
                None if (v - q.start[k]).abs() > 1.0e-6 => add.entry(q.section_of(k)).or_default().push(format!("{} = {text}", q.key)),
                None => {}
            }
        }
    }
    // From the end, so that the places before stay true.
    let mut new: Vec<(Option<usize>, String, Vec<String>)> = add.into_iter().map(|(s, l)| (ends.get(&s).copied(), s, l)).collect();
    new.sort_by_key(|(at, ..)| std::cmp::Reverse(at.unwrap_or(0)));
    for (at, _, l) in new.iter().filter(|(at, ..)| at.is_some()) {
        let at = at.expect("filtered") + 1;
        lines.splice(at..at, l.iter().cloned());
    }
    for (_, s, l) in new.into_iter().filter(|(at, ..)| at.is_none()) {
        lines.push(String::new());
        let (head, own) = head_of(&s);
        lines.push(format!("[_{head}.{own}]"));
        lines.extend(l);
    }
    lines.join(nl) + nl
}

/// The values as the shaders take them (`VegasFrame::values`): by the hour, `night` 0 to 1. The
/// scales of the light are what is left for a surface to do (terrain_pbr.wesl `vegas_tuned`): with
/// Vegas Shaders' levels the light itself has the objects' (vegas_level.rs), without them they
/// count from where they start, on NVForever's own light.
pub fn packed(night: f32, indoors: bool) -> [Vec4; VEGAS_FOURS] {
    let mut out = [Vec4::ZERO; VEGAS_FOURS];
    let mut put = |p: P, v: f32| out[p as usize / 4][p as usize % 4] = v;
    for p in &ALL[..ENGINES] {
        put(*p, p.at(night, indoors));
    }
    let levels = crate::vegas_level::on();
    let of = |p: P| crate::vegas_level::decoded(p.at(night, indoors)) / crate::vegas_level::decoded(p.starts_at(night, indoors)).max(1.0e-3);
    let [land_light, land_ambient] = if levels { crate::vegas_level::land(night, indoors) } else { [of(P::LandLight), of(P::LandAmbient)] };
    put(P::LightScale, if levels { 1.0 } else { of(P::LightScale) });
    put(P::AmbientScale, if levels { 1.0 } else { of(P::AmbientScale) });
    put(P::LandLight, land_light);
    put(P::LandAmbient, land_ambient);
    if !levels {
        put(P::GrassLight, P::GrassLight.at(night, indoors) / P::GrassLight.starts_at(night, indoors));
    }
    out
}

/// Whether the menu changes how materials look (terrain_pbr.wesl `vegas_tuned`), `values` as packed.
fn tuned(values: &[Vec4; VEGAS_FOURS]) -> bool {
    let plain = [
        P::ShineOut, P::ShineIn, P::MetalScale, P::RoughScale, P::ColourScale, P::LightScale, P::AmbientScale, P::LandRough, P::LandColour, P::LandLight, P::LandAmbient,
    ];
    P::DustOn.on() || P::LandMacro.on() || P::LandMetal.v() > 0.0 || plain.iter().any(|p| (values[*p as usize / 4][*p as usize % 4] - 1.0).abs() > 1.0e-4)
}

fn hand_over(sky: Option<Res<crate::sky::SkyState>>, mut out: ResMut<VegasFrame>) {
    let (night, indoors) = sky.as_deref().map_or((0.0, false), crate::vegas_level::hour);
    nvf_assets::vegas_values::set_rain(out.wet.z);
    nvf_assets::vegas_values::set_hour(night, indoors);
    out.values = packed(night, indoors);
    out.snow.y = if indoors { 0.0 } else { night };
    out.snow.z = f32::from(indoors);
    out.snow.w = f32::from(tuned(&out.values));
}

pub struct VegasSettingsPlugin;

impl Plugin for VegasSettingsPlugin {
    fn build(&self, app: &mut App) {
        let mut s = VegasSettings { path: fnv_install::EngineHome::default_root().map(|h| h.join(FILE)), ..default() };
        if let Some(path) = s.path.clone().filter(|p| p.is_file()) {
            match s.read(&path) {
                Ok(n) => info!("Vegas Shaders: {n} settings read from {}", path.display()),
                Err(why) => warn!("Vegas Shaders: {} not read: {why}", path.display()),
            }
        }
        (s.kept, s.kept_luts, s.kept_words) = (now(), s.luts.clone(), words());
        app.init_resource::<VegasFrame>().insert_resource(s).add_systems(PostUpdate, hand_over);
    }
}

/// The Graphics rows the pages turn on.
#[cfg(test)]
fn rows() -> std::collections::BTreeSet<&'static str> {
    PAGES.iter().filter_map(|p| match p.turns { Turns::Row(row) => Some(row), _ => None }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starts(p: P, k: usize) -> f32 {
        p.get().start[k]
    }

    #[test]
    fn the_colour_tables_names_are_kept_in_the_file() {
        let text = "[_Shaders.LUT.Main]\nDayLUT = 'a.png' # by day\nStrength = 1.0\n\n[_Shaders.Lens.Main]\nx = 1\n";
        assert_eq!(text_of(text, "LUT.Main", "DayLUT").as_deref(), Some("a.png"));
        let after = put_text(&put_text(text, "LUT.Main", "DayLUT", "b.cube"), "LUT.Main", "NightLUT", "it's.png");
        assert_eq!(after, "[_Shaders.LUT.Main]\nDayLUT = 'b.cube'\nStrength = 1.0\nNightLUT = 'its.png'\n\n[_Shaders.Lens.Main]\nx = 1\n");
        assert_eq!(text_of(&put_text("", "LUT.Main", "DayLUT", "c.png"), "LUT.Main", "DayLUT").as_deref(), Some("c.png"));
    }

    #[test]
    fn vegas_shaders_own_file_is_read() {
        let text = "[_Unofficial]\nSettingsVersion = 9\n[_Shaders.Sandstorm.Main]\nVisibility = 3000.0  # far\nKeyword = \"sandstorm\"\nForceStorm = 1\n[Shaders.Bodycam.Night]\nGrain = 1\n[_Shaders.PBR.Main]\nLightingScale = 1.15\nAmbientScale = 0.25\n[_Main.Menu]\nKeyEnable = 24\n";
        let mut found = read(text).unwrap();
        found.sort_by_key(|(p, k, _)| (*p, *k));
        assert_eq!(found, [(P::StormSight, 0, 3000.0), (P::StormForce, 0, 1.0), (P::BodyGrain, 1, 1.0), (P::LightScale, 0, 1.15), (P::AmbientScale, 0, 0.25)]);
        assert!(read("[x").is_err());
    }

    #[test]
    fn an_old_look_left_alone_gets_the_new_one() {
        let of = |text: &str| {
            let mut found = read(text).unwrap();
            brought_up(version(text).unwrap_or(0), &mut found);
            move |p: P, k: usize| found.iter().find(|f| (f.0, f.1) == (p, k)).map(|f| f.2)
        };
        let old = "[_Unofficial]\nSettingsVersion = 70\n[_Shaders.PBR.Main]\nLightingScale = 0.725\n[_Shaders.PBR.Rain]\nLightingScale = 1.0\n[_Shaders.Tonemapping.Main]\nExposure = 1.5\n[_Shaders.Tonemapping.Night]\nExposure = 2.0\n";
        let now = of(old);
        assert_eq!((now(P::LightScale, 0), now(P::LightScale, 3), now(P::MapExposure, 0), now(P::MapExposure, 1), now(P::SkyDayR, 0)), (Some(1.15), Some(1.15), Some(2.5), Some(2.0), None));
        // One changed value is a look of the player's own.
        let own = of(&old.replace("Exposure = 1.5", "Exposure = 1.8"));
        assert_eq!((own(P::LightScale, 0), own(P::MapExposure, 0), own(P::SkyDayR, 0), own(P::GrassLight, 0)), (Some(0.725), Some(1.8), Some(1.0), Some(1.0)));
        let new = of(&old.replace("= 70", "= 80"));
        assert_eq!((new(P::LightScale, 0), new(P::SkyDayR, 0)), (Some(0.725), None));
    }

    #[test]
    fn saving_changes_only_what_differs() {
        let old = "# mine\r\n[_Shaders.Sandstorm.Main]\r\nVisibility = 2200.0        # how far\r\nBillowing = 0.7\r\nSteps = 12\r\n\r\n[_Shaders.Other.Main]\r\nX = 1\r\n";
        assert_eq!(write(old, starts), old, "nothing set, nothing written");
        let of = |p: P, k: usize| match p {
            P::StormSight => 900.5,
            P::StormStreaks => 2.0,
            P::BodyFps if k == 2 => 24.0,
            P::ShineOut => 2.0,
            P::StormForce => 1.0,
            _ => starts(p, k),
        };
        let new = write(old, of);
        assert_eq!(
            new,
            "# mine\r\n[_Shaders.Sandstorm.Main]\r\nVisibility = 900.5         # how far\r\nBillowing = 0.7\r\nSteps = 12\r\nStreakStrength = 2.0\r\nForceStorm = true\r\n\r\n[_Shaders.Other.Main]\r\nX = 1\r\n\r\n[_Shaders.Bodycam.Interiors]\r\nVideoFps = 24\r\n\r\n[_Shaders.PBR.Main]\r\nReflectivityExterior = 2.0\r\n"
        );
        let mut back = read(&new).unwrap();
        back.sort_by_key(|(p, k, _)| (*p, *k));
        assert!(back.contains(&(P::StormSight, 0, 900.5)) && back.contains(&(P::ShineOut, 0, 2.0)) && back.contains(&(P::BodyFps, 2, 24.0)));
        assert_eq!(write(&new, of), new);
        // Back at its start, a value the file has is written there.
        assert!(write(&new, starts).contains("Visibility = 2200.0") && write(&new, starts).contains("VideoFps = 30"));
        assert!(write("", of).starts_with("# Vegas Shaders for NVForever") && read(&write("", of)).unwrap().len() == 5);
    }

    /// The sections that are the original's own `Main` settings', not an effect's.
    #[test]
    fn its_main_settings_are_kept_too() {
        let of = |p: P, k: usize| if p == P::GearOn { 1.0 } else { p.get().start[k] };
        let new = write("", of);
        assert!(new.contains("[_Main.Main.Quality]\nGearWeather = true\n"), "{new}");
        assert_eq!(read(&new).unwrap(), [(P::GearOn, 0, 1.0)]);
        assert_eq!((write(&new, of), write(&new, starts)), (new.clone(), new.replace("true", "false")));
    }

    #[test]
    fn every_number_is_written_as_it_is_read() {
        for p in ALL {
            for k in 0..p.get().start.len() {
                for v in [p.get().start[k], p.get().low, p.get().high] {
                    let section = p.get().section_of(k);
                    let (head, own) = head_of(&section);
                    let text = format!("[_{head}.{own}]\n{} = {}\n", p.get().key, written(*p, v));
                    let found = read(&text).unwrap();
                    assert!(found.len() == 1 && (found[0].2 - v).abs() <= 1.0e-3 * v.abs().max(1.0), "{text} {found:?}");
                }
            }
        }
    }

    #[test]
    fn an_old_files_effects_are_told() {
        let told = switches("[_Shaders.Snow.Status]\nEnabled = true\n[_Shaders.Dream.Status]\nEnabled = false\n[_Shaders.ShadowsExteriors.Deferred]\nPhysicalSun = true\n").unwrap();
        assert_eq!(told, [("vegas-snow", true), ("vegas-dream", false), ("vegas-sun", true)]);
        let all: String = ["Sandstorm", "Snow", "MotionBlur", "VolumetricFog", "DustMotes", "GunFX", "LocalExposure", "Lens", "Dream", "Bodycam", "PBR"].map(|e| format!("[_Shaders.{e}.Status]\nEnabled = true\n")).concat();
        assert!(switches(&all).unwrap().iter().all(|(row, _)| rows().contains(row)));
    }

    #[test]
    fn the_shaders_get_each_value_in_its_place() {
        let v = packed(1.0, false);
        let at = |p: P| v[p as usize / 4][p as usize % 4];
        assert_eq!((at(P::StormSight), at(P::GrassReach), at(P::BodyLow)), (2200.0, 100.0, 0.6));
        assert_eq!(packed(1.0, true)[P::BodyLow as usize / 4][P::BodyLow as usize % 4], 0.2);
    }

    /// A pass's values stand in one order here and in its shader: one out of place and each after it
    /// is read as another, which draws without an error.
    #[test]
    fn every_pass_reads_its_values_in_their_order() {
        let fields = |text: &str, head: &str| -> Vec<String> {
            let from = text.find(head).unwrap_or_else(|| panic!("{head}"));
            let body = &text[from + head.len()..];
            let body = &body[..body.find("\n}").unwrap()];
            body.lines().map(|l| l.split("//").next().unwrap().trim()).filter_map(|l| l.trim_start_matches("pub ").split_once(':')).map(|(n, _)| n.trim().to_string()).collect()
        };
        for (ours, name, shader, theirs) in [
            (include_str!("vegas_finish.rs"), "VegasFinish", include_str!("vegas_finish.wesl"), "Finish"),
            (include_str!("vegas_light.rs"), "VegasLight", include_str!("vegas_light.wesl"), "Light"),
            (include_str!("vegas_grid.rs"), "Grid", include_str!("vegas_grid.wesl"), "Grid"),
            (include_str!("vegas_look.rs"), "VegasLook", include_str!("vegas_look.wesl"), "Look"),
            (include_str!("vegas_screen.rs"), "VegasScreen", include_str!("vegas_screen.wesl"), "Screen"),
            (include_str!("vegas_tone.rs"), "VegasTone", include_str!("vegas_tone.wesl"), "Tone"),
            (include_str!("vegas_drops.rs"), "Drops", include_str!("vegas_drops.wesl"), "Drops"),
            (include_str!("vegas_clouds.rs"), "VegasClouds", include_str!("vegas_clouds.wesl"), "Clouds"),
            (include_str!("vegas_clouds.rs"), "Show", include_str!("vegas_clouds_show.wesl"), "Show"),
        ] {
            let ours = fields(ours, &format!("struct {name} {{"));
            assert!(!ours.is_empty() && ours == fields(shader, &format!("struct {theirs} {{")), "{name}: {ours:?}");
        }
    }
}
