//! Direct-I/O, page-aligned, multi-threaded flash KV cache pool for edge & mobile LLM inference.
//!
//! Designed around empirical UFS 3.1 / NVMe characteristics:
//! - Bypasses OS page cache (`O_DIRECT` on Linux/Android, `F_NOCACHE` on Darwin,
//!   `FILE_FLAG_NO_BUFFERING` on Windows) so multi-hundred-MB KV states do not
//!   evict active memory or trigger Android LMK / iOS Jetsam.
//! - Uses a pre-allocated contiguous pool file with a ring-buffer allocator to
//!   avoid filesystem metadata storms and random-write fragmentation.
//! - Splits payloads into 4 KiB-aligned chunks (default 1 MiB) and dispatches
//!   parallel positional reads (`pread` / `seek_read`) across worker threads.
//! - Uses `XXH3-64` for fast non-cryptographic integrity verification (avoiding
//!   SHA-256 becoming a CPU bottleneck on 100+ MB flash reads).

use anyhow::{Context, Result, ensure};
use std::{
    alloc::{Layout, alloc_zeroed, dealloc},
    collections::HashMap,
    ffi::CStr,
    fs::{File, OpenOptions},
    io::Write,
    os::raw::{c_char, c_int},
    path::{Path, PathBuf},
    ptr::NonNull,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

#[cfg(unix)]
use std::os::unix::fs::FileExt;
#[cfg(windows)]
use std::os::windows::fs::{FileExt, OpenOptionsExt};

pub const PAGE_ALIGN: usize = 4096;
pub const DEFAULT_CHUNK_BYTES: usize = 1024 * 1024; // 1 MiB
pub const DEFAULT_THREADS: usize = 4;
const INDEX_MAGIC: &[u8; 8] = b"MKVIDX01";
const INDEX_RECORD_BYTES: usize = 32 + 8 + 8 + 8 + 8 + 8; // key(32)+offset(8)+logical(8)+aligned(8)+gen(8)+checksum(8)

/// Policy configuration for UFS/NVMe write-budget & thermal admission control.
#[derive(Clone, Copy, Debug)]
pub struct WriteBudgetConfig {
    /// Minimum token count required before persisting a KV state (below this, recomputation is cheaper).
    pub min_tokens_to_persist: usize,
    /// Sustained write budget in bytes/sec (0 = unlimited).
    pub write_budget_bps: u64,
    /// Maximum burst capacity of the write token bucket in bytes.
    pub max_bucket_bytes: u64,
    /// Optional thermal ceiling in millidegrees Celsius (e.g. 43_000 = 43.0 C).
    pub thermal_ceiling_mc: Option<i32>,
}

impl Default for WriteBudgetConfig {
    fn default() -> Self {
        Self {
            min_tokens_to_persist: 512,
            write_budget_bps: 48 * 1024 * 1024, // 48 MB/s sustained
            max_bucket_bytes: 160 * 1024 * 1024, // 160 MB burst
            thermal_ceiling_mc: Some(43_000),
        }
    }
}

/// Decision returned by the write-budget & thermal admission controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionDecision {
    Admit,
    SkipTooShort,
    SkipBudgetExceeded,
    SkipThermalThrottle,
}

/// 4 KiB-aligned buffer required for `O_DIRECT` / `FILE_FLAG_NO_BUFFERING`.
pub struct AlignedBuf {
    ptr: NonNull<u8>,
    layout: Layout,
}

unsafe impl Send for AlignedBuf {}
unsafe impl Sync for AlignedBuf {}

impl AlignedBuf {
    /// Allocates a zeroed buffer of `len` bytes aligned to `PAGE_ALIGN` (rounded up to 4 KiB).
    pub fn new_zeroed(len: usize) -> Result<Self> {
        let aligned_len = align_up(len.max(PAGE_ALIGN), PAGE_ALIGN);
        let layout = Layout::from_size_align(aligned_len, PAGE_ALIGN)
            .context("invalid aligned buffer layout")?;
        let raw = unsafe { alloc_zeroed(layout) };
        let ptr = NonNull::new(raw).context("failed to allocate aligned buffer")?;
        Ok(Self { ptr, layout })
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.layout.size()
    }

    #[inline]
    pub fn as_slice(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.layout.size()) }
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.layout.size()) }
    }
}

impl Drop for AlignedBuf {
    fn drop(&mut self) {
        unsafe { dealloc(self.ptr.as_ptr(), self.layout) };
    }
}

#[inline]
pub const fn align_up(val: usize, align: usize) -> usize {
    (val + align - 1) & !(align - 1)
}

#[inline]
pub const fn align_up_u64(val: u64, align: u64) -> u64 {
    (val + align - 1) & !(align - 1)
}

#[derive(Clone, Copy, Debug)]
struct KvSlotEntry {
    offset: u64,
    logical_len: usize,
    aligned_len: usize,
    generation: u64,
    checksum: u64,
}

/// Derives a chained 256-bit prefix key from `parent_key` and a token chunk slice.
/// Enables incremental prefix-tree matching across fixed token chunks (e.g. 256/512 tokens).
pub fn derive_prefix_chunk_key(parent_key: &[u8; 32], tokens: &[i32]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(32 + tokens.len() * 4);
    buf.extend_from_slice(parent_key);
    for &t in tokens {
        buf.extend_from_slice(&t.to_le_bytes());
    }
    let mut out = [0u8; 32];
    for lane in 0..4u64 {
        buf.push((lane as u8).wrapping_add(0xA5));
        let h = xxh3_64(&buf);
        buf.pop();
        out[(lane as usize) * 8..((lane as usize) + 1) * 8].copy_from_slice(&h.to_le_bytes());
    }
    out
}

#[derive(Debug)]
struct PoolAllocator {
    cursor: u64,
    generation: u64,
    entries: HashMap<[u8; 32], KvSlotEntry>,
    bucket_tokens_bytes: f64,
    last_refill: std::time::Instant,
}

