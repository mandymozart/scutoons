//! The deck's sensor readings for its module nodes (#1214): a platform adapter writes a sensor's status and channels,
//! latest wins; every module node that declares the sensor takes the reading before its next call. One seqlock per
//! sensor (deck-core's), so the audio thread never waits and never allocates. A sensor nobody writes stays Unavailable.
//!
//! #1215 U12: the one writer for every sensor family and platform (A6) is here, in the universal core, so a native deck,
//! the browser's engine and a headless deck write a reading the same way: an adapter hands over a [`Reading`], [`adopt`]
//! puts it in the sensors and says its state to the platform's report (a closure – deck-native's flash side, or none), and
//! [`adopt_camera`] folds a tracker's sample with deck-core's `fold_camera` (U1) instead of the platform copying a rule.
use deck_core::sensors::{fold_camera, CameraSample};
use deck_core::tempo::SeqLock;
use deck_module::layout::MAX_SENSORS;
pub use deck_module::{Sensor, Status};

/// the most channels a sensor has
pub const MAX_CHANNELS: usize = max_channels();
/// the status word, then the channels two to a word
const WORDS: usize = 1 + MAX_CHANNELS.div_ceil(2);

const fn max_channels() -> usize {
    let (mut i, mut most) = (0, 0);
    while i < Sensor::ALL.len() {
        let c = Sensor::ALL[i].channels() as usize;
        if c > most {
            most = c;
        }
        i += 1;
    }
    most
}

/// The deck's readings, one per sensor (`Handles::sensors`). One writer per sensor: the platform's adapter for it.
#[derive(Default)]
pub struct Sensors {
    slots: [SeqLock<WORDS>; MAX_SENSORS],
}

impl Sensors {
    /// `sensor`'s newest reading: its status and channels (missing ones are zero, extra ones are cut)
    pub fn set(&self, sensor: Sensor, status: Status, values: &[f32]) {
        let mut w = [0u64; WORDS];
        w[0] = status as u64;
        for (i, v) in values.iter().take(sensor.channels() as usize).enumerate() {
            w[1 + i / 2] |= u64::from(v.to_bits()) << (32 * (i % 2));
        }
        self.slots[sensor as usize].write(w);
    }

    /// `sensor`'s reading when it is newer than `seen` (0 = none taken yet): its version and status, the channels into
    /// `into` (as many as it holds)
    #[cfg_attr(not(feature = "modules"), allow(dead_code))]
    pub(crate) fn newer(&self, sensor: Sensor, seen: u64, into: &mut [f32]) -> Option<(u64, Status)> {
        let (v, w) = self.slots[sensor as usize].read()?;
        if v == seen {
            return None;
        }
        for (i, x) in into.iter_mut().take(sensor.channels() as usize).enumerate() {
            *x = f32::from_bits((w[1 + i / 2] >> (32 * (i % 2))) as u32);
        }
        Some((v, Status::from_u32(w[0] as u32)))
    }
}

impl Sensors {
    /// #1255: `sensor`'s reading when it is newer than `seen`, for a host that maps it onto controls (a deck's
    /// `motion tilt.x <path>` lines): the same read a module node takes ([`Sensors::newer`]).
    pub fn latest(&self, sensor: Sensor, seen: u64, into: &mut [f32]) -> Option<(u64, Status)> {
        self.newer(sensor, seen, into)
    }
}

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

/// The one seam (#1215 U9): `reading` into the deck's sensors, and its state to `say` (the platform's report – a deck's
/// flash side, `()` where nothing at the deck hears one). The sensors are written first: a block already running may then
/// take the new reading, and the report never gates a module.
pub fn adopt(sensors: &Sensors, say: &mut dyn FnMut(Sensor, Status), reading: &Reading) {
    sensors.set(reading.sensor, reading.status, reading.channels());
    say(reading.sensor, reading.status);
}

/// One camera sample through the seam into the two camera sensors: `camera.face` (the 52 blendshapes, then the head's
/// yaw, pitch and roll) and `camera.motion` (the frame's energy, its centroid x y, the mean luma). The fold and the ranges
/// are deck-core's (`fold_camera`), so an adapter hands over the model's raw sample and copies no rule.
pub fn adopt_camera(sensors: &Sensors, say: &mut dyn FnMut(Sensor, Status), sample: &CameraSample) {
    let values = fold_camera(sample);
    let face = values.face_entries().map(|(_, value)| value);
    let frame = values.frame_entries().map(|(_, value)| value);
    adopt(sensors, say, &Reading::live(Sensor::CameraFace, &face));
    adopt(sensors, say, &Reading::live(Sensor::CameraMotion, &frame));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_is_taken_once_per_write_with_its_channels_in_place() {
        let s = Sensors::default();
        let mut buf = [0.0f32; MAX_CHANNELS];
        assert_eq!(MAX_CHANNELS, 55);
        assert!(s.newer(Sensor::Motion, 0, &mut buf).is_none(), "nobody wrote: nothing");
        let sample: Vec<f32> = (1..=12).map(|i| i as f32).collect();
        s.set(Sensor::Motion, Status::Live, &sample);
        let (v, status) = s.newer(Sensor::Motion, 0, &mut buf).unwrap();
        assert_eq!(status, Status::Live);
        assert_eq!(&buf[..11], &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 0.0], "ten channels, the rest cut");
        assert!(s.newer(Sensor::Motion, v, &mut buf).is_none(), "taken: nothing new");
        assert!(s.newer(Sensor::Position, 0, &mut buf).is_none(), "another sensor is its own");
        s.set(Sensor::Motion, Status::Denied, &[]);
        let (_, status) = s.newer(Sensor::Motion, v, &mut buf).unwrap();
        assert_eq!((status, buf[0]), (Status::Denied, 0.0));
    }

    /// #1215 U12: the one writer (A6) – a reading's channels reach the sensor they name, and its state goes to the
    /// report in the same call (deck-native's flash side in a deck, `()` in a test or a headless deck).
    #[test]
    fn the_seam_writes_the_sensors_and_says_the_state_once() {
        let sensors = Sensors::default();
        let mut said: Vec<(&'static str, Status)> = Vec::new();
        adopt(&sensors, &mut |sensor: Sensor, status: Status| said.push((sensor.name(), status)), &Reading::live(Sensor::Motion, &[1.0, 2.0, 3.0]));
        assert_eq!(said, [("motion", Status::Live)]);
        let mut buf = [0.0f32; MAX_CHANNELS];
        let (_, status) = sensors.newer(Sensor::Motion, 0, &mut buf).unwrap();
        assert_eq!((status, buf[0], buf[1], buf[2]), (Status::Live, 1.0, 2.0, 3.0), "the reading is the sensor's newest");
        // a camera sample is the two camera sensors, folded by deck-core's one rule
        let sample = CameraSample { shapes: [0.5; 52], yaw: 0.0, pitch: 0.0, roll: 0.0, energy: 0.25, centroid: [0.5, 0.5], luma: 0.75, at_ms: 0.0 };
        adopt_camera(&sensors, &mut |_sensor: Sensor, _status: Status| {}, &sample);
        let (_, face) = sensors.newer(Sensor::CameraFace, 0, &mut buf).unwrap();
        assert_eq!((face, buf[0]), (Status::Live, 0.5));
        let (_, frame) = sensors.newer(Sensor::CameraMotion, 0, &mut buf).unwrap();
        assert_eq!((frame, buf[0], buf[3]), (Status::Live, 0.25, 0.75), "energy … mean luma in CAMERA_MOTION_ORDER");
    }
}
