use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

use crate::engine::{EngineInner, StreamReadOutcome, read_stream_chunk};

const STREAM_CHUNK_BYTES: usize = 256 * 1024;

pub struct StreamServer {
    pub port: u16,
}

impl StreamServer {
    pub(crate) async fn start(inner: Arc<EngineInner>) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let inner_c = Arc::clone(&inner);
                tokio::spawn(async move {
                    let _ = handle_connection(inner_c, stream).await;
                });
            }
        });
        Ok(Self { port })
    }

    pub fn url_for(&self, info_hash_hex: &str, file_index: usize, filename: &str) -> String {
        let leaf = filename.rsplit('/').next().unwrap_or(filename);
        let encoded = encode_path_segment(leaf);
        format!("http://127.0.0.1:{}/stream/{info_hash_hex}/{file_index}/{encoded}", self.port)
    }
}

pub fn build_m3u8_playlist(title: &str, stream_url: &str) -> String {
    let clean_title = title.replace(['\r', '\n'], " ");
    format!("#EXTM3U\n#EXTINF:-1,{clean_title}\n{stream_url}\n")
}

pub fn mime_type_for_path(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".mkv") {
        "video/x-matroska"
    } else if lower.ends_with(".mp4") || lower.ends_with(".m4v") {
        "video/mp4"
    } else if lower.ends_with(".webm") {
        "video/webm"
    } else if lower.ends_with(".mov") {
        "video/quicktime"
    } else if lower.ends_with(".avi") {
        "video/x-msvideo"
    } else if lower.ends_with(".ts") {
        "video/mp2t"
    } else if lower.ends_with(".flac") {
        "audio/flac"
    } else if lower.ends_with(".mp3") {
        "audio/mpeg"
    } else if lower.ends_with(".opus") {
        "audio/opus"
    } else if lower.ends_with(".m4a") {
        "audio/mp4"
    } else {
        "application/octet-stream"
    }
}

fn encode_path_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn parse_range_header(header: &str, total_len: u64) -> Option<(u64, u64)> {
    if total_len == 0 {
        return None;
    }
    let spec = header.trim().strip_prefix("bytes=")?;
    let first_range = spec.split(',').next()?.trim();
    let (start_s, end_s) = first_range.split_once('-')?;
    if start_s.is_empty() {
        let suffix: u64 = end_s.trim().parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total_len.saturating_sub(suffix);
        return Some((start, total_len - 1));
    }
    let start: u64 = start_s.trim().parse().ok()?;
    if start >= total_len {
        return None;
    }
    let end = if end_s.trim().is_empty() {
        total_len - 1
    } else {
        end_s.trim().parse::<u64>().ok()?.min(total_len - 1)
    };
    (start <= end).then_some((start, end))
}

async fn handle_connection(inner: Arc<EngineInner>, mut stream: TcpStream) -> Result<()> {
    let _ = stream.set_nodelay(true);
    let (read_half, mut writer) = stream.split();
    let mut reader = BufReader::new(read_half);

    let mut req_line = String::new();
    let n = timeout(Duration::from_secs(5), reader.read_line(&mut req_line)).await??;
    if n == 0 {
        return Ok(());
    }
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("");
    let path = raw_target.split('?').next().unwrap_or("");

    let mut range_header: Option<String> = None;
    loop {
        let mut line = String::new();
        let read = timeout(Duration::from_secs(5), reader.read_line(&mut line)).await??;
        if read == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("range")
        {
            range_header = Some(v.trim().to_string());
        }
    }

    if method != "GET" && method != "HEAD" {
        writer
            .write_all(b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    }

    let segments: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    if segments.len() < 3 || segments[0] != "stream" {
        writer
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    }
    let torrent_id = segments[1].to_string();
    let Ok(file_index) = segments[2].parse::<usize>() else {
        writer
            .write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    };

    let Some((file_len, display_path)) = inner.stream_file_info(&torrent_id, file_index) else {
        writer
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    };

    let mime = mime_type_for_path(&display_path);
    let (status_line, start, end, extra_headers) = if let Some(rh) = range_header {
        match parse_range_header(&rh, file_len) {
            Some((s, e)) => (
                "HTTP/1.1 206 Partial Content",
                s,
                e,
                format!("Content-Range: bytes {s}-{e}/{file_len}\r\n"),
            ),
            None => {
                let resp = format!(
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{file_len}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                writer.write_all(resp.as_bytes()).await?;
                return Ok(());
            }
        }
    } else if file_len == 0 {
        ("HTTP/1.1 200 OK", 0, 0, String::new())
    } else {
        ("HTTP/1.1 200 OK", 0, file_len - 1, String::new())
    };

    let content_len = if file_len == 0 { 0 } else { end - start + 1 };
    let header = format!(
        "{status_line}\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\n{extra_headers}Content-Length: {content_len}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    );
    writer.write_all(header.as_bytes()).await?;

    if method == "HEAD" || content_len == 0 {
        return Ok(());
    }

    let mut pos = start;
    let end_exclusive = end + 1;
    while pos < end_exclusive {
        let want = ((end_exclusive - pos) as usize).min(STREAM_CHUNK_BYTES);
        match read_stream_chunk(&inner, &torrent_id, file_index, pos, want).await {
            StreamReadOutcome::Data(chunk) => {
                if chunk.is_empty() {
                    break;
                }
                if writer.write_all(&chunk).await.is_err() {
                    break;
                }
                pos += chunk.len() as u64;
            }
            StreamReadOutcome::Gone => break,
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_open_bounded_and_suffix_http_ranges() {
        assert_eq!(parse_range_header("bytes=0-", 1000), Some((0, 999)));
        assert_eq!(parse_range_header("bytes=100-199", 1000), Some((100, 199)));
        assert_eq!(parse_range_header("bytes=900-5000", 1000), Some((900, 999)));
        assert_eq!(parse_range_header("bytes=-128", 1000), Some((872, 999)));
        assert_eq!(parse_range_header("bytes=1000-1200", 1000), None);
    }
}
