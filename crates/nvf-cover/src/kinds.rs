//! What a placed object is as cover: from the material and the shape of its collision, and
//! the words of its model's path. No list of objects: a mod's fence, or the Capital
//! Wasteland's, breaks as the game's own does, by what it is made of [design].
//!
//! The limits, the model lists and what never breaks are the mod's settings and README
//! [documented]; the thresholds that tell a sheet from a lump are ours [design].

use crate::geom::{dot, Soup, V3};
use crate::settings::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stuff {
    Wood,
    SheetMetal,
    /// Wire: rounds pass it as they always did.
    ChainLink,
    Concrete,
    Rock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// Flat and thin: opened right through, and its cut-off parts fall.
    Panel,
    /// Hollow, with flat-ish sides: each side opens on its own.
    Shell,
    /// Put together out of sheets and boards ([`crate::built`]), each with its own health.
    Built,
    /// Solid: it loses chunks and keeps its core.
    Lump,
}

/// The kinds the toughness settings name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Barricade,
    Wood,
    SheetMetal,
    /// A sheet-metal shack: its deck is the ground its parts stand on.
    Shack,
    /// Shelves and ramps.
    Shelf,
    Rv,
    Car,
    Barrel,
    Crate,
    ChainLink,
    Concrete,
    Rock,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Make {
    pub kind: Kind,
    pub stuff: Stuff,
    pub form: Form,
    pub tough: f32,
}

/// Havok material codes [documented: nif.xml, Fallout3HavokMaterial]; 32 and 64 more are the
/// same stuff as a platform and as stairs.
mod code {
    pub const STONE: u32 = 0;
    pub const CLOTH: u32 = 1;
    pub const DIRT: u32 = 2;
    pub const METAL: u32 = 5;
    pub const WOOD: u32 = 9;
    pub const HEAVY_STONE: u32 = 10;
    pub const HEAVY_WOOD: u32 = 12;
    pub const CHAIN: u32 = 13;
    pub const HOLLOW_METAL: u32 = 16;
    pub const SHEET_METAL: u32 = 17;
    pub const BROKEN_CONCRETE: u32 = 19;
    pub const VEHICLE_BODY: u32 = 20;
    pub const VEHICLE_PART_SOLID: u32 = 21;
    pub const VEHICLE_PART_HOLLOW: u32 = 22;
    pub const BARREL: u32 = 23;
}

/// Words of a model's path that keep it whole: "Containers, beds, doors and trees never
/// break", "doors, the ground and cliffs never break" [documented: README]; the rest are
/// things that are not cover, or that something else stands on or in [design].
const NEVER: &[&str] = &[
    "tree", "bush", "shrub", "plant", "cactus", "yucca", "joshua", "mesquite", "grass", "cliff", "canyon", "mountain", "landscape\\terrain", "bed0", "bedroll", "mattress", "gate", "elevator", "ladder", "stair", "bridge", "\\roads\\", "roadkit", "overpass", "highway",
    "monorail", "railroad", "traintrack", "skeleton", "corpse", "gore", "fxambient", "effects\\", "water\\", "marker", "terminal",
];

fn any(path: &str, words: &[String]) -> bool {
    words.iter().any(|w| path.contains(w.as_str()))
}

/// The material most of a mesh's surface has, its code under 32.
fn main_material(soup: &Soup) -> u32 {
    let mut by = [0.0f32; 32];
    for (t, &m) in soup.tris.iter().zip(&soup.tags) {
        let [a, b, c] = t.map(|i| soup.pos(i));
        let g = crate::geom::cross(crate::geom::sub(b, a), crate::geom::sub(c, a));
        by[(m % 32) as usize] += dot(g, g).sqrt();
    }
    (0..32).max_by(|&a, &b| by[a].total_cmp(&by[b])).unwrap_or(0) as u32
}

pub(crate) fn wooden(m: u32) -> bool {
    matches!(m % 32, code::WOOD | code::HEAVY_WOOD)
}

pub(crate) fn metal(m: u32) -> bool {
    matches!(m % 32, code::METAL | code::HOLLOW_METAL | code::SHEET_METAL | code::BARREL | code::VEHICLE_BODY | code::VEHICLE_PART_SOLID | code::VEHICLE_PART_HOLLOW)
}

