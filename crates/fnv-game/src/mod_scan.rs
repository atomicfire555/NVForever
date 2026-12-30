//! Which of the player's mods do not load or work in full because of NVForever, for the
//! in-game mod scanner (docs/design/mod-scan.md) [fork only].
//!
//! The engine already meets every such gap while it loads and runs the scripts. This module
//! gathers them per mod file and asks one question of each: would the original game, with its
//! script extenders, have met it too? Three answers [design]:
//!
//! - **NVForever's** ([`Cause::NvForever`]): the original has what the mod asks for and
//!   NVForever does not. A plugin DLL that is installed and stands for nothing NVForever built;
//!   a script command the catalogue names and nothing here answers; compiled script the decoder
//!   cannot read; a mod told that an installed DLL is not there; a menu piece whose menu opened
//!   without it.
//! - **Not certain** ([`Cause::Unsure`]): something went wrong here and nothing shows whether it
//!   would there (a script file NVForever's compiler refuses, say). Kept apart.
//! - **The mod's own**: left out. A plugin whose master is missing, a file no archive holds, a
//!   script whose source names something that is not there while its compiled form was read
//!   whole: the original has no more to go on than NVForever.
//!
//! The words name plugins, files and commands, never a script's text (LEGAL.md): the
//! compiler's own messages may quote a line, so only their kind and line number are used.
//! What a mod does wrongly without any of these signs is not found.

use crate::connections::{callees, name_status, opcode_status, Callee, Status};
use crate::plugin_questions::Question;
use crate::script_runner::SrRun;
use crate::trace::{Event, EventKind};
use crate::GameData;
use fnv_script::{FunctionTable, Program};
use fnv_sim::FormId;
use fnv_ui::uio::{Report as UioReport, Target};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The first opcode an extender may give a command [documented: script-functions.md §2]:
/// below it every opcode is the game's own.
const FIRST_EXTENDER_OPCODE: u16 = 0x1400;
/// How many frames a menu has to be open before what is missing from it counts [design: its
/// pieces go in when it is built, in the frame it opens].
const MENU_FRAMES: u32 = 3;
/// How many names one line gives; the rest are counted.
const NAMES: usize = 40;

/// Whose doing a finding is (module notes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cause {
    NvForever,
    Unsure,
}

/// One thing that does not work, of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The mod's file as a path under Data, spelled as met.
    pub file: String,
    pub cause: Cause,
    pub text: String,
}

/// What NVForever has for an extender plugin's DLL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dll {
    /// NVForever does its work itself.
    BuiltIn,
    /// NVForever does its work itself, once a row of the settings is on.
    Row(&'static str),
    /// It repairs, speeds up or watches over the original program, which is not what runs here.
    OriginalOnly,
    /// Nothing here stands for it.
    Missing,
}

