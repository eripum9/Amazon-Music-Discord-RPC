// MIT License - Copyright (c) 2026 eripum9

use amrpc_core::{
    playback::{Track, scrobble_eligible},
    timeline::Timeline,
};
use serde_json::json;

fn playing(position: Option<f64>) -> Track {
    Track {
        title: "Song".into(),
        artist: "Artist".into(),
        status: "playing".into(),
        position,
        duration: 180.0,
        ..Default::default()
    }
}

#[test]
fn seek_changes_media_clock_without_adding_listening_time() {
    let mut timeline = Timeline::default();
    let mut track = playing(Some(0.0));
    track.duration = 60.0;
    timeline.observe("song|artist", &track, 0, 1_000_000);

    track.position = Some(20.0);
    timeline.observe("song|artist", &track, 1_000, 1_001_000);
    assert_eq!(timeline.start_ms(1_001_000), Some(981_000));
    assert!(!timeline.take_scrobble(60.0));

    for now in (6_000..=31_000).step_by(5_000) {
        timeline.observe("song|artist", &track, now, 1_000_000 + now);
    }
    assert!(timeline.take_scrobble(60.0));
}

#[test]
fn confirmed_repeat_starts_a_new_listen_but_a_seek_does_not() {
    let mut timeline = Timeline::default();
    let mut track = playing(Some(0.0));
    track.duration = 60.0;
    for now in (0..=35_000).step_by(5_000) {
        track.position = Some(now as f64 / 1000.);
        timeline.observe("song|artist", &track, now, 1_000_000 + now);
    }
    assert!(timeline.take_scrobble(track.duration));
    track.position = Some(0.);
    assert!(!timeline.observe("song|artist", &track, 36_000, 1_036_000));
    assert_eq!(timeline.started, 1000);
    track.position = Some(59.);
    timeline.observe("song|artist", &track, 37_000, 1_037_000);
    track.position = Some(0.);
    assert!(timeline.observe("song|artist", &track, 38_000, 1_038_000));
    assert_eq!(timeline.started, 1038);
    assert!(!timeline.take_scrobble(track.duration));
    for now in (43_000..=68_000).step_by(5_000) {
        timeline.observe("song|artist", &track, now, 1_000_000 + now);
    }
    assert!(timeline.take_scrobble(track.duration));
    assert!(!timeline.take_scrobble(track.duration));
}

#[test]
fn pause_excludes_wall_time_and_long_poll_gaps_are_bounded() {
    let mut timeline = Timeline::default();
    let mut track = playing(None);
    track.duration = 60.0;
    timeline.observe("song|artist", &track, 0, 1_000_000);
    timeline.observe("song|artist", &track, 10_000, 1_010_000);

    track.status = "paused".into();
    timeline.observe("song|artist", &track, 10_000, 1_010_000);
    timeline.observe("song|artist", &track, 200_000, 1_200_000);
    assert!(!timeline.take_scrobble(60.0));

    track.status = "playing".into();
    timeline.observe("song|artist", &track, 200_000, 1_200_000);
    for now in (205_000..=230_000).step_by(5_000) {
        timeline.observe("song|artist", &track, now, 1_000_000 + now);
    }
    assert!(timeline.take_scrobble(60.0));
}

#[test]
fn track_change_resets_scrobble_eligibility_and_start_epoch() {
    let mut timeline = Timeline::default();
    let mut track = playing(None);
    track.duration = 60.0;
    timeline.observe("song|artist", &track, 0, 1_000_000);
    for now in (5_000..=35_000).step_by(5_000) {
        timeline.observe("song|artist", &track, now, 1_000_000 + now);
    }
    assert!(timeline.take_scrobble(60.0));
    assert!(!timeline.take_scrobble(60.0));

    let next = Track {
        title: "Next".into(),
        ..track
    };
    assert!(timeline.observe("next|artist", &next, 36_000, 1_036_000));
    assert!(!timeline.take_scrobble(60.0));
    assert_eq!(timeline.started, 1_036);
}

#[test]
fn new_metadata_snapshot_does_not_inherit_previous_track_art_or_link() {
    let previous = Track::from_metadata(
        &json!({"title":"Song", "artist":"Artist", "art_url":"https://art.test/old", "track_link":"https://music.test/old"}),
        "smtc",
    )
    .unwrap();
    let next = Track::from_metadata(&json!({"title":"Next", "artist":"Artist"}), "smtc").unwrap();

    assert_eq!(previous.art_url, "https://art.test/old");
    assert_eq!(previous.track_link, "https://music.test/old");
    assert!(next.art_url.is_empty());
    assert!(next.track_link.is_empty());
}

#[test]
fn scrobble_threshold_rejects_non_finite_elapsed_values() {
    assert!(!scrobble_eligible(f64::NAN, 60.0));
    assert!(!scrobble_eligible(f64::INFINITY, 60.0));
    assert!(!scrobble_eligible(29.999, 40.0));
    assert!(scrobble_eligible(30.0, 60.0));
}
