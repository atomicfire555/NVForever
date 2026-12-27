//! Vegas Shaders' material table and highlight data (the settings row `vegas-materials`;
//! docs/design/vegas-shaders.md) [fork only: not for upstream].
//!
//! UNOFFICIAL port of Vegas Shaders 1.1.8 (https://github.com/adeesababa/VegasShaders, commit
//! e2fedcb; GPL-3.0-or-later with the additional terms in LICENSE-VegasShaders.md): the table
//! reader and matcher are its `src/core/MaterialRules.h`, the table itself (`vegas_materials.txt`)
//! its `resource/VegasShaders.materials.txt`, unchanged.
//!
//! A shape's diffuse texture path, its name and a few of its properties pick a class (gun, wood,
//! rock, chrome, ...). The class says how much of the shape may be metal and how rough it is. It
//! reaches the shader as one number ([`pack`]) in a lane of the shape's uniform that only authored
//! materials use otherwise (`NifSurfaceUniform::terrain` y); nif_material.wesl
//! `NVF_VEGAS_MATERIALS` unpacks it and works out the pixel's roughness, reflectance and metal.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The shader def of the port's material block (nif_material.wesl), main pass only.
pub const DEF: &str = "NVF_VEGAS_MATERIALS";

/// A table of the player's own in the NVForever home, read in place of the built-in one.
pub const USER_TABLE: &str = "VegasShaders.materials.txt";

const BUILT_IN: &str = include_str!("vegas_materials.txt");

static ON: OnceLock<bool> = OnceLock::new();
static TABLE: OnceLock<Table> = OnceLock::new();

/// Set before spawning any materials. Logging starts later, so Startup reports the result.
/// A missing override is normal. Unreadable files and wholly invalid overrides are diagnosed.
pub fn set_enabled(on: bool, home: Option<&std::path::Path>) -> (String, Vec<String>) {
    let active = on && crate::authored::physical_pbr();
    if ON.set(active).is_err() {
        let state = if enabled() { "on" } else { "off" };
        return (state.into(), vec!["already configured for this run".into()]);
    }
    if !active {
        let state = if on { "off (needs Physical lighting)" } else { "off" };
        return (state.into(), Vec::new());
    }
    let mut warnings = Vec::new();
    let user = home.and_then(|dir| match std::fs::read_to_string(dir.join(USER_TABLE)) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            warnings.push(format!("{USER_TABLE} could not be read ({e}), using built-in rules"));
            None
        }
    });
    let (parsed, source) = load_table(user.as_deref(), &mut warnings);
    let count = parsed.classes.len() - 1;
    if TABLE.set(parsed).is_err() {
        warnings.push("table already initialized, keeping previous rules".into());
        return ("on (existing rules)".into(), warnings);
    }
    (format!("on ({count} classes, table {source})"), warnings)
}

fn load_table(user: Option<&str>, warnings: &mut Vec<String>) -> (Table, &'static str) {
    if let Some(text) = user {
        let (parsed, errors) = Table::parse(text);
        warnings.extend(errors.iter().take(12).map(|e| format!("{USER_TABLE} {e}")));
        if errors.len() > 12 {
            warnings.push(format!("{} additional invalid lines", errors.len() - 12));
        }
        if parsed.classes.len() > 1 {
            return (parsed, USER_TABLE);
        }
        warnings.push(format!("{USER_TABLE} has no valid classes, using built-in rules"));
    }
    (Table::parse(BUILT_IN).0, "built in")
}

/// Whether the run draws objects with Vegas Shaders' materials: the row, and Physical lighting,
/// whose light loop it works in.
pub fn enabled() -> bool {
    ON.get().copied().unwrap_or(false) && crate::authored::physical_pbr()
}

fn table() -> &'static Table {
    TABLE.get_or_init(|| Table::parse(BUILT_IN).0)
}

/// How a class finds its metal. Vegas Shaders' `mask` (the game's environment mask as a metal
/// map) falls back to the guess everywhere in 1.1.8, so it is read as the guess here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metal {
    Off,
    Guess,
    Full,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Class {
    pub name: String,
    pub metal: Metal,
    /// How metal it can get, 0 to 1.
    pub strength: f32,
    /// The roughness range, `None` for the global rule.
    pub rough: Option<(f32, f32)>,
    /// The metal's reflection of its surroundings, times the global 0.75.
    pub reflections: f32,
    /// `authored=replace`: the range decides over the game's own highlight data.
    pub replace: bool,
}