/// The DLLs NVForever has something for, by file name without `.dll`, lower case. Every other
/// one is [`Dll::Missing`]: no plugin DLL is ever loaded (extender-compat.md §2) [design: the
/// built ones are those with a spec note or a module of their own, named beside each group;
/// the original-only ones are known as crash, memory, speed or old-renderer repairs, and so is
/// any whose name ends in "fix" or "fixes" ([`dll`])].
const DLLS: &[(&str, Dll)] = &[
    // Script functions built by name (docs/spec-notes/ext-*.md, jip-*.md; vm::jip::PLUGINS).
    ("jip_nvse", Dll::BuiltIn),
    ("johnnyguitar", Dll::BuiltIn),
    ("showoffnvse", Dll::BuiltIn),
    ("supnvse", Dll::BuiltIn),
    ("knvse", Dll::BuiltIn),
    ("hnvse", Dll::BuiltIn),
    ("anhnvse", Dll::BuiltIn),
    ("itr-nvse", Dll::BuiltIn),
    ("oneoneoneone", Dll::BuiltIn),
    ("vheyes-nvse", Dll::BuiltIn),
    ("vanillapluginsplus", Dll::BuiltIn),
    ("climatecontrol", Dll::BuiltIn),
    ("lutana_nvse", Dll::BuiltIn),
    ("ttw_nvse", Dll::BuiltIn),
    ("nvse_stewie_tweaks", Dll::BuiltIn),
    ("newvegasdrivables", Dll::BuiltIn),
    // Menus and files the engine reads itself (menu-xml.md, mcm.md, sound-extender.md,
    // base-object-swapper.md, ext-small.md, audio.md §19, console.md).
    ("mcm", Dll::BuiltIn),
    ("ui_organizer", Dll::BuiltIn),
    ("yui", Dll::BuiltIn),
    ("modernminimap", Dll::BuiltIn),
    ("highreslocalmaps", Dll::BuiltIn),
    ("improved_console", Dll::BuiltIn),
    ("nvse_console_clipboard", Dll::BuiltIn),
    ("controller support", Dll::BuiltIn),
    ("baseobjectswapper", Dll::BuiltIn),
    ("soundextender", Dll::BuiltIn),
    ("moonlightnvse", Dll::BuiltIn),
    ("cloudupgrade", Dll::BuiltIn),
    ("betterflashlightnvse", Dll::BuiltIn),
    ("bettercaravan", Dll::BuiltIn),
    ("bulletsnap", Dll::BuiltIn),
    ("manonfirenvse", Dll::BuiltIn),
    // Lines over the speakers' heads (nvf-play's floating_subtitles.rs).
    ("floatingsubtitlesnvse", Dll::BuiltIn),
    // Cover that breaks (nvf-play's cover.rs; what is not built: docs/design/breakable-cover.md §6).
    ("nvdestruction", Dll::BuiltIn),
    // nvf-play's plugin_ports (docs/spec-notes/plugin-ports.md).
    ("hitreactionnvse", Dll::BuiltIn),
    ("involuntarydischargenvse", Dll::BuiltIn),
    ("nvse_debug_lockpick", Dll::BuiltIn),
    ("penetrateandricochet", Dll::BuiltIn),
    ("playerphysics", Dll::BuiltIn),
    ("powerarmorvoice", Dll::BuiltIn),
    ("simplefogremover", Dll::BuiltIn),
    ("thatplugin-nvse", Dll::BuiltIn),
    ("xraykillcamcancel", Dll::BuiltIn),
    ("xraykillcamnvse", Dll::BuiltIn),
    // The engine's own: the console's Tab (console.md) and the book menu (book_menu.rs).
    ("nvse_console_autocomplete", Dll::BuiltIn),
    ("bookmenurestored", Dll::BuiltIn),
    // Its falling snow and rain (nvforever's frontier_weather.rs; plugin-ports.md).
    ("thefrontier", Dll::BuiltIn),
    // This fork's own port (docs/design/vegas-shaders.md).
    ("vegasshaders", Dll::BuiltIn),
    // docs/settings-reference.md `npc-diagonal-movement`, off by default.
    ("diagonalnpc", Dll::Row("NPC diagonal movement")),
    // The original program's crashes, memory, speed and renderer.
    ("nvtf", Dll::OriginalOnly),
    ("nvhr", Dll::OriginalOnly),
    ("nvac", Dll::OriginalOnly),
    ("mlf", Dll::OriginalOnly),
    // "fixing various engine bugs and improving performance for the Frontier" [observed: the
    // description Windows shows in the file's properties]: faults of the original program.
    ("frontier_tweaks", Dll::OriginalOnly),
    ("onetweak", Dll::OriginalOnly),
    ("crashlogger", Dll::OriginalOnly),
    ("engineoptimizations", Dll::OriginalOnly),
    ("sr_new_vegas_stutter_remover", Dll::OriginalOnly),
    ("celloffsetgenerator", Dll::OriginalOnly),
    ("psycho_engine_fixes_helper", Dll::OriginalOnly),
    ("highresbloom", Dll::OriginalOnly),
    ("highreswaterdepth", Dll::OriginalOnly),
    ("vanillaplusterrain", Dll::OriginalOnly),
    ("townrt16", Dll::OriginalOnly),
    ("supdatechecker", Dll::OriginalOnly),
    ("fogculling", Dll::OriginalOnly),
    ("fallout shader loader", Dll::OriginalOnly),
    // The editor's.
    ("zegaryhax", Dll::OriginalOnly),
];

/// Names plugins register that their file names do not give [documented: ext-version.md §2a],
/// with the file name as in [`DLLS`].
const REGISTERED: &[(&str, &str)] = &[
    ("cobbcrashlogger", "crashlogger"),
    ("exteriorfogremover", "simplefogremover"),
    ("consoleclipboard", "nvse_console_clipboard"),
    ("nvacnewvegasanticrash", "nvac"),
    ("srnewvegasstutterremover", "sr_new_vegas_stutter_remover"),
];

/// What NVForever has for a DLL file: the table's word, else a repair by its name, else nothing.
pub fn dll(file: &str) -> Dll {
    let s = stem(file);
    let by_name = if s.ends_with("fix") || s.ends_with("fixes") { Dll::OriginalOnly } else { Dll::Missing };
    DLLS.iter().find(|(n, _)| *n == s).map_or(by_name, |(_, d)| *d)
}

/// A file name without folders and extension, lower case.
fn stem(file: &str) -> String {
    let name = file.rsplit(['\\', '/']).next().unwrap_or(file).to_ascii_lowercase();
    name.rsplit_once('.').map_or(name.clone(), |(s, _)| s.to_string())
}

/// A name's letters and digits, lower case, without the "NVSE" and "plugin" many carry.
fn bare(name: &str) -> String {
    let s: String = name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    let cut = s.replace("nvse", "").replace("plugin", "");
    if cut.is_empty() { s } else { cut }
}

