use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpSocket, TcpStream};
use tokio::sync::{Notify, RwLock, broadcast};
use tokio::time::{sleep, timeout};
use url::Url;

use crate::bencode::{TorrentFile, TorrentMeta, is_video_file};
use crate::boundary::{
    BT_PROTOCOL, BoundaryCounters, BoundarySnapshot, MAX_BT_MESSAGE_LEN, OutboundControl,
    build_outbound_handshake, filter_outbound_message, random_peer_id, sanitize_outbound_handshake,
};
use crate::config::{Config, ProtectionConfig, SpeedPreset};
use crate::release::{ParsedRelease, parse_release};
use crate::scheduling::{PeerActivity, PeerKey, idle_peers, next_peers};
use crate::stream::StreamServer;
use crate::tracker::{announce_tracker, is_global_ip, tracker_urls_for};

const BLOCK_SIZE: u32 = 16_384;
const INITIAL_INFLIGHT_BLOCKS: usize = 64;
const MIN_INFLIGHT_SLOW_PEER: usize = 4;
const MAX_INFLIGHT_BLOCKS_PER_PEER: usize = 512;
const BLOCK_REQ_TIMEOUT: Duration = Duration::from_millis(2500);
const SLOW_PEER_BPS_THRESHOLD: f64 = 128.0 * 1024.0;
const RAM_STREAM_BUDGET_BYTES: usize = 256 * 1024 * 1024;
const STREAM_READAHEAD_BYTES: u64 = 64 * 1024 * 1024;
const RIBBON_BUCKETS: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TorrentStatus {
    Connecting,
    Downloading,
    Paused,
    Completed,
    Stalled,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TorrentSnapshot {
    pub id: String,
    pub info_hash_hex: String,
    pub raw_name: String,
    pub parsed: ParsedRelease,
    pub status: TorrentStatus,
    pub status_detail: String,
    pub total_bytes: u64,
    pub selected_bytes: u64,
    pub downloaded_bytes: u64,
    pub progress: f32,
    pub speed_bps: f64,
    pub speed_history_bps: Vec<f64>,
    pub active_peers: usize,
    pub known_peers: usize,
    pub seeders: u32,
    pub sequential: bool,
    pub stream_only: bool,
    pub ram_cached_bytes: u64,
    pub stream_file_index: Option<usize>,
    pub piece_count: usize,
    pub completed_pieces: usize,
    pub ribbon: Vec<u8>,
    pub files: Vec<FileEntrySnapshot>,
    pub save_dir: PathBuf,
    pub primary_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntrySnapshot {
    pub index: usize,
    pub display_path: String,
    pub length: u64,
    pub selected: bool,
    pub is_junk: bool,
    pub is_media: bool,
    pub progress: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EngineSnapshot {
    pub torrents: Vec<TorrentSnapshot>,
    pub total_speed_bps: f64,
    pub speed_history_bps: Vec<f64>,
    pub boundary: BoundarySnapshot,
    pub speed_preset: SpeedPreset,
}

pub(crate) enum StreamReadOutcome {
    Data(Vec<u8>),
    Gone,
}

struct FileHandlePool {
    meta: Arc<TorrentMeta>,
    save_dir: PathBuf,
    handles: Mutex<HashMap<usize, Arc<File>>>,
}

impl FileHandlePool {
    fn new(meta: Arc<TorrentMeta>, save_dir: PathBuf) -> Self {
        Self {
            meta,
            save_dir,
            handles: Mutex::new(HashMap::new()),
        }
    }

    fn get_or_open(&self, file_index: usize, create: bool) -> Result<Arc<File>> {
        if let Some(existing) = self.handles.lock().unwrap().get(&file_index) {
            return Ok(Arc::clone(existing));
        }
        let file_meta = self
            .meta
            .files
            .get(file_index)
            .context("file index out of range")?;
        let full_path = torrent_file_path(&self.meta, &self.save_dir, file_meta);
        if create && let Some(parent) = full_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed creating {}", parent.display()))?;
        }
        let opened = OpenOptions::new()
            .read(true)
            .write(create)
            .create(create)
            .truncate(false)
            .open(&full_path)
            .with_context(|| format!("failed opening {}", full_path.display()))?;
        let arc = Arc::new(opened);
        let mut guard = self.handles.lock().unwrap();
        Ok(Arc::clone(guard.entry(file_index).or_insert(arc)))
    }

    fn write_piece(
        &self,
        selected_files: &HashSet<usize>,
        piece_idx: usize,
        data: &[u8],
    ) -> Result<()> {
        let piece_start = (piece_idx as u64) * self.meta.piece_length;
        let piece_end = piece_start + data.len() as u64;

        for file in &self.meta.files {
            if !selected_files.contains(&file.index) || file.length == 0 {
                continue;
            }
            let file_start = file.offset;
            let file_end = file.offset + file.length;
            let overlap_start = piece_start.max(file_start);
            let overlap_end = piece_end.min(file_end);
            if overlap_start >= overlap_end {
                continue;
            }
            let handle = self.get_or_open(file.index, true)?;
            let file_offset = overlap_start - file_start;
            let data_offset = (overlap_start - piece_start) as usize;
            let write_len = (overlap_end - overlap_start) as usize;
            write_all_at_compat(&handle, &data[data_offset..data_offset + write_len], file_offset)?;
        }
        Ok(())
    }

    fn read_file_slice(&self, file_index: usize, file_offset: u64, dst: &mut [u8]) -> Result<()> {
        let handle = self.get_or_open(file_index, false)?;
        read_exact_at_compat(&handle, dst, file_offset)
    }
}

#[cfg(unix)]
fn write_all_at_compat(file: &File, data: &[u8], offset: u64) -> Result<()> {
    use std::os::unix::fs::FileExt;
    file.write_all_at(data, offset)?;
    Ok(())
}

#[cfg(windows)]
fn write_all_at_compat(file: &File, mut data: &[u8], mut offset: u64) -> Result<()> {
    use std::os::windows::fs::FileExt;
    while !data.is_empty() {
        let written = file.seek_write(data, offset)?;
        if written == 0 {
            bail!("short write to file");
        }
        data = &data[written..];
        offset += written as u64;
    }
    Ok(())
}

#[cfg(unix)]
fn read_exact_at_compat(file: &File, dst: &mut [u8], offset: u64) -> Result<()> {
    use std::os::unix::fs::FileExt;
    file.read_exact_at(dst, offset)?;
    Ok(())
}

#[cfg(windows)]
fn read_exact_at_compat(file: &File, mut dst: &mut [u8], mut offset: u64) -> Result<()> {
    use std::os::windows::fs::FileExt;
    while !dst.is_empty() {
        let read = file.seek_read(dst, offset)?;
        if read == 0 {
            bail!("unexpected EOF reading file");
        }
        dst = &mut dst[read..];
        offset += read as u64;
    }
    Ok(())
}

struct PieceBuffer {
    data: Vec<u8>,
    received_blocks: Vec<bool>,
    requested_blocks: Vec<Option<Instant>>,
    endgame_requested: Vec<bool>,
    received_count: usize,
    received_bytes: u64,
    owner_speed_tier: u8,
}

impl PieceBuffer {
    fn new(size: usize, speed_tier: u8) -> Self {
        let blocks = size.div_ceil(BLOCK_SIZE as usize);
        Self {
            data: vec![0u8; size],
            received_blocks: vec![false; blocks],
            requested_blocks: vec![None; blocks],
            endgame_requested: vec![false; blocks],
            received_count: 0,
            received_bytes: 0,
            owner_speed_tier: speed_tier,
        }
    }

    fn all_received(&self) -> bool {
        self.received_count >= self.received_blocks.len()
    }
}

struct PendingPieceWrite {
    meta: Arc<TorrentMeta>,
    file_pool: Arc<FileHandlePool>,
    selected_files: HashSet<usize>,
    stream_only: bool,
    piece_idx: usize,
    data: Vec<u8>,
}

struct ActiveTorrent {
    meta: Arc<TorrentMeta>,
    file_pool: Arc<FileHandlePool>,
    parsed: ParsedRelease,
    save_dir: PathBuf,
    selected_files: HashSet<usize>,
    needed_pieces: Vec<bool>,
    completed_pieces: Vec<bool>,
    verifying_pieces: HashSet<usize>,
    in_progress: HashMap<usize, PieceBuffer>,
    active_pieces: BTreeSet<usize>,
    next_unstarted_piece: usize,
    checking: bool,
    sequential: bool,
    stream_only: bool,
    stream_file_index: Option<usize>,
    stream_cursor_piece: usize,
    pinned_pieces: BTreeSet<usize>,
    ram_pieces: HashMap<usize, Arc<[u8]>>,
    ram_lru: VecDeque<usize>,
    ram_bytes: usize,
    endgame_cancel_tx: broadcast::Sender<(usize, u32)>,
    paused: bool,
    status: TorrentStatus,
    status_detail: String,
    seeders: u32,
    known_peers: Vec<SocketAddr>,
    active_peers: HashSet<SocketAddr>,
    peer_states: HashMap<PeerKey, PeerActivity>,
    peer_attempts: HashMap<PeerKey, Instant>,
    bytes_this_window: u64,
    speed_bps: f64,
    speed_history: VecDeque<f64>,
    last_speed_tick: Instant,
    last_tracker_refresh: Option<Instant>,
    allow_loopback_peers: bool,
}

impl ActiveTorrent {
    fn new(
        meta: TorrentMeta,
        save_dir: PathBuf,
        selected_files: Vec<usize>,
        sequential: bool,
        stream_only: bool,
        stream_file_index: Option<usize>,
        allow_loopback_peers: bool,
    ) -> Self {
        let meta = Arc::new(meta);
        let file_pool = Arc::new(FileHandlePool::new(Arc::clone(&meta), save_dir.clone()));
        let parsed = parse_release(&meta.name);
        let selected_set: HashSet<usize> = selected_files.iter().copied().collect();
        let needed_pieces = meta.pieces_for_files(&selected_files);
        let piece_count = meta.piece_count();
        let (endgame_cancel_tx, _) = broadcast::channel(512);
        let mut active = Self {
            meta,
            file_pool,
            parsed,
            save_dir,
            selected_files: selected_set,
            needed_pieces,
            completed_pieces: vec![false; piece_count],
            verifying_pieces: HashSet::new(),
            in_progress: HashMap::new(),
            active_pieces: BTreeSet::new(),
            next_unstarted_piece: 0,
            checking: false,
            sequential: sequential || stream_only,
            stream_only,
            stream_file_index: None,
            stream_cursor_piece: 0,
            pinned_pieces: BTreeSet::new(),
            ram_pieces: HashMap::new(),
            ram_lru: VecDeque::new(),
            ram_bytes: 0,
            endgame_cancel_tx,
            paused: false,
            status: TorrentStatus::Connecting,
            status_detail: if stream_only {
                "Buffering stream…".to_string()
            } else {
                "Finding seeders…".to_string()
            },
            seeders: 0,
            known_peers: Vec::new(),
            active_peers: HashSet::new(),
            peer_states: HashMap::new(),
            peer_attempts: HashMap::new(),
            bytes_this_window: 0,
            speed_bps: 0.0,
            speed_history: VecDeque::from(vec![0.0; 40]),
            last_speed_tick: Instant::now(),
            last_tracker_refresh: None,
            allow_loopback_peers,
        };
        if let Some(fi) = stream_file_index {
            active.configure_stream_file(fi);
        }
        active
    }

    fn configure_stream_file(&mut self, file_index: usize) {
        let Some(file) = self.meta.files.get(file_index) else {
            return;
        };
        if file.length == 0 || self.meta.piece_length == 0 {
            return;
        }
        self.selected_files.insert(file_index);
        let list: Vec<usize> = self.selected_files.iter().copied().collect();
        self.needed_pieces = self.meta.pieces_for_files(&list);
        self.sequential = true;
        self.stream_file_index = Some(file_index);

        let first = (file.offset / self.meta.piece_length) as usize;
        let last = ((file.offset + file.length - 1) / self.meta.piece_length) as usize;
        self.stream_cursor_piece = first;
        self.pinned_pieces.clear();
        let max_p = self.meta.piece_count().saturating_sub(1);
        for p in [
            first,
            (first + 1).min(last),
            last.saturating_sub(1).max(first),
            last,
        ] {
            if p <= max_p {
                self.pinned_pieces.insert(p);
            }
        }
    }

    fn stream_file_bounds(&self) -> Option<(usize, usize)> {
        let fi = self.stream_file_index?;
        let file = self.meta.files.get(fi)?;
        if file.length == 0 || self.meta.piece_length == 0 {
            return None;
        }
        let first = (file.offset / self.meta.piece_length) as usize;
        let last = ((file.offset + file.length - 1) / self.meta.piece_length) as usize;
        Some((first, last.min(self.meta.piece_count().saturating_sub(1))))
    }

    fn stream_readahead_pieces(&self) -> usize {
        (STREAM_READAHEAD_BYTES / self.meta.piece_length.max(1)).clamp(4, 256) as usize
    }

    fn piece_ready_for_stream(&self, piece_idx: usize) -> bool {
        if self.stream_only {
            self.ram_pieces.contains_key(&piece_idx)
        } else {
            self.completed_pieces.get(piece_idx).copied().unwrap_or(false)
        }
    }

    fn store_ram_piece(&mut self, piece_idx: usize, data: Vec<u8>) {
        let len = data.len();
        if let Some(old) = self.ram_pieces.insert(piece_idx, Arc::from(data)) {
            self.ram_bytes = self.ram_bytes.saturating_sub(old.len());
        }
        self.ram_bytes += len;
        self.ram_lru.push_back(piece_idx);

        while self.ram_bytes > RAM_STREAM_BUDGET_BYTES {
            let mut evicted = None;
            let keep_start = self.stream_cursor_piece.saturating_sub(2);
            let keep_end = self.stream_cursor_piece + self.stream_readahead_pieces();
            let scan_limit = self.ram_lru.len();
            for _ in 0..scan_limit {
                let Some(cand) = self.ram_lru.pop_front() else {
                    break;
                };
                if !self.ram_pieces.contains_key(&cand) {
                    continue;
                }
                if self.pinned_pieces.contains(&cand)
                    || (cand >= keep_start && cand <= keep_end)
                {
                    self.ram_lru.push_back(cand);
                    continue;
                }
                evicted = Some(cand);
                break;
            }
            let Some(evict_idx) = evicted else {
                break;
            };
            if let Some(removed) = self.ram_pieces.remove(&evict_idx) {
                self.ram_bytes = self.ram_bytes.saturating_sub(removed.len());
                if evict_idx < self.completed_pieces.len() {
                    self.completed_pieces[evict_idx] = false;
                }
            }
        }
    }

    fn selected_bytes(&self) -> u64 {
        self.meta
            .files
            .iter()
            .filter(|f| self.selected_files.contains(&f.index))
            .map(|f| f.length)
            .sum()
    }

    fn downloaded_bytes(&self) -> u64 {
        if self.stream_only {
            let mut total = self.ram_bytes as u64;
            for buf in self.in_progress.values() {
                total += buf.received_bytes;
            }
            return total.min(self.selected_bytes().max(1));
        }
        let mut total = 0u64;
        for (idx, &done) in self.completed_pieces.iter().enumerate() {
            if !self.needed_pieces.get(idx).copied().unwrap_or(false) {
                continue;
            }
            if done || self.verifying_pieces.contains(&idx) {
                total += self.meta.piece_size(idx);
            } else if let Some(buf) = self.in_progress.get(&idx) {
                total += buf.received_bytes;
            }
        }
        total.min(self.selected_bytes().max(1))
    }

    fn is_complete(&self) -> bool {
        if self.stream_only {
            return false;
        }
        let mut any_needed = false;
        for (idx, &needed) in self.needed_pieces.iter().enumerate() {
            if needed {
                any_needed = true;
                if !self.completed_pieces[idx] {
                    return false;
                }
            }
        }
        any_needed
    }

    fn pick_fresh_blocks_from_piece(
        &mut self,
        piece_idx: usize,
        now: Instant,
        req_timeout: Duration,
        speed_tier: u8,
        out: &mut Vec<(usize, u32, u32)>,
        limit: usize,
    ) {
        if out.len() >= limit {
            return;
        }
        let piece_size = self.meta.piece_size(piece_idx) as usize;
        let is_new = !self.in_progress.contains_key(&piece_idx);
        let buf = self
            .in_progress
            .entry(piece_idx)
            .or_insert_with(|| PieceBuffer::new(piece_size, speed_tier));
        if is_new {
            self.active_pieces.insert(piece_idx);
        } else if speed_tier > buf.owner_speed_tier {
            buf.owner_speed_tier = speed_tier;
        }

        for (bi, &received) in buf.received_blocks.iter().enumerate() {
            if out.len() >= limit {
                break;
            }
            if received {
                continue;
            }
            let expired = buf.requested_blocks[bi]
                .is_none_or(|t| now.saturating_duration_since(t) > req_timeout);
            if expired {
                buf.requested_blocks[bi] = Some(now);
                let begin = (bi as u32) * BLOCK_SIZE;
                let length = BLOCK_SIZE.min((piece_size as u32).saturating_sub(begin));
                out.push((piece_idx, begin, length));
            }
        }
    }

    fn pick_endgame_blocks_from_piece(
        &mut self,
        piece_idx: usize,
        peer_pending: &HashMap<(usize, u32), Instant>,
        out: &mut Vec<(usize, u32, u32)>,
        limit: usize,
    ) {
        let Some(buf) = self.in_progress.get_mut(&piece_idx) else {
            return;
        };
        let piece_size = buf.data.len() as u32;
        for (bi, &received) in buf.received_blocks.iter().enumerate() {
            if out.len() >= limit {
                break;
            }
            if received {
                continue;
            }
            let begin = (bi as u32) * BLOCK_SIZE;
            if peer_pending.contains_key(&(piece_idx, begin)) {
                continue;
            }
            buf.endgame_requested[bi] = true;
            let length = BLOCK_SIZE.min(piece_size.saturating_sub(begin));
            out.push((piece_idx, begin, length));
        }
    }

    fn can_request_piece(&self, piece_idx: usize, peer_bitfield: &[bool]) -> bool {
        piece_idx < self.meta.piece_count()
            && self.needed_pieces[piece_idx]
            && !self.piece_ready_for_stream(piece_idx)
            && !self.verifying_pieces.contains(&piece_idx)
            && peer_bitfield.get(piece_idx).copied().unwrap_or(false)
    }

    #[allow(clippy::too_many_arguments)]
    fn pick_blocks_for_peer(
        &mut self,
        peer_bitfield: &[bool],
        peer_pending: &HashMap<(usize, u32), Instant>,
        preferred_piece: &mut Option<usize>,
        speed_tier: u8,
        needed: usize,
        out: &mut Vec<(usize, u32, u32)>,
    ) {
        if needed == 0 {
            return;
        }
        let now = Instant::now();
        let req_timeout = BLOCK_REQ_TIMEOUT;
        let piece_count = self.meta.piece_count();

        if self.stream_only {
            let mut priority: Vec<usize> = self.pinned_pieces.iter().copied().collect();
            if let Some((_, file_last)) = self.stream_file_bounds() {
                let win_end = (self.stream_cursor_piece + self.stream_readahead_pieces())
                    .min(file_last + 1);
                for p in self.stream_cursor_piece..win_end {
                    if !self.pinned_pieces.contains(&p) {
                        priority.push(p);
                    }
                }
            }

            if let Some(pref) = *preferred_piece
                && priority.contains(&pref)
                && self.can_request_piece(pref, peer_bitfield)
            {
                self.pick_fresh_blocks_from_piece(pref, now, req_timeout, speed_tier, out, needed);
            }

            for &p in &priority {
                if out.len() >= needed {
                    break;
                }
                if !self.can_request_piece(p, peer_bitfield) {
                    continue;
                }
                let before = out.len();
                self.pick_fresh_blocks_from_piece(p, now, req_timeout, speed_tier, out, needed);
                if out.len() > before {
                    *preferred_piece = Some(p);
                }
            }

            if out.is_empty() && speed_tier >= 2 {
                for &p in priority.iter().take(6) {
                    if out.len() >= needed {
                        break;
                    }
                    if self.can_request_piece(p, peer_bitfield) {
                        self.pick_endgame_blocks_from_piece(p, peer_pending, out, needed);
                    }
                }
            }
            return;
        }

        if let Some((_, file_last)) = self.stream_file_bounds() {
            let pinned: Vec<usize> = self.pinned_pieces.iter().copied().collect();
            for p in pinned {
                if out.len() >= needed {
                    return;
                }
                if self.can_request_piece(p, peer_bitfield) {
                    self.pick_fresh_blocks_from_piece(p, now, req_timeout, speed_tier, out, needed);
                }
            }
            let win_end =
                (self.stream_cursor_piece + self.stream_readahead_pieces()).min(file_last + 1);
            for p in self.stream_cursor_piece..win_end {
                if out.len() >= needed {
                    return;
                }
                if self.can_request_piece(p, peer_bitfield) {
                    self.pick_fresh_blocks_from_piece(p, now, req_timeout, speed_tier, out, needed);
                }
            }
        }

        if let Some(pref) = *preferred_piece
            && self.active_pieces.contains(&pref)
            && self.can_request_piece(pref, peer_bitfield)
        {
            self.pick_fresh_blocks_from_piece(pref, now, req_timeout, speed_tier, out, needed);
            if out.len() >= needed {
                return;
            }
        }

        let active_snapshot: Vec<usize> = self.active_pieces.iter().copied().collect();
        for &p in &active_snapshot {
            if out.len() >= needed {
                return;
            }
            if !self.can_request_piece(p, peer_bitfield) {
                continue;
            }
            if speed_tier == 1
                && self
                    .in_progress
                    .get(&p)
                    .is_some_and(|buf| buf.owner_speed_tier >= 2)
            {
                continue;
            }
            let before = out.len();
            self.pick_fresh_blocks_from_piece(p, now, req_timeout, speed_tier, out, needed);
            if out.len() > before {
                *preferred_piece = Some(p);
            }
        }

        if self.sequential && out.len() < needed {
            let mut boundary_pieces = Vec::new();
            for file in &self.meta.files {
                if !self.selected_files.contains(&file.index) || file.length == 0 {
                    continue;
                }
                let first = (file.offset / self.meta.piece_length) as usize;
                let last = ((file.offset + file.length - 1) / self.meta.piece_length) as usize;
                boundary_pieces.push(first);
                boundary_pieces.push(last);
            }
            for p in boundary_pieces {
                if out.len() >= needed {
                    return;
                }
                if self.can_request_piece(p, peer_bitfield) {
                    let before = out.len();
                    self.pick_fresh_blocks_from_piece(p, now, req_timeout, speed_tier, out, needed);
                    if out.len() > before {
                        *preferred_piece = Some(p);
                    }
                }
            }
        }

        while self.next_unstarted_piece < piece_count {
            let p = self.next_unstarted_piece;
            if !self.needed_pieces[p]
                || self.completed_pieces[p]
                || self.verifying_pieces.contains(&p)
                || self.in_progress.contains_key(&p)
            {
                self.next_unstarted_piece += 1;
            } else {
                break;
            }
        }

        for p in self.next_unstarted_piece..piece_count {
            if out.len() >= needed {
                return;
            }
            if self.in_progress.contains_key(&p) || !self.can_request_piece(p, peer_bitfield) {
                continue;
            }
            let before = out.len();
            self.pick_fresh_blocks_from_piece(p, now, req_timeout, speed_tier, out, needed);
            if out.len() > before {
                *preferred_piece = Some(p);
            }
        }

        if out.len() < needed {
            for &p in &active_snapshot {
                if out.len() >= needed {
                    return;
                }
                if self.can_request_piece(p, peer_bitfield) {
                    self.pick_fresh_blocks_from_piece(p, now, req_timeout, speed_tier, out, needed);
                }
            }
        }

        if out.len() < needed && speed_tier >= 2 {
            let active_now: Vec<usize> = self.active_pieces.iter().copied().collect();
            for p in active_now {
                if out.len() >= needed {
                    break;
                }
                if self.can_request_piece(p, peer_bitfield) {
                    self.pick_endgame_blocks_from_piece(p, peer_pending, out, needed);
                }
            }
        }
    }

    fn claim_piece_for_web_seed(&mut self) -> Option<usize> {
        let piece_count = self.meta.piece_count();
        if self.stream_only {
            let mut priority: Vec<usize> = self.pinned_pieces.iter().copied().collect();
            if let Some((_, file_last)) = self.stream_file_bounds() {
                let win_end = (self.stream_cursor_piece + self.stream_readahead_pieces())
                    .min(file_last + 1);
                for p in self.stream_cursor_piece..win_end {
                    if !self.pinned_pieces.contains(&p) {
                        priority.push(p);
                    }
                }
            }
            for p in priority {
                if p < piece_count
                    && self.needed_pieces[p]
                    && !self.piece_ready_for_stream(p)
                    && !self.verifying_pieces.contains(&p)
                    && !self.in_progress.contains_key(&p)
                {
                    self.verifying_pieces.insert(p);
                    return Some(p);
                }
            }
            return None;
        }

        while self.next_unstarted_piece < piece_count {
            let p = self.next_unstarted_piece;
            if !self.needed_pieces[p]
                || self.completed_pieces[p]
                || self.verifying_pieces.contains(&p)
                || self.in_progress.contains_key(&p)
            {
                self.next_unstarted_piece += 1;
            } else {
                break;
            }
        }
        for p in self.next_unstarted_piece..piece_count {
            if self.needed_pieces[p]
                && !self.completed_pieces[p]
                && !self.verifying_pieces.contains(&p)
                && !self.in_progress.contains_key(&p)
            {
                self.verifying_pieces.insert(p);
                return Some(p);
            }
        }
        None
    }

    fn accept_block(
        &mut self,
        piece_idx: usize,
        begin: u32,
        payload: &[u8],
    ) -> Option<PendingPieceWrite> {
        if piece_idx >= self.meta.piece_count()
            || self.piece_ready_for_stream(piece_idx)
            || self.verifying_pieces.contains(&piece_idx)
        {
            return None;
        }
        let piece_size = self.meta.piece_size(piece_idx) as usize;
        let start = begin as usize;
        let end = start.saturating_add(payload.len());
        if end > piece_size {
            return None;
        }
        let is_new = !self.in_progress.contains_key(&piece_idx);
        let buf = self
            .in_progress
            .entry(piece_idx)
            .or_insert_with(|| PieceBuffer::new(piece_size, 0));
        if is_new {
            self.active_pieces.insert(piece_idx);
        }
        let bi = start / (BLOCK_SIZE as usize);
        if bi < buf.received_blocks.len() && buf.received_blocks[bi] {
            return None;
        }

        buf.data[start..end].copy_from_slice(payload);
        if bi < buf.received_blocks.len() {
            buf.received_blocks[bi] = true;
            buf.received_count += 1;
            buf.received_bytes += payload.len() as u64;
            if buf.endgame_requested[bi] {
                let _ = self.endgame_cancel_tx.send((piece_idx, begin));
            }
        }
        self.bytes_this_window += payload.len() as u64;

        if buf.all_received() {
            self.active_pieces.remove(&piece_idx);
            let data = self.in_progress.remove(&piece_idx).unwrap().data;
            self.verifying_pieces.insert(piece_idx);
            return Some(PendingPieceWrite {
                meta: Arc::clone(&self.meta),
                file_pool: Arc::clone(&self.file_pool),
                selected_files: self.selected_files.clone(),
                stream_only: self.stream_only,
                piece_idx,
                data,
            });
        }
        None
    }

    fn finish_piece_write(&mut self, piece_idx: usize, verified: bool, ram_data: Option<Vec<u8>>) {
        self.verifying_pieces.remove(&piece_idx);
        if verified && piece_idx < self.completed_pieces.len() {
            if let Some(data) = ram_data {
                self.store_ram_piece(piece_idx, data);
            }
            self.completed_pieces[piece_idx] = true;
            if self.is_complete() {
                self.status = TorrentStatus::Completed;
                self.status_detail = "Ready".to_string();
                self.speed_bps = 0.0;
                self.active_peers.clear();
                self.peer_states.clear();
            }
        } else if !verified && piece_idx < self.next_unstarted_piece {
            self.next_unstarted_piece = piece_idx;
        }
    }

    fn build_ribbon(&self) -> Vec<u8> {
        let count = self.meta.piece_count();
        if count == 0 {
            return vec![0; RIBBON_BUCKETS];
        }
        let mut ribbon = vec![0u8; RIBBON_BUCKETS];
        for (bucket, slot) in ribbon.iter_mut().enumerate() {
            let start = bucket * count / RIBBON_BUCKETS;
            let end = ((bucket + 1) * count / RIBBON_BUCKETS).max(start + 1).min(count);
            let mut needed = 0usize;
            let mut done = 0usize;
            let mut active = false;
            for p in start..end {
                if self.needed_pieces[p] {
                    needed += 1;
                    if self.piece_ready_for_stream(p) {
                        done += 1;
                    } else if self.in_progress.contains_key(&p) {
                        active = true;
                    }
                }
            }
            *slot = if needed == 0 {
                0
            } else if done == needed {
                3
            } else if done > 0 || active {
                2
            } else {
                1
            };
        }
        ribbon
    }

    fn primary_path(&self) -> PathBuf {
        if self.meta.files.len() == 1 {
            self.save_dir.join(&self.meta.files[0].display_path)
        } else {
            self.save_dir.join(sanitize_folder(&self.meta.name))
        }
    }

    fn file_progress(&self, file: &TorrentFile) -> f32 {
        if file.length == 0 || !self.selected_files.contains(&file.index) {
            return 0.0;
        }
        let first = (file.offset / self.meta.piece_length) as usize;
        let last = ((file.offset + file.length - 1) / self.meta.piece_length) as usize;
        let total = (last - first + 1) as f32;
        let done = (first..=last)
            .filter(|&p| self.piece_ready_for_stream(p))
            .count() as f32;
        (done / total).clamp(0.0, 1.0)
    }

    fn snapshot(&self) -> TorrentSnapshot {
        let selected_bytes = self.selected_bytes();
        let downloaded_bytes = if self.status == TorrentStatus::Completed {
            selected_bytes
        } else {
            self.downloaded_bytes()
        };
        let progress = if selected_bytes == 0 {
            0.0
        } else {
            (downloaded_bytes as f32 / selected_bytes as f32).clamp(0.0, 1.0)
        };
        let completed_pieces = self
            .completed_pieces
            .iter()
            .enumerate()
            .filter(|&(i, _)| self.needed_pieces[i] && self.piece_ready_for_stream(i))
            .count();
        let needed_count = self.needed_pieces.iter().filter(|&&n| n).count();

        let files = self
            .meta
            .files
            .iter()
            .map(|f| FileEntrySnapshot {
                index: f.index,
                display_path: f.display_path.clone(),
                length: f.length,
                selected: self.selected_files.contains(&f.index),
                is_junk: f.is_junk,
                is_media: f.is_media,
                progress: self.file_progress(f),
            })
            .collect();

        TorrentSnapshot {
            id: self.meta.info_hash_hex.clone(),
            info_hash_hex: self.meta.info_hash_hex.clone(),
            raw_name: self.meta.name.clone(),
            parsed: self.parsed.clone(),
            status: self.status,
            status_detail: self.status_detail.clone(),
            total_bytes: self.meta.total_length,
            selected_bytes,
            downloaded_bytes,
            progress,
            speed_bps: self.speed_bps,
            speed_history_bps: self.speed_history.iter().copied().collect(),
            active_peers: self.active_peers.len(),
            known_peers: self.known_peers.len(),
            seeders: self.seeders,
            sequential: self.sequential,
            stream_only: self.stream_only,
            ram_cached_bytes: self.ram_bytes as u64,
            stream_file_index: self.stream_file_index,
            piece_count: needed_count,
            completed_pieces,
            ribbon: self.build_ribbon(),
            files,
            save_dir: self.save_dir.clone(),
            primary_path: self.primary_path(),
        }
    }
}

fn sanitize_folder(name: &str) -> String {
    let cleaned = name.replace(['/', '\\', '\0'], "_");
    let trimmed = cleaned.trim_matches('.').trim();
    if trimmed.is_empty() {
        "torrent".to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedTorrent {
    info_hash_hex: String,
    save_dir: PathBuf,
    selected_files: Vec<usize>,
    sequential: bool,
    paused: bool,
    completed_hex: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PersistedSession {
    torrents: Vec<PersistedTorrent>,
}

fn encode_bitset(bits: &[bool]) -> String {
    let mut bytes = vec![0u8; bits.len().div_ceil(8)];
    for (i, &b) in bits.iter().enumerate() {
        if b {
            bytes[i / 8] |= 1 << (7 - (i % 8));
        }
    }
    hex::encode(bytes)
}

fn decode_bitset(hex_str: &str, len: usize) -> Vec<bool> {
    let Ok(bytes) = hex::decode(hex_str) else {
        return vec![false; len];
    };
    let mut out = vec![false; len];
    for (i, slot) in out.iter_mut().enumerate() {
        if let Some(&byte) = bytes.get(i / 8)
            && (byte & (1 << (7 - (i % 8)))) != 0
        {
            *slot = true;
        }
    }
    out
}

fn torrent_file_path(meta: &TorrentMeta, save_dir: &Path, file: &TorrentFile) -> PathBuf {
    let mut path = if meta.files.len() > 1 {
        save_dir.join(sanitize_folder(&meta.name))
    } else {
        save_dir.to_path_buf()
    };
    for seg in &file.path {
        path.push(seg);
    }
    path
}

fn has_existing_files_on_disk(
    meta: &TorrentMeta,
    save_dir: &Path,
    selected_files: &HashSet<usize>,
) -> bool {
    meta.files.iter().any(|f| {
        selected_files.contains(&f.index)
            && f.length > 0
            && fs::metadata(torrent_file_path(meta, save_dir, f))
                .is_ok_and(|m| m.len() > 0)
    })
}

fn read_piece_from_disk(
    meta: &TorrentMeta,
    open_files: &mut HashMap<usize, File>,
    piece_idx: usize,
    buf: &mut [u8],
) -> bool {
    let piece_start = (piece_idx as u64) * meta.piece_length;
    let piece_end = piece_start + buf.len() as u64;
    buf.fill(0);
    let mut any_non_zero = false;

    for file in &meta.files {
        if file.length == 0 {
            continue;
        }
        let file_start = file.offset;
        let file_end = file.offset + file.length;
        let overlap_start = piece_start.max(file_start);
        let overlap_end = piece_end.min(file_end);
        if overlap_start >= overlap_end {
            continue;
        }
        let Some(f) = open_files.get_mut(&file.index) else {
            return false;
        };
        let file_offset = overlap_start - file_start;
        let data_offset = (overlap_start - piece_start) as usize;
        let read_len = (overlap_end - overlap_start) as usize;
        if f.seek(SeekFrom::Start(file_offset)).is_err() {
            return false;
        }
        let slice = &mut buf[data_offset..data_offset + read_len];
        if f.read_exact(slice).is_err() {
            return false;
        }
        if !any_non_zero && slice.iter().any(|&b| b != 0) {
            any_non_zero = true;
        }
    }
    any_non_zero
}

fn spawn_disk_verify(
    inner: Arc<EngineInner>,
    id: String,
    meta: TorrentMeta,
    save_dir: PathBuf,
    needed_pieces: Vec<bool>,
) {
    tokio::task::spawn_blocking(move || {
        let mut open_files: HashMap<usize, File> = HashMap::new();
        for file in &meta.files {
            let path = torrent_file_path(&meta, &save_dir, file);
            if let Ok(f) = File::open(&path) {
                open_files.insert(file.index, f);
            }
        }

        let piece_count = meta.piece_count();
        let mut buf = vec![0u8; meta.piece_length as usize];
        let mut verified_indices = Vec::new();
        let needed_total = needed_pieces.iter().filter(|&&n| n).count().max(1);
        let mut scanned = 0usize;

        for idx in 0..piece_count {
            if !needed_pieces[idx] {
                continue;
            }
            scanned += 1;
            let psize = meta.piece_size(idx) as usize;
            if read_piece_from_disk(&meta, &mut open_files, idx, &mut buf[..psize]) {
                let digest = Sha1::digest(&buf[..psize]);
                if digest.as_slice() == meta.piece_hashes[idx] {
                    verified_indices.push(idx);
                }
            }
            if scanned.is_multiple_of(64) || scanned == needed_total {
                let pct = (scanned * 100) / needed_total;
                let mut map = inner.torrents.lock().unwrap();
                if let Some(t) = map.get_mut(&id) {
                    for &vi in &verified_indices {
                        if vi < t.completed_pieces.len() {
                            t.completed_pieces[vi] = true;
                        }
                    }
                    verified_indices.clear();
                    t.status_detail = format!("Checking files ({pct}%)…");
                } else {
                    return;
                }
            }
        }

        {
            let mut map = inner.torrents.lock().unwrap();
            if let Some(t) = map.get_mut(&id) {
                for &vi in &verified_indices {
                    if vi < t.completed_pieces.len() {
                        t.completed_pieces[vi] = true;
                    }
                }
                t.checking = false;
                if t.is_complete() {
                    t.status = TorrentStatus::Completed;
                    t.status_detail = "Ready".to_string();
                    t.speed_bps = 0.0;
                } else if t.paused {
                    t.status = TorrentStatus::Paused;
                    t.status_detail = "Paused".to_string();
                } else {
                    t.status = TorrentStatus::Connecting;
                    t.status_detail = "Querying trackers…".to_string();
                }
            }
        }
        inner.session_dirty.store(true, Ordering::Release);
        inner.wake.notify_one();
    });
}

fn persist_session_snapshot(inner: &EngineInner) {
    let Some(data_dir) = inner.data_dir.as_ref() else {
        return;
    };
    let order = inner.order.lock().unwrap().clone();
    let map = inner.torrents.lock().unwrap();
    let mut rows = Vec::new();
    for id in &order {
        if let Some(t) = map.get(id)
            && !t.allow_loopback_peers
            && !t.stream_only
        {
            let mut selected: Vec<usize> = t.selected_files.iter().copied().collect();
            selected.sort_unstable();
            rows.push(PersistedTorrent {
                info_hash_hex: t.meta.info_hash_hex.clone(),
                save_dir: t.save_dir.clone(),
                selected_files: selected,
                sequential: t.sequential,
                paused: t.paused,
                completed_hex: encode_bitset(&t.completed_pieces),
            });
        }
    }
    drop(map);

    let session = PersistedSession { torrents: rows };
    let Ok(json) = serde_json::to_string_pretty(&session) else {
        return;
    };
    let _ = fs::create_dir_all(data_dir);
    let target = data_dir.join("session.json");
    let tmp = data_dir.join("session.json.tmp");
    if fs::write(&tmp, json).is_ok() {
        let _ = fs::rename(&tmp, &target);
    }
}

pub fn pick_primary_media_file(meta: &TorrentMeta, selected_files: &[usize]) -> Option<usize> {
    let sel: HashSet<usize> = selected_files.iter().copied().collect();
    meta.files
        .iter()
        .filter(|f| sel.contains(&f.index) && is_video_file(&f.display_path))
        .max_by_key(|f| f.length)
        .or_else(|| {
            meta.files
                .iter()
                .filter(|f| sel.contains(&f.index) && f.is_media)
                .max_by_key(|f| f.length)
        })
        .map(|f| f.index)
}

pub struct TorrentEngine {
    inner: Arc<EngineInner>,
    runtime: Arc<tokio::runtime::Runtime>,
    stream_server: Arc<StreamServer>,
}

pub(crate) struct EngineInner {
    torrents: Mutex<BTreeMap<String, ActiveTorrent>>,
    order: Mutex<Vec<String>>,
    counters: Arc<BoundaryCounters>,
    protection: RwLock<ProtectionConfig>,
    speed_preset: Mutex<SpeedPreset>,
    speed_limit_bps: AtomicU64,
    speed_history: Mutex<VecDeque<f64>>,
    peer_tasks: Mutex<HashMap<PeerKey, tokio::task::JoinHandle<()>>>,
    web_seed_tasks: Mutex<HashMap<String, Vec<tokio::task::JoinHandle<()>>>>,
    wake: Notify,
    piece_ready: Notify,
    stream_wake: Notify,
    fallback_peer_id: [u8; 20],
    data_dir: Option<PathBuf>,
    session_dirty: AtomicBool,
}

impl EngineInner {
    pub(crate) fn stream_file_info(&self, id: &str, file_index: usize) -> Option<(u64, String)> {
        let map = self.torrents.lock().unwrap();
        let t = map.get(id)?;
        let f = t.meta.files.get(file_index)?;
        Some((f.length, f.display_path.clone()))
    }
}

pub(crate) async fn read_stream_chunk(
    inner: &Arc<EngineInner>,
    id: &str,
    file_index: usize,
    file_offset: u64,
    want: usize,
) -> StreamReadOutcome {
    loop {
        let notified = inner.piece_ready.notified();
        enum Step {
            Ram(Vec<u8>),
            Disk {
                file_pool: Arc<FileHandlePool>,
                file_offset: u64,
                read_len: usize,
            },
            Wait,
        }

        let step = {
            let mut map = inner.torrents.lock().unwrap();
            let Some(t) = map.get_mut(id) else {
                return StreamReadOutcome::Gone;
            };
            let Some(file) = t.meta.files.get(file_index) else {
                return StreamReadOutcome::Gone;
            };
            if file_offset >= file.length || want == 0 {
                return StreamReadOutcome::Data(Vec::new());
            }
            let global_offset = file.offset + file_offset;
            let piece_len = t.meta.piece_length;
            let piece_idx = (global_offset / piece_len) as usize;
            let in_piece_offset = (global_offset % piece_len) as usize;
            let piece_size = t.meta.piece_size(piece_idx) as usize;
            let available_in_piece = piece_size.saturating_sub(in_piece_offset);
            let available_in_file = (file.length - file_offset) as usize;
            let read_len = want.min(available_in_piece).min(available_in_file);

            if t.stream_file_index != Some(file_index) {
                t.configure_stream_file(file_index);
                inner.stream_wake.notify_waiters();
            } else if t.stream_cursor_piece != piece_idx {
                t.stream_cursor_piece = piece_idx;
                inner.stream_wake.notify_waiters();
            }

            if t.stream_only {
                if let Some(piece) = t.ram_pieces.get(&piece_idx) {
                    Step::Ram(piece[in_piece_offset..in_piece_offset + read_len].to_vec())
                } else {
                    Step::Wait
                }
            } else if t.completed_pieces.get(piece_idx).copied().unwrap_or(false) {
                Step::Disk {
                    file_pool: Arc::clone(&t.file_pool),
                    file_offset,
                    read_len,
                }
            } else {
                Step::Wait
            }
        };

        match step {
            Step::Ram(bytes) => return StreamReadOutcome::Data(bytes),
            Step::Disk {
                file_pool,
                file_offset,
                read_len,
            } => {
                let res = tokio::task::spawn_blocking(move || {
                    let mut buf = vec![0u8; read_len];
                    file_pool
                        .read_file_slice(file_index, file_offset, &mut buf)
                        .map(|()| buf)
                })
                .await;
                return match res {
                    Ok(Ok(bytes)) => StreamReadOutcome::Data(bytes),
                    _ => StreamReadOutcome::Gone,
                };
            }
            Step::Wait => {
                inner.wake.notify_one();
                let _ = timeout(Duration::from_millis(400), notified).await;
            }
        }
    }
}

impl TorrentEngine {
    pub fn start(config: &Config) -> Result<Self> {
        Self::start_with_data_dir(config, Some(Config::data_dir()))
    }

    pub fn start_with_data_dir(config: &Config, data_dir: Option<PathBuf>) -> Result<Self> {
        let workers = std::thread::available_parallelism()
            .map_or(4, |n| n.get().clamp(4, 12));
        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(workers)
                .enable_all()
                .build()?,
        );
        let initial_limit = config.speed_preset.limit_bytes_per_sec().unwrap_or(0);
        let inner = Arc::new(EngineInner {
            torrents: Mutex::new(BTreeMap::new()),
            order: Mutex::new(Vec::new()),
            counters: BoundaryCounters::new(config.protection.download_only),
            protection: RwLock::new(config.protection.clone()),
            speed_preset: Mutex::new(config.speed_preset),
            speed_limit_bps: AtomicU64::new(initial_limit),
            speed_history: Mutex::new(VecDeque::from(vec![0.0; 24])),
            peer_tasks: Mutex::new(HashMap::new()),
            web_seed_tasks: Mutex::new(HashMap::new()),
            wake: Notify::new(),
            piece_ready: Notify::new(),
            stream_wake: Notify::new(),
            fallback_peer_id: random_peer_id(),
            data_dir: data_dir.clone(),
            session_dirty: AtomicBool::new(false),
        });

        let stream_server = Arc::new(runtime.block_on(StreamServer::start(Arc::clone(&inner)))?);

        let engine = Self {
            inner: Arc::clone(&inner),
            runtime: Arc::clone(&runtime),
            stream_server,
        };

        if let Some(dir) = data_dir {
            engine.restore_session(&dir);
        }

        let supervisor_inner = Arc::clone(&inner);
        runtime.spawn(async move {
            supervisor_loop(supervisor_inner).await;
        });

        Ok(engine)
    }

    fn restore_session(&self, data_dir: &Path) {
        let session_path = data_dir.join("session.json");
        let Ok(text) = fs::read_to_string(&session_path) else {
            return;
        };
        let Ok(session) = serde_json::from_str::<PersistedSession>(&text) else {
            return;
        };

        for row in session.torrents {
            let torrent_path = data_dir
                .join("torrents")
                .join(format!("{}.torrent", row.info_hash_hex));
            let Ok(raw) = fs::read(&torrent_path) else {
                continue;
            };
            let Ok(meta) = TorrentMeta::from_bytes(&raw) else {
                continue;
            };
            let id = meta.info_hash_hex.clone();
            let piece_count = meta.piece_count();
            let mut active = ActiveTorrent::new(
                meta.clone(),
                row.save_dir.clone(),
                row.selected_files.clone(),
                row.sequential,
                false,
                None,
                false,
            );
            active.paused = row.paused;
            let decoded_bits = if row.completed_hex.is_empty() {
                vec![false; piece_count]
            } else {
                decode_bitset(&row.completed_hex, piece_count)
            };
            let has_saved_progress = decoded_bits.iter().any(|&b| b);
            active.completed_pieces = decoded_bits;

            let needs_verify = !has_saved_progress
                && has_existing_files_on_disk(&meta, &row.save_dir, &active.selected_files);
            let needed_for_verify = active.needed_pieces.clone();

            if active.is_complete() {
                active.status = TorrentStatus::Completed;
                active.status_detail = "Ready".to_string();
            } else if needs_verify {
                active.checking = true;
                active.status = TorrentStatus::Connecting;
                active.status_detail = "Checking files (0%)…".to_string();
            } else if active.paused {
                active.status = TorrentStatus::Paused;
                active.status_detail = "Paused".to_string();
            }

            {
                let mut map = self.inner.torrents.lock().unwrap();
                if map.contains_key(&id) {
                    continue;
                }
                map.insert(id.clone(), active);
            }
            {
                let mut order = self.inner.order.lock().unwrap();
                order.push(id.clone());
            }

            if needs_verify {
                let inner_c = Arc::clone(&self.inner);
                let _guard = self.runtime.enter();
                spawn_disk_verify(inner_c, id, meta, row.save_dir, needed_for_verify);
            }
        }
    }

    pub fn runtime(&self) -> &Arc<tokio::runtime::Runtime> {
        &self.runtime
    }

    pub fn add_torrent(
        &self,
        meta: TorrentMeta,
        save_dir: PathBuf,
        selected_files: Vec<usize>,
        sequential: bool,
    ) -> Result<String> {
        self.add_torrent_internal(
            meta,
            save_dir,
            selected_files,
            sequential,
            false,
            None,
            false,
            Vec::new(),
        )
    }

    pub fn add_stream_torrent(
        &self,
        meta: TorrentMeta,
        save_dir: PathBuf,
        selected_files: Vec<usize>,
        stream_file_index: Option<usize>,
    ) -> Result<(String, String)> {
        let target_file = stream_file_index
            .or_else(|| pick_primary_media_file(&meta, &selected_files))
            .or_else(|| selected_files.first().copied())
            .context("torrent has no playable files")?;
        let filename = meta
            .files
            .get(target_file)
            .map(|f| f.display_path.clone())
            .unwrap_or_else(|| meta.name.clone());
        let id = self.add_torrent_internal(
            meta,
            save_dir,
            selected_files,
            true,
            true,
            Some(target_file),
            false,
            Vec::new(),
        )?;
        let url = self.stream_server.url_for(&id, target_file, &filename);
        Ok((id, url))
    }

    pub fn add_stream_torrent_with_peers(
        &self,
        meta: TorrentMeta,
        save_dir: PathBuf,
        selected_files: Vec<usize>,
        stream_file_index: usize,
        allow_loopback_peers: bool,
        initial_peers: Vec<SocketAddr>,
    ) -> Result<(String, String)> {
        let filename = meta
            .files
            .get(stream_file_index)
            .map(|f| f.display_path.clone())
            .unwrap_or_else(|| meta.name.clone());
        let id = self.add_torrent_internal(
            meta,
            save_dir,
            selected_files,
            true,
            true,
            Some(stream_file_index),
            allow_loopback_peers,
            initial_peers,
        )?;
        let url = self.stream_server.url_for(&id, stream_file_index, &filename);
        Ok((id, url))
    }

    pub fn prepare_stream(&self, id: &str, file_index: Option<usize>) -> Option<(String, String)> {
        let mut map = self.inner.torrents.lock().unwrap();
        let t = map.get_mut(id)?;
        let selected_vec: Vec<usize> = t.selected_files.iter().copied().collect();
        let target = file_index
            .or(t.stream_file_index)
            .or_else(|| pick_primary_media_file(&t.meta, &selected_vec))
            .or_else(|| t.meta.files.first().map(|f| f.index))?;
        let filename = t.meta.files.get(target)?.display_path.clone();
        t.configure_stream_file(target);
        if t.paused {
            t.paused = false;
            if t.status == TorrentStatus::Paused {
                t.status = TorrentStatus::Connecting;
                t.status_detail = "Buffering stream…".to_string();
            }
        }
        drop(map);
        self.inner.stream_wake.notify_waiters();
        self.inner.wake.notify_one();
        let url = self.stream_server.url_for(id, target, &filename);
        Some((url, filename))
    }

    pub fn add_torrent_with_peers(
        &self,
        meta: TorrentMeta,
        save_dir: PathBuf,
        selected_files: Vec<usize>,
        sequential: bool,
        allow_loopback_peers: bool,
        initial_peers: Vec<SocketAddr>,
    ) -> Result<String> {
        self.add_torrent_internal(
            meta,
            save_dir,
            selected_files,
            sequential,
            false,
            None,
            allow_loopback_peers,
            initial_peers,
        )
    }

    pub fn start_loopback_demo(&self, save_dir: PathBuf) -> Result<String> {
        let piece_len = 32_768usize;
        let mkv: Vec<u8> = (0..(piece_len * 38))
            .map(|i| ((i.wrapping_mul(37) + 13) % 251) as u8)
            .collect();
        let flac: Vec<u8> = (0..(piece_len * 8))
            .map(|i| ((i.wrapping_mul(17) + 5) % 241) as u8)
            .collect();
        let sub_en: Vec<u8> = (0..(piece_len)).map(|i| ((i + 3) % 127) as u8).collect();
        let sub_ru: Vec<u8> = (0..(piece_len)).map(|i| ((i + 9) % 127) as u8).collect();

        let (meta, payload) = TorrentMeta::build_multi_file_fixture(
            "Solaris.1972.2160p.UHD.BluRay.HDR10.HEVC",
            &[
                (&["Solaris.1972.2160p.HDR10.mkv"], &mkv),
                (&["Soundtrack", "Ocean.flac"], &flac),
                (&["Subtitles", "English.srt"], &sub_en),
                (&["Subtitles", "Russian.srt"], &sub_ru),
            ],
            piece_len as u64,
            "http://127.0.0.1:9/announce",
        );
        let total_pieces = meta.piece_count();
        let expected_hash = meta.info_hash;
        let rt = Arc::clone(&self.runtime);

        let peer_addr = rt.block_on(async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
            let addr = listener.local_addr()?;
            tokio::spawn(async move {
                if let Ok((mut sock, _)) = listener.accept().await {
                    let mut hs = [0u8; 68];
                    if sock.read_exact(&mut hs).await.is_err() {
                        return;
                    }
                    let mut reply = [0u8; 68];
                    reply[..20].copy_from_slice(BT_PROTOCOL);
                    reply[28..48].copy_from_slice(&expected_hash);
                    reply[48..68].copy_from_slice(b"-DEMO-LOOPBACK-00001");
                    if sock.write_all(&reply).await.is_err() {
                        return;
                    }
                    let bitfield_len = total_pieces.div_ceil(8);
                    let mut bf = Vec::with_capacity(5 + bitfield_len);
                    bf.extend_from_slice(&((1 + bitfield_len) as u32).to_be_bytes());
                    bf.push(5);
                    bf.resize(5 + bitfield_len, 0xFF);
                    let _ = sock.write_all(&bf).await;
                    let _ = sock.write_all(&[0, 0, 0, 1, 1]).await;

                    loop {
                        let mut len_buf = [0u8; 4];
                        if sock.read_exact(&mut len_buf).await.is_err() {
                            break;
                        }
                        let len = u32::from_be_bytes(len_buf) as usize;
                        if len == 0 {
                            continue;
                        }
                        let mut msg = vec![0u8; len];
                        if sock.read_exact(&mut msg).await.is_err() {
                            break;
                        }
                        if msg[0] == 6 && len == 13 {
                            let idx = u32::from_be_bytes(msg[1..5].try_into().unwrap()) as usize;
                            let begin = u32::from_be_bytes(msg[5..9].try_into().unwrap()) as usize;
                            let req_len =
                                u32::from_be_bytes(msg[9..13].try_into().unwrap()) as usize;
                            let start = idx * piece_len + begin;
                            if start + req_len <= payload.len() {
                                sleep(Duration::from_millis(28)).await;
                                let block = &payload[start..start + req_len];
                                let total = (9 + block.len()) as u32;
                                let mut frame = Vec::with_capacity(4 + total as usize);
                                frame.extend_from_slice(&total.to_be_bytes());
                                frame.push(7);
                                frame.extend_from_slice(&(idx as u32).to_be_bytes());
                                frame.extend_from_slice(&(begin as u32).to_be_bytes());
                                frame.extend_from_slice(block);
                                if sock.write_all(&frame).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                }
            });
            Ok::<SocketAddr, anyhow::Error>(addr)
        })?;

        let selected = meta.default_selected_files();
        self.add_torrent_internal(meta, save_dir, selected, true, false, None, true, vec![peer_addr])
    }

    #[allow(clippy::too_many_arguments)]
    fn add_torrent_internal(
        &self,
        meta: TorrentMeta,
        save_dir: PathBuf,
        selected_files: Vec<usize>,
        sequential: bool,
        stream_only: bool,
        stream_file_index: Option<usize>,
        allow_loopback_peers: bool,
        initial_peers: Vec<SocketAddr>,
    ) -> Result<String> {
        let id = meta.info_hash_hex.clone();
        let meta_for_verify = meta.clone();
        let save_dir_for_verify = save_dir.clone();
        let mut active = ActiveTorrent::new(
            meta,
            save_dir,
            selected_files,
            sequential,
            stream_only,
            stream_file_index,
            allow_loopback_peers,
        );
        if !initial_peers.is_empty() {
            active.known_peers = initial_peers;
            active.seeders = active.known_peers.len() as u32;
            active.last_tracker_refresh = Some(Instant::now());
        }
        let needs_verify = !stream_only
            && has_existing_files_on_disk(&meta_for_verify, &save_dir_for_verify, &active.selected_files);
        let needed_for_verify = active.needed_pieces.clone();
        if needs_verify {
            active.checking = true;
            active.status = TorrentStatus::Connecting;
            active.status_detail = "Checking files (0%)…".to_string();
        }
        {
            let mut map = self.inner.torrents.lock().unwrap();
            if map.contains_key(&id) {
                bail!("torrent is already on your shelf");
            }
            map.insert(id.clone(), active);
        }
        {
            let mut order = self.inner.order.lock().unwrap();
            order.insert(0, id.clone());
        }
        if !allow_loopback_peers
            && !stream_only
            && let Some(data_dir) = self.inner.data_dir.as_ref()
            && !meta_for_verify.raw_torrent.is_empty()
        {
            let torrents_dir = data_dir.join("torrents");
            let _ = fs::create_dir_all(&torrents_dir);
            let _ = fs::write(
                torrents_dir.join(format!("{id}.torrent")),
                &meta_for_verify.raw_torrent,
            );
            persist_session_snapshot(&self.inner);
        }
        if needs_verify {
            let inner_c = Arc::clone(&self.inner);
            let _guard = self.runtime.enter();
            spawn_disk_verify(
                inner_c,
                id.clone(),
                meta_for_verify,
                save_dir_for_verify,
                needed_for_verify,
            );
        }
        self.inner.wake.notify_one();
        Ok(id)
    }

    pub fn set_protection(&self, protection: ProtectionConfig) {
        self.inner
            .counters
            .set_download_only(protection.download_only);
        let inner = Arc::clone(&self.inner);
        self.runtime.spawn(async move {
            *inner.protection.write().await = protection;
            inner.wake.notify_one();
        });
    }

    pub fn set_speed_preset(&self, preset: SpeedPreset) {
        *self.inner.speed_preset.lock().unwrap() = preset;
        self.inner
            .speed_limit_bps
            .store(preset.limit_bytes_per_sec().unwrap_or(0), Ordering::Relaxed);
    }

    pub fn toggle_pause(&self, id: &str) {
        let mut cancel_hash: Option<[u8; 20]> = None;
        {
            let mut map = self.inner.torrents.lock().unwrap();
            if let Some(t) = map.get_mut(id) {
                if t.status == TorrentStatus::Completed {
                    return;
                }
                t.paused = !t.paused;
                if t.paused {
                    t.status = TorrentStatus::Paused;
                    if !t.checking {
                        t.status_detail = "Paused".to_string();
                    }
                    t.speed_bps = 0.0;
                    cancel_hash = Some(t.meta.info_hash);
                } else if !t.checking {
                    t.status = TorrentStatus::Connecting;
                    t.status_detail = "Resuming…".to_string();
                }
            }
        }
        if let Some(ih) = cancel_hash {
            self.cancel_peers_for_hash(ih);
            self.cancel_web_seeds(id);
        }
        self.inner.session_dirty.store(true, Ordering::Release);
        self.inner.wake.notify_one();
    }

    pub fn toggle_sequential(&self, id: &str) {
        let mut map = self.inner.torrents.lock().unwrap();
        if let Some(t) = map.get_mut(id)
            && !t.stream_only
        {
            t.sequential = !t.sequential;
        }
        self.inner.session_dirty.store(true, Ordering::Release);
    }

    pub fn toggle_file_selection(&self, id: &str, file_index: usize) {
        let mut map = self.inner.torrents.lock().unwrap();
        if let Some(t) = map.get_mut(id) {
            if t.stream_only {
                t.configure_stream_file(file_index);
                drop(map);
                self.inner.stream_wake.notify_waiters();
                self.inner.wake.notify_one();
                return;
            }
            if t.selected_files.contains(&file_index) {
                if t.selected_files.len() > 1 {
                    t.selected_files.remove(&file_index);
                }
            } else {
                t.selected_files.insert(file_index);
            }
            let list: Vec<usize> = t.selected_files.iter().copied().collect();
            t.needed_pieces = t.meta.pieces_for_files(&list);
            t.next_unstarted_piece = 0;
            if t.is_complete() {
                t.status = TorrentStatus::Completed;
                t.status_detail = "Ready".to_string();
            } else if t.status == TorrentStatus::Completed {
                t.status = TorrentStatus::Connecting;
                t.status_detail = "Pulling newly selected files…".to_string();
            }
        }
        self.inner.session_dirty.store(true, Ordering::Release);
        self.inner.wake.notify_one();
    }

    pub fn remove_torrent(&self, id: &str) {
        let removed_hash = {
            let mut map = self.inner.torrents.lock().unwrap();
            map.remove(id).map(|t| t.meta.info_hash)
        };
        {
            let mut order = self.inner.order.lock().unwrap();
            order.retain(|x| x != id);
        }
        if let Some(ih) = removed_hash {
            self.cancel_peers_for_hash(ih);
        }
        self.cancel_web_seeds(id);
        self.inner.piece_ready.notify_waiters();
        if let Some(data_dir) = self.inner.data_dir.as_ref() {
            let _ = fs::remove_file(data_dir.join("torrents").join(format!("{id}.torrent")));
        }
        persist_session_snapshot(&self.inner);
    }

    fn cancel_peers_for_hash(&self, info_hash: [u8; 20]) {
        let mut tasks = self.inner.peer_tasks.lock().unwrap();
        let keys: Vec<PeerKey> = tasks
            .keys()
            .copied()
            .filter(|k| k.info_hash == info_hash)
            .collect();
        for key in keys {
            if let Some(handle) = tasks.remove(&key) {
                handle.abort();
            }
        }
    }

    fn cancel_web_seeds(&self, id: &str) {
        if let Some(handles) = self.inner.web_seed_tasks.lock().unwrap().remove(id) {
            for handle in handles {
                handle.abort();
            }
        }
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        let order = self.inner.order.lock().unwrap().clone();
        let map = self.inner.torrents.lock().unwrap();
        let mut torrents = Vec::with_capacity(order.len());
        let mut total_speed_bps = 0.0;
        for id in &order {
            if let Some(t) = map.get(id) {
                let snap = t.snapshot();
                total_speed_bps += snap.speed_bps;
                torrents.push(snap);
            }
        }
        let history: Vec<f64> = self
            .inner
            .speed_history
            .lock()
            .unwrap()
            .iter()
            .copied()
            .collect();
        let preset = *self.inner.speed_preset.lock().unwrap();
        EngineSnapshot {
            torrents,
            total_speed_bps,
            speed_history_bps: history,
            boundary: self.inner.counters.snapshot(),
            speed_preset: preset,
        }
    }
}

async fn supervisor_loop(inner: Arc<EngineInner>) {
    let mut last_session_flush = Instant::now();
    loop {
        let _ = timeout(Duration::from_millis(500), inner.wake.notified()).await;
        let now = Instant::now();
        if inner.session_dirty.load(Ordering::Acquire)
            && now.saturating_duration_since(last_session_flush) >= Duration::from_secs(3)
        {
            inner.session_dirty.store(false, Ordering::Release);
            persist_session_snapshot(&inner);
            last_session_flush = now;
        }
        let protection = inner.protection.read().await.clone();

        struct TrackerRefreshTask {
            id: String,
            info_hash: [u8; 20],
            left: u64,
            trackers: Vec<String>,
            public_only: bool,
        }
        let mut need_tracker_refresh: Vec<TrackerRefreshTask> = Vec::new();
        let mut need_web_seeds: Vec<(String, Vec<String>, bool)> = Vec::new();
        let mut by_hash: BTreeMap<[u8; 20], Vec<PeerKey>> = BTreeMap::new();
        let mut states: HashMap<PeerKey, PeerActivity> = HashMap::new();
        let mut attempts: HashMap<PeerKey, Instant> = HashMap::new();
        let mut total_speed = 0.0f64;

        {
            let mut map = inner.torrents.lock().unwrap();
            for (id, t) in map.iter_mut() {
                let elapsed = now.saturating_duration_since(t.last_speed_tick).as_secs_f64();
                if elapsed >= 0.5 {
                    let instant_bps = t.bytes_this_window as f64 / elapsed;
                    t.speed_bps = if t.paused || t.status == TorrentStatus::Completed {
                        0.0
                    } else if t.speed_bps < 1.0 {
                        instant_bps
                    } else {
                        t.speed_bps * 0.55 + instant_bps * 0.45
                    };
                    t.bytes_this_window = 0;
                    t.last_speed_tick = now;
                    t.speed_history.push_back(t.speed_bps);
                    while t.speed_history.len() > 40 {
                        t.speed_history.pop_front();
                    }
                }
                total_speed += t.speed_bps;

                if t.paused || t.checking || t.status == TorrentStatus::Completed {
                    continue;
                }

                if !t.meta.web_seeds.is_empty() && !t.allow_loopback_peers {
                    need_web_seeds.push((
                        id.clone(),
                        t.meta.web_seeds.clone(),
                        protection.public_peers_only,
                    ));
                }

                let refresh_interval = if t.active_peers.len() < 12 {
                    Duration::from_secs(25)
                } else {
                    Duration::from_secs(120)
                };
                let refresh_due = t
                    .last_tracker_refresh
                    .is_none_or(|prev| now.saturating_duration_since(prev) > refresh_interval);
                if refresh_due && !t.allow_loopback_peers {
                    t.last_tracker_refresh = Some(now);
                    let left = t.selected_bytes().saturating_sub(t.downloaded_bytes());
                    need_tracker_refresh.push(TrackerRefreshTask {
                        id: id.clone(),
                        info_hash: t.meta.info_hash,
                        left,
                        trackers: t.meta.trackers.clone(),
                        public_only: protection.public_peers_only,
                    });
                }

                let keys: Vec<PeerKey> = t
                    .known_peers
                    .iter()
                    .map(|&addr| PeerKey {
                        info_hash: t.meta.info_hash,
                        addr,
                    })
                    .collect();
                by_hash.insert(t.meta.info_hash, keys);
                for (&k, &v) in &t.peer_states {
                    states.insert(k, v);
                }
                for (&k, &v) in &t.peer_attempts {
                    attempts.insert(k, v);
                }

                if t.active_peers.is_empty() {
                    if t.known_peers.is_empty() {
                        t.status = TorrentStatus::Connecting;
                        t.status_detail = "Querying trackers…".to_string();
                    } else {
                        t.status = TorrentStatus::Connecting;
                        t.status_detail = format!("Connecting ({} peers known)…", t.known_peers.len());
                    }
                } else if t.stream_only {
                    t.status = TorrentStatus::Downloading;
                    t.status_detail = format!(
                        "Streaming · {} RAM · {} {}",
                        crate::release::format_bytes(t.ram_bytes as u64),
                        t.active_peers.len(),
                        if t.active_peers.len() == 1 { "peer" } else { "peers" }
                    );
                } else if t.speed_bps > 1024.0 {
                    t.status = TorrentStatus::Downloading;
                    t.status_detail = format!(
                        "Pulling from {} peer{}",
                        t.active_peers.len(),
                        if t.active_peers.len() == 1 { "" } else { "s" }
                    );
                } else {
                    t.status = TorrentStatus::Downloading;
                    t.status_detail = format!(
                        "Negotiating with {} of {} peers…",
                        t.active_peers.len(),
                        t.known_peers.len().max(t.active_peers.len())
                    );
                }
            }
        }

        {
            let mut hist = inner.speed_history.lock().unwrap();
            hist.push_back(total_speed);
            while hist.len() > 24 {
                hist.pop_front();
            }
        }

        {
            let mut ws_map = inner.web_seed_tasks.lock().unwrap();
            for handles in ws_map.values_mut() {
                handles.retain(|h| !h.is_finished());
            }
            for (id, urls, public_only) in need_web_seeds {
                let entry = ws_map.entry(id.clone()).or_default();
                while entry.len() < 2 {
                    let seed_url = urls[entry.len() % urls.len()].clone();
                    let inner_c = Arc::clone(&inner);
                    let id_c = id.clone();
                    entry.push(tokio::spawn(async move {
                        run_web_seed_worker(inner_c, id_c, seed_url, public_only).await;
                    }));
                }
            }
        }

        for TrackerRefreshTask {
            id,
            info_hash: ih,
            left,
            trackers,
            public_only,
        } in need_tracker_refresh
        {
            let urls = tracker_urls_for(&trackers);
            let total_urls = urls.len();
            let remaining_trackers = Arc::new(std::sync::atomic::AtomicUsize::new(total_urls));
            let responded_trackers = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            for url in urls {
                let inner_clone = Arc::clone(&inner);
                let id_clone = id.clone();
                let rem = Arc::clone(&remaining_trackers);
                let resp = Arc::clone(&responded_trackers);
                tokio::spawn(async move {
                    if let Some(info) = announce_tracker(&url, ih, left, public_only).await {
                        resp.fetch_add(1, Ordering::Relaxed);
                        let mut map = inner_clone.torrents.lock().unwrap();
                        if let Some(t) = map.get_mut(&id_clone) {
                            t.seeders = t.seeders.max(info.seeders);
                            let mut existing: HashSet<SocketAddr> =
                                t.known_peers.iter().copied().collect();
                            for addr in info.peers {
                                if existing.insert(addr) {
                                    t.known_peers.push(addr);
                                }
                            }
                        }
                        inner_clone.wake.notify_one();
                    }
                    if rem.fetch_sub(1, Ordering::AcqRel) == 1 {
                        let responding = resp.load(Ordering::Relaxed);
                        let mut map = inner_clone.torrents.lock().unwrap();
                        if let Some(t) = map.get_mut(&id_clone)
                            && t.known_peers.is_empty()
                            && t.status != TorrentStatus::Completed
                        {
                            t.status = TorrentStatus::Stalled;
                            t.status_detail = format!(
                                "No peers yet ({responding} tracker{} replied)",
                                if responding == 1 { "" } else { "s" }
                            );
                        }
                        inner_clone.wake.notify_one();
                    }
                });
            }
        }

        let mut active_keys = HashSet::new();
        {
            let mut tasks = inner.peer_tasks.lock().unwrap();
            tasks.retain(|&key, handle| {
                if handle.is_finished() {
                    false
                } else if !by_hash.contains_key(&key.info_hash) {
                    handle.abort();
                    false
                } else {
                    active_keys.insert(key);
                    true
                }
            });
        }

        let stale = idle_peers(&states, &by_hash, &active_keys, &attempts, now);
        if !stale.is_empty() {
            let mut tasks = inner.peer_tasks.lock().unwrap();
            for key in stale {
                if let Some(handle) = tasks.remove(&key) {
                    handle.abort();
                    active_keys.remove(&key);
                    inner
                        .counters
                        .idle_peers_rotated
                        .fetch_add(1, Ordering::Relaxed);
                }
            }
        }

        let per_torrent_cap = (protection.max_peers_per_torrent.max(32) * 3).min(128);
        let limit = (per_torrent_cap * by_hash.len().max(1)).min(192);
        let to_connect = next_peers(&by_hash, &active_keys, &attempts, now, limit);

        for key in to_connect {
            let id = hex::encode(key.info_hash);
            {
                let mut map = inner.torrents.lock().unwrap();
                if let Some(t) = map.get_mut(&id) {
                    t.peer_attempts.insert(key, now);
                } else {
                    continue;
                }
            }
            let inner_clone = Arc::clone(&inner);
            let handle = tokio::spawn(async move {
                let _ = run_peer_session(inner_clone, id, key).await;
            });
            inner.peer_tasks.lock().unwrap().insert(key, handle);
            active_keys.insert(key);
        }

        inner
            .counters
            .active_peer_connections
            .store(active_keys.len() as u64, Ordering::Relaxed);
    }
}

fn shared_web_seed_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .pool_max_idle_per_host(4)
            .user_agent("Laddaner/0.1")
            .build()
            .expect("web seed HTTP client")
    })
}

async fn run_web_seed_worker(
    inner: Arc<EngineInner>,
    id: String,
    base_url: String,
    public_only: bool,
) {
    let Ok(parsed) = Url::parse(&base_url) else {
        return;
    };
    let Some(host) = parsed.host_str() else {
        return;
    };
    let Some(port) = parsed.port_or_known_default() else {
        return;
    };
    if public_only {
        let Ok(Ok(mut addrs)) = timeout(Duration::from_secs(3), tokio::net::lookup_host((host, port))).await else {
            return;
        };
        if !addrs.any(|a| is_global_ip(a.ip())) {
            return;
        }
    }

    let client = shared_web_seed_client();
    let mut consecutive_errors = 0u32;

    loop {
        let claim = {
            let mut map = inner.torrents.lock().unwrap();
            let Some(t) = map.get_mut(&id) else {
                break;
            };
            if t.paused || t.checking || t.status == TorrentStatus::Completed {
                break;
            }
            if t.meta.files.len() != 1 {
                break;
            }
            t.claim_piece_for_web_seed().map(|piece_idx| {
                (
                    piece_idx,
                    Arc::clone(&t.meta),
                    Arc::clone(&t.file_pool),
                    t.selected_files.clone(),
                    t.stream_only,
                )
            })
        };

        let Some((piece_idx, meta, file_pool, selected_files, stream_only)) = claim else {
            let notified = inner.stream_wake.notified();
            let _ = timeout(Duration::from_secs(2), notified).await;
            continue;
        };

        let target_url = if base_url.ends_with('/') {
            format!("{base_url}{}", meta.files[0].display_path)
        } else {
            base_url.clone()
        };
        let start = (piece_idx as u64) * meta.piece_length;
        let len = meta.piece_size(piece_idx);
        let end = start + len.saturating_sub(1);

        let fetched = client
            .get(&target_url)
            .header("Range", format!("bytes={start}-{end}"))
            .send()
            .await;

        let piece_bytes = match fetched {
            Ok(resp) if resp.status().is_success() => match resp.bytes().await {
                Ok(b) if b.len() as u64 == len => Some(b.to_vec()),
                _ => None,
            },
            _ => None,
        };

        let Some(data) = piece_bytes else {
            consecutive_errors += 1;
            {
                let mut map = inner.torrents.lock().unwrap();
                if let Some(t) = map.get_mut(&id) {
                    t.finish_piece_write(piece_idx, false, None);
                }
            }
            if consecutive_errors >= 3 {
                break;
            }
            sleep(Duration::from_secs(1)).await;
            continue;
        };

        consecutive_errors = 0;
        let data_len = data.len() as u64;
        inner
            .counters
            .download_piece_payload_bytes
            .fetch_add(data_len, Ordering::Relaxed);
        inner
            .counters
            .download_transport_bytes
            .fetch_add(data_len, Ordering::Relaxed);

        let expected = meta.piece_hashes[piece_idx];
        let verify_res = tokio::task::spawn_blocking(move || {
            let actual = Sha1::digest(&data);
            if actual.as_slice() != expected {
                return (false, None);
            }
            if stream_only {
                return (true, Some(data));
            }
            let ok = file_pool
                .write_piece(&selected_files, piece_idx, &data)
                .is_ok();
            (ok, None)
        })
        .await;

        let (ok, ram_data) = verify_res.unwrap_or((false, None));
        {
            let mut map = inner.torrents.lock().unwrap();
            if let Some(t) = map.get_mut(&id) {
                if ok {
                    t.bytes_this_window += data_len;
                }
                t.finish_piece_write(piece_idx, ok, ram_data);
            }
        }
        if ok {
            inner.piece_ready.notify_waiters();
            if !stream_only {
                inner.session_dirty.store(true, Ordering::Release);
            }
        }
        let limit = inner.speed_limit_bps.load(Ordering::Relaxed);
        if limit > 0 {
            let delay_ms = (data_len * 1000) / limit.max(1);
            if delay_ms > 0 {
                sleep(Duration::from_millis(delay_ms.min(250))).await;
            }
        }
    }
}

async fn connect_tuned_peer(addr: SocketAddr) -> Result<TcpStream> {
    let socket = if addr.is_ipv4() {
        TcpSocket::new_v4()?
    } else {
        TcpSocket::new_v6()?
    };
    let _ = socket.set_recv_buffer_size(4 * 1024 * 1024);
    let _ = socket.set_send_buffer_size(256 * 1024);
    let _ = socket.set_nodelay(true);
    let stream = timeout(Duration::from_millis(2500), socket.connect(addr)).await??;
    let _ = stream.set_nodelay(true);
    Ok(stream)
}

async fn run_peer_session(inner: Arc<EngineInner>, id: String, key: PeerKey) -> Result<()> {
    let protection = inner.protection.read().await.clone();
    let allow_loopback = {
        let map = inner.torrents.lock().unwrap();
        map.get(&id).is_some_and(|t| t.allow_loopback_peers)
    };
    if protection.public_peers_only && !allow_loopback && !is_global_ip(key.addr.ip()) {
        bail!("private peer rejected by boundary");
    }

    let mut stream = connect_tuned_peer(key.addr).await?;

    let raw_hs = build_outbound_handshake(
        &key.info_hash,
        protection.strip_handshake_reserved || protection.download_only,
        protection.randomize_peer_id || protection.download_only,
        &inner.fallback_peer_id,
    );
    let sanitized_hs = sanitize_outbound_handshake(
        &raw_hs,
        protection.strip_handshake_reserved || protection.download_only,
        protection.randomize_peer_id || protection.download_only,
    )?;
    stream.write_all(&sanitized_hs).await?;
    inner.counters.peer_handshakes.fetch_add(1, Ordering::Relaxed);

    let mut remote_hs = [0u8; 68];
    timeout(Duration::from_secs(5), stream.read_exact(&mut remote_hs)).await??;
    if &remote_hs[..20] != BT_PROTOCOL || remote_hs[28..48] != key.info_hash {
        bail!("invalid remote handshake");
    }

    let (piece_count, endgame_cancel_rx) = {
        let mut map = inner.torrents.lock().unwrap();
        let Some(t) = map.get_mut(&id) else {
            return Ok(());
        };
        t.active_peers.insert(key.addr);
        let now = Instant::now();
        t.peer_states.insert(
            key,
            PeerActivity {
                connected_at: now,
                received_bytes: 0,
                last_piece_at: now,
                ewma_bps: 0.0,
            },
        );
        (t.meta.piece_count(), t.endgame_cancel_tx.subscribe())
    };

    let result = peer_message_loop(
        &inner,
        &id,
        key,
        &mut stream,
        piece_count,
        endgame_cancel_rx,
    )
    .await;

    {
        let mut map = inner.torrents.lock().unwrap();
        if let Some(t) = map.get_mut(&id) {
            t.active_peers.remove(&key.addr);
            t.peer_states.remove(&key);
        }
    }
    result
}

async fn peer_message_loop(
    inner: &Arc<EngineInner>,
    id: &str,
    key: PeerKey,
    stream: &mut TcpStream,
    piece_count: usize,
    mut endgame_cancel_rx: broadcast::Receiver<(usize, u32)>,
) -> Result<()> {
    let (read_half, mut writer) = stream.split();
    let mut reader = BufReader::with_capacity(512 * 1024, read_half);
    let mut peer_has = vec![false; piece_count];
    let mut peer_choking = true;
    let mut sent_interested = false;
    let mut pending_requests: HashMap<(usize, u32), Instant> =
        HashMap::with_capacity(MAX_INFLIGHT_BLOCKS_PER_PEER);
    let mut preferred_piece: Option<usize> = None;
    let mut req_scratch: Vec<(usize, u32, u32)> = Vec::with_capacity(MAX_INFLIGHT_BLOCKS_PER_PEER);
    let mut body_buf: Vec<u8> = Vec::with_capacity(32 * 1024);
    let mut write_batch: Vec<u8> = Vec::with_capacity(16 * 1024);

    let mut ewma_rtt_secs: f64 = 0.06;
    let mut peer_ewma_bps: f64 = 0.0;
    let mut peer_window_bytes: u64 = 0;
    let mut peer_total_bytes: u64 = 0;
    let mut peer_window_start = Instant::now();
    let mut unchoked_at: Option<Instant> = None;
    let mut last_refill_check = Instant::now();

    let download_only = inner.counters.is_download_only();
    if let Some(frame) = filter_outbound_message(&[2], download_only, &inner.counters) {
        writer.write_all(&frame).await?;
        sent_interested = true;
    }

    loop {
        write_batch.clear();
        let dl_only = inner.counters.is_download_only();

        loop {
            match endgame_cancel_rx.try_recv() {
                Ok((c_piece, c_begin)) => {
                    if pending_requests.remove(&(c_piece, c_begin)).is_some() {
                        let cancel = OutboundControl::Cancel {
                            index: c_piece as u32,
                            begin: c_begin,
                            length: BLOCK_SIZE,
                        }
                        .encode();
                        if let Some(frame) =
                            filter_outbound_message(&cancel[4..], dl_only, &inner.counters)
                        {
                            write_batch.extend_from_slice(&frame);
                        }
                    }
                }
                Err(broadcast::error::TryRecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }

        if !peer_choking {
            let now = Instant::now();
            if now.saturating_duration_since(last_refill_check) >= Duration::from_millis(500) {
                last_refill_check = now;
                pending_requests.retain(|_, &mut sent_at| {
                    now.saturating_duration_since(sent_at) < BLOCK_REQ_TIMEOUT
                });
            }

            let slow_peer = unchoked_at.is_some_and(|u| {
                now.saturating_duration_since(u) >= Duration::from_millis(350)
                    && peer_ewma_bps < SLOW_PEER_BPS_THRESHOLD
                    && (peer_total_bytes == 0 || peer_ewma_bps > 0.0)
            });

            let target_inflight = if slow_peer {
                MIN_INFLIGHT_SLOW_PEER
            } else if peer_ewma_bps > 1.0 {
                let bdp = ((peer_ewma_bps * ewma_rtt_secs.max(0.015) * 2.2)
                    / f64::from(BLOCK_SIZE))
                .ceil() as usize;
                bdp.clamp(32, MAX_INFLIGHT_BLOCKS_PER_PEER)
            } else {
                INITIAL_INFLIGHT_BLOCKS
            };

            let refill_floor = if target_inflight <= 8 {
                target_inflight.saturating_sub(1)
            } else {
                (target_inflight * 3) / 4
            };

            if pending_requests.len() <= refill_floor {
                let needed = target_inflight.saturating_sub(pending_requests.len());
                let speed_tier: u8 = if slow_peer { 1 } else { 2 };
                req_scratch.clear();
                let should_stop = {
                    let mut map = inner.torrents.lock().unwrap();
                    match map.get_mut(id) {
                        None => true,
                        Some(t) if t.paused || t.status == TorrentStatus::Completed => true,
                        Some(t) => {
                            if let Some(st) = t.peer_states.get_mut(&key) {
                                st.ewma_bps = peer_ewma_bps;
                            }
                            t.pick_blocks_for_peer(
                                &peer_has,
                                &pending_requests,
                                &mut preferred_piece,
                                speed_tier,
                                needed,
                                &mut req_scratch,
                            );
                            false
                        }
                    }
                };
                if should_stop {
                    break;
                }
                for &(piece_idx, begin, length) in &req_scratch {
                    let req = OutboundControl::Request {
                        index: piece_idx as u32,
                        begin,
                        length,
                    }
                    .encode();
                    if let Some(frame) =
                        filter_outbound_message(&req[4..], dl_only, &inner.counters)
                    {
                        write_batch.extend_from_slice(&frame);
                        pending_requests.insert((piece_idx, begin), now);
                    }
                }
            }
        }

        if !write_batch.is_empty() {
            writer.write_all(&write_batch).await?;
        }

        let mut hdr = [0u8; 4];
        let idle_wait = !peer_choking && pending_requests.is_empty();
        let read_res = if idle_wait {
            tokio::select! {
                res = timeout(Duration::from_secs(2), reader.read_exact(&mut hdr)) => Some(res),
                _ = inner.stream_wake.notified() => None,
            }
        } else {
            Some(timeout(Duration::from_secs(4), reader.read_exact(&mut hdr)).await)
        };

        let Some(read_outcome) = read_res else {
            continue;
        };

        match read_outcome {
            Ok(Ok(_)) => {}
            Ok(Err(e)) => return Err(e.into()),
            Err(_) => {
                let should_stop = {
                    let map = inner.torrents.lock().unwrap();
                    map.get(id)
                        .is_none_or(|t| t.paused || t.status == TorrentStatus::Completed)
                };
                if should_stop {
                    break;
                }
                if !peer_choking && !pending_requests.is_empty() {
                    let now = Instant::now();
                    pending_requests.retain(|_, &mut sent_at| {
                        now.saturating_duration_since(sent_at) < BLOCK_REQ_TIMEOUT
                    });
                    continue;
                }
                if let Some(ka) = filter_outbound_message(&[], dl_only, &inner.counters) {
                    writer.write_all(&ka).await?;
                }
                continue;
            }
        }

        let msg_len = u32::from_be_bytes(hdr);
        if msg_len > MAX_BT_MESSAGE_LEN {
            bail!("oversized incoming peer frame");
        }
        inner
            .counters
            .download_transport_bytes
            .fetch_add(4 + u64::from(msg_len), Ordering::Relaxed);
        if msg_len == 0 {
            continue;
        }

        body_buf.resize(msg_len as usize, 0);
        timeout(Duration::from_secs(15), reader.read_exact(&mut body_buf)).await??;
        let msg_id = body_buf[0];

        match msg_id {
            0 => {
                peer_choking = true;
                unchoked_at = None;
                pending_requests.clear();
            }
            1 => {
                peer_choking = false;
                unchoked_at = Some(Instant::now());
            }
            4 if body_buf.len() == 5 => {
                let idx = u32::from_be_bytes(body_buf[1..5].try_into().unwrap()) as usize;
                if idx < peer_has.len() {
                    peer_has[idx] = true;
                }
                if !sent_interested
                    && let Some(frame) = filter_outbound_message(&[2], dl_only, &inner.counters)
                {
                    writer.write_all(&frame).await?;
                    sent_interested = true;
                }
            }
            5 => {
                let bits = &body_buf[1..];
                let mut has_any = false;
                for (piece_idx, slot) in peer_has.iter_mut().enumerate() {
                    let byte_idx = piece_idx / 8;
                    let bit_idx = 7 - (piece_idx % 8);
                    if let Some(&b) = bits.get(byte_idx)
                        && (b & (1 << bit_idx)) != 0
                    {
                        *slot = true;
                        has_any = true;
                    }
                }
                if has_any
                    && peer_choking
                    && let Some(frame) = filter_outbound_message(&[2], dl_only, &inner.counters)
                {
                    writer.write_all(&frame).await?;
                    sent_interested = true;
                }
            }
            14 => {
                peer_has.fill(true);
                if peer_choking
                    && let Some(frame) = filter_outbound_message(&[2], dl_only, &inner.counters)
                {
                    writer.write_all(&frame).await?;
                    sent_interested = true;
                }
            }
            15 => {
                break;
            }
            16 if body_buf.len() == 13 => {
                let idx = u32::from_be_bytes(body_buf[1..5].try_into().unwrap()) as usize;
                let begin = u32::from_be_bytes(body_buf[5..9].try_into().unwrap());
                pending_requests.remove(&(idx, begin));
            }
            7 if body_buf.len() >= 9 => {
                let now = Instant::now();
                let idx = u32::from_be_bytes(body_buf[1..5].try_into().unwrap()) as usize;
                let begin = u32::from_be_bytes(body_buf[5..9].try_into().unwrap());
                if let Some(sent_at) = pending_requests.remove(&(idx, begin)) {
                    let obs_rtt = now
                        .saturating_duration_since(sent_at)
                        .as_secs_f64()
                        .clamp(0.002, 2.0);
                    ewma_rtt_secs = ewma_rtt_secs * 0.8 + obs_rtt * 0.2;
                }
                let payload = &body_buf[9..];
                let plen = payload.len() as u64;
                peer_window_bytes += plen;
                peer_total_bytes += plen;
                let win_elapsed = now
                    .saturating_duration_since(peer_window_start)
                    .as_secs_f64();
                if win_elapsed >= 0.12 || peer_window_bytes >= 256 * 1024 {
                    let inst = peer_window_bytes as f64 / win_elapsed.max(0.001);
                    peer_ewma_bps = if peer_ewma_bps < 1.0 {
                        inst
                    } else {
                        peer_ewma_bps * 0.45 + inst * 0.55
                    };
                    peer_window_bytes = 0;
                    peer_window_start = now;
                }

                inner
                    .counters
                    .download_piece_payload_bytes
                    .fetch_add(plen, Ordering::Relaxed);

                let pending_write = {
                    let mut map = inner.torrents.lock().unwrap();
                    if let Some(t) = map.get_mut(id) {
                        if t.paused || t.status == TorrentStatus::Completed {
                            break;
                        }
                        if let Some(st) = t.peer_states.get_mut(&key) {
                            st.received_bytes += plen;
                            st.last_piece_at = now;
                            st.ewma_bps = peer_ewma_bps;
                        }
                        t.accept_block(idx, begin, payload)
                    } else {
                        break;
                    }
                };
                if let Some(pw) = pending_write {
                    let inner_w = Arc::clone(inner);
                    let id_w = id.to_string();
                    tokio::task::spawn_blocking(move || {
                        let expected_hash = pw.meta.piece_hashes[pw.piece_idx];
                        let actual = Sha1::digest(&pw.data);
                        let (ok, ram_data) = if actual.as_slice() != expected_hash {
                            (false, None)
                        } else if pw.stream_only {
                            (true, Some(pw.data))
                        } else {
                            let written = pw
                                .file_pool
                                .write_piece(&pw.selected_files, pw.piece_idx, &pw.data)
                                .is_ok();
                            (written, None)
                        };
                        {
                            let mut map = inner_w.torrents.lock().unwrap();
                            if let Some(t) = map.get_mut(&id_w) {
                                t.finish_piece_write(pw.piece_idx, ok, ram_data);
                            }
                        }
                        if ok {
                            inner_w.piece_ready.notify_waiters();
                            if !pw.stream_only {
                                inner_w.session_dirty.store(true, Ordering::Release);
                            }
                        }
                        inner_w.wake.notify_one();
                    });
                }

                let limit = inner.speed_limit_bps.load(Ordering::Relaxed);
                if limit > 0 {
                    let delay_ms = (plen * 1000) / limit.max(1);
                    if delay_ms > 0 {
                        sleep(Duration::from_millis(delay_ms.min(250))).await;
                    }
                }
            }
            _ => {}
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn full_engine_downloads_verified_file_with_zero_upload() {
        let dir = std::env::temp_dir().join(format!("laddaner-engine-e2e-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let payload: Vec<u8> = (0..65_536u32).map(|i| ((i * 19 + 3) % 251) as u8).collect();
        let meta = TorrentMeta::build_single_file_fixture(
            "Verified.Release.2026.2160p.mkv",
            &payload,
            16_384,
            "http://127.0.0.1:9/announce",
        );
        let expected_hash = meta.info_hash;

        let cfg = Config {
            download_dir: dir.clone(),
            protection: ProtectionConfig::maximum(),
            ..Default::default()
        };

        let engine = TorrentEngine::start_with_data_dir(&cfg, Some(dir.join("data"))).unwrap();
        let rt = Arc::clone(engine.runtime());

        let (peer_addr, seeder_handle) = rt.block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let seeder_bytes = payload.clone();
            let handle = tokio::spawn(async move {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut hs = [0u8; 68];
                sock.read_exact(&mut hs).await.unwrap();
                assert_eq!(&hs[20..28], &[0u8; 8]);
                assert_eq!(&hs[28..48], &expected_hash);

                let mut reply = [0u8; 68];
                reply[..20].copy_from_slice(BT_PROTOCOL);
                reply[28..48].copy_from_slice(&expected_hash);
                reply[48..68].copy_from_slice(b"-E2ESEED-00000000001");
                sock.write_all(&reply).await.unwrap();

                let bitfield = [0, 0, 0, 2, 5, 0xF0];
                sock.write_all(&bitfield).await.unwrap();
                sock.write_all(&[0, 0, 0, 1, 1]).await.unwrap();

                let mut observed_upload = 0u64;
                loop {
                    let mut len_buf = [0u8; 4];
                    if sock.read_exact(&mut len_buf).await.is_err() {
                        break;
                    }
                    let len = u32::from_be_bytes(len_buf) as usize;
                    if len == 0 {
                        continue;
                    }
                    let mut msg = vec![0u8; len];
                    if sock.read_exact(&mut msg).await.is_err() {
                        break;
                    }
                    if msg[0] == 7 {
                        observed_upload += len.saturating_sub(9) as u64;
                    } else if msg[0] == 6 && len == 13 {
                        let idx = u32::from_be_bytes(msg[1..5].try_into().unwrap()) as usize;
                        let begin = u32::from_be_bytes(msg[5..9].try_into().unwrap()) as usize;
                        let req_len = u32::from_be_bytes(msg[9..13].try_into().unwrap()) as usize;
                        let start = idx * 16_384 + begin;
                        let block = &seeder_bytes[start..start + req_len];
                        let total = (9 + block.len()) as u32;
                        let mut frame = Vec::with_capacity(4 + total as usize);
                        frame.extend_from_slice(&total.to_be_bytes());
                        frame.push(7);
                        frame.extend_from_slice(&(idx as u32).to_be_bytes());
                        frame.extend_from_slice(&(begin as u32).to_be_bytes());
                        frame.extend_from_slice(block);
                        let _ = sock.write_all(&frame).await;
                    }
                }
                observed_upload
            });
            (addr, handle)
        });

        let selected = meta.default_selected_files();
        engine
            .add_torrent_with_peers(meta, dir.clone(), selected, true, true, vec![peer_addr])
            .unwrap();

        let deadline = Instant::now() + Duration::from_secs(8);
        let mut completed = false;
        while Instant::now() < deadline {
            let snap = engine.snapshot();
            if let Some(t) = snap.torrents.first()
                && t.status == TorrentStatus::Completed
            {
                completed = true;
                assert_eq!(snap.boundary.outbound_piece_payload_bytes, 0);
                assert_eq!(snap.boundary.outbound_extended_payload_bytes, 0);
                assert_eq!(t.completed_pieces, 4);
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }

        assert!(completed, "engine did not complete loopback torrent");
        let written = fs::read(dir.join("Verified.Release.2026.2160p.mkv")).unwrap();
        assert_eq!(written, payload);

        let observed_upload = rt.block_on(async {
            timeout(Duration::from_secs(2), seeder_handle)
                .await
                .unwrap()
                .unwrap()
        });
        assert_eq!(observed_upload, 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resumes_existing_verified_pieces_from_disk_and_persists_session() {
        let dir =
            std::env::temp_dir().join(format!("laddaner-resume-e2e-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let data_dir = dir.join("data");

        let payload: Vec<u8> = (0..65_536u32).map(|i| ((i * 31 + 7) % 251) as u8).collect();
        let meta = TorrentMeta::build_single_file_fixture(
            "Partial.Resume.Test.bin",
            &payload,
            16_384,
            "http://127.0.0.1:9/announce",
        );

        let mut partial = vec![0u8; payload.len()];
        partial[0..16_384].copy_from_slice(&payload[0..16_384]);
        partial[32_768..49_152].copy_from_slice(&payload[32_768..49_152]);
        fs::write(dir.join("Partial.Resume.Test.bin"), &partial).unwrap();

        let cfg = Config {
            download_dir: dir.clone(),
            protection: ProtectionConfig::maximum(),
            ..Default::default()
        };

        let engine = TorrentEngine::start_with_data_dir(&cfg, Some(data_dir.clone())).unwrap();
        let sel = meta.default_selected_files();
        let id = engine.add_torrent(meta, dir.clone(), sel, true).unwrap();
        engine.toggle_pause(&id);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut verified = 0usize;
        while Instant::now() < deadline {
            let snap = engine.snapshot();
            if let Some(t) = snap.torrents.first()
                && !t.status_detail.starts_with("Checking")
            {
                verified = t.completed_pieces;
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        assert_eq!(verified, 2);

        persist_session_snapshot(&engine.inner);
        drop(engine);

        let restored = TorrentEngine::start_with_data_dir(&cfg, Some(data_dir)).unwrap();
        let snap = restored.snapshot();
        assert_eq!(snap.torrents.len(), 1);
        assert_eq!(snap.torrents[0].id, id);
        assert_eq!(snap.torrents[0].completed_pieces, 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn zero_upload_ram_stream_serves_http_ranges_without_writing_to_disk() {
        let dir = std::env::temp_dir().join(format!("laddaner-stream-e2e-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let payload: Vec<u8> = (0..131_072u32).map(|i| ((i * 29 + 11) % 251) as u8).collect();
        let meta = TorrentMeta::build_single_file_fixture(
            "ZeroDisk.Stream.Test.mkv",
            &payload,
            32_768,
            "http://127.0.0.1:9/announce",
        );
        let expected_hash = meta.info_hash;

        let cfg = Config {
            download_dir: dir.clone(),
            protection: ProtectionConfig::maximum(),
            ..Default::default()
        };
        let engine = TorrentEngine::start_with_data_dir(&cfg, None).unwrap();
        let rt = Arc::clone(engine.runtime());

        let peer_addr = rt.block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let seeder_bytes = payload.clone();
            tokio::spawn(async move {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut hs = [0u8; 68];
                sock.read_exact(&mut hs).await.unwrap();
                let mut reply = [0u8; 68];
                reply[..20].copy_from_slice(BT_PROTOCOL);
                reply[28..48].copy_from_slice(&expected_hash);
                reply[48..68].copy_from_slice(b"-STREAMSEED-00000001");
                sock.write_all(&reply).await.unwrap();
                sock.write_all(&[0, 0, 0, 2, 5, 0xF0]).await.unwrap();
                sock.write_all(&[0, 0, 0, 1, 1]).await.unwrap();

                loop {
                    let mut len_buf = [0u8; 4];
                    if sock.read_exact(&mut len_buf).await.is_err() {
                        break;
                    }
                    let len = u32::from_be_bytes(len_buf) as usize;
                    if len == 0 {
                        continue;
                    }
                    let mut msg = vec![0u8; len];
                    if sock.read_exact(&mut msg).await.is_err() {
                        break;
                    }
                    if msg[0] == 6 && len == 13 {
                        let idx = u32::from_be_bytes(msg[1..5].try_into().unwrap()) as usize;
                        let begin = u32::from_be_bytes(msg[5..9].try_into().unwrap()) as usize;
                        let req_len = u32::from_be_bytes(msg[9..13].try_into().unwrap()) as usize;
                        let start = idx * 32_768 + begin;
                        let block = &seeder_bytes[start..start + req_len];
                        let total = (9 + block.len()) as u32;
                        let mut frame = Vec::with_capacity(4 + total as usize);
                        frame.extend_from_slice(&total.to_be_bytes());
                        frame.push(7);
                        frame.extend_from_slice(&(idx as u32).to_be_bytes());
                        frame.extend_from_slice(&(begin as u32).to_be_bytes());
                        frame.extend_from_slice(block);
                        let _ = sock.write_all(&frame).await;
                    }
                }
            });
            addr
        });

        let selected = meta.default_selected_files();
        let (_id, stream_url) = engine
            .add_stream_torrent_with_peers(meta, dir.clone(), selected, 0, true, vec![peer_addr])
            .unwrap();

        let (mid_slice, full_bytes) = rt.block_on(async {
            let client = reqwest::Client::new();
            let range_resp = client
                .get(&stream_url)
                .header("Range", "bytes=70000-89999")
                .send()
                .await
                .unwrap();
            assert_eq!(range_resp.status(), reqwest::StatusCode::PARTIAL_CONTENT);
            let mid = range_resp.bytes().await.unwrap().to_vec();

            let full_resp = client.get(&stream_url).send().await.unwrap();
            assert_eq!(full_resp.status(), reqwest::StatusCode::OK);
            let full = full_resp.bytes().await.unwrap().to_vec();
            (mid, full)
        });

        assert_eq!(mid_slice, payload[70_000..90_000]);
        assert_eq!(full_bytes, payload);
        assert!(
            !dir.join("ZeroDisk.Stream.Test.mkv").exists(),
            "stream-only mode must never write files to disk"
        );
        let snap = engine.snapshot();
        assert_eq!(snap.boundary.outbound_piece_payload_bytes, 0);
        assert!(snap.torrents[0].stream_only);

        let _ = fs::remove_dir_all(&dir);
    }
}
