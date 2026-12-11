//! The performance panel, in the output's top left corner
//! ([`super::show_in_corner`]): the title's frame rate and frame time over
//! the last second (with the rate frame generation presents at, while it
//! runs, in brackets after the title's) and a graph of the last frames'
//! times, the same pair
//! for the slowest hundredth and thousandth of the last minute's frames and
//! for its longest frame, how busy the card is and what a frame copies, the
//! process's and the card's memory (the card's as use / the limit of the
//! kept textures / budget), what of the card's memory each of the layer's
//! pools holds (`crate::hostmem`), and the host pipelines made and being
//! made. Toggled with F9 (`larp_hle`'s
//! gameinput), shown from the start with `LARP_PERF_OVERLAY=1`. The
//! settings menu, in the middle, shows beside it.
//!
//! Hidden, a present reads one atomic here. Shown, each of the title's
//! frames at the host's present notes its time ([`frame`]), and four times a
//! second the panel is made anew from counts kept elsewhere: atomics, the
//! frame line's per-second figures ([`second`]) and the system's memory
//! queries; no lock of the submission path is taken.
//!
//! LARP Winner: F9 is the performance dashboard's ([`super::dash`]), in
//! this panel's corner: whole, then its small view, then hidden. No other
//! key is taken for it (F11 was its key for a day, and is the title's
//! again). This panel is the classic one and is as it was with
//! `LARP_PERF_CLASSIC=1` ([`classic`]): F9 steps it, and the dashboard
//! shows beside it, in the top right corner, only with `LARP_DASHBOARD=1`,
//! from the start to the end of the run. The sampler is shared by the two:
//! it runs while either shows, and is let go when both are hidden.

use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

/// LARP Winner: whether F9 is the classic panel's (`LARP_PERF_CLASSIC=1`):
/// 0 no, 1 yes, [`CLASSIC_UNREAD`] until the environment was read.
static CLASSIC: AtomicU8 = AtomicU8::new(CLASSIC_UNREAD);
const CLASSIC_UNREAD: u8 = 2;

/// Whether the environment has the switch `name` on.
fn switched_on(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| !matches!(v.trim(), "" | "0"))
}

/// [`CLASSIC`], read from the environment the first time.
pub(super) fn classic() -> bool {
    match CLASSIC.load(Ordering::Acquire) {
        CLASSIC_UNREAD => {
            let on = switched_on("LARP_PERF_CLASSIC");
            let _ = CLASSIC.compare_exchange(CLASSIC_UNREAD, u8::from(on), Ordering::AcqRel, Ordering::Acquire);
            CLASSIC.load(Ordering::Acquire) == 1
        }
        on => on == 1,
    }
}

/// The tests' [`CLASSIC`], whatever the environment has.
#[cfg(test)]
pub(super) fn set_classic(on: bool) {
    CLASSIC.store(u8::from(on), Ordering::Release);
}

/// Toggles of the panel so far, odd while it shows; [`UNREAD`] until the
/// environment was read.
static TOGGLES: AtomicU32 = AtomicU32::new(UNREAD);
const UNREAD: u32 = u32::MAX;

/// [`TOGGLES`], read from the environment the first time.
fn toggles() -> u32 {
    let t = TOGGLES.load(Ordering::Acquire);
    if t != UNREAD {
        return t;
    }
    // LARP Winner: the switch is the dashboard's unless this panel is F9's.
    let on = classic() && switched_on("LARP_PERF_OVERLAY");
    let _ = TOGGLES.compare_exchange(UNREAD, u32::from(on), Ordering::AcqRel, Ordering::Acquire);
    TOGGLES.load(Ordering::Acquire)
}

/// [`TOGGLES`] modulo this says what shows: 0 nothing, 1 the whole panel,
/// 2 the compact one.
const STATES: u32 = 3;
const HIDDEN: u32 = 0;
const COMPACT: u32 = 2;