impl Class {
    fn none() -> Self {
        // Vegas Shaders' [Shaders.PBR.Metal] World, the strength on a shape without a class.
        Self { name: "default".into(), metal: Metal::Guess, strength: 0.5, rough: None, reflections: 1.0, replace: false }
    }
}

/// What a match came from: a broad one yields to what the shape itself says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Exact,
    Final,
    Keyword,
    Folder,
    PathWord,
    Fallback,
    None,
}

/// What the shape says about itself (Vegas Shaders `MeshSignals`).
#[derive(Clone, Debug, Default)]
pub struct Signals<'a> {
    pub name: &'a str,
    pub window: bool,
    pub refraction: bool,
    pub decal: bool,
    /// The environment map's scale and whether it has a mask; `None` without one.
    pub env: Option<(f32, bool)>,
    pub specular: bool,
    /// Glossiness and the specular colour's luminance, when the shape has a material.
    pub material: Option<(f32, f32)>,
    pub emissive: bool,
}

struct Folder {
    path: String,
    class: usize,
    last_word: bool,
    fallback: bool,
}

struct Word {
    text: String,
    not: Vec<String>,
    class: usize,
}

/// The parsed table. Class 0 is "no class".
pub struct Table {
    classes: Vec<Class>,
    files: HashMap<String, usize>,
    folders: Vec<Folder>,
    keywords: Vec<Word>,
    pathwords: Vec<Word>,
    strips: Vec<String>,
}

/// `Data\Textures\Weapons\Foo.DDS` to `textures\weapons\foo.dds`.
pub fn normalize(path: &str) -> String {
    let mut p = path.replace('/', "\\").to_lowercase();
    if let Some(at) = p.find("data\\").filter(|&at| at == 0 || matches!(p.as_bytes()[at - 1], b'\\' | b':')) {
        p.drain(..at + 5);
    }
    if !p.starts_with("textures\\") {
        match p.find("\\textures\\") {
            Some(at) => drop(p.drain(..=at)),
            None => p.insert_str(0, "textures\\"),
        }
    }
    p
}

fn word_match(text: &str, words: &[Word]) -> usize {
    words.iter().find(|w| text.contains(&w.text) && !w.not.iter().any(|n| text.contains(n))).map_or(0, |w| w.class)
}

fn number(s: &str) -> Result<f32, String> {
    s.parse::<f32>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("{s:?} is not a number"))
}

