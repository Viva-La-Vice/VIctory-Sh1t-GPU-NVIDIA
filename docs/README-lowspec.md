# Low-spec VIctory switches reference

Target: GTX 1060 6 GB / T1000 4 GB, 720p internal / 1080p output, 30 fps

## Core switches (enabled by default in `run_lowspec.cmd`)

| Switch | Value | Purpose |
|--------|-------|---------|
| `VICTORY_INPLACE` | `2` | Zero-copy page pool via `OpenExistingHeapFromAddress1` (Win 10 2004+) |
| `VICTORY_INDIRECT_MERGE` | `1` | Merge indirect argument buffers |
| `VICTORY_INDIRECT_BATCH` | `2` | Batch indirect draws |
| `VICTORY_GPU_DETILE` | `1` | Detile textures on GPU (compute fallback on Pascal) |
| `VICTORY_LEVELS_ON_DEMAND` | `1` | Allocate texture mips only when title uses them |
| `VICTORY_SHARED_HEAP` | `1` | Shared cross-adapter heap for constants/CBs |
| `VICTORY_TEXTURE_EVICT` | `1` | LRU texture eviction under pressure |
| `VICTORY_TEXTURE_SOFT_MB` | `2600` | Soft limit for texture working set (MB) |
| `VICTORY_THIN_ALL` | `1` | THIN translation on title threads (all lists) |
| `VICTORY_VRAM_LEDGER` | `1` | Per-category VRAM breakdown every 10s |

## Pascal-specific switches

| Switch | Value | Purpose |
|--------|-------|---------|
| `VICTORY_ASYNC_COMPUTE` | `1` | Separate compute queue for detile/other compute |
| `VICTORY_SHADER_MODEL` | `61` | Cap helper shaders at SM 6.1 (Pascal max) |
| `VICTORY_RESIDENCY_PRIORITY` | `1` | High residency priority for working-set textures |

## Profile switches

| Switch | Value | Purpose |
|--------|-------|---------|
| `VICTORY_SERIES_S` | `1` | Series S renderer (6) — lower internal res |
| `VICTORY_RES` | `720` | 720p internal (with `--res 720to1080` → 1080p output) |
| `VICTORY_DLSS` | `0` | Disable DLSS (no Tensor cores on Pascal) |
| `VICTORY_FRAMEGEN` | `0` | Disable frame generation |

Ray tracing is not in this build. The DXR, RayQuery, BVH and
acceleration-structure paths were removed; `VICTORY_RT_*` and
`VICTORY_RAYTRACING` need not be set.

## Texture streaming (tuned for 4–6 GB VRAM)

| Switch | Value | Purpose |
|--------|-------|---------|
| `VICTORY_TEXTURE_STAGE_MS` | `100` | Max staging time per texture (ms) |
| `VICTORY_TEXTURE_STAGE_MB` | `128` | Staging budget per frame (MB) |
| `VICTORY_TEXTURE_CATCHUP` | `1` | Catch up on missed uploads |
| `VICTORY_TEXTURE_LOOK_ONCE` | `1` | Single look-ahead per texture |
| `VICTORY_TEXTURE_READ_AHEAD` | `1` | Read ahead next predicted textures |
| `VICTORY_RIPE_BLOCKS` | `1` | Prioritize ripe (ready) blocks |

## Memory / residency

| Switch | Value | Purpose |
|--------|-------|---------|
| `VICTORY_ALLOCATOR_TRIM` | `1` | Trim allocator on pressure |
| `VICTORY_BUDGET_PACK` | `1` | Pack allocations into budgets |
| `VICTORY_MEMORY_LEAN` | `1` | Lean memory mode |
| `VICTORY_MEMORY_QUIET` | `1` | Reduce memory logging |
| `VICTORY_CARD_BUFFERS_MIN_KB` | `64` | Minimum card buffer size |
| `VICTORY_HEAP_SYNC_AT_SUBMIT` | `1` | Sync heaps at submit |
| `VICTORY_HEAP_SYNC_FIRST` | `1` | Sync heaps first frame |

