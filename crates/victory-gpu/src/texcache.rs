//! Opt-in persistent cache of already-detiled title texture bytes.
//!
//! The cache stores tightly packed rows of the *converted* subresources, not
//! Xbox tiled bytes and not an adapter-specific heap. An entry is named and
//! validated by the stable source digest of all bytes it was made from, plus
//! a BLAKE3 digest of the conversion metadata (format, swizzle, dimensions, mip
//! selection and copy footprints). A different source or a different layout
//! cannot hit the same entry; a truncated or corrupt entry is a miss.
//!
//! Nothing is on by default. `VICTORY_TEXTURE_CACHE_DIR` selects an absolute
//! scratch folder and `VICTORY_TEXTURE_CACHE_MODE=record|read` chooses one of
//! the two experimental paths. `off` (the default) does no directory work at
//! all. All disk I/O is done by one worker thread: a refresh that misses
//! submits a prefetch and detiles as before, so no texture path waits on SSD.
//!
//! This is deliberately not a second VRAM copy. A read hit writes the cached
//! rows into the staging buffer the texture already owns; the existing dirty
//! and upload logic then copies them into the existing host texture. Zero
//! upload already-handled reuse is counted separately in [`STATS`].

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use blake3::Hasher;
use windows::Win32::Graphics::Direct3D12::D3D12_PLACED_SUBRESOURCE_FOOTPRINT;

use victory_formats::texture::Layout as ConsoleLayout;

const MAGIC: [u8; 4] = *b"VTC1";
const VERSION: u32 = 1;
/// Conversion semantics this file format refers to. Bump when the packed row
/// rules, the metadata words or the detiler change incompatibly.
const NAMESPACE: &[u8] = b"victory-gpu texcache v1";
const FIXED: usize = 152;
const SUB_WORDS: usize = 12; // 12 u32s = 48 bytes per subresource.

fn le32(at: &mut Vec<u8>, word: u32) {
    at.extend_from_slice(&word.to_le_bytes());
}

fn le64(at: &mut Vec<u8>, word: u64) {
    at.extend_from_slice(&word.to_le_bytes());
}

