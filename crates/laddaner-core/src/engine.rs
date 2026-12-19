use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::{Notify, RwLock};
use tokio::time::{sleep, timeout};

use crate::bencode::{TorrentFile, TorrentMeta};
use crate::boundary::{
    BT_PROTOCOL, BoundaryCounters, BoundarySnapshot, MAX_BT_MESSAGE_LEN, OutboundControl,
    build_outbound_handshake, filter_outbound_message, random_peer_id, sanitize_outbound_handshake,
};
use crate::config::{Config, ProtectionConfig, SpeedPreset};
use crate::release::{ParsedRelease, parse_release};
use crate::scheduling::{PeerActivity, PeerKey, idle_peers, next_peers};
use crate::tracker::{announce_tracker, is_global_ip, tracker_urls_for};

const BLOCK_SIZE: u32 = 16_384;
const MAX_INFLIGHT_BLOCKS_PER_PEER: usize = 64;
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

struct PieceBuffer {
    data: Vec<u8>,
    received_blocks: Vec<bool>,
    requested_blocks: Vec<Option<Instant>>,
}

impl PieceBuffer {
    fn new(size: usize) -> Self {
        let blocks = size.div_ceil(BLOCK_SIZE as usize);
        Self {
            data: vec![0u8; size],
            received_blocks: vec![false; blocks],
            requested_blocks: vec![None; blocks],
        }
    }

    fn all_received(&self) -> bool {
        self.received_blocks.iter().all(|&b| b)
    }
}

struct PendingPieceWrite {
    meta: TorrentMeta,
    save_dir: PathBuf,
    selected_files: HashSet<usize>,
    piece_idx: usize,
    data: Vec<u8>,
}

