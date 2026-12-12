# larp-winner

My own fork of larp, tuned against stutter, pop-in and black or blocky shadows. Current version:
**1.6.3**. It started from the GIMZZY build of larp (V4.0.4) and has been developed on its own
since: same launcher, same keys (F9 performance, F10 settings), same saves and settings folder.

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

Needs Windows 10/11 x64 and an NVIDIA card with a current driver.
`README.txt` is the guide to options, keys and troubleshooting.

## New in 1.6.3

A fix for saves. **Unit-tested only: it has not been run in the game yet.**

- **"Couldn't autosave"**: a save could fail when another program (a virus scanner, the search
  indexer) was reading the save files at that moment, because Windows then refuses the last step
  of the save. That step now waits for the file to be let go, up to about a third of a second.
  Whether this is what a given player saw is only settled by their log.
- **The reason for a refused save is in the log** (`game save: ... refused`): folder not
  writable, disk full, over the quota, a save too large.
- Saves and settings are where they were; nothing is converted.

## New in 1.6.2

Three small parts from VODKA 0.5.5 (skuza). **Compiled only: none of them has been run in the game
yet.** All are off unless set in `bin\extra-env.txt`, except the labels.

- **Game language**: `LARP_GAME_LANGUAGE=es-MX` (or de-DE, en-US, es-ES, fr-FR, it-IT, ko-KR,
  pl-PL, pt-BR, pt-PT, ru-RU, zh-CN, zh-TW) sets the game's own language, whatever Windows is set to.
- **No compile bar**: `LARP_HIDE_PIPELINE_BANNER=1` stops drawing "Compiling pipelines" at the top;
  the game still waits at its menu until they are made.
- **Mouse labels**: with keyboard and mouse, prompts for the right stick show `Mouse` or an arrow
  in place of the pad's (R) picture.
- ReShade 6.8.0 stays in the package as in 1.6.1.

## New in 1.6.1

- **ReShade 6.8.0 is in the package** (`bin\reshade\ReShade64.dll`, the official file from
  reshade.me, with its licence beside it) and loads at every start; Home opens its menu. Effect
  files are not included: put a shader pack in `bin\reshade\reshade-shaders` (`INSTALL.txt`).
  `LARP_RESHADE=0` in `bin\extra-env.txt` starts without it.
- In 1.6.1 the program itself was the one of 1.6.0 (exe `89BF5527`).

## New in 1.6.0

- **Faster.** The bench lap (Xbox Series X profile, 2560x1440 output, DLSS performance, frame
  generation off, RTX 5080) went from 42.5 and 43.3 game frames a second on 1.5.2 to 46.5 to 50.4
  on 1.6.0 over six valid laps: 4 to 7 more, about 10 to 17 %. Numbers and limits under
  "How good is it".
- **ReShade is supported.** The program loads `bin\reshade\ReShade64.dll` by itself before the
  graphics device is made; Home opens ReShade's menu. No `dxgi.dll` beside the program, and
  `LARP_RESHADE=0` starts without it. (1.6.0 came without the file; 1.6.1 includes it.)
- **Sharper distant textures under DLSS and FSR**: the game's own texture sharpening offset for the
  upscaler was being dropped and is now applied.
- **Button pictures follow what you last used**: keyboard keys after the keyboard or mouse,
  PlayStation symbols after a DualSense or DualShock 4, Xbox pictures after another pad, live. The
  manual icon setting is gone.
- **PlayStation pads are read directly** over USB or Bluetooth: adaptive triggers, light bar,
  rumble and touchpad swipes, with settings in F10. Unit tested; **not yet tried with a real pad.**
- **Video memory under pressure**: fixes for cards with less memory (heaps kept resident, overlaps
  limited to the bytes in common) and a guard that pauses shader compiling when system memory runs
  short. Not measured on an 8 GB card.
- mimalloc as the allocator, Microsoft's D3D12 Agility SDK 1.621, the display kept awake while the
  game runs, and the window, the F10 menu and the log carry this build's own name.

The first start after updating builds every shader pipeline again, once (15 to 18 minutes on the
build PC). `CHANGELOG.md` has every change and how far each was checked.

## New in 1.5.0

- **Performance dashboard on F9**: frame rate, 1 % low, card load and video memory in the corner;
  press again for a rendering view, a small view, and to hide. Every figure is measured.
