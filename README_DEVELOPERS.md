# Developer notes — VIctory-Sh1t-GPU-NVIDIA

This file is for changing, testing and reviewing the code. For normal use, see
[README.md](README.md). The broader upstream fork's original README is kept at
[docs/README-upstream.md](docs/README-upstream.md).

---

## Scope and ground rules

This repository is a build-tools-only snapshot. It contains Rust source,
scripts, docs and configuration text. It does not contain game files.

Never commit:

- the title executable, DLLs, packages or containers;
- NVIDIA DLSS / Streamline binaries;
- dumped textures, shaders, audio or video;
- saves, logs, caches, screenshots or local config;
- absolute paths from your machine;
- generated patched images.

`cargo xtask policy` is the authoritative check. It was clean at the time this
file was written (`284 files ok`). `.gitignore` is the first line of defence;
the policy check is the second.

The runtime writes everything user-specific under `%LOCALAPPDATA%\victory`.

---

## Build and test

```powershell
cargo check --offline --locked --release -p victory
cargo test  --offline --locked --release -p victory
cargo build --offline --locked --release -p victory
```

Diagnostics build:

```powershell
cargo build --offline --locked --profile diag -p victory --features diagnostics
```

The release executable is `target\release\victory.exe`.

The local branch used for the side repository is `initialisation`, pushed as
`main` to `side`. The old upstream remote is still called `origin`.

---

## Hardware context

Most local measurements were made with:

| Item | Value |
| --- | --- |
| GPU | Quadro T1000 |
| VRAM | 4 GiB |
| Compute capability | 7.5 |
| Tensor Cores | No |
| Driver model | D3D12 host device |
| Console profile | Series S |
| Internal render size | 1280x720 |
| Output size | 1920x1080 |
| Frame cap | 30 fps / 33.333 ms |
| Relay | 1 |
| CPU small buffers | 64 KiB |
| Indirect window / batch | 1 / 2 |

Because the card is compute capability 7.5, Ampere / SM80 / Tensor-specific
changes were deliberately not ported. The title's "ray tracing" in this
runtime is translated compute and BVH emulation, not DXR hardware ray
tracing. A shader-hash skip list affects compute/dispatch work, not DXR calls.

Known-good A/B baseline:

```powershell
.\target\release\victory.exe play '<YOUR TITLE EXE>' `
  --series-s --dlss off --no-framegen-ready --fps 30 --cpu-small-buffers-kib 64 `
  --set VICTORY_SERIES_S_TEMPORAL=1 --set VICTORY_RELAY=1 `
  --set VICTORY_TEXTURE_CACHE_DIR='<CACHE DIR>' `
  --set VICTORY_TEXTURE_CACHE_MODE=off `
  --set VICTORY_INDIRECT_WINDOW=1 --set VICTORY_INDIRECT_BATCH=2 `
  --set VICTORY_KEYS=90-96:W,100-104:Left
```

Do not mix this with the earlier faster-looking
`VICTORY_RELAY=2 --cpu-small-buffers-kib 256` combination. It is a different
measurement set.

`VICTORY_INDIRECT_WINDOW=0` produced a black pub/bar scene locally. The
indirect defaults stay unchanged.

---

## Source map

### Launcher and application

| File | Role |
| --- | --- |
| `apps\victory\src\main.rs` | command-line dispatch, preload entry point |
| `apps\victory\src\play.rs` | launcher defaults, kept switches, renderer 6 gating, F1 restart |
| `apps\victory\src\run.rs` | runtime wiring and GPU setup |
| `apps\victory\src\warm.rs` | shader/pipeline warm-up and final library save |
| `apps\victory\src\native_1440p.rs` | 1440p patch path, kept separate from renderer 6 |

### GPU and shader work

| File | Role |
| --- | --- |
| `crates\victory-gpu\src\texcache.rs` | host-side texture cache (`record` / `read`) |
| `crates\victory-gpu\src\igpu_handoff.rs` | memory handoff / small-buffer path |
| `crates\victory-gpu\src\resource.rs` | allocation, reserve, drop-mips and subresource mapping |
| `crates\victory-gpu\src\texture.rs` | texture upload/detile/cache integration |
| `crates\victory-gpu\src\list.rs` | copy/readback/resolve level mapping |
| `crates\victory-gpu\src\descriptor\host.rs` | SRV mip clamps for shortened textures |
| `crates\victory-gpu\src\shader_cache.rs` | translation cache keys, including NaN scrub |
| `crates\victory-gpu\src\pipeline\known.rs` | known pipeline enumeration and library keys |
| `crates\victory-gpu\src\host.rs` | descriptor wait / relay changes |
| `crates\victory-gpu\src\host\menu.rs` | F1 menu additions |
| `crates\victory-gpu\src\draw.rs`, `shadow.rs` | draw and shadow-path adjustments |
| `crates\victory-shader\src\emit\lower.rs` | NaN scrub in shader emission |

