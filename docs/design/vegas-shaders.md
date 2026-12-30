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

- **The first start** (`vegas_first.rs`) of the game does the same by itself, once: by the player's own
  file where the game or the mod list has one, else "As it comes", with Physical lighting and Subsurface
  scattering, which the look needs. A look that was already picked stays, but gets Physical lighting if it
  was off. Whatever is switched off afterwards stays off; ray tracing waits for the player.
- **One table** (`engine/nvf-assets/src/vegas_values.rs`): every value's section, key, label, starts,
  bounds and note, and the pages. `P::X.v()` reads one anywhere in the engine. It makes
  `vegas_values.wesl` (`VEGAS_WRITE=1 cargo test -p nvf-assets --lib vegas_values`; the test fails
  while the two differ), so a shader reads `val(vv::X)` from `globals.vegas.values`, already blended
    between day and night, and between dry weather and rain where Vegas Shaders has values of their own
  for it. There is room for 1,536; the values after `SkyLightScale` are the processor's alone and are
  not sent, so there can be more of those. Words (file names, name lists, the camera's text) are `WORDS`.
- **The file** is `VegasShaders.toml` in NVForever's folder, under Vegas Shaders' own sections and
  keys (`vegas_settings.rs`). Saving changes only the lines that differ; comments and settings the
  port does not know stay. Every number is Vegas Shaders' own and means what it means there (section
  19). A file from before its newer defaults is brought up to them as Vegas Shaders does it
  (`brought_up`).
- **Switches**: the twelve effects ported first are rows of the Graphics page and are kept with
  NVForever's settings; the rest are `Enabled` values of the table and are in the menu alone.
  Materials and Cloth take effect at the next start; everything else at once.
- **NVForever's own rows on a page** (`vegas_menu.rs` `ENGINE`): where Vegas Shaders has a setting
  for something NVForever draws itself (shadow maps, anti-aliasing, frame generation, parallax), its
  page shows NVForever's row; changing it there changes it on the Graphics page.
- **`vegas/SETTINGS.md`** lists all 2,894 settings of Vegas Shaders 1.1.8 and what became of each.
- What only Physical lighting has light for (Ambient Light, Volumetric Light, Reflections, Tone
  Mapping, Bloom and the pages of section 1) does nothing without it.

## 1. Objects and materials (`vegas-materials`)

Settings > Graphics > Lighting and Effects > **Vegas Shaders materials (experimental)**. Off by
default. Needs Physical lighting; both are read at the start. For a test run:
`--graphics-only physical-pbr,vegas-materials`. The log says
`Vegas Shaders materials: on`, `off`, or `off (needs Physical lighting)`.

### What it does

NVForever's Physical lighting and Vegas Shaders' "PBR v2" both use GGX. They differ at a low angle: there
Vegas Shaders lets a rough surface shine only as much as its smoothness leaves over (`PBR_ROUGH_F90`),
masks the highlight as Karis has it (`SmithCorrelated` 0), spreads the rest evenly (Lambert), and gives a
shape whose flags ask for no highlight none at all. `nvf_vegas_sum` in the vendored `pbr_lighting.wesl`
does the same for what the port's materials reach, the landscape and the distant land and objects. Until
2026-12-27 they kept the engine's own sum, up to twenty times brighter toward a low sun: trees and bare
ground were white (`vegas_gpu_bare_trees_are_not_white_against_the_sun`). What is rough mirrors no sky
either, there as here.

Both sides of a two-sided shape are lit by its normals as they were made, as in the game and in Vegas Shaders;
Bevy turns them round on the back. Leaves have normals that look out of the plant whichever side shows, so
that turn had every other leaf on a plant's shaded side facing the sun behind it (`nif_material.wesl`).

They also differ in how each reads the game's 2010 textures, which know nothing of metal or roughness.
That reading is ported too:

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
on the shapes it reaches. It reaches opaque and cut-out objects (blended cut-outs too, as the cards of many
trees are), armour and weapons without a material pack's set. Distant objects are one plain rough class
without a highlight. Skin, eyes, hair, blended glass, grass, SpeedTree trees and water keep the engine's look.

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

A map whose name holds a word of the page Reflections' "Polished whatever their maps say" is as
smooth as that says, while the reflections go by the materials. `CreviceOn` keeps the sun and lamps
out of cracks by the map's occlusion (`nvf_crevice`); cars and power armour can have a coat of lacquer
(`nvf_lacquer`).

