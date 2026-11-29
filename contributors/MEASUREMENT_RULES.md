# Measurement rules for VIctory-NVIDIA

Performance and correctness claims are only as good as the measurement behind
them. These rules keep claims honest.

## Copies, not the live install

- Always copy the save and settings files into a scratch directory before a
  run. Never point the harness at the live install data.
- Keep the same copied save, settings and camera path across both arms of an
  A/B comparison.
- Record the source save/settings hashes and the copied paths in the receipt.

## Visible anchor

- Use a visible scene anchor (a known frame, camera pose or timed window),
  not only a draw-count threshold. The harness's 500-draw threshold can exclude
  genuinely culled scenes.
- Confirm the anchor frame visually before trusting timing numbers.

## Metrics

- Report median and p95 frame time (ms/frame), GPU time, copy traffic and
  dropped draws for both arms.
- Use the same binary, settings and hardware in both arms.
- Run at least two repeats, including a warm-cache run where relevant.
- Keep game assets and derived captures outside the repository.

## Visual checks

- Visual correctness beats frame time. A faster black or corrupted scene is not
  a win.
- Check scene changes, HUD, moving camera and the pub/bar scene.
- Record any visual defect and reject the candidate timing if defects appear,
  even when numbers improve.

## Receipts and hashes

- Save command lines, stdout, stderr and logs under `target\4gb-ab`.
- Record binary SHA-256 hashes for both arms.
- `cargo xtask policy` must report no violations after the change.
- Record the outcome in `docs/FACTS_LEDGER.md` with dates and receipt paths.
- Do not delete or overwrite evidence; add new receipts alongside old ones.

## Defaults

- A switch stays default off until the win repeats across runs and the picture
  is certified correct on the reference hardware (Quadro T1000 4 GiB).
