//! The Vegas Shaders menu (UNOFFICIAL port of ImGuiManager.cpp's overlay; docs/design/
//! vegas-shaders.md "The menu"): O opens a window over the running game with the effects down the
//! side and the chosen one's switch and values beside it, everything taking effect as it is
//! moved. The pages come from nvf_assets `vegas_values::PAGES`; the switches are the Graphics
//! rows (kept in the settings INI as if set there), the values vegas_settings.rs's.
//!
//! It takes the screen as the other live tools do (`nvf_play::live_tool`, the visual preset
//! editor's rules for when it may open), save that a fight does not close it, as in Vegas
//! Shaders. O, Esc or the X close it; the values are saved then, so nothing set is lost.
use crate::preset_editor::{Screen, Taken};
use crate::tool_panel::ToolPanel;
use crate::vegas_first::{switches, NEEDS, OLD_FILES, SHIPS};
use crate::vegas_settings::VegasSettings;
use bevy::prelude::*;
use bevy_egui::egui::{self, Color32, RichText};
use bevy_egui::input::EguiWantsInput;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass};
use nvf_assets::vegas_values::{said, Kind, Page, Turns, P, PAGES, WORDS};
use nvf_play::bindings::{Control, ModeInput};
use nvf_play::live_tool::LiveTool;
use nvf_play::tool_kit::look::{faint, shade, BRIGHT, DIM, NORMAL};
use nvf_play::tool_kit::theme::bold;

/// The menu's name for `nvf_play::live_tool`.
const WHO: &str = "Vegas Shaders menu";
/// How an effect's switch stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Row {
    on: bool,
    /// Why it cannot be flipped now.
    why: Option<&'static str>,
    /// It takes effect at the next start.
    later: bool,
}

/// NVForever's own Graphics rows that do on this engine what a page's settings did in Vegas
/// Shaders: shown on the page, under its values. (docs: vegas/SETTINGS.md says which does what.)
const ENGINE: &[(&str, &[&str])] = &[
    ("Sun Shadows", &["sun-shadows", "shadow-distance", "shadow-resolution", "shadow-filter", "fine-shadows"]),
    ("Terrain Shadows", &["terrain-shadows"]),
    ("Lamps", &["light-shadows", "rt-lamp-shadows"]),
    ("Ambient Light", &["rt-bounce-light", "rt-bounce-light-outdoors", "rt-bounce-look"]),
    ("Bounce Light", &["rt-bounce-light", "rt-bounce-light-outdoors", "rt-bounce-look"]),
    ("Reflections", &["authored-reflections", "screen-space-reflections", "screen-space-reflections-reach"]),
    ("Ground", &["terrain-parallax", "terrain-parallax-depth", "terrain-parallax-contrast", "terrain-height-blend", "terrain-anti-tiling", "mesh-terrain-blend"]),
    ("Grass", &["grass-distance"]),
    ("Water", &["water-reflections", "water-mirror", "water-effects"]),
    ("Edges and Upscaling", &["anti-aliasing", "upscaler", "upscaler-quality", "dlss-model", "fsr-library", "sharpen", "frame-generation", "frame-generation-frames", "latency-reduction", "hdr-output"]),
];

fn engine_rows(page: &Page) -> &'static [&'static str] {
    ENGINE.iter().find(|(name, _)| *name == page.name).map_or(&[], |(_, rows)| rows)
}

#[cfg(test)]
pub fn engine_keys() -> impl Iterator<Item = &'static str> {
    ENGINE.iter().flat_map(|(_, rows)| rows.iter().copied())
}

/// One of them as it stands: a switch, a slider or a list of names.
#[derive(Clone, Debug, Default, PartialEq)]
struct Own {
    key: &'static str,
    label: &'static str,
    note: &'static str,
    value: f32,
    /// A slider's least and its step (it goes to 1), and what it says there.
    slider: Option<(f32, f32, String)>,
    /// The names to choose from and the chosen one.
    names: Option<(Vec<String>, String)>,
    why: Option<&'static str>,
    later: bool,
}

fn own_row(world: &World, key: &'static str) -> Option<Own> {
    let s = world.get_resource::<nvf_play::settings::Settings>()?;
    let i = s.index(key)?;
    let row = s.list()[i];
    let value = row.value(world);
    Some(Own {
        key,
        label: row.label,
        note: row.note,
        value,
        slider: row.slider.map(|l| (l.min, l.step, l.text(value))),
        names: s.choices(i).map(|c| ((c.names)(world), (c.chosen)(world))),
        why: s.disabled_status(world, i),
        later: s.applies_at_start(key),
    })
}

