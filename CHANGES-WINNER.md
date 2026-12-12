# larp-winner 1.5.0 (9 December 2026), against GIMZZY V4.0.4

The sections headed "After 1.1.0" are what 1.5.0 adds; `CHANGELOG.md` lists them in order.

Entries marked "after 1.0.0" are what 1.1.0 adds, with the section "Graphics levels for slower
cards" at the end.

Each entry: what changed, the switch in `bin\extra-env.txt` (or the default in the exe), and how it
was checked. "Measured" means bench laps and play sessions on the one build PC named in README.md.

## On by default

| Change | Switch | Checked |
|---|---|---|
| The NVIDIA driver keeps its own shader cache per exe; a saved pipeline loads in milliseconds only when that cache holds it. New code loads every saved pipeline once at the start (a list remembers which) so none is a hitch in play. | `LARP_DRIVER_FILL=1` | Measured: 67,912 pipelines filled, 5,981 of them took 30 ms or more each (each a hitch otherwise); the lap after it had 0 waits for pipelines, worst frame 43.9 ms against 55-80 ms. |
| The state siblings of the pipelines you drew stay made after the start (same shaders, other state). | `LARP_KEEP_SIBLINGS=1` | Measured with the above. |
| A draw whose pipeline is still being made is left out for that frame instead of freezing the game; urgent pipeline threads at top priority. These are larp's own switches, off in GIMZZY's package. | `LARP_COMPILE_ASYNC=1`, `LARP_URGENT_THREADS=1` | Measured: 8 in 10 freezes of 120 ms and more had a game thread waiting for a pipeline; none after. |
| New code: idle pipeline makers help the urgent threads with first draws; a pipeline that loads quickly is waited for up to 8 ms a frame so the object does not show a frame late. | `LARP_URGENT_HELP=1`, `LARP_ASYNC_GRACE=8` | In use in play sessions; no A/B run of its own. |
| The game's 25 static samplers are made first, in a fixed order, at every start. On NVIDIA a saved pipeline otherwise reads through whatever sampler sits at its saved place in that run (black or blocky shadows, dark surfaces, from the second start on). The code came with GIMZZY V4 (from DelusionFix), switched off there. | `LARP_SAMPLER_ORDER=1` | Offline: all 60,411 translated shaders of the build PC's cache use only those 25 samplers. Played since: the black shadows are gone on the build PC. |
| New code: a texture slot written while its streamed texture was still loading read nothing until the game wrote it again. It is now filled by the same step that sends the texture's first levels. | in the exe; `LARP_CREATION_SLOTS=0` turns it off | Unit test; played since, the log shows it filling slots. |
| DLSS frame generation is not switched off and on while another program's window has the focus (it pauses by itself there). | in the exe | Code review against a session log that showed four such cycles. Not yet run in game. |
| CPU fixes in the layer: the freed-slot cursor, the write-watch gap scan and its binary search, a half-size FFT convolver for audio. | in the exe | Bench laps. |
| The log lists the game's own value of every known setting at the first apply. | in the exe | In use. |

`configure.cmd` also takes a dragged folder (into its window or onto the file), the game's exe
itself as an answer, and asks again after a wrong answer instead of closing.

After 1.0.0: the log says every 5 s how busy the card is by Windows' own count, for this process by
engine kind and for other programs (`LARP_CARD_BUSY=0` turns it off). One thread, nothing on a frame's path. The same look lists the threads that used most of a core, so a log
shows whether a frame rate is held by the card or by one thread of the processor.

After 1.0.0, fixed: `LARP_DRIVER_FILL` judged the driver's cache emptied from one slow probe at a
start and then created every saved pipeline again during play (seen once: 79,912 pipelines, though
the cache still held every entry). It now takes three slow probes in a row. Unit-tested.

## Optional, off unless set

- `LARP_UI_PLANE=on`: with frame generation, the HUD and minimap in their own 4K layer.
- `LARP_STREAM_FOLLOW=1` (new after 1.0.0): the game's own streaming budgets follow the video memory
  Windows gives, a sixteenth at a time, down to half; for playing beside a program that holds part
  of the card. Unit-tested, not yet run in game.
