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

### Build and title locations

| Item | Path |
| --- | --- |
| Title executable (Series X GDK build) | `C:\Users\administrator\Downloads\Free-Test-Dev-XBOX-Build-NOV\game_scarlett_master.exe` |
| VIctory release binary | `<repo>\target\release\victory.exe` |
| VIctory diagnostics binary | `<repo>\target\diag\victory.exe` |
| Copied-save lanes | `C:\Users\administrator\AppData\Local\victory-*-ab-*` |
| A/B receipts | `<repo>\target\4gb-ab\<timestamp>-<pid>\` |
| Default data/cache/settings | `C:\Users\administrator\AppData\Local\victory\{data,cache,victory-settings.txt}` |
| Settings file (default) | `C:\Users\administrator\AppData\Local\victory\victory-settings.txt` |

### Scripts and docs

| File | Role |
| --- | --- |
| `scripts\compare-4gb.ps1` | one-switch A/B harness |
| `scripts\parse-ab-receipt.ps1` | windowed frame-time and counter summary for one receipt |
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
| `VICTORY_AMBIENT_SPECULAR_BOUND` | `0` | Reflections with no scene depth take the light around instead of the sky; picture cleanup, off |
| `VICTORY_BVH_MISS` | `0` | Rays miss every node while the builder is off; fixes purple plants but can darken rooms, off |
| `VICTORY_LEVELS_ON_DEMAND` | `0` | Mip levels uploaded as needed; not adopted |
| `VICTORY_SKIP_PIPELINES` | empty | Diagnostics-only skip by 16-digit shader hash; local A/B inconclusive |
| `VICTORY_TARGET_RESERVE_PEAK` | `0` | Reserve headroom at peak render-target allocation; current isolated T1000 A/B had corrupted textures, so it stays off |
| `VICTORY_NEO_TEXTURE_ADMISSION` | `0` | Opt-in Neo first-upload admission guard; keeps first-time/unknown-size uploads from pushing over the DXGI budget. Measured once on the T1000: no win (queue stayed ~2.2 GB over its line), so it stays off |
| `VICTORY_SLOT_EVICT` | `0` | Free idle host texture copies that descriptor slots still show; opt-in |
| `VICTORY_SLOT_EVICT_PERCENT` | `85` | High percent of the adapter's runtime VRAM budget that starts eviction |
| `VICTORY_SLOT_EVICT_LOW_PERCENT` | high - 10 | Lower percent that stops eviction; hysteresis avoids reupload churn |
| `VICTORY_SLOT_EVICT_MB` | `256` | Cap per sweep, clamped to 16..2048 MiB |
| `VICTORY_DYNAMIC_WAIT` | `0` | Retry temporary view-table allocation as relay batches land; slower locally |
| `VICTORY_TEXTURE_CACHE_MODE` | `off` | `record` / `read` host texture cache |
| `VICTORY_INDIRECT_WINDOW` | `1` | Known-good indirect submission window; do not set to `0` |
| `VICTORY_WINDOW_REUSE` | `1` | Reuse a mirror from the preceding 4 MiB cell for a transient vertex, index, or indirect read when it covers the full range. Persistent descriptors use their existing lookup. |
| `VICTORY_INDIRECT_BATCH` | `2` | Known-good indirect batch size |
| `VICTORY_QUERY_AUDIT` | `0` | Opt-in bounded counters for counted/binary begin, end and resolve traffic; no query behavior change |
| `VICTORY_MEMORY_AUDIT` | `0` | Opt-in bounded room-decision and target-reserve lifecycle counters; no memory behavior change |
| `VICTORY_NATIVE_OCCLUSION` | `0` | Opt-in Windows experimental native counted/binary occlusion on direct lists; off keeps the synthetic visible control. Invalid or unsupported queries stay synthetic. |
| `VICTORY_D3D12_DEBUG` | `0` | Enable the D3D12 debug layer in diagnostics builds for direct-list validation; not a rendering setting. |
| `VICTORY_RELAY` | `1` | Known-good relay mode; do not mix with Relay 2 measurements |
| `--cpu-small-buffers-kib` | `64` | Known-good CPU comparison threshold |
| `VICTORY_BVH_BUILDER` | Off | When off/unavailable, the runtime uses the fixed `0.6` diffuse indoor-light fallback |
| `VICTORY_AMBIENT`, `VICTORY_AMBIENT_AIR` | Removed | Do not reintroduce; diffuse fill is fixed at `0.6` only for the RT-off path |

### Memory evidence counters

The diagnostics memory line, and the periodic release
`memory audit frame=...` line when `VICTORY_MEMORY_AUDIT=1`, print bounded counts
of texture-room decisions (explicit limit, floor, DXGI budget/reserve and
no-budget fallback) and target-reserve lifecycle markers (before world,
first-world pressure, steady, released headroom, phase entries and high-water
targets/kept bytes). These are counters, not per-texture log lines, and do not
change admission behavior. Use `-MemoryAudit` with `scripts\compare-4gb.ps1` to
set the switch and print those lines from a receipt.

### Native occlusion experiment

`VICTORY_NATIVE_OCCLUSION=1` is an opt-in Windows prototype, not a rendering
setting. It records counted/binary occlusion markers and resolves only on the
direct host list, with per-index query type, list identity and list-recording
generation checked before each operation. Held indirect work is flushed before
a marker or resolve. Results land from a mapped readback through the existing
fenced deferred-write path; no thread waits at the resolve. Ambiguous ranges,
other list types, unsupported query kinds, list resets and failed readbacks
keep the synthetic visible control or defer publication, never substituting an
unavailable zero. `VICTORY_QUERY_AUDIT=1` reports bounded eligible, native, unsupported,
rejected and rejection-reason counters without per-query logs, and records the
heap pointer on mark/resolve samples. In diagnostics builds,
`VICTORY_D3D12_DEBUG=1` enables the direct-list debug layer; its messages and
exact allocation HRESULTs are logged. Live T1000 traffic reaches the prototype
as direct-list counted queries, but the title's markers have no host list
behind them, so every eligible operation is counted as rejected and falls back
to synthetic visibility; no measured result is published and the switch stays
off by default. See `docs/FACTS_LEDGER.md` F08 for receipts and caveats.

---

## GTX-compatible indoor light engine

This fork has a functioning GTX-compatible indoor light engine for NVIDIA cards
without usable DXR/BVH ray tracing. It was visually approved on a Quadro T1000
4 GiB (compute 7.5, no Tensor Cores, no DXR/BVH builder) with renderer 6 at
720p, Relay 1, `VICTORY_INDIRECT_WINDOW=1`, `VICTORY_INDIRECT_BATCH=2`, 64 KiB
small CPU buffers, and the fixed host texture cache.

- In `crates\victory-gpu\src\ambient.rs`, `DIFFUSE_LEVEL: f32 = 0.6` is the
  fixed fill. `ambient::on(Role::Resolve | Role::Radiance)` returns
  `!crate::pipeline::builder_runs()`, so the stand-in runs exactly when the
  title's BVH builder is off or unavailable. `ambient::after()` passes
  `(level = 0.0, constant = DIFFUSE_LEVEL)` for those two roles.
- `Role::Miss` remains a separate reflection stand-in: it uses
  `VICTORY_AMBIENT_SPECULAR` (default `1`) and is gated by
  `specular().is_some() && !crate::pipeline::builder_runs()`.
- The old `VICTORY_AMBIENT` and `VICTORY_AMBIENT_AIR` switches were removed
  from `apps\victory\src\play.rs` (`SETTINGS` and `KEPT`), `Play-VIctory.cmd`,
  `scripts\play.ps1`, `scripts\play-foxhound.ps1`, and
  `crates\victory-gpu\src\host\menu.rs`. Do not add them back. The accepted
  visual-probe command used `--set VICTORY_AMBIENT=constant:0.6` before this
  behaviour was forced; that launch override is no longer needed.
- This is a picture-correctness fallback, not a frame-time result. It does not
  change renderer 6, Relay 1, indirect window/batch, the texture cache, card
  budgets, lazy preludes, or the default-off slot eviction.
- The approved level came from a prison-interior visual check on the T1000.
  No Ampere/SM80/Tensor-specific path was tested or ported.

---

## Idle slot eviction

`VICTORY_SLOT_EVICT=1` ports the pair of `victory-memory-stack` changes
`0006` and `0007`. It is a memory experiment, not a frame-time default. The
existing lazy preludes and card budgets are unchanged. GPU detiling and
bindless usage feedback remain deferred.

- `Host::video_memory()` supplies each adapter's own runtime local budget and
  use. There is no vendor, VRAM size or compute-capability gate: any adapter
  that reports a budget can use the feature, and one that reports none makes
  it a no-op.
- Eviction starts only above `VICTORY_SLOT_EVICT_PERCENT` and continues until
  below `VICTORY_SLOT_EVICT_LOW_PERCENT`, at most `VICTORY_SLOT_EVICT_MB` per
  sweep. A texture that returned within the last 60 seconds is protected.
- Table stamps are read through `seen_since`: a texture a draw showed through
  a descriptor table inside the idle window is kept, because its slot already
  shows the old copy and its last-use stamp cannot say it is on screen.
- Slots are nulled and put back in the waiting table before the copy is
  taken. In-flight submissions keep the old D3D12 object alive through the
  retire queue. If the texture is used while its slots are reset, or a title
  slot still shows the copy because its memory was unmapped only moments
  ago, the slots are made again immediately and nothing is dropped.
- The `0007` lock-order fix is mandatory: `let_go_idle()` drops its
  `textures()` guard before calling `slot_evict`, which takes that mutex
  itself. Without the drop, the submitting thread deadlocks on itself.
- The adaptive sweep can ask for a ten-minute idle time when there is room;
  the frame/time ring covers two minutes, so this feature uses the stricter
  two-minute window rather than claiming a frame cutoff it cannot know.

Telemetry is in the `memory of idle slot eviction` line from `copystat`:
copies freed and their MB, slots reset, copies that came back, those back
within two seconds, attempted evictions given up, and the last pass's
evicting/kept/blocked counts.

---

## Lighting-only upstream fixes

Two clean picture fixes were ported from the fresh
`trustno1-coder/VIctory-NVIDIA` clone. Both are opt-in and neither changes the
renderer 6 / Relay 1 / 64 KiB A/B baseline.

- `88e34a4`, `VICTORY_AMBIENT_SPECULAR_BOUND=1`: when `CS_RayMiss` has the
  rays' image among its tables but no depth of the picture, `draw.rs` now
  calls `ambient::without_depth` instead of giving up. A new `BOUND`
  compute pass writes the light around (the gathered points when available,
  otherwise the slow cell mean) into the reflection image. The existing
  screen-space resolve still writes over what it finds. The pass is optional
  at pipeline creation; if it fails to compile the other stand-ins stand.
  Telemetry adds a `without a depth` count to the ten-second reflections line.
- `0721b91`, `VICTORY_BVH_MISS=1`: `emit/intersect.rs` returns a miss for every
  node while `VICTORY_BVH_BUILDER` is off, so a walk cannot read unbuilt
  structure memory. This is in the shader cache key. Upstream reported
  unchanged FPS and greener vegetation, but also slightly darker dim rooms,
  so the launcher default here is `0`. Enable it only for a vegetation check.

The fixed diffuse fallback is documented in “GTX-compatible indoor light
engine” above; these two switches are separate picture fixes. The geometric-mean
and alpha/reflection bound work in Azter's `2653166` was not ported; it mixes
with RT and 8 GB memory tuning. The locally rejected NaN scrub stays off.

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
| `DropMips` | `VICTORY_TEXTURE_DROP_MIPS=2`, using the setting measured in [Dathinel/victory-4gb#3](https://github.com/Dathinel/victory-4gb/issues/3) |
| `RayTracingWork` | skip remaining BVH/ray-work hashes |
| `SmallWindows` | `VICTORY_WINDOW_KB=256` and `VICTORY_WINDOW_TAILS=1`, smaller mirrors of title memory |
| `IdlePools` | `VICTORY_MAX_PRELUDES=32` and `VICTORY_STAGING_KEPT=4`, based on [WASDeKeys/victory-low-end-pc](https://github.com/WASDeKeys/victory-low-end-pc) |
| `TextureWait` | disable `VICTORY_TEXTURE_NO_WAIT` |
| `TargetReserve` | `VICTORY_TARGET_RESERVE_PEAK=1` |
| `DynamicWait` | `VICTORY_DYNAMIC_WAIT=1` |
| `NeoAdmission` | `VICTORY_NEO_TEXTURE_ADMISSION=1` |

The harness:

- uses renderer 6, Series S, no DLSS, no frame generation, 30 fps;
- uses Relay 1, 64 KiB CPU buffers, indirect window 1 / batch 2;
- leaves the texture cache off and port switches at defaults;
- sends startup Enter presses (controller A), optionally scripted movement;
- waits for the first frame report with at least 500 draws;
- measures for 180 seconds by default;
- saves command lines, stdout, stderr and logs under `target\4gb-ab`;
- prints bounded query counters with `-QueryAudit` and memory/admission counters
  with `-MemoryAudit`.

`scripts\parse-ab-receipt.ps1` summarises one receipt on the same
visible-window filter (500+ draws) and adds median, p95, p99, max, the
final-eight median, device-removal/texture-warning counts and the last audit
lines. Pass `-AfterSeconds 90 -BeforeSeconds 150` to match a
`-VisibleStartSeconds 90 -Seconds 60` run:

```powershell
.\scripts\parse-ab-receipt.ps1 -Log target\4gb-ab\<run>\Baseline.log -AfterSeconds 90 -BeforeSeconds 150
```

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
