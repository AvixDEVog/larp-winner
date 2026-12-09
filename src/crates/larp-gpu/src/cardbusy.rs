//! `LARP_CARD_BUSY` (larp-winner, on unless `0`): how busy the card really is,
//! by the system's own count, said every [`EVERY`].
//!
//! The layer's own figure ("the card about N% busy" of the frame lines) counts
//! the time something of ours is queued, which also holds while the driver
//! takes a submission in, so it cannot tell a card at its limit from one kept
//! waiting. The system counts the running time of every engine of the card
//! for every process (the "GPU Engine" counters Task Manager shows), so a
//! line here says: this process's share by engine kind (3D, compute, copy and
//! the rest), and what the other programs take beside it. One thread, one
//! look every [`EVERY`]; nothing on a frame's path.

use std::collections::BTreeMap;
use std::sync::Once;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(5);

/// Starts the thread once (no-op with `LARP_CARD_BUSY=0`).
pub(crate) fn start() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if !crate::switch_on("LARP_CARD_BUSY") {
            return;
        }
        let _ = std::thread::Builder::new().name("larp-card-busy".into()).spawn(|| {
            watch(EVERY, u64::MAX);
        });
    });
}

/// `pid_1234_luid_0x0_0x1_phys_0_eng_3_engtype_3D` -> `(1234, "3D")`.
fn instance(name: &str) -> Option<(u32, &str)> {
    let rest = name.strip_prefix("pid_")?;
    let (pid, _) = rest.split_once('_')?;
    let (_, kind) = name.rsplit_once("_engtype_")?;
    Some((pid.parse().ok()?, kind))
}

/// The sums of one look: this process's percent by engine kind, the other
/// processes' percent in all, and the one that took most with its percent.
#[derive(Default, Debug, PartialEq)]
struct Sums {
    ours: BTreeMap<String, f64>,
    others: f64,
    most: Option<(u32, f64)>,
}

fn sums<'a>(own: u32, items: impl Iterator<Item = (&'a str, f64)>) -> Sums {
    let mut s = Sums::default();
    let mut by_pid: BTreeMap<u32, f64> = BTreeMap::new();
    for (name, percent) in items {
        let Some((pid, kind)) = instance(name) else { continue };
        if !(percent > 0.0) {
            continue;
        }
        if pid == own {
            *s.ours.entry(kind.to_string()).or_default() += percent;
        } else {
            s.others += percent;
            *by_pid.entry(pid).or_default() += percent;
        }
    }
    s.most = by_pid.into_iter().max_by(|a, b| a.1.total_cmp(&b.1));
    s
}

/// Looks every `every`, `most` times at most; the looks that gave figures.
fn watch(every: Duration, most: u64) -> u64 {
    use windows_sys::Win32::System::Performance::{
        PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PdhAddEnglishCounterW, PdhCollectQueryData,
        PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    };
    const MORE_DATA: u32 = 0x8000_07D2;
    let path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage".encode_utf16().chain([0]).collect();
    // SAFETY: plain calls of the performance counters' interface with
    // pointers to locals that outlive them; the handles live as long as
    // the thread, which is the process's life.
    let (query, counter) = unsafe {
        let mut query = std::mem::zeroed();
        if PdhOpenQueryW(std::ptr::null(), 0, &mut query) as u32 != 0 {
            tracing::debug!("card busy: the system's counters could not be opened");
            return 0;
        }
        let mut counter = std::mem::zeroed();
        if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) as u32 != 0 {
            tracing::debug!("card busy: the system has no GPU Engine counters");
            return 0;
        }
        let _ = PdhCollectQueryData(query);
        (query, counter)
    };
    tracing::info!("card busy: the card's use by the system's count is said every 5 s (LARP_CARD_BUSY)");
    let own = std::process::id();
    let mut buffer: Vec<u64> = Vec::new();
    let mut looks = 0;
    for _ in 0..most {
        std::thread::sleep(every);
        // SAFETY: as above; the buffer is as large as the first call asked
        // for, eight-byte aligned, and read only up to the count returned.
        let s = unsafe {
            if PdhCollectQueryData(query) as u32 != 0 {
                continue;
            }
            let (mut bytes, mut count) = (0u32, 0u32);
            let r = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, std::ptr::null_mut());
            if r as u32 != MORE_DATA || bytes == 0 {
                continue;
            }
            buffer.clear();
            buffer.resize(bytes as usize / 8 + 1, 0);
            let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, items) as u32 != 0 {
                continue;
            }
            let mut named: Vec<(String, f64)> = Vec::with_capacity(count as usize);
            for i in 0..count as usize {
                let item = &*items.add(i);
                if item.szName.is_null() || item.FmtValue.CStatus != 0 {
                    continue;
                }
                let mut len = 0;
                while *item.szName.add(len) != 0 {
                    len += 1;
                }
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, len));
                named.push((name, item.FmtValue.Anonymous.doubleValue));
            }
            sums(own, named.iter().map(|(n, v)| (n.as_str(), *v)))
        };
        let ours = s.ours.iter().map(|(k, v)| format!("{k} {v:.0} %")).collect::<Vec<_>>().join(", ");
        let most = s.most.map_or(String::new(), |(pid, v)| format!(" (most: process {pid}, {v:.0} %)"));
        tracing::info!(
            "card busy, the system's count over the last 5 s: this process {}; other programs {:.0} %{}",
            if ours.is_empty() { "nothing".to_string() } else { ours },
            s.others,
            most
        );
        looks += 1;
    }
    looks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instances_are_read_and_summed_by_process_and_kind() {
        assert_eq!(instance("pid_1234_luid_0x00000000_0x0001_phys_0_eng_0_engtype_3D"), Some((1234, "3D")));
        assert_eq!(instance("pid_7_luid_0x0_0x1_phys_0_eng_5_engtype_Compute_0"), Some((7, "Compute_0")));
        assert_eq!(instance("_Total"), None);
        assert_eq!(instance("pid_x_luid_engtype_3D"), None);
        let items = [
            ("pid_10_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 60.0),
            ("pid_10_luid_0x0_0x1_phys_0_eng_1_engtype_3D", 5.0),
            ("pid_10_luid_0x0_0x1_phys_0_eng_3_engtype_Copy", 2.5),
            ("pid_10_luid_0x0_0x1_phys_0_eng_4_engtype_Compute_0", 0.0),
            ("pid_20_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 30.0),
            ("pid_30_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 1.0),
            ("pid_30_luid_0x0_0x1_phys_0_eng_9_engtype_VideoDecode", f64::NAN),
            ("garbage", 99.0),
        ];
        let s = sums(10, items.iter().map(|(n, v)| (*n, *v)));
        assert_eq!(s.ours.get("3D"), Some(&65.0));
        assert_eq!(s.ours.get("Copy"), Some(&2.5));
        assert_eq!(s.ours.len(), 2);
        assert_eq!(s.others, 31.0);
        assert_eq!(s.most, Some((20, 30.0)));
    }

    /// One real look at this PC's counters (no game needed).
    #[test]
    #[ignore = "asks this PC's performance counters"]
    fn one_look_on_this_pc() {
        assert_eq!(watch(Duration::from_secs(1), 1), 1);
    }
}
