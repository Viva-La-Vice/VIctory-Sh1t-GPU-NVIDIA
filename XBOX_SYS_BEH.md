# XBOX_SYS_BEH.md

Findings about Xbox system behaviour reproduced by the layer.

## 2026-11-30 - Baseline restored
Confirmed: baseline builds. See AGENTS.md for memory model and thread rules.

## 2026-11-30 - Ray tracing system behaviour removed
Confirmed: Xbox Series X|S ray tracing (DXR) system APIs removed from compatibility layer:
- `XboxBvhBuilder.dll` (BVH builder) no longer interposed
- DXR acceleration structure builds (bottom/top level) removed
- RayQuery inline ray tracing removed
- Physical-page aliasing for transient RT/DS/UAV (`alias_rt`) removed
- Tier-2 heap aliasing (CreateReservedResource + UpdateTileMappings) removed
- RT-related VICTORY_* switches now no-op (VICTORY_RT_HW, VICTORY_RT_NATIVE, VICTORY_BVH_BUILDER, VICTORY_RT_HW_PLACES, VICTORY_RT_HW_MASK)
- Layer now targets non-RT rendering only (Series S renderer 6 baseline)
- This aligns with low-spec/GTX hardware support goal (no RTX cores required)

## 2026-12-01 - No external switch for the removed system paths
Confirmed by source inspection: the launcher and low-spec profiles no longer
pass ray-tracing switch names to `victory play`, and the benchmark helper no
longer records one. The removed system interfaces therefore cannot be selected
from a start's settings. Confirmed only at the source level; no run was made.

## 2026-12-01 - Windows TDR behavior for mesh emulation
Confirmed (source inspection): `crates/victory-gpu/src/tdr.rs` reads TdrLevel,
TdrDelay and TdrDdiDelay from the registry at host device creation and logs
them; `tdr::log()` is called once in `host.rs` after device creation. TdrLevel
0 (never reset) freezes the PC on a GPU hang; TdrLevel 1 blue screens; TdrLevel
3 (default) recovers via device removal. Mesh emulation dispatches add GPU
compute work that runs within a frame's Present boundary, so the default
TdrDelay (2 s) should be sufficient for typical meshes. Very large dispatch
grids could approach the limit. Suspected: GTX-class hardware running with
`VICTORY_MESH_FALLBACK=1` should monitor TdrDelay and consider raising it if
GPU timeouts occur during complex mesh scenes.
