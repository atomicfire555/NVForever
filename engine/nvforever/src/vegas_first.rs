//! The port's look at the first start (UNOFFICIAL port of Vegas Shaders; docs/design/vegas-shaders.md)
//! [fork only]. In New Vegas the mod is on once it is installed; here every effect waited for its
//! switch, and a player who did not find them saw NVForever's own picture under the mod's name.
//!
//! So the first `--play` start turns on what Vegas Shaders has on: by the player's own
//! `VegasShaders.toml` where the game or the mod list has one, else as version 1.1.8 comes. It is
//! written to the settings files that the menu and the page write ([`FILE`], `NVForever.ini`)
//! before anything reads them, so nothing needs a second start: Physical lighting and the
//! materials, which are fixed at the start, are there at once. It is done once ([`MARK`] in the
//! file): whatever is switched off afterwards stays off.
use crate::vegas_settings::{self, VegasSettings, FILE};
use bevy::prelude::*;
use nvf_assets::vegas_values::{Turns, ALL, P, PAGES};
use nvf_play::settings::{parse_switch, SECTION};
use std::path::Path;

/// Stands in the port's file once this was done, or was not needed.
pub const MARK: &str = "# The look was set once at the start.";

/// Where the game's Vegas Shaders keeps its settings, newest name first.
pub const OLD_FILES: [&str; 2] = [r"NVSE\Plugins\VegasShaders.toml", r"NVSE\Plugins\NewVegasReloaded.dll.toml"];

/// What a file of the player's that was replaced is kept as.
const KEPT: &str = "VegasShaders.before.toml";

/// The switches that Vegas Shaders 1.1.8 has on when it is installed.
pub const SHIPS: [Turns; 26] = {
    use Turns::{Row, Value};
    [
        Row("vegas-sun"),
        Row("vegas-lamps"),
        Row("vegas-fog"),
        Row("vegas-gun-smoke"),
        Row("vegas-materials"),
        Value(P::ShadeOn),
        Value(P::SkyOn),
        Value(P::AmbientOn),
        Value(P::ShaftsOn),
        Value(P::TorchOn),
        Value(P::MirrorOn),
        Value(P::RaysOn),
        Value(P::NearFogOn),
        Value(P::WaterOn),
        Value(P::UnderOn),
        Value(P::SkinOn),
        Value(P::PrintsOn),
        Value(P::FitOn),
        Value(P::DripOn),
        Value(P::MapOn),
        Value(P::MeterOn),
        Value(P::LutOn),
        Value(P::BloomOn),
        Value(P::AdjustOn),
        Value(P::FilmOn),
        Value(P::DitherOn),
    ]
};

/// NVForever's rows that the port's light needs: most of it draws nothing without the first, the
/// Skin page nothing without the second.
pub const NEEDS: [&str; 2] = ["physical-pbr", "subsurface-scattering"];

/// How many of [`SHIPS`] have to be on for a look to be the player's own choice.
const ENOUGH: usize = 13;

/// The switches the pages have, each once.
pub fn switches() -> Vec<Turns> {
    let mut out: Vec<Turns> = Vec::new();
    for p in PAGES {
        if p.turns != Turns::Always && !out.contains(&p.turns) {
            out.push(p.turns);
        }
    }
    out
}

/// Whether NVForever's row `key` is on.
fn on(ini: &str, key: &str) -> bool {
    fnv_install::ini_get(ini, SECTION, key).and_then(|v| parse_switch(&v)).unwrap_or(false)
}

/// Whether the look is still to be set, by the port's file and NVForever's settings.
fn wanted(toml: Option<&str>, ini: &str) -> bool {
    let Some(toml) = toml else { return true };
    if toml.contains(MARK) {
        return false;
    }
    let values = vegas_settings::read(toml).unwrap_or_default();
    let lit = |t: &Turns| match t {
        Turns::Value(p) => values.iter().rev().find(|v| v.0 == *p && v.1 == 0).map_or(p.get().start[0], |v| v.2) > 0.5,
        Turns::Row(key) => on(ini, key),
        Turns::Always => true,
    };
    SHIPS.iter().filter(|t| lit(t)).count() < ENOUGH
}

