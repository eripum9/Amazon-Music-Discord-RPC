// MIT License - Copyright (c) 2026 eripum9
use std::time::Duration;

use amrpc_core::playback::Track;
use tokio::sync::{mpsc, watch};
use windows::{
    Foundation::TypedEventHandler,
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    UI::Notifications::{
        KnownNotificationBindings,
        Management::{UserNotificationListener, UserNotificationListenerAccessStatus},
        NotificationKinds,
    },
    Win32::{
        Foundation::CloseHandle,
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
    },
};

use crate::{enrich, session_priority, strip_explicit, timeline};

type Wake = mpsc::Sender<()>;

fn wake(wake: &Wake) {
    let _ = wake.try_send(());
}

struct Subscriptions {
    session: Session,
    media: Option<i64>,
    playback: Option<i64>,
    timeline: Option<i64>,
}

impl Subscriptions {
    fn new(session: Session, tx: &Wake) -> Self {
        let w = tx.clone();
        let media = session
            .MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                wake(&w);
                Ok(())
            }))
            .ok();
        let w = tx.clone();
        let playback = session
            .PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                wake(&w);
                Ok(())
            }))
            .ok();
        let w = tx.clone();
        let timeline = session
            .TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                wake(&w);
                Ok(())
            }))
            .ok();
        Self {
            session,
            media,
            playback,
            timeline,
        }
    }
}

impl Drop for Subscriptions {
    fn drop(&mut self) {
        if let Some(t) = self.media {
            let _ = self.session.RemoveMediaPropertiesChanged(t);
        }
        if let Some(t) = self.playback {
            let _ = self.session.RemovePlaybackInfoChanged(t);
        }
        if let Some(t) = self.timeline {
            let _ = self.session.RemoveTimelinePropertiesChanged(t);
        }
    }
}

fn selected(manager: &Manager) -> windows::core::Result<Option<Session>> {
    let sessions = manager.GetSessions()?;
    let mut best = None;
    let mut priority = 0;
    for session in sessions {
        let Ok(source) = session.SourceAppUserModelId() else {
            continue;
        };
        let candidate = session_priority(&source.to_string_lossy());
        if candidate > priority {
            priority = candidate;
            best = Some(session);
        }
        if priority == 2 {
            break;
        }
    }
    Ok(best)
}

async fn read(session: &Session) -> windows::core::Result<Option<Track>> {
    let info = session.TryGetMediaPropertiesAsync()?.await?;
    let title = strip_explicit(&info.Title()?.to_string_lossy());
    if title.is_empty() {
        return Ok(None);
    }
    let playback = session.GetPlaybackInfo()?.PlaybackStatus()?;
    let status = match playback {
        Status::Playing | Status::Changing => "playing",
        Status::Paused => "paused",
        _ => "stopped",
    };
    let t = session.GetTimelineProperties()?;
    let (position, duration) = timeline(
        t.Position()?.duration,
        t.StartTime()?.duration,
        t.EndTime()?.duration,
        t.MinSeekTime()?.duration,
        t.MaxSeekTime()?.duration,
    );
    Ok(Some(Track {
        title,
        artist: info.Artist()?.to_string_lossy().trim().to_owned(),
        album: info.AlbumTitle()?.to_string_lossy().trim().to_owned(),
        status: status.into(),
        position,
        duration,
        source: "smtc".into(),
        ..Default::default()
    }))
}

