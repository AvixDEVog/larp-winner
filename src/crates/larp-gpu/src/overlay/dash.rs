//! LARP Winner: the performance dashboard, in the output's top left corner
//! ([`super::show_in_corner`]). F9 steps it (`larp_hle`'s gameinput,
//! [`super::perf::toggle`]): all of it, then its small view ([`small`]: the
//! rate, the 1% low, the card's busy share and its memory), then hidden.
//! Shown from the start with `LARP_DASHBOARD=1` or `LARP_PERF_OVERLAY=1`.
//! It shares the classic performance panel's sampler of frame times
//! ([`super::perf`]); with `LARP_PERF_CLASSIC=1` that panel has F9 and the
//! corner as before, and the dashboard has no key: it shows in the top
//! right corner ([`super::show_at_right`]) only where `LARP_DASHBOARD=1`
//! has it from the start.
//!
//! **Every figure is a measurement, or the row says it has none.** Where
//! each comes from:
//!
//! - *Frames*: the sampler's frame times at the host's present: the last
//!   second's rate and time, the rate frame generation presents at, the
//!   last frames as a graph, the last minute's slowest hundredth and
//!   thousandth and its longest frame, and the mean change from one frame
//!   to the next.
//! - *GPU*: the layer's own clock of the card (`crate::host`'s frame line:
//!   the share of the time the card had work of ours queued), the system's
//!   count for this process by engine and for the other programs
//!   (`crate::cardbusy`, every 5 s), and what a frame waited for the card.
//! - *CPU*: this process's threads together and the busiest of them, and
//!   the PC's processors (`crate::cardbusy`, every 5 s).
//! - *Memory*: the process's working set and committed memory, the PC's
//!   free memory, the card's memory in use against the layer's target and
//!   the system's budget, and how fast the committed memory and the card's
//!   have grown ([`second`] notes those two every 10 s from the start of
//!   the run, shown or not, so that a rise over half an hour is there to
//!   see).
//! - *Shaders*: the cache folder's size as it was five minutes into the
//!   run (`crate::cachelimit` measures it once), the translated shaders found in the cache
//!   and translated anew (`crate::shader_cache`), the host pipelines
//!   created from the cache and compiled, those being compiled and queued,
//!   what a creation took, and the draws that waited or were left out
//!   (`crate::pipeline`).
//! - *Streaming*: the title's streamed pool in use and its budget, and the
//!   bytes handed to streamed resources and taken back per second
//!   (`crate::pager`); what a frame copied of title memory.
//! - *Long frames*: a frame that took half again as long as the usual one
//!   (and at least [`LONG_BY_MS`] longer), with what moved during it.
//!
//! **Long frames' causes** are said from counters that moved during that
//! frame, strongest evidence first ([`cause`]): a title thread waited for a
//! pipeline; the submitting thread stood waiting for the card for half the
//! frame's excess or more; the process took a burst of page faults; a
//! pipeline was compiled or was being compiled; streaming brought in a
//! large amount. They say what coincided, which is why the row is headed
//! "probable"; a frame none of them explains says so.
//!
//! **Cost.** Hidden, nothing here runs but [`second`]'s note every 10 s
//! (two system queries). Shown, a frame takes one lock of its own and
//! reads a dozen atomics, and twice a second the panel is made anew:
//! atomics, four system queries, and the drawing of the panel into pixels
//! at the next present. Its own cost is on its last row, measured.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

use super::perf::{lows, rate, rate_and_time};

mod render;
pub(crate) use render::{Second as RenderSecond, log_counts_from, second as render_second};

/// What of the dashboard shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    Whole,
    Rendering,
    Small,
}
use super::{Band, Panel, Row, Span, Tone};

/// The dashboard's width in characters, and the frames its graph has bars
/// for (a bar for each three pixels before scaling, as the panel's).
const COLUMNS: u16 = 46;
pub(super) const GRAPH: usize = COLUMNS as usize * 4;
/// How often the dashboard is made anew.
const REFRESH: Duration = Duration::from_millis(500);
/// A look of `crate::cardbusy` older than this is not shown.
const LOAD_KEPT: Duration = Duration::from_secs(15);

// ------------------------------------------------------------- hand-offs

/// What a frame waited for the card over the frame line's last second, in
/// milliseconds as f32 bits (NaN before the first): the submitting thread
/// standing, the graphics queue standing for the compute queue, and the
/// compute queue standing for the graphics queue.
static CARD_WAITS: [AtomicU32; 3] = [const { AtomicU32::new(u32::MAX) }; 3];

/// The frame line's waits of the second just counted (`crate::host`).
pub(crate) fn card_waits(ms: [f64; 3]) {
    for (to, ms) in CARD_WAITS.iter().zip(ms) {
        to.store((ms as f32).to_bits(), Relaxed);
    }
}

/// The microseconds the last drawing of the dashboard into pixels took
/// (`super::copy`), and the last making of its panel.
static DRAW_US: AtomicU32 = AtomicU32::new(0);
static BUILD_US: AtomicU32 = AtomicU32::new(0);

/// The dashboard was drawn into pixels in `took`.
pub(super) fn drawn_in(took: Duration) {
    DRAW_US.store(took.as_micros().min(u128::from(u32::MAX)) as u32, Relaxed);
}

// ----------------------------------------------------------------- trend

/// How often memory is noted for the trend, how many notes are kept (an
/// hour), and the spans the figures are of.
const TREND_EVERY: Duration = Duration::from_secs(10);
const TREND_KEPT: usize = 360;
const TREND_OVER_S: f32 = 600.0;
const TREND_LEAST_S: f32 = 120.0;
const LEAK_OVER_S: f32 = 1800.0;
const LEAK_LEAST_S: f32 = 1200.0;
/// A steady rise: this many MB a minute over the whole span, and half of
/// it over each half of the span.
const LEAK_MB_PER_MIN: f32 = 5.0;

/// Memory noted since the start of the run: seconds since the first note,
/// the process's committed memory and the card's memory in use, both in
/// MB (the card's NaN while it cannot be asked).
struct Notes {
    began: Option<Instant>,
    last: Option<Instant>,
    notes: VecDeque<[f32; 3]>,
}

static NOTES: Mutex<Notes> = Mutex::new(Notes { began: None, last: None, notes: VecDeque::new() });

/// Once a second of frames (`super::perf::second`, the frame line): every
/// [`TREND_EVERY`], notes the process's and the card's memory.
pub(super) fn second() {
    let now = Instant::now();
    let mut held = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    if held.last.is_some_and(|at| now.duration_since(at) < TREND_EVERY) {
        return;
    }
    let began = *held.began.get_or_insert(now);
    held.last = Some(now);
    let mb = |bytes: u64| (bytes as f64 / f64::from(1u32 << 20)) as f32;
    let card = crate::host::host_if_made().and_then(|h| h.video_memory_groups()).map_or(f32::NAN, |g| mb(g[0][1]));
    let note = [now.duration_since(began).as_secs_f32(), mb(crate::host::private_bytes()), card];
    held.notes.push_back(note);
    if held.notes.len() > TREND_KEPT {
        held.notes.pop_front();
    }
}

/// The slope of the least-squares line through `points` (y per x); none
/// with fewer than two points or with all at one x.
fn slope(points: &[(f64, f64)]) -> Option<f64> {
    if points.len() < 2 {
        return None;
    }
    let n = points.len() as f64;
    let (mean_x, mean_y) = (points.iter().map(|p| p.0).sum::<f64>() / n, points.iter().map(|p| p.1).sum::<f64>() / n);
    let (mut over, mut under) = (0.0, 0.0);
    for &(x, y) in points {
        over += (x - mean_x) * (y - mean_y);
        under += (x - mean_x) * (x - mean_x);
    }
    (under > 0.0).then(|| over / under)
}

/// What the notes say of a leak.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Leak {
    /// Too little of the run noted yet: the minutes noted.
    Watching(f32),
    /// No steady rise over this many minutes.
    Level(f32),
    /// A steady rise, of the process's committed memory (`card` false) or
    /// of the card's memory: MB a minute, over this many minutes.
    Rising { card: bool, mb_per_min: f32, minutes: f32 },
}

/// The notes' figures: how fast the process's committed memory and the
/// card's memory in use have grown over the last [`TREND_OVER_S`] (or what
/// there is of it), in MB a minute (none under [`TREND_LEAST_S`] of
/// notes); the minutes that growth is over; and whether either rose
/// steadily.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Trend {
    commit: Option<f32>,
    card: Option<f32>,
    minutes: f32,
    leak: Leak,
}

/// [`Trend`] of `notes` (oldest first).
fn trend(notes: &[[f32; 3]]) -> Trend {
    let Some(last) = notes.last().map(|n| n[0]) else {
        return Trend { commit: None, card: None, minutes: 0.0, leak: Leak::Watching(0.0) };
    };
    // The points of one of the two memories from `since` seconds on.
    let points = |which: usize, since: f32| -> Vec<(f64, f64)> {
        notes
            .iter()
            .filter(|n| n[0] >= since && n[which].is_finite())
            .map(|n| (f64::from(n[0]), f64::from(n[which])))
            .collect()
    };
    let span = |points: &[(f64, f64)]| points.last().map_or(0.0, |l| l.0 - points[0].0);
    let per_minute = |points: &[(f64, f64)]| slope(points).map(|s| (s * 60.0) as f32);
    let recent = |which: usize| {
        let points = points(which, last - TREND_OVER_S);
        if span(&points) >= f64::from(TREND_LEAST_S) { per_minute(&points) } else { None }
    };
    // A steady rise: over the whole span, and over each half of it.
    let rising = |which: usize| -> Option<(f32, f32)> {
        let points = points(which, last - LEAK_OVER_S);
        if span(&points) < f64::from(LEAK_LEAST_S) {
            return None;
        }
        let middle = (points[0].0 + points[points.len() - 1].0) / 2.0;
        let at = points.partition_point(|p| p.0 < middle);
        let (whole, older, newer) = (per_minute(&points)?, per_minute(&points[..at])?, per_minute(&points[at..])?);
        (whole >= LEAK_MB_PER_MIN && older >= LEAK_MB_PER_MIN / 2.0 && newer >= LEAK_MB_PER_MIN / 2.0)
            .then(|| (whole, (span(&points) / 60.0) as f32))
    };
    let watched = span(&points(1, last - LEAK_OVER_S)) as f32;
    let leak = if watched < LEAK_LEAST_S {
        Leak::Watching(watched / 60.0)
    } else if let Some((mb_per_min, minutes)) = rising(1) {
        Leak::Rising { card: false, mb_per_min, minutes }
    } else if let Some((mb_per_min, minutes)) = rising(2) {
        Leak::Rising { card: true, mb_per_min, minutes }
    } else {
        Leak::Level(watched / 60.0)
    };
    let minutes = (span(&points(1, last - TREND_OVER_S)) / 60.0) as f32;
    Trend { commit: recent(1), card: recent(2), minutes, leak }
}

