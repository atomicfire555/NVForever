use super::*;
use crate::tiles::layout::{layout_visible, DrawItem};
use fnv_game::ui_hud::{Frame, Shown, Texts};
use fnv_ui::MemSource;

/// A HUD file as a mod writes one [design: made-up names; its shapes are those a bar, a
/// compass strip and a weapon box of a real one have]: plain places, `clipwindow`, `zoom`.
const HUD: &str = r#"<menu name="HUDMainMenu"><locus>&true;</locus><_free>0</_free>
  <rect name="HitPoints"><x>40</x><y>803</y>
    <image name="stock"><x>5</x><y>6</y><width>10</width><height>10</height><filename>a.dds</filename></image>
    <rect name="Bar">
      <x><copy>55</copy><sub src="parent()" trait="x"/></x>
      <y><copy>870</copy><sub src="parent()" trait="y"/></y>
      <text name="Word"><string>HP</string><zoom>90</zoom><width>40</width><height>40</height></text>
      <image name="Box"><x>50</x><y>4</y><width>200</width><height>20</height><filename>b.dds</filename></image>
    </rect>
    <rect name="Nested">
      <y><copy>0</copy>
        <add><copy>485</copy><sub src="parent()" trait="y"/><onlyifnot src="io()" trait="_free"/></add>
        <add><copy src="screen()" trait="height"/><mul>0.75</mul><sub src="parent()" trait="y"/><onlyif src="io()" trait="_free"/></add></y>
      <image name="NestedBox"><width>10</width><height>10</height><filename>b.dds</filename></image>
    </rect>
    <rect name="Shadow"><y><copy src="sibling(Nested)" trait="y"/><add>2</add></y>
      <image name="ShadowBox"><width>10</width><height>10</height><filename>b.dds</filename></image>
    </rect>
    <rect name="Aware">
      <y><copy src="screen()" trait="height"/><sub>90</sub><sub src="parent()" trait="y"/></y>
      <image name="AwareBox"><width>10</width><height>10</height><filename>b.dds</filename></image>
    </rect>
  </rect>
  <rect name="HardcoreMode"><x>190</x><y>803</y>
    <text name="Need"><string>FOD</string><zoom>75</zoom><width>40</width><height>40</height></text>
  </rect>
  <rect name="Strip"><clipwindow>1</clipwindow><y>869</y><width>300</width><height>40</height>
    <x><copy src="screen()" trait="width"/><div>2</div><sub>150</sub></x>
    <image name="In"><clips>1</clips><x>100</x><width>10</width><height>10</height><filename>c.dds</filename></image>
    <image name="Far"><clips>1</clips><x>900</x><width>10</width><height>10</height><filename>c.dds</filename></image>
    <image name="Beside"><x>-20</x><width>10</width><height>10</height><filename>c.dds</filename></image>
  </rect>
  <rect name="Note"><_at>40</_at><y><copy src="me()" trait="_at"/></y><image name="NoteBox"><width>10</width><height>10</height><filename>d.dds</filename></image></rect>
  <rect name="Middle"><_height>470</_height><y><copy src="me()" trait="_height"/></y><image name="MiddleBox"><width>10</width><height>10</height><filename>d.dds</filename></image></rect>
  <rect name="Weapon"><y>895</y><x><copy src="screen()" trait="width"/><sub>55</sub></x>
    <text name="Gun"><string>a gun</string><justify>&right;</justify><zoom>80</zoom><width>100</width><height>40</height></text>
  </rect>
</menu>"#;

fn tree(src: MemSource) -> Ui {
    let mut ui = Ui::new();
    ui.load_menu(&src, "hud.xml").unwrap();
    ui.update();
    ui
}

fn texts(scale: f64) -> Texts {
    Texts {
        radiation_word: String::new(),
        radiation_value: String::new(),
        xp_label: String::new(),
        xp_level_up: String::new(),
        needs: Default::default(),
        sneak: None,
        sneak_warning: false,
        prompt_key: None,
        prompt_verb: None,
        target_crime: false,
        frame: Frame { ui_scale: scale, ..Default::default() },
    }
}

fn right(item: &DrawItem) -> f64 {
    item.rect.left + item.rect.width
}

