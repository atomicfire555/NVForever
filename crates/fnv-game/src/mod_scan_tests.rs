use super::*;
use crate::common::*;
use crate::plugin_questions::Questions;
use fnv_esm::{LoadOrder, Plugin, Schema};

fn ours(p: &str) -> bool {
    p.eq_ignore_ascii_case("Game.esm")
}

/// An opcode no table here has a name for.
const STRANGE: u16 = 0x3FF0;

/// A script with the body `bytes` compiled and `source` as its text.
fn scpt(id: u32, name: &str, bytes: Vec<u8>, source: &str) -> Vec<u8> {
    let mut fields = vec![sub(b"EDID", z(name))];
    fields.extend(unit(0, &script(&[(0, None, bytes)]), &[], &[]));
    fields.push(sub(b"SCTX", format!("scn {name}\nstring_var unused\nbegin GameMode\n{source}\nend\n").into_bytes()));
    record(b"SCPT", 0, id, &fields)
}

/// One condition: `function` with no parameters equals 1.
fn ctda(function: u16) -> Vec<u8> {
    [vec![0; 4], 1.0f32.to_le_bytes().to_vec(), u32::from(function).to_le_bytes().to_vec(), vec![0; 16]].concat()
}

fn build(scripts: &[Vec<u8>], others: &[Vec<u8>]) -> GameData {
    let game = [tes4(), top(b"SCPT", &scpt(0x900, "GameScript", st(STRANGE, &[]), "NvfNoSuchCommandG"))].concat();
    let master = record(
        b"TES4",
        0,
        0,
        &[sub(b"HEDR", [1.34f32.to_le_bytes(), 0u32.to_le_bytes(), 0x800u32.to_le_bytes()].concat()), sub(b"MAST", z("Game.esm")), sub(b"DATA", vec![0; 8])],
    );
    let mut bytes = [master, top(b"SCPT", &scripts.concat())].concat();
    bytes.extend(others.concat());
    let plugins = [Plugin::parse(&game, "Game.esm".into()).unwrap(), Plugin::parse(&bytes, "Mod.esp".into()).unwrap()];
    let lo = LoadOrder::new(&plugins).unwrap();
    let schema = Schema::load_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../schemas/fnv")).unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/script/functions.json");
    let json = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let refs = fnv_sim::RefTable::build(&lo, &schema);
    GameData::build(&lo, &schema, FunctionTable::load(&path).unwrap(), &json, &refs)
}

fn texts(r: &Report, cause: Cause) -> Vec<String> {
    r.findings.iter().filter(|f| f.cause == cause).map(|f| format!("{}: {}", f.file, f.text)).collect()
}

fn report_of(data: &GameData) -> Report {
    let mut s = Scan::new([]);
    s.set_loaded(loaded(data, &ours));
    s.report(None)
}

#[test]
fn a_dll_counts_unless_something_here_stands_for_it() {
    let s = Scan::new(["XRayThing.dll", "jip_nvse.dll", "JIP_NVSE.DLL", "NVTF.dll", "Some Lag Fix.dll", "FogCulling.dll", "DiagonalNPC.dll", "NVTF.ini", "XRayThing.pdb"].map(String::from));
    let r = s.report(None);
    assert_eq!(r.built_in, ["jip_nvse.dll"]);
    assert_eq!(r.original_only, ["FogCulling.dll", "NVTF.dll", "Some Lag Fix.dll"]);
    assert_eq!(
        texts(&r, Cause::NvForever),
        [
            "NVSE\\Plugins\\DiagonalNPC.dll: Its DLL isn't loaded, but NVForever can do its work itself. Turn on \"NPC diagonal movement\" in the settings.",
            "NVSE\\Plugins\\XRayThing.dll: Its DLL isn't loaded, and NVForever has nothing in its place, so what it does is missing.",
        ]
    );
    assert!(DLLS.iter().all(|(n, _)| *n == n.to_ascii_lowercase()) && REGISTERED.iter().all(|(r, _)| bare(r) == bare(&bare(r))));
}