// ----------------------------------------------------------- long frames

/// A long frame is half again as long as the usual one, and at least this
/// many milliseconds longer (at high rates half again is too little to
/// see).
const LONG_BY_MS: f32 = 8.0;
/// The usual frame is the median of the graph's frames, from this many on.
const USUAL_LEAST: usize = 30;
/// Long frames are kept this long, and at most this many.
const LONG_KEPT: Duration = Duration::from_secs(60);
const LONG_MOST: usize = 256;
/// A burst of page faults: this many in the span since the last refresh,
/// and four times what that span usually has.
const FAULT_BURST: u64 = 20_000;
/// Streaming brought in a large amount during a frame: this many MB.
const STREAMED_MB: f32 = 16.0;

/// Whether a frame of `ms` is long beside the usual `usual` (0: not known
/// yet).
fn long_frame(ms: f32, usual: f32) -> bool {
    usual > 0.0 && ms > (1.5 * usual).max(usual + LONG_BY_MS)
}

/// What coincided with a long frame.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cause {
    /// A title thread waited for a pipeline.
    PipelineWait,
    /// The submitting thread stood waiting for the card: milliseconds.
    CardWait(f32),
    /// A burst of page faults: how many.
    Paging(u64),
    /// Pipelines compiled during the frame or being compiled at its end.
    Compiling(u64),
    /// Streaming brought in this many MB.
    Streaming(f32),
    /// None of the counters moved.
    Unseen,
}

/// What moved during a long frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Moved {
    /// Waits of title threads for a pipeline begun.
    waits: u64,
    /// Milliseconds the submitting thread stood waiting for the card.
    stood_ms: f32,
    /// Page faults since the last refresh, and what that span usually has.
    faults: u64,
    usual_faults: u64,
    /// Pipelines compiled during the frame, and being compiled at its end.
    compiled: u64,
    compiling: u64,
    /// MB handed to streamed resources.
    streamed_mb: f32,
}

/// The probable cause of a frame `excess_ms` longer than usual, from what
/// moved during it: the strongest evidence first.
fn cause(excess_ms: f32, m: &Moved) -> Cause {
    if m.waits > 0 {
        Cause::PipelineWait
    } else if m.stood_ms >= 1.0 && m.stood_ms >= excess_ms / 2.0 {
        Cause::CardWait(m.stood_ms)
    } else if m.faults >= FAULT_BURST && m.faults >= m.usual_faults.saturating_mul(4) {
        Cause::Paging(m.faults)
    } else if m.compiled + m.compiling > 0 {
        Cause::Compiling(m.compiled + m.compiling)
    } else if m.streamed_mb >= STREAMED_MB {
        Cause::Streaming(m.streamed_mb)
    } else {
        Cause::Unseen
    }
}

impl Cause {
    /// For a long frame's row.
    fn text(self) -> String {
        match self {
            Cause::PipelineWait => "waited on a shader compile".to_string(),
            Cause::CardWait(ms) => format!("waited for the GPU {ms:.0} ms"),
            Cause::Paging(faults) => format!("paging, {} faults", thousands(faults)),
            Cause::Compiling(n) => format!("{n} shader{} compiling", if n == 1 { "" } else { "s" }),
            Cause::Streaming(mb) => format!("streaming, {mb:.0} MB added"),
            Cause::Unseen => "cause unknown".to_string(),
        }
    }

    /// For the tally of causes.
    fn word(self) -> &'static str {
        match self {
            Cause::PipelineWait => "shader wait",
            Cause::CardWait(_) => "GPU wait",
            Cause::Paging(_) => "paging",
            Cause::Compiling(_) => "compiling",
            Cause::Streaming(_) => "streaming",
            Cause::Unseen => "unknown",
        }
    }

    /// Its place in the tally.
    fn order(self) -> usize {
        match self {
            Cause::PipelineWait => 0,
            Cause::CardWait(_) => 1,
            Cause::Paging(_) => 2,
            Cause::Compiling(_) => 3,
            Cause::Streaming(_) => 4,
            Cause::Unseen => 5,
        }
    }
}

/// The counters a long frame's cause is said from, as they stood at a
/// frame, all since the start: waits of title threads for a pipeline,
/// pipelines compiled, the microseconds the submitting thread stood for the
/// card, and bytes handed to streamed resources.
#[derive(Debug, Clone, Copy, Default)]
struct Marks {
    waits: u64,
    compiled: u64,
    stood_us: u64,
    streamed: u64,
}

impl Marks {
    fn now() -> Marks {
        Marks {
            waits: crate::pipeline::dash_counts()[0],
            compiled: crate::pipeline::host_counts()[0],
            stood_us: crate::host::card_stood_us(),
            streamed: crate::pager::moved()[0],
        }
    }
}

struct Long {
    at: Instant,
    ms: f32,
    cause: Cause,
}

/// What the dashboard keeps while it shows.
struct State {
    /// The usual frame's time at the last refresh (0: not known yet).
    usual: f32,
    /// The counters at the last frame.
    marks: Option<Marks>,
    /// The process's page faults at the last refresh, and the rates of the
    /// last refreshes' spans (faults a second).
    faults: Option<(Instant, u64)>,
    fault_rates: VecDeque<f32>,
    long: VecDeque<Long>,
    refreshed: Option<Instant>,
    /// The streamed bytes in and out ([`crate::pager::moved`]) at the last
    /// refreshes, oldest first.
    streamed: VecDeque<(Instant, [u64; 2])>,
}

/// The refreshes the fault rates and the streaming rates are over.
const RATES_KEPT: usize = 20;
const STREAMED_KEPT: usize = 5;

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> std::sync::MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn new_state() -> State {
    State {
        usual: 0.0,
        marks: None,
        faults: None,
        fault_rates: VecDeque::with_capacity(RATES_KEPT + 1),
        long: VecDeque::new(),
        refreshed: None,
        streamed: VecDeque::with_capacity(STREAMED_KEPT + 1),
    }
}

/// The dashboard was hidden: what it kept is let go.
pub(super) fn hidden() {
    *state() = None;
    render::hidden();
}

fn median(values: impl Iterator<Item = f32>) -> Option<f32> {
    let mut sorted: Vec<f32> = values.collect();
    sorted.sort_by(f32::total_cmp);
    sorted.get(sorted.len() / 2).copied()
}

/// One of the title's frames reached the present while the dashboard
/// shows (`super::perf`'s sampler, under its lock): `ms` its time, none
/// for the first. Notes it if it was long, with what moved during it.
pub(super) fn frame(now: Instant, ms: Option<f32>) {
    let mut held = state();
    let s = held.get_or_insert_with(new_state);
    let marks = Marks::now();
    if let (Some(ms), Some(before)) = (ms, s.marks) {
        if long_frame(ms, s.usual) {
            let faults = crate::host::memory_counters()[2];
            let (faults, usual_faults) = s.faults.map_or((0, 0), |(at, then)| {
                let usual = median(s.fault_rates.iter().copied()).unwrap_or(0.0);
                (faults.saturating_sub(then), (usual * now.duration_since(at).as_secs_f32()) as u64)
            });
            let moved = Moved {
                waits: marks.waits.saturating_sub(before.waits),
                stood_ms: marks.stood_us.saturating_sub(before.stood_us) as f32 / 1000.0,
                faults,
                usual_faults,
                compiled: marks.compiled.saturating_sub(before.compiled),
                compiling: crate::pipeline::host_counts()[2],
                streamed_mb: marks.streamed.saturating_sub(before.streamed) as f32 / (1u32 << 20) as f32,
            };
            s.long.push_back(Long { at: now, ms, cause: cause(ms - s.usual, &moved) });
            if s.long.len() > LONG_MOST {
                s.long.pop_front();
            }
        }
    }
    s.marks = Some(marks);
}

