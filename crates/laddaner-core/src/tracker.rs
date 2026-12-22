use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use rand::RngCore;
use tokio::net::{UdpSocket, lookup_host};
use tokio::time::timeout;
use url::Url;

use crate::bencode::{BValue, TorrentMeta, decode};
use crate::boundary::random_peer_id;

pub const DEFAULT_TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://explodie.org:6969/announce",
];

const UDP_MAGIC: u64 = 0x417_2710_1980;
const MAX_METAINFO_BYTES: usize = 4_000_000;
const MAX_TRACKER_BODY_BYTES: usize = 1_000_000;

fn shared_tracker_http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(4))
            .pool_max_idle_per_host(8)
            .user_agent("qBittorrent/5.0.3")
            .build()
            .expect("tracker HTTP client")
    })
}

fn port_one_trackers() -> &'static Mutex<HashSet<String>> {
    static SET: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

#[derive(Debug, Clone, Default)]
pub struct TrackerSwarmInfo {
    pub peers: Vec<SocketAddr>,
    pub seeders: u32,
    pub leechers: u32,
    pub responding_trackers: usize,
}

pub fn is_global_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, _, _] = v4.octets();
            !v4.is_private()
                && !v4.is_loopback()
                && !v4.is_link_local()
                && !v4.is_broadcast()
                && !v4.is_documentation()
                && !v4.is_unspecified()
                && !v4.is_multicast()
                && !(a == 100 && (64..=127).contains(&b))
                && a != 0
                && a < 240
        }
        IpAddr::V6(v6) => {
            !v6.is_loopback()
                && !v6.is_unspecified()
                && !v6.is_multicast()
                && !v6.is_unique_local()
                && !v6.is_unicast_link_local()
        }
    }
}

async fn resolve_target(host: &str, port: u16, public_only: bool) -> Result<SocketAddr> {
    let addrs = timeout(Duration::from_secs(3), lookup_host((host, port)))
        .await
        .context("DNS lookup timed out")??;
    let mut fallback_v6 = None;
    for addr in addrs {
        if public_only && !is_global_ip(addr.ip()) {
            continue;
        }
        if addr.is_ipv4() {
            return Ok(addr);
        }
        if fallback_v6.is_none() {
            fallback_v6 = Some(addr);
        }
    }
    fallback_v6.ok_or_else(|| anyhow!("no allowed address for {host}:{port}"))
}

pub fn tracker_urls_for(trackers: &[String]) -> Vec<String> {
    let mut urls: Vec<String> = trackers.to_vec();
    for &default_tr in DEFAULT_TRACKERS {
        if !urls.iter().any(|u| u == default_tr) {
            urls.push(default_tr.to_string());
        }
    }
    urls.truncate(12);
    urls
}

pub async fn announce_tracker(
    url: &str,
    info_hash: [u8; 20],
    left: u64,
    public_only: bool,
) -> Option<TrackerSwarmInfo> {
    timeout(
        Duration::from_secs(4),
        announce_single(url, info_hash, left, public_only),
    )
    .await
    .ok()
    .and_then(Result::ok)
}

pub async fn discover_peers(
    info_hash: [u8; 20],
    left: u64,
    trackers: &[String],
    public_only: bool,
) -> TrackerSwarmInfo {
    let urls = tracker_urls_for(trackers);

    let mut handles = Vec::with_capacity(urls.len());
    for url in urls {
        handles.push(tokio::spawn(async move {
            announce_tracker(&url, info_hash, left, public_only).await
        }));
    }

    let mut peer_set = HashSet::new();
    let mut peers = Vec::new();
    let mut seeders = 0u32;
    let mut leechers = 0u32;
    let mut responding = 0usize;

    for handle in handles {
        if let Ok(Some(res)) = handle.await {
            responding += 1;
            seeders = seeders.max(res.seeders);
            leechers = leechers.max(res.leechers);
            for addr in res.peers {
                if peer_set.insert(addr) {
                    peers.push(addr);
                }
            }
        }
    }

    TrackerSwarmInfo {
        peers,
        seeders,
        leechers,
        responding_trackers: responding,
    }
}

