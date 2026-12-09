//! larp-winner: the disk cache's size, and an optional limit on it.
//!
//! The cache folder holds the translated shaders (`shaders\<2 hex>\<62 hex>`,
//! `crate::shader_cache`) and the driver's pipeline blobs (`pipelines\blobs\<2 hex>\<30 hex>`,
//! `crate::pipeline` `blobs`), each entry named by a hash of what it was made from. Nothing ever
//! took an entry away: one made under another translator build, another switch or another driver
//! stays for good.
//!
//! Once per run, when the start's pipelines are made ([`tick`]), a thread of low priority walks the
//! folder and says its size ([`figures`], for the log and the performance panel). That is all it
//! does unless a limit is set.
//!
//! `LARP_CACHE_LIMIT_GB=<n>` (the `cache_limit` setting: 15, 30, 50; unset or 0 is no limit, the
//! default): entries are taken away, but never one this run looked up, read or wrote ([`used_name`],
//! [`used_path`]). Which go ([`plan`]):
//!
//! - those no run has used for [`KEEP_DAYS`] days;
//! - then, while the folder is over the limit, the longest unused first (the oldest file among
//!   equals), down to nine tenths of the limit.
//!
//! When each entry was last used is kept beside the cache (`cache-usage.bin`, [`History`]): a run
//! with a limit set writes today for what it used. An entry the file does not know counts as used
//! on the day the file began, so the first run with a limit takes nothing for its age alone. A run
//! whose live entries alone are over the limit says so and leaves them: taking one would be a
//! compile in play.
//!
//! An entry taken away while the title asks for it is an entry not there: the shader is translated
//! again, the pipeline compiled again, as at a first run. The driver's own cache (in the user's
//! local application data) is not ours and is left alone.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

/// A translated shader's entry.
pub(crate) const SHADER: u8 = 0;
/// A pipeline blob of this host.
pub(crate) const BLOB: u8 = 1;
/// A pipeline blob in another host's folder (`blobs-<host>`, `blobs-pix`): never used by this run.
const OTHER_BLOB: u8 = 2;

/// Days an entry no run used is kept while a limit is set.
const KEEP_DAYS: u32 = 60;
/// The seconds a run is old before the look, at the least.
const LOOK_AFTER_S: u64 = 300;

/// The limit in bytes from the switch's text: a whole number of GB from 1 to 4096.
fn parse_limit(text: Option<&str>) -> Option<u64> {
    let gb: u64 = text?.trim().trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == ' ').parse().ok()?;
    (1..=4096).contains(&gb).then_some(gb << 30)
}

/// `LARP_CACHE_LIMIT_GB`: the limit in bytes, `None` without one.
pub(crate) fn limit() -> Option<u64> {
    static LIMIT: OnceLock<Option<u64>> = OnceLock::new();
    *LIMIT.get_or_init(|| parse_limit(std::env::var("LARP_CACHE_LIMIT_GB").ok().as_deref()))
}

/// The entries this run used, by part and name. Kept only with a limit set.
static USED: Mutex<Option<HashSet<(u8, u128)>>> = Mutex::new(None);

/// The translated shaders' folder (`crate::shader_cache::use_shader_cache`).
static SHADERS: OnceLock<PathBuf> = OnceLock::new();

pub(crate) fn shaders_at(dir: &Path) {
    let _ = SHADERS.set(dir.to_path_buf());
}

/// An entry's name as a number: its first 32 hex digits (the names are hashes, 32 or 64 digits).
fn id_of(hex: &str) -> Option<u128> {
    let digits = hex.get(..32)?;
    digits.bytes().all(|b| b.is_ascii_hexdigit()).then(|| u128::from_str_radix(digits, 16).ok()).flatten()
}

/// The entry at `path` (`...\<2 hex>\<the rest>`) as a number.
fn id_of_path(path: &Path) -> Option<u128> {
    let rest = path.file_name()?.to_str()?;
    let first = path.parent()?.file_name()?.to_str()?;
    // Every digit a hex one: a temporary file beside an entry (`.tmp`) and a list are not entries.
    if first.len() != 2 || !rest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    id_of(&[first, rest].concat())
}

