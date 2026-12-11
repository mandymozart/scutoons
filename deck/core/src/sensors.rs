//! The source values a motion, position or camera sensor means in the deck (`#1214` U1, `#1215` U1). Adapters bring
//! typed, timestamped samples; this fold is the one place that turns them into the source addresses a mapping names. The
//! values are deterministic and platform-free: no DeviceMotion, Geolocation, IMU or camera API exists here.
//!
//! Ranges: `motion:tilt.x` and `motion:tilt.y` are the gravity components on the phone's x/y axes, −1 … 1;
//! `motion:turn` is rotation rate around z, −1 … 1 at one turn per second; `motion:accel` is acceleration away from
//! gravity, 0 at rest … 1 at `ACCEL_FULL_SCALE`. `place:` is coarse unless the caller explicitly asks for
//! [`PlacePrecision::Precise`]. `camera.face` is 52 blendshapes 0 … 1 followed by the head's yaw, pitch, roll; the
//! folded `face:` values are the blendshapes and the pose normalised so [`HEAD_ANGLE_FULL_SCALE`] reads 1. The frame
//! analysis (`camera.motion`) is the `frame:` scope, 0 … 1.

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

// ── the camera (`#1215` U1) ──

/// a head angle of this many radians reads as 1 in a `face:` pose value (a right angle)
pub const HEAD_ANGLE_FULL_SCALE: f32 = std::f32::consts::FRAC_PI_2;
/// at or above this blendshape value an `eyeBlink*` eye is closed
pub const BLINK_THRESHOLD: f32 = 0.5;
/// at most one blink in this many milliseconds
pub const BLINK_CAP_MS: f64 = 300.0;

/// the source address of the head's yaw (a turn left/right), −1 … 1 at [`HEAD_ANGLE_FULL_SCALE`]
pub const FACE_YAW: &str = "face:yaw";
/// the source address of the head's pitch (a nod down/up), −1 … 1 at [`HEAD_ANGLE_FULL_SCALE`]
pub const FACE_PITCH: &str = "face:pitch";
/// the source address of the head's roll (a tilt left/right), −1 … 1 at [`HEAD_ANGLE_FULL_SCALE`]
pub const FACE_ROLL: &str = "face:roll";
/// the source address of the frame's movement energy, 0 at rest … 1
pub const FRAME_MOTION: &str = "frame:motion";
/// the source address of the moving content's centroid x, 0 … 1 across the frame
pub const FRAME_X: &str = "frame:x";
/// the source address of the moving content's centroid y, 0 … 1 down the frame
pub const FRAME_Y: &str = "frame:y";
/// the source address of the frame's mean luma, 0 dark … 1 bright
pub const FRAME_LUMA: &str = "frame:luma";
/// the `camera.motion` values' addresses in the order the wire and every adapter hand them over
pub const CAMERA_MOTION_ORDER: [&str; 4] = [FRAME_MOTION, FRAME_X, FRAME_Y, FRAME_LUMA];

/// The blendshape index of a closed left eye (`eyeBlinkLeft`).
pub const FACE_EYE_BLINK_LEFT: usize = 9;
/// The blendshape index of a closed right eye (`eyeBlinkRight`).
pub const FACE_EYE_BLINK_RIGHT: usize = 10;
/// The blendshape index of an open jaw (`jawOpen`).
pub const FACE_JAW_OPEN: usize = 25;

/// The 52 `camera.face` blendshapes in the tracker model's tensor order (MediaPipe Face Landmarker, the ARKit set: its
/// first coefficient is `_neutral`, and it has no `tongueOut`). The deck writes the first as `neutral`; the other 51 are
/// the model's own names. One list: each name, its `face:` address and its wire index come from here (A6).
macro_rules! blendshapes {
    ($($name:literal),* $(,)?) => {
        /// the 52 blendshape names in the model's tensor order
        pub const FACE_NAMES: [&str; 52] = [$($name),*];
        /// the 52 `face:` source addresses in the model's tensor order
        pub const FACE_ADDRESSES: [&str; 52] = [$(concat!("face:", $name)),*];
        /// every `camera.face` channel address in wire order: the 52 blendshapes, then yaw, pitch, roll
        pub const CAMERA_FACE_ORDER: [&str; 55] =
            [$(concat!("face:", $name)),*, "face:yaw", "face:pitch", "face:roll"];
    };
}