fn get32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn get64(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

/// A 32-byte content/layout identity, also used as the entry file name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Key(pub(crate) [u8; 32]);

impl Key {
    fn name(self) -> String {
        let mut out = String::with_capacity(64);
        for byte in self.0 {
            out.push_str(&format!("{byte:02x}"));
        }
        out
    }
}

/// One converted subresource, in the source run's staging-buffer terms.
/// `offset` is only a validity check: rows are repacked to the live pitch.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sub {
    pub(crate) mip: u32,
    pub(crate) slice: u32,
    pub(crate) offset: u64,
    pub(crate) row_bytes: u32,
    pub(crate) row_pitch: u32,
    pub(crate) rows: u32,
    pub(crate) depth: u32,
    pub(crate) format: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl Sub {
    pub(crate) fn packed_len(self) -> Option<usize> {
        let row = usize::try_from(self.row_bytes).ok()?;
        let rows = usize::try_from(self.rows).ok()?;
        let depth = usize::try_from(self.depth).ok()?;
        row.checked_mul(rows)?.checked_mul(depth)
    }
}

/// The conversion metadata whose hash is part of an entry's identity.
/// Includes everything that can change what the detiler writes: the console
/// description and layout, the first uploaded level and the copy footprints.
pub(crate) fn metadata(
    layout: &ConsoleLayout,
    first: u32,
    footprints: &[D3D12_PLACED_SUBRESOURCE_FOOTPRINT],
    rows: &[u32],
) -> Vec<u8> {
    let d = layout.desc;
    let mut out = Vec::with_capacity(64 + footprints.len() * 32);
    out.extend_from_slice(NAMESPACE);
    le32(&mut out, VERSION);
    le32(&mut out, match d.dimension {
        victory_formats::texture::Dimension::Tex1d => 1,
        victory_formats::texture::Dimension::Tex2d => 2,
        victory_formats::texture::Dimension::Tex3d => 3,
    });
    for word in [
        d.width,
        d.height,
        d.depth,
        d.mips,
        d.element_bytes,
        d.block,
        d.samples,
        d.swizzle.0,
        layout.slices,
        first,
        footprints.len() as u32,
        layout.thick as u32,
        layout.first_tail_mip,
    ] {
        le32(&mut out, word);
    }
    le64(&mut out, layout.slice_size);
    le64(&mut out, layout.size);
    le64(&mut out, layout.alignment);
    for (i, footprint) in footprints.iter().enumerate() {
        let f = footprint.Footprint;
        let m = layout.mips.get(first.saturating_add(i as u32) as usize);
        // Row pitch and footprint offset are staging details, not conversion
        // semantics: entries hold tight rows and are repacked to the live
        // pitch on a hit. Leaving them out keeps a driver pitch change from
        // invalidating otherwise identical converted bytes. The console
        // layout's own per-mip placement is included below: that determines
        // where each block came from in the tiled source.
        for word in [
            f.Format.0 as u32,
            f.Width,
            f.Height,
            f.Depth as u32,
            rows.get(i).copied().unwrap_or(0),
            i as u32,
            m.map_or(0, |m| m.width),
            m.map_or(0, |m| m.height),
            m.map_or(0, |m| m.depth),
            m.map_or(0, |m| m.pitch),
            m.map_or(0, |m| m.rows),
            m.map_or(0, |m| m.depth_pitch),
            m.and_then(|m| m.tail).map_or(0, |t| t.offset),
            m.and_then(|m| m.tail).map_or(0, |t| t.x),
            m.and_then(|m| m.tail).map_or(0, |t| t.y),
        ] {
            le32(&mut out, word);
        }
        le64(&mut out, m.map_or(0, |m| m.offset));
    }
    out
}

/// Derives the entry identity from the source digest and the conversion
/// metadata. The refresh path already computes the 128-bit source digest to
/// decide whether to detile; passing it in avoids a second full BLAKE3 over
/// the source, which measured slower than the detiling it would spare. A
/// caller with no digest yet (the write-watch path) gets the same cheap
/// digest here. BLAKE3 hashes the metadata and the stored converted bytes.
pub(crate) fn identity(source: &[u8], meta: &[u8], known: Option<crate::texture::Digest>) -> (Key, [u8; 32], [u8; 32]) {
    let bytes = known.unwrap_or_else(|| crate::texture::digest(source)).bytes();
    let mut source_hash = [0u8; 32];
    source_hash[..16].copy_from_slice(&bytes);
    source_hash[16..].copy_from_slice(&bytes);
    let meta_hash = *blake3::hash(meta).as_bytes();
    let mut h = Hasher::new();
    h.update(NAMESPACE);
    h.update(&source_hash);
    h.update(&meta_hash);
    (Key(*h.finalize().as_bytes()), source_hash, meta_hash)
}

fn encode(key: Key, source_hash: &[u8; 32], meta_hash: &[u8; 32], subs: &[Sub], packed: &[u8]) -> Vec<u8> {
    let payload_hash = *blake3::hash(packed).as_bytes();
    let mut out = Vec::with_capacity(FIXED + subs.len() * 32 + packed.len());
    out.extend_from_slice(&MAGIC);
    le32(&mut out, VERSION);
    out.extend_from_slice(&key.0);
    out.extend_from_slice(source_hash);
    out.extend_from_slice(meta_hash);
    out.extend_from_slice(&payload_hash);
    le64(&mut out, packed.len() as u64);
    le32(&mut out, subs.len() as u32);
    le32(&mut out, 0); // flags: reserved.
    for sub in subs {
        for word in [
            sub.mip,
            sub.slice,
            sub.offset as u32,
            (sub.offset >> 32) as u32,
            sub.row_bytes,
            sub.row_pitch,
            sub.rows,
            sub.depth,
        ] {
            le32(&mut out, word);
        }
        // Format, width and height travel in the metadata hash; keep the
        // table's second word pair free for future per-subresource flags.
        le32(&mut out, sub.format);
        le32(&mut out, sub.width);
        le32(&mut out, sub.height);
        le32(&mut out, 0);
    }
    out.extend_from_slice(packed);
    out
}

struct Entry {
    subs: Vec<Sub>,
    packed: Vec<u8>,
}

impl Entry {
    fn parse(key: Key, bytes: Vec<u8>) -> Option<Self> {
        if bytes.get(..4) != Some(&MAGIC[..]) || get32(&bytes, 4)? != VERSION {
            return None;
        }
        if bytes.get(8..40)? != &key.0[..] {
            return None;
        }
        let payload_hash = bytes.get(104..136)?;
        let payload_len = usize::try_from(get64(&bytes, 136)?).ok()?;
        let count = get32(&bytes, 144)? as usize;
        if get32(&bytes, 148)? != 0 || count == 0 || count > 4096 {
            return None;
        }
        let table_end = FIXED.checked_add(count.checked_mul(SUB_WORDS * 4)?)?;
        let end = table_end.checked_add(payload_len)?;
        if end != bytes.len() {
            return None;
        }
        let mut subs = Vec::with_capacity(count);
        let mut offset = 0usize;
        for i in 0..count {
            let at = FIXED + i * SUB_WORDS * 4;
            let sub = Sub {
                mip: get32(&bytes, at)?,
                slice: get32(&bytes, at + 4)?,
                offset: u64::from(get32(&bytes, at + 8)?) | (u64::from(get32(&bytes, at + 12)?) << 32),
                row_bytes: get32(&bytes, at + 16)?,
                row_pitch: get32(&bytes, at + 20)?,
                rows: get32(&bytes, at + 24)?,
                depth: get32(&bytes, at + 28)?,
                format: get32(&bytes, at + 32)?,
                width: get32(&bytes, at + 36)?,
                height: get32(&bytes, at + 40)?,
            };
            let len = sub.packed_len()?;
            let next = offset.checked_add(len)?;
            // Live staging descriptors are single-sample 2D with one depth
            // slice. Refuse any other shape rather than guess a depth pitch.
            if sub.depth != 1 || sub.row_bytes == 0 || sub.row_bytes > sub.row_pitch || next > payload_len {
                return None;
            }
            offset = next;
            subs.push(sub);
        }
        if offset != payload_len || blake3::hash(&bytes[table_end..]).as_bytes() != payload_hash {
            return None;
        }
        Some(Self {
            subs,
            packed: bytes[table_end..].to_vec(),
        })
    }

    /// Copies tightly packed rows into the live staging layout. The row pitch
    /// need not match the one used when the entry was recorded.
    fn fill(&self, staging: &mut [u8], live: &[Sub]) -> bool {
        if self.subs.len() != live.len() {
            return false;
        }
        for (cached, to) in self.subs.iter().zip(live) {
            if (cached.mip, cached.slice, cached.format, cached.width, cached.height, cached.rows, cached.depth)
                != (to.mip, to.slice, to.format, to.width, to.height, to.rows, to.depth)
                || cached.row_bytes != to.row_bytes
                || cached.row_bytes > to.row_pitch
            {
                return false;
            }
            let len = match cached.packed_len() {
                Some(len) => len,
                None => return false,
            };
            let mut from = 0usize;
            for _ in 0..cached.depth {
                for row in 0..cached.rows {
                    let at = match (to.offset as usize).checked_add(row as usize * to.row_pitch as usize) {
                        Some(at) => at,
                        None => return false,
                    };
                    let end = match at.checked_add(cached.row_bytes as usize) {
                        Some(end) => end,
                        None => return false,
                    };
                    if end > staging.len() || from + cached.row_bytes as usize > len {
                        return false;
                    }
                    staging[at..end].copy_from_slice(&self.packed[from..from + cached.row_bytes as usize]);
                    from += cached.row_bytes as usize;
                }
            }
        }
        true
    }
}

/// Counters shared by the refresh path and the frame log. Never keyed per
/// texture and never printed per frame by this module.
#[derive(Default)]
pub(crate) struct Stats {
    pub(crate) hits: AtomicU64,
    pub(crate) misses: AtomicU64,
    pub(crate) prefetches: AtomicU64,
    pub(crate) records: AtomicU64,
    pub(crate) recorded_bytes: AtomicU64,
    pub(crate) hit_bytes: AtomicU64,
    pub(crate) busy_drops: AtomicU64,
    pub(crate) zero_upload_reuse: AtomicU64,
}

pub(crate) static STATS: Stats = Stats {
    hits: AtomicU64::new(0),
    misses: AtomicU64::new(0),
    prefetches: AtomicU64::new(0),
    records: AtomicU64::new(0),
    recorded_bytes: AtomicU64::new(0),
    hit_bytes: AtomicU64::new(0),
    busy_drops: AtomicU64::new(0),
    zero_upload_reuse: AtomicU64::new(0),
};

impl Stats {
    fn add(counter: &AtomicU64, by: u64) {
        counter.fetch_add(by, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Off,
    Record,
    Read,
}

enum Job {
    Record { key: Key, bytes: Vec<u8> },
    Read { key: Key },
}

pub(crate) struct Cache {
    mode: Mode,
    dir: PathBuf,
    max_disk: u64,
    max_ram: u64,
    tx: mpsc::SyncSender<Job>,
    loaded: Mutex<HashMap<Key, Arc<Entry>>>,
    ram: AtomicU64,
    asked: Mutex<HashSet<Key>>,
}

fn env_bytes(name: &str, default: u64) -> u64 {
    std::env::var_os(name)
        .and_then(|v| v.to_string_lossy().parse::<u64>().ok())
        .unwrap_or(default)
        .saturating_mul(1024 * 1024)
}

static CACHE: OnceLock<Option<Cache>> = OnceLock::new();

/// The cache, once, for the process. An absent or invalid directory and an
/// unknown mode disable it without further work.
pub(crate) fn cache() -> Option<&'static Cache> {
    CACHE.get_or_init(|| {
        let mode = match std::env::var_os("VICTORY_TEXTURE_CACHE_MODE").as_ref().and_then(|v| v.to_str()) {
            Some("record") => Mode::Record,
            Some("read") => Mode::Read,
            _ => Mode::Off,
        };
        if mode == Mode::Off {
            return None;
        }
        let Some(dir) = std::env::var_os("VICTORY_TEXTURE_CACHE_DIR") else {
            return None;
        };
        let dir = PathBuf::from(dir);
        if dir.as_os_str().is_empty() {
            return None;
        }
        let max_disk = env_bytes("VICTORY_TEXTURE_CACHE_MAX_MB", 512);
        let max_ram = env_bytes("VICTORY_TEXTURE_CACHE_RAM_MB", 32);
        let (tx, rx) = mpsc::sync_channel(64);
        let worker_dir = dir.clone();
        let worker = std::thread::Builder::new()
            .name("victory-texcache".into())
            .spawn(move || run_worker(worker_dir, max_disk, rx));
        if worker.is_err() {
            return None;
        }
        Some(Cache {
            mode,
            dir,
            max_disk,
            max_ram,
            tx,
            loaded: Mutex::new(HashMap::new()),
            ram: AtomicU64::new(0),
            asked: Mutex::new(HashSet::new()),
        })
    })
    .as_ref()
}

fn run_worker(dir: PathBuf, max_disk: u64, rx: mpsc::Receiver<Job>) {
    let _ = std::fs::create_dir_all(&dir);
    let mut disk = std::fs::read_dir(&dir)
        .ok()
        .map(|entries| {
            entries.filter_map(Result::ok).filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()
        })
        .unwrap_or(0);
    while let Ok(job) = rx.recv() {
        match job {
            Job::Record { key, bytes } => {
                let len = bytes.len() as u64;
                if disk + len > max_disk {
                    Stats::add(&STATS.busy_drops, 1);
                    continue;
                }
                let final_path = dir.join(format!("{}.vtc", key.name()));
                let temp_path = dir.join(format!(".{}-{}.tmp", key.name(), std::process::id()));
                let written = std::fs::write(&temp_path, &bytes)
                    .and_then(|()| std::fs::rename(&temp_path, &final_path))
                    .is_ok();
                if !written {
                    let _ = std::fs::remove_file(&temp_path);
                    Stats::add(&STATS.busy_drops, 1);
                    continue;
                }
                disk += len;
                Stats::add(&STATS.records, 1);
                Stats::add(&STATS.recorded_bytes, len);
            }
            Job::Read { key } => {
                let Ok(bytes) = std::fs::read(dir.join(format!("{}.vtc", key.name()))) else {
                    continue;
                };
                let Some(entry) = Entry::parse(key, bytes) else {
                    continue;
                };
                // `cache()` is initialised before the worker starts, but a
                // late reply must not spin if the process is tearing down.
                let Some(cache) = cache() else { continue };
                let len = entry.packed.len() as u64;
                if len > cache.max_ram {
                    continue;
                }
                let mut loaded = cache.loaded.lock().unwrap_or_else(|e| e.into_inner());
                if cache.ram.load(Ordering::Relaxed) + len > cache.max_ram {
                    loaded.clear();
                    cache.ram.store(0, Ordering::Relaxed);
                }
                cache.ram.fetch_add(len, Ordering::Relaxed);
                loaded.insert(key, Arc::new(entry));
                Stats::add(&STATS.prefetches, 1);
            }
        }
    }
}

impl Cache {
    /// A hit is a copy from the in-RAM verified entry into staging, never a
    /// disk read on this thread. A miss queues one prefetch for later use.
    pub(crate) fn take(&self, key: Key, staging: &mut [u8], live: &[Sub]) -> bool {
        if self.mode != Mode::Read {
            return false;
        }
        let hit = {
            let loaded = self.loaded.lock().unwrap_or_else(|e| e.into_inner());
            loaded.get(&key).is_some_and(|entry| entry.fill(staging, live))
        };
        if hit {
            let bytes: u64 = live.iter().map(|sub| sub.packed_len().unwrap_or(0) as u64).sum();
            Stats::add(&STATS.hits, 1);
            Stats::add(&STATS.hit_bytes, bytes);
            self.asked.lock().unwrap_or_else(|e| e.into_inner()).remove(&key);
            return true;
        }
        Stats::add(&STATS.misses, 1);
        let first_ask = self.asked.lock().unwrap_or_else(|e| e.into_inner()).insert(key);
        if first_ask {
            if self.tx.try_send(Job::Read { key }).is_err() {
                Stats::add(&STATS.busy_drops, 1);
                self.asked.lock().unwrap_or_else(|e| e.into_inner()).remove(&key);
            }
        }
        false
    }

    /// Queues a verified conversion for publication. `packed` is an owned
    /// snapshot: the mapped upload buffer and the source read buffer are both
    /// borrowed and must not outlive this call.
    pub(crate) fn save(&self, key: Key, source_hash: &[u8; 32], meta_hash: &[u8; 32], subs: &[Sub], packed: &[u8]) {
        if self.mode != Mode::Record || packed.is_empty() {
            return;
        }
        let bytes = encode(key, source_hash, meta_hash, subs, packed);
        if self.tx.try_send(Job::Record { key, bytes }).is_err() {
            Stats::add(&STATS.busy_drops, 1);
        }
    }

    pub(crate) fn usable(&self) -> bool {
        self.mode != Mode::Off
    }

    /// Record mode can keep an owned snapshot of the converted rows without
    /// reading them back out of mapped upload memory.
    pub(crate) fn recording(&self) -> bool {
        self.mode == Mode::Record
    }
}

/// A one-line experiment receipt for logs. Counters are non-zero only when
/// the opt-in mode is on, apart from zero-upload reuse which the texture
/// upload path already performs.
pub(crate) fn receipt() -> String {
    let Some(cache) = cache() else {
        return "texture cache: off".to_owned();
    };
    format!(
        "texture cache ({:?}, {}, {} MiB disk cap, {} MiB RAM cap): hits {} misses {} prefetched {} records {} MB {} hit MB {} busy {} zero-upload reuse {}",
        cache.mode,
        cache.dir.display(),
        cache.max_disk >> 20,
        cache.max_ram >> 20,
        STATS.hits.load(Ordering::Relaxed),
        STATS.misses.load(Ordering::Relaxed),
        STATS.prefetches.load(Ordering::Relaxed),
        STATS.records.load(Ordering::Relaxed),
        STATS.recorded_bytes.load(Ordering::Relaxed) >> 20,
        STATS.hit_bytes.load(Ordering::Relaxed) >> 20,
        STATS.busy_drops.load(Ordering::Relaxed),
        STATS.zero_upload_reuse.load(Ordering::Relaxed),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(seed: u8) -> Key {
        Key([seed; 32])
    }

    fn sub() -> Sub {
        Sub {
            mip: 2,
            slice: 0,
            offset: 0x100,
            row_bytes: 16,
            row_pitch: 32,
            rows: 3,
            depth: 1,
            format: 28,
            width: 64,
            height: 12,
        }
    }

    #[test]
    fn round_trip_repacks_a_different_row_pitch() {
        let (k, source, meta) = identity(b"the source bytes", b"the metadata", None);
        let s = sub();
        let packed: Vec<u8> = (0..48u8).collect();
        let bytes = encode(k, &source, &meta, &[s], &packed);
        let entry = Entry::parse(k, bytes).unwrap();
        // A staging buffer with twice the pitch of the recorded one.
        let mut staging = vec![0xeeu8; 0x100 + 64 * 3];
        let live = Sub { row_pitch: 64, ..s };
        assert!(entry.fill(&mut staging, &[live]));
        for row in 0..3 {
            assert_eq!(&staging[0x100 + row * 64..0x100 + row * 64 + 16], &packed[row * 16..row * 16 + 16]);
        }
        assert_eq!(staging[0x100 + 16], 0xee);
    }

    #[test]
    fn identity_keys_on_source_and_metadata() {
        let (a, _, _) = identity(b"one", b"meta", None);
        let (b, _, _) = identity(b"two", b"meta", None);
        let (c, _, _) = identity(b"one", b"other meta", None);
        assert_ne!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn corrupt_and_truncated_entries_are_misses() {
        let (k, source, meta) = identity(b"source", b"meta", None);
        let bytes = encode(k, &source, &meta, &[sub()], &[1, 2, 3, 4]);
        assert!(Entry::parse(k, bytes[..bytes.len() - 1].to_vec()).is_none());
        let mut flipped = bytes.clone();
        flipped[FIXED + 2] ^= 0xff;
        assert!(Entry::parse(k, flipped).is_none());
        let mut wrong_key = bytes.clone();
        wrong_key[8] ^= 0xff;
        assert!(Entry::parse(k, wrong_key).is_none());
        assert!(Entry::parse(key(9), vec![0; FIXED]).is_none());
        let mut deep = bytes;
        // The depth word of the first subresource table row.
        deep[FIXED + 28..FIXED + 32].copy_from_slice(&2u32.to_le_bytes());
        assert!(Entry::parse(k, deep).is_none());
    }

    #[test]
    fn a_wrong_live_subresource_does_not_fill_staging() {
        let (k, source, meta) = identity(b"source", b"meta", None);
        let s = sub();
        let entry = Entry::parse(k, encode(k, &source, &meta, &[s], &[7; 48])).unwrap();
        let mut staging = vec![0; 0x300];
        assert!(!entry.fill(&mut staging, &[Sub { mip: 1, ..s }]));
        assert!(!entry.fill(&mut staging, &[Sub { format: 71, ..s }]));
        assert!(!entry.fill(&mut staging, &[Sub { row_bytes: 8, ..s }]));
    }
}