/// Whether a plugin registered as `asked` is likely the DLL `file` [design: equal names once
/// spaces, signs, "NVSE" and "plugin" are gone, or the wiki's list].
fn registers(file: &str, asked: &str) -> bool {
    let (f, a) = (stem(file), bare(asked));
    let plain: String = asked.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    bare(&f) == a || REGISTERED.iter().any(|(r, d)| *r == plain && *d == f)
}

/// How a unit's compiled bytes read before its source text replaced them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BytesRead {
    /// The record holds no compiled script.
    pub empty: bool,
    /// Pieces the decoder could not read.
    pub unread: usize,
    /// It calls opcodes no command here has the number of (neither the function table nor the
    /// catalogue's extender numbers): from its bytes those calls do nothing.
    pub unnumbered: bool,
    /// Of those, ones no table here has a name for: a plugin NVForever knows nothing of.
    pub unnamed: bool,
    /// What keeps the first unread piece from being read, for the log.
    pub why: Option<String>,
}

impl BytesRead {
    pub(crate) fn of(program: &Program, raw: usize, empty: bool, table: &FunctionTable) -> BytesRead {
        let strange: Vec<u16> = callees(program)
            .map(|(calls, _)| calls.into_keys().filter_map(|c| if let Callee::Opcode(op) = c { Some(op) } else { None }).filter(|op| table.get(*op).is_none() && table.ext_name(*op).is_none()).collect())
            .unwrap_or_default();
        BytesRead { empty, unread: raw, unnumbered: !strange.is_empty(), unnamed: strange.iter().any(|op| crate::command_opcodes::opcode_names(u32::from(*op)).is_empty()), why: None }
    }

    /// Some of it does not run from the bytes.
    fn lost(&self) -> bool {
        self.unread > 0 || self.unnumbered
    }
}

/// How it runs without its source, for the log.
impl std::fmt::Display for BytesRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.empty, self.unread, self.unnumbered) {
            (true, ..) => write!(f, "the plugin holds no compiled form of it"),
            (_, 0, false) => write!(f, "runs whole from its compiled form"),
            (_, 0, true) => write!(f, "runs from its compiled form but for commands of unknown numbers"),
            (_, n, _) => {
                write!(f, "runs from its compiled form but for {n} piece{}", if n == 1 { "" } else { "s" })?;
                self.why.as_ref().map_or(Ok(()), |w| write!(f, ", {}{w}", if n == 1 { "" } else { "first " }))
            }
        }
    }
}

/// The words a declaration starts with: a source line NVForever's compiler took for a call.
const DECLARES: &[&str] = &["short", "int", "long", "float", "ref", "reference", "string_var", "array_var"];

/// Whose doing it is that `name`, which no table here has, was called by a source whose
/// compiled bytes read as `bytes`. The bytes are what the author's compiler, with the plugins
/// it had, made of the text: when they are read whole with every command known, it saw no
/// command in that word either.
fn unknown_name(name: &str, bytes: &BytesRead) -> Option<Cause> {
    if DECLARES.contains(&name.to_ascii_lowercase().as_str()) || bytes.empty {
        return None;
    }
    if bytes.unnamed {
        Some(Cause::NvForever)
    } else if bytes.lost() {
        Some(Cause::Unsure)
    } else {
        None
    }
}

/// A plugin file's name out of a unit key (`<plugin>|<owner label>`), or the Script Runner
/// file's path; `None` for the engine's own and the console's.
fn file_of(unit: &str) -> Option<String> {
    // "Script Runner x.txt", as a skipped file is traced.
    if let Some(f) = unit.strip_prefix("Script Runner ") {
        return Some(runner_path(f));
    }
    // "event handler for X registered by <unit>", as a refused handler is.
    let unit = unit.rsplit_once(" registered by ").map_or(unit, |(_, u)| u);
    let (plugin, _) = unit.split_once('|')?;
    if let Some(f) = plugin.strip_prefix("ScriptRunner\\") {
        return Some(runner_path(f));
    }
    [".esm", ".esp"].iter().any(|e| plugin.to_ascii_lowercase().ends_with(e)).then(|| plugin.to_string())
}

fn runner_path(file: &str) -> String {
    format!("{}\\{file}", crate::script_runner::FOLDER)
}

/// What is known of one command one file calls.
#[derive(Debug, Clone)]
struct Gap {
    name: String,
    cause: Cause,
    /// The scripts that call it.
    units: BTreeSet<String>,
}

/// Commands by file (lower case), then by command (lower case).
type Gaps = BTreeMap<String, (String, BTreeMap<String, Gap>)>;

