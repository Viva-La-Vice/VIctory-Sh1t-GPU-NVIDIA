# VIctory-Sh1t-GPU-NVIDIA

> **A developer tool.** This build runs Xbox Series titles on low-spec NVIDIA GPUs (GTX 1060 6 GB, T1000 4 GB, and similar). **No game files are included**: no game code, assets, keys or dumps. It is not affiliated with or endorsed by Microsoft, NVIDIA or any publisher.
>
> **No titles, anywhere.** No file, commit message, issue or pull request in this project may name a copyrighted title, its publisher, its characters or its places. Contributions that do are not accepted. See [AGENTS.md](AGENTS.md) and [docs/asset-policy.md](docs/asset-policy.md).

## Purpose

This is a **low-spec port of VIctory** — the Xbox Series compatibility layer for Windows. It collects every fix, tweak, and optimisation that helps VIctory run on entry-level NVIDIA cards with 4–6 GB VRAM into one working build.

The work is done by studying other people's VIctory forks and ports, working out what they changed and why it helps, and re-implementing or adapting the useful parts here.

**Target hardware:** GTX 1060 6 GB, T1000 4 GB, GTX 1650 4 GB, GTX 1660 6 GB  
**Target resolution:** 720p internal / 1080p output (Series S renderer 6)  
**Target frame rate:** 30 fps sustained

## What this build enables

| Feature | Switch | Status |
|---------|--------|--------|
| **Zero-copy page pool** (in-place staging) | `VICTORY_INPLACE=2` | ✅ Working |
| **Shared heap allocator** (constants, CBs) | `VICTORY_SHARED_HEAP=1` | ✅ Working |
| **GPU detile (compute fallback on Pascal)** | `VICTORY_GPU_DETILE=1` | ✅ Working |
| **Indirect merge & batch** | `VICTORY_INDIRECT_MERGE=1` `VICTORY_INDIRECT_BATCH=2` | ✅ Working |
| **Level-of-detail on demand** | `VICTORY_LEVELS_ON_DEMAND=1` | ✅ Working |
| **Texture working-set eviction** | `VICTORY_TEXTURE_EVICT=1` `VICTORY_TEXTURE_SOFT_MB=2600` | ✅ Working (limited by in-flight refs) |
| **THIN translation to title threads** | `VICTORY_THIN_ALL=1` | ✅ Working |
| **VRAM ledger (per-category breakdown)** | `VICTORY_VRAM_LEDGER=1` | ✅ Working |
| **Async compute queue** (Pascal) | `VICTORY_ASYNC_COMPUTE=1` | ✅ Implemented |
| **Shader model cap for Pascal** | `VICTORY_SHADER_MODEL=61` | ✅ Implemented |
| **Working set residency priority** | `VICTORY_RESIDENCY_PRIORITY=1` | ✅ Implemented |

## Low-spec switches (recommended baseline)

Add these to `%LOCALAPPDATA%\victory\victory-settings.txt` or use `run_lowspec.cmd`:

```cmd
VICTORY_INPLACE=2
VICTORY_INDIRECT_MERGE=1
VICTORY_INDIRECT_BATCH=2
VICTORY_GPU_DETILE=1
VICTORY_LEVELS_ON_DEMAND=1
VICTORY_SHARED_HEAP=1
VICTORY_TEXTURE_EVICT=1
VICTORY_TEXTURE_SOFT_MB=2600
VICTORY_THIN_ALL=1
VICTORY_VRAM_LEDGER=1
VICTORY_ASYNC_COMPUTE=1
VICTORY_SHADER_MODEL=61
VICTORY_RESIDENCY_PRIORITY=1
VICTORY_SERIES_S=1
VICTORY_RES=720
VICTORY_DLSS=0
VICTORY_FRAMEGEN=0
```

Ray tracing is not built into this port: the DXR, RayQuery, BVH and
acceleration-structure paths were removed. `VICTORY_RT_*` and
`VICTORY_RAYTRACING` switches are ignored.

## Quick start

1. **Download** `victory.exe` from the [latest release](https://github.com/Viva-La-Vice/VIctory-Sh1t-GPU-NVIDIA/releases) (or build from source).
2. **Place it** next to your own dump of the Xbox Series title (`game_scarlett_master.exe`).
3. **Run** `run_lowspec.cmd` (or `victory.exe --series-s --res 720`).
4. **Press Enter/A** at the menu to enter the game.
5. **Check logs** at `%LOCALAPPDATA%\victory\logs\` for `vram ledger:` output.

## Building from source

```powershell
git clone https://github.com/Viva-La-Vice/VIctory-Sh1t-GPU-NVIDIA
cd VIctory-Sh1t-GPU-NVIDIA
cargo build --release -p victory-gpu
```

Requires: Rust (stable), Visual Studio Build Tools with "Desktop development with C++".

## Current bottlenecks (known)

| Bottleneck | Cause | Mitigation |
|------------|-------|------------|
| **4 GB VRAM overflow** (prison scene ~5.1 GB) | Windows pages over PCIe → 400 ms frames | GTX 1060 6 GB fits; on 4 GB cards: drop top mip, alias RTs, cap in-flight lists |
| **Double residency** | Title memory + host copy + card copy | `VICTORY_INPLACE=2` eliminates host copy for page pool |
| **256 in-flight pinned resources** | Texture eviction blocked by GPU refs | Cap in-flight lists; residency priority for working set |
| **Copy-back overhead** | Card → host copies each frame | `VICTORY_SHARED_HEAP=1` for constants; relay for card-written buffers |

## VRAM ledger output

With `VICTORY_VRAM_LEDGER=1`, the log prints every 10s:

```
vram ledger: budget 3935 MB, used 4120 MB, shared 1200 MB |
  textures: blocks 1800 MB, held 950 MB, free 50 MB |
  staging 120 MB | uploads 80 MB | shared heap 40 MB |
  render targets 320 MB | card copies 450 MB (refused 60 MB) |
  inplace 200 MB
```

Use this to identify the largest consumers and target fixes.

## Launcher cache note

The launcher caches `victory-gpu.dll` at `%LOCALAPPDATA%\victory\cache\images\`. **Clear it before each rebuild:**

```cmd
del %LOCALAPPDATA%\victory\cache\images\*.dll
```

## Documentation

- [AGENTS.md](AGENTS.md) — Working rules, folder layout, documentation duties
- [docs/architecture.md](docs/architecture.md) — How the frame pipeline fits together
- [docs/asset-policy.md](docs/asset-policy.md) — No game assets in the repo
- [GAME_BEHAVIOUR.md](GAME_BEHAVIOUR.md) — Game memory/streaming findings
- [XBOX_SYS_BEH.md](XBOX_SYS_BEH.md) — Xbox system API behaviour findings
- [GAME_BEH.md](GAME_BEH.md) — Quick reference summary

## Upstream credits

Based on [VIctory](https://github.com/Marvisak/VIctory) (GPL-3.0-or-later) and community forks:
- [foxhound](https://github.com/readmet3xt-lab/foxhound)
- [fxceless](https://github.com/fxceless/victory-fork)
- [skornuta/victory-memory-stack](https://github.com/skornuta/victory-memory-stack)
- [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)

See commit messages for specific sources and licences.

## Reporting issues

Attach **both** logs from the failing run:
1. Play log: `%LOCALAPPDATA%\victory\logs\victory-nvidia-play-*.log`
2. Crash log: `%LOCALAPPDATA%\VIctory\data\7952987A\crashes.log`

Include: GPU model, VRAM, Windows version (10/11), and which switches were active.