# Vegas Shaders in the engine (fork only)

**UNOFFICIAL.** Parts of [Vegas Shaders](https://github.com/adeesababa/VegasShaders) 1.1.8
(commit e2fedcb) rewritten for NVForever's renderer. Not made or supported by the Vegas Shaders
or NVForever authors. Vegas Shaders is GPL-3.0-or-later with additional terms
(`LICENSE-VegasShaders.md`); this code carries both. It must not be offered to NVForever itself:
Vegas Shaders builds on reverse-engineered game code, which NVForever's rules keep out.

## 0. The menu

**O** opens it (`Control::VegasShadersMenu`, a key of the Controls page like any other), as in Vegas
Shaders: every effect on the left with its switch, its values on the right with a slider, a number
to type and a reset, tabs for by day, at night and indoors where a value differs, and a search.
"As it comes" puts everything as Vegas Shaders 1.1.8 has it when it is installed (`vegas_menu.rs`
`SHIPS`); "Use my Vegas Shaders settings" reads the player's own `VegasShaders.toml` or
`NewVegasReloaded.dll.toml` from the game's Data or a mod.

- **One table** (`engine/nvf-assets/src/vegas_values.rs`): every value's section, key, label, starts,
  bounds and note, and the pages. `P::X.v()` reads one anywhere in the engine. It makes
  `vegas_values.wesl` (`VEGAS_WRITE=1 cargo test -p nvf-assets --lib vegas_values`; the test fails
  while the two differ), so a shader reads `val(vv::X)` from `globals.vegas.values`, already blended
  between day and night, and between dry weather and rain where Vegas Shaders has values of their own
  for it. There is room for 512; the values after `SkyLightScale` are the engine's alone and are not
  sent (`ENGINES`), so there can be more of those.
- **The file** is `VegasShaders.toml` in NVForever's folder, under Vegas Shaders' own sections and
  keys (`vegas_settings.rs`). Saving changes only the lines that differ; comments and settings the
  port does not know stay. Every number is Vegas Shaders' own and means what it means there (section
  19). A file from before its newer defaults is brought up to them as Vegas Shaders does it
  (`brought_up`).
- **Switches**: the twelve effects ported first are rows of the Graphics page and are kept with
  NVForever's settings; the rest are `Enabled` values of the table and are in the menu alone.
  Materials and Cloth take effect at the next start; everything else at once.
- What only Physical lighting has light for (Ambient Light, Volumetric Light, Reflections, Tone
  Mapping, Bloom and the pages of section 1) does nothing without it.

## 1. Objects and materials (`vegas-materials`)

Settings > Graphics > Lighting and Effects > **Vegas Shaders materials (experimental)**. Off by
default. Needs Physical lighting; both are read at the start. For a test run:
`--graphics-only physical-pbr,vegas-materials`. The log says
`Vegas Shaders materials: on`, `off`, or `off (needs Physical lighting)`.

### What it does

NVForever's Physical lighting and Vegas Shaders' "PBR v2" use the same light maths (GGX with
height-correlated Smith masking and an energy-keeping diffuse). What differs is how each reads the
game's 2010 textures, which know nothing of metal or roughness. That reading is what is ported:

| Step | Vegas Shaders | Here |
|---|---|---|
| Class of a texture (gun, wood, rock, chrome, ...) | `src/core/MaterialRules.h` | `engine/nvf-assets/src/vegas_materials.rs` |
| The table of classes, unchanged | `resource/VegasShaders.materials.txt` | `engine/nvf-assets/src/vegas_materials.txt` |
| The game's highlight as roughness and reflectance | `Object.hlsl` `BridgeSetup`, `getRoughness` | `nif_material.wesl`, `NVF_VEGAS_MATERIALS` |
| Metal from grey colour and highlight mask | `Object.hlsl` `getDerivedMetallic`, `getMetalFade`, `getMetalRoughness` | same block |
| Less shimmer from fine normal maps | `PBR.hlsl` specular anti-aliasing | same block |

The class travels as one whole number in `NifSurfaceUniform::terrain` y (`vegas_materials::pack`),
which only authored material sets used, and those keep it. With the row off the number is 0, the
shader def is absent and every pipeline is the one it was.

