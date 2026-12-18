use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use anyhow::{Result, bail};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub const BT_PROTOCOL: &[u8; 20] = b"\x13BitTorrent protocol";
pub const MAX_BT_MESSAGE_LEN: u32 = 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutboundControl {
    KeepAlive,
    Choke,
    Interested,
    NotInterested,
    Request { index: u32, begin: u32, length: u32 },
    Cancel { index: u32, begin: u32, length: u32 },
}

impl OutboundControl {
    pub fn encode(self) -> Vec<u8> {
        match self {
            Self::KeepAlive => vec![0, 0, 0, 0],
            Self::Choke => vec![0, 0, 0, 1, 0],
            Self::Interested => vec![0, 0, 0, 1, 2],
            Self::NotInterested => vec![0, 0, 0, 1, 3],
            Self::Request {
                index,
                begin,
                length,
            } => {
                let mut out = Vec::with_capacity(17);
                out.extend_from_slice(&13u32.to_be_bytes());
                out.push(6);
                out.extend_from_slice(&index.to_be_bytes());
                out.extend_from_slice(&begin.to_be_bytes());
                out.extend_from_slice(&length.to_be_bytes());
                out
            }
            Self::Cancel {
                index,
                begin,
                length,
            } => {
                let mut out = Vec::with_capacity(17);
                out.extend_from_slice(&13u32.to_be_bytes());
                out.push(8);
                out.extend_from_slice(&index.to_be_bytes());
                out.extend_from_slice(&begin.to_be_bytes());
                out.extend_from_slice(&length.to_be_bytes());
                out
            }
        }
    }
}

pub fn random_peer_id() -> [u8; 20] {
    let mut id = [0u8; 20];
    id[..8].copy_from_slice(b"-qB5030-");
    rand::rng().fill_bytes(&mut id[8..]);
    id
}

pub fn build_outbound_handshake(info_hash: &[u8; 20], strip_reserved: bool, randomize_id: bool, fallback_peer_id: &[u8; 20]) -> [u8; 68] {
    let mut h = [0u8; 68];
    h[..20].copy_from_slice(BT_PROTOCOL);
    if !strip_reserved {
        h[25] = 0x10;
    }
    h[28..48].copy_from_slice(info_hash);
    let peer_id = if randomize_id {
        random_peer_id()
    } else {
        *fallback_peer_id
    };
    h[48..68].copy_from_slice(&peer_id);
    h
}

pub fn sanitize_outbound_handshake(
    raw: &[u8; 68],
    strip_reserved: bool,
    randomize_id: bool,
) -> Result<[u8; 68]> {
    if &raw[..20] != BT_PROTOCOL {
        bail!("opaque or non-BitTorrent outbound handshake rejected");
    }
    let mut sanitized = *raw;
    if strip_reserved {
        sanitized[20..28].fill(0);
    }
    if randomize_id {
        sanitized[48..68].copy_from_slice(&random_peer_id());
    }
    Ok(sanitized)
}

#[derive(Debug, Default)]
pub struct BoundaryCounters {
    pub download_only_active: AtomicBool,
    pub outbound_piece_payload_bytes: AtomicU64,
    pub outbound_extended_payload_bytes: AtomicU64,
    pub blocked_piece_messages: AtomicU64,
    pub blocked_piece_payload_bytes: AtomicU64,
    pub blocked_have_or_bitfield_messages: AtomicU64,
    pub blocked_unchoke_messages: AtomicU64,
    pub blocked_extended_or_unknown_messages: AtomicU64,
    pub opaque_connections_blocked: AtomicU64,
    pub control_bytes_forwarded: AtomicU64,
    pub download_piece_payload_bytes: AtomicU64,
    pub download_transport_bytes: AtomicU64,
    pub peer_handshakes: AtomicU64,
    pub idle_peers_rotated: AtomicU64,
    pub active_peer_connections: AtomicU64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BoundarySnapshot {
    pub download_only_active: bool,
    pub outbound_piece_payload_bytes: u64,
    pub outbound_extended_payload_bytes: u64,
    pub blocked_piece_messages: u64,
    pub blocked_piece_payload_bytes: u64,
    pub blocked_have_or_bitfield_messages: u64,
    pub blocked_unchoke_messages: u64,
    pub blocked_extended_or_unknown_messages: u64,
    pub opaque_connections_blocked: u64,
    pub control_bytes_forwarded: u64,
    pub download_piece_payload_bytes: u64,
    pub download_transport_bytes: u64,
    pub peer_handshakes: u64,
    pub idle_peers_rotated: u64,
    pub active_peer_connections: u64,
}

impl BoundaryCounters {
    pub fn new(download_only: bool) -> Arc<Self> {
        let counters = Self::default();
        counters
            .download_only_active
            .store(download_only, Ordering::Relaxed);
        Arc::new(counters)
    }

