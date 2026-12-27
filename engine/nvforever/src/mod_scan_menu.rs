//! The mod scanner's window [fork only] (docs/design/mod-scan.md): F11 opens a list, over the
//! running game, of the installed mods that do not load or work in full because of NVForever,
//! with what is wrong with each. What nobody can tell apart from a mod's own fault stands on a
//! page of its own, and so do the plugin DLLs that need nothing done.
//!
//! `nvf_play::mod_scan` gathers the list while the game runs; the window only shows it, asks
//! for it anew each second while open, and copies it as text. It takes the screen as the
//! Vegas Shaders menu does (vegas_menu.rs): the world goes on, a fight does not close it.
use crate::preset_editor::{Screen, Taken};
use crate::tool_panel::ToolPanel;
use bevy::prelude::*;
use bevy_egui::egui::{self, Color32, RichText};
use bevy_egui::input::EguiWantsInput;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass};
use fnv_game::mod_scan::{Cause, Entry, Report};
use nvf_play::bindings::{Control, ModeInput};
use nvf_play::live_tool::LiveTool;
use nvf_play::script::ScriptState;
use nvf_play::tool_kit::look::{faint, shade, BRIGHT, DIM, EMPHASIS, NORMAL};
use nvf_play::tool_kit::theme::bold;

/// The window's name for `nvf_play::live_tool`.
const WHO: &str = "mod scanner";
/// How often an open window asks for the list again, in seconds.
const AGAIN: f32 = 1.0;

/// The window's pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Ours,
    Unsure,
    Fine,
}

/// The list as the window shows it.
#[derive(Debug, Default)]
struct Shown {
    /// The load order has been read; before that more is to come.
    loaded: bool,
    ours: Vec<Entry>,
    unsure: Vec<Entry>,
    built_in: Vec<String>,
    original_only: Vec<String>,
    /// All of it as text, for the clipboard.
    text: String,
}

impl Shown {
    fn of(report: Report, owner: &dyn Fn(&str) -> Option<String>) -> Shown {
        Shown {
            loaded: report.loaded,
            ours: report.by_mod(Cause::NvForever, owner),
            unsure: report.by_mod(Cause::Unsure, owner),
            text: report.lines(owner).join("\r\n"),
            built_in: report.built_in,
            original_only: report.original_only,
        }
    }
}

#[derive(Resource, Default)]
pub struct ModScanMenu {
    open: bool,
    page: Page,
    find: String,
    /// `None` until the scripts are ready.
    shown: Option<Shown>,
    /// When the list was last asked for, on the real clock.
    asked: Option<f32>,
    /// The Close button was pressed, and Copy.
    close: bool,
    copy: bool,
    copied: Option<bool>,
}

#[allow(clippy::too_many_arguments)]
fn toggle(
    input: ModeInput,
    screen: Screen,
    egui_input: Option<Res<EguiWantsInput>>,
    mut menu: ResMut<ModScanMenu>,
    mut live: ResMut<LiveTool>,
    mut panel: ResMut<ToolPanel>,
) {
    let pressed = input.just_pressed(Control::ModScanner);
    if !menu.open && !pressed {
        return;
    }
    let taken = screen.taken_by(&live, WHO, true);
    if !menu.open {
        if let Some(Taken { why, .. }) = taken {
            info!("mod scanner: not now ({why})");
            return;
        }
        let ModScanMenu { page, find, .. } = std::mem::take(&mut *menu);
        *menu = ModScanMenu { open: true, page, find, ..default() };
        panel.open = true;
        live.open(WHO);
        info!("mod scanner: open");
        return;
    }
    let typing = egui_input.is_some_and(|e| e.wants_keyboard_input());
    if !(taken.is_some() || menu.close || input.key_just_pressed(KeyCode::Escape) || pressed && !typing) {
        return;
    }
    (menu.open, panel.open) = (false, false);
    menu.shown = None;
    live.close();
    info!("mod scanner: closed");
}

