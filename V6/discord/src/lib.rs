// MIT License - Copyright (c) 2026 eripum9
//! Discord desktop IPC. The caller supplies the latest track, configuration and
//! playback start in Unix milliseconds; `None` clears the current activity.
//! For a paused track the caller must periodically recompute the start from
//! the current wall clock minus the frozen position, as the v5 runtime does.
//! The caller may supply a resolved Deezer URL as `config.deezer_track_link`.
use amrpc_core::playback::Track;
use serde_json::{Value, json};
use std::io;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep, timeout};

const DEFAULT_CLIENT_ID: &str = "1479925587697995857";
const PAUSE_ICON: &str = "https://raw.githubusercontent.com/eripum9/Amazon-Music-Discord-RPC/master/Images/pause_icon.png";
const MAX_FRAME: usize = 1024 * 1024;
const SETTLE: Duration = Duration::from_millis(350);
const MIN_UPDATE_INTERVAL: Duration = Duration::from_secs(4);
const KEEPALIVE: Duration = Duration::from_secs(60);
const IO_TIMEOUT: Duration = Duration::from_secs(2);
const ACK_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Connection {
    #[default]
    Disconnected,
    Ready,
    AwaitingReply,
    Acknowledged,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Presence {
    pub track: Track,
    pub start_ms: Option<u64>,
    pub config: Value,
}

fn client_id(presence: Option<&Presence>) -> String {
    let c = presence.map(|p| &p.config);
    c.filter(|c| c["use_custom_client_id"] == true)
        .and_then(|c| c["discord_client_id"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_CLIENT_ID)
        .to_owned()
}

fn text(value: &str, fallback: &str, label: &str) -> String {
    let value = value.trim();
    let value = if value.is_empty() {
        fallback.to_owned()
    } else if value.chars().count() == 1 {
        format!("{label}: {value}")
    } else {
        value.to_owned()
    };
    value.chars().take(128).collect()
}

fn encode_path(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn buttons(p: &Presence) -> Vec<Value> {
    let c = &p.config;
    if c["song_link_enabled"].as_bool() == Some(false) {
        return vec![];
    }
    let provider = c["song_link_provider"].as_str().unwrap_or("amazon");
    if provider == "deezer" {
        // The resolver can supply a Deezer URL explicitly. Track.track_link is
        // normally Amazon metadata, so never mislabel it as a Deezer URL.
        let link = c["deezer_track_link"].as_str().unwrap_or("");
        if ["https://www.deezer.com/", "https://deezer.com/"]
            .iter()
            .any(|prefix| link.starts_with(prefix))
        {
            return vec![json!({"label":"Listen on Deezer", "url":link})];
        }
        return vec![];
    }
    let region = c["amazon_music_link_region"]
        .as_str()
        .unwrap_or("com")
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    let regions = [
        "com", "de", "co.uk", "fr", "it", "es", "co.jp", "ca", "com.au", "com.br", "com.mx",
    ];
    let region = if regions.contains(&region.as_str()) {
        region.as_str()
    } else {
        "com"
    };
    let query = format!("{} {}", p.track.title.trim(), p.track.artist.trim())
        .trim()
        .to_owned();
    let link = if regions.iter().any(|r| {
        p.track
            .track_link
            .starts_with(&format!("https://music.amazon.{r}/"))
    }) {
        p.track.track_link.clone()
    } else if !query.is_empty() {
        format!(
            "https://music.amazon.{region}/search/{}",
            encode_path(&query)
        )
    } else {
        String::new()
    };
    if link.is_empty() {
        vec![]
    } else {
        vec![json!({"label":"Listen on Amazon Music", "url":link})]
    }
}

fn activity(p: &Presence) -> Option<Value> {
    let t = &p.track;
    if t.blocked(&p.config)
        || (t.status.eq_ignore_ascii_case("paused") && p.config["show_paused"] == false)
    {
        return None;
    }
    let artist = t.artist.trim();
    let known =
        !["", "unknown", "unknown artist", "n/a", "none"].contains(&artist.to_lowercase().as_str());
    let title = text(&t.title, "Unknown Title", "Track");
    let artist_text = text(if known { artist } else { "" }, "Unknown Artist", "Artist");
    let by_artist = if known {
        format!("by {artist}")
    } else {
        String::new()
    };
    let mode = if known {
        p.config["discord_status_display"]
            .as_str()
            .unwrap_or("artist")
            .trim()
            .to_ascii_lowercase()
    } else {
        "application".into()
    };
    let (details, state, display) = match mode.as_str() {
        "album" => (
            text(&format!("{title} by {artist}"), &title, "Track"),
            text(&t.album, &artist_text, "Album"),
            1,
        ),
        "track" => (
            title.clone(),
            text(&by_artist, "Unknown Artist", "Artist"),
            2,
        ),
        "application" => (
            title.clone(),
            text(&by_artist, "Unknown Artist", "Artist"),
            0,
        ),
        _ => (title.clone(), artist_text, 1),
    };
    let art_text = if !t.album.trim().is_empty() {
        text(&t.album, "Unknown Album", "Album")
    } else {
        text(&t.title, "Unknown Album", "Track")
    };
    let mut assets = json!({"large_text":art_text});
    if !t.art_url.is_empty() {
        assets["large_image"] = json!(t.art_url);
    }
    if t.status.eq_ignore_ascii_case("paused") {
        assets["small_image"] = json!(PAUSE_ICON);
        assets["small_text"] = json!("Paused");
    }
    let mut a = json!({"type":2,"details":details,"state":state,"status_display_type":display,"assets":assets,"instance":true,"buttons":buttons(p)});
    if let Some(start) = p.start_ms.filter(|s| *s > 0) {
        let mut timestamps = json!({"start":start});
        if t.duration.is_finite() && t.duration > 0.0 {
            let duration = (t.duration * 1000.0) as u64;
            timestamps["end"] = json!(start.saturating_add(duration));
        }
        a["timestamps"] = timestamps;
    }
    Some(a)
}

async fn write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    op: u32,
    body: &[u8],
) -> io::Result<()> {
    let len = u32::try_from(body.len()).map_err(|_| io::ErrorKind::InvalidData)?;
    let mut frame = Vec::with_capacity(body.len() + 8);
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(body);
    timeout(IO_TIMEOUT, writer.write_all(&frame))
        .await
        .map_err(|_| io::ErrorKind::TimedOut)?
}

async fn read_frame<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<(u32, Vec<u8>)> {
    let mut header = [0; 8];
    reader.read_exact(&mut header).await?;
    let op = u32::from_le_bytes(header[..4].try_into().unwrap());
    let len = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
    if len > MAX_FRAME {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut body = vec![0; len];
    reader.read_exact(&mut body).await?;
    Ok((op, body))
}

async fn send_activity<W: AsyncWrite + Unpin>(
    writer: &mut W,
    activity: Option<&Value>,
    nonce: &mut u64,
) -> io::Result<()> {
    *nonce = nonce.wrapping_add(1);
    let body = json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":activity},"nonce":nonce.to_string()});
    write_frame(writer, 1, body.to_string().as_bytes()).await
}

// The reader task owns all reads, so selecting on watch updates cannot cancel
// a partially read frame and desynchronise the byte stream.
async fn session<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
    stream: S,
    rx: &mut watch::Receiver<Option<Presence>>,
    connected: &watch::Sender<Connection>,
    id: &str,
) -> io::Result<()> {
    let (mut reader, mut writer) = tokio::io::split(stream);
    write_frame(
        &mut writer,
        0,
        json!({"v":1,"client_id":id}).to_string().as_bytes(),
    )
    .await?;
    let (op, body) = timeout(IO_TIMEOUT, read_frame(&mut reader))
        .await
        .map_err(|_| io::ErrorKind::TimedOut)??;
    let ready: Value = serde_json::from_slice(&body).map_err(|_| io::ErrorKind::InvalidData)?;
    if op != 1 || ready["evt"] != "READY" {
        return Err(io::ErrorKind::ConnectionRefused.into());
    }
    let _ = connected.send(Connection::Ready);
    let (tx, mut frames) = mpsc::channel(8);
    let reader_task = tokio::spawn(async move {
        loop {
            let frame = read_frame(&mut reader).await;
            let done = frame.is_err();
            if tx.send(frame).await.is_err() || done {
                break;
            }
        }
    });
    let mut nonce = 0;
    let result = session_loop(&mut writer, rx, &mut frames, id, connected, &mut nonce).await;
    reader_task.abort();
    let _ = connected.send(Connection::Disconnected);
    if result.is_err() {
        let _ = send_activity(&mut writer, None, &mut nonce).await;
    }
    result
}

async fn session_loop<W: AsyncWrite + Unpin>(
    writer: &mut W,
    rx: &mut watch::Receiver<Option<Presence>>,
    frames: &mut mpsc::Receiver<io::Result<(u32, Vec<u8>)>>,
    id: &str,
    connected: &watch::Sender<Connection>,
    nonce: &mut u64,
) -> io::Result<()> {
    let mut last = None;
    let mut next_allowed = Instant::now();
    let mut refresh = Instant::now();
    let mut settle = None;
    let mut pending = None;
    loop {
        if rx.has_changed().is_err() {
            let _ = send_activity(writer, None, nonce).await;
            return Ok(());
        }
        let current = rx.borrow_and_update().clone();
        if current.as_ref().is_some_and(|p| client_id(Some(p)) != id) {
            if last.is_some() {
                send_activity(writer, None, nonce).await?;
            }
            return Ok(());
        }
        let desired = current.as_ref().and_then(activity);
        let now = Instant::now();
        // Keep exactly one outstanding update. The watch channel is the queue:
        // once Discord replies, publish only the newest complete activity.
        let mut wake = None;
        if desired.is_none() {
            settle = None;
            if last.take().is_some() {
                // A privacy clear supersedes even an unacknowledged update.
                send_activity(writer, None, nonce).await?;
                pending = Some(Instant::now() + ACK_TIMEOUT);
            }
        } else {
            let due = if desired != last {
                // A fixed deadline lets SMTC and artwork arrive together without
                // repeated position changes postponing the update indefinitely.
                *settle.get_or_insert((now + SETTLE).max(next_allowed))
            } else {
                settle = None;
                refresh
            };
            if pending.is_none() {
                if now >= due {
                    send_activity(writer, desired.as_ref(), nonce).await?;
                    last = desired;
                    settle = None;
                    let sent = Instant::now();
                    pending = Some(sent + ACK_TIMEOUT);
                    next_allowed = sent + MIN_UPDATE_INTERVAL;
                    refresh = sent + KEEPALIVE;
                } else {
                    wake = Some(due);
                }
            }
        }
        let status = if pending.is_some() {
            Connection::AwaitingReply
        } else if last.is_some() {
            Connection::Acknowledged
        } else {
            Connection::Ready
        };
        connected.send_if_modified(|old| {
            let changed = *old != status;
            *old = status;
            changed
        });
        let deadline = pending.or(wake);
        tokio::select! {
            changed = rx.changed() => {
                if changed.is_err() {
                    let _ = send_activity(writer, None, nonce).await;
                    return Ok(());
                }
            }
            frame = frames.recv() => match frame {
                Some(Ok((3, body))) => write_frame(writer, 4, &body).await?,
                Some(Ok((2, _))) | None => return Err(io::ErrorKind::ConnectionReset.into()),
                Some(Ok((1, body))) => {
                    let response: Value = serde_json::from_slice(&body).map_err(|_| io::ErrorKind::InvalidData)?;
                    let reply = response["nonce"].as_str().and_then(|s| s.parse::<u64>().ok());
                    if response["evt"] == "ERROR" && (reply.is_none() || reply == Some(*nonce)) {
                        let code = response["data"]["code"].as_i64().unwrap_or_default();
                        return Err(io::Error::other(format!("Discord rejected activity (code {code})")));
                    }
                    if response["cmd"] == "SET_ACTIVITY" && reply == Some(*nonce) {
                        pending = None;
                    }
                }
                Some(Ok(_)) => {},
                Some(Err(e)) => return Err(e),
            },
            _ = tokio::time::sleep_until(deadline.unwrap_or(now)), if deadline.is_some() => {
                if pending.is_some() {
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "Discord did not acknowledge SET_ACTIVITY"));
                }
            }
        }
    }
}

