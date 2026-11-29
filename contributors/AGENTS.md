# Rules for AI agents working in this repository

These rules apply to any AI agent (or automated tool) editing this repository.
Human contributors should follow them too.

## Scope of change

- Make the smallest change that solves the task. Do not refactor unrelated
  code, reformat whole files, or "clean up" while editing.
- Do not modify Rust source unless the task explicitly requires it and the user
  has authorised it. Documentation, scripts and tests are the usual targets.
- Keep part 4 of the workplan untouched. Part 4 (occlusion/native queries and
  the `VICTORY_NATIVE_OCCLUSION` package) is closed with a negative result; do
  not reopen it, re-enable it, or make claims about it.

## Switches

- New switches are opt-in and default off. Never flip a default to on without
  repeated, visually certified measurements on the reference hardware.
- Do not remove or rename existing switches. Add new ones with a clear name,
  default and documented status.
- Preserve the approved lighting baseline: `DIFFUSE_LEVEL = 0.6`, renderer 6
  off by default unless the documented baseline enables it, and the fixed
  RT-off diffuse fallback. Do not reintroduce removed switches such as
  `VICTORY_AMBIENT` / `VICTORY_AMBIENT_AIR`.

## Assets and data

- Never commit game files, proprietary data, crash dumps, title files,
  screenshots, logs, caches or saves. See `docs/asset-policy.md`.
- Do not paste proprietary bytes, hashes of game data, or long hex/base64
  runs into source or docs.
- Do not upload or attach crash dumps, title executables or screenshots to
  issues, pull requests or chat.

## Verification

- Run `cargo check`, `cargo test` and a release build for the affected crate
  before claiming success.
- Run `cargo xtask policy` and confirm it reports `N files ok` with no
  violations.
- Do not run `cargo fmt` bare. Use `cargo fmt -- --check` for verification, or
  format only the files you changed with an explicit path. Bulk formatting
  creates noise and breaks review.
- Do not claim a frame-time, correctness or visual win without receipts.
  Record measurements in `docs/FACTS_LEDGER.md`.

## Communication

- State assumptions and unknowns explicitly. Label unverified claims as
  UNVERIFIED.
- Prefer editing existing documentation in place over creating new top-level
  files outside `contributors/` and `docs/`.
- When in doubt, ask rather than guess.

## Measurement

- Use copied saves and settings, never the live install.
- Use a visible scene anchor, not just a draw-count threshold.
- Report median and p95 frame time, GPU time, copy traffic and dropped draws.
- Keep receipts and hashes; do not delete evidence.
