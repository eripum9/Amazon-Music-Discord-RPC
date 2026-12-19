// MIT License - Copyright (c) 2026 eripum9
use super::*;

fn sample() -> Presence {
    Presence {
        track: Track {
            title: "Song".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            status: "playing".into(),
            ..Track::default()
        },
        start_ms: None,
        config: json!({}),
    }
}

#[test]
fn v5_status_modes_and_text_fallbacks() {
    let mut p = sample();
    for (mode, display, details, state) in [
        ("application", 0, "Song", "by Artist"),
        ("artist", 1, "Song", "Artist"),
        ("album", 1, "Song by Artist", "Album"),
        ("track", 2, "Song", "by Artist"),
        ("invalid", 1, "Song", "Artist"),
    ] {
        p.config = json!({"discord_status_display": mode});
        let a = activity(&p).unwrap();
        assert_eq!(a["status_display_type"], display);
        assert_eq!(a["details"], details);
        assert_eq!(a["state"], state);
    }
    for artist in ["", "Unknown", "Unknown Artist", "N/A", "None"] {
        p.track.artist = artist.into();
        for mode in ["application", "artist", "album", "track"] {
            p.config = json!({"discord_status_display": mode});
            let a = activity(&p).unwrap();
            assert_eq!(a["status_display_type"], 0);
            assert_eq!(a["state"], "Unknown Artist");
        }
    }
    p.track.artist = "A".into();
    for mode in ["application", "album", "track"] {
        p.config = json!({"discord_status_display": mode});
        let a = activity(&p).unwrap();
        if mode == "album" {
            assert_eq!(a["details"], "Song by A");
        } else {
            assert_eq!(a["state"], "by A");
        }
    }
    p.track.title = "A".into();
    p.track.artist = "B".repeat(200);
    p.track.album.clear();
    p.config = json!({"discord_status_display": "album"});
    let a = activity(&p).unwrap();
    assert!(a["details"].as_str().unwrap().starts_with("Track: A by "));
    assert_eq!(a["details"].as_str().unwrap().chars().count(), 128);
    assert_eq!(a["state"], "B".repeat(128));
    p.track.album = "Z".into();
    assert_eq!(activity(&p).unwrap()["assets"]["large_text"], "Album: Z");
    p.track.album.clear();
    assert_eq!(activity(&p).unwrap()["assets"]["large_text"], "Track: A");
}