/// F9. LARP Winner: steps the dashboard: hidden, whole, its small view,
/// hidden. With [`classic`], steps the classic panel as before: hidden, whole,
/// compact, hidden.
pub fn toggle() {
    toggles();
    dashboard();
    // Under the sampler's lock, so that a panel being made as it is hidden
    // is not shown after.
    let mut sampler = sampler::lock();
    if !classic() {
        let next = match DASHBOARD.load(Ordering::Acquire) {
            DASH_HIDDEN => DASH_WHOLE,
            DASH_WHOLE => DASH_RENDER,
            DASH_RENDER => DASH_SMALL,
            _ => DASH_HIDDEN,
        };
        set_dashboard(&mut sampler, next);
        return;
    }
    if TOGGLES.fetch_add(1, Ordering::AcqRel).wrapping_add(1) % STATES == HIDDEN {
        super::hide_corner();
        // The sampler lives on for the dashboard; with neither shown it
        // is let go, and the next shown starts anew.
        if DASHBOARD.load(Ordering::Acquire) == DASH_HIDDEN {
            *sampler = None;
        }
    }
}

/// LARP Winner: what of the dashboard ([`super::dash`]) shows: nothing,
/// all of it, or its small view. All of it from the start with
/// `LARP_DASHBOARD=1`, and with `LARP_PERF_OVERLAY=1` where F9 is its key.
static DASHBOARD: AtomicU8 = AtomicU8::new(DASH_HIDDEN);
const DASH_HIDDEN: u8 = 0;
const DASH_WHOLE: u8 = 1;
const DASH_SMALL: u8 = 2;
/// The rendering view (`super::dash::render`): F9's step between all of
/// it and the small view.
const DASH_RENDER: u8 = 3;

/// [`DASHBOARD`], the environment read the first time.
fn dashboard() -> u8 {
    static READ: std::sync::Once = std::sync::Once::new();
    READ.call_once(|| {
        if switched_on("LARP_DASHBOARD") || (!classic() && switched_on("LARP_PERF_OVERLAY")) {
            DASHBOARD.store(DASH_WHOLE, Ordering::Release);
        }
    });
    DASHBOARD.load(Ordering::Acquire)
}

/// Sets [`DASHBOARD`] under the sampler's lock (as [`toggle`]): hidden, its
/// place is emptied and what it kept let go, and the sampler with it unless
/// the classic panel shows; shown otherwise than it was, it is made anew at the
/// next frame rather than at the next refresh, so that the key answers at
/// once.
fn set_dashboard(sampler: &mut Option<sampler::Sampler>, to: u8) {
    DASHBOARD.store(to, Ordering::Release);
    if to == DASH_HIDDEN {
        if classic() { super::hide_right() } else { super::hide_corner() }
        super::dash::hidden();
        if TOGGLES.load(Ordering::Acquire) % STATES == HIDDEN {
            *sampler = None;
        }
    } else if let Some(s) = sampler.as_mut() {
        s.soon();
    }
}

/// The tests' way to show the whole dashboard beside the classic panel, as
/// `LARP_DASHBOARD=1` does from the start, and to hide it: no key does.
#[cfg(test)]
pub(super) fn toggle_dashboard() {
    toggles();
    let to = if dashboard() == DASH_WHOLE { DASH_HIDDEN } else { DASH_WHOLE };
    // Under the sampler's lock, as [`toggle`].
    let mut sampler = sampler::lock();
    set_dashboard(&mut sampler, to);
}

/// Swap chain presents so far, on either path (the title's frames, and
/// frame generation's own with them).
static PRESENTS: AtomicU64 = AtomicU64::new(0);

/// A swap chain present was made.
pub(crate) fn presented() {
    PRESENTS.fetch_add(1, Ordering::Relaxed);
}

/// Frames shown by a present beyond the one it was given: those Streamline's
/// frame generation adds to it.
pub(crate) fn presented_more(n: u64) {
    PRESENTS.fetch_add(n, Ordering::Relaxed);
}

/// The frame line's figures of its last second, as f32 bits (NaN before
/// the first): the card's busy share in percent, and the megabytes of title
/// memory a frame copied.
static BUSY: AtomicU32 = AtomicU32::new(u32::MAX);
static COPIED: AtomicU32 = AtomicU32::new(u32::MAX);

/// The frame line's figures of the second just counted (`host`'s meter).
pub(crate) fn second(busy_percent: f64, copied_mb: f64) {
    BUSY.store((busy_percent as f32).to_bits(), Ordering::Relaxed);
    COPIED.store((copied_mb as f32).to_bits(), Ordering::Relaxed);
    super::dash::second();
}

/// [`second`]'s figures as they stand: the card's busy share in percent and
/// the megabytes a frame copied; NaN before the first.
pub(super) fn last_second() -> [f32; 2] {
    [&BUSY, &COPIED].map(|v| f32::from_bits(v.load(Ordering::Relaxed)))
}

