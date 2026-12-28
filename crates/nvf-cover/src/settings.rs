//! The mod's settings file (`NVSE\Plugins\NVDestruction.ini`), read as the player has it.
//!
//! Names, defaults and meanings [documented: the file's own keys and comments, version
//! 2.1.0]. The keys of parts that are not built yet are listed in [`NOT_YET`], so that the
//! log can name the ones a player changed.

use std::collections::HashMap;

/// The keys read: `section`, `key`, field.
macro_rules! settings {
    ($($(#[$doc:meta])* $field:ident: $t:ty = $default:expr, $section:literal $key:literal;)*) => {
        /// The settings that do something here, at the mod's defaults.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Settings { $($(#[$doc])* pub $field: $t,)* }
        impl Default for Settings {
            fn default() -> Self { Settings { $($field: $default,)* } }
        }
        impl Settings {
            fn set(&mut self, section: &str, key: &str, value: &str) -> bool {
                $(if section.eq_ignore_ascii_case($section) && key.eq_ignore_ascii_case($key) {
                    if let Some(v) = Value::read(value) { self.$field = v; }
                    return true;
                })*
                false
            }
        }
    };
}

trait Value: Sized {
    fn read(s: &str) -> Option<Self>;
}
impl Value for bool {
    fn read(s: &str) -> Option<bool> {
        match s.to_ascii_lowercase().as_str() {
            "true" => Some(true),
            "false" => Some(false),
            s => s.parse::<f32>().ok().map(|v| v != 0.0),
        }
    }
}
impl Value for f32 {
    /// "0.5 or 0,5 alike" [documented: the file's Toughness comment].
    fn read(s: &str) -> Option<f32> {
        s.replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite())
    }
}
impl Value for usize {
    fn read(s: &str) -> Option<usize> {
        s.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0).map(|v| v as usize)
    }
}
impl Value for Vec<String> {
    fn read(s: &str) -> Option<Vec<String>> {
        Some(s.split(',').map(|p| p.trim().to_ascii_lowercase().replace('/', "\\")).filter(|p| !p.is_empty()).collect())
    }
}

/// A form ID, written in hexadecimal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record(pub u32);

impl Value for Record {
    fn read(s: &str) -> Option<Record> {
        u32::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X"), 16).ok().map(Record)
    }
}

fn list(s: &str) -> Vec<String> {
    Value::read(s).unwrap_or_default()
}

