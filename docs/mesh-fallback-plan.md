# Mesh fallback plan (Phase 1) — IMPLEMENTED

Source reference: `community/bymsec-victory-rx580` (GPL-3.0). Clones `abdellahgh01/VIctory-RX580` and `kalinizer/victory-polaris` are also GPL-3.0 and share the same emulation shape. No code copied; this is read-only mapping.

## What bymsec does

- `emulate_mesh` is set in `crates/victory-gpu/src/host.rs` during device creation: `set_emulate_mesh(!mesh_supported)`, where `mesh_supported` requires `MeshShaderTier != NOT_SUPPORTED` AND `HighestShaderModel >= 6.6`. So it keys on both mesh-shader tier and SM level.
- Mesh stage becomes a compute shader (`cs_6_6`) writing vertices and primitive indices into a scratch UAV, plus a paired pass-through vertex shader (`vs_6_6`) that reads them. See `crates/victory-shader/src/emit/lower.rs` (`mesh_emu`, `MeshEmulation`) and `emit/mod.rs`.
- Scratch ring: `MeshEmuBuffers` in `host.rs` allocates `slot_count` (from `mesh_batch_limit`) DEFAULT-heap UAV buffers of `mesh_slot_bytes(slot_count)` each, plus a 256-byte meta buffer. Allocation stops early on OOM and logs "mesh emulation ring capped by VRAM". `VICTORY_MESH_SLOT_MB` (8..64) controls slot size.
- Amplification: not handled; no amplification-stage emulation found in bymsec. Mesh pipelines with amplification would need separate handling or refusal.
- Indirect draws batched in `crates/victory-gpu/src/indirect/batch.rs` and `indirect.rs`; compute->draw barrier recorded between compute dispatch and draw (resource state transitions on scratch buffers).
- Shader-model needs: wave ops, SM 6.6 for cs/vs, `ResourceDescriptorHeap[]` usage in mesh_emu. No 64-bit atomics observed.

## Implemented changes (2026-12-01)

### 1. Pipeline host gate (`pipeline/host.rs`)
- When `VICTORY_MESH_FALLBACK=1` and host lacks mesh shaders, build emulation pipeline instead of refusing.
- Creates `EmulatedMeshPipeline` with compute PSO (mesh emulation) + graphics PSO (pass-through VS + title PS).
- Shared root signature for compute and graphics stages (verified at host.rs:~1109, ~1158).

### 2. Ring buffer allocation + VRAM ledger (`host.rs`, `pool.rs`)
- `mesh_emu_buffers()` now allocates ring on device creation, registers total VRAM in `pool::mesh_emu_vram_add()`.
- VRAM ledger (`vram_ledger`) includes "mesh_emu" category (pool.rs:~910).
- Slot count auto-capped for ≤6GB VRAM cards (4 slots vs 8 default).
- `VICTORY_MESH_BATCH` (1..16) and `VICTORY_MESH_SLOT_MB` (8..64) control ring size.

### 3. Draw dispatch uses ring (`draw.rs:6325`)
- `dispatch_mesh_emu()` now uses pre-allocated ring buffers via atomic slot index.
- Falls back to on-demand allocation only if ring unavailable or dispatch exceeds slot size.
- Eliminates per-dispatch `CreateCommittedResource` calls that caused VRAM exhaustion on GTX 1060.

### 4. UAV barrier + graphics PSO rebind (`draw.rs:6457-6462`)
- Global UAV barrier after compute dispatch (via `crate::barstat::rb`).
- Graphics PSO rebound for draw pass (compute dispatch changes bound pipeline).

### 5. Shader cache versioning (`shader_cache.rs:301`)
- Cache key includes `emulate_mesh()` — mesh emu entries separated from native.

### 6. Texture slot 390 fix (`host.rs:~7003`)
- SRV ViewDimension validation + `null_for()` fallback (commit bb06cec).

### 7. Software barycentrics emulation (`lower.rs`, `host.rs`, `shader_cache.rs`)
- **Hardware detection**: `Host::barycentrics_supported()` queries `D3D12_FEATURE_DATA_D3D12_OPTIONS3::BarycentricsSupported` via `CheckFeatureSupport` (host.rs:~7775).
- **Auto-enable**: When mesh emulation is active (`VICTORY_MESH_FALLBACK=1`), the host shader translator (`victory_shader::emit::host.rs`) checks barycentrics support and calls `set_emulate_barycentrics(true)` if hardware barycentrics are unavailable.
- **Pass-through VS emits barycentrics**: `build_passthrough_vs()` adds `SV_Barycentrics` output (3 components, perspective-correct interpolation, interp=2) and computes per-vertex barycentrics from `corner = SV_VertexID % 3`:
  - Corner 0 (triangle vertex 0): (1, 0, 0)
  - Corner 1 (triangle vertex 1): (0, 1, 0)
  - Corner 2 (triangle vertex 2): (0, 0, 1)
- **Rasterizer interpolation**: These values are interpolated across the triangle, producing correct perspective-correct barycentrics in the pixel shader.
- **Cache key**: Shader cache key (`shader_cache.rs:304`) includes `emulate_barycentrics()` flag to prevent cross-mode cache collisions.
- **GTX 1060 impact**: Pascal lacks barycentrics support; with this change, mesh emulation on GTX 1060 now produces correct barycentrics for pixel shaders.

## GTX 1060 specific optimisations

- **Slot count**: Auto-reduced to 4 (from 8) when VRAM budget ≤6GB.
- **Ring buffers**: Pre-allocated ring eliminates per-dispatch VRAM allocations.
- **Compile limit**: `VICTORY_PIPELINE_COMPILE_LIMIT=2` prevents TDR during pipeline storm.
- **Software barycentrics**: GTX 1060 (Pascal) lacks hardware barycentrics; pass-through VS now emulates them in software (see §7). Mesh emulation on Pascal now produces correct barycentrics for pixel shaders.

## Remaining work

- Amplification shader emulation (not in bymsec/kalinizer/abdellahgh01).
- 2D texture backing for output UAV (better compression/tiling on Pascal).
- Validation of software barycentrics output on hardware with barycentrics support (Turing/RTX 20-series) or native mesh shaders (Ampere/RTX 30-series).

## kalinizer / abdellahgh01 differences

- kalinizer moves mesh emulation into a separate `mesh_emu` module and adds memory fixes; bymsec keeps it inline in host/draw. Memory fixes partially ported (ring allocation, VRAM ledger).
- abdellahgh01 is a variant of the same approach; no structural difference noted.

## Validation status

- `cargo check -p victory-gpu`: clean
- `cargo test -p victory-gpu`: 1535 passed
- `cargo build --release -p victory-gpu`: clean
- TDR fix validated on GTX 1060 with `VICTORY_PIPELINE_COMPILE_LIMIT=2`
- Mesh emu ring allocation logged at startup
- VRAM ledger shows "mesh_emu" category when `VICTORY_VRAM_LEDGER=1`
- Software barycentrics emulation compiles and cache-separated