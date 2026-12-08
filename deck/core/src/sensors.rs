//! The source values a motion or position sensor means in the deck (`#1214` U1). Adapters bring typed, timestamped
//! samples; this fold is the one place that turns them into the source addresses a mapping names. The values are
//! deterministic and platform-free: no DeviceMotion, Geolocation or IMU API exists here.
//!
//! Ranges: `motion:tilt.x` and `motion:tilt.y` are the gravity components on the phone's x/y axes, −1 … 1;
//! `motion:turn` is rotation rate around z, −1 … 1 at one turn per second; `motion:accel` is acceleration away from
//! gravity, 0 at rest … 1 at `ACCEL_FULL_SCALE`. `place:` is coarse unless the caller explicitly asks for
//! [`PlacePrecision::Precise`].

/// the source address of sideways tilt
pub const MOTION_TILT_X: &str = "motion:tilt.x";
/// the source address of forward/backward tilt
pub const MOTION_TILT_Y: &str = "motion:tilt.y";
/// the source address of turning around the phone's z axis
pub const MOTION_TURN: &str = "motion:turn";
/// the source address of acceleration away from gravity
pub const MOTION_ACCEL: &str = "motion:accel";
/// the shake event's source address
pub const MOTION_SHAKE: &str = "motion:shake";
/// the folded motion values' addresses in the order the wasm boundary hands them to a browser adapter
pub const MOTION_VALUE_ORDER: [&str; 4] = [MOTION_TILT_X, MOTION_TILT_Y, MOTION_TURN, MOTION_ACCEL];
/// the source address of latitude
pub const PLACE_LAT: &str = "place:lat";
/// the source address of longitude
pub const PLACE_LON: &str = "place:lon";
/// the source address of position accuracy in metres
pub const PLACE_ACCURACY: &str = "place:accuracy";

/// standard gravity, the rest magnitude of the accelerometer (m/s²)
pub const GRAVITY: f32 = 9.81;
/// the excess acceleration that reads as 1.0 (m/s²)
pub const ACCEL_FULL_SCALE: f32 = 20.0;
/// the excess acceleration at which [`ShakeDetector`] fires (as a folded `motion:accel` value)
pub const SHAKE_THRESHOLD: f32 = 0.35;
/// at most one shake in this many milliseconds
pub const SHAKE_CAP_MS: f64 = 500.0;
/// coarse positions are rounded to this many degrees (about 100 m)
pub const COARSE_STEP_DEGREES: f64 = 0.001;
/// the accuracy floor a coarse position reports (m)
pub const COARSE_ACCURACY_M: f32 = 100.0;

fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

fn q_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        ax * bw + aw * bx + ay * bz - az * by,
        ay * bw + aw * by + az * bx - ax * bz,
        az * bw + aw * bz + ax * by - ay * bx,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

fn q_axis_angle(axis: [f32; 3], angle: f32) -> [f32; 4] {
    let s = (angle / 2.0).sin();
    [axis[0] * s, axis[1] * s, axis[2] * s, (angle / 2.0).cos()]
}

/// Euler angles (rad) in the `YXZ` order the browser's DeviceOrientation conversion uses.
fn q_euler_yxz(x: f32, y: f32, z: f32) -> [f32; 4] {
    let [c1, c2, c3] = [(x / 2.0).cos(), (y / 2.0).cos(), (z / 2.0).cos()];
    let [s1, s2, s3] = [(x / 2.0).sin(), (y / 2.0).sin(), (z / 2.0).sin()];
    [
        s1 * c2 * c3 + c1 * s2 * s3,
        c1 * s2 * c3 - s1 * c2 * s3,
        c1 * c2 * s3 - s1 * s2 * c3,
        c1 * c2 * c3 + s1 * s2 * s3,
    ]
}

/// DeviceOrientationEvent's alpha/beta/gamma (degrees) and the screen angle into the phone orientation quaternion
/// `x/y/z/w`. This is the phone orientation, not the handheld camera's pose: it does not turn the camera out of the
/// phone's back. Non-finite angles read as zero.
pub fn orientation_quat(alpha: f32, beta: f32, gamma: f32, screen: f32) -> [f32; 4] {
    let d = std::f32::consts::PI / 180.0;
    let q = q_euler_yxz(finite(beta) * d, finite(alpha) * d, -finite(gamma) * d);
    q_mul(q, q_axis_angle([0.0, 0.0, 1.0], -finite(screen) * d))
}

