# Baseline receipt — T1000 renderer 6, 29 Nov 2026

Status: part 1 in progress. Runtime source unchanged. This file records source/build/test evidence only; captured images and logs stay outside the repository.

## Identity

```text
HEAD        8782c99248285e92471f0dccc7ff38bc05371d68 (initialisation, side/main)
worktree    only docs/FACTS_LEDGER.md and docs/BASELINE_RECEIPT.md untracked
rustc       1.98.1 (48a229cea 2026-09-01)
cargo       1.98.1 (797e8a9bc 2026-08-05)
toolchain   rust-toolchain.toml: 1.98.1, x86_64-pc-windows-msvc, rustfmt + clippy
```

Binary hashes after rebuild:

```text
target\diag\victory.exe      101F8C46F7826A0130C5C9FEDC99111D8C5037D406D4322860D824E97621906C
target\release\victory.exe   3320690679478DE8C4B9FF43FE4CFBAB0B3EA63B847647A5F0E1C992155D248C
```

Adapter before the run:

```text
NVIDIA-SMI 596.86, Driver Version 596.86, CUDA Version 13.2
GPU 0 Quadro T1000, WDDM, bus 00000000:01:00.0
Temp 58 C, Perf P8, Power 5 W / 50 W, Memory 0 MiB / 4096 MiB, GPU-Util 0%
No victory.exe or game_scarlett_master.exe process was running.
Other GPU processes: dwm.exe and ChatGPT.exe (left untouched).
```

## Commands and outcomes

Run from the repo root:

```powershell
cargo build --offline --locked --profile diag -p victory --features diagnostics
cargo build --offline --locked --release -p victory
cargo test --offline --locked -p victory-gpu --lib ambient::tests
cargo test --offline --locked -p victory --bin victory play::tests
cargo xtask policy
Get-FileHash -LiteralPath '.\target\release\victory.exe','.\target\diag\victory.exe' -Algorithm SHA256
& .\target\release\victory.exe play --help
```

```text
diag build        passed, warnings only
release build     passed, warnings only
ambient tests     5 passed; 0 failed; 458 filtered out
play tests        7 passed; 0 failed; 19 filtered out
asset policy      287 files ok
play --help       ran and printed the expected `play [OPTIONS] [EXE]` usage
```

Warnings were pre-existing dead-code/unused warnings plus a hard-link fallback in the debug incremental cache. No errors.

## Source reconciliation

Verified at HEAD `8782c99`:

- `crates\victory-gpu\src\ambient.rs:97`: `DIFFUSE_LEVEL: f32 = 0.6`.
- `ambient.rs:101-106`: `on(Role::Resolve | Role::Radiance)` is `!pipeline::builder_runs()`; `on(Role::Miss)` also requires `specular().is_some()`.
- `ambient.rs:744`: diffuse roles receive `(level = 0.0, constant = DIFFUSE_LEVEL)`.
- `crates\victory-gpu\src\shadow.rs:5200`: `find_any(address, len)` enables cross-cell reuse for `len > 1 && (reuse_windows() || fine())`.
- `shadow.rs:5437`: `VICTORY_WINDOW_REUSE` defaults on; setting it to `0` is the comparator.
- `apps\victory\src\play.rs:208-281`: `settings()` starts from `SETTINGS`, then saved F1 values, then `--set`; a blank saved value removes a launcher default.
- `play.rs:416-429`: `--settings-file` selects the saved profile; otherwise `%LOCALAPPDATA%\victory\victory-settings.txt` is used.
- `play.rs:471-483`: inherited `VICTORY_*` variables outside `KEPT` are removed before the effective settings are set.

Saved profile used as the fixture source:

```text
VICTORY_MENU_FPS=30
VICTORY_FPS_LINE=1
VICTORY_MENU_CONSOLE=series-s
VICTORY_MENU_RES=1080to1440
VICTORY_AMBIENT_AIR=
VICTORY_RELAY=1
VICTORY_AMBIENT_SPECULAR=
```

Effective consequences: Series S wins over the saved `1080to1440` resolution; FPS 30 and Relay 1 are preserved; blank ambient-air and reflection-estimate entries are removed. The fixed diffuse fallback is automatic and does not need any `VICTORY_AMBIENT` override.

## Scratch fixture

The original save and settings were copied, not edited:

```text
C:\Users\administrator\AppData\Local\victory-baseline-20261129-001858\
  data\7952987A\...
  victory-settings.txt
  captures\visual-read\
```

`Test-Path` confirmed `data\7952987A\saves` in the copy.

## Visual run

Started from the repo root with the harness, using the diagnostics binary, texture-cache read mode, the copied save/settings, world capture, and scripted input:

```powershell
$root = 'C:\Users\administrator\AppData\Local\victory-baseline-20261129-001858'
$h = @{
    Exe = 'C:\Users\administrator\Downloads\Free-Test-Dev-XBOX-Build-NOV\game_scarlett_master.exe'
    Binary = '.\target\diag\victory.exe'
    DataDir = (Join-Path $root 'data')
    SettingsFile = (Join-Path $root 'victory-settings.txt')
    CacheDir = (Join-Path $env:LOCALAPPDATA 'victory\cache')
    TextureCacheDir = 'C:\Users\administrator\AppData\Local\Temp\victory-texcache'
    TextureCacheMode = 'read'
    Variant = 'Baseline'
    StartupSeconds = 360
    Seconds = 180
    CaptureDir = (Join-Path $root 'captures\visual-read')
    ScriptedInput = $true
}
.\scripts\compare-4gb.ps1 @h
```

Run folder: `target\4gb-ab\20261129-001904-817-8716`. The harness reported `Baseline reached 500 draws per frame`, saved the copied log, and returned `32 heavy samples; final 8 median 238.9 ms/frame`. Those numbers come from a capture run with texture-cache read mode and are **not** the native FPS result.

### Effective settings from the log header

```text
console=series-s build=release
VICTORY_MENU_CONSOLE=series-s
VICTORY_MENU_DLSS=off
VICTORY_MENU_FPS=30
VICTORY_MENU_FRAMEGEN=0
VICTORY_FRAME_INTERVAL_US=33333
VICTORY_SERIES_S_TEMPORAL=1
VICTORY_SERIES_S_540P=0
VICTORY_RELAY=1
VICTORY_INDIRECT_WINDOW=1
VICTORY_INDIRECT_BATCH=2
VICTORY_NAN_SCRUB=0
VICTORY_BVH_BUILDER=0
VICTORY_RT_RESOLVE=0
VICTORY_LEVELS_ON_DEMAND=0
VICTORY_TARGET_RESERVE_PEAK=0
VICTORY_DYNAMIC_WAIT=0
VICTORY_SLOT_EVICT=0
VICTORY_TEXTURE_CACHE_MODE=read       (visual lane only)
VICTORY_CAPTURE_WORLD=1               (visual lane only)
```

No `VICTORY_AMBIENT`, `VICTORY_AMBIENT_AIR` or `VICTORY_AMBIENT_SPECULAR` appears in the effective switch list. The only exclusions are the existing heat-haze and decal-defrag hashes (`02384a60fda6f2d0`, `731a39171b568298`); ray-tracing passes without the structure builder are left out by the builder-off gate, not by a new exclusion list.

### Renderer and lighting evidence

```text
00:19:07Z  title window fitted to the screen width=1920 height=1080
00:19:15Z  presenting to a window width=1920 height=1080 format=28
00:19:15Z  display output: compositing two planes frame=1 width=1920 height=1080
00:20:12Z  ambient role=Radiance size=[640, 360] level=0.0 constant=0.6000000238418579
00:20:12Z  ambient role=Resolve  size=[1280, 720] level=0.0 constant=0.6000000238418579
```

The first five ambient notices all report the fixed diffuse constant with `level=0.0`. Captures are written at 960x540; the scene's resolve dimensions in the log are 1280x720. No old F1 estimate/fog selector is active.

### Capture evidence

Five substantive frames were copied outside the repo to `E:\GTA VI XBOX BUILD\results\baseline-20261129\inspect\`: `frame-448.png`, `frame-1008.png`, `frame-1771.png`, `frame-2048.png`, `frame-2323.png`, plus `contact-sheet.png`. They are non-uniform rendered images, not black or menu-only captures:

```text
frame      capture size  mean luma  sd luma  dark %
448        960x540       81.5       59.8      0.0
1008       960x540      122.2       59.9      0.0
1771       960x540       59.1       76.6     14.8
2048       960x540       43.1       50.5      6.7
2323       960x540       45.9       45.3      0.6
```

The first substantive world capture is frame 448 at `00:19:31Z`; the first qualifying heavy sample is `00:20:18.125649Z` (1690 draws, 297.4 ms), and the last is `00:23:18.856278Z` (5388 draws, 238.6 ms). The capture lane's final-eight median was 238.85 ms; it is excluded from native FPS. Subjective prison-parity sign-off still needs a human look at the contact sheet; the numeric gate is that the same fixed `0.6` constant previously approved by Kai is the one active here.

## Native timing lane (salvaged)

The separate native lane was started with the release binary, no capture folder, `VICTORY_TEXTURE_CACHE_MODE=off`, and the fresh copied save/settings in `C:\Users\administrator\AppData\Local\victory-baseline-native-20261129-002447`. Run folder: `target\4gb-ab\20261129-002447-838-9784`. The harness timed out while closing the process and returned no receipt, but the live log `C:\Users\administrator\AppData\Local\victory\logs\play-20261129-002447-28776.log` was intact and was copied to `Baseline.log` in that run folder.

```text
release binary SHA-256   3320690679478DE8C4B9FF43FE4CFBAB0B3EA63B847647A5F0E1C992155D248C
build in log header      release
console                  series-s
frame interval           33333 us (--fps 30)
texture cache            off
capture                  none
BVH builder              off
RT resolve               off
texture no-wait          1 (launcher default)
drop-mips/levels/dynamic wait/slot evict/reserve peak   all 0
```

Parsed from the 500+ draw samples in the copied log:

```text
all frame-line samples   20
500+ draw samples         9
first heavy sample        00:25:50.105427Z, 344.7 ms, 2151 draws
last heavy sample         00:26:38.913930Z, 274.1 ms
p50                       255.5 ms/frame
p95                       344.7 ms/frame
final-eight median        254.05 ms/frame
```

This is one short, salvaged native observation, not a stable FPS claim and not a current-build 10/15/20/30 FPS milestone. The 9 heavy samples span about 49 seconds. Adapter, hashes and exclusions in the header match the visual lane; the texture cache is off here versus read in the visual lane.

## Bunk-bed rainbow-grid defect, part 1

The user's re-uploaded reference is kept outside the repository at `results\defect-rainbow-grid\reference.png` (890x724). The closest camera pose in the fresh read-mode lane was confirmed by the user as `frame-1642.png`; the read lane used the same renderer/lighting settings as the visual baseline, with texture cache `read`, fresh copied save/settings, and dense world captures every 4 frames from first heavy frame.

```text
read lane root    C:\Users\administrator\AppData\Local\victory-defect-read-20261129-005630
read run folder   target\4gb-ab\defect-read-20261129-005630
read captures     380 frames, 960x540
cache-off lane    C:\Users\administrator\AppData\Local\victory-defect-off-20261129-012315
off run folder    target\4gb-ab\defect-off-20261129-012315
off captures      373 frames, 960x540
contact sheets    results\defect-rainbow-grid\defect-read-all-contact-sheet.png
                  results\defect-rainbow-grid\defect-read-focus-contact-sheet.png