#[derive(Clone, Debug, PartialEq)]
enum Ask {
    /// One of NVForever's own rows: to a value, or to a name of its list.
    Own(&'static str, f32),
    Pick(&'static str, String),
    Close,
    Flip(Turns),
    All(bool),
    Set(P, usize, f32),
    /// A page's values to their start.
    Reset(usize),
    Save,
    Revert,
    Import,
    /// Everything as Vegas Shaders comes.
    Ship,
    /// A colour table's file: by day, by night, indoors.
    Table(usize, String),
    Words(usize, String),
}

#[derive(Resource, Default)]
pub struct VegasMenu {
    pub open: bool,
    page: usize,
    /// By day, by night or indoors, for values that differ.
    part: usize,
    find: String,
    /// The switches, by page, as they were at the start of the frame.
    rows: Vec<Row>,
    /// How many of what Vegas Shaders has on as it comes are on.
    ships: usize,
    /// The shown page's rows of NVForever's own.
    own: Vec<Own>,
    asks: Vec<Ask>,
    status: Option<String>,
    /// The switches "All effects" turned off, to turn on again.
    held: Vec<Turns>,
    /// The colour tables' names as they are typed, whether one is being typed, and which of the
    /// files were not found.
    tables: [String; 3],
    /// The words as they are typed (`vegas_values::WORDS`).
    words: Vec<String>,
    typing: bool,
    missing: [bool; 3],
}

/// Every value at its start and on what Vegas Shaders has on as it comes.
fn ship(world: &mut World) -> String {
    for p in nvf_assets::vegas_values::ALL {
        let start = p.get().start;
        (0..start.len()).for_each(|k| p.set(k, start[k]));
    }
    world.resource_mut::<VegasSettings>().changes += 1;
    // NVForever's own that its light needs; the materials cannot be turned on before.
    for key in NEEDS {
        if !row_of(world, Turns::Row(key)).on {
            flip(world, Turns::Row(key));
        }
    }
    let mut stuck = 0;
    for turns in switches() {
        let row = row_of(world, turns);
        if row.on != SHIPS.contains(&turns) && (row.why.is_some() || !flip(world, turns)) {
            stuck += 1;
        }
    }
    let later = if !nvf_assets::authored::physical_pbr() {
        " Start the game once more: Physical lighting, which most of it needs, begins with that."
    } else if row_of(world, Turns::Row("vegas-materials")).later {
        " Materials start with the next start of the game."
    } else {
        ""
    };
    if stuck > 0 { format!("As Vegas Shaders comes, but for {stuck} switches that cannot be turned here.{later}") } else { format!("Everything is as Vegas Shaders comes.{later}") }
}

fn row_of(world: &World, turns: Turns) -> Row {
    let key = match turns {
        Turns::Value(p) => return Row { on: p.on(), ..default() },
        Turns::Always => return Row { on: true, ..default() },
        Turns::Row(key) => key,
    };
    let Some(s) = world.get_resource::<nvf_play::settings::Settings>() else { return Row::default() };
    let Some(i) = s.index(key) else { return Row::default() };
    Row { on: s.value(world, i) >= 0.5, why: s.disabled_status(world, i), later: s.applies_at_start(key) }
}

trait Value {
    fn value(&self, world: &World, i: usize) -> f32;
}

impl Value for nvf_play::settings::Settings {
    fn value(&self, world: &World, i: usize) -> f32 {
        self.list().get(i).map_or(0.0, |s| s.value(world))
    }
}

/// Flips an effect's switch: a Graphics row as a click on it does. Whether it did.
fn flip(world: &mut World, turns: Turns) -> bool {
    let key = match turns {
        Turns::Value(p) => {
            p.set(0, 1.0 - p.v());
            world.resource_mut::<VegasSettings>().changes += 1;
            return true;
        }
        Turns::Always => return false,
        Turns::Row(key) => key,
    };
    let i = world.get_resource::<nvf_play::settings::Settings>().and_then(|s| s.index(key));
    i.is_some_and(|i| nvf_play::settings::flip(world, i).is_some())
}

#[allow(clippy::too_many_arguments)]
fn toggle(
    input: ModeInput,
    screen: Screen,
    egui_input: Option<Res<EguiWantsInput>>,
    mut menu: ResMut<VegasMenu>,
    mut live: ResMut<LiveTool>,
    mut panel: ResMut<ToolPanel>,
    mut settings: ResMut<VegasSettings>,
) {
    let pressed = input.just_pressed(Control::VegasShadersMenu);
    if !menu.open && !pressed {
        return;
    }
    let taken = screen.taken_by(&live, WHO, true);
    if !menu.open {
        if let Some(Taken { why, .. }) = taken {
            info!("Vegas Shaders menu: not now ({why})");
            return;
        }
        (menu.open, menu.status, panel.open) = (true, None, true);
        menu.asks.clear();
        live.open(WHO);
        info!("Vegas Shaders menu: open");
        return;
    }
    let typing = egui_input.is_some_and(|e| e.wants_keyboard_input());
    let esc = input.key_just_pressed(KeyCode::Escape);
    let asked = menu.asks.contains(&Ask::Close);
    if !(taken.is_some() || asked || esc || pressed && !typing) {
        return;
    }
    (menu.open, panel.open) = (false, false);
    menu.asks.clear();
    live.close();
    if settings.dirty() {
        if let Err(why) = settings.save() {
            warn!("Vegas Shaders: settings not saved: {why}");
        }
    }
    info!("Vegas Shaders menu: closed");
}

fn note_typing(egui_input: Option<Res<EguiWantsInput>>, mut live: ResMut<LiveTool>) {
    let typing = live.who() == Some(WHO) && egui_input.is_some_and(|e| e.wants_keyboard_input());
    if live.who() == Some(WHO) && live.typing() != typing {
        live.set_typing(typing);
    }
}

fn carry_out(world: &mut World) {
    if !world.resource::<VegasMenu>().open {
        return;
    }
    let asks = std::mem::take(&mut world.resource_mut::<VegasMenu>().asks);
    for ask in asks {
        carry_out_one(world, ask);
    }
    let rows = PAGES.iter().map(|p| row_of(world, p.turns)).collect();
    let page = world.resource::<VegasMenu>().page.min(PAGES.len() - 1);
    let own = engine_rows(&PAGES[page]).iter().filter_map(|key| own_row(world, key)).collect();
    let on = SHIPS.iter().filter(|t| row_of(world, **t).on).count();
    let mut m = world.resource_mut::<VegasMenu>();
    (m.rows, m.own, m.ships) = (rows, own, on);
}

fn carry_out_one(world: &mut World, ask: Ask) {
    let mut said = None;
    match ask {
        // `toggle` takes it.
        Ask::Close => world.resource_mut::<VegasMenu>().asks.push(Ask::Close),
        Ask::Flip(key) => {
            world.resource_mut::<VegasMenu>().held.clear();
            flip(world, key);
        }
        Ask::All(on) => {
            // A row that waits for the next start stays as it is.
            let live: Vec<_> = switches().into_iter().map(|key| (key, row_of(world, key))).filter(|(_, r)| !r.later && r.why.is_none()).collect();
            let held = std::mem::take(&mut world.resource_mut::<VegasMenu>().held);
            if on && held.is_empty() {
                // Nothing to turn on again: what Vegas Shaders has on.
                let said = ship(world);
                world.resource_mut::<VegasMenu>().status = Some(said);
                return;
            }
            let change: Vec<Turns> = if on { live.iter().filter(|(k, r)| !r.on && held.contains(k)).map(|(k, _)| *k).collect() } else { live.iter().filter(|(_, r)| r.on).map(|(k, _)| *k).collect() };
            for key in &change {
                flip(world, *key);
            }
            if !on {
                world.resource_mut::<VegasMenu>().held = change;
            }
        }
        Ask::Own(key, v) => {
            use nvf_play::settings;
            if let Some(i) = world.get_resource::<settings::Settings>().and_then(|s| s.index(key)) {
                if world.resource::<settings::Settings>().list()[i].slider.is_some() {
                    settings::set_slider(world, i, v);
                } else {
                    settings::flip(world, i);
                }
            }
        }
        Ask::Pick(key, name) => {
            if let Some(i) = world.get_resource::<nvf_play::settings::Settings>().and_then(|s| s.index(key)) {
                nvf_play::settings::pick(world, i, &name);
            }
        }
        Ask::Set(p, k, v) => {
            p.set(k, v);
            world.resource_mut::<VegasSettings>().changes += 1;
        }
        Ask::Reset(page) => {
            for (_, values) in PAGES[page].values() {
                for p in values {
                    let start = p.get().start;
                    (0..start.len()).for_each(|k| p.set(k, start[k]));
                }
            }
            for (i, w) in WORDS.iter().enumerate().filter(|(_, w)| PAGES[page].sections.iter().any(|(s, _)| *s == w.section)) {
                nvf_assets::vegas_values::say(i, w.start);
            }
            world.resource_mut::<VegasMenu>().words.clear();
            world.resource_mut::<VegasSettings>().changes += 1;
            said = Some(format!("{} is back as it started.", PAGES[page].name));
        }
        Ask::Save => {
            said = Some(match world.resource_mut::<VegasSettings>().save() {
                Ok(()) => "Saved.".into(),
                Err(why) => format!("Could not save: {why}"),
            })
        }
        Ask::Revert => {
            world.resource_mut::<VegasSettings>().revert();
            said = Some("Back to what was saved.".into());
        }
        Ask::Import => said = Some(import(world)),
        Ask::Ship => said = Some(ship(world)),
        Ask::Words(i, w) => {
            nvf_assets::vegas_values::say(i, w.replace(['\n', '\r'], "").trim());
            world.resource_mut::<VegasSettings>().changes += 1;
        }
        Ask::Table(i, name) => world.resource_mut::<VegasSettings>().luts[i] = name.trim().to_string(),
    }
    if said.is_some() {
        world.resource_mut::<VegasMenu>().status = said;
    }
}

/// Takes over the settings of the Vegas Shaders the game has installed (through Mod Organizer 2
/// too): its values, and which effects are on. What to tell the player.
fn import(world: &mut World) -> String {
    let Some(text) = OLD_FILES.iter().find_map(|f| fnv_game::mod_files::read_loose(f)).map(|b| String::from_utf8_lossy(&b).into_owned()) else {
        return "No Vegas Shaders settings found in the game's folder or your mod list.".into();
    };
    // What the file does not say is as Vegas Shaders comes.
    ship(world);
    let values = match world.resource_mut::<VegasSettings>().take_in(&text, true) {
        Ok(n) => n,
        Err(why) => return format!("Its settings file could not be read: {why}"),
    };
    let mut flipped = 0;
    for (key, on) in crate::vegas_settings::switches(&text).unwrap_or_default() {
        if row_of(world, Turns::Row(key)).on != on && flip(world, Turns::Row(key)) {
            flipped += 1;
        }
    }
    let later = if nvf_assets::authored::physical_pbr() { "" } else { " Start the game once more for all of it." };
    format!("Took over {values} settings from your Vegas Shaders, and {flipped} switches.{later}")
}

/// Whether `find` (in lower case) is in the page's or the value's words.
fn found(page: &Page, p: P, find: &str) -> bool {
    let q = p.get();
    [page.name, q.label, q.key, q.note].iter().any(|t| t.to_lowercase().contains(find))
}

/// The switch of an effect: a box with a mark that slides across. Whether it was clicked.
fn switch(ui: &mut egui::Ui, id: egui::Id, on: bool, enabled: bool) -> bool {
    let rgb = nvf_play::interface::hud_rgb();
    let size = egui::vec2(40.0, 20.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let r = ui.interact(rect, id, if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let tone = if !enabled { DIM * 0.6 } else if on || r.hovered() { BRIGHT } else { NORMAL };
    let p = ui.painter();
    p.rect_filled(rect, 0.0, if on { faint(rgb, 0.35) } else { Color32::from_black_alpha(150) });
    p.rect_stroke(rect, 0.0, egui::Stroke::new(1.0, shade(rgb, tone * 0.75)), egui::StrokeKind::Inside);
    let knob = egui::Rect::from_min_size(rect.min + egui::vec2(if on { 22.0 } else { 3.0 }, 3.0), egui::vec2(15.0, 14.0));
    p.rect_filled(knob, 0.0, shade(rgb, if on { tone } else { tone * 0.6 }));
    r.clicked()
}

/// One value's line: its name, a slider or a switch, the number, and a way back to its start.
fn value_line(ui: &mut egui::Ui, p: P, k: usize, asks: &mut Vec<Ask>) {
    let q = p.get();
    let k = k.min(q.start.len() - 1);
    let (rgb, now) = (nvf_play::interface::hud_rgb(), p.part(k));
    let changed = (now - q.start[k]).abs() > 1.0e-5;
    ui.horizontal(|ui| {
        let full = ui.available_width();
        let name = ui.allocate_ui_with_layout(egui::vec2(full * 0.42, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(full * 0.42);
            ui.add(egui::Label::new(RichText::new(q.label).size(20.0).color(shade(rgb, if changed { BRIGHT } else { NORMAL }))).truncate())
        });
        let start = match q.kind {
            Kind::Switch => if q.start[k] > 0.5 { "on".into() } else { "off".into() },
            _ => format!("{}", q.start[k]),
        };
        let tip = format!("{}{}{} (starts {start})", q.note, if q.note.is_empty() { "" } else { "\n" }, q.key);
        name.inner.on_hover_text(tip);
        let mut v = now;
        if q.kind == Kind::Switch {
            if switch(ui, ui.id().with((q.id, k)), now > 0.5, true) {
                v = 1.0 - now;
            }
            ui.add_space((full * 0.58 - 40.0 - 90.0).max(0.0));
        } else {
            // A tiny start in a wide range needs its slider in powers, and its zeros shown.
            let tiny = q.kind == Kind::Number && q.start[k] != 0.0 && q.start[k].abs() < 0.01;
            let wide = (q.low > 0.0 && q.high / q.low >= 100.0) || tiny;
            ui.spacing_mut().slider_width = (full * 0.58 - 90.0 - 86.0).max(60.0);
            let mut slider = egui::Slider::new(&mut v, q.low..=q.high).show_value(false).logarithmic(wide).smallest_positive(if tiny { 1.0e-5 } else { 1.0e-6 });
            let span = q.high - q.low;
            let places = if tiny { 5 } else if q.kind == Kind::Whole || span >= 500.0 { 0 } else if span >= 20.0 { 1 } else { 2 };
            if q.kind == Kind::Whole {
                slider = slider.step_by(1.0);
            }
            ui.add(slider);
            ui.add_sized([72.0, 24.0], egui::DragValue::new(&mut v).range(q.low..=q.high).speed(if tiny { q.start[k] / 50.0 } else { span / 400.0 }).max_decimals(places.max(3)).fixed_decimals(places));
        }
        if changed && ui.add(egui::Button::new(RichText::new("Reset").size(16.0)).min_size(egui::vec2(56.0, 22.0))).clicked() {
            v = q.start[k];
        }
        if v != now {
            asks.push(Ask::Set(p, k, v));
        }
    });
}

/// One of NVForever's own rows, as its settings page has it.
fn own_line(ui: &mut egui::Ui, own: &Own, asks: &mut Vec<Ask>) {
    let rgb = nvf_play::interface::hud_rgb();
    let free = own.why.is_none();
    ui.horizontal(|ui| {
        let full = ui.available_width();
        let name = ui.allocate_ui_with_layout(egui::vec2(full * 0.42, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(full * 0.42);
            ui.add(egui::Label::new(RichText::new(own.label).size(20.0).color(shade(rgb, if free { NORMAL } else { DIM }))).truncate())
        });
        let next = if own.later { "\nTakes effect when you next start the game." } else { "" };
        name.inner.on_hover_text(format!("{}{next}", own.why.unwrap_or(own.note)));
        ui.add_enabled_ui(free, |ui| {
            if let Some((names, chosen)) = &own.names {
                let mut pick = chosen.clone();
                egui::ComboBox::from_id_salt(("vegas own", own.key)).selected_text(RichText::new(chosen).size(18.0)).width((full * 0.58 - 40.0).max(80.0)).show_ui(ui, |ui| {
                    for n in names {
                        ui.selectable_value(&mut pick, n.clone(), RichText::new(n).size(18.0));
                    }
                });
                if pick != *chosen {
                    asks.push(Ask::Pick(own.key, pick));
                }
            } else if let Some((least, step, text)) = &own.slider {
                let mut v = own.value;
                ui.spacing_mut().slider_width = (full * 0.58 - 190.0).max(60.0);
                ui.add(egui::Slider::new(&mut v, *least..=1.0).show_value(false).step_by(f64::from(*step)));
                ui.label(RichText::new(text).size(18.0).color(shade(rgb, NORMAL)));
                if (v - own.value).abs() > 1.0e-4 {
                    asks.push(Ask::Own(own.key, v));
                }
            } else if switch(ui, ui.id().with(own.key), own.value > 0.5, free) {
                asks.push(Ask::Own(own.key, 1.0 - own.value));
            }
        });
    });
}

/// The effects down the side, each with its switch.
fn side(ui: &mut egui::Ui, m: &mut VegasMenu, find: &str) {
    let rgb = nvf_play::interface::hud_rgb();
    let mut group = "";
    for (i, page) in PAGES.iter().enumerate() {
        if !find.is_empty() && !page.values().any(|(_, v)| v.iter().any(|p| found(page, *p, find))) && !(page.sections.is_empty() && page.name.to_lowercase().contains(&find.to_lowercase())) {
            continue;
        }
        if page.group != group {
            group = page.group;
            ui.add_space(4.0);
            ui.label(RichText::new(group).size(17.0).color(shade(rgb, DIM)));
        }
        let row = m.rows.get(i).copied().unwrap_or_default();
        ui.horizontal(|ui| {
            let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 27.0), egui::Sense::click());
            if m.page == i || r.hovered() {
                ui.painter().rect_filled(rect, 0.0, faint(rgb, if m.page == i { 0.22 } else { 0.08 }));
            }
            let mark = egui::Rect::from_center_size(rect.left_center() + egui::vec2(12.0, 0.0), egui::vec2(9.0, 9.0));
            if row.on {
                ui.painter().rect_filled(mark, 0.0, shade(rgb, BRIGHT));
            } else {
                ui.painter().rect_stroke(mark, 0.0, egui::Stroke::new(1.0, shade(rgb, DIM)), egui::StrokeKind::Inside);
            }
            ui.painter().text(rect.left_center() + egui::vec2(27.0, 0.0), egui::Align2::LEFT_CENTER, page.name, egui::FontId::proportional(20.0), shade(rgb, if m.page == i { BRIGHT } else { NORMAL }));
            if r.clicked() {
                m.page = i;
            }
        });
    }
}

/// The chosen effect: its switch, what it does, its values.
fn content(ui: &mut egui::Ui, m: &mut VegasMenu, find: &str) {
    let rgb = nvf_play::interface::hud_rgb();
    let (i, page) = (m.page, &PAGES[m.page.min(PAGES.len() - 1)]);
    let row = m.rows.get(i).copied().unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label(RichText::new(page.name).font(bold(26.0)).color(shade(rgb, BRIGHT)));
        ui.add_space(10.0);
        if page.turns != Turns::Always && switch(ui, ui.id().with(("page", page.name)), row.on, row.why.is_none()) {
            m.asks.push(Ask::Flip(page.turns));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !page.sections.is_empty() && ui.add(egui::Button::new(RichText::new("Reset this page").size(18.0))).clicked() {
                m.asks.push(Ask::Reset(i));
            }
        });
    });
    ui.label(RichText::new(page.about).size(18.0).color(shade(rgb, NORMAL)));
    if page.name == "Ray Tracing" {
        ui.label(RichText::new(crate::vegas_rays::word()).size(18.0).color(shade(rgb, BRIGHT)));
    }
    if let Some(why) = row.why {
        ui.label(RichText::new(why).size(18.0).color(shade(rgb, BRIGHT)));
    } else if row.later {
        ui.label(RichText::new("This switch takes effect when you next start the game. The values below act at once.").size(18.0).color(shade(rgb, DIM)));
    }
    // The parts of values that differ by the hour or indoors.
    let parts = page.values().flat_map(|(_, v)| v).map(|p| p.get().start.len()).max().unwrap_or(1);
    let views = page.values().flat_map(|(_, v)| v).any(|p| p.get().by_view());
    let names: &[&str] = match parts {
        3 if views => &["First person", "Third person", "Vanity camera"],
        5 => &["By day", "At night", "Indoors", "By day in rain", "At night in rain"],
        4 => &["By day", "At night", "By day in rain", "At night in rain"],
        3 => &["By day", "At night", "Indoors"],
        2 if page.values().any(|(s, _)| s.contains("/Rain")) => &["In dry weather", "In rain"],
        2 => &["Outdoors", "Indoors"],
        _ => &[],
    };
    m.part = m.part.min(parts - 1);
    if parts > 1 {
        ui.horizontal(|ui| {
            for (k, name) in names.iter().enumerate() {
                if ui.selectable_label(m.part == k, RichText::new(*name).size(19.0)).clicked() {
                    m.part = k;
                }
            }
        });
    }
    ui.separator();
    let part = m.part;
    egui::ScrollArea::vertical().id_salt(("vegas values", i)).auto_shrink([false, false]).show(ui, |ui| {
        for (heading, values) in page.values() {
            let shown: Vec<P> = values.into_iter().filter(|p| find.is_empty() || found(page, *p, find)).collect();
            if shown.is_empty() {
                continue;
            }
            if !heading.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(heading).size(19.0).font(bold(19.0)).color(shade(rgb, BRIGHT)));
            }
            for p in shown {
                value_line(ui, p, part, &mut m.asks);
            }
        }
        m.typing = false;
        if !engine_rows(page).is_empty() && !m.own.is_empty() {
            if !page.sections.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new("NVForever's own, that go with these").size(19.0).font(bold(19.0)).color(shade(rgb, BRIGHT)));
            }
            for own in &m.own {
                own_line(ui, own, &mut m.asks);
            }
        }
        if page.turns == Turns::Value(P::LutOn) {
            tables(ui, m);
        }
        for (k, w) in WORDS.iter().enumerate().filter(|(_, w)| page.sections.iter().any(|(s, _)| *s == w.section)) {
            ui.add_space(4.0);
            ui.label(RichText::new(w.label).size(20.0).color(shade(rgb, NORMAL))).on_hover_text(w.note);
            if m.words.len() < WORDS.len() {
                m.words = (0..WORDS.len()).map(said).collect();
            }
            let edit = ui.add(egui::TextEdit::multiline(&mut m.words[k]).id_salt(("vegas words", k)).desired_rows(1).desired_width(ui.available_width() - 20.0).font(egui::FontId::proportional(17.0)));
            m.typing |= edit.has_focus();
            if edit.lost_focus() {
                m.asks.push(Ask::Words(k, m.words[k].clone()));
            }
        }
    });
}

