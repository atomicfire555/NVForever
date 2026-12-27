# NVForever with Vegas Shaders (UNOFFICIAL)

This build holds the bug fixes of NVForever 0.10.2 and newer work from its main branch. Its launcher does not offer NVForever's own updates, because they would replace the Vegas Shaders version.

This experimental Windows x64 build uses your own legally installed Fallout New Vegas data. It does not run the xNVSE VegasShaders.dll. Do not overwrite your existing NVForever installation. The executable is unsigned. Report problems to the fork maintainer only. Do not use the official NVForever or Vegas Shaders support channels. Do not sell these binaries.

## Compare materials

1. Extract the Windows ZIP to a separate writable folder. Keep the schemas and lang folders beside the executables. Keep screen effects disabled for this comparison.
2. Start Compare.cmd and paste the path to your Fallout New Vegas Data folder. You can also drag the Data folder onto the script. It uses a separate ComparisonProfile inside the extracted folder and sets NVF_REPORTS to 0 for these runs.
3. Choose A and wait for the scene to settle. A starts Goodsprings with physical lighting, a fixed noon sky and no Vegas materials. Record a screenshot, FPS and frame times. Exit the game.
4. Choose B and repeat. The only change in the command line is the additional vegas-materials key. Verify the startup log says “Vegas Shaders materials: on” and includes the class count. Use Q to exit the script.
5. Check a gun in sunlight and shade, wood siding, chrome and a dim interior. Watch for white weapons, sparkling stone, dark metal, changes on skin and materials bleeding across texture swaps. Keep the two logs separately in case the later run replaces the first.

The normal settings path is Graphics → Lighting and Effects → Vegas Shaders materials (experimental). It needs Physical lighting; the first start of the game turns both on. Restart after changing either setting. A personal VegasShaders.materials.txt in the active NVForever home replaces the built-in table. An unreadable or classless file falls back to the built-in rules.

## Find what the frames go to

Every run's log has a line each half minute of play that starts with "frame times:". It says how long the main thread, the scripts, the physics steps and the render thread took, and what the frame limiter waited.

For more, close the launcher and start Measure.cmd in this folder, then press Play. The game it starts also logs the time of every pass on the graphics card. The separate measuring build has the same Measure.cmd and logs every system's time as well; it runs slower and is for one run. The logs are in Documents\My Games\NVForever\logs. Nothing is sent by itself.

## The Vegas Shaders menu

Press O in the game. Every effect of the port is there with its values, sliders and a search, as in Vegas Shaders. "As it comes" turns on what Vegas Shaders 1.1.8 has on when you install it. "Use my Vegas Shaders settings" reads your own VegasShaders.toml from the game's folder or your mod list. The first start of the game turns on what Vegas Shaders 1.1.8 has on, with your own VegasShaders.toml where it finds one, and Physical lighting, which the look needs; it is done once, and whatever you switch off afterwards stays off. Ray tracing waits for you to turn it on. Materials, Cloth and Plants take effect at the next start, and Reflections by the surfaces' materials need one restart after they are first turned on; the rest acts at once. Most of the lighting effects need Physical lighting (Settings, Graphics, Lighting and Effects).

Where NVForever draws something itself that Vegas Shaders has a setting for (shadow maps, anti-aliasing, frame generation, parallax), its own row stands on that page and changes it here too.

SETTINGS.md in this folder lists all 2,894 settings of Vegas Shaders 1.1.8 by name and says what became of each.

Your values are kept in VegasShaders.toml in NVForever's folder. The key can be changed on the Controls page.

The numbers are Vegas Shaders' own and mean what they mean in New Vegas: Exposure 2.5 by day here is Exposure 2.5 there. If you raised Exposure in an earlier build to make up for a dark picture, that change is undone once by itself.

The separate code mod vegas-shaders-nvf is no longer needed and no longer draws, on or off.

## Scope and recovery

NVForever settings that do the same job turn grey while a Vegas Shaders effect replaces them, in the game and in the launcher, and come back afterwards with your values. Snow lies on the ground, and the Skin page acts, only while the materials switch is on too; Skin also needs NVForever's Subsurface scattering. Existing authored sets retain their own shading. Texture packs with Vegas Shaders _rmaos maps are read while the materials switch is on. What is not ported is listed in SETTINGS.md: ray and path tracing by the old helper program, tessellation, and what repairs the old engine. If a value goes wrong, "Reset this page" or "As it comes" puts it back; deleting VegasShaders.toml resets everything. Your existing install stays available.