fn note(part: u8, id: Option<u128>) {
    if let Some(id) = id {
        USED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).insert((part, id));
    }
}

/// This run uses the entry named `name` (looked up, read or written). Nothing without a limit.
pub(crate) fn used_name(part: u8, name: &str) {
    if limit().is_some() {
        note(part, id_of(name));
    }
}

/// [`used_name`] for an entry's file.
pub(crate) fn used_path(part: u8, path: &Path) {
    if limit().is_some() {
        note(part, id_of_path(path));
    }
}

fn is_used(part: u8, id: u128) -> bool {
    USED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|used| used.contains(&(part, id)))
}

/// Days since 1970 of a time.
fn day_of(time: std::time::SystemTime) -> u32 {
    time.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_secs() / 86_400) as u32)
}

/// An entry found on disk.
struct Entry {
    part: u8,
    id: u128,
    bytes: u64,
    modified: u32,
    path: PathBuf,
}

/// The entries of one hashed folder (`root\<2 hex>\<name>`); files of other names (temporary
/// ones, lists) are not entries.
fn entries_of(root: &Path, part: u8, into: &mut Vec<Entry>) {
    let Ok(firsts) = std::fs::read_dir(root) else { return };
    for first in firsts.flatten() {
        let Ok(files) = std::fs::read_dir(first.path()) else { continue };
        for file in files.flatten() {
            let path = file.path();
            let (Some(id), Ok(meta)) = (id_of_path(&path), file.metadata()) else { continue };
            if meta.is_file() {
                let modified = meta.modified().map_or(0, day_of);
                into.push(Entry { part, id, bytes: meta.len(), modified, path });
            }
        }
    }
}

/// The bytes of every file under `root`.
fn bytes_under(root: &Path) -> u64 {
    let mut sum = 0;
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(files) = std::fs::read_dir(&folder) else { continue };
        for file in files.flatten() {
            match file.metadata() {
                Ok(meta) if meta.is_dir() => folders.push(file.path()),
                Ok(meta) => sum += meta.len(),
                Err(_) => {}
            }
        }
    }
    sum
}

/// When each entry was last used, as days since 1970, and the day the record began.
#[derive(Default, Debug, PartialEq)]
struct History {
    began: u32,
    last: HashMap<(u8, u128), u32>,
}

const HISTORY_TAG: &[u8; 8] = b"LWUSE001";
const RECORD: usize = 1 + 16 + 4;

impl History {
    fn from_bytes(bytes: &[u8]) -> Option<History> {
        let body = bytes.strip_prefix(HISTORY_TAG)?;
        let (began, records) = body.split_first_chunk::<4>()?;
        if records.len() % RECORD != 0 {
            return None;
        }
        let last = records
            .chunks_exact(RECORD)
            .map(|r| {
                let id = u128::from_le_bytes(r[1..17].try_into().unwrap_or_default());
                ((r[0], id), u32::from_le_bytes(r[17..21].try_into().unwrap_or_default()))
            })
            .collect();
        Some(History { began: u32::from_le_bytes(*began), last })
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(12 + self.last.len() * RECORD);
        bytes.extend_from_slice(HISTORY_TAG);
        bytes.extend_from_slice(&self.began.to_le_bytes());
        for (&(part, id), &day) in &self.last {
            bytes.push(part);
            bytes.extend_from_slice(&id.to_le_bytes());
            bytes.extend_from_slice(&day.to_le_bytes());
        }
        bytes
    }

    /// The day `entry` was last used: this run's day if it used it, else the record's, else the
    /// later of the day the record began and the day the file was written.
    fn last_use(&self, part: u8, id: u128, modified: u32, used_now: bool, today: u32) -> u32 {
        if used_now {
            return today;
        }
        self.last.get(&(part, id)).copied().unwrap_or_else(|| self.began.max(modified)).min(today)
    }
}

/// An entry as [`plan`] sees it.
#[derive(Clone, Copy)]
struct Candidate {
    bytes: u64,
    last_use: u32,
    modified: u32,
    used_now: bool,
}