fn add_gap(gaps: &mut Gaps, file: &str, name: &str, cause: Cause, unit: &str) {
    let (_, of) = gaps.entry(file.to_ascii_lowercase()).or_insert_with(|| (file.to_string(), BTreeMap::new()));
    let g = of.entry(name.to_ascii_lowercase()).or_insert_with(|| Gap { name: name.to_string(), cause, units: BTreeSet::new() });
    // Certain in one script is certain.
    g.cause = g.cause.min(cause);
    g.units.insert(unit.to_string());
}

/// What the load order shows before anything runs ([`loaded`]).
#[derive(Debug, Default)]
pub struct Loaded {
    gaps: Gaps,
    /// Scripts whose source NVForever cannot compile and whose bytes run in part, by file:
    /// the name as spelled and how many.
    partial: BTreeMap<String, (String, usize)>,
    /// Records whose conditions use a function nothing here answers: (file, what kind of
    /// record, function, certain) and how many.
    conditions: BTreeMap<(String, &'static str, String, Cause), usize>,
    /// Files with a script that NVForever cannot compile and whose record holds no compiled
    /// form: the original has nothing of it to run either. In lower case.
    uncompiled: BTreeSet<String>,
}

/// Whether a condition's function has an answer here, and its name. The order is
/// `Game::condition_value`'s.
fn condition(data: &GameData, function: u16) -> Result<(), (String, Cause)> {
    use crate::cond;
    if [crate::idles::IS_LAST_IDLE_PLAYED, cond::IS_GREETING_PLAYER, cond::IS_HORSE_STOLEN, cond::GET_USED_ITEM_LEVEL].contains(&function) || cond::is_horse_function(function) || crate::vats::is_area_function(function) {
        return Ok(());
    }
    let opcode = 0x1000u16.wrapping_add(function);
    if !matches!(opcode_status(&data.table, opcode).0, Status::Unhandled) {
        return Ok(());
    }
    let names = crate::command_opcodes::opcode_names(u32::from(opcode));
    if names.iter().any(|n| matches!(name_status(&data.table, n).0, Status::Registered | Status::NoOp | Status::Vm)) {
        return Ok(());
    }
    let named = data.table.get(opcode).map(|f| f.name.clone()).filter(|n| !n.is_empty()).or_else(|| names.into_iter().next());
    // An unnamed one among the game's own may as well be a slip in the record.
    let cause = if named.is_some() || opcode >= FIRST_EXTENDER_OPCODE { Cause::NvForever } else { Cause::Unsure };
    Err((named.unwrap_or_else(|| format!("number {function}")), cause))
}

/// Read the load order's scripts and conditions for what NVForever has no answer to. `ours`:
/// whether a plugin file is one of the game's own, which are left out. Runs no script; for a
/// thread of its own.
pub fn loaded(data: &GameData, ours: &(dyn Fn(&str) -> bool + Sync)) -> Loaded {
    let mut out = Loaded::default();
    // The scripts whose calls are looked at below: those that run from their source, and those
    // that run whole from their bytes instead.
    let mut looked: BTreeSet<&str> = BTreeSet::new();
    for u in data.source_units.iter().filter(|u| !ours(&u.plugin)) {
        if u.error.is_some() {
            if u.bytes.lost() {
                out.partial.entry(u.plugin.to_ascii_lowercase()).or_insert_with(|| (u.plugin.clone(), 0)).1 += 1;
            } else if u.bytes.empty {
                out.uncompiled.insert(u.plugin.to_ascii_lowercase());
            } else {
                looked.insert(&u.key);
            }
            continue;
        }
        looked.insert(&u.key);
        for name in &u.unknown_functions {
            if let Some(cause) = unknown_name(name, &u.bytes) {
                // What keeps the bytes from settling it, for whoever reads the log.
                if cause == Cause::Unsure {
                    tracing::info!("mod scan: nothing here knows the word {name} in {}; the script {}", u.key, u.bytes);
                }
                add_gap(&mut out.gaps, &u.plugin, name, cause, &u.key);
            }
        }
    }
    // The rest call only what the table numbers; what of that is not built shows when it runs.
    for c in data.units.iter().filter(|c| looked.contains(c.shared_key().as_ref())) {
        let Ok((calls, _)) = callees(&c.program) else { continue };
        for call in calls.into_keys() {
            let (name, status) = match call {
                Callee::Opcode(op) => match (data.table.get(op), data.table.ext_name(op)) {
                    (None, Some(n)) => (n.to_string(), name_status(&data.table, n).0),
                    (f, _) => (f.map(|f| f.name.clone()).unwrap_or_else(|| format!("number 0x{op:04X}")), opcode_status(&data.table, op).0),
                },
                Callee::Name(n) => {
                    let status = name_status(&data.table, &n).0;
                    (n, status)
                }
            };
            // An unknown name is the source compiler's to judge, above.
            if status == Status::Unhandled {
                add_gap(&mut out.gaps, &c.unit.plugin, &name, Cause::NvForever, c.shared_key());
            }
        }
    }
    conditions(data, ours, &mut out);
    out
}

fn conditions(data: &GameData, ours: &(dyn Fn(&str) -> bool + Sync), out: &mut Loaded) {
    let mut asked: HashMap<u16, Result<(), (String, Cause)>> = HashMap::new();
    let mut look = |kind: &'static str, form: FormId, functions: &mut dyn Iterator<Item = u16>| {
        let mut said = BTreeSet::new();
        for f in functions {
            let answer = asked.entry(f).or_insert_with(|| condition(data, f));
            if let Err((name, cause)) = answer {
                if !said.insert(f) {
                    continue;
                }
                // The plugin whose version of the record is in force.
                let Some(file) = data.form_plugins(form).pop().filter(|p| !ours(p)) else { return };
                *out.conditions.entry((file, kind, name.clone(), *cause)).or_default() += 1;
            }
        }
    };
    for (id, i) in &data.infos {
        look("dialogue line", *id, &mut i.conditions.iter().map(|c| c.function));
    }
    for (id, t) in &data.terminals {
        look("terminal", *id, &mut t.items.iter().flat_map(|i| &i.conditions).map(|c| c.function));
    }
    for (id, m) in &data.messages {
        look("message box", *id, &mut m.button_conditions.iter().flatten().map(|c| c.function));
    }
    for (id, i) in &data.idles {
        look("animation", *id, &mut i.conditions.iter().flatten().map(|c| c.function));
    }
    for (id, p) in &data.perks {
        look("perk", *id, &mut p.conditions.iter().flatten().map(|c| c.function));
    }
}

