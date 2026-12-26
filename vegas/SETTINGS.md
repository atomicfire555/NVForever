# Every setting of Vegas Shaders 1.1.8, and what became of it

UNOFFICIAL port; this list is written by a script from Vegas Shaders 1.1.8's own defaults file
(2,894 settings) and the port's table (`engine/nvf-assets/src/vegas_values.rs`).

| What | Settings |
|---|---|
| **In the O menu**: ported, under the same names; your own `VegasShaders.toml` is read | 1,655 |
| **NVForever's own does it**: the engine has the same thing already, and its own setting for it is shown on the page named | 345 |
| **Ray tracing: not here yet, or of the old helper program**: Vegas Shaders traces rays in a program of its own (`NvrRtHelper.exe`) beside the old 32-bit game. Here the engine traces them itself (page Ray Tracing): reflections, the sun's and the lamps' shadows, corners, bounce light and the light in the air. **Not yet**: water and the gun in your hands by rays, and the fog's glow round lamps. **Left out**: the path tracer (`PT...`), too slow here to play with. The rest are the helper program's own workings | 284 |
| **Needs tessellation**: real bumps on the ground and on rocks. The graphics layer NVForever draws with (wgpu) cannot split triangles on the graphics card. Off to start with in Vegas Shaders | 34 |
| **Of the old engine**: speeds up or repairs the old game's own renderer, which is not here | 317 |
| **A test or a log** for its makers | 195 |
| **Does nothing in Vegas Shaders 1.1.8 either** | 40 |
| **Not here**, for the reason given | 24 |

## Where the port differs

- **Grass shadows and each view's own depth of field start on** here where theirs start off by a
  mistake of that version's defaults.
- **Volumetric Light, "The wide look"** is what theirs has only while it traces rays; here the shadow
  maps can do it too, by a switch of its own that starts off.
- **Ray tracing**: people are made anew for the rays each time they move, where theirs moves what it
  made; the light in the air is traced for each half-size pixel, where theirs asks a coarser grid; a
  ray's end has no highlights, as theirs has none.
- **Opacity micromaps** start off here (theirs start on) until they have been seen to work on real cards.
- **The light grid** learns by day too from what the screen has shown; theirs draws a map from the sun.
- **Reflections by the surfaces' materials** (roughness, metal, bumps) need one restart after the page is first turned
  on: the engine keeps that picture only when it is asked for at the start. Until then the shape alone counts.
- **Old Bloom** rests while Bloom is on.
- **The body camera** hides the HUD at once where theirs fades it.
- **The fog's glow round lamps** passes through walls; theirs needs rays to stop it.
- **A pool of blood**: 16 at once.
- **The clouds' shade on water** is a share of all its light; theirs works on the water's own colour.


### Main.CameraMode.Main

| Setting | Starts at | Here |
|---|---|---|
| ChasingFirst | false | NVForever's own does it: its own third-person and free cameras |
| ChasingThird | false | NVForever's own does it: its own third-person and free cameras |
| Crosshair | 0 | NVForever's own does it: its own third-person and free cameras |
| Enabled | false | NVForever's own does it: its own third-person and free cameras |
| FoV | 90.0 | NVForever's own does it: its own third-person and free cameras |

### Main.CameraMode.Positioning

| Setting | Starts at | Here |
|---|---|---|
| AimingOffsetX | -1.0 | NVForever's own does it: its own third-person and free cameras |
| AimingOffsetY | 15.0 | NVForever's own does it: its own third-person and free cameras |
| AimingOffsetZ | 4.5 | NVForever's own does it: its own third-person and free cameras |
| DialogOffsetX | -50.0 | NVForever's own does it: its own third-person and free cameras |
| DialogOffsetY | -50.0 | NVForever's own does it: its own third-person and free cameras |
| DialogOffsetZ | 10.0 | NVForever's own does it: its own third-person and free cameras |
| OffsetX | 0.0 | NVForever's own does it: its own third-person and free cameras |
| OffsetY | 15.0 | NVForever's own does it: its own third-person and free cameras |
| OffsetZ | 5.0 | NVForever's own does it: its own third-person and free cameras |

### Main.Develop.Main

| Setting | Starts at | Here |
|---|---|---|
| DebugMode | false | A test or a log |
| DebugVar1 | 0.0 | A test or a log |
| DebugVar2 | 0.0 | A test or a log |
| DebugVar3 | 0.0 | A test or a log |
| DebugVar4 | 0.0 | A test or a log |
| TraceShaders | 25 | A test or a log |
| FailShaders |   | A test or a log |
| GpuDebugLabels | false | A test or a log |
| RenderDocCaptureKey | 0 | A test or a log |
| RenderDocCaptureFrames | 1 | A test or a log |
| FlashSelfTestEvery | 0 | A test or a log |
| FlashSelfTestEffect | VolumetricLight | A test or a log |
| CrashTest | 0 | A test or a log |
| StallTest | 0 | A test or a log |
| FrameJournal | false | A test or a log |
| ShaderSlotCapOverride | 0 | A test or a log |
| RtAtlasSlotCap | 0 | A test or a log |
| TargetInventory | false | A test or a log |

### Main.Develop.PixelInspector

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | Does nothing in Vegas Shaders 1.1.8 either |
| X | 960 | A test or a log |
| Y | 540 | A test or a log |
| LogEvery | 0 | A test or a log |

### Main.Develop.ShaderCounters

| Setting | Starts at | Here |
|---|---|---|
| ReflectionsHiZ | false | A test or a log |

### Main.Develop.PerformanceProbe

| Setting | Starts at | Here |
|---|---|---|
| LiveKey | 88 | A test or a log |
| LiveKeyShift | true | A test or a log |
| LiveSampleHz | 500 | A test or a log |
| NearDepth | 8 | A test or a log |
| SpikeMs | 33.4 | A test or a log |
| MaxSpikes | 200 | A test or a log |
| AutosaveSeconds | 60.0 | A test or a log |
| FrameCsvMaxMB | 64 | A test or a log |
| LiveRequest | 0 | A test or a log |
| LiveHud | true | A test or a log |

### Main.Transitions.Main

| Setting | Starts at | Here |
|---|---|---|
| TransitionCurvePower | 1.0 | In the O menu: Sun and Moon |

### Main.FlyCam.Main

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | NVForever's own does it: its own third-person and free cameras |
| KeyAdd | 78 | NVForever's own does it: its own third-person and free cameras |
| KeySubtract | 74 | NVForever's own does it: its own third-person and free cameras |
| ScrollMultiplier | 2.0 | NVForever's own does it: its own third-person and free cameras |
| StepValue | 1.0 | NVForever's own does it: its own third-person and free cameras |

### Main.FrameRate.SmartControl

| Setting | Starts at | Here |
|---|---|---|
| FlowControl | -0.5 | Of the old engine |
| SmartControl | false | Of the old engine |
| SmartControlFPS | 60 | Of the old engine |

### Main.FrameRate.Stuttering

| Setting | Starts at | Here |
|---|---|---|
| BackgroundThreadPriority | 5 | Of the old engine |
| SmartBackgroundProcess | false | Of the old engine |

### Main.Main.Misc

| Setting | Starts at | Here |
|---|---|---|
| RetryFailedEffects | true | Of the old engine |
| RenderEffects | true | Of the old engine |
| LockpickEffects | false | Of the old engine |
| RenderPreTonemapping | true | Of the old engine |
| ReplaceIntro | false | Of the old engine |
| ScreenshotKey | 87 | Of the old engine |
| HDRScreenshot | false | Of the old engine |
| DxvkDescriptorHeapOff | true | Of the old engine |
| DxvkAdapterNameFromPrefs | true | Of the old engine |
| DxvkSkipUnusedIcd | true | Of the old engine |
| DxvkCompilerThreads | 3 | Of the old engine |
| DxvkPresentInterval | -1 | Of the old engine |
| AssetHelper | true | Of the old engine |
| PresetOldDefaults | false | Of the old engine |
| FlashDetect | false | Of the old engine |
| FlashStages | 1 | Of the old engine |
| BeatDetect | false | Of the old engine |
| HistoryWatch | false | Of the old engine |
| RenderScaleGuard | true | Of the old engine |
| IgnorePluginConflicts | false | Of the old engine |
| BlendedLayerFix | true | Of the old engine |
| PresetManagerEnabled | false | Of the old engine |
| MoreLampsPerObject | true | Of the old engine |
| LampsInOnePass | false | A test or a log |
| LampCapsStats | 0 | A test or a log |
| ManyLampsGlow | true | Of the old engine |
| ManyLampsOnePass | true | Does nothing in Vegas Shaders 1.1.8 either |
| LightCommonLamps | true | Of the old engine |
| LampTableCheck | false | A test or a log |
| ClusteredLamps | 0 | Of the old engine |
| LandAllLamps | false | Of the old engine |
| LampsDepthFirst | 0 | Does nothing in Vegas Shaders 1.1.8 either |
| LampsDepthFirstMinLamps | 0 | A test or a log |
| LampsDepthFirstCount | 0 | A test or a log |
| LampReachMargin | 16.0 | Of the old engine |
| SpecularLODPasses | false | Of the old engine |
| ActorsInOnePass | false | Of the old engine |
| PbrPopLog | 0 | A test or a log |
| CasterView | 0 | A test or a log |
| GBufferCensus | 0 | A test or a log |
| GBufferCensusEvery | 10.0 | A test or a log |
| GBufferCensusMerge | 0 | A test or a log |
| LampCapsCensus | 0 | A test or a log |
| PbrPopSpecLODEnd | 0.0 | A test or a log |
| ShaderFallback | true | Of the old engine |
| GameShaderPairCheck | true | Of the old engine |
| GameShaderPairRepair | true | Of the old engine |
| ParityTest | false | A test or a log |
| ParitySection | Shaders.ShadowsInte… | A test or a log |
| ParityKey | Live | A test or a log |
| ParityFrames | 64 | A test or a log |
| ParityCount | 3 | A test or a log |

### Main.Main.Performance

| Setting | Starts at | Here |
|---|---|---|
| PassSort | 0 | A test or a log |
| MergeCopies | 0 | A test or a log |
| GpuDrivenWorld | true | Of the old engine |
| GpuDrivenWorldTwoPass | true | Of the old engine |
| GpuDrivenWorldDebug | 0 | A test or a log |
| GpuDrivenWorldOuterRing | 11 | Of the old engine |
| GpuDrivenWorldOuterTexMax | 1024 | Of the old engine |
| GpuDrivenWorldOuterGrassRing | 7 | Of the old engine |
| TextureOffload | false | Of the old engine |
| TextureOffloadMinDim | 1024 | Of the old engine |
| SkipRedundantConstants | true | Of the old engine |
| PortalVisibilityCulling | true | Of the old engine |
| BatchBoneUploads | true | Of the old engine |
| FastConstantMapSort | true | Of the old engine |
| LeanHooks | true | Of the old engine |
| SettingsCache | true | Of the old engine |
| SkinnedShadowFaceTest | true | Of the old engine |
| ParallelShaderCompile | true | Of the old engine |
| ShaderCompileThreads | 0 | Of the old engine |
| NewEffectCompiler | true | Of the old engine |
| EffectNoPreshaders | false | A test or a log |
| ShaderWarmUp2 | 0 | Of the old engine |
| ShaderWarmUp2BudgetMs | 150 | Of the old engine |
| ShaderWarmUp2MinMs | 0.0 | Of the old engine |
| GrassTiming | 0 | A test or a log |
| ArrivalSampler | 0 | A test or a log |
| IOWorker2 | 1 | Of the old engine |
| HiddenObjectCulling | false | Of the old engine |
| PreDecodeCache | true | Of the old engine |
| FastCasterHash | true | Of the old engine |
| CasterListCache | false | Of the old engine |
| SkyOnWorker | true | Of the old engine |
| SkyOnWorkerCheck | 0 | A test or a log |
| MenuHiddenLean | false | Of the old engine |
| Occlusion | 1 | Of the old engine |
| OcclusionWorker | true | Of the old engine |
| OcclusionDebug | 0 | A test or a log |
| LampScissor | true | Of the old engine |
| LampScissorExact | true | Of the old engine |
| TrimLampPasses | true | Of the old engine |
| LampPassOrderLog | 0 | A test or a log |
| HiddenObjectCullingMaxAge | 4 | Of the old engine |
| FrameChain | true | Of the old engine |
| CompositeApply | true | Of the old engine |
| ChainUsesGameTexture | true | Of the old engine |
| MergedDepthNormals | false | Of the old engine |
| SkipIdentityExposure | true | Of the old engine |
| AvgLumaCompute | true | Does nothing in Vegas Shaders 1.1.8 either |
| AvgLumaComputeCheck | 0 | A test or a log |
| NvrDxvkPasses | true | Does nothing in Vegas Shaders 1.1.8 either |
| NvrDxvkDeferred | true | Of the old engine |
| NvrDxvkVariants | true | Of the old engine |
| NvrDxvkStencil | true | Of the old engine |
| NvrDxvkAmbientLight | true | Of the old engine |
| NvrDxvkClouds | true | Of the old engine |
| NvrDxvkMixCheck | false | A test or a log |
| NvrDxvkKeepD3D9 |   | Of the old engine |
| NvrDxvkTestSuffix |   | Of the old engine |
| AmbientLightSmoothCompute | false | Does nothing in Vegas Shaders 1.1.8 either |
| AmbientLightBlurCompute | false | Does nothing in Vegas Shaders 1.1.8 either |
| NvrDxvkReplacements | false | Does nothing in Vegas Shaders 1.1.8 either |
| NvrSm6Shaders | false | Does nothing in Vegas Shaders 1.1.8 either |
| NvrDxvkDisplacement | false | Does nothing in Vegas Shaders 1.1.8 either |
| LampMaskScissor | true | Of the old engine |
| InteriorShadowFold | true | Of the old engine |
| InteriorShadowFoldRound | 0 | A test or a log |
| CubeFaceCopySkip | true | Of the old engine |
| CubeFaceCopySkipCheck | 0 | A test or a log |
| CubeFaceViewCull | true | Of the old engine |
| CubeFaceViewCullCheck | 0 | A test or a log |
| InteriorShadowFoldCheck | 0 | A test or a log |
| FogReferenceTest | 0 | A test or a log |
| LampMaskScissorCheck | 0 | A test or a log |
| SlimDepthBuffer | true | Of the old engine |
| ReShadeDepthCompat | false | Of the old engine |
| ReShadeNVRDepth | true | Of the old engine |
| ReShadeBeforeHUD | true | Of the old engine |
| ReShadeUnderNVRMenu | true | Of the old engine |
| ReShadeDepthNearRemap | true | Of the old engine |
| ReShadeMenuGuard | false | Of the old engine |
| ReShadeMenuGuardEffects |   | Of the old engine |
| ReShadeMenuGuardVATS | false | Of the old engine |
| ReShadeGameValues | true | Of the old engine |
| ReShadeDepthCheck | 0 | A test or a log |
| WorldSceneGuard | true | Of the old engine |
| MenuSceneGuard | true | Of the old engine |
| TargetReleaseSeconds | 0.0 | Of the old engine |

### Main.Main.RayTracing

| Setting | Starts at | Here |
|---|---|---|
| RTInteriors | false | In the O menu: Ray Tracing |
| RTExteriors | false | In the O menu: Ray Tracing |
| SceneRadius | 8192 | In the O menu: Ray Tracing |
| FarObjectLOD | false | In the O menu: Ray Tracing |
| FarLandLOD | false | In the O menu: Ray Tracing |
| FarRadius | 40000 | In the O menu: Ray Tracing |
| ActorUpdateInterval | 1 | In the O menu: Ray Tracing |
| ActorRadius | 3000.0 | In the O menu: Ray Tracing |
| FirstPersonBody | true | Ray tracing: not here yet, or of the old helper program |
| ActorStillSkip | false | In the O menu: Ray Tracing |
| ActorStillThreshold | 0.05 | In the O menu: Ray Tracing |
| ActorRebuildInterval | 8 | Not here: the graphics library makes a structure anew each time, never moves one |
| FaceMorphs | true | Ray tracing: not here yet, or of the old helper program |
| FaceMorphRadius | 800.0 | Ray tracing: not here yet, or of the old helper program |
| Actors | true | In the O menu: Ray Tracing |
| AlphaTested | true | In the O menu: Ray Tracing |
| BlendedHair | true | In the O menu: Ray Tracing |
| PTScreenOwn | true | Ray tracing: not here yet, or of the old helper program |
| PTOwnShadows | true | Ray tracing: not here yet, or of the old helper program |
| PTAlbedoGamma | true | Ray tracing: not here yet, or of the old helper program |
| PTScreenOwnNarrow | true | Ray tracing: not here yet, or of the old helper program |
| PTWaterMask | true | Ray tracing: not here yet, or of the old helper program |
| PTGrassOwnPixel | true | Ray tracing: not here yet, or of the old helper program |
| PTAlbedoCoverage | true | Ray tracing: not here yet, or of the old helper program |
| PTHairOverSky | true | Ray tracing: not here yet, or of the old helper program |
| PTFlashOwnPixels | true | Ray tracing: not here yet, or of the old helper program |
| PTFlashRasterShape | false | Ray tracing: not here yet, or of the old helper program |
| PTGlowTexel | 0.02 | Ray tracing: not here yet, or of the old helper program |
| PTBumpNormals | true | Ray tracing: not here yet, or of the old helper program |
| PTBumpDetail | 1.0 | Ray tracing: not here yet, or of the old helper program |
| PTMatteNoHighlight | true | Ray tracing: not here yet, or of the old helper program |
| PTRoughFresnel | 1.0 | Ray tracing: not here yet, or of the old helper program |
| Decals | true | In the O menu: Ray Tracing |
| AlphaDetail | 256 | In the O menu: Ray Tracing |
| AlbedoDetail | 128 | In the O menu: Ray Tracing |
| RealTextures | true | Ray tracing: not here yet, or of the old helper program |
| OpacityMicromaps | true | In the O menu: Ray Tracing |
| RealTextureMaxSize | 0 | Ray tracing: not here yet, or of the old helper program |
| RealTextureBudgetMB | 0 | Ray tracing: not here yet, or of the old helper program |
| VramWatch | true | Ray tracing: not here yet, or of the old helper program |
| AtlasSlotReuse | true | Ray tracing: not here yet, or of the old helper program |
| RealTextureKeepFrames | 3600 | Ray tracing: not here yet, or of the old helper program |
| IdleStopMinutes | 5.0 | Ray tracing: not here yet, or of the old helper program |
| RidersWithSameFrame | true | Ray tracing: not here yet, or of the old helper program |
| DisplaceTextureRelease | true | Ray tracing: not here yet, or of the old helper program |
| ActorFlushPerSpace | true | Ray tracing: not here yet, or of the old helper program |
| SceneLogCap | 3000 | Ray tracing: not here yet, or of the old helper program |
| AtlasPipelineRetry | 600 | Ray tracing: not here yet, or of the old helper program |
| OverlapExchange | 0 | Ray tracing: not here yet, or of the old helper program |
| HelperRestarts | 0 | Ray tracing: not here yet, or of the old helper program |
| RealTextureCompressed | true | Ray tracing: not here yet, or of the old helper program |
| RealNormalMaps | true | Ray tracing: not here yet, or of the old helper program |
| Displacement | true | Ray tracing: not here yet, or of the old helper program |
| DisplaceSpacing | 16.0 | Ray tracing: not here yet, or of the old helper program |
| DisplaceMaxSplit | 8 | Ray tracing: not here yet, or of the old helper program |
| DisplaceRefresh | 32.0 | Ray tracing: not here yet, or of the old helper program |
| DisplaceTrianglesPerFrame | 2000000 | Ray tracing: not here yet, or of the old helper program |
| DisplaceMaxTriangles | 262144 | Ray tracing: not here yet, or of the old helper program |
| GlowTextures | true | In the O menu: Ray Tracing |
| NormalTextures | false | Ray tracing: not here yet, or of the old helper program |
| HitTextures | true | Ray tracing: not here yet, or of the old helper program |
| Compact | false | Ray tracing: not here yet, or of the old helper program |
| DenoiseBackbone | false | Ray tracing: not here yet, or of the old helper program |
| DenoiseTimeBased | true | Ray tracing: not here yet, or of the old helper program |
| DenoiseMaxHistorySeconds | 0.0 | Ray tracing: not here yet, or of the old helper program |
| BuildTrianglesPerFrame | 0 | In the O menu: Ray Tracing |
| BuildNearRadius | 2048.0 | In the O menu: Ray Tracing |
| LeafCards | 0 | In the O menu: Ray Tracing |
| LeafCardsOpaque | false | Ray tracing: not here yet, or of the old helper program |
| PlantSway | true | Ray tracing: not here yet, or of the old helper program |
| CullSmallAngle | 0.0 | In the O menu: Ray Tracing |
| Grass | true | In the O menu: Ray Tracing |
| GrassRadius | 1500.0 | In the O menu: Ray Tracing |
| GrassMaxTufts | 8192 | In the O menu: Ray Tracing |
| ArenaMB | 32 | Ray tracing: not here yet, or of the old helper program |
| HelperWait | 1 | Ray tracing: not here yet, or of the old helper program |
| HelperGpuPriority | 1 | Ray tracing: not here yet, or of the old helper program |
| PTRealtime | false | Ray tracing: not here yet, or of the old helper program |
| ReferencePT | false | Ray tracing: not here yet, or of the old helper program |
| PTBounces | 4 | Ray tracing: not here yet, or of the old helper program |
| PTSamples | 1 | Ray tracing: not here yet, or of the old helper program |
| PTMaxSamples | 4096 | Ray tracing: not here yet, or of the old helper program |
| PTSky | 0.25 | Ray tracing: not here yet, or of the old helper program |
| PTAmbient | 0.0 | Ray tracing: not here yet, or of the old helper program |
| PTGlow | 1.0 | Ray tracing: not here yet, or of the old helper program |
| PTClamp | 0.0 | Ray tracing: not here yet, or of the old helper program |
| PTExposure | 1.0 | Ray tracing: not here yet, or of the old helper program |
| PTSplit | 0.0 | Ray tracing: not here yet, or of the old helper program |
| PTDebugView | 0 | A test or a log |
| PTPrimary | true | Ray tracing: not here yet, or of the old helper program |
| PTSpecular | true | Ray tracing: not here yet, or of the old helper program |
| PTDenoise | false | Ray tracing: not here yet, or of the old helper program |
| PTReplace | false | Ray tracing: not here yet, or of the old helper program |
| PTGameLamps | 4 | Ray tracing: not here yet, or of the old helper program |
| PTGlowLights | false | Ray tracing: not here yet, or of the old helper program |
| PTGlowFromFrame | true | Ray tracing: not here yet, or of the old helper program |
| PTLightGrid | true | Ray tracing: not here yet, or of the old helper program |
| PTLightGridMinLamps | 40 | Ray tracing: not here yet, or of the old helper program |
| PTBounceAlpha | 1 | Ray tracing: not here yet, or of the old helper program |
| PTBounceDistance | 0 | Ray tracing: not here yet, or of the old helper program |
| PTIndirectClamp | 0 | Ray tracing: not here yet, or of the old helper program |
| PTRealtimeClamp | 4 | Ray tracing: not here yet, or of the old helper program |
| PTBounceRoughen | -1 | Ray tracing: not here yet, or of the old helper program |
| PTBlendedLayer | 0 | Ray tracing: not here yet, or of the old helper program |
| PTRealtimeLevel | 0 | Ray tracing: not here yet, or of the old helper program |
| PTCacheShort | 0 | Ray tracing: not here yet, or of the old helper program |
| PTRouletteFrom | 0 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseIterations | 2 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseHistory | 32 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseClamp | 0.0 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseCeiling | 200 | Ray tracing: not here yet, or of the old helper program |
| PTEarlyLook | 0 | Ray tracing: not here yet, or of the old helper program |
| PTStandDownRT | true | Ray tracing: not here yet, or of the old helper program |
| PTReflectionsOff | true | Ray tracing: not here yet, or of the old helper program |
| PTFarBlend | true | Ray tracing: not here yet, or of the old helper program |
| PTFarBlendWidth | 0.2 | Ray tracing: not here yet, or of the old helper program |
| PTFarBlendShadows | false | Ray tracing: not here yet, or of the old helper program |
| PTGameFog | 1.0 | Does nothing in Vegas Shaders 1.1.8 either |
| PTFarMatch | 0 | Ray tracing: not here yet, or of the old helper program |
| PTFarMatchLimit | 2.0 | Ray tracing: not here yet, or of the old helper program |
| PTFarMatchReach | 0.5 | Ray tracing: not here yet, or of the old helper program |
| PTFarView | 0 | Ray tracing: not here yet, or of the old helper program |
| PTDenoisePeopleHistory | 4.0 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseAntiLag | 3.0 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseGuide | 0.35 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseSplit | true | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseSplitSun | true | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseVirtual | true | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseMirrorHistory | 12.0 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseMirrorSurface | 0.1 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseObjectMotion | true | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseMovingHistory | 8 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseUnderRr | 0 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseHistoryFix | 3.0 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseMeanVariance | 2.0 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseAntiFirefly | -1 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseFireflyK | 2.0 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseFireflySpread | 4 | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseConfidence | 0.0 | Ray tracing: not here yet, or of the old helper program |
| GIDenoiseConfidence | 2.5 | Ray tracing: not here yet, or of the old helper program |
| RRMirrorMotion | false | Ray tracing: not here yet, or of the old helper program |
| PTDetail | 1.0 | Ray tracing: not here yet, or of the old helper program |
| PTDetailRadius | 4.0 | Ray tracing: not here yet, or of the old helper program |
| PTDetailEdge | 2.0 | Ray tracing: not here yet, or of the old helper program |
| PTViewModel | true | Ray tracing: not here yet, or of the old helper program |
| PTContactShadows | 1.0 | Ray tracing: not here yet, or of the old helper program |
| PTContactLength | 24.0 | Ray tracing: not here yet, or of the old helper program |
| PTGlass | 2 | Ray tracing: not here yet, or of the old helper program |
| PTGlassTint | 0.5 | Ray tracing: not here yet, or of the old helper program |
| PTGlassSurface | 1.0 | Ray tracing: not here yet, or of the old helper program |
| PTFoliage | 0.4 | Ray tracing: not here yet, or of the old helper program |
| PTSkin | 1.0 | Ray tracing: not here yet, or of the old helper program |
| PTClothSheen | 0.5 | Ray tracing: not here yet, or of the old helper program |
| TessStartSlack | true | Ray tracing: not here yet, or of the old helper program |
| PTDenoiseSigma | 1.0 | Ray tracing: not here yet, or of the old helper program |
| PTBounceHalf | -1 | Ray tracing: not here yet, or of the old helper program |
| PTLastSky | -1 | Ray tracing: not here yet, or of the old helper program |
| PTLastBounce | -1 | Ray tracing: not here yet, or of the old helper program |
| PTLampFalloff | 0 | Ray tracing: not here yet, or of the old helper program |
| PTLampGain | 1.6 | Ray tracing: not here yet, or of the old helper program |
| PTRestirGI | false | Ray tracing: not here yet, or of the old helper program |
| PTRestirMaxM | 20 | Ray tracing: not here yet, or of the old helper program |
| PTRestirSpatial | 4 | Ray tracing: not here yet, or of the old helper program |
| PTRestirRadius | 16 | Ray tracing: not here yet, or of the old helper program |
| PTRestirDepth | 0.03 | Ray tracing: not here yet, or of the old helper program |
| PTRestirNormal | 0.9 | Ray tracing: not here yet, or of the old helper program |
| PTAllLamps | -1 | Ray tracing: not here yet, or of the old helper program |
| PTRadianceCache | -1 | Ray tracing: not here yet, or of the old helper program |
| PTCacheCell | 8 | Ray tracing: not here yet, or of the old helper program |
| PTCacheMaxSamples | 256 | Ray tracing: not here yet, or of the old helper program |
| PTCacheMaxFrames | 8 | Ray tracing: not here yet, or of the old helper program |
| PTCacheMinSamples | 8 | Ray tracing: not here yet, or of the old helper program |
| PTCacheMaxAge | 120 | Ray tracing: not here yet, or of the old helper program |
| PTCacheEntriesLog2 | 20 | Ray tracing: not here yet, or of the old helper program |
| PTEmissive | -1 | Ray tracing: not here yet, or of the old helper program |
| PTEmissiveMax | 64 | Ray tracing: not here yet, or of the old helper program |
| PTEmissiveTriangles | 65536 | Ray tracing: not here yet, or of the old helper program |
| PTEmissiveCut | 0.02 | Ray tracing: not here yet, or of the old helper program |
| PTEmissiveFloor | 0.0 | Ray tracing: not here yet, or of the old helper program |
| PTEmissiveHits | 0 | Ray tracing: not here yet, or of the old helper program |
| PTEmissiveRoulette | 0.0 | Ray tracing: not here yet, or of the old helper program |
| PTRestirDI | -1 | Ray tracing: not here yet, or of the old helper program |
| PTRestirDILampMatch | 32.0 | Ray tracing: not here yet, or of the old helper program |
| PTRestirDISpatial | 2 | Ray tracing: not here yet, or of the old helper program |
| PTRestirDIRadius | 16 | Ray tracing: not here yet, or of the old helper program |
| PTRestirDIMaxM | 20 | Ray tracing: not here yet, or of the old helper program |
| PTRestirDINormal | 0.9 | Ray tracing: not here yet, or of the old helper program |
| PTRestirDIPlane | 0.05 | Ray tracing: not here yet, or of the old helper program |
| PTRestirDIRays | 0 | Ray tracing: not here yet, or of the old helper program |
| PTRestirCGNS | 0 | Ray tracing: not here yet, or of the old helper program |
| PTRestirDupMap | false | Ray tracing: not here yet, or of the old helper program |
| PTBounceLights | 0 | Ray tracing: not here yet, or of the old helper program |

