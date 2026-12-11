# Performance: what is known, and how a change is judged

Every number here was measured on the one build PC: Ryzen 7 9800X3D, RTX 5080 16 GB, 32 GB RAM,
NVIDIA driver 621.47, the game's Xbox Series build 1.0.2.1. Nothing has been measured on another
PC, on AMD or Intel cards, or on a slower machine. Where something was not measured it says so.

## What limits the frame rate

**The graphics card.** In play it is 84 to 97 % busy from the game alone (Windows' own count, logged
every 5 s), and no processor thread reaches a full core. The layer's own preparation is 2 to 8 ms of
a frame on the processor and is not what the frame waits for.

Card time by stage, from the layer's `LARP_CARD_TIMES=all` report:

| Stage | 4K output, 1920x1088 render, no frame generation | 1440p output, 1280x720 render, frame generation 2x: heavy places (under 36 fps) | same, light places (45 to 57 fps) |
|---|---|---|---|
| Compute shaders | 12.5 ms | 9.5 ms | 6.7 ms |
| Mesh draws (geometry) | 5.8 ms | 9.5 ms | 3.0 ms |
| Other draws | 2.7 ms | 1.7 ms | 1.6 ms |
| The layer's own work, DLSS included | 4.4 ms | 2.6 ms | 1.6 ms |
| Ray traces | 1.8 ms | 0.7 ms | 0.4 ms |
| Card work in a frame | 27.7 ms | 24.4 ms | 13.6 ms |

What that says:

- **Compute is a long tail, not a hot spot.** At 4K it was 3,023 dispatches a frame over 1,183
  programs; the heaviest took 0.44 ms and the top 50 together 6.0 ms. There is no single shader to fix.
- **Heavy places are heavy in geometry.** Mesh draw time triples between light and heavy places;
  compute grows by less than half. Frame rate follows draws a frame (correlation about -0.85): 26 to
  31 fps at 14,000 draws, 48 at 5,800, 60 at 3,300.
- **Idle card time between lists** is 2.6 ms a frame at 4K, of which 1.3 ms is the report's own
  read-backs. With frame generation on, the generated frames' work is in those gaps too, so they
  are not all idle.

Tried and found to give nothing or to lose: a second present queue with frame generation (lost a
fifth of the frame rate: Reflex slept 18 to 24 ms before each tick), a build for the builder's own
CPU (+1 %, noise), more swap buffers, the "plain" and "near" multiply rules in the shader
translator, a screening patch of the game's visual settings (-1.7 % card time), and medium levels of
volumetrics, global illumination, tessellation, shadows and variable-rate shading (all inside the
run-to-run noise of about 2 fps).