impl Table {
    /// The table in `text` and one message for each line that could not be read; the good lines
    /// are kept.
    pub fn parse(text: &str) -> (Self, Vec<String>) {
        let mut t = Table { classes: vec![Class::none()], files: HashMap::new(), folders: Vec::new(), keywords: Vec::new(), pathwords: Vec::new(), strips: Vec::new() };
        let mut errors = Vec::new();
        for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let words: Vec<&str> = line.split('#').next().unwrap_or("").split_whitespace().collect();
            if let Some((kind, rest)) = words.split_first() {
                if let Err(e) = t.line(&kind.to_lowercase(), rest) {
                    errors.push(format!("line {}: {e}", i + 1));
                }
            }
        }
        // The longest folder wins; equal lengths keep their order.
        t.folders.sort_by_key(|f| std::cmp::Reverse(f.path.len()));
        (t, errors)
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.classes.iter().position(|c| c.name == name)
    }

    fn class_named(&self, word: &str) -> Result<usize, String> {
        self.find(&word.to_lowercase()).ok_or_else(|| format!("unknown class {word} (define it with a class line first)"))
    }

    fn line(&mut self, kind: &str, words: &[&str]) -> Result<(), String> {
        let folder = |w: &str| {
            let mut p = normalize(w);
            if !p.ends_with('\\') {
                p.push('\\');
            }
            p
        };
        match (kind, words) {
            ("class", [name, options @ ..]) => {
                let class = Self::class_line(&name.to_lowercase(), options)?;
                match self.find(&class.name) {
                    Some(0) => return Err("\"default\" is the built-in class".into()),
                    Some(at) => self.classes[at] = class,
                    None => self.classes.push(class),
                }
            }
            ("strip", [path]) => self.strips.push(folder(path)),
            ("file", [path, class]) => {
                let class = self.class_named(class)?;
                self.files.insert(normalize(path), class);
            }
            ("folder", [path, class, options @ ..]) => {
                let class = self.class_named(class)?;
                let (mut last_word, mut fallback) = (false, false);
                for o in options {
                    match o.to_lowercase().as_str() {
                        "final" => last_word = true,
                        "fallback" => fallback = true,
                        _ => return Err(format!("unknown folder option {o}")),
                    }
                }
                self.folders.push(Folder { path: folder(path), class, last_word, fallback: fallback && !last_word });
            }
            ("keyword" | "pathword", [text, class, options @ ..]) => {
                let class = self.class_named(class)?;
                let mut not = Vec::new();
                for o in options {
                    let o = o.to_lowercase();
                    let list = o.strip_prefix("not=").ok_or_else(|| format!("unknown {kind} option {o}"))?;
                    not.extend(list.split(',').filter(|n| !n.is_empty()).map(str::to_owned));
                }
                let word = Word { text: text.to_lowercase(), not, class };
                if kind == "keyword" { self.keywords.push(word) } else { self.pathwords.push(word) }
            }
            ("class" | "strip" | "file" | "folder" | "keyword" | "pathword", _) => return Err(format!("{kind} takes other words than these")),
            _ => return Err(format!("unknown line type {kind}")),
        }
        Ok(())
    }

    fn class_line(name: &str, options: &[&str]) -> Result<Class, String> {
        let mut c = Class { name: name.to_owned(), strength: 1.0, ..Class::none() };
        for o in options {
            let o = o.to_lowercase();
            let (key, value) = o.split_once('=').ok_or_else(|| format!("expected key=value, got {o}"))?;
            match (key, value) {
                ("metal", "off") => c.metal = Metal::Off,
                ("metal", "guess" | "mask") => c.metal = Metal::Guess,
                ("metal", "full") => c.metal = Metal::Full,
                ("metal", _) => return Err("metal must be off, guess, mask or full".into()),
                ("strength", v) => c.strength = number(v)?.clamp(0.0, 1.0),
                ("reflections", v) => c.reflections = number(v)?.clamp(0.0, 4.0),
                ("rough", v) => {
                    let (lo, hi) = v.split_once('-').ok_or("rough must be <min>-<max>")?;
                    let lo = number(lo)?.clamp(0.02, 1.0);
                    c.rough = Some((lo, number(hi)?.clamp(lo, 1.0)));
                }
                ("authored", "keep") => c.replace = false,
                ("authored", "replace") => c.replace = true,
                ("authored", _) => return Err("authored must be keep or replace".into()),
                // Read by Vegas Shaders' debug view and its scattering, not by this port yet.
                ("tint" | "sss", _) => {}
                _ => return Err(format!("unknown key {key}")),
            }
        }
        Ok(c)
    }

    /// The class of a normalised path, and what decided it.
    fn match_path(&self, path: &str) -> (usize, Kind) {
        if let Some(&c) = self.files.get(path) {
            return (c, Kind::Exact);
        }
        match self.strips.iter().find(|s| path.len() > s.len() && path.starts_with(s.as_str())) {
            Some(s) => self.match_stripped(&format!("textures\\{}", &path[s.len()..])),
            None => self.match_stripped(path),
        }
    }

    fn match_stripped(&self, path: &str) -> (usize, Kind) {
        let folder = |want: fn(&Folder) -> bool| self.folders.iter().find(|f| want(f) && path.starts_with(&f.path)).map(|f| f.class);
        if let Some(c) = folder(|f| f.last_word) {
            return (c, Kind::Final);
        }
        let (dir, name) = path.rfind('\\').map_or(("", path), |at| path.split_at(at + 1));
        match word_match(name, &self.keywords) {
            0 => {}
            c => return (c, Kind::Keyword),
        }
        if let Some(c) = folder(|f| !f.last_word && !f.fallback) {
            return (c, Kind::Folder);
        }
        match word_match(dir.strip_prefix("textures\\").unwrap_or(dir), &self.pathwords) {
            0 => {}
            c => return (c, Kind::PathWord),
        }
        folder(|f| f.fallback).map_or((0, Kind::None), |c| (c, Kind::Fallback))
    }

    /// The class of a shape: its path's, refined by the shape itself where the path says little.
    pub fn resolve(&self, path: &str, sig: &Signals) -> &Class {
        let (base, kind) = self.match_path(&normalize(path));
        &self.classes[self.refine(base, kind, sig)]
    }

    fn refine(&self, base: usize, kind: Kind, sig: &Signals) -> usize {
        // A class a table of the player's own may leave out: 0, and the rule is passed over.
        let named = |name: &str| self.find(name).unwrap_or(0);
        if kind == Kind::Final || sig.decal {
            return base;
        }
        let glass = named("glass");
        if (sig.window || sig.refraction) && glass > 0 {
            return glass;
        }
        if !matches!(kind, Kind::Fallback | Kind::None) {
            return base;
        }
        match word_match(&sig.name.to_lowercase(), &self.keywords) {
            0 => {}
            by_name => return by_name,
        }
        let (gloss, spec) = sig.material.unwrap_or((0.0, 0.0));
        let has_material = sig.material.is_some();
        if let Some((scale, mask)) = sig.env.filter(|(scale, _)| *scale >= 0.2) {
            let strong = mask || scale >= 0.85 || (has_material && gloss >= 55.0);
            match (named("envmetal"), named("paintedmetal")) {
                (env, _) if strong && env > 0 => return env,
                (_, painted) if painted > 0 => return painted,
                _ => {}
            }
        }
        if sig.emissive && named("sign") > 0 {
            return named("sign");
        }
        let name = self.classes[base].name.as_str();
        let plain = base == 0 || matches!(name, "building" | "interior");
        let or_base = |c: usize| if c > 0 { c } else { base };
        if plain || matches!(name, "clutter" | "furniture") {
            if !sig.specular || (has_material && spec < 0.04) {
                return or_base(named("matte"));
            }
            if has_material && spec >= 0.15 && gloss >= 65.0 {
                return or_base(named("glossy"));
            }
            if plain && has_material && gloss > 0.0 && gloss <= 14.0 {
                return or_base(named("matte"));
            }
        } else if name == "clothing" && has_material && sig.specular && spec >= 0.12 {
            if gloss >= 65.0 {
                return or_base(named("glossy"));
            }
            if gloss >= 28.0 {
                return or_base(named("leather"));
            }
        }
        base
    }
}