### Scripts and docs

| File | Role |
| --- | --- |
| `scripts\compare-4gb.ps1` | one-switch A/B harness |
| `scripts\rt_off_hashes.txt` | ray/resolve skip hashes |
| `scripts\rt_work_off_hashes.txt` | ray-work skip hashes |
| `docs\dlss.md` | renderer 6, preload and port measurement notes |
| `docs\asset-policy.md` | what may and may not be committed |
| `docs\README-upstream.md` | original upstream README |

---

## Renderer 6 internals

`VICTORY_SERIES_S_TEMPORAL=1` is opt-in and off by default.

- It verifies the exact retail executable before patching.
- The conditional `cmovne` at title+`0x007e9421` is replaced with NOPs, so the
  `mov eax,6` path always wins. Specifically, the NOPs cover only
  `0F 45 C1`.
- The stock 2/3 temporal scale bytes at title+`0x028f1e7e` are checked and
  written as `ab aa 2a 3f`.
- Series S then uses the title's own renderer 6 temporal pass at 1280x720 in a
  1920x1080 output and does not load its FSR4 upscaler.
- The prepared image lives under `images\series-s-temporal` at runtime.
- It is refused on Series X, and with DLSS, frame generation,
  `VICTORY_FSR_PATH=1`, or the 1440p patches.

Local heavy-scene measurement:

| Path | GPU time |
| --- | ---: |
| Stock / FSR4 path | ~289.8 ms/frame |
| Renderer 6 | ~123.0 ms/frame |

Diagnostic attribution:

| Item | Measurement |
| --- | --- |
| Stock FSR4 | ~105.86 ms/frame across 11 passes |
| Renderer 6 FSR4 | 0.00 ms/frame |
| `CS_TAA2_Resolve_dcad0c81_Wrapped` | ~5.18 ms/frame, hash `22f4971293b8fdcc` |

`VICTORY_SERIES_S_540P=1` is a separate 960x540 trial at the same 1920x1080
output. In-game dimensions and performance still need confirmation.

---

## Preload internals

`victory play --preload <title exe> ...` does three things:

1. Translates and caches title shaders.
2. Warms known pipelines in worker processes.
3. Stores eligible early and slow pipelines in the host pipeline library.

It is not the texture cache. It does not record host textures.

Runtime locations:

```text
%LOCALAPPDATA%\victory\cache\shaders
%LOCALAPPDATA%\victory\cache\pipelines
```

Files under `cache\pipelines`:

| File | Meaning |
| --- | --- |
| `warm-done.txt` | pipelines already warmed for the current fingerprint |
| `slow-pipelines.txt` | pipelines that took a second or more |
| `early-pipelines.txt` | pipelines used while the title loads |
| `warm-bad.txt` | pipelines whose worker hung or failed; excluded from retry |

The fingerprint includes the translation settings, driver and program path.
Use the same binary and shader-affecting switches for preload and play. In
particular, `VICTORY_NAN_SCRUB=1` uses a different shader cache key from the
default, even though that switch is not adopted.

A typical first preload on the T1000 machine reported:

```text
25760 shaders in the cache, 225 do not translate
83599 pipelines known, 0 made before, 0 bad; 83599 to make, 8 processes
```

The 225 unsupported shaders are translator limits: containers with no
vertex/pixel/compute/mesh program, wave64 programs without wave32 lowering,
and a few descriptor-read-as-data cases. About 0.9% of the scanned set.

### Sleep and `warm-bad.txt`

If the PC sleeps during preload, workers can be reported as:

```text
pipeline <hash>: hung for 180 s
```

Those hashes are written immediately to `warm-bad.txt`. The current run has
already loaded its bad list and will not retry them mid-run. A future preload
will skip them unless `warm-bad.txt` is cleared. Clearing it is safe if the
hang was caused by sleep, but do not clear real translator failures blindly.

### Final pipeline library

The last step is small. It only rebuilds the union of `early-pipelines.txt`
and `slow-pipelines.txt` that are known and not marked bad.

One observed snapshot:

| List | Unique keys |
| --- | ---: |
| `early-pipelines.txt` | 2,769 |
| `slow-pipelines.txt` | 2,342 |
| overlap | 1,265 |
| union | ~3,846 |

