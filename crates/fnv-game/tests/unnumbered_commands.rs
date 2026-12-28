//! The ratchet on the game's own commands that have no number in the catalogue and that the
//! script machine or its host answers by name [fork only].
//!
//! `data/unnumbered_commands.txt` lists them for `fnv_game::connections::name_status`, which
//! the mod scanner (docs/design/mod-scan.md) and `fnvtool`'s reports ask what is missing. The
//! extender registry (tests/extender_registry.rs) does the same for the extender's commands.
//! This runs every such name in an empty game, with several numbers of arguments, and fails
//! when a listed one is said to be not built, or one that is not listed runs.
//!
//! ```text
//! NVF_BLESS_UNNUMBERED_COMMANDS=1 cargo test --locked -p fnv-game --test unnumbered_commands
//! ```

use fnv_esm::{LoadOrder, Schema};
use fnv_game::connections::{name_status, unnumbered_commands, Status};
use fnv_game::game::{Game, GameConfig, RunCtx};
use fnv_game::trace::EventKind;
use fnv_game::GameData;
use fnv_script::FunctionTable;
use fnv_sim::{FormId, FormStore, RefTable, SimConfig, World};
use std::collections::BTreeSet;
use std::path::Path;

const HEADER: &str = "\
# The game's own commands without a number in schemas/script/functions.json that run by name, lower case.
# tests/unnumbered_commands.rs holds the list to what runs, and writes it:
#   NVF_BLESS_UNNUMBERED_COMMANDS=1 cargo test --locked -p fnv-game --test unnumbered_commands
";

/// Whether some call of `name` gets past "not built yet". A script that does not compile says
/// nothing; one that a command stops for its arguments has reached the command.
fn runs(g: &mut Game, name: &str) -> bool {
    ["", " 1", " 1 2", " 1 2 3"].iter().any(|args| {
        let from = g.events.len();
        let source = format!("Begin Function {{}}\nSetFunctionValue ({name}{args})\nEnd");
        let run = RunCtx { self_ref: Some(FormId::PLAYER_REF), ..RunCtx::default() };
        // A panic is the command's own: it took the name.
        let Ok(result) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g.run_query(&source, run))) else { return true };
        let missing = g.events[from.min(g.events.len())..].iter().any(|e| matches!(&e.kind, EventKind::Skipped { what, .. } if what.starts_with("not built yet")));
        let refused = matches!(&result, Err(e) if e == "script did not compile");
        !missing && !refused
    })
}

#[test]
fn the_list_is_what_runs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let schema = Schema::load_dir(root.join("../../schemas/fnv")).unwrap();
    let catalogue: serde_json::Value = serde_json::from_str(fnv_script::table::FUNCTIONS_JSON).unwrap();
    let plugins: &[fnv_esm::Plugin] = &[];
    let lo = LoadOrder::new(plugins).unwrap();
    let forms = FormStore::build(&lo, &schema);
    let refs = RefTable::build(&lo, &schema);
    let data = GameData::build(&lo, &schema, FunctionTable::builtin().unwrap(), &catalogue, &refs);
    let mut g = fnv_extender::new_game(&data, World::new(&forms, &refs, SimConfig::default()), GameConfig::default());

    let listed: Vec<&str> = unnumbered_commands().collect();
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let actual: BTreeSet<&str> = data
        .table
        .unnumbered
        .keys()
        .map(String::as_str)
        // Some catalogue rows are no command names ("weight:").
        .filter(|n| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .filter(|n| listed.contains(n) || name_status(&data.table, n).0 == Status::Unhandled)
        .filter(|n| runs(&mut g, n))
        .collect();
    std::panic::set_hook(hook);

    if std::env::var_os("NVF_BLESS_UNNUMBERED_COMMANDS").is_some_and(|v| v == "1") {
        let names: String = actual.iter().map(|n| format!("{n}\n")).collect();
        std::fs::write(root.join("data/unnumbered_commands.txt"), format!("{HEADER}{names}")).unwrap();
        return;
    }
    assert_eq!(listed, actual.into_iter().collect::<Vec<_>>(), "write the list anew (see the top of this file) and look at the difference");
}
