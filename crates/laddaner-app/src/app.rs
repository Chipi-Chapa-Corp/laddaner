use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{Context, Entity, FocusHandle, Focusable, KeyDownEvent, Window, div};
use laddaner_core::{
    Config, EngineSnapshot, MagnetLink, SearchResponse, SearchResult, SelfTestReport, SourceKind,
    SpeedPreset, TorrentEngine, TorrentMeta, embedded_browser_available, fetch_search_result_meta,
    fetch_torrent_over_http, format_bytes, login_rutracker, parse_release,
    resolve_magnet_via_http_cache, run_loopback_self_test, scrape_seeders, search_all_sources,
    sign_in_via_browser, test_source_connection,
};

use crate::text_field::{TextField, TextFieldEvent};
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageMode {
    Focus,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Seeders,
    Size,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastTone {
    Jade,
    Azure,
    Amber,
    Coral,
}

#[derive(Debug, Clone)]
pub struct ToastItem {
    pub message: String,
    pub tone: ToastTone,
    pub created_at: Instant,
}

#[derive(Debug, Clone)]
pub struct PreflightState {
    pub meta: TorrentMeta,
    pub selected_files: HashSet<usize>,
    pub sequential: bool,
    pub seeders: Option<u32>,
    pub scraping: bool,
}

pub struct SourceFieldSet {
    pub url: Entity<TextField>,
    pub secret: Entity<TextField>,
    pub proxy: Entity<TextField>,
}

pub enum AsyncEvent {
    SearchDone(SearchResponse),
    PreflightReady {
        meta: TorrentMeta,
        initial_seeders: Option<u32>,
    },
    PreflightSeeders {
        info_hash_hex: String,
        seeders: u32,
    },
    PreflightFailed(String),
    SourceTestDone {
        source_id: String,
        result: Result<String, String>,
    },
    AuthCompleted {
        source_id: String,
        result: Result<(String, String), String>,
    },
    SelfTestDone(Result<SelfTestReport, String>),
    TorrentFilePicked(PathBuf),
    FolderPicked(PathBuf),
}

pub struct LaddanerApp {
    pub config: Config,
    pub config_path: PathBuf,
    pub engine: Arc<TorrentEngine>,
    pub snapshot: EngineSnapshot,
    pub focused_id: Option<String>,
    pub stage_mode: StageMode,
    pub sources_open: bool,
    pub shield_open: bool,
    pub auth_prompt_source: Option<String>,
    pub auth_user_input: Entity<TextField>,
    pub auth_pass_input: Entity<TextField>,
    pub auth_prompt_input: Entity<TextField>,
    pub auth_manual_cookie: bool,
    pub auth_busy: bool,
    pub auth_error: Option<String>,
    pub omni_input: Entity<TextField>,
    pub search_query: String,
    pub search_loading: bool,
    pub search_response: Option<SearchResponse>,
    pub search_source_filter: Option<String>,
    pub search_sort: SortOrder,
    pub preflight: Option<PreflightState>,
    pub preflight_loading: bool,
    pub self_test_running: bool,
    pub self_test_report: Option<SelfTestReport>,
    pub source_fields: HashMap<String, SourceFieldSet>,
    pub source_test_status: HashMap<String, Result<String, String>>,
    pub source_testing: HashSet<String>,
    pub toasts: Vec<ToastItem>,
    tx: Sender<AsyncEvent>,
    rx: Receiver<AsyncEvent>,
    root_focus: FocusHandle,
}

impl Focusable for LaddanerApp {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.root_focus.clone()
    }
}

