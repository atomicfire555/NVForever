# Every Vegas Shaders effect on NVForever

Checked against Vegas Shaders 1.1.8 and NVForever's main branch on 2026-12-22.

## In this mod

Near fog (part of VolumetricFog), GodRays, SunGlare, DepthOfField, Sharpening, WaterLens, LowHF, Cinema, Coloring, ImageAdjust.

## In the engine build (the fork's Windows ZIP)

Settings > Graphics > Lighting and Effects, all off at first:

- Vegas Shaders materials: PBR, Specular, Terrain, Grass bending, WetWorld, Puddles, WetnessEffects, Precipitations
- Rows of their own: Sandstorm, Snow and SnowAccumulation, MotionBlur, VolumetricFog, DustMotes, gun smoke, LocalExposure,
  Lens, Dream, Bodycam
- Sun and moon, over NVForever's own Physical lighting: PhysicalSunArc, PhysicalSunAmbientBalance, PhysicalMoon
- Lamps: PhysicalLights

## NVForever already has its own version

Different code and a different look, but the same job. Names are the ones on NVForever's settings pages.

| Vegas Shaders | NVForever |
|---|---|
| AmbientOcclusion | Ambient occlusion |
| Sky's physical sky and twilight, PhysicalSun's colour | Physical lighting (experimental) |
| BounceLight | Screen-space bounce light (experimental) |
| Bloom, BloomLegacy | Bloom, Light glow |
| Tonemapping | Tonemapping preset |
| TAA, SMAA, FXAA, FSR, DLSS | Anti-aliasing, Upscaler, Frame generation |
| Reflections | Screen-space reflections (experimental) |
| Water | Water reflections, Mirrored reflections, Enhanced water effects |
| VolumetricClouds | Volumetric clouds (experimental) |
| Skin, SkinScattering | Subsurface scattering (experimental) |
| ShadowsExteriors, SunShadows, SunFar | Sun shadows, Longer sun shadows, Cloud shadows, Terrain shadows |
| ShadowsInteriors, PointShadows, PointShadows2 | ALCS (experimental), Ray-traced lamp shadows (experimental) |
| POM, Terrain | Terrain parallax, Terrain height blending, Terrain anti-tiling |
| HeatHaze | Heat haze (experimental) |
| Aerial tint | Aerial perspective (experimental), Desert haze (experimental) |
| HDR output | HDR output |
| LUT (`.cube` files) | A `[lut]` entry in a visual preset, in `Documents\My Games\NVForever\Tonemapping\`. Sizes 2 to 65. Strip-image LUTs must be converted to `.cube` first |
| Exposure, AvgLuma | Eye adaptation (it brightens only) |
| VolumetricLight | Volumetric light |

## Not ported

Cloth wind, lit Particles, GpuParticles, the Flashlight beam, Underwater's own look, SkyDither, and barrel glow, sparks and heat shimmer of the gun effects.

## Not needed

The parts that repair or speed up the original engine: draw call batching, GPU-driven world, distant land renderer, hidden object
culling, video memory and address space work, hook conflict checks, DitherBuster, the DXVK build.
NVForever is 64-bit and does not have the code they patch.