/// Sets every value and switch of the port that is not one of NVForever's rows, by `theirs` over
/// what the mod comes with; how many of theirs were read.
pub(crate) fn set_values(s: &mut VegasSettings, theirs: Option<&str>) -> Result<usize, String> {
    for p in ALL {
        let start = p.get().start;
        (0..start.len()).for_each(|k| p.set(k, start[k]));
    }
    for t in switches() {
        if let Turns::Value(p) = t {
            p.set(0, f32::from(SHIPS.contains(&t)));
        }
    }
    let Some(text) = theirs else { return Ok(0) };
    let read = s.take_in(text, true)?;
    // The light in the air is wider and glows round the sun while Vegas Shaders traces rays: without them here the
    // shadow maps do the same look.
    if P::RayOut.on() && P::RayAirOn.on() && P::RayAirWide.on() {
        P::WideOn.set(0, 1.0);
    }
    // Rays cost far more than all else, and no card has been timed: they wait for the player.
    for p in [P::RayIn, P::RayOut, P::RayMaps] {
        p.set(0, 0.0);
    }
    Ok(read)
}

/// NVForever's settings with the port's rows on or off as `theirs` says over what the mod comes
/// with, and on what they need.
fn set_rows(ini: &str, theirs: Option<&str>) -> String {
    let said = theirs.and_then(|t| vegas_settings::switches(t).ok()).unwrap_or_default();
    let mut out = ini.to_string();
    for t in switches() {
        if let Turns::Row(key) = t {
            let on = said.iter().find(|s| s.0 == key).map_or(SHIPS.contains(&t), |s| s.1);
            out = fnv_install::ini_set(&out, SECTION, key, if on { "1" } else { "0" });
        }
    }
    NEEDS.iter().fold(out, |out, key| fnv_install::ini_set(&out, SECTION, key, "1"))
}

/// Whole or not at all.
fn put(path: &Path, text: &str) -> std::io::Result<()> {
    let beside = path.with_extension("new");
    std::fs::write(&beside, text)?;
    std::fs::rename(&beside, path)
}

fn text_at(path: &Path) -> std::io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Sets the look in `home` where that is still to be done; `theirs` gives the game's own settings
/// file. What to tell in the log.
fn set_up(home: &Path, config: &Path, theirs: impl FnOnce() -> Option<String>) -> Result<Option<String>, String> {
    let why = |e: std::io::Error| e.to_string();
    let path = home.join(FILE);
    let toml = text_at(&path).map_err(why)?;
    let ini = text_at(config).map_err(why)?.unwrap_or_default();
    if !wanted(toml.as_deref(), &ini) {
        let Some(t) = toml.filter(|t| !t.contains(MARK)) else { return Ok(None) };
        put(&path, &format!("{MARK}\n{t}")).map_err(why)?;
        // Picked in the menu of a build that did not turn on what the light needs: that and the rows that
        // could not be turned on without it come on now. The rest stays the player's.
        if on(&ini, NEEDS[0]) {
            return Ok(None);
        }
        let rows = SHIPS.iter().filter_map(|t| if let Turns::Row(key) = t { Some(*key) } else { None });
        put(config, &NEEDS.into_iter().chain(rows).fold(ini, |ini, key| fnv_install::ini_set(&ini, SECTION, key, "1"))).map_err(why)?;
        return Ok(Some("the look is your own; Physical lighting, which most of it needs, is on now".into()));
    }
    let mut theirs = theirs();
    let mut s = VegasSettings::at(path.clone());
    let from = match set_values(&mut s, theirs.as_deref()) {
        Ok(0) => "as version 1.1.8 comes".to_string(),
        Ok(n) => format!("{n} settings from the Vegas Shaders of your game"),
        Err(e) => {
            theirs = None;
            set_values(&mut s, None)?;
            format!("as version 1.1.8 comes (your game's own settings file could not be read: {e})")
        }
    };
    std::fs::create_dir_all(home).map_err(why)?;
    if toml.is_some() {
        std::fs::rename(&path, home.join(KEPT)).map_err(why)?;
    }
    put(&path, &format!("{MARK}\n")).map_err(why)?;
    s.save()?;
    put(config, &set_rows(&ini, theirs.as_deref())).map_err(why)?;
    let kept = if toml.is_some() { format!("; the port's settings from before are kept in {KEPT}") } else { String::new() };
    Ok(Some(format!("the look is set for the first time: {from}{kept}")))
}