blendshapes![
    "neutral",
    "browDownLeft",
    "browDownRight",
    "browInnerUp",
    "browOuterUpLeft",
    "browOuterUpRight",
    "cheekPuff",
    "cheekSquintLeft",
    "cheekSquintRight",
    "eyeBlinkLeft",
    "eyeBlinkRight",
    "eyeLookDownLeft",
    "eyeLookDownRight",
    "eyeLookInLeft",
    "eyeLookInRight",
    "eyeLookOutLeft",
    "eyeLookOutRight",
    "eyeLookUpLeft",
    "eyeLookUpRight",
    "eyeSquintLeft",
    "eyeSquintRight",
    "eyeWideLeft",
    "eyeWideRight",
    "jawForward",
    "jawLeft",
    "jawOpen",
    "jawRight",
    "mouthClose",
    "mouthDimpleLeft",
    "mouthDimpleRight",
    "mouthFrownLeft",
    "mouthFrownRight",
    "mouthFunnel",
    "mouthLeft",
    "mouthLowerDownLeft",
    "mouthLowerDownRight",
    "mouthPressLeft",
    "mouthPressRight",
    "mouthPucker",
    "mouthRight",
    "mouthRollLower",
    "mouthRollUpper",
    "mouthShrugLower",
    "mouthShrugUpper",
    "mouthSmileLeft",
    "mouthSmileRight",
    "mouthStretchLeft",
    "mouthStretchRight",
    "mouthUpperUpLeft",
    "mouthUpperUpRight",
    "noseSneerLeft",
    "noseSneerRight",
];

/// the blendshape index named `name`, else `None`
pub fn face_index(name: &str) -> Option<usize> {
    FACE_NAMES.iter().position(|candidate| *candidate == name)
}

/// One timestamped camera sample: the 52 blendshape coefficients 0 … 1 in the model's tensor order, the head's yaw,
/// pitch and roll in radians, and the frame analysis (movement energy 0 … 1, the moving content's centroid x y across
/// and down the frame 0 … 1, the mean luma 0 … 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraSample {
    pub shapes: [f32; 52],
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub energy: f32,
    pub centroid: [f32; 2],
    pub luma: f32,
    /// the adapter's clock, milliseconds
    pub at_ms: f64,
}

/// The folded values behind the `camera.face` and `camera.motion` source addresses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraValues {
    pub shapes: [f32; 52],
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub motion: f32,
    pub centroid: [f32; 2],
    pub luma: f32,
}

impl CameraValues {
    /// the 55 `camera.face` values in wire order
    pub fn face_entries(&self) -> [(&'static str, f32); 55] {
        std::array::from_fn(|i| {
            let address = CAMERA_FACE_ORDER[i];
            (address, self.get(address).unwrap_or(0.0))
        })
    }

    /// the four `camera.motion` values (`frame:` addresses) in wire order
    pub fn frame_entries(&self) -> [(&'static str, f32); 4] {
        [
            (FRAME_MOTION, self.motion),
            (FRAME_X, self.centroid[0]),
            (FRAME_Y, self.centroid[1]),
            (FRAME_LUMA, self.luma),
        ]
    }

    /// the folded value a source address names, else `None`
    pub fn get(&self, address: &str) -> Option<f32> {
        match address {
            FACE_YAW => return Some(self.yaw),
            FACE_PITCH => return Some(self.pitch),
            FACE_ROLL => return Some(self.roll),
            FRAME_MOTION => return Some(self.motion),
            FRAME_X => return Some(self.centroid[0]),
            FRAME_Y => return Some(self.centroid[1]),
            FRAME_LUMA => return Some(self.luma),
            _ => {}
        }
        let name = address.strip_prefix("face:")?;
        face_index(name).map(|i| self.shapes[i])
    }
}

fn unit(v: f32) -> f32 {
    finite(v).clamp(0.0, 1.0)
}

fn head_angle(v: f32) -> f32 {
    (finite(v) / HEAD_ANGLE_FULL_SCALE).clamp(-1.0, 1.0)
}

/// Fold one camera sample into the deck's camera source values. Blendshapes and frame values clamp to 0 … 1, the head
/// pose normalises so [`HEAD_ANGLE_FULL_SCALE`] reads 1, and every non-finite number reads zero.
pub fn fold_camera(sample: &CameraSample) -> CameraValues {
    CameraValues {
        shapes: std::array::from_fn(|i| unit(sample.shapes[i])),
        yaw: head_angle(sample.yaw),
        pitch: head_angle(sample.pitch),
        roll: head_angle(sample.roll),
        motion: unit(sample.energy),
        centroid: [unit(sample.centroid[0]), unit(sample.centroid[1])],
        luma: unit(sample.luma),
    }
}

/// A rate-capped blink detector over blendshapes. A closed burst is one blink; a second blink inside the cap is none.
/// A blink is both `eyeBlinkLeft` and `eyeBlinkRight` at or above [`BLINK_THRESHOLD`]: a wink is not a blink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlinkDetector {
    cap_ms: f64,
    threshold: f32,
    closed: bool,
    last_at_ms: Option<f64>,
}

impl Default for BlinkDetector {
    fn default() -> BlinkDetector {
        BlinkDetector {
            cap_ms: BLINK_CAP_MS,
            threshold: BLINK_THRESHOLD,
            closed: false,
            last_at_ms: None,
        }
    }
}

impl BlinkDetector {
    pub fn new() -> BlinkDetector {
        BlinkDetector::default()
    }