#[tokio::test(start_paused = true)]
async fn identical_activity_keepalive_then_clear_and_republish() {
    let (tx, mut rx) = watch::channel(Some(sample()));
    let (connected, _) = watch::channel(Connection::Disconnected);
    let (client, mut peer) = tokio::io::duplex(8192);
    let task =
        tokio::spawn(async move { session(client, &mut rx, &connected, DEFAULT_CLIENT_ID).await });
    read_frame(&mut peer).await.unwrap();
    write_frame(&mut peer, 1, br#"{"evt":"READY"}"#)
        .await
        .unwrap();
    let (_, bytes) = read_frame(&mut peer).await.unwrap();
    let first: Value = serde_json::from_slice(&bytes).unwrap();
    let ack = json!({"cmd":"SET_ACTIVITY","nonce":first["nonce"]});
    write_frame(&mut peer, 1, ack.to_string().as_bytes())
        .await
        .unwrap();
    tx.send(Some(sample())).unwrap();
    assert!(
        timeout(KEEPALIVE - Duration::from_secs(1), read_frame(&mut peer))
            .await
            .is_err()
    );
    let (_, bytes) = read_frame(&mut peer).await.unwrap();
    let refresh: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(refresh["args"]["activity"], first["args"]["activity"]);
    let ack = json!({"cmd":"SET_ACTIVITY","nonce":refresh["nonce"]});
    write_frame(&mut peer, 1, ack.to_string().as_bytes())
        .await
        .unwrap();
    tx.send(None).unwrap();
    let (_, bytes) = read_frame(&mut peer).await.unwrap();
    let clear: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(clear["args"]["activity"].is_null());
    let ack = json!({"cmd":"SET_ACTIVITY","nonce":clear["nonce"]});
    write_frame(&mut peer, 1, ack.to_string().as_bytes())
        .await
        .unwrap();
    tx.send(Some(sample())).unwrap();
    let (_, bytes) = read_frame(&mut peer).await.unwrap();
    let republished: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(republished["args"]["activity"], first["args"]["activity"]);
    drop(tx);
    assert!(task.await.unwrap().is_ok());
}

#[cfg(windows)]
mod windows_pipe {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};

    static NEXT_PIPE: AtomicU64 = AtomicU64::new(0);

    async fn pair() -> (
        NamedPipeServer,
        tokio::net::windows::named_pipe::NamedPipeClient,
    ) {
        let path = format!(
            r"\\.\pipe\amrpc-test-{}-{}",
            std::process::id(),
            NEXT_PIPE.fetch_add(1, Ordering::Relaxed)
        );
        let server = ServerOptions::new()
            .first_pipe_instance(true)
            .create(&path)
            .unwrap();
        let client = ClientOptions::new().open(&path).unwrap();
        timeout(Duration::from_secs(2), server.connect())
            .await
            .unwrap()
            .unwrap();
        (server, client)
    }

    async fn frame(server: &mut NamedPipeServer) -> (u32, Value) {
        let (op, body) = timeout(Duration::from_secs(3), read_frame(server))
            .await
            .unwrap()
            .unwrap();
        (op, serde_json::from_slice(&body).unwrap())
    }

    async fn ready(server: &mut NamedPipeServer) {
        let (op, handshake) = frame(server).await;
        assert_eq!(op, 0);
        assert_eq!(handshake, json!({"v": 1, "client_id": DEFAULT_CLIENT_ID}));
        write_frame(server, 1, br#"{"cmd":"DISPATCH","evt":"READY"}"#)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn rejection_clears_and_new_session_republishes_identical_activity() {
        let (tx, mut rx) = watch::channel(Some(sample()));
        let (connected, state) = watch::channel(Connection::Disconnected);
        let (mut peer, client) = pair().await;
        let task = tokio::spawn(async move {
            let result = session(client, &mut rx, &connected, DEFAULT_CLIENT_ID).await;
            (result, rx, connected)
        });
        ready(&mut peer).await;
        let (op, update) = frame(&mut peer).await;
        assert_eq!(op, 1);
        assert_eq!(update["cmd"], "SET_ACTIVITY");
        assert_eq!(update["args"]["activity"]["details"], "Song");
        let error = json!({"cmd":"SET_ACTIVITY","evt":"ERROR","nonce":update["nonce"],"data":{"code":4000}});
        write_frame(&mut peer, 1, error.to_string().as_bytes())
            .await
            .unwrap();
        let (_, clear) = frame(&mut peer).await;
        assert!(clear["args"]["activity"].is_null());
        assert_ne!(clear["nonce"], update["nonce"]);
        let (result, mut rx, connected) = task.await.unwrap();
        assert!(result.unwrap_err().to_string().contains("4000"));
        assert_eq!(*state.borrow(), Connection::Disconnected);
        drop(peer);

        let (mut peer, client) = pair().await;
        let task =
            tokio::spawn(
                async move { session(client, &mut rx, &connected, DEFAULT_CLIENT_ID).await },
            );
        ready(&mut peer).await;
        let (_, republished) = frame(&mut peer).await;
        assert_eq!(republished["args"]["activity"], update["args"]["activity"]);
        drop(tx);
        let (_, clear) = frame(&mut peer).await;
        assert!(clear["args"]["activity"].is_null());
        assert!(task.await.unwrap().is_ok());
    }

    #[tokio::test]
    async fn peer_close_disconnects_session() {
        let (tx, mut rx) = watch::channel(Some(sample()));
        let (connected, state) = watch::channel(Connection::Disconnected);
        let (mut peer, client) = pair().await;
        let task =
            tokio::spawn(
                async move { session(client, &mut rx, &connected, DEFAULT_CLIENT_ID).await },
            );
        ready(&mut peer).await;
        frame(&mut peer).await;
        drop(peer);
        assert!(
            timeout(Duration::from_secs(3), task)
                .await
                .unwrap()
                .unwrap()
                .is_err()
        );
        assert_eq!(*state.borrow(), Connection::Disconnected);
        drop(tx);
    }
}