It takes the place of Physical lighting's leather/cloth/metal classes and dry desert calibration
on the shapes it reaches. It reaches opaque and cut-out objects, armour and weapons without a
material pack's set. Skin, eyes, hair, blended glass, grass, trees, water and distant
buildings keep the engine's look.

A `VegasShaders.materials.txt` in the NVForever home replaces the built-in table; unreadable lines
are skipped and the first 12 errors are reported at startup. Unreadable or classless overrides fall back to the built-in table.

### Material maps (`_rmaos`)

Texture packs made for Vegas Shaders are read as they are while the row is on. For a texture
`textures\walls\brick.dds` the engine looks for `textures\walls\brick_rmaos.dds`, then
`textures\pbr\walls\brick_rmaos.dds`, loose or in an archive. `brick_d.dds` also finds
`brick_rmaos.dds`, and `1stpersongun.dds` finds `gun_rmaos.dds` (`vegas_materials::map_paths`).

| Channel | Meaning |
|---|---|
| Red | roughness |
| Green | metal |
| Blue | occlusion of the ambient light |
| Alpha | how much a non-metal reflects, white = the usual 0.04 |

The map replaces the guesses from colour and highlight mask, and the game's own reflection cube on
everything but window glass. Its class still counts in one case: on a class that is never metal, a
green below about 0.6 is taken for a generated guess and dropped, as in Vegas Shaders 1.1.8.

An NVForever set (`_orm`) for the same texture wins. A map that does not load, or has fewer than
three colour channels, is named once in the log and the shape is drawn without it. The map sits in
the material's metallic-roughness slot; bits 0-1 of the packed class are 3 on such a shape.

Not ported: `FadeIn` (maps load with the model here), the memory
budget (a 32-bit problem), `_coat` maps and the micro-shadow.

### Where it differs from Vegas Shaders on purpose

- **A normal map without an alpha** counts as a middling highlight mask (0.25). Vegas Shaders reads
  fully shiny there; NVForever found that makes beds and vending machines look wet.
- **The light and ambient scales** (1.15, 0.5) act on the light itself while Vegas Shaders' tone
  mapping draws (section 19). Without it they count from where they start, on NVForever's own light.
- **Metal's reflections** are the engine's sky and room light at 0.75 times the class's share, not
  Vegas Shaders' own cube map.
- `metal=mask` is the guess, as in Vegas Shaders 1.1.8 itself while no mask is bound.
- `tint` (debug view) and `sss` (scattering) are read and not used yet.
- A shape with no class has metal strength 0.5 in the hand as well as in the world.

### Checks

- `vegas_materials.rs` tests: the shipped table reads without an error, order of the rules, shape
  signals, packing.
- `engine/nvf-shader-tests/tests/vegas_materials.rs`: the block compiles in every object pipeline
  and changes nothing without Physical lighting.

## 2. The landscape

The same switch. Vegas Shaders makes ground as rough as the alpha of its normal map is dark
(roughness 1 - mask, 0.04 head on), on landscape textures whose record has a specular exponent
(LTEX `SNAM`); all other ground is fully rough. `terrain.rs` `land_gloss` finds those, seven bits
of `TerrainLayers::counts.y` (24 to 30) carry them, and `terrain.wesl` blends the masks with the
weights the colours are blended with, whatever mix of height blending, parallax and anti-tiling is
on. Ground drawn one layer at a time takes the same through `vegas_materials::land_rule`.

NVForever already has its own parallax with self-shadows, height blending, anti-tiling, and large-scale
variation, and those stay (wet ground: section 5). A normal map without an alpha counts as no highlight. The
distant land keeps the engine's look.

## 3. Overlapping settings

While one of Vegas Shaders' effects draws, NVForever's row for the same job does not act and is
greyed with the reason; its saved value is kept and acts again afterwards (`vegas_overlap.rs`).

