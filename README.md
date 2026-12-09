# larp-winner

A modified version of the **GIMZZY build of larp** (GIMZZY V4.0.4), tuned against stutter, pop-in
and black or blocky shadows. Everything GIMZZY's package does, this one does the same way: same
launcher, same menus (F9 panel, F10 settings), same saves and settings folder.

**Thank you, GIMZZY, for the base build.** All of this stands on GIMZZY's work and on larp itself.
This is my own fork of it: I fixed the black shadows, cut the stutter and pop-in, and kept
everything else as GIMZZY shipped it.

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

## What is different from the GIMZZY build

Short version; `CHANGES-WINNER.md` has each change, the switch that turns it off, and how it was
checked.

- **Stutter when new areas load**: the NVIDIA driver's own shader cache is filled once at the start,
  draws no longer freeze the game while a pipeline is made, and the pipelines next to the ones you
  drew stay ready.
- **Pop-in**: idle pipeline threads help with first draws; a quick pipeline load is waited for
  briefly instead of the object showing a frame late.
- **Black or blocky shadows on NVIDIA**: the fixed sampler order that GIMZZY ships switched off is
  on, so saved pipelines read their textures through the right samplers at every start.
- **Textures that stay black after loading**: a texture slot written while its texture was still
  loading is filled when the texture arrives.
- **Frame generation** is no longer switched off and on while another window has the focus.
- CPU-side fixes in the layer's own bookkeeping.

All of it is switched in `bin\extra-env.txt`, one line each, with a comment. Take a line out to get
GIMZZY's behaviour for that part. `play-safe.cmd` starts with every switch off, for a comparison.

## What was and was not tested

Built and measured on one PC only (8-core Zen 5, RTX 5080 16 GB, 32 GB, Windows 11, driver 621.47).
The stutter and pop-in changes ran in bench laps and play sessions there. The sampler order and
the texture-slot fix have since been played: black shadows and broken-looking objects are gone on
that PC. The frame-generation fix and `LARP_STREAM_FOLLOW` were checked by code review and unit tests
only. Nothing here was run on AMD or Intel cards.

## Windows Defender

On the build PC, Defender's machine-learning detection flagged `larp.exe`, the original GIMZZY one
and rebuilt ones alike. If that worries you, build it yourself: the full source is in `src\`.

## Building from source

Rust toolchain as named in `src\rust-toolchain.toml`, the Windows SDK and `dxc` on the path:

    cd src
    cargo build --release -p larp

Copy `src\target\release\larp.exe` over `bin\larp.exe`.

## Mods

The main build has none. Optional mods are in `mods\`, each a folder you drag into `bin\`;
`mods\README.md` has the steps. The first one is Open Interiors (needs VISE, which is not included).

## Licence and credits

GNU General Public License, version 3 or later (`LICENSE.txt`). larp belongs to its authors and
contributors; the GIMZZY build to GIMZZY, whose attribution is kept in the window title, the F10
menu, the log and `COPYRIGHT-GIMZZY.txt`; `CREDITS.txt` names the others. `COPYRIGHT-WINNER.txt`
covers this version's changes. Third-party files in `bin\` are under `THIRD-PARTY-NOTICES.txt`.