settings! {
    enabled: bool = true, "General" "bEnabled";

    tough_all: f32 = 1.0, "Toughness" "fAll";
    tough_rvs: f32 = 1.0, "Toughness" "fRVs";
    tough_shacks: f32 = 1.0, "Toughness" "fShacks";
    tough_barricades: f32 = 1.0, "Toughness" "fBarricades";
    tough_wood: f32 = 1.0, "Toughness" "fWood";
    tough_sheet_metal: f32 = 1.0, "Toughness" "fSheetMetal";
    tough_barrels: f32 = 1.0, "Toughness" "fBarrels";
    tough_crates: f32 = 1.0, "Toughness" "fCrates";
    tough_chain_link: f32 = 1.0, "Toughness" "fChainLink";
    tough_cars: f32 = 1.0, "Toughness" "fCars";
    tough_concrete: f32 = 1.0, "Toughness" "fConcrete";
    tough_rocks: f32 = 1.0, "Toughness" "fRocks";

    /// A round that goes through a wall keeps flying.
    rounds_go_on: bool = true, "Rules" "bRoundsGoOn";
    /// A wall with this share of itself gone is wrecked.
    wrecked: f32 = 0.6, "Rules" "fWrecked";
    /// An opening in a vehicle opens its collision too.
    vehicle_openings: bool = true, "Rules" "bVehicleOpenings";
    vehicle_wipe: bool = true, "Rules" "bVehicleWipe";
    wipe_open: f32 = 0.6, "Rules" "fWipeOpen";
    /// A vehicle is wiped out by a blast this many times over what takes a panel, on this
    /// share of it, and once so much of its skin is gone.
    wipe_pressure: f32 = 3.0, "Rules" "fWipePressure";
    wipe_share: f32 = 0.6, "Rules" "fWipeShare";
    wipe_skin_gone: f32 = 0.9, "Rules" "fWipeSkinGone";
    /// A swing dents metal until it falls.
    metal_dents: bool = true, "Rules" "bMetalDents";
    posts: bool = true, "Rules" "bPosts";
    wood_lumps: bool = true, "Rules" "bWoodLumps";
    wood_blast_reach: f32 = 1.5, "Rules" "fWoodBlastReach";
    /// Wood breaks everywhere within this share of an explosion's own radius.
    wood_blast_radius: f32 = 0.33, "Rules" "fWoodBlastRadius";
    /// A bullet hole splinters the wood around it out to this many times its size.
    splinter: f32 = 3.0, "Rules" "fSplinter";
    pieces: bool = true, "Rules" "bPieces";
    blast_push: bool = true, "Rules" "bBlastPush";
    melee: bool = true, "Rules" "bMelee";
    vehicles: bool = true, "Rules" "bVehicles";
    vehicle_sheets: bool = true, "Rules" "bVehicleSheets";
    crates: bool = true, "Rules" "bCrates";
    crate_break: f32 = 0.15, "Rules" "fCrateBreak";
    crate_face_break: f32 = 0.3, "Rules" "fCrateFaceBreak";
    sheet_shells: bool = true, "Rules" "bSheetShells";
    panel_max: f32 = 560.0, "Rules" "fPanelMax";
    panel_across: f32 = 350.0, "Rules" "fPanelAcross";
    lump_max: f32 = 300.0, "Rules" "fLumpMax";
    rock_max: f32 = 1400.0, "Rules" "fRockMax";
    sheet_max: f32 = 1000.0, "Rules" "fSheetMax";
    sheet_across: f32 = 600.0, "Rules" "fSheetAcross";
    vehicle_sheet_max: f32 = 1600.0, "Rules" "fVehicleSheetMax";
    /// Graffiti, posters and flat signs fall with the metal they are on.
    paint_follows: bool = true, "Rules" "bPaintFollows";
    /// A static that looks like a door never breaks.
    fake_doors: bool = true, "Rules" "bFakeDoors";

    /// The inside walls of holes.
    rims: bool = true, "Look" "bRims";
    ragged: bool = true, "Look" "bRagged";
    /// What comes down shakes the view a little.
    collapse_shake: bool = true, "Look" "bCollapseShake";

    /// A line in the log for every hit.
    hits: bool = false, "Log" "bHits";

    planks: bool = true, "Planks" "bPlanks";
    plank_models: Vec<String> = list("doorbarricade.nif"), "Planks" "sModels";
    /// A 2.6 m board's health.
    board_health: f32 = 300.0, "Planks" "fBoardHealth";
    /// A round's damage per square root of its energy (J), per pellet.
    round_damage: f32 = 0.85, "Planks" "fRoundDamage";
    melee_damage: f32 = 3.5, "Planks" "fMeleeDamage";
    /// A blast's damage: this times the charge (kg TNT) over the square of the metres.
    wood_blast_damage: f32 = 800.0, "Planks" "fBlastDamage";
    /// How fast (m/s) what is blown off leaves.
    blow_speed: f32 = 2.5, "Planks" "fBlowSpeed";
    /// A board or a sheet that fell is still wood or metal: it is holed and breaks again.
    loose: bool = true, "Planks" "bLoose";
    /// A door barricade's boards fall when no other holds them.
    plank_collapse: bool = false, "Planks" "bCollapse";
    /// A two-handed weapon of this damage goes on into so many boards beside, this near.
    follow_boards: usize = 2, "Planks" "iFollowBoards";
    follow_damage: f32 = 70.0, "Planks" "fFollowDamage";
    follow_cm: f32 = 60.0, "Planks" "fFollowCm";

    rv_panels: bool = true, "RVs" "bPanels";
    rv_models: Vec<String> = list("mobilehomeasnv,camper01,car03hulkbody,ramshacklebuscover,bushulk,car01hulkbody,carstack,nv_truck,truckarmy,trucktrailer,boxcar,junkwall"), "RVs" "sModels";
    rv_health: f32 = 300.0, "RVs" "fPanelHealth";
    rv_round_mul: f32 = 0.15, "RVs" "fRoundMul";
    rv_blast_damage: f32 = 2250.0, "RVs" "fBlastDamage";
    /// Broken metal's folded edge, in centimetres.
    edge_cm: f32 = 2.5, "RVs" "fEdgeCm";
    /// A blast this strong (kPa) on a panel leaves nothing of it.
    obliterate_kpa: f32 = 1500.0, "RVs" "fObliterateKPa";
    /// The frame comes down in sections with the rest.
    rv_frames: bool = true, "RVs" "bFrames";
    /// With this share of its metal down the rest comes down (0: never).
    rv_collapse: f32 = 0.7, "RVs" "fCollapseShare";

    shacks: bool = true, "Shacks" "bShacks";
    shack_models: Vec<String> = list("woodshackpile"), "Shacks" "sModels";
    ramp_models: Vec<String> = list("metalplank0,metalgroup0"), "Shacks" "sRamps";
    shelf_models: Vec<String> = list("metalshelving"), "Shacks" "sShelves";
    wood_shelf_models: Vec<String> = list("shelveswooden"), "Shacks" "sWoodShelves";
    sheet_health: f32 = 100.0, "Shacks" "fSheetHealth";
    shack_board_health: f32 = 110.0, "Shacks" "fBoardHealth";
    shack_edge_cm: f32 = 1.2, "Shacks" "fEdgeCm";
    shack_collapse: f32 = 0.4, "Shacks" "fCollapseShare";
    /// The deck: wood lying flat within so much of the shack's lowest.
    ground_cm: f32 = 25.0, "Shacks" "fGroundCm";
    /// What rests on it falls when what held it goes.
    rest_falls: bool = true, "Shacks" "bRestFalls";
    sheet_round_mul: f32 = 0.3, "Shacks" "fSheetRoundMul";
    sheet_blast_damage: f32 = 9000.0, "Shacks" "fBlastDamage";
    max_pieces: usize = 100, "Shacks" "iMaxPieces";

    small: bool = true, "Small" "bSmall";
    wood_box_models: Vec<String> = list("milkcarton01,dlc01staticcrate,nv_cratebosgeneric,nv_watercrate,dlcanchmilitartycrate"), "Small" "sWoodBoxes";
    metal_box_models: Vec<String> = list("dlcanch\\clutter\\crate\\nvmilitarycrate"), "Small" "sMetalBoxes";
    wood_barrel_models: Vec<String> = list("nvwoodbarrel"), "Small" "sWoodBarrels";
    metal_barrel_models: Vec<String> = list("clutter\\barrel0,barrelpile,anchbarrel,dlc03barrel,festusbarrel"), "Small" "sMetalBarrels";
    chain_link_models: Vec<String> = list("clutter\\clfence\\"), "Small" "sChainLink";
    /// The health of a crate's slat (a milk crate's; a bigger one's more), a wooden barrel's
    /// stave, a strip of a metal barrel.
    slat_health: f32 = 30.0, "Small" "fSlatHealth";
    stave_health: f32 = 45.0, "Small" "fStaveHealth";
    drum_health: f32 = 500.0, "Small" "fDrumHealth";
    /// With this share of its weight off the rest comes apart.
    wood_share: f32 = 0.12, "Small" "fWoodShare";
    metal_share: f32 = 0.45, "Small" "fMetalShare";
    metal_round_mul: f32 = 0.05, "Small" "fMetalRoundMul";
    metal_blast: f32 = 300.0, "Small" "fMetalBlast";

    /// Deathclaws' swings break cover.
    claws: bool = true, "Creatures" "bClaws";
    /// One with no way to its target comes through what breaks.
    break_through: bool = true, "Creatures" "bBreakThrough";
    /// So do people with a weapon that breaks cover.
    people: bool = true, "Creatures" "bPeople";
    people_reach: f32 = 130.0, "Creatures" "fPeopleReach";
    claw_models: Vec<String> = list("deathclaw"), "Creatures" "sModels";
    /// The weapon a claw counts as.
    claw_weapon: Record = Record(0x4352), "Creatures" "iWeapon";
    claw_reach: f32 = 220.0, "Creatures" "fReach";
    /// Seconds no closer to its target before it swings at what is in the way.
    stall_secs: f32 = 0.7, "Creatures" "fStallSecs";
    swing_secs: f32 = 1.1, "Creatures" "fSwingSecs";
    /// It comes in from this far off at most.
    look: f32 = 2000.0, "Creatures" "fLook";
    /// Half the width and the height it needs to get through.
    body_half: f32 = 38.0, "Creatures" "fBodyHalf";
    body_tall: f32 = 156.0, "Creatures" "fBodyTall";
}