pub(crate) use sampler::frame;
pub(super) use sampler::{lows, rate, rate_and_time};

/// Whether the sampler lives (the tests of the two panels' sharing of it).
#[cfg(test)]
pub(super) fn sampling() -> bool {
    sampler::lock().is_some()
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::{lows, rate};

    /// The lows as the panel worked them out before they were shared: all
    /// of the minute sorted.
    fn lows_by_sorting(minute: &VecDeque<f32>) -> Option<[f32; 3]> {
        let mut slowest: Vec<f32> = minute.iter().copied().collect();
        slowest.sort_by(|a, b| b.total_cmp(a));
        let low = |share: f32| {
            let k = ((slowest.len() as f32 * share).ceil() as usize).max(1);
            slowest[..k].iter().sum::<f32>() / k as f32
        };
        (slowest.len() >= 100).then(|| [low(0.01), low(0.001), slowest[0]])
    }

    #[test]
    fn the_lows_are_what_sorting_the_minute_gives() {
        // Frame times of many lengths of minute, with long frames among
        // them, from a fixed sequence.
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for len in [0usize, 1, 99, 100, 101, 199, 200, 1000, 1001, 3600, 7201, 14_400] {
            let minute: VecDeque<f32> = (0..len)
                .map(|_| {
                    let r = next();
                    let ms = 8.0 + (r % 1000) as f32 / 100.0;
                    if r % 97 == 0 { ms * 4.0 } else { ms }
                })
                .collect();
            assert_eq!(lows(&minute), lows_by_sorting(&minute), "{len} frames");
        }
        // All alike, and one long frame among many.
        let alike: VecDeque<f32> = std::iter::repeat_n(16.0, 500).collect();
        assert_eq!(lows(&alike), Some([16.0, 16.0, 16.0]));
        let mut one: VecDeque<f32> = std::iter::repeat_n(10.0, 999).collect();
        one.push_back(90.0);
        assert_eq!(lows(&one), Some([18.0, 90.0, 90.0]));
    }

    #[test]
    fn the_rate_is_of_the_last_second() {
        assert_eq!(rate(&VecDeque::new()), (0, 0.0));
        // 100 frames of 20 ms: the last 50 make the second.
        let times: VecDeque<f32> = std::iter::repeat_n(20.0, 100).collect();
        assert_eq!(rate(&times), (50, 1000.0));
        // Fewer than a second's: all of them.
        let few: VecDeque<f32> = std::iter::repeat_n(20.0, 10).collect();
        assert_eq!(rate(&few), (10, 200.0));
        // One frame longer than a second is the second.
        let mut long = few.clone();
        long.push_back(1500.0);
        assert_eq!(rate(&long), (1, 1500.0));
    }
}

