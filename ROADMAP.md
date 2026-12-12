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

**Built (exe `7D60FEA6`: on F9 with a rendering view and a small view, F11 not a key, labels for new players, see-through panels), not yet seen in game.** `crates/larp-gpu/src/overlay/dash.rs`, on the F9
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
| Rendering diagnostics | **Built**: F9's second step, `overlay/dash/render.rs`: a frame's work, what was not drawn and why, cache misses, video memory, ray tracing builds, history resets, the log's warnings and errors, frame spikes | Needs play |
| Diagnostic toggles | The F10 menu already switches the upscaler, frame generation, ray tracing, the speckle filter and the game's anti-aliasing live; the rendering view points there | None added: a second set of the same switches would be a duplicate |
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

Measured 10 Dec 2026 (PERFORMANCE.md): a rule that steps the render size by frame time cannot be
had in this layer (a step is the title's frame reset: a one-second stand and a moment of wrong
shadows), and neither the render size nor the title's quality settings move the frame rate enough
to be worth a rule. What is left for this section is what does not touch the picture: compile
workers, streaming and memory.

Rule for all of section 3: a rule that cannot be shown to help in a same-day comparison is removed,
not left in.

## 4. Regression tooling

- **Built**: `tools/regress.py` records a session from its play log (and the per-frame CSV for 1 %
  and 0.1 % lows and P99) and compares two; `REGRESSION.md` has the scenes and the steps. Tried on
  two real logs; no before/after pair has been recorded with it yet.
- Screenshot comparison is by eye. A pixel comparison would need a fixed camera and both temporal
  features off; not built.
- The analysis scripts used so far (card times, stutter score, spikes, tables) live outside this
  repository; bring them in under `tools/` once cleaned of personal paths.

## 5. Open issues

- From VODKA 0.5.5, not taken yet: the warm pipeline manifest (`pipeline/manifest.rs`, 762 lines,
  plus changes in `make.rs`, `blobs.rs`, `samplers.rs`, `shader_replace.rs`). It keeps which title
  pipeline maps to which blob on disk, so a start does not walk the whole list. Here the warm takes
  about 20 s (lap of 10 Dec: 88,758 listed, 82,685 passed over as on disk); the manifest could cut
  most of that. Our `make.rs` differs (kept drawn pipelines), so it is a port by hand that needs
  starts of the game to check.
- The 1.6.2 parts (game language, hidden compile bar, mouse labels) have not been run in game.
- The 1.6.3 save change has not been run in game, and its cause is confirmed only as a Windows
  behaviour, not in the log of the player who had the "Couldn't autosave" screen. Their
  `play.log` would settle it: a line `game save: failed` with "Access is denied (os error 5)".
- From the 1.6.0 work, not done: our own compile of the six shader model 6.10 replacement
  shaders (needs dxc 1.10; GIMZZY's compiled files are shipped, and stay unused until a driver
  reports shader model 6.10: not the case with driver 621.47 on the build PC), VODKA's compute-queue, lock-free and one-list submit work (measured there on a 6-core CPU at 720p; this
  PC is limited by the card at 1440p).
- The dashboard test `shown_it_is_made_from_the_counters_and_hidden_it_lets_go` fails when run
  with the other tests and passes alone (a counter another test leaves set); since 1.5.2.
- **Controls** (partly done in exe `893B8013`: keyboard driving and the tap latch; open: flight keys, lean on bikes, a play test). The keyboard is mapped as a gamepad (`bindings.ini`): at the wheel the gas is the
  left mouse button and W only pushes the stick; the mouse is read by polling the pointer; after
  any controller press the keyboard stays off for the session. LarpCity v1.3.0 has a PC layout
  (W/S gas and brake at the wheel, Space handbrake, raw mouse input, keys handed back when the
  pad is idle, `controls.ini` profiles) in about 14,000 lines over ten files with hooks in the
  settings menu and the presenter. A port of that subsystem is the open piece of work; F9, F10
  and the menu's own input must survive it.
- FIXED in exe `0C33CC86` (needs play), kept for the record: compute shader `eae3498e6553afa8` (`CS_CalcRasterClassificationListCounts`, 1,024 threads, uses
  group memory) was refused at every start and its dispatch dropped every frame of gameplay. Cause
  proven on 9 December 2026 with the offline translator and Direct3D's debug layer: "Shader wants
  wave lane count of 64 but maximum wave lane count for device is 32". Every 32-lane form the
  translator has leaves it at 64; the lane-pairs rule does not apply (it needs a program without
  group memory). Its sibling `b8f3f797...` has a hand-made replacement in `shader-replace`; this
  one needs the same or a new translator form. What the picture loses is not known.
- An indirect mesh draw is dropped now and then; the log will say why from exe `7D60FEA6` on.
- About five buffer views a frame are left empty because the game asks for zero elements. Taken to
  be harmless; the new log line gives the mix of reasons.
- Free PC memory fell to 222 MB in the session of 9 December (2 GB free when the game started):
  other programs held most of the 32 GB. This is the condition the multi-second freezes need.
- Crash evidence is thin: Direct3D's breadcrumbs (`LARP_D3D12_DRED`) are off unless set, the crash
  record lacks thread, uptime and build, and the launcher keeps six logs only, so the log of each
  of the four recorded crashes was already gone. Not changed yet.
- Reflex 2 (frame warp) and dynamic multi frame generation have no bindings in the source and no
  SDK headers in the repository; not attempted.
- Rainbow edges reported on water and some textures. The speckle filter's colour handling is fixed
  in `dev`; whether that was the cause is not confirmed.
- Freezes of several seconds when Windows trims the game's memory on a 32 GB PC.
- The graphics levels `performance` and `low` are unmeasured.

## Not planned

- Automatic upstream checks, synchronisation or merging of any kind.
- Lowering quality by default to raise a frame-rate number.