/// The sampler's refresh while the dashboard shows (under its lock): makes
/// the dashboard anew every [`REFRESH`] from `times` (the last frames'
/// times), `minute` (the last minute's) and `shown` (the rate presented at
/// while frame generation runs).
/// Makes the dashboard anew from the counters as they stand, if it is time
/// to (or `soon`: a key changed what shows): all of it, or its `small`
/// view.
pub(super) fn refresh(now: Instant, times: &VecDeque<f32>, minute: &VecDeque<f32>, shown: Option<f64>, view: View, soon: bool) {
    let mut held = state();
    let s = held.get_or_insert_with(new_state);
    // The sampler refreshes twice as often; a little under the interval,
    // so that every second of its refreshes is taken.
    if !soon && s.refreshed.is_some_and(|at| now.duration_since(at) < REFRESH - Duration::from_millis(50)) {
        return;
    }
    let began = Instant::now();
    s.refreshed = Some(now);
    if times.len() >= USUAL_LEAST {
        s.usual = median(times.iter().copied()).unwrap_or(0.0);
    }
    let [commit, working_set, faults] = crate::host::memory_counters();
    if let Some((at, then)) = s.faults {
        let seconds = now.duration_since(at).as_secs_f32();
        if seconds > 0.0 {
            s.fault_rates.push_back(faults.saturating_sub(then) as f32 / seconds);
            if s.fault_rates.len() > RATES_KEPT {
                s.fault_rates.pop_front();
            }
        }
    }
    s.faults = Some((now, faults));
    s.streamed.push_back((now, crate::pager::moved()));
    if s.streamed.len() > STREAMED_KEPT {
        s.streamed.pop_front();
    }
    while s.long.front().is_some_and(|l| now.duration_since(l.at) > LONG_KEPT) {
        s.long.pop_front();
    }
    let pool = crate::pager::ram_figures().map(|f| (f[3], f[4]));
    let streamed = match (s.streamed.front(), s.streamed.back()) {
        (Some(&(t0, a)), Some(&(t1, b))) if t1 > t0 && pool.is_some() => {
            let per_second = |i: usize| {
                (b[i].saturating_sub(a[i]) as f64 / f64::from(1u32 << 20) / t1.duration_since(t0).as_secs_f64()) as f32
            };
            Some([per_second(0), per_second(1)])
        }
        _ => None,
    };
    let (n, sum) = rate(times);
    let [busy, copied] = super::perf::last_second();
    let known = |v: f32| (!v.is_nan()).then_some(v);
    let waits = CARD_WAITS.each_ref().map(|v| f32::from_bits(v.load(Relaxed)));
    let video = crate::host::host_if_made().and_then(|h| h.video_memory_groups());
    let notes: Vec<[f32; 3]> = NOTES.lock().unwrap_or_else(|e| e.into_inner()).notes.iter().copied().collect();
    let [made, loaded, making, waiting] = crate::pipeline::host_counts();
    let [draw_waits, left_out, workers] = crate::pipeline::dash_counts();
    let figures = Figures {
        native: (n > 0).then(|| (n as f32 * 1000.0 / sum, sum / n as f32)),
        shown,
        times: times.iter().skip(times.len().saturating_sub(GRAPH)).copied().collect(),
        lows: lows(minute),
        jitter: jitter(times, n as usize),
        busy: known(busy),
        limit: crate::framelimit::last(),
        render: crate::dlss::on().then(crate::dlss::taken_scale),
        load: crate::cardbusy::load().filter(|l| now.saturating_duration_since(l.at) <= LOAD_KEPT),
        processors: std::thread::available_parallelism().map_or(0, |n| n.get() as u32),
        waits: (!waits[0].is_nan()).then_some(waits),
        working_set,
        commit,
        pc_free: crate::ramacct::system()[0],
        video: video.map(|g| Video {
            used: g[0][1],
            target: crate::cardmem::figures().map_or(g[0][0], |f| f.target()),
            budget: g[0][0],
        }),
        trend: trend(&notes),
        cache: crate::cachelimit::figures().map(|f| Cache {
            bytes: f.total,
            removed: f.removed_entries,
            removed_bytes: f.removed_bytes,
        }),
        cache_limit: crate::cachelimit::limit(),
        translated: crate::shader_cache::counts(),
        pipelines: Pipelines { made, loaded, making, waiting, workers, draw_waits, left_out },
        creation: crate::pipeline::creation_times(),
        pool,
        streamed,
        copied: known(copied),
        long: s.long.iter().map(|l| (now.duration_since(l.at).as_secs_f32(), l.ms, l.cause)).collect(),
        cost_us: [BUILD_US.load(Relaxed), DRAW_US.load(Relaxed)],
    };
    let made = match view {
        View::Small => small(&figures),
        View::Whole => panel(&figures),
        View::Rendering => render::panel(&figures, &render::gather(now, video.map(|g| g[1][1]))),
    };
    if view != View::Rendering {
        render::hidden();
    }
    // Where the classic panel has F9 and its corner, the dashboard is at the right.
    if super::perf::classic() { super::show_at_right(made) } else { super::show_in_corner(made) }
    BUILD_US.store(began.elapsed().as_micros().min(u128::from(u32::MAX)) as u32, Relaxed);
}

/// The mean change of the frame time from one frame to the next, over the
/// last `n` of `times` (the last second's); none under three frames.
fn jitter(times: &VecDeque<f32>, n: usize) -> Option<f32> {
    let n = n.min(times.len());
    if n < 3 {
        return None;
    }
    let last: Vec<f32> = times.iter().skip(times.len() - n).copied().collect();
    Some(last.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / (n - 1) as f32)
}

// ------------------------------------------------------------- the panel

/// The card's memory, in bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Video {
    used: u64,
    target: u64,
    budget: u64,
}

/// The cache folder as it was measured: its size, and what this run
/// removed of it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cache {
    bytes: u64,
    removed: u64,
    removed_bytes: u64,
}

/// The host pipelines' counts since the start, and now.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pipelines {
    made: u64,
    loaded: u64,
    making: u64,
    waiting: u64,
    workers: u64,
    draw_waits: u64,
    left_out: u64,
}

/// Everything the dashboard shows, measured ([`refresh`]); what could not
/// be measured is none, and its row says so.
struct Figures {
    /// The title's rate and frame time over the last second.
    native: Option<(f32, f32)>,
    /// The rate presented at while frame generation runs.
    shown: Option<f64>,
    /// The graph's frames' times, oldest first.
    times: Vec<f32>,
    lows: Option<[f32; 3]>,
    jitter: Option<f32>,
    /// The card's busy share by the layer's clock, percent.
    busy: Option<f32>,
    /// LARP Winner: what limited the frame rate in the last second.
    limit: crate::framelimit::Limit,
    /// While DLSS or FSR upscales: the render side as a part of the output's.
    render: Option<f32>,
    load: Option<crate::cardbusy::Load>,
    /// The PC's logical processors (0: not known).
    processors: u32,
    /// Per frame, ms: the submitting thread standing for the card, the
    /// graphics queue standing for the compute queue, and the reverse.
    waits: Option<[f32; 3]>,
    working_set: u64,
    commit: u64,
    pc_free: u64,
    video: Option<Video>,
    trend: Trend,
    cache: Option<Cache>,
    /// The cache's limit in bytes, none without one.
    cache_limit: Option<u64>,
    /// Translated shaders found in the cache, and translated anew.
    translated: (u64, u64),
    pipelines: Pipelines,
    /// Creations given a cache entry and compiled without one: how many,
    /// microseconds in all, and the longest.
    creation: [[u64; 3]; 2],
    /// The title's streamed pool: bytes in use, and its budget.
    pool: Option<(u64, u64)>,
    /// MB a second handed to streamed resources, and taken back.
    streamed: Option<[f32; 2]>,
    /// MB of title memory a frame copied.
    copied: Option<f32>,
    /// The last minute's long frames, oldest first: seconds ago, its time
    /// and its probable cause.
    long: Vec<(f32, f32, Cause)>,
    /// Microseconds the last making of the panel and the last drawing of
    /// it took.
    cost_us: [u32; 2],
}

/// The rate frame generation presents at, as the panel shows it.
const GENERATED: [u8; 3] = [132, 204, 148];
/// The card's memory in use past the budget (within it, the bar has the
/// picked colour).
const OVER: [u8; 3] = [228, 182, 100];
/// Long frames shown each on a row of its own: the last ones.
const LONG_SHOWN: usize = 3;
/// Threads shown.
const THREADS_SHOWN: usize = 3;

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span { column, text: text.into(), tone }
}

/// The first `room` characters of `text`.
fn cut(text: String, room: usize) -> String {
    if text.chars().count() <= room { text } else { text.chars().take(room).collect() }
}

/// A row of a label at the left and its value at the right; a value too
/// long for the room beside the label is cut at its end.
fn line(label: &str, value: impl Into<String>, tone: Tone) -> Row {
    let label = cut(label.to_string(), COLUMNS as usize);
    let room = (COLUMNS as usize).saturating_sub(label.chars().count() + 1);
    let value = cut(value.into(), room);
    let at = COLUMNS - value.chars().count() as u16;
    Row { band: Band::Plain, spans: vec![span(0, label, Tone::Dim), span(at, value, tone)] }
}

/// A thread's label in a player's words: one with no name is said to
/// have none, before where it started.
fn thread_words(label: &str) -> String {
    label.replacen("started at ", "unnamed, ", 1)
}

/// A rule and a section's name under it, with a dim note at the right.
fn section(rows: &mut Vec<Row>, name: &str, note: &str) {
    rows.push(Row { band: Band::Rule, spans: Vec::new() });
    let note = cut(note.to_string(), (COLUMNS as usize).saturating_sub(name.chars().count() + 1));
    let at = COLUMNS - note.chars().count() as u16;
    // The name in the picked colour: colour marks the panel's parts, and
    // what is unusual (amber); the figures themselves are plain.
    rows.push(Row { band: Band::Plain, spans: vec![span(0, name, Tone::Rgb(super::accent())), span(at, note, Tone::Dim)] });
}

/// A whole number with commas between its thousands.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn gb(bytes: u64) -> f64 {
    bytes as f64 / f64::from(1u32 << 30)
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / f64::from(1u32 << 20)
}

/// A rate of change in whole MB, signed (nothing as "+0").
fn signed(v: f32) -> String {
    format!("{:+.0}", v.round() + 0.0)
}

/// The share `part` is of `part + rest`, in percent with a decimal; none
/// of nothing.
fn share(part: u64, rest: u64) -> Option<String> {
    let all = part.checked_add(rest).filter(|&all| all > 0)?;
    Some(format!("{:.1} %", 100.0 * part as f64 / all as f64))
}

