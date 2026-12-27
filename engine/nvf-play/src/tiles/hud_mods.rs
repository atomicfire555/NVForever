//! What a mod's own HUD file (MUX Menu Redesign, tiles UIO adds to `HUDMainMenu`) asks that
//! the stock HUD never does [design]. Three marks, written by the engine and read by the
//! layout and the drawing; no stock tile gets one.
//!
//! - **Windows** ([`mark`]): every HUD `clipwindow` cuts the tiles under it that have
//!   `clips`, and no others [observed: menu-xml.md §3.1.1]. Without it a compass laid out
//!   over the whole turn stands across the screen.
//! - **Text zoom** ([`mark`]): a mod's HUD text is drawn at its `zoom` [observed: two
//!   screenshots of the original at 3840 x 2160 with MUX Menu Redesign, 2026-12-26: "HP" at
//!   zoom 90 stands 35 pixels high where zoom 100 gives 40, from the same top, and the
//!   weapon's name keeps its right edge at the file's place]. The Hardcore words are the
//!   stock file's and keep their full size at 75 [observed: hud.md §13].
//! - **The view's height** ([`anchor`]): the original's view is always 960 units high, so a
//!   mod may write a place as a plain number (`870` for a bar at the bottom) instead of
//!   working it out from `screen()`. At a HUD scale other than 100 % the HUD's view is
//!   960 / scale high (`fnv_game::ui_hud::write`), and such a piece is moved down with the
//!   edge it stands by, as the engine moves its own. Widths need none of this: a view's
//!   width differs from screen to screen, so files read it.

use fnv_ui::expr::{Arg, Op, OpKind};
use fnv_ui::input::{CLIP_WINDOW_BY_CLIPS, VIEW_DOWN, ZOOM_GLYPHS};
use fnv_ui::{Origin, TileId, TraitWriteSerial, Ui, Value};
use std::collections::HashMap;

/// The height every file's plain numbers are written for [observed: hud.md §14].
const VIEW: f64 = 960.0;
/// How far a piece may go past the border of its third before it takes the next one's edge,
/// so one that slides over a border does not jump [design].
const HOLD: f64 = 80.0;

/// What was found in the HUD's tree, kept while the tree stands as it is.
#[derive(Default)]
pub(super) struct HudMods {
    /// The tree and the HUD's shape the marks were last looked for in.
    marked: Option<(u64, u64)>,
    /// The same for `placed` and `pieces`.
    found: Option<(u64, u64)>,
    /// The engine's own pieces.
    placed: Vec<TileId>,
    /// The mods' pieces, each with the engine's piece it stands in, if any.
    pieces: Vec<(TileId, Option<TileId>)>,
    /// The write that gave each its `y` when it was first seen. A `y` a script writes after
    /// that is its own reckoning, from `screen()` as it stands (a marker over something in the
    /// world), and stays [design].
    first: HashMap<TileId, Option<TraitWriteSerial>>,
    /// The edge each keeps to: 0 the top, 0.5 the middle, 1 the bottom.
    edges: HashMap<TileId, f64>,
}

fn key(ui: &Ui) -> Option<(TileId, (u64, u64))> {
    let root = ui.menu(super::draw::HUD_MENU)?;
    Some((root, (ui.instance_id(), ui.root_shape(root))))
}

fn truthy(ui: &Ui, t: TileId, name: &str) -> bool {
    ui.tile(t).get(name).is_some_and(Value::truthy)
}

/// Whether a mod made this HUD tile: its own file, an injection, or a copy the engine or a
/// script made in one of theirs. The archive's own `hud_main_menu.xml` is no mod's, and a
/// template's copy is of the file it stands in.
pub(super) fn of_hud_mod(ui: &Ui, tile: TileId) -> bool {
    let mut at = Some(tile);
    let mut hud = false;
    let mut found = None;
    while let Some(t) = at {
        let tile = ui.tile(t);
        if found.is_none() && !matches!(tile.origin, Origin::Template | Origin::Code) {
            found = Some(tile.origin.mod_added());
        }
        hud = tile.parent.is_none() && tile.name.eq_ignore_ascii_case(super::draw::HUD_MENU);
        at = tile.parent;
    }
    hud && found == Some(true)
}

