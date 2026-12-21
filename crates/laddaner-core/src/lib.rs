pub mod bencode;
pub mod boundary;
pub mod config;
pub mod engine;
pub mod release;
pub mod scheduling;
pub mod search;
pub mod tracker;

pub use bencode::{MagnetLink, TorrentFile, TorrentMeta};
pub use boundary::{BoundarySnapshot, SelfTestReport, run_loopback_self_test};
pub use config::{Config, ProtectionConfig, SourceConfig, SourceKind, SpeedPreset};
pub use engine::{EngineSnapshot, FileEntrySnapshot, TorrentEngine, TorrentSnapshot, TorrentStatus};
pub use release::{ParsedRelease, ReleaseCategory, format_bytes, format_eta, format_speed, parse_release};
pub use search::{
    SearchResponse, SearchResult, SourceSearchOutcome, embedded_browser_available,
    fetch_search_result_meta, login_rutracker, search_all_sources, sign_in_via_browser,
    test_source_connection,
};
pub use tracker::{fetch_torrent_over_http, resolve_magnet_via_http_cache, scrape_seeders};
