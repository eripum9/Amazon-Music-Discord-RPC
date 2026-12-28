// MIT License - Copyright (c) 2026 eripum9
//! Cancellable metadata lookup and scrobbling. Callers own task cancellation,
//! privacy transitions, scrobble eligibility, credential storage, and retries.
use amrpc_core::playback::Track;
use md5::{Digest, Md5};
use reqwest::Client;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock, time::Duration};

const LASTFM: &str = "https://ws.audioscrobbler.com/2.0/";
const LISTENBRAINZ: &str = "https://api.listenbrainz.org/1";
const PAGE_SIZE: usize = 5;

fn client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(5))
            .user_agent("AmazonMusicDiscordRPC/6.0")
            .build()
            .expect("HTTP client")
    })
}

fn enabled(config: &Value, key: &str, default: bool) -> bool {
    config.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn credential<'a>(config: &'a Value, key: &str) -> Result<&'a str, String> {
    config
        .get(key)
        .and_then(Value::as_str)
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| format!("missing {key}"))
}

fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn parse_deezer(value: &Value) -> Vec<Track> {
    value["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let album = &item["album"];
            let art = ["cover_xl", "cover_big", "cover_medium"]
                .iter()
                .map(|k| field(album, k))
                .find(|s| !s.is_empty())
                .unwrap_or("");
            Track::from_metadata(
                &json!({"title":field(item,"title"),"artist":field(&item["artist"],"name"),
            "album":field(album,"title"),"art_url":art,"track_link":field(item,"link"),
            "duration":item["duration"]}),
                "deezer",
            )
        })
        .collect()
}

fn parse_itunes(value: &Value, offset: usize) -> Vec<Track> {
    value["results"].as_array().into_iter().flatten().skip(offset).take(PAGE_SIZE).filter_map(|item| {
        Track::from_metadata(&json!({"title":field(item,"trackName"),"artist":field(item,"artistName"),
            "album":field(item,"collectionName"),"art_url":field(item,"artworkUrl100").replace("100x100bb","600x600bb"),
            "track_link":field(item,"trackViewUrl"),"duration":(item["trackTimeMillis"].as_f64().unwrap_or(0.0)/1000.0).round()}), "itunes")
    }).collect()
}

async fn get_json(url: &str, params: &[(&str, String)]) -> Result<Value, String> {
    client()
        .get(url)
        .query(params)
        .send()
        .await
        .map_err(|_| "network request failed".to_string())?
        .error_for_status()
        .map_err(|e| format!("HTTP {}", e.status().map(|s| s.as_u16()).unwrap_or(0)))?
        .json()
        .await
        .map_err(|_| "invalid provider response".into())
}

/// Searches providers in v5 order. Dropping this future cancels outstanding requests.
pub async fn search(query: String, offset: usize, config: Value) -> Result<Vec<Track>, String> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }
    let deezer = enabled(&config, "deezer_lookup_enabled", true);
    let itunes = enabled(&config, "itunes_lookup_enabled", true);
    let mut failed = false;
    if deezer {
        match get_json(
            "https://api.deezer.com/search",
            &[
                ("q", query.clone()),
                ("limit", PAGE_SIZE.to_string()),
                ("index", offset.to_string()),
            ],
        )
        .await
        {
            Ok(data) if data.get("error").is_none() && data["data"].is_array() => {
                let results = parse_deezer(&data);
                if !results.is_empty() {
                    return Ok(results);
                }
            }
            _ => failed = true,
        }
    }
    if itunes && offset < 200 {
        match get_json(
            "https://itunes.apple.com/search",
            &[
                ("term", query),
                ("media", "music".into()),
                (
                    "limit",
                    offset.saturating_add(PAGE_SIZE).min(200).to_string(),
                ),
            ],
        )
        .await
        {
            Ok(data) if data["results"].is_array() => return Ok(parse_itunes(&data, offset)),
            _ => failed = true,
        }
    }
    if failed {
        Err("metadata lookup failed".into())
    } else {
        Ok(vec![])
    }
}