mod sampler {
    use std::collections::VecDeque;
    use std::sync::{Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    use super::super::{Band, Panel, Row, Span, Tone};
    use crate::hostmem::{Place, Pool};
    use super::{BUSY, COMPACT, COPIED, DASHBOARD, DASH_HIDDEN, DASH_RENDER, DASH_SMALL, HIDDEN, Ordering, PRESENTS, STATES, TOGGLES, dashboard, toggles};

    /// The panel's width in characters. The graph has a bar for each three
    /// pixels of it before scaling ([`GRAPH`] frames).
    const COLUMNS: u16 = 30;
    const GRAPH: usize = COLUMNS as usize * 4;
    /// The frames' times kept: those of the wider of the two graphs.
    const KEPT: usize = if GRAPH > super::super::dash::GRAPH { GRAPH } else { super::super::dash::GRAPH };
    /// How often the panel is made anew.
    const REFRESH: Duration = Duration::from_millis(250);
    /// The frames the rate and the time are of: the last second's.
    const RATE_OVER_MS: f32 = 1000.0;
    /// The frames the lows and the longest frame are of: the last minute's.
    const LOWS_OVER_MS: f32 = 60_000.0;
    /// The lows have a figure from this many frames on.
    const LOWS_LEAST: usize = 100;
    /// The samples of the presents' count the presented rate is over (the
    /// last second's, at [`REFRESH`]).
    const PRESENT_SAMPLES: usize = 5;

    /// What the panel is made from, kept while it shows.
    pub(super) struct Sampler {
        /// The [`TOGGLES`] at its last frame (which panel it makes).
        toggles: u32,
        last: Instant,
        /// The last frames' times, milliseconds, oldest first: as many as
        /// the wider graph has bars (the dashboard's; the panel's graph is
        /// of the last [`GRAPH`] of them).
        times: VecDeque<f32>,
        /// The times of the last [`LOWS_OVER_MS`] of frames, oldest first,
        /// and their sum.
        minute: VecDeque<f32>,
        minute_ms: f32,
        refreshed: Option<Instant>,
        /// The presents' count at the last refreshes, oldest first.
        presents: VecDeque<(Instant, u64)>,
        /// LARP Winner: the next frame refreshes, whenever the last did.
        soon: bool,
    }

    impl Sampler {
        /// The next frame makes what shows anew.
        pub(super) fn soon(&mut self) {
            self.soon = true;
        }
    }

    static SAMPLER: Mutex<Option<Sampler>> = Mutex::new(None);

    pub(super) fn lock() -> MutexGuard<'static, Option<Sampler>> {
        SAMPLER.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// One of the title's frames reached the host's present (on either
    /// path).
    pub(crate) fn frame() {
        // Both read here, so that each has read the environment.
        let (panel, dash) = (toggles() % STATES != HIDDEN, dashboard());
        if !panel && dash == DASH_HIDDEN {
            return;
        }
        let mut held = lock();
        // Again under the lock, which a toggle holds as it hides.
        let t = TOGGLES.load(Ordering::Acquire);
        let (panel, dash) = (t % STATES != HIDDEN, DASHBOARD.load(Ordering::Acquire));
        if !panel && dash == DASH_HIDDEN {
            return;
        }
        let now = Instant::now();
        // The sampler lives while either shows (a toggle that hides the
        // last lets it go), so one made here starts anew.
        let s = held.get_or_insert_with(|| Sampler {
            toggles: t,
            last: now,
            times: VecDeque::with_capacity(KEPT + 1),
            minute: VecDeque::new(),
            minute_ms: 0.0,
            refreshed: None,
            presents: VecDeque::with_capacity(PRESENT_SAMPLES + 1),
            soon: false,
        });
        s.toggles = t;
        let mut frame_ms = None;
        if s.refreshed.is_some() {
            let ms = now.duration_since(s.last).as_secs_f32() * 1000.0;
            s.times.push_back(ms);
            if s.times.len() > KEPT {
                s.times.pop_front();
            }
            s.minute.push_back(ms);
            s.minute_ms += ms;
            while s.minute.len() > 1 && s.minute_ms - s.minute[0] >= LOWS_OVER_MS {
                s.minute_ms -= s.minute.pop_front().unwrap_or(0.0);
            }
            frame_ms = Some(ms);
        }
        s.last = now;
        if dash != DASH_HIDDEN {
            super::super::dash::frame(now, frame_ms);
        }
        let soon = std::mem::take(&mut s.soon);
        if !soon && s.refreshed.is_some_and(|at| now.duration_since(at) < REFRESH) {
            return;
        }
        s.refreshed = Some(now);
        s.presents.push_back((now, PRESENTS.load(Ordering::Relaxed)));
        if s.presents.len() > PRESENT_SAMPLES {
            s.presents.pop_front();
        }
        if panel {
            super::super::show_in_corner(s.panel());
        }
        if dash != DASH_HIDDEN {
            let view = match dash {
                DASH_SMALL => super::super::dash::View::Small,
                DASH_RENDER => super::super::dash::View::Rendering,
                _ => super::super::dash::View::Whole,
            };
            super::super::dash::refresh(now, &s.times, &s.minute, s.shown(), view, soon);
        }
    }

    /// The frames of the last second of `times` (oldest first): how many,
    /// and the sum of their times in milliseconds.
    pub(in crate::overlay) fn rate(times: &VecDeque<f32>) -> (u32, f32) {
        let (mut n, mut sum) = (0u32, 0.0f32);
        for &ms in times.iter().rev() {
            if sum >= RATE_OVER_MS {
                break;
            }
            (n, sum) = (n + 1, sum + ms);
        }
        (n, sum)
    }

    /// Of a minute's frames' times: the slowest hundredth and the slowest
    /// thousandth of them, each as the mean of those frames' times (at
    /// least one frame), and the longest; none under [`LOWS_LEAST`] frames.
    /// The slowest hundredth is parted from the rest and only it sorted:
    /// both panels ask this of thousands of frames at each refresh.
    pub(in crate::overlay) fn lows(minute: &VecDeque<f32>) -> Option<[f32; 3]> {
        if minute.len() < LOWS_LEAST {
            return None;
        }
        let mut times: Vec<f32> = minute.iter().copied().collect();
        let count = |share: f32| ((times.len() as f32 * share).ceil() as usize).clamp(1, times.len());
        let (hundredth, thousandth) = (count(0.01), count(0.001));
        if hundredth < times.len() {
            times.select_nth_unstable_by(hundredth, |a, b| b.total_cmp(a));
        }
        let slowest = &mut times[..hundredth];
        slowest.sort_unstable_by(|a, b| b.total_cmp(a));
        let mean = |k: usize| slowest[..k].iter().sum::<f32>() / k as f32;
        Some([mean(hundredth), mean(thousandth), slowest[0]])
    }

    fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
        Span {
            column,
            text: text.into(),
            tone,
        }
    }