## Pipeline / shader

| Switch | Value | Purpose |
|--------|-------|---------|
| `VICTORY_PIPELINE_PIECES` | `1` | Build pipelines from pieces |
| `VICTORY_PIPELINE_PIECES_ONLY` | `graphics` | Only graphics from pieces |
| `VICTORY_PIPELINE_BOOK` | `1` | Use pipeline book |
| `VICTORY_PIPELINE_LOWEST` | `0` | Don't force lowest pipeline |
| `VICTORY_EARLY_DEPTH` | `1` | Early depth-stencil test |
| `VICTORY_SHADER_CACHE_DAYS` | `0` | Keep all cached shaders |

## Diagnostics

| Switch | Value | Purpose |
|--------|-------|---------|
| `VICTORY_FPS_LINE` | `1` | Show FPS line in console |
| `VICTORY_DSTORAGE_STATS` | `1` | DirectStorage stats |
| `VICTORY_FRAME_INTERVAL_US` | `33333` | 30 fps frame interval (33.3 ms) |

## Full command line

```cmd
victory.exe ^
  --series-s ^
  --res 720to1080 ^
  --dlss off ^
  --fg-type auto ^
  --fps 30 ^
  -More @{
    VICTORY_INPLACE='2'
    VICTORY_INDIRECT_MERGE='1'
    VICTORY_INDIRECT_BATCH='2'
    VICTORY_GPU_DETILE='1'
    VICTORY_LEVELS_ON_DEMAND='1'
    VICTORY_SHARED_HEAP='1'
    VICTORY_TEXTURE_EVICT='1'
    VICTORY_TEXTURE_SOFT_MB='2600'
    VICTORY_THIN_ALL='1'
    VICTORY_VRAM_LEDGER='1'
    VICTORY_ASYNC_COMPUTE='1'
    VICTORY_SHADER_MODEL='61'
    VICTORY_RESIDENCY_PRIORITY='1'
    VICTORY_TEXTURE_STAGE_MS='100'
    VICTORY_TEXTURE_STAGE_MB='128'
    VICTORY_TEXTURE_CATCHUP='1'
    VICTORY_TEXTURE_LOOK_ONCE='1'
    VICTORY_TEXTURE_READ_AHEAD='1'
    VICTORY_RIPE_BLOCKS='1'
    VICTORY_ALLOCATOR_TRIM='1'
    VICTORY_BUDGET_PACK='1'
    VICTORY_MEMORY_LEAN='1'
    VICTORY_MEMORY_QUIET='1'
    VICTORY_CARD_BUFFERS_MIN_KB='64'
    VICTORY_HEAP_SYNC_AT_SUBMIT='1'
    VICTORY_HEAP_SYNC_FIRST='1'
    VICTORY_PIPELINE_PIECES='1'
    VICTORY_PIPELINE_PIECES_ONLY='graphics'
    VICTORY_PIPELINE_BOOK='1'
    VICTORY_PIPELINE_LOWEST='0'
    VICTORY_EARLY_DEPTH='1'
    VICTORY_SHADER_CACHE_DAYS='0'
    VICTORY_FPS_LINE='1'
    VICTORY_DSTORAGE_STATS='1'
    VICTORY_FRAME_INTERVAL_US='33333'
  }
```

## Expected VRAM breakdown (prison scene, GTX 1060 6 GB)

```
vram ledger: budget 5500 MB, used 4800 MB, shared 400 MB |
  textures: blocks 2200 MB, held 1100 MB, free 200 MB |
  staging 150 MB | uploads 100 MB | shared heap 50 MB |
  render targets 400 MB | card copies 500 MB (refused 80 MB) |
  inplace 300 MB
```

On T1000 4 GB, `used` exceeds `budget` → Windows pages over PCIe → 400 ms frames.