use crate::common::*;
use crate::game::{Game, GameConfig, RunCtx};
use crate::GameData;
use fnv_esm::{LoadOrder, Plugin, Schema};
use fnv_script::vm::XVal;
use fnv_script::FunctionTable;
use fnv_sim::{FormId, FormStore, RefTable, SimConfig, World};
use serde_json::Value as Json;

const TERM: u32 = 0x901;
const CELL: u32 = 0x902;
const TERM_REF: u32 = 0x910;

fn make_game() -> (GameData, FormStore, RefTable) {
    let term = record(b"TERM", 0, TERM, &[sub(b"EDID", z("W6D9Term")), sub(b"DNAM", vec![1, 0, 0, 0])]);
    let cell = record(b"CELL", 0, CELL, &[sub(b"EDID", z("W6D9TCell")), sub(b"DATA", vec![1])]);
    let refr = record(
        b"REFR",
        0x400,
        TERM_REF,
        &[sub(b"EDID", z("W6D9TermRef")), sub(b"NAME", TERM.to_le_bytes().to_vec()), sub(b"DATA", vec![0; 24])],
    );
    let cell_grp = [cell, group(CELL.to_le_bytes(), 6, &group(CELL.to_le_bytes(), 8, &refr))].concat();
    let bytes = [tes4(), top(b"TERM", &term), top(b"CELL", &cell_grp)].concat();
    let plugins = vec![Plugin::parse(&bytes, "W6d9Test.esm".into()).unwrap()];
    let lo = LoadOrder::new(&plugins).unwrap();
    let schema = Schema::load_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../schemas/fnv")).unwrap();
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/script/functions.json");
    let j: Json = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    let table = FunctionTable::load(&p).unwrap();
    let forms = FormStore::build(&lo, &schema);
    let placed = RefTable::build(&lo, &schema);
    let data = GameData::build(&lo, &schema, table, &j, &placed);
    (data, forms, placed)
}

