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
material pack's set. Skin, eyes, hair, blended glass, landscape, grass, trees, water and distant
buildings keep the engine's look.

A `VegasShaders.materials.txt` in the NVForever home replaces the built-in table; unreadable lines
are skipped and the first 12 errors are reported at startup. Unreadable or classless overrides fall back to the built-in table.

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

## 2. Not ported yet

`_rmaos` material maps, `sss` classes, the landscape's materials, skin, grass, water, sky, and the
screen effects before tone mapping. The screen effects after it are a separate code mod
(`vegas-shaders-nvf`) that needs no engine change.