#[test]
fn a_command_the_authors_compiler_knew_is_ours_and_a_slip_is_the_mods() {
    let data = build(
        &[
            // Its bytes call a command nothing here has a name for.
            scpt(0x0100_0901, "Certain", st(STRANGE, &[]), "NvfNoSuchCommandA"),
            scpt(0x0100_0902, "CertainToo", st(STRANGE, &[]), "NvfNoSuchCommandA"),
            // Its bytes are read whole: the author's compiler took the word for nothing.
            scpt(0x0100_0903, "Slip", vec![], "NvfNoSuchCommandB"),
        ],
        &[],
    );
    let r = report_of(&data);
    assert_eq!(texts(&r, Cause::NvForever), ["Mod.esp: 2 scripts use a command NVForever doesn't have, so those steps do nothing: NvfNoSuchCommandA."]);
    assert!(texts(&r, Cause::Unsure).is_empty(), "{r:?}");
}

#[test]
fn what_the_bytes_leave_open_is_not_certain() {
    let whole = BytesRead::default();
    let unread = BytesRead { unread: 1, ..whole.clone() };
    let unnamed = BytesRead { unnumbered: true, unnamed: true, ..whole.clone() };
    assert_eq!(unknown_name("Foo", &whole), None);
    assert_eq!(unknown_name("Foo", &BytesRead { unnumbered: true, ..whole.clone() }), Some(Cause::Unsure));
    assert_eq!(unknown_name("Foo", &unread), Some(Cause::Unsure));
    assert_eq!(unknown_name("Foo", &unnamed), Some(Cause::NvForever));
    // A declaration in an odd place, and a script the original has no compiled form of either.
    assert_eq!(unknown_name("Short", &unnamed), None);
    assert_eq!(unknown_name("Foo", &BytesRead { empty: true, ..unnamed }), None);
}

#[test]
fn a_script_that_falls_back_counts_only_when_its_bytes_lose_something() {
    let data = build(
        &[scpt(0x0100_0901, "Whole", vec![], "set NoSuchQuest.x to 1"), scpt(0x0100_0902, "InPart", st(STRANGE, &[]), "set NoSuchQuest.x to 1")],
        &[],
    );
    assert_eq!(data.source_units.iter().filter(|u| u.error.is_some()).count(), 2, "{:?}", data.source_units);
    let r = report_of(&data);
    assert_eq!(
        texts(&r, Cause::NvForever),
        ["Mod.esp: NVForever can only run parts of 1 script: it couldn't read the source text and can't run every command in the compiled form."]
    );
}

#[test]
fn a_script_that_runs_whole_from_its_bytes_is_no_gap() {
    // SetForceRun (0x10D1) and GetForceRun have a number in the catalogue alone and run by
    // name; the source names a quest that is not there.
    let known = BytesRead::of(&fnv_script::decode(&script(&[(0, None, st(0x10D1, &[]))]), &FunctionTable::builtin().unwrap()).program, 0, false, &FunctionTable::builtin().unwrap());
    assert!(!known.lost(), "{known:?}");
    // TriggerHUDShudder's number is known too, and nothing answers it: found, though from the bytes.
    let sky = crate::command_opcodes::opcode_of("TriggerHUDShudder").unwrap() as u16;
    let data = build(&[scpt(0x0100_0901, "Whole", st(sky, &[]), "set NoSuchQuest.x to 1"), scpt(0x0100_0902, "Runs", st(0x10D1, &[]), "set NoSuchQuest.x to 1")], &[]);
    let found = texts(&report_of(&data), Cause::NvForever);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("Mod.esp: 1 script uses a command") && found[0].contains("TriggerHUDShudder"), "{found:?}");
}