fn num_q(g: &mut Game, body: &str) -> f64 {
    let src = format!("Begin Function {{ }}
SetFunctionValue ({body})
End
");
    match g.run_query(&src, RunCtx::default()).unwrap() {
        XVal::Num(x) => x,
        other => panic!("expected Num, got {other:?}"),
    }
}

#[test]
fn terminal_lock_levels_distinguish_hackable_1_from_requires_key_2_and_zero() {
    let (data, forms, placed) = make_game();
    let world = World::new(&forms, &placed, SimConfig::default());
    let mut g = Game::new(&data, world, GameConfig::default());
    g.loaded_cells.insert(FormId(CELL));

    assert_eq!((num_q(&mut g, "W6D9TermRef.GetLocked"), num_q(&mut g, "W6D9TermRef.GetLockLevel")), (1.0, 1.0));
    g.run_query("Begin Function { }
W6D9TermRef.Lock 4
End
", RunCtx::default()).unwrap();
    assert_eq!((num_q(&mut g, "W6D9TermRef.GetLocked"), num_q(&mut g, "W6D9TermRef.GetLockLevel")), (1.0, 4.0));
    g.run_query("Begin Function { }
W6D9TermRef.Lock 5
End
", RunCtx::default()).unwrap();
    assert_eq!((num_q(&mut g, "W6D9TermRef.GetLocked"), num_q(&mut g, "W6D9TermRef.GetLockLevel")), (2.0, 5.0));
    g.run_query("Begin Function { }
W6D9TermRef.Lock 50
End
", RunCtx::default()).unwrap();
    assert_eq!((num_q(&mut g, "W6D9TermRef.GetLocked"), num_q(&mut g, "W6D9TermRef.GetLockLevel")), (2.0, 5.0));
    g.run_query("Begin Function { }
W6D9TermRef.Unlock
End
", RunCtx::default()).unwrap();
    assert_eq!((num_q(&mut g, "W6D9TermRef.GetLocked"), num_q(&mut g, "W6D9TermRef.GetLockLevel")), (0.0, -1.0));
    g.run_query("Begin Function { }
W6D9TermRef.Lock 0
End
", RunCtx::default()).unwrap();
    assert_eq!((num_q(&mut g, "W6D9TermRef.GetLocked"), num_q(&mut g, "W6D9TermRef.GetLockLevel")), (1.0, 0.0));
}

#[test]
fn auto_unlock_records_opened_ref_without_marking_hacked_or_awarding_xp() {
    use crate::hacking::{Difficulty, Refusal};
    use crate::terminal::{self, Opening};

    const NOTE: u32 = 0x903;
    const SIBLING_REF: u32 = 0x911;
    const REFUSED_REF: u32 = 0x912;

    let term = record(
        b"TERM",
        0,
        TERM,
        &[
            sub(b"EDID", z("W6D9AutoTerm")),
            sub(b"DNAM", vec![1, 0, 0, 0]),
            sub(b"PNAM", NOTE.to_le_bytes().to_vec()),
        ],
    );
    let note = record(b"NOTE", 0, NOTE, &[sub(b"EDID", z("W6D9AutoNote"))]);
    let cell = record(b"CELL", 0, CELL, &[sub(b"EDID", z("W6D9TCell")), sub(b"DATA", vec![1])]);
    let make_ref = |id: u32, edid: &str| {
        record(
            b"REFR",
            0x400,
            id,
            &[sub(b"EDID", z(edid)), sub(b"NAME", TERM.to_le_bytes().to_vec()), sub(b"DATA", vec![0; 24])],
        )
    };
    let refs = [
        make_ref(TERM_REF, "W6D9TermRef"),
        make_ref(SIBLING_REF, "W6D9SiblingRef"),
        make_ref(REFUSED_REF, "W6D9RefusedRef"),
    ]
    .concat();
    let cell_grp = [cell, group(CELL.to_le_bytes(), 6, &group(CELL.to_le_bytes(), 8, &refs))].concat();
    let bytes = [tes4(), top(b"NOTE", &note), top(b"TERM", &term), top(b"CELL", &cell_grp)].concat();
    let plugins = vec![Plugin::parse(&bytes, "W6d9AutoUnlock.esm".into()).unwrap()];
    let lo = LoadOrder::new(&plugins).unwrap();
    let schema = Schema::load_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../schemas/fnv")).unwrap();
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/script/functions.json");
    let j: Json = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    let table = FunctionTable::load(&p).unwrap();
    let forms = FormStore::build(&lo, &schema);
    let placed = RefTable::build(&lo, &schema);
    let data = GameData::build(&lo, &schema, table, &j, &placed);
    let world = World::new(&forms, &placed, SimConfig::default());
    let mut g = Game::new(&data, world, GameConfig::default());
    g.loaded_cells.insert(FormId(CELL));
    g.tweaks.auto_unlock_terminals = true;
    g.tweaks.auto_unlock_margin = 0.0;
    g.tweaks.terminal_password_prompt = true;
    g.tweaks.password_xp_share = 0.25;

    // Below-threshold Science refusal must not record the reference as opened.
    assert_eq!(
        terminal::opening(&mut g, FormId(REFUSED_REF), FormId(TERM), 0.0),
        Some(Opening::Refused(Refusal::Science { needed: 25.0 }))
    );
    assert!(!g.terminals.opened.contains(&FormId(REFUSED_REF)));

    // Auto-unlocking TERM_REF without the password note opens its menu and records opened,
    // while leaving hack state and XP untouched.
    let xp_before = g.player.xp;
    assert_eq!(terminal::opening(&mut g, FormId(TERM_REF), FormId(TERM), 25.0), Some(Opening::Menu));
    assert!(g.terminals.opened.contains(&FormId(TERM_REF)));
    assert_eq!(g.terminals.access.get(&FormId(TERM_REF)), None);
    assert_eq!(terminal::locked(&g, FormId(TERM_REF)), 1);
    assert_eq!(terminal::still_locked(&mut g, FormId(TERM_REF), FormId(TERM)), Some(Difficulty::Easy));
    assert_eq!(g.player.xp, xp_before);

    // ShowComputersInterface goes past the lock once and leaves it; ShowHackingMiniGame opens
    // the game whatever the skill. A reference that is no terminal opens nothing.
    let call = |g: &mut Game, name: &str, on: u32| {
        g.run_query(&format!("Begin Function {{}}\n{name}\nEnd"), RunCtx { self_ref: Some(FormId(on)), ..RunCtx::default() }).unwrap();
    };
    call(&mut g, "ShowComputersInterface", REFUSED_REF);
    assert!(g.events.iter().any(|e| matches!(e.kind, crate::trace::EventKind::TerminalAsked { reference: FormId(REFUSED_REF) })));
    assert_eq!(terminal::opening(&mut g, FormId(REFUSED_REF), FormId(TERM), 0.0), Some(Opening::Menu));
    assert!(matches!(terminal::opening(&mut g, FormId(REFUSED_REF), FormId(TERM), 0.0), Some(Opening::Refused(_))), "once");
    call(&mut g, "showhackingminigame", REFUSED_REF);
    assert!(matches!(terminal::opening(&mut g, FormId(REFUSED_REF), FormId(TERM), 0.0), Some(Opening::Hack { difficulty: Difficulty::Easy, .. })));
    call(&mut g, "ShowComputersInterface", 0x14);
    assert_eq!(g.terminals.asked, None);
    assert!(!g.terminals.opened.contains(&FormId(REFUSED_REF)));

    // After acquiring the password note, TERM_REF must no longer show Use Password, while an
    // unopened sibling reference and the previously refused reference still show Use Password.
    g.file_note(FormId(NOTE));
    assert!(!terminal::opens_by_password(&mut g, FormId(TERM_REF), FormId(TERM)));
    assert_eq!(terminal::still_locked(&mut g, FormId(TERM_REF), FormId(TERM)), None);
    assert!(terminal::opens_by_password(&mut g, FormId(SIBLING_REF), FormId(TERM)));
    assert!(terminal::opens_by_password(&mut g, FormId(REFUSED_REF), FormId(TERM)));
}

#[test]
fn forced_running_and_a_bodys_mass_are_kept_and_asked_for() {
    use crate::ext_state::nvse_jip13::{PhysBody, PhysRequest, PhysView};
    let (data, forms, placed) = make_game();
    let mut g = Game::new(&data, World::new(&forms, &placed, SimConfig::default()), GameConfig::default());
    let r = FormId(TERM_REF);
    let run = |g: &mut Game, body: &str| g.run_query(&format!("Begin Function {{}}\n{body}\nEnd"), RunCtx { self_ref: Some(r), ..RunCtx::default() }).unwrap();
    assert!(!g.runs_walks_of(r, None));
    run(&mut g, "SetForceRun 1");
    assert!(g.runs_walks_of(r, None));
    assert_eq!(run(&mut g, "SetFunctionValue (GetForceRun)"), XVal::Num(1.0));
    run(&mut g, "SetForceRun 0");
    assert_eq!(run(&mut g, "SetFunctionValue (GetForceRun)"), XVal::Num(0.0));
    // Its moving bodies alone; 100 is past shifting.
    g.set_phys_view(r, Some(PhysView { bodies: vec![PhysBody::default(), PhysBody { dynamic: true, ..PhysBody::default() }], ..PhysView::default() }));
    run(&mut g, "SetRigidBodyMass 12.5");
    run(&mut g, "SetRigidBodyMass 100");
    let asked = &g.other.jip13.requests;
    assert_eq!(asked[0], PhysRequest::Property { r, body: 1, property: 7, value: 12.5 });
    assert!(matches!(asked[1], PhysRequest::Property { body: 1, property: 7, value, .. } if value > 1.0e5) && asked.len() == 2, "{asked:?}");
}
