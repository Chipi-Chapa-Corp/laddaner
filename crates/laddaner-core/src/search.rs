use std::time::Duration;

use anyhow::{Result, bail};
use encoding_rs::WINDOWS_1251;
use quick_xml::Reader;
use quick_xml::events::Event;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::bencode::TorrentMeta;
use crate::config::{SourceConfig, SourceKind};
use crate::release::{ParsedRelease, parse_release};
use crate::tracker::fetch_torrent_over_http;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub id: String,
    pub source_id: String,
    pub source_name: String,
    pub source_kind: SourceKind,
    pub raw_title: String,
    pub parsed: ParsedRelease,
    pub size_bytes: u64,
    pub seeders: u32,
    pub leechers: u32,
    pub download_url: Option<String>,
    pub magnet_url: Option<String>,
    pub details_url: Option<String>,
    pub category_label: String,
}

#[derive(Debug, Clone)]
pub struct SourceSearchOutcome {
    pub source_id: String,
    pub source_name: String,
    pub results: Vec<SearchResult>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SearchResponse {
    pub results: Vec<SearchResult>,
    pub outcomes: Vec<SourceSearchOutcome>,
}

const DEFAULT_BROWSER_UA: &str =
    "Mozilla/5.0 (X11; Linux x86_64; rv:132.0) Gecko/20100101 Firefox/132.0";

const WEBKIT_SIGNIN_SCRIPT: &str = r#"
import json, sys, gi
gi.require_version("Gtk", "4.0")
gi.require_version("WebKit", "6.0")
from gi.repository import Gio, GLib, Gtk, WebKit

base_url = sys.argv[1].rstrip("/")
login_url = f"{base_url}/forum/login.php"
cookie_probe_url = f"{base_url}/forum/tracker.php"
result = {}

class SignInApp(Gtk.Application):
    def __init__(self):
        super().__init__(
            application_id="com.chipichapa.Laddaner",
            flags=Gio.ApplicationFlags.NON_UNIQUE,
        )
        self.done = False

    def do_activate(self):
        win = Gtk.ApplicationWindow(application=self)
        win.set_title("Sign in to RuTracker")
        win.set_default_size(640, 760)
        session = WebKit.NetworkSession.new_ephemeral()
        self.cm = session.get_cookie_manager()
        self.view = WebKit.WebView(network_session=session)
        self.view.load_uri(login_url)
        win.set_child(self.view)
        win.present()
        self.win = win
        GLib.timeout_add(500, self.poll_cookies)

    def poll_cookies(self):
        if self.done:
            return False
        self.cm.get_cookies(cookie_probe_url, None, self.on_cookies)
        return True

