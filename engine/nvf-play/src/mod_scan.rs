//! The in-game mod scanner's hand on the running game (docs/design/mod-scan.md) [fork only]:
//! it feeds `fnv_game::mod_scan` what the scripts ask and run into, and answers the scanner's
//! window (`nvforever::mod_scan_menu`) with what was found.
//!
//! - The load order's scripts and conditions are read once, on a thread of their own, when the
//!   scripts are ready [design: no pause in the game for it].
//! - Everything else is met by the way: the events every frame has anyway, the Script Runner
//!   files' outcomes, what mods ask about plugins, the menus that open.
//! - The log gets the same list at exit, in lines that start with `mod scan:`, so a player's
//!   log answers what the window would have shown.

use crate::game_files::is_game_plugin;
use bevy::log::{info, warn};
use fnv_game::game::menus;
use fnv_game::mod_scan::{Loaded, Report, Scan};
use fnv_game::plugin_questions::Question;
use fnv_game::script_runner::SrRun;
use fnv_game::trace::Event;
use fnv_game::{Game, GameData};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex, OnceLock};

/// The mod folders of the run and the plugins that could not be read.
#[derive(Debug, Default)]
struct Told {
    /// Lowest precedence first.
    folders: Vec<PathBuf>,
    unreadable: Vec<String>,
}

static TOLD: OnceLock<Told> = OnceLock::new();

/// Told once by the program that opened the load order: the mod folders over Data, the one
/// that wins last, for the mods' names; and the plugins whose file could not be read.
pub fn note_mods(folders: Vec<PathBuf>, unreadable: Vec<String>) {
    let _ = TOLD.set(Told { folders, unreadable });
}

/// Where the files a finding can name lie under a mod's folder.
const LOOKED_IN: [&str; 4] = ["", "nvse\\plugins", "nvse\\plugins\\scripts", "uio\\public"];

/// A folder inside `root`, whatever the case of its parts.
fn inside(root: &Path, folder: &str) -> Option<PathBuf> {
    folder.split('\\').filter(|p| !p.is_empty()).try_fold(root.to_path_buf(), |at, part| {
        let direct = at.join(part);
        if direct.is_dir() {
            return Some(direct);
        }
        std::fs::read_dir(&at).ok()?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part)).map(|e| e.path())
    })
}

/// Which mod a file comes from: the Data path, lower case, and the name of its folder. The
/// last folder that has a file gives it.
fn owners(folders: &[PathBuf]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for root in folders {
        let Some(name) = root.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        for folder in LOOKED_IN {
            let Some(entries) = inside(root, folder).and_then(|d| std::fs::read_dir(d).ok()) else { continue };
            for e in entries.flatten().filter(|e| e.file_type().is_ok_and(|t| !t.is_dir())) {
                let file = e.file_name().to_string_lossy().to_ascii_lowercase();
                out.insert(if folder.is_empty() { file } else { format!("{folder}\\{file}") }, name.clone());
            }
        }
    }
    out
}

/// What the thread found: the load order's part and the files' owners.
type Read = (Loaded, HashMap<String, String>);

/// The scanner's state for a running game.
#[derive(Default)]
pub struct ModScan {
    scan: Scan,
    /// The DLL files are listed ([`ModScan::list`]).
    listed: bool,
    reading: Option<Mutex<mpsc::Receiver<Read>>>,
    owners: HashMap<String, String>,
}