/// Which entries go (their indexes): never one used now; those unused for more than
/// [`KEEP_DAYS`]; then, while `total` (every file of the cache folder) is over `limit`, the
/// longest unused first, the oldest file among equals, until it is at nine tenths of the limit.
fn plan(entries: &[Candidate], total: u64, limit: u64, today: u32) -> Vec<usize> {
    let mut left = total;
    let mut going = Vec::new();
    let mut rest = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        if e.used_now {
            continue;
        }
        if today.saturating_sub(e.last_use) > KEEP_DAYS {
            going.push(i);
            left = left.saturating_sub(e.bytes);
        } else {
            rest.push(i);
        }
    }
    if left > limit {
        let target = limit / 10 * 9;
        rest.sort_by_key(|&i| (entries[i].last_use, entries[i].modified, i));
        for i in rest {
            if left <= target {
                break;
            }
            going.push(i);
            left = left.saturating_sub(entries[i].bytes);
        }
    }
    going
}

/// What the look found, for the log and the performance panel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Figures {
    /// Every file of the cache folder, in bytes, after what was taken away.
    pub(crate) total: u64,
    pub(crate) shader_bytes: u64,
    pub(crate) shader_entries: u64,
    pub(crate) blob_bytes: u64,
    pub(crate) blob_entries: u64,
    pub(crate) removed_bytes: u64,
    pub(crate) removed_entries: u64,
}

static LOOKED: AtomicBool = AtomicBool::new(false);
static FIGURES: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];

/// The cache folder's size as the look found it; `None` until it has looked.
#[allow(dead_code)] // For the performance dashboard.
pub(crate) fn figures() -> Option<Figures> {
    LOOKED.load(Relaxed).then(|| {
        let f = |i: usize| FIGURES[i].load(Relaxed);
        Figures {
            total: f(0),
            shader_bytes: f(1),
            shader_entries: f(2),
            blob_bytes: f(3),
            blob_entries: f(4),
            removed_bytes: f(5),
            removed_entries: f(6),
        }
    })
}

/// Once a second (`crate::pipeline` `blobs::save_soon`): starts the look, once, when the run is
/// [`LOOK_AFTER_S`] old and no pipeline is being made or waits (`idle`). `folders` gives the
/// pipelines' folder and this host's blob folder.
pub(crate) fn tick(idle: bool, folders: impl FnOnce() -> Option<(PathBuf, PathBuf)>) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.load(Relaxed) || !idle || crate::host::now_ms() < LOOK_AFTER_S * 1000 {
        return;
    }
    if STARTED.swap(true, Relaxed) {
        return;
    }
    let Some((pipelines, blobs)) = folders() else { return };
    let spawned = std::thread::Builder::new().name("larp-cache-limit".into()).spawn(move || {
        // Below the title's threads and ours that it waits for.
        // SAFETY: a plain call on our own thread.
        unsafe {
            use windows::Win32::System::Threading::*;
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
        look(&pipelines, &blobs, SHADERS.get().map(PathBuf::as_path), limit(), day_of(std::time::SystemTime::now()));
    });
    if let Err(error) = spawned {
        tracing::warn!(%error, "disk cache: no thread to measure it");
    }
}

