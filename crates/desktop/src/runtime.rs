// MIT License - Copyright (c) 2026 eripum9
use crate::{App, show};
use amrpc_core::{
    playback::{Track, custom_art, game_active, same_field},
    timeline::Timeline,
};
use amrpc_discord::{Connection, Presence};
use serde_json::{Value, json};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::{
    sync::{mpsc, watch},
    task::JoinSet,
    time,
};

pub enum Command {
    Settings(Value),
    Toggle,
    Correct(
        u64,
        Track,
        bool,
        tokio::sync::oneshot::Sender<Result<(), String>>,
    ),
    Quit,
}

#[derive(Default)]
struct Sources {
    // A skip may reach either transport first. Don't let a late poll of
    // the previous recording undo an observed transition.
    smtc: Option<Track>,
    amazon: Option<Track>,
    prefer_amazon: bool,
    cover: Option<(Instant, Track)>,
}

fn same_song(a: &Track, b: &Track) -> bool {
    same_field(&a.title, &b.title)
        && (a.artist.is_empty() || b.artist.is_empty() || same_field(&a.artist, &b.artist))
}

impl Sources {
    fn retain_cover(&mut self, current: Option<&mut Track>, now: Instant) {
        let Some(t) = current else {
            self.cover = None;
            return;
        };
        if !t.art_url.is_empty() {
            self.cover = Some((now, t.clone()));
        } else if let Some((seen, previous)) = &self.cover
            && now.duration_since(*seen) <= Duration::from_secs(8)
            && same_field(&previous.title, &t.title)
            && same_field(&previous.artist, &t.artist)
            && same_field(&previous.album, &t.album)
            && (t.track_link.is_empty() || previous.track_link == t.track_link)
        {
            t.art_url.clone_from(&previous.art_url);
        } else {
            self.cover = None;
        }
    }

    fn select(&mut self, smtc: Option<Track>, enhanced: Option<Track>) -> Option<Track> {
        let changed =
            |old: &Option<Track>, new: &Track| old.as_ref().is_some_and(|o| !same_song(o, new));
        let choice = match (&smtc, &enhanced) {
            (Some(t), Some(meta)) if !same_song(t, meta) => {
                match (changed(&self.smtc, t), changed(&self.amazon, meta)) {
                    (true, false) => self.prefer_amazon = false,
                    (false, true) => self.prefer_amazon = true,
                    _ if self.smtc.is_none() || self.amazon.is_none() => {
                        self.prefer_amazon = self.amazon.is_some() && self.smtc.is_none()
                            || meta.status == "playing" && t.status != "playing";
                    }
                    _ => {}
                }
                if self.prefer_amazon {
                    enhanced.clone()
                } else {
                    smtc.clone()
                }
            }
            (Some(t), Some(meta)) => {
                let mut merged = meta.clone();
                merged.status = t.status.clone();
                if merged.artist.is_empty() {
                    merged.artist = t.artist.clone();
                }
                if merged.album.is_empty() {
                    merged.album = t.album.clone();
                }
                if merged.duration <= 0. {
                    merged.duration = t.duration;
                }
                merged.position = meta.position.or(t.position);
                Some(merged)
            }
            _ => smtc.clone().or_else(|| enhanced.clone()),
        };
        self.smtc = smtc;
        self.amazon = enhanced;
        choice.filter(|t| t.status != "stopped")
    }
}

