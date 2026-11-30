# HANDOVER — Victory low-spec port to GTX hardware

## Project purpose

Central low-spec port of VIctory (Xbox Series compatibility layer for Windows).
Collects every fix, tweak, and optimisation that helps VIctory run on low-spec
systems (low RAM, low VRAM, older or entry-level NVIDIA cards) into one working
build. Work comes from studying other people's VIctory forks, working out what
they changed and why it helps, then re-implementing or adapting the useful parts
in our own build.

## Folder layout

| Path | Role |
|---|---|
| `E:\properly organised\current_local_combo_build` | **Local project folder.** Our own build; the only place original work happens. Local copy of `https://github.com/Viva-La-Vice/VIctory-Sh1t-GPU-NVIDIA`. |
| `E:\properly organised\community\` | **Reference clones** of other people's repos. One subfolder per repo. Read-only. Never edit, commit, push, or open PRs against these. |

## Community repos (7, read-only reference)

| Folder | Purpose |
|---|---|
| `asdaasdsaddf-VIctory-NVIDIA` | VIctory NVIDIA fork reference |
| `didgori-1121-VIctory-Lite` | Lite fork reference |
| `Kemerd-Broadside-RT` | Broadside-RT fork reference |
| `readmet3xt-lab-foxhound` | foxhound base reference |
| `trustno1-coder-VIctory-NVIDIA` | VIctory NVIDIA fork reference |
| `tshadofr-Leila` | Leila fork reference |
| `ZigZagBoi1-ScarlettPort` | Scarlett port reference |

The lighting engine should be sourced from one of these — identify which repo
contains it, copy the relevant code into `current_local_combo_build`, and credit
source repo + commit per AGENTS.md rule 6.

## Current state of local project

The checkout is **incomplete**: only `crates/victory-shader` is populated.
The other crates (`victory-core`, `victory-pe`, `victory-loader`, `victory-hle`,
`victory-gpu`, `victory-formats`, `victory-pipeline`, `victory-game`) plus
`apps/victory` are missing. `cargo check` will fail until they are restored
from the upstream base or the newer build sources.

Files present: Cargo.toml, Cargo.lock, AGENTS.md, HANDOVER.md, Play-MyRig.cmd,
Play-VIctory.cmd, PLAY.cmd, PRECOMPILE.cmd, LaunchAMD.bat, Get-*.cmd, victory.example.toml,
README.md, LICENSE, plus docs/, scripts/, tests/, tools/, xtask/.

Workspace root AGENTS.md and github_instructions.md are also present at
`E:\properly organised\`.

## Ground rules (from AGENTS.md + github_instructions.md)

- **Community repos are read-only.** Never edit files in `community\`. Copy code
  into `current_local_combo_build` to experiment. Only git op allowed there is
  pulling updates.
- **All real work happens in `current_local_combo_build`.**
- **Everything pushed must function.** Build must compile and run for baseline.
- **Always push to `main`.** No feature branches unless asked.
- **Real fixes only.** No suppressing errors, stubbing assertions, or bypassing
  problems. Label workarounds in code and docs.
- **Credit source repo + commit** when adapting code/ideas from a community repo.
- **No game files, no vendor files.** No assets, executables, firmware, keys,
  or proprietary NVIDIA files in the repo.
- **`.victory-root`** marker: tools refuse to write derived data inside the repo.
- **No game name anywhere** — write "the title" / "a title".
- **Docs:** `GAME_BEHAVIOUR.md`, `XBOX_SYS_BEH.md`, `GAME_BEH.md` go in the root
  of `current_local_combo_build`. They do not exist yet — create them.
  Dated sections `## YYYY-MM-DD - short title`, mark confirmed/suspected.

## Baseline for regression checks

- Series S renderer 6 at 720p internal / 1080p output.
- Ray tracing, DLSS, and frame generation off.
- 0.6 diffuse ambient lighting is the visual reference.
- Check the prison scene (bunk rails) for visual regressions after rendering changes.

## Git workflow (local project)

```
cd "E:\properly organised\current_local_combo_build"
git checkout main
git pull --ff-only origin main
git status
# ... make changes ...
cargo check -p victory-gpu   # or full build once crates restored
cargo build --release
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
git add -A
git commit -m "area: short description"
git pull --rebase origin main
git push origin main
```

Commit format: `area: what changed` (e.g. `memory: import host pointers for placed buffers`).
If adapting from a community repo, add `Based on: <owner>/<repo> @ <short-commit>`.

## Planned work