/// Publish the newest presence to Discord. Closing `rx` clears and shuts down.
/// On Windows this probes Discord's ten standard local named pipes; connection
/// retries are bounded and do not log track data or configuration.
pub async fn run(
    mut rx: watch::Receiver<Option<Presence>>,
    connected: watch::Sender<Connection>,
    report: impl Fn(&str),
) {
    let _ = connected.send(Connection::Disconnected);
    let mut delay = Duration::from_secs(3);
    loop {
        if rx.has_changed().is_err() {
            break;
        }
        let id = client_id(rx.borrow().as_ref());
        #[cfg(windows)]
        {
            let mut restart = false;
            for index in 0..10 {
                let path = format!(r"\\.\pipe\discord-ipc-{index}");
                if let Ok(pipe) = tokio::net::windows::named_pipe::ClientOptions::new().open(path) {
                    let started = Instant::now();
                    match session(pipe, &mut rx, &connected, &id).await {
                        Ok(()) => {
                            delay = Duration::from_secs(3);
                            restart = true;
                            break;
                        }
                        Err(e) => match e.kind() {
                            io::ErrorKind::TimedOut => {
                                if e.get_ref().is_some() {
                                    report(
                                        "Discord did not acknowledge activity within 10s; reconnecting.",
                                    )
                                } else {
                                    report("Discord handshake or write timed out; reconnecting.")
                                }
                            }
                            io::ErrorKind::ConnectionRefused => {
                                report("Discord handshake rejected.")
                            }
                            io::ErrorKind::Other
                                if e.to_string().starts_with("Discord rejected activity") =>
                            {
                                report(&e.to_string())
                            }
                            _ => report("IPC disconnected; reconnecting."),
                        },
                    }
                    if started.elapsed() >= ACK_TIMEOUT {
                        delay = Duration::from_secs(3);
                    }
                    if rx.has_changed().is_err() {
                        let _ = connected.send(Connection::Disconnected);
                        return;
                    }
                }
            }
            if restart {
                continue;
            }
        }
        #[cfg(not(windows))]
        let _ = &id;
        let _ = connected.send(Connection::Disconnected);
        let retry = sleep(delay);
        tokio::pin!(retry);
        loop {
            tokio::select! {
                _ = &mut retry => break,
                result = rx.changed() => if result.is_err() { let _ = connected.send(Connection::Disconnected); return; },
            }
        }
        delay = delay.mul_f32(1.5).min(Duration::from_secs(60));
    }
    let _ = connected.send(Connection::Disconnected);
}