fn best_match(t: &Track, rows: Vec<Track>) -> Option<Track> {
    rows.into_iter()
        .filter(|r| {
            same_field(&r.title, &t.title)
                && same_field(&r.artist, &t.artist)
                && (t.duration == 0. || r.duration == 0. || (t.duration - r.duration).abs() < 6.)
        })
        .max_by_key(|r| (same_field(&t.album, &r.album), !r.art_url.is_empty()))
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub struct Providers {
    pub lastfm: bool,
    pub listenbrainz: bool,
}
impl Providers {
    fn active(self, c: &Value) -> Self {
        Self {
            lastfm: self.lastfm && c["lastfm_enabled"] == true,
            listenbrainz: self.listenbrainz && c["listenbrainz_enabled"] == true,
        }
    }
    fn card(self, c: &Value, private: bool) -> Value {
        let active = self.active(c);
        let missing = match (
            c["lastfm_enabled"] == true && !self.lastfm,
            c["listenbrainz_enabled"] == true && !self.listenbrainz,
        ) {
            (true, true) => "Connect Last.fm and ListenBrainz",
            (true, false) => "Connect Last.fm",
            (false, true) => "Add a ListenBrainz token",
            _ => "",
        };
        let enabled = active.lastfm || active.listenbrainz;
        let value = if private {
            "Private"
        } else if !missing.is_empty() {
            if enabled { "Partial" } else { "Setup needed" }
        } else if enabled {
            "Enabled"
        } else {
            "Off"
        };
        let detail = match (private, active.lastfm, active.listenbrainz) {
            (true, _, _) => "No submissions in private mode",
            _ if !missing.is_empty() => missing,
            (_, true, true) => "Last.fm and ListenBrainz",
            (_, true, false) => "Last.fm",
            (_, false, true) => "ListenBrainz",
            _ => "No services enabled",
        };
        json!({"label":"Scrobbling","state":if private || value=="Off"{"idle"}else if value=="Enabled"{"good"}else{"warn"},"value":value,"detail":detail})
    }
}

fn make_snapshot(t: Option<&Track>, state: &Status, config: &Value) -> Value {
    let notifications = config["notification_enrichment_enabled"] == true;
    let (discord, detail) = match state.connection {
        Connection::Disconnected => ("Waiting", "No Discord connection"),
        Connection::Ready => ("Connected", "Desktop connection ready"),
        Connection::AwaitingReply => ("Updating", "Waiting for Discord to reply"),
        Connection::Acknowledged => ("Connected", "Discord acknowledged activity"),
    };
    let card = |label: &str, status: &str, value: &str, detail: &str| json!({"label":label,"state":status,"value":value,"detail":detail});
    let idle = if state.private {
        "Hidden by privacy settings"
    } else if !state.running {
        "RPC is stopped"
    } else {
        "Waiting for Amazon Music"
    };
    let cards = vec![
        if state.running {
            card(
                "RPC",
                "good",
                "Running",
                if state.game {
                    "Game mode active"
                } else {
                    "Monitoring playback"
                },
            )
        } else {
            card("RPC", "idle", "Stopped", "Playback monitoring off")
        },
        card(
            "Discord",
            if state.discord { "good" } else { "warn" },
            discord,
            detail,
        ),
        match t {
            Some(track) if track.status == "paused" => {
                card("Amazon Music", "warn", "Paused", "Playback paused")
            }
            Some(_) => card("Amazon Music", "good", "Playing", "Active playback session"),
            None => card(
                "Amazon Music",
                "idle",
                if state.private {
                    "Hidden"
                } else {
                    "Not detected"
                },
                idle,
            ),
        },
        match t {
            Some(track) => card(
                "Source",
                "good",
                &track.source,
                if track.position.is_some() {
                    "Playback position available"
                } else {
                    "Estimating playback position"
                },
            ),
            None => card("Source", "idle", "Waiting", idle),
        },
        if notifications {
            card(
                "Notifications",
                "good",
                "Enabled",
                "Notification fallback enabled",
            )
        } else {
            card(
                "Notifications",
                "idle",
                "Disabled",
                "Notification fallback off",
            )
        },
        match state.devtools.as_str() {
            "Found" => card(
                "Amazon Metadata",
                "good",
                "Found",
                "Reading the Amazon player",
            ),
            "Unavailable" => card(
                "Amazon Metadata",
                "bad",
                "Unavailable",
                "No verified player connection",
            ),
            "Disabled" | "Private" => card(
                "Amazon Metadata",
                "idle",
                &state.devtools,
                "Enhanced metadata inactive",
            ),
            _ => card("Amazon Metadata", "warn", "Waiting", idle),
        },
        if state.private {
            card("Privacy", "idle", "Hidden", "Activity sharing blocked")
        } else {
            card("Privacy", "good", "Standard", "No active privacy block")
        },
        if t.is_some_and(|x| !x.art_url.is_empty()) {
            card("Artwork", "good", "Found", "Cover URL available to RPC")
        } else {
            card(
                "Artwork",
                "idle",
                "Waiting",
                if t.is_some() {
                    "No cover URL yet"
                } else {
                    idle
                },
            )
        },
        state.providers.card(config, state.private),
    ];
    json!({"echo":state.echo(t),"beat":state.beat(t),"rpc":state.running,"private":state.private,"discord":state.discord,"game":state.game,"devtools":state.devtools,
        "track":t,"cards":cards,"generation":state.generation,"app_version":env!("CARGO_PKG_VERSION"),"updated_at_text":"Live",
        "log_path":"Session events","log_files":[{"name":"console.log","label":"console.log","size":0}]})
}
#[derive(Default)]
struct Status {
    providers: Providers,
    running: bool,
    private: bool,
    discord: bool,
    connection: Connection,
    offline_since: Option<Instant>,
    game: bool,
    devtools: String,
    generation: u64,
}

impl Status {
    fn echo(&self, track: Option<&Track>) -> &'static str {
        if self.private || !self.running {
            return "idle";
        }
        if !self.discord {
            return if self
                .offline_since
                .is_some_and(|t| t.elapsed() >= Duration::from_secs(3))
            {
                "disconnected"
            } else {
                "connecting"
            };
        }
        match track.map(|t| t.status.as_str()) {
            Some("playing") => "playing",
            Some("paused") => "paused",
            _ => "idle",
        }
    }

    fn beat(&self, track: Option<&Track>) -> bool {
        self.running && !self.private && track.is_some() && self.generation % 2 == 1
    }
}