impl ModScan {
    /// A game's scripts are ready: what mods ask about plugins is kept from here on, and a
    /// thread reads the load order.
    pub(crate) fn start(game: &mut Game<'static>) -> ModScan {
        game.plugin_questions.get_or_insert_with(Default::default);
        let mut scan = Scan::default();
        TOLD.get().into_iter().flat_map(|t| &t.unreadable).for_each(|p| scan.unreadable(p));
        let data: &'static GameData = game.data;
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("nvf-mod-scan".into()).spawn(move || {
            let t = std::time::Instant::now();
            let found = fnv_game::mod_scan::loaded(data, &is_game_plugin);
            let owners = TOLD.get().map(|t| owners(&t.folders)).unwrap_or_default();
            info!("mod scan: the load order read in {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
            let _ = tx.send((found, owners));
        });
        if let Err(e) = &spawned {
            warn!("mod scan: cannot start its thread, so the load order's scripts are not read: {e}");
        }
        ModScan { scan, listed: false, reading: spawned.is_ok().then(|| Mutex::new(rx)), owners: HashMap::new() }
    }

    /// The installed DLLs, once the files of Data can be asked for (their roots may be set after
    /// the scripts are ready, `script_input::init_mod_file_roots`).
    fn list(&mut self) {
        if !self.listed && fnv_game::mod_files::data_dir().is_some() {
            self.scan.set_files(fnv_game::mod_files::data_files("nvse\\plugins").into_iter().map(|(name, _)| name));
            self.listed = true;
        }
    }

    fn receive(&mut self) {
        let Some(rx) = self.reading.as_ref() else { return };
        let got = rx.lock().unwrap_or_else(|e| e.into_inner()).try_recv();
        match got {
            Ok((found, owners)) => {
                self.scan.set_loaded(found);
                self.owners = owners;
                self.reading = None;
            }
            // The thread is gone without an answer.
            Err(mpsc::TryRecvError::Disconnected) => self.reading = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    /// The Script Runner ran its files of a moment.
    pub(crate) fn runner(&mut self, runs: &[SrRun]) {
        self.scan.runner(runs);
    }

    /// What scripts asked about plugins since the last call, noted and handed on (the mod log's,
    /// `crate::mod_log`).
    pub(crate) fn questions(&mut self, game: &mut Game<'_>) -> Vec<Question> {
        self.list();
        let asked = game.plugin_questions.as_mut().map(|q| q.take()).unwrap_or_default();
        self.scan.questions(&asked, &game.data.load_order, &is_game_plugin);
        asked
    }

    /// A frame of the played world: its events and the menus that are open.
    pub(crate) fn frame(&mut self, game: &Game<'_>, events: &[Event]) {
        self.receive();
        self.scan.events(events, &is_game_plugin);
        let hud = game.ui_tree.find_tile(HUD).and_then(|_| fnv_ui::value::menu_class_number(HUD));
        self.scan.menus([game.menu, game.menu_under, game.ui_prompt, game.dialogue.as_ref().map(|_| menus::DIALOGUE), hud].into_iter().flatten());
    }

    /// What was found so far.
    pub fn report(&self, game: &Game<'_>) -> Report {
        self.scan.report(Some(&game.ui_tree.uio))
    }

    /// The mod a Data path (lower case) comes from, where the run was told of mod folders.
    pub fn owner(&self, file: &str) -> Option<String> {
        self.owners.get(file).cloned()
    }

    /// At exit: the list, in the log.
    pub(crate) fn finish(&mut self, game: &Game<'_>) {
        self.receive();
        for line in self.report(game).lines(&|f| self.owner(f)) {
            info!("mod scan: {line}");
        }
    }
}

/// The HUD's menu: always open in the world, so never `Game::menu`.
const HUD: &str = "HUDMainMenu";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_belongs_to_the_last_folder_that_has_it() {
        let at = tempfile::tempdir().unwrap();
        let put = |p: &str| {
            let p = at.path().join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "").unwrap();
        };
        for p in ["First mod/A.esp", "First mod/NVSE/Plugins/one.dll", "Second mod/a.ESP", "Second mod/nvse/plugins/scripts/gr_x.txt", "Second mod/uio/public/x.txt", "Second mod/textures/a.dds"] {
            put(p);
        }
        let o = owners(&[at.path().join("First mod"), at.path().join("Second mod"), at.path().join("Not there")]);
        let of = |f: &str| o.get(f).map(String::as_str);
        assert_eq!(of("a.esp"), Some("Second mod"));
        assert_eq!(of("nvse\\plugins\\one.dll"), Some("First mod"));
        assert_eq!(of("nvse\\plugins\\scripts\\gr_x.txt"), Some("Second mod"));
        assert_eq!(of("uio\\public\\x.txt"), Some("Second mod"));
        assert_eq!(o.len(), 4, "only the folders a finding can name");
    }
}
