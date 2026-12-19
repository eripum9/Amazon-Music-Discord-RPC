// MIT License - Copyright (c) 2026 eripum9
use amrpc_core::playback::Track;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use reqwest::Url;
use serde_json::Value;

const REGIONS: &[&str] = &[
    "com", "de", "co.uk", "fr", "it", "es", "co.jp", "ca", "com.au", "com.br", "com.mx",
];
const IMAGES: &[&str] = &[
    "m.media-amazon.com",
    "images-na.ssl-images-amazon.com",
    "images-eu.ssl-images-amazon.com",
    "images-fe.ssl-images-amazon.com",
];

fn https(raw: &str) -> Option<Url> {
    let (scheme, tail) = raw.split_once("://")?;
    let authority = tail.split(['/', '?', '#']).next()?;
    if !scheme.eq_ignore_ascii_case("https")
        || raw.contains('\\')
        || raw.chars().any(char::is_control)
        || !authority.is_ascii()
        || authority.contains(['%', '@'])
    {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    let host = url.host_str()?;
    authority
        .strip_suffix(":443")
        .unwrap_or(authority)
        .eq_ignore_ascii_case(host)
        .then_some(url)
}

#[derive(PartialEq, Eq)]
pub(super) struct Target {
    pub id: String,
    url: String,
    title: String,
}

impl Target {
    pub fn parse(page: &Value, port: u16) -> Option<Self> {
        if page["type"] != "page" || port == 0 {
            return None;
        }
        let title = page["title"].as_str()?.trim().to_ascii_lowercase();
        let raw = page["url"].as_str()?;
        let url = https(raw)?;
        let host = url.host_str()?;
        let region = host
            .strip_prefix("music.amazon.")
            .or_else(|| host.strip_prefix("www.amazon."))?;
        let webapp = url.path().contains("morpho/webapp") && title.starts_with("amazon music");
        let music = host.starts_with("music.") && title == "amazon music";
        if !REGIONS.contains(&region) || !(webapp || music) {
            return None;
        }

        let id = page["id"].as_str()?;
        if id.is_empty()
            || matches!(id, "." | "..")
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._:-".contains(&c))
        {
            return None;
        }
        let ws = page["webSocketDebuggerUrl"].as_str()?;
        let (scheme, rest) = ws.split_once("://")?;
        let (authority, path) = rest.split_once('/')?;
        if !scheme.eq_ignore_ascii_case("ws")
            || path != format!("devtools/page/{id}")
            || !["127.0.0.1", "localhost", "[::1]"]
                .iter()
                .any(|host| authority.eq_ignore_ascii_case(&format!("{host}:{port}")))
        {
            return None;
        }
        Some(Self {
            id: id.into(),
            url: raw.into(),
            title,
        })
    }

    pub fn expression(&self) -> String {
        include_str!("transport.js")
            .replace(
                "__EXPECTED_TITLE__",
                &Value::String(self.title.clone()).to_string(),
            )
            .replace(
                "__EXPECTED_URL__",
                &Value::String(self.url.clone()).to_string(),
            )
    }

    pub fn guarded(&self, script: &str) -> String {
        format!(
            "location.href === {} && document.title.trim().toLowerCase() === {} && ({script})",
            Value::String(self.url.clone()),
            Value::String(self.title.clone())
        )
    }
}

fn label(s: &str) -> &str {
    let suffix = "[Explicit]";
    if let Some((head, tail)) = s.split_at_checked(s.len().saturating_sub(suffix.len()))
        && tail.eq_ignore_ascii_case(suffix)
    {
        head.trim_end()
    } else {
        s
    }
}

fn seconds(raw: &str) -> Option<i32> {
    let digits = raw.strip_prefix('-').unwrap_or(raw);
    let mut total = 0;
    let mut count = 0;
    for part in digits.split(':') {
        if count >= 3
            || part.is_empty()
            || part.len() > 2
            || (count > 0 && part.len() != 2)
            || !part.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        total = total * 60 + part.parse::<i32>().ok()?;
        count += 1;
    }
    (count >= 2).then_some(if raw.starts_with('-') { -total } else { total })
}

pub(super) fn track(payload: &Value, region: &str) -> Option<Track> {
    if payload["status"] != "found" {
        return None;
    }
    let field = |key: &str| payload[key].as_str().unwrap_or_default().trim();
    let title = label(field("title"));
    let mut artist = field("artist");
    let mut album = label(field("album"));
    let secondary = field("secondary");
    let (left, right) = secondary.split_once(" • ").unwrap_or((secondary, ""));
    if artist.is_empty() {
        artist = left.trim()
    }
    if album.is_empty() {
        album = label(right.trim())
    }
    if title.is_empty()
        || artist.is_empty()
        || [title, artist, album]
            .iter()
            .any(|s| s.chars().count() > 512 || s.chars().any(char::is_control))
    {
        return None;
    }

    let position = seconds(field("position_text")).filter(|p| *p >= 0);
    let remaining = seconds(field("remaining_text")).filter(|r| *r < 0);
    let region = region.trim().trim_start_matches('.').to_ascii_lowercase();
    let region = if REGIONS.contains(&region.as_str()) {
        &region
    } else {
        "com"
    };
    let base = format!("https://music.amazon.{region}");
    let asin = field("track_asin").to_ascii_uppercase();
    let track_link = if asin.len() == 10 && asin.bytes().all(|c| c.is_ascii_alphanumeric()) {
        format!("{base}/tracks/{asin}")
    } else {
        const ESCAPE: &percent_encoding::AsciiSet = &NON_ALPHANUMERIC
            .remove(b'-')
            .remove(b'.')
            .remove(b'_')
            .remove(b'~');
        format!(
            "{base}/search/{}",
            utf8_percent_encode(&format!("{title} {artist}"), ESCAPE)
        )
    };
    let art = field("art_url");
    let art_url = if art.len() <= 4096
        && https(art).is_some_and(|u| IMAGES.contains(&u.host_str().unwrap_or_default()))
    {
        art
    } else {
        ""
    };
    Some(Track {
        title: title.into(),
        artist: artist.into(),
        album: album.into(),
        status: if field("playback_status") == "paused" {
            "paused"
        } else {
            "playing"
        }
        .into(),
        position: position.map(f64::from),
        duration: position
            .zip(remaining)
            .map_or(0., |(p, r)| f64::from(p - r)),
        track_link,
        art_url: art_url.into(),
        source: "amazon_devtools".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exact_target_and_socket() {
        let page = json!({"type":"page","url":"https://www.amazon.de:443/morpho/webapp/index.html#/home","title":"Amazon Music Desktop",
            "id":"a-1","webSocketDebuggerUrl":"ws://localhost:52856/devtools/page/a-1"});
        let valid = |p: &Value| Target::parse(p, 52856).is_some();
        assert!(valid(&page));
        let mut p = page.clone();
        p["url"] = json!("https://music.amazon.co.uk/");
        assert!(!valid(&p));
        p["title"] = json!("Amazon Music");
        assert!(valid(&p));
        for url in [
            "https://music.amazon.de.evil.test/",
            "https://music.amazon.invalid/",
            "https://www.amazon.de/",
            "http://music.amazon.de/",
            "https://music.amazon.de:8000/",
            "https://x@music.amazon.de/",
            "https://music%2eamazon.de/",
            "https://music.amazon.de\\@evil.com/",
        ] {
            p["url"] = json!(url);
            assert!(!valid(&p));
        }
        p = page.clone();
        for ws in [
            "ws://example.com:52856/devtools/page/a-1",
            "ws://[::1]:52857/devtools/page/a-1",
            "ws://localhost:52856/devtools/page/b",
            "ws://localhost:52856/devtools/page/a-1?q",
            "ws://x@localhost:52856/devtools/page/a-1",
            "ws://localhost:52856/devtools/browser/a-1",
        ] {
            p["webSocketDebuggerUrl"] = json!(ws);
            assert!(!valid(&p));
        }
        p = page;
        p["type"] = json!("worker");
        assert!(!valid(&p));
    }

    #[test]
    fn normalizes_transport_and_rebuilds_public_links() {
        let t=track(&json!({"status":"found","title":"Treehome95 [Explicit]","secondary":"Tyler, The Creator • Wolf [Explicit]",
            "track_asin":"b00c3o5d3a","position_text":"2:18","remaining_text":"-0:41","playback_status":"paused",
            "art_url":"https://m.media-amazon.com/a.jpg"}),"de").unwrap();
        assert_eq!(
            (&*t.title, &*t.artist, &*t.album, &*t.status),
            ("Treehome95", "Tyler, The Creator", "Wolf", "paused")
        );
        assert_eq!((t.position, t.duration), (Some(138.), 179.));
        assert_eq!(t.track_link, "https://music.amazon.de/tracks/B00C3O5D3A");
        assert!(!t.art_url.is_empty());
        let t=track(&json!({"status":"found","title":"Noid","secondary":"Tyler, The Creator",
             "track_link":"https://evil.com","art_url":"https://m.media-amazon.com.evil.com/a","position_text":"1:2"}),"bad").unwrap();
        assert_eq!(
            t.track_link,
            "https://music.amazon.com/search/Noid%20Tyler%2C%20The%20Creator"
        );
        assert!(t.art_url.is_empty() && t.position.is_none());
        assert!(track(&json!({"title":"Noid","status":"found"}), "de").is_none());
    }
}
