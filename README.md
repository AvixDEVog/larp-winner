# larp-winner

My own fork of larp, tuned against stutter, pop-in and black or blocky shadows. Current version:
**1.1.0**. It is a modified version of the GIMZZY build (V4.0.4), which is the base it started
from: same launcher, same menus (F9 panel, F10 settings), same saves and settings folder.

**No game files are in this package.** You need your own copy of the game's Xbox Series files.

## Start

1. Download the repository (or `git clone` it) into any folder. Nothing in it is tied to a path.
2. `configure.cmd` once: it asks for the game's folder (the one holding
   `game_scarlett_master.exe`). Type or paste the path, or drag the folder from Explorer into
   the window and press Enter; dragging the folder onto `configure.cmd` works too. Then it asks
   where the shader cache goes.
3. `play.cmd` starts the game.

The first start compiles every shader pipeline. That takes long, once; leave it at the compile
screen. Later starts load them.

Needs Windows 10/11 x64 and an NVIDIA card with a current driver, as the GIMZZY build does.
`README.txt` is GIMZZY's own guide (options, keys, troubleshooting) and still applies.

## New in 1.1.0

- **Graphics levels for slower cards**: the Graphics setting (F10) has `performance` and `low` beside
  `default` and `ultra`. They lower the game's own heavy quality settings (lighting, global
  illumination, volumetrics, water, shadows and others) and the detail distances. Off unless you
  pick one.
- **The driver-cache fill no longer starts over after one slow start.** 1.0.0 could judge the
  NVIDIA cache emptied from a single slow probe and compile everything again.
- **A load line in the log every 5 s**: how busy the card is by Windows' own count and which threads
  use most of a core, so a log shows whether the card or the processor holds the frame rate.
- **Optional, off**: `LARP_STREAM_FOLLOW=1` makes the game stream less when another program holds
  part of the video memory.

## How good is it

Measured on the one build PC (RTX 5080, 4K output, DLSS performance, ray tracing on):

- Stutter: in the check run no frame waited for a shader pipeline and the worst frame was 44 ms;
  runs before the changes had worst frames of 55 to 80 ms and freezes of up to seconds.
- Black shadows and broken-looking objects: gone in play on that PC.
- Frame rate: **not higher than the base build.** The card is the limit there (84 to 97 % busy from
  the game alone) and nearly all of that is the game's own work. About 35 game frames a second in
  the city at those settings; frame generation multiplies what is shown, not that number.
- Not measured: the new graphics levels (no numbers yet, and nobody has checked how each lowered
  setting looks), anything on AMD or Intel cards, anything on a slower PC.

## What is different from the base build

Short version; `CHANGES-WINNER.md` has each change, the switch that turns it off, and how it was
checked.

- **Stutter when new areas load**: the NVIDIA driver's own shader cache is filled once at the start,
  draws no longer freeze the game while a pipeline is made, and the pipelines next to the ones you
  drew stay ready.
- **Pop-in**: idle pipeline threads help with first draws; a quick pipeline load is waited for
  briefly instead of the object showing a frame late.
- **Black or blocky shadows on NVIDIA**: the fixed sampler order, switched off in the base build, is
  on, so saved pipelines read their textures through the right samplers at every start.
- **Textures that stay black after loading**: a texture slot written while its texture was still
  loading is filled when the texture arrives.
- **Frame generation** is no longer switched off and on while another window has the focus.
- CPU-side fixes in the layer's own bookkeeping.

All of it is switched in `bin\extra-env.txt`, one line each, with a comment. Take a line out to get
the base build's behaviour for that part. `play-safe.cmd` starts with every switch off, for a comparison.

## What was and was not tested

Built and measured on one PC only (8-core Zen 5, RTX 5080 16 GB, 32 GB, Windows 11, driver 621.47).
The stutter and pop-in changes ran in bench laps and play sessions there. The sampler order and
the texture-slot fix have since been played: black shadows and broken-looking objects are gone on
that PC. The frame-generation fix, `LARP_STREAM_FOLLOW` and the new graphics levels were checked by
code review and unit tests only. Nothing here was run on AMD or Intel cards.

## Windows Defender

On the build PC, Defender's machine-learning detection flagged `larp.exe`, the original GIMZZY one
and rebuilt ones alike. If that worries you, build it yourself: the full source is in `src\`.

## Building from source

Rust toolchain as named in `src\rust-toolchain.toml`, the Windows SDK and `dxc` on the path:

    cd src
    cargo build --release -p larp

Copy `src\target\release\larp.exe` over `bin\larp.exe`.

## Mods

The build itself has none. Optional mods are in `mods\` (in the repository and in the
`-with-mods` zip), each a folder you drag into `bin\`; `INSTALL.txt` has the requirements and steps; `mods\README.md` has the steps. The first one is Open Interiors (needs VISE, which is not included).

## Contributors

- **AvixWinner**: owner of this fork; direction, play testing and reports.
- **Claude** (Anthropic's AI model, through Claude Code): the code changes, measurements and documentation.

## Licence and credits

GNU General Public License, version 3 or later (`LICENSE.txt`). larp belongs to its authors and
contributors; the GIMZZY build to GIMZZY, whose attribution is kept in the window title, the F10
menu, the log and `COPYRIGHT-GIMZZY.txt`; `CREDITS.txt` names the others. `COPYRIGHT-WINNER.txt`
covers this version's changes. Third-party files in `bin\` are under `THIRD-PARTY-NOTICES.txt`.