### Main.Main.Quality

| Setting | Starts at | Here |
|---|---|---|
| MaxQuality | false | In the O menu: Edges and Upscaling |
| MsaaEdgeFix | true | Of the old engine |
| MsaaEdgeDebugView | 0 | A test or a log |
| DeferredDepthProbe | 0 | A test or a log |
| FirstPersonNativeScale | false | Of the old engine |
| FirstPersonNativeSamples | 4 | Of the old engine |
| FirstPersonNativeDebug | 0 | A test or a log |
| SmoothNormals | 0 | Of the old engine |
| CapturedNormalsLeanHook | true | Of the old engine |
| SharedDrawState | true | Of the old engine |
| ObjectMotion | true | Of the old engine |
| ObjectMotionSkipCameraFollow | true | Of the old engine |
| ObjectMotionIdentity | true | Of the old engine |
| MaterialBufferSkin | true | Of the old engine |
| MaterialBufferCheckEvery | 0 | Of the old engine |
| CapturedBlendedAlpha | true | Of the old engine |
| CapturedCoverage | true | Of the old engine |
| CapturedGrass | true | Of the old engine |
| CapturedGrassNormals | true | Of the old engine |
| CapturedGrassShade | 1.0 | Of the old engine |
| CapturedGrassPlant | false | Of the old engine |
| CapturedGrassTint | 1.0 | Of the old engine |
| CapturedGrassColour | 1.0 | Of the old engine |
| CapturedGrassSaturation | 1.0 | Of the old engine |
| CapturedLeaves | true | Of the old engine |
| CapturedBumpNormals | true | Of the old engine |
| GBufferView | 0 | A test or a log |
| DeferredADFog | false | A test or a log |
| DeferredRendererLive | true | A test or a log |
| DeferredStandalone | true | Of the old engine |
| DeferredTransparents | 1 | Of the old engine |
| DeferredDecals | true | Of the old engine |
| DeferredSheen | 0.0 | Of the old engine |
| DeferredFoliageLamps | false | A test or a log |
| DeferredSkin | true | Of the old engine |
| DeferredSkinLive | true | A test or a log |
| DeferredSkinAD | true | Of the old engine |
| DeferredEyes | false | A test or a log |
| DeferredEnvFade | true | Of the old engine |
| DeferredBulletHoles | false | A test or a log |
| DeferredSkinBlur | false | A test or a log |
| DeferredHair | true | Of the old engine |
| DeferredHairLive | true | A test or a log |
| DeferredSkinSSS | 2 | Of the old engine |
| MaterialSSS | 0 | Of the old engine |
| DistantLand | 0 | Of the old engine |
| DistantLandSuppressVanilla | 0 | Of the old engine |
| DeferredFirstPerson | true | A test or a log |
| DeferredFirstPersonLive | true | A test or a log |
| DeferredFirstPersonFlashlight | true | Of the old engine |
| DeferredFirstPersonBodycam | true | Of the old engine |
| GearWeather | false | In the O menu: Gear Weather |
| GearWeatherStrength | 1.0 | In the O menu: Gear Weather |
| GearWeatherWet | 1.0 | In the O menu: Gear Weather |
| GearWeatherFrost | 1.0 | In the O menu: Gear Weather |
| GearWeatherSand | 1.0 | In the O menu: Gear Weather |
| GearWeatherMud | 1.0 | In the O menu: Gear Weather |
| GearWeatherSpeed | 1.0 | In the O menu: Gear Weather |
| GearWeatherSkin | 0.5 | In the O menu: Gear Weather |
| GearWeatherScale | 3.0 | In the O menu: Gear Weather |
| GearWeatherForce | 0 | In the O menu: Gear Weather |
| GearWeatherDebug | 0 | A test or a log |
| DeferredReflections | false | A test or a log |
| DeferredBumpedNormals | false | A test or a log |
| DeferredWetLampFilm | true | Of the old engine |
| DeferredWetness | true | Of the old engine |
| UnifiedReflections | true | Of the old engine |
| DeferredALAlbedo | false | A test or a log |
| DeferredALAlbedoGain | 1.0 | A test or a log |
| DeferredRRGuides | false | A test or a log |
| DeferredRtSunFirst | false | A test or a log |
| DeferredTiledLight | true | A test or a log |
| BackDepth | false | Of the old engine |
| BackDepthDistance | 1500.0 | Of the old engine |
| SharedNoise | true | Of the old engine |

### Main.Main.ReducedQuality

| Setting | Starts at | Here |
|---|---|---|
| GodRaysLowRes | true | Of the old engine |
| AOLowRes | false | Of the old engine |
| PointShadowInterval | 1 | Of the old engine |
| LampShadowMoveTolerance | 12.0 | Of the old engine |
| CheapReflections | false | Of the old engine |
| CheapUnderwaterTerrain | true | Of the old engine |
| ParallaxLite | true | Of the old engine |
| NearCascadeInterval | 1 | Of the old engine |
| StaggeredSunShadows | false | Of the old engine |
| SunCacheByChange | false | Of the old engine |
| SunLayers | false | Of the old engine |
| SunLayersMargin | 128 | Of the old engine |
| SunLayersMaxAge | 600 | Of the old engine |
| SunLayersTreesMoving | true | Of the old engine |
| SunLayersDebug | 0 | A test or a log |
| SunCacheMaxAge | 30 | Of the old engine |
| SunCacheMoveShare | 0.05 | Of the old engine |
| CachedDistantShadows | true | Of the old engine |
| FXAA | false | Of the old engine |

### Main.Main.Precipitations

| Setting | Starts at | Here |
|---|---|---|
| RemovePrecipitations | false | In the O menu: Drops and Flakes |

### Main.Main.Water

| Setting | Starts at | Here |
|---|---|---|
| ForceReflections | true | NVForever's own does it: Water (Water reflections) |
| RemoveUnderwater | false | In the O menu: Underwater |
| ReflectionClipFix | true | NVForever's own does it: Water (Water reflections) |

### Main.Menu.Keys

| Setting | Starts at | Here |
|---|---|---|
| KeyAdd | 78 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| KeyDown | 208 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| KeyEditing | 156 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| KeyEnable | 24 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| KeyLeft | 203 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| KeyPageDown | 209 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| KeyPageUp | 201 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| KeyRight | 205 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| KeySave | 28 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| KeySubtract | 74 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| KeyUp | 200 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| EntryUseNumpad | true | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| MasterSwitchModifier | 2 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |

### Main.Menu.Style

| Setting | Starts at | Here |
|---|---|---|
| ItemColumnSize | 300 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| MainItemColumnSize | 100 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| PositionX | 60 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| PositionY | 60 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| RowSpace | 0 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| RowsPerPage | 35 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TextColorEditing | '255,100,50' | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TextColorEnabled | '100,170,90' | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TextColorNormal | '240,200,80' | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TextColorSelected | '255,255,255' | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TextFont | 'Calibri' | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TextFontStatus | 'Consolas' | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TextShadowColorEditing | '50,50,50' | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TextShadowColorEnabled | '50,50,50' | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TextShadowColorNormal | '50,50,50' | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TextShadowColorSelected | '50,50,50' | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TextSize | 22 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| SidebarWidth | 260 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| Skin | Default | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomBackground |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomPanel |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomField |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomAccent |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomText |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomHeading |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomBorder |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomSlider |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomSelection |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomRounding | -1.0 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomOpacity | 0.0 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomImage |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomImageOpacity | -1.0 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| CustomImageFit |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TextSizeStatus | 12 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| TitleColumnSize | 850 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |

### Main.Menu.NewInPatch

| Setting | Starts at | Here |
|---|---|---|
| NewSince | 2026-10-19 | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| NewInclude | Main.Main.Misc.Spec… | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| NewExclude |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |
| NewDiagnostics |   | Of the old engine: the look and keys of the old menu; here it opens with O and wears the HUD's colour |

### Main.Menu.Developer

| Setting | Starts at | Here |
|---|---|---|
| AdvancedSettings | false | A test or a log |
| DeveloperOptions | false | A test or a log |
| InternalTools | false | A test or a log |
| ShowInternal | false | A test or a log |
| PathTracingNotes | true | A test or a log |
| DevOnly | Shaders.TAA.FSR.Eff… | A test or a log |
| Internal | Main.Develop.Shader… | A test or a log |

### Main.WeatherMode.General

| Setting | Starts at | Here |
|---|---|---|
| CoeffFogB | 0.86 | In the O menu: Weather Colors |
| CoeffFogG | 0.88 | In the O menu: Weather Colors |
| CoeffFogR | 0.9 | In the O menu: Weather Colors |
| CoeffNightB | 0.5 | In the O menu: Weather Colors |
| CoeffNightG | 0.6 | In the O menu: Weather Colors |
| CoeffNightR | 0.6 | In the O menu: Weather Colors |
| CoeffSunB | 0.8 | In the O menu: Weather Colors |
| CoeffSunG | 0.9 | In the O menu: Weather Colors |
| CoeffSunR | 1.0 | In the O menu: Weather Colors |

### Main.WeatherMode.Main

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Weather Colors |

### Main.Main.Scope

| Setting | Starts at | Here |
|---|---|---|
| KeepOverlayBlack | true | Of the old engine |
| FullFrame | false | Of the old engine |
| KeepRenderScale | true | Of the old engine |
| Detect | true | Of the old engine |
| OwnCamera | true | Of the old engine |
| Clouds | true | Of the old engine |
| Skin | true | Of the old engine |
| Shaders | 1 | Of the old engine |
| Water | 0 | Of the old engine |
| PostEffects | 0 | Of the old engine |
| FogStrength | 1.0 | Of the old engine |

### Shaders.AmbientOcclusion.Exteriors

| Setting | Starts at | Here |
|---|---|---|
| AngleBias | 1.6 | In the O menu: Ambient Occlusion |
| BlurDropThreshold | 8.0 | In the O menu: Ambient Occlusion |
| BlurRadiusMultiplier | 2.0 | In the O menu: Ambient Occlusion |
| ClampStrength | 0.25 | In the O menu: Ambient Occlusion |
| Enabled | true | In the O menu: Ambient Occlusion |
| LumThreshold | 0.7 | In the O menu: Ambient Occlusion |
| Range | 30.0 | In the O menu: Ambient Occlusion |
| Samples | 5 | Does nothing in Vegas Shaders 1.1.8 either |
| StrengthMultiplier | 1.0 | In the O menu: Ambient Occlusion |

### Shaders.AmbientOcclusion.Interiors

| Setting | Starts at | Here |
|---|---|---|
| AngleBias | 0.0 | In the O menu: Ambient Occlusion |
| BlurDropThreshold | 8.0 | In the O menu: Ambient Occlusion |
| BlurRadiusMultiplier | 2.0 | In the O menu: Ambient Occlusion |
| ClampStrength | 0.2 | In the O menu: Ambient Occlusion |
| Enabled | true | In the O menu: Ambient Occlusion |
| LumThreshold | 0.5 | In the O menu: Ambient Occlusion |
| Range | 30.0 | In the O menu: Ambient Occlusion |
| Samples | 5 | Does nothing in Vegas Shaders 1.1.8 either |
| StrengthMultiplier | 1.0 | In the O menu: Ambient Occlusion |

### Shaders.AmbientOcclusion.GTAO

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Ambient Occlusion |
| MaxRadius | 64.0 | In the O menu: Ambient Occlusion |

### Shaders.AmbientOcclusion.Skylighting

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Ambient Occlusion |
| Version | 2 | Of the old engine |
| Strength | 1.0 | In the O menu: Ambient Occlusion |
| Distance | 800.0 | In the O menu: Ambient Occlusion |
| ShareApply | true | In the O menu: Ambient Occlusion |
| OpenThreshold | 0.85 | In the O menu: Ambient Occlusion |
| DepthNormals | false | Of the old engine |
| OwnProjection | false | Of the old engine |
| AmbientScale | 1.0 | In the O menu: Ambient Occlusion |
| CleanMap | true | Of the old engine |
| MapRefresh | 60 | Of the old engine |
| MoveRefresh | 200.0 | Of the old engine |
| SoftWidth | 40.0 | In the O menu: Ambient Occlusion |
| DebugView | 0 | A test or a log |
| Reflections | false | In the O menu: Ambient Occlusion |
| MinReflection | 0.1 | In the O menu: Ambient Occlusion |
| LightCap | 0.1 | In the O menu: Ambient Occlusion |
| OpenSides | 1.0 | In the O menu: Ambient Occlusion |

### Shaders.AmbientOcclusion.RT

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Ray Tracing |
| RayCount | 2 | In the O menu: Ray Tracing |
| Distance | 120.0 | In the O menu: Ray Tracing |
| Sky | false | Ray tracing: not here yet, or of the old helper program |
| SkyRays | 16 | Ray tracing: not here yet, or of the old helper program |
| SkyInsideFix | true | Ray tracing: not here yet, or of the old helper program |
| GIAmbientUnits | true | Ray tracing: not here yet, or of the old helper program |
| SkySoftEdges | true | Ray tracing: not here yet, or of the old helper program |
| RtFarFade | true | In the O menu: Ray Tracing |
| SkyDistance | 800.0 | Ray tracing: not here yet, or of the old helper program |
| DebugView | 0 | A test or a log |
| GI | false | In the O menu: Ray Tracing |
| GIDistance | 1500.0 | In the O menu: Ray Tracing |
| GIStrength | 1.0 | In the O menu: Ray Tracing |
| GIOffscreen | 1.0 | In the O menu: Ray Tracing |
| GIScreenLight | false | In the O menu: Ray Tracing |
| GIGameLamps | true | In the O menu: Ray Tracing |
| GIClamp | 1.0 | In the O menu: Ray Tracing |
| Denoise | true | In the O menu: Ray Tracing |
| Interleave | 1 | In the O menu: Ray Tracing |
| AOAlpha | 1 | In the O menu: Ray Tracing |
| DenoiseKernel | 3 | In the O menu: Ray Tracing |
| GlowGI | 0.0 | In the O menu: Ray Tracing |
| GlowDirect | 0.0 | Ray tracing: not here yet, or of the old helper program |
| GISpatial | 0 | Ray tracing: not here yet, or of the old helper program |
| GIReuse | 8 | Ray tracing: not here yet, or of the old helper program |
| GIInterleave | 1 | Ray tracing: not here yet, or of the old helper program |
| GIAmbient | 0.0 | In the O menu: Ray Tracing |
| GISky | 0.0 | In the O menu: Ray Tracing |
| RadianceCache | false | In the O menu: Ray Tracing |
| CacheStrength | 1.0 | In the O menu: Ray Tracing |
| CacheCellSize | 128.0 | Ray tracing: not here yet, or of the old helper program |
| CacheRays | 8 | Ray tracing: not here yet, or of the old helper program |
| CacheFrames | 16 | Ray tracing: not here yet, or of the old helper program |
| CacheExteriors | false | Ray tracing: not here yet, or of the old helper program |
| CacheSpread | 8 | Ray tracing: not here yet, or of the old helper program |
| CacheRaysExterior | 4 | Ray tracing: not here yet, or of the old helper program |
| CacheSpreadExterior | 8 | Ray tracing: not here yet, or of the old helper program |
| CacheVisibility | true | Ray tracing: not here yet, or of the old helper program |
| CacheCascades | 2 | Ray tracing: not here yet, or of the old helper program |
| SkyMissSH | true | Ray tracing: not here yet, or of the old helper program |
| GIMovingHistory | 4 | Ray tracing: not here yet, or of the old helper program |
| GIReuseSpread | true | Ray tracing: not here yet, or of the old helper program |
| GIReuseShuffle | true | Ray tracing: not here yet, or of the old helper program |
| GIDenoiseAntiLag | 3.0 | In the O menu: Ray Tracing |
| GIDenoiseAntiFirefly | true | Ray tracing: not here yet, or of the old helper program |
| GIDenoiseFireflyK | 2.0 | Ray tracing: not here yet, or of the old helper program |
| GIDenoiseFireflySpread | 4 | Ray tracing: not here yet, or of the old helper program |
| GIDenoiseSunGI | true | Ray tracing: not here yet, or of the old helper program |
| GIDenoiseRoomGI | true | Ray tracing: not here yet, or of the old helper program |
| RoomGIGlow | 1.0 | Ray tracing: not here yet, or of the old helper program |
| GIDenoiseTune | 2 | Ray tracing: not here yet, or of the old helper program |
| GIGrassDenoise | 2 | Ray tracing: not here yet, or of the old helper program |
| GISamplePoints | false | Ray tracing: not here yet, or of the old helper program |
| GIScreenAmbientOut | false | Ray tracing: not here yet, or of the old helper program |
| GIValidate | true | Ray tracing: not here yet, or of the old helper program |
| SampleLockFix | true | Ray tracing: not here yet, or of the old helper program |
| NormalGuard | true | Ray tracing: not here yet, or of the old helper program |
| OcclusionOnD3D9 | true | Ray tracing: not here yet, or of the old helper program |
| GIStrengthNight | -1.0 | Ray tracing: not here yet, or of the old helper program |
| GISkyNight | -1.0 | Ray tracing: not here yet, or of the old helper program |
| GlowGINight | -1.0 | Ray tracing: not here yet, or of the old helper program |
| GIClampNight | -1.0 | Ray tracing: not here yet, or of the old helper program |
| SkyMissNightAmbient | -1.0 | Ray tracing: not here yet, or of the old helper program |
| GISunDuskFade | -1.0 | Ray tracing: not here yet, or of the old helper program |
| GILeafTransmission | 0.0 | Ray tracing: not here yet, or of the old helper program |
| GIStrengthInterior | 2.0 | Ray tracing: not here yet, or of the old helper program |
| GIAmbientInterior | -1.0 | Ray tracing: not here yet, or of the old helper program |
| GIClampInterior | -1.0 | Ray tracing: not here yet, or of the old helper program |
| GIDistanceInterior | -1.0 | Ray tracing: not here yet, or of the old helper program |
| GlowGIInterior | 1.5 | Ray tracing: not here yet, or of the old helper program |
| GlowDirectInterior | -1.0 | Ray tracing: not here yet, or of the old helper program |
| LegacyTiltInterior | -1.0 | Ray tracing: not here yet, or of the old helper program |
| LegacyTilt | 0.0 | Ray tracing: not here yet, or of the old helper program |

### Shaders.AmbientOcclusion.FastPaths

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | Of the old engine |

### Shaders.AmbientOcclusion.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Ambient Occlusion |

### Shaders.AmbientLight.Main