What did move the frame rate, each at a cost the owner chooses: DLSS ultra performance (34 to 43),
reduced ray tracing (34 to 38.5), frame generation (multiplies what is shown; costs about 4 % of
the game's own rate).

### Can a lower render size hold 40 fps? No (10 Dec 2026, exe 26F3D5BE)

Two bench laps of the fixed city route, same session, 3840x2160 output, reduced ray tracing, no
frame generation, level-of-detail scale 1.5 (the owner's settings):

| | DLSS performance (1920x1088) | DLSS ultra performance (1280x720) |
|---|---|---|
| Lap average | 38.6 fps | 44.1 fps |
| 1% low | 30.6 fps | 30.8 fps |
| p95 frame | 30.6 ms | 29.5 ms |
| Heaviest 45 s of the route (about 10,000 draws a frame) | 35.5 to 36.5 fps | 35.4 to 35.9 fps |
| Card busy | 96 to 100 % | 82 to 100 % |

A render size 2.25 times smaller lifts the light parts of the route by 8 to 11 fps and the heavy
part by nothing. The floor is set by work that does not shrink with the picture (geometry), on
the card. So neither a lower DLSS mode nor a resolution that adapts to the frame rate can hold
40 fps in the dense city; they would cost sharpness there for no gain. One lap each: run-to-run
noise is about 2 fps.

### What the floor is made of (10 Dec 2026, two laps with `LARP_CARD_TIMES=all`)

The heavy 40 s of the route (9,000 to 11,000 draws a frame), card time a frame:

| | 1920x1088 render | 1280x720 render |
|---|---|---|
| Compute | 12.2 ms | 11.5 ms |
| Mesh draws | 7.4 ms | 8.0 ms |
| Layer (DLSS, structure builds, copies) | 3.4 ms | 3.0 ms |
| Other draws | 2.6 ms | 2.3 ms |
| Card idle between lists | 3.8 ms | 6.4 ms |

- **Compute is mostly a fixed cost.** 3,224 dispatches a frame over 1,096 programs at the large
  size, 3,198 over 1,097 at the small one, and the same 12 to 13.6 ms in light and heavy places.
  Only the screen-sized programs halve with the picture (about a third of the time); the rest does
  not depend on the render size or on the place. What those thousand programs do is not known.
- **In the heavy stretch the card waits for work.** It stands idle 3.8 ms a frame (6.4 ms at the
  small size: it finishes sooner and waits longer), mostly "a submission not yet sent". About
  0.8 ms of that is the profiler's own read-backs. This is the one part of the floor that is the
  processor side, and the reason a smaller picture gains nothing there.
- The profile costs frame rate (32.7 against 38.6 fps), so its milliseconds are larger than in
  play; the proportions are what to read. The second lap's last third was disturbed (frames of
  150 ms and more, cause not found) and is not used.

### The port's own share in the dense stretch (10 Dec 2026, one lap with `LARP_SUBMIT_PHASES=report`)

Unprofiled laps, the densest 20 s of the route (about 10,900 draws a frame): at 1920x1088 the card
stands idle 2.0 ms a frame, 1.7 ms of it while the port's submitting thread is still working; at
1280x720, 4.3 and 3.2 ms. Everywhere else on the route the card always has work queued. So this
one stretch is held by the port's submit path as much as by the card.

Inside the game's own `ExecuteCommandLists` calls there (12.7 ms a frame, against 6 to 8 ms in
light places), by step: the fed heap's copies 4.6 ms (13,000 to 14,500 announced ranges a frame,
34 MB, about 4,600 `CopyBufferRegion` calls after the existing merge, in 10 sends), texture sends
2.5 ms, piece sends 1.5 ms, the driver's execute 0.8 ms, the rest under 0.6 ms each. The lander's
4 to 6 ms is on its own thread and holds nothing up.

What it is worth: the idle time behind the port is the most a faster submit path can give back at
this render size, 28.9 to about 27.2 ms a frame there, 34.6 to about 36.8 fps, in about 30 s of a
235 s lap. Not 40.

Tried and taken out again (10 Dec 2026, two laps, experimental exes 6F264459 and AD070E75, switch
`LARP_FEED_JOIN=1`): a range announced right behind the one queued last, with only that one's
rounding (under 16 bytes) between, went up as one copy with it. It joined about 80 of 10,400
copies a frame, under 1%, so it could not change the frame time. Counted, per frame, in a stretch
with 6,000 copies: about 4,800 are nowhere near the last 9 ranges queued, 520 are 16 to 63 bytes
behind the last one, 370 are near one of the 8 before it. The ranges that lie side by side in the
card buffer are announced far apart in time. Joining them would mean collecting the bytes again
when a submission is sent, either by reading upload memory back (slow by design) or by reading
title memory later than the announcement (the bytes may have changed: wrong pictures). Neither is
worth doing for at most 1.7 ms in one stretch. The play copy is back on exe 26F3D5BE; the
experiment is kept as a patch outside the source tree.

### The title's own five recording threads with its async compute left on (10 Dec 2026)