pub async fn scrape_seeders(info_hash: [u8; 20], trackers: &[String], public_only: bool) -> (u32, usize) {
    let mut urls: Vec<String> = trackers.to_vec();
    for &default_tr in DEFAULT_TRACKERS {
        if !urls.iter().any(|u| u == default_tr) {
            urls.push(default_tr.to_string());
        }
    }
    urls.truncate(8);

    let mut handles = Vec::with_capacity(urls.len());
    for url in urls {
        handles.push(tokio::spawn(async move {
            timeout(Duration::from_secs(3), scrape_single(&url, info_hash, public_only))
                .await
                .ok()
                .and_then(Result::ok)
        }));
    }

    let mut max_seeders = 0u32;
    let mut responding = 0usize;
    for handle in handles {
        if let Ok(Some(s)) = handle.await {
            responding += 1;
            max_seeders = max_seeders.max(s);
        }
    }
    (max_seeders, responding)
}

async fn scrape_single(url_str: &str, info_hash: [u8; 20], public_only: bool) -> Result<u32> {
    let parsed = Url::parse(url_str)?;
    if parsed.scheme() == "udp" {
        let host = parsed.host_str().ok_or_else(|| anyhow!("missing host"))?;
        let port = parsed.port().unwrap_or(80);
        let addr = resolve_target(host, port, public_only).await?;
        let sock = UdpSocket::bind("0.0.0.0:0").await?;
        sock.connect(addr).await?;

        let mut tid = [0u8; 4];
        rand::rng().fill_bytes(&mut tid);
        let mut req = Vec::with_capacity(16);
        req.extend_from_slice(&UDP_MAGIC.to_be_bytes());
        req.extend_from_slice(&0u32.to_be_bytes());
        req.extend_from_slice(&tid);
        sock.send(&req).await?;

        let mut buf = [0u8; 2048];
        let n = sock.recv(&mut buf).await?;
        if n < 16 || buf[0..4] != 0u32.to_be_bytes() || buf[4..8] != tid {
            bail!("invalid udp scrape connect reply");
        }
        let conn_id = &buf[8..16];

        rand::rng().fill_bytes(&mut tid);
        let mut sreq = Vec::with_capacity(36);
        sreq.extend_from_slice(conn_id);
        sreq.extend_from_slice(&2u32.to_be_bytes());
        sreq.extend_from_slice(&tid);
        sreq.extend_from_slice(&info_hash);
        sock.send(&sreq).await?;

        let n = sock.recv(&mut buf).await?;
        if n < 20 || buf[0..4] != 2u32.to_be_bytes() || buf[4..8] != tid {
            bail!("invalid udp scrape reply");
        }
        let seeders = u32::from_be_bytes(buf[8..12].try_into().unwrap());
        return Ok(seeders);
    }
    bail!("scrape unsupported for scheme")
}

async fn announce_single(
    url_str: &str,
    info_hash: [u8; 20],
    left: u64,
    public_only: bool,
) -> Result<TrackerSwarmInfo> {
    let parsed = Url::parse(url_str)?;
    match parsed.scheme() {
        "udp" => announce_udp(&parsed, info_hash, left, public_only).await,
        "http" | "https" => announce_http(&parsed, info_hash, left, public_only).await,
        _ => bail!("unsupported tracker scheme"),
    }
}

