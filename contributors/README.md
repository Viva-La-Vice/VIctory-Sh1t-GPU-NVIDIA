# Contributors

This folder is for people and AI agents who want to work on VIctory-NVIDIA. It is
documentation only. Runtime code lives in `crates/` and `apps/`.

## Purpose

VIctory-NVIDIA is a build-tools-only snapshot of an Xbox title emulation
runtime. The repository contains Rust source, scripts, documentation and
configuration text. It deliberately contains **no game files** and no
proprietary material of any kind. See `docs/asset-policy.md` for the full rule.

## How to contribute

1. Read `docs/asset-policy.md` first. It is the single most important rule in
   this repository.
2. Read `README_DEVELOPERS.md` for the build, test and measurement workflow.
3. Keep changes small and reviewable. One concern per change.
4. Every new behaviour switch must be **opt-in and default off** unless there is
   measured, repeated, visually certified evidence on the reference hardware
   (Quadro T1000 4 GiB, compute 7.5, no Tensor Cores).
5. Run the full check set before proposing a change:
   - `cargo check --offline --locked --release -p victory`
   - `cargo test --offline --locked --release -p victory`
   - `cargo build --offline --locked --release -p victory`
   - `cargo xtask policy`
6. Update documentation and the facts ledger when a switch, receipt or
   measurement changes. See `docs/FACTS_LEDGER.md`.

## No game files or proprietary data

Nothing from the game may be committed in any form: executables, DLLs,
packages, containers, dumped textures, shaders, audio, video, saves, logs,
caches, screenshots, decompiled code, or extracted tables. This includes
screenshots and crash dumps in issues and pull requests. `cargo xtask policy`
is the authoritative check and is run by the pre-commit hook.

## Measurement discipline

All performance or correctness claims need copied saves, a visible scene anchor,
receipts with hashes, and visual checks. See `contributors/MEASUREMENT_RULES.md`
and `README_DEVELOPERS.md` ("Review checklist before enabling a switch by
default").

## Links

- `README.md` - user-facing guide.
- `README_DEVELOPERS.md` - developer notes, switch reference, measurement harness.
- `docs/asset-policy.md` - commit policy and enforcement.
- `docs/FACTS_LEDGER.md` - dated facts, receipts and dispositions.
- `docs/findings.md` - upstream measurements.
- `docs/dlss.md` - renderer 6 and port measurement notes.
- `contributors/AGENTS.md` - rules for AI agents.
- `contributors/CODING_RULES.md` - Rust style and switch conventions.
- `contributors/MEASUREMENT_RULES.md` - measurement discipline in detail.
- `contributors/SECURITY.md` - security and provenance.