| Setting | Starts at | Here |
|---|---|---|
| Radius | 250.0 | In the O menu: Ambient Light |
| OcclusionStrength | 2.5 | In the O menu: Ambient Light |
| DrawDistance | 4000.0 | In the O menu: Ambient Light |
| DarkestOcclusion | 0.25 | In the O menu: Ambient Light |
| BrightnessFade | 0.7 | In the O menu: Ambient Light |
| BlurRadius | 1.0 | In the O menu: Ambient Light |
| GridBounce | 0.0 | In the O menu: Ambient Light |
| GridCellSize | 200.0 | In the O menu: Ambient Light |
| GridSteps | 8 | In the O menu: Ambient Light |
| GridSpread | 0.3 | In the O menu: Ambient Light |
| GridScreenStrength | 6.0 | In the O menu: Ambient Light |
| GridBlocking | 1.0 | In the O menu: Ambient Light |
| GridWallMemory | true | In the O menu: Ambient Light |
| GridLamps | 8.0 | In the O menu: Ambient Light |
| GridFine | true | In the O menu: Ambient Light |
| GridColour | 0.25 | In the O menu: Ambient Light |
| InteriorBalance | false | In the O menu: Ambient Light |
| AlbedoBuffer | true | Not here: the engine keeps no picture of the surfaces' own colours; the older reckoning by brightness is used |
| AlbedoFallbackCap | 0.12 | Not here: the engine keeps no picture of the surfaces' own colours; the older reckoning by brightness is used |
| InteriorBounceShare | 1.0 | In the O menu: Ambient Light |
| ExteriorBalance | false | In the O menu: Ambient Light |
| GISingleHistory | true | Ray tracing: not here yet, or of the old helper program |
| GIGrassBlur | true | Ray tracing: not here yet, or of the old helper program |
| AmbientReplace | 0.0 | Ray tracing: not here yet, or of the old helper program |
| AmbientFloor | 0.15 | Ray tracing: not here yet, or of the old helper program |
| AmbientReplaceNight | -1.0 | Ray tracing: not here yet, or of the old helper program |
| AmbientFloorNight | -1.0 | Ray tracing: not here yet, or of the old helper program |
| SunGI | false | Ray tracing: not here yet, or of the old helper program |
| AmbientReplaceInterior | 0.0 | Ray tracing: not here yet, or of the old helper program |
| AmbientFloorInterior | 0.3 | Ray tracing: not here yet, or of the old helper program |
| RoomGI | false | Ray tracing: not here yet, or of the old helper program |
| NoEdgeOutline | true | Of the old engine |
| EdgeReject | true | In the O menu: Ambient Light |
| TemporalJitterFix | true | Of the old engine |
| MinReach | true | In the O menu: Ambient Light |
| MinReachTexels | 0.75 | In the O menu: Ambient Light |
| LowScaleFullRes | true | Of the old engine |
| SlimPrep | true | Of the old engine |
| NormalSmoothing | 36 | In the O menu: Ambient Light |
| NormalSmoothingWorld | 0.0 | In the O menu: Ambient Light |
| HorizonBias | 0.0 | In the O menu: Ambient Light |
| Temporal | true | In the O menu: Ambient Light |
| ComputeGI | true | In the O menu: Ambient Light |
| ComputeGIStrength | 1.0 | In the O menu: Ambient Light |
| ComputeGIThickness | 100.0 | In the O menu: Ambient Light |
| ComputeGIThinOcclusion | false | In the O menu: Ambient Light |
| ComputeGIQuality | 0 | In the O menu: Ambient Light |
| ComputeGITest | 0 | A test or a log |
| DebugView | 0 | A test or a log |
| DebugGIExposure | 1.0 | A test or a log |

### Shaders.AmbientLight.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Ambient Light |

### Shaders.Bloom.Main

| Setting | Starts at | Here |
|---|---|---|
| Blending | 0.04 | In the O menu: Bloom |
| Strength | 1.0 | In the O menu: Bloom |
| Passes | 8 | In the O menu: Bloom |
| PassBlending | 0.0 | In the O menu: Bloom |
| Spread | 0.0 | In the O menu: Bloom |
| GlowBoost | 0.0 | In the O menu: Bloom |
| GlowLightLevel | 1.5 | In the O menu: Bloom |
| LinearLight | false | In the O menu: Bloom |
| AntiFlicker | false | In the O menu: Bloom |

### Shaders.Bloom.Night

| Setting | Starts at | Here |
|---|---|---|
| Blending | 0.04 | In the O menu: Bloom |
| Strength | 1.0 | In the O menu: Bloom |
| Passes | 8 | In the O menu: Bloom |
| PassBlending | 0.0 | In the O menu: Bloom |
| Spread | 0.0 | In the O menu: Bloom |
| GlowBoost | 0.0 | In the O menu: Bloom |

### Shaders.Bloom.Interiors

| Setting | Starts at | Here |
|---|---|---|
| Blending | 0.04 | In the O menu: Bloom |
| Strength | 1.0 | In the O menu: Bloom |
| Passes | 8 | In the O menu: Bloom |
| PassBlending | 0.0 | In the O menu: Bloom |
| Spread | 0.0 | In the O menu: Bloom |
| GlowBoost | 0.0 | In the O menu: Bloom |

### Shaders.Bloom.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Bloom |

### Shaders.BloomLegacy.Exteriors

| Setting | Starts at | Here |
|---|---|---|
| BloomIntensity | 1.4 | In the O menu: Old Bloom |
| BloomSaturation | 1.2 | In the O menu: Old Bloom |
| Luminance | 0.06 | In the O menu: Old Bloom |
| MiddleGray | 0.18 | In the O menu: Old Bloom |
| OriginalIntensity | 1.0 | In the O menu: Old Bloom |
| OriginalSaturation | 1.0 | In the O menu: Old Bloom |
| WhiteCutOff | 0.8 | In the O menu: Old Bloom |

### Shaders.BloomLegacy.Interiors

| Setting | Starts at | Here |
|---|---|---|
| BloomIntensity | 1.4 | In the O menu: Old Bloom |
| BloomSaturation | 1.2 | In the O menu: Old Bloom |
| Luminance | 0.06 | In the O menu: Old Bloom |
| MiddleGray | 0.18 | In the O menu: Old Bloom |
| OriginalIntensity | 1.0 | In the O menu: Old Bloom |
| OriginalSaturation | 1.0 | In the O menu: Old Bloom |
| WhiteCutOff | 0.8 | In the O menu: Old Bloom |

### Shaders.BloomLegacy.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Old Bloom |

### Shaders.Cinema.Main

| Setting | Starts at | Here |
|---|---|---|
| AspectRatio | 2.35 | In the O menu: Cinema |
| ChromaticAberration | 1.0 | In the O menu: Cinema |
| FilmGrainAmount | 0.3 | In the O menu: Cinema |
| Mode | 3 | In the O menu: Cinema |
| OverlayStrength | 0.1 | In the O menu: Cinema |
| VignetteDarkness | 1.2 | In the O menu: Cinema |
| VignetteRadius | 0.6 | In the O menu: Cinema |
| LetterBoxDepth | 0.0 | In the O menu: Cinema |

### Shaders.Cinema.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Cinema |

### Shaders.Coloring.Default

| Setting | Starts at | Here |
|---|---|---|
| BaseGamma | 1.6 | In the O menu: Coloring |
| Bleach | 0.1 | In the O menu: Coloring |
| BleachLuma | 0.2 | In the O menu: Coloring |
| ColorCurve | 1.2 | In the O menu: Coloring |
| ColorCurveB | 1.0 | In the O menu: Coloring |
| ColorCurveG | 1.0 | In the O menu: Coloring |
| ColorCurveR | 0.9 | In the O menu: Coloring |
| Contrast | 0.8 | In the O menu: Coloring |
| EffectGamma | 0.9 | In the O menu: Coloring |
| EffectGammaB | 1.0 | In the O menu: Coloring |
| EffectGammaG | 1.0 | In the O menu: Coloring |
| EffectGammaR | 1.0 | In the O menu: Coloring |
| Fade | 0.0 | In the O menu: Coloring |
| Linearization | 1.1 | In the O menu: Coloring |
| Saturation | -0.1 | In the O menu: Coloring |
| Strength | 0.5 | In the O menu: Coloring |

### Shaders.Coloring.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Coloring |

### Shaders.LUT.Main

| Setting | Starts at | Here |
|---|---|---|
| DayLUT | 'neutral_lut.png' | In the O menu: Color Tables |
| NightLUT | 'neutral_lut.png' | In the O menu: Color Tables |
| InteriorLUT | 'neutral_lut.png' | In the O menu: Color Tables |
| Strength | 1.0 | In the O menu: Color Tables |
| PreTonemapping | false | In the O menu: Color Tables |
| HDRCompat | true | In the O menu: Color Tables |

### Shaders.LUT.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Color Tables |

### Shaders.Debug.Main

| Setting | Starts at | Here |
|---|---|---|
| ClipView | 0 | A test or a log |

### Shaders.Debug.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | A test or a log |

### Shaders.DepthOfField.Bokeh

| Setting | Starts at | Here |
|---|---|---|
| Bokeh | false | In the O menu: Depth of Field |
| BokehShape | 6 | In the O menu: Depth of Field |
| BokehThreshold | 0.75 | In the O menu: Depth of Field |
| BokehIntensity | 1.0 | In the O menu: Depth of Field |
| BokehSize | 12.0 | In the O menu: Depth of Field |
| BokehRotation | 0.0 | In the O menu: Depth of Field |
| BokehMaxSprites | 4096 | In the O menu: Depth of Field |

### Shaders.DepthOfField.FirstPersonView

| Setting | Starts at | Here |
|---|---|---|
| BaseBlurRadius | 1.0 | In the O menu: Depth of Field |
| BlurFallOff | 1.5 | In the O menu: Depth of Field |
| DiameterRange | 0.8 | In the O menu: Depth of Field |
| DistantBlur | true | In the O menu: Depth of Field |
| DistantBlurStrength | 1.0 | In the O menu: Depth of Field |
| DistantBlurEndRange | 150000 | In the O menu: Depth of Field |
| DistantBlurStartRange | 30000 | In the O menu: Depth of Field |
| Enabled | false | In the O menu: Depth of Field |
| Mode | 0 | In the O menu: Depth of Field |
| NearBlurCutOff | 100 | In the O menu: Depth of Field |
| Radius | 1.5 | In the O menu: Depth of Field |

### Shaders.DepthOfField.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Depth of Field |
| JitterFix | true | Of the old engine |

### Shaders.DepthOfField.ThirdPersonView

| Setting | Starts at | Here |
|---|---|---|
| BaseBlurRadius | 2.0 | In the O menu: Depth of Field |
| BlurFallOff | 1.5 | In the O menu: Depth of Field |
| DiameterRange | 0.8 | In the O menu: Depth of Field |
| DistantBlur | true | In the O menu: Depth of Field |
| DistantBlurStrength | 1.0 | In the O menu: Depth of Field |
| DistantBlurEndRange | 150000 | In the O menu: Depth of Field |
| DistantBlurStartRange | 30000 | In the O menu: Depth of Field |
| Enabled | false | In the O menu: Depth of Field |
| Mode | 0 | In the O menu: Depth of Field |
| NearBlurCutOff | 200 | In the O menu: Depth of Field |
| Radius | 1.5 | In the O menu: Depth of Field |

### Shaders.DepthOfField.VanityView

| Setting | Starts at | Here |
|---|---|---|
| BaseBlurRadius | 2.0 | In the O menu: Depth of Field |
| BlurFallOff | 1.5 | In the O menu: Depth of Field |
| DiameterRange | 0.8 | In the O menu: Depth of Field |
| DistantBlur | true | In the O menu: Depth of Field |
| DistantBlurStrength | 1.0 | In the O menu: Depth of Field |
| DistantBlurEndRange | 150000 | In the O menu: Depth of Field |
| DistantBlurStartRange | 30000 | In the O menu: Depth of Field |
| Enabled | false | In the O menu: Depth of Field |
| Mode | 0 | In the O menu: Depth of Field |
| NearBlurCutOff | 0 | In the O menu: Depth of Field |
| Radius | 1.5 | In the O menu: Depth of Field |

### Shaders.Exposure.Main

| Setting | Starts at | Here |
|---|---|---|
| Mode | 0 | In the O menu: Exposure |
| AdaptExposure | 1.0 | In the O menu: Exposure |
| AdaptWhiteBalance | 1.0 | In the O menu: Exposure |
| AdaptWeatherLight | 1.0 | In the O menu: Exposure |
| Histogram | false | In the O menu: Exposure |
| HistogramLowPercent | 10 | In the O menu: Exposure |
| HistogramHighPercent | 5 | In the O menu: Exposure |
| DarkAdaptSpeed | 0.2 | In the O menu: Exposure |
| LightAdaptSpeed | 0.2 | In the O menu: Exposure |
| MaxBrightness | 0.5 | In the O menu: Exposure |
| MinBrightness | 0.2 | In the O menu: Exposure |
| MinMeteredLuma | 0.0 | In the O menu: Exposure |

### Shaders.Exposure.Interiors

| Setting | Starts at | Here |
|---|---|---|
| AdaptExposure | 1.0 | In the O menu: Exposure |
| AdaptWhiteBalance | 1.0 | In the O menu: Exposure |
| AdaptWeatherLight | 0.0 | In the O menu: Exposure |
| DarkAdaptSpeed | 0.2 | In the O menu: Exposure |
| LightAdaptSpeed | 0.2 | In the O menu: Exposure |
| MaxBrightness | 0.3 | In the O menu: Exposure |
| MinBrightness | 1.0 | In the O menu: Exposure |
| MinMeteredLuma | 0.005 | In the O menu: Exposure |

### Shaders.Exposure.Night

| Setting | Starts at | Here |
|---|---|---|
| AdaptExposure | 1.0 | In the O menu: Exposure |
| AdaptWhiteBalance | 1.0 | In the O menu: Exposure |
| AdaptWeatherLight | 1.0 | In the O menu: Exposure |
| DarkAdaptSpeed | 0.2 | In the O menu: Exposure |
| LightAdaptSpeed | 0.2 | In the O menu: Exposure |
| MaxBrightness | 0.0 | In the O menu: Exposure |
| MinBrightness | 0.3 | In the O menu: Exposure |
| MinMeteredLuma | 0.03 | In the O menu: Exposure |

### Shaders.Exposure.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Exposure |

### Shaders.Flashlight.Main

| Setting | Starts at | Here |
|---|---|---|
| Dimmer | 4.0 | In the O menu: Flashlight |
| Distance | 1000 | In the O menu: Flashlight |
| AttachToWeapon | true | In the O menu: Flashlight |
| AttachToMuzzle | true | In the O menu: Flashlight |
| UseOwnColour | false | In the O menu: Flashlight |
| ColorR | 2.0 | In the O menu: Flashlight |
| ColorG | 2.0 | In the O menu: Flashlight |
| ColorB | 1.0 | In the O menu: Flashlight |
| Angle | 30.0 | In the O menu: Flashlight |
| OffsetX | 0.0 | In the O menu: Flashlight |
| OffsetY | 0.0 | In the O menu: Flashlight |
| OffsetZ | 0.0 | In the O menu: Flashlight |
| NearFade | 0.0 | In the O menu: Flashlight |
| HotspotLimit | 0.0 | In the O menu: Flashlight |
| SoftEdges | false | In the O menu: Flashlight |

### Shaders.Flashlight.Deferred

| Setting | Starts at | Here |
|---|---|---|
| Shadows | true | In the O menu: Flashlight |
| ShadowSoftness | 5.0 | NVForever's own does it: Lamps (Light shadows): the flashlight's shadows are a lamp's |
| ShadowBias | 0.004 | In the O menu: Flashlight |
| ShadowMapSize | 2048 | NVForever's own does it: Lamps (Light shadows): the flashlight's shadows are a lamp's |
| Cookie | 0.0 | In the O menu: Flashlight |
| Falloff | 4.0 | In the O menu: Flashlight |
| GameLight | true | Does nothing in Vegas Shaders 1.1.8 either |
| GameLightUnderPT | false | Does nothing in Vegas Shaders 1.1.8 either |
| HairAndEyes | true | Of the old engine |
| HairUnderPT | true | Of the old engine |
| DebugView | 0 | A test or a log |
| JitterExact | true | Of the old engine |
| SpecularBit | true | Of the old engine |
| TestForceOn | false | A test or a log |
| GameLightTest | 0 | A test or a log |
| ViewModelFromEye | false | Of the old engine |
| BeamStrength | 1.0 | In the O menu: Flashlight |
| BeamAnisotropy | 0.45 | In the O menu: Flashlight |

### Shaders.Flashlight.Interiors

| Setting | Starts at | Here |
|---|---|---|
| ColorR | -1.0 | In the O menu: Flashlight |
| ColorG | -1.0 | In the O menu: Flashlight |
| ColorB | -1.0 | In the O menu: Flashlight |
| Dimmer | -1.0 | In the O menu: Flashlight |
| Angle | -1.0 | In the O menu: Flashlight |
| Distance | -1.0 | In the O menu: Flashlight |
| NearFade | -1.0 | In the O menu: Flashlight |
| HotspotLimit | -1.0 | In the O menu: Flashlight |

### Shaders.Flashlight.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Flashlight |

### Shaders.Foliage.Main

| Setting | Starts at | Here |
|---|---|---|
| Translucency | 0.0 | In the O menu: Plants |
| Power | 4.0 | In the O menu: Plants |
| SunGate | 4.0 | In the O menu: Plants |

### Shaders.Grass.Main

| Setting | Starts at | Here |
|---|---|---|
| ScaleX | 1.0 | In the O menu: Grass |
| ScaleY | 1.0 | In the O menu: Grass |
| ScaleZ | 1.0 | In the O menu: Grass |
| GameShaderFix | true | Of the old engine |
| DrawFirst | true | Of the old engine |
| DrawFirstRestore | 5 | Of the old engine |
| ShadowFix | true | Of the old engine |
| SkyLightScale | true | Of the old engine |
| Brightness | 1.3 | In the O menu: Grass |
| NightBrightness | 1.0 | In the O menu: Grass |
| CastShadows | false | In the O menu: Grass |
| CastShadowsReach | 450.0 | In the O menu: Grass |
| CastShadowsBlack | false | Of the old engine |
| DrawFirstCull | true | Of the old engine |

### Shaders.Grass.GPUGrass

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: 3D Grass |
| KeepCards | false | In the O menu: 3D Grass |
| BladeDistance | 7000.0 | In the O menu: 3D Grass |
| Density | 1.0 | In the O menu: 3D Grass |
| ExtraRadius | 60.0 | In the O menu: 3D Grass |
| Blades | 64 | In the O menu: 3D Grass |
| BladesFar | 8 | In the O menu: 3D Grass |
| LodNear | 600.0 | In the O menu: 3D Grass |
| LodFar | 2500.0 | In the O menu: 3D Grass |
| DetailDistance | 1200.0 | In the O menu: 3D Grass |
| Coverage | 1.0 | In the O menu: 3D Grass |
| MinPixelWidth | 0.75 | In the O menu: 3D Grass |
| HeightScale | 0.9 | In the O menu: 3D Grass |
| LengthMin | 0.4 | In the O menu: 3D Grass |
| TipReach | 1.0 | In the O menu: 3D Grass |
| Spread | 0.15 | In the O menu: 3D Grass |
| Bend | 0.5 | In the O menu: 3D Grass |
| Kink | 0.5 | In the O menu: 3D Grass |
| Droop | 0.5 | In the O menu: 3D Grass |
| Flutter | 0.15 | In the O menu: 3D Grass |
| Variation | 0.2 | In the O menu: 3D Grass |
| TipLift | 0.3 | In the O menu: 3D Grass |
| Saturation | 1.0 | In the O menu: 3D Grass |
| MaxBlades | 524288 | Of the old engine |
| DebugView | 0 | A test or a log |
| Log | 0 | A test or a log |
| ModelCacheSeconds | 60.0 | Of the old engine |

### Shaders.Grass.Interaction

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Grass |
| Radius | 100.0 | In the O menu: Grass |
| StrengthStanding | 120.0 | In the O menu: Grass |
| StrengthMax | 150.0 | In the O menu: Grass |
| SpeedForMax | 300.0 | In the O menu: Grass |
| SpringBackSeconds | 0.5 | In the O menu: Grass |
| PositionLagSeconds | 0.08 | In the O menu: Grass |
| Debug | false | A test or a log |

### Shaders.Grass.LOD

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Grass |
| MinPixels | 8.0 | In the O menu: Grass |
| FadePixels | 6.0 | In the O menu: Grass |
| DetailVertices | 300.0 | In the O menu: Grass |
| DetailStrength | 1.0 | In the O menu: Grass |

### Shaders.Grass.Lights

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Grass |
| MaxLights | 8 | In the O menu: Grass |
| Strength | 1.0 | In the O menu: Grass |

### Shaders.Grass.NormalMaps

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Grass |
| Strength | 1.0 | In the O menu: Grass |
| EnableSpecular | true | In the O menu: Grass |
| SpecularStrength | 0.5 | In the O menu: Grass |
| Glossiness | 32.0 | In the O menu: Grass |

### Shaders.Grass.Wind

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Grass |
| GustStrength | 2.0 | In the O menu: Grass |
| GustSize | 1200.0 | In the O menu: Grass |
| GustSpeed | 300.0 | In the O menu: Grass |
| Flutter | 0.3 | In the O menu: Grass |
| UseGameWind | true | In the O menu: Grass |
| Direction | 0.0 | In the O menu: Grass |
| TimeOffset | 0.0 | In the O menu: Grass |
| Log | 0 | A test or a log |

### Shaders.Grass.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Materials (its switch) |

### Shaders.Plants.Wind

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Plants |
| Bend | 6.0 | In the O menu: Plants |
| StiffHeight | 200.0 | In the O menu: Plants |
| Flutter | 0.25 | In the O menu: Plants |
| LeafGust | 1.5 | In the O menu: Plants |
| LeafFlutter | 0.12 | In the O menu: Plants |
| LeafLean | 0.0 | In the O menu: Plants |
| LeafHeight | 120.0 | In the O menu: Plants |
| Keywords | creosote,sagebrush,… | In the O menu: Plants |
| Exclude | cactus,stump,agave,… | In the O menu: Plants |
| Log | 0 | A test or a log |

### Shaders.GodRays.Main

| Setting | Starts at | Here |
|---|---|---|
| SkipEmpty | false | Of the old engine |
| SkipIdle | true | Does nothing in Vegas Shaders 1.1.8 either |
| ProbeLog | 0 | A test or a log |
| DayMultiplier | 1.0 | In the O menu: God Rays |
| LightShaftPasses | 8 | Does nothing in Vegas Shaders 1.1.8 either |
| Luminance | 0.8 | In the O menu: God Rays |
| NightMultiplier | 0.5 | In the O menu: God Rays |
| RayDensity | 1.0 | Does nothing in Vegas Shaders 1.1.8 either |
| RayIntensity | 1.0 | In the O menu: God Rays |
| RayLength | 1.0 | In the O menu: God Rays |
| RayVisibility | 50.0 | Does nothing in Vegas Shaders 1.1.8 either |
| SunGlareEnabled | true | Does nothing in Vegas Shaders 1.1.8 either |
| TimeEnabled | false | In the O menu: God Rays |
| SunsetGlareFix | true | Does nothing in Vegas Shaders 1.1.8 either |

### Shaders.GodRays.Coloring

| Setting | Starts at | Here |
|---|---|---|
| RayR | 1.0 | In the O menu: God Rays |
| RayG | 1.0 | In the O menu: God Rays |
| RayB | 1.0 | In the O menu: God Rays |
| Saturate | 0.0 | In the O menu: God Rays |

### Shaders.GodRays.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: God Rays |

### Shaders.SunGlare.Main

| Setting | Starts at | Here |
|---|---|---|
| Strength | 1.5 | In the O menu: Sun Glare |
| HaloSize | 0.02 | In the O menu: Sun Glare |
| HaloStrength | 1.0 | In the O menu: Sun Glare |
| Spikes | 16 | In the O menu: Sun Glare |
| SpikeLength | 0.08 | In the O menu: Sun Glare |
| SpikeWidth | 0.0014 | In the O menu: Sun Glare |
| SpikeStrength | 2.5 | In the O menu: Sun Glare |
| SpikeRotation | 14.0 | In the O menu: Sun Glare |
| StreakLength | 0.45 | In the O menu: Sun Glare |
| StreakWidth | 0.003 | In the O menu: Sun Glare |
| StreakStrength | 0.9 | In the O menu: Sun Glare |
| Chromatic | 0.25 | In the O menu: Sun Glare |
| SunSize | 0.012 | In the O menu: Sun Glare |
| CloudContrastLow | 1.4 | In the O menu: Sun Glare |
| CloudContrastHigh | 3.0 | In the O menu: Sun Glare |
| EaseFrames | 8 | Of the old engine |
| SunsetStrength | 0.6 | In the O menu: Sun Glare |
| DebugView | 0 | A test or a log |

### Shaders.SunGlare.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Sun Glare |

### Shaders.Tonemapping.Main

| Setting | Starts at | Here |
|---|---|---|
| HueSafeClip | true | In the O menu: Tone Mapping |
| TonemappingMode | 10 | In the O menu: Tone Mapping |
| Exposure | 2.5 | In the O menu: Tone Mapping |
| Gamma | 2.2 | In the O menu: Tone Mapping |
| Linearization | 2.2 | In the O menu: Tone Mapping |
| SkyMultiplier | 0.6 | In the O menu: Tone Mapping |
| WeatherModifier | 1.0 | Does nothing in Vegas Shaders 1.1.8 either |
| WeatherContrast | 0.0 | In the O menu: Tone Mapping |
| Saturation | 1.0 | In the O menu: Tone Mapping |
| ToneMappingColor | 1.0 | In the O menu: Tone Mapping |
| TonemapContrast | 1.0 | In the O menu: Tone Mapping |
| TonemapBrightness | 1.0 | In the O menu: Tone Mapping |
| TonemapMidpoint | 1.0 | In the O menu: Tone Mapping |
| TonemapShoulder | 1.0 | In the O menu: Tone Mapping |
| TonemapWhitePoint | 1.0 | In the O menu: Tone Mapping |
| HighlightSaturation | 1.0 | In the O menu: Tone Mapping |
| PointLightMultiplier | 1.0 | Does nothing in Vegas Shaders 1.1.8 either |
| NightShiftEnabled | false | In the O menu: Tone Mapping |
| AgxContrast | false | In the O menu: Tone Mapping |
| NightShift | 0.0 | In the O menu: Tone Mapping |
| NightShiftLevel | 0.15 | In the O menu: Tone Mapping |

### Shaders.Tonemapping.Interiors