async fn announce_udp(
    parsed: &Url,
    info_hash: [u8; 20],
    left: u64,
    public_only: bool,
) -> Result<TrackerSwarmInfo> {
    let host = parsed.host_str().ok_or_else(|| anyhow!("missing host"))?;
    let port = parsed.port().unwrap_or(80);
    let addr = resolve_target(host, port, public_only).await?;
    let bind_addr = if addr.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" };
    let sock = UdpSocket::bind(bind_addr).await?;
    sock.connect(addr).await?;

    let cache_key = format!("udp://{host}:{port}");
    let prefer_port_one = port_one_trackers().lock().unwrap().contains(&cache_key);
    if prefer_port_one {
        return announce_udp_with_port(&sock, info_hash, left, public_only, 1).await;
    }

    let peers = announce_udp_with_port(&sock, info_hash, left, public_only, 0).await;
    match peers {
        Ok(info) if !info.peers.is_empty() => Ok(info),
        Ok(empty_info) => match announce_udp_with_port(&sock, info_hash, left, public_only, 1).await {
            Ok(info) if !info.peers.is_empty() => {
                port_one_trackers().lock().unwrap().insert(cache_key);
                Ok(info)
            }
            _ => Ok(empty_info),
        },
        Err(_) => {
            let info = announce_udp_with_port(&sock, info_hash, left, public_only, 1).await?;
            port_one_trackers().lock().unwrap().insert(cache_key);
            Ok(info)
        }
    }
}

async fn announce_udp_with_port(
    sock: &UdpSocket,
    info_hash: [u8; 20],
    left: u64,
    public_only: bool,
    announced_port: u16,
) -> Result<TrackerSwarmInfo> {
    let mut tid = [0u8; 4];
    rand::rng().fill_bytes(&mut tid);
    let mut connect_pkt = Vec::with_capacity(16);
    connect_pkt.extend_from_slice(&UDP_MAGIC.to_be_bytes());
    connect_pkt.extend_from_slice(&0u32.to_be_bytes());
    connect_pkt.extend_from_slice(&tid);
    sock.send(&connect_pkt).await?;

    let mut buf = [0u8; 65536];
    let n = sock.recv(&mut buf).await?;
    if n < 16 || buf[0..4] != 0u32.to_be_bytes() || buf[4..8] != tid {
        bail!("invalid udp announce connect reply");
    }
    let conn_id = &buf[8..16];

    rand::rng().fill_bytes(&mut tid);
    let mut key = [0u8; 4];
    rand::rng().fill_bytes(&mut key);
    let peer_id = random_peer_id();

    let mut ann = Vec::with_capacity(98);
    ann.extend_from_slice(conn_id);
    ann.extend_from_slice(&1u32.to_be_bytes());
    ann.extend_from_slice(&tid);
    ann.extend_from_slice(&info_hash);
    ann.extend_from_slice(&peer_id);
    ann.extend_from_slice(&0u64.to_be_bytes());
    ann.extend_from_slice(&left.to_be_bytes());
    ann.extend_from_slice(&0u64.to_be_bytes());
    ann.extend_from_slice(&0u32.to_be_bytes());
    ann.extend_from_slice(&0u32.to_be_bytes());
    ann.extend_from_slice(&key);
    ann.extend_from_slice(&200i32.to_be_bytes());
    ann.extend_from_slice(&announced_port.to_be_bytes());
    sock.send(&ann).await?;

    let n = sock.recv(&mut buf).await?;
    if n < 20 || buf[0..4] != 1u32.to_be_bytes() || buf[4..8] != tid {
        bail!("invalid udp announce response");
    }
    let leechers = u32::from_be_bytes(buf[12..16].try_into().unwrap());
    let seeders = u32::from_be_bytes(buf[16..20].try_into().unwrap());
    let peers = parse_compact_peers(&buf[20..n], public_only);

    Ok(TrackerSwarmInfo {
        peers,
        seeders,
        leechers,
        responding_trackers: 1,
    })
}