fn metadata_policy(
    prefs: &watch::Sender<Value>,
    c: &Value,
    state: &Status,
    previous_port: Option<u16>,
    track: Option<&Track>,
) {
    let private = c["privacy_private_session"] == true;
    let mut policy = json!({
        "privacy_private_session":private,
        "amazon_devtools_enabled":c["amazon_devtools_enabled"],
        "amazon_devtools_auto_launch":c["amazon_devtools_auto_launch"],
        "previous_metadata_port":previous_port,
        "amazon_music_launcher_override":c["amazon_music_launcher_override"],
        "amazon_music_link_region":c["amazon_music_link_region"],
        "overlay":{"version":env!("CARGO_PKG_VERSION"),"rpc":state.running,"discord":state.discord,"private":state.private,
            "echo":state.echo(track),"beat":state.beat(track),"animate":c["animate_echo"] == true,
            "devtools":state.devtools,"game":state.game,"track":track.map(|t|json!({"source":t.source,"status":t.status}))}
    });
    if !state.running || private {
        policy["amazon_devtools_enabled"] = json!(false);
        policy["amazon_devtools_auto_launch"] = json!(false);
    }
    prefs.send_if_modified(|old| {
        if old == &policy {
            false
        } else {
            *old = policy;
            true
        }
    });
}

fn publish(app: &App, value: Value) {
    let mut previous = app.snapshot.write().unwrap();
    if *previous == value {
        return;
    }
    let important = ["rpc", "discord", "private", "devtools", "generation"]
        .iter()
        .any(|k| previous[k] != value[k]);
    *previous = value.clone();
    drop(previous);
    if important {
        let line = format!(
            "[RPC] running={} discord={} private={} track={}",
            value["rpc"],
            value["discord"],
            value["private"],
            value["track"].is_object()
        );
        app.log_line(&line);
    }
    crate::native::refresh(false);
}

