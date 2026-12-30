# The work of xNVSE plugins, done by the engine

NVForever loads no plugin's DLL (docs/design/extender-compat.md §2), so a mod that is a DLL and
nothing else did nothing here. The modules of `engine/nvf-play/src/plugin_ports/` are our own
versions of some of them. What each does, and which figures are ours, is in the module's own notes;
this page says where the facts came from and what is left out.

**Sources.** Only what an author publishes for players: the mod's page, its readme, its settings
file with the comments in it, its mod menu file and a script file it ships as text. No DLL was
opened and no source code of any of them was read, also where the source is public (LEGAL.md).
Read 2026-12-28. Tags as elsewhere: [documented], [design], [hypothesis].

**When they work.** While the plugin's DLL or its settings file is in Data (a Mod Organizer 2 mod
folder too); without, nothing runs. The settings file is read as the mod names it and again when a
script or menu writes it. There is no row of ours for them.

| Plugin (file) | Nexus | Module | Left out |
|---|---|---|---|
| Hit Reactions 1.1.0 (`HitReactionNVSE`) | 97307 | `hit_reactions.rs`, drawn by nvforever `hit_reactions.rs` | the player's own reactions, the hunched posture (both off in the mod), `fPelvisHit` |
| Involuntary Discharge 1.0.1 (`InvoluntaryDischargeNVSE`) | 97308 | `involuntary_discharge.rs` | what the player or a script drops |
| Penetrate and Ricochet (`PenetrateAndRicochet`) | 89149 | `penetrate.rs`, `combat.rs` `go_on` | explosive rounds and rockets; `APDamageThreshold`, `PenetrateMaterialPenalty` and other keys whose meaning is not published |
| Player Physics 1.0.3 (`PlayerPhysics`) | 99081 | `player_physics.rs`, `player.rs` `step` | `bClipVelocityToSlope`, the patches of the original's code |
| Power Armor Voice (`PowerArmorVoice`) | 101257 | `power_armor_voice.rs` | |
| Simple Fog Remover 1.1 (`SimpleFogRemover`) | 77735 | `no_fog.rs`, nvforever `sky.rs` | fog indoors |
| Debug Lockpick (`nvse_debug_lockpick`) | 66316 | `lockpick_debug.rs` | |
| ThatPlugin NVSE 0.4.6 (`ThatPlugin-NVSE`) | 96976 | `that_plugin.rs` | the parts the mod has off: the ammunition counter's looks, guided projectiles, kept scale, no swapping without a reload; others than the player spending ammunition on blows |
| Sniper Elite Killcam 1.1.0 (`XRayKillcamNVSE`) | 99986 | `xray_killcam.rs`, `kill_cam.rs`, drawn by nvforever `xray_killcam.rs` | the bullet camera, the mod's sound folders and its anatomy files, the small extra view, horses |
| X-Ray Killcam cancel key (`XRayKillcamCancel`) | the fork owner's | `kill_cam_cancel.rs` | |

**Penetrate and Ricochet with NV Destruction** (docs/design/breakable-cover.md) [design]: a round goes on
once. On cover that breaks it goes on by that mod's rules; on anything else, and indoors, by Penetrate
and Ricochet's.

**Script words.** `PPScriptLayerReady`, `PPBeginInteraction` and `PPEndInteraction` are Player
Physics' own; the mod's script file `ln_PlayerPhysics.txt` calls them. They are in the function
catalogue under the origin `PlayerPhysics` and count who else moves the player
(`fnv_game::ext_state::nvse_small::Interactions`).

**Not needed here.** Basic Console Autocomplete (`nvse_console_autocomplete`): the console completes
with Tab (docs/design/console.md). Book Menu Restored: the engine has the book menu. Vanilla Plus
Terrain and Town RT16 change the original's renderer.

**The Frontier** (`TheFrontier.dll`, `frontier_tweaks.dll`). No page tells what the two do.

- **Falling snow and rain** (nvforever `frontier_weather.rs`, drawn by `vegas_drops.rs`), our own work
  and not a port: written from the sources below, by a session that opened neither DLL, no note on
  them and no earlier try at this, and was told of the DLL only that the snow, the rain and their
  sounds are its work.
  - The mod's page lists "Snow, rain, mist and fog." [documented: Nexus Mods `newvegas/mods/68009`,
    read 2026-12-28]. Snow can fall anywhere in The Frontier but not all the time; rain falls round
    Bright Town's ruins, maybe elsewhere too [observed: the fork's owner, who played it, by word,
    2026-12-28].
  - Which weathers: those that `The Frontier.esm` itself brings [observed: the file's name in the
    owner's NVForever log of 2026-12-27] and classifies Snow or Rainy in WTHR DATA (world.md §6)
    [observed: it does, in 17 and 3 of its 65, 2026-12-30]. Only when it
    classifies none so, a word for snow or rain in a weather's editor ID or precipitation model
    counts [hypothesis]. When neither is there nothing falls, and the log lists the weathers with
    their class, model and number of sounds ("the Frontier's weather: none of its ...").
  - When and where follow from that: the climate's and the regions' weather rolls and the scripts'
    weathers, as ever. It thickens and thins over the weather's precipitation fade bytes, and over
    four seconds at the least [design]; outdoors only.
  - A weather whose own precipitation model is drawn keeps that instead (`weather_fx.rs`), and the
    menu's "Without the game's rain and snow" takes it away. The look, the numbers and the flakes'
    size are ours [design]. No file of the mod is needed or shipped.
  - Its clouds: the mod paints its own on the game's flat cloud layers, the driving snow of its
    snowy weathers among them, on a `clouds.nif` of its own [observed: the textures its weathers
    name and the file its scripts check]. Vegas Shaders' clouds hid them [observed: the owner's
    pictures and log, 2026-12-30]; now they leave the sky, and the shade, to the mod's in its own
    weathers (`vegas_clouds.rs` `CloudsAside`), unless "The Frontier keeps its own" on the
    Volumetric Clouds page is off [design].
  - Its weather comes without its intro: the climate and the regions of its world list it, every
    gate open from the start, and the mod's own weather quest only sets the change's length, the
    moons and the wind [observed: its records and scripts]. Its towns' region gives light snow 40
    times in 100, its climate snow a little more often.
  - Sound: what the weather names. Rain in a weather that names none has Honest Hearts' rain loop
    [design]; snow is silent.
- `TheFrontier`: its commands `AddFrontierAchievement` and `GetIsFrontierSteamVersion` [observed: the
  mod's scripts call them] answer 0 [hypothesis, by their names]; there is no Steam achievement to
  give. `ShowDialogSubtitles` [observed: one script calls it] shows a conversation's lines even with
  Talk subtitles off, until it is called with 0 [hypothesis, by its name]. What else the DLL may do is not known here, and it is no source (LEGAL.md, "Other mods'
  public files").
- `frontier_tweaks`: the file's description, as Windows shows it, says that it fixes bugs of the
  original program and makes it faster. Nothing to build.

**Not here.** NVWorkshop: its owner works on it elsewhere.