| Setting | Starts at | Here |
|---|---|---|
| TonemappingMode | 10 | In the O menu: Tone Mapping |
| Exposure | 1.3 | In the O menu: Tone Mapping |
| Gamma | 2.2 | In the O menu: Tone Mapping |
| Linearization | 2.2 | In the O menu: Tone Mapping |
| SkyMultiplier | 1.0 | In the O menu: Tone Mapping |
| WeatherModifier | 1.0 | Does nothing in Vegas Shaders 1.1.8 either |
| WeatherContrast | 0.0 | In the O menu: Tone Mapping |
| Saturation | 1.0 | In the O menu: Tone Mapping |
| ToneMappingColor | 1.0 | In the O menu: Tone Mapping |
| TonemapContrast | 1.0 | In the O menu: Tone Mapping |
| TonemapBrightness | 1.0 | In the O menu: Tone Mapping |
| TonemapMidpoint | 1.0 | In the O menu: Tone Mapping |
| TonemapShoulder | 1.0 | In the O menu: Tone Mapping |
| TonemapWhitePoint | 1.0 | In the O menu: Tone Mapping |
| HighlightSaturation | 1.0 | In the O menu: Tone Mapping |
| PointLightMultiplier | 1.0 | Does nothing in Vegas Shaders 1.1.8 either |
| NightShift | 0.25 | In the O menu: Tone Mapping |
| NightShiftLevel | 0.15 | In the O menu: Tone Mapping |

### Shaders.Tonemapping.Night

| Setting | Starts at | Here |
|---|---|---|
| Exposure | 1.5 | In the O menu: Tone Mapping |
| Gamma | 2.2 | In the O menu: Tone Mapping |
| Linearization | 2.2 | In the O menu: Tone Mapping |
| SkyMultiplier | 1.0 | In the O menu: Tone Mapping |
| WeatherModifier | 1.0 | Does nothing in Vegas Shaders 1.1.8 either |
| WeatherContrast | 0.0 | In the O menu: Tone Mapping |
| Saturation | 1.0 | In the O menu: Tone Mapping |
| ToneMappingColor | 1.0 | In the O menu: Tone Mapping |
| TonemapContrast | 1.0 | In the O menu: Tone Mapping |
| TonemapBrightness | 1.0 | In the O menu: Tone Mapping |
| TonemapMidpoint | 1.0 | In the O menu: Tone Mapping |
| TonemapShoulder | 1.0 | In the O menu: Tone Mapping |
| TonemapWhitePoint | 1.0 | In the O menu: Tone Mapping |
| HighlightSaturation | 1.0 | In the O menu: Tone Mapping |
| PointLightMultiplier | 1.0 | Does nothing in Vegas Shaders 1.1.8 either |
| NightShift | 0.6 | In the O menu: Tone Mapping |
| NightShiftLevel | 0.15 | In the O menu: Tone Mapping |

### Shaders.Tonemapping.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Tone Mapping |

### Shaders.DitherBuster.Main

| Setting | Starts at | Here |
|---|---|---|
| Strength | 1.0 | In the O menu: Steadier Edges |
| MaskPower | 0.5 | In the O menu: Steadier Edges |
| DitherThreshold | 0.08 | In the O menu: Steadier Edges |
| Radius | 1.0 | In the O menu: Steadier Edges |
| GateSoftness | 0.0 | In the O menu: Steadier Edges |
| DeDither | false | Of the old engine |
| DebugView | 0 | A test or a log |

### Shaders.DitherBuster.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Steadier Edges |

### Shaders.SMAA.Main

| Setting | Starts at | Here |
|---|---|---|
| EdgeDetection | 3 | NVForever's own does it: Edges and Upscaling |
| Threshold | 0.05 | NVForever's own does it: Edges and Upscaling |
| DepthThreshold | 0.005 | NVForever's own does it: Edges and Upscaling |
| MaxSearchSteps | 32 | NVForever's own does it: Edges and Upscaling |
| SubpixelShift | 0.0 | NVForever's own does it: Edges and Upscaling |
| DepthOffset | 0.0 | NVForever's own does it: Edges and Upscaling |
| LocalContrast | 2.0 | NVForever's own does it: Edges and Upscaling |
| WithTAA | false | NVForever's own does it: Edges and Upscaling |
| Predication | false | NVForever's own does it: Edges and Upscaling |
| PredicationScale | 2.0 | NVForever's own does it: Edges and Upscaling |
| PredicationStrength | 0.4 | NVForever's own does it: Edges and Upscaling |
| DeDither | false | NVForever's own does it: Edges and Upscaling |

### Shaders.SMAA.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | NVForever's own does it: Edges and Upscaling |

### Shaders.TAA.Main

| Setting | Starts at | Here |
|---|---|---|
| HistoryWeight | 0.9 | In the O menu: Edges and Upscaling |
| ClipGamma | 1.0 | In the O menu: Edges and Upscaling |
| WeaponTAA | 1.0 | In the O menu: Edges and Upscaling |
| WeaponAA | true | NVForever's own does it: Edges and Upscaling |
| Jitter | true | NVForever's own does it: Edges and Upscaling |
| Sharpness | 0.5 | NVForever's own does it: Edges and Upscaling |
| BackboneReset | true | NVForever's own does it: Edges and Upscaling |
| MipBias | -0.5 | In the O menu: Edges and Upscaling |
| DebugView | 0 | A test or a log |

### Shaders.TAA.Cutouts

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | NVForever's own does it: Edges and Upscaling |
| Mode | 2 | NVForever's own does it: Edges and Upscaling |
| EdgeWidth | 1.0 | NVForever's own does it: Edges and Upscaling |
| FarCoverage | false | NVForever's own does it: Edges and Upscaling |
| FarCoverageScale | 0.1 | NVForever's own does it: Edges and Upscaling |
| HashStyle | -1 | NVForever's own does it: Edges and Upscaling |

### Shaders.TAA.FSR

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | Does nothing in Vegas Shaders 1.1.8 either |
| Sharpness | 0.0 | NVForever's own does it: Edges and Upscaling |
| WeaponReactive | 1.0 | NVForever's own does it: Edges and Upscaling |
| ReactiveMask | 0.0 | NVForever's own does it: Edges and Upscaling |
| ReactiveMax | 0.9 | NVForever's own does it: Edges and Upscaling |
| ReactiveThreshold | 0.04 | NVForever's own does it: Edges and Upscaling |
| ReactiveMaxDistance | 12000.0 | NVForever's own does it: Edges and Upscaling |
| ReactiveDebug | false | A test or a log |
| RenderScale | 1.0 | NVForever's own does it: Edges and Upscaling |
| DebugView | 0 | A test or a log |
| EffectsAfterUpscale | false | NVForever's own does it: Edges and Upscaling |
| SmoothEffects | true | Does nothing in Vegas Shaders 1.1.8 either |
| PreTonemapHDR | true | NVForever's own does it: Edges and Upscaling |

### Shaders.TAA.DLSS

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | NVForever's own does it: Edges and Upscaling |
| RenderScale | 1.0 | NVForever's own does it: Edges and Upscaling |
| WeaponMask | 1.0 | NVForever's own does it: Edges and Upscaling |
| HelperTest | 0 | A test or a log |
| JitterFlip | 0 | NVForever's own does it: Edges and Upscaling |
| HelperWait | 1 | NVForever's own does it: Edges and Upscaling |
| HelperGpuPriority | 1 | NVForever's own does it: Edges and Upscaling |
| HelperExactInputs | 1 | NVForever's own does it: Edges and Upscaling |
| HelperFailTest | 0 | A test or a log |
| RayReconstruction | false | NVForever's own does it: Edges and Upscaling |
| Preset | 0 | NVForever's own does it: Edges and Upscaling |
| RRPreset | 0 | NVForever's own does it: Edges and Upscaling |
| RRAlbedo | 0 | NVForever's own does it: Edges and Upscaling |
| RRRoughness | 0.6 | NVForever's own does it: Edges and Upscaling |
| RRNormals | 0 | NVForever's own does it: Edges and Upscaling |
| RRDepthLinear | false | NVForever's own does it: Edges and Upscaling |
| RRTracedCurve | true | NVForever's own does it: Edges and Upscaling |
| RRKeepDenoisers | false | NVForever's own does it: Edges and Upscaling |

### Shaders.TAA.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | NVForever's own does it: Edges and Upscaling |

### Shaders.ImageAdjust.Main

| Setting | Starts at | Here |
|---|---|---|
| Brightness | 1.0 | In the O menu: Image Adjust |
| Saturation | 1.0 | In the O menu: Image Adjust |
| Contrast | 1.0 | In the O menu: Image Adjust |
| Strength | 1.0 | In the O menu: Image Adjust |
| DarkColorR | 1.0 | In the O menu: Image Adjust |
| DarkColorG | 1.0 | In the O menu: Image Adjust |
| DarkColorB | 1.0 | In the O menu: Image Adjust |
| LightColorR | 1.0 | In the O menu: Image Adjust |
| LightColorG | 1.0 | In the O menu: Image Adjust |
| LightColorB | 1.0 | In the O menu: Image Adjust |

### Shaders.ImageAdjust.Night

| Setting | Starts at | Here |
|---|---|---|
| Brightness | 1.0 | In the O menu: Image Adjust |
| Saturation | 1.0 | In the O menu: Image Adjust |
| Contrast | 1.0 | In the O menu: Image Adjust |
| Strength | 1.0 | In the O menu: Image Adjust |
| DarkColorR | 1.0 | In the O menu: Image Adjust |
| DarkColorG | 1.0 | In the O menu: Image Adjust |
| DarkColorB | 1.0 | In the O menu: Image Adjust |
| LightColorR | 1.0 | In the O menu: Image Adjust |
| LightColorG | 1.0 | In the O menu: Image Adjust |
| LightColorB | 1.0 | In the O menu: Image Adjust |

### Shaders.ImageAdjust.Interiors

| Setting | Starts at | Here |
|---|---|---|
| Brightness | 1.0 | In the O menu: Image Adjust |
| Saturation | 1.0 | In the O menu: Image Adjust |
| Contrast | 1.0 | In the O menu: Image Adjust |
| Strength | 1.0 | In the O menu: Image Adjust |
| DarkColorR | 1.0 | In the O menu: Image Adjust |
| DarkColorG | 1.0 | In the O menu: Image Adjust |
| DarkColorB | 1.0 | In the O menu: Image Adjust |
| LightColorR | 1.0 | In the O menu: Image Adjust |
| LightColorG | 1.0 | In the O menu: Image Adjust |
| LightColorB | 1.0 | In the O menu: Image Adjust |

### Shaders.ImageAdjust.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Image Adjust |

### Shaders.Lens.Main

| Setting | Starts at | Here |
|---|---|---|
| Strength | 0.4 | In the O menu: Lens Smudges |
| BloomExponent | 0.7 | In the O menu: Lens Smudges |
| Smudginess | 0.0 | In the O menu: Lens Smudges |

### Shaders.Lens.Night

| Setting | Starts at | Here |
|---|---|---|
| Strength | 0.4 | In the O menu: Lens Smudges |
| BloomExponent | 0.7 | In the O menu: Lens Smudges |
| Smudginess | 0.4 | In the O menu: Lens Smudges |

### Shaders.Lens.Interiors

| Setting | Starts at | Here |
|---|---|---|
| Strength | 0.05 | In the O menu: Lens Smudges |
| BloomExponent | 0.6 | In the O menu: Lens Smudges |
| Smudginess | 0.2 | In the O menu: Lens Smudges |

### Shaders.Lens.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Lens Smudges (its switch) |

### Shaders.LowHF.Main

| Setting | Starts at | Here |
|---|---|---|
| BlurMultiplier | 0.2 | In the O menu: Low Health |
| DarknessMultiplier | 1.0 | In the O menu: Low Health |
| FatigueLimit | 0.25 | In the O menu: Low Health |
| HealthLimit | 0.5 | In the O menu: Low Health |
| LumaMultiplier | 1.0 | In the O menu: Low Health |
| VignetteMultiplier | 1.0 | In the O menu: Low Health |

### Shaders.LowHF.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Low Health |

### Shaders.MotionBlur.FirstPersonView

| Setting | Starts at | Here |
|---|---|---|
| BlurCutOff | 15.0 | In the O menu: Motion Blur |
| BlurOffsetMax | 24.0 | In the O menu: Motion Blur |
| BlurScale | 4.0 | In the O menu: Motion Blur |
| Enabled | true | In the O menu: Motion Blur |
| GaussianWeight | 6.0 | In the O menu: Motion Blur |

### Shaders.MotionBlur.ThirdPersonView

| Setting | Starts at | Here |
|---|---|---|
| BlurCutOff | 15.0 | In the O menu: Motion Blur |
| BlurOffsetMax | 24.0 | In the O menu: Motion Blur |
| BlurScale | 4.0 | In the O menu: Motion Blur |
| Enabled | false | In the O menu: Motion Blur |
| GaussianWeight | 6.0 | In the O menu: Motion Blur |

### Shaders.MotionBlur.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Motion Blur (its switch) |

### Shaders.Particles.Main

| Setting | Starts at | Here |
|---|---|---|
| Strength | 1.0 | In the O menu: Particles |
| SunShare | 0.6 | In the O menu: Particles |
| SunPhase | 0.3 | In the O menu: Particles |
| SoftScale | 0.25 | In the O menu: Particles |
| MeshSoftScale | 0.25 | In the O menu: Particles |

### Shaders.Particles.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Particles |

### Shaders.PBR.Main

| Setting | Starts at | Here |
|---|---|---|
| ReflectivityExterior | 1.0 | In the O menu: Materials |
| ReflectivityInterior | 1.0 | In the O menu: Materials |
| HairHighlight | 1.0 | In the O menu: Materials |
| HairHighlightGameLook | true | NVForever's own does it: Physical lighting reckons it so already |
| VanillaBridge | true | In the O menu: Materials |
| VanillaBridgeAmount | 1.0 | In the O menu: Materials |
| VanillaBridgeOverMaps | false | In the O menu: Materials |
| VanillaBridgeDielectricMax | 0.04 | In the O menu: Materials |
| EnergySplit | false | NVForever's own does it: Physical lighting reckons it so already |
| GameShaderEyes | true | NVForever's own does it: Physical lighting reckons it so already |
| EyeShaderOld | false | NVForever's own does it: Physical lighting reckons it so already |
| GameShadersInMenus | true | Of the old engine |
| UnlitShadowSkip | true | Of the old engine |
| LampReachSkip | true | Of the old engine |
| DxvkLampBranches | true | Does nothing in Vegas Shaders 1.1.8 either |
| SmithCorrelated | 0 | NVForever's own does it: Physical lighting reckons it so already |
| PbrV2 | true | NVForever's own does it: Physical lighting reckons it so already |
| SmithCorrelatedTest | 1.0 | Does nothing in Vegas Shaders 1.1.8 either |
| MarkShadersFrom | 0 | A test or a log |
| MarkShadersTo | 0 | Of the old engine |
| MarkShadersVanilla | 0 | A test or a log |
| MarkShadersVsFrom | 0 | Of the old engine |
| MarkShadersVsTo | 0 | Of the old engine |
| MarkShadersFamily | 0 | A test or a log |
| SpecularDistance | 100000.0 | In the O menu: Materials |
| SpecularFade | true | NVForever's own does it: Physical lighting reckons it so already |
| FoldHighlights | true | NVForever's own does it: Physical lighting reckons it so already |
| LampDistanceFix | true | NVForever's own does it: Physical lighting reckons it so already |
| LampSums | true | NVForever's own does it: Physical lighting reckons it so already |
| HighlightSums | true | NVForever's own does it: Physical lighting reckons it so already |
| Roughness | 1.0 | In the O menu: Materials |
| AmbientScale | 0.5 | In the O menu: Materials |
| SkylightingScale | 0.5 | In the O menu: Materials |
| SkylightingMode | 0 | In the O menu: Materials |
| SmoothObjectNormals | true | NVForever's own does it: Physical lighting reckons it so already |
| DecoupleGlowMaps | true | In the O menu: Materials |
| GlowScale | 1.0 | In the O menu: Materials |
| SkylightingDirectionality | 0.6 | In the O menu: Materials |
| SkylightingSaturation | 1.0 | In the O menu: Materials |
| LightingScale | 1.15 | In the O menu: Materials |
| Saturation | 1.0 | In the O menu: Materials |
| MetalnessScale | 1.0 | In the O menu: Materials |
| AOScale | 1.0 | In the O menu: Materials |
| RoughnessScale | 1.07 | In the O menu: Materials |

### Shaders.PBR.Rain

| Setting | Starts at | Here |
|---|---|---|
| Roughness | 1.0 | In the O menu: Materials |
| AmbientScale | 0.5 | In the O menu: Materials |
| SkylightingScale | 0.5 | In the O menu: Materials |
| SkylightingDirectionality | 0.6 | In the O menu: Materials |
| SkylightingSaturation | 1.0 | In the O menu: Materials |
| LightingScale | 1.15 | In the O menu: Materials |
| Saturation | 1.0 | In the O menu: Materials |
| MetalnessScale | 1.0 | In the O menu: Materials |
| AOScale | 1.0 | In the O menu: Materials |
| RoughnessScale | 1.0 | In the O menu: Materials |

### Shaders.PBR.Night

| Setting | Starts at | Here |
|---|---|---|
| Roughness | 1.0 | In the O menu: Materials |
| AmbientScale | 0.5 | In the O menu: Materials |
| SkylightingScale | 0.5 | In the O menu: Materials |
| SkylightingDirectionality | 0.6 | In the O menu: Materials |
| SkylightingSaturation | 1.0 | In the O menu: Materials |
| LightingScale | 1.0 | In the O menu: Materials |
| Saturation | 1.0 | In the O menu: Materials |
| MetalnessScale | 1.0 | In the O menu: Materials |
| AOScale | 1.0 | In the O menu: Materials |
| RoughnessScale | 1.0 | In the O menu: Materials |

### Shaders.PBR.NightRain

| Setting | Starts at | Here |
|---|---|---|
| Roughness | 1.0 | In the O menu: Materials |
| AmbientScale | 0.5 | In the O menu: Materials |
| SkylightingScale | 0.5 | In the O menu: Materials |
| SkylightingDirectionality | 0.6 | In the O menu: Materials |
| SkylightingSaturation | 1.0 | In the O menu: Materials |
| LightingScale | 1.0 | In the O menu: Materials |
| Saturation | 1.0 | In the O menu: Materials |
| MetalnessScale | 1.0 | In the O menu: Materials |
| AOScale | 1.0 | In the O menu: Materials |
| RoughnessScale | 1.0 | In the O menu: Materials |

### Shaders.PBR.Interiors

| Setting | Starts at | Here |
|---|---|---|
| Roughness | 1.0 | In the O menu: Materials |
| AmbientScale | 0.5 | In the O menu: Materials |
| SkylightingScale | 0.0 | In the O menu: Materials |
| SkylightingDirectionality | 0.6 | In the O menu: Materials |
| SkylightingSaturation | 1.0 | In the O menu: Materials |
| LightingScale | 1.0 | In the O menu: Materials |
| Saturation | 1.0 | In the O menu: Materials |
| MetalnessScale | 1.0 | In the O menu: Materials |
| AOScale | 1.0 | In the O menu: Materials |
| RoughnessScale | 1.0 | In the O menu: Materials |

### Shaders.PBR.Metal

| Setting | Starts at | Here |
|---|---|---|
| MetalOn | true | In the O menu: Materials |
| FirstPerson | 1.0 | In the O menu: Materials |
| World | 0.5 | In the O menu: Materials |
| FadeDistance | 0.0 | In the O menu: Materials |
| GreyMetal | 0.45 | In the O menu: Materials |
| WorldGreyMetal | 0.0 | In the O menu: Materials |
| ColourStart | 0.25 | In the O menu: Materials |
| ColourEnd | 0.55 | In the O menu: Materials |
| Roughness | 0.36 | In the O menu: Materials |
| PolishedRoughness | 0.16 | In the O menu: Materials |
| Reflections | 0.75 | In the O menu: Materials |
| DebugView | 0 | A test or a log |
| SharpSky | 0.5 | In the O menu: Materials |
| CubeReflections | 1.0 | In the O menu: Materials |
| Clearcoat | 0.0 | In the O menu: Materials |
| Pearlescence | 0.0 | In the O menu: Materials |

### Shaders.PBR.EnvMaps

| Setting | Starts at | Here |
|---|---|---|
| Lighting | 0.45 | In the O menu: Materials |
| Strength | 1.2 | In the O menu: Materials |
| WithMetal | 0.25 | In the O menu: Materials |
| CubeReflections | 1.0 | In the O menu: Materials |
| FromGameData | false | In the O menu: Materials |
| FromGameDataNoMask | 1.0 | In the O menu: Materials |
| FromGameDataAmount | 0.5 | In the O menu: Materials |

### Shaders.PBR.MaterialRules

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Materials |
| DebugView | false | A test or a log |
| LogMatches | false | A test or a log |

### Shaders.PBR.Rmaos

| Setting | Starts at | Here |
|---|---|---|
| MetalFromMap | true | In the O menu: Materials |
| Enabled | true | In the O menu: Materials |
| On | true | In the O menu: Materials |
| SpecularFromMap | true | In the O menu: Materials |
| Occlusion | 1.0 | In the O menu: Materials |
| DebugView | 0 | A test or a log |
| LogMatches | false | A test or a log |
| UploadBudget | 0.0 | Of the old engine |
| FadeIn | 0.5 | Of the old engine |
| ReloadTest | 0 | A test or a log |
| BudgetMB | 512 | Of the old engine |
| KeepSeconds | 30.0 | Of the old engine |

### Shaders.PBR.Dust

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Materials |
| Amount | 0.25 | In the O menu: Materials |
| ColorR | 0.66 | In the O menu: Materials |
| ColorG | 0.56 | In the O menu: Materials |
| ColorB | 0.43 | In the O menu: Materials |
| Patchiness | 0.8 | In the O menu: Materials |
| Variation | 0.7 | In the O menu: Materials |
| Size | 600.0 | In the O menu: Materials |
| UpFrom | 0.55 | In the O menu: Materials |
| UpFull | 0.85 | In the O menu: Materials |
| Exteriors | true | In the O menu: Materials |
| Interiors | false | In the O menu: Materials |

### Shaders.PBR.MicroShadow

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Materials |
| Strength | 1.0 | In the O menu: Materials |
| Bounce | 0.3 | In the O menu: Materials |

### Shaders.Cloth.Main

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Cloth |
| Keywords | cape,cloak,duster,c… | In the O menu: Cloth |
| Exclude | scape,probe,microbe… | In the O menu: Cloth |
| ExcludeParts | hat,helmet,head,hai… | In the O menu: Cloth |
| MaskMode | 2 | Of the old engine |
| SkinMask | 1 | In the O menu: Cloth |
| PinFraction | 0.4 | In the O menu: Cloth |
| SkinSpace | 1 | Of the old engine |
| HeightTop | 95.0 | In the O menu: Cloth |
| HeightBottom | 25.0 | In the O menu: Cloth |
| LegCut | 14.0 | In the O menu: Cloth |
| HeightFromFeet | true | Of the old engine |
| UseGameWind | true | In the O menu: Cloth |
| CalmFactor | 0.6 | In the O menu: Cloth |
| WindDirX | 1.0 | In the O menu: Cloth |
| WindDirY | 0.0 | In the O menu: Cloth |
| WindDirZ | 0.0 | In the O menu: Cloth |
| WindSpeed | 220.0 | In the O menu: Cloth |
| WindIntensity | 6.0 | In the O menu: Cloth |
| Wavelength | 260.0 | In the O menu: Cloth |
| FlutterSpeed | 3.0 | In the O menu: Cloth |
| FlutterAmount | 0.35 | In the O menu: Cloth |
| RippleAmount | 0.5 | In the O menu: Cloth |
| RippleScale | 0.012 | In the O menu: Cloth |
| MotionDrag | 0.1 | In the O menu: Cloth |
| MotionMax | 30.0 | In the O menu: Cloth |
| MotionSpring | 1.5 | In the O menu: Cloth |
| MotionDamping | 0.25 | In the O menu: Cloth |
| StrideSwing | 6.0 | In the O menu: Cloth |
| StrideLength | 250.0 | In the O menu: Cloth |
| TurnLag | 0.12 | In the O menu: Cloth |
| MotionIndoors | true | In the O menu: Cloth |
| UseSkeleton | true | In the O menu: Cloth |
| LimbGap | 1.0 | In the O menu: Cloth |
| LimbFade | 6.0 | In the O menu: Cloth |
| UseWeights | true | Of the old engine |
| WalkSim | true | In the O menu: Cloth |
| WalkHang | 1.0 | In the O menu: Cloth |
| WalkSpring | 1.4 | In the O menu: Cloth |
| WalkDamping | 0.2 | In the O menu: Cloth |
| WalkDrag | 1.0 | In the O menu: Cloth |
| WalkLegMargin | 1.5 | In the O menu: Cloth |
| WalkMaxSwing | 25.0 | In the O menu: Cloth |
| WalkMaxAngle | 35.0 | In the O menu: Cloth |
| WalkDragCap | 180.0 | In the O menu: Cloth |
| WalkHemSmooth | 1.0 | In the O menu: Cloth |
| StillWeights | true | In the O menu: Cloth |
| AutoDetect | false | In the O menu: Cloth |
| AutoShare | 2.0 | In the O menu: Cloth |
| ForceOff | gore/,meatcap,creat… | In the O menu: Cloth |
| LogAuto | true | A test or a log |
| LogMatches | false | A test or a log |
| TimeOffset | 0.0 | A test or a log |

