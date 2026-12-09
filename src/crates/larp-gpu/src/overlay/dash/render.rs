//! LARP Winner: the dashboard's rendering view, the F9 step after the
//! performance view. What the layer did for a frame and what it could not
//! do: the work of a frame on both sides of the bus, what was not drawn
//! and why, the shaders missed in the caches, the card's memory, ray
//! tracing's structures, the histories reset, and what the log was told.
//!
//! Every figure is a count or a clock of the layer's own, read as it
//! stands: the host's meter hands over the second it just counted
//! ([`second`]), the rest are counters since the start, shown as they are
//! or as a rate between two refreshes. What has not been measured yet
//! shows "-"; nothing here is estimated. The rows are the same whatever
//! the figures, so the panel does not jump.
//!
//! It switches nothing: the settings that isolate a fault (the upscaler,
//! frame generation, ray tracing, the speckle filter, the title's own
//! anti-aliasing) are the F10 menu's, and the last row says so.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::{COLUMNS, Figures, OVER, gb, line, mb, section, span, thousands};
use crate::overlay::{Band, Panel, Row, Tone};

/// The second the host's meter just counted, per frame of the title's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Second {
    /// Draws and dispatches recorded.
    pub(crate) draws: f64,
    /// Milliseconds the submitting thread spent preparing submissions, and
    /// standing for the card.
    pub(crate) preparing_ms: f64,
    pub(crate) waiting_ms: f64,
    /// Title memory copied for the card: milliseconds and megabytes.
    pub(crate) sent: [f64; 2],
    /// The card's writes copied back: milliseconds and megabytes.
    pub(crate) back: [f64; 2],
    /// Draws and dispatches without a host pipeline, and indirect
    /// executions dropped.
    pub(crate) dropped: f64,
    pub(crate) indirect: f64,
}

static SECOND: Mutex<Option<Second>> = Mutex::new(None);

/// The host's meter, each second.
pub(crate) fn second(s: Second) {
    *SECOND.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
}

/// The log's count of warnings and errors, where the application gave one
/// ([`log_counts_from`]): this crate does not make the log.
static LOG: OnceLock<fn() -> [u64; 2]> = OnceLock::new();

/// Names what counts the log's warnings and errors.
pub(crate) fn log_counts_from(counts: fn() -> [u64; 2]) {
    let _ = LOG.set(counts);
}

/// The counters since the start that the view shows as they are or as a
/// rate.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Counts {
    /// Barriers the title recorded.
    barriers: u64,
    /// Streaming requests served, given back, refused.
    asks: [u64; 3],
    /// Ray tracing: bottom structures built, updated, top levels built,
    /// builds refused.
    rt: [u64; 4],
    /// The upscaler's evaluations and the history resets among them, and
    /// frame generation's resets.
    upscaled: [u64; 2],
    generated_resets: u64,
    /// Buffer views left reading nothing, pipelines the host refused,
    /// indirect executions dropped.
    null_views: u64,
    refused: u64,
    indirect: u64,
    log: Option<[u64; 2]>,
}

impl Counts {
    fn now() -> Counts {
        Counts {
            barriers: crate::list::barriers(),
            asks: crate::pager::asks(),
            rt: crate::rt::dash_counts(),
            upscaled: crate::dlss::evaluated_and_resets(),
            generated_resets: crate::dlssfg::resets(),
            null_views: crate::descriptor::host::null_views().iter().sum(),
            refused: u64::from(crate::pipeline::host::refused()),
            indirect: crate::draw::indirect_why().iter().sum(),
            log: LOG.get().map(|counts| counts()),
        }
    }
}

/// The counters at the last refreshes, oldest first: the rates are over
/// their span.
static KEPT: Mutex<VecDeque<(Instant, Counts)>> = Mutex::new(VecDeque::new());
const KEPT_MOST: usize = 5;

/// The view is hidden: its rates start anew when it shows again.
pub(super) fn hidden() {
    KEPT.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// What the view shows beside the dashboard's own figures.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Rendering {
    pub(super) second: Option<Second>,
    /// The counters as they stand, and those of the oldest refresh kept
    /// with the seconds since (none at the first refresh).
    pub(super) counts: Counts,
    pub(super) before: Option<(f32, Counts)>,
    /// Bytes of the PC's memory shared with the card in use.
    pub(super) shared: Option<u64>,
}

