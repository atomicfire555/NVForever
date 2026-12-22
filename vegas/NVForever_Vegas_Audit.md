# NVForever with Vegas Shaders · Windows build audit

**22 December 2026 · UNOFFICIAL · Windows x64 · screen effects 0.1.1**

All eight [GitHub Actions jobs](https://github.com/atomicfire555/NVForever/actions/runs/51152738409) passed on [the tested revision](https://github.com/atomicfire555/NVForever/commit/ee4f23c916e1ced24d2e6feccec4d06f44e8de29). The Windows executable started in help mode. There was no gameplay session with Fallout data, visual comparison or frame-time measurement.

## Files and first test

- [Windows package and matching source](https://github.com/atomicfire555/NVForever/actions/runs/51152738409/artifacts/17593720891) and [SHA-256 checksums](https://github.com/atomicfire555/NVForever/actions/runs/51152738409/artifacts/17592387990) are retained by GitHub until January 5, 2027 at approximately 3:55 p.m. Eastern, subject to repository retention. Sign in to download the artifacts.
- Extract the outer artifact and verify its three ZIPs with SHA256SUMS.txt. Extract NVForever-Vegas-UNOFFICIAL-Windows-x64.zip into a new writable folder. Keep schemas and lang beside the executables. The unsigned package requires your own game data.
- Run Compare.cmd with your Fallout New Vegas Data folder. Choose A, exit the game and choose B. Both runs use a separate ComparisonProfile, Goodsprings, noon and a fixed sky. Only B requests Vegas materials. Leave screen effects off for this comparison. See [TESTING.md](https://github.com/atomicfire555/NVForever/tree/ee4f23c916e1ced24d2e6feccec4d06f44e8de29/vegas/TESTING.md).
- The separate Vegas_Shaders_for_NVForever_0.1.1.zip is an optional NVForever code mod. For MO2 its files belong under NVForever/CodeMods/vegas-shaders-nvf. Enable it in the launcher. Do not install the engine ZIP as a mod. NVForever cannot load the original xNVSE DLL.

## Scope and provenance

The review covered the submitted 21-file materials patch, both Luau scripts, all four WGSL effects, configuration, comparison tools, affected integration points and packaging. The resulting [45-file change](https://github.com/atomicfire555/NVForever/compare/73f31c7ddb4285e6f588fd205ddf7c9c38b7f49d...ee4f23c916e1ced24d2e6feccec4d06f44e8de29) includes fixes, tests, documentation and the workflow. No unrelated engine subsystem or third-party load order was audited.

- NVForever base [73f31c7d](https://github.com/LootJunkieAzza/NVForever/commit/73f31c7ddb4285e6f588fd205ddf7c9c38b7f49d). All original patch inputs and outputs matched their Git hashes. The final patch applied to clean copies of the 21 changed upstream files. Reverse application and all 45 output comparisons passed.
- Vegas Shaders 1.1.8 [e2fedcb](https://github.com/adeesababa/VegasShaders/commit/e2fedcb97ac6b27ef44bf034d2b0dad95d2146db). The 41-class built-in table is byte-identical to that reference. The first-person fix from the separate 1.1.4 branch was not imported.
- The build workflow uses read-only repository contents, embeds the revision, leaves official reporting disabled and labels the engine UNOFFICIAL. Source and notices accompany the build. Keep the port in the personal fork and follow both projects’ license terms.

## Findings and fixes

| Area | Finding and correction |
| --- | --- |
| Test compilation | Nine explicit surface-key initializers omitted the new Vegas field. Updated all nine and exercised the RTGI key independently. The play and game packages disable implicit library tests, so both run with an explicit --lib. |
| Material isolation | Authored packs could keep a legacy class during a texture swap and receive extra reflection attenuation. Both material paths exclude authored sets and keep the class available if an authored set is later removed. A test now checks the three intended terrain.y accesses and their guards. |
| Draw changes | Recheck skin, eye, hair, foliage, refraction, screen, terrain and blending flags at draw time. Clear unlit copies and report changes made solely by clearing the Vegas rule. Skip redundant desert classification on covered shapes. |
| Material input | Strip a Windows byte-order mark, warn about invalid lines, retain valid entries and fall back to the built-in table for unreadable or classless input. Log after startup. Clamp the converted gloss to match the 2–2048 reference range. |
| Screen effects | Couple the light mask to both air and sun registration and check depth availability. Reset autofocus after loading or long gaps. Keep low-health blur and vignette independent of greyscale and respect zero image-adjust strength. |
| Lens rejection | The [real host](https://github.com/atomicfire555/NVForever/actions/runs/51139528806/job/157931430969) registered only three effects. The [isolated check](https://github.com/atomicfire555/NVForever/actions/runs/51141588462) measured 1,049 statements against a 1,024 limit. Precomputing the same 11 blur offsets and simplifying the comparisons reduced the cost to 937. The limits and sample count are unchanged. |
| Shader equivalence | The first run showed that 163 of 210 declarations moved without any content changes. Compare sorted, complete declarations. Keep statement order and duplicates. The local comparison caught changed, missing and duplicated declarations. |
| Texture streaming test | A [release-mode test](https://github.com/atomicfire555/NVForever/actions/runs/51142833835/job/157943015320) failed at 43.301266 vs 43.30127 pixels, one representable f32 step. The two live sizes must still agree exactly. Only the independent projection may differ by one step. The [fix](https://github.com/atomicfire555/NVForever/commit/ee4f23c916e1ced24d2e6feccec4d06f44e8de29) changes test code only. No runtime texture behavior changed. |

## Verified checks

| Job | Evidence |
| --- | --- |
| [Windows engine](https://github.com/atomicfire555/NVForever/actions/runs/51152738409/job/157977256073) | Built the game and viewer, checked the product name and embedded commit, and launched the game with --help. |
| [Launcher and tools](https://github.com/atomicfire555/NVForever/actions/runs/51152738409/job/157977255188) | Built the launcher and fnvtool. The Windows validator accepted the screen mod. |
| [Materials](https://github.com/atomicfire555/NVForever/actions/runs/51152738409/job/157977255620) | 627 passed, 1 ignored. Includes 8 standalone Rust checks and 619 asset tests. All 200,000 C++ and Rust classifications agreed. |
| [Gameplay](https://github.com/atomicfire555/NVForever/actions/runs/51152738409/job/157977255540) | 5,038 passed, 10 ignored. Explicit play library suite with fixtures. |
| [Game](https://github.com/atomicfire555/NVForever/actions/runs/51152738409/job/157977255727) | 5,791 passed, 5 ignored. Includes the corrected projection assertion, opt-in material behavior and both Goodsprings launch options. |
| [Host and settings](https://github.com/atomicfire555/NVForever/actions/runs/51152738409/job/157977255499) | 33 passed. 32 settings tests plus a targeted host test for four shader keys and finite first-frame parameter arrays of 24, 24, 32 and 32 values. The other 318 host tests were filtered out. |
| [Shaders](https://github.com/atomicfire555/NVForever/actions/runs/51152738409/job/157977255515) | 49 passed. Physical lighting, reflections and Vegas tests. Includes 30 object-pipeline combinations and the software Vulkan comparison. |
| [Package](https://github.com/atomicfire555/NVForever/actions/runs/51152738409/job/158028038437) | Checked SHA-256 sums and ZIP integrity, all four x64 PE headers, schemas, translations, notices, source and the mod files. |

The test summaries report 11,538 passes and zero failures. This counts test executions across suites, including shared helpers. It excludes ignored tests and does not add child-process reruns a second time.

The Lua simulation checked 117 settings, 96 time samples, weather and interior transitions, water, low health, focus and four registration failures. The real Luau host was tested separately. A CPU translation matched the reference formulas to within 3.84 × 10⁻⁷. On Mesa software Vulkan, the isolated shader block ran on 60,000 world surfaces and 60,000 first-person surfaces. Maximum absolute differences were below 1.42 × 10⁻⁶ and 9.18 × 10⁻⁷ respectively, against a 0.0001 tolerance.

The [engine validator](https://github.com/atomicfire555/NVForever/actions/runs/51141976261) reported the same costs for single-sample depth and MSAA. These weights do not measure GPU time.

| Screen pass | Statements out of 1,024 | Texture operations out of 64 |
| --- | ---: | ---: |
| Air | 210 | 2 |
| Sun | 939 | 48 |
| Lens | 937 | 50 |
| Grade | 301 | 2 |

## Artifact integrity

The packaging job checked the final archives on the Windows runner. The prior package was also downloaded and independently checked against the intermediate builds and source. The final revision changed a test only. Its package was verified by CI, with no second local extraction. GitHub reported the following SHA-256 digests for the outer artifact downloads. For the three inner ZIPs, use the separate SHA256SUMS.txt from this run.

| Artifact | SHA-256 |
| --- | --- |
| NVForever-Vegas-UNOFFICIAL-Windows-x64 | 2f4088cf65393e205deaa21ec77c51f5537eb2f57de76bef4eda3403e1e6c7a8 |
| SHA256SUMS | a120bcfa28c58d6b9e9726e2ac5b70dd95334ae4a34bbf69b66f0697165953c9 |

## Test exclusions and warnings

The suite marked 16 tests ignored. Some are helper processes run by a parent test. Others require local assets, built fixtures or timing measurements. Fixture tests deliberately exercise missing or malformed plugin files. The build logs also report warnings in the existing dependencies, including deprecated f32 constants in gilrs and an unused tiny-skia dependency in the game manifest.

| Suite | Ignored test | Reason |
| --- | --- | --- |
| play | codemod_inline_hook_time_is_collected_in_the_current_frame | run after building the M3a Wasm test fixture |
| play | measure_arrival_collision | needs NVF_TRAVEL_TIMING_FIXTURE pointing to a local modded Data fixture |
| play | gameplay_lifecycle_events_round_trip_through_the_code_mod_save_sidecar | run with NVF_M3A_COMPONENT pointing to the compiled M3a fixture |
| play | hello_console_reload_and_save_load_keep_storage_and_reset_instance_state | run with NVF_HELLO_COMPONENT pointing to the compiled Rust hello example |
| play | assisted_policy_child | entered by the owned process-boundary control, never against a user profile |
| play | application_defaults_ignore_original_ini_at_startup_and_live_choices_reach_restore_without_version_uplift | entered only by stewie_profile_controls_run_each_in_a_fresh_process (process-wide mod-file roots) |
| play | current_explicit_profile_source_values_match_actual_critical_rules_without_rewriting_ini | entered only by stewie_profile_controls_run_each_in_a_fresh_process (process-wide mod-file roots) |
| play | loaded_inventory_choices_reach_startup_and_restore_without_importing_conflicting_file_values | entered only by stewie_profile_controls_run_each_in_a_fresh_process (process-wide mod-file roots) |
| play | scheduled_restore_reads_current_settings_at_restart_and_deferred_load | entered only by stewie_profile_controls_run_each_in_a_fresh_process (process-wide mod-file roots) |
| play | script_sound_syncs_on_five_thousand_clones_time | timing, by hand |
| materials | registered_launcher_child_initializes_actual_field | fresh process entered only by repeated_registered_launches_initialize_without_replacing_evidence |
| game | unaided_successor_child | entered only by the owned real-process handoff control |
| game | first_run | entered only by the stand-in launcher above |
| game | new_run | entered only by the first run above |
| game | loaded_turn_assets_keep_accumulation_root_upright | requires local KF files in NVF_TURN_CLIP_DIR and NIF schema in NVF_NIF_SCHEMA |
| game | the_base_game_names_the_ghoul_variant | needs the game's Data folder in NVF_DATA |

## Remaining in-game checks

1. Compare the two Goodsprings views with matched screenshots and logs. Check a gun in full sun and shade, wood, stone, chrome, armour and a dark interior. Check reflections on authored material packs and shimmer while moving. Verify the log reports 41 classes with the built-in table.
2. Compare frame times, process memory and VRAM along the same busy settlement route after a warm-up. No FPS, memory or stability improvement has been measured.
3. Test screen effects separately after the material comparison, including water exit, rain, interiors and loading a save. The default configuration uses all four available shader slots. Disable NVForever sun shafts when using the mod’s god rays, and avoid duplicate sharpening.
4. Indoor metals still depend on NVForever lighting. Texture swaps lack some original mesh signals. The sun path assumes the Mojave climate. The `_rmaos` reader, landscape, skin scattering, water and sky material ports remain outside this build.

For the next iteration, start from the tested revision on vegas-shaders. Keep changes in the personal fork. Use the [workflow](https://github.com/atomicfire555/NVForever/tree/ee4f23c916e1ced24d2e6feccec4d06f44e8de29/.github/workflows/vegas-windows.yml) and [design notes](https://github.com/atomicfire555/NVForever/tree/ee4f23c916e1ced24d2e6feccec4d06f44e8de29/docs/design/vegas-shaders.md).