/// Where a shape's highlight mask comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mask {
    /// The normal map's alpha, as in the game.
    NormalAlpha = 0,
    /// The shape has a highlight and no mask (no normal map, or one without an alpha): one middling
    /// value, the engine's own finding about such maps (`nif_spawn::specular`), where Vegas
    /// Shaders would read the missing alpha as fully shiny.
    Missing = 1,
    /// The shape has no highlight (its specular flag is off).
    NoHighlight = 2,
}

/// The [`Mask`] bits of a shape with a `_rmaos` material map: the map decides, no mask is read.
pub const MAPPED: u32 = 3;
const REPLACE_BIT: u32 = 1 << 19;

/// Whether a packed class says the shape draws with a `_rmaos` map ([`with_map`]).
pub fn mapped(rule: f32) -> bool {
    rule as u32 & 3 == MAPPED
}

/// `rule` for a shape that has a `_rmaos` map. The `replace` bit means nothing then (the map
/// stands over the game's highlight data already) and keeps [`Mask::NoHighlight`] for a later swap.
pub(crate) fn with_map(rule: f32, diffuse: &str) -> f32 {
    let bits = polished(diffuse).map_or(rule as u32, |rough| told(rule as u32, rough));
    let none = if bits & 3 == Mask::NoHighlight as u32 { REPLACE_BIT } else { 0 };
    (bits & !(3 | REPLACE_BIT) | MAPPED | none) as f32
}

/// `bits` with a roughness said for the texture itself in place of its class's range: a least of 63
/// over a most of 1 to 62, which no class has (a range's least is no more than its most, and none is
/// 63 and 0); nif_material.wesl takes that most whatever the map says.
fn told(bits: u32, rough: f32) -> u32 {
    let most = ((rough.clamp(0.0, 1.0) * 63.0).round() as u32).clamp(1, 62);
    bits & !(0xfff << 2) | 63 << 2 | most << 8
}