/// Which files the colour tables are, to type.
fn tables(ui: &mut egui::Ui, m: &mut VegasMenu) {
    let rgb = nvf_play::interface::hud_rgb();
    for (i, label) in ["By day", "At night", "Indoors"].into_iter().enumerate() {
        ui.horizontal(|ui| {
            let wide = ui.available_width() * 0.42;
            ui.allocate_ui_with_layout(egui::vec2(wide, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(wide);
                ui.label(RichText::new(label).size(20.0).color(shade(rgb, NORMAL)));
            });
            let edit = ui.add(egui::TextEdit::singleline(&mut m.tables[i]).id_salt(("vegas table", i)).hint_text(crate::vegas_lut::NEUTRAL).desired_width((ui.available_width() - 90.0).max(120.0)).font(egui::FontId::proportional(18.0)));
            m.typing |= edit.has_focus();
            if edit.lost_focus() {
                m.asks.push(Ask::Table(i, m.tables[i].clone()));
            }
            if m.missing[i] {
                ui.label(RichText::new("not found").size(17.0).color(shade(rgb, BRIGHT)));
            }
        });
    }
    ui.label(RichText::new("A .cube file, or a strip picture (.png, .dds, .bmp), in VegasShaders\\LUTs in NVForever's folder or in Data\\Textures\\VegasShaders\\LUTs.").size(17.0).color(shade(rgb, DIM)));
}