    def on_cookies(self, cm, res):
        if self.done:
            return
        try:
            cookies = cm.get_cookies_finish(res)
        except Exception:
            return
        pairs = [
            (c.get_name(), c.get_value())
            for c in cookies
            if c.get_value() and c.get_value() != "deleted"
        ]
        if any(k == "bb_session" for k, _ in pairs):
            self.done = True
            result["cookie"] = "; ".join(f"{k}={v}" for k, v in pairs)
            result["user_agent"] = self.view.get_settings().get_user_agent() or ""
            self.win.close()
            self.quit()

app = SignInApp()
app.run([])
if "cookie" in result:
    print(json.dumps(result))
"#;

const SOUP_FETCH_SCRIPT: &str = r#"
import json, sys, gi
gi.require_version("Soup", "3.0")
from gi.repository import Soup

url, cookie, ua = sys.argv[1], sys.argv[2], sys.argv[3]
session = Soup.Session()
session.set_timeout(12)
if ua:
    session.set_user_agent(ua)
msg = Soup.Message.new("GET", url)
hdrs = msg.get_request_headers()
if cookie:
    hdrs.append("Cookie", cookie)
hdrs.append("Accept", "text/html,application/x-bittorrent,*/*")
data = session.send_and_read(msg, None)
status = msg.get_status()
raw = data.get_data() if data else b""
print(json.dumps({"status": int(status), "body_hex": raw.hex()}))
"#;

async fn fetch_via_soup(
    url: &str,
    cookie: &str,
    user_agent: &str,
    proxy_url: &str,
) -> Result<(u16, Vec<u8>)> {
    let url = url.to_string();
    let cookie = cookie.to_string();
    let ua = if user_agent.trim().is_empty() {
        DEFAULT_BROWSER_UA.to_string()
    } else {
        user_agent.trim().to_string()
    };
    let proxy = proxy_url.trim().to_string();
    tokio::task::spawn_blocking(move || {
        let mut cmd = std::process::Command::new("python3");
        cmd.arg("-c")
            .arg(SOUP_FETCH_SCRIPT)
            .arg(&url)
            .arg(&cookie)
            .arg(&ua);
        if !proxy.is_empty() {
            cmd.env("http_proxy", &proxy).env("https_proxy", &proxy);
        }
        let out = cmd.output()?;
        if !out.status.success() {
            bail!("Soup fetch failed");
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        let line = stdout
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('{'))
            .ok_or_else(|| anyhow::anyhow!("Empty Soup response"))?;
        #[derive(Deserialize)]
        struct SoupResp {
            status: u16,
            body_hex: String,
        }
        let parsed: SoupResp = serde_json::from_str(line)?;
        let bytes = hex::decode(&parsed.body_hex)?;
        Ok((parsed.status, bytes))
    })
    .await?
}

async fn get_rutracker_bytes(
    client: &reqwest::Client,
    source: &SourceConfig,
    url: &str,
) -> Result<(u16, Vec<u8>)> {
    let mut req = client.get(url);
    if !source.cookie.trim().is_empty() {
        req = req.header("Cookie", source.cookie.trim());
    }
    let resp = req.send().await?;
    let status = resp.status().as_u16();
    let raw = resp.bytes().await?.to_vec();
    if status == 403 && !source.cookie.trim().is_empty()
        && let Ok((soup_status, soup_raw)) =
            fetch_via_soup(url, source.cookie.trim(), &source.user_agent, &source.proxy_url).await
    {
        return Ok((soup_status, soup_raw));
    }
    Ok((status, raw))
}

fn build_client(source: &SourceConfig, timeout_secs: u64) -> Result<reqwest::Client> {
    let ua = if source.user_agent.trim().is_empty() {
        DEFAULT_BROWSER_UA
    } else {
        source.user_agent.trim()
    };
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(ua);
    if !source.proxy_url.trim().is_empty() {
        builder = builder.proxy(reqwest::Proxy::all(source.proxy_url.trim())?);
    }
    Ok(builder.build()?)
}

fn form_encode_cp1251(text: &str) -> String {
    let (bytes, _, _) = WINDOWS_1251.encode(text);
    let mut out = String::with_capacity(bytes.len() * 3);
    for &b in bytes.as_ref() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'*') {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub async fn login_rutracker(
    source: &SourceConfig,
    username: &str,
    password: &str,
) -> Result<(String, String)> {
    let user = username.trim();
    if user.is_empty() || password.is_empty() {
        bail!("Enter username and password");
    }
    let ua = if source.user_agent.trim().is_empty() {
        DEFAULT_BROWSER_UA
    } else {
        source.user_agent.trim()
    };
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(ua);
    if !source.proxy_url.trim().is_empty() {
        builder = builder.proxy(reqwest::Proxy::all(source.proxy_url.trim())?);
    }
    let client = builder.build()?;
    let base = source.base_url.trim().trim_end_matches('/');
    let url = format!("{base}/forum/login.php");
    let body = format!(
        "login_username={}&login_password={}&login=%C2%F5%EE%E4",
        form_encode_cp1251(user),
        form_encode_cp1251(password),
    );
    let resp = client
        .post(&url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Referer", &url)
        .body(body)
        .send()
        .await?;

    let status = resp.status();
    let cf_challenge = resp
        .headers()
        .get("cf-mitigated")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("challenge"));
    if status.as_u16() == 403 && cf_challenge {
        bail!("Cloudflare check active — click Sign in with browser");
    }

    let mut cookies = Vec::new();
    for val in resp.headers().get_all(reqwest::header::SET_COOKIE) {
        if let Ok(s) = val.to_str()
            && let Some(pair) = s.split(';').next()
            && pair.contains('=')
        {
            cookies.push(pair.trim().to_string());
        }
    }
    let has_session = cookies
        .iter()
        .any(|c| c.starts_with("bb_session=") && !c.ends_with("=deleted") && !c.ends_with('='));
    if has_session {
        return Ok((cookies.join("; "), ua.to_string()));
    }

    let raw = resp.bytes().await.unwrap_or_default();
    let (html, _, _) = WINDOWS_1251.decode(&raw);
    if html.contains("cap_sid") || html.contains("captcha") {
        bail!("Captcha required — click Sign in with browser");
    }
    if status.as_u16() == 403 {
        bail!("HTTP 403 — click Sign in with browser");
    }
    bail!("Invalid username or password")
}

pub fn embedded_browser_available() -> bool {
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
    #[cfg(target_os = "linux")]
    {
        static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *AVAILABLE.get_or_init(|| {
            std::process::Command::new("python3")
                .args([
                    "-c",
                    "import gi; gi.require_version('Gtk','4.0'); gi.require_version('WebKit','6.0'); from gi.repository import Gtk, WebKit",
                ])
                .status()
                .is_ok_and(|s| s.success())
        })
    }
}

pub async fn sign_in_via_browser(source: &SourceConfig) -> Result<(String, String)> {
    let base = source.base_url.trim().trim_end_matches('/').to_string();
    let proxy = source.proxy_url.trim().to_string();
    tokio::task::spawn_blocking(move || {
        let mut cmd = std::process::Command::new("python3");
        cmd.arg("-c").arg(WEBKIT_SIGNIN_SCRIPT).arg(&base);
        if !proxy.is_empty() {
            cmd.env("http_proxy", &proxy).env("https_proxy", &proxy);
        }
        let output = cmd.output()?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            let reason = err
                .lines()
                .rev()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("WebKit sign-in closed unexpectedly");
            bail!("Browser sign-in failed: {reason}");
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let line = stdout
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('{'))
            .ok_or_else(|| anyhow::anyhow!("Sign-in cancelled"))?;
        #[derive(Deserialize)]
        struct BrowserResult {
            cookie: String,
            user_agent: String,
        }
        let parsed: BrowserResult = serde_json::from_str(line)?;
        if parsed.cookie.trim().is_empty() {
            bail!("No session cookie captured");
        }
        Ok((parsed.cookie, parsed.user_agent))
    })
    .await?
}

fn host_label(url_str: &str) -> String {
    Url::parse(url_str)
        .ok()
        .and_then(|u| {
            let host = u.host_str()?.to_string();
            Some(match u.port() {
                Some(p) => format!("{host}:{p}"),
                None => host,
            })
        })
        .unwrap_or_else(|| url_str.to_string())
}

fn humanize_reqwest_error(err: &reqwest::Error, base_url: &str) -> String {
    let host = err
        .url()
        .and_then(|u| {
            let h = u.host_str()?;
            Some(match u.port() {
                Some(p) => format!("{h}:{p}"),
                None => h.to_string(),
            })
        })
        .unwrap_or_else(|| host_label(base_url));
    if err.is_timeout() {
        format!("Timed out connecting to {host}")
    } else if err.is_connect() {
        format!("Cannot connect to {host}")
    } else if let Some(status) = err.status() {
        format!("HTTP {} from {host}", status.as_u16())
    } else if err.is_decode() || err.is_body() {
        format!("Invalid response from {host}")
    } else {
        format!("Network error for {host}")
    }
}

pub async fn search_all_sources(sources: &[SourceConfig], query: &str) -> SearchResponse {
    let enabled: Vec<SourceConfig> = sources.iter().filter(|s| s.enabled).cloned().collect();
    let query_owned = query.trim().to_string();

    let mut handles = Vec::with_capacity(enabled.len());
    for source in enabled {
        let q = query_owned.clone();
        handles.push(tokio::spawn(async move {
            match search_source(&source, &q).await {
                Ok(results) => SourceSearchOutcome {
                    source_id: source.id,
                    source_name: source.name,
                    results,
                    error: None,
                },
                Err(err) => {
                    tracing::error!(source = %source.id, query = %q, error = %format!("{err:#}"), "source search failed");
                    SourceSearchOutcome {
                        source_id: source.id,
                        source_name: source.name,
                        results: Vec::new(),
                        error: Some(err.to_string()),
                    }
                }
            }
        }));
    }

    let mut all_results = Vec::new();
    let mut outcomes = Vec::new();
    for handle in handles {
        if let Ok(outcome) = handle.await {
            all_results.extend(outcome.results.clone());
            outcomes.push(outcome);
        }
    }

    all_results.sort_by(|a, b| b.seeders.cmp(&a.seeders).then(b.size_bytes.cmp(&a.size_bytes)));

    SearchResponse {
        results: all_results,
        outcomes,
    }
}

pub async fn test_source_connection(source: &SourceConfig) -> Result<String> {
    let client = build_client(source, 8)?;
    let base = source.base_url.trim().trim_end_matches('/');
    match source.kind {
        SourceKind::RuTracker => {
            let url = format!("{base}/forum/tracker.php?nm=ubuntu");
            let (status, raw) = get_rutracker_bytes(&client, source, &url).await?;
            let (html, _, _) = WINDOWS_1251.decode(&raw);
            if status == 403 {
                bail!("Session expired or Cloudflare check — Sign in with browser");
            }
            if !(200..300).contains(&status) {
                bail!("HTTP {status}");
            }
            if html.contains("login.php") && !html.contains("tor-tbl") {
                bail!("Needs RuTracker sign-in");
            }
            Ok("Connected · RuTracker ready".to_string())
        }
        SourceKind::NnmClub => {
            let url = format!("{base}/forum/tracker.php?nm=ubuntu");
            let mut req = client.get(&url);
            if !source.cookie.trim().is_empty() {
                req = req.header("Cookie", source.cookie.trim());
            }
            let resp = req.send().await.map_err(|err| {
                tracing::error!(source = %source.id, url = %url, error = %format!("{err:#}"), "NNM-Club connection test failed");
                anyhow::anyhow!(humanize_reqwest_error(&err, base))
            })?;
            let status = resp.status();
            let raw = resp.bytes().await.map_err(|err| {
                tracing::error!(source = %source.id, error = %format!("{err:#}"), "NNM-Club body read failed");
                anyhow::anyhow!(humanize_reqwest_error(&err, base))
            })?;
            let (html, _, _) = WINDOWS_1251.decode(&raw);
            if !status.is_success() {
                bail!("HTTP {}", status.as_u16());
            }
            if !html.contains("forumline") && html.contains("login.php") {
                bail!("Reachable, but requires sign-in");
            }
            Ok("Connected · NNM-Club ready".to_string())
        }
        SourceKind::Torznab => {
            let mut url = Url::parse(base).map_err(|_| anyhow::anyhow!("Invalid Torznab URL"))?;
            url.query_pairs_mut()
                .append_pair("t", "caps")
                .append_pair("apikey", source.api_key.trim());
            let resp = client.get(url).send().await.map_err(|err| {
                tracing::error!(source = %source.id, base_url = %base, error = %format!("{err:#}"), "Torznab connection test failed");
                anyhow::anyhow!(humanize_reqwest_error(&err, base))
            })?;
            if !resp.status().is_success() {
                bail!("HTTP {}", resp.status().as_u16());
            }
            let body = resp.text().await.map_err(|err| {
                tracing::error!(source = %source.id, error = %format!("{err:#}"), "Torznab body read failed");
                anyhow::anyhow!(humanize_reqwest_error(&err, base))
            })?;
            if body.contains("<caps") || body.contains("<searching") {
                Ok("Connected · Torznab indexer ready".to_string())
            } else {
                bail!("Unexpected response — check URL & API key")
            }
        }
    }
}

pub async fn fetch_search_result_meta(
    source: Option<&SourceConfig>,
    result: &SearchResult,
) -> Result<TorrentMeta> {
    if let Some(url) = result.download_url.as_deref() {
        let cookie = source.map(|s| s.cookie.as_str());
        let proxy = source.map(|s| s.proxy_url.as_str());
        let ua = source.map(|s| s.user_agent.as_str());
        match fetch_torrent_over_http(url, None, cookie, proxy, ua).await {
            Ok(meta) => return Ok(meta),
            Err(err) => {
                if let Some(src) = source
                    && src.kind == SourceKind::RuTracker
                    && !src.cookie.trim().is_empty()
                    && let Ok((status, raw)) =
                        fetch_via_soup(url, src.cookie.trim(), &src.user_agent, &src.proxy_url)
                            .await
                    && (200..300).contains(&status)
                {
                    return Ok(TorrentMeta::from_bytes(&raw)?);
                }
                return Err(err);
            }
        }
    }
    if let Some(magnet) = result.magnet_url.as_deref() {
        let parsed = crate::bencode::MagnetLink::parse(magnet)?;
        return crate::tracker::resolve_magnet_via_http_cache(parsed.info_hash).await;
    }
    bail!("result has no downloadable .torrent or magnet")
}

async fn search_source(source: &SourceConfig, query: &str) -> Result<Vec<SearchResult>> {
    let client = build_client(source, 12)?;
    match source.kind {
        SourceKind::RuTracker => search_rutracker(&client, source, query).await,
        SourceKind::NnmClub => search_nnmclub(&client, source, query).await,
        SourceKind::Torznab => search_torznab(&client, source, query).await,
    }
}

async fn search_rutracker(
    client: &reqwest::Client,
    source: &SourceConfig,
    query: &str,
) -> Result<Vec<SearchResult>> {
    let base = source.base_url.trim().trim_end_matches('/');
    let mut url = Url::parse(&format!("{base}/forum/tracker.php"))?;
    url.query_pairs_mut().append_pair("nm", query);
    let (status, raw) = get_rutracker_bytes(client, source, url.as_str()).await?;
    if status == 403 {
        bail!("RuTracker needs browser sign-in");
    }
    if !(200..300).contains(&status) {
        bail!("RuTracker HTTP {status}");
    }
    let (decoded, _, _) = WINDOWS_1251.decode(&raw);
    if decoded.contains("login.php") && !decoded.contains("tor-tbl") {
        bail!("RuTracker needs sign-in");
    }
    Ok(parse_rutracker_html(&decoded, source))
}

async fn search_nnmclub(
    client: &reqwest::Client,
    source: &SourceConfig,
    query: &str,
) -> Result<Vec<SearchResult>> {
    let base = source.base_url.trim().trim_end_matches('/');
    let mut url = Url::parse(&format!("{base}/forum/tracker.php"))?;
    url.query_pairs_mut().append_pair("nm", query);
    let mut req = client.get(url);
    if !source.cookie.trim().is_empty() {
        req = req.header("Cookie", source.cookie.trim());
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        bail!("NNM-Club HTTP {}", resp.status());
    }
    let raw = resp.bytes().await?;
    let (decoded, _, _) = WINDOWS_1251.decode(&raw);
    Ok(parse_nnmclub_html(&decoded, source))
}

async fn search_torznab(
    client: &reqwest::Client,
    source: &SourceConfig,
    query: &str,
) -> Result<Vec<SearchResult>> {
    let mut url = Url::parse(source.base_url.trim())?;
    url.query_pairs_mut()
        .append_pair("t", "search")
        .append_pair("q", query);
    if !source.api_key.trim().is_empty() {
        url.query_pairs_mut()
            .append_pair("apikey", source.api_key.trim());
    }
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        bail!("Torznab HTTP {}", resp.status());
    }
    let xml = resp.text().await?;
    Ok(parse_torznab_xml(&xml, source))
}

