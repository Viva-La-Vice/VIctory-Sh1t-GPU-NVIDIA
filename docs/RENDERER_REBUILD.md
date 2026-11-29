# Renderer rebuild plan

This is the working plan for the "rebuild the renderer" effort, opened after
the part 3 memory work (F19-F21) and the operator's report that the prison
scene is missing bed frame, walls, door and wall items in every build seen so
far. The goal is not a rewrite in one step; it is a staged, measured
rebuild where each phase has a concrete before/after and a visual gate.

The authoritative constraint file remains `VIctory-T1000-OpenCode-Workplan.md`.
The rules in `contributors/` apply: opt-in switches, no default flips without
evidence, no game assets, preserve the approved 0.6 diffuse lighting.

## What the research says (sources)

- fxceless/victory-fork issue #512 and its comments (tippythetaidum, loftymocha):
  the prison's black surfaces are *two* separate causes, not one.
  1. Literal missing textures: streamed textures whose full-size host copies
     exceed the card budget. Fixed by `VICTORY_LEVELS_ON_DEMAND=1` (tiled
     reserved textures; only levels the title holds get tiles). On an 8 GB
     card the walls came back with it; without it the door, floor, lower
     walls and bunks stayed black even with the light on.
  2. Missing light: ray-traced indirect light is off, so the 0.6 constant
     ambient stand-in is the only light. Fixed by `VICTORY_AMBIENT=0.6`
     (already forced in this fork's `ambient.rs`).
  A third residual cause is specular: eyes, sunglasses, picture frames and
  display glass reflect a bright sky indoors.
- fxceless/victory-fork PR #571: DirectStorage page-destination writes were
  never reported where their pages are mapped, so the title's guard never
  fired and textures picked by index were not remapped. Result: missing cell
  walls, ceiling and floor, plus black blocks that persist for the whole run.
  Switch `VICTORY_DSTORAGE_SHOWN=0` turns the reporting off.
- VIctory #2389 / levels-on-demand: 3.9-4.6 GB of levels not allocated on an
  RTX 5080, frame time unchanged, picture identical. Cost ~1 ms/frame.
- VI-BR-PORT (edsuuu): `VICTORY_PORT_CONSTANTS=0` is faster on the boat and
  prison walk (23.0 -> 25.4 fps) on an RTX 4060 Ti; `VICTORY_THIN=1` adds
  ~2 fps. Decorations baked onto characters come out wrong in ~1 in 3
  launches because a source texture is not on the card yet.
- Cool Fox (GameGPU headline): optimisations made GTA VI run on a 4 GB card
  at Series S level. No code or method published.
- Known picture problems still open: decorations baked onto characters
  (coloured squares), soft textures in the first half minute, flat lighting
  from the constant stand-in, walls vanishing in an occasional frame, ~35
  lighting/shadow/fog programs still translated approximately on 32-lane cards.

## What this fork already has

- Fixed 0.6 diffuse fallback in `crates/victory-gpu/src/ambient.rs`
  (F12, must stay).
- Violet probe garbage filter in `ambient.rs` (upstream 826ba15).
- Light stand-ins: placed texture views resolved, stencil plane read from
  word 6 (upstream bda6e59/d226814).
- Dynamic descriptor slot identity (upstream 47747d6).
- BC7 rotation modes 4/5 (upstream 6726920).
- Raw view clamp (upstream aec85ef), embedded DXBC hashing (b1369af),
  skip bink (e31f474), early depth (41b4a05), helper priority (80c70b7),
  port constants (376f983/35c57d6/9075710), specular stand-in
  (2db59d4/9f6fb77), water light switch (`VICTORY_WATER_LIGHT`).
- `VICTORY_LEVELS_ON_DEMAND` switch and tiled resources (`tiles.rs`).
- `VICTORY_PORT_CONSTANTS` switch and `port.rs`/`inplace.rs`.

## What was missing (now ported in this package)

- DirectStorage page-destination notification in `dstorage.rs`: after a
  page write, report it at every title address that maps those pages via
  `xmem::shown_at` + `kernel_will_write`, so index-picked textures are
  remapped. Gated by `VICTORY_DSTORAGE_SHOWN=1` (default on). This is the
  #571 cell-walls fix.

## Phase 0 - Diagnose (no code change)

1. Run the prison scene with `VICTORY_DEBUG_NULL_VIEWS` ported (checkerboard
   for missing textures) so a black surface can be classified as missing
   texture vs unlit vs title-black. Port this diagnostic switch first; it is
   the cheapest way to stop guessing.
2. Capture frames and record, per run: room() admit/refuse, "picked by index
   changed", "card has no room", levels not allocated, and the texture queue
   due count. Use `scripts/parse-ab-receipt.ps1`.
3. Run with `VICTORY_LEVELS_ON_DEMAND=1` alone and `VICTORY_AMBIENT=0.6`
   alone (this fork already forces 0.6, so only the levels switch varies) to
   reproduce tippythetaidum's split on this card.

## Phase 1 - Correctness (high ROI, already mostly present)

1. Port `VICTORY_DEBUG_NULL_VIEWS` (checkerboards) - diagnostic, default off.
2. Verify and document `VICTORY_LEVELS_ON_DEMAND=1` on the T1000: capture
   the prison cell with it on and off; expect walls/door/bunks to return.
3. Keep `VICTORY_DSTORAGE_SHOWN=1` on by default after a visual check; if
   it regresses, gate it off and investigate.
4. Test `VICTORY_PORT_CONSTANTS=1` in the prison scene: it uses the title's
   32-bit graphics heap in place, which is where static world textures live.
   Risk: experimental, may crash; run under a copied save.
5. Test `VICTORY_WATER_LIGHT=1` for the dark water blocks (outdoor scene).

## Phase 2 - Unify initialisation and main

Our `initialisation` branch and upstream `main` have unrelated roots but
identical file layout. "Combine them" means: take `main`'s newer commits
that are not yet in this tree and apply them on top of this branch, then
keep one branch.

Already present in this tree (verified by blob comparison): raw view clamp,
BC7 rotation, dynamic slot identity, ambient probe garbage filter, placed
texture views, specular stand-in, early depth, helper priority, port
constants, skip bink.

Still to port from `main` (check blob equality first, then cherry-pick or
manual apply):
- `VICTORY_THIN` list-call threading (prison walk +2 fps on a 4060 Ti).
- `VICTORY_WATER_LIGHT` is present but default off; document.
- F3 stats panel in every build (35c1560).
- Window/input fixes (fullscreen, IME, mouse capture) if wanted on Windows.
- PS5 pad support, skip-bink already present.

Cherry-pick with `git cherry-pick -n <sha>` then resolve; prefer manual
application for the files that diverged heavily (ambient.rs, draw.rs,
host.rs, lower.rs, xmem.rs, descriptor.rs).

## Phase 3 - Structural renderer work

Only after Phase 1/2 are measured and clean:

1. Tiled textures end to end: make `VICTORY_LEVELS_ON_DEMAND` robust on
   Turing (T1000 has tiled resources tier 2). Verify no black blocks remain
   after streaming settles.
2. Specular stand-in improvements: the indoor sky reflection on eyes/glass
   (upstream reflection stand-in work: rays' image/depth by kind, opaque
   surfaces only, alpha layer opt-in).
3. Early depth (`VICTORY_EARLY_DEPTH=1`) for pixel programs - measure.
4. Reduce the ~35 approximately-translated lighting/shadow/fog programs on
   32-lane cards (shader recompiler work in victory-shader).

## Phase 4 - Measurement and acceptance

Every change follows `contributors/MEASUREMENT_RULES.md`: copied saves,
visible scene anchor, p95 and final-eight median, texture counters, visual
check at scene changes, two repeat runs including a warm-cache run, and
`cargo xtask policy` clean. Default stays off until the win repeats and the
picture is correct. Visual correctness beats frame time.

## Out of scope for this package

- Wholesale import of BigCheese launcher/defaults (reference only).
- Ampere/SM80/Tensor/DXR-BVH port (T1000 is compute 7.5, no Tensor Cores).
- Part 4 (multi-GPU / lower-end PCs) until parts 1-3 are settled.
- Reverting the 0.6 diffuse lighting or the part 2/3 switches.
