# Every Vegas Shaders effect on NVForever

Checked against Vegas Shaders 1.1.8 and NVForever's main branch on 2026-12-22.

## In this mod

Near fog (part of VolumetricFog), GodRays, SunGlare, DepthOfField, Sharpening, WaterLens, LowHF, Cinema, Coloring, ImageAdjust.

## Can still be ported as a code mod

These need only the picture, the depth and game state, which mods can read. The four-shader limit is the obstacle: they have
to share a pass with something above.

BloodLens, Bodycam, Dream, Sandstorm, Precipitations and Snow (the falling streaks and flakes), Underwater, SkyDither.
Snow build-up and puddles (SnowAccumulation, Puddles, WetWorld) would go through NVForever's surface weather API instead of a shader.

## NVForever already has its own version

Different code and a different look, but the same job. Names are the ones on NVForever's settings pages.

| Vegas Shaders | NVForever |
|---|---|
| AmbientOcclusion | Ambient occlusion |
| BounceLight | Screen-space bounce light (experimental) |
| Bloom, BloomLegacy | Bloom, Light glow |
| Tonemapping | Tonemapping preset |
| TAA, SMAA, FXAA, FSR, DLSS | Anti-aliasing, Upscaler, Frame generation |
| Reflections | Screen-space reflections (experimental) |
| Water | Water reflections, Mirrored reflections, Enhanced water effects |
| VolumetricClouds | Volumetric clouds (experimental) |
| PBR, Specular | Physical lighting (experimental) |
| Skin, SkinScattering | Subsurface scattering (experimental) |
| ShadowsExteriors, SunShadows, SunFar | Sun shadows, Longer sun shadows, Cloud shadows, Terrain shadows |
| ShadowsInteriors, PointShadows, PointShadows2 | ALCS (experimental), Ray-traced lamp shadows (experimental) |
| POM, Terrain | Terrain parallax, Terrain height blending, Terrain anti-tiling |
| HeatHaze | Heat haze (experimental) |
| VolumetricFog's aerial tint | Aerial perspective (experimental), Desert haze (experimental) |
| HDR output | HDR output |
| LUT (`.cube` files) | A `[lut]` entry in a visual preset, in `Documents\My Games\NVForever\Tonemapping\`. Sizes 2 to 65. Strip-image LUTs must be converted to `.cube` first |
| Exposure, AvgLuma | Eye adaptation (it brightens only) |
| VolumetricLight | Volumetric light |

## Would need changes to NVForever itself

The mod API has no way to replace a material's shader, read normals or materials, keep last frame's picture, load a texture into
a shader, or draw before tone mapping.

- Object, terrain, grass, skin and water shaders (the replacements for the game's own SM3, SLS and SPEEDTREE shaders)
- LocalExposure (no history and no pass before tone mapping)
- Full VolumetricFog as Vegas Shaders draws it (3D grids, shadow maps), MotionBlur (no previous camera)
- GpuParticles, Particles, DustMotes, GunFX smoke and barrel haze, BloodFlow, footprints, cloth wind, Flashlight beam
- AmbientLight's sky light, WetnessEffects on characters and gear

## Not needed

The parts that repair or speed up the original engine: draw call batching, GPU-driven world, distant land renderer, hidden object
culling, video memory and address space work, hook conflict checks, DitherBuster, the DXVK build.
NVForever is 64-bit and does not have the code they patch.