    /// A span that ends at the panel's right edge.
    fn right(text: impl Into<String>, tone: Tone) -> Span {
        let text = text.into();
        span(COLUMNS.saturating_sub(text.chars().count() as u16), text, tone)
    }

    /// A row of a label at the left and its value at the right.
    fn line(label: &str, value: impl Into<String>, tone: Tone) -> Row {
        Row {
            band: Band::Plain,
            spans: vec![span(0, label, Tone::Dim), right(value, tone)],
        }
    }

    /// A frame time as the rate it makes and itself, in the columns every
    /// such row shares: "<rate> fps  <time> ms", the time with a decimal
    /// under 100 ms.
    pub(in crate::overlay) fn rate_and_time(ms: f32) -> String {
        let time = if ms < 99.95 { format!("{ms:.1}") } else { format!("{ms:.0}") };
        format!("{:>3.0} fps {time:>6} ms", 1000.0 / ms.max(0.001))
    }

    fn gb(bytes: u64) -> f64 {
        bytes as f64 / f64::from(1u32 << 30)
    }

    /// A size as the pools' rows give it: GB with a decimal from 1 GB on,
    /// else MB.
    fn size(bytes: u64) -> String {
        if bytes >= 1 << 30 { format!("{:.1} GB", gb(bytes)) } else { format!("{} MB", bytes >> 20) }
    }

    /// A pool's colour, distinct from the others' on the panel's dark
    /// ground.
    fn colour(pool: Pool) -> [u8; 3] {
        match pool {
            Pool::Streamed => [86, 156, 255],
            Pool::Textures => [255, 146, 72],
            Pool::Copies => [96, 206, 124],
            Pool::FedHeap => [236, 206, 76],
            Pool::Geometry => [184, 124, 255],
            Pool::RayTracing => [255, 98, 124],
            Pool::Bind => [80, 214, 214],
            Pool::FrameGen => [244, 124, 206],
            Pool::Sharpen => [140, 232, 176],
            Pool::Upload => [168, 196, 92],
            Pool::ReadBack => [204, 164, 126],
            Pool::Diagnostics => [164, 164, 196],
            Pool::AliasPool => [226, 232, 120],
        }
    }

    /// The rate frame generation presents at, in the head.
    const GENERATED: [u8; 3] = [132, 204, 148];

    /// The free space of the layer's heaps, what is under [`ROW_LEAST`]
    /// together, and the card's memory no pool names.
    const FREE: [u8; 3] = [112, 132, 162];
    const OTHER: [u8; 3] = [136, 140, 150];
    const UNNAMED: [u8; 3] = [84, 92, 110];

    /// A pool with less than this on the card has no row of its own.
    const ROW_LEAST: u64 = 64 << 20;

