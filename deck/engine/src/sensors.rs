//! The deck's sensor readings for its module nodes (#1214): a platform adapter writes a sensor's status and channels,
//! latest wins; every module node that declares the sensor takes the reading before its next call. One seqlock per
//! sensor (deck-core's), so the audio thread never waits and never allocates. A sensor nobody writes stays Unavailable.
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
}