### Shaders.Cloth.Interiors

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Cloth |
| Strength | 1.0 | In the O menu: Cloth |
| WindIntensity | 2.0 | In the O menu: Cloth |
| WindSpeed | 80.0 | In the O menu: Cloth |
| Wavelength | 400.0 | In the O menu: Cloth |
| FlutterSpeed | 0.8 | In the O menu: Cloth |
| FlutterAmount | 0.1 | In the O menu: Cloth |
| RippleAmount | 0.3 | In the O menu: Cloth |

### Shaders.PipboyFit.Main

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Pip-Boy Sleeve |
| Strength | 1.0 | In the O menu: Pip-Boy Sleeve |
| Knee | 0.7 | In the O menu: Pip-Boy Sleeve |
| Falloff | 2.0 | In the O menu: Pip-Boy Sleeve |
| Start | 4.5 | In the O menu: Pip-Boy Sleeve |
| End | 17.0 | In the O menu: Pip-Boy Sleeve |
| CenterY | 0.1 | In the O menu: Pip-Boy Sleeve |
| CenterZ | 0.4 | In the O menu: Pip-Boy Sleeve |
| RadiusY | 2.6 | In the O menu: Pip-Boy Sleeve |
| RadiusZ | 2.6 | In the O menu: Pip-Boy Sleeve |
| WristScale | 0.6 | In the O menu: Pip-Boy Sleeve |
| Axis | 0 | In the O menu: Pip-Boy Sleeve |
| PowerArmor | true | In the O menu: Pip-Boy Sleeve |
| ThirdPerson | true | In the O menu: Pip-Boy Sleeve |
| Exclude | pipboy | In the O menu: Pip-Boy Sleeve |

### Shaders.PBR.Linear

| Setting | Starts at | Here |
|---|---|---|
| ExactPassSums | 0 | NVForever's own does it: Physical lighting works in linear light throughout |
| PreDecode | true | NVForever's own does it: Physical lighting works in linear light throughout |
| Gamma | 2.2 | In the O menu: Materials |
| NightGamma | 0.0 | In the O menu: Materials |
| FalloffMatch | 1.0 | NVForever's own does it: Physical lighting works in linear light throughout |

### Shaders.PBR.LampFalloff

| Setting | Starts at | Here |
|---|---|---|
| Exterior | false | In the O menu: Lamps |
| Interior | false | In the O menu: Lamps |
| Falloff | 0.25 | In the O menu: Lamps |
| Brightness | 1.0 | In the O menu: Lamps |
| MatchEverywhere | false | NVForever's own does it: Lamps: one falloff for every surface |

### Shaders.PBR.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Materials (its switch) |

### Shaders.POM.Main

| Setting | Starts at | Here |
|---|---|---|
| HeightMapScale | 0.4 | In the O menu: Materials |
| ShadowsMaxDistance | 2048.0 | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |

### Shaders.POM.Displacement

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | Needs tessellation |
| Strength | 8.0 | Needs tessellation |
| Center | 0.5 | Needs tessellation |
| Contrast | 2.0 | Needs tessellation |
| EdgePixels | 12.0 | Needs tessellation |
| EdgeFade | 1.5 | Needs tessellation |
| MaxFactor | 16 | Needs tessellation |
| FadeStart | 1024.0 | Needs tessellation |
| FadeEnd | 2048.0 | Needs tessellation |
| LodBias | 0.0 | Needs tessellation |
| SameHeight | true | Needs tessellation |
| FixedFactor | 0 | A test or a log |
| DebugView | 0 | A test or a log |
| Winding | 0 | A test or a log |

### Shaders.POM.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Ground (its switch) |

### Shaders.Precipitations.Main

| Setting | Starts at | Here |
|---|---|---|
| Bloom | 0.5 | In the O menu: Rain and Wetness |
| Coloring | 1.1 | In the O menu: Rain and Wetness |
| Opacity | 1.0 | In the O menu: Rain and Wetness |
| Refraction | 1.0 | In the O menu: Rain and Wetness |
| Speed | 3.0 | In the O menu: Rain and Wetness |
| VerticalScale | 1.6 | In the O menu: Rain and Wetness |
| SkipHiddenLayers | true | Of the old engine |
| ForceRain | false | In the O menu: Rain and Wetness |

### Shaders.Precipitations.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Drops and Flakes (its switch) |

### Shaders.GPUParticles.Main

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Drops and Flakes |
| Count | 32768 | In the O menu: Drops and Flakes |
| Size | 1.0 | In the O menu: Drops and Flakes |
| Speed | 1.0 | In the O menu: Drops and Flakes |
| Opacity | 0.8 | In the O menu: Drops and Flakes |
| Radius | 1200 | In the O menu: Drops and Flakes |
| Splashes | true | In the O menu: Drops and Flakes |

### Shaders.ShadowsExteriors.Main

| Setting | Starts at | Here |
|---|---|---|
| SkinnedAlphaTest | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| TwoSidedCasters | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Quality | 4 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Enabled | true | In the O menu: Sun Shadows |
| ForwardShadows | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| SmoothCharacterShadows | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowSoftness | 0.4 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowReach | 0.5 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CasterReachEverywhere | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterObjectReach | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterObjectReachLog | false | A test or a log |
| Darkness | 0.75 | In the O menu: Sun Shadows |
| NightMinDarkness | 0.65 | In the O menu: Sun Shadows |
| SkipWhenFaded | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| SkipWhenFadedCheck | 0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| SunCascadeStats | 0 | A test or a log |
| SunCascadeVerify | 0 | A test or a log |
| SunCascadeSkipFlat | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| SunCascadeOneWalk | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| SunCascadeLeanDraws | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| OverheadSunFix | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| FitToDepth | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| FitToDepthDebug | 0 | A test or a log |
| FitToDepthLog | false | A test or a log |
| UsePointShadowsDay | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| UsePointShadowsNight | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |

### Shaders.ShadowsExteriors.RT

| Setting | Starts at | Here |
|---|---|---|
| SunAngle | 0.0 | In the O menu: Ray Tracing |
| Denoise | true | Ray tracing: not here yet, or of the old helper program |
| DenoiseKernel | 5 | Ray tracing: not here yet, or of the old helper program |
| HalfResolution | false | In the O menu: Ray Tracing |
| Enabled | false | In the O menu: Ray Tracing |
| Mode | 1 | In the O menu: Ray Tracing |
| ForwardLookup | true | Ray tracing: not here yet, or of the old helper program |
| ForwardDepthTolerance | 0.02 | In the O menu: Ray Tracing |
| TraceFixes | false | Ray tracing: not here yet, or of the old helper program |
| NearestBlocker | false | In the O menu: Ray Tracing |
| DenoiserFixes | false | Ray tracing: not here yet, or of the old helper program |
| RealSun | false | Ray tracing: not here yet, or of the old helper program |
| Strength | 1.0 | In the O menu: Ray Tracing |
| Range | 6000 | In the O menu: Ray Tracing |
| NormalBias | 2.0 | In the O menu: Ray Tracing |
| NormalBiasPerUnit | 0.0005 | In the O menu: Ray Tracing |
| StartBias | 1.0 | In the O menu: Ray Tracing |
| CloudShadows | false | Ray tracing: not here yet, or of the old helper program |
| Penumbra | false | In the O menu: Ray Tracing |
| ContactShadows | 1.0 | In the O menu: Ray Tracing |
| ContactLength | 24.0 | In the O menu: Ray Tracing |
| PenumbraMaxRadius | 32.0 | Ray tracing: not here yet, or of the old helper program |
| ShadowDenoiser | true | In the O menu: Ray Tracing |
| DenoiserHistory | 32.0 | In the O menu: Ray Tracing |
| DenoiserMaxRadius | 32.0 | In the O menu: Ray Tracing |
| DenoiserStabilize | 4.0 | Ray tracing: not here yet, or of the old helper program |
| DenoiserDebugView | 0 | A test or a log |
| DenoiserCore | 0 | Ray tracing: not here yet, or of the old helper program |
| RayLength | 30000 | In the O menu: Ray Tracing |
| DebugView | 0 | A test or a log |
| LeafTransmission | 0.0 | In the O menu: Ray Tracing |
| LeafSoftEdges | false | Ray tracing: not here yet, or of the old helper program |

### Shaders.ShadowsExteriors.SunSmoothing

| Setting | Starts at | Here |
|---|---|---|
| SmoothSun | 1 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| QuantizeSun | 1 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| SmoothingFactor | 0.174 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| YawStepSize | 15.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| PitchStepSize | 15.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| MaxJumpAngle | 5.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| GlideSeconds | 3.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CrossFade | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| DeferredFade | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |

### Shaders.ShadowsExteriors.Forms

| Setting | Starts at | Here |
|---|---|---|
| Activators | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Actors | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| AlphaEnabled | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Apparatus | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Books | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Containers | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Doors | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Furniture | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Lod | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| MinRadius | 1.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Misc | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Statics | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Terrain | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Trees | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |

### Shaders.ShadowsExteriors.FormsOrtho

| Setting | Starts at | Here |
|---|---|---|
| Activators | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Actors | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| AlphaEnabled | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Apparatus | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Books | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Containers | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Doors | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Furniture | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Lod | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| MinRadius | 1.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Misc | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Statics | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Terrain | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Trees | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |

### Shaders.ShadowsExteriors.ScreenSpace

| Setting | Starts at | Here |
|---|---|---|
| BlurRadius | 1.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Enabled | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| RenderDistance | 180000 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Intensity | 0.315 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| NearFade | 400.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Sharp | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| FastPaths | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |

### Shaders.ShadowsExteriors.SSShadows

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| SampleCount | 1 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| SurfaceThickness | 0.02 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| BilinearThreshold | 0.02 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| ShadowContrast | 1.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Lamps | 2 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| LampFadeStart | 1400.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| LampFadeLength | 700.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |

### Shaders.ShadowsExteriors.ShadowMaps

| Setting | Starts at | Here |
|---|---|---|
| CascadeResolution | 1 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Mipmaps | false | Does nothing in Vegas Shaders 1.1.8 either |
| Anisotropy | 0 | Does nothing in Vegas Shaders 1.1.8 either |
| Distance | 6000 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CascadeLambda | 0.9 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| HandoverBlend | 70 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| PlayerInNear | 0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| PlayerInNearLog | false | A test or a log |
| CharacterShadowMap | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowMapResolution | 1024 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowMapFit | 0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowMapMargin | 24 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowMapBlend | 12 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowMapBias | 0.15 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowMapOthers | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowMapTarget | 0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowMapNpcDistance | 400.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowMapNpcs | 0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowMapNpcResolution | 1024 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CharacterShadowMapLog | false | A test or a log |
| CharacterShadowMapDebug | 0 | A test or a log |
| SmoothFilter | false | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| LimitFrequency | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CasterFadeMin | 0.25 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CasterCulling | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CasterMargin | 256.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| CasterDrop | 2048.0 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| SkipCoveredCasters | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| LodSkipLoaded | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |

### Shaders.ShadowsExteriors.Ortho

| Setting | Starts at | Here |
|---|---|---|
| Resolution | 2 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| Distance | 3000 | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| LimitFrequency | true | NVForever's own does it: Sun Shadows (its shadow maps, their size, reach, filter and fine shadows) |
| ProbeDump | 0 | Does nothing in Vegas Shaders 1.1.8 either |

### Shaders.ShadowsExteriors.TerrainShadows

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Terrain Shadows |
| MaxResolution | 1 | NVForever's own does it: Terrain Shadows (Terrain shadows) |
| Bias | 64.0 | NVForever's own does it: Terrain Shadows (Terrain shadows) |
| Softness | 1.0 | NVForever's own does it: Terrain Shadows (Terrain shadows) |
| Strength | 1.0 | In the O menu: Terrain Shadows |
| Darkness | 0.0 | NVForever's own does it: Terrain Shadows (Terrain shadows) |
| Contrast | 1.5 | In the O menu: Terrain Shadows |
| UseHeightMapFile | true | NVForever's own does it: Terrain Shadows (Terrain shadows) |
| DebugView | 0 | A test or a log |
| Deferred | true | NVForever's own does it: Terrain Shadows (Terrain shadows) |

### Shaders.CloudShadows.Main

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Cloud Shadows |
| Strength | 0.6 | In the O menu: Cloud Shadows |
| Density | 3.0 | In the O menu: Cloud Shadows |
| Height | 140000.0 | In the O menu: Cloud Shadows |
| TileSize | 400000.0 | In the O menu: Cloud Shadows |
| Speed | 1.0 | In the O menu: Cloud Shadows |
| DebugView | 0 | A test or a log |
| WaterShadows | false | In the O menu: Cloud Shadows |
| WaterDeepShare | 0.2 | In the O menu: Cloud Shadows |
| TargetFix | false | Of the old engine |
| HazardLog | 0 | A test or a log |
| FlickerWatch | 0 | A test or a log |
| FlickerThreshold | 0.06 | A test or a log |
| JitterFix | true | Of the old engine |
| SkipCascadeCheck | true | Of the old engine |
| OldSunModel | false | A test or a log |

### Shaders.SunFar.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Cloud Shadows (its switch) |

### Shaders.ShadowsExteriors.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Sun Shadows (its switch) |

### Shaders.ShadowsExteriors.Deferred

| Setting | Starts at | Here |
|---|---|---|
| DebugView | 0 | A test or a log |
| Shadows | true | Of the old engine |
| CanopyShadow | true | Of the old engine |
| ParallaxShadow | true | Of the old engine |
| LandCrackShadow | true | Of the old engine |
| MicroShadow | true | Of the old engine |
| AuthoredHighlight | true | Of the old engine |
| HighlightFade | true | Of the old engine |
| MatchSunDisc | false | Of the old engine |
| RealSunPath | 0 | In the O menu: Sun and Moon |
| SunNoonElevation | 45.0 | In the O menu: Sun and Moon |
| SunAzimuthOffset | 0.0 | In the O menu: Sun and Moon |
| SunSheen | 0.9 | NVForever's own does it: Physical lighting has its own twilight, moon glow and rough light |
| SunSheenRoughness | 0.78 | NVForever's own does it: Physical lighting has its own twilight, moon glow and rough light |
| SunColorFromLight | true | Of the old engine |
| PhysicalSun | true | In the O menu: Sun and Moon (its switch) |
| PhysicalSunArc | true | In the O menu: Sun and Moon |
| PhysicalSunStrength | 1.0 | In the O menu: Sun and Moon |
| PhysicalSunAmbientBalance | 0.6 | In the O menu: Sun and Moon |
| PhysicalSunWeatherCoupling | true | In the O menu: Sun and Moon |
| PhysicalTwilight | true | NVForever's own does it: Physical lighting has its own twilight, moon glow and rough light |
| PhysicalMoon | true | In the O menu: Sun and Moon |
| PhysicalMoonStrength | 1.0 | In the O menu: Sun and Moon |
| PhysicalMoonAmbientBalance | 0.75 | In the O menu: Sun and Moon |
| PhysicalMoonSkyGlow | 0.65 | NVForever's own does it: Physical lighting has its own twilight, moon glow and rough light |

### Shaders.ShadowsInteriors.Main

| Setting | Starts at | Here |
|---|---|---|
| UseCastShadowFlag | false | NVForever's own does it: Lamps (Light shadows) |
| Activators | true | NVForever's own does it: Lamps (Light shadows) |
| Actors | true | NVForever's own does it: Lamps (Light shadows) |
| AlphaEnabled | true | NVForever's own does it: Lamps (Light shadows) |
| Apparatus | true | NVForever's own does it: Lamps (Light shadows) |
| Books | true | NVForever's own does it: Lamps (Light shadows) |
| Containers | true | NVForever's own does it: Lamps (Light shadows) |
| Darkness | 0.65 | NVForever's own does it: Lamps (Light shadows) |
| Doors | true | NVForever's own does it: Lamps (Light shadows) |
| Furniture | true | NVForever's own does it: Lamps (Light shadows) |
| LightPoints | 24 | NVForever's own does it: Lamps (Light shadows) |
| ExteriorLightPoints | 12 | NVForever's own does it: Lamps (Light shadows) |
| LightRadiusMult | 1.5 | NVForever's own does it: Lamps (Light shadows) |
| MinRadius | 10.0 | NVForever's own does it: Lamps (Light shadows) |
| Misc | true | NVForever's own does it: Lamps (Light shadows) |
| NearFade | 0.0 | NVForever's own does it: Lamps (Light shadows) |
| EdgeFade | 0.0 | NVForever's own does it: Lamps (Light shadows) |
| MaskSkipFar | true | NVForever's own does it: Lamps (Light shadows) |
| ContactShadows | 0.0 | NVForever's own does it: Lamps (Light shadows) |
| ContactLength | 40.0 | NVForever's own does it: Lamps (Light shadows) |
| ContactThickness | 12.0 | NVForever's own does it: Lamps (Light shadows) |
| ContactDistance | 3000.0 | NVForever's own does it: Lamps (Light shadows) |
| LampReachMask | false | NVForever's own does it: Lamps (Light shadows) |
| ForwardReachMask | 2 | NVForever's own does it: Lamps (Light shadows) |
| PlayerInsideLamp | true | NVForever's own does it: Lamps (Light shadows) |
| RedrawActorsOnly | true | NVForever's own does it: Lamps (Light shadows) |
| CubeReleaseSeconds | 30.0 | NVForever's own does it: Lamps (Light shadows) |
| PlayerLampMargin | 16.0 | NVForever's own does it: Lamps (Light shadows) |
| Quality | 1 | Does nothing in Vegas Shaders 1.1.8 either |
| ShadowCubeMapSize | 512 | NVForever's own does it: Lamps (Light shadows) |
| Statics | true | NVForever's own does it: Lamps (Light shadows) |
| TorchesCastShadows | true | NVForever's own does it: Lamps (Light shadows) |
| SkinnedAlphaTest | true | NVForever's own does it: Lamps (Light shadows) |
| TwoSidedCasters | false | NVForever's own does it: Lamps (Light shadows) |
| DrawDistance | 4000 | NVForever's own does it: Lamps (Light shadows) |
| PlayerShadowThirdPerson | true | NVForever's own does it: Lamps (Light shadows) |
| PlayerShadowFirstPerson | false | NVForever's own does it: Lamps (Light shadows) |

### Shaders.ShadowsInteriors.Forward

| Setting | Starts at | Here |
|---|---|---|
| PoolLamps | 0 | NVForever's own does it: Lamps (Light shadows) |
| ShadowContrast | 0.0 | NVForever's own does it: Lamps (Light shadows) |
| PoolDrawsPerFrame | 2 | NVForever's own does it: Lamps (Light shadows) |
| ShadowHold | 2.0 | NVForever's own does it: Lamps (Light shadows) |
| SteadyLampShadows | true | NVForever's own does it: Lamps (Light shadows) |
| VisibleRanking | 1 | NVForever's own does it: Lamps (Light shadows) |
| Strength | 1.0 | In the O menu: Lamps |
| Softness | 0.4 | NVForever's own does it: Lamps (Light shadows) |
| Quality | 1 | NVForever's own does it: Lamps (Light shadows) |
| ContactHardening | false | NVForever's own does it: Lamps (Light shadows) |
| ContactHardeningStrength | 2.0 | NVForever's own does it: Lamps (Light shadows) |
| ContactHardeningMinSoftness | 0.2 | NVForever's own does it: Lamps (Light shadows) |
| LampSize | 0.0 | NVForever's own does it: Lamps (Light shadows) |
| MaxSoftness | 8.0 | NVForever's own does it: Lamps (Light shadows) |
| InvisibleLightShadowStrength | 1.0 | NVForever's own does it: Lamps (Light shadows) |
| SkipOwnFixture | true | NVForever's own does it: Lamps (Light shadows) |
| OwnFixtureDistance | 32.0 | NVForever's own does it: Lamps (Light shadows) |
| LampGlassShadows | true | NVForever's own does it: Lamps (Light shadows) |
| OwnGlassDistance | 24.0 | NVForever's own does it: Lamps (Light shadows) |
| LampModelShadows | true | NVForever's own does it: Lamps (Light shadows) |
| LampModelDistance | 160.0 | NVForever's own does it: Lamps (Light shadows) |
| LampModelOwnDistance | 24.0 | NVForever's own does it: Lamps (Light shadows) |
| NoShadowLampModels | lantern,lamplightlamp | NVForever's own does it: Lamps (Light shadows) |
| InvisibleShadowFromLamp | 0.0 | NVForever's own does it: Lamps (Light shadows) |
| InvisibleLightSize | 0.0 | NVForever's own does it: Lamps (Light shadows) |
| FixtureDistance | 48.0 | NVForever's own does it: Lamps (Light shadows) |
| Bias | 0.018 | NVForever's own does it: Lamps (Light shadows) |
| NormalOffset | 0.0 | NVForever's own does it: Lamps (Light shadows) |
| AutoNormalOffset | true | NVForever's own does it: Lamps (Light shadows) |
| FirstPerson | true | NVForever's own does it: Lamps (Light shadows) |
| KeepDarkening | true | NVForever's own does it: Lamps (Light shadows) |
| DarkeningBlur | false | NVForever's own does it: Lamps (Light shadows) |
| MaskHalfRes | false | NVForever's own does it: Lamps (Light shadows) |
| SmoothEdges | true | NVForever's own does it: Lamps (Light shadows) |
| EvenTaps | true | NVForever's own does it: Lamps (Light shadows) |
| MagnifiedSoftness | 2.0 | NVForever's own does it: Lamps (Light shadows) |
| TexelFilter | false | NVForever's own does it: Lamps (Light shadows) |
| LampSwitchMargin | 0.2 | NVForever's own does it: Lamps (Light shadows) |
| ShadowClusterEnabled | false | NVForever's own does it: Lamps (Light shadows) |
| ShadowClusterDistance | 128.0 | NVForever's own does it: Lamps (Light shadows) |
| ShadowClusterInvisibleOnly | false | NVForever's own does it: Lamps (Light shadows) |
| ShadowClusterMinLights | 0 | NVForever's own does it: Lamps (Light shadows) |
| FadeIn | 0.25 | NVForever's own does it: Lamps (Light shadows) |
| FadeOut | 0.25 | NVForever's own does it: Lamps (Light shadows) |
| LampRanking | 1 | NVForever's own does it: Lamps (Light shadows) |
| KeepLampsInView | true | NVForever's own does it: Lamps (Light shadows) |
| CameraIndependent | true | NVForever's own does it: Lamps (Light shadows) |
| FillLightRadius | 1000 | NVForever's own does it: Lamps (Light shadows) |
| FillLightShadowStrength | 0.5 | NVForever's own does it: Lamps (Light shadows) |
| LogLamps | false | A test or a log |
| ScopeFix | true | NVForever's own does it: Lamps (Light shadows) |
| DebugView | 0 | A test or a log |

### Shaders.ShadowsInteriors.Atlas

| Setting | Starts at | Here |
|---|---|---|
| Size | 8192 | NVForever's own does it: Lamps (Light shadows) |
| TraceSlot | 0 | A test or a log |
| TableLamps | false | NVForever's own does it: Lamps (Light shadows) |
| TableLampsLive | true | A test or a log |
| TableLampsParity | false | A test or a log |
| NearTiles | 8 | NVForever's own does it: Lamps (Light shadows) |
| NearCubeSize | 0 | NVForever's own does it: Lamps (Light shadows) |
| TruePCF | true | NVForever's own does it: Lamps (Light shadows) |
| WorldStartConvert | false | A test or a log |
| Dump | 0 | A test or a log |

### Shaders.ShadowsInteriors.Deferred

| Setting | Starts at | Here |
|---|---|---|
| Live | true | NVForever's own does it: Lamps (Light shadows) |
| DebugView | 0 | A test or a log |
| PrecisionBias | 4.0 | NVForever's own does it: Lamps (Light shadows) |
| Shadows | true | NVForever's own does it: Lamps (Light shadows) |
| StableOrder | true | NVForever's own does it: Lamps (Light shadows) |
| JitterExact | true | NVForever's own does it: Lamps (Light shadows) |
| LandLampModel | true | NVForever's own does it: Lamps (Light shadows) |
| ReplaceScreenShadows | true | NVForever's own does it: Lamps (Light shadows) |
| PhysicalLights | true | NVForever's own does it: Lamps (Light shadows) |
| PhysicalLightsFalloff | true | NVForever's own does it: Lamps (Light shadows) |
| PhysicalLightsAmbientBalance | 0.72 | In the O menu: Lamps |
| PhysicalLightsConeShaping | 0.75 | In the O menu: Lamps |
| PhysicalLightsFillSpecSuppress | 0.85 | In the O menu: Lamps |
| PhysicalLightsFireBlackbody | 0.65 | In the O menu: Lamps |