    /// The card's memory by the layer's pools, under the `VRAM` row: a bar
    /// of the pools and the free space of the layer's heaps stacked,
    /// largest first, and the memory no pool names after them, on a scale
    /// whose whole width is the larger of `budget` and `used` (or of what
    /// the pools hold), with a mark at the budget; then, largest first, a
    /// row for each of these of [`ROW_LEAST`] or more, its name in its
    /// colour and its size, with a bar of its share of the same scale
    /// under it; the smaller ones, whatever they are, in one row.
    fn memory(rows: &mut Vec<Row>, budget: u64, used: u64) {
        let a = crate::hostmem::now();
        let mut parts: Vec<(&str, u64, [u8; 3])> =
            a.largest(Place::Card).into_iter().map(|(p, bytes)| (p.name(), bytes, colour(p))).collect();
        if a.free[Place::Card as usize] > 0 {
            parts.push(("heaps' free space", a.free[Place::Card as usize], FREE));
        }
        parts.sort_by_key(|&(_, bytes, _)| std::cmp::Reverse(bytes));
        let named = a.total(Place::Card);
        let unnamed = used.saturating_sub(named);
        let scale = budget.max(used).max(named).max(1);
        let share = |bytes: u64| (u128::from(bytes) * u128::from(u16::MAX) / u128::from(scale)) as u16;
        let meter = |parts: Vec<(u16, [u8; 3])>, mark: Option<u16>, thick: u8| Row {
            band: Band::Meter { parts, mark, thick },
            spans: Vec::new(),
        };
        let stacked = parts.iter().map(|&(_, bytes, c)| (share(bytes), c)).chain([(share(unnamed), UNNAMED)]).collect();
        rows.push(meter(stacked, Some(share(budget)), 4));
        if unnamed > 0 {
            let at = parts.iter().position(|p| p.1 < unnamed).unwrap_or(parts.len());
            parts.insert(at, ("named by no pool", unnamed, UNNAMED));
        }
        let small: u64 = parts.iter().filter(|p| p.1 < ROW_LEAST).map(|p| p.1).sum();
        parts.retain(|p| p.1 >= ROW_LEAST);
        if small > 0 {
            parts.push(("the smaller ones", small, OTHER));
        }
        for (name, bytes, c) in parts {
            // The remainder's name in the panel's dim tone: its colour is
            // dimmer, as its bar's place is.
            let tone = if c == UNNAMED { Tone::Dim } else { Tone::Rgb(c) };
            let spans = vec![span(0, name, tone), right(size(bytes), Tone::Text)];
            rows.push(Row { band: Band::Plain, spans });
            rows.push(meter(vec![(share(bytes), c)], None, 2));
        }
    }

    impl Sampler {
        /// The rate the swap chain was given frames at over the last
        /// second, while frame generation runs.
        fn shown(&self) -> Option<f64> {
            match (self.presents.front(), self.presents.back()) {
                (Some(&(t0, c0)), Some(&(t1, c1))) if crate::dlssfg::generated_each() > 0 && t1 > t0 => {
                    Some(c1.saturating_sub(c0) as f64 / t1.duration_since(t0).as_secs_f64())
                }
                _ => None,
            }
        }

