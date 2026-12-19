// MIT License - Copyright (c) 2026 eripum9
use crate::playback::{Track, scrobble_eligible};

#[derive(Default)]
pub struct Timeline {
    key: String,
    playing: bool,
    updated: u64,
    elapsed: u64,
    position: u64,
    observed: Option<f64>,
    pub started: u64,
    sent: bool,
}

impl Timeline {
    /// Monotonic time accounts for listening. The media clock is only a display hint.
    pub fn observe(&mut self, raw_key: &str, t: &Track, now: u64, wall: u64) -> bool {
        let playing = t.status == "playing";
        // A media clock wrapping at the expected end indicates repeat. A stale
        // sample or the passage of wall time alone must not restart a listen.
        let repeated = playing
            && self.playing
            && t.duration.is_finite()
            && t.duration > 6.
            && self
                .observed
                .is_some_and(|p| p >= t.duration - 3. && p <= t.duration)
            && t.position
                .is_some_and(|p| (0.0..=3.0).contains(&p) && Some(p) != self.observed)
            && self
                .position
                .saturating_add(now.saturating_sub(self.updated))
                >= (t.duration * 1000.) as u64;
        let changed = self.key != raw_key || repeated;
        if changed {
            *self = Self {
                key: raw_key.into(),
                started: wall / 1000,
                ..Default::default()
            };
        }
        let was_playing = self.playing;
        if was_playing {
            let delta = now.saturating_sub(self.updated);
            self.elapsed += delta.min(5000);
            self.position += delta;
        }
        if let Some(position) = t.position {
            let ms = (position * 1000.) as u64;
            if changed
                || !was_playing
                || (self.observed != t.position && ms.abs_diff(self.position) >= 1000)
            {
                self.position = ms;
            }
            self.observed = t.position;
        }
        self.updated = now;
        self.playing = playing;
        playing && !was_playing
    }
    pub fn start_ms(&self, wall: u64) -> Option<u64> {
        self.playing
            .then(|| wall.saturating_sub(self.position) / 1000 * 1000)
    }

    /// A frozen or missing media clock must not keep an ended song alive.
    /// Leave room for one late transport poll and rounded player timestamps.
    pub fn past_end(&self, duration: f64) -> bool {
        self.playing
            && duration.is_finite()
            && duration > 0.
            && self.position as f64 >= duration * 1000. + 5000.
    }
    pub fn take_scrobble(&mut self, duration: f64) -> bool {
        if self.sent || !scrobble_eligible(self.elapsed as f64 / 1000., duration) {
            return false;
        }
        self.sent = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completed_song_expires_until_real_progress_or_skip() {
        let mut clock = Timeline::default();
        let mut t = Track {
            status: "playing".into(),
            position: Some(150.),
            ..Default::default()
        };
        clock.observe("a", &t, 0, 500000);
        clock.observe("a", &t, 6000, 506000);
        assert!(clock.past_end(151.));
        assert!(!clock.past_end(0.));
        t.position = Some(2.);
        clock.observe("a", &t, 7000, 507000);
        assert!(!clock.past_end(151.));
        t.status = "paused".into();
        clock.observe("a", &t, 8000, 508000);
        clock.observe("a", &t, 900000, 1400000);
        assert!(!clock.past_end(151.));
    }
    #[test]
    fn empty_clock_does_not_reset_and_real_seek_works() {
        let mut clock = Timeline::default();
        let mut t = Track {
            status: "playing".into(),
            position: Some(12.),
            ..Default::default()
        };
        assert!(clock.observe("a", &t, 0, 50000));
        t.position = None;
        for i in 1..=8 {
            clock.observe("a", &t, i * 1000, 50000 + i * 1000);
            assert_eq!(clock.start_ms(50000 + i * 1000), Some(38000))
        }
        t.position = Some(0.);
        clock.observe("a", &t, 9000, 59000);
        assert_eq!(clock.start_ms(59000), Some(59000));
    }
    #[test]
    fn pause_seek_and_late_duration_never_double_count() {
        let mut clock = Timeline::default();
        let mut t = Track {
            status: "playing".into(),
            ..Default::default()
        };
        for i in 0..=15 {
            clock.observe("a", &t, i * 1000, i * 1000);
        }
        t.status = "paused".into();
        t.position = Some(210.);
        clock.observe("a", &t, 15000, 15000);
        assert_eq!(clock.start_ms(15000), None);
        t.status = "playing".into();
        clock.observe("a", &t, 90000, 90000);
        assert!(!clock.take_scrobble(60.));
        for i in 91..=105 {
            clock.observe("a", &t, i * 1000, i * 1000);
        }
        assert!(!clock.take_scrobble(0.));
        assert!(clock.take_scrobble(60.));
        assert!(!clock.take_scrobble(60.));
        clock.observe("b", &t, 106000, 106000);
        assert!(!clock.take_scrobble(60.));
    }
}
