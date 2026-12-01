# Mesh fallback plan (Phase 1)

Source reference: `community/bymsec-victory-rx580` (GPL-3.0). Clones `abdellahgh01/VIctory-RX580` and `kalinizer/victory-polaris` are also GPL-3.0 and share the same emulation shape. No code copied yet; this is read-only mapping.

## What bymsec does

- `emulate_mesh` is set in `crates/victory-gpu/src/host.rs` during device creation: `set_emulate_mesh(!mesh_supported)`, where `mesh_supported` requires `MeshShaderTier != NOT_SUPPORTED` AND `HighestShaderModel >= 6.6`. So it keys on both mesh-shader tier and SM level.
- Mesh stage becomes a compute shader (`cs_6_6`) writing vertices and primitive indices into a scratch UAV, plus a paired pass-through vertex shader (`vs_6_6`) that reads them. See `crates/victory-shader/src/emit/lower.rs` (`mesh_emu`, `MeshEmulation`) and `emit/mod.rs`.
- Scratch ring: `MeshEmuBuffers` in `host.rs` allocates `slot_count` (from `mesh_batch_limit`) DEFAULT-heap UAV buffers of `mesh_slot_bytes(slot_count)` each, plus a 256-byte meta buffer. Allocation stops early on OOM and logs "mesh emulation ring capped by VRAM". `VICTORY_MESH_SLOT_MB` (8..64) controls slot size.
- Amplification: not handled; no amplification-stage emulation found in bymsec. Mesh pipelines with amplification would need separate handling or refusal.
- Indirect draws batched in `crates/victory-gpu/src/indirect/batch.rs` and `indirect.rs`; compute->draw barrier recorded between compute dispatch and draw (resource state transitions on scratch buffers).
- Shader-model needs: wave ops, SM 6.6 for cs/vs, `ResourceDescriptorHeap[]` usage in mesh_emu. No 64-bit atomics observed.

## Conflict points vs our tree

- Refusal site: `crates/victory-gpu/src/pipeline/host.rs` ~line 892-896, guarded by `VICTORY_MESH_FALLBACK` (already present, currently no-op warn + refuse).
- Our helper shaders are capped at SM 6.1 (Pascal tweak). The emulation stages need SM 6.6. These must be independent: helper cap stays, emulation compiles at queried SM.
- We already have `mesh_rest.rs` for unbinding mesh pipelines; emulation changes binding flow.
- VRAM ledger (`vram_ledger`) must gain a "mesh_emu" category; slot ring clamped against 6 GB budget.
- Shader cache (`shader_cache.rs`) must version mesh_emu entries.

## kalinizer / abdellahgh01 differences

- kalinizer moves mesh emulation into a separate `mesh_emu` module and adds memory fixes; bymsec keeps it inline in host/draw. Memory fixes worth porting later (heap pressure handling).
- abdellahgh01 is a variant of the same approach; no structural difference noted in Phase 1.

## Proposed file-by-file changes

1. `crates/victory-gpu/src/pipeline/host.rs` — gate: when `VICTORY_MESH_FALLBACK=1` and host lacks mesh shaders, build emulation pipeline instead of refusing.
2. `crates/victory-gpu/src/host.rs` — device feature query logging (SM, wave range, mesh tier, binding tier); mesh_emu ring allocation behind switch, registered in VRAM ledger.
3. `crates/victory-shader/src/emit/` — mesh_emu lowering already present upstream; port translation hooks.
4. `crates/victory-gpu/src/draw.rs` — dispatch_emulated_mesh + indirect batching + barriers.
5. `crates/victory-gpu/src/indirect/` — batching integration.
6. `crates/victory-gpu/src/shader_cache.rs` — version mesh_emu entries.

## Checkpoint 1

Awaiting approval before edits. Phase 2 (SM audit + logging) is next and requires no edits except logging.
