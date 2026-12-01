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
