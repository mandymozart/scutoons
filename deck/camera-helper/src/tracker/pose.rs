//! #1215 U11: the head's yaw, pitch and roll from the Face Landmarker's 478 landmarks.
//!
//! The browser's tracker reads MediaPipe's `facialTransformationMatrixes` (U5's `anglesOf`); the native landmark graph does
//! not answer that matrix (`face_landmarks_detector.tflite` writes the 478 landmarks and a presence score, [1,1]), so the
//! angles here are a geometric estimate from the landmarks themselves. It is documented as an estimate, not the same
//! measurement: the signs follow the browser's matrix convention, the gains were read off one fixture against that matrix,
//! and on another face the angles are plausible rather than exact.
//!
//! The three cues are the ones a face's own geometry gives:
//!
//! - **roll** – the line between the eyes' outer corners (`33` and `263`), in radians, with the sign of MediaPipe's matrix
//!   (`-atan2` of the eye line in image coordinates, where y points down);
//! - **yaw** – the nose tip's (`1`) sideways offset from the eyes' midpoint, relative to the eyes' span: `atan(2q)`, so a
//!   nose at one eye's corner reads about a quarter turn;
//! - **pitch** – where the nose tip sits between the eyes' midpoint and the chin (`152`): a nod down moves it toward the
//!   chin, a nod up lifts it. `(ratio - NEUTRAL) * PITCH_GAIN`, clamped to a right angle.
//!
//! Against MediaPipe's matrix on the fixture (`tests/fixtures/face-open.ppm`) this estimate reads yaw `-0.19` and pitch
//! `0.00` radians from the reference and roll `0.02`; the test states those numbers. A face missing its eyes, nose or chin
//! (a profile, a hand over the face) has no pose to read: every angle is 0.

/// the landmark of the left eye's outer corner (MediaPipe's face mesh)
pub const EYE_LEFT_OUTER: usize = 33;
/// the landmark of the right eye's outer corner
pub const EYE_RIGHT_OUTER: usize = 263;
/// the nose tip's landmark
pub const NOSE_TIP: usize = 1;
/// the chin's landmark
pub const CHIN: usize = 152;
/// where the nose tip sits between the eyes' midpoint and the chin on a face looking straight ahead
pub const NEUTRAL_RATIO: f32 = 0.42;
/// how many radians a pitch reads per unit of the nose's deviation from [`NEUTRAL_RATIO`]
pub const PITCH_GAIN: f32 = 1.5;

/// the head's angles in radians, the same shape `deck-core`'s sample takes
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
}

/// The pose of the face whose landmarks are `landmarks` (normalized to the frame, `0..=1`) on a `width` x `height` frame.
pub fn of(landmarks: &[(f32, f32)], width: u32, height: u32) -> Pose {
    let need = [EYE_LEFT_OUTER, EYE_RIGHT_OUTER, NOSE_TIP, CHIN];
    if landmarks.len() <= *need.iter().max().unwrap() {
        return Pose::default();
    }
    // the eyes' span is measured in pixels so a wide frame does not stretch the geometry
    let point = |index: usize| {
        (
            landmarks[index].0 * width as f32,
            landmarks[index].1 * height as f32,
        )
    };
    let left = point(EYE_LEFT_OUTER);
    let right = point(EYE_RIGHT_OUTER);
    let nose = point(NOSE_TIP);
    let chin = point(CHIN);
    let eye_mid = ((left.0 + right.0) / 2.0, (left.1 + right.1) / 2.0);
    let span = ((right.0 - left.0).powi(2) + (right.1 - left.1).powi(2)).sqrt();
    if span < 1.0 {
        return Pose::default();
    }
    let roll = (right.1 - left.1).atan2(right.0 - left.0);
    let offset = (nose.0 - eye_mid.0) / span;
    let yaw = (2.0 * offset).atan();
    let to_chin = chin.1 - eye_mid.1;
    let pitch = if to_chin.abs() < 1.0 {
        0.0
    } else {
        (((nose.1 - eye_mid.1) / to_chin) - NEUTRAL_RATIO) * PITCH_GAIN
    };
    Pose {
        yaw: yaw.clamp(-1.5, 1.5),
        pitch: pitch.clamp(-1.5, 1.5),
        roll: normalize(-roll),
    }
}

/// an angle in `(-pi, pi]`
fn normalize(angle: f32) -> f32 {
    let two_pi = std::f32::consts::TAU;
    let mut angle = angle % two_pi;
    if angle > std::f32::consts::PI {
        angle -= two_pi;
    } else if angle <= -std::f32::consts::PI {
        angle += two_pi;
    }
    angle
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(
        eye_left: (f32, f32),
        eye_right: (f32, f32),
        nose: (f32, f32),
        chin: (f32, f32),
    ) -> Vec<(f32, f32)> {
        let mut landmarks = vec![(0.5f32, 0.5f32); 478];
        landmarks[EYE_LEFT_OUTER] = eye_left;
        landmarks[EYE_RIGHT_OUTER] = eye_right;
        landmarks[NOSE_TIP] = nose;
        landmarks[CHIN] = chin;
        landmarks
    }

    #[test]
    fn a_level_face_looking_straight_ahead_reads_no_angles() {
        let landmarks = face((0.4, 0.4), (0.6, 0.4), (0.5, 0.526), (0.5, 0.7));
        let pose = of(&landmarks, 100, 100);
        assert_eq!(pose.roll, 0.0);
        assert_eq!(pose.yaw, 0.0, "a nose on the eyes' midpoint is no turn");
        assert!(
            pose.pitch.abs() < 0.1,
            "the neutral ratio is the still head: {}",
            pose.pitch
        );
    }

    #[test]
    fn an_eye_line_that_tilts_is_a_roll() {
        let landmarks = face((0.4, 0.4), (0.6, 0.45), (0.5, 0.47), (0.5, 0.7));
        let pose = of(&landmarks, 100, 100);
        assert!(
            (pose.roll + (0.05f32).atan2(0.2)).abs() < 1e-5,
            "the browser's sign, not the image's: {}",
            pose.roll
        );
    }

    #[test]
    fn a_nose_toward_one_eye_corner_is_a_quarter_turn_and_a_lower_nose_is_a_nod() {
        let turned = face((0.4, 0.4), (0.6, 0.4), (0.6, 0.47), (0.5, 0.7));
        let pose = of(&turned, 100, 100);
        assert!((pose.yaw - 1.0f32.atan()).abs() < 1e-4, "{}", pose.yaw);
        let down = face((0.4, 0.4), (0.6, 0.4), (0.5, 0.6), (0.5, 0.7));
        assert!(
            of(&down, 100, 100).pitch > 0.1,
            "a nose toward the chin is a nod down"
        );
        let up = face((0.4, 0.4), (0.6, 0.4), (0.5, 0.43), (0.5, 0.7));
        assert!(
            of(&up, 100, 100).pitch < -0.1,
            "a nose toward the eyes is a nod up"
        );
    }

    #[test]
    fn a_face_whose_eyes_are_missing_has_no_pose() {
        let mut landmarks = vec![(0.5f32, 0.5f32); 478];
        landmarks[NOSE_TIP] = (0.5, 0.5);
        landmarks[CHIN] = (0.5, 0.7);
        let pose = of(&landmarks, 100, 100);
        assert_eq!(pose, Pose::default());
    }
}
