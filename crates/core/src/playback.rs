// MIT License - Copyright (c) 2026 eripum9
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unicode_casefold::UnicodeCaseFold;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub status: String,
    pub position: Option<f64>,
    pub duration: f64,
    pub art_url: String,
    pub track_link: String,
    pub source: String,
}

pub fn normalize(s: &str) -> String {
    s.case_fold()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn same_field(a: &str, b: &str) -> bool {
    !a.trim().is_empty() && normalize(a) == normalize(b)
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str()?.trim().parse().ok())
        .filter(|x| x.is_finite())
        .map(|x| x.max(0.))
}

fn text(v: &Value, limit: usize) -> String {
    v.as_str()
        .unwrap_or_default()
        .trim()
        .chars()
        .take(limit)
        .collect()
}

impl Track {
    pub fn from_metadata(v: &Value, source: &str) -> Option<Self> {
        let title = text(&v["title"], 512);
        if title.is_empty() {
            return None;
        }
        let status = ["status", "playback_status"]
            .iter()
            .map(|k| normalize(v[k].as_str().unwrap_or_default()))
            .find(|s| matches!(s.as_str(), "playing" | "paused"))
            .unwrap_or_else(|| "playing".into());
        let duration = number(&v["duration"]).unwrap_or_default();
        let fallback = |key: &str, alt: &str| {
            let value = text(&v[key], 4096);
            if value.is_empty() {
                text(&v[alt], 4096)
            } else {
                value
            }
        };
        let source = v["source"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(source);
        Some(Self {
            title,
            status,
            duration,
            artist: text(&v["artist"], 512),
            album: text(&v["album"], 512),
            position: number(&v["position"])
                .map(|p| if duration > 0. { p.min(duration) } else { p }),
            source: if source.is_empty() {
                "unknown".into()
            } else {
                source.trim().chars().take(80).collect()
            },
            art_url: fallback("art_url", "_amazon_art_url"),
            track_link: fallback("track_link", "_amazon_track_link"),
        })
    }

    pub fn info(&self) -> Value {
        json!({"title":self.title,"artist":self.artist,"album":self.album,"art_url":self.art_url,"track_link":self.track_link,"duration":self.duration as u64})
    }
    pub fn key(&self) -> String {
        let mut key = normalize(&self.title);
        let artist = normalize(&self.artist);
        if !artist.is_empty() {
            key.push('|');
            key.push_str(&artist)
        }
        key
    }
    pub fn blocked(&self, config: &Value) -> bool {
        let haystack = normalize(&format!("{} {} {}", self.title, self.artist, self.album));
        config["privacy_private_session"] == true
            || items(&config["privacy_blocked_keywords"], false)
                .iter()
                .any(|k| haystack.contains(k))
    }
    pub fn corrected(&self, config: &Value) -> Self {
        let mappings = config.get("track_mappings").unwrap_or(config);
        if let Some(map) = mappings.as_object() {
            for key in [self.key(), normalize(&self.title)] {
                if let Some((_, entry)) = map
                    .iter()
                    .find(|(k, v)| normalize(k) == key && v.is_object())
                {
                    let mut merged = json!(self);
                    for field in [
                        "title",
                        "artist",
                        "album",
                        "art_url",
                        "track_link",
                        "duration",
                    ] {
                        if !entry[field].is_null() && entry[field] != "" {
                            merged[field] = entry[field].clone();
                        }
                    }
                    if let Some(track) = Self::from_metadata(&merged, &self.source) {
                        return track;
                    }
                }
            }
        }
        self.clone()
    }
}

fn items(v: &Value, processes: bool) -> Vec<String> {
    let parts: Vec<&str> = match v {
        Value::Array(values) => values.iter().filter_map(Value::as_str).collect(),
        Value::String(s) => s
            .split(|c| c == ',' || c == '\n' || (processes && c == ';'))
            .collect(),
        _ => vec![],
    };
    parts
        .into_iter()
        .map(normalize)
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn game_active(config: &Value, running: &[String]) -> bool {
    fn stem(name: &str) -> String {
        let file = normalize(
            name.trim()
                .trim_matches(['\'', '"'])
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or_default(),
        );
        file.strip_suffix(".exe")
            .or_else(|| file.strip_suffix(".app"))
            .unwrap_or(&file)
            .to_owned()
    }
    config["game_mode_enabled"] == true
        || items(&config["game_mode_processes"], true).iter().any(|p| {
            let name = stem(p);
            !name.is_empty() && running.iter().any(|s| stem(s) == name)
        })
}

pub fn custom_art(config: &Value, names: &[&str]) -> Option<(String, String)> {
    for entry in config["custom_albums"].as_array()? {
        let album = entry["album"].as_str().unwrap_or_default().trim();
        let art = entry["art_url"].as_str().unwrap_or_default().trim();
        let mut aliases = items(&entry["aliases"], false);
        aliases.push(normalize(album));
        if let Some(name) = names
            .iter()
            .find(|n| !n.trim().is_empty() && aliases.contains(&normalize(n)))
            && !art.is_empty()
        {
            let path = std::path::Path::new(art);
            let art = if path.is_relative() && path.exists() {
                std::path::absolute(path)
                    .ok()?
                    .to_string_lossy()
                    .into_owned()
            } else {
                art.to_string()
            };
            return Some((
                if album.is_empty() {
                    normalize(name)
                } else {
                    album.to_owned()
                },
                art,
            ));
        }
    }
    None
}

pub fn scrobble_eligible(elapsed: f64, duration: f64) -> bool {
    elapsed.is_finite()
        && elapsed >= 30.
        && (elapsed >= 240. || (duration.is_finite() && duration > 0. && elapsed >= duration * 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_track() {
        let t=Track::from_metadata(&json!({"status":"found","playback_status":"PAUSED","title":" Song ","artist":" Artist ","position":"500","duration":"180","_amazon_art_url":"https://example.com/art.jpg"}),"native_backend").unwrap();
        assert_eq!(
            json!(t),
            json!({"title":"Song","artist":"Artist","album":"","status":"paused","position":180.0,"duration":180.0,"art_url":"https://example.com/art.jpg","track_link":"","source":"native_backend"})
        );
        assert!(Track::from_metadata(&json!({"artist":"Artist"}), "").is_none());
        assert_eq!(
            Track::from_metadata(&json!({"title":"x"}), "")
                .unwrap()
                .position,
            None
        );
    }
    #[test]
    fn privacy() {
        let t = Track {
            title: "My SECRET Song".into(),
            ..Default::default()
        };
        for c in [
            json!({"privacy_private_session":true}),
            json!({"privacy_blocked_keywords":"Work, Secret\nPodcast"}),
            json!({"privacy_blocked_keywords":["One","SECRET"]}),
        ] {
            assert!(t.blocked(&c))
        }
        assert!(same_field("Straße", "STRASSE"));
    }
    #[test]
    fn games() {
        let c = json!({"game_mode_processes":"Game.exe, C:\\Tools\\OtherGame.exe\nMacGame.app"});
        for p in ["game", "OtherGame.exe", "MacGame"] {
            assert!(game_active(&c, &[p.into()]))
        }
        assert!(!game_active(&c, &["editor".into()]))
    }
    #[test]
    fn mappings() {
        let t = Track {
            title: " Raw   Song ".into(),
            artist: "Artist".into(),
            album: "Original".into(),
            ..Default::default()
        };
        let r=t.corrected(&json!({"track_mappings":{"raw song|artist":{"title":"Fixed","album":"Correct Album"},"raw song":{"title":"wrong"}}}));
        assert_eq!(
            (r.title.as_str(), r.artist.as_str(), r.album.as_str()),
            ("Fixed", "Artist", "Correct Album")
        );
        assert_eq!(
            t.corrected(&json!({"raw song":{"artist":"Found Artist"}}))
                .artist,
            "Found Artist"
        );
    }
    #[test]
    fn albums() {
        let c = json!({"custom_albums":[{"album":"Canonical Album","aliases":"Deluxe Name, Localised Name","art_url":"https://example.com/custom.png"}]});
        assert_eq!(
            custom_art(&c, &[" localised   name "]),
            Some((
                "Canonical Album".into(),
                "https://example.com/custom.png".into()
            ))
        );
    }
    #[test]
    fn thresholds() {
        for (elapsed, duration, expected) in [
            (29.999, 40., false),
            (30., 60., true),
            (30., 180., false),
            (90., 180., true),
            (239.999, 0., false),
            (240., 0., true),
        ] {
            assert_eq!(scrobble_eligible(elapsed, duration), expected)
        }
    }
}