/// The keys go to the search line while it has them.
fn note_typing(egui_input: Option<Res<EguiWantsInput>>, mut live: ResMut<LiveTool>) {
    let typing = live.who() == Some(WHO) && egui_input.is_some_and(|e| e.wants_keyboard_input());
    if live.who() == Some(WHO) && live.typing() != typing {
        live.set_typing(typing);
    }
}

/// Asks for the list, and copies it when that was pressed.
fn refresh(mut menu: ResMut<ModScanMenu>, script: Option<Res<ScriptState>>, time: Res<Time<Real>>) {
    if std::mem::take(&mut menu.copy) {
        let done = menu.shown.as_ref().is_some_and(|s| nvf_play::clipboard::write_text(&s.text));
        menu.copied = Some(done);
    }
    let now = time.elapsed_secs();
    if menu.asked.is_some_and(|t| now - t < AGAIN) {
        return;
    }
    menu.asked = Some(now);
    menu.shown = script.as_ref().and_then(|s| s.mod_scan()).map(|(report, scan)| Shown::of(report, &|f| scan.owner(f)));
}

/// Whether a mod is one the search asks for: its name, or a file or a word of what is wrong.
fn found(e: &Entry, find: &str) -> bool {
    e.name.to_lowercase().contains(find) || e.findings.iter().any(|(file, text)| file.to_lowercase().contains(find) || text.to_lowercase().contains(find))
}

/// The line under the title.
fn headline(shown: Option<&Shown>) -> String {
    let Some(s) = shown else { return "The scripts are still starting. The list comes when they are ready.".into() };
    let some = match s.ours.len() {
        0 if !s.loaded => return "Reading your load order...".into(),
        0 => "Nothing found so far that NVForever breaks.".to_string(),
        1 => "1 mod doesn't work in full because of NVForever.".to_string(),
        n => format!("{n} mods don't work in full because of NVForever."),
    };
    if s.loaded { some } else { format!("{some} Still reading your load order...") }
}

fn mods(ui: &mut egui::Ui, all: &[Entry], find: &str) {
    let rgb = nvf_play::interface::hud_rgb();
    let hits: Vec<&Entry> = all.iter().filter(|e| find.is_empty() || found(e, find)).collect();
    if hits.is_empty() {
        ui.label(RichText::new(if find.is_empty() { "Nothing here." } else { "Nothing here has that word." }).size(18.0).color(shade(rgb, DIM)));
    }
    for e in hits {
        ui.add_space(6.0);
        ui.label(RichText::new(&e.name).font(bold(21.0)).color(shade(rgb, BRIGHT)));
        let mut last = e.name.as_str();
        for (file, text) in &e.findings {
            // The file, where the mod's name does not say it already.
            if file != last {
                ui.label(RichText::new(file).size(16.0).color(shade(rgb, NORMAL)));
                last = file;
            }
            ui.add(egui::Label::new(RichText::new(text).size(18.0).color(shade(rgb, EMPHASIS))).wrap());
        }
    }
}

fn names(ui: &mut egui::Ui, title: &str, all: &[String], find: &str) {
    let rgb = nvf_play::interface::hud_rgb();
    let hits: Vec<&str> = all.iter().map(String::as_str).filter(|n| n.to_lowercase().contains(find)).collect();
    if hits.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.label(RichText::new(title).font(bold(20.0)).color(shade(rgb, EMPHASIS)));
    ui.add(egui::Label::new(RichText::new(hits.join(", ")).size(18.0).color(shade(rgb, NORMAL))).wrap());
}