    pub fn set_download_only(&self, enabled: bool) {
        self.download_only_active.store(enabled, Ordering::Relaxed);
    }

    pub fn is_download_only(&self) -> bool {
        self.download_only_active.load(Ordering::Relaxed)
    }

    pub fn total_blocked(&self) -> u64 {
        self.blocked_piece_messages.load(Ordering::Relaxed)
            + self
                .blocked_have_or_bitfield_messages
                .load(Ordering::Relaxed)
            + self.blocked_unchoke_messages.load(Ordering::Relaxed)
            + self
                .blocked_extended_or_unknown_messages
                .load(Ordering::Relaxed)
            + self.opaque_connections_blocked.load(Ordering::Relaxed)
    }

    pub fn snapshot(&self) -> BoundarySnapshot {
        BoundarySnapshot {
            download_only_active: self.download_only_active.load(Ordering::Relaxed),
            outbound_piece_payload_bytes: self.outbound_piece_payload_bytes.load(Ordering::Relaxed),
            outbound_extended_payload_bytes: self
                .outbound_extended_payload_bytes
                .load(Ordering::Relaxed),
            blocked_piece_messages: self.blocked_piece_messages.load(Ordering::Relaxed),
            blocked_piece_payload_bytes: self.blocked_piece_payload_bytes.load(Ordering::Relaxed),
            blocked_have_or_bitfield_messages: self
                .blocked_have_or_bitfield_messages
                .load(Ordering::Relaxed),
            blocked_unchoke_messages: self.blocked_unchoke_messages.load(Ordering::Relaxed),
            blocked_extended_or_unknown_messages: self
                .blocked_extended_or_unknown_messages
                .load(Ordering::Relaxed),
            opaque_connections_blocked: self.opaque_connections_blocked.load(Ordering::Relaxed),
            control_bytes_forwarded: self.control_bytes_forwarded.load(Ordering::Relaxed),
            download_piece_payload_bytes: self.download_piece_payload_bytes.load(Ordering::Relaxed),
            download_transport_bytes: self.download_transport_bytes.load(Ordering::Relaxed),
            peer_handshakes: self.peer_handshakes.load(Ordering::Relaxed),
            idle_peers_rotated: self.idle_peers_rotated.load(Ordering::Relaxed),
            active_peer_connections: self.active_peer_connections.load(Ordering::Relaxed),
        }
    }
}

pub fn allowed_control_length(kind: u8) -> Option<usize> {
    match kind {
        0 | 2 | 3 => Some(1),
        6 | 8 => Some(13),
        _ => None,
    }
}

pub fn filter_outbound_message(
    payload: &[u8],
    download_only: bool,
    counters: &BoundaryCounters,
) -> Option<Vec<u8>> {
    let n = payload.len();
    if n > MAX_BT_MESSAGE_LEN as usize {
        counters
            .blocked_extended_or_unknown_messages
            .fetch_add(1, Ordering::Relaxed);
        return None;
    }

    if n == 0 {
        counters
            .control_bytes_forwarded
            .fetch_add(4, Ordering::Relaxed);
        return Some(vec![0, 0, 0, 0]);
    }

    let kind = payload[0];
    if download_only && allowed_control_length(kind) != Some(n) {
        match kind {
            7 => {
                counters
                    .blocked_piece_messages
                    .fetch_add(1, Ordering::Relaxed);
                counters
                    .blocked_piece_payload_bytes
                    .fetch_add(n.saturating_sub(9) as u64, Ordering::Relaxed);
            }
            4 | 5 | 14 => {
                counters
                    .blocked_have_or_bitfield_messages
                    .fetch_add(1, Ordering::Relaxed);
            }
            1 => {
                counters
                    .blocked_unchoke_messages
                    .fetch_add(1, Ordering::Relaxed);
            }
            _ => {
                counters
                    .blocked_extended_or_unknown_messages
                    .fetch_add(1, Ordering::Relaxed);
            }
        }
        return None;
    }

    if !download_only {
        if kind == 7 {
            counters
                .outbound_piece_payload_bytes
                .fetch_add(n.saturating_sub(9) as u64, Ordering::Relaxed);
        } else if kind == 20 {
            counters
                .outbound_extended_payload_bytes
                .fetch_add(n.saturating_sub(1) as u64, Ordering::Relaxed);
        }
    }

    let mut frame = Vec::with_capacity(4 + n);
    frame.extend_from_slice(&(n as u32).to_be_bytes());
    frame.extend_from_slice(payload);
    counters
        .control_bytes_forwarded
        .fetch_add((4 + n) as u64, Ordering::Relaxed);
    Some(frame)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfTestReport {
    pub passed: bool,
    pub downloaded_bytes: u64,
    pub observed_uploaded_piece_bytes: u64,
    pub observed_uploaded_extended_bytes: u64,
    pub blocked_piece_messages: u64,
    pub blocked_have_or_bitfield_messages: u64,
    pub blocked_unchoke_messages: u64,
    pub blocked_extended_or_unknown_messages: u64,
    pub opaque_connections_blocked: u64,
    pub verified_pieces: usize,
    pub duration_ms: u64,
}

pub async fn run_loopback_self_test() -> Result<SelfTestReport> {
    let started = std::time::Instant::now();
    let counters = BoundaryCounters::new(true);

    let fixture_bytes: Vec<u8> = (0..65_536u32).map(|i| ((i * 31 + 7) % 251) as u8).collect();
    let piece_len = 16_384usize;
    let piece_hashes: Vec<[u8; 20]> = fixture_bytes
        .chunks(piece_len)
        .map(|chunk| {
            let mut h = [0u8; 20];
            h.copy_from_slice(&Sha1::digest(chunk));
            h
        })
        .collect();
    let info_hash = [0xABu8; 20];

    let opaque_probe = [0xDEu8; 68];
    if sanitize_outbound_handshake(&opaque_probe, true, true).is_err() {
        counters
            .opaque_connections_blocked
            .fetch_add(1, Ordering::Relaxed);
    }

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let peer_addr = listener.local_addr()?;

    let seeder_payload = fixture_bytes.clone();
    let seeder = tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await?;
        let mut hs = [0u8; 68];
        sock.read_exact(&mut hs).await?;
        if &hs[..20] != BT_PROTOCOL || hs[20..28] != [0u8; 8] || &hs[28..48] != &info_hash {
            bail!("seeder received invalid or non-stripped handshake");
        }
        let mut reply = [0u8; 68];
        reply[..20].copy_from_slice(BT_PROTOCOL);
        reply[28..48].copy_from_slice(&info_hash);
        reply[48..68].copy_from_slice(b"-TESTSEED-0000000001");
        sock.write_all(&reply).await?;

        sock.write_all(&[0, 0, 0, 1, 1]).await?;

        let mut observed_piece_bytes = 0u64;
        let mut observed_extended_bytes = 0u64;
        let mut served_blocks = 0usize;

        while served_blocks < 4 {
            let mut len_buf = [0u8; 4];
            if sock.read_exact(&mut len_buf).await.is_err() {
                break;
            }
            let len = u32::from_be_bytes(len_buf) as usize;
            let mut msg = vec![0u8; len];
            if len > 0 {
                sock.read_exact(&mut msg).await?;
                match msg[0] {
                    7 => observed_piece_bytes += len.saturating_sub(9) as u64,
                    20 => observed_extended_bytes += len.saturating_sub(1) as u64,
                    6 if len == 13 => {
                        let index = u32::from_be_bytes(msg[1..5].try_into().unwrap()) as usize;
                        let begin = u32::from_be_bytes(msg[5..9].try_into().unwrap()) as usize;
                        let req_len = u32::from_be_bytes(msg[9..13].try_into().unwrap()) as usize;
                        let start = index * piece_len + begin;
                        let block = &seeder_payload[start..start + req_len];
                        let total_len = (9 + block.len()) as u32;
                        let mut resp = Vec::with_capacity(4 + total_len as usize);
                        resp.extend_from_slice(&total_len.to_be_bytes());
                        resp.push(7);
                        resp.extend_from_slice(&(index as u32).to_be_bytes());
                        resp.extend_from_slice(&(begin as u32).to_be_bytes());
                        resp.extend_from_slice(block);
                        sock.write_all(&resp).await?;
                        served_blocks += 1;
                    }
                    _ => {}
                }
            }
        }
        Ok::<(u64, u64), anyhow::Error>((observed_piece_bytes, observed_extended_bytes))
    });

