//! Subtitles over the speaker's head, for players who have the mod Floating Subtitles
//! (Nexus Mods `newvegas/mods/97304`) in their Data folder. The mod is an xNVSE plugin and
//! nothing else, and NVForever loads no plugin's code, so without this the mod did nothing.
//! This is our own drawing from the mod's public description and settings [documented: the
//! mod's Nexus page and its settings file's keys, read 2026-12-27; no code of the plugin was
//! read].
//!
//! - **On** when the plugin (`NVSE\Plugins\FloatingSubtitlesNVSE.dll`) or its settings file
//!   (`Config\FloatingSubtitlesNVSE.ini`) is in Data, off without: there is no row of ours,
//!   the mod's presence is the switch [design]. A script's write to the settings file (the
//!   mod's own configuration menu) is read at once ([`ModFiles::files_stamp`]).
//! - **What it takes**: the lines `crate::script_hud` would draw at the bottom of the screen
//!   (heard, outside the player's conversation, Overheard Subtitles on or forced). They
//!   leave the bottom of the screen; the log's `subtitle:` lines stay. The dialogue menu's
//!   own line is not touched.
//! - **Where**: `fHeadOffset` over the speaker's drawn head bone ([`SpeakerHeads`]), over
//!   the top of its hit volume while it is not drawn, over a talking activator's place. A
//!   line from nobody in this place (a narrator, a 2D sound) is centred near the bottom.
//! - **Off screen** (`iOffScreenHandling`): 0 at the screen's nearer side, `fOffScreenY`
//!   down it; 1 on a circle about the middle, in the speaker's direction; 2 not drawn
//!   [documented: the three modes; design: the side's margin and the circle's size].
//! - **Distance**: full to `fFadeStartDistance`, gone at `fMaxDistance`.
//!   `bRequireLOS`: only while nothing stands between the eye and the head.
//! - **Two that overlap**: the farther one moves up, at most `fOverlapMaxShiftNorm` of the
//!   screen's height.
//!
//! Log lines: `floating subtitles: on (…)`, `floating subtitles: off`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::image::CompressedImageFormatSupport;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fnv_font::Line;
use fnv_game::mod_files::ModFiles;
use fnv_sim::FormId;
use nvf_assets::GameData;

use crate::interface::{amber, plain_font, u, Face, FONT_FILES};
use crate::script::ScriptState;
use crate::script_hud::ScriptHud;
use crate::sim::SimState;
use crate::{space, PlayState, PlayerCamera};

/// The plugin's file; its being there turns the drawing on.
pub const PLUGIN: &str = "NVSE\\Plugins\\FloatingSubtitlesNVSE.dll";
/// Its settings file: where GetINIFloat and the mod's menu look [documented: GECK wiki
/// GetINIFloat, `Data\Config`], and beside the plugin.
pub const INIS: [&str; 2] = ["Config\\FloatingSubtitlesNVSE.ini", "NVSE\\Plugins\\FloatingSubtitlesNVSE.ini"];

/// The side margin of a line kept at the screen's edge, and the circle's radius for
/// `iOffScreenHandling` 1, as parts of the view's height [design].
const EDGE: f32 = 0.03;
const CIRCLE: f32 = 0.35;
/// Strength steps: a line is set out again only when its strength moves a step [design].
const STEPS: f32 = 16.0;
/// Over a talking activator's place, or a speaker with no body yet (game units) [design:
/// a standing head].
const NO_BODY_HEIGHT: f32 = 110.0;

/// What a line does while its speaker is off the screen (`iOffScreenHandling`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffScreen {
    Clamp,
    Circle,
    Hide,
}

