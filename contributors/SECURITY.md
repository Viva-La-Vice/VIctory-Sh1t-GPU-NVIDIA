# Security and provenance

## No sensitive uploads

Do not upload or attach to issues, pull requests or chat:

- crash dumps (`.dmp`, minidumps, WER reports);
- title executables, DLLs, packages or containers;
- screenshots or video captures of the game;
- saves, logs, caches or local configuration files;
- absolute paths from your machine.

These can contain proprietary game data or personal information. Describe the
problem in text and share only the minimal, non-proprietary detail needed to
reproduce it. `cargo xtask policy` and `.gitignore` are the first lines of
defence; history rewrites are required if something slips through (see
`docs/asset-policy.md`).

## Reporting a vulnerability

Report security issues privately to the project owner rather than opening a
public issue. Include the affected version, reproduction steps and impact, but
no proprietary game data.

## GPL provenance for ports

Some upstream forks are GPL-3.0 (for example VIctory-BigCheese). Any code
ported from a GPL source must:

- carry clear provenance (source commit, file and author) in the commit message
  and, where useful, in `docs/FACTS_LEDGER.md`;
- respect the GPL-3.0 licence and its attribution requirements;
- not be mixed with code under incompatible licences without review;
- not import FidelityFX or Agility SDK assets, or any other proprietary SDK
  material.

When in doubt about provenance or licence compatibility, stop and ask before
merging.
