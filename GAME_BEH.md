# GAME_BEH.md

Quick reference of game findings.

- Baseline: Series S renderer 6, 720p/1080p, RT/DLSS/FG off.
- 0.6 diffuse ambient lighting reference.
- Prison scene (bunk rails) regression check.
- RT removed: all DXR/RayQuery/BVH/acceleration-structure code stripped from victory-gpu.
- alias_rt physical-page aliasing removed.
- XboxBvhBuilder.dll interposer (bvh_builder) disabled.
- RT switches removed from launch profiles and no longer offered by the launcher; ignored if set.
- Target: non-RT rendering on GTX/low-spec hardware.