#[test]
fn a_handler_whose_script_was_never_compiled_is_the_mods() {
    // The record holds its text and no compiled form; NVForever cannot compile it either.
    let bare = |id: u32| {
        let fields = [sub(b"EDID", z("Handler")), sub(b"SCHR", vec![0; 20]), sub(b"SCTX", b"scn Handler\nbegin Function {}\nset NoSuchQuest.x to 1\nend\n".to_vec())];
        record(b"SCPT", 0, id, &fields)
    };
    let refused = Event {
        frame: 0,
        kind: EventKind::ScriptError { unit: "event handler for X registered by Mod.esp|SCPT 1".into(), error: format!("cannot register: Handler{}", crate::game::NO_COMPILED_UNIT) },
    };
    for (scripts, findings) in [(vec![bare(0x0100_0901)], 0), (vec![], 1)] {
        let data = build(&scripts, &[]);
        let mut s = Scan::new([]);
        s.set_loaded(loaded(&data, &ours));
        s.events([&refused], &ours);
        assert_eq!(s.report(None).findings.len(), findings, "{:?} {:?}", data.source_units, s.report(None));
    }
}

#[test]
fn a_known_command_nothing_answers_is_found_before_it_runs() {
    // A catalogue name no registry handles (connections.rs' own test names it).
    let data = build(&[scpt(0x0100_0901, "Calls", vec![], "SetSkyParam")], &[]);
    let r = report_of(&data);
    let found = texts(&r, Cause::NvForever);
    assert_eq!(found.len(), 1, "{r:?}");
    assert!(found[0].to_lowercase().contains("setskyparam"), "{found:?}");
}

#[test]
fn a_command_that_runs_by_name_alone_is_no_gap() {
    // The game's own, without a number in the catalogue: the machine or its host has them.
    let source = "if eval (Sin 30 + Cos 30 + Tan 30 + Log 2) > 1\nKillAllActors\nendif\nif eval Player.GetIsFormType \"ACTI\"\nendif";
    let data = build(&[scpt(0x0100_0901, "Calls", vec![], source)], &[]);
    assert!(data.source_units.iter().all(|u| u.error.is_none()), "{:?}", data.source_units);
    let calls: usize = data.units.iter().filter_map(|c| callees(&c.program).ok()).map(|(c, _)| c.len()).sum();
    assert!(calls >= 5, "the script's calls are seen: {calls}");
    let r = report_of(&data);
    assert!(r.findings.is_empty(), "{r:?}");
}

#[test]
fn a_condition_without_an_answer_is_told_by_kind() {
    let strange = STRANGE - 0x1000;
    let perk = |id: u32, f: u16| record(b"PERK", 0, id, &[sub(b"EDID", z("APerk")), sub(b"CTDA", ctda(f)), sub(b"DATA", vec![0, 1, 1, 1, 0])]);
    // GetIsID, known; the strange one, twice; and an unnamed number among the game's own.
    let perks = [perk(0x0100_0A01, 72), perk(0x0100_0A02, strange), perk(0x0100_0A03, strange), perk(0x0100_0A04, 0x3F0)].concat();
    let data = build(&[], &[top(b"PERK", &perks)]);
    assert_eq!(data.perks.len(), 4);
    let r = report_of(&data);
    assert_eq!(texts(&r, Cause::NvForever), [format!("Mod.esp: 2 perks depend on a condition NVForever doesn't have (number {strange}), so they can show at the wrong time or not at all.")]);
    assert_eq!(texts(&r, Cause::Unsure).len(), 1, "{r:?}");
}