/// Keys of parts that are not built yet, as `Section.key` in lower case: what they switch
/// is missing, whatever they say.
pub const NOT_YET: [&str; 5] = [
    "rules.fvehiclemax",
    "rvs.freachcm",
    "rules.bsheetholes",
    "rvs.bowngroup",
    "rvs.bpiecesmeet",
];

impl Settings {
    /// The settings in a file's text: `key = value` lines under `[sections]`; a line that
    /// starts with `;` or `#`, and what follows a `;`, is a comment. A key that is missing
    /// or cannot be read keeps its default.
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for (section, key, value) in lines(text) {
            s.set(&section, key, value);
        }
        s.tidy();
        s
    }

    /// Into the ranges the file names ("Anything from 0.1 to 100 works" [documented: the
    /// mod's README, for the toughness]).
    fn tidy(&mut self) {
        for t in [
            &mut self.tough_all,
            &mut self.tough_rvs,
            &mut self.tough_shacks,
            &mut self.tough_barricades,
            &mut self.tough_wood,
            &mut self.tough_sheet_metal,
            &mut self.tough_barrels,
            &mut self.tough_crates,
            &mut self.tough_chain_link,
            &mut self.tough_cars,
            &mut self.tough_concrete,
            &mut self.tough_rocks,
        ] {
            *t = t.clamp(0.1, 100.0);
        }
        self.wrecked = self.wrecked.clamp(0.05, 1.0);
        self.splinter = self.splinter.clamp(1.0, 10.0);
        self.max_pieces = self.max_pieces.min(400);
        self.follow_boards = self.follow_boards.min(20);
        for t in [&mut self.stall_secs, &mut self.swing_secs] {
            *t = t.clamp(0.1, 60.0);
        }
    }
}