struct PlaybackChannels {
    media: watch::Receiver<Option<Track>>,
    cdp: watch::Receiver<Option<Track>>,
    health: watch::Receiver<String>,
    connected: watch::Receiver<Connection>,
    presence: watch::Sender<Option<Presence>>,
    prefs: watch::Sender<Value>,
    notify: watch::Sender<bool>,
}

pub async fn run(app: App, commands: mpsc::Receiver<Command>) {
    let (notify, notification_rx) = watch::channel(false);
    let (media_tx, media) = watch::channel(None);
    let (cdp_tx, cdp) = watch::channel(None);
    let (health_tx, health) = watch::channel(String::from("Disabled"));
    let (prefs, config_rx) = watch::channel(json!({}));
    let (presence, rx) = watch::channel(None);
    let (connection, connected) = watch::channel(Connection::Disconnected);
    let dry = app.preview;
    let mut sources = JoinSet::new();
    if !dry {
        sources.spawn(amrpc_media::run(media_tx, notification_rx));
        sources.spawn(amrpc_enhanced::run(config_rx, cdp_tx, health_tx));
    }
    let logger = app.clone();
    let discord = tokio::spawn(async move {
        if !dry {
            amrpc_discord::run(rx, connection, |reason| {
                logger.log_line(&format!("[Discord] {reason}"));
            })
            .await
        }
    });
    let channels = PlaybackChannels {
        media,
        cdp,
        health,
        connected,
        presence,
        prefs,
        notify,
    };
    playback_loop(app, commands, channels, amrpc_services::submit).await;
    sources.abort_all();
    let _ = time::timeout(Duration::from_secs(2), discord).await;
    let _ = slint::quit_event_loop();
}

