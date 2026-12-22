use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReleaseCategory {
    Video,
    Audio,
    Game,
    Software,
    Archive,
    Collection,
}

impl ReleaseCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Game => "Game",
            Self::Software => "Software",
            Self::Archive => "Archive",
            Self::Collection => "Files",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedRelease {
    pub clean_title: String,
    pub year: Option<u16>,
    pub resolution: Option<String>,
    pub badges: Vec<String>,
    pub category: ReleaseCategory,
}

pub fn parse_release(raw_title: &str) -> ParsedRelease {
    let stripped_ext = strip_known_extension(raw_title.trim());
    let normalized = normalize_separators(stripped_ext);

    let lower = raw_title.to_ascii_lowercase();
    let lower_norm = normalized.to_ascii_lowercase();
    let resolution = if lower_norm.contains("2160p") || lower_norm.contains("4k") || lower_norm.contains("uhd") {
        Some("2160p".to_string())
    } else if lower_norm.contains("1440p") {
        Some("1440p".to_string())
    } else if lower_norm.contains("1080p") {
        Some("1080p".to_string())
    } else if lower_norm.contains("720p") {
        Some("720p".to_string())
    } else {
        None
    };

    let mut badges = Vec::new();
    let badge_rules: &[(&[&str], &str)] = &[
        (&["dolby vision", "dovi", " dv "], "DV"),
        (&["hdr10+", "hdr10", "hdr"], "HDR"),
        (&["remux"], "Remux"),
        (&["bluray", "blu-ray", "bdrip", "bdremux"], "BluRay"),
        (&["web-dl", "webdl", "webrip"], "WEB"),
        (&["hevc", "x265", "h265"], "HEVC"),
        (&["av1"], "AV1"),
        (&["flac"], "FLAC"),
        (&["alac", "lossless", "dsd"], "Lossless"),
        (&["repack", "fitgirl", "dodi"], "RePack"),
        (&["gog"], "GOG"),
        (&["iso"], "ISO"),
    ];
    let padded = format!(" {} ", raw_title.replace(['.', '_'], " ").to_ascii_lowercase());
    for (needles, label) in badge_rules {
        if needles.iter().any(|needle| padded.contains(needle))
            && !badges.iter().any(|b| b == label)
        {
            badges.push((*label).to_string());
        }
        if badges.len() >= 3 {
            break;
        }
    }

    let year = extract_year(&normalized);

    let category = if resolution.is_some()
        || lower.contains(".mkv")
        || lower.contains(".mp4")
        || lower_norm.contains("s01")
        || lower_norm.contains("s02")
        || lower_norm.contains("bdrip")
        || lower_norm.contains("web-dl")
    {
        ReleaseCategory::Video
    } else if lower_norm.contains("flac")
        || lower.contains(".mp3")
        || lower_norm.contains("lossless")
        || lower_norm.contains("ost")
        || lower_norm.contains("discography")
    {
        ReleaseCategory::Audio
    } else if lower_norm.contains("repack")
        || lower_norm.contains("gog")
        || lower_norm.contains("steam")
        || lower_norm.contains("ps5")
        || lower_norm.contains("nintendo")
        || lower_norm.contains("portable")
    {
        ReleaseCategory::Game
    } else if lower.ends_with(".iso")
        || lower_norm.contains("linux")
        || lower_norm.contains("fedora")
        || lower_norm.contains("ubuntu")
        || lower_norm.contains("debian")
    {
        ReleaseCategory::Software
    } else if lower.ends_with(".zip") || lower.ends_with(".tar") || lower.ends_with(".7z") {
        ReleaseCategory::Archive
    } else {
        ReleaseCategory::Collection
    };

    let clean_title = clean_release_title(&normalized);

    ParsedRelease {
        clean_title: if clean_title.is_empty() {
            raw_title.trim().to_string()
        } else {
            clean_title
        },
        year,
        resolution,
        badges,
        category,
    }
}

fn strip_known_extension(s: &str) -> &str {
    let lower = s.to_ascii_lowercase();
    for ext in [
        ".tar.gz", ".tar.xz", ".tar.zst", ".iso", ".mkv", ".mp4", ".avi", ".mov", ".webm", ".zip",
        ".7z", ".rar", ".flac", ".mp3",
    ] {
        if lower.ends_with(ext) && s.len() > ext.len() + 2 {
            return &s[..s.len() - ext.len()];
        }
    }
    s
}

