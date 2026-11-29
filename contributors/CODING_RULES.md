# Coding rules for VIctory-NVIDIA

## Rust style

- Edition 2024, toolchain pinned in `rust-toolchain.toml` (Rust 1.98.1).
- Match the surrounding code's formatting and naming. Do not introduce a new
  style.
- Prefer small functions with clear ownership. Avoid `unwrap()` in runtime
  paths; propagate errors or use explicit fallbacks.
- Keep unsafe blocks minimal and commented with the invariant they rely on.
- No new warnings in touched crates if avoidable; the build is warning-tolerant
  but review is not.

## Switch conventions

- Environment switches are read through the existing `VICTORY_*` machinery in
  `apps/victory/src/play.rs` (`SETTINGS` and `KEPT`).
- A new switch must be:
  - named `VICTORY_<FEATURE>` in SCREAMING_SNAKE_CASE;
  - default off (`0` / `false` / empty) unless documented otherwise;
  - listed in `README_DEVELOPERS.md` switch reference with default and status;
  - recorded in `docs/FACTS_LEDGER.md` when it changes status.
- Switches that survive an F1 restart must be added to `KEPT`. Switches that
  must reset on restart stay in `SETTINGS` only.
- Never flip a default without the review checklist in `README_DEVELOPERS.md`.

## Counters and diagnostics

- Use bounded counters, not per-query or per-texture log lines. A counter
  increments an integer; it is printed periodically or on demand.
- Gate verbose diagnostics behind a switch (`VICTORY_*_AUDIT`, `VICTORY_D3D12_DEBUG`)
  or behind a diagnostics build feature.
- No per-draw, per-query or per-texture `println!`/`eprintln!` in steady-state
  code. Periodic summaries (for example `memory audit frame=...`) are fine.
- Diagnostics that require the D3D12 debug layer must be diagnostics-build only
  and must fail open when the layer is unavailable.

## Testing

- Unit tests live next to the code (`#[cfg(test)]` modules) and must pass with
  `--offline --locked`.
- Tests needing real game files read paths from environment variables and skip
  when unset. They assert on properties, never on snapshots of proprietary data.
- `cargo xtask policy` must pass after any change that adds or modifies files.

## Formatting

- Do not run `cargo fmt` without arguments. Verify with `cargo fmt -- --check`
  or format specific files with `rustfmt <path>`.