struct ActiveTorrent {
    meta: TorrentMeta,
    parsed: ParsedRelease,
    save_dir: PathBuf,
    selected_files: HashSet<usize>,
    needed_pieces: Vec<bool>,
    completed_pieces: Vec<bool>,
    verifying_pieces: HashSet<usize>,
    in_progress: HashMap<usize, PieceBuffer>,
    checking: bool,
    sequential: bool,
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
        allow_loopback_peers: bool,
    ) -> Self {
        let parsed = parse_release(&meta.name);
        let selected_set: HashSet<usize> = selected_files.iter().copied().collect();
        let needed_pieces = meta.pieces_for_files(&selected_files);
        let piece_count = meta.piece_count();
        Self {
            meta,
            parsed,
            save_dir,
            selected_files: selected_set,
            needed_pieces,
            completed_pieces: vec![false; piece_count],
            verifying_pieces: HashSet::new(),
            in_progress: HashMap::new(),
            checking: false,
            sequential,
            paused: false,
            status: TorrentStatus::Connecting,
            status_detail: "Finding seeders…".to_string(),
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
        let mut total = 0u64;
        for (idx, &done) in self.completed_pieces.iter().enumerate() {
            if !self.needed_pieces.get(idx).copied().unwrap_or(false) {
                continue;
            }
            if done || self.verifying_pieces.contains(&idx) {
                total += self.meta.piece_size(idx);
            } else if let Some(buf) = self.in_progress.get(&idx) {
                let piece_len = buf.data.len() as u64;
                let received: u64 = buf
                    .received_blocks
                    .iter()
                    .enumerate()
                    .filter(|&(_, &ok)| ok)
                    .map(|(bi, _)| {
                        let start = (bi as u64) * u64::from(BLOCK_SIZE);
                        u64::from(BLOCK_SIZE).min(piece_len.saturating_sub(start))
                    })
                    .sum();
                total += received;
            }
        }
        total.min(self.selected_bytes().max(1))
    }

    fn is_complete(&self) -> bool {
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

    fn pick_block_from_piece(
        &mut self,
        piece_idx: usize,
        now: Instant,
        req_timeout: Duration,
    ) -> Option<(usize, u32, u32)> {
        let piece_size = self.meta.piece_size(piece_idx) as usize;
        let buf = self
            .in_progress
            .entry(piece_idx)
            .or_insert_with(|| PieceBuffer::new(piece_size));
        for (bi, received) in buf.received_blocks.iter().enumerate() {
            if *received {
                continue;
            }
            let expired = buf.requested_blocks[bi]
                .is_none_or(|t| now.saturating_duration_since(t) > req_timeout);
            if expired {
                buf.requested_blocks[bi] = Some(now);
                let begin = (bi as u32) * BLOCK_SIZE;
                let length = BLOCK_SIZE.min((piece_size as u32).saturating_sub(begin));
                return Some((piece_idx, begin, length));
            }
        }
        None
    }

    fn pick_block_for_peer(&mut self, peer_bitfield: &[bool]) -> Option<(usize, u32, u32)> {
        let now = Instant::now();
        let req_timeout = Duration::from_secs(6);

        let mut active_pieces: Vec<usize> = self
            .in_progress
            .keys()
            .copied()
            .filter(|&p| {
                self.needed_pieces.get(p).copied().unwrap_or(false)
                    && !self.completed_pieces[p]
                    && !self.verifying_pieces.contains(&p)
                    && peer_bitfield.get(p).copied().unwrap_or(false)
            })
            .collect();
        active_pieces.sort_unstable();
        for piece_idx in active_pieces {
            if let Some(req) = self.pick_block_from_piece(piece_idx, now, req_timeout) {
                return Some(req);
            }
        }

        let piece_count = self.meta.piece_count();
        if self.sequential {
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
            for piece_idx in boundary_pieces {
                if piece_idx < piece_count
                    && self.needed_pieces[piece_idx]
                    && !self.completed_pieces[piece_idx]
                    && !self.verifying_pieces.contains(&piece_idx)
                    && peer_bitfield.get(piece_idx).copied().unwrap_or(false)
                    && let Some(req) = self.pick_block_from_piece(piece_idx, now, req_timeout)
                {
                    return Some(req);
                }
            }
        }

        for piece_idx in 0..piece_count {
            if !self.needed_pieces[piece_idx]
                || self.completed_pieces[piece_idx]
                || self.verifying_pieces.contains(&piece_idx)
                || !peer_bitfield.get(piece_idx).copied().unwrap_or(false)
            {
                continue;
            }
            if let Some(req) = self.pick_block_from_piece(piece_idx, now, req_timeout) {
                return Some(req);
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
            || self.completed_pieces[piece_idx]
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
        let buf = self
            .in_progress
            .entry(piece_idx)
            .or_insert_with(|| PieceBuffer::new(piece_size));
        buf.data[start..end].copy_from_slice(payload);
        let bi = start / (BLOCK_SIZE as usize);
        if bi < buf.received_blocks.len() {
            buf.received_blocks[bi] = true;
        }
        self.bytes_this_window += payload.len() as u64;

        if buf.all_received() {
            let data = self.in_progress.remove(&piece_idx).unwrap().data;
            self.verifying_pieces.insert(piece_idx);
            return Some(PendingPieceWrite {
                meta: self.meta.clone(),
                save_dir: self.save_dir.clone(),
                selected_files: self.selected_files.clone(),
                piece_idx,
                data,
            });
        }
        None
    }

    fn finish_piece_write(&mut self, piece_idx: usize, verified: bool) {
        self.verifying_pieces.remove(&piece_idx);
        if verified && piece_idx < self.completed_pieces.len() {
            self.completed_pieces[piece_idx] = true;
            if self.is_complete() {
                self.status = TorrentStatus::Completed;
                self.status_detail = "Ready".to_string();
                self.speed_bps = 0.0;
                self.active_peers.clear();
                self.peer_states.clear();
            }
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
                    if self.completed_pieces[p] {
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
            .filter(|&p| self.completed_pieces.get(p).copied().unwrap_or(false))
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
            .filter(|&(i, &d)| d && self.needed_pieces[i])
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

fn write_verified_piece(
    meta: &TorrentMeta,
    save_dir: &Path,
    selected_files: &HashSet<usize>,
    piece_idx: usize,
    data: &[u8],
) -> Result<()> {
    let piece_start = (piece_idx as u64) * meta.piece_length;
    let piece_end = piece_start + data.len() as u64;
    let multi_file = meta.files.len() > 1;
    let base_dir = if multi_file {
        save_dir.join(sanitize_folder(&meta.name))
    } else {
        save_dir.to_path_buf()
    };

    for file in &meta.files {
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
        let mut full_path = base_dir.clone();
        for seg in &file.path {
            full_path.push(seg);
        }
        if let Some(parent) = full_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed creating {}", parent.display()))?;
        }
        let mut f = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&full_path)
            .with_context(|| format!("failed opening {}", full_path.display()))?;
        let file_offset = overlap_start - file_start;
        let data_offset = (overlap_start - piece_start) as usize;
        let write_len = (overlap_end - overlap_start) as usize;
        f.seek(SeekFrom::Start(file_offset))?;
        f.write_all(&data[data_offset..data_offset + write_len])?;
    }
    Ok(())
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

pub struct TorrentEngine {
    inner: Arc<EngineInner>,
    runtime: Arc<tokio::runtime::Runtime>,
}

struct EngineInner {
    torrents: Mutex<BTreeMap<String, ActiveTorrent>>,
    order: Mutex<Vec<String>>,
    counters: Arc<BoundaryCounters>,
    protection: RwLock<ProtectionConfig>,
    speed_preset: Mutex<SpeedPreset>,
    speed_history: Mutex<VecDeque<f64>>,
    peer_tasks: Mutex<HashMap<PeerKey, tokio::task::JoinHandle<()>>>,
    wake: Notify,
    fallback_peer_id: [u8; 20],
    data_dir: Option<PathBuf>,
    session_dirty: AtomicBool,
}

impl TorrentEngine {
    pub fn start(config: &Config) -> Result<Self> {
        Self::start_with_data_dir(config, Some(Config::data_dir()))
    }

    pub fn start_with_data_dir(config: &Config, data_dir: Option<PathBuf>) -> Result<Self> {
        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(4)
                .enable_all()
                .build()?,
        );
        let inner = Arc::new(EngineInner {
            torrents: Mutex::new(BTreeMap::new()),
            order: Mutex::new(Vec::new()),
            counters: BoundaryCounters::new(config.protection.download_only),
            protection: RwLock::new(config.protection.clone()),
            speed_preset: Mutex::new(config.speed_preset),
            speed_history: Mutex::new(VecDeque::from(vec![0.0; 24])),
            peer_tasks: Mutex::new(HashMap::new()),
            wake: Notify::new(),
            fallback_peer_id: random_peer_id(),
            data_dir: data_dir.clone(),
            session_dirty: AtomicBool::new(false),
        });

        let engine = Self {
            inner: Arc::clone(&inner),
            runtime: Arc::clone(&runtime),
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
        self.add_torrent_internal(meta, save_dir, selected_files, sequential, false, Vec::new())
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
        self.add_torrent_internal(meta, save_dir, selected, true, true, vec![peer_addr])
    }

    fn add_torrent_internal(
        &self,
        meta: TorrentMeta,
        save_dir: PathBuf,
        selected_files: Vec<usize>,
        sequential: bool,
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
            allow_loopback_peers,
        );
        if !initial_peers.is_empty() {
            active.known_peers = initial_peers;
            active.seeders = active.known_peers.len() as u32;
            active.last_tracker_refresh = Some(Instant::now());
        }
        let needs_verify =
            has_existing_files_on_disk(&meta_for_verify, &save_dir_for_verify, &active.selected_files);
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
        }
        self.inner.session_dirty.store(true, Ordering::Release);
        self.inner.wake.notify_one();
    }

    pub fn toggle_sequential(&self, id: &str) {
        let mut map = self.inner.torrents.lock().unwrap();
        if let Some(t) = map.get_mut(id) {
            t.sequential = !t.sequential;
        }
        self.inner.session_dirty.store(true, Ordering::Release);
    }

    pub fn toggle_file_selection(&self, id: &str, file_index: usize) {
        let mut map = self.inner.torrents.lock().unwrap();
        if let Some(t) = map.get_mut(id) {
            if t.selected_files.contains(&file_index) {
                if t.selected_files.len() > 1 {
                    t.selected_files.remove(&file_index);
                }
            } else {
                t.selected_files.insert(file_index);
            }
            let list: Vec<usize> = t.selected_files.iter().copied().collect();
            t.needed_pieces = t.meta.pieces_for_files(&list);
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
        let _ = timeout(Duration::from_millis(750), inner.wake.notified()).await;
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

                let refresh_interval = if t.active_peers.len() < 8 {
                    Duration::from_secs(30)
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

        let limit = (protection.max_peers_per_torrent.max(16) * 2) * by_hash.len().max(1);
        let to_connect = next_peers(&by_hash, &active_keys, &attempts, now, limit.min(64));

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

async fn run_peer_session(inner: Arc<EngineInner>, id: String, key: PeerKey) -> Result<()> {
    let protection = inner.protection.read().await.clone();
    let allow_loopback = {
        let map = inner.torrents.lock().unwrap();
        map.get(&id).is_some_and(|t| t.allow_loopback_peers)
    };
    if protection.public_peers_only && !allow_loopback && !is_global_ip(key.addr.ip()) {
        bail!("private peer rejected by boundary");
    }

    let mut stream = timeout(Duration::from_secs(4), TcpStream::connect(key.addr)).await??;
    stream.set_nodelay(true)?;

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
    timeout(Duration::from_secs(6), stream.read_exact(&mut remote_hs)).await??;
    if &remote_hs[..20] != BT_PROTOCOL || remote_hs[28..48] != key.info_hash {
        bail!("invalid remote handshake");
    }

    let piece_count = {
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
            },
        );
        t.meta.piece_count()
    };

    let result = peer_message_loop(&inner, &id, key, &mut stream, piece_count).await;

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
) -> Result<()> {
    let (read_half, mut writer) = stream.split();
    let mut reader = BufReader::with_capacity(256 * 1024, read_half);
    let mut peer_has = vec![false; piece_count];
    let mut peer_choking = true;
    let mut sent_interested = false;
    let mut pending_requests: HashMap<(usize, u32), Instant> =
        HashMap::with_capacity(MAX_INFLIGHT_BLOCKS_PER_PEER);
    let mut body_buf: Vec<u8> = Vec::with_capacity(32 * 1024);
    let mut write_batch: Vec<u8> = Vec::with_capacity(4096);

    let download_only = inner.counters.is_download_only();
    if let Some(frame) = filter_outbound_message(&[2], download_only, &inner.counters) {
        writer.write_all(&frame).await?;
        sent_interested = true;
    }

    loop {
        let should_stop = {
            let map = inner.torrents.lock().unwrap();
            map.get(id)
                .is_none_or(|t| t.paused || t.status == TorrentStatus::Completed)
        };
        if should_stop {
            break;
        }

        if !peer_choking {
            let now = Instant::now();
            pending_requests.retain(|_, &mut sent_at| {
                now.saturating_duration_since(sent_at) < Duration::from_secs(5)
            });
            if pending_requests.len() < MAX_INFLIGHT_BLOCKS_PER_PEER {
                let dl_only = inner.counters.is_download_only();
                write_batch.clear();
                let needed = MAX_INFLIGHT_BLOCKS_PER_PEER - pending_requests.len();
                let reqs: Vec<(usize, u32, u32)> = {
                    let mut map = inner.torrents.lock().unwrap();
                    let mut out = Vec::with_capacity(needed);
                    if let Some(t) = map.get_mut(id) {
                        for _ in 0..needed {
                            if let Some(r) = t.pick_block_for_peer(&peer_has) {
                                out.push(r);
                            } else {
                                break;
                            }
                        }
                    }
                    out
                };
                for (piece_idx, begin, length) in reqs {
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
                if !write_batch.is_empty() {
                    writer.write_all(&write_batch).await?;
                }
            }
        }

        let mut hdr = [0u8; 4];
        match timeout(Duration::from_secs(5), reader.read_exact(&mut hdr)).await {
            Ok(Ok(_)) => {}
            Ok(Err(e)) => return Err(e.into()),
            Err(_) => {
                if !peer_choking && !pending_requests.is_empty() {
                    continue;
                }
                let dl_only = inner.counters.is_download_only();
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
                pending_requests.clear();
            }
            1 => {
                peer_choking = false;
            }
            4 if body_buf.len() == 5 => {
                let idx = u32::from_be_bytes(body_buf[1..5].try_into().unwrap()) as usize;
                if idx < peer_has.len() {
                    peer_has[idx] = true;
                }
                if !sent_interested {
                    let dl_only = inner.counters.is_download_only();
                    if let Some(frame) = filter_outbound_message(&[2], dl_only, &inner.counters) {
                        writer.write_all(&frame).await?;
                        sent_interested = true;
                    }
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
                if has_any && peer_choking {
                    let dl_only = inner.counters.is_download_only();
                    if let Some(frame) = filter_outbound_message(&[2], dl_only, &inner.counters) {
                        writer.write_all(&frame).await?;
                        sent_interested = true;
                    }
                }
            }
            14 => {
                peer_has.fill(true);
                if peer_choking {
                    let dl_only = inner.counters.is_download_only();
                    if let Some(frame) = filter_outbound_message(&[2], dl_only, &inner.counters) {
                        writer.write_all(&frame).await?;
                        sent_interested = true;
                    }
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
                let idx = u32::from_be_bytes(body_buf[1..5].try_into().unwrap()) as usize;
                let begin = u32::from_be_bytes(body_buf[5..9].try_into().unwrap());
                pending_requests.remove(&(idx, begin));
                let payload = &body_buf[9..];
                inner
                    .counters
                    .download_piece_payload_bytes
                    .fetch_add(payload.len() as u64, Ordering::Relaxed);

                let limit_bps = inner.speed_preset.lock().unwrap().limit_bytes_per_sec();
                let pending_write = {
                    let mut map = inner.torrents.lock().unwrap();
                    if let Some(t) = map.get_mut(id) {
                        if let Some(st) = t.peer_states.get_mut(&key) {
                            st.received_bytes += payload.len() as u64;
                            st.last_piece_at = Instant::now();
                        }
                        t.accept_block(idx, begin, payload)
                    } else {
                        None
                    }
                };
                if let Some(pw) = pending_write {
                    let inner_w = Arc::clone(inner);
                    let id_w = id.to_string();
                    tokio::task::spawn_blocking(move || {
                        let expected_hash = pw.meta.piece_hashes[pw.piece_idx];
                        let actual = Sha1::digest(&pw.data);
                        let ok = actual.as_slice() == expected_hash
                            && write_verified_piece(
                                &pw.meta,
                                &pw.save_dir,
                                &pw.selected_files,
                                pw.piece_idx,
                                &pw.data,
                            )
                            .is_ok();
                        let mut map = inner_w.torrents.lock().unwrap();
                        if let Some(t) = map.get_mut(&id_w) {
                            t.finish_piece_write(pw.piece_idx, ok);
                        }
                        if ok {
                            inner_w.session_dirty.store(true, Ordering::Release);
                        }
                        inner_w.wake.notify_one();
                    });
                }
                if let Some(limit) = limit_bps {
                    let delay_ms = (payload.len() as u64 * 1000) / limit.max(1);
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
}
