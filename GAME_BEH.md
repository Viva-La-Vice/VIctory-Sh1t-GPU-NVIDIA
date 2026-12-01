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
- Mesh emulation (C2c/C3): compute + pass-through draw path for MeshShaderTier==0 hosts, gated behind `VICTORY_MESH_FALLBACK`. Cache key includes `emulate_mesh()` state to prevent cross-device cache contamination.
- TDR (E): `tdr::log()` reads TdrLevel/TdrDelay/TdrDdiDelay at device creation. Default TdrDelay (2 s) should suffice for mesh emulation dispatches; monitor on GTX hardware with `VICTORY_MESH_FALLBACK=1`.
