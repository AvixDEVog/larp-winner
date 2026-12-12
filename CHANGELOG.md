# Changelog

Newest first. `CHANGES-WINNER.md` has the detail of each change and how it was checked. "Checked"
below says how far the evidence goes: **played** (seen in real sessions on the build PC),
**measured** (bench laps or session logs), **unit** (unit or compile tests only).

## 1.6.3 (11 December 2026)

Exe `03C7264B`. **Unit-tested only: not run in the game; released so on the owner's word.**

- **"Couldn't autosave" when another program reads the save files.** A save is committed by
  renaming a folder straight after its files are written, and Windows refuses that rename (error
  5) while any program has one of those files open, even only for reading: a virus scanner or the
  search indexer looking at the new files. The title then shows "Couldn't autosave". The rename
  now waits for the file to be let go (up to about a third of a second), and an old or unfinished
  version that cannot be removed yet is left for the next time. Before, it failed every read and
  save of that slot until it could be removed. **Checked: unit** (six tests; the Windows
  behaviour was measured on the build PC outside the game). Not seen in a session on the build
  PC, whose real-time protection is off; reported by another player as a screenshot, without a log.
- **Every refused save is in the log.** One line `game save: ... refused` with the slot and the
  reason (folder not writable, disk full, over the 256 MiB quota, an update over 16 MiB, a name
  not allowed). Before, only a file error from Windows was written.

## 1.6.2 (10 December 2026)

Exe `787DCD48`. Three small parts from VODKA 0.5.5 (skuza, GPL-3.0-or-later). **Compiled only: by
the owner's word nothing was run, not the unit tests and not the game; released so on the owner's
word.**