/// A Script Runner file that did not run.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Skipped {
    /// NVForever leaves it unrun on purpose.
    Withheld,
    /// Its line calls a command nothing here has: the line and the command.
    NotACall(String, String),
    /// The compiler refused it: the line, and what in a word or two.
    Refused(String, String),
    /// The original's compiler refuses the line too: the mod's own slip.
    Slip,
    /// It stopped while it ran, or could not be read.
    Stopped,
}

/// What an [`SrRun`]'s error comes to. Its words may hold script text: only the line number, a
/// command's name and the kind of error leave here.
fn skipped(error: &str) -> Skipped {
    if error.contains("is withheld") {
        return Skipped::Withheld;
    }
    let Some((line, rest)) = error.strip_prefix("line ").and_then(|e| e.split_once(": ")) else { return Skipped::Stopped };
    let (kind, detail) = rest.split_once(": ").unwrap_or((rest, ""));
    // "Mismatched quotes", which a `;` inside a text brings about too, since it starts a comment
    // [observed: ext-bytecode.md §7]; and a line that is a record's name and nothing more.
    if matches!(kind, "mismatched quotes" | "name without a command") {
        return Skipped::Slip;
    }
    if kind == "not a call" {
        let name: String = detail.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if !name.is_empty() {
            return Skipped::NotACall(line.to_string(), name);
        }
    }
    Skipped::Refused(line.to_string(), kind.to_string())
}

/// What the run has shown so far.
#[derive(Debug, Default)]
pub struct Scan {
    /// The DLL files of `Data\NVSE\Plugins`, as spelled.
    dlls: Vec<String>,
    loaded: Option<Loaded>,
    /// Script Runner files that did not run, by path in lower case; one that runs at a later
    /// moment is taken off.
    runner: BTreeMap<String, (String, Skipped)>,
    gaps: Gaps,
    /// (file, plugin asked for) answered "not there", for DLLs that are installed: the file's
    /// name as spelled and the DLL.
    denied: BTreeMap<(String, String), (String, String, String)>,
    /// Scripts that stopped early, by file.
    stopped: BTreeMap<String, (String, BTreeSet<String>)>,
    /// Handlers refused because the script they name has no compiled form, by file.
    uncompiled: BTreeMap<String, (String, BTreeSet<String>)>,
    /// Commands that went on with a default for an argument they could not read, by file.
    unread_args: BTreeMap<String, (String, BTreeSet<String>)>,
    /// The frames each menu has been seen open, by its class number.
    menus: BTreeMap<u16, u32>,
    /// Plugins of the load order whose file could not be read.
    unreadable: Vec<String>,
}

impl Scan {
    /// `files`: those of `Data\NVSE\Plugins` ([`Scan::set_files`]).
    pub fn new(files: impl IntoIterator<Item = String>) -> Scan {
        let mut s = Scan::default();
        s.set_files(files);
        s
    }

    /// The files of `Data\NVSE\Plugins`, by name; others than DLLs are passed over.
    pub fn set_files(&mut self, files: impl IntoIterator<Item = String>) {
        let mut dlls: Vec<String> = files.into_iter().filter(|f| f.to_ascii_lowercase().ends_with(".dll")).collect();
        dlls.sort_by_key(|d| d.to_ascii_lowercase());
        dlls.dedup_by_key(|d| d.to_ascii_lowercase());
        self.dlls = dlls;
    }

