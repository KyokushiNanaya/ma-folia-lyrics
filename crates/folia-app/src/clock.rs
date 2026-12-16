// Monotonic lyric clock. Music Assistant snapshots anchor media time; frames only sample it.

use folia_ma::types::PlaybackState;

const HARD_RESYNC_SECONDS: f64 = 0.35;
const SLEW_WINDOW_SECONDS: f64 = 0.8;
const TRUSTED_WALL_AGE_SECONDS: f64 = 30.0;

#[derive(Debug, Clone)]
pub struct PlaybackClock {
    position: f64,
    base_speed: f64,
    pending_trim: f64,
    running: bool,
    uncertain: bool,
    last_now: f64,
}

impl PlaybackClock {
    pub fn new(now: f64) -> Self {
        Self { position: 0.0, base_speed: 1.0, pending_trim: 0.0, running: false, uncertain: false, last_now: now }
    }

    pub fn is_running(&self) -> bool {
        self.running && !self.uncertain
    }

    pub fn position(&mut self, now: f64) -> f64 {
        self.advance(now);
        self.position
    }

    pub fn reset(&mut self, now: f64) {
        self.advance(now);
        self.position = 0.0;
        self.pending_trim = 0.0;
        self.running = false;
        self.uncertain = false;
    }

    /// Uses Music Assistant's queue timing fields. Wall-clock correction is only trusted for a fresh report.
    pub fn observe_queue(
        &mut self,
        elapsed: f64,
        elapsed_last_updated: Option<f64>,
        speed: f64,
        state: PlaybackState,
        received_unix: f64,
        now: f64,
    ) {
        let speed = if speed.is_finite() && speed > 0.0 { speed } else { 1.0 };
        let elapsed = if elapsed.is_finite() { elapsed.max(0.0) } else { 0.0 };
        let wall_age = elapsed_last_updated.map(|stamp| received_unix - stamp);
        if state == PlaybackState::Playing && wall_age.is_some_and(|age| age > TRUSTED_WALL_AGE_SECONDS) {
            self.freeze(now);
            return;
        }
        let trusted_age = wall_age.filter(|age| state == PlaybackState::Playing && *age >= -0.25);
        let reported = trusted_age.map_or(elapsed, |age| elapsed + age.max(0.0) * speed);
        self.observe(reported, speed, state, now);
    }

    /// An elapsed-time event is already corrected when Music Assistant emits it, so it anchors at receipt.
    pub fn observe_elapsed(&mut self, elapsed: f64, speed: f64, state: PlaybackState, now: f64) {
        if elapsed.is_finite() {
            self.observe(elapsed.max(0.0), speed, state, now);
        }
    }

    fn observe(&mut self, reported: f64, speed: f64, state: PlaybackState, now: f64) {
        self.advance(now);
        match state {
            PlaybackState::Playing => {
                let was_running = self.running && !self.uncertain;
                let error = reported - self.position;
                if !was_running || error.abs() > HARD_RESYNC_SECONDS {
                    self.position = reported;
                    self.pending_trim = 0.0;
                } else {
                    self.pending_trim = error;
                }
                self.base_speed = speed;
                self.running = true;
                self.uncertain = false;
            }
            PlaybackState::Paused => {
                self.position = reported;
                self.pending_trim = 0.0;
                self.running = false;
                self.uncertain = false;
            }
            PlaybackState::Idle => {
                self.position = reported;
                self.pending_trim = 0.0;
                self.running = false;
                self.uncertain = false;
            }
            PlaybackState::Unknown => self.freeze(now),
        }
        self.last_now = now;
    }

    /// No trustworthy position is available. Hold the last estimate until an authoritative report arrives.
    pub fn freeze(&mut self, now: f64) {
        self.advance(now);
        self.running = false;
        self.uncertain = true;
        self.pending_trim = 0.0;
    }

    fn advance(&mut self, now: f64) {
        if !now.is_finite() || now < self.last_now {
            return;
        }
        let dt = now - self.last_now;
        self.last_now = now;
        if !self.is_running() || dt == 0.0 {
            return;
        }
        let correction = if self.pending_trim == 0.0 {
            0.0
        } else {
            let fraction = (dt / SLEW_WINDOW_SECONDS).min(1.0);
            let correction = self.pending_trim * fraction;
            self.pending_trim -= correction;
            correction
        };
        self.position = (self.position + self.base_speed * dt + correction).max(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_freezes_and_resume_requires_a_new_anchor() {
        let mut clock = PlaybackClock::new(0.0);
        clock.observe_elapsed(10.0, 1.0, PlaybackState::Playing, 0.0);
        assert!((clock.position(1.0) - 11.0).abs() < 1e-9);
        clock.observe_elapsed(11.0, 1.0, PlaybackState::Paused, 1.0);
        assert!((clock.position(5.0) - 11.0).abs() < 1e-9);
        assert!(!clock.is_running());
        clock.observe_elapsed(30.0, 1.0, PlaybackState::Playing, 5.0);
        assert!((clock.position(6.0) - 31.0).abs() < 1e-9);
    }

    #[test]
    fn small_drift_slews_without_a_jump() {
        let mut clock = PlaybackClock::new(0.0);
        clock.observe_elapsed(10.0, 1.0, PlaybackState::Playing, 0.0);
        clock.observe_elapsed(10.2, 1.0, PlaybackState::Playing, 0.1);
        let immediate = clock.position(0.1);
        assert!((immediate - 10.1).abs() < 1e-6);
        assert!((clock.position(0.9) - 11.0).abs() < 0.001);
    }

    #[test]
    fn seek_and_repeat_restart_snap() {
        let mut clock = PlaybackClock::new(0.0);
        clock.observe_elapsed(40.0, 1.0, PlaybackState::Playing, 0.0);
        clock.observe_elapsed(5.0, 1.0, PlaybackState::Playing, 0.1);
        assert!((clock.position(0.1) - 5.0).abs() < 1e-9);
        clock.reset(0.2);
        clock.observe_elapsed(0.0, 1.0, PlaybackState::Playing, 0.2);
        assert!((clock.position(0.5) - 0.3).abs() < 1e-9);
    }

    #[test]
    fn speed_and_wall_correction_are_applied() {
        let mut clock = PlaybackClock::new(0.0);
        clock.observe_queue(100.0, Some(1000.0), 1.5, PlaybackState::Playing, 1001.0, 0.0);
        assert!((clock.position(1.0) - 103.0).abs() < 1e-6);
    }

    #[test]
    fn clock_skew_falls_back_to_receipt_anchoring_and_uncertainty_freezes() {
        let mut clock = PlaybackClock::new(0.0);
        clock.observe_queue(20.0, Some(9000.0), 1.0, PlaybackState::Playing, 1000.0, 0.0);
        assert!((clock.position(1.0) - 21.0).abs() < 1e-9);
        clock.freeze(1.0);
        assert!((clock.position(8.0) - 21.0).abs() < 1e-9);
        clock.freeze(2.0);
        assert!((clock.position(4.0) - 21.0).abs() < 1e-9);
        clock.observe_elapsed(22.0, 1.0, PlaybackState::Playing, 8.0);
        assert!((clock.position(9.0) - 23.0).abs() < 1e-9);
    }
}