/// What keeps the picture from looking as Vegas Shaders does in New Vegas, in a line: `on` of what it
/// comes with, and whether this run has Physical lighting.
fn lacking(on: usize, physical: bool) -> Option<String> {
    if !physical {
        return Some("Physical lighting is off in this run, and most of this draws nothing without it. \"As it comes\" below turns it on; then start the game once more.".into());
    }
    (on < SHIPS.len()).then(|| format!("{on} of the {} effects that Vegas Shaders comes with are on.", SHIPS.len()))
}

/// Draws the window and pushes what was asked onto `m.asks`.
fn ui(ctx: &egui::Context, m: &mut VegasMenu, dirty: bool) {
    let rgb = nvf_play::interface::hud_rgb();
    let view = ctx.content_rect();
    let frame = egui::Frame::NONE.fill(Color32::from_black_alpha(232)).stroke(egui::Stroke::new(1.0, faint(rgb, 0.55))).inner_margin(14.0);
    egui::Window::new("Vegas Shaders")
        .id(egui::Id::new("nvf-vegas-shaders-menu"))
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .default_size([(view.width() * 0.6).clamp(620.0, 960.0), (view.height() * 0.72).min(720.0)])
        .min_size([560.0, 340.0])
        .max_size(view.size() - egui::vec2(20.0, 20.0))
        .default_pos(view.min + egui::vec2(50.0, 70.0))
        .frame(frame)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            ui.spacing_mut().button_padding = egui::vec2(10.0, 3.0);
            // What has no size of its own: the numbers' boxes, and hints.
            for style in [egui::TextStyle::Body, egui::TextStyle::Button, egui::TextStyle::Monospace] {
                ui.style_mut().text_styles.insert(style, egui::FontId::proportional(18.0));
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new("Vegas Shaders").font(bold(28.0)).color(shade(rgb, BRIGHT)));
                ui.label(RichText::new("unofficial port").size(16.0).color(shade(rgb, DIM)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(RichText::new("Close").size(18.0)).clicked() {
                        m.asks.push(Ask::Close);
                    }
                    if ui.add_enabled(dirty, egui::Button::new(RichText::new("Save").size(18.0))).clicked() {
                        m.asks.push(Ask::Save);
                    }
                    if ui.add_enabled(dirty, egui::Button::new(RichText::new("Undo").size(18.0))).on_hover_text("Back to what was last saved.").clicked() {
                        m.asks.push(Ask::Revert);
                    }
                    let any = m.rows.iter().any(|r| r.on && !r.later);
                    if switch(ui, ui.id().with("all"), any, true) {
                        m.asks.push(Ask::All(!any));
                    }
                    ui.label(RichText::new("All effects").size(18.0).color(shade(rgb, NORMAL)));
                });
            });
            if let Some(line) = lacking(m.ships, nvf_assets::authored::physical_pbr()) {
                ui.label(RichText::new(line).size(17.0).color(shade(rgb, BRIGHT)));
            }
            ui.separator();
            // The line under it and the last row, or the window would grow by the rest each frame.
            let foot = 58.0;
            let body = (ui.available_height() - foot).max(120.0);
            let find = m.find.trim().to_lowercase();
            // Held to `body`: the line between would else take all the height there is.
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), body), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                ui.allocate_ui_with_layout(egui::vec2(220.0, body), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_min_size(egui::vec2(220.0, body));
                    ui.add(egui::TextEdit::singleline(&mut m.find).hint_text("Search").desired_width(204.0).font(egui::FontId::proportional(19.0)));
                    egui::ScrollArea::vertical().id_salt("vegas effects").auto_shrink([false, false]).show(ui, |ui| side(ui, m, &find));
                });
                ui.add(egui::Separator::default().vertical());
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), body), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_min_size(egui::vec2(ui.available_width(), body));
                    content(ui, m, &find);
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                let line = m.status.clone().unwrap_or_else(|| if dirty { "Changed. Saved when you close this.".into() } else { "O or Esc closes this. Rest the pointer on a name to see what it does.".into() });
                ui.label(RichText::new(line).size(17.0).color(shade(rgb, if dirty { BRIGHT } else { DIM })));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(RichText::new("Use my Vegas Shaders settings").size(17.0)).on_hover_text("Reads the settings file of the Vegas Shaders you have installed for New Vegas.").clicked() {
                        m.asks.push(Ask::Import);
                    }
                    if ui.button(RichText::new("As it comes").size(17.0)).on_hover_text("Every value as it starts, and on what Vegas Shaders 1.1.8 has on when you install it.").clicked() {
                        m.asks.push(Ask::Ship);
                    }
                });
            });
        });
}

