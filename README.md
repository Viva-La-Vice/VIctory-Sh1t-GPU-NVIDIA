# VIctory-Sh1t-GPU-NVIDIA

**Build tools only. No game files. No title executable. No proprietary assets.**

This repository is a clean, tools-and-notes snapshot of a VIctory-NVIDIA
work tree. It contains Rust source, build scripts, measurement scripts,
documentation and configuration text. You must supply your own legally
obtained copy of the Xbox Series title at runtime. Nothing in this repository
is copied from the game, and the runtime writes settings, saves, logs and
caches outside the repository, under `%LOCALAPPDATA%\victory`.

The name is a joke. The work notes below are not.

---

## What this is

VIctory is a compatibility layer that runs an Xbox Series build of a certain
open-world title natively on Windows from files the user supplies. This fork
is tuned for NVIDIA cards, and this snapshot adds a set of specifically
measured experiments aimed at:

- **4 GB / low-VRAM cards** (locally tested on a Quadro T1000, 4 GiB, compute
  capability 7.5, no Tensor Cores);
- **Series S renderer 6** at 1280x720 internal / 1920x1080 output;
- **host-side texture caching**, without VRAM pinning;
- **shader and pipeline preloading**, so the first play is less erratic;
- **opt-in ports from the `coolfox-4gb` line**, kept off by default;
- **measurement harnesses** that compare one switch at a time on the same
  scene, camera, save and frame interval.

The default behaviour of the upstream fork is deliberately unchanged. Every
new experiment is opt-in. Nothing is enabled just because it was ported.

---

## Golden rules for this snapshot

1. **No game files.** No `.exe`, `.dll`, `.xvd`, `.pak`, dumped textures,
   shader blobs, NVIDIA SDK files, saves, logs or caches are committed. The
   only `.bin` in the tree is the small BCPack constant table already allowed
   by the upstream asset policy.
2. **No secret local paths.** The scripts take paths as arguments or use
   `%LOCALAPPDATA%`. Replace `<YOUR TITLE EXE>` with your own dump path.
3. **No silent default changes.** The renderer 6 patch, mip dropping, NaN
   scrubbing, skip lists, dynamic waits and reserve changes are opt-in.
4. **Measure, do not guess.** Use one release binary, one save, one camera
   path, one scene and one settings set. Record the log and the launch line.
5. **Visual correctness beats a frame time.** Several "faster" changes were
   rejected because they made a cutscene black, flashed colours or dropped
   the camera into a bad state.

---

## Quick start

### Requirements