fn lastfm_sign(params: &BTreeMap<String, String>, secret: &str) -> String {
    let mut input = String::new();
    for (key, value) in params {
        input.push_str(key);
        input.push_str(value);
    }
    input.push_str(secret);
    Md5::digest(input.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

async fn lastfm_call(mut params: BTreeMap<String, String>, secret: &str) -> Result<Value, String> {
    params.insert("api_sig".into(), lastfm_sign(&params, secret));
    params.insert("format".into(), "json".into());
    let response = client()
        .post(LASTFM)
        .form(&params)
        .send()
        .await
        .map_err(|_| "Last.fm request failed".to_string())?;
    let status = response.status();
    let body = response.json::<Value>().await.unwrap_or_default();
    lastfm_response(status, body)
}

fn lastfm_response(status: reqwest::StatusCode, body: Value) -> Result<Value, String> {
    if let Some(code) = body.get("error").and_then(Value::as_i64) {
        return Err(match code {
            14 => "Approve access in your browser, then try completing authorization again.".into(),
            4 | 15 => {
                "The Last.fm request token is invalid or expired. Start authorization again.".into()
            }
            9 => "Last.fm session expired. Reconnect in Settings.".into(),
            10 | 13 | 26 => "Last.fm rejected the application's API credentials.".into(),
            _ => format!("Last.fm API error {code}"),
        });
    }
    if !status.is_success() {
        return Err(format!("Last.fm HTTP {}", status.as_u16()));
    }
    if !body.is_object() {
        return Err("Invalid Last.fm response".into());
    }
    Ok(body)
}

/// Requests a Last.fm token and returns (token, authorization URL). Open the URL
/// externally; retain the token in memory and call `lastfm_complete_auth` after approval.
pub async fn lastfm_begin_auth(
    api_key: &str,
    api_secret: &str,
) -> Result<(String, String), String> {
    if api_key.trim().is_empty() || api_secret.trim().is_empty() {
        return Err("missing Last.fm API credentials".into());
    }
    let body = lastfm_call(
        BTreeMap::from([
            ("method".into(), "auth.getToken".into()),
            ("api_key".into(), api_key.into()),
        ]),
        api_secret,
    )
    .await?;
    let token = field(&body, "token");
    if token.is_empty() {
        return Err("invalid Last.fm token response".into());
    }
    let mut url =
        reqwest::Url::parse("https://www.last.fm/api/auth/").map_err(|_| "invalid auth URL")?;
    url.query_pairs_mut()
        .append_pair("api_key", api_key)
        .append_pair("token", token);
    Ok((token.into(), url.into()))
}

/// Exchanges an approved token for (session key, username), without browser readback.
pub async fn lastfm_complete_auth(
    api_key: &str,
    api_secret: &str,
    token: &str,
) -> Result<(String, String), String> {
    if [api_key, api_secret, token]
        .iter()
        .any(|s| s.trim().is_empty())
    {
        return Err("missing Last.fm authentication data".into());
    }
    let body = lastfm_call(
        BTreeMap::from([
            ("method".into(), "auth.getSession".into()),
            ("api_key".into(), api_key.into()),
            ("token".into(), token.into()),
        ]),
        api_secret,
    )
    .await?;
    let session = &body["session"];
    let (key, name) = (field(session, "key"), field(session, "name"));
    if key.is_empty() || name.is_empty() {
        return Err("invalid Last.fm session response".into());
    }
    Ok((key.into(), name.into()))
}

/// Validates a user-supplied ListenBrainz token; returns the associated username.
pub async fn listenbrainz_validate_token(token: &str) -> Result<String, String> {
    if token.trim().is_empty() {
        return Err("missing ListenBrainz token".into());
    }
    let body: Value = client()
        .get(format!("{LISTENBRAINZ}/validate-token"))
        .header(reqwest::header::AUTHORIZATION, format!("Token {token}"))
        .send()
        .await
        .map_err(|_| "ListenBrainz request failed".to_string())?
        .error_for_status()
        .map_err(|e| {
            format!(
                "ListenBrainz HTTP {}",
                e.status().map(|s| s.as_u16()).unwrap_or(0)
            )
        })?
        .json()
        .await
        .map_err(|_| "invalid ListenBrainz response".to_string())?;
    if body["valid"] != true || field(&body, "user_name").is_empty() {
        return Err("invalid ListenBrainz token".into());
    }
    Ok(field(&body, "user_name").into())
}

fn lastfm_submission(
    track: &Track,
    started_secs: u64,
    now_playing: bool,
    config: &Value,
) -> Result<BTreeMap<String, String>, String> {
    let mut p = BTreeMap::from([
        (
            "method".into(),
            if now_playing {
                "track.updateNowPlaying"
            } else {
                "track.scrobble"
            }
            .into(),
        ),
        (
            "api_key".into(),
            credential(config, "lastfm_api_key")?.into(),
        ),
        (
            "sk".into(),
            credential(config, "lastfm_session_key")?.into(),
        ),
        ("track".into(), track.title.clone()),
        ("artist".into(), track.artist.clone()),
    ]);
    if !track.album.is_empty() {
        p.insert("album".into(), track.album.clone());
    }
    if track.duration.is_finite() && track.duration > 0.0 {
        p.insert("duration".into(), (track.duration as u64).to_string());
    }
    if !now_playing {
        p.insert("timestamp".into(), started_secs.to_string());
    }
    Ok(p)
}

fn listenbrainz_payload(track: &Track, started_secs: u64, now_playing: bool) -> Value {
    let mut entry = json!({"track_metadata":{"artist_name":track.artist,"track_name":track.title,"release_name":track.album}});
    if !now_playing {
        entry["listened_at"] = json!(started_secs);
    }
    json!({"listen_type":if now_playing {"playing_now"} else {"single"},"payload":[entry]})
}

async fn submit_lastfm(
    track: &Track,
    started_secs: u64,
    now_playing: bool,
    config: &Value,
) -> Result<(), String> {
    let p = lastfm_submission(track, started_secs, now_playing, config)?;
    let body = lastfm_call(p, credential(config, "lastfm_api_secret")?).await?;
    let entry = if now_playing {
        &body["nowplaying"]
    } else {
        &body["scrobbles"]["scrobble"]
    };
    let entry = entry.as_array().and_then(|a| a.first()).unwrap_or(entry);
    if !entry.is_object() {
        return Err("invalid Last.fm submission response".into());
    }
    let code = &entry["ignoredMessage"]["code"];
    if code.as_str().is_some_and(|s| s != "0") || code.as_i64().is_some_and(|n| n != 0) {
        return Err("Last.fm ignored submission".into());
    }
    Ok(())
}

async fn submit_listenbrainz(
    track: &Track,
    started_secs: u64,
    now_playing: bool,
    config: &Value,
) -> Result<(), String> {
    let token = credential(config, "listenbrainz_token")?;
    client()
        .post(format!("{LISTENBRAINZ}/submit-listens"))
        .header(reqwest::header::AUTHORIZATION, format!("Token {token}"))
        .json(&listenbrainz_payload(track, started_secs, now_playing))
        .send()
        .await
        .map_err(|_| "ListenBrainz request failed".to_string())?
        .error_for_status()
        .map_err(|e| {
            format!(
                "ListenBrainz HTTP {}",
                e.status().map(|s| s.as_u16()).unwrap_or(0)
            )
        })?;
    Ok(())
}

/// Submits to all enabled providers concurrently. An error may mean partial
/// success; callers must not blindly retry both providers after a failure.
pub async fn submit(
    track: Track,
    started_secs: u64,
    now_playing: bool,
    config: Value,
) -> Result<(), String> {
    if track.blocked(&config) {
        return Err("track blocked by privacy settings".into());
    }
    if track.title.trim().is_empty() || track.artist.trim().is_empty() {
        return Err("track title and artist are required".into());
    }
    let lastfm = async {
        if enabled(&config, "lastfm_enabled", false) {
            submit_lastfm(&track, started_secs, now_playing, &config).await
        } else {
            Ok(())
        }
    };
    let listenbrainz = async {
        if enabled(&config, "listenbrainz_enabled", false) {
            submit_listenbrainz(&track, started_secs, now_playing, &config).await
        } else {
            Ok(())
        }
    };
    let (a, b) = tokio::join!(lastfm, listenbrainz);
    match (a, b) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(a), Ok(())) => Err(a),
        (Ok(()), Err(b)) => Err(b),
        (Err(a), Err(b)) => Err(format!("{a}; {b}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_mapping_and_paging() {
        let d = parse_deezer(
            &json!({"data":[{"title":"Song","artist":{"name":"Artist"},"album":{"title":"Album","cover_big":"https://example.com/art"},"duration":120,"link":"https://example.com/song"}]}),
        );
        assert_eq!(
            (&d[0].title, &d[0].artist, &d[0].album),
            (&"Song".into(), &"Artist".into(), &"Album".into())
        );
        assert_eq!(d[0].duration, 120.0);
        let i = parse_itunes(
            &json!({"results":[{"trackName":"Skip"},{"trackName":"Song","artistName":"Artist","trackTimeMillis":120500,"artworkUrl100":"https://example.com/100x100bb.jpg"}]}),
            1,
        );
        assert_eq!(i[0].duration, 121.0);
        assert!(i[0].art_url.contains("600x600bb"));
        assert_eq!(parse_itunes(&json!({"results":[]}), usize::MAX).len(), 0);
    }

    #[test]
    fn lastfm_pending_authorization_survives_http_error_without_echoing_data() {
        let e = lastfm_response(
            reqwest::StatusCode::FORBIDDEN,
            json!({"error":14,"message":"private response"}),
        )
        .unwrap_err();
        assert!(e.contains("browser") && !e.contains("private response"));
        assert!(
            lastfm_response(reqwest::StatusCode::OK, json!({"error":15}))
                .unwrap_err()
                .contains("expired")
        );
        assert!(lastfm_response(reqwest::StatusCode::BAD_GATEWAY, Value::Null).is_err());
    }

    #[test]
    fn signatures_and_submission_shapes() {
        let p = BTreeMap::from([("a".into(), "bc".into())]);
        assert_eq!(lastfm_sign(&p, ""), "900150983cd24fb0d6963f7d28e17f72");
        let track = Track {
            title: "Title".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            duration: 120.0,
            ..Default::default()
        };
        let config = json!({"lastfm_api_key":"key","lastfm_session_key":"session"});
        let playing = lastfm_submission(&track, 123, true, &config).unwrap();
        assert_eq!(playing["method"], "track.updateNowPlaying");
        assert!(!playing.contains_key("timestamp"));
        assert_eq!(
            lastfm_submission(&track, 123, false, &config).unwrap()["timestamp"],
            "123"
        );
        assert!(
            listenbrainz_payload(&track, 123, true)["payload"][0]
                .get("listened_at")
                .is_none()
        );
        assert_eq!(
            listenbrainz_payload(&track, 123, false)["payload"][0]["listened_at"],
            123
        );
    }

    #[tokio::test]
    async fn privacy_and_invalid_input_do_not_call_providers() {
        let track = Track {
            title: "Title".into(),
            artist: "Artist".into(),
            ..Default::default()
        };
        assert!(
            submit(
                track.clone(),
                1,
                false,
                json!({"privacy_private_session":true,"lastfm_enabled":true})
            )
            .await
            .is_err()
        );
        assert!(submit(Track::default(), 1, false, json!({})).await.is_err());
        assert!(submit(track, 1, false, json!({})).await.is_ok());
        assert!(search("".into(), 0, json!({})).await.unwrap().is_empty());
    }
}