    /// What [`loaded`] found, once it is done.
    pub fn set_loaded(&mut self, l: Loaded) {
        self.loaded = Some(l);
    }

    /// Whether the load order has been read ([`Scan::set_loaded`]).
    pub fn is_loaded(&self) -> bool {
        self.loaded.is_some()
    }

    /// A plugin of the load order whose file could not be read.
    pub fn unreadable(&mut self, plugin: &str) {
        self.unreadable.push(plugin.to_string());
    }

    /// The Script Runner ran its files of a moment.
    pub fn runner(&mut self, runs: &[SrRun]) {
        for r in runs {
            let key = r.path.to_ascii_lowercase();
            match &r.result {
                Ok(()) => {
                    self.runner.remove(&key);
                }
                Err(e) => {
                    self.runner.insert(key, (r.path.clone(), skipped(e)));
                }
            }
        }
    }

    /// Menus open this frame, by class number.
    pub fn menus(&mut self, open: impl IntoIterator<Item = u16>) {
        for m in open {
            let n = self.menus.entry(m).or_default();
            *n = n.saturating_add(1);
        }
    }

    /// Scripts asked about plugins. `load_order`: to spell the asking file as it is.
    pub fn questions(&mut self, asked: &[Question], load_order: &[String], ours: &dyn Fn(&str) -> bool) {
        for q in asked.iter().filter(|q| q.absent() && ["isplugininstalled", "getpluginversion", "isdllloaded"].contains(&q.function.as_str())) {
            let Some(found) = self.dlls.iter().find(|d| registers(d, &q.name)) else { continue };
            let Some(file) = file_of(&q.unit).or_else(|| load_order.iter().find(|p| p.eq_ignore_ascii_case(&q.plugin)).cloned()) else { continue };
            if !ours(&file) {
                self.denied.entry((file.to_ascii_lowercase(), stem(found))).or_insert_with(|| (file, q.name.clone(), found.clone()));
            }
        }
    }