pub fn parse_rutracker_html(html: &str, source: &SourceConfig) -> Vec<SearchResult> {
    let doc = Html::parse_document(html);
    let row_sel = Selector::parse("tr.tCenter.hl-tr").unwrap();
    let title_sel = Selector::parse("a.tLink").unwrap();
    let dl_sel = Selector::parse("a.tr-dl").unwrap();
    let seed_sel = Selector::parse("b.seedmed, td.seedmed").unwrap();
    let leech_sel = Selector::parse("td.leechmed").unwrap();
    let forum_sel = Selector::parse("a.gen.f").unwrap();

    let base = source.base_url.trim().trim_end_matches('/');
    let mut out = Vec::new();

    for (idx, row) in doc.select(&row_sel).enumerate().take(60) {
        let Some(title_el) = row.select(&title_sel).next() else {
            continue;
        };
        let raw_title = collect_text(&title_el);
        if raw_title.is_empty() {
            continue;
        }
        let topic_href = title_el.value().attr("href").unwrap_or_default();
        let details_url = absolutize_forum_url(base, topic_href);
        let dl_el = row.select(&dl_sel).next();
        let download_url = dl_el
            .and_then(|el| el.value().attr("href"))
            .and_then(|href| absolutize_forum_url(base, href))
            .or_else(|| {
                topic_href
                    .split("t=")
                    .nth(1)
                    .map(|tid| format!("{base}/forum/dl.php?t={tid}"))
            });

        let size_bytes = row
            .select(&Selector::parse("td.tor-size").unwrap())
            .next()
            .and_then(|td| td.value().attr("data-ts_text"))
            .and_then(|s| s.parse::<u64>().ok())
            .or_else(|| dl_el.map(|el| parse_human_size(&collect_text(&el))))
            .unwrap_or(0);

        let seeders = row
            .select(&seed_sel)
            .next()
            .and_then(|el| collect_text(&el).parse::<u32>().ok())
            .unwrap_or(0);
        let leechers = row
            .select(&leech_sel)
            .next()
            .and_then(|el| collect_text(&el).parse::<u32>().ok())
            .unwrap_or(0);
        let category_label = row
            .select(&forum_sel)
            .next()
            .map(|el| collect_text(&el))
            .unwrap_or_else(|| "RuTracker".to_string());

        let parsed = parse_release(&raw_title);
        out.push(SearchResult {
            id: format!("rt-{idx}-{raw_title}"),
            source_id: source.id.clone(),
            source_name: source.name.clone(),
            source_kind: source.kind,
            raw_title,
            parsed,
            size_bytes,
            seeders,
            leechers,
            download_url,
            magnet_url: None,
            details_url,
            category_label,
        });
    }
    out
}