/// How long a mesh is in its own units, as [`crate::cover::best_size`] has it.
fn own_long(soup: &Soup) -> f32 {
    crate::cover::best_size(soup, 1.0).map_or(1.0, |s| s[0])
}

/// What an object is, or why it never breaks. `path`: its model's archive path in lower
/// case; `size`: the extents of its collision in the world, in its best frame, the longest
/// first ([`crate::cover::best_size`]).
pub fn make_of(path: &str, soup: &Soup, size: V3, s: &Settings) -> Result<Make, &'static str> {
    let [long, mid, thin] = size;
    let make = |kind: Kind, stuff: Stuff, form: Form| {
        let t = match kind {
            Kind::Barricade => s.tough_barricades,
            Kind::Wood => s.tough_wood,
            Kind::SheetMetal => s.tough_sheet_metal,
            Kind::Shack | Kind::Shelf => s.tough_shacks,
            Kind::Rv => s.tough_rvs,
            Kind::Car => s.tough_cars,
            Kind::Barrel => s.tough_barrels,
            Kind::Crate => s.tough_crates,
            Kind::ChainLink => s.tough_chain_link,
            Kind::Concrete => s.tough_concrete,
            Kind::Rock => s.tough_rocks,
        };
        Ok(Make { kind, stuff, form, tough: (t * s.tough_all).clamp(0.05, 1000.0) })
    };
    // The lists first: they name things by their models.
    if any(path, &s.plank_models) {
        if !s.planks {
            return Err("switched off: [Planks] bPlanks");
        }
        // By its boards, where its collision has them apart; else as one wall.
        let boards = crate::built::slabs(soup, size[0] / own_long(soup).max(1e-3)).len();
        return make(Kind::Barricade, Stuff::Wood, if boards >= 3 { Form::Built } else { Form::Panel });
    }
    let shack = |kind: Kind| {
        let stuff = if wooden(main_material(soup)) { Stuff::Wood } else { Stuff::SheetMetal };
        if s.shacks { make(kind, stuff, Form::Built) } else { Err("switched off: [Shacks] bShacks") }
    };
    if any(path, &s.shack_models) {
        return shack(Kind::Shack);
    }
    if any(path, &s.chain_link_models) {
        return if s.small { make(Kind::ChainLink, Stuff::ChainLink, Form::Panel) } else { Err("switched off: [Small] bSmall") };
    }
    let boxes = |on: bool, kind: Kind, stuff: Stuff| if on { make(kind, stuff, Form::Shell) } else { Err("switched off: crates and barrels") };
    if any(path, &s.wood_box_models) {
        return boxes(s.small, Kind::Crate, Stuff::Wood);
    }
    if any(path, &s.metal_box_models) {
        return boxes(s.small, Kind::Crate, Stuff::SheetMetal);
    }
    if any(path, &s.wood_barrel_models) {
        return boxes(s.small, Kind::Barrel, Stuff::Wood);
    }
    if any(path, &s.metal_barrel_models) {
        return boxes(s.small, Kind::Barrel, Stuff::SheetMetal);
    }
    if any(path, &s.shelf_models) || any(path, &s.wood_shelf_models) || any(path, &s.ramp_models) {
        return shack(Kind::Shelf);
    }
    let rv = any(path, &s.rv_models);
    // (A street sign is no tree.)
    let words = path.replace("street", "");
    if !rv && NEVER.iter().any(|w| words.contains(w)) {
        return Err("never breaks (its model's name)");
    }
    // "a static on a real door's model … never breaks" [documented: settings file]; by its
    // name here [design].
    if s.fake_doors && !rv && words.contains("door") {
        return Err("a door never breaks: [Rules] bFakeDoors");
    }
    let m = main_material(soup);
    let vehicle = rv || path.contains("vehicle") || matches!(m, code::VEHICLE_BODY | code::VEHICLE_PART_SOLID | code::VEHICLE_PART_HOLLOW);
    if vehicle && thin > 24.0 {
        if !(if rv { s.rv_panels } else { s.vehicles && s.vehicle_sheets }) {
            return Err("switched off: vehicles");
        }
        if long > s.vehicle_sheet_max {
            return Err("too big for a vehicle");
        }
        return make(if rv { Kind::Rv } else { Kind::Car }, Stuff::SheetMetal, Form::Shell);
    }
    if rv {
        // A boxcar's or a junk wall: flat, and still panel by panel.
        return if s.rv_panels { make(Kind::Rv, Stuff::SheetMetal, Form::Built) } else { Err("switched off: vehicles") };
    }
    let crate_like = path.contains("crate") && !path.contains("container");
    let flat = thin <= 40.0 && thin <= mid * 0.6;
    let post = mid <= 40.0 && long >= mid * 2.5;
    let sheet_word = ["sign", "billboard", "fence", "sheet", "scrap", "junk", "corrugat", "barricade", "roadblock", "target"].iter().any(|w| path.contains(w));
    match m {
        code::WOOD | code::HEAVY_WOOD => {
            if crate_like && !flat {
                return if s.crates && long <= s.lump_max { make(Kind::Crate, Stuff::Wood, Form::Shell) } else { Err("a crate too big, or crates switched off") };
            }
            if flat || post {
                if post && !s.posts {
                    return Err("switched off: [Rules] bPosts");
                }
                if long > s.panel_max || mid > s.panel_across {
                    return Err("too big for a wall");
                }
                return make(Kind::Wood, Stuff::Wood, Form::Panel);
            }
            if long > s.lump_max || !s.wood_lumps {
                return Err("too big for solid wood, or solid wood switched off");
            }
            make(Kind::Wood, Stuff::Wood, Form::Lump)
        }
        code::SHEET_METAL | code::HOLLOW_METAL | code::METAL | code::BARREL => {
            if m == code::METAL && !sheet_word {
                return Err("solid metal");
            }
            if crate_like && !flat {
                return if s.crates && long <= s.lump_max { make(Kind::Crate, Stuff::SheetMetal, Form::Shell) } else { Err("a crate too big, or crates switched off") };
            }
            if long > s.sheet_max || mid > s.sheet_across {
                return Err("too big for sheet metal");
            }
            if flat || (post && sheet_word) {
                return make(Kind::SheetMetal, Stuff::SheetMetal, Form::Panel);
            }
            if s.sheet_shells && sheet_word {
                return make(Kind::SheetMetal, Stuff::SheetMetal, Form::Shell);
            }
            Err("solid or deep metal")
        }
        code::CHAIN => make(Kind::ChainLink, Stuff::ChainLink, Form::Panel),
        code::STONE | code::HEAVY_STONE | code::BROKEN_CONCRETE | code::DIRT | code::CLOTH => {
            let rock = ["rock", "boulder"].iter().any(|w| path.contains(w)) && !path.contains("concrete");
            if rock {
                return if long <= s.rock_max { make(Kind::Rock, Stuff::Rock, Form::Lump) } else { Err("too big for a rock") };
            }
            if matches!(m, code::DIRT | code::CLOTH) && !path.contains("sandbag") {
                return Err("earth or cloth");
            }
            let wall = thin <= 40.0 && long <= s.panel_max && mid <= s.panel_across;
            if wall || long <= s.lump_max {
                make(Kind::Concrete, Stuff::Concrete, Form::Lump)
            } else {
                Err("too big for concrete cover")
            }
        }
        _ => Err("nothing that breaks"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::box_mesh;

    fn of(path: &str, half: V3, material: u32) -> Result<Make, &'static str> {
        let (v, t) = box_mesh(half);
        let soup = Soup::positions(&v, &t, vec![material; t.len()]);
        let mut size = half.map(|h| h * 2.0);
        size.sort_by(|a, b| b.total_cmp(a));
        make_of(path, &soup, size, &Settings::default())
    }

    fn kind(r: Result<Make, &'static str>) -> Option<(Kind, Form)> {
        r.ok().map(|m| (m.kind, m.form))
    }

    #[test]
    fn by_material_and_shape_whatever_mod_it_is_from() {
        assert_eq!(kind(of("meshes\\amod\\palings.nif", [80.0, 4.0, 60.0], 9)), Some((Kind::Wood, Form::Panel)));
        assert_eq!(kind(of("meshes\\amod\\pole.nif", [6.0, 6.0, 120.0], 9 + 32)), Some((Kind::Wood, Form::Panel)));
        assert_eq!(kind(of("meshes\\amod\\spool.nif", [40.0, 40.0, 40.0], 12)), Some((Kind::Wood, Form::Lump)));
        assert_eq!(kind(of("meshes\\amod\\thing.nif", [100.0, 3.0, 90.0], 17)), Some((Kind::SheetMetal, Form::Panel)));
        assert_eq!(kind(of("meshes\\amod\\jersey.nif", [140.0, 25.0, 30.0], 10)), Some((Kind::Concrete, Form::Lump)));
        assert_eq!(kind(of("meshes\\landscape\\rocks\\rock03.nif", [500.0, 400.0, 200.0], 0)), Some((Kind::Rock, Form::Lump)));
        assert_eq!(kind(of("meshes\\vehicles\\car02.nif", [160.0, 70.0, 50.0], 20)), Some((Kind::Car, Form::Shell)));
        assert_eq!(kind(of("meshes\\clutter\\woodcrate.nif", [30.0, 30.0, 30.0], 9)), Some((Kind::Crate, Form::Shell)));
    }

    #[test]
    fn houses_trees_and_doors_stay() {
        for (path, half, m) in [
            ("meshes\\architecture\\house.nif", [400.0, 300.0, 200.0], 9),
            ("meshes\\landscape\\trees\\deadtree01.nif", [20.0, 20.0, 200.0], 9),
            ("meshes\\architecture\\olddoor01.nif", [50.0, 4.0, 90.0], 9),
            ("meshes\\amod\\safe.nif", [30.0, 30.0, 40.0], 11),
            ("meshes\\landscape\\rocks\\canyonwall.nif", [500.0, 400.0, 200.0], 0),
        ] {
            assert!(of(path, half, m).is_err(), "{path}");
        }
        // The barricade nailed over a door is named by the list, not kept by its name.
        assert_eq!(kind(of("meshes\\x\\doorbarricade.nif", [60.0, 6.0, 90.0], 9)), Some((Kind::Barricade, Form::Panel)));
    }

    #[test]
    fn shacks_shelves_and_barricades_go_by_their_parts() {
        assert_eq!(kind(of("meshes\\x\\woodshackpile02.nif", [300.0, 200.0, 100.0], 17)), Some((Kind::Shack, Form::Built)));
        assert_eq!(kind(of("meshes\\x\\metalshelving01.nif", [60.0, 20.0, 70.0], 17)), Some((Kind::Shelf, Form::Built)));
        assert_eq!(of("meshes\\x\\shelveswooden01.nif", [60.0, 20.0, 70.0], 9).unwrap().stuff, Stuff::Wood);
        assert_eq!(kind(of("meshes\\x\\junkwall01.nif", [160.0, 8.0, 70.0], 17)), Some((Kind::Rv, Form::Built)));
        let soup = crate::built::tests::boxes(&[([0.0, 0.0, 20.0], [80.0, 2.0, 9.0], 0.0, 9), ([0.0, 0.0, 45.0], [80.0, 2.0, 9.0], 4.0, 9), ([0.0, 0.0, 70.0], [80.0, 2.0, 9.0], 0.0, 9)]);
        let size = crate::cover::best_size(&soup, 1.0).unwrap();
        assert_eq!(make_of("doorbarricade.nif", &soup, size, &Settings::default()).unwrap().form, Form::Built);
        let off = Settings { shacks: false, ..Settings::default() };
        assert!(make_of("woodshackpile.nif", &soup, size, &off).is_err());
    }

    #[test]
    fn a_street_sign_is_no_tree_and_a_roadblock_no_road() {
        assert_eq!(kind(of("meshes\\clutter\\streetsign01.nif", [20.0, 1.0, 70.0], 17)), Some((Kind::SheetMetal, Form::Panel)));
        assert_eq!(kind(of("meshes\\clutter\\roadblock01.nif", [60.0, 5.0, 30.0], 9)), Some((Kind::Wood, Form::Panel)));
    }

    #[test]
    fn switches_and_toughness_are_kept() {
        let (v, t) = box_mesh([80.0, 4.0, 60.0]);
        let soup = Soup::positions(&v, &t, vec![9; t.len()]);
        let s = Settings { tough_all: 2.0, tough_wood: 3.0, panel_max: 159.0, ..Settings::default() };
        assert_eq!(make_of("a.nif", &soup, [160.0, 120.0, 8.0], &s), Err("too big for a wall"));
        let s = Settings { panel_max: 560.0, ..s };
        assert_eq!(make_of("a.nif", &soup, [160.0, 120.0, 8.0], &s).unwrap().tough, 6.0);
    }
}