/// Where the `_rmaos` map of a resolved diffuse may lie, best first, as Vegas Shaders looks
/// (its Render.cpp `BuildCandidateRelPaths`): beside the texture, then the same path under
/// `textures\pbr\`; in each, the texture's name, that without a final `_d`, and for a
/// first-person texture the names without `1stperson` (`1stperson_`).
pub fn map_paths(diffuse: &str) -> Vec<String> {
    let path = normalize(diffuse);
    let Some(base) = path.strip_suffix(".dds").filter(|b| b.len() > TEXTURES.len()) else { return Vec::new() };
    let without_d = |s: &str| s.strip_suffix("_d").filter(|s| !s.ends_with('\\')).map(str::to_owned);
    let mut stems = vec![base.to_owned()];
    stems.extend(without_d(base));
    let (dir, name) = base.split_at(base.rfind('\\').map_or(0, |at| at + 1));
    if let Some(plain) = name.strip_prefix("1stperson").map(|n| n.strip_prefix('_').unwrap_or(n)).filter(|n| !n.is_empty()) {
        let plain = format!("{dir}{plain}");
        let short = without_d(&plain);
        stems.push(plain);
        stems.extend(short);
    }
    let mut paths: Vec<String> = stems.iter().map(|s| format!("{s}_rmaos.dds")).collect();
    if !base.starts_with(fnv_pbr::PBR_DIR) {
        paths.extend(stems.iter().map(|s| format!("{}{}_rmaos.dds", fnv_pbr::PBR_DIR, &s[TEXTURES.len()..])));
    }
    paths
}
const TEXTURES: &str = "textures\\";

/// How rough a surface with a map of this path is by the words of `Reflections.Main`
/// RoughnessOverrides ("a piece of its name:roughness", separated by commas), for polished things
/// their maps make too rough; while the reflections go by the materials.
fn polished(path: &str) -> Option<f32> {
    use crate::vegas_values::P;
    if !P::MirrorOn.on() || P::MirrorKnown.v() < 0.5 {
        return None;
    }
    let path = normalize(path);
    let name = path.rsplit('\\').next().unwrap_or(&path);
    told_roughness(&crate::vegas_values::text("Reflections.Main", "RoughnessOverrides"), name)
}

fn told_roughness(words: &str, name: &str) -> Option<f32> {
    words.split(',').find_map(|w| {
        let (piece, rough) = w.rsplit_once(':')?;
        let piece = piece.trim().to_ascii_lowercase();
        (!piece.is_empty() && name.contains(&piece)).then(|| rough.trim().parse::<f32>().ok()).flatten()
    })
}

/// The class as one whole number an `f32` holds exactly (24 bits), 0 on every other shape. Low to
/// high: 2 bits the [`Mask`]; 6 bits each the ends of the roughness range (the first above the
/// second: no range); 5 bits the metal's strength (0 none, 1 to 30 thirtieths of the guess, 31
/// metal all over); 1 bit `replace`; 4 bits the reflections in tenths.
pub fn pack(class: &Class, mask: Mask) -> f32 {
    let q = |v: f32, steps: f32| (v.clamp(0.0, 1.0) * steps).round() as u32;
    let (lo, hi) = class.rough.map_or((63, 0), |(lo, hi)| (q(lo, 63.0), q(hi, 63.0)));
    let metal = match class.metal {
        Metal::Off => 0,
        Metal::Guess => q(class.strength, 30.0),
        Metal::Full => 31,
    };
    let bits = mask as u32 | lo << 2 | hi << 8 | metal << 14 | u32::from(class.replace) << 19 | ((class.reflections * 10.0).round() as u32).min(15) << 20;
    bits as f32
}

/// How metal and how rough a shape of a class that is metal all over is, for the rays that meet it
/// (`NvrRtProtocol.h`, the record's material rule); none of any other.
pub fn all_metal(rule: f32) -> Option<(f32, f32)> {
    let bits = rule as u32;
    let (lo, hi) = (bits >> 2 & 63, bits >> 8 & 63);
    (bits >> 14 & 31 == 31 && lo <= hi).then_some((1.0, (lo + hi) as f32 / 126.0))
}

