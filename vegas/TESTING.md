# NVForever with Vegas Shaders (UNOFFICIAL)

This experimental Windows x64 build uses your own legally installed Fallout New Vegas data. It does not run the xNVSE VegasShaders.dll. Do not overwrite your existing NVForever installation. The executable is unsigned. Report problems to the fork maintainer only. Do not use the official NVForever or Vegas Shaders support channels. Do not sell these binaries.

## Compare materials

1. Extract the Windows ZIP to a separate writable folder. Keep the schemas and lang folders beside the executables. Keep screen effects disabled for this comparison.
2. Start Compare.cmd and paste the path to your Fallout New Vegas Data folder. You can also drag the Data folder onto the script. It uses a separate ComparisonProfile inside the extracted folder and sets NVF_REPORTS to 0 for these runs.
3. Choose A and wait for the scene to settle. A starts Goodsprings with physical lighting, a fixed noon sky and no Vegas materials. Record a screenshot, FPS and frame times. Exit the game.
4. Choose B and repeat. The only change in the command line is the additional vegas-materials key. Verify the startup log says “Vegas Shaders materials: on” and includes the class count. Use Q to exit the script.
5. Check a gun in sunlight and shade, wood siding, chrome and a dim interior. Watch for white weapons, sparkling stone, dark metal, changes on skin and materials bleeding across texture swaps. Keep the two logs separately in case the later run replaces the first.

The normal settings path is Graphics → Lighting and Effects → Vegas Shaders materials (experimental). It starts off and needs Physical lighting. Restart after changing either setting. A personal VegasShaders.materials.txt in the active NVForever home replaces the built-in table. An unreadable or classless file falls back to the built-in rules.

## Optional screen effects

Use the separate 0.1.1 mod ZIP in MO2 with NVForever/CodeMods/vegas-shaders-nvf under Data, or copy the vegas-shaders-nvf folder into CodeMods in your chosen NVForever home. Enable it in the launcher. The regular launcher and Compare.cmd use separate profiles. Leave the comparison profile clean.

The mod reads weather through the weather.write permission. It calls no weather setter. The built-in Sun shafts and sharpening are set aside by themselves while the mod's God rays or sharpening draw. The default settings reserve all four shader slots. Disabling Water on the lens frees one if the other lens effects are off.

## Scope and recovery

The port covers object, armour and weapon materials, the landscape, grass bending, and rain wetness with puddles (all one switch). Sandstorms, snow, motion blur, fog, dust in the air, gun smoke, local exposure, lens smudges, the dream, the body camera, the sun and moon, and the lamps each have a switch of their own next to it. The last two need Physical lighting, as the materials do. They start off and act at once. Snow only lies on the ground while the materials switch is on too. NVForever settings that do the same job turn grey while a Vegas Shaders effect replaces them, and come back afterwards with your values. Existing authored sets retain their own shading. It adds no water port, no new reflection cube and no cloth in the wind. Texture packs with Vegas Shaders _rmaos maps are read while the materials switch is on. Disable the mod and the materials switch independently. Exit and restart after changing materials. Your existing install stays available.