/// One frame of the HUD writes at `scale` in a 3840 x 2160 window, and what it lays out.
fn frame(ui: &mut Ui, kept: &mut HudMods, scale: f64) -> Vec<DrawItem> {
    let height = 960.0 / scale;
    let screen = ui.screen();
    ui.set_trait(screen, "width", Value::Num(height * 16.0 / 9.0));
    ui.set_trait(screen, "height", Value::Num(height));
    mark(ui, kept);
    fnv_game::ui_hud::write(ui, Shown { root: true, corners: true, ..Default::default() }, &texts(scale));
    anchor(ui, scale, kept);
    ui.update();
    let menu = ui.menu("HUDMainMenu").unwrap();
    layout_visible(ui, menu, &|_, _, _| (100.0, 40.0), false)
}

fn at<'a>(ui: &Ui, items: &'a [DrawItem], name: &str) -> &'a DrawItem {
    items.iter().find(|i| ui.tile(i.tile).name == name).unwrap_or_else(|| panic!("{name} not laid out"))
}

/// The scales of the HUD Scale row that make it smaller, the full one last.
const SCALES: [f64; 6] = [0.5, 0.6, 0.7, 0.8, 0.9, 1.0];

#[test]
fn a_plain_place_keeps_its_distance_to_its_edge_at_every_scale() {
    let mut ui = tree(MemSource::default().with_loose("hud.xml", HUD));
    let mut kept = HudMods::default();
    for scale in SCALES {
        let view = 960.0 / scale;
        let items = frame(&mut ui, &mut kept, scale);
        let near = |got: f64, want: f64, what: &str| assert!((got - want).abs() < 0.01, "{what} at {scale}: {got}, not {want}");
        // From the bottom, as at 100 %.
        near(view - at(&ui, &items, "Word").rect.top, 90.0, "a bar in the engine's piece");
        near(view - at(&ui, &items, "Box").rect.top, 86.0, "and its box");
        near(view - at(&ui, &items, "In").rect.top, 91.0, "the strip");
        near(view - at(&ui, &items, "Gun").rect.top, 65.0, "the weapon box");
        near(view - at(&ui, &items, "stock").rect.top, 960.0 - 809.0, "the engine's own piece, moved once");
        near(view - at(&ui, &items, "AwareBox").rect.top, 90.0, "a place from the view's height, not moved twice");
        // From the top and the middle.
        near(at(&ui, &items, "NoteBox").rect.top, 40.0, "a note at the top");
        near(at(&ui, &items, "MiddleBox").rect.top - view / 2.0, -10.0, "a piece in the middle");
        near(at(&ui, &items, "NestedBox").rect.top - view / 2.0, 5.0, "a piece in the middle inside the engine's");
        near(at(&ui, &items, "ShadowBox").rect.top - view / 2.0, 7.0, "and its shadow, which reads its place");
        // Sideways the file reads the view itself.
        near(at(&ui, &items, "In").rect.left - view * 16.0 / 18.0, -50.0, "the strip's middle");
        near(view * 16.0 / 9.0 - right(at(&ui, &items, "Gun")), 55.0, "the weapon's right edge");
        near(at(&ui, &items, "Word").rect.left, 55.0, "the bar's left edge");
    }
    // The mod's switch to a place it works out from the view's height.
    let menu = ui.menu("HUDMainMenu").unwrap();
    ui.set_trait(menu, "_free", Value::Num(1.0));
    let items = frame(&mut ui, &mut kept, 0.5);
    assert_eq!((at(&ui, &items, "NestedBox").rect.top, at(&ui, &items, "ShadowBox").rect.top), (1440.0, 1442.0));
    // What scripts read is the file's place still.
    let strip = ui.find_tile("HUDMainMenu/Strip").unwrap();
    assert_eq!(ui.tile(strip).get("y"), Some(&Value::Num(869.0)));
}

#[test]
fn a_window_cuts_what_clips_and_nothing_else() {
    let mut ui = tree(MemSource::default().with_loose("hud.xml", HUD));
    let items = frame(&mut ui, &mut HudMods::default(), 0.6);
    let (inside, far, beside) = (at(&ui, &items, "In"), at(&ui, &items, "Far"), at(&ui, &items, "Beside"));
    let window = inside.clip.expect("cut by the window");
    assert_eq!((window.width, window.height), (300.0, 40.0));
    assert!(inside.rect.left >= window.left && right(inside) <= window.left + window.width);
    assert_eq!(far.clip, Some(window));
    assert!(far.rect.left > window.left + window.width, "past the window, so not drawn");
    assert_eq!(beside.clip, None);
}

