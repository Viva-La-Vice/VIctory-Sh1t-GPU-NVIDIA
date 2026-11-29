# VIctory-Sh1t-GPU-NVIDIA

A build-tools-only snapshot of VIctory-NVIDIA, with extra work on Series S
renderer 6, low-VRAM/4 GB experiments, a host-side texture cache, and shader /
pipeline preloading.

**This repository contains no game files.** You must supply your own legally
obtained copy of the Xbox Series title. No executable, DLL, texture dump,
save, log, cache or NVIDIA SDK file is committed here.

If you are changing the code, start with
[README_DEVELOPERS.md](README_DEVELOPERS.md).

---

## What it does

VIctory is a compatibility layer that runs an Xbox Series build of a certain
open-world title natively on Windows from files you supply. This fork is tuned
for NVIDIA cards. This snapshot adds:

- **Renderer 6 mode** for Series S: 1280x720 internal, 1920x1080 output.
- **Shader and pipeline preload**, so play starts with fewer compile stalls.
- **A host-side texture cache** you can record and then read back.
- **Opt-in 4 GB experiments**, all off by default.
- **A/B scripts** that measure one setting at a time.
- **A working GTX/Turing-compatible indoor light engine** for cards without
  usable ray tracing: interiors are lit at a fixed `0.6` diffuse level when
  the title's BVH builder is off or unavailable.

Most new experiments are switches, not new defaults. The one intentional
runtime default is the diffuse light fallback when ray tracing is off.

---

## Indoor light without ray tracing

This fork has a functioning indoor light engine for GTX/Turing-class NVIDIA
cards, including the Quadro T1000 4 GiB used for the local visual check
(compute 7.5, no Tensor Cores, no DXR/BVH builder). When `VICTORY_BVH_BUILDER`
is off or unavailable, the runtime writes a fixed `0.6` diffuse ambient fill
immediately after the title's diffuse-light resolve. Reflections still use the
frame-based estimate through `VICTORY_AMBIENT_SPECULAR` (default `1`).

The `0.6` level came from a visual test with
`--set VICTORY_AMBIENT=constant:0.6` at 720p renderer 6 on the T1000. The
prison interiors were clearly visible and that look was approved. It is a
picture-correctness fallback, not a frame-time result.

---

## What you need

