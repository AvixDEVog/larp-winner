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

## 2. Performance dashboard (F9)

**Built (exe `43E5B77E`: on F9 with a small view, F11 no longer a key, labels for new players, see-through panels), not yet seen in game.** `crates/larp-gpu/src/overlay/dash.rs`, on the F9
panel's sampler and the overlay's drawing code, in a fourth overlay place (top right). The table
says what each row is made from. Still to do here: the controls and presets (last rows), and a look
at it in a real session: that every row moves as it should, what it costs with the game running
(its last row says), and whether the long frames' causes match what the log says of the same frames.

| Asked for | Today | Plan |
|---|---|---|
| Native and generated fps | **Built**: the shared sampler; the rate shown with frame generation and its ratio to the game's | Needs play |
| 1 % and 0.1 % low | **Built**: over the last 60 s, while either panel is shown (hidden, nothing is sampled) | Needs play |
| Live frame-time graph | **Built**: bars of the last 184 frames, long frames in amber; plus the mean change from frame to frame | Needs play |
| GPU and CPU utilisation | **Built**: the layer's clock (1 s); Windows' count by engine and for other programs (5 s); this process in cores and percent of the PC, and the whole PC (5 s, `GetSystemTimes`) | Needs play |
| CPU thread utilisation | **Built**: the three busiest threads by name, percent of one core (5 s) | Needs play |
| Video memory, budget, RAM | **Built**: working set and commit, PC memory free, video memory used / target / budget with a meter | Needs play |
| Shader cache size and hit rate | **Built**: size on disk and the limit; percent of translated shaders and of pipelines that came from the cache, and how many were new | Needs play |
| Compiled and pending pipelines | **Built**: compiling now, queued, workers started | Needs play |
| Compile times | **Built**: mean and longest of a compile, and of a load from the cache, this session | Needs play |
| Asset streaming activity | **Built**: two new counters in the pager (bytes in, bytes out); the game's streamed pool used / budget; MB copied per frame | Needs play |
| GPU synchronisation delays | **Built**: ms per frame the submitting thread waited for the card, and each queue for the other | Needs play |
| Stutter detection and probable cause | **Built**: a frame half again as long as the usual one (and 8 ms longer) is kept for a minute with what moved during it: a draw waited for a pipeline, the card was waited for, a burst of page faults, pipelines compiling, streaming; or "no layer counter moved" | Needs play: compare with the log's lines for the same frames |
| Memory leak indicator | **Built**: committed memory and video memory noted every 10 s from the start of the run (shown or not); growth per minute over 10 min; 'steady rise' only when 20 to 30 min rose by 5 MB a minute or more with both halves rising | Needs play: a long session to see that travel alone does not trip it |
| Controls and presets (Balanced, Performance, Ultra Performance, Custom, reset) | The F10 menu has per-setting defaults and the `graphics` levels; no reset-all; switch-type settings only take effect at the next start | A dashboard page of real controls only: each must change something measurable or it is not added. Presets must not lower picture quality without saying so |
| Lightweight | **Built**: hidden, one note of memory every 10 s; shown, about a dozen atomic reads a frame and a redraw twice a second. Its drawing takes 0.49 ms per redraw in an optimized build at a 1080-line scale (432 x 887 pixels; it was 1.35 ms before each glyph's pixel cover was kept, which also speeds the F9 panel and the F10 menu, with pixels unchanged at 34 sizes). | Needs play: the dashboard's last row gives its cost in game |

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