- **Keyboard driving**: at the wheel W is gas, S brake, A and D steer, Space the handbrake.
  Quick key taps and clicks are no longer lost between two reads of the game.
- **Fixes brought in from LarpCity v1.3.0** (another GPL-3 fork of the same base, credited in
  `CREDITS.txt`): frame generation gets the game's real camera, two crash guards, the shader that
  drew nothing is waited for, safer cache files, faster file reading.
- **Rendering fixes**: empty 12-byte buffers (missing shadows), frame generation shown a different
  picture than the screen, the upscaler keeping its history across a pause, frame generation 5x
  and 6x giving 4x.
- **The start menu offers your screen's own resolution** on Enter, so the picture is not stretched
  by Windows.
- See-through panels, the speckle filter keeps colours, the cache folder's size is measured with
  an optional limit, `LARP_ANISOTROPY`.

The first start after updating compiles the shaders again, once. `CHANGELOG.md` has every change.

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

Measured on the one build PC (RTX 5080, DLSS performance, Xbox Series X profile):

- **1.6.0 against 1.5.2**, the same self-flying 4.7 km lap through the city, 2560x1440 output, frame
  generation off: 1.5.2 flew it at 42.5 and 43.3 game frames a second; 1.6.0 at 47.5, 47.7, 49.2,
  50.4, 49.2 and 46.5 (six valid laps over one evening). The median frame went from 23.0 ms to
  between 18.9 and 21.1 ms. Most of the gain is the newer shader translator and replacement
  shaders merged from the 4.5.2 source of the base build. Frame generation multiplies what is
  shown on top of that.
- The slowest moments did not get faster: the 1 % low stayed at 27 to 31 frames a second (28.8
  before). The heaviest stretch of the city is bound by the amount of geometry, not by the layer.
- A 3840x2160 output (1920x1088 inside) flew the lap at 41.0.
- The laps were flown with the exes of that evening's steps. The published exe `89BF5527` differs
  from the last one flown only in how ReShade's settings file is started; it was started once and
  ran in the world, with no lap of its own.
- With ReShade loaded and no effect switched on: 44.9 against 46.5 in the lap before it, one lap
  each, so its cost is small but not settled. Effects cost what they cost.
- Not looked at in play yet: any effect in ReShade, PlayStation pads, the button pictures
  switching, 8 GB cards. Nothing was run on AMD or Intel cards.

Earlier, against the base build (V4.0.4):

- 1.5.0 in a play session of 9 December (11 minutes, 2560x1440 output, reduced ray tracing, frame
  generation 2x): about 42 game frames a second (35 to 61), the card 97 % busy, two freezes (0.2 s
  and 0.9 s), both as the world loaded in, none after. That is the same frame rate as before:
  1.5.0 adds fixes and tools, not speed.
- What 1.5.0 adds has unit tests and that one session behind it. Not yet looked at one by one in
  play: keyboard driving, the LarpCity fixes, the four rendering fixes. `PERFORMANCE.md` lists
  what still needs a play test.

From 1.1.0, still true (4K output, ray tracing on):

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

On the build PC, Defender's machine-learning detection flagged `larp.exe`, the base build's
and rebuilt ones alike. If that worries you, build it yourself: the full source is in `src\`.

## Building from source

Rust toolchain as named in `src\rust-toolchain.toml`, the Windows SDK and `dxc` on the path:

    cd src
    cargo build --release -p larp

Copy `src\target\release\larp.exe` over `bin\larp.exe`.

## Mods

The build has none. Mods are separate, one repository each. Open All Interiors:
https://github.com/AvixWinner/open-all-interiors

## Contributors

- **AvixWinner**: owner of this fork; direction, play testing and reports.
- **Claude** (Anthropic's AI model, through Claude Code): the code changes, measurements and documentation.

## Licence and credits

GNU General Public License, version 3 or later (`LICENSE.txt`). larp belongs to its authors and
contributors; the build this started from to its author (`COPYRIGHT-GIMZZY.txt`); `CREDITS.txt`
names everyone whose work is in it. `COPYRIGHT-WINNER.txt`
covers this version's changes. Third-party files in `bin\` are under `THIRD-PARTY-NOTICES.txt`.
