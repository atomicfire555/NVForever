//! Persistent actors placed far away whose package sends them to talk to the player
//! ([`super::Core::take_seekers`]), on made-up data.

use super::{Clock, Core, Residents};
use crate::outfits::tests::{actor_forms, empty_world_data, OTHER};
use bevy::prelude::default;
use fnv_game::cond::{Cmp, Condition, Operand, RunOn};
use fnv_game::data::ActorDef;
use fnv_game::package::{Location, LocationKind, PackageDef, PackageType, Target, TargetKind};
use fnv_game::Game;
use fnv_nav::record::{NavMeshRecord, Triangle};
use fnv_nav::{NavGraph, Space};
use fnv_sim::FormId;

const WORLD: u32 = 0x600;
const OTHER_WORLD: u32 = 0x601;
/// The seeker's cell, and the player's 24 squares to the east.
const CAMP: FormId = FormId(0x610);
const HERE: FormId = FormId(0x611);
const AWAY: FormId = FormId(0x612);
const GREET: FormId = FormId(0x900);
/// GetLevel's condition function index (schemas/script/functions.json).
const GET_LEVEL: u16 = 80;
const SQUARE: f32 = 4096.0;
const PLAYER_AT: [f32; 3] = [24.5 * SQUARE, 2048.0, 0.0];

fn placed(id: u32, base: FormId, cell: FormId, persistent: bool) -> fnv_sim::refs::PlacedRef {
    let mut r = crate::outfits::tests::placed_ref(id, *b"ACHR");
    (r.base, r.cell, r.stored_in, r.pos) = (base, Some(cell), Some(cell), [2048.0, 2048.0, 0.0]);
    r.flags = if persistent { fnv_sim::refs::FLAG_PERSISTENT } else { 0 };
    r
}

/// Goes up to the player once the player is level 11 or more.
fn greet() -> PackageDef {
    PackageDef {
        ty: PackageType::Dialogue,
        target: Some(Target { kind: TargetKind::Reference(Some(FormId::PLAYER_REF)), count_distance: 600 }),
        conditions: vec![Condition { cmp: Cmp::Ge, or: false, run_on: RunOn::Reference(Some(FormId::PLAYER_REF.0)), function: GET_LEVEL, params: vec![], rhs: Operand::Value(11.0) }],
        ..default()
    }
}

/// `actors` placed, every one with `def` as its only package, and the player at
/// [`PLAYER_AT`] with nothing but that cell loaded.
fn scene(actors: Vec<fnv_sim::refs::PlacedRef>, def: PackageDef) -> (Game<'static>, Core) {
    let mut refs = fnv_sim::RefTable::default();
    for (cell, world, square) in [(CAMP, WORLD, (0, 0)), (HERE, WORLD, (24, 0)), (AWAY, OTHER_WORLD, (0, 0))] {
        refs.cell_world.insert(cell, FormId(world));
        refs.world_grid.entry(FormId(world)).or_default().insert(square, cell);
    }
    for a in actors {
        refs.by_cell.entry(a.cell.unwrap()).or_default().push(a.id);
        refs.refs.insert(a.id, a);
    }
    let refs: &'static fnv_sim::RefTable = Box::leak(Box::new(refs));
    let empty = empty_world_data();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/script/functions.json");
    let json = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let table = fnv_script::FunctionTable::load(&path).unwrap();
    let mut data = fnv_game::GameData::build(empty.lo, empty.schema, table, &json, refs);
    data.actors.insert(OTHER, ActorDef { sig: *b"NPC_", packages: vec![GREET], ..default() });
    data.package_defs.insert(GREET, def);
    let forms = Box::leak(Box::new(actor_forms(vec![])));
    let mut game = fnv_extender::new_game(Box::leak(Box::new(data)), fnv_sim::World::new(forms, refs, Default::default()), Default::default());
    game.set_actor_place(FormId::PLAYER_REF, Some(HERE), PLAYER_AT, 0.0).unwrap();
    game.loaded_cells.insert(HERE);
    game.player.level = Some(20);
    (game.cfg.package_interval, game.cfg.frame_seconds) = (Some(super::PACKAGE_INTERVAL), 0.5);
    let residents = Residents::build(&empty, &[], Clock { hour: Some(12.0), days_passed: Some(0.0), rate: 0.0 }, 100.0, true).unwrap();
    (game, residents.core)
}

/// Enough frames for several rounds.
fn ask(core: &mut Core, game: &mut Game) {
    for _ in 0..10 {
        game.time += 1.0;
        core.take_other_placements(game);
    }
}