async fn playback_loop<F>(
    app: App,
    mut commands: mpsc::Receiver<Command>,
    channels: PlaybackChannels,
    submit: impl Fn(Track, u64, bool, Value) -> F + Clone + Send + 'static,
) where
    F: Future<Output = Result<(), String>> + Send,
{
    let PlaybackChannels {
        mut media,
        mut cdp,
        mut health,
        mut connected,
        presence,
        prefs,
        notify,
    } = channels;
    let dry = app.preview;
    let previous_port = app.store.last_metadata_port();
    let mut c = app.config();
    let mut state = Status {
        providers: app.providers(&c),
        running: !dry,
        ..Default::default()
    };
    let mut tick = time::interval(Duration::from_secs(1));
    tick.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut clock = Timeline::default();
    let mut selection = Sources::default();
    let mut expired = false;
    let mut raw: Option<Track> = None;
    let mut corrected: Option<Track> = None;
    let mut result: Option<Track> = None;
    let mut searched = false;
    let mut prompted = false;
    let mut jobs = JoinSet::new();
    let mut submissions = JoinSet::new();
    let mut names = vec![];
    let mut game_check = None;
    let start = Instant::now();
    loop {
        tokio::select! {
            biased;
            cmd=commands.recv()=>match cmd {
                None|Some(Command::Quit)=>break,
                Some(Command::Settings(value))=>{
                    if value["_revision"].as_u64() <= c["_revision"].as_u64(){continue}
                    let only_resize=value.as_object().unwrap().iter().all(|(k,v)|
                        k=="_revision" || k.contains("_window_") || c[k]==*v);
                    c=value;
                    let providers=app.providers(&c);
                    if only_resize && providers==state.providers {continue}
                    state.providers=providers;
                    jobs.abort_all();
                    submissions.abort_all();
                    searched=false;
                    result=None;
                    app.cancel_search();
                }
                Some(Command::Toggle)=>state.running = !state.running,
                Some(Command::Correct(generation,choice,remember,reply))=>{
                    if generation!=state.generation || state.private || !state.running || raw.is_none()
                        || media.has_changed().unwrap_or(false) || cdp.has_changed().unwrap_or(false) {
                        let _=reply.send(Err("The track changed. Reopen Wrong Song.".into()));continue
                    }
                    if remember {
                        let mut mappings=c["track_mappings"].clone();
                        mappings[raw.as_ref().unwrap().key()]=choice.info();
                        match app.save(&c,json!({"track_mappings":mappings})).await {
                            Ok(value)=>c=value,
                            Err(e)=>{let _=reply.send(Err(e));continue}
                        }
                    }
                    corrected=Some(choice);
                    jobs.abort_all();
                    result=None;
                    let _=reply.send(Ok(()));
                }
            },
            Ok(())=media.changed(),if !dry=>{},
            Ok(())=cdp.changed(),if !dry=>{},
            Ok(())=health.changed(),if !dry=>{},
            Ok(())=connected.changed(),if !dry=>{},
            Some(Ok((generation,found)))=jobs.join_next(),if !jobs.is_empty()=>{
                if generation==state.generation && corrected.is_none(){result=found}
            },
            Some(_)=submissions.join_next(),if !submissions.is_empty()=>{},
            _=tick.tick()=>{}
        }
        state.connection = *connected.borrow();
        state.discord = state.connection != Connection::Disconnected;
        if state.discord || !state.running {
            state.offline_since = None;
        } else {
            state.offline_since.get_or_insert_with(Instant::now);
        }
        state.devtools = health.borrow().clone();
        state.game = game_active(&c, &names);
        let private = c["privacy_private_session"] == true;
        let toast = state.running && !private && c["notification_enrichment_enabled"] == true;
        notify.send_if_modified(|old| {
            if *old == toast {
                false
            } else {
                *old = toast;
                true
            }
        });
        let mut current = if state.running && !private {
            selection.select(
                media.borrow().clone(),
                if c["amazon_devtools_enabled"] == true {
                    cdp.borrow().clone()
                } else {
                    None
                },
            )
        } else {
            selection = Sources::default();
            None
        };
        if c["amazon_devtools_enabled"] == true {
            selection.retain_cover(current.as_mut(), Instant::now());
        } else {
            selection.cover = None;
        }
        let changed = current.as_ref().map(Track::key) != raw.as_ref().map(Track::key);
        if changed {
            expired = false;
            state.generation += 1;
            app.cancel_search();
            corrected = None;
            result = None;
            searched = false;
            prompted = false;
            jobs.abort_all();
            clock = Timeline::default();
        }
        raw = current;
        let mut output = raw.as_ref().map(|t| t.corrected(&c));
        if let Some(t) = &mut output {
            if let Some(choice) = &corrected {
                let mut fixed = choice.clone();
                fixed.status = t.status.clone();
                fixed.position = t.position;
                if fixed.duration == 0. {
                    fixed.duration = t.duration
                }
                *t = fixed;
            } else if let Some(found) = &result {
                if t.art_url.is_empty() {
                    t.art_url = found.art_url.clone()
                }
                if t.album.is_empty() {
                    t.album = found.album.clone()
                }
                if t.duration == 0. {
                    t.duration = found.duration
                }
            }
            if let Some((album, art)) = custom_art(&c, &[&t.album]) {
                t.album = album;
                t.art_url = art
            }
        }
        state.private = private
            || raw.as_ref().is_some_and(|t| t.blocked(&c))
            || output.as_ref().is_some_and(|t| t.blocked(&c));
        if state.private || !state.running || output.is_none() {
            if presence.borrow().is_some() {
                presence.send_replace(None);
            }
            jobs.abort_all();
            if state.private || !state.running {
                selection.cover = None;
                submissions.abort_all();
                app.cancel_search();
            }
            clock = Timeline::default();
            metadata_policy(&prefs, &c, &state, previous_port, None);
            publish(&app, make_snapshot(None, &state, &c));
            continue;
        }
        let t = output.unwrap();
        let wall = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let resumed = clock.observe(
            &raw.as_ref().unwrap().key(),
            &t,
            start.elapsed().as_millis() as u64,
            wall,
        );
        if clock.past_end(t.duration) {
            if !expired {
                expired = true;
                state.generation += 1;
                app.cancel_search();
                jobs.abort_all();
                presence.send_replace(None);
                app.log_line(
                    "[RPC] Playback stopped advancing past the track end. Cleared presence.",
                );
            }
            metadata_policy(&prefs, &c, &state, previous_port, None);
            publish(&app, make_snapshot(None, &state, &c));
            continue;
        }
        expired = false;
        let mut public = c.clone();
        if let Some(found) = &result
            && found.source == "deezer"
        {
            public["deezer_track_link"] = json!(found.track_link)
        }
        let next = if t.status == "paused" && c["show_paused"] == false {
            None
        } else {
            let start_ms = clock.start_ms(wall).or_else(|| {
                t.position
                    .map(|p| wall.saturating_sub((p * 1000.) as u64) / 3000 * 3000)
            });
            Some(Presence {
                track: t.clone(),
                start_ms,
                config: public,
            })
        };
        presence.send_if_modified(|old| {
            if *old == next {
                false
            } else {
                *old = next;
                true
            }
        });
        if c["game_mode_processes"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
            && game_check.is_none_or(|last: Instant| last.elapsed() >= Duration::from_secs(5))
        {
            names = amrpc_media::processes();
            game_check = Some(Instant::now());
        }
        state.game = game_active(&c, &names);
        metadata_policy(&prefs, &c, &state, previous_port, raw.as_ref());
        publish(&app, make_snapshot(Some(&t), &state, &c));
        if !prompted && t.artist.is_empty() && !state.game && t.status == "playing" {
            prompted = true;
            show("picker");
        }
        if !searched
            && corrected.is_none()
            && !t.artist.is_empty()
            && (t.art_url.is_empty() || t.duration == 0. || c["song_link_provider"] == "deezer")
        {
            searched = true;
            let (query, config, generation, base) = (
                format!("{} {}", t.artist, t.title),
                c.clone(),
                state.generation,
                t.clone(),
            );
            jobs.spawn(async move {
                let rows = amrpc_services::search(query, 0, config)
                    .await
                    .unwrap_or_default();
                (generation, best_match(&base, rows))
            });
        }
        let providers = state.providers.active(&c);
        if !t.artist.is_empty() && (providers.lastfm || providers.listenbrainz) {
            let eligible = clock.take_scrobble(t.duration);
            for now_playing in [true, false] {
                if (now_playing && !resumed) || (!now_playing && !eligible) {
                    continue;
                }
                let (app, mut config, track, started) =
                    (app.clone(), c.clone(), t.clone(), clock.started);
                config["lastfm_enabled"] = json!(providers.lastfm);
                config["listenbrainz_enabled"] = json!(providers.listenbrainz);
                let submit = submit.clone();
                submissions.spawn(async move {
                    let result = match app.credentials(config).await {
                        Ok(settings) if app.config()["_revision"] == settings["_revision"] => {
                            submit(track, started, now_playing, settings).await
                        }
                        Ok(_) => return,
                        Err(_) => Err("Cannot unlock saved credentials".into()),
                    };
                    if let Err(reason) = result {
                        let event = if now_playing {
                            "Now playing"
                        } else {
                            "Scrobble"
                        };
                        app.log_line(&format!("[Services] {event}: {reason}"));
                    }
                });
            }
        }
    }
    app.cancel_search();
    jobs.abort_all();
    submissions.abort_all();
}

#[cfg(test)]
mod integration;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn echo_is_quiet_when_hidden_and_only_hops_on_new_recordings() {
        let mut track = Track {
            status: "playing".into(),
            ..Track::default()
        };
        let mut status = Status::default();
        assert_eq!(status.echo(Some(&track)), "idle");
        status.running = true;
        assert_eq!(status.echo(None), "connecting");
        status.offline_since = Some(Instant::now() - Duration::from_secs(4));
        assert_eq!(status.echo(None), "disconnected");
        status.discord = true;
        assert_eq!(status.echo(None), "idle");
        assert_eq!(status.echo(Some(&track)), "playing");
        let before = status.beat(Some(&track));
        track.status = "paused".into();
        assert_eq!(status.echo(Some(&track)), "paused");
        assert_eq!(status.beat(Some(&track)), before);
        status.generation += 1;
        assert_ne!(status.beat(Some(&track)), before);
        status.private = true;
        assert_eq!(status.echo(Some(&track)), "idle");
        assert!(!status.beat(Some(&track)));
    }
    #[test]
    fn transient_cover_loss_never_transfers_art_to_a_skip() {
        let mut sources = Sources::default();
        let now = Instant::now();
        let mut track = Track {
            title: "Whoville".into(),
            artist: "Tyler, The Creator".into(),
            album: "The Grinch".into(),
            art_url: "https://m.media-amazon.com/cover.jpg".into(),
            ..Track::default()
        };
        let missing = Track {
            art_url: String::new(),
            ..track.clone()
        };
        sources.retain_cover(Some(&mut track), now);
        let mut fallback = missing.clone();
        sources.retain_cover(Some(&mut fallback), now + Duration::from_secs(5));
        assert_eq!(fallback.art_url, track.art_url);
        fallback = missing.clone();
        sources.retain_cover(Some(&mut fallback), now + Duration::from_secs(9));
        assert!(fallback.art_url.is_empty());
        for mut other in [
            Track {
                title: "Lights On".into(),
                ..missing.clone()
            },
            Track {
                artist: "Another artist".into(),
                ..missing.clone()
            },
            Track {
                album: "Another album".into(),
                ..missing.clone()
            },
        ] {
            sources.retain_cover(Some(&mut track), now);
            sources.retain_cover(Some(&mut other), now);
            assert!(other.art_url.is_empty());
            assert!(sources.cover.is_none());
        }
        sources.retain_cover(Some(&mut track), now);
        sources.retain_cover(None, now);
        assert!(sources.cover.is_none());
    }

    #[test]
    fn stale_metadata_cannot_replace_skip() {
        let a = Track {
            title: "old".into(),
            ..Default::default()
        };
        let b = Track {
            title: "new".into(),
            ..Default::default()
        };
        assert_eq!(Sources::default().select(Some(b.clone()), Some(a)), Some(b));
    }
    #[test]
    fn fast_source_wins_until_the_other_catches_up() {
        let song = |s: &str| {
            Some(Track {
                title: s.into(),
                status: "playing".into(),
                ..Default::default()
            })
        };
        let mut sources = Sources::default();
        for (windows, amazon, expected) in [
            ("old", "old", "old"),
            ("old", "new", "new"),
            ("old", "new", "new"),
            ("new", "new", "new"),
            ("skip", "new", "skip"),
            ("skip", "new", "skip"),
            ("next", "new", "next"),
            ("next", "next", "next"),
        ] {
            assert_eq!(sources.select(song(windows), song(amazon)), song(expected));
        }
        assert_eq!(sources.select(None, None), None);
    }
    #[test]
    fn enabled_without_credentials_does_not_schedule_submissions() {
        let c = json!({"lastfm_enabled":true,"listenbrainz_enabled":true});
        let missing = Providers::default();
        assert!(missing.active(&c) == missing);
        assert_eq!(missing.card(&c, false)["value"], "Setup needed");
        let one = Providers {
            lastfm: false,
            listenbrainz: true,
        };
        assert!(one.active(&c) == one);
        assert_eq!(one.card(&c, false)["value"], "Partial");
        assert_eq!(one.card(&c, true)["value"], "Private");
    }
    #[test]
    fn select_same_recording() {
        let t = Track {
            title: "song".into(),
            artist: "a".into(),
            album: "original".into(),
            duration: 178.,
            ..Default::default()
        };
        let remix = Track {
            duration: 280.,
            ..t.clone()
        };
        let other = Track {
            album: "other".into(),
            ..t.clone()
        };
        assert_eq!(best_match(&t, vec![t.clone(), other, remix]), Some(t));
    }
}