/// One timestamped motion sample, already in the deck's channel semantics: acceleration x/y/z (m/s², gravity
/// included), rotation rate x/y/z (rad/s), orientation quaternion x/y/z/w. The fold uses acceleration and rotation;
/// the orientation rides along because it is part of the raw sample an adapter hands over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionSample {
    pub accel: [f32; 3],
    pub rotation: [f32; 3],
    pub orientation: [f32; 4],
    /// the adapter's clock, milliseconds
    pub at_ms: f64,
}

impl MotionSample {
    pub fn new(
        accel: [f32; 3],
        rotation: [f32; 3],
        orientation: [f32; 4],
        at_ms: f64,
    ) -> MotionSample {
        MotionSample {
            accel,
            rotation,
            orientation,
            at_ms,
        }
    }
}

/// The folded values behind the four `motion:` source addresses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionValues {
    pub tilt_x: f32,
    pub tilt_y: f32,
    pub turn: f32,
    pub accel: f32,
}

impl MotionValues {
    /// `(address, value)` in the vocabulary's order.
    pub fn entries(&self) -> [(&'static str, f32); 4] {
        [
            (MOTION_TILT_X, self.tilt_x),
            (MOTION_TILT_Y, self.tilt_y),
            (MOTION_TURN, self.turn),
            (MOTION_ACCEL, self.accel),
        ]
    }

    pub fn get(&self, address: &str) -> Option<f32> {
        match address {
            MOTION_TILT_X => Some(self.tilt_x),
            MOTION_TILT_Y => Some(self.tilt_y),
            MOTION_TURN => Some(self.turn),
            MOTION_ACCEL => Some(self.accel),
            _ => None,
        }
    }
}

/// Fold acceleration x/y/z and rotation around z into the deck's `motion:` source values. Non-finite input
/// components read as zero.
pub fn fold_motion_parts(ax: f32, ay: f32, az: f32, rz: f32) -> MotionValues {
    let [ax, ay, az] = [ax, ay, az].map(finite);
    let turn = finite(rz) / std::f32::consts::TAU;
    let magnitude = (ax * ax + ay * ay + az * az).sqrt();
    let accel = ((magnitude - GRAVITY).abs() / ACCEL_FULL_SCALE).clamp(0.0, 1.0);
    MotionValues {
        tilt_x: (ax / GRAVITY).clamp(-1.0, 1.0),
        tilt_y: (ay / GRAVITY).clamp(-1.0, 1.0),
        turn: turn.clamp(-1.0, 1.0),
        accel,
    }
}

/// Fold one motion sample into the deck's `motion:` source values. Non-finite input components read as zero.
pub fn fold_motion(sample: &MotionSample) -> MotionValues {
    fold_motion_parts(sample.accel[0], sample.accel[1], sample.accel[2], sample.rotation[2])
}

/// A rate-capped shake detector over folded acceleration. A burst is one event; another spike inside the cap is none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShakeDetector {
    cap_ms: f64,
    threshold: f32,
    last_at_ms: Option<f64>,
}

impl Default for ShakeDetector {
    fn default() -> ShakeDetector {
        ShakeDetector {
            cap_ms: SHAKE_CAP_MS,
            threshold: SHAKE_THRESHOLD,
            last_at_ms: None,
        }
    }
}

impl ShakeDetector {
    pub fn new() -> ShakeDetector {
        ShakeDetector::default()
    }

    /// A detector with a test- or adapter-chosen cap. The threshold stays the vocabulary's [`SHAKE_THRESHOLD`].
    pub fn with_cap(cap_ms: f64) -> ShakeDetector {
        ShakeDetector {
            cap_ms,
            ..ShakeDetector::default()
        }
    }

    /// Fold `sample` and return whether it is a shake event now.
    pub fn push(&mut self, sample: &MotionSample) -> bool {
        self.push_accel(fold_motion(sample).accel, sample.at_ms)
    }