/// The packed class of the landscape's own draws: never metal, as rough as its highlight mask is
/// dark (Vegas Shaders' Terrain.hlsl `getSunLighting`: roughness 1 - gloss, reflectance 0.04).
/// `gloss`: the ground texture has a highlight ([`fnv_world`]'s `specular_exponent`) and a mask.
pub fn land_rule(gloss: bool) -> f32 {
    let land = Class { name: "land".into(), metal: Metal::Off, strength: 0.0, rough: Some((0.0, 1.0)), reflections: 1.0, replace: true };
    pack(&land, if gloss { Mask::NormalAlpha } else { Mask::NoHighlight })
}

/// The packed class of the distant land and what stands on it: rough, never metal and without a highlight, as the game
/// draws them.
pub fn far_rule() -> f32 {
    pack(&Class { name: "far".into(), metal: Metal::Off, strength: 0.0, rough: None, reflections: 1.0, replace: true }, Mask::NoHighlight)
}

/// The packed class of a shape drawn with `diffuse` (a NIF texture path).
pub(crate) fn rule(diffuse: &str, sig: &Signals, mask: Mask) -> f32 {
    pack(table().resolve(diffuse, sig), mask)
}

/// The class of a plain shape drawn with `diffuse` whose shader flags ask for a highlight or not, no normal map, for
/// a test of another crate that draws one.
#[doc(hidden)]
pub fn rule_for_tests(diffuse: &str, highlight: bool) -> f32 {
    let signals = Signals { name: "", window: false, refraction: false, decal: false, env: None, specular: highlight, material: Some((10.0, 1.0)), emissive: false };
    rule(diffuse, &signals, if highlight { Mask::Missing } else { Mask::NoHighlight })
}