fn draw(mut contexts: EguiContexts, tool: Res<ToolPanel>, mut menu: ResMut<VegasMenu>, settings: Res<VegasSettings>, luts: Option<Res<crate::vegas_lut::LutsMade>>) -> Result {
    if !tool.ready() {
        return Ok(());
    }
    if !menu.typing {
        menu.tables = settings.luts.clone();
        menu.words = (0..WORDS.len()).map(said).collect();
    }
    menu.missing = luts.filter(|_| P::LutOn.on()).map_or([false; 3], |l| l.found.map(|f| !f));
    let dirty = settings.dirty();
    ui(contexts.ctx_mut()?, &mut menu, dirty);
    Ok(())
}

fn is_open(menu: Res<VegasMenu>) -> bool {
    menu.open
}

pub struct VegasMenuPlugin;

impl Plugin for VegasMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VegasMenu>()
            .init_resource::<LiveTool>()
            .add_systems(Update, (toggle, carry_out).chain().before(crate::tool_panel::attach))
            .add_systems(First, note_typing)
            .add_systems(EguiPrimaryContextPass, draw.after(crate::tool_panel::draw).run_if(is_open));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nvf_play::tool_kit::headless::{Headless, VIEW};

    fn menu() -> VegasMenu {
        VegasMenu { open: true, rows: PAGES.iter().enumerate().map(|(i, _)| Row { on: i % 2 == 0, ..default() }).collect(), ..default() }
    }

    #[test]
    fn every_page_shows_its_values() {
        let h = Headless::new();
        let mut m = menu();
        for (i, page) in PAGES.iter().enumerate() {
            m.page = i;
            h.settle(|ctx| ui(ctx, &mut m, false));
            let texts = h.texts(|ctx| ui(ctx, &mut m, false));
            assert!(texts.iter().any(|t| t == page.about), "{}: {texts:?}", page.name);
            match page.values().next() {
                Some((_, first)) => assert!(texts.iter().any(|t| t == first[0].get().label), "{}: {texts:?}", page.name),
                None => assert!(!engine_rows(page).is_empty(), "{} has nothing", page.name),
            }
            assert!(m.asks.is_empty(), "{:?}", m.asks);
        }
        assert!(PAGES.iter().all(|p| h.texts(|ctx| ui(ctx, &mut m, false)).iter().any(|t| t == p.name) || ["Camera", "Picture"].contains(&p.group)));
    }

    #[test]
    fn search_leaves_what_it_finds() {
        let h = Headless::new();
        let mut m = menu();
        (m.find, m.page) = ("streak".into(), PAGES.iter().position(|p| p.name == "Sandstorm").unwrap());
        h.settle(|ctx| ui(ctx, &mut m, false));
        let texts = h.texts(|ctx| ui(ctx, &mut m, false));
        assert!(texts.iter().any(|t| t == "Sand streaks") && !texts.iter().any(|t| t == "How far you see" || t == "Lamps"), "{texts:?}");
    }

    #[test]
    fn what_is_missing_from_the_look_is_told() {
        assert_eq!(lacking(26, true), None);
        assert!(lacking(3, true).unwrap().starts_with("3 of the 26"));
        assert!(lacking(26, false).unwrap().contains("Physical lighting is off"));
    }

    #[test]
    fn each_switch_is_told_once() {
        let all = switches();
        assert!(all.contains(&Turns::Row("vegas-materials")) && all.len() < PAGES.len());
        assert!(PAGES.iter().all(|p| p.turns == Turns::Always || all.contains(&p.turns)));
    }

    #[test]
    fn a_page_shows_the_engines_rows_that_go_with_it() {
        assert!(ENGINE.iter().all(|(name, rows)| PAGES.iter().any(|p| p.name == *name) && !rows.is_empty()));
        let h = Headless::new();
        let mut m = menu();
        m.page = PAGES.iter().position(|p| p.name == "Edges and Upscaling").unwrap();
        m.own = vec![
            Own { key: "a", label: "A list", names: Some((vec!["One".into(), "Two".into()], "One".into())), ..default() },
            Own { key: "b", label: "A slider", value: 0.5, slider: Some((0.0, 0.5, "Half".into())), ..default() },
            Own { key: "c", label: "A switch", why: Some("not here"), ..default() },
        ];
        h.settle(|ctx| ui(ctx, &mut m, false));
        let texts = h.texts(|ctx| ui(ctx, &mut m, false));
        for t in ["A list", "One", "A slider", "Half", "A switch"] {
            assert!(texts.iter().any(|x| x == t), "{t}: {texts:?}");
        }
        assert!(m.asks.is_empty(), "{:?}", m.asks);
    }

    /// Draws the menu as it looks to a file: `VEGAS_SHOTS=<folder>`.
    #[test]
    #[ignore = "writes pictures"]
    fn vegas_menu_pictures() {
        let Some(to) = std::env::var_os("VEGAS_SHOTS") else { return };
        let h = Headless::new();
        let mut m = menu();
        for name in ["Sandstorm", "Body Camera", "Volumetric Clouds", "Color Tables", "Ambient Light"] {
            m.page = PAGES.iter().position(|p| p.name == name).unwrap();
            h.settle(|ctx| ui(ctx, &mut m, true));
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, VIEW)), ..Default::default() };
            let out = h.ctx.run_ui(raw, |root| ui(root.ctx(), &mut m, true));
            let font = h.ctx.fonts(|f| f.image());
            let (w, hgt) = (VIEW.x as usize, VIEW.y as usize);
            let mut px = vec![[70.0f32, 62.0, 50.0]; w * hgt];
            for c in h.ctx.tessellate(out.shapes, 1.0) {
                let egui::epaint::Primitive::Mesh(mesh) = c.primitive else { continue };
                for t in mesh.indices.chunks(3) {
                    let v = [0, 1, 2].map(|i| mesh.vertices[t[i] as usize]);
                    let cross = |a: egui::Pos2, b: egui::Pos2, p: egui::Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
                    let area = cross(v[0].pos, v[1].pos, v[2].pos);
                    if area.abs() < 1.0e-6 {
                        continue;
                    }
                    let clip = c.clip_rect;
                    let lo = |f: fn(egui::Pos2) -> f32, l: f32| v.iter().map(|q| f(q.pos)).fold(f32::MAX, f32::min).max(l).floor().max(0.0) as usize;
                    let hi = |f: fn(egui::Pos2) -> f32, l: f32| v.iter().map(|q| f(q.pos)).fold(f32::MIN, f32::max).min(l).ceil().max(0.0) as usize;
                    for y in lo(|p| p.y, clip.min.y)..hi(|p| p.y, clip.max.y).min(hgt) {
                        for x in lo(|p| p.x, clip.min.x)..hi(|p| p.x, clip.max.x).min(w) {
                            let at = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                            let b = [cross(v[1].pos, v[2].pos, at), cross(v[2].pos, v[0].pos, at), cross(v[0].pos, v[1].pos, at)].map(|q| q / area);
                            if b.iter().any(|q| *q < 0.0) || !clip.contains(at) {
                                continue;
                            }
                            let mix = |f: &dyn Fn(&egui::epaint::Vertex) -> f32| (0..3).map(|i| b[i] * f(&v[i])).sum::<f32>();
                            let uv = [mix(&|q| q.uv.x) * font.size[0] as f32 - 0.5, mix(&|q| q.uv.y) * font.size[1] as f32 - 0.5];
                            let texel = |dx: usize, dy: usize| {
                                let (tx, ty) = ((uv[0].max(0.0) as usize + dx).min(font.size[0] - 1), (uv[1].max(0.0) as usize + dy).min(font.size[1] - 1));
                                f32::from(font.pixels[ty * font.size[0] + tx].a()) / 255.0
                            };
                            let (fx, fy) = (uv[0].max(0.0).fract(), uv[1].max(0.0).fract());
                            let cover = (texel(0, 0) * (1.0 - fx) + texel(1, 0) * fx) * (1.0 - fy) + (texel(0, 1) * (1.0 - fx) + texel(1, 1) * fx) * fy;
                            let a = mix(&|q| f32::from(q.color.a())) / 255.0 * cover;
                            let col = [mix(&|q| f32::from(q.color.r())), mix(&|q| f32::from(q.color.g())), mix(&|q| f32::from(q.color.b()))];
                            let p = &mut px[y * w + x];
                            (0..3).for_each(|i| p[i] = p[i] * (1.0 - a) + col[i] * cover);
                        }
                    }
                }
            }
            let file = std::fs::File::create(std::path::Path::new(&to).join(format!("menu-{}.png", name.replace(' ', "-")))).unwrap();
            let mut e = png::Encoder::new(file, w as u32, hgt as u32);
            e.set_color(png::ColorType::Rgb);
            let bytes: Vec<u8> = px.iter().flatten().map(|v| v.clamp(0.0, 255.0) as u8).collect();
            e.write_header().unwrap().write_image_data(&bytes).unwrap();
        }
    }
}