/// Measures the cache folder (the parent of `pipelines`) and, with a `limit`, takes entries away.
fn look(pipelines: &Path, blobs: &Path, shaders: Option<&Path>, limit: Option<u64>, today: u32) -> Figures {
    let began = std::time::Instant::now();
    let root = pipelines.parent().unwrap_or(pipelines);
    let mut entries = Vec::new();
    if let Some(shaders) = shaders {
        entries_of(shaders, SHADER, &mut entries);
    }
    // This host's blobs, and those of other hosts' folders beside it.
    for folder in std::fs::read_dir(pipelines).into_iter().flatten().flatten() {
        let path = folder.path();
        let named_blobs = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n == "blobs" || n.starts_with("blobs-"));
        if named_blobs && path.is_dir() {
            entries_of(&path, if path == blobs { BLOB } else { OTHER_BLOB }, &mut entries);
        }
    }
    let mut total = bytes_under(root);
    let sum = |part: u8| entries.iter().filter(|e| e.part == part).fold((0, 0), |(b, n), e| (b + e.bytes, n + 1));
    let (mut shader, mut blob) = (sum(SHADER), sum(BLOB));
    let other = sum(OTHER_BLOB);
    let mut removed = (0u64, 0u64);
    let mut failed = 0u64;
    let mut over_live = false;
    if let Some(limit) = limit {
        let file = root.join("cache-usage.bin");
        let mut history = std::fs::read(&file).ok().and_then(|b| History::from_bytes(&b)).unwrap_or(History { began: today, last: HashMap::new() });
        let candidates: Vec<Candidate> = entries
            .iter()
            .map(|e| {
                let used_now = is_used(e.part, e.id);
                Candidate { bytes: e.bytes, last_use: history.last_use(e.part, e.id, e.modified, used_now, today), modified: e.modified, used_now }
            })
            .collect();
        let mut gone = HashSet::new();
        for i in plan(&candidates, total, limit, today) {
            let e = &entries[i];
            // Asked for since the look began: it stays.
            if is_used(e.part, e.id) {
                continue;
            }
            match std::fs::remove_file(&e.path) {
                Ok(()) => {
                    removed = (removed.0 + e.bytes, removed.1 + 1);
                    total = total.saturating_sub(e.bytes);
                    match e.part {
                        SHADER => shader = (shader.0.saturating_sub(e.bytes), shader.1 - 1),
                        BLOB => blob = (blob.0.saturating_sub(e.bytes), blob.1 - 1),
                        _ => {}
                    }
                    gone.insert(i);
                }
                Err(_) => failed += 1,
            }
        }
        over_live = total > limit;
        // The record: what is still there, with its day.
        history.last = entries
            .iter()
            .zip(&candidates)
            .enumerate()
            .filter(|(i, _)| !gone.contains(i))
            .map(|(_, (e, c))| ((e.part, e.id), if is_used(e.part, e.id) { today } else { c.last_use }))
            .collect();
        let tmp = file.with_extension("tmp");
        if let Err(error) = std::fs::write(&tmp, history.to_bytes()).and_then(|()| std::fs::rename(&tmp, &file)) {
            let _ = std::fs::remove_file(&tmp);
            tracing::warn!(%error, path = %file.display(), "disk cache: the record of when entries were used was not written");
        }
    }
    let figures = Figures {
        total,
        shader_bytes: shader.0,
        shader_entries: shader.1,
        blob_bytes: blob.0,
        blob_entries: blob.1,
        removed_bytes: removed.0,
        removed_entries: removed.1,
    };
    for (slot, value) in FIGURES.iter().zip([figures.total, figures.shader_bytes, figures.shader_entries, figures.blob_bytes, figures.blob_entries, figures.removed_bytes, figures.removed_entries]) {
        slot.store(value, Relaxed);
    }
    LOOKED.store(true, Relaxed);
    let mb = |bytes: u64| bytes >> 20;
    tracing::info!(
        folder = %root.display(),
        total_mb = mb(total),
        shaders = shader.1,
        shaders_mb = mb(shader.0),
        pipeline_blobs = blob.1,
        pipeline_blobs_mb = mb(blob.0),
        other_hosts_blobs_mb = mb(other.0),
        limit_mb = limit.map_or_else(|| "none".to_string(), |l| mb(l).to_string()),
        removed = removed.1,
        removed_mb = mb(removed.0),
        not_removed = failed,
        took_ms = began.elapsed().as_millis() as u64,
        "disk cache: its size{}",
        if over_live { "; still over the limit: what is left is in use by this run or not the cache's own entries, and stays" } else { "" }
    );
    figures
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(bytes: u64, last_use: u32, modified: u32, used_now: bool) -> Candidate {
        Candidate { bytes, last_use, modified, used_now }
    }

    #[test]
    fn the_limit_is_whole_gb_from_1_or_none() {
        assert_eq!(parse_limit(None), None);
        for none in ["", "0", "unlimited", "-5", "5000", "1.5"] {
            assert_eq!(parse_limit(Some(none)), None, "{none}");
        }
        assert_eq!(parse_limit(Some("15")), Some(15 << 30));
        assert_eq!(parse_limit(Some(" 30 GB ")), Some(30 << 30));
        assert_eq!(parse_limit(Some("50gb")), Some(50 << 30));
    }

    #[test]
    fn names_are_numbers_by_their_first_32_digits() {
        let blob = "0123456789abcdef0123456789abcdef";
        assert_eq!(id_of(blob), Some(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef));
        assert_eq!(id_of(&format!("{blob}{blob}")), id_of(blob));
        assert_eq!(id_of("0123"), None);
        assert_eq!(id_of("zz23456789abcdef0123456789abcdef"), None);
        let path = Path::new("cache").join("pipelines").join("blobs").join("01").join(&blob[2..]);
        assert_eq!(id_of_path(&path), id_of(blob));
        // A temporary file beside an entry, a list: not entries.
        assert_eq!(id_of_path(&path.with_extension("tmp")), None);
        assert_eq!(id_of_path(&path.with_file_name(".tmp-1234-5")), None);
        assert_eq!(id_of_path(Path::new("cache").join("pipelines").join("created-pipelines.bin").as_path()), None);
    }

    #[test]
    fn under_the_limit_only_the_long_unused_go() {
        let today = 20_000;
        let entries = [
            c(100, today, today - 300, true),            // used now, however old the file
            c(100, today - 10, today - 300, false),      // used ten days ago
            c(100, today - KEEP_DAYS, today - 300, false), // on the line: stays
            c(100, today - KEEP_DAYS - 1, today - 300, false),
        ];
        assert_eq!(plan(&entries, 400, 1 << 30, today), vec![3]);
    }

    #[test]
    fn over_the_limit_the_longest_unused_go_first_down_to_nine_tenths() {
        let today = 20_000;
        let entries = [
            c(300, today, today - 1, true),
            c(300, today - 5, today - 50, false),
            c(300, today - 30, today - 40, false),
            c(300, today - 30, today - 45, false), // as long unused as the one before, an older file
            c(300, today - 1, today - 1, false),
        ];
        // 1,500 of a limit of 1,000: down to 900 or under takes two entries, the two unused longest,
        // the older file first.
        assert_eq!(plan(&entries, 1_500, 1_000, today), vec![3, 2]);
        // Other files of the folder count toward the total and cannot be taken.
        assert_eq!(plan(&entries, 1_500 + 1_000, 1_000, today), vec![3, 2, 1, 4]);
        // Exactly at the limit: nothing goes.
        assert!(plan(&entries, 1_000, 1_000, today).is_empty());
    }

    #[test]
    fn what_this_run_uses_never_goes() {
        let today = 20_000;
        let entries = [c(900, today, 0, true), c(900, today, 0, true)];
        assert!(plan(&entries, 1_800, 1_000, today).is_empty());
    }

    #[test]
    fn an_entry_the_record_does_not_know_counts_from_the_day_the_record_began() {
        let today = 20_000;
        let mut history = History { began: today - 3, last: HashMap::new() };
        // Written long ago, never seen by the record: as if used the day the record began.
        assert_eq!(history.last_use(BLOB, 7, today - 400, false, today), today - 3);
        // Written after the record began: its own day.
        assert_eq!(history.last_use(BLOB, 7, today - 1, false, today), today - 1);
        history.last.insert((BLOB, 7), today - 90);
        assert_eq!(history.last_use(BLOB, 7, today - 400, false, today), today - 90);
        assert_eq!(history.last_use(BLOB, 7, today - 400, true, today), today);
        // The same name as a shader is another entry.
        assert_eq!(history.last_use(SHADER, 7, today - 400, false, today), today - 3);
    }

    #[test]
    fn the_record_reads_back_and_a_damaged_one_is_none() {
        let mut history = History { began: 19_990, last: HashMap::new() };
        history.last.insert((SHADER, u128::MAX - 5), 19_991);
        history.last.insert((BLOB, 42), 20_000);
        let bytes = history.to_bytes();
        assert_eq!(History::from_bytes(&bytes), Some(history));
        assert_eq!(History::from_bytes(&bytes[..bytes.len() - 1]), None);
        assert_eq!(History::from_bytes(b"something else"), None);
        assert_eq!(History::from_bytes(b""), None);
    }

    /// A cache folder on disk: measured without a limit and left whole; with a limit the entries no
    /// run used go, the record is written, and a second look with everything used takes nothing.
    #[test]
    fn a_folder_is_measured_and_only_limited_when_asked() {
        let root = std::env::temp_dir().join(format!("larp-cachelimit-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let pipelines = root.join("pipelines");
        let blobs = pipelines.join("blobs");
        let shaders = root.join("shaders");
        let entry = |folder: &Path, name: &str, bytes: usize| {
            let path = folder.join(&name[..2]).join(&name[2..]);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, vec![0u8; bytes]).unwrap();
            path
        };
        let name = |n: u8| format!("{n:02x}{}", "ab".repeat(15));
        let kept = entry(&blobs, &name(1), 4_000);
        let old = entry(&blobs, &name(2), 4_000);
        let shader = entry(&shaders, &format!("{}{}", name(3), "cd".repeat(16)), 2_000);
        let other_host = entry(&pipelines.join("blobs-0123456789abcdef"), &name(4), 1_000);
        std::fs::write(pipelines.join("created-pipelines.bin"), vec![0u8; 500]).unwrap();
        let today = day_of(std::time::SystemTime::now());

        let measured = look(&pipelines, &blobs, Some(&shaders), None, today);
        assert_eq!(measured.total, 11_500);
        assert_eq!((measured.blob_entries, measured.blob_bytes), (2, 8_000));
        assert_eq!((measured.shader_entries, measured.shader_bytes), (1, 2_000));
        assert_eq!(measured.removed_entries, 0);
        assert!(kept.is_file() && old.is_file() && shader.is_file() && other_host.is_file());
        assert!(!root.join("cache-usage.bin").exists(), "no record without a limit");

        // A record that says when each was last used: `old` and the other host's long ago.
        let id = |n: u8| id_of(&name(n)).unwrap();
        let mut history = History { began: today - 200, last: HashMap::new() };
        history.last.insert((BLOB, id(1)), today - 1);
        history.last.insert((BLOB, id(2)), today - 100);
        history.last.insert((SHADER, id(3)), today - 2);
        history.last.insert((OTHER_BLOB, id(4)), today - 150);
        std::fs::write(root.join("cache-usage.bin"), history.to_bytes()).unwrap();
        // A generous limit: only the long unused go.
        let limited = look(&pipelines, &blobs, Some(&shaders), Some(1 << 30), today);
        assert_eq!((limited.removed_entries, limited.removed_bytes), (2, 5_000));
        assert!(kept.is_file() && shader.is_file() && !old.exists() && !other_host.exists());
        assert_eq!(limited.blob_entries, 1);
        let written = History::from_bytes(&std::fs::read(root.join("cache-usage.bin")).unwrap()).unwrap();
        assert_eq!(written.began, today - 200);
        assert_eq!(written.last.len(), 2);
        assert_eq!(written.last[&(BLOB, id(1))], today - 1);

        let _ = std::fs::remove_dir_all(&root);
    }

    /// Measures a real cache folder (`LARP_TEST_CACHE_DIR`), with no limit: nothing is written or
    /// taken away. Prints what it found.
    #[test]
    #[ignore = "needs LARP_TEST_CACHE_DIR"]
    fn a_real_cache_folder_measured() {
        let root = PathBuf::from(std::env::var_os("LARP_TEST_CACHE_DIR").expect("LARP_TEST_CACHE_DIR"));
        let pipelines = root.join("pipelines");
        let began = std::time::Instant::now();
        let f = look(&pipelines, &pipelines.join("blobs"), Some(&root.join("shaders")), None, day_of(std::time::SystemTime::now()));
        println!(
            "measured in {} ms: total {} MB; shaders {} in {} MB; pipeline blobs {} in {} MB; removed {}",
            began.elapsed().as_millis(), f.total >> 20, f.shader_entries, f.shader_bytes >> 20, f.blob_entries, f.blob_bytes >> 20, f.removed_entries
        );
        assert_eq!(f.removed_entries, 0);
        assert!(!root.join("cache-usage.bin").exists() || f.removed_entries == 0);
    }
}