Not ported: `FadeIn` (maps load with the model here), the memory budget (a 32-bit problem) and
`_coat` maps.

### Where it differs from Vegas Shaders on purpose

- **A normal map without an alpha** counts as a middling highlight mask (0.25). Vegas Shaders reads
  fully shiny there; NVForever found that makes beds and vending machines look wet.
- **The light and ambient scales** (1.15, 0.5) act on the light itself while Vegas Shaders' tone
  mapping draws (section 19). Without it they count from where they start, on NVForever's own light.
- **Metal's reflections** are the engine's sky and room light at 0.75 times the class's share, not
  Vegas Shaders' own cube map.
- `metal=mask` is the guess, as in Vegas Shaders 1.1.8 itself while no mask is bound.
- `tint` (a debug view) is read and not used.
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

The page Landscape adds large patches of tone and tint, dust on top of things, sparkle, gullies on
far slopes and far land matched to near land (`terrain_pbr.wesl` `vegas_tuned`), each off to start with
as there.

NVForever already has its own parallax with self-shadows, height blending, anti-tiling, and large-scale
variation, and those stay (wet ground: section 5). A normal map without an alpha counts as no highlight. The
distant land is plain and rough, without a highlight, but for that page. "Sky light by direction" (`nvf_sky_way`) turns
the way a surface looks for the sky's light between straight up and its own way, the land with a value
of its own.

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
(`[Shaders.Grass.Interaction]`: `vegas_grass.rs` eases the centre and the push, `grass.wesl` `bent` moves the blades in every pass, last frame's place included for motion vectors). The page Grass
has the rest: tint, light through blades, lamps, normal maps, highlights, shade at the root, fading by
size on screen, and wind that rolls over the field in gusts (section 21, Wind).

A tuft is lit by the ground's normal, as there. Physical lighting's own canopy (rounded normals, light
through the blades and round their edges) and the engine's general reflection rest meanwhile (`canopy` in
`grass.rs`): against a low sun they made whole fields white. The sun's highlight is Vegas Shaders' own,
within 250 units (`tuft_shine`), and so are its normal maps. A tuft's vertex colour, dark at the roots, is on the
sun's light alone (`nvf_round_share`), its own shade is a plain share of all light, and the image space's Grass
Dimmer is on the sun in place of its Sunlight Dimmer (section 19).

**Blades** (`vegas_blades.rs`, the page 3D Grass, off to start with): the near grass as thousands of
blades instead of pictures on cards. Vegas Shaders draws them with a compute shader of its own; here
each tuft becomes a mesh of blades of three segments, coloured by its picture, that the grass's own
material lights, shadows and bends.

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
do not bend the picture under them; one surface with a film's gloss instead of
a second highlight over it.

All per-frame values travel in Bevy's `Globals` uniform (`VegasFrame`, def `NVF_VEGAS_FRAME`), so no
material holds them. Shaders without the def see the uniform as before.

**The arms and the gun** ("Gear Weather", off to start with; `vegas_weather.rs` `Gear`): rain wets them,
cold frosts them, storms and dry wind lay sand on them and wading leaves mud; each comes and goes at
its own pace (`marks[450]`, `[451]`; vegas_marks.wesl `vegas_gear`).

## 6. Rain, sandstorms, snow and motion blur

`vegas_screen.rs` and `vegas_screen.wesl`, one pass where the heat haze's runs and only while one of
them draws. Rain comes with `vegas-materials`; `vegas-sandstorm`, `vegas-snow` and
`vegas-motion-blur` are rows of their own, off by default as in Vegas Shaders, and act at once.

"Drops and Flakes" (`vegas_drops.rs`) has rain and snow as single drops in the world instead. The Frontier's
own weathers fall through it too, whatever is on here, and keep the clouds that mod painted in place of
Vegas Shaders' (`frontier_weather.rs`, docs/spec-notes/plugin-ports.md).

Different from Vegas Shaders: the pass is after tone mapping, so the storm's glow toward the sun is
rolled off; rain takes 0.4 of the picture behind a drop in place of the bloom picture; motion blur is one pass,
and measured per 60th of a second, so the frame rate does not change it.

## 7. Skin