async fn notification() -> windows::core::Result<Option<(String, String, String)>> {
    let listener = UserNotificationListener::Current()?;
    let mut access = listener.GetAccessStatus()?;
    if access == UserNotificationListenerAccessStatus::Unspecified {
        access = listener.RequestAccessAsync()?.await?;
    }
    if access != UserNotificationListenerAccessStatus::Allowed {
        return Ok(None);
    }
    let items = listener
        .GetNotificationsAsync(NotificationKinds::Toast)?
        .await?;
    for index in (0..items.Size()?).rev() {
        let Ok(item) = items.GetAt(index) else {
            continue;
        };
        let result = (|| -> windows::core::Result<Option<_>> {
            let source = item.AppInfo()?.AppUserModelId()?.to_string_lossy();
            if session_priority(&source) == 0 {
                return Ok(None);
            }
            let binding = item
                .Notification()?
                .Visual()?
                .GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
            let hints = binding.Hints()?;
            if !hints.HasKey(&"hint-originalTemplate".into())?
                || hints.Lookup(&"hint-originalTemplate".into())? != "ToastImageAndText04"
            {
                return Ok(None);
            }
            let texts = binding.GetTextElements()?;
            if texts.Size()? != 3 {
                return Ok(None);
            }
            Ok(Some((
                texts.GetAt(0)?.Text()?.to_string_lossy(),
                texts.GetAt(1)?.Text()?.to_string_lossy(),
                texts.GetAt(2)?.Text()?.to_string_lossy(),
            )))
        })();
        if let Ok(Some(value)) = result {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

pub async fn run(tx: watch::Sender<Option<Track>>, mut notifications: watch::Receiver<bool>) {
    let (wake_tx, mut wake_rx) = mpsc::channel::<()>(1);
    let (toast_tx, mut toast_rx) =
        mpsc::channel::<(u64, String, Option<(String, String, String)>)>(1);
    let mut manager: Option<Manager> = None;
    let mut manager_tokens: Option<(i64, i64)> = None;
    let mut subscriptions: Option<Subscriptions> = None;
    let mut recovery = Duration::from_secs(1);
    let mut toast_in_flight = false;
    let mut notifications_open = true;
    let mut generation = 0_u64;
    wake(&wake_tx);
    loop {
        tokio::select! {
            _ = tx.closed() => break,
            changed = notifications.changed(), if notifications_open => {
                if changed.is_err() { notifications_open = false; }
                wake(&wake_tx);
            }
            Some((requested_generation, key, result)) = toast_rx.recv() => {
                toast_in_flight = false;
                if *notifications.borrow() {
                    let current = tx.borrow().clone();
                    if let (Some(mut track), Some((title, artist, album))) = (current, result)
                        && requested_generation == generation && track.key() == key {
                            enrich(&mut track, &title, &artist, &album);
                            tx.send_if_modified(|old| {
                                if old.as_ref() == Some(&track) { false } else { *old = Some(track); true }
                            });
                        }
                }
            }
            _ = tokio::time::sleep(recovery) => { wake(&wake_tx); }
            Some(()) = wake_rx.recv() => {
                if manager.is_none() {
                    let result = tokio::time::timeout(Duration::from_secs(3), async { Manager::RequestAsync()?.await }).await;
                    if let Ok(Ok(new_manager)) = result {
                        let w = wake_tx.clone();
                        let a = new_manager.SessionsChanged(&TypedEventHandler::new(move |_, _| { wake(&w); Ok(()) }));
                        let w = wake_tx.clone();
                        let b = new_manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| { wake(&w); Ok(()) }));
                        match (a, b) {
                            (Ok(a), Ok(b)) => manager_tokens = Some((a, b)),
                            (Ok(a), Err(_)) => { let _ = new_manager.RemoveSessionsChanged(a); }
                            (Err(_), Ok(b)) => { let _ = new_manager.RemoveCurrentSessionChanged(b); }
                            _ => {}
                        }
                        manager = Some(new_manager);
                    }
                }
                let result = if let Some(m) = &manager {
                    match selected(m) {
                        Ok(Some(session)) => {
                            if subscriptions.as_ref().is_none_or(|s| s.session != session) {
                                subscriptions = Some(Subscriptions::new(session.clone(), &wake_tx));
                            }
                            tokio::time::timeout(Duration::from_secs(2), read(&session)).await.ok().and_then(Result::ok)
                        }
                        Ok(None) => { subscriptions = None; Some(None) }
                        Err(_) => None,
                    }
                } else { None };
                match result {
                    Some(track) => {
                        recovery = Duration::from_secs(if track.is_some() { 10 } else { 3 });
                        // Preserve enrichment for repeated reads of the same track.
                        let mut track = track;
                        if let (Some(new), Some(old)) = (&mut track, tx.borrow().as_ref()) {
                            let same = amrpc_core::playback::same_field(&new.title, &old.title)
                                && (new.artist.is_empty() || old.artist.is_empty() || amrpc_core::playback::same_field(&new.artist, &old.artist));
                            if !same { generation = generation.wrapping_add(1); }
                            if same && *notifications.borrow() {
                                if new.artist.is_empty() { new.artist = old.artist.clone(); }
                                if new.album.is_empty() { new.album = old.album.clone(); }
                            }
                        } else if track.is_some() != tx.borrow().is_some() {
                            generation = generation.wrapping_add(1);
                        }
                        tx.send_if_modified(|old| { if *old == track { false } else { *old = track.clone(); true } });
                        if *notifications.borrow() && !toast_in_flight && track.as_ref().is_some_and(|t| t.artist.is_empty() || t.album.is_empty()) {
                            let key = track.unwrap().key();
                            let sender = toast_tx.clone();
                            let requested_generation = generation;
                            toast_in_flight = true;
                            tokio::spawn(async move {
                                let result = tokio::time::timeout(Duration::from_secs(2), notification()).await.ok().and_then(Result::ok).flatten();
                                let _ = sender.send((requested_generation, key, result)).await;
                            });
                        }
                    }
                    None => {
                        subscriptions = None;
                        if let (Some(m), Some((a,b))) = (&manager, manager_tokens.take()) {
                            let _ = m.RemoveSessionsChanged(a); let _ = m.RemoveCurrentSessionChanged(b);
                        }
                        manager = None;
                        generation = generation.wrapping_add(1);
                        tx.send_replace(None);
                        recovery = (recovery * 2).min(Duration::from_secs(30));
                    }
                }
            }
        }
    }
    drop(subscriptions);
    if let (Some(m), Some((a, b))) = (&manager, manager_tokens) {
        let _ = m.RemoveSessionsChanged(a);
        let _ = m.RemoveCurrentSessionChanged(b);
    }
}

pub fn processes() -> Vec<String> {
    let mut names = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return names;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|c| *c == 0)
                    .unwrap_or(entry.szExeFile.len());
                names.push(String::from_utf16_lossy(&entry.szExeFile[..len]));
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
    }
    names
}