| Vegas Shaders | NVForever |
|---|---|
| God Rays | Sun shafts |
| Volumetric Light | Volumetric light, Sun shafts |
| Ambient Light, Ambient Occlusion | Ambient occlusion |
| Ambient Light, Bounce Light | Screen-space bounce light |
| Volumetric Clouds | Volumetric clouds, Cloud shadows, the weather's flat cloud layers |
| Heat Haze | Heat haze |
| Sharpening | Sharpening |
| Bloom | Bloom |
| Bloom | Glow, Neon glow |
| Tone Mapping, Exposure | Eye adaptation |
| Tone Mapping | the visual preset (its curve, lighting, haze and grade) |
| Ambient Light, Bounce Light | Ray-traced bounce light and its look (left off at the next start) |
| Flashlight | the flashlight's look (Tweaks) and BetterFlashlightNVSE.ini |
| Underwater | the under-water fog and the caustics seen from below |
| Water | the shape and shading of Enhanced water |
| Skin | Subsurface scattering's shading of skin |
| Materials (`vegas-materials`) | Physical lighting's own outfit classes and dry desert calibration (no row of their own) |
| Fog (`vegas-fog`) | Desert haze, Aerial perspective |
| Rain wetness (`vegas-materials`) | The engine's puddles on level ground (no row of their own) |

The launcher greys the same rows: the table is `VEGAS_REPLACES` in `crates/nvf-settings-layout`, which
reads the effects that are on from `VegasShaders.toml`. The code mod `vegas-shaders-nvf`, where the
port began, no longer draws, on or off. A new port that takes over a row adds itself to the table.

## 4. Grass

