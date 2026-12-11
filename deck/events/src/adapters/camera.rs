//! Camera input events (`#1215` U7): timestamped camera samples in deck-core's channel semantics become the one device
//! event, `face.blink`. The detector and its threshold/cap are deck-core's; this adapter only puts the event into
//! deck-events' vocabulary. Continuous expressions, head pose and the frame's motion/luma stay control sources, never
//! events.
use crate::event::Event;
use crate::names::{Names, Sym};
use deck_core::sensors::{BlinkDetector, CameraSample};

/// a blink of both eyes, rate-capped by deck-core's sensor rules
pub const BLINK: &str = "face.blink";

/// The camera device input adapter: control-thread state behind the platform's sensor seam. `feed` is latest-input in,
/// event out; a sample that is not a blink, is still shut, or falls inside the cap is consumed without an event.
pub struct Camera {
    blink: Sym,
    detector: BlinkDetector,
    source: Option<String>,
}

impl Camera {
    /// `source`: where the samples come from (`camera:face`); it is metadata on the event, not address grammar.
    pub fn new(names: &mut Names, source: Option<&str>) -> Camera {
        Camera {
            blink: names.event(BLINK).expect("a domain name"),
            detector: BlinkDetector::new(),
            source: source.map(str::to_string),
        }
    }

    /// One raw sample. True means it is the rate-capped blink and exactly one trigger was appended to `out`.
    pub fn feed(&mut self, sample: &CameraSample, out: &mut Vec<Event>) -> bool {
        if !self.detector.push(sample) {
            return false;
        }
        let mut event = Event::now(self.blink);
        event.source = self.source.clone();
        out.push(event);
        true
    }

    /// Forget the cap's last blink (a new sensor session starts clean).
    pub fn reset(&mut self) {
        self.detector.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(at_ms: f64, closed: f32) -> CameraSample {
        let mut shapes = [0.0; 52];
        shapes[deck_core::sensors::FACE_EYE_BLINK_LEFT] = closed;
        shapes[deck_core::sensors::FACE_EYE_BLINK_RIGHT] = closed;
        CameraSample { shapes, yaw: 0.0, pitch: 0.0, roll: 0.0, energy: 0.0, centroid: [0.0; 2], luma: 0.0, at_ms }
    }

    /// #1215 U7: a closed burst is exactly one `face.blink`; the cap refuses the next one, and a wink is not a blink.
    #[test]
    fn a_blink_burst_is_one_camera_blink_event() {
        let mut names = Names::new();
        let mut camera = Camera::new(&mut names, Some("camera:face"));
        let mut out = Vec::new();
        assert!(!camera.feed(&sample(0.0, 0.0), &mut out), "open eyes");
        assert!(camera.feed(&sample(100.0, 0.9), &mut out), "the first closed frame is the blink");
        assert!(!camera.feed(&sample(125.0, 0.9), &mut out), "still shut: no second blink");
        assert!(!camera.feed(&sample(150.0, 0.9), &mut out));
        assert_eq!(out.len(), 1, "the burst inside the cap is exactly one event");
        assert_eq!(names.name(out[0].name), BLINK);
        assert_eq!(out[0].start, crate::Time::Now, "a blink is a trigger on arrival");
        assert_eq!(out[0].source.as_deref(), Some("camera:face"));
        assert!(!camera.feed(&sample(200.0, 0.0), &mut out), "eyes open again");
        assert!(!camera.feed(&sample(300.0, 0.9), &mut out), "a second blink inside the cap is none");
        assert!(!camera.feed(&sample(350.0, 0.0), &mut out), "the refused blink still opened the eyes");
        assert!(camera.feed(&sample(400.0, 0.9), &mut out), "past the cap the next blink fires");
        assert_eq!(out.len(), 2);
        let mut wink = sample(500.0, 0.9);
        wink.shapes[deck_core::sensors::FACE_EYE_BLINK_RIGHT] = 0.0;
        assert!(!camera.feed(&wink, &mut out), "a wink is not a blink");
        camera.reset();
        assert!(camera.feed(&sample(510.0, 0.9), &mut out), "a new session starts clean");
        assert_eq!(out.len(), 3);
    }
}
