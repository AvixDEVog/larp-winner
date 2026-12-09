# Roadmap

What the owner asked for, what the code already has, what is missing, and the order of work. Status
was read from the source on 9 December 2026, not assumed. Each subsystem is built and tested on its
own, on `dev`, and nothing goes to `main` before the checks in `PERFORMANCE.md`.

"Needs play" marks what cannot be confirmed by unit tests or logs alone.

## 1. Intelligent shader cache

Lives in `crates/larp-gpu/src/pipeline/` (`make.rs`, `make/first.rs`, `make/popin.rs`, `warm.rs`,
`blobs.rs`, `fill.rs`, `created.rs`) and `crates/larp-gpu/src/shader_cache.rs`.

| Asked for | Today | Plan |
|---|---|---|
| Asynchronous compilation | Exists: workers at 3/4 of the logical processors (2 to 24), three lanes, draws left out or briefly waited for | Keep. Nothing to add |
| Predictive precompilation | Exists as a warm from lists of past runs (created, drawn, siblings) and the driver-cache fill. Nothing predicts order from where the player is | Later: order the warm by how recently and how often a pipeline was drawn. Needs play |
| Persistent graphics and compute pipeline caching | Exists: translated shaders and driver blobs on disk | Keep |
| Request deduplication | Exists, one pending job per pipeline key. Gap: two keys that give the same blob name can compile at once | Small: share by blob name too |
| Cache validation and version compatibility | Partial: every entry has a length and hash and is replaced when damaged; a blob the driver refuses is recompiled. No up-front check, so after a driver update every blob is refused one by one | Stamp the blob folder with card and driver; on a change say so at the start and treat the old entries as outdated |
| Compression where beneficial | Missing; entries are stored raw (about 2.6 GB of blobs loaded at a start here) | Measure first: loading 24,000 blobs is on the start-up path, so compression may cost more time than the disk it saves. Decide from numbers |
| Removal of outdated entries | **Built** (`cachelimit.rs`): with a limit set, entries no run has used for 60 days go. Unit-tested; the removing path has not run on a real cache | Needs play: one session with a limit set, then read the log line |
| Disk limits of 15, 30, 50 GB and unlimited | **Built**: the `cache_limit` setting, unlimited by default so nothing is deleted unless chosen. The build PC's cache is 14.8 GB, so 15 GB would start removing soon | Needs play, as above |
| Priority scheduling | Exists: urgent before requested before queued; urgent threads at top priority | Keep |
| Background throttling in play | Exists: makers drop to below-normal priority after the start-up hold; the blob writer is below normal. The worker count is fixed at start | Later: fewer background makers while frames are late (part of section 3) |
| Protection against corrupted entries | Exists (hash per entry, replace on mismatch) | Keep; add a count on the dashboard |
| Hardware-specific compatibility | Partial: blob names do not include card or driver on Windows; the warm stamp and the fill ledger do | With the stamp above |
| Less shader stutter, no loss of accuracy | Done for saved pipelines (see `PERFORMANCE.md`). A pipeline never seen before still costs one driver compile | Nothing known that removes a first-ever compile |

Outside the layer's control: the NVIDIA driver keeps its own cache per exe path (6 to 9 GB here) in
the user's local application data. The layer does not delete it.

## 2. F11 performance dashboard

The F9 panel (`crates/larp-gpu/src/overlay/perf.rs`) already draws much of this. F11 is unused. The
dashboard is to be a larger F11 view built on the same sampler and drawing code, not a second system.

| Asked for | Today | Plan |
|---|---|---|
| Native and generated fps | On F9 | Reuse |
| 1 % and 0.1 % low | On F9, over the last 60 s, only while the panel is shown | Reuse; keep sampling while hidden only if it costs nothing measurable |
| Live frame-time graph | On F9 as bars (the last 120 frames) | Reuse |
| GPU and CPU utilisation | The layer's own busy estimate on F9; Windows' count of card and thread load only in the log every 5 s | Hand the 5 s sample to the panel |
| CPU thread utilisation | In the log only | Same hand-off: the busiest threads |
| Video memory, budget, RAM | On F9 (used, target, budget; commit) | Reuse; add working set |
| Shader cache size and hit rate | Size on disk is measured once per run (`cachelimit::figures`); hits and misses counted, logged only | Show both on the dashboard |
| Compiled and pending pipelines | On F9 | Reuse |
| Compile times | Logged per pipeline | Add longest and total this session |
| Asset streaming activity | Counters exist in diagnostics builds only | Add cheap counters to release builds, then show them |
| GPU synchronisation delays | Measured each second and then cleared inside `host.rs` | Hand off before clearing |
| Stutter detection and probable cause | Long frames are coloured on the graph; causes are in the log (pipeline wait, host call, card wait) | Keep the last few long frames with the cause the log already knows. Needs play |
| Memory leak indicator | Missing | Slope of commit and video memory per minute over the session; shown as a trend, not a verdict |
| Controls and presets (Balanced, Performance, Ultra Performance, Custom, reset) | The F10 menu has per-setting defaults and the `graphics` levels; no reset-all; switch-type settings only take effect at the next start | A dashboard page of real controls only: each must change something measurable or it is not added. Presets must not lower picture quality without saying so |
| Lightweight | F9 costs one atomic read per frame when hidden; redraw every 250 ms when shown; its cost when shown is not measured | Measure the shown cost with the card-time report before adding rows |

Drawing limits today: text, bars, stacked meters and rules. No line graphs; a line graph would need
a new primitive.

## 3. Adaptive performance engine

Nine separate rules already react to measurements (video memory nearing its target, free RAM, heap
use rate, frame generation's make time). They are hard-coded, mostly off by default, and nothing
coordinates them. Nothing reacts to frame time, card load or compile queue depth, and the number of
compile workers cannot change after the start.

| Step | What | Needs play |
|---|---|---|
| 3.1 | One place that holds the current measurements (frame time, card load, video memory headroom, free RAM, compile queue) for the rules and the dashboard to read | no |
| 3.2 | Compile workers that can be parked: fewer background makers while frames are late, all of them at loading screens | yes |
| 3.3 | Bring the existing rules under it one at a time (stream follow, kept mips, RAM copy timeout), each still switchable off | yes |
| 3.4 | Hardware profile at start (card memory, core count and cache layout, RAM) choosing safe starting values; the build PC's profile first | yes |

Rule for all of section 3: a rule that cannot be shown to help in a same-day comparison is removed,
not left in.

## 4. Regression tooling

- A script for 1 % and 0.1 % lows from a session's frame times (the bench has `frames.csv`; play
  sessions need `LARP_FRAME_CSV` or the panel's own sampler).
- A memory-over-time check for leaks: memory at the same place at the start and end of a long session.
- The analysis scripts used so far (card times, stutter score, spikes, tables) live outside this
  repository; bring them in under `tools/` once cleaned of personal paths.

## 5. Open issues

- One compute shader (`eae3498e6553afa8`) is refused by the driver at every start and its dispatch
  is dropped each frame in some scenes. Effect on the picture unknown.
- Rainbow edges reported on water and some textures. The speckle filter's colour handling is fixed
  in `dev`; whether that was the cause is not confirmed.
- Freezes of several seconds when Windows trims the game's memory on a 32 GB PC.
- The graphics levels `performance` and `low` are unmeasured.

## Not planned

- Automatic upstream checks, synchronisation or merging of any kind.
- Lowering quality by default to raise a frame-rate number.
