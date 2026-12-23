# Vegas Shaders in the engine (fork only)

**UNOFFICIAL.** Parts of [Vegas Shaders](https://github.com/adeesababa/VegasShaders) 1.1.8
(commit e2fedcb) rewritten for NVForever's renderer. Not made or supported by the Vegas Shaders
or NVForever authors. Vegas Shaders is GPL-3.0-or-later with additional terms
(`LICENSE-VegasShaders.md`); this code carries both. It must not be offered to NVForever itself:
Vegas Shaders builds on reverse-engineered game code, which NVForever's rules keep out.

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

Not ported: `RoughnessScale` (1.07 outdoors), `FadeIn` (maps load with the model here), the memory
budget (a 32-bit problem), `_coat` maps and the micro-shadow.

### Where it differs from Vegas Shaders on purpose

- **A normal map without an alpha** counts as a middling highlight mask (0.25). Vegas Shaders reads
  fully shiny there; NVForever found that makes beds and vending machines look wet.
- **The overall light, ambient and roughness scales** (1.15, 0.5, 1.07) are left out: they were tuned
  for Vegas Shaders' own tone mapping.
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
| God rays (code mod) | Sun shafts |
| Sharpening (code mod) | Sharpening |
| Materials (`vegas-materials`) | Physical lighting's own outfit classes and dry desert calibration (no row of their own) |
| Fog patches (`vegas-fog`) | Desert haze, Aerial perspective |
| Rain wetness (`vegas-materials`) | The engine's puddles on level ground (no row of their own) |

A new port that takes over a row adds itself there.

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

Skin's shading is not replaced. NVForever's Subsurface scattering row does the same job by the same
published methods (diffusion fitted to measured skin by curvature, two highlight lobes at 0.028
head on, light through thin parts, a blur on the screen). Rain on skin is ported (section 5). The
table's `sss` classes are not read.

## 8. Water

Water is not replaced. NVForever's Mirrored water, Water reflections and Water effects rows do what
Vegas Shaders' water does (reflections, waves, darkening with depth, soft shores, caustics and
haze under water), and also caustics seen from above, currents and placed pools.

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
  lit by the sun, the room, its lamps and the flash. Beams, flames and energy weapons make none. Not
  ported: barrel glow, sparks, heat shimmer, the blast's ripple and the haze that fills a room.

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

Left out: PhysicalSunStrength's 1.55, since Physical lighting has its own gain on the sun. Where the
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

The hood and the fill go to the shader in bits 8 to 10 of the light's flags (`NvfLampShapes`,
engine/vendor/README.md), read by the Physical lighting patch in `lights/display_shader.rs`.

Different from Vegas Shaders: water, people's skin, bounced light and light in the air do not know
the hoods.

## 14. Not ported

- Cloth in the wind: objects here have no vertex stage of their own, and it would have to be added
  to every pass (picture, depth, shadows, motion). It is off by default in Vegas Shaders.
- Particles lit by the scene, rain and snow as GPU particles, and the flashlight's beam.

The screen effects after tone mapping are a separate code mod (`vegas-shaders-nvf`) that needs no
engine change. Its `COMPATIBILITY.md` lists every Vegas Shaders effect and what does its job here.