/// Draws the window.
fn ui(ctx: &egui::Context, m: &mut ModScanMenu) {
    let rgb = nvf_play::interface::hud_rgb();
    let view = ctx.content_rect();
    let frame = egui::Frame::NONE.fill(Color32::from_black_alpha(232)).stroke(egui::Stroke::new(1.0, faint(rgb, 0.55))).inner_margin(14.0);
    egui::Window::new("Mod scanner")
        .id(egui::Id::new("nvf-mod-scanner"))
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .default_size([(view.width() * 0.6).clamp(620.0, 960.0), (view.height() * 0.75).min(760.0)])
        .min_size([560.0, 340.0])
        .max_size(view.size() - egui::vec2(20.0, 20.0))
        .default_pos(view.min + egui::vec2(50.0, 70.0))
        .frame(frame)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            ui.spacing_mut().button_padding = egui::vec2(10.0, 3.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Mod scanner").font(bold(28.0)).color(shade(rgb, BRIGHT)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    m.close |= ui.button(RichText::new("Close").size(18.0)).clicked();
                    m.copy |= ui.add_enabled(m.shown.is_some(), egui::Button::new(RichText::new("Copy the list").size(18.0))).clicked();
                });
            });
            ui.label(RichText::new(headline(m.shown.as_ref())).size(19.0).color(shade(rgb, EMPHASIS)));
            let counts = m.shown.as_ref().map_or([0; 3], |s| [s.ours.len(), s.unsure.len(), s.built_in.len() + s.original_only.len()]);
            ui.horizontal(|ui| {
                for ((page, name), n) in [(Page::Ours, "Because of NVForever"), (Page::Unsure, "Can't tell"), (Page::Fine, "Not counted")].into_iter().zip(counts) {
                    let on = m.page == page;
                    if ui.selectable_label(on, RichText::new(format!("{name} ({n})")).size(18.0).color(shade(rgb, if on { BRIGHT } else { NORMAL }))).clicked() {
                        m.page = page;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut m.find).hint_text(RichText::new("Search").size(18.0)).desired_width(170.0).font(egui::FontId::proportional(18.0)));
                });
            });
            ui.separator();
            // The line under it, or the window would grow by the rest each frame.
            let body = (ui.available_height() - 58.0).max(120.0);
            let find = m.find.trim().to_lowercase();
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), body), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(egui::vec2(ui.available_width(), body));
                egui::ScrollArea::vertical().id_salt(("mods", m.page as u8)).auto_shrink([false, false]).show(ui, |ui| {
                    let Some(s) = m.shown.as_ref() else { return };
                    match m.page {
                        Page::Ours => mods(ui, &s.ours, &find),
                        Page::Unsure => {
                            let why = "Something went wrong with these here, and nothing shows whether it also would in New Vegas itself.";
                            ui.add(egui::Label::new(RichText::new(why).size(18.0).color(shade(rgb, NORMAL))).wrap());
                            mods(ui, &s.unsure, &find);
                        }
                        Page::Fine => {
                            names(ui, "NVForever does the work of these itself", &s.built_in, &find);
                            names(ui, "These only repair or speed up New Vegas's own program, which isn't running here", &s.original_only, &find);
                        }
                    }
                });
            });
            ui.separator();
            let line = match m.copied {
                Some(true) => "Copied. Paste it anywhere with Ctrl+V.",
                Some(false) => "The list couldn't be copied. It is also written to the log when you quit.",
                None => "The list grows as you play. Faults a mod would also have in New Vegas are left out. F11 or Esc closes this.",
            };
            ui.add(egui::Label::new(RichText::new(line).size(16.0).color(shade(rgb, NORMAL))).wrap());
        });
}

fn draw(mut contexts: EguiContexts, tool: Res<ToolPanel>, mut menu: ResMut<ModScanMenu>) -> Result {
    if tool.ready() {
        ui(contexts.ctx_mut()?, &mut menu);
    }
    Ok(())
}

fn is_open(menu: Res<ModScanMenu>) -> bool {
    menu.open
}

pub struct ModScanMenuPlugin;