        fn panel(&self) -> Panel {
            // The title's frames: the last second's rate, large, and its
            // frame time; after the rate, in brackets, what the swap chain
            // was given while frame generation runs.
            let each = crate::dlssfg::generated_each();
            let shown = self.shown();
            let (n, sum) = rate(&self.times);
            // Compact: the title's own rate, and the rate shown with frame
            // generation's frames.
            if self.toggles % STATES == COMPACT {
                let title = format!("LARP Winner {}", crate::overlay::RELEASE_VERSION);
                let columns = 12u16.max(title.chars().count() as u16);
                let row = |label: &str, value: String, tone: Tone| {
                    let at = columns.saturating_sub(value.chars().count() as u16);
                    Row { band: Band::Plain, spans: vec![span(0, label, Tone::Dim), span(at, value, tone)] }
                };
                let native = if n > 0 { format!("{:.0}", n as f32 * 1000.0 / sum) } else { "-".to_string() };
                let generated = match shown {
                    Some(shown) => format!("{shown:.0}"),
                    None if each > 0 => "-".to_string(),
                    None => "off".to_string(),
                };
                let name = Row { band: Band::Plain, spans: vec![span(0, title, Tone::Value)] };
                let rows = vec![name, row("FPS", native, Tone::Value), row("FG FPS", generated, Tone::Rgb(GENERATED))];
                return Panel { columns, rows };
            }
            // The graph's frames: the last of those kept.
            let recent = || self.times.iter().skip(self.times.len().saturating_sub(GRAPH)).copied();
            let longest = recent().fold(0.0f32, f32::max);
            let mut head = Vec::new();
            if n > 0 {
                let rate = format!("{:.0}", n as f32 * 1000.0 / sum);
                let mut after = rate.chars().count() as u16 * 2 + 1;
                head.push(span(0, rate, Tone::Heading));
                if let Some(shown) = shown {
                    let shown = format!("({shown:.0})");
                    let width = shown.chars().count() as u16;
                    head.push(span(after, shown, Tone::Rgb(GENERATED)));
                    after += width + 1;
                }
                head.push(span(after, "fps", Tone::Dim));
                head.push(right(format!("{:.1} ms", sum / n as f32), Tone::Value));
            } else {
                head.push(span(0, "-", Tone::Dim));
                head.push(span(3, "fps", Tone::Dim));
            }
            let mut rows = vec![Row { band: Band::Head, spans: head }];
            // The frames' times, a bar each, the top of the graph the
            // longest (at least 33.3 ms, a frame at 30 fps); one more than
            // half again as long as the median is a hitch.
            let mut sorted: Vec<f32> = recent().collect();
            sorted.sort_by(f32::total_cmp);
            let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
            let top = longest.max(1000.0 / 30.0);
            let bars = recent()
                .map(|ms| {
                    let tone = if ms > 1.5 * median { Tone::Fixed } else { Tone::Value };
                    ((ms / top * 255.0).clamp(0.0, 255.0) as u8, tone)
                })
                .collect();
            rows.push(Row {
                band: Band::Bars(bars),
                spans: Vec::new(),
            });
            // The last minute's frames: the slowest hundredth and the
            // slowest thousandth of them, each as the mean of those
            // frames' times (at least one frame), and the longest.
            if let Some([hundredth, thousandth, longest]) = lows(&self.minute) {
                rows.push(line("1% low", rate_and_time(hundredth), Tone::Value));
                rows.push(line("0.1% low", rate_and_time(thousandth), Tone::Value));
                rows.push(line("longest", rate_and_time(longest), Tone::Dim));
            } else {
                for label in ["1% low", "0.1% low", "longest"] {
                    rows.push(line(label, "-", Tone::Dim));
                }
            }
            // The card's last second, from the frame line.
            let [busy, copied] = [&BUSY, &COPIED].map(|v| f32::from_bits(v.load(Ordering::Relaxed)));
            if !busy.is_nan() {
                rows.push(line("GPU", format!("{busy:.0}%  {copied:.0} MB/frame"), Tone::Value));
            }
            // Memory: the process's committed private memory, labelled
            // Commit, not RAM: it counts pages committed whether in the PC's
            // physical memory or not, so it reads above the resident figure
            // (`crate::host::private_bytes`: one counter, no walk of the
            // working set on the present thread); the card's own memory in
            // use, the target the layer aims to stay under
            // (`crate::cardmem`) and the budget, then that memory by the
            // layer's pools ([`memory`]); and the PC's memory shared with
            // the card once it is used.
            rows.push(line("Commit", format!("{:.1} GB", gb(crate::host::private_bytes())), Tone::Value));
            // The device as it stands: the panel never creates it.
            if let Some(g) = crate::host::host_if_made().and_then(|h| h.video_memory_groups()) {
                let over = |group: [u64; 4]| if group[1] > group[0] { Tone::Fixed } else { Tone::Value };
                let target = crate::cardmem::figures().map_or(g[0][0], |f| f.target());
                rows.push(line("VRAM", format!("{:.1} / {:.1} / {:.1} GB", gb(g[0][1]), gb(target), gb(g[0][0])), over(g[0])));
                memory(&mut rows, g[0][0], g[0][1]);
                if g[1][1] >= 1 << 29 {
                    rows.push(line("shared", format!("{:.1} / {:.1} GB", gb(g[1][1]), gb(g[1][0])), over(g[1])));
                }
            }
            // Host pipelines made and loaded so far; and, while any is being
            // made, those being made now and those queued behind them (the
            // queue's count holds both).
            let [made, loaded, making, waiting] = crate::pipeline::host_counts();
            rows.push(line("pipelines", format!("{}", made + loaded), Tone::Value));
            if waiting > 0 {
                rows.push(line("compiling", format!("{making} now, {} queued", waiting.saturating_sub(making)), Tone::Fixed));
            }
            rows.push(line("LARP Winner", crate::overlay::RELEASE_VERSION, Tone::Dim));
            Panel { columns: COLUMNS, rows }
        }
    }
}