    /// Whether one already folded `motion:accel` value is a shake event at `at_ms`.
    pub fn push_accel(&mut self, accel: f32, at_ms: f64) -> bool {
        if !at_ms.is_finite() || accel < self.threshold {
            return false;
        }
        if let Some(last) = self.last_at_ms {
            if at_ms - last < self.cap_ms {
                return false;
            }
        }
        self.last_at_ms = Some(at_ms);
        true
    }

    pub fn reset(&mut self) {
        self.last_at_ms = None;
    }
}

/// One timestamped position sample in the deck's channel semantics: latitude/longitude degrees, accuracy metres,
/// heading degrees, speed m/s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaceSample {
    pub lat: f64,
    pub lon: f64,
    pub accuracy: f32,
    pub heading: f32,
    pub speed: f32,
    /// the adapter's clock, milliseconds
    pub at_ms: f64,
}

/// Whether a `place:` value keeps the adapter's exact fix or the audience-safe coarse one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacePrecision {
    Coarse,
    Precise,
}

/// The folded values behind the three `place:` source addresses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaceValues {
    pub lat: f64,
    pub lon: f64,
    pub accuracy: f32,
}

impl PlaceValues {
    /// `(address, value)` in the vocabulary's order.
    pub fn entries(&self) -> [(&'static str, f64); 3] {
        [
            (PLACE_LAT, self.lat),
            (PLACE_LON, self.lon),
            (PLACE_ACCURACY, self.accuracy as f64),
        ]
    }

    pub fn get(&self, address: &str) -> Option<f64> {
        match address {
            PLACE_LAT => Some(self.lat),
            PLACE_LON => Some(self.lon),
            PLACE_ACCURACY => Some(self.accuracy as f64),
            _ => None,
        }
    }
}

fn coarse_degrees(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    libm::round(v / COARSE_STEP_DEGREES) * COARSE_STEP_DEGREES
}

/// Fold one position sample into `place:` source values. Coarse is the default privacy form: the fix is rounded to
/// [`COARSE_STEP_DEGREES`] and its accuracy never claims better than [`COARSE_ACCURACY_M`]. `Precise` keeps the fix.
pub fn fold_place(sample: &PlaceSample, precision: PlacePrecision) -> PlaceValues {
    let accuracy = if sample.accuracy.is_finite() {
        sample.accuracy.max(0.0)
    } else {
        0.0
    };
    match precision {
        PlacePrecision::Coarse => PlaceValues {
            lat: coarse_degrees(sample.lat),
            lon: coarse_degrees(sample.lon),
            accuracy: accuracy.max(COARSE_ACCURACY_M),
        },
        PlacePrecision::Precise => PlaceValues {
            lat: if sample.lat.is_finite() {
                sample.lat
            } else {
                0.0
            },
            lon: if sample.lon.is_finite() {
                sample.lon
            } else {
                0.0
            },
            accuracy,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-5, "{a} != {b}");
    }

    #[test]
    fn a_fixed_motion_sample_folds_to_the_named_values() {
        let sample = MotionSample::new(
            [4.905, -2.4525, 9.81],
            [0.0, 0.0, 3.0],
            [0.0, 0.0, 0.0, 1.0],
            1_000.0,
        );
        let values = fold_motion(&sample);
        close(values.tilt_x, 0.5);
        close(values.tilt_y, -0.25);
        close(values.turn, 3.0 / std::f32::consts::TAU);
        let magnitude = (4.905f32.powi(2) + 2.4525f32.powi(2) + 9.81f32.powi(2)).sqrt();
        close(values.accel, (magnitude - GRAVITY).abs() / ACCEL_FULL_SCALE);
        assert_eq!(
            values.entries(),
            [
                (MOTION_TILT_X, values.tilt_x),
                (MOTION_TILT_Y, values.tilt_y),
                (MOTION_TURN, values.turn),
                (MOTION_ACCEL, values.accel)
            ]
        );
        assert_eq!(values.get("motion:tilt.x"), Some(values.tilt_x));
        assert_eq!(values.get("motion:nope"), None);
    }

    #[test]
    fn a_spike_burst_is_one_shake_and_the_cap_refuses_the_next_one() {
        let spike = |at_ms| {
            MotionSample::new(
                [0.0, 0.0, GRAVITY + 9.0],
                [0.0; 3],
                [0.0, 0.0, 0.0, 1.0],
                at_ms,
            )
        };
        let mut detector = ShakeDetector::with_cap(500.0);
        assert!(!detector.push(&MotionSample::new(
            [0.0, 0.0, GRAVITY],
            [0.0; 3],
            [0.0, 0.0, 0.0, 1.0],
            0.0
        )));
        let burst: Vec<bool> = [100.0, 125.0, 150.0, 175.0]
            .into_iter()
            .map(|at| detector.push(&spike(at)))
            .collect();
        assert_eq!(
            burst,
            [true, false, false, false],
            "the burst is exactly one shake"
        );
        assert!(
            !detector.push(&spike(599.0)),
            "a second spike inside the cap is none"
        );
        assert!(
            detector.push(&spike(600.0)),
            "the cap is inclusive at its boundary"
        );
        detector.reset();
        assert!(detector.push(&spike(10.0)));
    }

    #[test]
    fn a_fixed_place_sample_folds_coarse_by_default_and_precise_when_declared() {
        let sample = PlaceSample {
            lat: 52.5204,
            lon: 13.4045,
            accuracy: 12.0,
            heading: 90.0,
            speed: 1.0,
            at_ms: 2_000.0,
        };
        let coarse = fold_place(&sample, PlacePrecision::Coarse);
        assert!((coarse.lat - 52.52).abs() < 1e-12, "{}", coarse.lat);
        assert!((coarse.lon - 13.405).abs() < 1e-12, "{}", coarse.lon);
        assert_eq!(coarse.accuracy, 100.0);
        assert_eq!(
            coarse.entries().map(|(address, _)| address),
            [PLACE_LAT, PLACE_LON, PLACE_ACCURACY]
        );
        assert_eq!(coarse.get("place:accuracy"), Some(100.0));
        let precise = fold_place(&sample, PlacePrecision::Precise);
        assert_eq!(
            precise.entries(),
            [
                (PLACE_LAT, 52.5204),
                (PLACE_LON, 13.4045),
                (PLACE_ACCURACY, 12.0)
            ]
        );
    }

    #[test]
    fn device_orientation_angles_become_the_phone_quaternion() {
        let close_q = |q: [f32; 4], want: [f32; 4]| {
            for i in 0..4 {
                assert!((q[i] - want[i]).abs() < 1e-5, "{q:?} != {want:?}");
            }
        };
        close_q(orientation_quat(0.0, 0.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]);
        let s = 0.5f32.sqrt();
        close_q(orientation_quat(90.0, 0.0, 0.0, 0.0), [0.0, s, 0.0, s]);
        close_q(orientation_quat(0.0, 90.0, 0.0, 0.0), [s, 0.0, 0.0, s]);
        close_q(orientation_quat(0.0, 0.0, 90.0, 0.0), [0.0, 0.0, -s, s]);
        close_q(orientation_quat(0.0, 0.0, 0.0, 90.0), [0.0, 0.0, -s, s]);
        close_q(orientation_quat(f32::NAN, f32::INFINITY, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn non_finite_sensor_numbers_never_reach_a_mapping() {
        let bad = MotionSample::new(
            [f32::NAN, f32::INFINITY, f32::NEG_INFINITY],
            [0.0, 0.0, f32::NAN],
            [0.0; 4],
            0.0,
        );
        let values = fold_motion(&bad);
        assert_eq!((values.tilt_x, values.tilt_y, values.turn), (0.0, 0.0, 0.0));
        assert!(
            values.accel.is_finite(),
            "even a bad sample folds to a finite value"
        );
        assert!(!ShakeDetector::new().push(&MotionSample::new(
            [0.0; 3],
            [0.0; 3],
            [0.0; 4],
            f64::NAN
        )));
        let place = fold_place(
            &PlaceSample {
                lat: f64::NAN,
                lon: f64::INFINITY,
                accuracy: f32::NAN,
                heading: 0.0,
                speed: 0.0,
                at_ms: 0.0,
            },
            PlacePrecision::Precise,
        );
        assert_eq!(
            place,
            PlaceValues {
                lat: 0.0,
                lon: 0.0,
                accuracy: 0.0
            }
        );
    }
}
