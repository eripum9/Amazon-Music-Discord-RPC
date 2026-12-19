// MIT License - Copyright (c) 2026 eripum9
//! Windows media transport and process adapters.

use amrpc_core::playback::Track;
use tokio::sync::watch;

#[cfg(windows)]
mod windows;

/// Publish the latest Amazon Music session until all receivers have gone away.
/// Notification access is optional and never delays the initial SMTC update.
pub async fn run(tx: watch::Sender<Option<Track>>, notifications: watch::Receiver<bool>) {
    #[cfg(windows)]
    windows::run(tx, notifications).await;
    #[cfg(not(windows))]
    {
        let _ = notifications;
        tx.send_replace(None);
        tx.closed().await;
    }
}

/// Return executable names, without launching a subprocess.
pub fn processes() -> Vec<String> {
    #[cfg(windows)]
    {
        windows::processes()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

fn strip_explicit(value: &str) -> String {
    let value = value.trim();
    let suffix = "[Explicit]";
    if value.len() >= suffix.len()
        && value
            .get(value.len() - suffix.len()..)
            .is_some_and(|s| s.eq_ignore_ascii_case(suffix))
    {
        value[..value.len() - suffix.len()].trim_end().to_owned()
    } else {
        value.to_owned()
    }
}

// SMTC reports 100-nanosecond ticks. An all-zero timeline is unknown, not a seek.
fn timeline(position: i64, start: i64, end: i64, min: i64, max: i64) -> (Option<f64>, f64) {
    let seconds = |ticks: i64| ticks.max(0) as f64 / 10_000_000.0;
    let duration = seconds(end);
    let pos = if [position, start, end, min, max].iter().all(|n| *n == 0) {
        None
    } else {
        Some(if duration > 0.0 {
            seconds(position).min(duration)
        } else {
            seconds(position)
        })
    };
    (pos, duration)
}

fn session_priority(source: &str) -> u8 {
    let source = source.to_lowercase();
    if source.contains("amazon") && source.contains("music") {
        2
    } else if source.contains("amazon") {
        1
    } else {
        0
    }
}

fn enrich(track: &mut Track, title: &str, artist: &str, album: &str) {
    // A stale notification must never overwrite the currently playing track.
    if !amrpc_core::playback::same_field(&track.title, &strip_explicit(title)) {
        return;
    }
    if !track.artist.trim().is_empty()
        && !artist.trim().is_empty()
        && !amrpc_core::playback::same_field(&track.artist, artist)
    {
        return;
    }
    if track.artist.trim().is_empty() {
        track.artist = artist.trim().to_owned();
    }
    if track.album.trim().is_empty() {
        track.album = strip_explicit(album);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_and_known_zero_timeline() {
        assert_eq!(timeline(0, 0, 0, 0, 0), (None, 0.0));
        assert_eq!(timeline(0, 0, 1_000_000_000, 0, 0), (Some(0.0), 100.0));
        assert_eq!(
            timeline(2_000_000_000, 0, 1_000_000_000, 0, 0),
            (Some(100.0), 100.0)
        );
    }

    #[test]
    fn session_selection_priority() {
        assert_eq!(session_priority("AmazonMusic.exe"), 2);
        assert_eq!(session_priority("amazon.other"), 1);
        assert_eq!(session_priority("unrelated"), 0);
    }

    #[test]
    fn enrichment_does_not_replace_or_cross_tracks() {
        let mut track = Track {
            title: "Song".into(),
            artist: "Known".into(),
            ..Default::default()
        };
        enrich(&mut track, "Other", "Wrong", "Wrong");
        assert_eq!(track.album, "");
        enrich(&mut track, " song [explicit] ", "Replacement", "Wrong");
        assert_eq!(track.album, "");
        enrich(&mut track, " song [explicit] ", "Known", "Album [Explicit]");
        assert_eq!(track.artist, "Known");
        assert_eq!(track.album, "Album");
        assert_eq!(strip_explicit("é"), "é");
    }

    #[test]
    fn run_future_can_be_spawned() {
        fn assert_send<T: Send>(_: T) {}
        let (tx, _) = watch::channel(None);
        let (_, notifications) = watch::channel(false);
        assert_send(run(tx, notifications));
    }
}