/// The `(section, key, value)` lines of an INI text.
pub fn lines(text: &str) -> impl Iterator<Item = (String, &str, &str)> {
    let mut section = String::new();
    text.lines().filter_map(move |line| {
        let line = line.trim_start_matches('\u{feff}').split(';').next().unwrap_or_default().trim();
        if line.starts_with('#') {
            return None;
        }
        if let Some(s) = line.strip_prefix('[').and_then(|s| s.split(']').next()) {
            section = s.trim().to_string();
            return None;
        }
        let (k, v) = line.split_once('=')?;
        Some((section.clone(), k.trim(), v.trim()))
    })
}

/// What a player set to 1 (or to something) that is not built yet, for the log.
pub fn asked_but_missing(text: &str) -> Vec<String> {
    let mut seen: HashMap<String, bool> = HashMap::new();
    for (s, k, v) in lines(text) {
        let name = format!("{}.{}", s.to_ascii_lowercase(), k.to_ascii_lowercase());
        if NOT_YET.contains(&name.as_str()) {
            seen.insert(format!("[{s}] {k}"), v != "0");
        }
    }
    let mut out: Vec<String> = seen.into_iter().filter(|(_, on)| *on).map(|(k, _)| k).collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_go_by_their_section_and_take_a_decimal_comma() {
        let s = Settings::parse("[Toughness]\nfAll=0,5 ; half\n fwood = 2\n[Planks]\nfBlastDamage=1\n[Shacks]\nfBlastDamage=2\n[RVs]\nfBlastDamage=3\n[Rules]\nbMelee=0\n#bPieces=0\n");
        assert_eq!((s.tough_all, s.tough_wood), (0.5, 2.0));
        assert_eq!((s.wood_blast_damage, s.sheet_blast_damage, s.rv_blast_damage), (1.0, 2.0, 3.0));
        assert!(!s.melee && s.pieces);
    }

    #[test]
    fn a_bad_or_missing_value_keeps_the_default() {
        assert_eq!(Settings::parse("[Rules]\nfSplinter=lots\n[General]\n"), Settings::default());
        assert_eq!(Settings::parse("[Toughness]\nfRocks=0\n").tough_rocks, 0.1);
    }

    #[test]
    fn model_lists_are_lower_case_parts_of_paths() {
        let s = Settings::parse("[Small]\nsWoodBoxes = Foo/Bar , ,baz.nif\n");
        assert_eq!(s.wood_box_models, ["foo\\bar", "baz.nif"]);
    }

    #[test]
    fn what_is_asked_for_and_missing_is_named() {
        assert_eq!(asked_but_missing("[RVs]\nbOwnGroup=1\nbPiecesMeet=0\n[Rules]\nbMelee=1\n"), ["[RVs] bOwnGroup"]);
    }
}