async fn announce_http(
    parsed: &Url,
    info_hash: [u8; 20],
    left: u64,
    public_only: bool,
) -> Result<TrackerSwarmInfo> {
    let host = parsed.host_str().ok_or_else(|| anyhow!("missing host"))?;
    let port = parsed
        .port_or_known_default()
        .ok_or_else(|| anyhow!("missing port"))?;
    let _ = resolve_target(host, port, public_only).await?;

    let cache_key = format!("{}://{host}:{port}", parsed.scheme());
    let prefer_port_one = public_only && port_one_trackers().lock().unwrap().contains(&cache_key);
    if prefer_port_one {
        return announce_http_with_port(parsed, info_hash, left, public_only, 1).await;
    }

    match announce_http_with_port(parsed, info_hash, left, public_only, 0).await {
        Ok(info) if !info.peers.is_empty() => Ok(info),
        Ok(empty_info) => match announce_http_with_port(parsed, info_hash, left, public_only, 1).await {
            Ok(info) if !info.peers.is_empty() => {
                if public_only {
                    port_one_trackers().lock().unwrap().insert(cache_key);
                }
                Ok(info)
            }
            _ => Ok(empty_info),
        },
        Err(_) => {
            let info = announce_http_with_port(parsed, info_hash, left, public_only, 1).await?;
            if public_only {
                port_one_trackers().lock().unwrap().insert(cache_key);
            }
            Ok(info)
        }
    }
}

async fn announce_http_with_port(
    parsed: &Url,
    info_hash: [u8; 20],
    left: u64,
    public_only: bool,
    announced_port: u16,
) -> Result<TrackerSwarmInfo> {
    let peer_id = random_peer_id();
    let sep = if parsed.query().is_some() { "&" } else { "?" };
    let full_url = format!(
        "{parsed}{sep}info_hash={}&peer_id={}&port={announced_port}&uploaded=0&downloaded=0&left={left}&compact=1&numwant=200",
        percent_encode_bytes(&info_hash),
        percent_encode_bytes(&peer_id),
    );

    let client = shared_tracker_http_client();
    let resp = client.get(&full_url).send().await?;
    if !resp.status().is_success() {
        bail!("tracker HTTP {}", resp.status());
    }
    let body = resp.bytes().await?;
    if body.len() > MAX_TRACKER_BODY_BYTES {
        bail!("oversized tracker response");
    }
    let decoded = decode(&body)?;
    if let Some(reason) = decoded.dict_get(b"failure reason").and_then(BValue::as_str_lossy) {
        bail!("tracker rejected request: {reason}");
    }
    let seeders = decoded
        .dict_get(b"complete")
        .and_then(BValue::as_int)
        .unwrap_or(0)
        .max(0) as u32;
    let leechers = decoded
        .dict_get(b"incomplete")
        .and_then(BValue::as_int)
        .unwrap_or(0)
        .max(0) as u32;

    let mut peers = Vec::new();
    if let Some(p) = decoded.dict_get(b"peers") {
        if let Some(bytes) = p.as_bytes() {
            peers = parse_compact_peers(bytes, public_only);
        } else if let Some(list) = p.as_list() {
            for item in list {
                if let (Some(ip_str), Some(port_i)) = (
                    item.dict_get(b"ip").and_then(BValue::as_str_lossy),
                    item.dict_get(b"port").and_then(BValue::as_int),
                ) && let (Ok(ip), Ok(port)) = (ip_str.parse::<IpAddr>(), u16::try_from(port_i))
                    && port > 0
                    && (!public_only || is_global_ip(ip))
                {
                    peers.push(SocketAddr::new(ip, port));
                }
            }
        }
    }

    if let Some(p6) = decoded.dict_get(b"peers6").and_then(BValue::as_bytes) {
        peers.extend(parse_compact_peers_v6(p6, public_only));
    }

    Ok(TrackerSwarmInfo {
        peers,
        seeders,
        leechers,
        responding_trackers: 1,
    })
}

fn parse_compact_peers(raw: &[u8], public_only: bool) -> Vec<SocketAddr> {
    let mut peers = Vec::new();
    for chunk in raw.as_chunks::<6>().0 {
        let ip = Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3]);
        let port = u16::from_be_bytes([chunk[4], chunk[5]]);
        if port > 0 && (!public_only || is_global_ip(IpAddr::V4(ip))) {
            peers.push(SocketAddr::new(IpAddr::V4(ip), port));
        }
    }
    peers
}