- `LARP_SWAP_BUFFERS=2..4`, `LARP_LEGACY_MUL=near|plain`: tried, no measurable gain.
- `LARP_FILE_PATCH_DIR=<folder>`: serves replaced pieces of the game's archives from a folder.
- A `native` Cargo profile (the builder's own CPU): not for sharing, not used for this exe.

## Not changed

Everything else is GIMZZY V4.0.4 as shipped: `CHANGES.txt` is GIMZZY's list and its known issues
still apply. The MFG Unlocker is someone else's mod and is not included, as in GIMZZY's package.

## Graphics levels for slower cards

The Graphics setting (F10, `graphics` in settings.ini, `LARP_GRAPHICS`) has two new values beside
`default` and `ultra`:

- `performance`: the game's heavy quality settings (lighting, global illumination, volumetrics, water,
  particles, reflections, shadows and others) one level under the game's own, detail distances at 0.75.
- `low`: the same settings at their lowest, detail distances at 0.5.

Ray tracing keeps its own setting; textures are left alone. A value you set yourself on the Untested
page wins. Unit-tested; not yet measured or looked at in game.

## After 1.1.0: performance dashboard on F9

F9 steps a dashboard in the top left corner: all of it, a small view, hidden. F11 is not a key of
the port. GIMZZY's own F9 panel is kept behind `LARP_PERF_CLASSIC=1`. `LARP_DASHBOARD=1` shows it from the start. It costs nothing while hidden but one note of
memory every 10 seconds, which is what lets the leak check cover the run from its start.

What it shows, all measured: the game's frame rate and the rate shown with frame generation, a graph
of the last 184 frames, the last minute's 1 % and 0.1 % lows and longest frame; how busy the card is
by the layer's own clock and by Windows' count, and what a frame waited for the card; this process's
and the PC's processor load and the three busiest threads; RAM, PC memory free, video memory against
its target and budget, growth per minute and a leak check; the shader cache's size and limit, how
much came from the cache, what is compiling, compile and load times, draws that waited or were left
out; streaming in and out; and the last minute's long frames, each with a probable cause.

A long frame's cause is what the layer's counters show moved during that frame, strongest evidence
first. It is headed "probable" because it says what coincided; a frame none of the counters explains
says "cause unknown" (the game itself, or something else on the PC).

How it was checked: unit tests of every calculation; the layout drawn to an image by the game's own
drawing code with sample, empty and extreme inputs (no row overlaps or runs past the edge, and it is
drawn smaller rather than not at all on a small output); and the whole show/hide path run in a test
without the game. It has not been seen in game yet.

## After 1.1.0: sharper texture filtering (optional, off)

`LARP_ANISOTROPY=16` (2 to 16) in `bin\extra-env.txt`: the samplers the game made anisotropic (2x to 8x in
the console build) filter at that level at least, so ground and road textures stay sharp at flat angles.
Only the game's five anisotropic samplers change. A pipeline that uses one of them gets another root
signature, so its saved blob is another file: the first start with the switch compiles those pipelines
again (1,349 of about 25,700 on the build PC, about a minute at the loading screen), and the blobs saved
without it stay good for a start without it. Unit-tested, and run in one short session on the build PC
with no new errors; its cost on the card is not measured.

## After 1.1.0: speckle filter keeps colours

The speckle filter (on by default) replaced a lone bright pixel with each colour channel's greatest value
among its 8 neighbours, taken apart. Where the neighbours differ in hue, at an edge or on glinting water,
that is a colour none of them has. It now takes the neighbour that is brightest. Which pixels count as
specks is unchanged. A compile test covers the shader; not yet seen in game.

## After 1.1.0: rendering view and three rendering fixes (exe 7D60FEA6)

F9 steps performance, rendering, small view, hidden. The rendering view is read only; its figures
are the port's counters (see `crates/larp-gpu/src/overlay/dash/render.rs`, first comment).

Found by reading the play log of 8 December and the code behind each warning, then fixed:

- A typed buffer view of 12-byte elements must begin a whole number of elements into its host
  buffer. The game's main heap copy could serve such a view from a second buffer placed one or two
  64 KiB lines later in the same host heap, but not for a view in the heap's first lines, which was
  left empty (the log's "not on an element of its host copy, left null offset=44080 element=12").
  The host heap now has two lines in front of the copy, and the second buffer begins in them.
- With frame generation by DLSS at the window's size, the picture given as "without interface" was
  a plain copy while the picture shown went through the speckle filter or an exposure offset.
- The upscaler's history survived any number of frames the game did not upscale.
- The F10 choices 5x and 6x for frame generation were capped to 4x in code.

Found and not fixed: compute shader `eae3498e6553afa8` needs 64-lane waves (see `ROADMAP.md`).

How it was checked: unit tests (larp-gpu overlay, pipeline, pager and shadow sets 69 passed;
larp-game 60; larp-hle 106), and the refused shader reproduced with the offline translator. Nothing
of it has been seen in game, and no frame rate was measured for it.

## After 1.5.0 (exe 26F3D5BE, names itself 1.5.1; not released)

| Change | Switch | Checked |
|---|---|---|
| The title's pad is the host pad last moved, not a join of all of them: a device resting off centre no longer holds the sticks | in the exe; `LARP_PAD_MERGE=1` joins as before | unit tests; one start on the build PC with no pad connected |
| MFG Unlocker is also found in `bin\` and the package folder; the start window says whether it is installed; the F10 line is short | in the exe and `bin\launch.ps1` | unit; one start on the build PC loaded it from `bin\mfg` |
| A card that reports no ray tracing tier 1.1 is named in the start window and in F10 > Ray tracing | in the exe | builds; cannot show on the build PC |
| The start menu says the screen-size default is the sharpest and names 2560x1440 for more frames | `bin\menu.ps1` | parse only |

## After 1.5.1 (exe 50FA0927, names itself 1.5.2, unreleased)

- `crates/larp-gpu/src/framelimit.rs` (new): what limited the frame rate in the last second
  (frame cap, graphics card, processor side), from the meter's figures. Read by the dashboard only.
- `crates/larp-gpu/src/overlay/dash.rs`: two rows in the GPU section, the limit and the render side.
- `crates/larp-gpu/src/dlss.rs`: `taken_scale()` for that row. `frame.rs`: `interval_ms()`. `host.rs`: the
  meter calls `framelimit::second`.
- `crates/larp-game/src/settings.rs`: frame-rate cap 45.
- `bin/launch.ps1`: options.ini frame_rate 45, 90, 120, 144 accepted.

## After 1.6.2 (exe 03C7264B, names itself 1.6.3, unreleased)

Saves, 11 December 2026 (`crates/larp-hle/src/modules/xgamesave.rs`): `patiently` around the
committing rename, the delete's rename and the clearing of an unfinished version (waits of 5 to
160 ms while Windows answers 5, 32, 33 or 145); `current()` leaves a leftover it cannot remove;
`refused` writes one warn line for every result the title is told failed. No switch. Six unit
tests, the first showing the plain rename refused with error 5 while a file in the folder is
open. Not run in the game.

## After 1.6.1 (exe 787DCD48, names itself 1.6.2, unreleased)

From VODKA 0.5.5 (skuza, GPL-3.0-or-later), 10 December 2026: `LARP_GAME_LANGUAGE` (kernel.rs,
xpackage.rs), `LARP_HIDE_PIPELINE_BANNER` (pipeline/make.rs), mouse labels for right-stick prompts
(prompts.rs). Compiled only, not run.

## After 1.5.2 (exe 0500A37F, names itself 1.6.0, unreleased)

From GIMZZY 4.5.2, merged three-way against the 4.0.4 base (154 files; ours kept where both had
the same thing: the storage readers, `cardbusy.rs`, `pipeline/fill.rs`, `pipeline/make/popin.rs`):

- `crates/larp-shader`: `fold.rs` (new), `tile_alloc.rs` (new), `emit/postfx.rs` (new), `emit/lower.rs`,
  `emit/mod.rs` and the translator's other files; `shaders/replace/*.hlsl` (64 sources reworked).
- `crates/larp-gpu`: `sampler.rs` (second mip bias), `skodar.rs`, `dlssfg.rs` (camera),
  `pipeline/roots.rs` (new), `poolheap.rs`, descriptor and budget files.
- `crates/larp-hle`: `modules/apu.rs` (XMA, phone calls); `crates/larp-core/src/config.rs` (data folder).
- `apps/larp`: `subrender_order.rs` (new, the recording order), the fast-turn motion vector patch,
  the turn limit patch.
- `bin/launch.ps1`, `bin/nvidia-profile.ps1`, `bin/extra-env.txt` (`LARP_F16_NATIVE=1`),
  `bin/shader-replace/` (GIMZZY 4.5.2's 156 compiled files).

From VODKA 0.5.4, by hand:

- `crates/larp-hle/src/modules/gameinput/playstation.rs`, `ps5_trigger.rs`: VODKA's, adapted;
  `touchpad.rs`: new, VODKA's. `gameinput.rs`: HID pads join the hub's slots, their rumble,
  `release_dualsense` for every way out, `icons_for_pads`. `gameinput/sdl.rs`: SDL leaves Sony
  pads alone unless `LARP_DS_SDL=1`. `kernel.rs`, `d3d12x.rs`: the release on exit paths.
  `Cargo.toml`: two windows-sys features (already on disk).
- `crates/larp-game/src/settings.rs`, `crates/larp-hle/src/settings.rs`: `ds_trigger_strength`,
  `ds_touchpad`, `ds_reader`, light bar `game`; `key_icons` removed (the pictures follow the device).
- `crates/larp-gpu/src/poolheap.rs` (residency, overlap limit), `streamline.rs`, `skodar.rs`
  (warning 39), `pipeline/make.rs` (memory guard), `staging.rs` (spare arenas), `pipeline.rs`,
  `wcheap.rs`, `descriptor/host.rs`, `shadow.rs`, `build.rs`.
- `apps/larp/src/run.rs`: the display kept awake.

Added the same evening (exe 0500A37F):

- `crates/larp-formats/src/abc.rs` (new), `gfx.rs`, `crates/larp-game/src/prompts.rs`,
  `prompts/hook.rs`, `prompts/playstation.rs`: as VODKA 0.5.4 has them (live icon classes).
- `crates/larp-hle/src/modules/gameinput.rs`: `LastInput`, `MovedPads`, `note_pads`;
  `crates/larp-hle/src/mouselook.rs`: the mouse's note. `apps/larp/src/run.rs`: the pick and
  `LARP_PROMPTS`. `crates/larp-hle/src/settings.rs`, `settings/file.rs`,
  `crates/larp-game/src/settings.rs`: `key_icons` out.
- `Cargo.toml`, `Cargo.lock`, `crates/larp-gpu/Cargo.toml`, `crates/larp-gpu/src/heaptrack.rs`: mimalloc 0.1.52.
- `apps/larp/src/agility.rs`: SDK version 621; `bin/D3D12/*.dll` 1.621; `bin/shader-replace/6_10/` (six files).

Added late the same evening (exe 89BF5527):

- 64 source files: the build's own name in the window title, menu, panels and log; comments
  reworded; per-file notice lines point to COPYRIGHT-WINNER.txt (the list is there).
- `crates/larp-gpu/src/reshade.rs` (new), `lib.rs`, `host.rs` (one call before the device): ReShade
  from `bin\reshade`.

Switches added: `LARP_RESHADE`, `LARP_RESHADE_DLL`, `LARP_PROMPTS`, `LARP_DS_SDL`, `LARP_DS_TRIGGER_STRENGTH`, `LARP_DS_TOUCHPAD`,
`LARP_RESIDENCY_ALIAS_POOL`, `LARP_ALIAS_OVERLAP_LIMIT`, `LARP_COMPILE_MEMORY_GUARD`, `LARP_KEEP_AWAKE`.