### 1. Restore the full crate tree
Restore `victory-core`, `victory-pe`, `victory-loader`, `victory-hle`,
`victory-gpu`, `victory-formats`, `victory-pipeline`, `victory-game`,
`apps/victory` from the upstream base or the newer build sources. Verify:
`cargo check -p victory-gpu`, then `cargo build --release`.

### 2. Remove all ray tracing
Strip DXR / RayQuery / BVH / acceleration-structure code from `victory-gpu`.
Remove `VICTORY_RT_*` switches and code paths. Keep non-RT rendering only.
Update docs: `docs/fork-ray-tracing.md`, `docs/architecture.md`, README.md.

### 3. Lighting engine from community
Identify which community repo contains the lighting engine, copy it into
`current_local_combo_build`, credit source repo + commit, integrate it
replacing any existing lighting estimate path.

### 4. CPU→VRAM direct copy via ReBar (Resize BAR)
Replace upload-heap/staging-buffer copies with direct CPU-to-VRAM copies where
ReBar is available. Title bytes cross the bus once (title → card), not title →
ours → staging → card. Gate behind a `VICTORY_*` switch (default off until
measured). Query adapter ReBar support at device creation; fall back to upload
heaps when unavailable. One move per byte at most.

### 5. GTX hardware support
- No DXR/RTX-core assumptions anywhere.
- Wave64→Wave32 handling: keep, verify on GTX (32-lane waves).
- DLSS off by default on GTX; keep the title's upscaler.
- Frame generation: DLSS FG unavailable; FSR 3 path only if AMD DLLs present.

### 6. Documentation
Create `GAME_BEHAVIOUR.md`, `XBOX_SYS_BEH.md`, `GAME_BEH.md` in the root of
`current_local_combo_build` as agents record findings.

## Commands

- `cargo check -p victory-gpu` — typecheck GPU crate
- `cargo build --release` — full release build
- `cargo test --workspace --locked` — test suite (no GPU/game data needed)
- `cargo clippy --workspace --all-targets --locked -- -D warnings` — CI lint
- Launch: `PLAY.cmd` or `Play-MyRig.cmd` (calls `scripts\play-rig.ps1`)
- Config: copy `victory.example.toml` → `victory.toml`, set `game_dir` to the
  user's dump OUTSIDE the repo.
- Update community repos: `git -C .\community\<repo> pull --ff-only`

## Next agent's first actions

1. Confirm which community repo has the lighting engine; copy it into the local
   project (never edit community repos in place).
2. Restore the missing crates so `cargo check` passes.
3. Create the three documentation files (`GAME_BEHAVIOUR.md`, `XBOX_SYS_BEH.md`,
   `GAME_BEH.md`).
4. Remove ray tracing; measure before/after fps per AGENTS.md.
5. Add ReBar direct CPU→VRAM copy behind a switch.
6. Integrate the community lighting engine.
7. Run the game end-to-end on GTX hardware; log results in the findings files.
## 2026-11-30 - Handover: RT removal in progress

### State
- Build: `cargo check -p victory-gpu` passes (dev profile). `cargo test --workspace --locked` not run this pass.
- RT module (rt.rs, alias_rt.rs, rt_decode/leaves/missing/seal) still present.
- Cleaned so far (no-op replacements, build passing):
  - watch.rs: missing_trace alloc/free notes -> no-op
  - draw.rs: walks now None; host_word RT kinds return 0; slot-table bind block disabled
  - host/stage_times.rs: rays_said -> None
  - inplace.rs: alias_rt::section_gone -> no-op
  - resource.rs: alias_rt::allocated_bytes -> 0

### Remaining RT work (coupled, needs per-site edits)
- host.rs: alias_tracker field + alias_rt::aliasing_barrier/record_discard/resolve_prelude (texture aliasing)
- resource.rs: aliased_rt field + alias_rt::AliasFootprint/try_create usage in resource creation
- rt.rs module + all pub use exports in lib.rs
- VICTORY_RT_* switches and DXR/RayQuery/BVH/acceleration-structure paths
- alias_rt module removal

### Next steps for next agent
1. Tackle host.rs alias_tracker subsystem (clear, transition, record_discards, resolve_prelude).
2. Remove aliased_rt from resource structs and creation paths.
3. Remove rt module declaration + pub use lines; fix all compile errors.
4. Run cargo check -p victory-gpu then cargo test --workspace --locked.
5. Document in GAME_BEHAVIOUR.md / XBOX_SYS_BEH.md / GAME_BEH.md.

### Notes
- No git repo in current_local_combo_build; commits not possible here.
- community\ is read-only reference.