pub fn parse_nnmclub_html(html: &str, source: &SourceConfig) -> Vec<SearchResult> {
    let doc = Html::parse_document(html);
    let row_sel = Selector::parse("table.forumline.tablesorter tbody tr").unwrap();
    let title_sel = Selector::parse("a.genmed, a.topictitle").unwrap();
    let dl_sel = Selector::parse("a[href*='download.php']").unwrap();
    let seed_sel = Selector::parse("td.seedmed b, b.seedmed").unwrap();
    let leech_sel = Selector::parse("td.leechmed b, b.leechmed").unwrap();
    let td_sel = Selector::parse("td").unwrap();

    let base = source.base_url.trim().trim_end_matches('/');
    let mut out = Vec::new();

    for (idx, row) in doc.select(&row_sel).enumerate().take(60) {
        let Some(title_el) = row.select(&title_sel).next() else {
            continue;
        };
        let raw_title = collect_text(&title_el);
        if raw_title.is_empty() {
            continue;
        }
        let details_url = title_el
            .value()
            .attr("href")
            .and_then(|href| absolutize_forum_url(base, href));
        let download_url = row
            .select(&dl_sel)
            .next()
            .and_then(|el| el.value().attr("href"))
            .and_then(|href| absolutize_forum_url(base, href));

        let tds: Vec<_> = row.select(&td_sel).collect();
        let size_bytes = tds
            .get(5)
            .map(|td| parse_human_size(&collect_text(td)))
            .unwrap_or(0);
        let seeders = row
            .select(&seed_sel)
            .next()
            .and_then(|el| collect_text(&el).parse::<u32>().ok())
            .unwrap_or(0);
        let leechers = row
            .select(&leech_sel)
            .next()
            .and_then(|el| collect_text(&el).parse::<u32>().ok())
            .unwrap_or(0);
        let category_label = tds
            .get(1)
            .map(|td| collect_text(td))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "NNM-Club".to_string());

        let parsed = parse_release(&raw_title);
        out.push(SearchResult {
            id: format!("nnm-{idx}-{raw_title}"),
            source_id: source.id.clone(),
            source_name: source.name.clone(),
            source_kind: source.kind,
            raw_title,
            parsed,
            size_bytes,
            seeders,
            leechers,
            download_url,
            magnet_url: None,
            details_url,
            category_label,
        });
    }
    out
}