- Windows 10 or 11.
- [Rust](https://rustup.rs).
- Visual Studio Build Tools with **Desktop development with C++**.
- A user-supplied Xbox Series title dump containing `game_scarlett_master.exe`.
- An NVIDIA GPU with a reasonably recent driver.

Optional: NVIDIA's DLSS / Streamline files if you want DLSS or frame
generation. They are downloaded from NVIDIA at runtime and are not in this
repository. Even without them, the game runs with its own upscaling.

This snapshot was tested heavily on a Quadro T1000 4 GiB card (compute 7.5, no
Tensor Cores). Ampere / Tensor-specific work was deliberately not ported.

---

## Build

```powershell
git clone https://github.com/Viva-La-Vice/VIctory-Sh1t-GPU-NVIDIA.git
cd VIctory-Sh1t-GPU-NVIDIA
cargo build --offline --locked --release -p victory
```

The program is written to:

```text
target\release\victory.exe
```

To check the build before running:

```powershell
cargo test --offline --locked --release -p victory
```

---

## Run the game

Replace `<YOUR TITLE EXE>` with the full path to **your** copy of
`game_scarlett_master.exe`.

```powershell
.\target\release\victory.exe play '<YOUR TITLE EXE>' `
  --series-s --dlss off --no-framegen-ready --fps 30 --cpu-small-buffers-kib 64 `
  --set VICTORY_SERIES_S_TEMPORAL=1 --set VICTORY_RELAY=1 `
  --set VICTORY_INDIRECT_WINDOW=1 --set VICTORY_INDIRECT_BATCH=2 `
  --set VICTORY_TEXTURE_CACHE_MODE=off
```

That uses the measured renderer 6 setup: Series S profile, 1280x720 internal,
1920x1080 output, no DLSS, no frame generation, 30 fps cap, Relay 1, 64 KiB
CPU buffers, and no texture cache.

Leave out `--set VICTORY_SERIES_S_TEMPORAL=1` if you want stock upstream
behaviour.

### In-game keys

| Key | What it does |
| --- | --- |
| `F1` | settings menu |
| `F3` | stats panel: FPS, frame time, draws, GPU and memory numbers |

The menu saves into `%LOCALAPPDATA%\victory\victory-settings.txt`.

---

## Preload shaders and pipelines (optional)

The first run can spend a long time compiling shaders and pipelines. You can
warm them before playing:

```powershell
.\target\release\victory.exe play --preload '<YOUR TITLE EXE>' `
  --series-s --dlss off --no-framegen-ready --fps 30 --cpu-small-buffers-kib 64 `
  --set VICTORY_SERIES_S_TEMPORAL=1 --set VICTORY_RELAY=1 `
  --set VICTORY_INDIRECT_WINDOW=1 --set VICTORY_INDIRECT_BATCH=2 `
  --set VICTORY_TEXTURE_CACHE_MODE=off
```

Notes:

- The first preload can take hours. Completed work is reused.
- You can stop it with `Ctrl+C` and rerun the same command later.
- Use the same renderer / shader switches as the game run you care about.
- Shader preload is **not** texture-cache preload. They are separate caches.

If the PC sleeps during preload, some workers may be reported as
`hung for 180 s` and written to `warm-bad.txt`. See
[README_DEVELOPERS.md](README_DEVELOPERS.md#preload-internals) before clearing
that file.

---

## Texture cache (optional)

The texture cache is a host-side cache of already-detiled texture data. It is
not VRAM pinning and does not reserve card memory. It is off by default.

First, record a pass through the parts of the game you want cached:

```powershell
.\target\release\victory.exe play '<YOUR TITLE EXE>' `
  --series-s --dlss off --no-framegen-ready --fps 30 --cpu-small-buffers-kib 64 `
  --set VICTORY_SERIES_S_TEMPORAL=1 --set VICTORY_RELAY=1 `
  --set VICTORY_INDIRECT_WINDOW=1 --set VICTORY_INDIRECT_BATCH=2 `
  --set "VICTORY_TEXTURE_CACHE_DIR=$env:LOCALAPPDATA\victory\texcache" `
  --set VICTORY_TEXTURE_CACHE_MODE=record
```

Then change `record` to `read` for later runs:

```powershell
--set VICTORY_TEXTURE_CACHE_MODE=read
```

`read` on an empty folder does nothing useful. Misses still load normally.
The default disk cap is 512 MiB and the default in-process RAM cap is 32 MiB.

---

## Switches worth knowing

| Switch | Default | Plain-English meaning |
| --- | --- | --- |
| `VICTORY_SERIES_S_TEMPORAL` | `0` | Renderer 6 at 720p inside 1080p. Measured faster. Opt-in. |
| `VICTORY_TEXTURE_CACHE_MODE` | `off` | `off`, `record` or `read` the host texture cache. |
| `VICTORY_TEXTURE_DROP_MIPS` | `0` | Drops large texture levels to save memory. No local FPS win; colour flash seen. Leave off. |
| `VICTORY_NAN_SCRUB` | `0` | Scrubs bad shader numbers. Caused a black/dark cutscene locally. Leave off. |
| `VICTORY_BVH_BUILDER` | Off | The runtime uses fixed 0.6 diffuse ambient lighting whenever the ray-tracing builder is off or unavailable. |
| `VICTORY_AMBIENT_SPECULAR_BOUND` | `0` | Opt-in: reflections whose miss program has no depth take the light around instead of the sky. Picture cleanup, not a speed fix. |
| `VICTORY_BVH_MISS` | `0` | Opt-in: rays miss every node while the builder is off, fixing purple vegetation. Can make dim rooms darker; default off here. |
| `VICTORY_LEVELS_ON_DEMAND` | `0` | Uploads texture levels as needed. Not adopted. |
| `VICTORY_TARGET_RESERVE_PEAK` | `0` | Reserve render-target headroom. Promising single run; experimental. |
| `VICTORY_SLOT_EVICT` | `0` | Let idle texture copies go while descriptor slots still show them. Experimental; opt-in. |
| `VICTORY_SLOT_EVICT_PERCENT` | `85` | High VRAM line that starts slot eviction. |
| `VICTORY_SLOT_EVICT_LOW_PERCENT` | high - 10 | Lower VRAM line that stops slot eviction. |
| `VICTORY_SLOT_EVICT_MB` | `256` | Most idle texture data a sweep may free. |
| `VICTORY_DYNAMIC_WAIT` | `0` | Retry descriptor allocation. Slower locally. Leave off. |
| `VICTORY_SKIP_PIPELINES` | empty | Skip work by shader hash. Diagnostics only. |
| `VICTORY_INDIRECT_WINDOW` | `1` | Known-good value. Do not set to `0`; it went black locally. |
| `VICTORY_INDIRECT_BATCH` | `2` | Known-good value. |
| `VICTORY_RELAY` | `1` | Known-good value. Do not mix with older Relay 2 results. |

More detail, including exact measured numbers, is in
[README_DEVELOPERS.md](README_DEVELOPERS.md).

---

## Troubleshooting

| Symptom | Likely cause / fix |
| --- | --- |
| Picture is black with `VICTORY_NAN_SCRUB=1` | Known visual regression. Set it to `0`. |
| Green/red colour flash with `VICTORY_TEXTURE_DROP_MIPS=2` | Known visual regression. Set it to `0`. |
| Pub/bar went black with `VICTORY_INDIRECT_WINDOW=0` | Known failure. Use `1`. |
| First run is very slow | Normal while shaders/pipelines warm. Use `--preload` once. |
| `hung for 180 s` during preload | Often the PC slept. See developer notes before clearing `warm-bad.txt`. |
| Some shaders “do not translate” | A small set of unsupported shader forms. Usually not a device failure. |
| Device removed / crash | Stop testing changes one at a time and check the log under `%LOCALAPPDATA%\victory\logs`. |

---

## Where files are kept

Nothing is written into your game folder by this repository.

| Path | Contents |
| --- | --- |
| `%LOCALAPPDATA%\victory\logs` | run logs |
| `%LOCALAPPDATA%\victory\cache` | shaders, pipelines and generated runtime caches |
| `%LOCALAPPDATA%\victory\data` | saves and title-written data |
| `%LOCALAPPDATA%\victory\victory-settings.txt` | F1 menu settings |
| `%LOCALAPPDATA%\victory\texcache` | optional texture cache, if you set that path |

Generated patched images are written at runtime under the cache folder, not
committed.

---

## What is not included

- The game executable or any title DLL.
- NVIDIA DLSS / Streamline binaries.
- Dumped textures, shaders, audio, video, packages or saves.
- Logs, caches, screenshots or local configuration.
- Any claim that other people's published FPS numbers apply to this snapshot.

You need your own legally obtained copy of the title. This project is not
affiliated with or endorsed by the title's developer, publisher or NVIDIA.
See [docs/asset-policy.md](docs/asset-policy.md).

---

## More reading

- [Developer notes](README_DEVELOPERS.md) — architecture, switches, measurements and port notes.
- [Upstream README](docs/README-upstream.md) — the broader fork's original README.
- [Renderer 6 / DLSS notes](docs/dlss.md).
- [Asset policy](docs/asset-policy.md).
- [foxhound README](docs/README-foxhound.md).
- [fxceless README](docs/README-fxceless.md).

## License

GPL-3.0-or-later, as VIctory and foxhound. See [LICENSE](LICENSE). The one
exception is named in [docs/asset-policy.md](docs/asset-policy.md).
