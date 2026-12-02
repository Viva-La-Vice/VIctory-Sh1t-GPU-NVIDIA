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
- TDR (E): `tdr::log()` reads TdrLevel/TdrDelay/TdrDdiDelay at device creation. Default TdrDelay (2 s) should suffice for mesh emulation dispatches; monitor on GTX hardware with `VICTORY_MESH_FALLBACK=1`.
- Pipeline library compilation TDR on GTX 1060 (Step E): worker threads compiling pipelines simultaneously (300–2500 ms each) exceeded 60s TDR timeout. Added `VICTORY_PIPELINE_COMPILE_LIMIT=N` in `pipeline/library.rs` to gate concurrent `CreatePipelineState` calls via semaphore. **Extended: library loads (`LoadComputePipeline`/`LoadGraphicsPipeline`) also gated by same semaphore (800-2500 ms each).** Recommended: 2–4 for GTX 1060.
- Known pre-existing crash (unrelated to mesh emu): device removal `0x887A0006` at texture slot 390 in the texture/view path (`draw.rs:5060-5067`, `descriptor::host::make_twinned` at `descriptor/host.rs:7003`). Error handling logs + skips the slot, but device removal still ends the run. Not investigated further; outside the mesh-emu workstream.
- 2026-12-02: Tree was at revert a80961c (async compute reverted). Restored mesh-emu ring buffer (cached, 4 slots on <=6 GB, in VRAM ledger), software barycentrics (pass-through VS emits SV_Barycentrics by SV_VertexID%3; cache key + startup audit log), and kept mesh compute synchronous/inline (no cross-queue stale-input race). cargo check clean; shader_cache+pool tests pass. 3 victory-shader emit tests fail identically on clean a80961c baseline (pre-existing Pascal mesh-emu compute bug: storeVertexOutput invalid in cs_6_6). VICTORY_PIPELINE_COMPILE_LIMIT confirmed to gate the title path via library::pipeline; dropped-draws line already per-frame.- 2026-12-02: Mesh stage fix: lower() took self.s.mesh unconditionally, so a hardware mesh program was emitted as cs (invalid, 0x80070057); now only taken when emulating. Emulation compute writes vertex/primitive outputs to the mesh-emu UAV; primitive index export skipped (prologue wrote it). 3 emit tests fixed; victory-shader lib suite 617 passed (was 614/3 failed). Not run in the game.