/// The mod's settings, at its defaults [documented: the settings file's keys and values,
/// version 1.0.2].
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub head_offset: f32,
    pub max_distance: f32,
    pub fade_start: f32,
    pub require_los: bool,
    pub off_screen: OffScreen,
    pub off_screen_y: f32,
    /// The game's font by its number, 1 to 8.
    pub font: usize,
    /// The letters' size in parts of the font's own (`fFontSize` percent, `fSubtitleScale`).
    pub scale: f32,
    pub floating_wrap: f32,
    pub center_wrap: f32,
    pub names: bool,
    /// How long a new line takes to come in; 0 at once.
    pub fade_in: f32,
    pub resolve_overlap: bool,
    pub overlap_shift: f32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            head_offset: 15.0,
            max_distance: 2048.0,
            fade_start: 1536.0,
            require_los: false,
            off_screen: OffScreen::Clamp,
            off_screen_y: 0.85,
            font: 3,
            scale: 0.8,
            floating_wrap: 400.0,
            center_wrap: 700.0,
            names: true,
            fade_in: 0.08,
            resolve_overlap: true,
            overlap_shift: 0.2,
        }
    }
}

impl Config {
    /// The settings in a file's text: `key = value` lines of any section, a `;` or `#`
    /// starting a comment; a key that is missing or no number keeps its default.
    pub fn parse(text: &str) -> Config {
        let mut keys: HashMap<String, f32> = HashMap::new();
        for line in text.lines() {
            let line = line.trim_start_matches('\u{feff}').split([';', '#']).next().unwrap_or_default();
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim().trim_matches('"');
            let v = match v.to_ascii_lowercase().as_str() {
                "true" => Some(1.0),
                "false" => Some(0.0),
                v => v.parse::<f32>().ok(),
            };
            if let Some(v) = v.filter(|v| v.is_finite()) {
                keys.insert(k.trim().to_ascii_lowercase(), v);
            }
        }
        let d = Config::default();
        let get = |k: &str| keys.get(k).copied();
        let on = |k: &str, d: bool| get(k).map_or(d, |v| v != 0.0);
        let size = get("ffontsize").unwrap_or(80.0) / 100.0 * get("fsubtitlescale").unwrap_or(1.0);
        Config {
            head_offset: get("fheadoffset").unwrap_or(d.head_offset),
            max_distance: get("fmaxdistance").unwrap_or(d.max_distance).max(0.0),
            fade_start: get("ffadestartdistance").unwrap_or(d.fade_start).max(0.0),
            require_los: on("brequirelos", d.require_los),
            off_screen: match get("ioffscreenhandling").map(|v| v as i32) {
                Some(1) => OffScreen::Circle,
                Some(2) => OffScreen::Hide,
                _ => OffScreen::Clamp,
            },
            off_screen_y: get("foffscreeny").unwrap_or(d.off_screen_y).clamp(0.05, 0.95),
            font: get("ifont").map_or(d.font, |v| v as usize).clamp(1, 8),
            scale: size.clamp(0.2, 4.0),
            floating_wrap: get("ffloatingwrapwidth").unwrap_or(d.floating_wrap).max(100.0),
            center_wrap: get("fcenterwrapwidth").unwrap_or(d.center_wrap).max(100.0),
            names: on("bshowspeakername", d.names),
            fade_in: if on("bfadeinnewsubtitles", true) { get("fnewsubtitlefadeseconds").unwrap_or(d.fade_in).clamp(0.0, 5.0) } else { 0.0 },
            resolve_overlap: on("bresolvesubtitleoverlap", d.resolve_overlap),
            overlap_shift: get("foverlapmaxshiftnorm").unwrap_or(d.overlap_shift).clamp(0.0, 1.0),
        }
    }

    /// A line's strength `distance` from the eye: full to the fade's start, gone (`None`)
    /// at the far distance.
    pub fn strength(&self, distance: f32) -> Option<f32> {
        if distance >= self.max_distance {
            return None;
        }
        let from = self.fade_start.min(self.max_distance);
        Some(1.0 - ((distance - from) / (self.max_distance - from).max(1.0)).clamp(0.0, 1.0))
    }

