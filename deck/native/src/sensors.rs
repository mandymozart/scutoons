//! #1215 U9: the one seam from a platform adapter's reading into the deck. An adapter – the native camera's helper, the
//! phone's `hand.motion`, a test – says what it read; the seam writes it in the two places the deck already reads a
//! sensor from:
//! - deck-engine's `Sensors` (engine/sensors.rs): the module nodes that declare the sensor take the newest reading before
//!   their next call, and a block whose `needs` sensor is not live is not run (module-host's `missing_need`);
//! - the deck's report (deck-show's `Flashed::set_sensor`): the line the person at the deck and the conductor hear, once
//!   per state – `camera.face: unavailable` when nothing answers.
//!
//! One writer for every family and every platform (A6). The mechanism is deck-engine's (`Reading`, `Report`, `adopt`,
//! `adopt_camera`, engine/sensors.rs), so the native deck, a headless deck and the browser's engine write a reading the
//! same way; this file is the native deck's side of it – what a reading's state is said to here (the flash thread, which
//! owns `Flashed`), and the phone's `hand.motion` in the deck's terms. The engine's sensors never wait and never allocate
//! (a seqlock per sensor, latest wins); a reading is cut to its sensor's channel count, and an adapter's state without
//! channels writes none.
//!
//! The adapter hands over numbers in the wire order deck-core already names them in (`CAMERA_FACE_ORDER`,
//! `CAMERA_MOTION_ORDER`, the motion's ten channels): no rule is copied here, and `adopt_camera` folds a tracker sample
//! with deck-core's `fold_camera` (U1) rather than in the platform.
pub use deck_engine::sensors::Reading;
#[cfg(feature = "live")]
use deck_engine::sensors::{Sensor, Sensors, Status};

/// Where a reading's state is said: the deck's flash side (`Flashed::set_sensor`), a closure, or `()` when nothing at
/// the deck does. Whether a state was already said is the report's own (`Flashed::set_sensor` says a change once,
/// ready.rs). The trait is the deck's, not the core's: a foreign crate's type (`Flashed`) may implement a local trait.
pub trait Report {
    fn set_sensor(&mut self, sensor: deck_engine::sensors::Sensor, status: deck_engine::sensors::Status);
}

impl Report for () {
    fn set_sensor(&mut self, _sensor: deck_engine::sensors::Sensor, _status: deck_engine::sensors::Status) {}
}

impl<F: FnMut(deck_engine::sensors::Sensor, deck_engine::sensors::Status)> Report for F {
    fn set_sensor(&mut self, sensor: deck_engine::sensors::Sensor, status: deck_engine::sensors::Status) {
        self(sensor, status);
    }
}

/// The one seam (#1215 U9, A6): `reading` into the deck's sensors and its state to `report`; deck-engine's `adopt` is
/// the mechanism, this is the deck's word for where the state goes.
pub fn adopt(sensors: &deck_engine::sensors::Sensors, report: &mut impl Report, reading: &Reading) {
    deck_engine::sensors::adopt(
        sensors,
        &mut |sensor: deck_engine::sensors::Sensor, status: deck_engine::sensors::Status| report.set_sensor(sensor, status),
        reading,
    );
}

/// One camera sample through the seam into the two camera sensors: `camera.face` (the 52 blendshapes, then the head's
/// yaw, pitch and roll) and `camera.motion` (the frame's energy, its centroid x y, the mean luma). The fold and the ranges
/// are deck-core's (`fold_camera`), so an adapter hands over the model's raw sample and copies no rule.
pub fn adopt_camera(sensors: &deck_engine::sensors::Sensors, report: &mut impl Report, sample: &deck_core::sensors::CameraSample) {
    deck_engine::sensors::adopt_camera(
        sensors,
        &mut |sensor: deck_engine::sensors::Sensor, status: deck_engine::sensors::Status| report.set_sensor(sensor, status),
        sample,
    );
}

/// the deck's flash side is a [`Report`]: the flash thread owns `Flashed`, so live/flash.rs's `In::Sensor` sends the
/// state there and calls this
#[cfg(feature = "live")]
impl Report for deck_show::flashed::Flashed {
    fn set_sensor(&mut self, sensor: Sensor, status: Status) {
        deck_show::flashed::Flashed::set_sensor(self, sensor, status);
    }
}

/// One heard phone motion (`hand.motion`, #1214) through the same seam (A6): its ten channels while the phone is live
/// (deck-module's `Sensor::Motion` order – accel x y z, rotation rate x y z, orientation x y z w), its state otherwise.
/// No rule is copied: the channels are the wire's, the sensor's order is deck-module's, and the state word is the
/// phone's (protocol's `MotionStatus`) mapped once, here.
#[cfg(feature = "live")]
pub fn adopt_motion(sensors: &Sensors, report: &mut impl Report, motion: &protocol::HandMotion) {
    adopt(sensors, report, &motion_reading(motion));
}