/// The view's figures at `now`; `shared` is the use of the PC's memory
/// shared with the card.
pub(super) fn gather(now: Instant, shared: Option<u64>) -> Rendering {
    let counts = Counts::now();
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let before = kept
        .front()
        .map(|&(at, c)| (now.saturating_duration_since(at).as_secs_f32(), c))
        .filter(|(seconds, _)| *seconds >= Duration::from_millis(200).as_secs_f32());
    kept.push_back((now, counts));
    if kept.len() > KEPT_MOST {
        kept.pop_front();
    }
    Rendering { second: *SECOND.lock().unwrap_or_else(|e| e.into_inner()), counts, before, shared }
}

fn none() -> (String, Tone) {
    ("-".to_string(), Tone::Dim)
}

/// A figure that is in order at zero: plain there, amber past it.
fn zero_is_well(n: f64) -> Tone {
    if n > 0.0 { Tone::Fixed } else { Tone::Text }
}

/// The rendering view of `f` and `r`.
pub(super) fn panel(f: &Figures, r: &Rendering) -> Panel {
    let mut title = vec![span(0, "LARP WINNER", Tone::Heading), span(12, "rendering", Tone::Dim)];
    if !crate::overlay::perf::classic() {
        let key = "F9: small view";
        title.push(span(COLUMNS - key.len() as u16, key, Tone::Dim));
    }
    let mut rows = vec![Row { band: Band::Plain, spans: title }];
    let fps = f.native.map(|(fps, _)| fps).filter(|fps| *fps > 0.0);
    // A counter's rise a frame of the title's, over the refreshes kept.
    let per_frame = |of: fn(&Counts) -> u64| -> Option<f64> {
        let (seconds, before) = r.before.as_ref()?;
        let rise = of(&r.counts).saturating_sub(of(before)) as f64;
        Some(rise / f64::from(*seconds) / f64::from(fps?))
    };
    let per_second = |of: fn(&Counts) -> u64| -> Option<f64> {
        let (seconds, before) = r.before.as_ref()?;
        Some(of(&r.counts).saturating_sub(of(before)) as f64 / f64::from(*seconds))
    };
    let c = &r.counts;

    // The frame's work on both sides.
    section(&mut rows, "FRAME WORK", "a frame, over the last second");
    let mut put = |label: &str, (text, tone): (String, Tone)| rows.push(line(label, text, tone));
    put("frame time", f.native.map_or_else(none, |(fps, ms)| (format!("{ms:.1} ms, {fps:.0} fps"), Tone::Text)));
    put(
        "GPU rendering time",
        match (f.busy, f.native) {
            (Some(busy), Some((_, ms))) => (format!("{:.1} ms, busy {busy:.0} %", ms * busy / 100.0), Tone::Text),
            _ => none(),
        },
    );
    put("CPU rendering time", r.second.map_or_else(none, |s| (format!("{:.1} ms preparing", s.preparing_ms), Tone::Text)));
    put("waiting for the GPU", r.second.map_or_else(none, |s| (format!("{:.1} ms", s.waiting_ms), Tone::Text)));
    put("draw calls", r.second.map_or_else(none, |s| (thousands(s.draws.round() as u64), Tone::Text)));
    put("resource barriers", per_frame(|c| c.barriers).map_or_else(none, |n| (thousands(n.round() as u64), Tone::Text)));
    put("sent to the GPU", r.second.map_or_else(none, |s| (format!("{:.1} MB in {:.1} ms", s.sent[1], s.sent[0]), Tone::Text)));
    put("read back from it", r.second.map_or_else(none, |s| (format!("{:.1} MB in {:.1} ms", s.back[1], s.back[0]), Tone::Text)));

    // What a frame asked for and did not get.
    section(&mut rows, "NOT DRAWN", "in order at 0");
    let mut put = |label: &str, (text, tone): (String, Tone)| rows.push(line(label, text, tone));
    put(
        "draws without a shader",
        r.second.map_or_else(none, |s| (format!("{:.2} a frame", s.dropped), zero_is_well(s.dropped))),
    );
    put(
        "indirect draws dropped",
        r.second.map_or_else(none, |s| {
            (format!("{:.2} a frame, {} in all", s.indirect, thousands(c.indirect)), zero_is_well(c.indirect as f64))
        }),
    );
    put("shaders the driver refused", (thousands(c.refused), zero_is_well(c.refused as f64)));
    put(
        "buffer views left empty",
        per_frame(|c| c.null_views).map_or_else(none, |n| (format!("{n:.1} a frame"), Tone::Text)),
    );
    put("draws left out while compiling", (thousands(f.pipelines.left_out), Tone::Text));

    // The caches' misses: each is a shader made while the game ran.
    section(&mut rows, "SHADERS", "since the start");
    let mut put = |label: &str, (text, tone): (String, Tone)| rows.push(line(label, text, tone));
    put("cache misses, translated", (thousands(f.translated.1), Tone::Text));
    put("cache misses, compiled", (thousands(f.pipelines.made), Tone::Text));
    put("draws that waited for one", (thousands(f.pipelines.draw_waits), zero_is_well(f.pipelines.draw_waits as f64)));
    put("compiling", (format!("{} now, {} queued", f.pipelines.making, f.pipelines.waiting), Tone::Text));

    section(&mut rows, "GPU MEMORY", "");
    let mut put = |label: &str, (text, tone): (String, Tone)| rows.push(line(label, text, tone));
    put(
        "VRAM",
        f.video.as_ref().map_or_else(none, |v| {
            let tone = if v.used > v.budget { Tone::Rgb(OVER) } else { Tone::Text };
            (format!("{:.1} of {:.1} GB allowed", gb(v.used), gb(v.budget)), tone)
        }),
    );
    put("in the PC's shared memory", r.shared.map_or_else(none, |bytes| (format!("{:.0} MB", mb(bytes)), Tone::Text)));
    put(
        "streaming requests",
        per_second(|c| c.asks[0]).map_or_else(none, |n| {
            (format!("{n:.0} a second, {} refused", thousands(c.asks[2])), Tone::Text)
        }),
    );

    // Ray tracing's structures; nothing built is said as such.
    section(&mut rows, "RAY TRACING", "a frame");
    let mut put = |label: &str, (text, tone): (String, Tone)| rows.push(line(label, text, tone));
    let traced = c.rt[..3].iter().any(|&n| n > 0);
    put(
        "structures built, updated",
        match (traced, per_frame(|c| c.rt[0]), per_frame(|c| c.rt[1])) {
            (true, Some(built), Some(updated)) => (format!("{built:.1}, {updated:.1}"), Tone::Text),
            _ => none(),
        },
    );
    put(
        "scenes built, builds refused",
        match (traced, per_frame(|c| c.rt[2])) {
            (true, Some(tops)) => (format!("{tops:.1}, {} refused", thousands(c.rt[3])), zero_is_well(c.rt[3] as f64)),
            _ => none(),
        },
    );

    section(&mut rows, "HISTORY AND LOG", "since the start");
    let mut put = |label: &str, (text, tone): (String, Tone)| rows.push(line(label, text, tone));
    put(
        "upscaler history resets",
        if c.upscaled[0] > 0 { (thousands(c.upscaled[1]), Tone::Text) } else { none() },
    );
    put("frame generation resets", (thousands(c.generated_resets), Tone::Text));
    put(
        "warnings, errors logged",
        c.log.map_or_else(none, |[warnings, errors]| {
            (format!("{}, {}", thousands(warnings), thousands(errors)), zero_is_well(errors as f64))
        }),
    );
    let longest = f.long.iter().map(|l| l.1).fold(0.0, f32::max);
    put(
        "frame spikes, last minute",
        if f.long.is_empty() {
            ("0".to_string(), Tone::Text)
        } else {
            (format!("{}, longest {longest:.0} ms", f.long.len()), Tone::Fixed)
        },
    );
    rows.push(Row { band: Band::Rule, spans: Vec::new() });
    rows.push(Row {
        band: Band::Plain,
        spans: vec![span(0, "F10 switches a feature off to isolate a fault", Tone::Dim)],
    });
    Panel { columns: COLUMNS, rows }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn texts(panel: &Panel) -> Vec<String> {
        panel
            .rows
            .iter()
            .map(|r| r.spans.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join("|"))
            .collect()
    }

    pub(in crate::overlay::dash) fn measured() -> Rendering {
        let before = Counts { barriers: 1_000, asks: [100, 90, 1], rt: [10, 100, 5, 0], null_views: 50, ..Counts::default() };
        let counts = Counts {
            barriers: 1_000 + 2 * 120 * 1_500,
            asks: [340, 300, 3],
            rt: [10 + 240, 100 + 2_400, 5 + 240, 2],
            upscaled: [9_000, 4],
            generated_resets: 2,
            null_views: 50 + 1_200,
            refused: 1,
            indirect: 3,
            log: Some([14, 1]),
        };
        Rendering {
            second: Some(Second {
                draws: 5_432.4,
                preparing_ms: 2.14,
                waiting_ms: 0.42,
                sent: [0.61, 3.38],
                back: [0.2, 0.11],
                dropped: 1.0,
                indirect: 0.004,
            }),
            counts,
            before: Some((2.0, before)),
            shared: Some(212 << 20),
        }
    }

    /// The rows are what was counted, a frame's share worked out from the
    /// rate the dashboard measured (120 frames a second here).
    #[test]
    fn the_rows_are_the_counters() {
        let mut f = super::super::tests::made_up();
        f.native = Some((120.0, 8.33));
        f.busy = Some(90.0);
        let rows = texts(&panel(&f, &measured()));
        let row = |label: &str| {
            rows.iter().find(|r| r.starts_with(label)).unwrap_or_else(|| panic!("no row {label}: {rows:#?}")).clone()
        };
        assert_eq!(row("frame time"), "frame time|8.3 ms, 120 fps");
        assert_eq!(row("GPU rendering time"), "GPU rendering time|7.5 ms, busy 90 %");
        assert_eq!(row("CPU rendering time"), "CPU rendering time|2.1 ms preparing");
        assert_eq!(row("waiting for the GPU"), "waiting for the GPU|0.4 ms");
        assert_eq!(row("draw calls"), "draw calls|5,432");
        assert_eq!(row("resource barriers"), "resource barriers|1,500");
        assert_eq!(row("sent to the GPU"), "sent to the GPU|3.4 MB in 0.6 ms");
        assert_eq!(row("draws without a shader"), "draws without a shader|1.00 a frame");
        assert_eq!(row("indirect draws dropped"), "indirect draws dropped|0.00 a frame, 3 in all");
        assert_eq!(row("shaders the driver refused"), "shaders the driver refused|1");
        assert_eq!(row("buffer views left empty"), "buffer views left empty|5.0 a frame");
        assert_eq!(row("in the PC's shared memory"), "in the PC's shared memory|212 MB");
        assert_eq!(row("streaming requests"), "streaming requests|120 a second, 3 refused");
        assert_eq!(row("structures built, updated"), "structures built, updated|1.0, 10.0");
        assert_eq!(row("scenes built, builds refused"), "scenes built, builds refused|1.0, 2 refused");
        assert_eq!(row("upscaler history resets"), "upscaler history resets|4");
        assert_eq!(row("frame generation resets"), "frame generation resets|2");
        assert_eq!(row("warnings, errors logged"), "warnings, errors logged|14, 1");
    }

    /// With nothing measured the view has the same rows, and each figure
    /// that needs a measurement says "-": nothing is made up.
    #[test]
    fn unmeasured_it_has_the_same_rows_and_says_so() {
        let f = super::super::tests::made_up();
        let full = panel(&f, &measured());
        let mut bare = super::super::tests::made_up();
        (bare.native, bare.busy, bare.video) = (None, None, None);
        let empty = panel(&bare, &Rendering::default());
        assert_eq!(full.rows.len(), empty.rows.len());
        let rows = texts(&empty);
        for label in [
            "frame time",
            "GPU rendering time",
            "CPU rendering time",
            "waiting for the GPU",
            "draw calls",
            "resource barriers",
            "sent to the GPU",
            "read back from it",
            "draws without a shader",
            "indirect draws dropped",
            "buffer views left empty",
            "VRAM",
            "in the PC's shared memory",
            "streaming requests",
            "structures built, updated",
            "scenes built, builds refused",
            "upscaler history resets",
            "warnings, errors logged",
        ] {
            assert!(rows.contains(&format!("{label}|-")), "{label}: {rows:#?}");
        }
        // Every row fits the panel.
        for panel in [&full, &empty] {
            for row in &panel.rows {
                for s in &row.spans {
                    assert!(usize::from(s.column) + s.text.chars().count() <= usize::from(COLUMNS), "{:?}", s.text);
                }
            }
        }
    }
}