It prints:

```text
into the pipeline library: N pipelines (loading and slow ones), 8 threads
N of N in the pipeline library in X s
```

Budget a few minutes, not the hour-plus of the main warm pass.

---

## Texture cache internals

The texture cache is a host-side cache of detiled texture data. It is not VRAM
pinning and does not reserve card memory.

| Switch | Values | Meaning |
| --- | --- | --- |
| `VICTORY_TEXTURE_CACHE_DIR` | path | where recorded texture files live |
| `VICTORY_TEXTURE_CACHE_MODE` | `off` / `record` / `read` | ignore, populate, or consume the cache |
| `VICTORY_TEXTURE_CACHE_MAX_MB` | MiB, default 512 | disk cap |
| `VICTORY_TEXTURE_CACHE_RAM_MB` | MiB, default 32 | in-process RAM cap |

`record` first, `read` afterwards. `read` on an empty directory does nothing
useful; misses decode normally. The cache variables are in `KEPT`, so they
survive an F1 menu restart.

An observed cache folder contained about 2,383 files / 228 MiB. That is useful
but far from complete. It should not be described as full texture preloading.

---

## Switch reference

All new switches are default off unless listed as an existing launcher
default.

| Switch | Default | Purpose / status |
| --- | --- | --- |
| `VICTORY_SERIES_S_TEMPORAL` | `0` | Renderer 6 patch; measured win; opt-in |
| `VICTORY_SERIES_S_540P` | `0` | 960x540 renderer 6 trial; unconfirmed |
| `VICTORY_TEXTURE_DROP_MIPS` | `0` | Drop largest mips of suitable host textures; no local frame-time win; off |
| `VICTORY_NAN_SCRUB` | `0` | Scrub NaN/infinity colours/image stores; black picture locally; off |
| `VICTORY_LEVELS_ON_DEMAND` | `0` | Mip levels uploaded as needed; not adopted |
| `VICTORY_SKIP_PIPELINES` | empty | Diagnostics-only skip by 16-digit shader hash; local A/B inconclusive |
| `VICTORY_TARGET_RESERVE_PEAK` | `0` | Reserve headroom at peak render-target allocation; promising single run |
| `VICTORY_DYNAMIC_WAIT` | `0` | Retry temporary view-table allocation as relay batches land; slower locally |
| `VICTORY_TEXTURE_CACHE_MODE` | `off` | `record` / `read` host texture cache |
| `VICTORY_INDIRECT_WINDOW` | `1` | Known-good indirect submission window; do not set to `0` |
| `VICTORY_INDIRECT_BATCH` | `2` | Known-good indirect batch size |
| `VICTORY_RELAY` | `1` | Known-good relay mode; do not mix with Relay 2 measurements |
| `--cpu-small-buffers-kib` | `64` | Known-good CPU comparison threshold |

---

## Ported fork work and results

The candidates came from the reported `coolfox-4gb` line, specifically the
reproducible snapshot `b72f3bd9476f745587a674ba5729516137eb1e89`. The exact
binary behind the upstream FPS report was never published, so local results
are not claimed to reproduce it.

### Ray-work / pipeline skip list

- Fork hash lists were copied into `scripts\rt_off_hashes.txt` and
  `scripts\rt_work_off_hashes.txt`.
- All hashes were validated as 16-digit shader hashes.
- Runs with the work list, and with the work + resolve lists, mostly sat at
  intro/menu receipts (`draws=11`). Only a few heavy samples were captured.
- No device removal or missing-texture error appeared, but the result is
  **inconclusive**, not a measured win.
- The full list darkened interiors in a local 720p run; the harness now keeps
  two indirect-light probe GatherCopy shaders when testing ray work.
- `VICTORY_SKIP_PIPELINES` remains diagnostics-only and default empty.

### `VICTORY_TEXTURE_DROP_MIPS=2`

Ported into host texture creation, subresource mapping, descriptor SRV clamps,
copy/readback/resolve paths and the cache key. It drops the largest levels of
suitable 2D host textures so more textures fit the card budget.

Local A/B against renderer 6 baseline:

| Metric | Baseline | Drop mips 2 |
| --- | ---: | ---: |
| Copy time, steady after 120s | 24.5 ms | 19.9 ms |
| Copy traffic, steady after 120s | 65.1 MB | 51.3 MB |
| GPU time | 154.6 ms | 150.9 ms |
| Median frame time | 232.8 ms | 230.4 ms |
| p95 frame time | 244.3 ms | 270.7 ms |