#[test]
fn a_script_file_is_ours_when_its_dll_is_not_loaded() {
    let run = |path: &str, result: Result<(), &str>| SrRun { path: path.into(), result: result.map_err(String::from) };
    let mut s = Scan::new(["ClimbThing.dll", "jip_nvse.dll"].map(String::from));
    s.runner(&[
        run("ln_ClimbThing.txt", Err("line 14: not a call: CTBegin secret 1")),
        run("gl_other.txt", Err("line 2: not a call: vSurvivor")),
        run("gr_odd.txt", Err("line 3: syntax: unexpected secret")),
        // The original's compiler refuses these two as well.
        run("gr_quotes.txt", Err("line 3: mismatched quotes: Print \"secret")),
        run("gl_name.txt", Err("line 2: name without a command: SomeNpc")),
        run("ln_map.txt", Err("Realtime Pip-Boy Map's override is withheld (reason)")),
        run("gr_later.txt", Err("line 1: syntax: unexpected )")),
        run("gr_fine.txt", Ok(())),
    ]);
    // It ran at a later moment.
    s.runner(&[run("GR_later.txt", Ok(()))]);
    let r = s.report(None);
    let ours = texts(&r, Cause::NvForever);
    assert_eq!(ours.len(), 3, "{ours:?}");
    assert!(ours.iter().any(|t| t.contains("ln_ClimbThing.txt: This script file didn't run, because it needs ClimbThing.dll")));
    assert!(ours.iter().any(|t| t.contains("ln_map.txt: NVForever leaves")));
    let unsure = texts(&r, Cause::Unsure);
    assert_eq!(unsure.len(), 2, "{unsure:?}");
    assert!(unsure.iter().any(|t| t.contains("Line 2 uses vSurvivor")) && unsure.iter().any(|t| t.contains("line 3 (syntax)")));
    // Never the script's text.
    assert!(r.findings.iter().all(|f| !f.text.contains("secret")));
}

#[test]
fn a_mod_told_no_about_an_installed_dll_is_found() {
    let mut q = Questions::default();
    q.record("isplugininstalled", "Climb Thing", 0.0, "Mod.esp|SCPT 1".into(), "mod.esp".into());
    q.record("isplugininstalled", "Not Here", 0.0, "Mod.esp|SCPT 1".into(), "mod.esp".into());
    q.record("getpluginversion", "JIP NVSE Plugin", 57.3, "Mod.esp|SCPT 1".into(), "mod.esp".into());
    q.record("getpluginversion", "NVTF", -1.0, "ScriptRunner\\gr_check.txt|SR 0x00000000 unit 0".into(), String::new());
    q.record("isplugininstalled", "Climb Thing", 0.0, "Game.esm|SCPT 1".into(), "game.esm".into());
    let mut s = Scan::new(["ClimbThingNVSE.dll", "NVTF.dll", "jip_nvse.dll"].map(String::from));
    s.questions(&q.take(), &["Game.esm".into(), "Mod.esp".into()], &ours);
    let r = s.report(None);
    let told: Vec<&Finding> = r.findings.iter().filter(|f| f.text.starts_with("It asked")).collect();
    assert_eq!(told.iter().map(|f| f.file.as_str()).collect::<Vec<_>>(), ["Mod.esp", "nvse\\plugins\\scripts\\gr_check.txt"]);
    assert!(told[0].text.contains("ClimbThingNVSE.dll"));
}

#[test]
fn the_runs_events_are_told_by_file() {
    let e = |kind| Event { frame: 0, kind };
    let events = [
        e(EventKind::Skipped { unit: "Mod.esp|SCPT 1".into(), what: "not built yet: the extender function FooBar (tasks C, D)".into() }),
        e(EventKind::Skipped { unit: "Mod.esp|SCPT 2".into(), what: "not built yet: the extender function foobar".into() }),
        e(EventKind::Skipped { unit: "Mod.esp|SCPT 2".into(), what: "opcode 0x3FF0 is not in the function table".into() }),
        // The mod's own.
        e(EventKind::Skipped { unit: "Mod.esp|SCPT 2".into(), what: "Foo called on no reference".into() }),
        e(EventKind::Unhandled { opcode: "0x1".into(), name: "Baz".into(), unit: "Game.esm|SCPT 2".into() }),
        e(EventKind::Unhandled { opcode: "0x1".into(), name: "Baz".into(), unit: "info 0x01000901".into() }),
        e(EventKind::ScriptError { unit: "event handler for X registered by ScriptRunner\\gr_a.txt|SR 0x00000000 unit 0".into(), error: "secret".into() }),
        e(EventKind::ArgUnread { opcode: "0x1".into(), name: "PlaceThing".into(), unit: "Mod.esp|SCPT 2".into(), param: 0, got: "a".into(), wanted: "b".into() }),
    ];
    let mut s = Scan::default();
    s.events(&events, &ours);
    let r = s.report(None);
    assert_eq!(texts(&r, Cause::NvForever), ["Mod.esp: 2 scripts use commands NVForever doesn't have, so those steps do nothing: FooBar, number 0x3FF0."]);
    assert_eq!(
        texts(&r, Cause::Unsure),
        ["Mod.esp: NVForever couldn't read a value given to PlaceThing, and used a default.", "nvse\\plugins\\scripts\\gr_a.txt: 1 script stopped with an error."]
    );
}