Its page's switch, with the materials switch on. In `sss.wesl` `vegas_skin` takes the place of the
engine's: Vegas Shaders' two highlights (a tight oily one and a broad one), light that spreads by
curvature, warm shadow edges, light through ears. The engine's Subsurface scattering row must be on:
it finds the skin and its curvature. Rain on skin is in section 5. "Light spreads under the skin" is a
blur of the skin's light in five steps after the picture's light is done (`sss_blur.wesl`), and the
"pre-integrated" look has Vegas Shaders' own table's shape.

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
open to the sky (the cover map of section 5), on landscape and objects. "Kept spot by spot" (off to
start with, as there) keeps a map round the player instead: it melts first in the sun, drifts into
hollows and holds the tracks of your feet (`marks[7]`, the ink). It is a colour, a roughness and a
bump: the ground does not rise.

## 10. Fog, dust in the air and gun smoke

Rows `vegas-fog`, `vegas-dust-motes` and `vegas-gun-smoke`, in the same pass as section 6, off by
default, and act at once.

- **Fog**: thicker at night and dawn and by a share for the day, with drifting patches, lit toward
    the sun, plus half of what the weather itself asks for. Worked out along each line of sight, not in a
  3D grid. The sun's light in it is cut by the sun's shadow maps ("Shadows in the fog"). A layer near
  the ground, haze round lamps, thicker fog in valleys and the two older formulas are on its page. On a
  clear noon it shows only far away. How far is measured by the game's own far plane outdoors, 353,840
  units (from a log of Vegas Shaders 1.1.8 in the game). The glow round the sun is by the weather's own Sun
  Glare, about a fifth, and a quarter of that under clouds. Until 2026-12-27 it had neither, and the far
  plane was the sky's depth, less than half as far: land toward the sun was washed out, and what stood
  beyond that depth had no fog at all (`vegas_gpu_far_mountains_stand_in_the_fog`).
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
dark edge has a faint halo; lens smudges are drawn by the shader. The body camera has its time stamp
(the game's date), its wide view, a lens that hunts for focus, dropped frames, a microphone's sound
(nvf-play `vegas_mic.rs`, in the mix's way out) and a HUD that hides until it is needed; its exposure
is Eye adaptation's.

## 12. Sun and moon

Row `vegas-sun` (`vegas_sun.rs`), off by default, acts at once, under Physical lighting only.
Physical lighting already colours the sun by the air it shines through, dims it in bad weather and
draws the sky, the twilight and the glow round the moon. Those stay as they are. Added:

- **The path**: a circle that rises due east, stands 45 degrees over the south at midday and sets
  due west, from the middle of sunrise to the middle of sunset, as there. The dawn and dusk here are
  timed by the game's own sun, which is up from sunrise's begin to sunset's end: so below a sine of
  0.08, where Vegas Shaders holds its light, the sun creeps up and down instead. The sky itself and the
  disc in it take the sun where it would be without that (`sky_direction`, `PhysicalSunTrue` there): under the
  horizon from the middle of sunset, and gone from the sky's colours some 40 minutes later. The moon is opposite, as
  before. What people can see in the dark goes by the game's own path (`real_sun_dir_game`).
- **The balance** (`SkyState::light_balance`, in `physical_ibl::preset_scale`): the sky's light at
  0.6 under a clear midday sun and 0.75 under a full moon, less by cloud and rain.
- **The moon**: its light by its phase (1.4 times the game's when full and high, 0.08 when new),
  red near the horizon and silver high up, on the world and on the disc. A climate without a moon
  keeps its own night. It takes the place of `MoonlightNVSE.ini`'s phase brightness for the light.

- **For the effects** (`effects_light`): rays, glare, clouds, light in the air, storms and drops take the
  same light as the world does, as `UpdateMoonlight` scales `TESR_SunColor` for all of them.
- **The glow round the moon** (`sky_glow`, sky.wesl `vegas_sky`): Vegas Shaders' own while the page Sky is
  on. NVForever's (`lunar_scatter`) is made for its own brightness and washed the night out.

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

- **Ambient Occlusion**: by angles (the horizon along two lines, four steps each way) or the older shade
  (five pairs of places). **Bounce Light**: eight samples of the lit surfaces near by.
- **Ambient Light**: both in one search, 32 parts of each slice marked by what covers them first, with
  its light. Rooms can keep their brightness and sunlight stay unshaded.
- **Under roofs** (Skylighting): the sky's share of the light goes where the cover map of section 5
  has a roof over it, softened over the cells around. Vegas Shaders draws the world from above for it.
- **The light grid** (`vegas_grid.rs`, off with a strength of 0 as there): 32 x 32 x 16 cells round the
  eye, and finer ones close by, hold the light that surfaces sent out, their walls and the lamps' light
  on them, and pass it on from cell to cell. Vegas Shaders feeds it by day from a map drawn from the
  sun; here it is what the screen has shown.
- **Volumetric Light**: 16 steps along each line of sight, each read against the sun's or moon's
  shadow maps; adds light and dims by the shaded air. "The wide look" is longer, with a glow round the
  sun and the clouds' shade in it. Terrain beyond the shadow maps casts nothing in it.
- **Reflections**: rays on everything smooth enough, by the surfaces' own normals and roughness
  (surface_buffer.rs, asked for at the start), growing steps, then the light grid, the engine's live
  cube of the surroundings and the sky where nothing is met. With the page off, wet ground alone can
  mirror ("Rain and Wetness"). The gun in your hands and glass take the cube.
- Each keeps some of last frame's result, and "Light and reflections at full size" draws them so.
- **The clouds' shade** (section 15).

## 15. Clouds

`vegas_clouds.rs`, `vegas_clouds.wesl` and `vegas_clouds_show.wesl`: Vegas Shaders' own march, noise and
numbers. A quarter-size picture each frame fills one of four pixels of a half-size one that is kept,
turned with the view and carried with the wind; a sphere round the eye shows it over the sky and
under everything else. A picture from above, 256 pixels wide, gives the shade on the ground. The
sky they fill goes by the weather's class, eased over 20 seconds. Another view (the water's mirror)
sees the main view's clouds where they are on screen, at `WaterReflections`' strength, and none
elsewhere. Not ported: measuring the weather's own cloud textures.

NVForever's own clouds (`volumetric_clouds.rs`) keep a picture from frame to frame too, and theirs is
not held to what is new. A jump of the light, as when a setting is changed or time is waited away, left dark
squares in it; such a jump now starts it anew (`LightJumps`).

The page Cloud Shadows shades the ground by the game's flat layers instead (`cloud_shadows.rs`).

## 16. The finish

`vegas_finish.rs` and `vegas_finish.wesl`, two passes before the curve (the near fog; rays and glare, section
19) and up to four after the engine's grade and before section 11's: the air (heat haze, under water, the
flashlight's beam), the sun (rays and glare while NVForever tone maps),
the lens (depth of field, sharpening, water on the lens, low health), and the grade (colour
tables, Coloring, Cinema, Image Adjust, sky dither). They took over from the code mod
`vegas-shaders-nvf`, which is no longer needed and does not draw.

- **Tone Mapping** and **Bloom** (`vegas_tone.rs`) run before the engine's tone mapping and hold it
  back: Vegas Shaders' twelve curves, the weather's own colour, tint, contrast and brightness on the
  light, and its bloom of up to eight levels, blurred in stored values unless "Blur as light" is on.
- **Exposure**: measured before the curve at 112 places and followed at an eye's pace, by the average, by
  the histogram without its extremes, or as an eye that adapts and takes on the light's colour.
- **Old Bloom** and **DitherBuster** (which steadies the game's dithered fades) are pages of their own.
- **Color Tables** (`vegas_lut.rs`): `.cube` files and strip pictures, by day, by night and indoors,
    from `VegasShaders\LUTs` in NVForever's folder or Vegas Shaders' own folder in Data, before or after
  the curve.
- **Flashlight**: the engine's light with Vegas Shaders' colour, reach, width, place, sway, hot spot and
  lens rings, and its beam in the air. The beam knows no shadows.
- **Depth of Field**: also shaped highlights and the far distance.

## 17. Particles, drops and cloth

- **Particles** (`vegas_particles.rs`): smoke, dust, blood and debris take the light of the sky or the
  room, the nearest 24 lamps and the sun, without shadows. Flames and flashes stay as they are.
- **Drops and Flakes** (`vegas_drops.rs`): up to 262,144 squares placed by the vertex shader from
  their number and the time; they land on the cover map's surfaces and splash. The picture's own
  rain and snow (section 6) rest meanwhile. Unlit by lamps.
- **Cloth** (`cloth_wind.rs`, `vegas_cloth.rs`): flags, banners, curtains, tarps and tents, by their
  texture's name. How loose each corner is, by its height, is baked into `UV_1`; bevy_pbr's `nvf_cloth`
    moves it in every pass alike.

## 18. Not ported

`vegas/SETTINGS.md` has every setting by name. In short:

- **Of the ray tracing** (section 22), not yet: water and the gun in your hands by rays, and the fog's
  glow round lamps.
- **The path tracer**, left out: it needs a reordering of rays, which wgpu does not offer, and a denoiser
  like DLSS Ray Reconstruction to be playable.
- **Tessellation** (34): neither renderer path has a stage for it. Parallax does the near ground.
- **What repairs or works round the 2010 engine** (319): its memory, its render targets, its shaders'
  names, its shadow maps' own drawing. There is nothing here for them to act on.
- **Test and debug views** (195) and settings Vegas Shaders 1.1.8 itself reads and does nothing with (44).
- A few looks that need what this renderer does not have, named one by one at the end of that list.

## 19. How bright it is

`vegas_level.rs`. While Vegas Shaders' Tone Mapping draws, a scene is as bright as it is in New Vegas
with the same settings: its numbers are absolute there, so the port works them out from the weather's
colours every frame rather than leaning on NVForever's own strengths. Vegas Shaders lights with stored
(gamma) colours and decodes each product, so a scale of 0.5 is 0.22 of the light.

| Light | In Vegas Shaders | Here |
|---|---|---|
| Sun and moon | decode(sunlight x PhysicalSun or PhysicalMoon x the image space's Sunlight Dimmer) x decode(LightingScale) | `vegas_sun::sunlight`, through `SkyState::physical_sun_color`, so clouds, water and fog have it too |
| All round | decode(ambient x balance) x decode(AmbientScale), the same from every side | `Shade` in place of the sky cube's diffuse part (`physical_ibl.rs`) |
| Sky | the weather's sky with the menu's colours over its cosine x decode(SkylightingScale); none from below, none indoors | the same |
| Lamps | decode(colour) x decode(LightingScale) | Physical lighting's 1.10, turned by `unit` |
| Picture | x weather's brightness x Exposure, then the curve | `vegas_tone.rs` |

`unit` turns the picture's light into Vegas Shaders' units before Exposure; what brings its own light
into the picture (clouds, light in the air, drops, particles) is divided by it (`ours`). The fog, the near
fog, the rays and the glare come before the exposure, the bloom and the curve, as in Vegas Shaders: that is
what makes a low sun blaze (`vegas_screen.rs` `screen_pass::<true>`, then `vegas_finish.rs`
`finish_pass::<true>`). While NVForever tone maps they come after it, held down. Storms, smoke and motes
always come after and take the curve themselves (`exposed`). The landscape's scales are what they are against the objects' (`land`).
Clouds do not darken the sky's light, as there. NVForever's eye adaptation rests.

The Sunlight Dimmer (`SkyState::sun_scale`) is 1.21 on a clear day in the base game and about 3 under
some weather mods, which is what makes lit ground nearly white there. It is on surfaces alone: the effects,
the sheen and the rays' mirrors take the weather's own sunlight (`undimmed`), as `TESR_SunColor` is.
Nor is it on plants: grass has the image space's Grass Dimmer in its place, a plain number, and the leaves of
trees its Tree Dimmer, decoded with their light (`plants` in `vegas_screen.rs`; `globals.vegas.air` y and w).
Until 2026-12-27 grass had both, and was white wherever such a mod's sun fell on it
(`vegas_gpu_grass_keeps_the_weathers_own_sunlight`).
Checked against a log of Vegas Shaders 1.1.8 in the game (`the_sun_is_as_in_a_log_of_new_vegas`).

The sky's dome is a mesh with a depth, 175,000 units off overhead and 350,000 at the horizon. What Vegas
Shaders does where there is no depth has to be done from the dome on out here (`sky_from.wesl`, nearly
twice as far off at the horizon as overhead, for the farthest mountains stand between the two): until
2026-12-26 the clouds shaded the dome's own faces, and the god rays found no open sky.
The clouds are shown on the dome's own shape a quarter smaller, for a round one stuck out through its top.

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
colours. Stars, the moon's disc and the sun's glare follow the page too; the stars are as bright as their
picture, where NVForever has a quarter of it. The twinkling is NVForever's
(Night sky detail), at the page's pace.

## 21. Marks, blood, wind and coats

What comes and goes in the world travels in `VegasFrame::marks` (512 vectors) and `::ink` (small height
maps), whose layout is said in `vegas_marks.rs`; `vegas_marks.wesl` lays it on the surfaces before their
light. With `vegas-materials` on.

- **Footprints**: where a foot of yours lands, by the leg's own bones, a print the shape of the sole
  you wear, worked out from the boot's mesh; in sand, dirt and snow, fading by the page's times.
- **World Surface Detail**: dust in cracks, rust on bare metal, a dark and green edge above the water,
  moss on shaded stone. By place, slope and the material's class.
- **Blood** (`vegas_blood.rs`): a body that falls in sight bleeds a pool that creeps downhill and dries,
  worked out by the processor on a grid of half Vegas Shaders' fineness over a floor felt with rays;
  stumps spurt, blasts mark walls and run down them, gore flies, boots carry it off, and a close kill
  leaves drops on the camera. **Blood on Hands**: on the gloves and the weapon in view.
- **Wind** (`vegas_cloth.rs`): one wind, from the weather, for cloth, desert plants (`nvf_plant`) and grass.
- **Coats** (`vegas_coats.rs`): the skirt of a duster or a robe hangs from a ring of bones round the hips
  instead of riding the legs: it trails, the knees push it, the wind takes it. Vegas Shaders moves the
  points in the vertex shader. **Pip-Boy fit**: sleeves are drawn in under the casing.
- **Lamp pools** (`nvf_lamp_pool`): lamps that are bright near by and dim to nothing at the edge of their
  reach, off to start with.

The last vectors: `[449]` the textures' gamma, the way to the sky's light for the land (y) and all else (w);
`[450]` how wet, frosted, dusty and muddy the gear is; `[451]` a clock, snow and sand now, bare skin's share.

## 22. Ray tracing

Vegas Shaders traces rays in a 64-bit program beside the game; the port traces them in the engine, by
wgpu's ray queries. All of it starts off. Page **Ray Tracing**: `RTInteriors` and `RTExteriors` let it act
indoors and outdoors, each part has its own switch, and most go with their own page (Reflections,
Volumetric Light). It needs Physical lighting, a card and driver with ray queries, and one restart after
the first of the two is turned on: the engine's mesh memory is only made readable for rays at the start
(`VegasRaysPlugin::finish`), and never on a card that cannot trace.

- **What the rays know** (`vegas_rays.rs`): every solid or cut-out thing drawn within `SceneRadius`, a
  structure for each mesh from the engine's own vertices, one a frame of where they stand, nine words a
  triangle (`vegas_rays_feed.wgsl`) and a small picture of each texture. People and creatures are posed
  by their bones into a buffer of their own and made anew each time (`Actors`). Grass is a tuft a type
  (grass.rs `tufts_for_rays`), leaves are crossed cards that stand still (tree.rs `standing_cards`,
  `LeafCards`), the distance is out to `FarRadius` where asked. Shaders read it through `vegas_rays.wesl`.
- **Reflections, corners and bounce light** (`vegas_ray_mirror.rs`): rays, then what earlier frames
  found, then a smoothing. They take the place of the screen's own first passes in `vegas_light.rs`.
- **The sun's and the lamps' shadows** (`vegas_ray_shade.rs`): worked out before the main pass and read
  by the light loops, through the bindings of the engine's own ray traced effects (which never act under
  Physical lighting).
- **Light in the air** (`vegas_ray_air.rs`): only while another of these is traced, as theirs.

- **Opacity micromaps** (`vegas_ray_maps.rs`, `OpacityMicromaps`): a ray that meets a cut-out has to stop
  and ask the shader whether it hit a hole. A micromap splits each triangle into up to 65,536 small ones
  and says of each: solid, open, or ask. One is only said to be solid or open where every texel the
  shaders' own test could read there says so, so the picture stays the same. wgpu has no word for them;
  the engine's copy of wgpu-hal makes and builds them (`nvf_micromap.rs`), on cards whose driver has
  `VK_EXT_opacity_micromap` and only where the settings ask for them at the start.
  - Not said: that holes are open, while corners are traced as if cut-outs had none; that leaves are
    solid, while they let sunlight through (`LeafTransmission`).
  - Safeguards: before any thing gets one, rays are sent at triangles whose micromaps are known; then
    16,384 places on each new one are held against the shaders' test. One wrong answer turns them off for
    the run. A file, `VegasShaders.micromaps-tried`, stands in NVForever's folder until they have worked
    for 240 frames: found at a start, they stay off until the switch was turned off once.
  - Never run on a card that has them (2026-12-26). `vegas/checks/micromap-layer` stands in for one:
    every call is made and what is given to the card is looked through, but rays go on as without.

The rays are cast in compute passes: Mesa's software rays, which the tests use, read past a ray's end
for a fragment's helper lanes. The tests (`vegas_gpu_rays_*`, ignored without such a device) compare a
mirror with what stands before it, traced shadows and light in the air with the shadow maps', and look
for the shade of people, grass and leaves. Nothing of it has been timed on a real card.