    /// The events of a frame.
    pub fn events<'a>(&mut self, events: impl IntoIterator<Item = &'a Event>, ours: &dyn Fn(&str) -> bool) {
        for e in events {
            let unit = match &e.kind {
                EventKind::Unhandled { unit, .. } | EventKind::ArgUnread { unit, .. } | EventKind::ScriptError { unit, .. } | EventKind::Skipped { unit, .. } => unit,
                _ => continue,
            };
            let Some(file) = file_of(unit).filter(|f| !ours(f)) else { continue };
            match &e.kind {
                EventKind::Unhandled { name, .. } => add_gap(&mut self.gaps, &file, name, Cause::NvForever, unit),
                EventKind::Skipped { what, .. } => {
                    if let Some(name) = missing_command(what) {
                        add_gap(&mut self.gaps, &file, &name, Cause::NvForever, unit);
                    }
                }
                EventKind::ArgUnread { name, .. } => {
                    self.unread_args.entry(file.to_ascii_lowercase()).or_insert_with(|| (file, BTreeSet::new())).1.insert(name.clone());
                }
                EventKind::ScriptError { error, .. } if error.ends_with(crate::game::NO_COMPILED_UNIT) => {
                    self.uncompiled.entry(file.to_ascii_lowercase()).or_insert_with(|| (file, BTreeSet::new())).1.insert(unit.clone());
                }
                _ => {
                    self.stopped.entry(file.to_ascii_lowercase()).or_insert_with(|| (file, BTreeSet::new())).1.insert(unit.clone());
                }
            }
        }
    }

    /// Everything found so far. `uio`: the menu pieces' lists as the interface has them now.
    pub fn report(&self, uio: Option<&UioReport>) -> Report {
        let mut out = Report { loaded: self.is_loaded(), ..Report::default() };
        let mut add = |file: &str, cause: Cause, text: String| out.findings.push(Finding { file: file.to_string(), cause, text });
        for d in &self.dlls {
            match dll(d) {
                Dll::BuiltIn => out.built_in.push(d.clone()),
                Dll::OriginalOnly => out.original_only.push(d.clone()),
                Dll::Row(row) => add(&dll_path(d), Cause::NvForever, format!("Its DLL isn't loaded, but NVForever can do its work itself. Turn on \"{row}\" in the settings.")),
                Dll::Missing => add(&dll_path(d), Cause::NvForever, "Its DLL isn't loaded, and NVForever has nothing in its place, so what it does is missing.".into()),
            }
        }
        for (path, s) in self.runner.values().filter(|(_, s)| *s != Skipped::Slip) {
            let (cause, text) = self.runner_words(path, s);
            add(&runner_path(path), cause, text);
        }
        self.gap_findings(&mut add);
        if let Some(l) = &self.loaded {
            for (plugin, n) in l.partial.values() {
                add(plugin, Cause::NvForever, format!("NVForever can only run parts of {}: it couldn't read the source text and can't run every command in the compiled form.", count(*n, "script", "scripts")));
            }
            for ((file, kind, function, cause), n) in &l.conditions {
                let many = format!("{kind}s");
                add(file, *cause, format!("{} on a condition NVForever doesn't have ({function}), so {} show at the wrong time or not at all.", if *n == 1 { format!("1 {kind} depends") } else { format!("{n} {many} depend") }, if *n == 1 { "it can" } else { "they can" }));
            }
        }
        for (file, name, dll_file) in self.denied.values() {
            add(file, Cause::NvForever, format!("It asked whether {name} is installed. You have {dll_file}, but NVForever answers no, so it may switch parts of itself off."));
        }
        if let Some(u) = uio {
            self.menu_findings(u, &mut add);
        }
        for p in &self.unreadable {
            add(p, Cause::Unsure, "NVForever couldn't read this plugin, so nothing in it is loaded. The file may be damaged.".into());
        }
        // One that names a script the plugin holds uncompiled is the mod's own; otherwise it
        // counts as any script that stopped.
        let known = |file: &str| self.loaded.as_ref().is_some_and(|l| l.uncompiled.contains(&file.to_ascii_lowercase()));
        let mut stopped = self.stopped.clone();
        for (key, (file, units)) in self.uncompiled.iter().filter(|(_, (file, _))| !known(file)) {
            stopped.entry(key.clone()).or_insert_with(|| (file.clone(), BTreeSet::new())).1.extend(units.iter().cloned());
        }
        for (file, units) in stopped.values() {
            add(file, Cause::Unsure, format!("{} stopped with an error.", capital(&count(units.len(), "script", "scripts"))));
        }
        for (file, names) in self.unread_args.values() {
            add(file, Cause::Unsure, format!("NVForever couldn't read a value given to {}, and used a default.", list(names.iter().map(String::as_str))));
        }
        out.findings.sort_by_key(|f| (f.cause, f.file.to_ascii_lowercase()));
        out
    }

    fn gap_findings(&self, add: &mut impl FnMut(&str, Cause, String)) {
        let mut all = self.gaps.clone();
        for (file, of) in self.loaded.iter().flat_map(|l| l.gaps.values()) {
            for g in of.values() {
                for u in &g.units {
                    add_gap(&mut all, file, &g.name, g.cause, u);
                }
            }
        }
        for (file, of) in all.values() {
            for cause in [Cause::NvForever, Cause::Unsure] {
                let here: Vec<&Gap> = of.values().filter(|g| g.cause == cause).collect();
                if here.is_empty() {
                    continue;
                }
                let units: BTreeSet<&String> = here.iter().flat_map(|g| &g.units).collect();
                let names = list(here.iter().map(|g| g.name.as_str()));
                let calls = format!("{} {}", capital(&count(units.len(), "script", "scripts")), if units.len() == 1 { "uses" } else { "use" });
                let text = match cause {
                    Cause::NvForever => format!("{calls} {} NVForever doesn't have, so those steps do nothing: {names}.", if here.len() == 1 { "a command" } else { "commands" }),
                    Cause::Unsure => format!("{calls} {} nothing here knows: {names}. It may be a slip in the mod.", if here.len() == 1 { "a word" } else { "words" }),
                };
                add(file, cause, text);
            }
        }
    }

    fn runner_words(&self, path: &str, s: &Skipped) -> (Cause, String) {
        // The DLL the file is written for, by name: `ln_Thing.txt` of `Thing.dll`.
        let own = path.split_once('_').map_or(path, |(_, n)| n);
        let its_dll = self.dlls.iter().find(|d| dll(d) == Dll::Missing && bare(&stem(d)) == bare(&stem(own)));
        match (s, its_dll) {
            (Skipped::Withheld, _) => (Cause::NvForever, "NVForever leaves this script file out, because it needs a part of the original's renderer.".into()),
            (Skipped::NotACall(..), Some(d)) => (Cause::NvForever, format!("This script file didn't run, because it needs {d}, which isn't loaded.")),
            (Skipped::NotACall(line, name), None) => (Cause::Unsure, format!("This script file didn't run. Line {line} uses {name}, which NVForever doesn't know. It may belong to a mod that isn't installed.")),
            (Skipped::Refused(line, kind), _) => (Cause::Unsure, format!("This script file didn't run. NVForever couldn't read line {line} ({kind}).")),
            (Skipped::Stopped | Skipped::Slip, _) => (Cause::Unsure, "This script file stopped with an error.".into()),
        }
    }

    fn menu_findings(&self, uio: &UioReport, add: &mut impl FnMut(&str, Cause, String)) {
        for d in uio.decisions.iter().filter(|d| d.enabled && d.applied == 0) {
            let Target::Menu(menu) = &d.entry.target else { continue };
            // Only a menu that has been open has shown whether the piece goes in.
            let open = fnv_ui::value::menu_class_number(menu).is_some_and(|c| self.menus.get(&c).is_some_and(|n| *n >= MENU_FRAMES));
            if !open {
                continue;
            }
            match &d.entry.tile {
                None => add(&d.entry.list, Cause::NvForever, format!("Its addition to {menu} isn't there, because NVForever draws that menu its own way.")),
                Some(tile) => add(&d.entry.list, Cause::Unsure, format!("Its addition to {menu} isn't there: NVForever's {menu} has no part called {tile}. Another menu mod may have removed it.")),
            }
        }
        for w in &uio.warnings {
            // "<list>: line <n>: <what>", what may quote the list: the line alone is said.
            let mut parts = w.splitn(3, ": ");
            if let (Some(list), Some(line), Some(what)) = (parts.next(), parts.next(), parts.next()) {
                // A line that names no menu file adds nothing in the original either [documented:
                // UIO's list format, menu-xml.md].
                let names_a_file = !what.starts_with("malformed include/target") || what.to_ascii_lowercase().contains(".xml");
                if what.starts_with("malformed") && names_a_file {
                    add(list, Cause::Unsure, format!("NVForever couldn't read {line} of its menu list, so that addition is missing."));
                }
            }
        }
    }
}