pub fn parse_torznab_xml(xml: &str, source: &SourceConfig) -> Vec<SearchResult> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut out = Vec::new();
    let mut in_item = false;
    let mut current_tag = String::new();
    let mut title = String::new();
    let mut link = String::new();
    let mut magnet = String::new();
    let mut comments = String::new();
    let mut size_bytes = 0u64;
    let mut seeders = 0u32;
    let mut peers = 0u32;
    let mut category = String::new();
    let mut idx = 0usize;

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "item" {
                    in_item = true;
                    title.clear();
                    link.clear();
                    magnet.clear();
                    comments.clear();
                    size_bytes = 0;
                    seeders = 0;
                    peers = 0;
                    category.clear();
                } else if in_item {
                    current_tag = name;
                    if current_tag.ends_with("attr") {
                        apply_torznab_attr(&e, &mut seeders, &mut peers, &mut size_bytes, &mut magnet);
                    } else if current_tag == "enclosure" {
                        apply_enclosure_attr(&e, &mut link, &mut size_bytes);
                    }
                }
            }
            Ok(Event::Empty(e)) if in_item => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name.ends_with("attr") {
                    apply_torznab_attr(&e, &mut seeders, &mut peers, &mut size_bytes, &mut magnet);
                } else if name == "enclosure" {
                    apply_enclosure_attr(&e, &mut link, &mut size_bytes);
                }
            }
            Ok(Event::Text(e)) if in_item => {
                let text = e.unescape().map(|s| s.into_owned()).unwrap_or_default();
                match current_tag.as_str() {
                    "title" => title = text,
                    "link" => {
                        if text.starts_with("magnet:") {
                            magnet = text;
                        } else if link.is_empty() {
                            link = text;
                        }
                    }
                    "comments" => comments = text,
                    "size" => {
                        if let Ok(v) = text.parse::<u64>() {
                            size_bytes = v;
                        }
                    }
                    "category" if category.is_empty() => category = text,
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "item" && in_item {
                    in_item = false;
                    if !title.is_empty() {
                        let parsed = parse_release(&title);
                        let leechers = peers.saturating_sub(seeders);
                        out.push(SearchResult {
                            id: format!("tz-{idx}-{title}"),
                            source_id: source.id.clone(),
                            source_name: source.name.clone(),
                            source_kind: source.kind,
                            raw_title: title.clone(),
                            parsed,
                            size_bytes,
                            seeders,
                            leechers,
                            download_url: (!link.is_empty()).then(|| link.clone()),
                            magnet_url: (!magnet.is_empty()).then(|| magnet.clone()),
                            details_url: (!comments.is_empty()).then(|| comments.clone()),
                            category_label: if category.is_empty() {
                                source.name.clone()
                            } else {
                                category.clone()
                            },
                        });
                        idx += 1;
                    }
                }
                current_tag.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

fn apply_torznab_attr(
    e: &quick_xml::events::BytesStart<'_>,
    seeders: &mut u32,
    peers: &mut u32,
    size_bytes: &mut u64,
    magnet: &mut String,
) {
    let mut name = String::new();
    let mut value = String::new();
    for attr in e.attributes().flatten() {
        let k = String::from_utf8_lossy(attr.key.as_ref());
        let v = String::from_utf8_lossy(&attr.value);
        if k == "name" {
            name = v.into_owned();
        } else if k == "value" {
            value = v.into_owned();
        }
    }
    match name.as_str() {
        "seeders" => {
            if let Ok(v) = value.parse::<u32>() {
                *seeders = v;
            }
        }
        "peers" => {
            if let Ok(v) = value.parse::<u32>() {
                *peers = v;
            }
        }
        "size" => {
            if let Ok(v) = value.parse::<u64>() {
                *size_bytes = v;
            }
        }
        "magneturl" if !value.is_empty() => *magnet = value,
        _ => {}
    }
}

fn apply_enclosure_attr(
    e: &quick_xml::events::BytesStart<'_>,
    link: &mut String,
    size_bytes: &mut u64,
) {
    for attr in e.attributes().flatten() {
        let k = String::from_utf8_lossy(attr.key.as_ref());
        let v = String::from_utf8_lossy(&attr.value);
        if k == "url" && link.is_empty() {
            *link = v.into_owned();
        } else if k == "length"
            && *size_bytes == 0
            && let Ok(n) = v.parse::<u64>()
        {
            *size_bytes = n;
        }
    }
}

fn collect_text(el: &scraper::ElementRef<'_>) -> String {
    el.text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn absolutize_forum_url(base: &str, href: &str) -> Option<String> {
    let trimmed = href.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Some(trimmed.to_string());
    }
    if trimmed.starts_with('/') {
        return Some(format!("{base}{trimmed}"));
    }
    Some(format!("{base}/forum/{trimmed}"))
}

pub fn parse_human_size(text: &str) -> u64 {
    let cleaned = text.replace('\u{a0}', " ").replace(',', ".");
    let mut number: Option<f64> = None;
    let mut unit = String::new();
    for part in cleaned.split_whitespace() {
        if number.is_none() {
            if let Ok(v) = part.parse::<f64>() {
                number = Some(v);
            }
        } else {
            unit = part.to_ascii_lowercase();
            break;
        }
    }
    let Some(val) = number else {
        return 0;
    };
    let mult: f64 = match unit.as_str() {
        "tb" | "tib" | "тб" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        "gb" | "gib" | "гб" => 1024.0 * 1024.0 * 1024.0,
        "mb" | "mib" | "мб" => 1024.0 * 1024.0,
        "kb" | "kib" | "кб" => 1024.0,
        _ => 1.0,
    };
    (val * mult) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rutracker_and_torznab_results() {
        let rt_source = SourceConfig::default_sources()[0].clone();
        let html = r#"
            <table id="tor-tbl">
              <tr class="tCenter hl-tr">
                <td><a class="gen f">UHD Video</a></td>
                <td><a class="tLink" href="viewtopic.php?t=654321">Interstellar.2014.2160p.UHD.BluRay.HDR10.mkv</a></td>
                <td class="tor-size" data-ts_text="52428800000"><a class="tr-dl" href="dl.php?t=654321">48.83 GB</a></td>
                <td><b class="seedmed">142</b></td>
                <td class="leechmed">18</td>
              </tr>
            </table>
        "#;
        let parsed = parse_rutracker_html(html, &rt_source);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].seeders, 142);
        assert_eq!(parsed[0].size_bytes, 52_428_800_000);
        assert_eq!(
            parsed[0].download_url.as_deref(),
            Some("https://rutracker.org/forum/dl.php?t=654321")
        );
        assert_eq!(parsed[0].parsed.resolution.as_deref(), Some("2160p"));

        let tz_source = SourceConfig::default_sources()[2].clone();
        let xml = r#"
            <rss><channel>
              <item>
                <title>Fedora.Workstation.45.x86_64.ISO</title>
                <link>http://127.0.0.1:9696/download/1.torrent</link>
                <size>2400000000</size>
                <torznab:attr name="seeders" value="88" />
                <torznab:attr name="peers" value="94" />
              </item>
            </channel></rss>
        "#;
        let tz = parse_torznab_xml(xml, &tz_source);
        assert_eq!(tz.len(), 1);
        assert_eq!(tz[0].seeders, 88);
        assert_eq!(tz[0].leechers, 6);
        assert_eq!(tz[0].size_bytes, 2_400_000_000);
    }

    #[tokio::test]
    async fn login_rutracker_captures_session_cookie_and_reports_cloudflare() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            for _ in 0..3 {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                let resp = if req.contains("login_username=gooduser") {
                    "HTTP/1.1 302 Found\r\nSet-Cookie: bb_session=0-999-test; path=/forum/\r\nLocation: index.php\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                } else if req.contains("login_username=cfuser") {
                    "HTTP/1.1 403 Forbidden\r\ncf-mitigated: challenge\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                } else {
                    "HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nwrong pass"
                };
                sock.write_all(resp.as_bytes()).await.unwrap();
            }
        });

        let mut src = SourceConfig::default_sources()[0].clone();
        src.base_url = format!("http://{addr}");

        let (cookie, ua) = login_rutracker(&src, "gooduser", "secret123").await.unwrap();
        assert!(cookie.contains("bb_session=0-999-test"));
        assert!(!ua.is_empty());

        let cf_err = login_rutracker(&src, "cfuser", "secret123")
            .await
            .unwrap_err()
            .to_string();
        assert!(cf_err.contains("Cloudflare"));

        let bad_err = login_rutracker(&src, "baduser", "wrong")
            .await
            .unwrap_err()
            .to_string();
        assert!(bad_err.contains("Invalid"));

        server.await.unwrap();
    }
}
