// MIT License - Copyright (c) 2026 eripum9
use super::*;
use crate::{State, bridge};
use std::sync::{Arc, RwLock};
use tokio::sync::oneshot;

struct Fixture {
    app: App,
    media: watch::Sender<Option<Track>>,
    cdp: watch::Sender<Option<Track>>,
    presence: watch::Receiver<Option<Presence>>,
    policy: watch::Receiver<Value>,
    notifications: watch::Receiver<bool>,
    pending: mpsc::UnboundedReceiver<oneshot::Receiver<()>>,
    task: tokio::task::JoinHandle<()>,
    _dir: tempfile::TempDir,
}

impl Fixture {
    fn new(scrobble: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().to_owned();
        let store = Arc::new(amrpc_config::Store::open(profile.clone()).unwrap());
        let cfg = store
            .update(
                0,
                json!({
                    "amazon_devtools_enabled":true, "amazon_devtools_auto_launch":true,
                    "notification_enrichment_enabled":true, "listenbrainz_enabled":scrobble,
                    "deezer_lookup_enabled":false, "itunes_lookup_enabled":false,
                    "show_paused":false, "privacy_blocked_keywords":"blocked"
                }),
            )
            .unwrap();
        if scrobble {
            store
                .set_secret("listenbrainz_token", "fixture-token")
                .unwrap();
        }
        let (commands, rx) = mpsc::channel(16);
        let app = Arc::new(State {
            profile,
            store,
            commands,
            preview: false,
            public: RwLock::new(cfg),
            search: watch::channel(0).0,
            snapshot: Default::default(),
            auth: Default::default(),
            log: Default::default(),
            writes: Default::default(),
        });
        let (media, media_rx) = watch::channel(None);
        let (cdp, cdp_rx) = watch::channel(None);
        let (presence_tx, presence) = watch::channel(None);
        let (prefs, policy) = watch::channel(Value::Null);
        let (notify, notifications) = watch::channel(false);
        let channels = PlaybackChannels {
            media: media_rx,
            cdp: cdp_rx,
            presence: presence_tx,
            prefs,
            notify,
            connected: watch::channel(Connection::Ready).1,
            health: watch::channel("Found".into()).1,
        };
        // A dropped sender proves that a pending submission was actually cancelled.
        let (started, pending) = mpsc::unbounded_channel();
        let task = tokio::spawn(playback_loop(
            app.clone(),
            rx,
            channels,
            move |_, _, now_playing, config| {
                let started = started.clone();
                async move {
                    assert!(now_playing);
                    assert_eq!(config["listenbrainz_token"], "fixture-token");
                    let (guard, cancelled) = oneshot::channel();
                    started.send(cancelled).unwrap();
                    std::future::pending::<()>().await;
                    drop(guard);
                    Ok(())
                }
            },
        ));
        Self {
            app,
            media,
            cdp,
            presence,
            policy,
            notifications,
            pending,
            task,
            _dir: dir,
        }
    }

    async fn next(&mut self) -> Option<Presence> {
        time::timeout(Duration::from_secs(5), self.presence.changed())
            .await
            .unwrap()
            .unwrap();
        self.presence.borrow_and_update().clone()
    }

    async fn stop(self) {
        self.app.send(Command::Quit).await.unwrap();
        time::timeout(Duration::from_secs(5), self.task)
            .await
            .unwrap()
            .unwrap();
    }
}

fn track(title: &str) -> Track {
    Track {
        title: title.into(),
        artist: "Artist".into(),
        status: "playing".into(),
        source: "SMTC".into(),
        duration: 180.,
        position: Some(1.),
        ..Default::default()
    }
}

#[tokio::test]
async fn privacy_cancels_submissions_and_rejects_stale_window_saves() {
    let mut f = Fixture::new(true);
    let old = f.app.config();
    f.media.send_replace(Some(track("First")));
    let activity = f.next().await.unwrap();
    assert!(!activity.config.to_string().contains("fixture-token"));
    let cancelled = time::timeout(Duration::from_secs(5), f.pending.recv())
        .await
        .unwrap()
        .unwrap();
    bridge::handle(&f.app, "drawer", "private", json!([]))
        .await
        .unwrap();
    assert!(f.next().await.is_none());
    assert!(
        time::timeout(Duration::from_secs(5), cancelled)
            .await
            .unwrap()
            .is_err()
    );
    assert!(!*f.notifications.borrow());
    assert_eq!(f.policy.borrow()["amazon_devtools_enabled"], false);
    assert_eq!(f.policy.borrow()["amazon_devtools_auto_launch"], false);
    assert!(f.app.snapshot.read().unwrap()["track"].is_null());
    assert!(
        bridge::handle(
            &f.app,
            "settings",
            "save_settings",
            json!([{
                "_revision":old["_revision"], "privacy_private_session":false
            }])
        )
        .await
        .is_err()
    );
    assert_eq!(f.app.store.snapshot()["privacy_private_session"], true);
    f.stop().await;
}

#[tokio::test]
async fn stale_picker_and_cdp_cannot_replace_a_skip_or_keep_old_art() {
    let mut f = Fixture::new(false);
    let mut enhanced = track("First");
    enhanced.art_url = "https://example.test/first.jpg".into();
    enhanced.source = "Amazon".into();
    f.cdp.send_replace(Some(enhanced));
    f.media.send_replace(Some(track("First")));
    assert_eq!(f.next().await.unwrap().track.source, "Amazon");
    let generation = f.app.snapshot.read().unwrap()["generation"].clone();
    f.media.send_replace(Some(track("Next")));
    let current = f.next().await.unwrap();
    assert_eq!(current.track.title, "Next");
    assert!(current.track.art_url.is_empty());
    assert!(
        bridge::handle(
            &f.app,
            "picker",
            "correct",
            json!([generation, {"title":"Wrong"}, true])
        )
        .await
        .is_err()
    );
    assert_eq!(f.app.store.snapshot()["track_mappings"], json!({}));
    let mut paused = track("Next");
    paused.status = "paused".into();
    f.media.send_replace(Some(paused));
    assert!(f.next().await.is_none());
    f.media.send_replace(Some(track("Next")));
    assert_eq!(f.next().await.unwrap().track.title, "Next");
    f.stop().await;
}

#[tokio::test]
async fn corrected_blocked_track_clears_presence_until_a_new_song() {
    let mut f = Fixture::new(false);
    f.media.send_replace(Some(track("First")));
    assert!(f.next().await.is_some());
    let generation = f.app.snapshot.read().unwrap()["generation"].clone();
    bridge::handle(
        &f.app,
        "picker",
        "correct",
        json!([generation, {"title":"Blocked recording"}, false]),
    )
    .await
    .unwrap();
    assert!(f.next().await.is_none());
    assert_eq!(f.policy.borrow()["overlay"]["private"], true);
    assert!(f.policy.borrow()["overlay"]["track"].is_null());
    f.media.send_replace(Some(track("Second")));
    assert_eq!(f.next().await.unwrap().track.title, "Second");
    f.stop().await;
}
