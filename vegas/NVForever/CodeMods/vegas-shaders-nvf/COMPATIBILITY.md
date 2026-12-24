# Every Vegas Shaders effect on NVForever

Checked against Vegas Shaders 1.1.8 and NVForever's main branch on 2026-12-22.

## This mod is no longer needed

The engine build has everything that was in it (near fog, GodRays, SunGlare, DepthOfField, Sharpening,
WaterLens, LowHF, Cinema, Coloring, ImageAdjust), with Vegas Shaders' own menu on **O**. Turn this mod
off there: with both on, these effects are drawn twice.

## In the engine build (the fork's Windows ZIP)

Press O. All off at first; "As it comes" turns on what Vegas Shaders has on when it is installed.

- Light: the sun and moon, sun shadows, lamps, AmbientLight, AmbientOcclusion, BounceLight, VolumetricLight, Flashlight,
  Reflections, DustMotes, GodRays, SunGlare
- Weather: VolumetricFog, NearFog, Sandstorm, Snow, SnowAccumulation, GPUParticles, Precipitations, WetnessEffects, Puddles,
  VolumetricClouds, HeatHaze
- World: PBR, Specular, Terrain, Grass, Water, Underwater, Skin, Particles, Cloth (still cloth), GunFX
- Camera: MotionBlur, DepthOfField, Sharpening, WaterLens, LowHF, LocalExposure, Lens, Dream, Bodycam
- Picture: Tonemapping, Exposure, LUT, Bloom, ImageAdjust, Cinema, Coloring, SkyDither

## NVForever's own does the job

| Vegas Shaders | NVForever |
|---|---|
| Sky's physical sky and twilight, PhysicalSun's colour | Physical lighting |
| TAA, SMAA, FXAA, FSR, DLSS | Anti-aliasing, Upscaler, Frame generation |
| Soft shadow edges, SunFar, PointShadows | Shadow filter, Longer sun shadows, Terrain shadows, ALCS, ray-traced lamp shadows |
| POM, parallax ground | Terrain parallax, Terrain height blending, Terrain anti-tiling |
| HDR output | HDR output |
| Ray-traced and path-traced effects | The ray-tracing rows |

## Not ported

BloodFluid, HandBlood, Footprints, WorldSurface, PipboyFit, and cloth wind on worn coats.

## Not needed

The parts that repair or speed up the original engine: draw call batching, GPU-driven world, distant land renderer, hidden object
culling, video memory and address space work, hook conflict checks, DitherBuster, the DXVK build.
NVForever is 64-bit and does not have the code they patch.
