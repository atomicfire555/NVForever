//! A code mod reads a drawn node's place, one axis at a time (`Game::invoke_gameplay_extender`).
use super::{gameplay_tests::WorldFixture, tests::host, *};
use fnv_game::{functions::Ctx, nif_blocks::SceneNode};
use fnv_sim::FormId;

fn node(name: &str, parent: Option<usize>, translation: [f32; 3]) -> SceneNode {
    SceneNode { name: name.into(), parent, translation, rotation: [0.0; 3], scale: 1.0, flags: 0, material: None, info: None }
}

#[test]
fn a_mod_reads_a_nodes_place_but_cannot_move_it() {
    let world = WorldFixture::combat();
    let mut game = world.game();
    let body = FormId(0x106);
    let state = game.world.get(body).unwrap();
    (state.pos, state.rot) = ([100.0, 200.0, 300.0], [0.0; 3]);
    let ctx = Ctx {
        unit: "node place".into(), opcode: 0, on: Some(body), self_ref: None, action_ref: None,
        quest: None, inst: None, in_condition: false,
    };
    let mut h = host();
    let mut call = |game: &mut fnv_game::Game, name: &str, args: Vec<XVal>| h.call_function(game, name, &ctx, args);
    let text = |s: &str| XVal::Str(s.into());
    let place = |axis: &str, world: f64| vec![text("Made Spine"), text(axis), XVal::Num(world)];

    assert!(call(&mut game, "GetNifBlockTranslation", place("X", 1.0)).is_err(), "not drawn");
    game.scene.set_tree(body, vec![node("Made Root", None, [0.0; 3]), node("Made Spine", Some(0), [1.0, 2.0, 3.0])]);
    for (axis, local, world) in [("X", 1.0, 101.0), ("y", 2.0, 202.0), ("Z", 3.0, 303.0)] {
        assert_eq!(call(&mut game, "GetNifBlockTranslation", place(axis, 0.0)).unwrap(), XVal::Num(local));
        assert_eq!(call(&mut game, "GetNifBlockTranslation", place(axis, 1.0)).unwrap(), XVal::Num(world));
    }
    for bad in [
        vec![],
        vec![text("Made Spine")],
        vec![text("Made Spine"), XVal::Num(1.0)],
        vec![text("Made Spine"), text("W")],
        vec![text("No Such Node"), text("X"), XVal::Num(1.0)],
    ] {
        assert!(call(&mut game, "GetNifBlockTranslation", bad).is_err());
    }
    let set = vec![text("Made Spine"), XVal::Num(9.0), XVal::Num(9.0), XVal::Num(9.0)];
    assert!(call(&mut game, "SetNifBlockTranslation", set).is_err(), "the setter stays outside");
    assert_eq!(call(&mut game, "GetNifBlockTranslation", place("X", 0.0)).unwrap(), XVal::Num(1.0));
}