    /// A detector with a test- or adapter-chosen cap. The threshold stays the vocabulary's [`BLINK_THRESHOLD`].
    pub fn with_cap(cap_ms: f64) -> BlinkDetector {
        BlinkDetector {
            cap_ms,
            ..BlinkDetector::default()
        }
    }

    /// Fold `sample` and return whether it is a blink event now.
    pub fn push(&mut self, sample: &CameraSample) -> bool {
        let values = fold_camera(sample);
        self.push_shapes(&values.shapes, sample.at_ms)
    }

    /// Whether already folded blendshapes are a blink event at `at_ms`.
    pub fn push_shapes(&mut self, shapes: &[f32; 52], at_ms: f64) -> bool {
        if !at_ms.is_finite() {
            return false;
        }
        let closed = shapes[FACE_EYE_BLINK_LEFT] >= self.threshold
            && shapes[FACE_EYE_BLINK_RIGHT] >= self.threshold;
        let opened = !self.closed && closed;
        self.closed = closed;
        if !opened {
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
        self.closed = false;
        self.last_at_ms = None;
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
        close_q(
            orientation_quat(f32::NAN, f32::INFINITY, 0.0, 0.0),
            [0.0, 0.0, 0.0, 1.0],
        );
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

    fn camera_sample(
        shapes: [f32; 52],
        yaw: f32,
        pitch: f32,
        roll: f32,
        at_ms: f64,
    ) -> CameraSample {
        CameraSample {
            shapes,
            yaw,
            pitch,
            roll,
            energy: 0.0,
            centroid: [0.0; 2],
            luma: 0.0,
            at_ms,
        }
    }

    #[test]
    fn a_fixed_camera_sample_folds_to_the_named_values() {
        let mut shapes = [0.0; 52];
        shapes[FACE_JAW_OPEN] = 0.75;
        shapes[FACE_EYE_BLINK_LEFT] = 0.25;
        let mut sample = camera_sample(
            shapes,
            std::f32::consts::FRAC_PI_4,
            -std::f32::consts::FRAC_PI_2,
            0.0,
            1_000.0,
        );
        sample.energy = 0.4;
        sample.centroid = [0.25, 0.75];
        sample.luma = 0.6;
        let values = fold_camera(&sample);
        close(values.get("face:jawOpen").unwrap(), 0.75);
        close(values.get("face:eyeBlinkLeft").unwrap(), 0.25);
        close(values.get(FACE_YAW).unwrap(), 0.5);
        close(values.get(FACE_PITCH).unwrap(), -1.0);
        close(values.get(FACE_ROLL).unwrap(), 0.0);
        close(values.get("frame:motion").unwrap(), 0.4);
        close(values.get("frame:x").unwrap(), 0.25);
        close(values.get("frame:y").unwrap(), 0.75);
        close(values.get("frame:luma").unwrap(), 0.6);
        assert_eq!(values.get("face:nope"), None);
        assert_eq!(values.get("frame:nope"), None);
        let face = values.face_entries();
        assert_eq!(face.len(), 55);
        assert_eq!(face[52], (FACE_YAW, 0.5));
        assert_eq!(face[53], (FACE_PITCH, -1.0));
        assert_eq!(face[54], (FACE_ROLL, 0.0));
        close(face[FACE_JAW_OPEN].1, 0.75);
        assert_eq!(
            values.frame_entries(),
            [
                (FRAME_MOTION, 0.4),
                (FRAME_X, 0.25),
                (FRAME_Y, 0.75),
                (FRAME_LUMA, 0.6)
            ]
        );
        assert_eq!(
            values.frame_entries().map(|(address, _)| address),
            CAMERA_MOTION_ORDER
        );
    }

    #[test]
    fn out_of_range_camera_numbers_clamp() {
        let mut shapes = [-2.0; 52];
        shapes[0] = 5.0;
        let sample = camera_sample(shapes, 10.0, -10.0, std::f32::consts::FRAC_PI_2, 0.0);
        let values = fold_camera(&sample);
        assert_eq!(values.shapes[0], 1.0);
        assert_eq!(values.shapes[1], 0.0);
        assert_eq!((values.yaw, values.pitch, values.roll), (1.0, -1.0, 1.0));
    }

    #[test]
    fn a_blink_burst_is_exactly_one_blink_and_the_cap_refuses_the_next_one() {
        let blink = |at_ms, closed: f32| {
            let mut shapes = [0.0; 52];
            shapes[FACE_EYE_BLINK_LEFT] = closed;
            shapes[FACE_EYE_BLINK_RIGHT] = closed;
            camera_sample(shapes, 0.0, 0.0, 0.0, at_ms)
        };
        let mut detector = BlinkDetector::with_cap(300.0);
        assert!(!detector.push(&blink(0.0, 0.0)));
        let burst: Vec<bool> = [100.0, 125.0, 150.0]
            .into_iter()
            .map(|at| detector.push(&blink(at, 0.9)))
            .collect();
        assert_eq!(
            burst,
            [true, false, false],
            "a closed burst is exactly one blink"
        );
        assert!(!detector.push(&blink(200.0, 0.0)));
        assert!(
            !detector.push(&blink(300.0, 0.9)),
            "a second blink inside the cap is none"
        );
        assert!(!detector.push(&blink(325.0, 0.9)));
        assert!(!detector.push(&blink(350.0, 0.0)));
        assert!(
            detector.push(&blink(400.0, 0.9)),
            "the cap is inclusive at its boundary"
        );
        detector.reset();
        assert!(detector.push(&blink(10.0, 0.9)));
        let mut wink = blink(20.0, 0.9);
        wink.shapes[FACE_EYE_BLINK_RIGHT] = 0.0;
        detector.reset();
        assert!(!detector.push(&wink), "a wink is not a blink");
        assert!(
            detector.push(&blink(40.0, 0.9)),
            "the next real blink is one"
        );
    }

    #[test]
    fn every_camera_blendshape_has_a_name_and_an_address() {
        assert_eq!(FACE_NAMES.len(), 52);
        assert_eq!(CAMERA_FACE_ORDER.len(), 55);
        assert_eq!(FACE_NAMES[0], "neutral");
        assert_eq!(FACE_NAMES[FACE_EYE_BLINK_LEFT], "eyeBlinkLeft");
        assert_eq!(FACE_NAMES[FACE_EYE_BLINK_RIGHT], "eyeBlinkRight");
        assert_eq!(FACE_NAMES[FACE_JAW_OPEN], "jawOpen");
        for (i, name) in FACE_NAMES.iter().enumerate() {
            assert!(!name.is_empty(), "index {i} has no name");
            assert_eq!(FACE_ADDRESSES[i], format!("face:{name}"));
            assert_eq!(face_index(name), Some(i));
            assert_eq!(CAMERA_FACE_ORDER[i], FACE_ADDRESSES[i]);
        }
        assert_eq!(&CAMERA_FACE_ORDER[52..], &[FACE_YAW, FACE_PITCH, FACE_ROLL]);
        assert_eq!(face_index("tongueOut"), None);
        assert_eq!(face_index("_neutral"), None);
    }

    #[test]
    fn non_finite_camera_numbers_never_reach_a_mapping() {
        let sample = CameraSample {
            shapes: [f32::NAN; 52],
            yaw: f32::INFINITY,
            pitch: f32::NEG_INFINITY,
            roll: f32::NAN,
            energy: f32::NAN,
            centroid: [f32::INFINITY, f32::NEG_INFINITY],
            luma: f32::NAN,
            at_ms: f64::NAN,
        };
        let values = fold_camera(&sample);
        assert!(values.shapes.iter().all(|v| *v == 0.0));
        assert_eq!((values.yaw, values.pitch, values.roll), (0.0, 0.0, 0.0));
        assert_eq!(
            (
                values.motion,
                values.centroid[0],
                values.centroid[1],
                values.luma
            ),
            (0.0, 0.0, 0.0, 0.0)
        );
        assert!(!BlinkDetector::new().push(&sample));
        let mut closed = [0.0; 52];
        closed[FACE_EYE_BLINK_LEFT] = 1.0;
        closed[FACE_EYE_BLINK_RIGHT] = 1.0;
        assert!(
            !BlinkDetector::new().push(&camera_sample(closed, 0.0, 0.0, 0.0, f64::NAN)),
            "a blink at a non-finite clock is none"
        );
    }
}