/// Statistics snapshot for observability and benchmarking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FlashKvStats {
    pub pool_bytes: u64,
    pub active_entries: usize,
    pub active_bytes: u64,
    pub direct_io_enabled: bool,
    pub bytes_written: u64,
    pub bytes_read: u64,
    pub evictions: u64,
    pub skipped_short: u64,
    pub skipped_budget: u64,
    pub skipped_thermal: u64,
}

/// Thread-safe, zero-page-cache KV cache pool backed by a pre-allocated file.
pub struct FlashKvPool {
    path: PathBuf,
    index_path: PathBuf,
    file: File,
    pool_bytes: u64,
    chunk_bytes: usize,
    threads: usize,
    direct_io: bool,
    budget: WriteBudgetConfig,
    state: Mutex<PoolAllocator>,
    bytes_written: AtomicU64,
    bytes_read: AtomicU64,
    evictions: AtomicU64,
    skipped_short: AtomicU64,
    skipped_budget: AtomicU64,
    skipped_thermal: AtomicU64,
}

impl FlashKvPool {
    /// Opens or creates a pre-allocated KV pool file at `path`.
    ///
    /// `pool_bytes` is rounded up to `PAGE_ALIGN`. `chunk_bytes` is clamped to a
    /// multiple of `PAGE_ALIGN` (default 1 MiB).
    pub fn open(
        path: impl AsRef<Path>,
        pool_bytes: u64,
        chunk_bytes: usize,
        threads: usize,
    ) -> Result<Self> {
        Self::open_with_budget(path, pool_bytes, chunk_bytes, threads, WriteBudgetConfig::default())
    }