### Shaders.ShadowsInteriors.Capsules

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| Capsules | true | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| DropActors | true | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| Contact | true | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| MaxActors | 8 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| MaxDistance | 2000.0 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| PlayerFirstPerson | false | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| RadiusScale | 1.0 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| Strength | 1.0 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| SelfMargin | 2.0 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| LampSize | 6.0 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| InvisibleLightSize | 32.0 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| ContactLength | 20.0 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| ContactSteps | 12 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| ContactThickness | 6.0 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| ContactStrength | 1.0 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| ContactBias | 0.002 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| ContactJitter | false | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| StartOffset | 0.5 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| StartOffsetPerUnit | 0.002 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |
| RankBy | 0 | Not here: people cast real lamp shadows here (Light shadows); capsules stood in for them |

### Shaders.ShadowsInteriors.RT

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Ray Tracing |
| Live | true | Ray tracing: not here yet, or of the old helper program |
| SameFrame | true | Ray tracing: not here yet, or of the old helper program |
| FollowRenderScale | false | Ray tracing: not here yet, or of the old helper program |
| MaxLamps | 63 | In the O menu: Ray Tracing |
| LampsPerPixel | 2 | In the O menu: Ray Tracing |
| ManyLights | false | In the O menu: Ray Tracing |
| ManyLightsMax | 254 | Ray tracing: not here yet, or of the old helper program |
| ManyLightsRays | 1 | Ray tracing: not here yet, or of the old helper program |
| ManyLightsSpatial | 1 | Ray tracing: not here yet, or of the old helper program |
| ManyLightsHistory | 16 | In the O menu: Ray Tracing |
| MovingCasterHistory | 2 | Ray tracing: not here yet, or of the old helper program |
| ManyLightsRestStride | 2 | Ray tracing: not here yet, or of the old helper program |
| ManyLightsOneRay | true | Ray tracing: not here yet, or of the old helper program |
| ManyLightsSampleFix | true | Ray tracing: not here yet, or of the old helper program |
| Rays | 1 | Ray tracing: not here yet, or of the old helper program |
| LampRadius | 1.0 | In the O menu: Ray Tracing |
| InvisibleLightRadius | 24.0 | In the O menu: Ray Tracing |
| ShadowDenoiser | true | In the O menu: Ray Tracing |
| DenoiseLamps | 4 | Ray tracing: not here yet, or of the old helper program |
| PhysicalLampSize | true | In the O menu: Ray Tracing |
| PhysicalLampScale | 1.0 | In the O menu: Ray Tracing |
| PhysicalLampMin | 2.0 | In the O menu: Ray Tracing |
| PhysicalLampMax | 24.0 | In the O menu: Ray Tracing |
| DenoiserHistory | 32.0 | In the O menu: Ray Tracing |
| DenoiserMaxRadius | 32.0 | In the O menu: Ray Tracing |
| DenoiserStabilize | 4.0 | Ray tracing: not here yet, or of the old helper program |
| DenoiserDebugView | 0 | A test or a log |
| DenoiserCore | 0 | Ray tracing: not here yet, or of the old helper program |
| Jitter | -1 | Ray tracing: not here yet, or of the old helper program |
| StartOffset | 0.5 | In the O menu: Ray Tracing |
| LampStop | 12.0 | In the O menu: Ray Tracing |
| SkipLampModels | true | In the O menu: Ray Tracing |
| SkipLampGlass | true | Ray tracing: not here yet, or of the old helper program |
| ActorsFromCubeMaps | true | Ray tracing: not here yet, or of the old helper program |
| DepthTolerance | 0.02 | In the O menu: Ray Tracing |
| DebugView | 0 | A test or a log |
| SkipTracedCubes | true | Ray tracing: not here yet, or of the old helper program |
| Interleave | 1 | Ray tracing: not here yet, or of the old helper program |
| Denoise | false | Ray tracing: not here yet, or of the old helper program |
| Exteriors | false | In the O menu: Ray Tracing |
| RankBy | 0 | Ray tracing: not here yet, or of the old helper program |
| StartOffsetPerUnit | 0.002 | In the O menu: Ray Tracing |
| ContactShadows | 1.0 | In the O menu: Ray Tracing |
| ContactLength | 24.0 | In the O menu: Ray Tracing |
| ExteriorForward | false | Ray tracing: not here yet, or of the old helper program |
| ExteriorManyLights | true | Ray tracing: not here yet, or of the old helper program |
| AlphaTest | true | Ray tracing: not here yet, or of the old helper program |
| ExteriorLampStop | 40.0 | In the O menu: Ray Tracing |
| ExteriorDebug | 0 | A test or a log |
| Flashlight | false | In the O menu: Ray Tracing |
| FlashlightStop | 40.0 | Ray tracing: not here yet, or of the old helper program |
| DenoiseHistory | 16.0 | Ray tracing: not here yet, or of the old helper program |
| Filter | -1 | Ray tracing: not here yet, or of the old helper program |
| FilterStep | 2 | Ray tracing: not here yet, or of the old helper program |
| FilterDepthSigma | 1.0 | Ray tracing: not here yet, or of the old helper program |
| FilterNormalPower | 32.0 | Ray tracing: not here yet, or of the old helper program |
| OneSided | false | Ray tracing: not here yet, or of the old helper program |
| DebugLamp | 0 | Ray tracing: not here yet, or of the old helper program |
| PhysicalLampSizeAll | false | Ray tracing: not here yet, or of the old helper program |
| PhysicalLampUnknown | 0.0 | In the O menu: Ray Tracing |
| PhysicalLampPerReach | 0.0 | In the O menu: Ray Tracing |
| DenoiseLampsByCoverage | false | Ray tracing: not here yet, or of the old helper program |
| FillLightShadowStrength | -1.0 | Ray tracing: not here yet, or of the old helper program |

### Shaders.ShadowsInteriors.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Lamps (its switch) |

### Shaders.BounceLight.Main

| Setting | Starts at | Here |
|---|---|---|
| Strength | 1.5 | In the O menu: Bounce Light |
| Radius | 150.0 | In the O menu: Bounce Light |
| DrawDistance | 6000.0 | In the O menu: Bounce Light |
| BlurRadius | 1.5 | In the O menu: Bounce Light |
| QuarterResolution | true | Of the old engine |
| OffScreenLight | 1.0 | In the O menu: Bounce Light |
| MultiBounce | 1.0 | In the O menu: Bounce Light |
| Temporal | true | In the O menu: Bounce Light |
| HalfSamples | false | In the O menu: Bounce Light |
| TemporalJitterFix | true | Of the old engine |
| HardEdges | true | In the O menu: Bounce Light |

### Shaders.BounceLight.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Bounce Light |

### Shaders.ContactHardening.Main

| Setting | Starts at | Here |
|---|---|---|
| AtNight | false | NVForever's own does it: Sun Shadows (Shadow filter) |
| SunSize | 1.0 | NVForever's own does it: Sun Shadows (Shadow filter) |
| MaxSoftness | 4.0 | NVForever's own does it: Sun Shadows (Shadow filter) |
| Smooth | true | NVForever's own does it: Sun Shadows (Shadow filter) |

### Shaders.ContactHardening.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | NVForever's own does it: Sun Shadows (Shadow filter) |

### Shaders.HDR.Main

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | Does nothing in Vegas Shaders 1.1.8 either |
| Mode | 1 | NVForever's own does it: Edges and Upscaling (HDR output) |
| PaperWhiteNits | 200 | NVForever's own does it: Edges and Upscaling (HDR output) |
| PeakNits | 0 | NVForever's own does it: Edges and Upscaling (HDR output) |
| HighlightStrength | 1.0 | NVForever's own does it: Edges and Upscaling (HDR output) |
| HighlightKnee | 0.5 | NVForever's own does it: Edges and Upscaling (HDR output) |
| HudThreshold | 1.5 | NVForever's own does it: Edges and Upscaling (HDR output) |
| Gamma22 | true | NVForever's own does it: Edges and Upscaling (HDR output) |
| IgnoreDisplayCheck | false | NVForever's own does it: Edges and Upscaling (HDR output) |
| ShowHudMask | false | A test or a log |
| CaptureFrame | 0 | A test or a log |

### Shaders.Sharpening.Main

| Setting | Starts at | Here |
|---|---|---|
| Clamp | 0.1 | Does nothing in Vegas Shaders 1.1.8 either |
| Offset | 2.0 | In the O menu: Sharpening |
| Strength | 0.75 | In the O menu: Sharpening |
| CAS | false | In the O menu: Sharpening |

### Shaders.Sharpening.Interiors

| Setting | Starts at | Here |
|---|---|---|
| Clamp | 0.1 | Does nothing in Vegas Shaders 1.1.8 either |
| Offset | 2.0 | In the O menu: Sharpening |
| Strength | 0.75 | In the O menu: Sharpening |

### Shaders.Sharpening.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Sharpening |

### Shaders.HeatHaze.Main

| Setting | Starts at | Here |
|---|---|---|
| Strength | 2.5 | In the O menu: Heat Haze |
| StartDistance | 1500.0 | In the O menu: Heat Haze |
| FullDistance | 12000.0 | In the O menu: Heat Haze |
| HorizonBand | 0.25 | In the O menu: Heat Haze |
| NoiseScale | 40.0 | In the O menu: Heat Haze |
| Speed | 0.6 | In the O menu: Heat Haze |
| PeakHour | 14.5 | In the O menu: Heat Haze |
| CloudyScale | 0.35 | In the O menu: Heat Haze |

### Shaders.HeatHaze.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Heat Haze |

### Shaders.Sandstorm.Main

| Setting | Starts at | Here |
|---|---|---|
| Keyword | sandstorm,duststorm | In the O menu: Sandstorm |
| Visibility | 2200.0 | In the O menu: Sandstorm |
| HeightFalloff | 2500.0 | In the O menu: Sandstorm |
| Billowing | 0.7 | In the O menu: Sandstorm |
| NoiseScale | 900.0 | In the O menu: Sandstorm |
| WindSpeed | 2000.0 | In the O menu: Sandstorm |
| MinWindSpeed | 700.0 | In the O menu: Sandstorm |
| StreakStrength | 1.0 | In the O menu: Sandstorm |
| DustColorR | 0.86 | In the O menu: Sandstorm |
| DustColorG | 0.68 | In the O menu: Sandstorm |
| DustColorB | 0.48 | In the O menu: Sandstorm |
| SunScattering | 1.5 | In the O menu: Sandstorm |
| Brightness | 1.0 | In the O menu: Sandstorm |
| FadeSpeed | 0.25 | In the O menu: Sandstorm |
| GrassWind | 3.0 | In the O menu: Sandstorm |
| TreeWind | 2.5 | In the O menu: Sandstorm |
| LightScattering | 1.0 | In the O menu: Sandstorm |
| EmissiveThreshold | 3.0 | In the O menu: Sandstorm |
| EmissiveDistance | 400.0 | In the O menu: Sandstorm |
| ThroughBlended | 1 | Of the old engine |
| CharactersKeepDepth | 1 | Of the old engine |
| ForceStorm | 0 | In the O menu: Sandstorm |
| Steps | 12 | In the O menu: Sandstorm |
| Octaves | 3 | In the O menu: Sandstorm |
| SoftEdges | 1 | Of the old engine |
| FineShelter | 1 | Of the old engine |
| FastPath | 1 | Of the old engine |
| FixedTime | -1.0 | A test or a log |

### Shaders.Sandstorm.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Sandstorm (its switch) |

### Shaders.VolumetricLight.Main

| Setting | Starts at | Here |
|---|---|---|
| Strength | 0.3 | In the O menu: Volumetric Light |
| Darken | 0.4 | In the O menu: Volumetric Light |
| Density | 0.000963391 | In the O menu: Volumetric Light |
| MaxDistance | 5000.0 | In the O menu: Volumetric Light |
| Steps | 16 | In the O menu: Volumetric Light |
| Temporal | 0.9 | In the O menu: Volumetric Light |
| TemporalJitterFix | true | Of the old engine |
| BlurRadius | 4.0 | In the O menu: Volumetric Light |
| Anisotropy | 0.5 | In the O menu: Volumetric Light |
| RainStrength | 0.5 | In the O menu: Volumetric Light |
| Froxels | true | Of the old engine |

### Shaders.VolumetricLight.Night

| Setting | Starts at | Here |
|---|---|---|
| Strength | 0.09 | In the O menu: Volumetric Light |
| Darken | 0.12 | In the O menu: Volumetric Light |
| Density | 0.02 | In the O menu: Volumetric Light |
| MaxDistance | 5000.0 | In the O menu: Volumetric Light |
| Anisotropy | 0.5 | In the O menu: Volumetric Light |

### Shaders.VolumetricLight.RT

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Ray Tracing |
| RaysPerCell | 2 | In the O menu: Ray Tracing |
| Temporal | 0.9 | In the O menu: Ray Tracing |
| TemporalMoving | 0.7 | In the O menu: Ray Tracing |
| Range | 8000.0 | In the O menu: Ray Tracing |
| FadeLength | 1000.0 | In the O menu: Ray Tracing |
| RayLength | 20000.0 | In the O menu: Ray Tracing |
| DebugView | 0 | A test or a log |
| Expanded | true | In the O menu: Ray Tracing |
| ExpandedDistance | 8000.0 | In the O menu: Volumetric Light |
| ExpandedDensity | 0.015 | In the O menu: Volumetric Light |
| ExpandedHeight | 1500.0 | In the O menu: Volumetric Light |
| ExpandedSunGlow | 0.3 | In the O menu: Volumetric Light |
| ExpandedGlowSharpness | 0.85 | In the O menu: Volumetric Light |
| ExpandedClouds | true | In the O menu: Volumetric Light |

### Shaders.VolumetricLight.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Volumetric Light |

### Shaders.DustMotes.Main

| Setting | Starts at | Here |
|---|---|---|
| Density | 0.5 | In the O menu: Dust Motes |
| Size | 0.15 | In the O menu: Dust Motes |
| Brightness | 1.0 | In the O menu: Dust Motes |
| MaxDistance | 250.0 | In the O menu: Dust Motes |
| Drift | 1.0 | In the O menu: Dust Motes |
| Glint | 0.45 | In the O menu: Dust Motes |
| SunShare | 0.0 | In the O menu: Dust Motes |
| Interiors | true | In the O menu: Dust Motes |
| Exteriors | true | In the O menu: Dust Motes |
| DebugView | 0 | A test or a log |

### Shaders.DustMotes.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Dust Motes (its switch) |

### Shaders.LocalExposure.Main

| Setting | Starts at | Here |
|---|---|---|
| Shadows | 0.4 | In the O menu: Local Exposure |
| Highlights | 0.3 | In the O menu: Local Exposure |
| EdgeGuard | 1.0 | In the O menu: Local Exposure |
| Blur | 4.0 | In the O menu: Local Exposure |
| Interiors | true | In the O menu: Local Exposure |
| Exteriors | true | In the O menu: Local Exposure |
| DebugView | 0 | A test or a log |

### Shaders.LocalExposure.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Local Exposure (its switch) |

### Shaders.Reflections.Main

| Setting | Starts at | Here |
|---|---|---|
| GroundSheen | 0.0 | In the O menu: Reflections |
| RainWetness | 1.0 | In the O menu: Reflections |
| InteriorFloors | 0.0 | In the O menu: Reflections |
| Mirror | 0.0 | In the O menu: Reflections |
| MirrorSmoothOnly | false | In the O menu: Reflections |
| KeepFlashlight | true | Of the old engine |
| MirrorLampHighlight | 0.0 | In the O menu: Reflections |
| Roughness | 0.4 | In the O menu: Reflections |
| WetRoughness | 0.08 | In the O menu: Reflections |
| ForwardWetFilm | false | Of the old engine |
| DampTrace | true | Of the old engine |
| WetWalls | 1.0 | In the O menu: Reflections |
| BumpStrength | 1.0 | In the O menu: Reflections |
| ProbeStrength | 1.0 | In the O menu: Reflections |
| TraceAllSurfaces | true | In the O menu: Reflections |
| MaxDistance | 4000.0 | In the O menu: Reflections |
| Steps | 24 | In the O menu: Reflections |
| Thickness | 1.0 | In the O menu: Reflections |
| Temporal | 0.85 | In the O menu: Reflections |
| TemporalJitterFix | true | Of the old engine |
| BlurRadius | 8.0 | In the O menu: Reflections |
| DrawDistance | 8000.0 | In the O menu: Reflections |
| SkyFallback | true | In the O menu: Reflections |
| CubeMap | true | In the O menu: Reflections |
| CubeMode | 2 | NVForever's own does it: Reflections (Reflections of the scene): its own live cube, 128 pixels a side |
| CubeResolution | 128 | NVForever's own does it: Reflections (Reflections of the scene): its own live cube, 128 pixels a side |
| CubeDistance | 4096.0 | NVForever's own does it: Reflections (Reflections of the scene): its own live cube, 128 pixels a side |
| CubeFaceInterval | 2 | NVForever's own does it: Reflections (Reflections of the scene): its own live cube, 128 pixels a side |
| CubeMoveThreshold | 96.0 | In the O menu: Reflections |
| CubeRefreshSeconds | 10.0 | In the O menu: Reflections |
| CubeLean | true | NVForever's own does it: Reflections (Reflections of the scene): its own live cube, 128 pixels a side |
| CubeCapture | 0.25 | NVForever's own does it: Reflections (Reflections of the scene): its own live cube, 128 pixels a side |
| CubeFade | 0.001 | NVForever's own does it: Reflections (Reflections of the scene): its own live cube, 128 pixels a side |
| CubeStrength | 1.5 | In the O menu: Reflections |
| WorldCubeDump | 0 | A test or a log |
| GridFallback | true | In the O menu: Reflections |
| GridBrightness | 1.0 | In the O menu: Reflections |
| DebugView | 0 | A test or a log |
| MaterialAware | 1 | In the O menu: Reflections |
| MaterialReflect | 1.0 | In the O menu: Reflections |
| MaterialRoughnessScale | 1.0 | In the O menu: Reflections |
| ReflectAdd | 0.0 | In the O menu: Reflections |
| SpecularOcclusion | 1.0 | In the O menu: Reflections |
| SpecularOcclusionLevel | 0.5 | In the O menu: Reflections |
| RoughnessOverrides | nv_ultralux_centert… | In the O menu: Reflections |
| MaterialMaxRoughness | 0.5 | In the O menu: Reflections |
| CloudSky | true | Of the old engine |
| MaterialBufferRoughness | false | Of the old engine |
| GlassReflect | 1.0 | In the O menu: Reflections |
| GlassRoughness | 0.03 | In the O menu: Reflections |
| WaterReflect | true | NVForever's own does it: Water (Water reflections) |
| WaterSkipPlanar | true | NVForever's own does it: Water (Water reflections) |
| ReplaceForward | true | Of the old engine |

### Shaders.Reflections.RT

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Ray Tracing |
| RaysOnly | true | In the O menu: Ray Tracing |
| MetalBounce | 0.5 | In the O menu: Ray Tracing |
| MaxRoughness | 0.5 | In the O menu: Ray Tracing |
| Distance | 6000.0 | In the O menu: Ray Tracing |
| ScreenTolerance | 0.02 | In the O menu: Ray Tracing |
| EstimateBrightness | 1.0 | In the O menu: Ray Tracing |
| SunShadows | true | In the O menu: Ray Tracing |
| AlphaSolid | false | Ray tracing: not here yet, or of the old helper program |
| HitLamps | true | In the O menu: Ray Tracing |
| HitFlashlight | true | In the O menu: Ray Tracing |
| VisibleNormals | true | In the O menu: Ray Tracing |
| Weapon | 0.65 | In the O menu: Reflections |
| WeaponMetal | 1.0 | In the O menu: Reflections |
| WeaponRoughness | 0.28 | In the O menu: Reflections |
| WeaponHands | false | In the O menu: Reflections |
| RayReuse | false | In the O menu: Ray Tracing |
| Water | false | Ray tracing: not here yet, or of the old helper program |
| SkyPanorama | true | In the O menu: Ray Tracing |
| WaterSkipPlanar | false | Ray tracing: not here yet, or of the old helper program |
| WaterPlanarRefresh | 8 | Ray tracing: not here yet, or of the old helper program |
| WaterRoughness | 0.02 | Ray tracing: not here yet, or of the old helper program |
| ReuseRoughness | 0.2 | In the O menu: Ray Tracing |
| HitAmbientGrid | true | In the O menu: Ray Tracing |
| HitTextures | true | In the O menu: Ray Tracing |
| ShadeOffscreen | true | In the O menu: Ray Tracing |
| GlowBrightness | 3.0 | In the O menu: Ray Tracing |
| ContactSharpness | 0.3 | In the O menu: Ray Tracing |
| ContactSpread | 0.5 | In the O menu: Ray Tracing |
| RoughShare | 0.3 | In the O menu: Ray Tracing |
| RoughReach | 0.35 | In the O menu: Ray Tracing |
| Denoiser | true | In the O menu: Ray Tracing |
| DenoiserCore | 0 | Ray tracing: not here yet, or of the old helper program |
| DenoiserHistory | 32.0 | In the O menu: Ray Tracing |
| DenoiserMirrorHistory | 4.0 | In the O menu: Ray Tracing |
| DenoiserBlur | 10.0 | In the O menu: Ray Tracing |
| DenoiserAntiLag | 2.5 | In the O menu: Ray Tracing |
| MirrorJitter | 1 | In the O menu: Ray Tracing |
| MirrorJitterHistory | 8.0 | In the O menu: Ray Tracing |
| RideMainExchange | true | Ray tracing: not here yet, or of the old helper program |
| FollowRenderScale | true | Ray tracing: not here yet, or of the old helper program |
| DenoiserDebugView | 0 | A test or a log |
| SplitTest | false | A test or a log |
| DebugView | 0 | A test or a log |

### Shaders.Reflections.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Reflections |

### Shaders.SkyDither.Main

| Setting | Starts at | Here |
|---|---|---|
| Strength | 1.0 | In the O menu: Sky Dither |
| AtToneMap | true | In the O menu: Sky Dither |
| SkyOnly | true | In the O menu: Sky Dither |
| Pattern | 0 | In the O menu: Sky Dither |

### Shaders.SkyDither.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Sky Dither |

### Shaders.VolumetricClouds.Main

| Setting | Starts at | Here |
|---|---|---|
| CloudBase | 1500.0 | In the O menu: Volumetric Clouds |
| Thickness | 1800.0 | In the O menu: Volumetric Clouds |
| CoveragePleasant | 0.4 | In the O menu: Volumetric Clouds |
| CoverageCloudy | 0.7 | In the O menu: Volumetric Clouds |
| CoverageRainy | 0.95 | In the O menu: Volumetric Clouds |
| CoverageSnow | 0.9 | In the O menu: Volumetric Clouds |
| Density | 1.0 | In the O menu: Volumetric Clouds |
| ShapeSize | 9000.0 | In the O menu: Volumetric Clouds |
| DetailSize | 500.0 | In the O menu: Volumetric Clouds |
| Erosion | 0.5 | In the O menu: Volumetric Clouds |
| EdgeSharpness | 2.0 | In the O menu: Volumetric Clouds |
| ShapeSmoothing | 0.0 | In the O menu: Volumetric Clouds |
| Turbulence | 1.0 | In the O menu: Volumetric Clouds |
| DetailSmoothness | 0.5 | In the O menu: Volumetric Clouds |
| HalfResolution | false | In the O menu: Volumetric Clouds |
| Resolution | 0 | In the O menu: Volumetric Clouds |
| WeatherSize | 30000.0 | In the O menu: Volumetric Clouds |
| SunStrength | 1.4 | In the O menu: Volumetric Clouds |
| AmbientStrength | 0.7 | In the O menu: Volumetric Clouds |
| ForwardScattering | 0.6 | In the O menu: Volumetric Clouds |
| Steps | 48 | In the O menu: Volumetric Clouds |
| FineDetail | 0.0 | In the O menu: Volumetric Clouds |
| FineDetailSize | 140.0 | In the O menu: Volumetric Clouds |
| CumulusShape | 1.0 | In the O menu: Volumetric Clouds |
| Towering | 0.0 | In the O menu: Volumetric Clouds |
| TowerHeight | 5.0 | In the O menu: Volumetric Clouds |
| TowerAnvil | 1.0 | In the O menu: Volumetric Clouds |
| Sharpness | 0.5 | In the O menu: Volumetric Clouds |
| FromWeatherTextures | 1.0 | In the O menu: Volumetric Clouds |
| FixedMarchExit | false | Of the old engine |
| WeatherTint | 0.5 | In the O menu: Volumetric Clouds |
| MaxDistance | 80000.0 | In the O menu: Volumetric Clouds |
| HazeDistance | 30000.0 | In the O menu: Volumetric Clouds |
| WindSpeed | 1.0 | In the O menu: Volumetric Clouds |
| Evolution | 8.0 | In the O menu: Volumetric Clouds |
| History | 0.8 | In the O menu: Volumetric Clouds |
| Stable | false | In the O menu: Volumetric Clouds |
| JitterWrap | false | Of the old engine |
| Brightness | 1.0 | In the O menu: Volumetric Clouds |
| HideGameClouds | true | In the O menu: Volumetric Clouds |
| GameTime | true | In the O menu: Volumetric Clouds |
| Shadows | 0.6 | In the O menu: Volumetric Clouds |
| ShadowRange | 30000.0 | In the O menu: Volumetric Clouds |
| ShadowResolution | 256 | In the O menu: Volumetric Clouds |
| ShadowPrefilter | false | In the O menu: Volumetric Clouds |
| ShadowSoftness | 1.5 | In the O menu: Volumetric Clouds |
| PhysicalShadows | false | In the O menu: Volumetric Clouds |
| PlantShadows | true | Of the old engine |
| ForwardShadows | false | Of the old engine |
| PhysicalMoonlight | false | In the O menu: Volumetric Clouds |
| PhysicalSkyLight | false | In the O menu: Volumetric Clouds |
| WaterReflections | 1.0 | In the O menu: Volumetric Clouds |
| ShadowDebug | false | A test or a log |
| ReflectionDebug | 0 | A test or a log |