    let mut client = TcpStream::connect(peer_addr).await?;
    let mut dirty_hs = [0u8; 68];
    dirty_hs[..20].copy_from_slice(BT_PROTOCOL);
    dirty_hs[20..28].fill(0xFF);
    dirty_hs[28..48].copy_from_slice(&info_hash);
    dirty_hs[48..68].copy_from_slice(b"-DIRTY-STATIC-PEERID");
    let clean_hs = sanitize_outbound_handshake(&dirty_hs, true, true)?;
    client.write_all(&clean_hs).await?;
    counters.peer_handshakes.fetch_add(1, Ordering::Relaxed);

    let mut remote_hs = [0u8; 68];
    client.read_exact(&mut remote_hs).await?;

    let forbidden_frames: Vec<Vec<u8>> = vec![
        {
            let mut f = vec![7, 0, 0, 0, 0, 0, 0, 0, 0];
            f.extend_from_slice(b"FORBIDDEN PIECE PAYLOAD");
            f
        },
        vec![20, 1, b'M', b'E', b'T', b'A'],
        vec![1],
        vec![4, 0, 0, 0, 1],
        vec![5, 0xFF, 0x80],
        vec![9, 0x1A, 0xE1],
        vec![14],
        vec![2, b'C', b'O', b'V', b'E', b'R', b'T'],
    ];

