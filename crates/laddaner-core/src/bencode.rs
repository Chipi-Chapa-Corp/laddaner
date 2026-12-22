use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use thiserror::Error;
use url::Url;

use crate::release::is_junk_file;

const MAX_DEPTH: usize = 64;

#[derive(Debug, Error)]
pub enum BencodeError {
    #[error("unexpected end of bencode input")]
    UnexpectedEof,
    #[error("invalid bencode token at byte {0}")]
    InvalidToken(usize),
    #[error("invalid integer at byte {0}")]
    InvalidInteger(usize),
    #[error("bencode nesting exceeds maximum depth")]
    MaxDepthExceeded,
    #[error("trailing bytes after bencode root")]
    TrailingBytes,
    #[error("missing required metainfo field: {0}")]
    MissingField(&'static str),
    #[error("invalid metainfo field: {0}")]
    InvalidField(&'static str),
    #[error("invalid magnet link: {0}")]
    InvalidMagnet(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BValue {
    Int(i64),
    Bytes(Vec<u8>),
    List(Vec<BValue>),
    Dict(BTreeMap<Vec<u8>, BValue>),
}

impl BValue {
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Bytes(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_str_lossy(&self) -> Option<String> {
        self.as_bytes()
            .map(|b| String::from_utf8_lossy(b).into_owned())
    }

    pub fn as_list(&self) -> Option<&[BValue]> {
        match self {
            Self::List(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_dict(&self) -> Option<&BTreeMap<Vec<u8>, BValue>> {
        match self {
            Self::Dict(v) => Some(v),
            _ => None,
        }
    }

    pub fn dict_get(&self, key: &[u8]) -> Option<&BValue> {
        self.as_dict()?.get(key)
    }
}

pub fn encode(value: &BValue) -> Vec<u8> {
    let mut out = Vec::new();
    encode_into(value, &mut out);
    out
}

fn encode_into(value: &BValue, out: &mut Vec<u8>) {
    match value {
        BValue::Int(n) => {
            out.push(b'i');
            out.extend_from_slice(n.to_string().as_bytes());
            out.push(b'e');
        }
        BValue::Bytes(bytes) => {
            out.extend_from_slice(bytes.len().to_string().as_bytes());
            out.push(b':');
            out.extend_from_slice(bytes);
        }
        BValue::List(items) => {
            out.push(b'l');
            for item in items {
                encode_into(item, out);
            }
            out.push(b'e');
        }
        BValue::Dict(map) => {
            out.push(b'd');
            for (k, v) in map {
                out.extend_from_slice(k.len().to_string().as_bytes());
                out.push(b':');
                out.extend_from_slice(k);
                encode_into(v, out);
            }
            out.push(b'e');
        }
    }
}

pub fn decode(raw: &[u8]) -> Result<BValue, BencodeError> {
    let (value, next) = decode_at(raw, 0, 0)?;
    if next != raw.len() {
        return Err(BencodeError::TrailingBytes);
    }
    Ok(value)
}

fn decode_at(raw: &[u8], pos: usize, depth: usize) -> Result<(BValue, usize), BencodeError> {
    if depth > MAX_DEPTH {
        return Err(BencodeError::MaxDepthExceeded);
    }
    let byte = *raw.get(pos).ok_or(BencodeError::UnexpectedEof)?;
    match byte {
        b'i' => {
            let end = raw[pos + 1..]
                .iter()
                .position(|&b| b == b'e')
                .map(|rel| pos + 1 + rel)
                .ok_or(BencodeError::UnexpectedEof)?;
            let slice = std::str::from_utf8(&raw[pos + 1..end])
                .map_err(|_| BencodeError::InvalidInteger(pos))?;
            let n = slice
                .parse::<i64>()
                .map_err(|_| BencodeError::InvalidInteger(pos))?;
            Ok((BValue::Int(n), end + 1))
        }
        b'l' => {
            let mut items = Vec::new();
            let mut cursor = pos + 1;
            loop {
                let next_byte = *raw.get(cursor).ok_or(BencodeError::UnexpectedEof)?;
                if next_byte == b'e' {
                    return Ok((BValue::List(items), cursor + 1));
                }
                let (item, next_cursor) = decode_at(raw, cursor, depth + 1)?;
                items.push(item);
                cursor = next_cursor;
            }
        }
        b'd' => {
            let mut map = BTreeMap::new();
            let mut cursor = pos + 1;
            loop {
                let next_byte = *raw.get(cursor).ok_or(BencodeError::UnexpectedEof)?;
                if next_byte == b'e' {
                    return Ok((BValue::Dict(map), cursor + 1));
                }
                let (key_val, val_start) = decode_at(raw, cursor, depth + 1)?;
                let key = match key_val {
                    BValue::Bytes(b) => b,
                    _ => return Err(BencodeError::InvalidToken(cursor)),
                };
                let (val, next_cursor) = decode_at(raw, val_start, depth + 1)?;
                map.insert(key, val);
                cursor = next_cursor;
            }
        }
        b'0'..=b'9' => {
            let colon = raw[pos..]
                .iter()
                .position(|&b| b == b':')
                .map(|rel| pos + rel)
                .ok_or(BencodeError::UnexpectedEof)?;
            let len_str = std::str::from_utf8(&raw[pos..colon])
                .map_err(|_| BencodeError::InvalidInteger(pos))?;
            let len = len_str
                .parse::<usize>()
                .map_err(|_| BencodeError::InvalidInteger(pos))?;
            let start = colon + 1;
            let end = start
                .checked_add(len)
                .ok_or(BencodeError::InvalidInteger(pos))?;
            if end > raw.len() {
                return Err(BencodeError::UnexpectedEof);
            }
            Ok((BValue::Bytes(raw[start..end].to_vec()), end))
        }
        _ => Err(BencodeError::InvalidToken(pos)),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TorrentFile {
    pub index: usize,
    pub path: Vec<String>,
    pub display_path: String,
    pub length: u64,
    pub offset: u64,
    pub is_junk: bool,
    pub is_media: bool,
}

#[derive(Debug, Clone)]
pub struct TorrentMeta {
    pub info_hash: [u8; 20],
    pub info_hash_hex: String,
    pub name: String,
    pub piece_length: u64,
    pub piece_hashes: Vec<[u8; 20]>,
    pub total_length: u64,
    pub files: Vec<TorrentFile>,
    pub trackers: Vec<String>,
    pub web_seeds: Vec<String>,
    pub raw_torrent: Vec<u8>,
}

impl TorrentMeta {
    pub fn from_bytes(raw: &[u8]) -> Result<Self, BencodeError> {
        let root = decode(raw)?;
        let info = root
            .dict_get(b"info")
            .ok_or(BencodeError::MissingField("info"))?;
        let encoded_info = encode(info);
        let digest = Sha1::digest(&encoded_info);
        let mut info_hash = [0u8; 20];
        info_hash.copy_from_slice(&digest);
        let info_hash_hex = hex::encode(info_hash);

        let name = info
            .dict_get(b"name.utf-8")
            .or_else(|| info.dict_get(b"name"))
            .and_then(BValue::as_str_lossy)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| info_hash_hex.clone());

        let piece_length = info
            .dict_get(b"piece length")
            .and_then(BValue::as_int)
            .and_then(|v| u64::try_from(v).ok())
            .filter(|&v| v > 0)
            .ok_or(BencodeError::InvalidField("piece length"))?;

        let pieces_raw = info
            .dict_get(b"pieces")
            .and_then(BValue::as_bytes)
            .ok_or(BencodeError::MissingField("pieces"))?;
        if pieces_raw.is_empty() || pieces_raw.len() % 20 != 0 {
            return Err(BencodeError::InvalidField("pieces"));
        }
        let mut piece_hashes = Vec::with_capacity(pieces_raw.len() / 20);
        for chunk in pieces_raw.as_chunks::<20>().0 {
            piece_hashes.push(*chunk);
        }

        let mut files = Vec::new();
        let mut offset = 0u64;
        if let Some(file_list) = info.dict_get(b"files").and_then(BValue::as_list) {
            for (index, entry) in file_list.iter().enumerate() {
                let length = entry
                    .dict_get(b"length")
                    .and_then(BValue::as_int)
                    .and_then(|v| u64::try_from(v).ok())
                    .ok_or(BencodeError::InvalidField("files.length"))?;
                let path_items = entry
                    .dict_get(b"path.utf-8")
                    .or_else(|| entry.dict_get(b"path"))
                    .and_then(BValue::as_list)
                    .ok_or(BencodeError::InvalidField("files.path"))?;
                let mut path = Vec::with_capacity(path_items.len());
                for segment in path_items {
                    let s = segment
                        .as_str_lossy()
                        .ok_or(BencodeError::InvalidField("files.path segment"))?;
                    let clean = sanitize_path_segment(&s);
                    if !clean.is_empty() {
                        path.push(clean);
                    }
                }
                if path.is_empty() {
                    path.push(format!("file-{index}"));
                }
                let display_path = path.join("/");
                let is_junk = is_junk_file(&display_path);
                let is_media = is_media_file(&display_path);
                files.push(TorrentFile {
                    index,
                    path,
                    display_path,
                    length,
                    offset,
                    is_junk,
                    is_media,
                });
                offset = offset
                    .checked_add(length)
                    .ok_or(BencodeError::InvalidField("total length overflow"))?;
            }
        } else {
            let length = info
                .dict_get(b"length")
                .and_then(BValue::as_int)
                .and_then(|v| u64::try_from(v).ok())
                .ok_or(BencodeError::MissingField("length"))?;
            let clean = sanitize_path_segment(&name);
            let display_path = if clean.is_empty() {
                info_hash_hex.clone()
            } else {
                clean
            };
            let is_junk = is_junk_file(&display_path);
            let is_media = is_media_file(&display_path);
            files.push(TorrentFile {
                index: 0,
                path: vec![display_path.clone()],
                display_path,
                length,
                offset: 0,
                is_junk,
                is_media,
            });
            offset = length;
        }

        let mut trackers = Vec::new();
        if let Some(tiers) = root.dict_get(b"announce-list").and_then(BValue::as_list) {
            for tier in tiers {
                if let Some(urls) = tier.as_list() {
                    for u in urls {
                        if let Some(s) = u.as_str_lossy() {
                            push_unique_tracker(&mut trackers, s);
                        }
                    }
                }
            }
        }
        if let Some(single) = root.dict_get(b"announce").and_then(BValue::as_str_lossy) {
            push_unique_tracker(&mut trackers, single);
        }

        let mut web_seeds = Vec::new();
        if let Some(url_list) = root.dict_get(b"url-list") {
            if let Some(single) = url_list.as_str_lossy() {
                push_unique_web_seed(&mut web_seeds, single);
            } else if let Some(list) = url_list.as_list() {
                for item in list {
                    if let Some(s) = item.as_str_lossy() {
                        push_unique_web_seed(&mut web_seeds, s);
                    }
                }
            }
        }
        web_seeds.truncate(8);

        Ok(Self {
            info_hash,
            info_hash_hex,
            name,
            piece_length,
            piece_hashes,
            total_length: offset,
            files,
            trackers,
            web_seeds,
            raw_torrent: raw.to_vec(),
        })
    }

    pub fn piece_size(&self, piece_index: usize) -> u64 {
        let start = (piece_index as u64).saturating_mul(self.piece_length);
        if start >= self.total_length {
            return 0;
        }
        self.piece_length.min(self.total_length - start)
    }

    pub fn piece_count(&self) -> usize {
        self.piece_hashes.len()
    }

    pub fn pieces_for_files(&self, selected_indices: &[usize]) -> Vec<bool> {
        let mut needed = vec![false; self.piece_hashes.len()];
        if self.piece_hashes.is_empty() || self.piece_length == 0 {
            return needed;
        }
        for &idx in selected_indices {
            if let Some(file) = self.files.get(idx) {
                if file.length == 0 {
                    continue;
                }
                let first = (file.offset / self.piece_length) as usize;
                let last = ((file.offset + file.length - 1) / self.piece_length) as usize;
                for piece in first..=last.min(needed.len().saturating_sub(1)) {
                    needed[piece] = true;
                }
            }
        }
        needed
    }

    pub fn default_selected_files(&self) -> Vec<usize> {
        let non_junk: Vec<usize> = self
            .files
            .iter()
            .filter(|f| !f.is_junk)
            .map(|f| f.index)
            .collect();
        if non_junk.is_empty() {
            self.files.iter().map(|f| f.index).collect()
        } else {
            non_junk
        }
    }

    pub fn build_single_file_fixture(name: &str, payload: &[u8], piece_length: u64, tracker: &str) -> Self {
        let mut piece_hashes_bytes = Vec::new();
        for chunk in payload.chunks(piece_length as usize) {
            let digest = Sha1::digest(chunk);
            piece_hashes_bytes.extend_from_slice(&digest);
        }
        let mut info = BTreeMap::new();
        info.insert(b"length".to_vec(), BValue::Int(payload.len() as i64));
        info.insert(b"name".to_vec(), BValue::Bytes(name.as_bytes().to_vec()));
        info.insert(b"piece length".to_vec(), BValue::Int(piece_length as i64));
        info.insert(b"pieces".to_vec(), BValue::Bytes(piece_hashes_bytes));

        let mut root = BTreeMap::new();
        root.insert(
            b"announce".to_vec(),
            BValue::Bytes(tracker.as_bytes().to_vec()),
        );
        root.insert(b"info".to_vec(), BValue::Dict(info));
        let raw = encode(&BValue::Dict(root));
        Self::from_bytes(&raw).expect("fixture torrent must be valid")
    }

    pub fn build_multi_file_fixture(
        name: &str,
        files: &[(&[&str], &[u8])],
        piece_length: u64,
        tracker: &str,
    ) -> (Self, Vec<u8>) {
        let mut joined = Vec::new();
        let mut file_entries = Vec::new();
        for (path_parts, bytes) in files {
            joined.extend_from_slice(bytes);
            let mut fdict = BTreeMap::new();
            fdict.insert(b"length".to_vec(), BValue::Int(bytes.len() as i64));
            let plist = path_parts
                .iter()
                .map(|p| BValue::Bytes(p.as_bytes().to_vec()))
                .collect();
            fdict.insert(b"path".to_vec(), BValue::List(plist));
            file_entries.push(BValue::Dict(fdict));
        }

        let mut piece_hashes_bytes = Vec::new();
        for chunk in joined.chunks(piece_length as usize) {
            let digest = Sha1::digest(chunk);
            piece_hashes_bytes.extend_from_slice(&digest);
        }

        let mut info = BTreeMap::new();
        info.insert(b"files".to_vec(), BValue::List(file_entries));
        info.insert(b"name".to_vec(), BValue::Bytes(name.as_bytes().to_vec()));
        info.insert(b"piece length".to_vec(), BValue::Int(piece_length as i64));
        info.insert(b"pieces".to_vec(), BValue::Bytes(piece_hashes_bytes));

        let mut root = BTreeMap::new();
        root.insert(
            b"announce".to_vec(),
            BValue::Bytes(tracker.as_bytes().to_vec()),
        );
        root.insert(b"info".to_vec(), BValue::Dict(info));
        let raw = encode(&BValue::Dict(root));
        (
            Self::from_bytes(&raw).expect("fixture torrent must be valid"),
            joined,
        )
    }
}

#[derive(Debug, Clone)]
pub struct MagnetLink {
    pub info_hash: [u8; 20],
    pub info_hash_hex: String,
    pub display_name: Option<String>,
    pub trackers: Vec<String>,
}

impl MagnetLink {
    pub fn parse(input: &str) -> Result<Self, BencodeError> {
        let trimmed = input.trim();
        let url = Url::parse(trimmed).map_err(|e| BencodeError::InvalidMagnet(e.to_string()))?;
        if url.scheme() != "magnet" {
            return Err(BencodeError::InvalidMagnet(
                "expected magnet: scheme".to_string(),
            ));
        }

        let mut info_hash: Option<[u8; 20]> = None;
        let mut display_name: Option<String> = None;
        let mut trackers = Vec::new();

        for (k, v) in url.query_pairs() {
            match k.as_ref() {
                "xt" => {
                    if let Some(hash_str) = v.strip_prefix("urn:btih:") {
                        info_hash = parse_btih(hash_str);
                    }
                }
                "dn" if !v.trim().is_empty() => {
                    display_name = Some(v.into_owned());
                }
                "tr" => {
                    push_unique_tracker(&mut trackers, v.into_owned());
                }
                _ => {}
            }
        }

        let hash = info_hash.ok_or_else(|| {
            BencodeError::InvalidMagnet("missing valid urn:btih infohash".to_string())
        })?;
        Ok(Self {
            info_hash: hash,
            info_hash_hex: hex::encode(hash),
            display_name,
            trackers,
        })
    }
}

fn parse_btih(raw: &str) -> Option<[u8; 20]> {
    let trimmed = raw.trim();
    if trimmed.len() == 40 {
        let decoded = hex::decode(trimmed).ok()?;
        let mut out = [0u8; 20];
        out.copy_from_slice(&decoded);
        return Some(out);
    }
    if trimmed.len() == 32 {
        return decode_base32_20(trimmed);
    }
    None
}

fn decode_base32_20(s: &str) -> Option<[u8; 20]> {
    let mut out = [0u8; 20];
    let mut bit_buf: u32 = 0;
    let mut bit_count: u8 = 0;
    let mut idx = 0usize;
    for ch in s.bytes() {
        let val = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a',
            b'2'..=b'7' => ch - b'2' + 26,
            _ => return None,
        };
        bit_buf = (bit_buf << 5) | u32::from(val);
        bit_count += 5;
        if bit_count >= 8 {
            bit_count -= 8;
            if idx >= 20 {
                return None;
            }
            out[idx] = ((bit_buf >> bit_count) & 0xFF) as u8;
            idx += 1;
        }
    }
    (idx == 20).then_some(out)
}

fn sanitize_path_segment(segment: &str) -> String {
    segment
        .replace(['\\', '/', '\0'], "_")
        .trim_matches('.')
        .trim()
        .to_string()
}

fn push_unique_tracker(list: &mut Vec<String>, candidate: String) {
    let trimmed = candidate.trim();
    if (trimmed.starts_with("udp://")
        || trimmed.starts_with("http://")
        || trimmed.starts_with("https://"))
        && !list.iter().any(|existing| existing == trimmed)
    {
        list.push(trimmed.to_string());
    }
}

fn push_unique_web_seed(list: &mut Vec<String>, candidate: String) {
    let trimmed = candidate.trim();
    if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
        && !list.iter().any(|existing| existing == trimmed)
    {
        list.push(trimmed.to_string());
    }
}

pub fn is_video_file(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [".mkv", ".mp4", ".avi", ".mov", ".webm", ".m4v", ".ts"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

pub fn is_media_file(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [
        ".mkv", ".mp4", ".avi", ".mov", ".webm", ".m4v", ".ts", ".flac", ".mp3", ".opus", ".m4a",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bencode_roundtrip_and_trailing_rejection() {
        let mut dict = BTreeMap::new();
        dict.insert(b"alpha".to_vec(), BValue::Int(42));
        dict.insert(
            b"beta".to_vec(),
            BValue::List(vec![BValue::Bytes(b"hello".to_vec()), BValue::Int(-7)]),
        );
        let root = BValue::Dict(dict);
        let encoded = encode(&root);
        assert_eq!(decode(&encoded).unwrap(), root);

        let mut with_trailing = encoded.clone();
        with_trailing.push(b'x');
        assert!(matches!(
            decode(&with_trailing),
            Err(BencodeError::TrailingBytes)
        ));
    }

    #[test]
    fn magnet_parses_hex_and_base32() {
        let hex_magnet = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=Fedora+Workstation&tr=udp%3A%2F%2Ftracker.opentrackr.org%3A1337%2Fannounce";
        let parsed = MagnetLink::parse(hex_magnet).unwrap();
        assert_eq!(
            parsed.info_hash_hex,
            "0123456789abcdef0123456789abcdef01234567"
        );
        assert_eq!(parsed.display_name.as_deref(), Some("Fedora Workstation"));
        assert_eq!(parsed.trackers.len(), 1);

        let b32_magnet = "magnet:?xt=urn:btih:AERUKZ4357Q34AJFIVG4V4357Q34AJFI";
        let parsed_b32 = MagnetLink::parse(b32_magnet).unwrap();
        assert_eq!(parsed_b32.info_hash.len(), 20);
    }

    #[test]
    fn single_file_fixture_builds_and_verifies() {
        let payload = vec![0x5Au8; 65536];
        let meta = TorrentMeta::build_single_file_fixture(
            "Sample.Movie.2025.2160p.mkv",
            &payload,
            16384,
            "udp://tracker.opentrackr.org:1337/announce",
        );
        assert_eq!(meta.piece_count(), 4);
        assert_eq!(meta.total_length, 65536);
        assert_eq!(meta.piece_size(3), 16384);
        assert!(meta.files[0].is_media);
    }
}