/// The command a skipped statement lacked, when that is why it was skipped.
fn missing_command(what: &str) -> Option<String> {
    if let Some(w) = what.strip_prefix("not built yet: ") {
        let e = fnv_script::vm::VmError::NotBuilt(w.to_string());
        return e.not_built_name().map(str::to_string);
    }
    let op = what.strip_prefix("opcode 0x")?.strip_suffix(" is not in the function table")?;
    let op = u16::from_str_radix(op, 16).ok()?;
    Some(crate::command_opcodes::opcode_names(u32::from(op)).into_iter().next().unwrap_or_else(|| format!("number 0x{op:04X}")))
}

fn dll_path(file: &str) -> String {
    format!("NVSE\\Plugins\\{file}")
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_ascii_uppercase().to_string() + c.as_str())
}

/// Names in a row, the first [`NAMES`].
fn list<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let all: Vec<&str> = names.collect();
    let shown = all.iter().take(NAMES).copied().collect::<Vec<_>>().join(", ");
    if all.len() > NAMES { format!("{shown} and {} more", all.len() - NAMES) } else { shown }
}

/// What the scanner shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// The load order's scripts have been read; before that more may come.
    pub loaded: bool,
    /// By cause, then file.
    pub findings: Vec<Finding>,
    /// DLLs whose work NVForever does itself.
    pub built_in: Vec<String>,
    /// DLLs that only serve the original program.
    pub original_only: Vec<String>,
}

/// A mod and what is wrong with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The mod's name when it is known, else its file's.
    pub name: String,
    /// (file name, text), in the report's order.
    pub findings: Vec<(String, String)>,
}

impl Report {
    /// The findings of `cause` by mod, in name order. `owner`: the mod a Data path (lower case)
    /// belongs to, where that is known.
    pub fn by_mod(&self, cause: Cause, owner: &dyn Fn(&str) -> Option<String>) -> Vec<Entry> {
        let mut by: BTreeMap<String, Entry> = BTreeMap::new();
        for f in self.findings.iter().filter(|f| f.cause == cause) {
            let file = f.file.rsplit('\\').next().unwrap_or(&f.file).to_string();
            let name = owner(&f.file.to_ascii_lowercase()).unwrap_or_else(|| file.clone());
            by.entry(name.to_ascii_lowercase()).or_insert_with(|| Entry { name, findings: Vec::new() }).findings.push((file, f.text.clone()));
        }
        by.into_values().collect()
    }

    /// The report as text, for the log and the clipboard.
    pub fn lines(&self, owner: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
        let mut out = Vec::new();
        for (cause, title) in [(Cause::NvForever, "not working in full because of NVForever"), (Cause::Unsure, "with a problem that may or may not be NVForever's")] {
            let mods = self.by_mod(cause, owner);
            out.push(format!("{} {title}", count(mods.len(), "mod", "mods")));
            for m in &mods {
                for (file, text) in &m.findings {
                    out.push(if *file == m.name { format!("{file}: {text}") } else { format!("{} ({file}): {text}", m.name) });
                }
            }
        }
        out.push(format!("not counted: {} whose work NVForever does itself, {} that only serve the original program", count(self.built_in.len(), "DLL", "DLLs"), count(self.original_only.len(), "DLL", "DLLs")));
        if !self.loaded {
            out.push("the load order's scripts were still being read".into());
        }
        out
    }
}

#[cfg(test)]
#[path = "mod_scan_tests.rs"]
mod tests;
