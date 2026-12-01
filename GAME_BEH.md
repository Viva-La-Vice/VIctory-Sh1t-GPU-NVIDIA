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
- Mesh emulation (C2c/C3): compute + pass-through draw path for MeshShaderTier==0 hosts, gated behind `VICTORY_MESH_FALLBACK`. Cache key includes `emulate_mesh()` state to prevent cross-device cache contamination. C3 fix: graphics PSO bound before `DrawInstanced` (`draw.rs:6457-6462`); UAV barrier after compute dispatch before graphics bind (`draw.rs:6438-6444`). Committed as 461fe4c; not verified under GPU load (mesh emu never triggered in release run).
- **Mesh emu ring buffers (2026-12-01)**: `dispatch_mesh_emu` now uses pre-allocated ring from `mesh_emu_buffers()` (host.rs) instead of per-dispatch allocations. Ring size: `VICTORY_MESH_BATCH` slots (default 8, auto-capped to 4 on ≤6GB VRAM) × `VICTORY_MESH_SLOT_MB` MB (default 8). VRAM ledger tracks "mesh_emu" category. Eliminates VRAM exhaustion on GTX 1060 (was 5773 MB used vs 4888 MB budget).
- **Software barycentrics emulation (2026-12-01)**: GTX 1060 (Pascal) lacks hardware barycentrics. Host detects via `CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS3).BarycentricsSupported`. When mesh emulation active and hardware barycentrics unavailable, pass-through VS emits `SV_Barycentrics` in software: computes per-vertex (1,0,0)/(0,1,0)/(0,0,1) from `SV_VertexID % 3`, rasterizer interpolates to correct perspective-correct barycentrics in PS. Cache key includes `emulate_barycentrics()` flag.
- TDR (E): `tdr::log()` reads TdrLevel/TdrDelay/TdrDdiDelay at device creation. Default TdrDelay (2 s) should suffice for mesh emulation dispatches; monitor on GTX hardware with `VICTORY_MESH_FALLBACK=1`.
- Pipeline library compilation TDR on GTX 1060 (Step E): worker threads compiling pipelines simultaneously (300–2500 ms each) exceeded 60s TDR timeout. Added `VICTORY_PIPELINE_COMPILE_LIMIT=N` in `pipeline/library.rs` to gate concurrent `CreatePipelineState` calls via semaphore. **Extended: library loads (`LoadComputePipeline`/`LoadGraphicsPipeline`) also gated by same semaphore (800-2500 ms each).** Recommended: 2–4 for GTX 1060.
- Known pre-existing crash (unrelated to mesh emu): device removal `0x887A0006` at texture slot 390 in the texture/view path (`draw.rs:5060-5067`, `descriptor::host::make_twinned` at `descriptor/host.rs:7003`). Error handling logs + skips the slot, but device removal still ends the run. Not investigated further; outside the mesh-emu workstream.
- GTX 1060 hardware limitation: lacks barycentrics support → **now mitigated by software barycentrics emulation in pass-through VS**; mesh emulation on Pascal now produces correct barycentrics for pixel shaders.
