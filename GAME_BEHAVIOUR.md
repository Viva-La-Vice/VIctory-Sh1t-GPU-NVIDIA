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