    /// Opens or creates a pre-allocated KV pool with explicit write-budget & thermal policy,
    /// reloading any valid persisted index from `<path>.idx`.
    pub fn open_with_budget(
        path: impl AsRef<Path>,
        pool_bytes: u64,
        chunk_bytes: usize,
        threads: usize,
        budget: WriteBudgetConfig,
    ) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let index_path = PathBuf::from(format!("{}.idx", path.display()));
        let pool_bytes = align_up_u64(pool_bytes.max(PAGE_ALIGN as u64), PAGE_ALIGN as u64);
        let chunk_bytes = align_up(chunk_bytes.max(PAGE_ALIGN), PAGE_ALIGN);
        let threads = threads.max(1);

        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create parent directory for {}", path.display()))?;
        }

        preallocate_file(&path, pool_bytes)?;
        let (file, direct_io) = open_direct_file(&path)?;

        let (cursor, generation, entries) = load_index(&index_path, pool_bytes).unwrap_or_else(|| {
            (0, 1, HashMap::new())
        });

        Ok(Self {
            path,
            index_path,
            file,
            pool_bytes,
            chunk_bytes,
            threads,
            direct_io,
            budget,
            state: Mutex::new(PoolAllocator {
                cursor,
                generation,
                entries,
                bucket_tokens_bytes: budget.max_bucket_bytes as f64,
                last_refill: std::time::Instant::now(),
            }),
            bytes_written: AtomicU64::new(0),
            bytes_read: AtomicU64::new(0),
            evictions: AtomicU64::new(0),
            skipped_short: AtomicU64::new(0),
            skipped_budget: AtomicU64::new(0),
            skipped_thermal: AtomicU64::new(0),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn direct_io_enabled(&self) -> bool {
        self.direct_io
    }

    /// Evaluates whether a KV state of `token_count` and `payload_bytes` should be
    /// admitted to flash under the write-budget and thermal policy.
    pub fn check_admission(
        &self,
        token_count: usize,
        payload_bytes: usize,
        temp_mc: Option<i32>,
    ) -> AdmissionDecision {
        if token_count < self.budget.min_tokens_to_persist {
            self.skipped_short.fetch_add(1, Ordering::Relaxed);
            return AdmissionDecision::SkipTooShort;
        }
        if let (Some(ceiling), Some(curr)) = (self.budget.thermal_ceiling_mc, temp_mc)
            && curr >= ceiling
        {
            self.skipped_thermal.fetch_add(1, Ordering::Relaxed);
            return AdmissionDecision::SkipThermalThrottle;
        }
        if self.budget.write_budget_bps == 0 {
            return AdmissionDecision::Admit;
        }
        let mut st = self.state.lock().expect("flash kv mutex poisoned");
        let now = std::time::Instant::now();
        let dt = now.duration_since(st.last_refill).as_secs_f64();
        st.last_refill = now;
        st.bucket_tokens_bytes = (st.bucket_tokens_bytes
            + dt * (self.budget.write_budget_bps as f64))
            .min(self.budget.max_bucket_bytes as f64);

        let cost = align_up(payload_bytes, PAGE_ALIGN) as f64;
        if st.bucket_tokens_bytes < cost {
            self.skipped_budget.fetch_add(1, Ordering::Relaxed);
            return AdmissionDecision::SkipBudgetExceeded;
        }
        st.bucket_tokens_bytes -= cost;
        AdmissionDecision::Admit
    }

    /// Writes `data` only if admitted by the write-budget & thermal controller.
    pub fn put_admitted(
        &self,
        key: [u8; 32],
        token_count: usize,
        data: &[u8],
        temp_mc: Option<i32>,
    ) -> Result<AdmissionDecision> {
        let decision = self.check_admission(token_count, data.len(), temp_mc);
        if decision == AdmissionDecision::Admit {
            self.put(key, data)?;
        }
        Ok(decision)
    }

    /// Returns the number of contiguous prefix chunks present in the index.
    pub fn match_prefix_chain(&self, chunk_keys: &[[u8; 32]]) -> usize {
        let st = self.state.lock().expect("flash kv mutex poisoned");
        let mut matched = 0;
        for key in chunk_keys {
            if st.entries.contains_key(key) {
                matched += 1;
            } else {
                break;
            }
        }
        matched
    }

    /// Atomically persists the in-memory index to `<pool_path>.idx` for restart recovery.
    pub fn flush_index(&self) -> Result<()> {
        let snapshot: (u64, u64, Vec<([u8; 32], KvSlotEntry)>) = {
            let st = self.state.lock().expect("flash kv mutex poisoned");
            (
                st.cursor,
                st.generation,
                st.entries.iter().map(|(k, v)| (*k, *v)).collect(),
            )
        };
        save_index(&self.index_path, snapshot.0, snapshot.1, &snapshot.2)
    }

    /// Writes `data` under `key` into the ring-buffer pool using aligned direct I/O.
    pub fn put(&self, key: [u8; 32], data: &[u8]) -> Result<()> {
        ensure!(!data.is_empty(), "KV payload cannot be empty");
        let aligned_len = align_up(data.len(), PAGE_ALIGN);
        ensure!(
            (aligned_len as u64) <= self.pool_bytes,
            "KV payload ({aligned_len} B) exceeds pool size ({} B)",
            self.pool_bytes
        );

        let mut aligned = AlignedBuf::new_zeroed(aligned_len)?;
        aligned.as_mut_slice()[..data.len()].copy_from_slice(data);
        let checksum = xxh3_64(data);

        let (offset, generation) = {
            let mut st = self.state.lock().expect("flash kv mutex poisoned");
            if st.cursor + (aligned_len as u64) > self.pool_bytes {
                st.cursor = 0;
            }
            let start = st.cursor;
            let end = start + (aligned_len as u64);
            st.cursor = end;
            let gen_id = st.generation;
            st.generation += 1;

            let before = st.entries.len();
            st.entries.retain(|existing_key, entry| {
                if *existing_key == key {
                    return false;
                }
                let e_start = entry.offset;
                let e_end = entry.offset + (entry.aligned_len as u64);
                // Keep only entries whose byte range does not overlap [start, end).
                e_end <= start || e_start >= end
            });
            let removed = before.saturating_sub(st.entries.len());
            if removed > 0 {
                self.evictions.fetch_add(removed as u64, Ordering::Relaxed);
            }
            (start, gen_id)
        };

        self.parallel_write(offset, &aligned.as_slice()[..aligned_len])?;
        self.bytes_written
            .fetch_add(aligned_len as u64, Ordering::Relaxed);

        let mut st = self.state.lock().expect("flash kv mutex poisoned");
        st.entries.insert(
            key,
            KvSlotEntry {
                offset,
                logical_len: data.len(),
                aligned_len,
                generation,
                checksum,
            },
        );
        Ok(())
    }

    /// Reads the KV payload for `key` into a newly allocated `AlignedBuf` and returns
    /// `(buffer, logical_len)`, or `None` if absent/evicted.
    pub fn get(&self, key: &[u8; 32]) -> Result<Option<(AlignedBuf, usize)>> {
        let entry = {
            let st = self.state.lock().expect("flash kv mutex poisoned");
            match st.entries.get(key) {
                Some(e) => *e,
                None => return Ok(None),
            }
        };

        let mut buf = AlignedBuf::new_zeroed(entry.aligned_len)?;
        self.parallel_read(entry.offset, &mut buf.as_mut_slice()[..entry.aligned_len])?;
        self.bytes_read
            .fetch_add(entry.aligned_len as u64, Ordering::Relaxed);

        // Re-check generation to ensure the slot was not overwritten mid-read.
        {
            let st = self.state.lock().expect("flash kv mutex poisoned");
            match st.entries.get(key) {
                Some(curr) if curr.generation == entry.generation => {}
                _ => return Ok(None),
            }
        }

        let payload = &buf.as_slice()[..entry.logical_len];
        let checksum = xxh3_64(payload);
        ensure!(
            checksum == entry.checksum,
            "flash KV XXH3-64 checksum mismatch for key"
        );

        Ok(Some((buf, entry.logical_len)))
    }

    /// Reads the KV payload directly into caller-provided 4 KiB-aligned `out_buf`.
    /// Returns `Ok(Some(logical_len))` on hit, `Ok(None)` on miss.
    pub fn get_into(&self, key: &[u8; 32], out_buf: &mut AlignedBuf) -> Result<Option<usize>> {
        let entry = {
            let st = self.state.lock().expect("flash kv mutex poisoned");
            match st.entries.get(key) {
                Some(e) => *e,
                None => return Ok(None),
            }
        };
        ensure!(
            out_buf.len() >= entry.aligned_len,
            "output buffer ({}) smaller than aligned KV size ({})",
            out_buf.len(),
            entry.aligned_len
        );

        self.parallel_read(
            entry.offset,
            &mut out_buf.as_mut_slice()[..entry.aligned_len],
        )?;
        self.bytes_read
            .fetch_add(entry.aligned_len as u64, Ordering::Relaxed);

        {
            let st = self.state.lock().expect("flash kv mutex poisoned");
            match st.entries.get(key) {
                Some(curr) if curr.generation == entry.generation => {}
                _ => return Ok(None),
            }
        }

        let checksum = xxh3_64(&out_buf.as_slice()[..entry.logical_len]);
        ensure!(
            checksum == entry.checksum,
            "flash KV XXH3-64 checksum mismatch for key"
        );
        Ok(Some(entry.logical_len))
    }

    pub fn stats(&self) -> FlashKvStats {
        let st = self.state.lock().expect("flash kv mutex poisoned");
        let active_bytes = st.entries.values().map(|e| e.aligned_len as u64).sum();
        FlashKvStats {
            pool_bytes: self.pool_bytes,
            active_entries: st.entries.len(),
            active_bytes,
            direct_io_enabled: self.direct_io,
            bytes_written: self.bytes_written.load(Ordering::Relaxed),
            bytes_read: self.bytes_read.load(Ordering::Relaxed),
            evictions: self.evictions.load(Ordering::Relaxed),
            skipped_short: self.skipped_short.load(Ordering::Relaxed),
            skipped_budget: self.skipped_budget.load(Ordering::Relaxed),
            skipped_thermal: self.skipped_thermal.load(Ordering::Relaxed),
        }
    }

    fn parallel_read(&self, base_offset: u64, dst: &mut [u8]) -> Result<()> {
        if self.threads <= 1 || dst.len() <= self.chunk_bytes {
            return read_exact_at(&self.file, dst, base_offset);
        }

        let n_chunks = dst.len().div_ceil(self.chunk_bytes);
        let workers = self.threads.min(n_chunks);
        let chunk_size = align_up(dst.len().div_ceil(workers), PAGE_ALIGN);

        std::thread::scope(|s| {
            let mut handles = Vec::with_capacity(workers);
            let mut offset = base_offset;
            for slice in dst.chunks_mut(chunk_size) {
                let off = offset;
                offset += slice.len() as u64;
                handles.push(s.spawn(move || read_exact_at(&self.file, slice, off)));
            }
            for h in handles {
                h.join().expect("flash kv read worker panicked")?;
            }
            Ok(())
        })
    }

    fn parallel_write(&self, base_offset: u64, src: &[u8]) -> Result<()> {
        if self.threads <= 1 || src.len() <= self.chunk_bytes {
            return write_exact_at(&self.file, src, base_offset);
        }

        let n_chunks = src.len().div_ceil(self.chunk_bytes);
        let workers = self.threads.min(n_chunks);
        let chunk_size = align_up(src.len().div_ceil(workers), PAGE_ALIGN);

        std::thread::scope(|s| {
            let mut handles = Vec::with_capacity(workers);
            let mut offset = base_offset;
            for slice in src.chunks(chunk_size) {
                let off = offset;
                offset += slice.len() as u64;
                handles.push(s.spawn(move || write_exact_at(&self.file, slice, off)));
            }
            for h in handles {
                h.join().expect("flash kv write worker panicked")?;
            }
            Ok(())
        })
    }
}

fn preallocate_file(path: &Path, size: u64) -> Result<()> {
    let existing = std::fs::metadata(path).ok().map(|m| m.len());
    if existing == Some(size) {
        return Ok(());
    }
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)
        .with_context(|| format!("create pool file {}", path.display()))?;

    // Write contiguous blocks so the filesystem allocates real extents upfront
    // rather than leaving sparse holes that fragment on first write.
    let block = vec![0u8; DEFAULT_CHUNK_BYTES.min(size as usize)];
    let mut remaining = size;
    while remaining > 0 {
        let n = (remaining as usize).min(block.len());
        file.write_all(&block[..n])?;
        remaining -= n as u64;
    }
    file.sync_all()?;
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn open_direct_file(path: &Path) -> Result<(File, bool)> {
    use std::os::unix::fs::OpenOptionsExt;
    match OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_DIRECT)
        .open(path)
    {
        Ok(f) => Ok((f, true)),
        Err(_) => {
            let f = OpenOptions::new()
                .read(true)
                .write(true)
                .open(path)
                .with_context(|| format!("open pool file {}", path.display()))?;
            Ok((f, false))
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
fn open_direct_file(path: &Path) -> Result<(File, bool)> {
    use std::os::unix::io::AsRawFd;
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .with_context(|| format!("open pool file {}", path.display()))?;
    let rc = unsafe { libc::fcntl(f.as_raw_fd(), libc::F_NOCACHE, 1) };
    Ok((f, rc == 0))
}

impl Drop for FlashKvPool {
    fn drop(&mut self) {
        let _ = self.flush_index();
    }
}

fn save_index(
    index_path: &Path,
    cursor: u64,
    generation: u64,
    entries: &[([u8; 32], KvSlotEntry)],
) -> Result<()> {
    let mut body = Vec::with_capacity(32 + entries.len() * INDEX_RECORD_BYTES);
    body.extend_from_slice(INDEX_MAGIC);
    body.extend_from_slice(&cursor.to_le_bytes());
    body.extend_from_slice(&generation.to_le_bytes());
    body.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    for (key, entry) in entries {
        body.extend_from_slice(key);
        body.extend_from_slice(&entry.offset.to_le_bytes());
        body.extend_from_slice(&(entry.logical_len as u64).to_le_bytes());
        body.extend_from_slice(&(entry.aligned_len as u64).to_le_bytes());
        body.extend_from_slice(&entry.generation.to_le_bytes());
        body.extend_from_slice(&entry.checksum.to_le_bytes());
    }
    let crc = xxh3_64(&body);
    body.extend_from_slice(&crc.to_le_bytes());

    let tmp = PathBuf::from(format!("{}.tmp", index_path.display()));
    {
        let mut f = File::create(&tmp)?;
        f.write_all(&body)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, index_path)?;
    Ok(())
}

fn load_index(
    index_path: &Path,
    pool_bytes: u64,
) -> Option<(u64, u64, HashMap<[u8; 32], KvSlotEntry>)> {
    let data = std::fs::read(index_path).ok()?;
    if data.len() < 40 {
        return None;
    }
    let (body, tail) = data.split_at(data.len() - 8);
    if &body[..8] != INDEX_MAGIC {
        return None;
    }
    let expected_crc = u64::from_le_bytes(tail.try_into().ok()?);
    if xxh3_64(body) != expected_crc {
        return None;
    }
    let cursor = u64::from_le_bytes(body[8..16].try_into().ok()?);
    let generation = u64::from_le_bytes(body[16..24].try_into().ok()?);
    let count = u64::from_le_bytes(body[24..32].try_into().ok()?) as usize;
    if body.len() != 32 + count * INDEX_RECORD_BYTES || cursor > pool_bytes {
        return None;
    }
    let mut entries = HashMap::with_capacity(count);
    let mut pos = 32;
    for _ in 0..count {
        let mut key = [0u8; 32];
        key.copy_from_slice(&body[pos..pos + 32]);
        let offset = u64::from_le_bytes(body[pos + 32..pos + 40].try_into().ok()?);
        let logical_len = u64::from_le_bytes(body[pos + 40..pos + 48].try_into().ok()?) as usize;
        let aligned_len = u64::from_le_bytes(body[pos + 48..pos + 56].try_into().ok()?) as usize;
        let gen_id = u64::from_le_bytes(body[pos + 56..pos + 64].try_into().ok()?);
        let checksum = u64::from_le_bytes(body[pos + 64..pos + 72].try_into().ok()?);
        pos += INDEX_RECORD_BYTES;
        if offset + (aligned_len as u64) <= pool_bytes && logical_len <= aligned_len {
            entries.insert(
                key,
                KvSlotEntry {
                    offset,
                    logical_len,
                    aligned_len,
                    generation: gen_id,
                    checksum,
                },
            );
        }
    }
    Some((cursor, generation.max(1), entries))
}

#[cfg(windows)]
fn open_direct_file(path: &Path) -> Result<(File, bool)> {
    const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;
    match OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING)
        .open(path)
    {
        Ok(f) => Ok((f, true)),
        Err(_) => {
            let f = OpenOptions::new()
                .read(true)
                .write(true)
                .open(path)
                .with_context(|| format!("open pool file {}", path.display()))?;
            Ok((f, false))
        }
    }
}

#[cfg(unix)]
fn read_exact_at(file: &File, mut buf: &mut [u8], mut offset: u64) -> Result<()> {
    while !buf.is_empty() {
        let n = file.read_at(buf, offset)?;
        ensure!(n > 0, "unexpected EOF reading flash KV pool at {offset}");
        buf = &mut buf[n..];
        offset += n as u64;
    }
    Ok(())
}

#[cfg(unix)]
fn write_exact_at(file: &File, mut buf: &[u8], mut offset: u64) -> Result<()> {
    while !buf.is_empty() {
        let n = file.write_at(buf, offset)?;
        ensure!(n > 0, "short write on flash KV pool at {offset}");
        buf = &buf[n..];
        offset += n as u64;
    }
    Ok(())
}

#[cfg(windows)]
fn read_exact_at(file: &File, mut buf: &mut [u8], mut offset: u64) -> Result<()> {
    while !buf.is_empty() {
        let n = file.seek_read(buf, offset)?;
        ensure!(n > 0, "unexpected EOF reading flash KV pool at {offset}");
        buf = &mut buf[n..];
        offset += n as u64;
    }
    Ok(())
}

#[cfg(windows)]
fn write_exact_at(file: &File, mut buf: &[u8], mut offset: u64) -> Result<()> {
    while !buf.is_empty() {
        let n = file.seek_write(buf, offset)?;
        ensure!(n > 0, "short write on flash KV pool at {offset}");
        buf = &buf[n..];
        offset += n as u64;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// C ABI for direct integration with llama.cpp / ik_llama.cpp / MNN
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_flash_kv_open(
    path: *const c_char,
    pool_bytes: u64,
    chunk_bytes: usize,
    threads: usize,
) -> *mut FlashKvPool {
    if path.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(cstr) = unsafe { CStr::from_ptr(path) }.to_str() else {
        return std::ptr::null_mut();
    };
    match FlashKvPool::open(cstr, pool_bytes, chunk_bytes, threads) {
        Ok(pool) => Box::into_raw(Box::new(pool)),
        Err(_) => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_flash_kv_put(
    pool: *mut FlashKvPool,
    key_32: *const u8,
    data: *const u8,
    len: usize,
) -> c_int {
    if pool.is_null() || key_32.is_null() || data.is_null() || len == 0 {
        return -1;
    }
    let pool = unsafe { &*pool };
    let mut key = [0u8; 32];
    unsafe { std::ptr::copy_nonoverlapping(key_32, key.as_mut_ptr(), 32) };
    let slice = unsafe { std::slice::from_raw_parts(data, len) };
    if pool.put(key, slice).is_ok() { 0 } else { -2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_flash_kv_get(
    pool: *mut FlashKvPool,
    key_32: *const u8,
    out_buf: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> c_int {
    if pool.is_null() || key_32.is_null() || out_buf.is_null() || out_len.is_null() {
        return -1;
    }
    let pool = unsafe { &*pool };
    let mut key = [0u8; 32];
    unsafe { std::ptr::copy_nonoverlapping(key_32, key.as_mut_ptr(), 32) };
    match pool.get(&key) {
        Ok(Some((buf, len))) => {
            if len > out_cap {
                return -3;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(buf.as_slice().as_ptr(), out_buf, len);
                *out_len = len;
            }
            0
        }
        Ok(None) => 1, // cache miss
        Err(_) => -2,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_flash_kv_close(pool: *mut FlashKvPool) {
    if !pool.is_null() {
        unsafe { drop(Box::from_raw(pool)) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_flash_kv_open_with_budget(
    path: *const c_char,
    pool_bytes: u64,
    chunk_bytes: usize,
    threads: usize,
    min_tokens: usize,
    budget_bps: u64,
    thermal_ceiling_mc: i32,
) -> *mut FlashKvPool {
    if path.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(cstr) = unsafe { CStr::from_ptr(path) }.to_str() else {
        return std::ptr::null_mut();
    };
    let cfg = WriteBudgetConfig {
        min_tokens_to_persist: min_tokens,
        write_budget_bps: budget_bps,
        max_bucket_bytes: (budget_bps * 3).max(64 * 1024 * 1024),
        thermal_ceiling_mc: if thermal_ceiling_mc > 0 {
            Some(thermal_ceiling_mc)
        } else {
            None
        },
    };
    match FlashKvPool::open_with_budget(cstr, pool_bytes, chunk_bytes, threads, cfg) {
        Ok(pool) => Box::into_raw(Box::new(pool)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Returns 0 = Admit, 1 = SkipTooShort, 2 = SkipBudgetExceeded, 3 = SkipThermalThrottle, -1 = error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_flash_kv_should_admit(
    pool: *mut FlashKvPool,
    token_count: usize,
    payload_bytes: usize,
    temp_mc: i32,
) -> c_int {
    if pool.is_null() {
        return -1;
    }
    let pool = unsafe { &*pool };
    let temp = if temp_mc > 0 { Some(temp_mc) } else { None };
    match pool.check_admission(token_count, payload_bytes, temp) {
        AdmissionDecision::Admit => 0,
        AdmissionDecision::SkipTooShort => 1,
        AdmissionDecision::SkipBudgetExceeded => 2,
        AdmissionDecision::SkipThermalThrottle => 3,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_flash_kv_flush_index(pool: *mut FlashKvPool) -> c_int {
    if pool.is_null() {
        return -1;
    }
    let pool = unsafe { &*pool };
    if pool.flush_index().is_ok() { 0 } else { -2 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_pool_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("mocon_flash_kv_{name}_{nanos}.bin"))
    }

    fn key_for(id: u64) -> [u8; 32] {
        let mut k = [0u8; 32];
        k[..8].copy_from_slice(&id.to_le_bytes());
        k
    }

    #[test]
    fn roundtrip_unaligned_payload_over_direct_io() {
        let path = temp_pool_path("roundtrip");
        let pool = FlashKvPool::open(&path, 16 * 1024 * 1024, 256 * 1024, 4).unwrap();

        // Non-page-aligned size (matches real llama.cpp slot size pattern like 108,121,204).
        let payload: Vec<u8> = (0..1_357_913usize).map(|i| (i % 251) as u8).collect();
        let k = key_for(42);
        pool.put(k, &payload).unwrap();

        let (buf, len) = pool.get(&k).unwrap().expect("expected hit");
        assert_eq!(len, payload.len());
        assert_eq!(&buf.as_slice()[..len], payload.as_slice());

        drop(pool);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn ring_buffer_evicts_overwritten_entries_cleanly() {
        let path = temp_pool_path("ring");
        let pool = FlashKvPool::open(&path, 4 * 1024 * 1024, 256 * 1024, 2).unwrap();

        let chunk = vec![0x5Au8; 1_500_000];
        pool.put(key_for(1), &chunk).unwrap();
        pool.put(key_for(2), &chunk).unwrap();
        // Third write wraps around cursor=0 and overwrites key 1.
        pool.put(key_for(3), &chunk).unwrap();

        assert!(pool.get(&key_for(1)).unwrap().is_none());
        assert!(pool.get(&key_for(2)).unwrap().is_some());
        assert!(pool.get(&key_for(3)).unwrap().is_some());
        assert!(pool.stats().evictions >= 1);

        drop(pool);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn xxh3_64_matches_reference_vectors() {
        assert_eq!(xxh3_64(b""), 0x2d06_8005_38d3_94c2);
        assert_eq!(xxh3_64(b"abc"), 0x78af_5f94_892f_3950);
    }

    #[test]
    fn index_persists_across_reopen_and_prefix_chain_matches() {
        let path = temp_pool_path("persist");
        let k0 = derive_prefix_chunk_key(&[0u8; 32], &[1, 2, 3, 4]);
        let k1 = derive_prefix_chunk_key(&k0, &[5, 6, 7, 8]);
        let k2 = derive_prefix_chunk_key(&k1, &[9, 10, 11, 12]);

        {
            let pool = FlashKvPool::open(&path, 8 * 1024 * 1024, 256 * 1024, 2).unwrap();
            pool.put(k0, &vec![1u8; 65536]).unwrap();
            pool.put(k1, &vec![2u8; 65536]).unwrap();
            assert_eq!(pool.match_prefix_chain(&[k0, k1, k2]), 2);
        }

        // Re-open and verify persisted index recovers k0 and k1 without rewriting.
        let reopened = FlashKvPool::open(&path, 8 * 1024 * 1024, 256 * 1024, 2).unwrap();
        assert_eq!(reopened.match_prefix_chain(&[k0, k1, k2]), 2);
        let (buf, len) = reopened.get(&k1).unwrap().expect("expected persisted hit");
        assert_eq!(len, 65536);
        assert!(buf.as_slice()[..len].iter().all(|&b| b == 2));

        drop(reopened);
        let idx_path = PathBuf::from(format!("{}.idx", path.display()));
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(idx_path);
    }

    #[test]
    fn write_budget_and_thermal_admission_filters_writes() {
        let path = temp_pool_path("budget");
        let cfg = WriteBudgetConfig {
            min_tokens_to_persist: 512,
            write_budget_bps: 1_000_000, // 1 MB/s
            max_bucket_bytes: 2_000_000, // 2 MB burst
            thermal_ceiling_mc: Some(43_000),
        };
        let pool = FlashKvPool::open_with_budget(&path, 8 * 1024 * 1024, 256 * 1024, 2, cfg).unwrap();

        let small = vec![7u8; 1024 * 1024];
        assert_eq!(
            pool.put_admitted(key_for(1), 128, &small, Some(35_000)).unwrap(),
            AdmissionDecision::SkipTooShort
        );
        assert_eq!(
            pool.put_admitted(key_for(2), 1024, &small, Some(44_000)).unwrap(),
            AdmissionDecision::SkipThermalThrottle
        );
        assert_eq!(
            pool.put_admitted(key_for(3), 1024, &small, Some(36_000)).unwrap(),
            AdmissionDecision::Admit
        );
        // Second 1.5 MB write exceeds remaining ~1 MB burst budget.
        let over = vec![8u8; 1_500_000];
        assert_eq!(
            pool.put_admitted(key_for(4), 1024, &over, Some(36_000)).unwrap(),
            AdmissionDecision::SkipBudgetExceeded
        );
        let st = pool.stats();
        assert_eq!(st.skipped_short, 1);
        assert_eq!(st.skipped_thermal, 1);
        assert_eq!(st.skipped_budget, 1);

        drop(pool);
        let idx_path = PathBuf::from(format!("{}.idx", path.display()));
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(idx_path);
    }
}

// ---------------------------------------------------------------------------
// Zero-dependency XXH3-64 implementation (LLVM auto-vectorizable)
// ---------------------------------------------------------------------------

const XXH_PRIME32_1: u64 = 0x9E37_79B1;
const XXH_PRIME32_2: u64 = 0x85EB_CA77;
const XXH_PRIME32_3: u64 = 0xC2B2_AE3D;
const XXH_PRIME64_1: u64 = 0x9E37_79B1_85EB_CA87;
const XXH_PRIME64_2: u64 = 0xC2B2_AE3D_27D4_EB4F;
const XXH_PRIME64_3: u64 = 0x1656_67B1_9E37_79F9;
const XXH_PRIME64_4: u64 = 0x85EB_CA77_C2B2_AE63;
const XXH_PRIME64_5: u64 = 0x27D4_EB2F_1656_67C5;

const XXH3_SECRET: [u8; 192] = [
    0xb8, 0xfe, 0x6c, 0x39, 0x23, 0xa4, 0x4b, 0xbe, 0x7c, 0x01, 0x81, 0x2c, 0xf7, 0x21, 0xad, 0x1c,
    0xde, 0xd4, 0x6d, 0xe9, 0x83, 0x90, 0x97, 0xdb, 0x72, 0x40, 0xa4, 0xa4, 0xb7, 0xb3, 0x67, 0x1f,
    0xcb, 0x79, 0xe6, 0x4e, 0xcc, 0xc0, 0xe5, 0x78, 0x82, 0x5a, 0xd0, 0x7d, 0xcc, 0xff, 0x72, 0x21,
    0xb8, 0x08, 0x46, 0x74, 0xf7, 0x43, 0x24, 0x8e, 0xe0, 0x35, 0x90, 0xe6, 0x81, 0x3a, 0x26, 0x4c,
    0x3c, 0x28, 0x52, 0xbb, 0x91, 0xc3, 0x00, 0xcb, 0x88, 0xd0, 0x65, 0x8b, 0x1b, 0x53, 0x2e, 0xa3,
    0x71, 0x64, 0x48, 0x97, 0xa2, 0x0d, 0xf9, 0x4e, 0x38, 0x19, 0xef, 0x46, 0xa9, 0xde, 0xac, 0xd8,
    0xa8, 0xfa, 0x76, 0x3f, 0xe3, 0x9c, 0x34, 0x3f, 0xf9, 0xdc, 0xbb, 0xc7, 0xc7, 0x0b, 0x4f, 0x1d,
    0x8a, 0x51, 0xe0, 0x4b, 0xcd, 0xb4, 0x59, 0x31, 0xc8, 0x9f, 0x7e, 0xc9, 0xd9, 0x78, 0x73, 0x64,
    0xea, 0xc5, 0xac, 0x83, 0x34, 0xd3, 0xeb, 0xc3, 0xc5, 0x81, 0xa0, 0xff, 0xfa, 0x13, 0x63, 0xeb,
    0x17, 0x0d, 0xdd, 0x51, 0xb7, 0xf0, 0xda, 0x49, 0xd3, 0x16, 0x55, 0x26, 0x29, 0xd4, 0x68, 0x9e,
    0x2b, 0x16, 0xbe, 0x58, 0x7d, 0x47, 0xa1, 0xfc, 0x8f, 0xf8, 0xb8, 0xd1, 0x7a, 0xd0, 0x31, 0xce,
    0x45, 0xcb, 0x3a, 0x8f, 0x95, 0x16, 0x04, 0x28, 0xaf, 0xd7, 0xfb, 0xca, 0xbb, 0x4b, 0x40, 0x7e,
];

#[inline(always)]
fn read_u32_le(b: &[u8]) -> u32 {
    u32::from_le_bytes(b[..4].try_into().unwrap())
}

#[inline(always)]
fn read_u64_le(b: &[u8]) -> u64 {
    u64::from_le_bytes(b[..8].try_into().unwrap())
}

#[inline(always)]
fn xxh64_avalanche(mut h: u64) -> u64 {
    h ^= h >> 33;
    h = h.wrapping_mul(XXH_PRIME64_2);
    h ^= h >> 29;
    h = h.wrapping_mul(XXH_PRIME64_3);
    h ^= h >> 32;
    h
}

#[inline(always)]
fn xxh3_avalanche(mut h: u64) -> u64 {
    h ^= h >> 37;
    h = h.wrapping_mul(0x1656_6791_9E37_79F9);
    h ^= h >> 32;
    h
}

#[inline(always)]
fn rrmxmx(mut h: u64, len: u64) -> u64 {
    h ^= h.rotate_left(49) ^ h.rotate_left(24);
    h = h.wrapping_mul(0x9FB2_1C65_1E98_DF25);
    h ^= (h >> 35).wrapping_add(len);
    h = h.wrapping_mul(0x9FB2_1C65_1E98_DF25);
    h ^ (h >> 28)
}

#[inline(always)]
fn mul128_fold64(lhs: u64, rhs: u64) -> u64 {
    let prod = (lhs as u128) * (rhs as u128);
    (prod as u64) ^ ((prod >> 64) as u64)
}

#[inline(always)]
fn mix16b(input: &[u8], secret: &[u8], seed: u64) -> u64 {
    let in_lo = read_u64_le(input);
    let in_hi = read_u64_le(&input[8..]);
    let sec_lo = read_u64_le(secret);
    let sec_hi = read_u64_le(&secret[8..]);
    mul128_fold64(in_lo ^ sec_lo.wrapping_add(seed), in_hi ^ sec_hi.wrapping_sub(seed))
}

#[inline(always)]
fn accumulate_512(acc: &mut [u64; 8], stripe: &[u8], secret: &[u8]) {
    for i in 0..8 {
        let data_val = read_u64_le(&stripe[i * 8..]);
        let data_key = data_val ^ read_u64_le(&secret[i * 8..]);
        acc[i ^ 1] = acc[i ^ 1].wrapping_add(data_val);
        acc[i] = acc[i].wrapping_add(((data_key as u32) as u64).wrapping_mul((data_key >> 32) as u64));
    }
}

#[inline(always)]
fn scramble_acc(acc: &mut [u64; 8], secret: &[u8]) {
    for i in 0..8 {
        let key = read_u64_le(&secret[i * 8..]);
        let mut a = acc[i] ^ (acc[i] >> 47);
        a ^= key;
        acc[i] = a.wrapping_mul(XXH_PRIME32_1);
    }
}

fn merge_accs(acc: &[u64; 8], secret: &[u8], start: u64) -> u64 {
    let mut res = start;
    for i in 0..4 {
        let s0 = read_u64_le(&secret[i * 16..]);
        let s1 = read_u64_le(&secret[i * 16 + 8..]);
        res = res.wrapping_add(mul128_fold64(acc[i * 2] ^ s0, acc[i * 2 + 1] ^ s1));
    }
    xxh3_avalanche(res)
}

/// Computes the 64-bit XXH3 hash (`XXH3_64bits`) of `input`.
pub fn xxh3_64(input: &[u8]) -> u64 {
    let len = input.len();
    if len <= 16 {
        if len > 8 {
            let bitflip = (read_u64_le(&XXH3_SECRET[24..]) ^ read_u64_le(&XXH3_SECRET[32..])).wrapping_add(len as u64);
            let in_lo = read_u64_le(input) ^ bitflip;
            let in_hi = read_u64_le(&input[len - 8..]) ^ bitflip;
            let acc = (len as u64)
                .wrapping_add(in_lo.swap_bytes())
                .wrapping_add(in_hi)
                .wrapping_add(mul128_fold64(in_lo, in_hi));
            return xxh3_avalanche(acc);
        }
        if len >= 4 {
            let in1 = read_u32_le(input) as u64;
            let in2 = read_u32_le(&input[len - 4..]) as u64;
            let keyed = (in2 | (in1 << 32)) ^ (read_u64_le(&XXH3_SECRET[8..]) ^ read_u64_le(&XXH3_SECRET[16..]));
            return rrmxmx(keyed, len as u64);
        }
        if len > 0 {
            let c1 = input[0] as u32;
            let c2 = input[len >> 1] as u32;
            let c3 = input[len - 1] as u32;
            let combined = (c1 << 16) | (c2 << 24) | c3 | ((len as u32) << 8);
            let bitflip = (read_u32_le(&XXH3_SECRET[0..]) ^ read_u32_le(&XXH3_SECRET[4..])) as u64;
            return xxh64_avalanche((combined as u64) ^ bitflip);
        }
        return xxh64_avalanche(read_u64_le(&XXH3_SECRET[56..]) ^ read_u64_le(&XXH3_SECRET[64..]));
    }
    if len <= 128 {
        let mut acc = (len as u64).wrapping_mul(XXH_PRIME64_1);
        if len > 32 {
            if len > 64 {
                if len > 96 {
                    acc = acc.wrapping_add(mix16b(&input[48..], &XXH3_SECRET[96..], 0));
                    acc = acc.wrapping_add(mix16b(&input[len - 64..], &XXH3_SECRET[112..], 0));
                }
                acc = acc.wrapping_add(mix16b(&input[32..], &XXH3_SECRET[64..], 0));
                acc = acc.wrapping_add(mix16b(&input[len - 48..], &XXH3_SECRET[80..], 0));
            }
            acc = acc.wrapping_add(mix16b(&input[16..], &XXH3_SECRET[32..], 0));
            acc = acc.wrapping_add(mix16b(&input[len - 32..], &XXH3_SECRET[48..], 0));
        }
        acc = acc.wrapping_add(mix16b(input, &XXH3_SECRET[0..], 0));
        acc = acc.wrapping_add(mix16b(&input[len - 16..], &XXH3_SECRET[16..], 0));
        return xxh3_avalanche(acc);
    }
    if len <= 240 {
        let mut acc = (len as u64).wrapping_mul(XXH_PRIME64_1);
        let nb_rounds = len / 16;
        for i in 0..8 {
            acc = acc.wrapping_add(mix16b(&input[i * 16..], &XXH3_SECRET[i * 16..], 0));
        }
        acc = xxh3_avalanche(acc);
        for i in 8..nb_rounds {
            acc = acc.wrapping_add(mix16b(&input[i * 16..], &XXH3_SECRET[(i - 8) * 16 + 3..], 0));
        }
        acc = acc.wrapping_add(mix16b(&input[len - 16..], &XXH3_SECRET[119..], 0));
        return xxh3_avalanche(acc);
    }

    let mut acc: [u64; 8] = [
        XXH_PRIME32_3,
        XXH_PRIME64_1,
        XXH_PRIME64_2,
        XXH_PRIME64_3,
        XXH_PRIME64_4,
        XXH_PRIME32_2,
        XXH_PRIME64_5,
        XXH_PRIME32_1,
    ];
    let nb_stripes_per_block = (XXH3_SECRET.len() - 64) / 8; // 16
    let block_len = 64 * nb_stripes_per_block; // 1024
    let nb_blocks = (len - 1) / block_len;

    for b in 0..nb_blocks {
        let block = &input[b * block_len..];
        for s in 0..nb_stripes_per_block {
            accumulate_512(&mut acc, &block[s * 64..], &XXH3_SECRET[s * 8..]);
        }
        scramble_acc(&mut acc, &XXH3_SECRET[XXH3_SECRET.len() - 64..]);
    }
    let nb_stripes = ((len - 1) - (block_len * nb_blocks)) / 64;
    let last_block = &input[nb_blocks * block_len..];
    for s in 0..nb_stripes {
        accumulate_512(&mut acc, &last_block[s * 64..], &XXH3_SECRET[s * 8..]);
    }
    accumulate_512(&mut acc, &input[len - 64..], &XXH3_SECRET[XXH3_SECRET.len() - 71..]);
    merge_accs(&acc, &XXH3_SECRET[11..], (len as u64).wrapping_mul(XXH_PRIME64_1))
}