It reduced copy traffic but did not improve frame time, and a green/red colour
flash was observed before the scene settled. **Not adopted.**

### `VICTORY_NAN_SCRUB=1`

Ported into the shader emitter and shader cache key. It scrubs NaNs and
infinities from pixel colours and f32 image stores before blur/temporal passes
can spread them into black blobs.

Local runs showed a dark/pitch-black cutscene with no light anywhere, and
slower median frame time. A warm-cache repeat showed the same visual problem.
**Not adopted.**

### Descriptor dynamic wait

`VICTORY_DYNAMIC_WAIT=1` retries a temporary view table allocation as relay
batches land for up to 25 ms before the existing full settle.

Single local A/B:

| Metric | Baseline | Dynamic wait |
| --- | ---: | ---: |
| Final 8 median | 197.1 ms | 218.5 ms |

Worse locally, so it remains opt-in and off.

### Target reserve peak

`VICTORY_TARGET_RESERVE_PEAK=1` measures the peak render-target allocation and
reserves up to half that peak as extra headroom when the current allocation
equals the peak. Existing reserve caps, texture floors and DXGI budget checks
still apply.

Single local A/B:

| Metric | Baseline | Target reserve |
| --- | ---: | ---: |
| Final 8 median | 261.7 ms | 216.0 ms |

Promising, but it needs repeat runs and visual checks before becoming a
default.

---

## Measurement harness

`scripts\compare-4gb.ps1` runs two variants back-to-back on the same title,
save and settings file.

```powershell
$exe = '<YOUR TITLE EXE>'
.\scripts\compare-4gb.ps1 -Candidate TargetReserve -Exe $exe
.\scripts\compare-4gb.ps1 -Candidate DynamicWait -Exe $exe
```

Candidates:

| Candidate | Switch under test |
| --- | --- |
| `OnDemand` | `VICTORY_LEVELS_ON_DEMAND=1` |
| `HalfResolution` | `VICTORY_SERIES_S_540P=1` |
| `RayTracingWork` | skip remaining BVH/ray-work hashes |
| `TextureWait` | disable `VICTORY_TEXTURE_NO_WAIT` |
| `TargetReserve` | `VICTORY_TARGET_RESERVE_PEAK=1` |
| `DynamicWait` | `VICTORY_DYNAMIC_WAIT=1` |

The harness:

- uses renderer 6, Series S, no DLSS, no frame generation, 30 fps;
- uses Relay 1, 64 KiB CPU buffers, indirect window 1 / batch 2;
- leaves the texture cache off and port switches at defaults;
- sends startup Enter presses (controller A), optionally scripted movement;
- waits for the first frame report with at least 500 draws;
- measures for 180 seconds by default;
- saves command lines, stdout, stderr and logs under `target\4gb-ab`.

Run one candidate at a time. Keep the same save and camera path.

---

## Review checklist before enabling a switch by default

1. `cargo check`, `cargo test` and a release build pass.
2. `cargo xtask policy` reports no forbidden files.
3. Same binary, same save, same camera path, same settings in both runs.
4. Frame time, p95, GPU time, copy traffic and dropped draws all recorded.
5. No device removal, missing textures, copy-skip errors or null-view spikes.
6. Visual check at scene changes, HUD, moving camera and the pub/bar scene.
7. At least two repeat runs, including a warm-cache run where relevant.
8. Default remains off until the win repeats and the picture is correct.

Visual correctness beats frame time. A faster black scene is not a win.

---

## Known limitations

- This is an experiment tree, not a finished port.
- Renderer 6 is a verified binary patch and is opt-in for a reason.
- Low-VRAM behaviour depends on scene, save state, driver and cache warmth.
- Preloading is slow; interrupted runs can leave `warm-bad.txt` entries.
- Shader preload and texture cache are separate mechanisms.
- No Ampere/SM80/Tensor-specific work is included.
- VRAM pinning and mip-prefix experiments were deferred.
- The upstream fork's published FPS numbers do not apply to this snapshot.

---

## Further reading

- [README.md](README.md) — user-facing guide.
- [docs/README-upstream.md](docs/README-upstream.md) — original upstream README.
- [docs/dlss.md](docs/dlss.md) — renderer 6 and port measurement notes.
- [docs/asset-policy.md](docs/asset-policy.md) — commit policy.
- [docs/findings.md](docs/findings.md) — upstream measurements.
- [docs/README-foxhound.md](docs/README-foxhound.md),
  [docs/README-fxceless.md](docs/README-fxceless.md) — base-project notes.