The port runs eight recording threads and, to make room for them, turns the title's async-compute
switch off. One lap with `LARP_SUBRENDER_WORKERS=5` (the title as built, switch left alone) against
a base lap straight after, same exe 26F3D5BE: 32.1 fps average (p99 42.8 ms, 5 frames over 100 ms)
against 35.1 (p99 39.0 ms, none over 100 ms). Eight threads with the switch off stay.

Both laps were lower than the morning's 38.6 base lap. With the game closed, other programs held
8 % of the card and 3.8 GB of its memory (a live wallpaper, browsers, launchers, overlays), which
was not checked in the morning: compare laps only within one sitting.

### 60 real frames a second at a 2560x1440 output: asked for, measured, not reached (10 Dec 2026)

Asked for by the owner as "LARP Winner 2.0": 60 rendered frames a second at 1440p without frame
generation. Every lap below is the same city loop, frame generation off, cap out of the way (144),
reduced ray tracing, DLSS at its default mode (performance: 1280x720 inside). Two laps of the same
settings in one evening came in between 40.3 and 43.6 fps, so differences under 3 fps say nothing.

| Lap | Exe | Average | Median frame | 1 % low |
|---|---|---|---|---|
| Base | 26F3D5BE | 40.3 fps | 24.2 ms | 26.5 fps |
| DLSS ultra performance (848x480 inside) | 26F3D5BE | 43.3 fps | 22.5 ms | 29.4 fps |
| Base | 23F8CC6A | 43.6 fps | 22.2 ms | 28.2 fps |
| Base, first of the series | 50FA0927 | 40.7 fps | 24.3 ms | 29.4 fps |
| Object detail distance 1 (the title's own; the owner plays at 1.5) | 50FA0927 | 40.2 fps | 24.4 ms | 25.2 fps |
| Graphics `performance`, distance at the level's 0.75 | 50FA0927 | 40.9 fps | 24.0 ms | 27.6 fps |
| Graphics `low`, distance 0.5 | 50FA0927 | 41.2 fps | 24.1 ms | 28.3 fps |
| Ray tracing off | 50FA0927 | 41.9 fps | 23.4 ms | 28.7 fps |
| Base, last of the series | 50FA0927 | 41.2 fps | 24.0 ms | 26.5 fps |
| The title as an Xbox Series S | 50FA0927 | 44.3 fps | 22.0 ms | 28.1 fps |

What that says:

- **Render size is worth 7 %.** Less than half the pixels, 3 fps more. The card's time of a frame
  here barely follows the render size.
- **The title's quality settings are worth nothing measurable in this port.** `low` puts sixteen
  quality settings at their lowest and both detail distances at 0.5 (the log shows them put into
  the title's settings), and neither the frame rate nor the draws a frame moved (6,890 draws
  against 6,959). The `performance` and `low` levels of `graphics` are no help to a slower card
  either, as far as this route shows.
- **The Series S mode is worth about as much as the render size**, and in the densest 20 s of the
  route it shows the processor side: frames of 30 ms there with the card idle 6.6 ms of each, so
  that stretch would not pass about 42 fps with a card of any speed.
- 60 needs the frame at 16.7 ms: a third less card work than anything above reaches, and in the
  dense stretch a faster title and submit path as well. Nothing the port can switch gets there.

### GIMZZY 4.5.2's translator and shaders merged: 42.5 to 47.5 fps (10 Dec 2026, exe 89F3AD99)

Same session, 2560x1440 output, DLSS as set, frame generation off, cap 144, the 4,699 m bench lap.
The merged exe ran with `LARP_F16_NATIVE=1` (GIMZZY 4.5.2's package has it on).

| Run | Exe | Lap | fps | median ms | p99 ms | 1 % low |
|---|---|---|---|---|---|---|
| `20261210-204739-v160-base152` | `50FA0927` (1.5.2) | valid | 42.5 | 22.95 | 34.77 | 28.8 |
| `20261210-201331-v160-compile` | `89F3AD99` (merge) | valid | 47.5 | 20.10 | 36.15 | 27.7 |
| `20261210-204029-v160-lap` | `89F3AD99` (merge) | polluted (one respawn) | 48.0 | 19.84 | 35.12 | 28.5 |
| `20261210-210252-v160-vodka` | `B69674C3` (1.6.0, with VODKA's parts) | valid | 47.7 | 19.63 | 37.65 | 26.6 |
| `20261210-210930-v160-vodka2` | `B69674C3` (1.6.0, with VODKA's parts) | valid | 49.2 | 19.33 | 34.14 | 29.3 |
| `20261210-214153-v161-compile` | `0500A37F` (1.6.0, mimalloc, SDK 1.621, live icons) | valid | 50.4 | 18.90 | 32.67 | 30.6 |
| `20261210-215405-v161-lap` | `0500A37F` (1.6.0, mimalloc, SDK 1.621, live icons) | valid | 49.2 | 19.55 | 33.02 | 30.3 |
| `20261210-221407-v162-name` | `579E8752` (1.6.0, own name) | polluted (1 respawn; first frame 8.3 s) | 46.4 | 20.05 | 34.79 | 28.7 |
| `20261210-222551-v162-noreshade` | `579E8752` (1.6.0, own name), `LARP_RESHADE=0` | valid | 46.5 | 21.10 | 34.51 | 29.0 |
| `20261210-223356-v162-reshade2` | `95C28234` (1.6.0), ReShade 6.8.0 loaded, no effect on, its menu opened by hand partway | valid by the respawn rule, hand on the keyboard | 44.9 | 21.80 | 37.69 | 26.5 |

- The first 45 s of the lap (the dense stretch): 39.1 fps for 1.5.2; 44.4 and 41.6 for the merge;
  43.5 and 45.3 for 1.6.0.
- The card was busy 85 % (1.5.2) and 88 to 92 % (merge) of the time by the port's count.
- The tail did not move: p99 and the 1 % low are within the noise of single laps.
- Three valid laps of the new code (47.5, 47.7, 49.2) against two of 1.5.2 today (42.5, 43.3): the
  gain is outside the spread of repeat laps. All in one session on one PC.
- VODKA's parts changed nothing that can be told from the merge alone: 47.7 and 49.2 against 47.5.
  Frames over 33.3 ms in a lap ran from 163 to 423 across the four laps of new code (181 for
  1.5.2): single laps do not settle the tail.
- With the overlap limit the alias pool's heap is 1,275 MB (582 MB without it).
- Not separated: the share of the 16-bit switch. Not explained: which merged part gives the gain.
- The first frame of a start took 6.1 and 6.5 s inside the NVIDIA driver's cache storage on the
  two starts after the new compile (0.8 s for 1.5.2), on the loading screen. The two starts after
  those had no frame over 1.3 s.
- The first start compiled every shader again: 22 minutes.

The published exe `89BF5527` has no lap: run `20261210-224504-v160-final` was closed by hand after
98 s in the world (exit 0, no error beyond the usual one). It differs from `95C28234` only in
starting ReShade's settings file.

The three `v162` laps are 3 to 4 fps under the two `v161` laps. The code between them changes text
only (names, comments) and adds the ReShade loader, which does nothing with `LARP_RESHADE=0`; the
difference is not explained and was not repeated. Treat 46 to 50 as the spread of this lap that
evening. ReShade's own cost is not settled by one lap with a hand on the keyboard.

### Sharper distance: what a larger render size costs (10 Dec 2026, exe B69674C3)

The owner's play session ran a 2560x1440 output with DLSS performance on a 3840x2160 screen:
1280x720 inside, and the display stretches the result. Asked for: a sharper, steadier distance.

| Run | Output | Inside | fps | median ms | p99 ms | 1 % low | Card busy |
|---|---|---|---|---|---|---|---|
| `20261210-210252-v160-vodka`, `-210930-v160-vodka2` | 2560x1440 | 1280x720 | 47.7, 49.2 | 19.63, 19.33 | 37.65, 34.14 | 26.6, 29.3 | 92, 93 % |
| `20261210-212004-v160-4k-perf` | 3840x2160 | 1920x1088 | 41.0 | 24.25 | 42.56 | 23.5 | 99 % |

- 2.25 times the pixels inside for 7 to 8 fps of 48 (one lap; frame generation off).
- Not measured: 2560x1440 with DLSS quality (1712x960 inside) or balanced, which lie between.
- Since 1.6.0 the game's own texture bias for the upscaler is applied (it was dropped before), so
  distant textures are sharper at any of these sizes; whether that adds shimmer at 720p inside
  has not been looked at.
- The speckle filter is on in the owner's settings: it removes lone bright dots, which is what
  far lights and glints are. A candidate for flicker in the distance; F10 turns it off in play.

### An adaptive render size was built and taken out the same day (10 Dec 2026, exe 23F8CC6A)

A rule that stepped the render size down while the card could not hold the cap and up again when
it could, with an undo for steps that did not shorten the frames. Its logic passed its unit tests.
In the game (one lap, `balanced`, aiming at 60):

- The title has no way to render into a part of its targets, so each step is its frame reset.
  Each of the two steps stood the game for a second (frames of 1,007 and 1,022 ms).
- Each reset logged errors of memory the card owns being read as title memory, and the owner,
  watching, saw a black blocky shadow on the road for about a second at that moment.
- The step down did not shorten the frames (23.3 to 25.0 ms, the card 78 % busy), so the rule
  undid it, as written.

It is out of the source (kept as a patch outside the tree). The same frame reset runs when the
upscaler or its mode is changed in the F10 menu during play: expect the same one-second stand, and
set those before playing where you can. What stayed from that work is the dashboard's two rows:
what limited the frame rate in the last second (frame cap, graphics card, processor side) and the
render size as a part of the output's.

## What causes freezes

Before the changes, real sessions had 1.1 to 1.8 freezes of 120 ms or more a minute, the longest 1
to 4.9 s. Eight in ten had a game thread waiting for a shader pipeline. The root cause on NVIDIA: a
pipeline created from its saved blob is quick only if the driver's own per-exe cache also holds it.
The driver-cache fill, kept siblings, asynchronous making and urgent threads (see
`CUSTOM_FEATURES.md`) removed these; later sessions show no in-play frame over 120 ms from this cause.

Still seen: a brand-new pipeline nobody has drawn before costs a 1 to 5 s driver compile once (the
draw is left out meanwhile, not the frame). Freezes of 4.6 to 6 s coincided with Windows trimming
the game's memory when free RAM fell under about 2.4 GB: the game holds about 16 GB and commits 31
GB on a 32 GB PC.

## Memory

- Video memory: 12.5 to 13 GB used of a budget that Windows moves between 12.4 and 15.2 GB; about
  1.5 GB spills to shared memory in long sessions. Other programs on the card (an overlay held about
  2.5 GB) lower the budget and the frame rate with it.
- Disk: the cache folder is 14.8 GB (3.0 GB of translated shaders, 8.3 GB of pipeline blobs, the rest
  the game-file cache). About 101,000 blobs are named by a start; 122,528 are on disk, so roughly a
  sixth are left over from other switch settings and test builds. The NVIDIA driver's own cache is
  separate and not counted.
- A leak check has not been done: there is no run long enough with memory logged at fixed points.

## Regression checklist

A change is compared with the previous stable build (`main`) on the same day, same save, same
settings. Runs hours apart are not comparable: the base moved from 32.6 to 37.6 fps over one night
as the video memory budget changed.

| What | How it is measured | Tool |
|---|---|---|
| Average fps | Bench lap (the port's built-in drive loop) or a play session's frame lines | bench harness; `play.log` |
| 1 % and 0.1 % low fps | From per-frame times (`LARP_FRAME_CSV` / the bench's `frames.csv`) | `tools/regress.py` (see `REGRESSION.md`) |
| Frame-time consistency | 99th percentile and worst frame of the lap | bench score |
| Pipeline stalls | Count of frames that waited for a pipeline; freezes of 120 ms and more | `play.log` stall lines, the stutter script |
| Video memory and RAM | The layer's memory lines and the card-busy line in the log | `play.log` |
| Memory leaks | Rise per minute over the second half of a session of 20 minutes or more | `tools/regress.py`; no long session recorded yet |
| Stability | Crash dumps and `crashes.log` in the data folder; device-removed lines | `play.log` |
| Picture | A person looks: shadows, objects missing or wrong, colours | manual play |
| Existing features | Every "on by default" row of `CUSTOM_FEATURES.md` still logs its start line | `play.log` |

Rules for reporting:

- Give the run, the build (first 8 hex digits of the exe's SHA-256) and the settings with every number.
- Two runs at least for a comparison; say what the noise was.
- "Unit-tested" and "compiles" are not performance results. Say **needs a play session** when that is
  what is missing.

## Needs manual play testing right now

- ReShade in `bin\reshade`: effects on, with frame generation, with HDR; whether its menu and the
  F10 menu get along; frame rate with and without it over a few laps.
- Exe `89BF5527`: do the button pictures change when you go from the pad to the keyboard and
  back, in prompts already on screen and in the menus; do they ever change by themselves.
- Exe `0500A37F` (1.6.0), with a DualSense or DualShock 4, over USB and over Bluetooth: do the
  sticks and buttons work at all; trigger effects (weapons, the vehicle notch); rumble; the light
  bar (magenta at rest, the game's colours over it); touchpad swipes as D-pad; do the triggers
  let go when the game closes. If the pad does nothing: F10 > PlayStation pad reader > sdl, or
  `LARP_DS_SDL=1` in `bin\extra-env.txt`. None of this was tried on a pad.
- Exe `0500A37F`: shadows, texture sharpness under DLSS, ghosting on fast turns and with frame
  generation, cutscene and phone call sound (all from GIMZZY 4.5.2's changes, measured for speed only).
- Exe `0500A37F` on a card of 8 GB: halos at water edges, and frame generation staying on when
  video memory is full.
- Exe `55DA99BC` (1.5.0) is `893B8013` with the build's name changed; the list below applies to it.
- The start menu's new default (the screen's own resolution): is the picture sharper, and what
  does it cost in frame rate on the same route?
- Exe `893B8013`, controls: in a car W gas, S brake, A/D steer, Space handbrake; on foot W/S walk
  as before and Space is its usual button; getting in and out switches at once; quick taps
  (weapon switch, a single click) register every time.
- Exe `0C33CC86`: the first start translates every shader again. Then: F9 Rendering view, "draws
  without a shader" should now read 0; the car's rear bumper and wheels with frame generation on
  (and thin edges for ghosting: `LARP_SLFG_MATRICES=0` is the comparison); skin and interiors not
  black; loading time.
- Exe `7D60FEA6`: the Rendering view on F9 (does every row move; is "draws without a shader" 1 a
  frame as the log says).
- Shadows of people and objects after the 12-byte buffer fix: fewer missing or flickering?
- Frame generation with the speckle filter on: fewer static dots or sparkle in generated frames?
- The first frames after a pause or loading screen: no smear, and no visible flash either.
- Frame generation 5x and 6x, if used: they now really ask for 5x and 6x.
- Speckle filter colour change: does it remove the rainbow edges reported on water?
- `LARP_ANISOTROPY=16`: sharper ground at flat angles with no visible cost?
- `LARP_EVEN_PACING=1`: less judder at the cap with frame generation?
- Graphics levels `performance` and `low`: frame rate gained, and how each lowered setting looks.
- `LARP_STREAM_FOLLOW=1`: behaviour beside a program that holds video memory.