The same switch. Grass leans away from the player's feet and springs back
(`[Shaders.Grass.Interaction]`: `vegas_grass.rs` eases the centre and the push, `grass.wesl` `bent`
moves the blades in every pass, last frame's place included for motion vectors). Vegas Shaders'
Brightness 1.3 is left out: it answers its own daylight look, not this engine's light. Its other
grass settings are repairs to the original game's shaders, or off by default.

## 5. Rain wetness

The same switch, in place of the engine's puddles. `vegas_weather.rs` keeps the weather's side (how
wet, how full the puddles, how hard it rains; rain fills puddles in half a game hour and a clear
day dries them in three), `terrain_pbr.wesl` `vegas_wet` the surface's: rain darkens and glosses
what is open to the sky, puddles fill hollows with a soaked rim and outlast the rain, and rings
spread where drops land. `vegas_drops` puts drops on objects, people and what is held. Skin turns
smoother and shinier. A code mod's `GlobalWetness` drives the same look.

Nothing under a roof gets wet: 48 by 48 cells of 48 units round the player hold the highest
collision surface, by at most 96 rays a frame, only while something is wet or it snows. It counts
as cover from about a man's height over the point. Past that window all is open.

Different from Vegas Shaders: relief comes from the colour textures' light and dark, not height
maps; the drops are drawn by the shader, as Vegas Shaders' drop texture belongs to another mod, and
do not bend the picture under them; no floating debris; one surface with a film's gloss instead of
a second highlight over it.

All per-frame values travel in Bevy's `Globals` uniform (`VegasFrame`, def `NVF_VEGAS_FRAME`), so no
material holds them. Shaders without the def see the uniform as before.

## 6. Rain, sandstorms, snow and motion blur

`vegas_screen.rs` and `vegas_screen.wesl`, one pass where the heat haze's runs and only while one of
them draws. Rain comes with `vegas-materials`; `vegas-sandstorm`, `vegas-snow` and
`vegas-motion-blur` are rows of their own, off by default as in Vegas Shaders, and act at once.

Different from Vegas Shaders: the pass is after tone mapping, so the storm's glow toward the sun is
rolled off; the storm has no shelter behind walls, no lamp glow and no sun shadows in the dust;
rain takes 0.4 of the picture behind a drop in place of the bloom picture; motion blur is one pass,
and measured per 60th of a second, so the frame rate does not change it.

## 7. Skin

Its page's switch, with the materials switch on. In `sss.wesl` `vegas_skin` takes the place of the
engine's: Vegas Shaders' two highlights (a tight oily one and a broad one), light that spreads by
curvature, warm shadow edges, light through ears. The engine's Subsurface scattering row must be on:
it finds the skin and its curvature. Rain on skin is in section 5.

## 8. Water

Its page's switch. `water.wesl` takes Vegas Shaders' waves (`vegas_waves`), its sparkle, how light
is lost with depth, murk, Schlick reflection and soft shores; the engine's mirrored picture and
sky reflection are what it reflects.

**Under water** (Underwater's page; `vegas_finish.wesl` `submerged`): the view wavers, light plays on
the bottom, rays come down, and it darkens and thickens with distance and depth. The net of light is
worked out by the shader; Vegas Shaders reads a picture.

## 9. Snow on the ground

`vegas-snow` with `vegas-materials` on. `vegas_weather.rs` `lying` grows it over 0.3 of a game hour
of snowfall and thaws it over 12; `terrain_pbr.wesl` `vegas_snow` lays it on what faces up and is
open to the sky (the cover map of section 5), on landscape and objects. It is a colour and a
roughness: no added height and no footprints.

## 10. Fog, dust in the air and gun smoke

Rows `vegas-fog`, `vegas-dust-motes` and `vegas-gun-smoke`, in the same pass as section 6, off by
default, and act at once.

- **Fog**: thicker at night and dawn and by a share for the day, with drifting patches, lit toward
  the sun, plus half of what the weather itself asks for. Worked out along each line of sight; no
  3D grid and no shadows cast through it. On a clear noon it shows only far away.
- **Dust motes**: specks seen where a lamp's light falls, from the eight nearest lamps.
- **Gun smoke** (`vegas_smoke.rs`): up to 32 puffs, a burst and a trail from the barrel per shot,
  lit by the sun, the room, its lamps and the flash. Beams, flames and energy weapons make none. The
  barrel glows and shimmers when hot, sparks fly, a blast ripples the air, and rooms fill with haze.

## 11. Camera looks

`vegas_look.rs` and `vegas_look.wesl`, after the colour grade. Rows `vegas-local-exposure`,
`vegas-lens-smudges`, `vegas-dream` and `vegas-body-camera`, off by default, and act at once.

A sixteenth-size picture is measured first. One pass draws the first three and another the body
camera; each keeps its picture for the next frame. Nothing runs while all four are off.

Different from Vegas Shaders: local exposure blurs brightness with a plain weight, so a bright or
dark edge has a faint halo; lens smudges are drawn by the shader; the body camera has no time
stamp, microphone sound, wide view, autofocus or dropouts, and leaves exposure to Eye adaptation.

## 12. Sun and moon

Row `vegas-sun` (`vegas_sun.rs`), off by default, acts at once, under Physical lighting only.
Physical lighting already colours the sun by the air it shines through, dims it in bad weather and
draws the sky, the twilight and the glow round the moon. Those stay as they are. Added:

- **The path**: a circle that rises due east, stands 45 degrees over the south at midday and sets
  due west. It crosses the horizon when the game's own sun does, where Vegas Shaders takes the
  middle of sunrise and sunset: the dawn and dusk here are timed by that. The moon is opposite, as
  before. What people can see in the dark goes by the game's own path (`real_sun_dir_game`).
- **The balance** (`SkyState::light_balance`, in `physical_ibl::preset_scale`): the sky's light at
  0.6 under a clear midday sun and 0.75 under a full moon, less by cloud and rain.
- **The moon**: its light by its phase (1.4 times the game's when full and high, 0.08 when new),
  red near the horizon and silver high up, on the world and on the disc. A climate without a moon
  keeps its own night. It takes the place of `MoonlightNVSE.ini`'s phase brightness for the light.

PhysicalSunStrength's 1.55 is there while Vegas Shaders' tone mapping draws (section 19); without it
Physical lighting's own gain on the sun stands. Where the
reflection cube is on (Reflections on authored materials with a pack) that view's sky light is never
scaled, by a preset or by this, so the balance does nothing there.

## 13. Lamps

Row `vegas-lamps` (`vegas_lamps.rs`), off by default, acts at once, under Physical lighting only,
whose falloff stays. `LampPart` marks the drawn shapes of lamp models and small glowing ones as they
are placed; each placed point light takes after its own model, the glowing part within 48 units or
the lamp within 72:

- street, hanging, ceiling, desk lamps and the like: light down, half as much up; sconces a little.
- no lamp near: an invisible fill light; its highlights at 0.15.
- the highlight as big as the bulb, 3 to 48 units.
- fires, candles, warm flickers: redder as they dip, as bright as before.
- indoors, the room's flat light down to 0.72 with three or more lit lamps near.

The hood and the fill go to the shader in bits 8 to 15 of the light's flags (`NvfLampShapes`,
engine/vendor/README.md), read by the Physical lighting patch in `lights/display_shader.rs`.

Different from Vegas Shaders: water, people's skin, bounced light and light in the air do not know
the hoods.

**Sun Shadows** (its own page): a share of the sun's or moon's light comes through its shadows
(Darkness 0.75; 0.65 on a night without a moon). It travels in the same bits of the sun's flags.

## 14. Light worked out on the screen

`vegas_light.rs` and `vegas_light.wesl`, on the picture's linear light before bloom and tone mapping,
each at half size, smoothed along the surfaces, then laid on. Physical lighting only.

- **Ambient Occlusion** and **Bounce Light**, or both as **Ambient Light**: horizon-based occlusion
  (two lines, four steps each way) and eight samples of the lit surfaces near by. Surfaces' slopes
  come from the depth. Skylighting, the light grid and the ray-traced versions are not ported.
- **Volumetric Light**: 16 steps along each line of sight, each read against the sun's or moon's
  shadow maps; adds light and dims by the shaded air. Terrain and clouds beyond the shadow maps cast
  nothing in it. The ray-traced version, which Vegas Shaders has on with its DXVK build, is denser.
- **Reflections**: rays from wet ground and walls (by the rain's cover map, section 5), dry ground and
  floors, 24 growing steps, the sky where nothing is met. No cube of the surroundings and no
  per-material mirror: Physical lighting's reflections and the engine's own row have those.
- **The clouds' shade** (section 15).

## 15. Clouds

`vegas_clouds.rs`, `vegas_clouds.wesl` and `vegas_clouds_show.wesl`: Vegas Shaders' own march, noise and
numbers. A quarter-size picture each frame fills one of four pixels of a half-size one that is kept,
turned with the view and carried with the wind; a sphere round the eye shows it over the sky and
under everything else. A picture from above, 256 pixels wide, gives the shade on the ground. The
sky they fill goes by the weather's class, eased over 20 seconds. Not ported: measuring the
weather's own cloud textures, the physical sky's light on them, and clouds in the water's mirror.

## 16. The finish

`vegas_finish.rs` and `vegas_finish.wesl`, up to four passes after the engine's grade and before
section 11's: the air (near fog, heat haze, under water, the flashlight's beam), the sun (rays, glare),
the lens (depth of field, sharpening, water on the lens, low health), and the grade (colour
tables, Coloring, Cinema, Image Adjust, sky dither). They took over from the code mod
`vegas-shaders-nvf`, which is no longer needed and does not draw.

- **Tone Mapping** and **Bloom** (`vegas_tone.rs`) run before the engine's tone mapping and hold it
  back: Vegas Shaders' twelve curves, the weather's own colour, tint, contrast and brightness on the
  light, and its bloom of up to eight levels, blurred in stored values unless "Blur as light" is on.
- **Exposure**: the classic one, measured before the curve at 112 places and followed at an eye's pace. The eye
  adaptation mode, white balance and histogram are not ported.
- **Color Tables** (`vegas_lut.rs`): `.cube` files and strip pictures, by day, by night and indoors,
  from `VegasShaders\LUTs` in NVForever's folder or Vegas Shaders' own folder in Data.
- **Flashlight**: the engine's light with Vegas Shaders' colour, reach, width and place, and its beam in
  the air. The beam knows no shadows.

## 17. Particles, drops and cloth

- **Particles** (`vegas_particles.rs`): smoke, dust, blood and debris take the light of the sky or the
  room, the nearest 24 lamps and the sun, without shadows. Flames and flashes stay as they are.
- **Drops and Flakes** (`vegas_drops.rs`): up to 262,144 squares placed by the vertex shader from
  their number and the time; they land on the cover map's surfaces and splash. The picture's own
  rain and snow (section 6) rest meanwhile. Unlit by lamps.
- **Cloth** (`cloth_wind.rs`, `vegas_cloth.rs`): flags, banners, curtains, tarps and tents, by their
  texture's name. How loose each corner is, by its height, is baked into `UV_1`; bevy_pbr's `nvf_cloth`
  moves it in every pass alike. Worn coats and capes are not ported.

## 18. Not ported

- Blood: the fluid simulation, blood on hands and weapons. Footprints. World surface detail (moss,
  rust, damp at the waterline). Sleeves pulled in under the Pip-Boy.
- Worn cloth and its walking simulation.
- Everything ray traced or path traced: NVForever has its own rows for those.
- Anti-aliasing and upscaling (TAA, SMAA, FXAA, FSR, DLSS), HDR output, parallax, and the softness of
  shadow edges: the engine's rows do these.
- Repairs to the original engine, which this one does not need.
- Of the ported effects' settings: those of drawing speed, shadow maps, ray tracing, debug views and
  repairs to the original engine; GPU grass, the grass's normal maps; the eye adaptation mode of
  Exposure; a colour table before the tone mapping; normal-mapped flat clouds; multiple scattering in
  the air. The original reads some settings and does nothing with them; the menu leaves those out
  (WeatherModifier, PointLightMultiplier, RayDensity, RayVisibility, SunGlareEnabled, Sharpening's
  Clamp, Water on the Lens's Time).

## 19. How bright it is

`vegas_level.rs`. While Vegas Shaders' Tone Mapping draws, a scene is as bright as it is in New Vegas
with the same settings: its numbers are absolute there, so the port works them out from the weather's
colours every frame rather than leaning on NVForever's own strengths. Vegas Shaders lights with stored
(gamma) colours and decodes each product, so a scale of 0.5 is 0.22 of the light.

| Light | In Vegas Shaders | Here |
|---|---|---|
| Sun and moon | decode(sunlight x PhysicalSun or PhysicalMoon) x decode(LightingScale) | `vegas_sun::sunlight`, through `SkyState::physical_sun_color`, so clouds, water and fog have it too |
| All round | decode(ambient x balance) x decode(AmbientScale), the same from every side | `Shade` in place of the sky cube's diffuse part (`physical_ibl.rs`) |
| Sky | the weather's sky with the menu's colours over its cosine x decode(SkylightingScale); none from below, none indoors | the same |
| Lamps | decode(colour) x decode(LightingScale) | Physical lighting's 1.10, turned by `unit` |
| Picture | x weather's brightness x Exposure, then the curve | `vegas_tone.rs` |

`unit` turns the picture's light into Vegas Shaders' units before Exposure; what brings its own light
into the picture (clouds, light in the air, drops, particles) is divided by it (`ours`). Vegas Shaders
draws its fog, storm, rays and glare before its curve and the port draws them after, so those take the
curve themselves (`exposed`). The landscape's scales are what they are against the objects' (`land`).
Clouds do not darken the sky's light, as there. NVForever's eye adaptation rests.

Until 2026-12-25 the port's Exposure was a factor on NVForever's own brightness, about half of this.
A `VegasShaders.toml` saved by such a build has its Exposure put back once.

Checked by drawing: `vegas_gpu_light_is_as_bright_as_in_new_vegas` compares sunlit ground from noon to
a new moon with the formulas above.

## 20. The sky

`vegas_sky.rs`, the page Sky, Physical lighting only: SKY.pso.hlsl's gradient of the weather's three
sky colours, thicker at the horizon and lit on the sun's side, with a sunset's own colour; the air's
light over it, as bright over the whole sky as the weather's own (`eval_physical_sky`, NVForever's, where
Vegas Shaders has its table; Haze is turned to NVForever's measure of clear air); then colourfulness,
the tints by day, by night and at the horizon, and SkyMultiplier. sky.wesl `vegas_sky` draws it and the
flat cloud layers' own look; the CPU's copy (`Look`) gives fog, water, clouds and reflections the same
colours. Stars, the moon's disc and the sun's glare follow the page too. The twinkling is NVForever's
(Night sky detail), at the page's pace.
