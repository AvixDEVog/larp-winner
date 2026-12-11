//! LARP Winner (10 Dec 2026): what limited the frame rate in the last
//! second, for the dashboard. From the meter's figures of each second
//! (`crate::host`): the frame's time, the card's busy share by the layer's
//! clock, and the title's frame interval (its frame-rate cap).
//!
//! Only a note: nothing acts on it. A rule that stepped the render size by
//! it was built and taken out the same day (PERFORMANCE.md): a change of
//! render size is the title's frame reset, which stood the game for a
//! second, left a shadow wrong for a moment, and bought 7 % at most.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// The card's busy share, percent, from which late frames are the card's.
const CARD_BOUND: f64 = 95.0;
/// A frame is late from this much over the cap's time.
const LATE: f64 = 1.04;

/// What limits the frame rate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Limit {
    /// Nothing measured yet.
    Unknown,
    /// Frames come at the cap.
    Cap,
    /// The card is what frames wait for.
    Card,
    /// The card had idle time while frames were late: the title's threads
    /// or the layer's.
    Processor,
}

impl Limit {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Limit::Unknown => "not measured",
            Limit::Cap => "frame cap",
            Limit::Card => "graphics card",
            Limit::Processor => "processor side",
        }
    }
}

/// What limits a second of frames of `ms` each with the card `busy` percent
/// busy, against a cap of `cap_ms` a frame.
pub(crate) fn limit(ms: f64, busy: f64, cap_ms: f64) -> Limit {
    if ms.is_nan() || ms <= 0.0 || !busy.is_finite() {
        Limit::Unknown
    } else if ms <= cap_ms * LATE {
        Limit::Cap
    } else if busy >= CARD_BOUND {
        Limit::Card
    } else {
        Limit::Processor
    }
}

static LAST: AtomicU32 = AtomicU32::new(0);

/// The meter's second: frames of `ms` each, the card `busy` percent busy.
pub(crate) fn second(ms: f64, busy: f64) {
    LAST.store(limit(ms, busy, crate::frame::interval_ms()) as u32, Relaxed);
}

/// The last second's limit.
pub(crate) fn last() -> Limit {
    match LAST.load(Relaxed) {
        1 => Limit::Cap,
        2 => Limit::Card,
        3 => Limit::Processor,
        _ => Limit::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_the_cap_then_the_card_then_the_processor_side() {
        let cap = 1000.0 / 60.0;
        assert_eq!(limit(16.7, 99.0, cap), Limit::Cap);
        assert_eq!(limit(17.2, 40.0, cap), Limit::Cap);
        assert_eq!(limit(22.0, 99.0, cap), Limit::Card);
        assert_eq!(limit(22.0, 95.0, cap), Limit::Card);
        assert_eq!(limit(22.0, 80.0, cap), Limit::Processor);
        assert_eq!(limit(0.0, 99.0, cap), Limit::Unknown);
        assert_eq!(limit(f64::NAN, 99.0, cap), Limit::Unknown);
        assert_eq!(limit(22.0, f64::NAN, cap), Limit::Unknown);
    }
}