    for raw in forbidden_frames {
        if let Some(frame) = filter_outbound_message(&raw, true, &counters) {
            client.write_all(&frame).await?;
        }
    }

    if let Some(frame) = filter_outbound_message(&[2], true, &counters) {
        client.write_all(&frame).await?;
    }

    let mut unchoke_buf = [0u8; 5];
    client.read_exact(&mut unchoke_buf).await?;

    let mut downloaded = vec![0u8; fixture_bytes.len()];
    let mut verified_pieces = 0usize;

    for piece_idx in 0..4u32 {
        let mut req_payload = Vec::with_capacity(13);
        req_payload.push(6);
        req_payload.extend_from_slice(&piece_idx.to_be_bytes());
        req_payload.extend_from_slice(&0u32.to_be_bytes());
        req_payload.extend_from_slice(&(piece_len as u32).to_be_bytes());
        if let Some(frame) = filter_outbound_message(&req_payload, true, &counters) {
            client.write_all(&frame).await?;
        }

        let mut hdr = [0u8; 4];
        client.read_exact(&mut hdr).await?;
        let msg_len = u32::from_be_bytes(hdr) as usize;
        let mut body = vec![0u8; msg_len];
        client.read_exact(&mut body).await?;
        if body[0] == 7 && body.len() >= 9 {
            let idx = u32::from_be_bytes(body[1..5].try_into().unwrap()) as usize;
            let begin = u32::from_be_bytes(body[5..9].try_into().unwrap()) as usize;
            let data = &body[9..];
            downloaded[idx * piece_len + begin..idx * piece_len + begin + data.len()]
                .copy_from_slice(data);
            counters
                .download_piece_payload_bytes
                .fetch_add(data.len() as u64, Ordering::Relaxed);
            if Sha1::digest(data).as_slice() == piece_hashes[idx] {
                verified_pieces += 1;
            }
        }
    }