```

Automated hue/histogram/edge searches did not find an exact pixel-level match among the captures, but the user selected `frame-1642` from the numbered focus sheet as the same bunk-bed moment. In `frame-1642`, the green/purple points corresponding to the reference's corrupted rails map to dark red pixels in the 960x540 capture; the alternating-colour detector finds only 2 pattern pixels there. In the cache-off lane, the nearest camera frame to read `1642` is `1745` (histogram affinity 0.913); it also has 0 pattern pixels. The 960x540 capture path downsamples the 1280x720 resolve, so a one- or two-pixel rail pattern may be lost; this is **not** yet proof that the defect is absent at native resolution.

A native-resolution check was made by recording one frame at the chosen read-lane timestamp (`VICTORY_RECORD_AT=90` seconds): `C:\Users\administrator\AppData\Local\victory-record-read-20261129-014343\record\capture-1\frame-0.png` (1920x1080). Its camera matches read captures 1614–1630, and the alternating-colour detector finds **0** pattern pixels, versus **220** in the reference. The same mismatch is therefore present at native resolution; it is not explained by the 960x540 capture downsample.

Replay of that capture was attempted with `--pixel`, `--no-restore`, `--buffers sysmem`, `--skip-hash-passes` and a one-list run. Every attempt failed with `0x887A0006` (device removed / GPU not responding) before a picture was produced, so no draw could be traced from that capture. `--listing` works and shows a complete 39-submission, 295-list frame (2,217 MB card memory captured); `notes.txt` reports only the expected unrecorded barriers, other-queue lists and swap-chain waits. The capture is kept outside the repository.

The same shot was then recorded with `VICTORY_TEXTURE_CACHE_MODE=off` at the same 90-second point: `C:\Users\administrator\AppData\Local\victory-record-off-20261129-015152\record\capture-1\frame-0.png` (1920x1080). Its effective switch list confirms cache `off`, renderer/lighting unchanged, and its camera matches read captures 1614–1630. It also has **0** pattern pixels; mapped reference rail samples are dark red/brown just as in read mode. Whole-frame read vs off native difference is small (mean absolute RGB 3.0; 1.6% pixels exactly equal, 3.2% differing by more than 16 in any channel). Cache mode therefore does not change the appearance at this camera moment.

A full-lane scan is not a clean binary signal: earlier non-bunk scenes have many coloured pixels (read max 3,965 at `frame-496`, off max 3,939 at `frame-496`). Within the bunk-room window, read `1656`–`1672` has a small right-edge green cluster (max 113 at `1664`) whereas the matching off window has at most 11. Those pixels do **not** align with the reference grid: mapping all 4,908 reference green/purple/blue pixels into read `1664` gives only 1 hit on the alternating-pattern mask and 60 hits on any wrong-class pixel, versus 0 in read `1642` and off `1735`. The grid from the reference is therefore not reproduced at the selected shot or in the nearby read frames. No runtime source has been changed.

## Pending evidence

- Clarify which build/settings/save produced `results\defect-rainbow-grid\reference.png`; the current baseline did not reproduce the grid at the selected camera moment.
- If a reproducing build is supplied, record and replay the draw that writes one corrupted rail texel; determine whether the pattern is early (material/G-buffer) or late (lighting/reflection/temporal).
- If early, inspect bound texture/SRV, format/channel mapping, mip selection, uploaded bytes, descriptor freshness and detiling/no-wait path.
- Human visual confirmation of `results\baseline-20261129\inspect\contact-sheet.png` for final subjective parity.