#[cfg(test)]
mod regression_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::DuplexStream;

    fn presence() -> Presence {
        Presence {
            track: Track {
                title: "Song".into(),
                artist: "Artist".into(),
                album: "Album".into(),
                status: "playing".into(),
                duration: 180.0,
                track_link: "https://music.amazon.com/tracks/a".into(),
                ..Track::default()
            },
            start_ms: Some(1_000_000),
            config: json!({}),
        }
    }

    async fn receive(stream: &mut DuplexStream) -> Value {
        let (op, bytes) = timeout(Duration::from_secs(2), read_frame(stream))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(op, 1);
        serde_json::from_slice(&bytes).unwrap()
    }

    async fn start(
        p: Presence,
    ) -> (
        watch::Sender<Option<Presence>>,
        watch::Receiver<Connection>,
        DuplexStream,
        tokio::task::JoinHandle<io::Result<()>>,
    ) {
        let (tx, mut rx) = watch::channel(Some(p));
        let (conn_tx, conn_rx) = watch::channel(Connection::Disconnected);
        let (client, mut server) = tokio::io::duplex(8192);
        let task =
            tokio::spawn(
                async move { session(client, &mut rx, &conn_tx, DEFAULT_CLIENT_ID).await },
            );
        let (op, bytes) = read_frame(&mut server).await.unwrap();
        assert_eq!(op, 0);
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).unwrap(),
            json!({"v":1,"client_id":DEFAULT_CLIENT_ID})
        );
        write_frame(&mut server, 1, br#"{"cmd":"DISPATCH","evt":"READY"}"#)
            .await
            .unwrap();
        (tx, conn_rx, server, task)
    }

    #[test]
    fn no_mislabeled_provider_or_spoofed_host() {
        let mut p = presence();
        for link in [
            "https://music.amazon.com.evil.example/test",
            "https://music.amazon.com@evil.example/song",
            "https://www.deezer.com/track/1",
        ] {
            p.track.track_link = link.into();
            assert!(
                buttons(&p)[0]["url"]
                    .as_str()
                    .unwrap()
                    .starts_with("https://music.amazon.com/search/")
            );
        }
    }

    #[test]
    fn activity_fields_and_privacy() {
        let mut p = presence();
        p.track.title = "X".into();
        p.track.artist = "A".into();
        p.config = json!({"discord_status_display":"album"});
        let a = activity(&p).unwrap();
        assert_eq!(a["details"], "Track: X by A");
        assert_eq!(a["state"], "Album");
        assert_eq!(a["timestamps"], json!({"start":1_000_000,"end":1_180_000}));
        p.track.status = "paused".into();
        assert_eq!(activity(&p).unwrap()["assets"]["small_text"], "Paused");
        p.config["show_paused"] = json!(false);
        assert!(activity(&p).is_none());
        p.config = json!({"privacy_private_session":true});
        assert!(activity(&p).is_none());
    }

    #[test]
    fn link_settings_and_unknown_artist() {
        let mut p = presence();
        p.track.artist = "unknown".into();
        p.track.track_link.clear();
        p.config = json!({"discord_status_display":"track", "amazon_music_link_region":"de"});
        let a = activity(&p).unwrap();
        assert_eq!(a["status_display_type"], 0);
        assert_eq!(a["state"], "Unknown Artist");
        assert_eq!(
            a["buttons"][0]["url"],
            "https://music.amazon.de/search/Song%20unknown"
        );
        p.config["song_link_provider"] = json!("deezer");
        assert!(buttons(&p).is_empty());
        p.config["deezer_track_link"] = json!("https://www.deezer.com/track/1");
        assert_eq!(buttons(&p)[0]["label"], "Listen on Deezer");
        p.config["song_link_enabled"] = json!(false);
        assert!(buttons(&p).is_empty());
    }

    async fn acknowledge(server: &mut DuplexStream, request: &Value) {
        let reply = json!({"cmd":"SET_ACTIVITY","evt":null,"nonce":request["nonce"]});
        write_frame(server, 1, reply.to_string().as_bytes())
            .await
            .unwrap();
    }

    async fn quiet(server: &mut DuplexStream, duration: Duration) {
        assert!(timeout(duration, read_frame(server)).await.is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn privacy_supersedes_in_flight_update_and_cancels_queued_song() {
        let (tx, mut connected, mut server, task) = start(presence()).await;
        let first = receive(&mut server).await;
        connected.changed().await.unwrap();
        assert_eq!(*connected.borrow(), Connection::AwaitingReply);
        let mut next = presence();
        next.track.title = "Never published".into();
        tx.send(Some(next)).unwrap();
        quiet(&mut server, Duration::from_secs(1)).await;
        tx.send(None).unwrap();
        let cleared = receive(&mut server).await;
        assert!(cleared["args"]["activity"].is_null());
        acknowledge(&mut server, &first).await;
        acknowledge(&mut server, &cleared).await;
        quiet(&mut server, ACK_TIMEOUT + KEEPALIVE).await;
        tx.send(Some(presence())).unwrap();
        assert!(receive(&mut server).await["args"]["activity"].is_object());
        drop(tx);
        assert!(receive(&mut server).await["args"]["activity"].is_null());
        assert!(task.await.unwrap().is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn delayed_ack_coalesces_skips_and_artwork_without_clearing() {
        let mut p = presence();
        p.track.title = "CHERRY BOMB".into();
        let (tx, connected, mut server, task) = start(p.clone()).await;
        let first = receive(&mut server).await;
        for title in ["Skipped", "Whoville"] {
            p.track.title = title.into();
            p.track.track_link = format!("https://music.amazon.com/tracks/{title}");
            tx.send(Some(p.clone())).unwrap();
            quiet(&mut server, Duration::from_secs(4)).await;
        }
        p.track.art_url = "https://m.media-amazon.com/cover.jpg".into();
        tx.send(Some(p.clone())).unwrap();
        acknowledge(&mut server, &first).await;
        let latest = receive(&mut server).await;
        let a = &latest["args"]["activity"];
        assert_eq!(a["details"], "Whoville");
        assert_eq!(a["assets"]["large_image"], p.track.art_url);
        assert_eq!(a["buttons"][0]["url"], p.track.track_link);
        quiet(&mut server, Duration::from_secs(4)).await;
        acknowledge(&mut server, &latest).await;
        p.track.position = Some(10.);
        tx.send(Some(p)).unwrap();
        quiet(&mut server, ACK_TIMEOUT).await;
        assert_eq!(*connected.borrow(), Connection::Acknowledged);
        drop(tx);
        assert!(receive(&mut server).await["args"]["activity"].is_null());
        assert!(task.await.unwrap().is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn initial_enrichment_and_rapid_timestamp_updates_are_bounded() {
        let mut p = presence();
        let (tx, _, mut server, task) = start(p.clone()).await;
        quiet(&mut server, SETTLE / 2).await;
        p.track.art_url = "https://m.media-amazon.com/art.jpg".into();
        tx.send(Some(p.clone())).unwrap();
        let first = receive(&mut server).await;
        assert_eq!(
            first["args"]["activity"]["assets"]["large_image"],
            p.track.art_url
        );
        acknowledge(&mut server, &first).await;
        for i in 1..=7 {
            p.start_ms = Some(1_000_000 + i * 1000);
            tx.send(Some(p.clone())).unwrap();
            quiet(&mut server, Duration::from_millis(500)).await;
        }
        let latest = receive(&mut server).await;
        assert_eq!(latest["args"]["activity"]["timestamps"]["start"], 1_007_000);
        drop(tx);
        assert!(task.await.unwrap().is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn silent_pipe_times_out_and_clears_even_with_old_ack() {
        let (tx, mut connected, mut server, task) = start(presence()).await;
        let first = receive(&mut server).await;
        acknowledge(&mut server, &first).await;
        let mut next = presence();
        next.track.title = "Next".into();
        tx.send(Some(next)).unwrap();
        quiet(&mut server, MIN_UPDATE_INTERVAL / 2 + SETTLE).await;
        let latest = receive(&mut server).await;
        assert_ne!(first["nonce"], latest["nonce"]);
        acknowledge(&mut server, &first).await;
        connected
            .wait_for(|b| *b == Connection::Disconnected)
            .await
            .unwrap();
        assert_eq!(
            task.await.unwrap().unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        let clear = receive(&mut server).await;
        assert_ne!(clear["nonce"], first["nonce"]);
        assert!(clear["args"]["activity"].is_null());
    }

    #[tokio::test]
    async fn ping_and_disconnect() {
        let (tx, _connected, mut server, task) = start(presence()).await;
        receive(&mut server).await;
        write_frame(&mut server, 3, b"ping").await.unwrap();
        assert_eq!(
            read_frame(&mut server).await.unwrap(),
            (4, b"ping".to_vec())
        );
        drop(server);
        assert!(task.await.unwrap().is_err());
        drop(tx);
    }

    #[tokio::test]
    async fn custom_client_change_clears_before_reconnect() {
        let p = presence();
        let (tx, _connected, mut server, task) = start(p.clone()).await;
        receive(&mut server).await;
        let mut next = p;
        next.config = json!({"use_custom_client_id":true,"discord_client_id":"123"});
        tx.send(Some(next)).unwrap();
        assert!(receive(&mut server).await["args"]["activity"].is_null());
        assert!(task.await.unwrap().is_ok());
    }

    #[tokio::test]
    async fn rejects_invalid_handshake() {
        let (tx, mut rx) = watch::channel(Some(presence()));
        let (connected, state) = watch::channel(Connection::Disconnected);
        let (client, mut server) = tokio::io::duplex(8192);
        let task =
            tokio::spawn(
                async move { session(client, &mut rx, &connected, DEFAULT_CLIENT_ID).await },
            );
        read_frame(&mut server).await.unwrap();
        write_frame(&mut server, 1, br#"{"evt":"ERROR"}"#)
            .await
            .unwrap();
        assert!(task.await.unwrap().is_err());
        assert_eq!(*state.borrow(), Connection::Disconnected);
        drop(tx);
    }
}