fn normalize_separators(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for i in 0..chars.len() {
        let ch = chars[i];
        let prev = i.checked_sub(1).and_then(|j| chars.get(j)).copied();
        let next = chars.get(i + 1).copied();
        let right_is_resolution = ch == '.' && {
            let mut k = i + 1;
            while k < chars.len() && chars[k].is_ascii_digit() {
                k += 1;
            }
            k > i + 1
                && chars
                    .get(k)
                    .is_some_and(|c| c.eq_ignore_ascii_case(&'p'))
        };
        let preserve_dot = ch == '.'
            && !right_is_resolution
            && prev.is_some_and(|c| c.is_ascii_digit())
            && next.is_some_and(|c| c.is_ascii_digit());
        let preserve_arch_underscore = ch == '_'
            && i >= 3
            && chars[i - 3..i].iter().collect::<String>().eq_ignore_ascii_case("x86")
            && next.is_some_and(|c| c.is_ascii_digit());
        if ch == ' ' || (ch == '.' && !preserve_dot) || (ch == '_' && !preserve_arch_underscore) {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn extract_year(text: &str) -> Option<u16> {
    for token in text.split(|c: char| !c.is_ascii_digit()) {
        if token.len() == 4
            && let Ok(y) = token.parse::<u16>()
            && (1950..=2035).contains(&y)
        {
            return Some(y);
        }
    }
    None
}

fn clean_release_title(text: &str) -> String {
    let stop_tokens = [
        "2160p", "1440p", "1080p", "720p", "web-dl", "webdl", "webrip", "bluray", "blu-ray",
        "bdrip", "bdremux", "remux", "hdr10", "hdr", "hevc", "x265", "x264", "h264", "h265",
        "ddp5", "atmos", "aac", "dts", "av1",
    ];
    let mut parts = Vec::new();
    for word in text.split_whitespace() {
        let stripped = word.trim_matches(|c| c == '[' || c == ']' || c == '(' || c == ')');
        let lower = stripped.to_ascii_lowercase();
        if stop_tokens.iter().any(|t| lower == *t || lower.starts_with(t)) {
            break;
        }
        parts.push(word);
    }
    let joined = parts.join(" ");
    let trimmed = joined.trim_matches(|c: char| c == '-' || c == '|' || c == '/' || c.is_whitespace());
    if trimmed.len() >= 3 {
        trimmed.to_string()
    } else {
        text.trim().to_string()
    }
}

pub fn is_junk_file(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    let junk_exts = [".nfo", ".txt", ".url", ".sfv", ".md5", ".sha1", ".website"];
    if junk_exts.iter().any(|ext| filename.ends_with(ext)) {
        return true;
    }
    if filename == "thumbs.db" || filename == ".ds_store" || filename.starts_with("rarbg") {
        return true;
    }
    lower.contains("/sample/")
        || lower.starts_with("sample/")
        || filename.starts_with("sample.")
        || filename.contains("-sample.")
        || lower.contains("/screens/")
        || lower.starts_with("screens/")
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else if value >= 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

pub fn format_speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec < 1.0 {
        return "0 B/s".to_string();
    }
    format!("{}/s", format_bytes(bytes_per_sec as u64))
}

pub fn format_eta(remaining_bytes: u64, bytes_per_sec: f64) -> String {
    if remaining_bytes == 0 {
        return "Done".to_string();
    }
    if bytes_per_sec < 1024.0 {
        return "—".to_string();
    }
    let secs = (remaining_bytes as f64 / bytes_per_sec) as u64;
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_scene_title_and_extracts_badges() {
        let parsed = parse_release("Dune.Part.Two.2024.2160p.WEB-DL.DDP5.1.Atmos.HDR10.HEVC-GROUP");
        assert_eq!(parsed.clean_title, "Dune Part Two 2024");
        assert_eq!(parsed.year, Some(2024));
        assert_eq!(parsed.resolution.as_deref(), Some("2160p"));
        assert!(parsed.badges.contains(&"HDR".to_string()));
        assert!(parsed.badges.contains(&"WEB".to_string()));
        assert_eq!(parsed.category, ReleaseCategory::Video);
    }

    #[test]
    fn preserves_version_numbers_dates_and_arch_in_iso_titles() {
        let arch = parse_release("archlinux-2026.12.01-x86_64.iso");
        assert_eq!(arch.clean_title, "archlinux-2026.12.01-x86_64");
        assert!(arch.badges.contains(&"ISO".to_string()));
        assert_eq!(arch.category, ReleaseCategory::Software);

        let mint = parse_release("Linux Mint 22.3 Zena [x64]");
        assert_eq!(mint.clean_title, "Linux Mint 22.3 Zena [x64]");
    }

    #[test]
    fn detects_junk_files() {
        assert!(is_junk_file("Movie/Sample/sample.mkv"));
        assert!(is_junk_file("Movie/RARBG.txt"));
        assert!(is_junk_file("Release/info.nfo"));
        assert!(!is_junk_file("Movie/Feature.2160p.mkv"));
    }
}
