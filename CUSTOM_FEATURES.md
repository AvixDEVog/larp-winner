# LARP Winner: custom features and where they live

This is the list of what LARP Winner adds to or changes in the V4.0.4 source it started from.
**Everything here is to be preserved.** When code from anywhere else is brought in, check it against
the "Changed files" table first.

Paths are relative to `src\`. `CHANGES-WINNER.md` has how each was checked.

## How to see the exact difference

The working source repository's first commit is the V4.0.4 base as shipped. There,
`git diff --ignore-cr-at-eol <first commit>` shows every LARP Winner change and nothing else.

## Features

### Shader pipelines and stutter

| Feature | Switch (default here) | Files |
|---|---|---|
| **Driver-cache fill**: every saved pipeline is created once at the start so the NVIDIA driver's own per-exe cache holds it; a ledger per exe and driver makes it a one-time cost; three slow probes in a row are needed before the ledger is judged stale | `LARP_DRIVER_FILL=1` (on) | `crates/larp-gpu/src/pipeline/fill.rs` (new), hooks in `pipeline/blobs.rs` |
| **Urgent help and grace**: idle pipeline makers take urgent first-draw jobs; a draw whose pipeline has a saved blob waits up to 8 ms a frame for it before being left out | `LARP_URGENT_HELP=1`, `LARP_ASYNC_GRACE=8` (on) | `crates/larp-gpu/src/pipeline/make/popin.rs` (new), `pipeline/make.rs`, `pipeline/make/first.rs` |
| **Cache size measured; optional size limit**: the folder is measured once per run; with a limit, entries unused for 60 days go, then the longest unused, never one the run uses; last use is kept in `cache-usage.bin` beside the cache | `cache_limit` setting, `LARP_CACHE_LIMIT_GB=15\|30\|50` (off: unlimited) | `crates/larp-gpu/src/cachelimit.rs` (new), hooks in `pipeline/blobs.rs`, `shader_cache.rs`, setting in `crates/larp-game/src/settings.rs` |
| **Asynchronous making and urgent threads on by default** (the code is the base's; off there) | `LARP_COMPILE_ASYNC=1`, `LARP_URGENT_THREADS=1`, `LARP_KEEP_SIBLINGS=1` | `bin/extra-env.txt` |
| **Fixed sampler order on by default** (the code came with the base, off there) | `LARP_SAMPLER_ORDER=1` | `bin/extra-env.txt`, `crates/larp-gpu/src/pipeline/samplers.rs` |

### Picture

| Feature | Switch | Files |
|---|---|---|
| **Anisotropic filtering floor** for the game's five anisotropic samplers; changed pipelines get their own saved-blob names so the cache without the switch stays valid | `LARP_ANISOTROPY=<2..16>` (off) | `crates/larp-gpu/src/sampler.rs`, `pipeline/samplers.rs`, `pipeline/host.rs` |
| **Speckle filter keeps colours**: a cleaned bright pixel takes its brightest neighbour | in the exe | `crates/larp-gpu/src/planes.rs` |
| **Texture slot written during a streamed load is filled** by the step that sends the texture's first levels | in the exe; `LARP_CREATION_SLOTS=0` turns it off | `crates/larp-gpu/src/texevents.rs`, `descriptor.rs` |
| **Frame generation is not cycled off and on** while another window has focus | in the exe | `crates/larp-gpu/src/dlssfg.rs` |
| **Graphics levels `performance` and `low`** beside `default` and `ultra` | `graphics` setting, `LARP_GRAPHICS` | `crates/larp-game/src/settings.rs`, `crates/larp-hle/src/settings.rs` |

### Memory and streaming

| Feature | Switch | Files |
|---|---|---|
| **Streaming budgets follow the video memory budget**: a sixteenth down after 8 s near the budget, a sixteenth back after 45 s with 2 GB spare, never under half | `LARP_STREAM_FOLLOW=1` (off) | `crates/larp-gpu/src/pager.rs`, `cardmem.rs` |

### Measurement

| Feature | Switch | Files |
|---|---|---|
| **Card and thread load line** every 5 s: card busy by Windows' count for this process and for others; the threads using most of a core | on; `LARP_CARD_BUSY=0` turns it off | `crates/larp-gpu/src/cardbusy.rs` (new), `stallstacks.rs` (`thread_times`, `thread_label`) |
| **The game's own value of every known setting** is logged at the first apply | in the exe | `crates/larp-hle/src/settings.rs` |
| **Version line** in the log | in the exe | `apps/larp/src/main.rs` |

- **Performance dashboard on F9** (whole, small view, hidden; no other key: F11 is not taken;
  `LARP_DASHBOARD=1` or `LARP_PERF_OVERLAY=1` shows it from the start; `LARP_PERF_CLASSIC=1`: the classic
  panel on F9, and the dashboard at the top right only with `LARP_DASHBOARD=1`).
  Files: `crates/larp-gpu/src/overlay/dash.rs` (new), the shared sampler in `overlay/perf.rs`, the
  fourth overlay place in `overlay.rs`, the key in `crates/larp-hle/src/modules/gameinput.rs`, and
  small hand-offs of counters in `cardbusy.rs`, `host.rs` (`host_if_made`, `memory_counters`,
  `card_stood_us`), `pager.rs` (`moved`), `pipeline.rs`, `pipeline/make.rs` (`dash_counts`),
  `pipeline/blobs.rs` (`creation_times`). Every figure is a measurement; see the module's first
  comment for where each comes from and how a long frame's probable cause is said.
- **Rendering view on F9** (the step after the performance view). Files:
  `crates/larp-gpu/src/overlay/dash/render.rs` (new), the step in `overlay/perf.rs`, and counters
  handed over by `host.rs` (the second's figures), `list.rs` (`barriers`), `pager.rs` (`asks`),
  `pipeline/host.rs` (`refused`), `rt.rs` (`dash_counts`), `descriptor/host.rs` (`null_views`),
  `draw.rs` (`indirect_why`), `dlss.rs` and `dlssfg.rs` (history resets), and the log's count of
  warnings and errors from `crates/larp-core/src/logging.rs` through `larp-hle` `d3d12x.rs` and
  `apps/larp/src/run.rs`.
- **Rendering fixes of 9 December 2026**: lead lines in the fed heap's host heap (`shadow.rs`
  `grid_line`, `host.rs` `uav_buffer_in_heap`); the HUD-less picture drawn as the shown one
  (`dlssfg.rs` `hudless_drawn`); the upscaler's history reset after a break (`dlss.rs`
  `history_is_old`); frame generation's highest rate (`dlssfg.rs` `MOST_GENERATED`).
- **See-through panels** (F10, Settings, Panel opacity: solid / 85% / 70% / 55% / 40% / 25%; 70% unless
  picked; `LARP_PANEL_BLEND=0` keeps every panel solid and copied as before). Files:
  `crates/larp-gpu/src/overlay.rs` (the see-through picture beside the solid one, the darker edge
  around text, the texture and its draw in `mod copy`), `crates/larp-gpu/src/planes.rs` (the `panel`
  pixel shader entry and `record_panel`, on the existing planes pass), `crates/larp-game/src/settings.rs`
  (`menu_opacity`). The colour unless picked is LARP Winner's ice blue; the older magenta is a choice.

### Processor-side fixes

| Feature | Files |
|---|---|
| Freed-slot cursor keeps a stamped prefix instead of rescanning | `crates/larp-gpu/src/slotfree.rs` |
| Write-watch gap scan and binary search | `crates/larp-gpu/src/watch.rs` |
| Half-size FFT convolver for audio | `crates/larp-hle/src/modules/dsp.rs` |
| Multiply rule switch in the shader translator (`LARP_LEGACY_MUL=exact\|near\|plain`; `exact` is the default and the only one in use) | `crates/larp-shader/src/emit/mod.rs`, `emit/lower.rs`, `lib.rs` |

### Controllers (1.6.0)

| Feature | Switch | Files |
|---|---|---|
| **PlayStation pads read over HID**: VODKA 0.5.4's reader for DualSense, DualSense Edge and DualShock 4 (USB and Bluetooth, no SDL3), fitted to our hub, which still follows the pad last moved. Trigger motors offered to the game, rumble in the trigger and light bar report, release on every way out | `LARP_DS_SDL=1` gives the pads back to SDL3 (F10: PlayStation pad reader) | `crates/larp-hle/src/modules/gameinput.rs`, `gameinput/playstation.rs`, `ps5_trigger.rs`, `sdl.rs`, `kernel.rs`, `d3d12x.rs` |
| **Touchpad swipes** as D-pad, `split` for a Menu half | `LARP_DS_TOUCHPAD` (F10: PlayStation touchpad) | `gameinput/touchpad.rs` |
| **Trigger strength**; light bar `game`; our light bar rule kept (a colour at rest, the game's colours over it) | `LARP_DS_TRIGGER_STRENGTH`, `LARP_DS_LIGHTBAR` | `gameinput/playstation.rs`, `crates/larp-game/src/settings.rs` |
| **Button pictures follow the device used last** (VODKA 0.5.4's live icons), by our moved-pad rule; the manual choice (`key_icons`) is removed | `LARP_PROMPTS=keys\|playstation\|xbox` holds one look | `crates/larp-formats/src/abc.rs`, `gfx.rs`, `crates/larp-game/src/prompts.rs`, `prompts/hook.rs`, `crates/larp-hle/src/modules/gameinput.rs`, `apps/larp/src/run.rs` |

### ReShade add-on and own name (1.6.0)

- **ReShade loaded from `bin\reshade`** before the device, off with `LARP_RESHADE=0`: `crates/larp-gpu/src/reshade.rs`, its call at the top of `host.rs` `create()`.
- **Own name** in the window title (`host.rs`), F10 menu (`settings/menu.rs`), panels (`overlay/perf.rs`, `overlay/dash.rs`), `overlay.rs` `RELEASE_VERSION`, the log (`apps/larp/src/main.rs`).

### Saves that survive a file held open (1.6.3, unit-tested only)

- `crates/larp-hle/src/modules/xgamesave.rs`: `patiently`, `busy`, `leave`, `meaning`, `refused`,
  the three calls in `commit` and `delete`, the two clean-ups in `current()`, the warn lines in
  `initialize_async`, `delete_async`, `read_async`, `submit_async`, `write_blob`, and the tests.
  Keep these when outside save code is brought in.

### Taken from VODKA 0.5.5 (1.6.2, compiled only)

- `LARP_GAME_LANGUAGE`: `crates/larp-hle/src/modules/kernel.rs` (`GetUserDefaultLocaleName`,
  `game_language_override`) and `xpackage.rs` (`user_locale`, slot 0x58).
- `LARP_HIDE_PIPELINE_BANNER`: `crates/larp-gpu/src/pipeline/make.rs` (`hide_pipeline_banner`).
- Mouse labels for right-stick prompts: `crates/larp-game/src/prompts.rs`, VODKA 0.5.5's file
  under our two header lines.

### Taken from the 4.5.2 base build and VODKA 0.5.4 (1.6.0)

The base moved under us once, on the owner's request: the 4.5.2 base build's code was merged three-way
(154 files) and parts of VODKA 0.5.4 were brought in by hand. `CHANGELOG.md` and
`CHANGES-WINNER.md` (After 1.5.2) list what and where. Ours added on top of those parts:
`LARP_COMPILE_MEMORY_GUARD` (VODKA's wait without its cap on the worker count),
`LARP_KEEP_AWAKE`, `LARP_RESIDENCY_ALIAS_POOL`, `LARP_ALIAS_OVERLAP_LIMIT` (VODKA's, on).

### Modding hooks

| Feature | Switch | Files |
|---|---|---|
| **Archive piece patches**: replaced pieces of the game's archives served from a folder (`<archive>@<hex offset>.bin`, `.key`, `.z`), with a log of what was asked for | `LARP_FILE_PATCH_DIR`, `LARP_FILE_PATCH_LOG` | `crates/larp-hle/src/modules/dstorage/patch.rs` (new), `dstorage.rs`, `files.rs` |

### Package

| Feature | Files |
|---|---|
| `configure.cmd` accepts a dragged folder or the game's exe and asks again after a wrong answer | `bin/configure.ps1` |
| `INSTALL.txt`, `CHANGES-WINNER.md`, `COPYRIGHT-WINNER.txt`, this set of documents | repository root |
| A `native` Cargo profile (builder's own CPU; not used for released exes) | `src/Cargo.toml` |

## Changed files (check these before bringing in outside code)

New files: `crates/larp-gpu/src/overlay/dash.rs`, `crates/larp-gpu/src/cachelimit.rs`, `crates/larp-gpu/src/cardbusy.rs`, `crates/larp-gpu/src/pipeline/fill.rs`,
`crates/larp-gpu/src/pipeline/make/popin.rs`, `crates/larp-hle/src/modules/dstorage/patch.rs`.

Changed files, by how much was changed (lines added, ignoring line endings):

| File | Lines added |
|---|---|
| `crates/larp-hle/src/modules/dsp.rs` | 401 |
| `crates/larp-gpu/src/pager.rs` | 181 |
| `crates/larp-gpu/src/texevents.rs` | 173 |
| `crates/larp-gpu/src/watch.rs` | 161 |
| `crates/larp-hle/src/settings.rs` | 133 |
| `crates/larp-gpu/src/slotfree.rs` | 104 |
| `crates/larp-gpu/src/pipeline/make/first.rs` | 103 |
| `crates/larp-shader/src/emit/lower.rs` | 101 |
| `crates/larp-hle/src/modules/files.rs` | 69 |
| `crates/larp-gpu/src/sampler.rs` | 55 |
| `crates/larp-gpu/src/pipeline/samplers.rs` | 47 |
| `crates/larp-shader/src/emit/mod.rs` | 46 |
| `crates/larp-gpu/src/pipeline/make.rs` | 44 |
| `crates/larp-gpu/src/planes.rs` | 33 |
| `crates/larp-gpu/src/host.rs` | 32 |
| `crates/larp-hle/src/modules/dstorage.rs` | 30 |
| `crates/larp-gpu/src/stallstacks.rs` | 29 |
| `crates/larp-gpu/src/dlssfg.rs` | 20 |
| `crates/larp-gpu/src/pipeline/blobs.rs` | 19 |
| `crates/larp-gpu/src/descriptor.rs` | 11 |
| `Cargo.toml` | 9 |
| `apps/larp/src/display_mode.rs`, `hooks.rs`, `main.rs` | 18 together |
| `crates/larp-gpu/src/cardmem.rs`, `pipeline.rs`, `pipeline/host.rs`, `lib.rs`, `crates/larp-game/src/settings.rs`, `crates/larp-shader/src/lib.rs` | 11 together |

This table is as of exe `6DE47C3F` (9 December 2026); since then `cachelimit.rs` was added and
`shader_cache.rs` joined the changed files (3 lines). On 9 December 2026 `overlay/dash/render.rs` was added and `shadow.rs`, `dlss.rs`, `draw.rs`, `list.rs`, `rt.rs`, `descriptor/host.rs`, `crates/larp-core/src/logging.rs`, `crates/larp-hle/src/modules/d3d12x.rs` and `apps/larp/src/run.rs` joined the changed files. Update it when a file joins or leaves the list.

## What the base already had and LARP Winner builds on

So nobody rebuilds these: asynchronous pipeline making with urgent, requested and queued lanes; the
start-up warm from lists of past runs; persistent caches of translated shaders and of the driver's
pipeline blobs, each entry checked by a hash and replaced when damaged or refused; the F9 panel (game
and generated fps, frame-time bars, 1 % and 0.1 % lows over a minute, video memory by pool, pipelines
made and compiling); the F10 settings menu; the video-memory target with kept-mip trimming; the
frame clock, Reflex and the frame-generation pacer; core placement that knows X3D and hybrid CPUs.
`ROADMAP.md` says what each of these still lacks.
