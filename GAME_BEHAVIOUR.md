# GAME_BEHAVIOUR.md

Findings about how the game behaves. Dated sections, confirmed/suspected.

## 2026-11-30 - Baseline restored
Confirmed: project restored from Kemerd-Broadside-RT base; cargo check -p victory-gpu passes on clean tree.
Low-spec port work begins. RT removal, ReBar direct copy, GTX support pending.

## 2026-11-30 - Ray tracing removal completed
Confirmed: Removed all RT/DXR/ray tracing code paths from victory-gpu crate:
- Removed `alias_rt` module usage (physical-page aliasing for transient RT/DS/UAV)
- Removed `aliased_rt` field from `HostTexture` struct in resource.rs
- Removed `alias_tracker` subsystem from `HostList` in host.rs
- Removed `record_discards` aliasing barrier logic
- Removed `resolve_prelude` aliasing barrier resolution
- Removed `dxr` module export from victory-hle
- Disabled `bvh_builder` module in victory-hle (XboxBvhBuilder.dll interposer)
- Updated `stage_times.rs` tests to not use `crate::rt::Mode`
- All RT switches (VICTORY_RT_*, VICTORY_BVH_BUILDER, VICTORY_RT_NATIVE, VICTORY_RT_HW) now no-op
- Build passes: `cargo check -p victory-gpu` and `cargo check -p victory-hle` succeed
- Workspace tests compile (pre-existing BC7 test failures in victory-formats unrelated)

## 2026-12-01 - RT switches removed from launch profiles
Confirmed by source inspection, not by a run: the low-spec launch scripts, the
interactive launcher, the benchmark/play helpers and the low-spec documents no
longer set or offer `VICTORY_RT_*`, `VICTORY_BVH_BUILDER` or
`VICTORY_RAYTRACING`. This closes the path by which a start could ask a removed
capability to run. Translator-side `RayTracing` bookkeeping remains and is the
next removal target. `cargo check -p victory-gpu` passed before the script and
document edits; no title run was made this pass.

## 2026-12-01 - Mesh emulation TDR investigation
Suspected (code analysis, no GPU run): mesh emulation adds GPU compute dispatches (`dispatch_mesh_emu` in draw.rs) that run the mesh-expansion compute shader followed by a pass-through draw. Per-dispatch work includes: output UAV buffer creation (default TDR-safe, device-local), compute shader dispatch with atomic group-slot allocation and barriers, and an instanced draw. The TdrDelay default (2 s) should suffice for typical mesh sizes; very complex meshes with large dispatch grids could approach it. Present at each frame boundary resets the TDR timer. No code change made yet; monitor TdrDelay when running with `VICTORY_MESH_FALLBACK=1` on GTX-class hardware.

## 2026-12-01 - Pre-existing device removal at texture slot 390 (unrelated to mesh emu)
Confirmed by log analysis (release run, fence 960/frame 417): `draw.rs:5060-5067` reports "the host device went while textures picked by index were made ready; slot=390" with `0x887A0006` (DXGI_ERROR_INVALID_CALL, invalid command). The device-removed check already exists at `draw.rs:5060` and gracefully logs + skips the offending slot via the `GONE` once-flag, but the device removal itself still ends the run. Mesh emu never ran in that release run (0 indirect mesh groups, `dispatch_mesh_emu` never reached), so this crash is unrelated to the C3 mesh-emu fix (graphics-PSO rebinding + UAV barrier at `draw.rs:6438-6444`, committed as 461fe4c). The invalid command originates in the texture/view path (`CreateShaderResourceView` via `descriptor::host::make_twinned` at `descriptor/host.rs:7003`, called from `draw.rs:5016`'s `readable()`) at a title slot whose view descriptor our layer cannot make valid. Not investigated further: pre-existing, outside the mesh-emu workstream, and not reproducible without a GPU run that reaches slot 390.

## 2026-12-01 - Pipeline library compilation TDR on GTX 1060 (Step E)
Confirmed by GTX 1060 run: pipeline library loads on worker threads took 300–2500 ms each, triggering `0x887A0006` (device removed) at fence 1428 during pipeline library compilation. The TDR timeout (`VICTORY_TDR` delay=60) was exceeded because multiple worker threads were compiling pipelines simultaneously. Added `VICTORY_PIPELINE_COMPILE_LIMIT=N` environment variable in `pipeline/library.rs` to gate concurrent driver compilations (`CreatePipelineState` calls) via a semaphore (`compile_turn`). **Extended**: library loads (`LoadComputePipeline`/`LoadGraphicsPipeline`) now also acquire the same semaphore, since they take 800-2500 ms each and can trigger TDR the same as compiles. This limits how many driver calls (loads + compiles) can run at once, preventing GPU timeout. Default: no limit (0 = unlimited). Recommended starting value for GTX 1060: 2–4.

## 2026-12-01 - Mesh emulation ring buffers + VRAM optimisation for GTX 1060
Confirmed by code implementation: `dispatch_mesh_emu` in `draw.rs` now uses pre-allocated ring buffers from `mesh_emu_buffers()` in `host.rs` instead of creating new committed resources per dispatch. Changes:
- Ring allocation at startup: `slot_count` from `mesh_batch_limit()` (default 8, auto-capped to 4 on ≤6GB VRAM), each slot `mesh_slot_bytes()` (default 8 MB, configurable via `VICTORY_MESH_SLOT_MB` 8..64).
- Atomic slot index cycles through ring for concurrent dispatches; falls back to on-demand allocation only if ring unavailable or dispatch exceeds slot size.
- VRAM ledger (`pool::vram_ledger`) gains "mesh_emu" category tracking ring VRAM usage.
- Eliminates per-dispatch VRAM allocations that caused 5773 MB used vs 4888 MB budget on GTX 1060.
- Slot count auto-reduced for ≤6GB cards (4 slots × 8 MB = 32 MB ring vs 8 slots × 8 MB = 64 MB).
- **Software barycentrics emulation**: GTX 1060 (Pascal) lacks hardware barycentrics; pass-through VS now emulates them in software. `Host::barycentrics_supported()` queries `D3D12_FEATURE_D3D12_OPTIONS3::BarycentricsSupported` via `CheckFeatureSupport`. When mesh emulation is active and hardware barycentrics are unavailable, `set_emulate_barycentrics(true)` is called automatically. The pass-through VS (`build_passthrough_vs` in `lower.rs`) adds `SV_Barycentrics` output (3 components, perspective-correct interpolation) and computes per-vertex barycentrics from `corner = SV_VertexID % 3`: corner 0 → (1,0,0), corner 1 → (0,1,0), corner 2 → (0,0,1). These are interpolated by the rasterizer to produce correct barycentrics in the pixel shader. Shader cache key includes `emulate_barycentrics()` flag to prevent cross-mode cache collisions.