- **Game language**: `LARP_GAME_LANGUAGE=<locale>` in `bin\extra-env.txt` (de-DE, en-US, es-ES,
  es-MX, fr-FR, it-IT, ko-KR, pl-PL, pt-BR, pt-PT, ru-RU, zh-CN, zh-TW) answers the title's two
  locale questions (`GetUserDefaultLocaleName`, the runtime's user locale). Unset: Windows's own,
  as before.
- **Compile bar hidden on request**: `LARP_HIDE_PIPELINE_BANNER=1`. The hold at the menu stays.
- **Mouse labels**: with keyboard and mouse, prompts for the right stick show `Mouse` or an arrow
  with M in place of the pad's (R) picture (`prompts.rs` as 0.5.5 has it).

Looked at and not taken, because this build has no such code: the red smoke fix (it is in VODKA's
own DXIL optimiser pass `narrow_guarded_selects`), the Ray Reconstruction moire fix, XeSS frame
generation, the DLSS-G re-arm change, the 16:10 sizes (they need VODKA's `larp-ultrawide` crate),
the retired shader list. Not taken yet: the warm pipeline manifest (`ROADMAP.md`).

## 1.6.1 (10 December 2026)

A package release on the owner's word: the program is 1.6.0's (exe `89BF5527`, its log says 1.6.0).

- **ReShade 6.8.0 bundled**: `bin\reshade\ReShade64.dll` (build 6.8.0.2155, 64-bit, with add-on
  support), taken unchanged from `ReShade_Setup_6.8.0_Addon.exe` downloaded from reshade.me on
  10 Dec 2026; the same bytes as the file the owner tested in the game. Its BSD 3-Clause licence is
  `bin\reshade\LICENSE-ReShade.txt`. It loads at every start unless `LARP_RESHADE=0`. Effect
  files are not included (their licences differ file by file).
- ReShade's own files in that folder (`ReShade.ini`, logs, presets, `reshade-shaders`) are ignored
  by Git.

Checked: the DLL's SHA-256 against the official download. **Not checked: a fresh install of this
package started with it** (the owner's play copy runs the same exe and DLL).

## 1.6.0 (10 December 2026)

Exe `89BF5527`, names itself 1.6.0 (`B69674C3` and `0500A37F` were the same before the additions
at the end of this entry). From the owner's requests of 10 Dec 2026: take the good
parts of GIMZZY 4.5.2 and of VODKA 0.5.4 (by skuza). Both were read as source and brought in part
by part (a three-way merge for GIMZZY's, by hand for VODKA's); no file of ours was replaced
blindly. `CHANGES-WINNER.md` has the files and what was left out.

From GIMZZY 4.5.2:

- **Shader translator**: 64-lane wave programs folded for 32-lane cards, the tile-list patch, exact
  reciprocals, the ray query's minimum distance, workarounds for NVIDIA driver 635.05 and for AMD,
  the screen-effect strips; a new shader is compiled once on a cold start. The first start with
  this exe translates and compiles every shader again (22 minutes on the build PC).
- **Picture**: motion vectors follow the camera through fast turns; the second texture bias is
  dropped under an upscaler (sharper textures); frame generation (Skodar and DLSS) is given the
  moving camera; GIMZZY's 64 reworked replacement shaders (`bin\shader-replace` is their compiled set).
- **Sound**: their XMA decoder and the phone call's rate conversion.
- **Memory**: the alias pool for 4K ultra, descriptor and card budget fixes.
- **Launcher**: a resolution saved in the F10 menu is used when the start gives none; the driver
  profile check deletes only the profile it made (`bin\launch.ps1`, `bin\nvidia-profile.ps1`).
- `LARP_F16_NATIVE=1` in `bin\extra-env.txt`, as their package has it: a shorter 16-bit float
  conversion in translated shaders, the same bits for every input by its own derivation.
- Left out: their defaults for new installs, the driver profile's new name, fat LTO, their
  documents. (mimalloc and the Agility SDK 1.621 came in later, below.)

Checked: **measured**. Same session, 2560x1440 output, frame generation off, the bench lap: 1.5.2
flew it at 42.5 fps (median 22.95 ms), this merge at 47.5 fps (median 20.10 ms) on its clean lap.
A second lap read 48.0 fps but the game respawned the player on it, so it does not count. The 1 %
low did not move (27.7 against 28.8 fps). The laps had the 16-bit switch on; its share was not
separated. The first frame took 6 s inside the NVIDIA driver on the two starts after the new
compile (0.8 s before), on the loading screen; the two starts after those had no frame over 1.3 s.
Not looked at by eye: shadows, texture
sharpness, ghosting, sound.

From VODKA 0.5.4 (much of it larpcity/larp's work, credited in CREDITS.txt):

- **PlayStation pads read by the program itself** (`gameinput/playstation.rs`, `touchpad.rs`,
  `ps5_trigger.rs`; VODKA's reader, fitted to our pad hub). DualSense, DualSense Edge and
  DualShock 4, over USB and Bluetooth, without SDL3. With it: the pad's trigger motors are offered
  to the game, rumble goes out in the same report as the trigger effects and the light bar,
  touchpad swipes press the D-pad, and triggers, motors and haptics are let go on every way out of
  the program (exit, a killed process, a failed card). New in F10 and settings.ini: trigger
  strength (strong, medium, weak, off), touchpad (swipes, split, off), pad reader (built in, sdl),
  light bar `game` (the game's colours only). `sdl` (or
  `LARP_DS_SDL=1`) is the route of 1.5.2. Checked: **unit** (159 tests, 38 of them VODKA's).
  **Not tried with a pad: none was connected to the build PC.**
- **Video memory under pressure** (cards of 8 GB): the alias pool's heaps are kept resident at
  high priority, aliased textures overlap only as far as the console shares them (halos at water
  edges), DLSS frame generation's "out of video memory" warning no longer counts as a failure,
  at most four spare upload arenas are kept. Checked: **unit**; the build PC's 16 GB card does not
  reach the condition.
- **Memory guard for the first compile**: at the menu all but two pipeline workers wait while
  Windows has under 2 GiB of commit or free RAM left, until 3 GiB are back
  (`LARP_COMPILE_MEMORY_GUARD=0` turns it off). Checked: **unit**.
- **The display stays awake** while the game runs (pad play sends Windows no key or mouse event);
  `LARP_KEEP_AWAKE=0` leaves Windows' timers.
- Four small faults from larp's tracker (#5466, #5470, #5473, #5488): an unaligned read, a
  write-only unlock, a table kept alive, an entry dropped outside its lock.
- Not taken: VODKA's deferred lists, sharded heap feed and DXIL optimiser (each a rewrite of code
  we changed ourselves; its fast-math default has cost VODKA three picture bugs by its own
  changelog), its launcher, XeSS, the mods folder.

Checked, the whole of 1.6.0 (exe `B69674C3`): **measured**, two valid laps at 47.7 and 49.2 fps
(medians 19.63 and 19.33 ms, 1 % low 26.6 and 29.3 fps) against 42.5 for 1.5.2 in the same
session. One cost seen in the log: the overlap limit makes the alias pool's heap 1,275 MB where it
was 582 MB (2560x1440 output). On a card short of memory `LARP_ALIAS_OVERLAP_LIMIT=0` gives the
693 MB back, and the halos with them.

Added the same evening on the owner's word (exe `0500A37F`):

- **Button pictures follow the device used last** (VODKA 0.5.4's live icons: `larp-formats/abc.rs`,
  `gfx.rs`, `larp-game/prompts.rs`, `prompts/hook.rs`). Keys after the keyboard or mouse,
  PlayStation symbols after a DualSense or DualShock 4, the game's Xbox pictures after another
  pad; prompts already on screen change too. Until anything is used: by the pads connected at
  the start. A pad counts when it moves (a button, or a stick or trigger gone 0.15), so a device
  resting off centre does not turn the pictures. `LARP_PROMPTS=keys`, `playstation` or `xbox`
  holds one look. Checked: **unit**, and the log of a start ("the icon movie carries every look").
  **Not seen switching in the game.**
- **The manual icon choice is gone**: F10 > Button icons, `key_icons` in settings.ini and
  `LARP_KEY_ICONS` no longer exist; a `key_icons` line left in settings.ini is passed over.
- **mimalloc** (Microsoft's allocator, MIT) in place of the system heap for the program's own
  memory and the game's default heap, as GIMZZY 4.5.2 and VODKA have it.
- **Agility SDK 1.621** (`bin\D3D12`, Microsoft's files as GIMZZY 4.5.2's package ships them) and
  six replacement shaders compiled at shader model 6.10 (`bin\shader-replace\6_10`, GIMZZY's
  compiled files; this source cannot compile them without dxc 1.10). The newer runtime makes the
  first start build every shader pipeline again (15 to 18 minutes at the menu on the build PC, over two starts).
  **On the build PC (RTX 5080, driver 621.47) the device does not report shader model 6.10**
  (log: `shader model 6.10 ... supported=false replacements_at_6_10=6`), so the six files are
  found and not used there; the 6.6 files do the work as before.

Checked: **measured**. Two valid laps at 50.4 and 49.2 fps (medians 18.90 and 19.55 ms, 1 % low 30.6
and 30.3 fps, 88 and 101 frames over 33.3 ms) against 47.7 and 49.2 before these four (1 % low 26.6
and 29.3, 423 and 163 such frames): the average is the same within the laps, the long frames are
fewer on these two laps. Which of the four does that was not separated.

Sharper distance was asked for the same evening. What the owner played was a 2560x1440 output
with DLSS performance: 1280x720 inside, stretched to a 3840x2160 screen by the display. Measured
with this code: the screen's own 3840x2160 (1920x1088 inside, 2.25 times the pixels) flies the lap
at 41.0 fps against 47.7 to 49.2 (PERFORMANCE.md). No code change makes 720p inside as sharp or as
steady in the distance; the choice is in the start menu (resolution) and F10 (upscaler mode).

Added late the same evening on the owner's word (exe `89BF5527`):

- **The program carries its own name.** Window title "Americas | LARP Winner"; the F10 menu, the
  performance panel and the background picker say "LARP Winner 1.6.0"; the log starts "LARP Winner
  build". Comments in the source that marked single changes with the name of the build this
  started from are reworded (140 lines in 64 files, no behaviour change). The 32 files' line
  "... - modified build, 2026-12-05" now reads "Modified build, 2026-12-05 and later
  (COPYRIGHT-WINNER.txt)", and that file lists them and says what the line means.
  `COPYRIGHT-GIMZZY.txt` and the credits are unchanged in substance: the licence requires them.
  Not renamed: the data folder `%APPDATA%\GimzzyLarp` (saves, settings, logs).
- **ReShade as an optional add-on** (`crates/larp-gpu/src/reshade.rs`, new). `ReShade64.dll` in
  `bin\reshade` is loaded by the program itself before the device is made; no `dxgi.dll` beside
  `larp.exe`. Its settings, log, presets and `reshade-shaders` stay in that folder; a new
  `ReShade.ini` starts with the effect folders set. `LARP_RESHADE=0` starts without it. ReShade is
  crosire's and is not in this package (INSTALL.txt). Checked: **seen by the owner** (its menu opens
  in the game, ReShade 6.8.0), and its log shows the device, queue and swap chain hooked. One lap
  with it loaded and its menu opened partway: 44.9 fps against 46.5 without (PERFORMANCE.md).
  **Not checked: any effect switched on, frame generation with it, HDR.**
- One start crashed about 80 s in, inside the game (exit 0xC0000094), in the run where ReShade's
  load had failed with Windows error 1114 (before the fix above). Cause not found; not seen in the
  three starts after it.

The entries below are exe `50FA0927`, 1.5.2.

Exe `50FA0927`, names itself 1.5.2. From the owner's request for 60 rendered frames a second at
1440p: measured, not reached (PERFORMANCE.md has the laps). What changed in the program:

- **F9 dashboard, GPU section: two new rows.** "frame rate limited by": frame cap, graphics card
  or processor side, from the last second's frame time, the card's busy share and the cap.
  "render side": the render size as a part of the output's while DLSS or FSR upscales
  (`framelimit.rs`, `dash.rs`). Checked: **unit** (20 dashboard and limit tests). Not yet seen in game.
- **Frame-rate cap 45** added to 30, 40, 60, 90, 120, 144 in the F10 menu and settings.ini
  (`larp-game/settings.rs`). Whether the title's clock steps cleanly at 45 is not known: its step
  comes from the title's own code. Not yet tried in game.
- **Launcher**: options.ini's `frame_rate` may be 45, 90, 120 or 144 as well (`bin/launch.ps1`;
  it refused all but 30, 40, 60). Checked: the script parses.
- Built and removed again: an adaptive render size (each step froze the game for a second and
  left a shadow wrong for a moment) and a join of heap-feed copies (joined under 1 %).

The entries below are exe `26F3D5BE`, 1.5.1.

Exe `26F3D5BE`, names itself 1.5.1. From three players' reports on other PCs.

- **The game follows the pad you last touched** (`gameinput.rs`, `ActivePad`). Before, each stick
  came from whichever host "pad" was pushed furthest, so a device resting off centre (flight
  stick, pedals, wheel, virtual pad) held the sticks for good: one player's character walked in
  circles looking up and the real pad did nothing. Now a pad counts only when a button changes or
  a stick or trigger moves by 0.15; one that only sits off centre never counts.
  `LARP_PAD_MERGE=1` joins the pads as before. Checked: **unit** (3 new tests). The player's own
  case is not confirmed: no log from them.
- **MFG Unlocker: found in more places, and the start window says whether it is installed**
  (`mfg_unlocker.rs`, `bin\launch.ps1`). The package never carried this mod (GIMZZY's does), so
  players coming from GIMZZY lost 3x/4x and nothing said why; the F10 line was cut off before the
  path. The line is short now, `INSTALL.txt` has the step, and the file is also taken from `bin\`
  or the package folder. Checked: **unit** (launcher parse; exe builds). Not tried on an RTX
  20/30/40.
- **No ray tracing is said in the window and in F10 > Ray tracing** (`hostcaps.rs`). One player's
  RTX 2060 reported ray tracing tier 0.0 (driver 595.79; log of 9 Dec): the build then runs no
  program that traces rays, and rooms, lamps and headlights are dark. It was only in the log.
  Checked: **unit** (builds); the warning itself cannot show on the build PC.
- **The start menu says what its default resolution costs** (`bin\menu.ps1`). On a screen wider
  than 2560 it adds: "More frames, softer picture: pick 2560x1440 (versions before 1.5.0 always
  started there)". Why: a player with an RTX 4090 reported 30-45 fps falling to 25-30 after
  updating, which fits the 1.5.0 default moving from 2560x1440 to the screen's size; not
  confirmed (no log). Checked: **unit** (parse).
- `bin\launch.ps1`: the header comment said saves stay in the package folder; they are in
  `%APPDATA%\GimzzyLarp`.

## 1.5.0 (9 December 2026)

Exe `55DA99BC`. Everything below was "unreleased" until this version.

- **The start menu offers the screen's own resolution** (`bin\menu.ps1`). Enter at "Which
  resolution?" now picks the screen's size when it is in the list (read from the video card), in
  place of always 2560x1440. Why: on a 3840x2160 screen the old default drew 2560x1440 (1280x720
  inside, at the upscaler's default half scale) and Windows stretched it to the screen, which
  made distant trees soft. Sessions on the build PC: title frame rate median 42 at 2560x1440
  against 36 at 3840x2160 (1920x1088 inside), different places, so the cost is a rough reading.
  Checked: **unit** (dry run of the menu); the sharper picture is not yet looked at in play.
- **Keyboard driving** (exe `893B8013`). At the wheel of a car, boat or bike, W is gas and S is
  brake (the move up and down keys, beside the mouse buttons as before), A and D steer, and Space
  is the handbrake (the A button there, not what Space presses on foot). The idea and the
  handbrake button are LarpCity v1.3.0's `keyboard_driving`; it is written into this build's own
  `bindings.ini` input, using the seat the build already read. `KeyboardDriving = 0` in
  `bindings.ini` or `LARP_KEYBOARD_DRIVING=0` turns it off; `Handbrake = <key>` rebinds (also in
  F10 > Keybinds). Aircraft are unchanged. Checked: unit tests. **Needs play.**
- **Quick taps are no longer lost.** A key or mouse button pressed and released between two reads
  of the game stays down until one read has seen it (LarpCity v1.3.0's `taps.rs`). Checked: unit
  tests. **Needs play.**
- Not taken from LarpCity's controls: their whole input subsystem (`controls.ini` profiles, flight
  keys, PlayStation pad over HID). Reading the code showed this build already has the raw mouse
  look and keeps the keyboard beside a controller while `bindings.ini` is on.
- **Fixes brought in from LarpCity v1.3.0** (another GPL-3 fork of the same base; exe `0C33CC86`).
  Each is a small port marked in the source, not a merge; nothing is synchronised.
  - **The compute pass missing every frame is fixed.** `CS_CalcRasterClassificationListCounts`
    (`eae3498e6553afa8`) now translates to a 32-lane form. Checked: offline on the build PC with
    Direct3D's debug layer (translated, validated, pipeline created). **Needs play.** The translator
    changed, so **the first start translates every shader again, once** (10 to 30 minutes by
    LarpCity's notes; the old cache entries stay on disk for the build before).
  - **Frame generation gets the game's camera** (their fix for flicker on a driven car's bumper
    and wheels). `LARP_SLFG_MATRICES=0` gives the still camera back. Checked: compile. **Needs play.**
  - **Crash guard**: a descriptor table list short of a record is built whole instead of read past
    its end (their crash after about 30 minutes of play). Checked: compile.
  - **Vertex range overflow** in rectangle draws refused instead of wrapped. Checked: compile.
  - **Eight more one-time bake draws are waited for** instead of dropped (character decoration,
    BRDF and lookup tables: dropped once they stayed black). Checked: compile. **Needs play.**
  - **Loading: each DirectStorage worker reads through its own file handle** on drives without
    seek cost. `LARP_STORAGE_READERS=0` turns it off. Checked: compile; speed not measured here.
  - **Shader cache files**: a leftover temporary file or two writers of the same entry no longer fail.
  - Looked at and left out: their whole translator (it lacks things this build has), their
    stair-step shadow rule (it reverses a GIMZZY choice that removed dark blocks), their submit
    path changes (entangled with code this build does differently).
  - Not done yet: their keyboard and mouse controls (see `ROADMAP.md`).
- **Rendering view on F9** (exe `7D60FEA6`). F9 now steps performance, rendering, small view,
  hidden. The rendering view shows a frame's work (GPU and CPU time, waiting for the GPU, draw
  calls, resource barriers, MB sent to and read back from the card), what was not drawn (draws
  without a shader, indirect draws dropped, shaders the driver refused, buffer views left empty,
  draws left out while compiling), shader cache misses, video memory and streaming requests, ray
  tracing structures built, history resets of the upscaler and of frame generation, warnings and
  errors logged, and frame spikes. Every figure is a counter of the port's; what is not measured
  shows "-". It switches nothing: the F10 menu already has the live switches. Checked: unit.
  **Not yet seen in game.**
- **Fix: buffers of 12-byte elements near the start of the game's main heap were left empty.** The
  last play log named one (44,080 bytes in). The source names the reader of such buffers as the
  shadow tile classifier's entity boxes, so this is a possible cause of entity shadows missing on
  some frames. The heap's copy now has two spare 64 KiB lines in front, which lets every such view
  be placed. Checked: unit (every offset of the first and last lines). **Needs play: watch shadows.**
- **Fix: frame generation was given a picture that differed from the one shown** whenever the
  speckle filter (on by default) or an exposure offset was on, at native window size. DLSS-G treats
  such differences as interface. It now gets the same filtered picture. Checked: unit. **Needs play.**
- **Fix: the upscaler kept its history across a pause or loading screen** unless the game asked for
  a reset itself. After more than a second without an upscaled frame the history is reset. Checked:
  unit. **Needs play: no smear on the first frames after a pause.**
- **Fix: frame generation 5x and 6x in F10 silently gave 4x.** They now ask for what they say,
  within what the generator offers. Checked: compile only. **Needs play; 2x to 4x are unchanged.**
- **The log now says why** indirect draws are dropped and why buffer views are left empty, by
  reason, in every build (before, only a diagnostics build could tell).
- **Regression workflow**: `tools/regress.py` and `REGRESSION.md` (scenes, what to look for, how to
  record a session and compare two). Tried on two earlier sessions' logs.
- **Root cause found, not fixed:** compute shader `eae3498e6553afa8`
  (`CS_CalcRasterClassificationListCounts`) is translated for 64-lane waves and this card has 32;
  reproduced outside the game with Direct3D's own message. See `ROADMAP.md`, open issues.
- **Performance dashboard** (now on F9, top left: see below; `LARP_DASHBOARD=1` shows it from the start). Frames
  (game rate, rate shown with frame generation, frame-time graph, 1 % and 0.1 % lows, longest frame,
  frame-to-frame change), GPU (the layer's clock, Windows' count per engine and for other programs,
  waits for the card), CPU (this process, the whole PC, the three busiest threads), memory (RAM in
  use and committed, PC memory free, video memory against target and budget, growth per minute and
  a leak check), shaders (cache size on disk and limit, share of translated shaders and pipelines
  that came from the cache, compiling now and queued, compile and load times, draws that waited or
  were left out), streaming (the game's streamed pool, MB per second in and out, MB copied per
  frame), long frames of the last minute with a probable cause each, and the dashboard's own cost.
  Every figure is a measurement; a figure that cannot be measured shows "-". Checked: unit (20
  new tests, among them the whole show/hide path run without the game, and the layout drawn to an image
  by the game's own drawing code with sample, empty and extreme inputs). Its drawing takes 0.49 ms per redraw in an optimized build at a 1080-line scale (432 x 887 pixels; it was 1.35 ms before each glyph's pixel cover was kept, which also speeds the F9 panel and the F10 menu, with pixels unchanged at 34 sizes). **Not yet seen
  in game.**
- **The F9 panel shares its frame sampler with the dashboard.** Its 1 % and 0.1 % lows are worked
  out by parting off the slowest hundredth instead of sorting the whole minute (same result, tested
  against the old way on 12 lengths of minute); switching it between whole and compact no longer
  restarts its minute. Checked: unit.
- The panels never create the graphics device themselves (they look at it only once the game has).
- An independent review of the change found no crash, deadlock or F9 regression and seven
  measurement defects, all fixed before the build: the card-wait cause was under-counted on the
  frame after each second's line; draws that waited within the frame's budget or grace were not
  counted; streaming showed 0.0 where there is no streamed memory; the growth row's label and span;
  the cache size now says it is from 5 minutes in; the CPU rows no longer need Windows' GPU counters;
  one test depended on the system's timer.
- **The dashboard's labels are written for a player new to the project** (exe `8AD872A0`): no
  internal words ("the layer's clock", "pipelines", "streamed pool", "no layer counter moved"); the
  game's memory as "in RAM" and "committed"; VRAM as used of what Windows allows, with the target;
  shaders as "translated from cache" and "compiled from cache"; the long frames under STUTTER, their
  causes as "waited on a shader compile", "waited for the GPU", "cause unknown"; "F11 hides" (since replaced: F9 is its key) in the
  title; the panel's cost as one figure. Same measurements, same rows, same size. Checked: unit
  (46 tests of the touched modules) and the layout drawn again with sample, empty and extreme inputs.
  Not yet seen in game.
- **See-through panels** (exe `1A4C033A`). The F10 menu, the compiling screen, the F9 panel and the
  dashboard let the game show through their background. New F10 setting **Panel opacity**
  (Settings page): solid, 85%, 70% (the one unless you pick), 55%, 40%, 25%. Text, bars and lines
  stay solid; the background close around text is darker so it reads over a bright picture, and the
  grey labels are lighter the more shows through. `solid` is the panel exactly as before, copied
  as before; so is every panel with `LARP_PANEL_BLEND=0`, or where the card refuses the blend.
  How: the panel's picture goes into a small texture and is drawn over the frame, blended, by the
  pass that already draws the game's own interface plane (`planes.rs`, one new pixel shader entry).
  Checked: unit, and **the real draw run on Windows' software graphics device** (no game, no
  card): filled, drawn and read back in the five back buffer formats (8-bit RGBA and BGRA, 10-bit,
  10-bit HDR10, float), every pixel within one or two steps of the blend worked out by hand, with
  Direct3D's debug layer on and no error. The HDR10 colours are the copy's to within two steps of
  ten bits. Not yet seen in game. Cost, measured in an optimized test build at the 1080-line
  scale: the dashboard's picture takes 1.3 to 1.4 ms to draw see-through against 0.53 to 0.58 ms
  solid, twice a second; the card's cost of the blended draw is not measured.
- **LARP Winner's own colour**: values, bars, tabs and title lines are ice blue unless you pick
  another under F10, Menu color. GIMZZY's magenta is still there as `magenta`, and a saved choice
  is kept.
- **F9 is the dashboard's key** (exe `43E5B77E`). F9 steps: the whole dashboard, a small view,
  hidden. It is in the top left corner, where GIMZZY's panel was (the game's own HUD is at the top
  right). The small view is five rows: frame rate (and the rate on screen with frame generation),
  frame time, 1% low, how busy the GPU is with the game, VRAM used of what is allowed (amber past
  it). A key press redraws at the next frame, not at the next half second. **F11 is no longer a
  key of the port**: it does nothing here and is passed to the game like any other key, as in
  GIMZZY. `LARP_PERF_OVERLAY=1` now shows the dashboard from the start.
  GIMZZY's own F9 panel is not removed: `LARP_PERF_CLASSIC=1` gives it F9 and the corner back
  (the dashboard then shows only with `LARP_DASHBOARD=1`, at the top right). It is the only place that lists VRAM by
  the layer's pools. Where the dashboard does not fit the window it is drawn smaller, down to
  half size.
- **Look**: on the dashboard the figures are plain white and colour means something: section
  names and bars in the picked colour, amber for what needs a look, green for frame generation.
  See-through panels have round corners, and a corner panel has a faint line around it so its
  edge shows over a dark scene. The line along the top of corner panels is gone. A panel set to
  `solid` is still GIMZZY's rectangle. Checked: unit tests (the F9 steps, the small view's rows
  whatever was measured, the corners), and the blended draw on Windows' software graphics device
  as before. Not yet seen in game. Cost, optimized test build at the 1080-line scale: whole
  dashboard 1.4 ms per redraw see-through, 0.54 ms solid; small view 0.11 ms.
- Not built yet: the dashboard's controls and presets (see `ROADMAP.md`).
- **The cache folder's size is measured** once per run, five minutes in, on a low-priority thread,
  and logged (`disk cache: its size`). On the build PC: 14.8 GB in all, 60,411 translated shaders
  in 3.0 GB and 122,528 pipeline blobs in 8.3 GB, measured in 2.2 s. Checked: unit, and a read-only
  run over the real folder. Not yet run in game.
- **`cache_limit` setting (`LARP_CACHE_LIMIT_GB`): unlimited (default), 15, 30 or 50 GB.** With a
  limit, entries no run has used for 60 days are removed, then the longest unused while the folder
  is over the limit. An entry the current run uses is never removed. Unlimited removes nothing.
  Checked: unit (8 tests, one on a folder on disk). The removing path has not run on a real cache.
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