#[test]
fn a_menu_piece_counts_once_its_menu_has_been_open() {
    let list = "a.xml::DialogMenu\ntrue\nb.xml::DialogMenu::some_part\ntrue\nc.xml::RepairMenu\ntrue\n";
    let mut uio = UioReport::default();
    for entry in fnv_ui::uio::Lists::parse("uio\\public\\thing.txt", list).entries {
        uio.decisions.push(fnv_ui::uio::Decision { entry, enabled: true, applied: 0, reason: "target missing".into() });
    }
    uio.warnings.push("uio\\public\\odd.txt: line 1: malformed include/target: \"odd.xml::\"".into());
    // No menu file on the line: there is nothing it could add, in the original either.
    uio.warnings.push("uio\\public\\slip.txt: line 1: malformed include/target: \"HUDMainMenu\\\\Odd\"".into());
    let dialog = fnv_ui::value::menu_class_number("DialogMenu").unwrap();
    let mut s = Scan::default();
    assert_eq!(s.report(Some(&uio)).findings.len(), 1, "only the list that could not be read");
    for _ in 0..MENU_FRAMES {
        s.menus([dialog]);
    }
    let r = s.report(Some(&uio));
    assert_eq!(texts(&r, Cause::NvForever), ["uio\\public\\thing.txt: Its addition to dialogmenu isn't there, because NVForever draws that menu its own way."]);
    assert_eq!(texts(&r, Cause::Unsure).len(), 2, "{r:?}");
    uio.decisions.iter_mut().for_each(|d| d.applied = 1);
    assert!(texts(&s.report(Some(&uio)), Cause::NvForever).is_empty());
}

#[test]
fn findings_are_put_together_by_mod() {
    let r = Report {
        loaded: true,
        findings: vec![
            Finding { file: "NVSE\\Plugins\\Climb.dll".into(), cause: Cause::NvForever, text: "one".into() },
            Finding { file: "Climbing.esp".into(), cause: Cause::NvForever, text: "two".into() },
            Finding { file: "Other.esp".into(), cause: Cause::NvForever, text: "three".into() },
        ],
        ..Report::default()
    };
    let owner = |p: &str| ["nvse\\plugins\\climb.dll", "climbing.esp"].contains(&p).then(|| "Climbing Mod".to_string());
    let got = r.by_mod(Cause::NvForever, &owner);
    assert_eq!(got.iter().map(|e| (e.name.as_str(), e.findings.len())).collect::<Vec<_>>(), [("Climbing Mod", 2), ("Other.esp", 1)]);
    let lines = r.lines(&owner);
    assert_eq!(lines[..4], ["2 mods not working in full because of NVForever", "Climbing Mod (Climb.dll): one", "Climbing Mod (Climbing.esp): two", "Other.esp: three"]);
}

/// The log names what keeps the first unread piece from being read, not only how many there are.
#[test]
fn how_a_script_runs_from_its_bytes_names_the_first_unread_piece() {
    let why = Some("statement 2: misplaced_scriptname ".trim_end().to_string());
    let read = |unread| BytesRead { unread, why: why.clone(), ..BytesRead::default() }.to_string();
    assert_eq!(read(1), "runs from its compiled form but for 1 piece, statement 2: misplaced_scriptname");
    assert_eq!(read(4), "runs from its compiled form but for 4 pieces, first statement 2: misplaced_scriptname");
    assert_eq!(BytesRead { unread: 3, ..BytesRead::default() }.to_string(), "runs from its compiled form but for 3 pieces");
}
