//! Mods that ask for the 4 GB patch find it in place: GetIsLAA answers 2, "both tests
//! successful" (0 the executable is not large address aware, 1 it is but the test
//! allocation failed) [documented: GetIsLAA; docs/spec-notes/ext-version.md §5].
use crate::common::*;
use fnv_esm::{LoadOrder, Plugin, Schema};
use fnv_game::{
    game::{Game, GameConfig, RunCtx},
    trace::EventKind,
    GameData,
};
use fnv_script::FunctionTable;
use fnv_sim::{FormStore, RefTable, World};

/// The boxes a script shows when run.
fn boxes(source: &str) -> Vec<String> {
    let bytes = [tes4(), top(b"MISC", &[])].concat();
    let plugins = vec![Plugin::parse(&bytes, "LargeAddressTest.esm".into()).unwrap()];
    let order = LoadOrder::new(&plugins).unwrap();
    let schemas = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    let schema = Schema::load_dir(schemas.join("fnv")).unwrap();
    let path = schemas.join("script/functions.json");
    let catalogue = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let forms = FormStore::build(&order, &schema);
    let refs = RefTable::build(&order, &schema);
    let data = GameData::build(&order, &schema, FunctionTable::load(&path).unwrap(), &catalogue, &refs);
    let world = World::new(&forms, &refs, Default::default());
    let mut g = Game::new(&data, world, GameConfig { strict: true, ..Default::default() });
    g.run_source(source, RunCtx::default()).expect("compiles");
    g.events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::MessageShown { text, .. } => text.clone(),
            _ => None,
        })
        .collect()
}

#[test]
fn a_mod_asking_for_the_4gb_patch_shows_no_warning() {
    // The ways to ask: is it there at all (as TTW does), is it there and working.
    for check in ["GetIsLAA == 0", "GetIsLAA < 1", "GetIsLAA < 2", "GetIsLAA == 1", "GetIsLAA != 2", "eval !(GetIsLAA)"] {
        let shown = boxes(&format!("if {check}\nMessageBoxEx \"No 4GB patch\"\nendif"));
        assert_eq!(shown, [""; 0], "if {check}");
    }
    // The box is seen when a check does fail, so the ones above prove something.
    assert_eq!(boxes("if GetIsLAA == 2\nMessageBoxEx \"Patched\"\nendif"), ["Patched"]);
}