impl Plugin for ModScanMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ModScanMenu>()
            .init_resource::<LiveTool>()
            .add_systems(Update, (toggle, refresh.run_if(is_open)).chain().before(crate::tool_panel::attach))
            .add_systems(First, note_typing)
            .add_systems(EguiPrimaryContextPass, draw.after(crate::tool_panel::draw).run_if(is_open));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fnv_game::mod_scan::Finding;
    use nvf_play::tool_kit::headless::Headless;

    /// A made-up list.
    fn report() -> Report {
        let f = |file: &str, cause, text: &str| Finding { file: file.into(), cause, text: text.into() };
        Report {
            loaded: true,
            findings: vec![
                f("NVSE\\Plugins\\Example.dll", Cause::NvForever, "Its DLL isn't loaded, and NVForever has nothing in its place, so what it does is missing."),
                f("Town.esp", Cause::NvForever, "3 scripts use a command NVForever doesn't have, so those steps do nothing: ExampleCommand."),
                f("Town.esp", Cause::NvForever, "It asked whether Example is installed. You have Example.dll, but NVForever answers no, so it may switch parts of itself off."),
                f("NVSE\\Plugins\\Scripts\\gr_example.txt", Cause::Unsure, "This script file stopped with an error."),
            ],
            built_in: vec!["built.dll".into()],
            original_only: vec!["repair.dll".into()],
        }
    }

    fn owner(file: &str) -> Option<String> {
        (file == "nvse\\plugins\\example.dll").then(|| "Example mod".to_string())
    }

    fn menu() -> ModScanMenu {
        ModScanMenu { open: true, shown: Some(Shown::of(report(), &owner)), ..default() }
    }

    fn texts(h: &Headless, m: &mut ModScanMenu) -> String {
        h.settle(|ctx| ui(ctx, m));
        h.texts(|ctx| ui(ctx, m)).join("\n")
    }

    #[test]
    fn each_page_shows_its_own() {
        let (h, mut m) = (Headless::new(), menu());
        let ours = texts(&h, &mut m);
        assert!(ours.contains("2 mods don't work in full because of NVForever."), "{ours}");
        assert!(ours.contains("Example mod") && ours.contains("Example.dll") && ours.contains("ExampleCommand"), "{ours}");
        assert!(!ours.contains("gr_example") && !ours.contains("repair.dll"), "{ours}");
        m.page = Page::Unsure;
        let unsure = texts(&h, &mut m);
        assert!(unsure.contains("gr_example.txt") && !unsure.contains("ExampleCommand"), "{unsure}");
        m.page = Page::Fine;
        let fine = texts(&h, &mut m);
        assert!(fine.contains("built.dll") && fine.contains("repair.dll"), "{fine}");
    }

    #[test]
    fn the_search_leaves_what_it_finds() {
        let (h, mut m) = (Headless::new(), menu());
        m.find = "town".into();
        let t = texts(&h, &mut m);
        assert!(t.contains("Town.esp") && !t.contains("Example mod"), "{t}");
        m.find = "no such mod".into();
        assert!(texts(&h, &mut m).contains("Nothing here has that word."));
    }

    #[test]
    fn a_list_that_is_not_there_yet_does_not_say_all_is_well() {
        assert!(headline(None).contains("still starting"));
        assert_eq!(headline(Some(&Shown::default())), "Reading your load order...");
        assert!(headline(Some(&Shown { loaded: true, ..default() })).starts_with("Nothing found so far"));
        let part = Shown { loaded: false, ..Shown::of(report(), &owner) };
        assert!(headline(Some(&part)).ends_with("Still reading your load order..."));
    }

    #[test]
    fn the_copy_holds_the_whole_list() {
        let s = Shown::of(report(), &owner);
        assert!(["Example mod (Example.dll)", "Town.esp", "gr_example.txt"].iter().all(|t| s.text.contains(t)), "{}", s.text);
    }

    /// Draws the window to a file: `VEGAS_SHOTS=<folder>`.
    #[test]
    #[ignore = "writes pictures"]
    fn mod_scan_pictures() {
        let Some(to) = std::env::var_os("VEGAS_SHOTS") else { return };
        let (h, mut m) = (Headless::new(), menu());
        for (page, name) in [(Page::Ours, "ours"), (Page::Unsure, "unsure"), (Page::Fine, "fine")] {
            m.page = page;
            h.settle(|ctx| ui(ctx, &mut m));
            crate::tool_picture::write(&h, &std::path::Path::new(&to).join(format!("mod-scan-{name}.png")), |ctx| ui(ctx, &mut m));
        }
    }
}