/// The title's rate large, the rate presented at in brackets after it
/// while frame generation runs, and the frame time at the right where
/// `columns` have room for it.
fn head(f: &Figures, columns: u16) -> Row {
    let mut head = Vec::new();
    match f.native {
        Some((fps, ms)) => {
            let fps = cut(format!("{fps:.0}"), 5);
            let mut after = fps.chars().count() as u16 * 2 + 1;
            head.push(span(0, fps, Tone::Heading));
            if let Some(shown) = f.shown {
                let shown = cut(format!("({shown:.0})"), 7);
                let width = shown.chars().count() as u16;
                head.push(span(after, shown, Tone::Rgb(GENERATED)));
                after += width + 1;
            }
            head.push(span(after, "fps", Tone::Dim));
            let time = cut(format!("{ms:.1} ms"), 10);
            let at = columns.saturating_sub(time.chars().count() as u16);
            if at > after + 3 {
                head.push(span(at, time, Tone::Text));
            }
        }
        None => {
            head.push(span(0, "-", Tone::Dim));
            head.push(span(3, "fps", Tone::Dim));
        }
    }
    Row { band: Band::Head, spans: head }
}

/// The small view's width in characters.
const SMALL_COLUMNS: u16 = 24;

/// The dashboard's small view of `f`: what a player glances at. The rate
/// (and the presented one), the last minute's 1% low, how busy the card is
/// with the game and its memory against what it is allowed, amber past it.
fn small(f: &Figures) -> Panel {
    let row = |label: &str, value: String, tone: Tone| {
        let room = (SMALL_COLUMNS as usize).saturating_sub(label.chars().count() + 1);
        let value = cut(value, room);
        let at = SMALL_COLUMNS - value.chars().count() as u16;
        Row { band: Band::Plain, spans: vec![span(0, label, Tone::Dim), span(at, value, tone)] }
    };
    let or_none = |value: Option<String>| value.map_or(("-".to_string(), Tone::Dim), |v| (v, Tone::Text));
    let (low, low_tone) = or_none(f.lows.map(|[hundredth, ..]| format!("{:.0} fps", 1000.0 / hundredth.max(0.001))));
    let (busy, busy_tone) = or_none(f.busy.map(|busy| format!("{busy:.0} %")));
    let (card, card_tone) = match &f.video {
        Some(v) => {
            let tone = if v.used > v.budget { Tone::Fixed } else { Tone::Text };
            (format!("{:.1} of {:.1} GB", gb(v.used), gb(v.budget)), tone)
        }
        None => ("-".to_string(), Tone::Dim),
    };
    let rows = vec![
        head(f, SMALL_COLUMNS),
        row("1% low", low, low_tone),
        row("GPU", busy, busy_tone),
        row("VRAM", card, card_tone),
        row("LARP Winner", "F9 hides".to_string(), Tone::Dim),
    ];
    Panel { columns: SMALL_COLUMNS, rows }
}