#[test]
fn a_mods_text_is_drawn_at_its_zoom_from_its_top_and_its_justified_edge() {
    let mut ui = tree(MemSource::default().with_loose("hud.xml", HUD));
    let items = frame(&mut ui, &mut HudMods::default(), 1.0);
    let measure = |_: f64, _: &str, _: Option<f64>| (100.0, 40.0);
    let scale = |ui: &Ui, i: &DrawItem| crate::tiles::layout::text_scale(ui, i.tile, &measure);
    let word = at(&ui, &items, "Word");
    assert_eq!((word.rect.width, word.rect.height, word.rect.top, scale(&ui, word)), (36.0, 36.0, 870.0, 0.9));
    let gun = at(&ui, &items, "Gun");
    assert_eq!((gun.rect.width, scale(&ui, gun)), (80.0, 0.8));
    assert!((right(gun) - (960.0 * 16.0 / 9.0 - 55.0)).abs() < 0.01);
    assert_eq!(ui.tile(gun.tile).get("width"), Some(&Value::Num(100.0)), "scripts read the measure");
    // The Hardcore words keep their full size (hud.md §13).
    let need = at(&ui, &items, "Need");
    assert_eq!((need.rect.width, scale(&ui, need)), (40.0, 1.0));
}

/// The archive's file is nobody's mod: nothing of it is marked, moved or cut at any scale,
/// while a tile injected into it is.
#[test]
fn the_games_own_file_is_left_alone() {
    let marks = [VIEW_DOWN, ZOOM_GLYPHS, CLIP_WINDOW_BY_CLIPS];
    let mut ui = tree(MemSource::default().with("hud.xml", HUD));
    let mut kept = HudMods::default();
    for scale in SCALES {
        frame(&mut ui, &mut kept, scale);
        let mut stack = vec![ui.menu("HUDMainMenu").unwrap()];
        while let Some(t) = stack.pop() {
            assert!(marks.iter().all(|m| ui.tile(t).get(m).is_none()), "{} at {scale}", ui.path_of(t));
            stack.extend(ui.tile(t).children.iter().copied());
        }
    }
    let added = r#"<rect name="Added"><y>900</y><image name="AddedBox"><width>4</width><height>4</height><filename>e.dds</filename></image></rect>"#;
    assert!(ui.inject_text(&MemSource::default(), "HUDMainMenu", added));
    let items = frame(&mut ui, &mut kept, 0.5);
    assert_eq!(at(&ui, &items, "AddedBox").rect.top, 1860.0);
}

#[test]
fn a_piece_that_slides_past_its_third_does_not_jump_and_a_new_scale_moves_all() {
    let mut ui = tree(MemSource::default().with_loose("hud.xml", HUD));
    let mut kept = HudMods::default();
    let note = ui.find_tile("HUDMainMenu/Note").unwrap();
    let mut top = |ui: &mut Ui, y: f64, scale: f64| {
        ui.set_trait(note, "_at", Value::Num(y));
        let items = frame(ui, &mut kept, scale);
        at(ui, &items, "NoteBox").rect.top
    };
    assert_eq!(top(&mut ui, 300.0, 0.5), 300.0);
    assert_eq!(top(&mut ui, 340.0, 0.5), 340.0, "a slide over the border");
    assert_eq!(top(&mut ui, 450.0, 0.5), 930.0, "well into the middle");
    assert_eq!(top(&mut ui, 300.0, 0.5), 780.0, "and held on the way back");
    assert_eq!(top(&mut ui, 300.0, 1.0), 300.0, "nothing is moved at 100 %");
    assert_eq!(top(&mut ui, 300.0, 0.5), 300.0);
    // A place a script works out itself is left as it is.
    let strip = ui.find_tile("HUDMainMenu/Strip").unwrap();
    ui.set_trait(strip, "y", Value::Num(900.0));
    let items = frame(&mut ui, &mut kept, 0.5);
    assert_eq!(at(&ui, &items, "In").rect.top, 900.0);
}
