//! #1215 U9: the one seam from a platform adapter's reading into the deck. An adapter – the native camera's helper, the
//! phone's `hand.motion`, a test – says what it read; this file writes it in the two places the deck already reads a
//! sensor from:
//! - deck-engine's `Sensors` (engine/sensors.rs): the module nodes that declare the sensor take the newest reading before
//!   their next call, and a block whose `needs` sensor is not live is not run (module-host's `missing_need`);
//! - the deck's report (deck-show's `Flashed::set_sensor`): the line the person at the deck and the conductor hear, once
//!   per state – `camera.face: unavailable` when nothing answers.
//!
//! One writer for every family and every platform (A6), so `hand.motion` uses this too – the piece #1214 left open. The
//! engine's sensors never wait and never allocate (a seqlock per sensor, latest wins); a reading is cut to its sensor's
//! channel count, and an adapter's state without channels writes none.
//!
//! The adapter hands over numbers in the wire order deck-core already names them in (`CAMERA_FACE_ORDER`,
//! `CAMERA_MOTION_ORDER`, the motion's ten channels): no rule is copied here, and `adopt_camera` folds a tracker sample
//! with deck-core's `fold_camera` (U1) rather than in the platform.
use deck_core::sensors::{fold_camera, CameraSample};
use deck_engine::sensors::{Sensor, Sensors, Status, MAX_CHANNELS};

/// One reading an adapter made: the sensor, its state, and its channels in the sensor's wire order (the order deck-core
/// names: the 52 blendshapes then yaw, pitch and roll for `camera.face`; `CAMERA_MOTION_ORDER` for `camera.motion`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    sensor: Sensor,
    status: Status,
    channels: [f32; MAX_CHANNELS],
    len: usize,
}

impl Reading {
    /// A live reading: `channels` in the sensor's wire order. Extra ones are cut and missing ones read zero, as the
    /// engine's `Sensors::set` does; a reading never carries more than [`MAX_CHANNELS`].
    pub fn live(sensor: Sensor, channels: &[f32]) -> Reading {
        let mut values = [0.0; MAX_CHANNELS];
        let n = channels.len().min(sensor.channels() as usize).min(MAX_CHANNELS);
        values[..n].copy_from_slice(&channels[..n]);
        Reading { sensor, status: Status::Live, channels: values, len: n }
    }

    /// A state with no channels: `Unavailable` or `Denied` when nothing answers (the adapter's one word), or `Asking`
    /// before the person at the deck has answered.
    pub fn state(sensor: Sensor, status: Status) -> Reading {
        Reading { sensor, status, channels: [0.0; MAX_CHANNELS], len: 0 }
    }

    pub fn sensor(&self) -> Sensor {
        self.sensor
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// the channels in the sensor's wire order, as many as the adapter gave (at most the sensor's own count)
    pub fn channels(&self) -> &[f32] {
        &self.channels[..self.len]
    }
}

/// Where a reading's state is said: the deck's flash side (`Flashed::set_sensor`), a channel to the thread that holds it,
/// or `()` when nothing at the deck does. Whether a state was already said is the report's own (`Flashed::set_sensor`
/// says a change once, ready.rs).
pub trait Report {
    fn set_sensor(&mut self, sensor: Sensor, status: Status);
}

impl Report for () {
    fn set_sensor(&mut self, _sensor: Sensor, _status: Status) {}
}

impl<F: FnMut(Sensor, Status)> Report for F {
    fn set_sensor(&mut self, sensor: Sensor, status: Status) {
        self(sensor, status);
    }
}

#[cfg(feature = "live")]
impl Report for deck_show::flashed::Flashed {
    fn set_sensor(&mut self, sensor: Sensor, status: Status) {
        deck_show::flashed::Flashed::set_sensor(self, sensor, status);
    }
}

/// The one seam (#1215 U9): `reading` into where the deck reads it. `sensors` is a deck's (`Handles::sensors`, an `Arc`
/// any thread may hold), `report` is the deck's flash side where it has one. The sensors are written first: a block
/// already running may then take the new reading, and the report never gates a module.
pub fn adopt(sensors: &Sensors, report: &mut impl Report, reading: &Reading) {
    sensors.set(reading.sensor, reading.status, reading.channels());
    report.set_sensor(reading.sensor, reading.status);
}

/// One camera sample through the seam into the two camera sensors: `camera.face` (the 52 blendshapes, then the head's
/// yaw, pitch and roll) and `camera.motion` (the frame's energy, its centroid x y, the mean luma). The fold and the ranges
/// are deck-core's (`fold_camera`), so an adapter hands over the model's raw sample and copies no rule.
pub fn adopt_camera(sensors: &Sensors, report: &mut impl Report, sample: &CameraSample) {
    let values = fold_camera(sample);
    let face = values.face_entries().map(|(_, value)| value);
    let frame = values.frame_entries().map(|(_, value)| value);
    adopt(sensors, report, &Reading::live(Sensor::CameraFace, &face));
    adopt(sensors, report, &Reading::live(Sensor::CameraMotion, &frame));
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let sample = CameraSample {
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
}