- Windows 10 or 11.
- Rust via [rustup](https://rustup.rs).
- Visual Studio Build Tools with **Desktop development with C++**.
- A user-supplied Xbox Series title dump (`game_scarlett_master.exe`).
- For DLSS/frame generation only: NVIDIA's own files, fetched separately.
  They are not in this repository.

### Build

```powershell
Set-Location -LiteralPath '.\VIctory-Sh1t-GPU-NVIDIA'
cargo build --offline --locked --release -p victory
cargo test  --offline --locked --release -p victory
```

Diagnostics build, when needed:

```powershell
cargo build --offline --locked --profile diag -p victory --features diagnostics
```

The release executable is written to:

```text
target\release\victory.exe
```

### Launch

Renderer 6, Series S profile, 1280x720 internal / 1920x1080 output, no DLSS,
Relay 1, 64 KiB CPU buffers, and no texture cache:

```powershell
.\target\release\victory.exe play '<YOUR TITLE EXE>' `
  --series-s --dlss off --no-framegen-ready --fps 30 --cpu-small-buffers-kib 64 `
  --set VICTORY_SERIES_S_TEMPORAL=1 --set VICTORY_RELAY=1 `
  --set VICTORY_INDIRECT_WINDOW=1 --set VICTORY_INDIRECT_BATCH=2 `
  --set VICTORY_TEXTURE_CACHE_MODE=off `
  --set VICTORY_KEYS=90-96:W,100-104:Left
```

Add `--preload` before the title executable to warm shaders and pipelines
before play. The first preload can take hours; completed work is reused.

---

## Hardware context

Most of the local measurements were taken with:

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

Because the card is compute capability 7.5, **Ampere / SM80 / Tensor-specific
changes were deliberately not ported**. The title's "ray tracing" in this
runtime is translated compute and BVH emulation, not DXR hardware ray
tracing. Skip lists therefore affect compute/dispatch work, not DXR calls.

---

## The renderer 6 experiment

`VICTORY_SERIES_S_TEMPORAL=1` is the most important opt-in switch in this
snapshot.

- It verifies the exact retail executable before patching.
- The conditional `cmovne` at title+`0x007e9421` is replaced with NOPs, so the
  `mov eax,6` path always wins.
- The stock 2/3 temporal scale bytes at title+`0x028f1e7e` are checked and kept.
- Series S then uses the title's own renderer 6 temporal pass at 1280x720 in
  a 1920x1080 output and does not load its FSR4 upscaler.
- The prepared image lives under `images\series-s-temporal` at runtime.
- It is refused on Series X, and with DLSS, frame generation,
  `VICTORY_FSR_PATH=1`, or the 1440p patches.
- Stock behaviour remains the default.

Measured locally in a heavy scene:

| Path | GPU time |
| --- | ---: |
| Stock / FSR4 path | ~289.8 ms/frame |
| Renderer 6 | ~123.0 ms/frame |

Diagnostic attribution showed stock FSR4 at about **105.86 ms/frame over 11
passes**. With renderer 6, FSR4 was no longer used; the replacement
`CS_TAA2_Resolve_dcad0c81_Wrapped` was about **5.18 ms/frame**.

There is also a separate 540p trial, `VICTORY_SERIES_S_540P=1`, which asks for
960x540 internal at the same 1920x1080 output. It is a different experiment
and still needs in-game confirmation.

---

## Shader and pipeline preload

`victory play --preload <YOUR TITLE EXE> ...` does three things:

1. Translates and caches title shaders.
2. Warms known pipelines in worker processes.
3. Stores eligible early and slow pipelines in the host pipeline library.

It is not the same as the texture cache. It does **not** record host textures.

Runtime locations:

```text
%LOCALAPPDATA%\victory\cache\shaders
%LOCALAPPDATA%\victory\cache\pipelines
```

Important files under `cache\pipelines`:

| File | Meaning |
| --- | --- |
| `warm-done.txt` | pipelines already warmed for the current fingerprint |
| `slow-pipelines.txt` | pipelines that took a second or more |
| `early-pipelines.txt` | pipelines used while the title loads |
| `warm-bad.txt` | pipelines whose worker hung or failed; excluded from retry |

A typical first preload on this machine reported:

```text
25760 shaders in the cache, 225 do not translate
83599 pipelines known, 0 made before, 0 bad; 83599 to make, 8 processes
```

The 225 unsupported shaders are translator limits: containers with no
vertex/pixel/compute/mesh program, wave64 programs without wave32 lowering,
and a few descriptor-read-as-data cases. They are about 0.9% of the scanned
set and do not by themselves mean a device failure.

If the PC sleeps during preload, workers may be reported as:

```text
pipeline <hash>: hung for 180 s
```

Those hashes are written to `warm-bad.txt`. That is a false failure caused by
the sleep, not necessarily a bad pipeline. Clearing `warm-bad.txt` makes a
future preload retry them; the currently running preload has already loaded
its bad list and will not retry them mid-run.

The final pipeline-library step is small compared with the main queue. It
only rebuilds the union of `early-pipelines.txt` and `slow-pipelines.txt`
that are still known and not marked bad. Local counts at one point were about
2,769 early + 2,342 slow, with 1,265 overlap, so roughly 3,800 pipelines.

---

## Texture cache

The texture cache is a **host-side cache of detiled texture data**. It is not
VRAM pinning and does not reserve card memory.

Switches:

| Switch | Values | Meaning |
| --- | --- | --- |
| `VICTORY_TEXTURE_CACHE_DIR` | path | where recorded texture files live |
| `VICTORY_TEXTURE_CACHE_MODE` | `off` / `record` / `read` | ignore, populate, or consume the cache |
| `VICTORY_TEXTURE_CACHE_MAX_MB` | MiB, default 512 | disk cap |
| `VICTORY_TEXTURE_CACHE_RAM_MB` | MiB, default 32 | in-process RAM cap |

`record` first; `read` afterwards. `read` on an empty directory does nothing
useful. A local cache directory contained about 2,383 files / 228 MiB, which
is useful but far from complete; misses still decode normally.

The cache is off by default. It survives the F1 menu restart because the
cache variables are in the kept-variable list.

---

## Opt-in experiment switches

All of these are default off unless listed as an existing launcher default.

| Switch | Default | Purpose / status |
| --- | --- | --- |
| `VICTORY_SERIES_S_TEMPORAL` | 0 | Renderer 6 patch; measured win; opt-in |
| `VICTORY_SERIES_S_540P` | 0 | 960x540 renderer 6 trial; unconfirmed |
| `VICTORY_TEXTURE_DROP_MIPS` | 0 | Drop largest mips of suitable host textures; no local frame-time win; off |
| `VICTORY_NAN_SCRUB` | 0 | Scrub NaN/infinity colours/image stores; black picture locally; off |
| `VICTORY_LEVELS_ON_DEMAND` | 0 | Mip levels uploaded as needed; not adopted |
| `VICTORY_SKIP_PIPELINES` | empty | Diagnostics-only skip by 16-digit shader hash; local A/B inconclusive |
| `VICTORY_TARGET_RESERVE_PEAK` | 0 | Reserve headroom at peak render-target allocation; promising single run |
| `VICTORY_DYNAMIC_WAIT` | 0 | Retry temporary view-table allocation as relay batches land; slower locally |
| `VICTORY_TEXTURE_CACHE_MODE` | off | `record` / `read` host texture cache |
| `VICTORY_INDIRECT_WINDOW` | 1 | Known-good indirect submission window; do not set to 0 |
| `VICTORY_INDIRECT_BATCH` | 2 | Known-good indirect batch size |
| `VICTORY_RELAY` | 1 | Known-good relay mode; do not mix with Relay 2 measurements |
| `--cpu-small-buffers-kib` | 64 | Known-good CPU comparison threshold |

The earlier faster-looking `VICTORY_RELAY=2 --cpu-small-buffers-kib 256`
combination belongs to a different measurement set. Do not mix it into these
A/B runs.

`VICTORY_INDIRECT_WINDOW=0` produced a black pub/bar scene in a local run and
was discarded. The indirect defaults stay unchanged.

---

## Ported fork work: what happened

The candidates came from the reported `coolfox-4gb` line, specifically the
reproducible snapshot `b72f3bd9476f745587a674ba5729516137eb1e89`. The exact
binary behind the upstream FPS report was never published, so measurements
here are local and are not claimed to reproduce that build.

### Ray-work / pipeline skip list

- Fork hash lists were copied into `scripts\rt_off_hashes.txt` and
  `scripts\rt_work_off_hashes.txt`.
- All hashes were validated as 16-digit shader hashes.
- A/B runs with the work list, and with the work + resolve lists, mostly sat
  at intro/menu receipts (`draws=11`). Only a few heavy samples were captured.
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

It reduced copy traffic but did not improve frame time, and the user observed
green/red colour flashing before the scene settled. **Not adopted.** The
switch stays opt-in and off.

### `VICTORY_NAN_SCRUB=1`

Ported into the shader emitter and shader cache key. It scrubs NaNs and
infinities from pixel colours and f32 image stores before blur/temporal passes
can spread them into black blobs.

Local runs showed a dark/pitch-black cutscene with no light anywhere, and
slower median frame time. A warm-cache repeat showed the same visual problem.
**Not adopted.** The switch stays opt-in and off.

### Descriptor dynamic wait

`VICTORY_DYNAMIC_WAIT=1` retries a temporary view table allocation as relay
batches land, for up to 25 ms, before the existing full settle.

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

Available candidates:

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
- leaves the texture cache off and port switches at their defaults;
- sends startup Enter presses (controller A), optionally scripted movement;
- waits for the first frame report with at least 500 draws;
- measures for 180 seconds by default;
- saves command lines, stdout, stderr and logs under `target\4gb-ab`.

Run one candidate at a time. Do not mix settings from earlier faster-looking
runs.

---

## Source tour

### Launcher and application

| File | Role |
| --- | --- |
| `apps\victory\src\main.rs` | command-line dispatch, preload entry point |
| `apps\victory\src\play.rs` | launcher defaults, kept switches, renderer 6 gating, F1 restart |
| `apps\victory\src\run.rs` | runtime wiring and GPU setup |
| `apps\victory\src\warm.rs` | shader/pipeline warm-up and final library save |
| `apps\victory\src\native_1440p.rs` | 1440p patch path, kept separate from renderer 6 |

### GPU work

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

---

## What is deliberately not here

- The title executable or any title DLL.
- NVIDIA DLSS / Streamline binaries.
- Texture dumps, shader dumps, cached images, save games, logs.
- Patched game images; those are generated at runtime from the user's dump.
- Ampere-only/SM80/Tensor-core shader paths.
- VRAM pinning, mip-prefix experiments or renderer-scale 0.5 defaults.
- Any claim that the upstream fork's published FPS numbers apply to this
  snapshot. They do not; the binaries differed.

---

## Known limitations

- This is an experiment tree, not a finished port.
- Renderer 6 is a verified binary patch and is opt-in for a reason.
- Low-VRAM behaviour still depends on scene, save state, driver and cache
  warmth.
- Preloading is slow and can be interrupted, but the final library step is
  much smaller than the main pipeline queue.
- A "no light" or black cutscene after a switch means the switch is wrong for
  that scene, not that the scene is meant to look that way.
- Visual checks are part of the benchmark. Frame time alone is not a pass.

---

## Legal / attribution

This repository contains no game files and is not affiliated with or endorsed
by the title's developer, publisher, NVIDIA, or the upstream projects it is
based on. You need your own legally obtained copy of the title. See the
upstream README and `docs\asset-policy.md` for the original attribution and
licensing notes.

---

# Upstream README and project notes

Everything below this line is the upstream/README material kept for context.
It describes the broader fork and its own history; the sections above describe
this build-tools-only snapshot and the local measurements added here.
# VIctory on NVIDIA

## Quick start: how to run it

**The easy way: one file, nothing to build**

1. Download `victory.exe` from the
   [latest release](https://github.com/trustno1-coder/VIctory-NVIDIA/releases/latest).
2. Put it into the folder of **your own dump** of the title's Xbox Series
   build v1.0.2.1, next to `game_scarlett_master.exe`.
3. Double-click it. Windows may say the publisher is unknown (the file is not
   signed): "More info", then "Run anyway".

- The first start asks once whether to download NVIDIA's DLSS and frame
  generation files (about 70 MB) from NVIDIA's own GitHub. They are NVIDIA's
  and are not part of this program; say no and the game still runs, with its
  own upscaling and no frame generation.
- Nothing is written into your game folder: settings, saves, caches, logs and
  NVIDIA's files are kept under `%LOCALAPPDATA%\victory`.
- You need Windows 10 or 11, 32 GB of RAM or more, an SSD and an NVIDIA
  GeForce RTX card with a recent driver. This repository and its releases
  contain no game files.

**In the game**

- **F1** brings up the settings menu (arrow keys pick and change, Enter does
  it): DLSS, frame generation, frame rate cap and more.
- **F3** shows the stats panel (frame rate, frame generation, draws, GPU and
  memory numbers).

**Building it yourself instead**

Install [Rust](https://rustup.rs) and the
[Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)
with "Desktop development with C++", then in PowerShell:

```powershell
git clone https://github.com/trustno1-coder/VIctory-NVIDIA
cd VIctory-NVIDIA
.\Get-NVIDIA-DLSS.cmd
powershell -ExecutionPolicy Bypass -File scripts\play-nvidia.ps1 -Exe 'D:\Games\MyDump\game_scarlett_master.exe'
```

Put the path to **your** `game_scarlett_master.exe` in the last line. The
first start builds the layer, which takes a few minutes.

Options, requirements in full and the details are under
[How to run it](#how-to-run-it).

A fork of [VIctory](https://github.com/Marvisak/VIctory), a compatibility layer
that runs an Xbox Series title natively on Windows from files **you** supply,
tuned for **NVIDIA RTX** cards.

> **This repository contains no game files, code or assets.** You need your
> own legally obtained copy of the title. It is not affiliated with or endorsed
> by the title's developer or publisher, nor by NVIDIA. See
> [docs/asset-policy.md](docs/asset-policy.md).

## Built from many projects, and from running every one of them

This repository did not come from one place, and the base it stands on today
is the end of a long comparison, not the start of the work. Over several weeks
we built, ran and measured many projects on the same NVIDIA PC: Leonida,
[Marvisak's VIctory](https://github.com/Marvisak/VIctory),
[fxceless's fork](https://github.com/fxceless/victory-fork),
[the 7900 XTX fork](https://github.com/avatarmanz/VIctory-7900XTX),
[Belobug's](https://github.com/Belobug/VIctory-Belobug-AMD),
[DexNom's](https://github.com/DexNom/VIctory),
[CGBJ's cool_fox](https://github.com/codec-d/cool_fox), Kelvaroq's, Neptune,
xcl (another layer for the same title) and then
[foxhound](https://github.com/readmet3xt-lab/foxhound). On each we found what
stopped it on an RTX card, fixed or worked around it, measured the result, and
carried what we learned to the next. Every pull request sent here was built
and run on the same card before it was merged. No single project got here
alone, and choosing the base that runs best was only one result of that work.

### What this fork brings

Not one fix but a long line of them: days of work, much of it around the clock,
across every one of those codebases, more than 300 measured runs on the same
RTX PC, and each fault chased towards its cause before the next build. In rendering, in
speed, in the picture and in simply being able to play it:

**Rendering fixes**

- **Draws no longer skipped on NVIDIA.** NVIDIA caps the view heap below what
  the title asks for; thousands of draws a frame were dropped, the screen
  rarely updated and the character jumped from place to place. The pool of
  descriptor slots was reworked until almost none were.
- **Menus, loading screens and subtitles on Series S**, black until then (the
  interface plane laid over the game), and **faces that move** (their network
  carried through as integers): ported from fxceless's pull requests 1189 and
  927 and made to work on this card.
- **The intro video without flicker**: its frames came out of order.
- **Black blobs gone**: a single bad number from a shader, spread by blur and
  the upscaler into patches on faces and in the air, is caught where it is
  written.
- **White, hazy rooms explained and tamed**: the title's ray tracing was
  running with its structure builder off, so every ray missed. Which passes
  can be left out without filling the picture with rainbow glitter was worked
  out pass by pass.
- **The ray-tracing structure builder running on NVIDIA**, on CGBJ's renderer:
  the draws dropped for it went from thousands a frame to one.
- **White-outs with black holes further into the game** followed up in frames
  captured in play: thousands of draws a frame were being dropped there for
  that same missing structure.

**Speed**

- **Memory compares moved to the card**: 11 to about 22 frames a second on the
  base of the time.
- **Settings measured, not guessed**: one switch at a time, on the same scene,
  run after run.
- **The base itself chosen by measurement**: the same rooms went from 15-17
  frames a second to 26-30, at a higher resolution.
- **The 30 frames a second were the title's own frame interval**, not the
  layer's limit: found, and lifted.

**Picture and frames**

- **DLSS in place of the title's upscaler**, with its model and mode to choose.
- **DLSS frame generation with up to six frames shown for each one rendered**,
  switched and changed while playing, without a restart (foxhound's is 2x, set
  at the start). By Streamline's own count it shows exactly 2, 4 and 6.
- **Why frame generation showed nothing on a full 12 GB card**, found and
  fixed: the card's memory is now shared out so that it has room.
- **The frame rate at the top left of the picture**: frames rendered a second
  and, with frame generation, frames shown (`FPS: 28.4  FG: 170.4`).

**Playing it**

- **The F1 settings menu**, in every build: DLSS, frame generation, frame rate
  cap, console profile, picture size, the light estimates and the main speed
  switches, saved to `victory-settings.txt` and applied at the next start
  ("SAVE AND RESTART NOW" does that for you; lines marked LIVE change at once).
- **The F3 stats panel**, in every build: frame rate and frame time, frames
  shown with frame generation, draws, how busy the GPU and the submitting
  thread are, copies, RAM and VRAM. The menu switches it too.
- **Open water without dark blocks.** Two of the title's water light programs
  run on 32-lane cards only in a form that left whole tiles of the sea dark
  (around boats, along shores, under bridges) and cost about 15 ms of the
  card a frame. They are left out there: no blocks and 30 fps instead of 25
  on the first boat ride (RTX 5070), with water that is darker and bluer.
  WATER LIGHT in the menu (`VICTORY_WATER_LIGHT=1`) runs them again.
- **One command to play**: the launcher builds the layer the first time and
  applies what the menu saved.
- **`Get-NVIDIA-DLSS.cmd`**: the eight NVIDIA files that are loaded, about
  70 MB, taken out of NVIDIA's 263 MB release without downloading the rest.
  NVIDIA's licence does not let a repository carry them, so they come from
  NVIDIA.

**Tested, not assumed**

- Every pull request sent here was read line by line and, where it touched the
  game, built and run on this card before it was merged: ten so far.

Where each of these is today: this fork's own code in this tree is the F1
menu, the stats panel in every build, the water light switch, frame
generation from 2x to 6x with its live switching and memory handling, the
lifted frame rate cap, the frame rate line, the launcher and the NVIDIA file
fetcher. The foxhound line carries the descriptor slots, the
compares on the card, the interface plane and the face network in its own
form. The black-blob scrub, the graphics card picker and the ray-tracing
builder path are in this repository's history, and come over as this base
turns out to need them.

### The base since 2026-11-26: foxhound

On 2026-11-26 this fork moved onto
[readmet3xt-lab/foxhound](https://github.com/readmet3xt-lab/foxhound)
(`02fc18a`, GPL-3.0-or-later). On the same PC it ran the same rooms at close to
twice the frame rate of what this fork had, at a higher resolution, so its
tree is now this one's, with its history kept, and this fork's own additions
are on top. What foxhound is and how it got there is in its own README, kept as
[docs/README-foxhound.md](docs/README-foxhound.md); its measurements are in
[docs/findings.md](docs/findings.md).

What foxhound brings:

- the Series X profile at a native 2560x1440;
- DLSS Super Resolution and DLSS Frame Generation through NVIDIA Streamline,
  loaded when the game runs (nothing of NVIDIA's is needed to build);
- an estimate of indirect light and of reflections in place of the title's ray
  tracing, and fewer stalls at scene cuts.

What this fork has on top of it is under
[What this fork brings](#what-this-fork-brings) above.

## Where it stands

Tested on one PC: Windows 11, Ryzen 7 9800X3D, 64 GB RAM, **GeForce RTX 5070
12 GB**; the title's Xbox Series build v1.0.2.1, Series X profile, 2560x1440
output, DLSS Quality. Frame rates are the layer's own count, in the opening
rooms.

| | |
|---|---|
| Opening rooms | mostly 26-30 frames a second rendered (33-38 ms a frame) |
| Frame generation | 2x to 6x on top of that: by Streamline's own count, exactly 2, 4 and 6 frames shown for each one rendered |
| Device losses, crashes | none in the measured runs |
| Before this base (Series S, 720p to 1080p by DLSS) | 15-17 frames a second in the same rooms |

foxhound's own measurements, on an RTX 4070 SUPER, are in its README.

What is known to be wrong:

- **No ray tracing.** The title's own is off (`VICTORY_BVH_BUILDER=1`, or the
  menu's RAY TRACING, turns it on: slow and with a broken picture on this
  base). An estimate stands in for indirect light and reflections.
- **Frame generation needs room in the card's memory.** The layer fills the
  card with textures up to its budget; with frame generation on from the start
  the launcher holds a fifth of the budget back (a little less while it is only
  ready), so a few more textures can come late. Switched on from the menu on a
  full 12 GB card it can still say that memory is past the budget; it then
  runs, perhaps unevenly.
- **Frames are only generated while the game's window has the focus**, and
  about a second passes after a change before they come.
- **The first run of every new build stutters** while the driver compiles
  pipelines (foxhound's README, *Warming up*, says how to make them ahead).
- "SAVE AND RESTART NOW" can leave the old game's process behind without a
  window; it goes when the PC restarts.
- What foxhound lists as wrong (the heat-haze pass left out, hitches in
  cutscenes) applies here too.

## How to run it

You need Windows 10 or 11 (x64), a CPU with AVX2, 32 GB of RAM or more, an
SSD, an NVIDIA GeForce RTX card with a recent driver (RTX 40 or later for frame
generation, with hardware-accelerated GPU scheduling on; more than 2x needs an
RTX 50), [Rust](https://rustup.rs) (the toolchain is pinned), the Visual Studio
Build Tools with "Desktop development with C++", and **your own dump** of the
title's Xbox Series build v1.0.2.1 (the folder with
`game_scarlett_master.exe`).

```powershell
git clone https://github.com/trustno1-coder/VIctory-NVIDIA
cd VIctory-NVIDIA
copy victory.example.toml victory.toml      # then set game_dir to your dump's folder, outside this one
.\Get-NVIDIA-DLSS.cmd                        # once: NVIDIA's DLSS and frame generation files, about 70 MB
scripts\play-nvidia.ps1 -Exe 'D:\Games\MyDump\game_scarlett_master.exe'
```

The first start builds the layer (a few minutes). `Get-NVIDIA-DLSS.cmd` gets
NVIDIA's files from
[NVIDIA-RTX/Streamline](https://github.com/NVIDIA-RTX/Streamline) into
`nvidia-sdk\` (git-ignored). They are NVIDIA's, under NVIDIA's licences, which
are saved beside them; this repository does not carry them and may not. Nothing
is downloaded unless you run that file; `VICTORY_STREAMLINE_DIR` names another
folder if you have the Streamline SDK already.

`scripts\play-nvidia.ps1` is `scripts\play-foxhound.ps1` under the name this
fork has always had; its options:

| Option | What |
|---|---|
| *(none)* | Series X profile, 2560x1440, DLSS Quality, no frame rate cap, frame generation ready but off |
| `-FrameGen`, `-FrameGenX 4` | frame generation on from the start, 2 to 6 frames shown for each one rendered |
| `-Dlss off` / `dlaa` / `balanced` / `performance` | the title's own upscaling, or another DLSS mode |
| `-Fps 60` | a frame rate cap (30 is the title's own) |
| `-SeriesS` | the Series S profile: 1280x720 inside, faster, softer |
| `-Res 1080to1440` / `4k` | scene at 1080p upscaled by the title / the stock 3840x2160 output |
| `-NoFrameGenReady` | frame generation only with `-FrameGen` (it is otherwise made ready at every start, so the menu can switch it) |
| `-Build diag` | the diagnostics build (slower; captures, timelines, recording time in the F3 panel) |
| `-More @{VICTORY_X='1'}` | add or override any switch |

What the F1 menu saved (`victory-settings.txt`) goes over these at every start;
delete that file to go back to them. Full screen: start the game, then run
`.\scripts\fullscreen.ps1` in another window. Logs go to
`%LOCALAPPDATA%\victory\logs`, saves to `%LOCALAPPDATA%\victory\data`.

## How it works, and the findings

- [docs/README-foxhound.md](docs/README-foxhound.md): foxhound's own README
  (set-up by hand, warming up, its switches).
- [docs/architecture.md](docs/architecture.md): the layer's parts.
- [docs/findings.md](docs/findings.md): measurements behind the choices.
- [docs/dlss.md](docs/dlss.md): DLSS and Frame Generation.
- [docs/fork-ray-tracing.md](docs/fork-ray-tracing.md): the title's ray tracing
  and the light estimate.
- [docs/asset-policy.md](docs/asset-policy.md): what may and may not be in this
  repository.

## Credits

A tree of other people's work with a little on top; the history is kept.

- **[foxhound](https://github.com/readmet3xt-lab/foxhound)** by
  readmet3xt-lab: the base of this fork since 2026-11-26, and through it:
- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and its
  contributors: the loader, the runtime services, the Direct3D 12 back end and
  the shader recompiler.
- **[fxceless/victory-fork](https://github.com/fxceless/victory-fork)**,
  **[avatarmanz/VIctory-7900XTX](https://github.com/avatarmanz/VIctory-7900XTX)**,
  **[codec-d/cool_fox](https://github.com/codec-d/cool_fox)**,
  **[DexNom/VIctory](https://github.com/DexNom/VIctory)**,
  **[Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD)**
  and the others foxhound's README names.
- Everyone who sent pull requests to this fork before the move; that work is
  in the history, on the branch that was `main` until then.
- NVIDIA Streamline, DLSS and Reflex are NVIDIA's; they are loaded at run time
  from a folder you supply.
- Much of this fork's code was written with
  [Claude Code](https://claude.com/claude-code).

## License

GPL-3.0-or-later, as VIctory and foxhound. See [LICENSE](LICENSE); the one file
that is not covered is named in [docs/asset-policy.md](docs/asset-policy.md).