### Shaders.VolumetricClouds.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Volumetric Clouds |

### Shaders.Bodycam.Main

| Setting | Starts at | Here |
|---|---|---|
| FreeViewRestore | true | Of the old engine |
| Fisheye | 0.45 | In the O menu: Body Camera |
| FitEdges | 0.9 | In the O menu: Body Camera |
| Border | 0.95 | In the O menu: Body Camera |
| BorderShape | 0.75 | In the O menu: Body Camera |
| Fringe | 3.1 | In the O menu: Body Camera |
| ColourSplit | 0.0 | In the O menu: Body Camera |
| EdgeBlur | 1.6 | In the O menu: Body Camera |
| LensBlur | 0.5 | In the O menu: Body Camera |
| NearBlur | 0.75 | In the O menu: Body Camera |
| NearDistance | 110.0 | In the O menu: Body Camera |
| Vignette | 0.75 | In the O menu: Body Camera |
| VeilingGlare | 0.65 | In the O menu: Body Camera |
| Sharpen | 0.5 | In the O menu: Body Camera |
| Exposure | 0.75 | In the O menu: Body Camera |
| Contrast | 1.25 | In the O menu: Body Camera |
| Saturation | 0.7 | In the O menu: Body Camera |
| Lift | 0.2 | In the O menu: Body Camera |
| Cool | 1.0 | In the O menu: Body Camera |
| Glow | 0.8 | In the O menu: Body Camera |
| Grain | 2.0 | In the O menu: Body Camera |
| ColumnNoise | 0.6 | In the O menu: Body Camera |
| Blocks | 0.2 | In the O menu: Body Camera |
| ChromaSubsample | 0.75 | In the O menu: Body Camera |
| MosquitoNoise | 0.45 | In the O menu: Body Camera |
| PFrameTrails | 0.35 | In the O menu: Body Camera |
| MotionBlur | 0.5 | In the O menu: Body Camera |
| LensDirt | 0.4 | In the O menu: Body Camera |
| Tint | 0.55 | In the O menu: Body Camera |
| Text | 0.0 | In the O menu: Body Camera |
| TextSize | 4.0 | In the O menu: Body Camera |
| OsdStyle | 1 | In the O menu: Body Camera |
| MinimalHud | false | In the O menu: Body Camera |
| MinimalHudOpacity | 0.22 | Of the old engine |
| MinimalHudAutoFade | true | In the O menu: Body Camera |
| VideoFps | 30 | In the O menu: Body Camera |
| AutoExposure | 0.8 | In the O menu: Body Camera |
| ExposureSpeed | 1.5 | In the O menu: Body Camera |
| Breakup | 0.1 | In the O menu: Body Camera |
| RollingShutter | 0.1 | In the O menu: Body Camera |
| Bounce | 1.0 | In the O menu: Body Camera |
| Breathing | 0.65 | In the O menu: Body Camera |
| CameraInertia | 0.75 | In the O menu: Body Camera |
| GunJolt | 1.0 | In the O menu: Body Camera |
| Overload | 1.0 | In the O menu: Body Camera |
| LowLight | 0.0 | In the O menu: Body Camera |
| LightSmear | 0.3 | In the O menu: Body Camera |
| Hiccups | 0.3 | In the O menu: Body Camera |
| Autofocus | 0.8 | In the O menu: Body Camera |
| WideView | 0.0 | In the O menu: Body Camera |
| Mic | 0.0 | In the O menu: Body Camera |
| MicTone | 0.7 | In the O menu: Body Camera |
| MicCompression | 0.7 | In the O menu: Body Camera |
| MicGain | 6.0 | In the O menu: Body Camera |
| MicBits | 10 | In the O menu: Body Camera |
| MicSampleRate | 16000 | In the O menu: Body Camera |
| MicHiss | 0.3 | In the O menu: Body Camera |

### Shaders.Bodycam.Night

| Setting | Starts at | Here |
|---|---|---|
| Fisheye | 0.45 | In the O menu: Body Camera |
| FitEdges | 0.9 | In the O menu: Body Camera |
| Border | 0.95 | In the O menu: Body Camera |
| BorderShape | 0.75 | In the O menu: Body Camera |
| Fringe | 3.1 | In the O menu: Body Camera |
| ColourSplit | 0.0 | In the O menu: Body Camera |
| EdgeBlur | 1.6 | In the O menu: Body Camera |
| LensBlur | 0.5 | In the O menu: Body Camera |
| NearBlur | 0.75 | In the O menu: Body Camera |
| NearDistance | 110.0 | In the O menu: Body Camera |
| Vignette | 0.75 | In the O menu: Body Camera |
| VeilingGlare | 0.35 | In the O menu: Body Camera |
| Sharpen | 0.5 | In the O menu: Body Camera |
| Exposure | 0.7 | In the O menu: Body Camera |
| Contrast | 1.1 | In the O menu: Body Camera |
| Saturation | 0.8 | In the O menu: Body Camera |
| Lift | 0.4 | In the O menu: Body Camera |
| Cool | 0.4 | In the O menu: Body Camera |
| Glow | 0.8 | In the O menu: Body Camera |
| Grain | 2.0 | In the O menu: Body Camera |
| ColumnNoise | 1.0 | In the O menu: Body Camera |
| Blocks | 0.3 | In the O menu: Body Camera |
| ChromaSubsample | 0.75 | In the O menu: Body Camera |
| MosquitoNoise | 0.45 | In the O menu: Body Camera |
| PFrameTrails | 0.45 | In the O menu: Body Camera |
| MotionBlur | 0.5 | In the O menu: Body Camera |
| LensDirt | 0.4 | In the O menu: Body Camera |
| Tint | 0.55 | In the O menu: Body Camera |
| Text | 0.0 | In the O menu: Body Camera |
| VideoFps | 30 | In the O menu: Body Camera |
| AutoExposure | 0.8 | In the O menu: Body Camera |
| ExposureSpeed | 1.5 | In the O menu: Body Camera |
| Breakup | 1.0 | In the O menu: Body Camera |
| RollingShutter | 1.0 | In the O menu: Body Camera |
| Bounce | 1.0 | In the O menu: Body Camera |
| Breathing | 0.65 | In the O menu: Body Camera |
| CameraInertia | 0.75 | In the O menu: Body Camera |
| GunJolt | 1.0 | In the O menu: Body Camera |
| Overload | 1.2 | In the O menu: Body Camera |
| LowLight | 0.6 | In the O menu: Body Camera |
| LightSmear | 1.0 | In the O menu: Body Camera |
| Hiccups | 0.3 | In the O menu: Body Camera |
| Autofocus | 0.8 | In the O menu: Body Camera |

### Shaders.Bodycam.Interiors

| Setting | Starts at | Here |
|---|---|---|
| Fisheye | 0.45 | In the O menu: Body Camera |
| FitEdges | 0.9 | In the O menu: Body Camera |
| Border | 0.95 | In the O menu: Body Camera |
| BorderShape | 0.75 | In the O menu: Body Camera |
| Fringe | 3.1 | In the O menu: Body Camera |
| ColourSplit | 0.0 | In the O menu: Body Camera |
| EdgeBlur | 1.6 | In the O menu: Body Camera |
| LensBlur | 0.5 | In the O menu: Body Camera |
| NearBlur | 0.75 | In the O menu: Body Camera |
| NearDistance | 110.0 | In the O menu: Body Camera |
| Vignette | 0.75 | In the O menu: Body Camera |
| VeilingGlare | 0.45 | In the O menu: Body Camera |
| Sharpen | 0.5 | In the O menu: Body Camera |
| Exposure | 1.25 | In the O menu: Body Camera |
| Contrast | 1.25 | In the O menu: Body Camera |
| Saturation | 0.6 | In the O menu: Body Camera |
| Lift | 0.3 | In the O menu: Body Camera |
| Cool | 0.3 | In the O menu: Body Camera |
| Glow | 0.8 | In the O menu: Body Camera |
| Grain | 2.0 | In the O menu: Body Camera |
| ColumnNoise | 0.8 | In the O menu: Body Camera |
| Blocks | 0.2 | In the O menu: Body Camera |
| ChromaSubsample | 0.75 | In the O menu: Body Camera |
| MosquitoNoise | 0.45 | In the O menu: Body Camera |
| PFrameTrails | 0.35 | In the O menu: Body Camera |
| MotionBlur | 0.5 | In the O menu: Body Camera |
| LensDirt | 0.4 | In the O menu: Body Camera |
| Tint | 0.55 | In the O menu: Body Camera |
| Text | 0.0 | In the O menu: Body Camera |
| VideoFps | 30 | In the O menu: Body Camera |
| AutoExposure | 0.8 | In the O menu: Body Camera |
| ExposureSpeed | 1.5 | In the O menu: Body Camera |
| Breakup | 1.0 | In the O menu: Body Camera |
| RollingShutter | 1.0 | In the O menu: Body Camera |
| Bounce | 1.0 | In the O menu: Body Camera |
| Breathing | 0.65 | In the O menu: Body Camera |
| CameraInertia | 0.75 | In the O menu: Body Camera |
| GunJolt | 1.0 | In the O menu: Body Camera |
| Overload | 1.0 | In the O menu: Body Camera |
| LowLight | 0.2 | In the O menu: Body Camera |
| LightSmear | 0.6 | In the O menu: Body Camera |
| Hiccups | 0.3 | In the O menu: Body Camera |
| Autofocus | 0.8 | In the O menu: Body Camera |

### Shaders.Bodycam.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Body Camera (its switch) |

### Shaders.Dream.Main

| Setting | Starts at | Here |
|---|---|---|
| Level | 0.5 | In the O menu: Dream |
| Breathing | true | In the O menu: Dream |
| BreathingSpeed | 1.0 | In the O menu: Dream |
| Warp | 1.0 | In the O menu: Dream |
| ColourSplit | 1.0 | In the O menu: Dream |
| HueDrift | 1.0 | In the O menu: Dream |
| Saturation | 1.0 | In the O menu: Dream |
| Tracers | 1.0 | In the O menu: Dream |
| Tunnel | 1.0 | In the O menu: Dream |
| TunnelDelay | 4.0 | In the O menu: Dream |
| Melt | 1.0 | In the O menu: Dream |
| MeltInterval | 7.0 | In the O menu: Dream |
| Macroblocks | 1.0 | In the O menu: Dream |
| Datamosh | 1.0 | In the O menu: Dream |
| GlitchInterval | 85.0 | In the O menu: Dream |
| Vignette | 1.0 | In the O menu: Dream |
| Dither | 1.0 | In the O menu: Dream |
| PixelSize | 0.0 | In the O menu: Dream |
| LowHealth | 0.0 | In the O menu: Dream |

### Shaders.Dream.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Dream (its switch) |

### Shaders.HandBlood.Main

| Setting | Starts at | Here |
|---|---|---|
| PerHit | 0.35 | In the O menu: Blood on Your Hands |
| Reach | 220.0 | In the O menu: Blood on Your Hands |
| DryTime | 90.0 | In the O menu: Blood on Your Hands |
| FadeTime | 600.0 | In the O menu: Blood on Your Hands |
| CellSize | 1.5 | In the O menu: Blood on Your Hands |
| ColorR | 0.11 | In the O menu: Blood on Your Hands |
| ColorG | 0.012 | In the O menu: Blood on Your Hands |
| ColorB | 0.012 | In the O menu: Blood on Your Hands |
| Brightness | 1.0 | In the O menu: Blood on Your Hands |
| Run | 1.0 | In the O menu: Blood on Your Hands |
| RunTime | 4.0 | In the O menu: Blood on Your Hands |
| DebugView | 0 | In the O menu: Blood on Your Hands |

### Shaders.HandBlood.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Blood on Your Hands |

### Shaders.BloodFluid.Main

| Setting | Starts at | Here |
|---|---|---|
| BMovieMode | false | In the O menu: Flowing Blood |
| Strength | 1.0 | In the O menu: Flowing Blood |
| BrightnessExterior | 0.7 | In the O menu: Flowing Blood |
| BrightnessInterior | 1.0 | In the O menu: Flowing Blood |
| SheenExterior | 1.0 | In the O menu: Flowing Blood |
| SheenInterior | 1.0 | In the O menu: Flowing Blood |
| PoolVolume | 1.0 | In the O menu: Flowing Blood |
| SpreadSpeed | 1.0 | In the O menu: Flowing Blood |
| Viscosity | 1.0 | In the O menu: Flowing Blood |
| DryTime | 90.0 | In the O menu: Flowing Blood |
| Meniscus | 1.0 | In the O menu: Flowing Blood |
| DragSmears | true | In the O menu: Flowing Blood |
| DismemberBoost | 1.6 | In the O menu: Flowing Blood |
| Geysers | true | In the O menu: Flowing Blood |
| GeyserStrength | 1.0 | In the O menu: Flowing Blood |
| WallSplats | true | In the O menu: Flowing Blood |
| WallSplatSize | 1.0 | In the O menu: Flowing Blood |
| Footprints | true | In the O menu: Flowing Blood |
| GibBursts | true | In the O menu: Flowing Blood |
| LensSplats | true | In the O menu: Flowing Blood |
| Distance | 1800.0 | In the O menu: Flowing Blood |
| HideVanillaDecals | false | In the O menu: Flowing Blood |
| DebugView | 0 | A test or a log |

### Shaders.BloodFluid.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Flowing Blood |

### Shaders.Skin.Main

| Setting | Starts at | Here |
|---|---|---|
| SpecularStrength | 0.70 | In the O menu: Skin |
| Roughness | 0.56 | In the O menu: Skin |
| Saturation | 1.0 | In the O menu: Skin |
| VanillaMatchedHighlights | 0.0 | In the O menu: Skin |
| Scattering | 1.0 | In the O menu: Skin |
| Translucency | 0.5 | In the O menu: Skin |
| ShadowScatter | 1.0 | In the O menu: Skin |
| SkyReflection | 1.0 | In the O menu: Skin |
| RainWetness | 0.5 | In the O menu: Skin |
| MuteGameHighlights | true | Of the old engine |
| OverrideVanillaPlusSkin | true | Of the old engine |

### Shaders.Skin.Interiors

| Setting | Starts at | Here |
|---|---|---|
| SpecularStrength | 0.65 | In the O menu: Skin |
| Roughness | 0.58 | In the O menu: Skin |
| Saturation | 1.0 | In the O menu: Skin |
| Scattering | 1.0 | In the O menu: Skin |
| Translucency | 0.5 | In the O menu: Skin |
| ShadowScatter | 1.0 | In the O menu: Skin |
| ScreenSpace | true | In the O menu: Skin |
| Width | 28.6 | In the O menu: Skin |
| DepthFollow | 1.0 | In the O menu: Skin |
| AlbedoDetail | 1.0 | In the O menu: Skin |
| StrengthRed | 0.48 | In the O menu: Skin |
| StrengthGreen | 0.41 | In the O menu: Skin |
| StrengthBlue | 0.28 | In the O menu: Skin |
| FalloffRed | 1.0 | In the O menu: Skin |
| FalloffGreen | 0.37 | In the O menu: Skin |
| FalloffBlue | 0.3 | In the O menu: Skin |

### Shaders.Skin.Scattering

| Setting | Starts at | Here |
|---|---|---|
| ScreenSpace | true | In the O menu: Skin |
| Width | 28.6 | In the O menu: Skin |
| DepthFollow | 1.0 | In the O menu: Skin |
| AlbedoDetail | 1.0 | In the O menu: Skin |
| StrengthRed | 0.48 | In the O menu: Skin |
| StrengthGreen | 0.41 | In the O menu: Skin |
| StrengthBlue | 0.28 | In the O menu: Skin |
| FalloffRed | 1.0 | In the O menu: Skin |
| FalloffGreen | 0.37 | In the O menu: Skin |
| FalloffBlue | 0.3 | In the O menu: Skin |

### Shaders.Skin.SSS

| Setting | Starts at | Here |
|---|---|---|
| Kernel | 1 | In the O menu: Skin |
| DebugView | 0 | A test or a log |
| Radius | 1.0 | In the O menu: Skin |
| ScatterRed | 3.5 | In the O menu: Skin |
| ScatterGreen | 0.9 | In the O menu: Skin |
| ScatterBlue | 0.32 | In the O menu: Skin |
| AlbedoDetail | 1.0 | In the O menu: Skin |
| DepthFollow | 1.0 | In the O menu: Skin |
| Transmission | false | In the O menu: Skin |

### Shaders.Skin.Debug

| Setting | Starts at | Here |
|---|---|---|
| DebugView | 0 | A test or a log |
| LogDraws | 0 | A test or a log |
| BindFaceGenMaps | true | A test or a log |
| LegacyFaceShadows | false | A test or a log |

### Shaders.Skin.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Skin |

### Shaders.Sky.Main

| Setting | Starts at | Here |
|---|---|---|
| AthmosphereThickness | 2.0 | In the O menu: Sky |
| SunInfluence | 1.0 | In the O menu: Sky |
| SunStrength | 1.0 | In the O menu: Sky |
| GlareStrength | 1.0 | In the O menu: Sky |
| StarStrength | 1.0 | In the O menu: Sky |
| UseSunDiskColor | false | In the O menu: Sky |
| SunsetR | 0.5 | In the O menu: Sky |
| SunsetG | 0.0 | In the O menu: Sky |
| SunsetB | 0.03 | In the O menu: Sky |
| StarTwinkle | 1.0 | In the O menu: Sky |
| ColorLook | true | In the O menu: Sky |
| TintDayR | 0.55 | In the O menu: Sky |
| TintDayG | 0.78 | In the O menu: Sky |
| TintDayB | 1.0 | In the O menu: Sky |
| TintNightR | 1.0 | In the O menu: Sky |
| TintNightG | 1.0 | In the O menu: Sky |
| TintNightB | 1.0 | In the O menu: Sky |
| TintKeepsBrightness | true | In the O menu: Sky |
| TintHorizonDayR | 1.0 | In the O menu: Sky |
| TintHorizonDayG | 1.0 | In the O menu: Sky |
| TintHorizonDayB | 1.0 | In the O menu: Sky |
| TintHorizonNightR | 1.0 | In the O menu: Sky |
| TintHorizonNightG | 1.0 | In the O menu: Sky |
| TintHorizonNightB | 1.0 | In the O menu: Sky |
| TintGradientHeight | 0.3 | In the O menu: Sky |
| SaturationDay | 1.6 | In the O menu: Sky |
| SaturationNight | 1.0 | In the O menu: Sky |
| MoonBrightness | 1.0 | In the O menu: Sky |

### Shaders.Sky.Physical

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Sky |
| Brightness | 1.0 | In the O menu: Sky |
| WeatherTint | 0.35 | In the O menu: Sky |
| Haze | 1.0 | In the O menu: Sky |
| ExactSunlight | true | Of the old engine |
| MultipleScattering | false | In the O menu: Sky |
| GroundAlbedo | 0.3 | In the O menu: Sky |
| LightsObjects | false | In the O menu: Sky |

### Shaders.Sky.Clouds

| Setting | Starts at | Here |
|---|---|---|
| UseNormals | false | In the O menu: Sky |
| SphericalNormals | false | Does nothing in Vegas Shaders 1.1.8 either |
| Transparency | 1.0 | In the O menu: Sky |
| Brightness | 1.0 | In the O menu: Sky |

### Shaders.Sky.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Sky |

### Shaders.Snow.Main

| Setting | Starts at | Here |
|---|---|---|
| Flakes | 0.5 | In the O menu: Snow |
| Speed | 1.4 | In the O menu: Snow |
| ForceSnow | false | In the O menu: Snow |
| WorldSpace | false | In the O menu: Snow |
| WorldFlakeSize | 1.8 | In the O menu: Snow |
| WorldDensity | 1.0 | In the O menu: Snow |
| WorldDistance | 1200 | In the O menu: Snow |
| WorldOpacity | 0.8 | In the O menu: Snow |
| WorldSurfaceMarks | true | In the O menu: Snow |
| WorldCloudWind | 0.7 | In the O menu: Snow |
| WorldPlantWind | 0.0 | In the O menu: Snow |

### Shaders.Snow.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Snow (its switch) |

### Shaders.SnowAccumulation.Main

| Setting | Starts at | Here |
|---|---|---|
| BlurNormDropThreshhold | 120 | Of the old engine |
| BlurRadiusMultiplier | 2.0 | Of the old engine |
| Decrease | 12.0 | In the O menu: Snow |
| Increase | 0.3 | In the O menu: Snow |
| SunPower | 1.0 | In the O menu: Snow |
| SnowColorR | 0.9 | In the O menu: Snow |
| SnowColorG | 0.9 | In the O menu: Snow |
| SnowColorB | 0.8 | In the O menu: Snow |
| NormalSmoothing | 32.0 | Of the old engine |
| CapturedNormals | false | Of the old engine |
| CapturedNormalsDebugView | 0 | A test or a log |
| Look | 1 | In the O menu: Snow |
| FollowJitter | true | Of the old engine |
| Persistent | false | In the O menu: Snow |
| PersistentShade | 0.35 | In the O menu: Snow |
| PersistentDrifts | 0.5 | In the O menu: Snow |
| PersistentFootprints | 0.7 | In the O menu: Snow |
| PersistentFootprintShape | 0 | Of the old engine |
| PersistentFootprintSize | 10 | In the O menu: Snow |
| PersistentMapSize | 8192 | In the O menu: Snow |
| PersistentMapResolution | 1024 | Of the old engine |
| PersistentDebugView | 0 | A test or a log |

### Shaders.SnowAccumulation.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Snow (its switch) |

### Shaders.Specular.Exterior

| Setting | Starts at | Here |
|---|---|---|
| SunStrength | 0.6 | In the O menu: Surface Shine |
| Roughness | 0.8 | In the O menu: Surface Shine |
| SkyReflections | 0.3 | In the O menu: Surface Shine |
| DistanceFade | 30000 | In the O menu: Surface Shine |
| SpecularAA | 1.0 | In the O menu: Surface Shine |
| Reflectance | 0.04 | In the O menu: Surface Shine |

### Shaders.Specular.Rain

| Setting | Starts at | Here |
|---|---|---|
| SunStrength | 0.6 | In the O menu: Surface Shine |
| Roughness | 0.55 | In the O menu: Surface Shine |
| SkyReflections | 0.4 | In the O menu: Surface Shine |
| DistanceFade | 30000 | In the O menu: Surface Shine |
| SpecularAA | 1.0 | In the O menu: Surface Shine |
| Reflectance | 0.04 | In the O menu: Surface Shine |

### Shaders.Specular.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Surface Shine |

### Shaders.Terrain.Main

| Setting | Starts at | Here |
|---|---|---|
| UsePBR | true | Of the old engine |
| Roughness | 1.0 | In the O menu: Ground |
| Metallicness | 0.0 | In the O menu: Ground |
| AmbientScale | 0.5 | In the O menu: Ground |
| SkylightingScale | 0.5 | In the O menu: Ground |
| SkylightingDirectionality | 0.6 | In the O menu: Ground |
| SkylightingSaturation | 1.0 | In the O menu: Ground |
| LightingScale | 1.15 | In the O menu: Ground |
| TerrainSaturation | 1.0 | In the O menu: Ground |

### Shaders.Terrain.Rain

| Setting | Starts at | Here |
|---|---|---|
| Roughness | 0.7 | In the O menu: Ground |
| Metallicness | 0.0 | In the O menu: Ground |
| AmbientScale | 0.5 | In the O menu: Ground |
| SkylightingScale | 0.5 | In the O menu: Ground |
| SkylightingDirectionality | 0.6 | In the O menu: Ground |
| SkylightingSaturation | 1.0 | In the O menu: Ground |
| LightingScale | 1.15 | In the O menu: Ground |
| TerrainSaturation | 1.0 | In the O menu: Ground |

### Shaders.Terrain.Night

