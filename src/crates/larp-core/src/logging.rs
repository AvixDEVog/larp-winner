// Modified build, 2026-12-05 and later (COPYRIGHT-WINNER.txt). SPDX-License-Identifier: GPL-3.0-or-later
//! One tracing setup for every binary.
//!
//! Filter with `LARP_LOG` (falls back to `RUST_LOG`), e.g.
//! `LARP_LOG=larp_loader=trace,info`. A plain release build logs info
//! and above whatever the filter asks for; a build with the `diagnostics`
//! feature can log every level and by default logs the layer's own debug
//! lines too.
//!
//! # Levels
//!
//! - `error`: something failed and has consequences the layer cannot
//!   cover (the device is removed, a call with no fallback fails).
//! - `warn`: something went wrong or is not supported and the layer fell
//!   back in a way that may show (a feature refused, a file missing, a view
//!   left null). Once per kind, with a count if it repeats; never for an
//!   expected event.
//! - `info`, what a release build shows: what is running (build, console,
//!   title, device, the settings and switches in effect, the upscaler),
//!   milestones (the world is running, the title exited), and the periodic
//!   frame line with the presents' timing. A few dozen lines at the start,
//!   then a few lines each report.
//! - `debug`, what a diagnostics build shows: the periodic reports of
//!   counters, once-per-kind notes, the debugging switches' states, and
//!   events that come at most a few hundred times a run.
//! - `trace`: one line per object, call or frame beyond that; shown only
//!   when `LARP_LOG` asks for it.
//!
//! # Form
//!
//! - A message starts with its subject and a colon (`copy queue: ...`,
//!   `pipelines: ...`): the thing it is about, in plain words, not the
//!   module, which the target already names.
//! - Then what happened, in plain words. A report says what it counts and
//!   over what (`per frame`, `since the last line`).
//! - Every number has a label and a unit (`sent 12.3 MB/frame`,
//!   `waited 0.4 ms`); identifiers are fields (`hash=...`).
//! - No history and no commentary: no "as before", run names, or why the
//!   code is as it is. That is for comments.
//! - A count that shows a wrong premise when it is not 0 says `expected 0`.
//! - A long report continues on lines indented two spaces; no line much
//!   past 200 characters.

use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// The most verbose level this build can log.
const CAP: LevelFilter = LevelFilter::TRACE;

/// The filter without `LARP_LOG`: info, and in a diagnostics build the
/// debug lines of the layer's own crates (every target starting `larp`).
const DEFAULT: &str = "info,larp=debug";

/// LARP Winner: events of the warn and the error level since the start,
/// whatever the filter then shows of them: the rendering view's count of
/// what went wrong (`larp_gpu::overlay`).
static SAID: [std::sync::atomic::AtomicU64; 2] = [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// [`SAID`] now: warnings, errors.
pub fn counts() -> [u64; 2] {
    [0, 1].map(|i| SAID[i].load(std::sync::atomic::Ordering::Relaxed))
}

/// Counts into [`SAID`]. It is asked only about warnings and errors (its
/// filter in [`init`]), so an info or debug line costs nothing here.
struct Counted;

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Counted {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        let which = usize::from(*event.metadata().level() == tracing::Level::ERROR);
        SAID[which].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

pub fn init() {
    let filter = std::env::var("LARP_LOG")
        .or_else(|_| std::env::var("RUST_LOG"))
        .ok()
        .and_then(|v| EnvFilter::try_new(v).ok())
        .unwrap_or_else(|| EnvFilter::new(DEFAULT));
    use tracing_subscriber::Layer as _;
    let _ = tracing_subscriber::registry()
        .with(CAP)
        .with(Counted.with_filter(LevelFilter::WARN))
        .with(filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_target(true)
                .with_thread_names(true)
                .with_ansi(false)
                .with_writer(std::io::stderr),
        )
        .try_init();
}
