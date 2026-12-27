//! The forms a script reads out of a record are the load order's, also when the record's last
//! plugin counts its masters otherwise than the plugin that made the forms (a patch that leaves
//! out a master in between). The shape of Desert Natural Weathers under a patch of it: the
//! climate lists every region's weathers behind a global each, and the mod's script closes them
//! all and opens those of the worldspace it is in, reading the globals from the climate.
use crate::common::*;
use fnv_esm::{LoadOrder, Plugin, Schema};
use fnv_game::game::{Game, GameConfig, RunCtx};
use fnv_game::GameData;
use fnv_script::{vm::XVal, FunctionTable};
use fnv_sim::{FormId, FormStore, RefTable, SimConfig, World};

/// In the mod's own numbering (two masters: 0x02) and the patch's (one before it: 0x01).
const CLIMATE: u32 = 0x800;
const HERE: (u32, u32) = (0x801, 0x811);
const ELSEWHERE: (u32, u32) = (0x802, 0x812);

fn plugin(masters: &[&str], groups: &[Vec<u8>]) -> Vec<u8> {
    let hedr = [1.34f32.to_le_bytes(), 0i32.to_le_bytes(), 0x800u32.to_le_bytes()].concat();
    let mut subs = vec![sub(b"HEDR", hedr)];
    for m in masters {
        subs.extend([sub(b"MAST", z(m)), sub(b"DATA", vec![0; 8])]);
    }
    [record(b"TES4", 1, 0, &subs), groups.concat()].concat()
}

fn climate(own: u32, chance: u32) -> Vec<u8> {
    let list = [HERE, ELSEWHERE].iter().flat_map(|&(w, g)| u32s(&[own | w, chance, own | g])).collect();
    // The last entry has no global: no form is no form in every numbering.
    let list = [list, u32s(&[own | HERE.0, 5, 0])].concat();
    top(b"CLMT", &record(b"CLMT", 0, own | CLIMATE, &[sub(b"EDID", z("MixedClimate")), sub(b"WLST", list)]))
}

#[test]
fn a_patched_climate_gives_the_load_orders_forms() {
    let own = 0x0200_0000;
    let named = |sig: &[u8; 4], id: u32, name: &str, more: Vec<fnv_esm::raw::Subrecord>| record(sig, 0, own | id, &[vec![sub(b"EDID", z(name))], more].concat());
    let global = |id, name: &str| named(b"GLOB", id, name, vec![sub(b"FNAM", vec![b'f']), sub(b"FLTV", 1f32.to_le_bytes().to_vec())]);
    let the_mod = plugin(
        &["Base.esm", "Extra.esm"],
        &[
            top(b"GLOB", &[global(HERE.1, "WeatherHere"), global(ELSEWHERE.1, "WeatherElsewhere")].concat()),
            top(b"WTHR", &[named(b"WTHR", HERE.0, "SkyHere", vec![]), named(b"WTHR", ELSEWHERE.0, "SkyElsewhere", vec![])].concat()),
            climate(own, 50),
        ],
    );
    // The patch does not need Extra.esm: the mod is its second master.
    let patch = plugin(&["Base.esm", "Weathers.esp"], &[climate(0x0100_0000, 60)]);
    let plugins = [
        Plugin::parse(&plugin(&[], &[]), "Base.esm".into()).unwrap(),
        Plugin::parse(&plugin(&["Base.esm"], &[]), "Extra.esm".into()).unwrap(),
        Plugin::parse(&the_mod, "Weathers.esp".into()).unwrap(),
        Plugin::parse(&patch, "Patch.esp".into()).unwrap(),
    ];
    let lo = LoadOrder::new(&plugins).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    let schema = Schema::load_dir(root.join("fnv")).unwrap();
    let path = root.join("script/functions.json");
    let catalogue = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let forms = FormStore::build(&lo, &schema);
    let refs = RefTable::build(&lo, &schema);
    let data = GameData::build(&lo, &schema, FunctionTable::load(&path).unwrap(), &catalogue, &refs);
    let mut g = Game::new(&data, World::new(&forms, &refs, SimConfig::default()), GameConfig::default());

    let mut read = |body: &str| match g.run_query(&format!("Begin Function {{ }}\n{body}\nEnd\n"), RunCtx::default()).unwrap() {
        XVal::Ref(r) => r,
        XVal::Num(x) => x as u32,
        v => panic!("{body}: {v:?}"),
    };
    assert_eq!(read("SetFunctionValue (GetClimateNthWeatherChance MixedClimate 0)"), 60, "the patch's record");
    assert_eq!(read("SetFunctionValue (GetClimateNthWeatherType MixedClimate 1)"), own | ELSEWHERE.0);
    assert_eq!(read("SetFunctionValue (GetClimateNthWeatherGlobal MixedClimate 1)"), own | ELSEWHERE.1);
    assert_eq!(read("SetFunctionValue (GetClimateNthWeatherGlobal MixedClimate 2)"), 0);
    for i in 0..2 {
        read(&format!("SetGlobalVariable (GetClimateNthWeatherGlobal MixedClimate {i}) 0"));
    }
    read("set WeatherHere to 1");
    assert_eq!(g.world.global(FormId(own | HERE.1)).unwrap(), 1.0);
    assert_eq!(g.world.global(FormId(own | ELSEWHERE.1)).unwrap(), 0.0, "the other region's weather is off");
}