/// The packed class after a swap of the diffuse for `texture` on a shape that had `old`. The
/// shape's own signals are not kept, so the path alone decides; the mask's source stays (`masked`: the
/// shape's own normal map has one, asked of a shape that had a `_rmaos` map).
pub(crate) fn retextured(old: f32, texture: &str, masked: bool) -> f32 {
    let bits = old as u32;
    let mask = match bits & 3 {
        0 => Mask::NormalAlpha,
        1 => Mask::Missing,
        MAPPED if bits & REPLACE_BIT == 0 => if masked { Mask::NormalAlpha } else { Mask::Missing },
        _ => Mask::NoHighlight,
    };
    rule(texture, &Signals { specular: mask != Mask::NoHighlight, ..Default::default() }, mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(path: &str, sig: &Signals) -> String {
        table().resolve(path, sig).name.clone()
    }

    fn plain() -> Signals<'static> {
        Signals { specular: true, material: Some((25.0, 0.1)), ..Default::default() }
    }

    #[test]
    fn the_shipped_table_reads_without_an_error() {
        let (t, errors) = Table::parse(BUILT_IN);
        assert_eq!(errors, Vec::<String>::new());
        assert_eq!(t.classes.len() - 1, BUILT_IN.lines().filter(|l| l.starts_with("class ")).count());
    }

    /// The order: file, final folder, keyword, folder, path word, fallback folder.
    #[test]
    fn paths_pick_their_class_in_the_tables_order() {
        for (path, want) in [
            (r"textures\weapons\2handrifle\woodstock.dds", "gun"),
            (r"textures\weapons\1handmelee\knife.dds", "blade"),
            (r"textures\architecture\goodsprings\woodplank01.dds", "wood"),
            (r"Data\Textures\Architecture\Strip\ChromeTrim.DDS", "chrome"),
            (r"textures\dungeons\vault\vaultwall01.dds", "interiormetal"),
            (r"textures\nvdlc01\dungeons\vault\wall01.dds", "interiormetal"),
            (r"textures\landscape\rocks\nvrockcanyon01.dds", "rock"),
            (r"textures\landscape\roads\broadway.dds", "ground"),
            (r"textures\mymod\concrete\a01.dds", "masonry"),
            (r"textures\creatures\securitron\body.dds", "robot"),
            (r"textures\armor\powerarmor\t45d.dds", "armourmetal"),
            (r"textures\interface\chrome.dds", "default"),
            (r"textures/clutter/junk/tincan01.dds", "metal"),
            (r"textures\clutter\junk\painting01.dds", "clutter"),
        ] {
            assert_eq!(class(path, &plain()), want, "{path}");
        }
    }

    #[test]
    fn a_broad_match_yields_to_the_shape_itself() {
        let wall = r"textures\architecture\strip\wall01.dds";
        assert_eq!(class(wall, &plain()), "building");
        assert_eq!(class(wall, &Signals { name: "SteelDoor:0", ..plain() }), "metal");
        assert_eq!(class(wall, &Signals { env: Some((1.0, true)), ..plain() }), "envmetal");
        assert_eq!(class(wall, &Signals { env: Some((0.4, false)), ..plain() }), "paintedmetal");
        assert_eq!(class(wall, &Signals { window: true, ..plain() }), "glass");
        assert_eq!(class(wall, &Signals { specular: false, ..plain() }), "matte");
        assert_eq!(class(wall, &Signals { material: Some((10.0, 0.1)), ..plain() }), "matte");
        assert_eq!(class(wall, &Signals { material: Some((80.0, 0.5)), ..plain() }), "glossy");
        assert_eq!(class(r"textures\armor\ranger\a.dds", &Signals { material: Some((30.0, 0.5)), ..plain() }), "leather");
        // A final folder is never changed, a specific one only by glass.
        assert_eq!(class(r"textures\weapons\a.dds", &Signals { window: true, ..plain() }), "gun");
        assert_eq!(class(r"textures\armor\powerarmor\a.dds", &Signals { env: Some((1.0, true)), ..plain() }), "armourmetal");
    }

    #[test]
    fn a_bad_line_is_reported_and_the_rest_kept() {
        let (t, errors) = Table::parse("class a metal=full rough=0.2-0.4\nkeyword x nope\nfolder textures\\q a\nclass b metal=maybe\nkeyword y a not=yy # note\n");
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert!(errors[0].starts_with("line 2: unknown class nope") && errors[1].starts_with("line 4: metal must be"));
        assert_eq!(t.resolve("q/z.dds", &plain()).name, "a");
        assert_eq!(t.resolve("p/y.dds", &plain()).name, "a");
        assert_eq!(t.resolve("p/yy.dds", &plain()).name, "default");
    }

    #[test]
    fn user_table_handles_windows_text_and_invalid_overrides() {
        let mut warnings = Vec::new();
        let (t, src) = load_table(Some("\u{feff}class test metal=full\r\nkeyword abc test\r\n"), &mut warnings);
        assert!(warnings.is_empty());
        assert_eq!(src, USER_TABLE);
        assert_eq!(t.resolve("abc.dds", &plain()).metal, Metal::Full);
        for input in ["", "class bad strength=NaN", "# incomplete\nkeyword gun who"] {
            warnings.clear();
            let (t, src) = load_table(Some(input), &mut warnings);
            assert_eq!(src, "built in");
            assert!(!warnings.is_empty());
            assert_eq!(t.resolve("weapons/abc.dds", &plain()).name, "gun");
        }
    }

    /// The number survives the trip through an `f32` uniform.
    #[test]
    fn every_class_packs_into_a_whole_number_a_float_holds() {
        for c in &table().classes {
            for mask in [Mask::NormalAlpha, Mask::Missing, Mask::NoHighlight] {
                let p = pack(c, mask);
                assert!(p > 0.0 && p < (1u32 << 24) as f32 && p.fract() == 0.0, "{}: {p}", c.name);
                let u = p as u32;
                assert_eq!(u & 3, mask as u32);
                let (lo, hi) = ((u >> 2 & 63) as f32 / 63.0, (u >> 8 & 63) as f32 / 63.0);
                match c.rough {
                    Some((a, b)) => assert!((lo - a).abs() < 0.0081 && (hi - b).abs() < 0.0081 && lo <= hi, "{}", c.name),
                    None => assert!(lo > hi, "{}", c.name),
                }
                match (c.metal, u >> 14 & 31) {
                    (Metal::Off, m) => assert_eq!(m, 0, "{}", c.name),
                    (Metal::Full, m) => assert_eq!(m, 31, "{}", c.name),
                    (Metal::Guess, m) => assert!((m as f32 / 30.0 - c.strength).abs() < 0.0168, "{}", c.name),
                }
                assert_eq!(u >> 19 & 1 != 0, c.replace, "{}", c.name);
                assert!(((u >> 20) as f32 / 10.0 - c.reflections.min(1.5)).abs() < 0.051, "{}", c.name);
            }
        }
    }

    /// The range covers everything, so the shader's `mix(0, 1, 1 - mask)` is 1 - gloss.
    #[test]
    fn the_ground_is_as_rough_as_its_mask_is_dark() {
        for gloss in [false, true] {
            let u = land_rule(gloss) as u32;
            assert_eq!((u & 3, u >> 2 & 63, u >> 8 & 63, u >> 14 & 31, u >> 19 & 1), (if gloss { 0 } else { 2 }, 0, 63, 0, 1));
        }
    }

    #[test]
    fn a_swapped_texture_takes_its_own_class_and_keeps_the_mask() {
        let wood = rule(r"textures\architecture\woodplank.dds", &plain(), Mask::Missing);
        let brick = rule(r"textures\architecture\brickwall.dds", &plain(), Mask::Missing);
        assert!(wood != brick);
        assert_eq!(retextured(wood, r"textures\architecture\brickwall.dds", true), brick);
    }

    #[test]
    fn the_map_is_looked_for_where_vegas_shaders_looks() {
        assert_eq!(map_paths(r"textures\weapons\1stperson_gun_d.dds"), [
            r"textures\weapons\1stperson_gun_d_rmaos.dds",
            r"textures\weapons\1stperson_gun_rmaos.dds",
            r"textures\weapons\gun_d_rmaos.dds",
            r"textures\weapons\gun_rmaos.dds",
            r"textures\pbr\weapons\1stperson_gun_d_rmaos.dds",
            r"textures\pbr\weapons\1stperson_gun_rmaos.dds",
            r"textures\pbr\weapons\gun_d_rmaos.dds",
            r"textures\pbr\weapons\gun_rmaos.dds",
        ]);
        assert_eq!(map_paths("Data/Textures/Walls/Brick.DDS"), [r"textures\walls\brick_rmaos.dds", r"textures\pbr\walls\brick_rmaos.dds"]);
        assert!(map_paths(r"textures\walls\brick.tga").is_empty() && map_paths(r"textures\.dds").is_empty());
    }

    #[test]
    fn a_mapped_class_keeps_its_values_and_gives_the_mask_back() {
        for mask in [Mask::NormalAlpha, Mask::Missing, Mask::NoHighlight] {
            for path in [r"textures\weapons\a.dds", r"textures\landscape\rocks\a.dds"] {
                let plain = rule(path, &Signals { specular: mask != Mask::NoHighlight, ..Default::default() }, mask);
                let with = with_map(plain, r"textures\walls\brick.dds");
                assert!(mapped(with) && !mapped(plain) && with < (1u32 << 24) as f32);
                let values = !(3u32 | REPLACE_BIT);
                assert_eq!(with as u32 & values, plain as u32 & values);
                assert_eq!(retextured(with, path, mask == Mask::NormalAlpha), plain, "{path} {mask:?}");
            }
        }
    }

    #[test]
    fn polished_things_are_told_by_a_piece_of_their_name() {
        let words = "nv_ultralux_centertiles:0.1, ul_marbleblack:0.12, broken";
        assert_eq!(told_roughness(words, "nv_ultralux_centertiles01.dds"), Some(0.1));
        assert_eq!((told_roughness(words, "brick.dds"), told_roughness("", "brick.dds")), (None, None));
        assert_eq!(polished(r"textures\x\ul_marbleblack.dds"), None, "without the reflections nothing changes");
        // No class's own range is taken for such a word, one of a single roughness neither.
        let range = |bits: u32| (bits >> 2 & 63, bits >> 8 & 63);
        for class in &table().classes {
            for mask in [Mask::NormalAlpha, Mask::Missing, Mask::NoHighlight] {
                let (lo, hi) = range(pack(class, mask) as u32);
                assert!(lo <= hi || (lo, hi) == (63, 0), "{}: {lo} {hi}", class.name);
            }
        }
        assert_eq!((range(told(0, 0.1)), range(told(0xffffff, 0.0)), range(told(0, 1.0))), ((63, 6), (63, 1), (63, 62)));
    }
}