/// Nobody comes to a player below the level the package asks for; from then on the one
/// placed far away sets off, and the low process brings it all the way.
#[test]
fn an_actor_never_near_the_player_comes_once_its_package_sends_it() {
    const SEEKER: u32 = 0x700;
    let (mut game, mut core) = scene(vec![placed(SEEKER, OTHER, CAMP, true)], greet());
    let seeker = FormId(SEEKER);
    game.player.level = Some(10);
    ask(&mut core, &mut game);
    assert!(!core.known.contains(&SEEKER), "its conditions fail");
    game.player.level = Some(11);
    ask(&mut core, &mut game);
    assert!(core.known.contains(&SEEKER));

    // A strip of ground a square wide, in pieces 1,024 units long.
    const PIECES: i16 = 26 * 4;
    let tri = |v, edges| Triangle { v, edges, flags: 0, cover: 0 };
    let mesh = NavMeshRecord {
        form_id: 0x830,
        vertices: (0..=PIECES).flat_map(|i| [[f32::from(i) * SQUARE / 4.0, 0.0, 0.0], [f32::from(i) * SQUARE / 4.0, SQUARE, 0.0]]).collect(),
        triangles: (0..PIECES)
            .flat_map(|i| {
                let v = |n: i16| (2 * i + n) as u16;
                let (before, after) = (if i == 0 { -1 } else { 2 * i - 2 }, if i == PIECES - 1 { -1 } else { 2 * i + 3 });
                [tri([v(0), v(2), v(3)], [-1, after, 2 * i + 1]), tri([v(0), v(3), v(1)], [2 * i, -1, before])]
            })
            .collect(),
        ..default()
    };
    let nav = NavGraph::assemble(&[(&mesh, Some(CAMP.0), Some(Space::World(WORLD)))]);
    core.join(&game, None);
    core.ai.set_loaded(Some(fnv_ai::LoadedArea { space: Space::World(WORLD), cells: (22..=26).map(|x| (x, 0)).collect() }));
    core.ai.set_level(&game, seeker, fnv_ai::ProcessLevel::Low);
    let away = |core: &Core| PLAYER_AT[0] - core.ai.agents[&seeker].walker.feet[0];
    let start = away(&core);
    assert!(start > 90_000.0, "it sets off from where it was placed: {start}");
    // At a walk, 98,000 units take about 20 minutes.
    let mut minutes = 0;
    while core.ai.process_stats.reached_loaded == 0 {
        for _ in 0..120 {
            game.tick();
            core.ai.update(&mut game, &nav, 0.5);
        }
        minutes += 1;
        let a = &core.ai.agents[&seeker];
        assert!(minutes < 60, "still {} away: {:?} {:?}, high {}", away(&core), a.activity, core.ai.events, core.ai.is_high(seeker));
    }
    assert!(away(&core) < 3.0 * SQUARE, "{}", away(&core));
}

/// Who is left where it stands: one that waits at a place or for the player to come into
/// one, one after somebody else, one in another worldspace, one that is disabled, and one
/// that is not persistent.
#[test]
fn only_a_persistent_actor_sent_at_the_player_in_the_same_worldspace_is_taken_in() {
    let taken = |actor: fnv_sim::refs::PlacedRef, def: PackageDef| {
        let id = actor.id;
        let (mut game, mut core) = scene(vec![actor], def);
        ask(&mut core, &mut game);
        core.known.contains(&id.0)
    };
    let one = |cell, persistent| placed(0x700, OTHER, cell, persistent);
    assert!(taken(one(CAMP, true), greet()));
    assert!(!taken(one(CAMP, false), greet()));
    assert!(!taken(one(AWAY, true), greet()));
    let near = Some(Location { kind: LocationKind::NearEditor, radius: 512 });
    assert!(!taken(one(CAMP, true), PackageDef { location: near, ..greet() }));
    assert!(!taken(one(CAMP, true), PackageDef { location2: near, ..greet() }));
    assert!(!taken(one(CAMP, true), PackageDef { target: Some(Target { kind: TargetKind::Reference(Some(FormId(0x700))), count_distance: 0 }), ..greet() }));
    assert!(!taken(one(CAMP, true), PackageDef { ty: PackageType::Travel, ..greet() }));
    let mut off = one(CAMP, true);
    off.flags |= 0x800;
    assert!(!taken(off, greet()), "initially disabled");
}

/// A package a script gives an actor that stands far away counts too, and a round of many
/// actors gets to every one.
#[test]
fn every_far_actor_is_asked_and_a_script_package_counts() {
    let many: Vec<_> = (0..30).map(|i| placed(0x700 + i, OTHER, CAMP, true)).collect();
    let (mut game, mut core) = scene(many, greet());
    ask(&mut core, &mut game);
    assert!((0..30).all(|i| core.known.contains(&(0x700 + i))));

    let (mut game, mut core) = scene(vec![placed(0x700, FormId(0x50), CAMP, true)], greet());
    ask(&mut core, &mut game);
    assert!(!core.known.contains(&0x700), "no package of its own");
    game.extra.entry(FormId(0x700)).or_default().script_package = Some(GREET);
    ask(&mut core, &mut game);
    assert!(core.known.contains(&0x700));
}
