# Changelog

Newest first. `CHANGES-WINNER.md` has the detail of each change and how it was checked. "Checked"
below says how far the evidence goes: **played** (seen in real sessions on the build PC),
**measured** (bench laps or session logs), **unit** (unit or compile tests only).

## Unreleased (branch `dev`)

- **Speckle filter keeps colours.** A cleaned bright pixel takes its brightest neighbour instead of
  the per-channel maximum of its neighbours, which could be a colour not in the picture. Checked:
  unit (shader compile test). Not yet seen in game.
- **`LARP_ANISOTROPY=<2..16>`** (optional, off): the game's five anisotropic texture samplers filter
  at that level at least. Checked: unit; played in two short sessions at 16 with no new errors. Its
  cost on the card is not measured.
- **`INSTALL.txt`** says where saves, settings and the log are.
- Project documents: `CLAUDE.md`, `CUSTOM_FEATURES.md`, `PERFORMANCE.md`, `ROADMAP.md`, this file.

## 1.1.0 (8 December 2026)

- **Graphics levels `performance` and `low`** beside `default` and `ultra`. Checked: unit. Not
  measured, and nobody has looked at each lowered setting in game.
- **Driver-cache fill no longer restarts after one slow probe**; it now takes three in a row.
  Checked: unit.
- **Load line in the log every 5 s**: card load by Windows' count and the busiest threads. Checked:
  played, used for every analysis since.
- **`LARP_STREAM_FOLLOW=1`** (optional, off): the game's streaming budgets follow the video memory
  Windows grants. Checked: unit.
- **`LARP_FILE_PATCH_DIR`** (optional): serves replaced pieces of the game's archives from a folder.
  Checked: played (a patched settings file loaded and took effect).

## 1.0.0 (8 December 2026)

First release, against GIMZZY V4.0.4.

- **Driver-cache fill** (`LARP_DRIVER_FILL=1`): every saved pipeline is created once at the start so
  the NVIDIA driver's own cache holds it. Checked: measured.
- **Sibling pipelines kept** (`LARP_KEEP_SIBLINGS=1`). Checked: measured.
- **Draws no longer freeze the game while a pipeline is made** (`LARP_COMPILE_ASYNC=1`,
  `LARP_URGENT_THREADS=1`, on by default here). Checked: measured.
- **Less pop-in** (`LARP_URGENT_HELP=1`, `LARP_ASYNC_GRACE=8`). Checked: played; no A/B run.
- **Fixed sampler order on by default** (`LARP_SAMPLER_ORDER=1`), which removes black or blocky
  shadows on NVIDIA from the second start on. Checked: played.
- **Texture slot written during a streamed load is filled** instead of reading nothing. Checked:
  unit, played.
- **Frame generation is not cycled off and on when another window has focus.** Checked: code review
  against a session log.
- **Three processor-side fixes** (freed-slot cursor, write-watch gap scan, half-size audio FFT).
  Checked: measured (bench laps).
- **The log lists the game's own value of every known setting.** Checked: played.
- **`configure.cmd`** accepts a dragged folder and asks again after a wrong answer.
