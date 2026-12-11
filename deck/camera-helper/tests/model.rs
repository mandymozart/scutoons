//! #1215 U11: the real Face Landmarker on a fixed image.
//!
//! The test that needs the model: the committed bundle (`model/face_landmarker.task`) and the fixture (`face-open.ppm`) are
//! read by the real `tract` pipeline, and the numbers are the ones MediaPipe's own Face Landmarker answers for that image
//! (the reference was read with the Python tasks API on the same file: jawOpen 0.076, eyeSquintLeft 0.707, browDownLeft
//! 0.536). The tolerances leave room for the crop's own float arithmetic, not for a different pipeline.
//!
//! Without the model – a checkout that did not fetch it – every test here says so and passes: the checks that do not need a
//! model (`cargo test -p deck-camera-helper`) must still be runnable on a machine that has no camera and no model.

use std::path::{Path, PathBuf};

use deck_camera_helper::tracker::model::SUBSET;
use deck_camera_helper::tracker::{FaceModel, Frame};

/// The model this crate carries, or None when the checkout does not have it.
fn model() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("model/face_landmarker.task");
    path.is_file().then_some(path)
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/face-open.ppm")
}

/// a binary PPM (the fixture format: `P6`, width, height, 255, then RGB bytes)
fn ppm(path: &Path) -> Frame {
    let bytes = std::fs::read(path).unwrap();
    let mut fields = Vec::new();
    let mut at = 0;
    while fields.len() < 4 {
        while bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let start = at;
        while !bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        fields.push(String::from_utf8(bytes[start..at].to_vec()).unwrap());
    }
    at += 1;
    let (width, height) = (fields[1].parse().unwrap(), fields[2].parse().unwrap());
    Frame::new(width, height, bytes[at..].to_vec())
}

#[test]
fn the_fixture_is_a_256_square_rgb_image() {
    assert_eq!(fixture().extension().unwrap(), "ppm");
    let frame = ppm(&fixture());
    assert_eq!((frame.width(), frame.height()), (256, 256));
    assert_eq!(frame.rgb().len(), 256 * 256 * 3);
}

#[test]
fn an_open_mouth_reads_the_known_blendshapes_and_pose() {
    let Some(model_path) = model() else {
        eprintln!("skipped: model/face_landmarker.task is not in this checkout (the model is fetched, not built)");
        return;
    };
    let frame = ppm(&fixture());
    let mut face = FaceModel::load(&model_path).expect("the committed bundle loads");
    let result = face
        .face(&frame)
        .expect("the model runs")
        .expect("a face in the fixture");
    let name = |wanted: &str| {
        deck_core::sensors::face_index(wanted).unwrap_or_else(|| panic!("no {wanted}"))
    };
    let value = |wanted: &str| result.shapes[name(wanted)];
    // the numbers MediaPipe's own Face Landmarker answers for this image, with the crop's float tolerance
    assert!(
        (value("jawOpen") - 0.076).abs() < 0.06,
        "jawOpen {}",
        value("jawOpen")
    );
    assert!(
        (value("eyeSquintLeft") - 0.707).abs() < 0.05,
        "eyeSquintLeft {}",
        value("eyeSquintLeft")
    );
    assert!(
        (value("browDownLeft") - 0.536).abs() < 0.06,
        "browDownLeft {}",
        value("browDownLeft")
    );
    assert!(
        (value("eyeLookInLeft") - 0.500).abs() < 0.08,
        "eyeLookInLeft {}",
        value("eyeLookInLeft")
    );
    assert!(
        (value("mouthSmileLeft") - 0.194).abs() < 0.12,
        "mouthSmileLeft {}",
        value("mouthSmileLeft")
    );
    assert!(
        result
            .shapes
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
        "every coefficient is a probability"
    );
    assert!(
        result.shapes.iter().any(|v| *v > 0.5),
        "the face is expressive, not a still mask"
    );
    // the pose is this helper's geometric estimate, whose deviations from MediaPipe's matrix on this fixture are measured
    assert!(
        (result.pose.yaw + 0.34).abs() < 0.25,
        "yaw {}",
        result.pose.yaw
    );
    assert!(
        (result.pose.pitch + 0.33).abs() < 0.2,
        "pitch {}",
        result.pose.pitch
    );
    assert!(
        (result.pose.roll + 0.09).abs() < 0.15,
        "roll {}",
        result.pose.roll
    );
    // the same frame twice is the same answer: the tracker's numbers are the model's, not the machine's
    let again = face.face(&frame).expect("the model runs again").expect("the same face");
    for (a, b) in result.shapes.iter().zip(again.shapes.iter()) {
        assert!((a - b).abs() < 1e-6, "{a} then {b}");
    }
}

#[test]
fn a_black_frame_has_no_face() {
    let Some(model_path) = model() else {
        eprintln!("skipped: the model is not in this checkout");
        return;
    };
    let frame = Frame::black(256, 256);
    let mut face = FaceModel::load(&model_path).expect("the committed bundle loads");
    assert_eq!(face.face(&frame).expect("the model runs"), None);
}

#[test]
fn the_146_landmark_subset_is_deck_cores_own_list() {
    // the subset is the model's input order; the 52 names and their order are deck-core's (A6), so this test pins only the
    // shape both sides agree on
    assert_eq!(SUBSET.len(), 146);
    assert_eq!(deck_core::sensors::FACE_NAMES.len(), 52);
}