fn parse_compact_peers_v6(raw: &[u8], public_only: bool) -> Vec<SocketAddr> {
    let mut peers = Vec::new();
    for chunk in raw.as_chunks::<18>().0 {
        let octets: [u8; 16] = chunk[..16].try_into().unwrap();
        let ip = Ipv6Addr::from(octets);
        let port = u16::from_be_bytes([chunk[16], chunk[17]]);
        if port > 0 && (!public_only || is_global_ip(IpAddr::V6(ip))) {
            peers.push(SocketAddr::new(IpAddr::V6(ip), port));
        }
    }
    peers
}

fn percent_encode_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for &b in bytes {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub async fn fetch_torrent_over_http(
    url: &str,
    expected_info_hash: Option<[u8; 20]>,
    cookie: Option<&str>,
    proxy_url: Option<&str>,
    user_agent: Option<&str>,
) -> Result<TorrentMeta> {
    let ua = user_agent
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Mozilla/5.0 (X11; Linux x86_64; rv:132.0) Gecko/20100101 Firefox/132.0");
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent(ua);
    if let Some(proxy) = proxy_url.filter(|s| !s.trim().is_empty()) {
        builder = builder.proxy(reqwest::Proxy::all(proxy)?);
    }
    let client = builder.build()?;
    let mut req = client
        .get(url)
        .header("Accept", "application/x-bittorrent, application/octet-stream, */*");
    if let Some(c) = cookie.filter(|s| !s.trim().is_empty()) {
        req = req.header("Cookie", c);
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        bail!("HTTP {} fetching .torrent", resp.status());
    }
    let raw = resp.bytes().await?;
    if raw.len() > MAX_METAINFO_BYTES {
        bail!("torrent metainfo exceeds 4 MiB limit");
    }
    let meta = TorrentMeta::from_bytes(&raw)?;
    if let Some(expected) = expected_info_hash
        && meta.info_hash != expected
    {
        bail!("fetched .torrent infohash does not match magnet");
    }
    Ok(meta)
}

pub async fn resolve_magnet_via_http_cache(info_hash: [u8; 20]) -> Result<TorrentMeta> {
    let upper = hex::encode_upper(info_hash);
    let candidates = [
        format!("https://itorrents.org/torrent/{upper}.torrent"),
        format!("https://torrage.info/torrent.php?h={upper}"),
    ];
    let mut last_err = anyhow!("torrent metadata unavailable over HTTP cache");
    for url in candidates {
        match fetch_torrent_over_http(&url, Some(info_hash), None, None, None).await {
            Ok(meta) => return Ok(meta),
            Err(err) => last_err = err,
        }
    }
    Err(last_err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn http_announce_retries_with_port_one_when_tracker_rejects_port_zero() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let mut seen_ports = Vec::new();
            for _ in 0..2 {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                let body: Vec<u8> = if req.contains("port=0") {
                    seen_ports.push(0u16);
                    b"d14:failure reason12:Missing porte".to_vec()
                } else {
                    seen_ports.push(1u16);
                    let mut b = b"d8:completei5e10:incompletei2e5:peers6:".to_vec();
                    b.extend_from_slice(&[93, 184, 216, 34, 0x1A, 0xE1]);
                    b.push(b'e');
                    b
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                sock.write_all(resp.as_bytes()).await.unwrap();
                sock.write_all(&body).await.unwrap();
            }
            seen_ports
        });

        let url = Url::parse(&format!("http://{addr}/ann")).unwrap();
        let info = announce_http(&url, [0xAB; 20], 1024, false).await.unwrap();
        let seen = server.await.unwrap();

        assert_eq!(seen, vec![0, 1]);
        assert_eq!(info.seeders, 5);
        assert_eq!(info.peers.len(), 1);
        assert_eq!(info.peers[0], SocketAddr::from(([93, 184, 216, 34], 6881)));
    }
}