/// Mark the HUD's clip windows and its mods' zoomed texts. Walks the HUD once each time its
/// shape changes, so a tile injected or made from a template later is found.
pub(super) fn mark(ui: &mut Ui, kept: &mut HudMods) {
    let Some((root, now)) = key(ui) else { return };
    if kept.marked == Some(now) {
        return;
    }
    let (mut windows, mut texts) = (Vec::new(), Vec::new());
    let mut stack = vec![root];
    while let Some(t) = stack.pop() {
        let tile = ui.tile(t);
        if !tile.live {
            continue;
        }
        if tile.trait_index("clipwindow").is_some() && !truthy(ui, t, CLIP_WINDOW_BY_CLIPS) && of_hud_mod(ui, t) {
            windows.push(t);
        }
        if tile.kind == "text" && tile.trait_index("zoom").is_some() && !truthy(ui, t, ZOOM_GLYPHS) && of_hud_mod(ui, t) {
            texts.push(t);
        }
        // The stock words (hud.md §13).
        if !tile.name.eq_ignore_ascii_case("HardcoreMode") {
            stack.extend(tile.children.iter().copied());
        }
    }
    for t in windows {
        ui.set_trait(t, CLIP_WINDOW_BY_CLIPS, Value::Num(1.0));
    }
    for t in texts {
        ui.set_trait(t, ZOOM_GLYPHS, Value::Num(1.0));
    }
    // The marks are traits of their own: the shape after them is the one looked through.
    kept.marked = key(ui).map(|(_, now)| now);
}

/// What a place is worked out from, itself or through the traits it reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Reads {
    /// The view's height (`screen()`'s `height` or `resolutionconverter`), or the `y` of a
    /// piece the engine places: it follows the view by itself.
    view: bool,
    /// The engine's piece it stands in, taken off again: a place of the view's.
    off: bool,
}

impl Reads {
    fn and(self, other: Reads) -> Reads {
        Reads { view: self.view || other.view, off: self.off || other.off }
    }
}

/// One walk over what a place reads ([`Reads`]).
struct Walk<'a> {
    ui: &'a Ui,
    /// The pieces the engine places, and the one the place's tile stands in.
    placed: &'a [TileId],
    within: Option<TileId>,
    seen: Vec<(TileId, usize)>,
}

impl Walk<'_> {
    fn of_trait(&mut self, tile: TileId, name: &str) -> Reads {
        let is = |n: &str| name.eq_ignore_ascii_case(n);
        if tile == self.ui.screen() {
            return Reads { view: is("height") || is("resolutionconverter"), off: false };
        }
        if is("y") && self.placed.contains(&tile) {
            return Reads { view: self.within != Some(tile), off: false };
        }
        let Some(k) = self.ui.tile(tile).trait_index(name).filter(|&k| !self.seen.contains(&(tile, k))) else { return Reads::default() };
        self.seen.push((tile, k));
        let ui = self.ui;
        ui.tile(tile).traits[k].expr.as_deref().map_or_else(Reads::default, |ops| self.of_ops(tile, ops))
    }

    /// The operators in their order: what a condition switched off (`onlyif`) counts for
    /// nothing, as the file may write one place for the view's height and one without.
    fn of_ops(&mut self, me: TileId, ops: &[Op]) -> Reads {
        let mut reads = Reads::default();
        for op in ops {
            let on = |ui: &Ui| ui.eval(me, &[Op { kind: OpKind::Copy, arg: op.arg.clone() }], &mut 0).truthy();
            match op.kind {
                OpKind::OnlyIf if !on(self.ui) => reads = Reads::default(),
                OpKind::OnlyIfNot if on(self.ui) => reads = Reads::default(),
                OpKind::OnlyIf | OpKind::OnlyIfNot => {}
                OpKind::Copy => reads = self.of_arg(me, &op.arg),
                OpKind::Sub if self.is_within(me, &op.arg) => reads.off = true,
                _ => reads = reads.and(self.of_arg(me, &op.arg)),
            }
        }
        reads
    }

    fn of_arg(&mut self, me: TileId, arg: &Arg) -> Reads {
        match arg {
            Arg::Ref { src, name } => self.ui.resolve(me, src).map_or_else(Reads::default, |t| self.of_trait(t, name)),
            Arg::Seq(inner) => self.of_ops(me, inner),
            _ => Reads::default(),
        }
    }

    /// Whether `arg` is the `y` of the engine's piece the place stands in.
    fn is_within(&self, me: TileId, arg: &Arg) -> bool {
        match arg {
            Arg::Ref { src, name } => name.eq_ignore_ascii_case("y") && self.within.is_some() && self.ui.resolve(me, src) == self.within,
            Arg::Seq(inner) => matches!(inner.as_slice(), [one] if one.kind == OpKind::Copy && self.is_within(me, &one.arg)),
            _ => false,
        }
    }
}