| Setting | Starts at | Here |
|---|---|---|
| Roughness | 1.0 | In the O menu: Ground |
| Metallicness | 0.0 | In the O menu: Ground |
| AmbientScale | 0.5 | In the O menu: Ground |
| SkylightingScale | 0.5 | In the O menu: Ground |
| SkylightingDirectionality | 0.6 | In the O menu: Ground |
| SkylightingSaturation | 1.0 | In the O menu: Ground |
| LightingScale | 1.0 | In the O menu: Ground |
| TerrainSaturation | 1.0 | In the O menu: Ground |

### Shaders.Terrain.NightRain

| Setting | Starts at | Here |
|---|---|---|
| Roughness | 0.6 | In the O menu: Ground |
| Metallicness | 0.0 | In the O menu: Ground |
| AmbientScale | 0.5 | In the O menu: Ground |
| SkylightingScale | 0.5 | In the O menu: Ground |
| SkylightingDirectionality | 0.6 | In the O menu: Ground |
| SkylightingSaturation | 1.0 | In the O menu: Ground |
| LightingScale | 1.0 | In the O menu: Ground |
| TerrainSaturation | 1.0 | In the O menu: Ground |

### Shaders.Terrain.Parallax

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |
| Shadows | true | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |
| ShadowsAtNight | false | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |
| HeightBlend | true | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |
| HighQuality | true | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |
| MaxDistance | 9392 | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |
| Height | 0.1 | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |
| ShadowsMaxDistance | 2048.0 | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |
| ShadowsIntensity | 2.0 | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |
| ShadowBounce | 0.0 | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |
| IsoHeightTaps | true | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |
| SkipEmptyLayers | true | NVForever's own does it: Ground (Terrain parallax, its depth and contrast) |

### Shaders.Terrain.Blending

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | NVForever's own does it: Ground (Object and terrain blending) |
| BlendDistance | 14.0 | NVForever's own does it: Ground (Object and terrain blending) |
| GroundWidth | 24.0 | NVForever's own does it: Ground (Object and terrain blending) |
| HeightBlend | 1.0 | NVForever's own does it: Ground (Object and terrain blending) |
| HeightEdge | 2 | NVForever's own does it: Ground (Object and terrain blending) |
| SlopeBlend | 1.0 | NVForever's own does it: Ground (Object and terrain blending) |
| MinPixels | 3.0 | NVForever's own does it: Ground (Object and terrain blending) |
| DebugView | 0 | A test or a log |
| MaxDistance | 4096.0 | NVForever's own does it: Ground (Object and terrain blending) |
| ShadowDrop | 1.5 | NVForever's own does it: Ground (Object and terrain blending) |
| Debug | false | A test or a log |

### Shaders.Terrain.Erosion

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Ground |
| Depth | 1.0 | In the O menu: Ground |
| Spacing | 1024.0 | In the O menu: Ground |
| GullyDarkening | 0.35 | In the O menu: Ground |
| NearDistance | 8000.0 | In the O menu: Ground |
| FarDistance | 40000.0 | In the O menu: Ground |
| NearStrength | 0.15 | In the O menu: Ground |
| FarDetail | 1.0 | In the O menu: Ground |

### Shaders.Terrain.LOD

| Setting | Starts at | Here |
|---|---|---|
| LODNoiseScale | 0.7 | In the O menu: Ground |
| LODNoiseTile | 2.7 | In the O menu: Ground |

### Shaders.Terrain.Variation

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | NVForever's own does it: Ground (Terrain anti-tiling) |
| Layers | 2 | NVForever's own does it: Ground (Terrain anti-tiling) |
| Scale | 1.0 | NVForever's own does it: Ground (Terrain anti-tiling) |
| HeightInfluence | 0.3 | NVForever's own does it: Ground (Terrain anti-tiling) |
| StartDistance | 0.0 | NVForever's own does it: Ground (Terrain anti-tiling) |
| StartFade | 512.0 | NVForever's own does it: Ground (Terrain anti-tiling) |
| NormalMaps | false | NVForever's own does it: Ground (Terrain anti-tiling) |

### Shaders.Terrain.Macro

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Ground |
| Strength | 1.0 | In the O menu: Ground |
| Size | 2000.0 | In the O menu: Ground |
| Brightness | 0.4 | In the O menu: Ground |
| Tint | 0.25 | In the O menu: Ground |

### Shaders.Terrain.LODBlending

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Ground |
| Brightness | 1.0 | In the O menu: Ground |
| Gamma | 1.0 | In the O menu: Ground |
| DisableVertexColors | false | In the O menu: Ground |

### Shaders.Terrain.Displacement

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | Needs tessellation |
| Strength | 32.0 | Needs tessellation |
| Center | 0.5 | Needs tessellation |
| Contrast | 6.0 | Needs tessellation |
| BumpSize | 24.0 | Needs tessellation |
| EdgeLength | 12.0 | Needs tessellation |
| EdgeGrowth | 0.01 | Needs tessellation |
| MaxFactor | 16 | Needs tessellation |
| FadeStart | 1024.0 | Needs tessellation |
| FadeEnd | 2048.0 | Needs tessellation |
| BorderGrid | 2048.0 | Needs tessellation |
| ObjectBlend | false | Needs tessellation |
| ObjectBlendWidth | 32.0 | Needs tessellation |
| ObjectBlendKeep | 0.0 | Needs tessellation |
| ObjectBlendShadows | false | Needs tessellation |
| CastShadows | true | Needs tessellation |
| ShadowSlack | 0.0 | Needs tessellation |
| FarUntessellated | true | Needs tessellation |
| FarHysteresis | 0.0 | Needs tessellation |
| BendNormals | true | Needs tessellation |
| LodBias | 0.0 | Needs tessellation |
| ContactShadowsOutside | true | Needs tessellation |
| IgnoreMipBias | true | Needs tessellation |
| FixedFactor | 0 | A test or a log |
| DebugView | 0 | A test or a log |
| Winding | 0 | A test or a log |

### Shaders.Terrain.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Materials (its switch) |

### Shaders.WorldSurface.Main

| Setting | Starts at | Here |
|---|---|---|
| Strength | 1.0 | In the O menu: Weathering |
| Interiors | false | In the O menu: Weathering |
| Detail | 0.75 | In the O menu: Weathering |
| Distance | 2400.0 | In the O menu: Weathering |
| DebugView | 0 | In the O menu: Weathering |

### Shaders.WorldSurface.Dust

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Weathering |
| Strength | 0.55 | In the O menu: Weathering |

### Shaders.WorldSurface.Rust

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Weathering |
| Strength | 0.65 | In the O menu: Weathering |

### Shaders.WorldSurface.Waterline

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Weathering |
| Strength | 0.75 | In the O menu: Weathering |

### Shaders.WorldSurface.Moss

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Weathering |
| Strength | 0.30 | In the O menu: Weathering |

### Shaders.WorldSurface.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Weathering |

### Shaders.Footprints.Main

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Footprints |
| Shape | true | In the O menu: Footprints |
| Sand | true | In the O menu: Footprints |
| SandStrength | 1.0 | In the O menu: Footprints |
| SandFadeSeconds | 90.0 | In the O menu: Footprints |
| Log | false | A test or a log |

### Shaders.Underwater.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Underwater |

### Shaders.VolumetricFog.Main

| Setting | Starts at | Here |
|---|---|---|
| ClassicLook | 0 | In the O menu: Fog |
| FogVolume | true | Of the old engine |
| Amount | 0.4 | In the O menu: Fog |
| StartDistance | 0.0 | In the O menu: Fog |
| FogSaturation | 1.7 | In the O menu: Fog |
| BaseDensity | 0.2 | In the O menu: Fog |
| WeatherImpact | 0.5 | In the O menu: Fog |
| FoggyWeatherImpact | -1.0 | In the O menu: Fog |
| FoggyWeatherFar | 12000.0 | In the O menu: Fog |
| ClearWeatherFar | 26000.0 | In the O menu: Fog |
| GameFogFloor | 0.0 | In the O menu: Fog |
| GameFogStart | -1.0 | In the O menu: Fog |
| WeatherFogColor | 1.0 | In the O menu: Fog |
| MorningFogDip | 0.5 | In the O menu: Fog |
| SunriseSunsetBoost | 0.3 | In the O menu: Fog |
| HeightFalloff | 50.0 | In the O menu: Fog |
| MaxHeight | 3.0 | In the O menu: Fog |
| HeightLayer | false | In the O menu: Fog |
| LayerBase | 0.0 | In the O menu: Fog |
| LayerThickness | 2000.0 | In the O menu: Fog |
| LayerFollowsCamera | false | In the O menu: Fog |
| HeightInfluence | 1.0 | In the O menu: Fog |
| Extinction | 3.0 | In the O menu: Fog |
| Inscattering | 1.6 | In the O menu: Fog |
| WindAngle | 45.0 | In the O menu: Fog |
| WindSpeed | 0.3 | In the O menu: Fog |
| NoiseScale | 1.0 | In the O menu: Fog |
| NoiseStrength | 0.7 | In the O menu: Fog |
| PhaseAsymmetry | 0.6 | In the O menu: Fog |
| SunGlow | 0.25 | In the O menu: Fog |
| ShadowStrength | 1.0 | In the O menu: Fog |
| RainyDisablesSkyFilter | true | In the O menu: Fog |
| CloudyDisablesSkyFilter | true | In the O menu: Fog |
| AerialStrength | 0.5 | In the O menu: Fog |
| AerialRangeStart | 0.3 | In the O menu: Fog |
| AerialStartDistance | -1.0 | In the O menu: Fog |
| AerialTintBlend | 0.0 | In the O menu: Fog |
| AerialDayFadeStart | 0.85 | In the O menu: Fog |
| AerialTintR | 0.6 | In the O menu: Fog |
| AerialTintG | 0.7 | In the O menu: Fog |
| AerialTintB | 1.0 | In the O menu: Fog |
| DistantFogStart | -1.0 | In the O menu: Fog |
| DistantFogRange | 0.9 | In the O menu: Fog |
| DistantFogBlend | 0.3 | In the O menu: Fog |
| DistantFogHeight | 0.3 | In the O menu: Fog |
| EdgeAA | 0.4 | In the O menu: Fog |
| MinDensityFloor | 0.0 | In the O menu: Fog |
| LegacyFog | false | In the O menu: Fog |
| LegacyAs441 | false | In the O menu: Fog |
| MinimumBaseFog | 0.2 | In the O menu: Fog |
| SunPower | 0.2 | In the O menu: Fog |
| HeightFogDensity | 0.6 | In the O menu: Fog |
| HeightFogFalloff | 50.0 | In the O menu: Fog |
| HeightFogDist | 0.4 | In the O menu: Fog |
| HeightFogSkyColor | 4.0 | In the O menu: Fog |
| HeightFogHeight | 3.0 | In the O menu: Fog |
| HeightFogBlend | 1.0 | In the O menu: Fog |
| HeightFogRolloff | 1.3 | In the O menu: Fog |
| HeightFogSaturation | 1.7 | In the O menu: Fog |
| HeightFogInscattering | 1.6 | In the O menu: Fog |
| FogNight | 2.0 | In the O menu: Fog |
| SimpleFogSkyColor | 20.0 | In the O menu: Fog |
| SimpleFogHeight | 0.2 | In the O menu: Fog |
| SimpleFogBlend | 0.5 | In the O menu: Fog |

### Shaders.VolumetricFog.NearFog

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Near Fog |
| Opacity | 0.18 | In the O menu: Near Fog |
| StartDistance | 250.0 | In the O menu: Near Fog |
| Range | 4500.0 | In the O menu: Near Fog |
| HeightFalloff | 0.45 | In the O menu: Near Fog |
| SunScatter | 0.45 | In the O menu: Near Fog |
| NoiseStrength | 0.35 | In the O menu: Near Fog |
| NightScale | 0.65 | In the O menu: Near Fog |
| ClearWeatherScale | 0.15 | In the O menu: Near Fog |
| FoggyWeatherScale | 1.6 | In the O menu: Near Fog |
| Saturation | 0.85 | In the O menu: Near Fog |

### Shaders.VolumetricFog.Night

| Setting | Starts at | Here |
|---|---|---|
| GameFogFloorScale | 1.0 | In the O menu: Fog |
| DensityScale | 1.0 | In the O menu: Fog |
| AmountScale | 1.0 | In the O menu: Fog |
| StartDistance | -1.0 | In the O menu: Fog |
| HeightFalloffScale | 1.0 | In the O menu: Fog |
| MaxHeightOffset | 0.0 | In the O menu: Fog |
| NoiseStrengthScale | 1.0 | In the O menu: Fog |
| WindSpeedScale | 1.0 | In the O menu: Fog |
| ExtinctionScale | 1.0 | In the O menu: Fog |
| InscatteringScale | 1.0 | In the O menu: Fog |
| TintR | 1.0 | In the O menu: Fog |
| TintG | 1.0 | In the O menu: Fog |
| TintB | 1.0 | In the O menu: Fog |
| NightAmbientStrength | 1.0 | In the O menu: Fog |
| DisableSkyMask | false | In the O menu: Fog |

### Shaders.VolumetricFog.Interiors

| Setting | Starts at | Here |
|---|---|---|
| Amount | 0.25 | In the O menu: Fog |
| StartDistance | 0.0 | In the O menu: Fog |
| FogSaturation | 0.5 | In the O menu: Fog |
| BaseDensity | 0.3 | In the O menu: Fog |
| WeatherImpact | 0.0 | In the O menu: Fog |
| GameFogFloor | 1.0 | In the O menu: Fog |
| GameFogStart | -1.0 | In the O menu: Fog |
| HeightFalloff | 50.0 | In the O menu: Fog |
| MaxHeight | 0.0 | In the O menu: Fog |
| HeightInfluence | 0.0 | In the O menu: Fog |
| Extinction | 0.4 | In the O menu: Fog |
| Inscattering | 0.35 | In the O menu: Fog |
| WindAngle | 0.0 | In the O menu: Fog |
| WindSpeed | 0.1 | In the O menu: Fog |
| NoiseScale | 1.0 | In the O menu: Fog |
| NoiseStrength | 0.5 | In the O menu: Fog |
| RainyDisablesSkyFilter | true | Of the old engine |
| CloudyDisablesSkyFilter | true | Of the old engine |
| MinimumBaseFog | 0.3 | In the O menu: Fog |
| HeightFogDensity | 0.6 | In the O menu: Fog |
| HeightFogFalloff | 50.0 | In the O menu: Fog |
| HeightFogDist | 0.4 | In the O menu: Fog |
| HeightFogHeight | 0.0 | In the O menu: Fog |
| HeightFogBlend | 1.0 | In the O menu: Fog |
| HeightFogRolloff | 1.3 | In the O menu: Fog |
| HeightFogSaturation | 0.5 | In the O menu: Fog |
| HeightFogInscattering | 0.35 | In the O menu: Fog |
| SimpleFogHeight | 0.5 | In the O menu: Fog |
| SimpleFogBlend | 0.2 | In the O menu: Fog |
| LampHazeEnabled | false | In the O menu: Fog |
| LampHaze | 0.02 | In the O menu: Fog |
| LampHazeAnisotropy | 0.3 | In the O menu: Fog |
| LampHazeCore | 0.1 | In the O menu: Fog |
| LampHazeMaxLamps | 8 | In the O menu: Fog |
| LampHazeShadows | false | Ray tracing: not here yet, or of the old helper program |
| LampHazeShadowCell | 8 | Ray tracing: not here yet, or of the old helper program |
| LampHazeShadowSamples | 4 | Ray tracing: not here yet, or of the old helper program |
| LampHazeShadowTemporal | 0.8 | Ray tracing: not here yet, or of the old helper program |

### Shaders.VolumetricFog.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Fog (its switch) |

### Shaders.Water.Default

| Setting | Starts at | Here |
|---|---|---|
| causticsStrength | 3.0 | In the O menu: Underwater |
| causticsStrengthS | 0.2 | In the O menu: Underwater |
| choppiness | 0.7 | In the O menu: Water |
| depthDarkness | 1.0 | In the O menu: Water |
| inExtCoeff_B | 1.0 | In the O menu: Underwater |
| inExtCoeff_G | 1.0 | In the O menu: Underwater |
| inExtCoeff_R | 1.0 | In the O menu: Underwater |
| inScattCoeff | 1.0 | In the O menu: Underwater |
| reflectivity | 1.0 | In the O menu: Water |
| shoreFactor | 6.0 | In the O menu: Water |
| shoreMovement | 0.3 | In the O menu: Water |
| turbidity | 3.0 | In the O menu: Water |
| waveSpeed | 0.7 | In the O menu: Water |
| waveWidth | 0.8 | In the O menu: Water |
| refractionPower | 0.2 | In the O menu: Water |

### Shaders.Water.Interiors

| Setting | Starts at | Here |
|---|---|---|
| choppiness | 0.5 | In the O menu: Water |
| depthDarkness | 10.0 | In the O menu: Water |
| reflectivity | 0.0 | In the O menu: Water |
| shoreFactor | 6.0 | In the O menu: Water |
| shoreMovement | 0.6 | In the O menu: Water |
| turbidity | 1.0 | In the O menu: Water |
| waveSpeed | 0.7 | In the O menu: Water |
| waveWidth | 0.8 | In the O menu: Water |
| refractionPower | 0.2 | In the O menu: Water |

### Shaders.Water.Placed

| Setting | Starts at | Here |
|---|---|---|
| choppiness | 0.5 | In the O menu: Water |
| depthDarkness | 10.0 | In the O menu: Water |
| reflectivity | 0.0 | In the O menu: Water |
| shoreFactor | 6.0 | In the O menu: Water |
| shoreMovement | 0.6 | In the O menu: Water |
| turbidity | 1.0 | In the O menu: Water |
| waveSpeed | 0.7 | In the O menu: Water |
| waveWidth | 0.8 | In the O menu: Water |
| refractionPower | 0.2 | In the O menu: Water |

### Shaders.Water.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Water |

### Shaders.WaterLens.Main

| Setting | Starts at | Here |
|---|---|---|
| Amount | 0.1 | In the O menu: Water on the Lens |
| Time | 180.0 | Does nothing in Vegas Shaders 1.1.8 either |
| TimeMultA | 0.1 | In the O menu: Water on the Lens |
| TimeMultB | 0.2 | In the O menu: Water on the Lens |
| Viscosity | 0.05 | In the O menu: Water on the Lens |

### Shaders.WaterLens.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Water on the Lens |

### Shaders.WetnessEffects.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Rain and Wetness (its switch) |

### Shaders.WetnessEffects.Main

| Setting | Starts at | Here |
|---|---|---|
| MaxRainWetness | 0.5 | In the O menu: Rain and Wetness |
| MaxPuddleWetness | 1.5 | In the O menu: Rain and Wetness |
| PuddleRadius | 1.0 | In the O menu: Rain and Wetness |
| PuddleMaxAngle | 0.95 | In the O menu: Rain and Wetness |
| PuddleMinWetness | 0.85 | In the O menu: Rain and Wetness |
| MinRainWetness | 0.65 | In the O menu: Rain and Wetness |
| WeatherTransitionSpeed | 3.0 | In the O menu: Rain and Wetness |
| HeightAwareness | 1.0 | In the O menu: Rain and Wetness |
| CreviceFill | 0.5 | In the O menu: Rain and Wetness |
| NormalAwareness | 0.5 | In the O menu: Rain and Wetness |

### Shaders.WetnessEffects.Raindrops

| Setting | Starts at | Here |
|---|---|---|
| EnableRaindropFx | true | In the O menu: Rain and Wetness |
| EnableRipples | true | In the O menu: Rain and Wetness |
| RaindropFxRange | 1000.0 | In the O menu: Rain and Wetness |
| RaindropGridSize | 4.0 | In the O menu: Rain and Wetness |
| RaindropInterval | 1.0 | In the O menu: Rain and Wetness |
| RaindropChance | 0.5 | In the O menu: Rain and Wetness |
| RippleStrength | 1.0 | In the O menu: Rain and Wetness |
| RippleRadius | 1.0 | In the O menu: Rain and Wetness |
| RippleBreadth | 0.5 | In the O menu: Rain and Wetness |
| RippleLifetime | 0.5 | In the O menu: Rain and Wetness |

### Shaders.WetnessEffects.Debug

| Setting | Starts at | Here |
|---|---|---|
| WetnessOverride | -1.0 | In the O menu: Rain and Wetness |
| PuddleOverride | -1.0 | In the O menu: Rain and Wetness |
| RainOverride | -1.0 | In the O menu: Rain and Wetness |
| ShowCover | false | Of the old engine |

### Shaders.WetnessEffects.HudRaindrops

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Rain and Wetness |
| AllObjects | true | In the O menu: Rain and Wetness |
| AnimSpeed | 1.0 | In the O menu: Rain and Wetness |
| Darkness | 0.3 | In the O menu: Rain and Wetness |
| Density | 0.6 | In the O menu: Rain and Wetness |
| DebugView | 0 | A test or a log |
| DropSize | 8.0 | In the O menu: Rain and Wetness |
| Gloss | 0.8 | In the O menu: Rain and Wetness |
| Reflection | 2.5 | In the O menu: Rain and Wetness |
| Refraction | 1.0 | In the O menu: Rain and Wetness |
| WetGloss | 0.3 | In the O menu: Rain and Wetness |
| WetTime | 20.0 | In the O menu: Rain and Wetness |

### Shaders.WetnessEffects.Reflections

| Setting | Starts at | Here |
|---|---|---|
| Enabled | false | In the O menu: Rain and Wetness |
| Strength | 1.0 | In the O menu: Rain and Wetness |
| MaxDistance | 1500.0 | In the O menu: Rain and Wetness |
| Thickness | 50.0 | In the O menu: Rain and Wetness |
| Steps | 24 | In the O menu: Rain and Wetness |
| RoughnessCutoff | 0.434 | In the O menu: Rain and Wetness |
| EdgeFade | 0.279 | In the O menu: Rain and Wetness |
| MaxCameraDistance | 4000.0 | In the O menu: Rain and Wetness |
| DebugView | false | A test or a log |

### Shaders.Puddles.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Rain and Wetness (its switch) |

### Shaders.Puddles.Main

| Setting | Starts at | Here |
|---|---|---|
| Quality | 2 | In the O menu: Rain and Wetness |
| Coverage | 0.262 | In the O menu: Rain and Wetness |
| Size | 250.0 | In the O menu: Rain and Wetness |
| FillHours | 0.5 | In the O menu: Rain and Wetness |
| DryHours | 3.0 | In the O menu: Rain and Wetness |
| NightDrying | 0.35 | In the O menu: Rain and Wetness |
| Roughness | 0.03 | In the O menu: Rain and Wetness |
| Darkening | 1.0 | In the O menu: Rain and Wetness |
| EdgeSoftness | 0.108 | In the O menu: Rain and Wetness |
| SlopeStart | 0.92 | In the O menu: Rain and Wetness |
| SlopeFull | 0.97 | In the O menu: Rain and Wetness |
| Cavity | 1.993 | In the O menu: Rain and Wetness |
| WetRing | 0.12 | In the O menu: Rain and Wetness |
| Ripples | 2.0 | In the O menu: Rain and Wetness |
| Mirror | 0.0 | In the O menu: Rain and Wetness |
| MapMode | true | Of the old engine |
| ObjectPuddles | true | In the O menu: Rain and Wetness |
| ReflectionPuddles | true | In the O menu: Rain and Wetness |

### Shaders.Puddles.Debug

| Setting | Starts at | Here |
|---|---|---|
| LevelOverride | -1.0 | In the O menu: Rain and Wetness |
| DebugView | 0 | A test or a log |

### Shaders.GunFX.Main

| Setting | Starts at | Here |
|---|---|---|
| BarrelGlow | true | In the O menu: Gun Effects |
| HeatHaze | true | In the O menu: Gun Effects |
| MuzzleBlast | true | In the O menu: Gun Effects |
| VolumetricSmoke | true | In the O menu: Gun Effects |
| MuzzlePuff | true | In the O menu: Gun Effects |
| HeatSmoke | true | In the O menu: Gun Effects |
| AfterFireTrail | true | In the O menu: Gun Effects |
| EjectionSmoke | true | In the O menu: Gun Effects |
| RoomHaze | true | In the O menu: Gun Effects |
| FlashBounce | true | In the O menu: Gun Effects |
| Sparks | true | In the O menu: Gun Effects |
| EnergyWeapons | false | In the O menu: Gun Effects |
| GlowMetalOnly | true | In the O menu: Gun Effects |
| HeatPerShot | 0.85 | In the O menu: Gun Effects |
| CoolRate | 1.0 | In the O menu: Gun Effects |
| GlowStrength | 1.0 | In the O menu: Gun Effects |
| SmokeDensity | 1.0 | In the O menu: Gun Effects |
| HazeStrength | 1.0 | In the O menu: Gun Effects |
| FlashStrength | 1.0 | In the O menu: Gun Effects |
| DebugView | 0 | A test or a log |

### Shaders.GunFX.Status

| Setting | Starts at | Here |
|---|---|---|
| Enabled | true | In the O menu: Gun Effects (its switch) |
