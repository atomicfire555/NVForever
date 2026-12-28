# The mod scanner (fork only)

**F11** (`Control::ModScanner`, a key of the Controls page like any other) opens a window over the
running game that lists the installed mods which do not load or work in full *because of NVForever*,
and what is wrong with each. "Copy the list" puts it on the clipboard; the same list goes to the log
at exit, in lines that start with `mod scan:`.

## 1. What counts

One question decides: would the original game, with the same mods and script extenders, have met the
same fault? [design]

| Page | Holds |
|---|---|
| Because of NVForever | what the original has and NVForever does not |
| Can't tell | what went wrong here with nothing to show whether it would there |
| Not counted | DLLs whose work NVForever does itself, and DLLs that only repair, speed up or watch over the original program |

A fault that is the mod's own is not shown at all: a missing master, a file nobody has, a word in a
script that the author's own compiler took for no command either, a script the plugin holds without
a compiled form and that does not compile here, a Script Runner line the original's compiler refuses
too (a text left open, which a `;` inside it brings about; a record's name with no command), and a
UIO line that names no menu file.

## 2. Where it looks

Nothing is run or loaded for the scan. The engine meets every gap while it loads and runs the mods
(`fnv_game::mod_scan` gathers them, `nvf_play::mod_scan` feeds it):

- **Plugin DLLs** in `Data\NVSE\Plugins`. None is ever loaded (docs/design/extender-compat.md §2).
  A table (`mod_scan::DLLS`) names those whose work the engine does and those that only serve the
  original program, and a name that ends in "fix" is taken for one of the latter; any other counts. One that is new to the table therefore counts until it is added.
- **Script commands** the plugins' scripts use, read once on a thread of its own when the scripts are
  ready. A command the function table names and nothing answers is NVForever's. What answers is held
  by three lists: the numbered functions, the extender registry, and the game's own commands that have
  no number in the catalogue and run by name (`crates/fnv-game/data/unnumbered_commands.txt`; the test
  `unnumbered_commands` runs every one and keeps the list to what runs). A command no table
  names is judged by the bytes the author's compiler made of the same script: an opcode no table has
  there means that compiler knew a command NVForever does not (certain); bytes that do not read in
  full mean it may have (can't tell); bytes that read whole mean it knew none either (the mod's own).
  A script whose text does not compile here runs from those bytes, as in the original; it counts as
  running in part only when some of them cannot be read or call a number no table names. The log says
  which for each ("all sources that do not compile").
- **Conditions** of dialogue lines, terminals, message boxes, animations and perks whose function has
  no answer here: the line or choice then shows at the wrong time or never.
- **Script Runner files** that did not run. Certain when the command they stopped at belongs to a DLL
  of the same name that is installed and not stood in for; otherwise can't tell.
- **What mods ask about plugins** (`crate::plugin_questions`): a mod told that a DLL is not there while
  its file is installed may switch parts of itself off.
- **Menu pieces** of UIO lists, once the menu they go into has been open for a few frames without them:
  before that nothing has tried to put them in.
- **While playing**: commands not built and scripts that stop with an error, as they come up.

The list so grows with play. A mod's name is its Mod Organizer 2 folder or mod layer where the run
has them, else the file's.

## 3. What it cannot find

- A mod that runs without any of these signs and still does the wrong thing (a wrong number, a
  picture in the wrong place, a choice that should not show).
- What a DLL would have done beyond its name in the table: "built in" does not say that every part
  of it is.
- What has not come up yet: a script that has not run, a menu that has not been open.

The lines name plugins, files, commands and line numbers, never a script's text (LEGAL.md).
