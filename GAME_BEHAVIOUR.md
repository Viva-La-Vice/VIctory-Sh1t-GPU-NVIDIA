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