/// Before the first setting of a `--play` run is read, the game's Data being open. `None`: nothing
/// was done.
pub fn at_start(config: Option<&Path>) -> Option<Result<String, String>> {
    let home = fnv_install::EngineHome::default_root()?;
    set_up(&home, config?, || OLD_FILES.iter().find_map(|f| fnv_game::mod_files::read_loose(f)).map(|b| String::from_utf8_lossy(&b).into_owned())).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (The values are the whole process's: this one is run by itself, below.)
    #[test]
    #[ignore = "sets the whole process's values: the_first_start_sets_the_look runs it"]
    fn alone() {
        let home = std::env::temp_dir().join(format!("vegas-first-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let (config, path) = (home.join("NVForever.ini"), home.join(FILE));
        std::fs::write(&config, "[Settings]\nvolumetric-clouds=1\nvegas-snow=1\n").unwrap();
        let ini = |key: &str| fnv_install::ini_get(&std::fs::read_to_string(&config).unwrap(), "Settings", key);
        let kept = |p: P, k: usize| {
            let all = vegas_settings::read(&std::fs::read_to_string(&path).unwrap()).unwrap();
            all.iter().find(|v| (v.0, v.1) == (p, k)).map_or(p.get().start[k], |v| v.2)
        };
        // Nothing of the game's: as it comes, the rows the light needs too, others left alone.
        assert!(set_up(&home, &config, || None).unwrap().unwrap().contains("1.1.8"));
        for t in switches() {
            match t {
                Turns::Value(p) => assert_eq!(kept(p, 0) > 0.5, SHIPS.contains(&t), "{p:?}"),
                Turns::Row(key) => assert_eq!(ini(key).as_deref(), Some(if SHIPS.contains(&t) { "1" } else { "0" }), "{key}"),
                Turns::Always => {}
            }
        }
        assert!(NEEDS.iter().chain(&["volumetric-clouds"]).all(|k| ini(k).as_deref() == Some("1")));
        // Once: what is switched off later stays off, however much it is.
        std::fs::write(&path, format!("{MARK}\n")).unwrap();
        std::fs::write(&config, "[Settings]\n").unwrap();
        assert_eq!(set_up(&home, &config, || panic!("not asked for")), Ok(None));
        assert_eq!(ini("physical-pbr"), None);
        // A file from before, with little on: replaced by the game's own, and kept.
        std::fs::write(&path, "[_Shaders.Cinema.Status]\nEnabled = true\n").unwrap();
        let game = "[_Unofficial]\nSettingsVersion = 88\n[_Shaders.Cinema.Status]\nEnabled = false\n[_Shaders.VolumetricClouds.Status]\nEnabled = true\n[_Shaders.Tonemapping.Main]\nExposure = 3.25\n[_Shaders.PBR.Status]\nEnabled = false\n[_Main.Main.RayTracing]\nRTInteriors = true\nOpacityMicromaps = true\n";
        let told = set_up(&home, &config, || Some(game.into())).unwrap().unwrap();
        assert!(told.contains("of your game") && told.contains(KEPT), "{told}");
        assert!(std::fs::read_to_string(home.join(KEPT)).unwrap().contains("Cinema"));
        assert_eq!((kept(P::FilmOn, 0), kept(P::CloudOn, 0), kept(P::MapExposure, 0), kept(P::MapOn, 0)), (0.0, 1.0, 3.25, 1.0));
        assert_eq!((kept(P::RayIn, 0), kept(P::RayMaps, 0)), (0.0, 0.0), "rays wait");
        assert_eq!((ini("vegas-materials").as_deref(), ini("vegas-sun").as_deref(), ini("physical-pbr").as_deref()), (Some("0"), Some("1"), Some("1")));
        // A look of the player's own: marked, and nothing else.
        std::fs::remove_file(&path).unwrap();
        let mut s = VegasSettings::at(path.clone());
        set_values(&mut s, None).unwrap();
        s.save().unwrap();
        let own = std::fs::read_to_string(&path).unwrap();
        assert_eq!(set_up(&home, &config, || panic!("not asked for")), Ok(None));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), format!("{MARK}\n{own}"));
        // The same, picked without Physical lighting: that and the rows that wait for it come on.
        std::fs::write(&path, &own).unwrap();
        std::fs::write(&config, "[Settings]\nvegas-snow=1\n").unwrap();
        assert!(set_up(&home, &config, || panic!("not asked for")).unwrap().unwrap().contains("Physical lighting"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), format!("{MARK}\n{own}"));
        assert!(NEEDS.iter().chain(&["vegas-sun", "vegas-materials", "vegas-snow"]).all(|k| ini(k).as_deref() == Some("1")));
        assert_eq!(set_up(&home, &config, || panic!("not asked for")), Ok(None));
        // One that cannot be read: as it comes.
        std::fs::remove_file(&path).unwrap();
        assert!(set_up(&home, &config, || Some("[x".into())).unwrap().unwrap().contains("could not be read"));
        assert!(kept(P::FilmOn, 0) > 0.5);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_first_start_sets_the_look() {
        let run = std::process::Command::new(std::env::current_exe().expect("this program")).args(["vegas_first::tests::alone", "--exact", "--ignored", "--nocapture"]).output().expect("started again");
        let told = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
        assert!(run.status.success() && told.contains("1 passed"), "{told}");
    }
}