/// The dashboard of `f`.
fn panel(f: &Figures) -> Panel {
    let none = || "-".to_string();
    // What the key that brought it does next; beside the classic panel no key
    // brought it.
    let mut title = vec![span(0, "LARP WINNER", Tone::Heading), span(12, "performance", Tone::Dim)];
    if !super::perf::classic() {
        let key = "F9: rendering";
        title.push(span(COLUMNS - key.len() as u16, key, Tone::Dim));
    }
    let mut rows = vec![Row { band: Band::Plain, spans: title }];

    // Frames: the rate large, the presented rate in brackets after it, and
    // the frame time at the right; the last frames as bars; the lows.
    section(&mut rows, "FRAMES", "lows over the last minute");
    rows.push(head(f, COLUMNS));
    let usual = median(f.times.iter().copied()).unwrap_or(0.0);
    let top = f.times.iter().copied().fold(1000.0 / 30.0, f32::max);
    let bars = f
        .times
        .iter()
        .map(|&ms| {
            let tone = if long_frame(ms, usual) { Tone::Fixed } else { Tone::Value };
            ((ms / top * 255.0).clamp(0.0, 255.0) as u8, tone)
        })
        .collect();
    rows.push(Row { band: Band::Bars(bars), spans: Vec::new() });
    match f.lows {
        Some([hundredth, thousandth, longest]) => {
            rows.push(line("1% low", rate_and_time(hundredth), Tone::Text));
            rows.push(line("0.1% low", rate_and_time(thousandth), Tone::Text));
            rows.push(line("longest frame", rate_and_time(longest), Tone::Dim));
        }
        None => {
            for label in ["1% low", "0.1% low", "longest frame"] {
                rows.push(line(label, none(), Tone::Dim));
            }
        }
    }
    rows.push(match (f.shown, f.native) {
        (Some(shown), Some((fps, _))) if fps > 0.0 => {
            line("frame generation", format!("{shown:.0} fps on screen, x{:.1}", shown / f64::from(fps)), Tone::Rgb(GENERATED))
        }
        (Some(shown), _) => line("frame generation", format!("{shown:.0} fps on screen"), Tone::Rgb(GENERATED)),
        (None, _) => line("frame generation", "off", Tone::Dim),
    });
    rows.push(match f.jitter {
        Some(ms) => line("frame pacing", format!("{ms:.1} ms change per frame"), Tone::Text),
        None => line("frame pacing", none(), Tone::Dim),
    });

    // The card: the layer's clock, the system's count, the waits.
    section(&mut rows, "GPU", "");
    rows.push(match f.busy {
        Some(busy) => line("busy with this game", format!("{busy:.0} %"), Tone::Text),
        None => line("busy with this game", none(), Tone::Dim),
    });
    // LARP Winner: what frames waited for, and the render size.
    rows.push(match f.limit {
        crate::framelimit::Limit::Unknown => line("frame rate limited by", none(), Tone::Dim),
        limit => line("frame rate limited by", limit.name(), Tone::Text),
    });
    rows.push(match f.render {
        Some(scale) => line("render side", format!("{:.0} % of output", 100.0 * scale), Tone::Text),
        None => line("render side", "the game's own upscaler", Tone::Dim),
    });
    match f.load.as_ref().and_then(|l| l.card.as_ref()) {
        Some((ours, others)) => {
            let mut ours = ours.clone();
            ours.sort_by(|a, b| b.1.total_cmp(&a.1));
            let text: Vec<String> = ours.iter().take(2).map(|(kind, v)| format!("{kind} {v:.0} %")).collect();
            let text = if text.is_empty() { "nothing".to_string() } else { text.join(", ") };
            rows.push(line("Windows' count, 5 s", text, Tone::Text));
            rows.push(line("used by other programs", format!("{others:.0} %"), Tone::Text));
        }
        None => {
            rows.push(line("Windows' count, 5 s", none(), Tone::Dim));
            rows.push(line("used by other programs", none(), Tone::Dim));
        }
    }
    rows.push(match f.waits {
        Some([stood, graphics, compute]) => {
            line("GPU waits", format!("game {stood:.1}, queues {graphics:.1}/{compute:.1} ms/frame"), Tone::Text)
        }
        None => line("GPU waits", none(), Tone::Dim),
    });

    // The processors: the process in all, the PC, the busiest threads.
    section(&mut rows, "CPU", "last 5 s, threads in % of a core");
    let process = f.load.as_ref().and_then(|l| l.process);
    rows.push(match process {
        Some(all) if f.processors > 0 => {
            let of_pc = all / f64::from(f.processors);
            line("this game", format!("{:.1} cores, {of_pc:.0} % of the CPU", all / 100.0), Tone::Text)
        }
        Some(all) => line("this game", format!("{:.1} cores", all / 100.0), Tone::Text),
        None => line("this game", none(), Tone::Dim),
    });
    rows.push(match f.load.as_ref().and_then(|l| l.pc) {
        Some(pc) => line("all programs", format!("{pc:.0} % of the CPU"), Tone::Text),
        None => line("all programs", none(), Tone::Dim),
    });
    let threads = f.load.as_ref().map_or(&[][..], |l| &l.threads[..]);
    for i in 0..THREADS_SHOWN {
        rows.push(match threads.get(i) {
            Some((percent, label)) => {
                let value = cut(format!("{percent:.0} %"), 8);
                let label = cut(thread_words(label), (COLUMNS as usize).saturating_sub(value.chars().count() + 3));
                let at = COLUMNS - value.chars().count() as u16;
                Row { band: Band::Plain, spans: vec![span(1, label, Tone::Text), span(at, value, Tone::Text)] }
            }
            None if i == 0 && process.is_none() => line(" busiest threads", none(), Tone::Dim),
            None if i == 0 => line(" busiest threads", "none over 10 %", Tone::Dim),
            None => Row { band: Band::Plain, spans: Vec::new() },
        });
    }

    // Memory.
    section(&mut rows, "MEMORY", "");
    rows.push(line("game's memory", format!("{:.1} GB in RAM, {:.1} committed", gb(f.working_set), gb(f.commit)), Tone::Text));
    rows.push(line("free RAM on the PC", format!("{:.1} GB", gb(f.pc_free)), Tone::Text));
    match f.video {
        Some(v) => {
            let over = v.used > v.budget;
            let text = format!("{:.1} of {:.1} GB allowed, target {:.1}", gb(v.used), gb(v.budget), gb(v.target));
            rows.push(line("VRAM", text, if over { Tone::Fixed } else { Tone::Text }));
            let scale = v.budget.max(v.used).max(1);
            let of = |bytes: u64| (u128::from(bytes) * u128::from(u16::MAX) / u128::from(scale)) as u16;
            let parts = vec![(of(v.used), if over { OVER } else { super::accent() })];
            rows.push(Row { band: Band::Meter { parts, mark: Some(of(v.target.min(scale))), thick: 4 }, spans: Vec::new() });
        }
        None => {
            rows.push(line("VRAM", none(), Tone::Dim));
            rows.push(Row { band: Band::Meter { parts: Vec::new(), mark: None, thick: 4 }, spans: Vec::new() });
        }
    }
    rows.push(if f.trend.commit.is_none() && f.trend.card.is_none() {
        line("growth", format!("shown {:.0} min into the session", TREND_LEAST_S / 60.0), Tone::Dim)
    } else {
        let rising = |v: Option<f32>| v.map_or_else(none, signed);
        let (commit, card) = (rising(f.trend.commit), rising(f.trend.card));
        line(&format!("growth, {:.0} min", f.trend.minutes), format!("memory {commit}, VRAM {card} MB/min"), Tone::Text)
    });
    rows.push(match f.trend.leak {
        Leak::Watching(minutes) => {
            line("leak check", format!("checking, {minutes:.0} of {:.0} min needed", LEAK_LEAST_S / 60.0), Tone::Dim)
        }
        Leak::Level(minutes) => line("leak check", format!("no steady rise in {minutes:.0} min"), Tone::Text),
        Leak::Rising { card, mb_per_min, minutes } => {
            let what = if card { "VRAM" } else { "memory" };
            line("leak check", format!("rising: {what} {} MB/min, {minutes:.0} min", signed(mb_per_min)), Tone::Fixed)
        }
    });

    // Shaders and pipelines.
    section(&mut rows, "SHADERS", "since the game started");
    let limit = f.cache_limit.map_or("no limit".to_string(), |bytes| format!("limit {:.0} GB", gb(bytes)));
    rows.push(match f.cache {
        Some(cache) => line("cache on disk", format!("{:.1} GB (at 5 min), {limit}", gb(cache.bytes)), Tone::Text),
        None => line("cache on disk", format!("measured 5 min in, {limit}"), Tone::Dim),
    });
    if let Some(cache) = f.cache.filter(|c| c.removed > 0) {
        let text = format!("{} entries, {:.1} GB", thousands(cache.removed), gb(cache.removed_bytes));
        rows.push(line("removed this session", text, Tone::Fixed));
    }
    let (found, anew) = f.translated;
    rows.push(match share(found, anew) {
        Some(hit) => line("translated from cache", format!("{hit}, {} new", thousands(anew)), Tone::Text),
        None => line("translated from cache", none(), Tone::Dim),
    });
    let p = f.pipelines;
    rows.push(match share(p.loaded, p.made) {
        Some(hit) => line("compiled from cache", format!("{hit}, {} new", thousands(p.made)), Tone::Text),
        None => line("compiled from cache", none(), Tone::Dim),
    });
    let workers = format!("{} threads", p.workers);
    rows.push(if p.waiting > 0 || p.making > 0 {
        let queued = p.waiting.saturating_sub(p.making);
        line("compiling", format!("{} now, {} queued, {workers}", p.making, thousands(queued)), Tone::Fixed)
    } else {
        line("compiling", format!("nothing now, {workers}"), Tone::Dim)
    });
    let took = |[n, total, longest]: [u64; 3]| {
        (n > 0).then(|| format!("average {:.1}, longest {:.0} ms", total as f64 / 1e3 / n as f64, longest as f64 / 1e3))
    };
    rows.push(match took(f.creation[1]) {
        Some(text) => line("compile time", text, Tone::Text),
        None => line("compile time", "nothing compiled yet", Tone::Dim),
    });
    rows.push(match took(f.creation[0]) {
        Some(text) => line("cache load time", text, Tone::Text),
        None => line("cache load time", none(), Tone::Dim),
    });
    let waited = format!("{} waited, {} skipped", thousands(p.draw_waits), thousands(p.left_out));
    rows.push(line("draws not ready", waited, if p.draw_waits + p.left_out > 0 { Tone::Text } else { Tone::Dim }));

    // Streaming.
    section(&mut rows, "STREAMING", "game data loaded as you play");
    rows.push(match f.pool {
        Some((used, budget)) => {
            line("streaming memory", format!("{:.0} of {:.0} MB", mb(used), mb(budget)), Tone::Text)
        }
        None => line("streaming memory", none(), Tone::Dim),
    });
    rows.push(match f.streamed {
        Some([into, out]) => line("added / freed", format!("{into:.1} / {out:.1} MB/s"), Tone::Text),
        None => line("added / freed", none(), Tone::Dim),
    });
    rows.push(match f.copied {
        Some(copied) => line("game data copied per frame", format!("{copied:.1} MB"), Tone::Text),
        None => line("game data copied per frame", none(), Tone::Dim),
    });

    // Long frames: how many and the longest, the last ones each with its
    // probable cause, and the causes counted.
    section(&mut rows, "STUTTER", "last minute, probable causes");
    if f.long.is_empty() {
        rows.push(line("long frames", "none", Tone::Text));
    } else {
        let longest = f.long.iter().map(|l| l.1).fold(0.0f32, f32::max);
        rows.push(line("long frames", format!("{}, longest {longest:.0} ms", f.long.len()), Tone::Fixed));
    }
    let last = &f.long[f.long.len().saturating_sub(LONG_SHOWN)..];
    for i in 0..LONG_SHOWN {
        rows.push(match last.get(last.len().wrapping_sub(1 + i)) {
            Some(&(ago, ms, cause)) => {
                let when = cut(format!("{ago:>2.0} s ago {ms:>4.0} ms"), 18);
                let cause = cut(cause.text(), (COLUMNS as usize).saturating_sub(20));
                Row { band: Band::Plain, spans: vec![span(1, when, Tone::Dim), span(20, cause, Tone::Text)] }
            }
            None => Row { band: Band::Plain, spans: Vec::new() },
        });
    }
    let mut tally = [(0usize, ""); 6];
    for &(_, _, cause) in &f.long {
        let slot = &mut tally[cause.order()];
        *slot = (slot.0 + 1, cause.word());
    }
    let counted: Vec<String> = tally.iter().filter(|t| t.0 > 0).map(|t| format!("{} {}", t.0, t.1)).collect();
    rows.push(if counted.is_empty() {
        Row { band: Band::Plain, spans: Vec::new() }
    } else {
        line("causes", counted.join(", "), Tone::Text)
    });

    // The dashboard's own cost, and the base it is built on.
    rows.push(Row { band: Band::Rule, spans: Vec::new() });
    let [build, draw] = f.cost_us.map(|us| f64::from(us) / 1e3);
    rows.push(line("this panel costs", format!("{:.2} ms, twice a second", build + draw), Tone::Dim));
    rows.push(line("LARP Winner", crate::overlay::RELEASE_VERSION, Tone::Dim));
    Panel { columns: COLUMNS, rows }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Figures with nothing measured: every row says so.
    fn empty() -> Figures {
        Figures {
            native: None,
            shown: None,
            times: Vec::new(),
            lows: None,
            jitter: None,
            busy: None,
            limit: crate::framelimit::Limit::Unknown,
            render: None,
            load: None,
            processors: 0,
            waits: None,
            working_set: 0,
            commit: 0,
            pc_free: 0,
            video: None,
            trend: Trend { commit: None, card: None, minutes: 0.0, leak: Leak::Watching(0.0) },
            cache: None,
            cache_limit: None,
            translated: (0, 0),
            pipelines: Pipelines { made: 0, loaded: 0, making: 0, waiting: 0, workers: 0, draw_waits: 0, left_out: 0 },
            creation: [[0; 3]; 2],
            pool: None,
            streamed: None,
            copied: None,
            long: Vec::new(),
            cost_us: [0, 0],
        }
    }

    /// Figures made up for the tests of the layout, of the size a session
    /// has (they are no measurement of anything).
    pub(super) fn made_up() -> Figures {
        let times: Vec<f32> =
            (0..GRAPH).map(|i| if i % 61 == 40 { 41.0 } else { 16.0 + (i % 7) as f32 * 0.4 }).collect();
        Figures {
            native: Some((61.0, 16.4)),
            shown: Some(121.6),
            times,
            lows: Some([21.3, 38.9, 41.0]),
            jitter: Some(0.9),
            busy: Some(93.0),
            limit: crate::framelimit::Limit::Card,
            render: Some(0.5),
            load: Some(crate::cardbusy::Load {
                at: Instant::now(),
                card: Some((vec![("3D".to_string(), 88.0), ("Compute_0".to_string(), 7.0), ("Copy".to_string(), 1.0)], 3.0)),
                process: Some(431.0),
                threads: vec![
                    (92.0, "begins frames, \"larp main\"".to_string()),
                    (64.0, "\"larp render 2\"".to_string()),
                    (38.0, "started at larp.exe+0x1a2b3c4d5e6f".to_string()),
                ],
                pc: Some(34.0),
            }),
            processors: 16,
            waits: Some([0.4, 0.1, 0.0]),
            working_set: 11 << 30,
            commit: 15 << 30,
            pc_free: 12 << 30,
            video: Some(Video { used: 11 << 30, target: 13 << 30, budget: 15 << 30 }),
            trend: Trend { commit: Some(3.0), card: Some(-1.0), minutes: 10.0, leak: Leak::Level(30.0) },
            cache: Some(Cache { bytes: 15 << 30, removed: 0, removed_bytes: 0 }),
            cache_limit: Some(30 << 30),
            translated: (60_411, 3),
            pipelines: Pipelines { made: 12, loaded: 101_034, making: 2, waiting: 7, workers: 12, draw_waits: 3, left_out: 240 },
            creation: [[101_034, 40_000_000, 9_000], [12, 500_000, 310_000]],
            pool: Some((2310 << 20, 3072 << 20)),
            streamed: Some([12.4, 3.0]),
            copied: Some(18.2),
            long: vec![(31.0, 61.0, Cause::CardWait(22.0)), (12.0, 48.0, Cause::PipelineWait), (2.0, 44.0, Cause::Unseen)],
            cost_us: [60, 700],
        }
    }

    /// Figures as large as they can get: every value at its longest.
    fn at_most() -> Figures {
        let mut f = made_up();
        f.native = Some((99_999.0, 99_999.9));
        f.shown = Some(999_999.0);
        f.lows = Some([99_999.0; 3]);
        f.jitter = Some(99_999.9);
        f.busy = Some(100.0);
        f.limit = crate::framelimit::Limit::Processor;
        f.render = Some(1.0);
        f.waits = Some([9_999.9; 3]);
        f.processors = 4096;
        if let Some(load) = f.load.as_mut() {
            let ours = vec![("VideoProcessing_LongName_0".to_string(), 100.0), ("VideoDecode_LongName_1".to_string(), 100.0)];
            load.card = Some((ours, 6400.0));
            load.process = Some(409_600.0);
            load.pc = Some(100.0);
            load.threads = vec![(f64::MAX, "x".repeat(200)); 6];
        }
        (f.working_set, f.commit, f.pc_free) = (u64::MAX, u64::MAX, u64::MAX);
        f.video = Some(Video { used: u64::MAX, target: u64::MAX, budget: 1 });
        f.trend = Trend {
            commit: Some(-99_999.0),
            card: Some(99_999.0),
            minutes: 10.0,
            leak: Leak::Rising { card: true, mb_per_min: 99_999.0, minutes: 30.0 },
        };
        f.cache = Some(Cache { bytes: u64::MAX, removed: u64::MAX, removed_bytes: u64::MAX });
        f.cache_limit = Some(4096 << 30);
        f.translated = (u64::MAX / 2, u64::MAX / 2);
        f.pipelines = Pipelines {
            made: u64::MAX / 2,
            loaded: u64::MAX / 2,
            making: u64::MAX,
            waiting: u64::MAX,
            workers: u64::MAX,
            draw_waits: u64::MAX / 2,
            left_out: u64::MAX / 2,
        };
        f.creation = [[u64::MAX; 3]; 2];
        f.pool = Some((u64::MAX, u64::MAX));
        f.streamed = Some([99_999.9; 2]);
        f.copied = Some(99_999.9);
        f.long = (0..LONG_MOST)
            .map(|i| {
                let cause = match i % 6 {
                    0 => Cause::PipelineWait,
                    1 => Cause::CardWait(99_999.0),
                    2 => Cause::Paging(u64::MAX),
                    3 => Cause::Compiling(u64::MAX),
                    4 => Cause::Streaming(99_999.0),
                    _ => Cause::Unseen,
                };
                (60.0, 99_999.0, cause)
            })
            .collect();
        f.cost_us = [u32::MAX; 2];
        f
    }

    /// The columns a row's spans take: none past the edge, none over
    /// another (a head row's first span is twice as wide).
    fn check_fits(panel: &Panel) {
        for (at, row) in panel.rows.iter().enumerate() {
            if !matches!(row.band, Band::Plain | Band::Head) {
                continue;
            }
            let mut taken: Vec<(u16, u16)> = row
                .spans
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let wide = if i == 0 && row.band == Band::Head { 2 } else { 1 };
                    (s.column, s.column + s.text.chars().count() as u16 * wide)
                })
                .collect();
            taken.sort();
            for pair in taken.windows(2) {
                assert!(pair[0].1 <= pair[1].0, "row {at} has spans over each other: {row:?}");
            }
            if let Some(end) = taken.last() {
                assert!(end.1 <= panel.columns, "row {at} runs past the edge: {row:?}");
            }
            for s in &row.spans {
                assert!(s.text.is_ascii(), "row {at} has a character the font lacks: {row:?}");
            }
        }
    }

    #[test]
    fn every_row_fits_whatever_the_figures() {
        for figures in [empty(), made_up(), at_most()] {
            check_fits(&panel(&figures));
            check_fits(&small(&figures));
        }
    }

    #[test]
    fn the_small_view_is_five_rows_of_what_was_measured() {
        let text = |f: &Figures| -> Vec<String> {
            small(f).rows.iter().map(|r| r.spans.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join("|")).collect()
        };
        // Nothing measured: each row says so, and the panel is the same size.
        assert_eq!(text(&empty()), ["-|fps", "1% low|-", "GPU|-", "VRAM|-", "LARP Winner|F9 hides"]);
        let made = text(&made_up());
        assert_eq!(made, ["61|(122)|fps|16.4 ms", "1% low|47 fps", "GPU|93 %", "VRAM|11.0 of 15.0 GB", "LARP Winner|F9 hides"]);
        assert_eq!(small(&at_most()).rows.len(), 5);
        assert_eq!(small(&made_up()).columns, SMALL_COLUMNS);
        // Its figures are the whole dashboard's: the same low, the same share.
        let whole: Vec<String> =
            panel(&made_up()).rows.iter().map(|r| r.spans.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join("|")).collect();
        assert!(whole.iter().any(|t| t.starts_with("1% low| 47 fps")), "{whole:#?}");
        assert!(whole.iter().any(|t| t == "busy with this game|93 %"));
        // Memory past what the card is allowed is amber, as on the whole one.
        let mut over = made_up();
        if let Some(v) = over.video.as_mut() {
            v.used = v.budget + 1;
        }
        assert_eq!(small(&over).rows[3].spans[1].tone, Tone::Fixed);
        assert_eq!(small(&made_up()).rows[3].spans[1].tone, Tone::Text);
    }

    #[test]
    fn the_panel_has_the_same_rows_whatever_the_figures() {
        // But for the one row of what a cache limit removed: the dashboard
        // does not change its size as figures come and go.
        let rows = |f: &Figures| panel(f).rows.len();
        assert_eq!(rows(&empty()), rows(&made_up()));
        assert_eq!(rows(&at_most()), rows(&made_up()) + 1);
    }

    #[test]
    fn nothing_measured_shows_as_nothing() {
        let text: Vec<String> =
            panel(&empty()).rows.iter().map(|r| r.spans.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join("|")).collect();
        for label in ["1% low", "busy with this game", "Windows' count, 5 s", "all programs", "compiled from cache", "streaming memory"] {
            assert!(text.iter().any(|t| t == &format!("{label}|-")), "{label} should show no figure: {text:#?}");
        }
        assert!(text.iter().any(|t| t == "long frames|none"));
        assert!(text.iter().any(|t| t == "leak check|checking, 0 of 20 min needed"));
        assert!(text.iter().any(|t| t == "growth|shown 2 min into the session"));
        assert!(text.iter().any(|t| t == "cache on disk|measured 5 min in, no limit"));
        // Streaming has no rate where there is no streamed memory.
        assert!(text.iter().any(|t| t == "added / freed|-"));
    }

    #[test]
    fn the_made_up_figures_read_as_meant() {
        let text: Vec<String> =
            panel(&made_up()).rows.iter().map(|r| r.spans.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join("|")).collect();
        for row in [
            "61|(122)|fps|16.4 ms",
            "Windows' count, 5 s|3D 88 %, Compute_0 7 %",
            "this game|4.3 cores, 27 % of the CPU",
            "VRAM|11.0 of 15.0 GB allowed, target 13.0",
            "growth, 10 min|memory +3, VRAM -1 MB/min",
            "leak check|no steady rise in 30 min",
            "cache on disk|15.0 GB (at 5 min), limit 30 GB",
            "translated from cache|100.0 %, 3 new",
            "compiled from cache|100.0 %, 12 new",
            "compiling|2 now, 5 queued, 12 threads",
            "compile time|average 41.7, longest 310 ms",
            "cache load time|average 0.4, longest 9 ms",
            "draws not ready|3 waited, 240 skipped",
            "streaming memory|2310 of 3072 MB",
            "long frames|3, longest 61 ms",
            "frame generation|122 fps on screen, x2.0",
            " 2 s ago   44 ms|cause unknown",
            "12 s ago   48 ms|waited on a shader compile",
            "31 s ago   61 ms|waited for the GPU 22 ms",
            "causes|1 shader wait, 1 GPU wait, 1 unknown",
            "game's memory|11.0 GB in RAM, 15.0 committed",
            "GPU waits|game 0.4, queues 0.1/0.0 ms/frame",
            "this panel costs|0.76 ms, twice a second",
        ] {
            assert!(text.iter().any(|t| t == row), "no row {row:?} in {text:#?}");
        }
    }

    #[test]
    fn the_slope_of_a_line_is_its_own() {
        let line: Vec<(f64, f64)> = (0..50).map(|i| (f64::from(i) * 10.0, 400.0 + f64::from(i) * 2.5)).collect();
        assert!((slope(&line).unwrap() - 0.25).abs() < 1e-9);
        assert_eq!(slope(&[]), None);
        assert_eq!(slope(&[(1.0, 2.0)]), None);
        assert_eq!(slope(&[(1.0, 2.0), (1.0, 9.0)]), None);
        assert_eq!(slope(&[(0.0, 5.0), (10.0, 5.0)]), Some(0.0));
    }

    /// Notes every 10 s for `minutes`, the process's memory by `ram` of
    /// the seconds, the card's level.
    fn notes(minutes: u32, ram: impl Fn(f32) -> f32) -> Vec<[f32; 3]> {
        (0..=minutes * 6).map(|i| [i as f32 * 10.0, ram(i as f32 * 10.0), 9000.0]).collect()
    }

    #[test]
    fn a_short_run_is_only_watched() {
        let t = trend(&notes(1, |_| 8000.0));
        assert_eq!((t.commit, t.card, t.minutes), (None, None, 1.0));
        assert_eq!(t.leak, Leak::Watching(1.0));
        // Under ten minutes the growth is over what there is, and says so.
        let t = trend(&notes(4, |s| 8000.0 + s));
        assert!((t.commit.unwrap() - 60.0).abs() < 0.01 && t.minutes == 4.0, "{t:?}");
        let t = trend(&notes(12, |s| 8000.0 + s));
        assert!((t.commit.unwrap() - 60.0).abs() < 0.01 && t.minutes == 10.0, "{t:?}");
        assert!(matches!(t.leak, Leak::Watching(m) if (m - 12.0).abs() < 0.01), "{t:?}");
        assert_eq!(trend(&[]).leak, Leak::Watching(0.0));
    }

    #[test]
    fn level_memory_is_no_leak() {
        // Level, a sawtooth that ends where it began, and a rise in the
        // newer half only: none is a steady rise.
        let level = trend(&notes(30, |_| 8000.0));
        assert_eq!(level.leak, Leak::Level(30.0));
        assert_eq!(level.commit, Some(0.0));
        let sawtooth = trend(&notes(30, |s| 8000.0 + (s % 300.0)));
        assert!(matches!(sawtooth.leak, Leak::Level(_)), "{sawtooth:?}");
        let late = trend(&notes(30, |s| 8000.0 + (s - 900.0).max(0.0) * 0.5));
        assert!(matches!(late.leak, Leak::Level(_)), "{late:?}");
        // A fall is none either.
        let falling = trend(&notes(30, |s| 12000.0 - s));
        assert!(matches!(falling.leak, Leak::Level(_)), "{falling:?}");
    }

    #[test]
    fn a_steady_rise_is_said_with_its_rate() {
        // 0.2 MB a second: 12 MB a minute, in both halves.
        let t = trend(&notes(40, |s| 8000.0 + s * 0.2));
        match t.leak {
            Leak::Rising { card: false, mb_per_min, minutes } => {
                assert!((mb_per_min - 12.0).abs() < 0.01 && (minutes - 30.0).abs() < 0.01, "{t:?}");
            }
            other => panic!("{other:?}"),
        }
        // The card's, with the process level; and unknown card figures
        // are left out, not counted as 0.
        let mut card = notes(30, |_| 8000.0);
        for n in &mut card {
            n[2] = 9000.0 + n[0] * 0.1;
        }
        assert!(matches!(trend(&card).leak, Leak::Rising { card: true, .. }));
        let mut unknown = notes(30, |_| 8000.0);
        for n in &mut unknown {
            n[2] = f32::NAN;
        }
        let t = trend(&unknown);
        assert_eq!((t.card, t.leak), (None, Leak::Level(30.0)));
    }

    #[test]
    fn a_long_frame_is_half_again_and_eight_ms() {
        // At 60 fps half again is the more; at 240 fps the eight ms are.
        assert!(!long_frame(24.9, 16.7));
        assert!(long_frame(25.1, 16.7));
        assert!(!long_frame(12.0, 4.2));
        assert!(long_frame(12.3, 4.2));
        // Not before the usual frame is known.
        assert!(!long_frame(500.0, 0.0));
    }

    #[test]
    fn the_cause_is_the_strongest_evidence() {
        let all = Moved {
            waits: 1,
            stood_ms: 30.0,
            faults: 50_000,
            usual_faults: 100,
            compiled: 2,
            compiling: 1,
            streamed_mb: 64.0,
        };
        assert_eq!(cause(20.0, &all), Cause::PipelineWait);
        let m = Moved { waits: 0, ..all };
        assert_eq!(cause(20.0, &m), Cause::CardWait(30.0));
        // The card's wait counts only as half the excess or more.
        let m = Moved { stood_ms: 9.0, ..m };
        assert_eq!(cause(20.0, &m), Cause::Paging(50_000));
        // A burst is many faults, and many beside the usual.
        let m = Moved { usual_faults: 20_000, ..m };
        assert_eq!(cause(20.0, &m), Cause::Compiling(3));
        let m = Moved { faults: 19_999, usual_faults: 0, ..m };
        assert_eq!(cause(20.0, &m), Cause::Compiling(3));
        let m = Moved { compiled: 0, compiling: 0, ..m };
        assert_eq!(cause(20.0, &m), Cause::Streaming(64.0));
        let m = Moved { streamed_mb: 15.9, ..m };
        assert_eq!(cause(20.0, &m), Cause::Unseen);
        assert_eq!(cause(20.0, &Moved::default()), Cause::Unseen);
    }

    #[test]
    fn jitter_is_the_mean_change() {
        let times: VecDeque<f32> = [10.0, 12.0, 9.0, 9.0, 14.0].into();
        // The last four: 3, 0, 5.
        assert!((jitter(&times, 4).unwrap() - 8.0 / 3.0).abs() < 1e-6);
        // More asked than there are: all of them (2, 3, 0, 5).
        assert!((jitter(&times, 99).unwrap() - 2.5).abs() < 1e-6);
        assert_eq!(jitter(&times, 2), None);
        assert_eq!(jitter(&VecDeque::new(), 5), None);
    }

    #[test]
    fn numbers_are_written_for_reading() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(thousands(101_034), "101,034");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(share(0, 0), None);
        assert_eq!(share(3, 1).as_deref(), Some("75.0 %"));
        assert_eq!(share(u64::MAX, 1), None);
        assert_eq!(cut("abcdef".to_string(), 3), "abc");
        assert_eq!(cut("abc".to_string(), 3), "abc");
        assert_eq!(signed(-0.2), "+0");
        assert_eq!(signed(0.0), "+0");
        assert_eq!(signed(-3.6), "-4");
        assert_eq!(signed(12.4), "+12");
    }

    #[test]
    fn every_cause_fits_its_row() {
        // Beside the time, a cause has the columns from 20 on.
        let room = COLUMNS as usize - 20;
        for cause in [
            Cause::PipelineWait,
            Cause::CardWait(999.0),
            Cause::Paging(9_999_999),
            Cause::Compiling(99),
            Cause::Streaming(9999.0),
            Cause::Unseen,
        ] {
            assert!(cause.text().chars().count() <= room, "{:?} is cut: {}", cause, cause.text());
        }
    }

    /// The whole path as the game runs it, with no game: the dashboard is
    /// shown, frames are counted, it is made from the counters as they
    /// stand (the process's memory and the PC's are real; there is no card
    /// and no title), and hidden it lets go of what it kept. The panel
    /// (F9) beside it shares the sampler, which lives while either shows.
    #[test]
    fn shown_it_is_made_from_the_counters_and_hidden_it_lets_go() {
        use super::super::{Place, SLOTS, perf};
        if ["LARP_DASHBOARD", "LARP_PERF_OVERLAY", "LARP_PERF_CLASSIC"].iter().any(|v| std::env::var_os(v).is_some()) {
            println!("skipped: a switch of the environment shows a panel from the start");
            return;
        }
        let shows = |place: Place| SLOTS[place as usize].shown.load(std::sync::atomic::Ordering::Acquire);
        let frames_for = |ms: u64| {
            let began = Instant::now();
            while began.elapsed() < Duration::from_millis(ms) {
                perf::frame();
                std::thread::sleep(Duration::from_millis(4));
            }
        };
        let in_corner = || SLOTS[Place::Corner as usize].panel.lock().unwrap().clone().expect("a panel in the corner").1;
        // F9 is the dashboard's: all of it in the left corner, then its
        // rendering view, then its small view, then nothing; each at the
        // next frame, not the next refresh.
        perf::set_classic(false);
        assert!(!shows(Place::Right) && !shows(Place::Corner) && !perf::sampling());
        perf::toggle();
        frames_for(60);
        assert!(shows(Place::Corner) && !shows(Place::Right) && perf::sampling());
        assert_eq!(in_corner().columns, COLUMNS);
        assert!(in_corner().rows[0].spans.iter().any(|s| s.text == "F9: rendering"));
        perf::toggle();
        frames_for(60);
        assert!(shows(Place::Corner) && !shows(Place::Right));
        assert_eq!(in_corner().columns, COLUMNS);
        assert!(in_corner().rows[0].spans.iter().any(|s| s.text == "rendering"));
        assert!(in_corner().rows[0].spans.iter().any(|s| s.text == "F9: small view"));
        check_fits(&in_corner());
        perf::toggle();
        frames_for(60);
        assert!(shows(Place::Corner) && !shows(Place::Right));
        assert_eq!((in_corner().columns, in_corner().rows.len()), (SMALL_COLUMNS, 5));
        check_fits(&in_corner());
        // The fourth press hides it, with everything let go, and no frame
        // after shows it again.
        perf::toggle();
        assert!(!shows(Place::Corner) && state().is_none() && !perf::sampling());
        frames_for(60);
        assert!(!shows(Place::Corner) && !perf::sampling(), "a frame after it was hidden showed it again");
        // And round again: the fifth press is the first.
        perf::toggle();
        frames_for(60);
        assert_eq!(in_corner().columns, COLUMNS);
        perf::toggle();
        perf::toggle();
        perf::toggle();
        assert!(!shows(Place::Corner) && state().is_none() && !perf::sampling());
        // With the classic panel on F9 (LARP_PERF_CLASSIC=1): the dashboard
        // at the right where the environment shows it (no key does), the
        // panel beside it, and no key named in its title.
        perf::set_classic(true);
        perf::toggle_dashboard();
        frames_for(1300);
        assert!(shows(Place::Right) && !shows(Place::Corner) && perf::sampling());
        let (_, panel) = SLOTS[Place::Right as usize].panel.lock().unwrap().clone().expect("a dashboard");
        assert!(panel.rows[0].spans.iter().all(|s| !s.text.contains("F9") && !s.text.contains("F11")));
        check_fits(&panel);
        let value = |label: &str| {
            let row = panel.rows.iter().find(|r| r.spans.first().is_some_and(|s| s.text == label));
            row.unwrap_or_else(|| panic!("no row {label}")).spans[1].text.clone()
        };
        // The frames counted: a rate, and the time of a frame.
        let head = panel.rows.iter().find(|r| r.band == Band::Head).expect("the rate's row");
        let fps: f32 = head.spans[0].text.parse().expect("a rate");
        assert!((20.0..=260.0).contains(&fps), "{fps} fps from frames 4 ms apart and the system's timer");
        assert!(value("frame pacing").ends_with(" ms change per frame"));
        // This process's memory, and the PC's: real, so not nothing (a
        // test's own memory is too little to show in GB with a decimal).
        let [commit, working_set, faults] = crate::host::memory_counters();
        assert!(commit > 1 << 20 && working_set > 1 << 20 && faults > 0, "{commit} {working_set} {faults}");
        let ram = value("game's memory");
        assert!(ram.ends_with(" committed") && ram.split(' ').next().unwrap().parse::<f32>().is_ok(), "{ram}");
        assert!(value("free RAM on the PC").trim_end_matches(" GB").parse::<f32>().unwrap() > 0.0);
        // What is not there says so, and makes nothing up.
        assert_eq!(value("VRAM"), "-");
        assert_eq!(value("streaming memory"), "-");
        assert_eq!(value("compiled from cache"), "-");
        assert_eq!(value("added / freed"), "-");
        assert_eq!(value("frame generation"), "off");
        // (Long frames are not asked about: this test's frames are as
        // even as the system's timer under whatever else runs.)
        // The panel beside it: both show from the one sampler.
        perf::toggle();
        frames_for(400);
        assert!(shows(Place::Corner) && shows(Place::Right));
        // The dashboard hidden: its place is empty and its state let go,
        // the sampler lives on for the panel.
        perf::toggle_dashboard();
        assert!(!shows(Place::Right) && state().is_none() && perf::sampling());
        frames_for(300);
        assert!(!shows(Place::Right) && state().is_none(), "a frame after it was hidden showed it again");
        // The panel to its compact form, then hidden: the sampler is let go.
        perf::toggle();
        assert!(perf::sampling());
        perf::toggle();
        assert!(!shows(Place::Corner) && !perf::sampling());
        frames_for(50);
        assert!(!perf::sampling() && !shows(Place::Right) && !shows(Place::Corner));
        perf::set_classic(false);
    }

    /// A long frame among steady ones is noted, with a cause.
    #[test]
    fn a_long_frame_is_noted_once() {
        let mut held = Some(new_state());
        let s = held.as_mut().unwrap();
        s.usual = 16.0;
        s.marks = Some(Marks::default());
        // What `frame` does with a state of its own would touch the one
        // the game's path keeps; the rule and the note are these.
        let now = Instant::now();
        for ms in [16.0f32, 17.0, 41.0, 16.5, 23.9] {
            if long_frame(ms, s.usual) {
                s.long.push_back(Long { at: now, ms, cause: cause(ms - s.usual, &Moved::default()) });
            }
        }
        assert_eq!(s.long.len(), 1);
        assert_eq!((s.long[0].ms, s.long[0].cause), (41.0, Cause::Unseen));
    }

    /// Draws the made-up dashboard for a look at it, and says what the
    /// drawing took: `LARP_TEST_DASH_PNG=<file>` (ignored otherwise; run
    /// in a release build for a time that means something).
    #[test]
    #[ignore = "writes a picture to LARP_TEST_DASH_PNG"]
    fn the_made_up_dashboard_drawn() {
        let Some(to) = std::env::var_os("LARP_TEST_DASH_PNG") else {
            panic!("give LARP_TEST_DASH_PNG");
        };
        let scale: f32 = std::env::var("LARP_TEST_DASH_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(0.75);
        let which = std::env::var("LARP_TEST_DASH_FIGURES").unwrap_or_default();
        let figures = match which.as_str() {
            "empty" => empty(),
            "most" => at_most(),
            _ => made_up(),
        };
        // `LARP_TEST_DASH_SMALL=1`: the small view.
        let small_view = std::env::var_os("LARP_TEST_DASH_SMALL").is_some();
        // `LARP_TEST_DASH_RENDER=1`: the rendering view, with nothing
        // from the host's meter (`=2`: with made-up counts).
        let rendering = std::env::var("LARP_TEST_DASH_RENDER").ok();
        let make = |f: &Figures| match (&rendering, small_view) {
            (Some(with), _) => render::panel(f, &if with == "2" { render::tests::measured() } else { render::Rendering::default() }),
            (None, true) => small(f),
            (None, false) => super::panel(f),
        };
        let began = Instant::now();
        let mut panel = make(&figures);
        let built = began.elapsed();
        // `LARP_TEST_DASH_MENU=1`: drawn as the settings menu is, with its line around it.
        let look = if std::env::var_os("LARP_TEST_DASH_MENU").is_some() {
            super::super::Look::menu(scale.round().max(1.0) as u32)
        } else {
            super::super::Look::corner(scale)
        };
        let began = Instant::now();
        let mut picture = super::super::raster(&panel, look);
        let drawn = began.elapsed();
        // Each kind of row again, for a time over many.
        let began = Instant::now();
        for _ in 0..50 {
            panel = make(&figures);
            picture = super::super::raster(&panel, look);
        }
        let each = began.elapsed() / 50;
        println!(
            "{} rows, {} x {} pixels at scale {scale}; the panel made in {built:?}, drawn in {drawn:?}; made and drawn, mean of 50: {each:?}",
            panel.rows.len(),
            picture.width,
            picture.height
        );
        // `LARP_TEST_DASH_GLASS=<0 to 255>`: the see-through picture at that
        // opacity, laid over a made-up backdrop (bright, middling and dark
        // bands: not a frame of the game) with room around it.
        if let Some(share) = std::env::var("LARP_TEST_DASH_GLASS").ok().and_then(|v| v.parse::<u8>().ok()) {
            let seen = super::super::raster_at(&panel, look, share);
            let (room, glass) = (40u32, seen.glass.as_ref());
            let (width, height) = (seen.width + 2 * room, seen.height + 2 * room);
            let mut pixels = Vec::with_capacity((width * height) as usize);
            for y in 0..height {
                for x in 0..width {
                    let band = y * 3 / height;
                    let under: [u8; 3] = match band {
                        0 => {
                            let t = (y * 3 * 255 / height) as u16;
                            [(150 + t * 105 / 255) as u8, (190 + t * 65 / 255) as u8, (235 + t * 20 / 255) as u8]
                        }
                        1 => {
                            if (x / 36 + y / 36) % 2 == 0 { [96, 108, 100] } else { [150, 128, 96] }
                        }
                        _ => {
                            if (x % 90 < 10) && (y % 70 < 10) { [250, 236, 180] } else { [18, 22, 28] }
                        }
                    };
                    let inside = (room..room + seen.width).contains(&x) && (room..room + seen.height).contains(&y);
                    pixels.push(match (inside, glass) {
                        (true, Some(glass)) => {
                            let t = glass[((y - room) * seen.width + x - room) as usize];
                            std::array::from_fn(|n| (u16::from(t[n]) + u16::from(under[n]) * (255 - u16::from(t[3])) / 255).min(255) as u8)
                        }
                        (true, None) => seen.pixels[((y - room) * seen.width + x - room) as usize],
                        (false, _) => under,
                    });
                }
            }
            picture = super::super::Picture { width, height, pixels, glass: None };
        }
        // `LARP_TEST_DASH_ZOOM=x,y,width,height,times`: that part of the picture, each pixel `times` wide and tall.
        if let Some(zoom) = std::env::var("LARP_TEST_DASH_ZOOM").ok() {
            let v: Vec<u32> = zoom.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            if let [x0, y0, w, h, times] = v[..] {
                let (w, h) = (w.min(picture.width - x0), h.min(picture.height - y0));
                let mut pixels = Vec::with_capacity((w * h * times * times) as usize);
                for y in 0..h * times {
                    for x in 0..w * times {
                        pixels.push(picture.pixels[((y0 + y / times) * picture.width + x0 + x / times) as usize]);
                    }
                }
                picture = super::super::Picture { width: w * times, height: h * times, pixels, glass: None };
            }
        }
        std::fs::write(to, png(&picture)).expect("the picture written");
    }

    /// A PNG of `picture`, its data stored without compression.
    fn png(picture: &super::super::Picture) -> Vec<u8> {
        fn crc(bytes: &[u8]) -> u32 {
            let mut c = u32::MAX;
            for &b in bytes {
                c ^= u32::from(b);
                for _ in 0..8 {
                    c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
                }
            }
            !c
        }
        fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let from = out.len();
            out.extend(kind);
            out.extend(data);
            let sum = crc(&out[from..]);
            out.extend(sum.to_be_bytes());
        }
        let mut raw = Vec::with_capacity((picture.width as usize * 3 + 1) * picture.height as usize);
        for row in picture.pixels.chunks(picture.width as usize) {
            raw.push(0);
            raw.extend(row.iter().flatten());
        }
        let mut data = vec![0x78, 0x01];
        let mut blocks = raw.chunks(u16::MAX as usize).peekable();
        while let Some(block) = blocks.next() {
            data.push(u8::from(blocks.peek().is_none()));
            data.extend((block.len() as u16).to_le_bytes());
            data.extend((!(block.len() as u16)).to_le_bytes());
            data.extend(block);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &raw {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        data.extend((b << 16 | a).to_be_bytes());
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut header = Vec::new();
        header.extend(picture.width.to_be_bytes());
        header.extend(picture.height.to_be_bytes());
        header.extend([8, 2, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &header);
        chunk(&mut out, b"IDAT", &data);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    #[test]
    fn the_panel_fits_a_1080_line_output() {
        // At the scale a 1080-line window at 96 DPI draws it at, and, drawn
        // smaller, in a 720-line one; in the tallest case.
        let panel = panel(&at_most());
        let look = super::super::right_look(&panel, 0.75, 16, 1920, 1080).expect("fits 1080 lines");
        assert_eq!(look.scale, 0.75);
        let small = super::super::right_look(&panel, 0.75, 16, 1280, 720).expect("fits 720 lines, smaller");
        assert!(small.scale < 0.75 && small.scale >= 0.5, "{small:?}");
        assert_eq!(super::super::right_look(&panel, 0.75, 16, 320, 200), None);
    }
}