    /// Where a line stands (parts of the screen from its top left) for a head at `s`, which
    /// is `front` of the camera or behind; `aspect` the screen's width by its height.
    /// `None`: not drawn.
    pub fn spot(&self, s: Vec2, front: bool, aspect: f32) -> Option<Vec2> {
        let on = front && (0.0..=1.0).contains(&s.x) && (0.0..=1.0).contains(&s.y);
        if on {
            return Some(s);
        }
        match self.off_screen {
            OffScreen::Hide => None,
            OffScreen::Clamp => {
                let side = EDGE / aspect.max(0.1);
                Some(Vec2::new(if s.x < 0.5 { side } else { 1.0 - side }, self.off_screen_y))
            }
            OffScreen::Circle => {
                let d = Vec2::new((s.x - 0.5) * aspect, s.y - 0.5).normalize_or(Vec2::Y) * CIRCLE;
                Some(Vec2::new(0.5 + d.x / aspect.max(0.1), 0.5 + d.y))
            }
        }
    }
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static NAMES: AtomicBool = AtomicBool::new(false);

/// Whether the lines outside the conversation are drawn here and not at the bottom of the
/// screen.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Whether a line opens with its speaker's name (`bShowSpeakerName`).
pub fn names() -> bool {
    NAMES.load(Ordering::Relaxed)
}

/// A line to draw, as `crate::script_hud` chose it.
#[derive(Debug, Clone, PartialEq)]
pub struct FloatLine {
    /// The speaker's reference.
    pub speaker: u32,
    /// Where the line is heard: the speaker, or a talking activator it is said through.
    pub place: u32,
    /// The words, opened by the speaker's name when [`names`].
    pub text: String,
    /// Heard from nowhere in this place: centred near the bottom.
    pub centred: bool,
}

/// The drawn heads of the actors saying a line (game space), by reference: written by the
/// renderer every frame.
#[derive(Resource, Default, Debug, Clone, PartialEq)]
pub struct SpeakerHeads(pub HashMap<u32, [f32; 3]>);

/// The mod's settings while it is installed.
#[derive(Resource, Default, Debug)]
pub struct FloatingSubtitles {
    pub config: Option<Config>,
    stamp: Option<(u64, u64, u64)>,
}

pub struct FloatingSubtitlesPlugin;

impl Plugin for FloatingSubtitlesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FloatingSubtitles>()
            .init_resource::<SpeakerHeads>()
            .add_systems(Update, (settings, draw).chain().in_set(crate::PlaySet::Ui));
    }
}

/// The settings of the mod in `files`, `None` when neither its plugin nor its settings file
/// is there.
fn installed(files: &ModFiles) -> Option<Config> {
    let ini = INIS.iter().find_map(|p| files.data_text(p));
    if ini.is_none() && !fnv_game::mod_files::exists(PLUGIN) {
        return None;
    }
    Some(ini.map_or_else(Config::default, |t| Config::parse(&t)))
}

/// Read the settings again whenever a mod's file changed.
fn settings(script: Option<Res<ScriptState>>, mut state: ResMut<FloatingSubtitles>) {
    let Some(rt) = script.as_deref().and_then(|s| s.rt.as_ref()) else { return };
    let stamp = rt.game.mod_files.files_stamp();
    if state.stamp == Some(stamp) {
        return;
    }
    state.stamp = Some(stamp);
    let config = installed(&rt.game.mod_files);
    if config == state.config {
        return;
    }
    match &config {
        Some(c) => info!("floating subtitles: on ({c:?})"),
        None => info!("floating subtitles: off"),
    }
    ACTIVE.store(config.is_some(), Ordering::Relaxed);
    NAMES.store(config.as_ref().is_some_and(|c| c.names), Ordering::Relaxed);
    state.config = config;
}

/// A line as set out on the screen.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    line: FloatLine,
    /// Its strength in [`STEPS`].
    step: u8,
}

/// Its root node: a point on the screen with the words about it.
#[derive(Component)]
struct FloatRoot;

/// The lines of `text` in `face`, wrapped to `width` interface units on the screen at
/// `scale`.
fn set_out(face: &Face, text: &str, width: f32, scale: f32) -> Vec<Line> {
    face.font.lines(text.trim(), Some(width / scale.max(0.01)))
}

