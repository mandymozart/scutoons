//! Motion input events (`#1214`): timestamped motion samples in deck-core's channel semantics become the one device
//! event, `motion.shake`. The detector and its threshold/cap are deck-core's; this adapter only puts the event into
//! deck-events' vocabulary. Continuous tilt/turn/acceleration stay control sources, never events.
use crate::event::Event;
use crate::names::{Names, Sym};
use deck_core::sensors::{MotionSample, ShakeDetector};

/// a shake of the device, rate-capped by deck-core's sensor rules
pub const SHAKE: &str = "motion.shake";

/// The motion device input adapter: control-thread state behind the platform's sensor seam. `feed` is latest-input
/// in, event out; samples below the shake threshold or inside the cap are consumed without an event.
pub struct Motion {
    shake: Sym,
    detector: ShakeDetector,
    source: Option<String>,
}

impl Motion {
    /// `source`: where the samples come from (`motion:phone`); it is metadata on the event, not address grammar.
    pub fn new(names: &mut Names, source: Option<&str>) -> Motion {
        Motion {
            shake: names.event(SHAKE).expect("a domain name"),
            detector: ShakeDetector::new(),
            source: source.map(str::to_string),
        }
    }

    /// One raw sample. True means it is the rate-capped shake and exactly one trigger was appended to `out`.
    pub fn feed(&mut self, sample: &MotionSample, out: &mut Vec<Event>) -> bool {
        if !self.detector.push(sample) {
            return false;
        }
        let mut event = Event::now(self.shake);
        event.source = self.source.clone();
        out.push(event);
        true
    }

    /// Forget the cap's last shake (a new sensor session starts clean).
    pub fn reset(&mut self) {
        self.detector.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_core::sensors::GRAVITY;

    fn spike(at_ms: f64) -> MotionSample {
        MotionSample::new([0.0, 0.0, GRAVITY + 9.0], [0.0; 3], [0.0, 0.0, 0.0, 1.0], at_ms)
    }

    #[test]
    fn a_sample_burst_is_one_motion_shake_event() {
        let mut names = Names::new();
        let mut motion = Motion::new(&mut names, Some("motion:phone"));
        let mut out = Vec::new();
        assert!(!motion.feed(&MotionSample::new([0.0, 0.0, GRAVITY], [0.0; 3], [0.0, 0.0, 0.0, 1.0], 0.0), &mut out));
        for at in [100.0, 125.0, 150.0, 599.0] {
            motion.feed(&spike(at), &mut out);
        }
        assert_eq!(out.len(), 1, "the burst inside the cap is exactly one event");
        assert_eq!(names.name(out[0].name), SHAKE);
        assert_eq!(out[0].start, crate::Time::Now, "a shake is a trigger on arrival");
        assert_eq!(out[0].source.as_deref(), Some("motion:phone"));
        assert!(motion.feed(&spike(600.0), &mut out), "the cap boundary fires the next shake");
        assert_eq!(out.len(), 2);
        motion.reset();
        assert!(motion.feed(&spike(610.0), &mut out), "a new session starts clean");
    }
}