/// The mods' pieces with a `y` of their own that may be a plain number of the 960-unit view,
/// each with the engine's piece it stands in: the HUD's children and those pieces' children.
fn pieces(ui: &Ui, placed: &[TileId], root: TileId) -> Vec<(TileId, Option<TileId>)> {
    let mut out = Vec::new();
    let mut add = |t: TileId, within: Option<TileId>| {
        if ui.is_live(t) && ui.tile(t).trait_index("y").is_some() && of_hud_mod(ui, t) {
            out.push((t, within));
        }
    };
    for &c in &ui.tile(root).children {
        if placed.contains(&c) {
            ui.tile(c).children.iter().for_each(|&inner| add(inner, Some(c)));
        } else {
            add(c, None);
        }
    }
    out
}

/// Whether the piece's place is a plain number of the view now. One inside the engine's piece
/// is only when it takes that piece's `y` off, else it stands from the piece.
fn is_plain(ui: &Ui, placed: &[TileId], (t, within): (TileId, Option<TileId>)) -> bool {
    let reads = Walk { ui, placed, within, seen: Vec::new() }.of_trait(t, "y");
    !reads.view && reads.off == within.is_some()
}

/// The edge a piece at `y` of the 960-unit view keeps to: the third of the view it stands in,
/// the engine's own pieces' rule but for one or two (`fnv_game::ui_hud::write`) [design].
/// `before` is the edge it kept until now, held a little past the border ([`HOLD`]).
fn edge(y: f64, before: Option<f64>) -> f64 {
    let third = VIEW / 3.0;
    if let Some(e) = before {
        // Its third's top: 0, 320 or 640.
        let top = 2.0 * third * e;
        if (e == 0.0 || y >= top - HOLD) && (e == 1.0 || y < top + third + HOLD) {
            return e;
        }
    }
    if y < third {
        0.0
    } else if y < 2.0 * third {
        0.5
    } else {
        1.0
    }
}

/// Write how far down each piece with a plain place goes at the HUD scale `scale`, after the
/// engine has placed its own; at 100 % nothing is moved.
pub(super) fn anchor(ui: &mut Ui, scale: f64, kept: &mut HudMods) {
    let scale = if scale.is_finite() { scale.max(0.1) } else { 1.0 };
    let more = VIEW / scale - VIEW;
    let write = |ui: &mut Ui, t: TileId, down: f64| {
        if ui.tile(t).get(VIEW_DOWN).map_or(0.0, Value::num) != down {
            ui.set_trait(t, VIEW_DOWN, Value::Num(down));
        }
    };
    let Some((root, now)) = key(ui) else { return };
    if kept.found != Some(now) {
        kept.placed = ui.tile(root).children.iter().copied().filter(|&c| ui.is_live(c) && fnv_game::ui_hud::places(&ui.tile(c).name)).collect();
        kept.pieces = pieces(ui, &kept.placed, root);
        kept.edges.retain(|&t, _| ui.is_live(t));
        kept.first.retain(|&t, _| ui.is_live(t));
        for &(t, _) in &kept.pieces {
            kept.first.entry(t).or_insert_with(|| ui.trait_write_serial(t, "y"));
        }
        kept.found = Some(now);
    }
    if more.abs() < 0.01 {
        for &(t, _) in &kept.pieces {
            write(ui, t, 0.0);
        }
        kept.edges.clear();
        return;
    }
    // A place that takes its parent's off, after the engine moved the parent.
    ui.update_values();
    let y = |ui: &Ui, t: TileId| ui.tile(t).get("y").map(Value::num).filter(|y| y.is_finite()).unwrap_or(0.0);
    for &(t, within) in &kept.pieces {
        // Asked each frame: a mod's switch may choose between two places.
        let down = if ui.trait_write_serial(t, "y") == kept.first.get(&t).copied().flatten() && is_plain(ui, &kept.placed, (t, within)) {
            let e = edge(y(ui, t) + within.map_or(0.0, |p| y(ui, p)), kept.edges.get(&t).copied());
            kept.edges.insert(t, e);
            e * more
        } else {
            kept.edges.remove(&t);
            0.0
        };
        write(ui, t, down);
    }
    // The marks are traits of their own: the shape after them is the one looked through.
    kept.found = key(ui).map(|(_, now)| now);
}

#[cfg(test)]
#[path = "hud_mods_tests.rs"]
mod tests;