/// Move each box up until it is clear of those before it, by at most `most`; the boxes in
/// drawing order (the nearest speaker's first, which stays). Returns each one's move.
pub fn resolve_overlaps(boxes: &[Rect], most: f32) -> Vec<f32> {
    let mut placed: Vec<Rect> = Vec::with_capacity(boxes.len());
    let mut moves = Vec::with_capacity(boxes.len());
    for b in boxes {
        let mut up = 0.0f32;
        // Every placed box can push it once more, so this ends.
        for _ in 0..=placed.len() {
            let at = Rect { min: b.min - Vec2::Y * up, max: b.max - Vec2::Y * up };
            let Some(hit) = placed.iter().find(|p| p.min.x < at.max.x && at.min.x < p.max.x && p.min.y < at.max.y && at.min.y < p.max.y) else { break };
            up += at.max.y - hit.min.y;
        }
        let up = up.clamp(0.0, most.max(0.0));
        placed.push(Rect { min: b.min - Vec2::Y * up, max: b.max - Vec2::Y * up });
        moves.push(up);
    }
    moves
}

/// Whether nothing stands between the eye and a point (game space) but actors.
fn in_sight(phys: &mut crate::phys::PhysState, eye: [f32; 3], at: [f32; 3]) -> bool {
    let to = [at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]];
    let distance = to.iter().map(|v| v * v).sum::<f32>().sqrt();
    let filter = crate::aim_assist::sight_filter(None, phys.npcs.keys().copied());
    phys.ray(eye, to, distance, filter).is_none_or(|h| matches!(h.owner, fnv_phys::Owner::Actor { .. } | fnv_phys::Owner::Character { .. }))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw(
    mut commands: Commands,
    (floating, heads, hud, script, sim): (Res<FloatingSubtitles>, Res<SpeakerHeads>, Option<Res<ScriptHud>>, Option<Res<ScriptState>>, Option<Res<SimState>>),
    (player, mut phys): (Option<Res<crate::player::Player>>, Option<ResMut<crate::phys::PhysState>>),
    (state, real): (Res<State<PlayState>>, Res<Time<Real>>),
    cameras: Query<(&Camera, &GlobalTransform), With<PlayerCamera>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    (data, formats, mut images): (Option<Res<GameData>>, Option<Res<CompressedImageFormatSupport>>, ResMut<Assets<Image>>),
    mut font: Local<crate::interface::Kept<(usize, Face)>>,
    mut since: Local<HashMap<(u32, String), f32>>,
    mut last: Local<Vec<(Shown, Entity)>>,
) {
    let mut wanted: Vec<(Shown, Vec2)> = Vec::new();
    let mut size = Vec2::ONE;
    'lines: {
        let (Some(config), Some(hud), Some(sim)) = (floating.config.as_ref(), hud.as_deref(), sim.as_deref()) else { break 'lines };
        let Some(game) = script.as_deref().and_then(|s| s.rt.as_ref()).map(|rt| &rt.game) else { break 'lines };
        // Not over a menu, nor before anything is said.
        if !matches!(*state.get(), PlayState::Playing) || game.speech.is_empty() {
            break 'lines;
        }
        let lines = crate::script_hud::floating_lines(hud, game, sim, player.as_deref());
        if lines.is_empty() {
            break 'lines;
        }
        let (Ok((cam, ct)), Ok(window)) = (cameras.single(), windows.single()) else { break 'lines };
        size = window.size();
        let aspect = size.x / size.y.max(1.0);
        let eye = space::to_game(ct.translation());
        let eye = [eye[0], eye[1], eye[2]];
        // One font at a time: the settings name another only from the mod's menu.
        if font.get().is_some_and(|(n, _)| *n != config.font) {
            *font = Default::default();
        }
        let bc = crate::interface::bc_supported(formats.as_deref());
        let (_, face) = font.get_or_make(|| (config.font, crate::interface::screen_face(FONT_FILES[config.font - 1], plain_font(20.0, 10.0), data.as_deref(), &mut images, bc)));
        // Each line with its place and strength, the nearest speaker's first.
        let mut placed: Vec<(f32, FloatLine, Vec2, f32)> = Vec::new();
        for line in lines {
            if line.centred {
                placed.push((0.0, line, Vec2::new(0.5, config.off_screen_y), 1.0));
                continue;
            }
            let head = heads.0.get(&line.place).copied().map(|h| [h[0], h[1], h[2] + config.head_offset]);
            let volume = || phys.as_deref().and_then(|p| p.world.actor_volume(line.place)).map(|v| [v.feet[0], v.feet[1], v.feet[2] + v.height + config.head_offset]);
            let stood = || crate::voice::speaker_place(sim, FormId(line.place)).map(|(_, p)| [p[0], p[1], p[2] + if line.place == line.speaker { NO_BODY_HEIGHT } else { 0.0 } + config.head_offset]);
            let Some(at) = head.or_else(volume).or_else(stood) else { continue };
            let distance = space::to_bevy(at).distance(ct.translation());
            let Some(strength) = config.strength(distance) else { continue };
            if config.require_los && !phys.as_deref_mut().is_none_or(|p| in_sight(p, eye, at)) {
                continue;
            }
            let Some((s, front)) = crate::world_marks::on_screen(cam, ct, size, at) else { continue };
            let Some(s) = config.spot(s, front, aspect) else { continue };
            placed.push((distance, line, s, strength));
        }
        placed.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Their boxes on the screen, kept inside it, and off each other.
        let unit = crate::interface::unit_scale() * config.scale;
        let pitch = face.font.size.max(8.0);
        let mut boxes = Vec::with_capacity(placed.len());
        for (_, line, s, _) in placed.iter_mut() {
            let rows = set_out(face, &line.text, if line.centred { config.center_wrap } else { config.floating_wrap }, config.scale);
            let half = rows.iter().fold(0.0f32, |w, l| w.max(l.width)) / 2.0 * unit;
            let height = rows.len() as f32 * pitch * unit;
            let p = *s * size;
            let x = if 2.0 * half < size.x { p.x.clamp(half, size.x - half) } else { size.x / 2.0 };
            let y = p.y.clamp(height.min(size.y), size.y);
            *s = Vec2::new(x, y) / size;
            boxes.push(Rect { min: Vec2::new(x - half, y - height), max: Vec2::new(x + half, y) });
        }
        if config.resolve_overlap {
            for ((_, _, s, _), up) in placed.iter_mut().zip(resolve_overlaps(&boxes, config.overlap_shift * size.y)) {
                s.y -= up / size.y;
            }
        }
        let now = real.elapsed_secs();
        since.retain(|(who, text), _| placed.iter().any(|(_, l, _, _)| l.speaker == *who && l.text == *text));
        for (_, line, s, strength) in placed {
            let from = *since.entry((line.speaker, line.text.clone())).or_insert(now);
            let come = if config.fade_in > 0.0 { ((now - from) / config.fade_in).clamp(0.0, 1.0) } else { 1.0 };
            wanted.push((Shown { line, step: (strength * come * STEPS).round() as u8 }, s));
        }
    }
    if wanted.is_empty() {
        since.clear();
    }
    let relettered = font.get().is_some() && font.stale();
    let same = !relettered && wanted.len() == last.len() && wanted.iter().zip(last.iter()).all(|(a, b)| a.0 == b.0);
    if same {
        for ((_, s), (_, e)) in wanted.iter().zip(last.iter()) {
            commands.entity(*e).insert(root_node(*s, size));
        }
        return;
    }
    for (_, e) in last.drain(..) {
        commands.entity(e).try_despawn();
    }
    let (Some(config), Some((_, face))) = (floating.config.as_ref(), font.get()) else { return };
    let _hud = crate::interface::hud_units();
    let base = crate::interface::line_base(face);
    let pitch = face.font.size.max(8.0);
    for (shown, s) in wanted {
        let rows = set_out(face, &shown.line.text, if shown.line.centred { config.center_wrap } else { config.floating_wrap }, config.scale);
        let color = amber(255.0).with_alpha(f32::from(shown.step) / STEPS);
        let root = commands
            .spawn((FloatRoot, crate::safe_zone::SafeZoneIgnore, root_node(s, size), UiTransform::from_scale(Vec2::splat(config.scale)), GlobalZIndex(3)))
            .with_children(|p| {
                // The last row's foot at the point.
                let top = -(rows.len() as f32) * pitch;
                for (i, row) in rows.iter().enumerate() {
                    crate::interface::set_line(p, face, row, -row.width / 2.0, top + i as f32 * pitch + base, color);
                }
            })
            .id();
        last.push((shown, root));
    }
}

/// A line's root: a zero-size node at its point on the screen.
fn root_node(s: Vec2, size: Vec2) -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(s.x * size.x), top: Val::Px(s.y * size.y), width: u(0.0), height: u(0.0), ..default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_file_is_read_whatever_its_section_and_a_missing_key_keeps_its_default() {
        assert_eq!(Config::parse(""), Config::default());
        let c = Config::parse("\u{feff}[Any]\r\nfHeadOffset = 20 ; over the head\r\nIOFFSCREENHANDLING=2\r\nfFontSize=100\r\nfSubtitleScale=1.5\r\nbShowSpeakerName=0\r\nbFadeInNewSubtitles=0\r\niFont=99\r\nfMaxDistance=oops\r\n");
        assert_eq!((c.head_offset, c.off_screen, c.scale, c.names, c.fade_in), (20.0, OffScreen::Hide, 1.5, false, 0.0));
        assert_eq!((c.font, c.max_distance), (8, 2048.0));
    }

    #[test]
    fn a_line_fades_from_the_start_distance_and_is_gone_at_the_far_one() {
        let c = Config::default();
        assert_eq!((c.strength(0.0), c.strength(1536.0), c.strength(1792.0), c.strength(2048.0)), (Some(1.0), Some(1.0), Some(0.5), None));
        let odd = Config { fade_start: 5000.0, ..c };
        assert_eq!(odd.strength(2047.0), Some(1.0));
    }

    #[test]
    fn a_speaker_off_the_screen_keeps_its_line_as_the_settings_say() {
        let at = |mode| Config { off_screen: mode, ..Config::default() };
        // On the screen: at the head, whatever the mode.
        assert_eq!(at(OffScreen::Hide).spot(Vec2::new(0.2, 0.3), true, 2.0), Some(Vec2::new(0.2, 0.3)));
        assert_eq!(at(OffScreen::Hide).spot(Vec2::new(1.2, 0.3), true, 2.0), None);
        // Behind the camera is off the screen too.
        let s = at(OffScreen::Clamp).spot(Vec2::new(0.4, 0.5), false, 2.0).unwrap();
        assert!(s.x < 0.05 && (s.y - 0.85).abs() < 1e-6, "{s}");
        let s = at(OffScreen::Clamp).spot(Vec2::new(1.4, 0.5), true, 2.0).unwrap();
        assert!(s.x > 0.95, "{s}");
        let s = at(OffScreen::Circle).spot(Vec2::new(1.5, 0.5), true, 2.0).unwrap();
        assert!((s.x - (0.5 + CIRCLE / 2.0)).abs() < 1e-5 && (s.y - 0.5).abs() < 1e-5, "{s}");
    }

    #[test]
    fn the_farther_of_two_overlapping_lines_moves_up_within_the_limit() {
        let r = |x: f32, y: f32| Rect { min: Vec2::new(x, y), max: Vec2::new(x + 100.0, y + 20.0) };
        assert_eq!(resolve_overlaps(&[r(0.0, 100.0), r(50.0, 110.0), r(300.0, 100.0)], 200.0), vec![0.0, 30.0, 0.0]);
        // The third is pushed over both.
        assert_eq!(resolve_overlaps(&[r(0.0, 100.0), r(0.0, 90.0), r(0.0, 95.0)], 200.0), vec![0.0, 10.0, 35.0]);
        assert_eq!(resolve_overlaps(&[r(0.0, 100.0), r(0.0, 110.0)], 5.0), vec![0.0, 5.0]);
    }
}