/// A heard `hand.motion` as the seam's reading (see [`adopt_motion`]); its own function so the mapping can be read
/// without a deck.
#[cfg(feature = "live")]
fn motion_reading(motion: &protocol::HandMotion) -> Reading {
    match motion.status {
        protocol::MotionStatus::Live => {
            let mut channels = [0.0f32; protocol::HAND_MOTION_CHANNELS];
            let n = motion.v.len().min(channels.len());
            for (channel, value) in channels.iter_mut().zip(&motion.v[..n]) {
                *channel = *value as f32;
            }
            Reading::live(Sensor::Motion, &channels[..n])
        }
        protocol::MotionStatus::Denied => Reading::state(Sensor::Motion, Status::Denied),
        protocol::MotionStatus::Unavailable => Reading::state(Sensor::Motion, Status::Unavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_engine::sensors::{Sensor, Sensors, Status};

    #[test]
    fn a_reading_is_cut_to_its_sensor_and_a_state_has_no_channels() {
        let values: Vec<f32> = (0..56).map(|i| i as f32).collect();
        let face = Reading::live(Sensor::CameraFace, &values);
        assert_eq!(face.sensor(), Sensor::CameraFace);
        assert_eq!(face.status(), Status::Live);
        assert_eq!(face.channels().len(), 55, "camera.face has 55 channels; the 56th is cut");
        assert_eq!(face.channels()[25], 25.0);
        let motion = Reading::live(Sensor::CameraMotion, &values);
        assert_eq!(motion.channels(), &[0.0, 1.0, 2.0, 3.0], "camera.motion has four");
        let none = Reading::state(Sensor::CameraFace, Status::Unavailable);
        assert_eq!((none.status(), none.channels().len()), (Status::Unavailable, 0));
        let short = Reading::live(Sensor::CameraFace, &[1.0, 2.0]);
        assert_eq!(short.channels(), &[1.0, 2.0], "fewer channels are fewer, not padded in the reading");
    }

    #[test]
    fn a_camera_sample_is_written_as_both_camera_sensors() {
        let sensors = Sensors::default();
        let sample = deck_core::sensors::CameraSample {
            shapes: [0.25; 52],
            yaw: 0.5,
            pitch: -0.25,
            roll: 0.0,
            energy: 0.5,
            centroid: [0.25, 0.75],
            luma: 0.125,
            at_ms: 1.0,
        };
        let said = {
            let mut said: Vec<(&'static str, Status)> = Vec::new();
            adopt_camera(&sensors, &mut |sensor: Sensor, status: Status| said.push((sensor.name(), status)), &sample);
            said
        };
        assert_eq!(said, [("camera.face", Status::Live), ("camera.motion", Status::Live)]);
        // and a state is said alone (nothing written to either sensor's channels)
        let said = {
            let mut said: Vec<(&'static str, Status)> = Vec::new();
            adopt(&sensors, &mut |sensor: Sensor, status: Status| said.push((sensor.name(), status)), &Reading::state(Sensor::CameraFace, Status::Denied));
            said
        };
        assert_eq!(said, [("camera.face", Status::Denied)]);
    }

    /// #1215 U12: the phone's `hand.motion` is the same seam, not a second writer (A6) – the wire's ten channels in
    /// deck-module's `Sensor::Motion` order, and the phone's state word as the deck's.
    #[cfg(feature = "live")]
    #[test]
    fn a_heard_hand_motion_is_the_motion_sensor_through_the_same_seam() {
        let live = protocol::HandMotion { t: 12.0, status: protocol::MotionStatus::Live, v: (1..=10).map(f64::from).collect() };
        let reading = motion_reading(&live);
        assert_eq!((reading.sensor().name(), reading.status()), ("motion", Status::Live));
        assert_eq!(reading.channels(), &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0], "accel x y z, rotation x y z, orientation x y z w in the wire's order");
        let denied = protocol::HandMotion { t: 13.0, status: protocol::MotionStatus::Denied, v: Vec::new() };
        let reading = motion_reading(&denied);
        assert_eq!((reading.sensor().name(), reading.status(), reading.channels().len()), ("motion", Status::Denied, 0), "a state carries no channels");
        let absent = protocol::HandMotion { t: 14.0, status: protocol::MotionStatus::Unavailable, v: Vec::new() };
        assert_eq!(motion_reading(&absent).status(), Status::Unavailable);
        // through the deck's seam: the report hears the change once, as every family does
        let sensors = Sensors::default();
        let mut said: Vec<(&'static str, Status)> = Vec::new();
        adopt_motion(&sensors, &mut |sensor: Sensor, status: Status| said.push((sensor.name(), status)), &live);
        assert_eq!(said, [("motion", Status::Live)]);
    }

    /// #1215 U12: the report line – a camera that answers nothing is the deck's `camera.face: unavailable` through the
    /// same seam, said once per change by the flash side (the live/flash.rs `In::Sensor` bridge hands it there).
    #[cfg(feature = "live")]
    #[test]
    fn a_missing_camera_is_the_deck_s_report_line() {
        let mut flash = deck_show::flashed::Flashed::new("left", "native");
        adopt(&Sensors::default(), &mut flash, &Reading::state(Sensor::CameraFace, Status::Unavailable));
        let reports = flash.reports();
        let report = reports.into_iter().next().expect("a state that changed is a report");
        let lacks = report.lacks.unwrap_or_default();
        assert!(lacks.iter().any(|line| line == "camera.face: unavailable"), "the report says what the deck lacks: {lacks:?}");
        // the same state again is no second line (`ready::Deck::set_sensor` says a change once)
        adopt(&Sensors::default(), &mut flash, &Reading::state(Sensor::CameraFace, Status::Unavailable));
        assert_eq!(flash.reports().len(), 0, "the same state is no new report");
    }
}
