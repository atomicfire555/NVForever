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
//! - Which effects are on is the Graphics rows' to keep, not this file's; `Enabled` under an
//!   effect's `Status` in an old file is told by [`switches`] when it is brought in.
use bevy::prelude::*;
use bevy::render::globals::{VegasFrame, VEGAS_FOURS};
use nvf_assets::vegas_values::{Kind, P, ALL, FOURS};
#[cfg(test)]
use nvf_assets::vegas_values::{Turns, PAGES};
use std::path::{Path, PathBuf};

pub const FILE: &str = "VegasShaders.toml";

const _: () = assert!(FOURS == VEGAS_FOURS);

/// Where the values are kept, and what of them the file has.
#[derive(Resource, Default)]
pub struct VegasSettings {
    pub path: Option<PathBuf>,
    /// The values as last read or written.
    kept: Vec<[f32; 3]>,
    /// The colour tables' files (vegas_lut.rs): by day, by night, indoors.
    pub luts: [String; 3],
    kept_luts: [String; 3],
    /// Counts the menu's changes: the values are looked at again only then.
    pub changes: u32,
}

/// Where the file names the colour tables.
const LUTS: (&str, [&str; 3]) = ("LUT.Main", ["DayLUT", "NightLUT", "InteriorLUT"]);

/// Every value now, by part.
fn now() -> Vec<[f32; 3]> {
    ALL.iter().map(|p| [0, 1, 2].map(|k| p.part(k))).collect()
}

impl VegasSettings {
    /// Whether something differs from the file.
    pub fn dirty(&self) -> bool {
        !self.kept.is_empty() && (self.kept != now() || self.luts != self.kept_luts)
    }

    /// Back to what the file has.
    pub fn revert(&mut self) {
        for (p, kept) in ALL.iter().zip(&self.kept) {
            (0..p.get().start.len()).for_each(|k| p.set(k, kept[k]));
        }
        self.luts = self.kept_luts.clone();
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
        for (key, name) in LUTS.1.iter().zip(&self.luts).filter(|(k, n)| text_of(&before, LUTS.0, k).unwrap_or_default() != **n) {
            after = put_text(&after, LUTS.0, key, name);
        }
        if after != before {
            // Whole or not at all: a file cut short would lose the player's values.
            let beside = path.with_extension("toml.new");
            std::fs::write(&beside, &after).and_then(|()| std::fs::rename(&beside, &path)).map_err(|e| e.to_string())?;
        }
        (self.kept, self.kept_luts) = (now(), self.luts.clone());
        info!("Vegas Shaders: settings saved to {}", path.display());
        Ok(())
    }