impl LaddanerApp {
    pub fn new(initial_arg: Option<String>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config_path = Config::default_path();
        let config = Config::load_or_create(&config_path).unwrap_or_default();
        let engine = Arc::new(TorrentEngine::start(&config).expect("failed starting engine"));
        if std::env::var_os("LADDANER_TEST_FIXTURE").is_some_and(|v| v == "1") {
            let _ = engine.start_loopback_demo(Config::data_dir().join("fixture"));
        }
        let snapshot = engine.snapshot();
        let initial_focus = snapshot.torrents.first().map(|t| t.id.clone());

        let auth_user_input = cx.new(|cx| TextField::new("Username", "", false, false, cx));
        let auth_pass_input = cx.new(|cx| TextField::new("Password", "", true, false, cx));
        let auth_prompt_input = cx.new(|cx| {
            TextField::new("bb_session=… (Cookie header)", "", false, false, cx)
        });

        cx.subscribe(
            &auth_pass_input,
            |this, _field, event: &TextFieldEvent, cx| {
                let TextFieldEvent::Submit(_) = event;
                this.submit_password_signin(cx);
            },
        )
        .detach();

        cx.subscribe(
            &auth_prompt_input,
            |this, _field, event: &TextFieldEvent, cx| {
                let TextFieldEvent::Submit(_) = event;
                this.confirm_auth_prompt(cx);
            },
        )
        .detach();

        let omni_input = cx.new(|cx| {
            TextField::new(
                "Search RuTracker & NNM-Club, or paste magnet / .torrent…",
                "",
                false,
                true,
                cx,
            )
        });

        cx.subscribe(&omni_input, |this, _field, event: &TextFieldEvent, cx| {
            let TextFieldEvent::Submit(value) = event;
            this.handle_omni_submit(value.clone(), cx);
        })
        .detach();

        let mut source_fields = HashMap::new();
        for src in &config.sources {
            let url = cx.new(|cx| {
                TextField::new(src.kind.default_url(), src.base_url.clone(), false, false, cx)
            });
            let secret_placeholder = match src.kind {
                SourceKind::Torznab => "Torznab API key",
                SourceKind::RuTracker | SourceKind::NnmClub => "Session cookie (bb_session=…)",
            };
            let secret_initial = match src.kind {
                SourceKind::Torznab => src.api_key.clone(),
                SourceKind::RuTracker | SourceKind::NnmClub => src.cookie.clone(),
            };
            let secret =
                cx.new(|cx| TextField::new(secret_placeholder, secret_initial, true, false, cx));
            let proxy = cx.new(|cx| {
                TextField::new("Proxy (optional)", src.proxy_url.clone(), false, false, cx)
            });
            source_fields.insert(src.id.clone(), SourceFieldSet { url, secret, proxy });
        }

        let (tx, rx) = mpsc::channel();
        let root_focus = cx.focus_handle();

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(140))
                    .await;
                let keep_going = this
                    .update(cx, |app, cx| {
                        app.tick(cx);
                    })
                    .is_ok();
                if !keep_going {
                    break;
                }
            }
        })
        .detach();

        let mut app = Self {
            config,
            config_path,
            engine,
            snapshot,
            focused_id: initial_focus,
            stage_mode: StageMode::Focus,
            sources_open: false,
            shield_open: false,
            auth_prompt_source: None,
            auth_user_input,
            auth_pass_input,
            auth_prompt_input,
            auth_manual_cookie: false,
            auth_busy: false,
            auth_error: None,
            omni_input,
            search_query: String::new(),
            search_loading: false,
            search_response: None,
            search_source_filter: None,
            search_sort: SortOrder::Seeders,
            preflight: None,
            preflight_loading: false,
            self_test_running: false,
            self_test_report: None,
            source_fields,
            source_test_status: HashMap::new(),
            source_testing: HashSet::new(),
            toasts: Vec::new(),
            tx,
            rx,
            root_focus,
        };
        if let Some(arg) = initial_arg {
            app.handle_omni_submit(arg, cx);
        }
        app
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        while let Ok(event) = self.rx.try_recv() {
            changed = true;
            match event {
                AsyncEvent::SearchDone(resp) => {
                    self.search_loading = false;
                    let total = resp.results.len();
                    let errors = resp.outcomes.iter().filter(|o| o.error.is_some()).count();
                    self.search_response = Some(resp);
                    if total > 0 {
                        self.push_toast(
                            format!("{total} releases found across connected sources"),
                            ToastTone::Azure,
                        );
                    } else if errors > 0 {
                        self.push_toast(
                            "Source needs cookie or mirror — open Sources".to_string(),
                            ToastTone::Amber,
                        );
                    } else {
                        self.push_toast("No matching releases".to_string(), ToastTone::Amber);
                    }
                }
                AsyncEvent::PreflightReady {
                    meta,
                    initial_seeders,
                } => {
                    self.preflight_loading = false;
                    let selected: HashSet<usize> = if self.config.auto_uncheck_junk {
                        meta.default_selected_files().into_iter().collect()
                    } else {
                        meta.files.iter().map(|f| f.index).collect()
                    };
                    let info_hash = meta.info_hash;
                    let info_hash_hex = meta.info_hash_hex.clone();
                    let trackers = meta.trackers.clone();
                    let public_only = self.config.protection.public_peers_only;
                    let scraping = initial_seeders.is_none();

                    self.preflight = Some(PreflightState {
                        meta,
                        selected_files: selected,
                        sequential: self.config.sequential_default,
                        seeders: initial_seeders,
                        scraping,
                    });

                    if scraping {
                        let tx = self.tx.clone();
                        self.engine.runtime().spawn(async move {
                            let (seeders, _) =
                                scrape_seeders(info_hash, &trackers, public_only).await;
                            let _ = tx.send(AsyncEvent::PreflightSeeders {
                                info_hash_hex,
                                seeders,
                            });
                        });
                    }
                }
                AsyncEvent::PreflightSeeders {
                    info_hash_hex,
                    seeders,
                } => {
                    if let Some(pf) = self.preflight.as_mut()
                        && pf.meta.info_hash_hex == info_hash_hex
                    {
                        pf.seeders = Some(seeders);
                        pf.scraping = false;
                    }
                }
                AsyncEvent::PreflightFailed(msg) => {
                    self.preflight_loading = false;
                    self.push_toast(msg, ToastTone::Coral);
                }
                AsyncEvent::SourceTestDone { source_id, result } => {
                    self.source_testing.remove(&source_id);
                    match &result {
                        Ok(msg) => self.push_toast(msg.clone(), ToastTone::Jade),
                        Err(err) => self.push_toast(err.clone(), ToastTone::Amber),
                    }
                    self.source_test_status.insert(source_id, result);
                }
                AsyncEvent::AuthCompleted { source_id, result } => {
                    self.auth_busy = false;
                    match result {
                        Ok((cookie, user_agent)) => {
                            if let Some(fields) = self.source_fields.get(&source_id) {
                                fields.secret.update(cx, |field, cx| {
                                    field.set_value(cookie.clone(), cx);
                                });
                            }
                            if let Some(src) =
                                self.config.sources.iter_mut().find(|s| s.id == source_id)
                            {
                                src.cookie = cookie;
                                if !user_agent.trim().is_empty() {
                                    src.user_agent = user_agent;
                                }
                                src.enabled = true;
                            }
                            self.auth_prompt_source = None;
                            self.auth_error = None;
                            self.save_config();
                            self.push_toast("RuTracker connected".to_string(), ToastTone::Jade);
                            self.test_source(source_id, cx);
                        }
                        Err(err) => {
                            self.auth_error = Some(err.clone());
                            self.push_toast(err, ToastTone::Amber);
                        }
                    }
                }
                AsyncEvent::SelfTestDone(res) => {
                    self.self_test_running = false;
                    match res {
                        Ok(report) => {
                            let tone = if report.passed {
                                ToastTone::Jade
                            } else {
                                ToastTone::Coral
                            };
                            let msg = if report.passed {
                                format!(
                                    "0 B uploaded verified · {} · {} frames blocked ({}ms)",
                                    format_bytes(report.downloaded_bytes),
                                    report.blocked_piece_messages
                                        + report.blocked_have_or_bitfield_messages
                                        + report.blocked_unchoke_messages
                                        + report.blocked_extended_or_unknown_messages
                                        + report.opaque_connections_blocked,
                                    report.duration_ms
                                )
                            } else {
                                "Loopback verification failed".to_string()
                            };
                            self.self_test_report = Some(report);
                            self.push_toast(msg, tone);
                        }
                        Err(err) => {
                            self.push_toast(format!("Self-test error: {err}"), ToastTone::Coral);
                        }
                    }
                }
                AsyncEvent::TorrentFilePicked(path) => {
                    self.load_local_torrent_file(path);
                }
                AsyncEvent::FolderPicked(dir) => {
                    self.config.download_dir = dir.clone();
                    self.save_config();
                    self.push_toast(
                        format!("Save folder → {}", dir.display()),
                        ToastTone::Azure,
                    );
                }
            }
        }

        let prev_toasts = self.toasts.len();
        self.toasts
            .retain(|t| t.created_at.elapsed() < Duration::from_millis(3600));
        if self.toasts.len() != prev_toasts {
            changed = true;
        }

        let new_snap = self.engine.snapshot();
        if self
            .focused_id
            .as_ref()
            .is_none_or(|id| !new_snap.torrents.iter().any(|t| &t.id == id))
        {
            self.focused_id = new_snap.torrents.first().map(|t| t.id.clone());
        }

        let has_active = !new_snap.torrents.is_empty()
            || new_snap.total_speed_bps > 0.0
            || self.snapshot.torrents.len() != new_snap.torrents.len()
            || self.snapshot.boundary.download_only_active != new_snap.boundary.download_only_active;
        self.snapshot = new_snap;

        if changed || has_active {
            cx.notify();
        }
    }

    pub fn push_toast(&mut self, message: String, tone: ToastTone) {
        self.toasts.push(ToastItem {
            message,
            tone,
            created_at: Instant::now(),
        });
        if self.toasts.len() > 2 {
            self.toasts.remove(0);
        }
    }

    pub fn save_config(&mut self) {
        if let Err(err) = self.config.save(&self.config_path) {
            self.push_toast(format!("Config save failed: {err}"), ToastTone::Coral);
        }
    }

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sources_open = false;
        self.shield_open = false;
        self.stage_mode = StageMode::Search;
        let handle = self.omni_input.focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn select_source_for_search(
        &mut self,
        source_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = self
            .config
            .sources
            .iter()
            .find(|s| s.id == source_id)
            .cloned();
        let Some(src) = source else {
            return;
        };
        if src.requires_auth() && !src.has_auth() {
            self.open_auth_prompt(source_id, window, cx);
            return;
        }
        if !src.enabled {
            self.open_sources(cx);
            return;
        }
        self.search_source_filter = Some(source_id);
        self.stage_mode = StageMode::Search;
        self.sources_open = false;
        self.shield_open = false;
        self.auth_prompt_source = None;
        let existing = self.omni_input.read(cx).value().trim().to_string();
        if !existing.is_empty() {
            self.run_search(existing, cx);
        } else {
            let handle = self.omni_input.focus_handle(cx);
            window.focus(&handle, cx);
            cx.notify();
        }
    }

    pub fn open_auth_prompt(
        &mut self,
        source_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let initial = self
            .config
            .sources
            .iter()
            .find(|s| s.id == source_id)
            .map(|s| s.cookie.clone())
            .unwrap_or_default();
        self.auth_prompt_input.update(cx, |field, cx| {
            field.set_value(initial, cx);
        });
        self.auth_pass_input.update(cx, |field, cx| {
            field.set_value(String::new(), cx);
        });
        self.auth_prompt_source = Some(source_id);
        self.auth_manual_cookie = false;
        self.auth_busy = false;
        self.auth_error = None;
        self.shield_open = false;
        let handle = self.auth_user_input.focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn start_browser_signin(&mut self, cx: &mut Context<Self>) {
        if self.auth_busy {
            return;
        }
        let Some(source_id) = self.auth_prompt_source.clone() else {
            return;
        };
        let Some(src) = self
            .config
            .sources
            .iter()
            .find(|s| s.id == source_id)
            .cloned()
        else {
            return;
        };
        if !embedded_browser_available() {
            let base = src.base_url.trim().trim_end_matches('/');
            let login_url = format!("{base}/forum/login.php");
            let _ = opener::open(&login_url);
            self.auth_manual_cookie = true;
            self.auth_error = Some("Opened in browser — paste bb_session cookie below".to_string());
            cx.notify();
            return;
        }
        self.auth_busy = true;
        self.auth_error = None;
        let tx = self.tx.clone();
        self.engine.runtime().spawn(async move {
            let result = sign_in_via_browser(&src).await.map_err(|e| e.to_string());
            let _ = tx.send(AsyncEvent::AuthCompleted { source_id, result });
        });
        cx.notify();
    }

    pub fn submit_password_signin(&mut self, cx: &mut Context<Self>) {
        if self.auth_busy {
            return;
        }
        let Some(source_id) = self.auth_prompt_source.clone() else {
            return;
        };
        let Some(src) = self
            .config
            .sources
            .iter()
            .find(|s| s.id == source_id)
            .cloned()
        else {
            return;
        };
        let user = self.auth_user_input.read(cx).value().to_string();
        let pass = self.auth_pass_input.read(cx).value().to_string();
        self.auth_busy = true;
        self.auth_error = None;
        let tx = self.tx.clone();
        self.engine.runtime().spawn(async move {
            let result = login_rutracker(&src, &user, &pass)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AsyncEvent::AuthCompleted { source_id, result });
        });
        cx.notify();
    }

    pub fn toggle_auth_manual_cookie(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.auth_manual_cookie = !self.auth_manual_cookie;
        self.auth_error = None;
        let handle = if self.auth_manual_cookie {
            self.auth_prompt_input.focus_handle(cx)
        } else {
            self.auth_user_input.focus_handle(cx)
        };
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn paste_into_auth_prompt(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) else {
            self.push_toast("Clipboard is empty".to_string(), ToastTone::Amber);
            cx.notify();
            return;
        };
        let cleaned = text.trim().to_string();
        if !cleaned.is_empty() {
            self.auth_prompt_input.update(cx, |field, cx| {
                field.set_value(cleaned, cx);
            });
        }
        cx.notify();
    }

    pub fn confirm_auth_prompt(&mut self, cx: &mut Context<Self>) {
        let Some(source_id) = self.auth_prompt_source.clone() else {
            return;
        };
        let value = self.auth_prompt_input.read(cx).value().trim().to_string();
        if value.is_empty() {
            self.push_toast("Paste a session cookie first".to_string(), ToastTone::Amber);
            cx.notify();
            return;
        }
        if let Some(fields) = self.source_fields.get(&source_id) {
            fields.secret.update(cx, |field, cx| {
                field.set_value(value.clone(), cx);
            });
        }
        if let Some(src) = self.config.sources.iter_mut().find(|s| s.id == source_id) {
            src.cookie = value;
            src.enabled = true;
        }
        self.auth_prompt_source = None;
        self.save_config();
        self.test_source(source_id, cx);
        cx.notify();
    }

    pub fn open_sources(&mut self, cx: &mut Context<Self>) {
        self.shield_open = false;
        self.sources_open = !self.sources_open;
        cx.notify();
    }

    pub fn open_shield(&mut self, cx: &mut Context<Self>) {
        self.sources_open = false;
        self.shield_open = !self.shield_open;
        cx.notify();
    }

    pub fn toggle_download_only(&mut self, cx: &mut Context<Self>) {
        let next = !self.config.protection.download_only;
        self.config.protection.set_download_only(next);
        self.engine.set_protection(self.config.protection.clone());
        self.save_config();
        if next {
            self.push_toast(
                "Download-Only locked · 0 B upload active & saved".to_string(),
                ToastTone::Jade,
            );
        } else {
            self.push_toast(
                "Standard mode · saved to config.toml".to_string(),
                ToastTone::Amber,
            );
        }
        cx.notify();
    }

    pub fn set_speed_preset(&mut self, preset: SpeedPreset, cx: &mut Context<Self>) {
        self.config.speed_preset = preset;
        self.engine.set_speed_preset(preset);
        self.save_config();
        self.push_toast(format!("Speed → {}", preset.label()), ToastTone::Azure);
        cx.notify();
    }

    pub fn handle_omni_submit(&mut self, raw: String, cx: &mut Context<Self>) {
        let input = raw.trim().to_string();
        if input.is_empty() {
            return;
        }
        if input.starts_with("magnet:") {
            self.load_magnet(&input, cx);
            return;
        }
        if (input.starts_with("http://") || input.starts_with("https://"))
            && (input.contains(".torrent")
                || input.contains("dl.php")
                || input.contains("download.php"))
        {
            self.load_torrent_url(&input, cx);
            return;
        }
        let path = PathBuf::from(&input);
        if path.exists() && path.is_file() {
            self.load_local_torrent_file(path);
            cx.notify();
            return;
        }
        self.run_search(input, cx);
    }

    pub fn paste_from_clipboard(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) else {
            self.push_toast("Clipboard is empty".to_string(), ToastTone::Amber);
            cx.notify();
            return;
        };
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.omni_input.update(cx, |field, cx| {
            field.set_value(trimmed.clone(), cx);
        });
        self.handle_omni_submit(trimmed, cx);
    }

    pub fn pick_torrent_file(&mut self, cx: &mut Context<Self>) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Torrent files", &["torrent"])
                .pick_file()
            {
                let _ = tx.send(AsyncEvent::TorrentFilePicked(path));
            }
        });
        cx.notify();
    }

    pub fn pick_download_folder(&mut self, cx: &mut Context<Self>) {
        let current = self.config.download_dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new();
            if current.exists() {
                dialog = dialog.set_directory(current);
            }
            if let Some(dir) = dialog.pick_folder() {
                let _ = tx.send(AsyncEvent::FolderPicked(dir));
            }
        });
        cx.notify();
    }

    fn load_local_torrent_file(&mut self, path: PathBuf) {
        match std::fs::read(&path).and_then(|raw| {
            TorrentMeta::from_bytes(&raw)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        }) {
            Ok(meta) => {
                let _ = self.tx.send(AsyncEvent::PreflightReady {
                    meta,
                    initial_seeders: None,
                });
            }
            Err(err) => {
                self.push_toast(format!("Invalid .torrent: {err}"), ToastTone::Coral);
            }
        }
    }

    fn load_magnet(&mut self, magnet: &str, cx: &mut Context<Self>) {
        let parsed = match MagnetLink::parse(magnet) {
            Ok(m) => m,
            Err(err) => {
                self.push_toast(format!("Invalid magnet: {err}"), ToastTone::Coral);
                cx.notify();
                return;
            }
        };
        self.preflight_loading = true;
        self.push_toast(
            "Resolving metadata over HTTP (0 peer contact)…".to_string(),
            ToastTone::Azure,
        );
        let tx = self.tx.clone();
        self.engine.runtime().spawn(async move {
            match resolve_magnet_via_http_cache(parsed.info_hash).await {
                Ok(mut meta) => {
                    for tr in parsed.trackers {
                        if !meta.trackers.iter().any(|existing| existing == &tr) {
                            meta.trackers.push(tr);
                        }
                    }
                    let _ = tx.send(AsyncEvent::PreflightReady {
                        meta,
                        initial_seeders: None,
                    });
                }
                Err(_) => {
                    let _ = tx.send(AsyncEvent::PreflightFailed(
                        "Uncached magnet — search RuTracker/NNM-Club or open a .torrent".to_string(),
                    ));
                }
            }
        });
        cx.notify();
    }

    fn load_torrent_url(&mut self, url: &str, cx: &mut Context<Self>) {
        self.preflight_loading = true;
        let url_owned = url.to_string();
        let tx = self.tx.clone();
        self.engine.runtime().spawn(async move {
            match fetch_torrent_over_http(&url_owned, None, None, None, None).await {
                Ok(meta) => {
                    let _ = tx.send(AsyncEvent::PreflightReady {
                        meta,
                        initial_seeders: None,
                    });
                }
                Err(err) => {
                    let _ = tx.send(AsyncEvent::PreflightFailed(format!(
                        "Could not fetch .torrent: {err}"
                    )));
                }
            }
        });
        cx.notify();
    }

    pub fn run_search(&mut self, query: String, cx: &mut Context<Self>) {
        let trimmed = query.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.sync_source_fields_into_config(cx);
        self.stage_mode = StageMode::Search;
        self.search_query = trimmed.clone();
        self.search_loading = true;

        let sources: Vec<_> = match &self.search_source_filter {
            Some(only_id) => self
                .config
                .sources
                .iter()
                .filter(|s| s.enabled && &s.id == only_id)
                .cloned()
                .collect(),
            None => self.config.sources.clone(),
        };
        let tx = self.tx.clone();
        self.engine.runtime().spawn(async move {
            let response = search_all_sources(&sources, &trimmed).await;
            let _ = tx.send(AsyncEvent::SearchDone(response));
        });
        cx.notify();
    }

    pub fn inspect_search_result(&mut self, result: SearchResult, cx: &mut Context<Self>) {
        self.sync_source_fields_into_config(cx);
        let source = self
            .config
            .sources
            .iter()
            .find(|s| s.id == result.source_id)
            .cloned();
        let seeders = Some(result.seeders);
        self.preflight_loading = true;
        let tx = self.tx.clone();
        self.engine.runtime().spawn(async move {
            match fetch_search_result_meta(source.as_ref(), &result).await {
                Ok(meta) => {
                    let _ = tx.send(AsyncEvent::PreflightReady {
                        meta,
                        initial_seeders: seeders,
                    });
                }
                Err(err) => {
                    let _ = tx.send(AsyncEvent::PreflightFailed(format!(
                        "Could not fetch .torrent from {}: {err}",
                        result.source_name
                    )));
                }
            }
        });
        cx.notify();
    }

    pub fn confirm_preflight(&mut self, cx: &mut Context<Self>) {
        let Some(pf) = self.preflight.take() else {
            return;
        };
        let mut selected: Vec<usize> = pf.selected_files.into_iter().collect();
        selected.sort_unstable();
        if selected.is_empty() {
            selected = pf.meta.default_selected_files();
        }
        let clean = parse_release(&pf.meta.name).clean_title;
        let save_dir = self.config.download_dir.clone();
        match self
            .engine
            .add_torrent(pf.meta, save_dir, selected, pf.sequential)
        {
            Ok(id) => {
                self.focused_id = Some(id);
                self.stage_mode = StageMode::Focus;
                let suffix = if self.config.protection.download_only {
                    " · 0 B out"
                } else {
                    ""
                };
                self.push_toast(format!("Pulling {clean}{suffix}"), ToastTone::Jade);
            }
            Err(err) => {
                self.push_toast(err.to_string(), ToastTone::Amber);
            }
        }
        cx.notify();
    }

    pub fn trigger_self_test(&mut self, cx: &mut Context<Self>) {
        if self.self_test_running {
            return;
        }
        self.self_test_running = true;
        self.shield_open = true;
        let tx = self.tx.clone();
        self.engine.runtime().spawn(async move {
            let res = run_loopback_self_test().await.map_err(|e| e.to_string());
            let _ = tx.send(AsyncEvent::SelfTestDone(res));
        });
        cx.notify();
    }

    pub fn sync_source_fields_into_config(&mut self, cx: &gpui::App) {
        for src in &mut self.config.sources {
            if let Some(fields) = self.source_fields.get(&src.id) {
                src.base_url = fields.url.read(cx).value().trim().to_string();
                let secret = fields.secret.read(cx).value().trim().to_string();
                match src.kind {
                    SourceKind::Torznab => src.api_key = secret,
                    SourceKind::RuTracker | SourceKind::NnmClub => src.cookie = secret,
                }
                src.proxy_url = fields.proxy.read(cx).value().trim().to_string();
            }
        }
    }

    pub fn save_sources(&mut self, cx: &mut Context<Self>) {
        self.sync_source_fields_into_config(cx);
        self.save_config();
        self.push_toast("Saved to config.toml".to_string(), ToastTone::Jade);
        cx.notify();
    }

    pub fn toggle_source_enabled(
        &mut self,
        source_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_source_fields_into_config(cx);
        let needs_prompt = self
            .config
            .sources
            .iter()
            .find(|s| s.id == source_id)
            .is_some_and(|s| !s.enabled && s.requires_auth() && !s.has_auth());
        if needs_prompt {
            self.open_auth_prompt(source_id.to_string(), window, cx);
            return;
        }
        if let Some(src) = self.config.sources.iter_mut().find(|s| s.id == source_id) {
            src.enabled = !src.enabled;
            let state = if src.enabled { "active" } else { "off" };
            let name = src.name.clone();
            self.save_config();
            self.push_toast(format!("{name} · {state}"), ToastTone::Azure);
        }
        cx.notify();
    }

    pub fn test_source(&mut self, source_id: String, cx: &mut Context<Self>) {
        self.sync_source_fields_into_config(cx);
        self.save_config();
        let Some(src) = self
            .config
            .sources
            .iter()
            .find(|s| s.id == source_id)
            .cloned()
        else {
            return;
        };
        self.source_testing.insert(source_id.clone());
        let tx = self.tx.clone();
        self.engine.runtime().spawn(async move {
            let res = test_source_connection(&src).await.map_err(|e| e.to_string());
            let _ = tx.send(AsyncEvent::SourceTestDone {
                source_id,
                result: res,
            });
        });
        cx.notify();
    }

    pub fn open_path(&mut self, path: &PathBuf, cx: &mut Context<Self>) {
        if let Err(err) = opener::open(path) {
            self.push_toast(
                format!("Could not open {}: {err}", path.display()),
                ToastTone::Amber,
            );
            cx.notify();
        }
    }

    pub fn on_root_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &event.keystroke;
        let ctrl = ks.modifiers.control || ks.modifiers.platform;
        if ks.key == "escape" {
            if self.auth_prompt_source.is_some() {
                self.auth_prompt_source = None;
                cx.notify();
            } else if self.preflight.is_some() {
                self.preflight = None;
                cx.notify();
            } else if self.sources_open {
                self.sources_open = false;
                cx.notify();
            } else if self.shield_open {
                self.shield_open = false;
                cx.notify();
            } else if self.stage_mode == StageMode::Search && !self.snapshot.torrents.is_empty() {
                self.stage_mode = StageMode::Focus;
                cx.notify();
            }
        } else if (ctrl && ks.key == "k")
            || (ks.key == "/" && !self.sources_open && self.auth_prompt_source.is_none())
        {
            self.focus_search(window, cx);
        } else if ctrl
            && ks.key == "v"
            && !self.omni_input.focus_handle(cx).is_focused(window)
            && !self.sources_open
            && self.auth_prompt_source.is_none()
        {
            self.paste_from_clipboard(cx);
        }
    }
}

impl Render for LaddanerApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(Self::on_root_key_down))
            .relative()
            .flex()
            .size_full()
            .bg(theme::hex(theme::SURFACE_DIM))
            .text_color(theme::hex(theme::ON_SURFACE))
            .font_family("Adwaita Sans")
            .child(self.render_sidebar(cx))
            .child(self.render_main_stage(window, cx))
            .when(self.sources_open, |root| {
                root.child(self.render_sources_sheet(cx))
            })
            .when(self.shield_open, |root| {
                root.child(self.render_proof_lens(cx))
            })
            .when(self.preflight.is_some(), |root| {
                root.child(self.render_preflight_sheet(cx))
            })
            .when(self.auth_prompt_source.is_some(), |root| {
                root.child(self.render_auth_prompt_sheet(cx))
            })
            .when(!self.toasts.is_empty(), |root| {
                root.child(self.render_toasts())
            })
    }
}