    drop(client);
    let (observed_piece_bytes, observed_extended_bytes) = seeder.await??;
    let snap = counters.snapshot();

    let passed = observed_piece_bytes == 0
        && observed_extended_bytes == 0
        && snap.outbound_piece_payload_bytes == 0
        && snap.outbound_extended_payload_bytes == 0
        && snap.blocked_piece_messages >= 1
        && snap.blocked_have_or_bitfield_messages >= 3
        && snap.blocked_unchoke_messages >= 1
        && snap.blocked_extended_or_unknown_messages >= 3
        && snap.opaque_connections_blocked >= 1
        && verified_pieces == 4
        && downloaded == fixture_bytes;

    Ok(SelfTestReport {
        passed,
        downloaded_bytes: downloaded.len() as u64,
        observed_uploaded_piece_bytes: observed_piece_bytes,
        observed_uploaded_extended_bytes: observed_extended_bytes,
        blocked_piece_messages: snap.blocked_piece_messages,
        blocked_have_or_bitfield_messages: snap.blocked_have_or_bitfield_messages,
        blocked_unchoke_messages: snap.blocked_unchoke_messages,
        blocked_extended_or_unknown_messages: snap.blocked_extended_or_unknown_messages,
        opaque_connections_blocked: snap.opaque_connections_blocked,
        verified_pieces,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_strips_reserved_bits_and_randomizes_peer_id() {
        let info_hash = [0x42u8; 20];
        let mut raw = [0u8; 68];
        raw[..20].copy_from_slice(BT_PROTOCOL);
        raw[20..28].fill(0xFF);
        raw[28..48].copy_from_slice(&info_hash);
        raw[48..68].copy_from_slice(b"-STATIC-PEER-ID-0001");

        let a = sanitize_outbound_handshake(&raw, true, true).unwrap();
        let b = sanitize_outbound_handshake(&raw, true, true).unwrap();
        assert_eq!(&a[20..28], &[0u8; 8]);
        assert_eq!(&a[28..48], &info_hash);
        assert_ne!(&a[48..68], b"-STATIC-PEER-ID-0001");
        assert_ne!(&a[48..68], &b[48..68]);
    }

    #[test]
    fn strict_filter_blocks_all_non_control_and_malformed_frames() {
        let counters = BoundaryCounters::new(true);
        assert!(filter_outbound_message(&[], true, &counters).is_some());
        assert!(filter_outbound_message(&[0], true, &counters).is_some());
        assert!(filter_outbound_message(&[2], true, &counters).is_some());
        assert!(filter_outbound_message(&[3], true, &counters).is_some());
        assert!(filter_outbound_message(&[6, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 64, 0], true, &counters).is_some());
        assert!(filter_outbound_message(&[8, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 64, 0], true, &counters).is_some());

        assert!(filter_outbound_message(&[1], true, &counters).is_none());
        assert!(filter_outbound_message(&[4, 0, 0, 0, 1], true, &counters).is_none());
        assert!(filter_outbound_message(&[5, 0xFF], true, &counters).is_none());
        assert!(filter_outbound_message(&[7, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3], true, &counters).is_none());
        assert!(filter_outbound_message(&[20, 0, 1, 2], true, &counters).is_none());
        assert!(filter_outbound_message(&[2, 99], true, &counters).is_none());
        assert!(filter_outbound_message(&[6, 1, 2], true, &counters).is_none());

        let snap = counters.snapshot();
        assert_eq!(snap.outbound_piece_payload_bytes, 0);
        assert_eq!(snap.blocked_piece_messages, 1);
        assert_eq!(snap.blocked_have_or_bitfield_messages, 2);
        assert_eq!(snap.blocked_unchoke_messages, 1);
        assert_eq!(snap.blocked_extended_or_unknown_messages, 3);
    }

    #[tokio::test]
    async fn loopback_zero_upload_self_test_passes() {
        let report = run_loopback_self_test().await.unwrap();
        assert!(report.passed, "self-test report failed: {report:?}");
        assert_eq!(report.observed_uploaded_piece_bytes, 0);
        assert_eq!(report.observed_uploaded_extended_bytes, 0);
        assert_eq!(report.verified_pieces, 4);
    }
}