    /// Reads the file at `path` into the values; how many it set.
    pub fn read(&mut self, path: &Path) -> Result<usize, String> {
        self.take_in(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
    }

    /// Takes a settings file's values; how many.
    pub fn take_in(&mut self, text: &str) -> Result<usize, String> {
        let found = read(text)?;
        for (p, k, v) in &found {
            p.set(*k, *v);
        }
        for (key, name) in LUTS.1.iter().zip(&mut self.luts) {
            if let Some(t) = text_of(text, LUTS.0, key) {
                *name = t;
            }
        }
        self.changes += 1;
        Ok(found.len())
    }
}

/// The words a settings file has for `key` in `section`.
fn text_of(text: &str, section: &str, key: &str) -> Option<String> {
    let table: toml::Table = text.trim_start_matches('\u{feff}').parse().ok()?;
    let mut at = table.get("_Shaders").or_else(|| table.get("Shaders"))?;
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
            here = name.trim().trim_start_matches('_').strip_prefix("Shaders.") == Some(section);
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
        None => lines.extend([String::new(), format!("[_Shaders.{section}]"), line]),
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
fn read(text: &str) -> Result<Vec<(P, usize, f32)>, String> {
    let ours = |(section, key, v): (String, String, f32)| {
        let (p, k) = P::named(section.strip_prefix("Shaders.")?, &key)?;
        v.is_finite().then(|| (p, k, v / p.file_scale()))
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
            let v = v * p.file_scale();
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
    let mut place: Vec<Option<usize>> = vec![None; ALL.len() * 3];
    let mut ends = std::collections::BTreeMap::new();
    let mut section = String::new();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if let Some(name) = t.strip_prefix('[').and_then(|t| t.split(']').next()) {
            section = name.trim().trim_start_matches('_').strip_prefix("Shaders.").unwrap_or("").to_string();
            ends.insert(section.clone(), i);
        } else if !t.is_empty() && !t.starts_with('#') {
            if let Some((p, k)) = t.split_once('=').and_then(|(key, _)| P::named(&section, key.trim())) {
                place[p as usize * 3 + k] = Some(i);
            }
            ends.insert(section.clone(), i);
        }
    }
    let mut add: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for p in ALL {
        let q = p.get();
        for k in 0..q.start.len() {
            let (v, text) = (of(*p, k), written(*p, of(*p, k)));
            match place[*p as usize * 3 + k] {
                Some(i) => {
                    let (key, rest) = lines[i].split_once('=').expect("read above");
                    let old = rest.split('#').next().unwrap_or("").trim();
                    let same = old.parse::<f32>().ok().or(match old { "true" => Some(1.0), "false" => Some(0.0), _ => None }).is_some_and(|o| written(*p, o / p.file_scale()) == text);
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
        lines.push(format!("[_Shaders.{s}]"));
        lines.extend(l);
    }
    lines.join(nl) + nl
}

/// The values as the shaders take them (`VegasFrame::values`): by the hour, `night` 0 to 1.
pub fn packed(night: f32, indoors: bool) -> [Vec4; VEGAS_FOURS] {
    let mut out = [Vec4::ZERO; VEGAS_FOURS];
    for (i, p) in ALL.iter().enumerate() {
        out[i / 4][i % 4] = p.at(night, indoors);
    }
    out
}

/// Whether the menu changes how materials look (terrain_pbr.wesl `vegas_tuned`).
fn tuned() -> bool {
    let scales = [
        P::ShineOut, P::ShineIn, P::MetalScale, P::RoughScale, P::ColourScale, P::LightScale, P::AmbientScale, P::LandRough, P::LandColour, P::LandLight, P::LandAmbient,
    ];
    P::DustOn.on() || P::LandMacro.on() || scales.iter().any(|p| (p.v() - p.get().start[0]).abs() > 1.0e-4)
}

fn hand_over(sky: Option<Res<crate::sky::SkyState>>, mut out: ResMut<VegasFrame>) {
    let (indoors, night) = sky.as_deref().map_or((false, 0.0), |s| (s.interior.is_some(), 1.0 - (crate::sky::sun_height_and_fade(s).0 * 4.0).clamp(0.0, 1.0)));
    out.values = packed(night, indoors);
    out.snow.y = if indoors { 0.0 } else { night };
    out.snow.z = f32::from(indoors);
    out.snow.w = f32::from(tuned());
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
        (s.kept, s.kept_luts) = (now(), s.luts.clone());
        app.init_resource::<VegasFrame>().insert_resource(s).add_systems(PostUpdate, hand_over);
    }
}

/// The Graphics rows the pages turn on.
#[cfg(test)]
fn rows() -> std::collections::BTreeSet<&'static str> {
    PAGES.iter().filter_map(|p| match p.turns { Turns::Row(row) => Some(row), Turns::Value(_) => None }).collect()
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
        assert_eq!(found, [(P::StormSight, 0, 3000.0), (P::StormForce, 0, 1.0), (P::BodyGrain, 1, 1.0), (P::LightScale, 0, 1.0), (P::AmbientScale, 0, 0.5)]);
        assert!(read("[x").is_err());
    }

    #[test]
    fn saving_changes_only_what_differs() {
        let old = "# mine\r\n[_Shaders.Sandstorm.Main]\r\nVisibility = 2200.0        # how far\r\nBillowing = 0.7\r\nSteps = 12\r\n\r\n[_Shaders.Other.Main]\r\nX = 1\r\n";
        assert_eq!(write(old, starts), old, "nothing set, nothing written");
        let of = |p: P, k: usize| match p {
            P::StormSight => 900.5,
            P::StormStreaks => 2.0,
            P::BodyFps if k == 2 => 24.0,
            P::AmbientScale => 2.0,
            P::StormForce => 1.0,
            _ => starts(p, k),
        };
        let new = write(old, of);
        assert_eq!(
            new,
            "# mine\r\n[_Shaders.Sandstorm.Main]\r\nVisibility = 900.5         # how far\r\nBillowing = 0.7\r\nSteps = 12\r\nStreakStrength = 2.0\r\nForceStorm = true\r\n\r\n[_Shaders.Other.Main]\r\nX = 1\r\n\r\n[_Shaders.Bodycam.Interiors]\r\nVideoFps = 24\r\n\r\n[_Shaders.PBR.Main]\r\nAmbientScale = 1.0\r\n"
        );
        let mut back = read(&new).unwrap();
        back.sort_by_key(|(p, k, _)| (*p, *k));
        assert!(back.contains(&(P::StormSight, 0, 900.5)) && back.contains(&(P::AmbientScale, 0, 2.0)) && back.contains(&(P::BodyFps, 2, 24.0)));
        assert_eq!(write(&new, of), new);
        // Back at its start, a value the file has is written there.
        assert!(write(&new, starts).contains("Visibility = 2200.0") && write(&new, starts).contains("VideoFps = 30"));
        assert!(write("", of).starts_with("# Vegas Shaders for NVForever") && read(&write("", of)).unwrap().len() == 5);
    }

    #[test]
    fn every_number_is_written_as_it_is_read() {
        for p in ALL {
            for k in 0..p.get().start.len() {
                for v in [p.get().start[k], p.get().low, p.get().high] {
                    let text = format!("[_Shaders.{}]\n{} = {}\n", p.get().section_of(k), p.get().key, written(*p, v));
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
}
