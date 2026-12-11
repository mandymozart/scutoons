//! #1215 U11: the Face Landmarker's three TFLite graphs, run in this process by `tract`.
//!
//! The model file the browser loads is a MediaPipe *bundle*: a zip of `face_detector.tflite`,
//! `face_landmarks_detector.tflite`, `face_blendshapes.tflite` and the geometry pipeline's metadata. This module opens the
//! zip, compiles the three graphs for `tract` (pure Rust, no C++ toolchain and no prebuilt library to ship on Windows or
//! Linux) and runs MediaPipe's own pipeline over one frame:
//!
//! 1. the whole frame, letterboxed to 128 x 128 and normalised to `-1..1`, through the face detector (`detect`);
//! 2. the detected face's region, grown 1.5 x and letterboxed to 256 x 256, through the landmark model, whose 478
//!    landmarks are mapped back to the frame;
//! 3. the 146 landmarks the blendshape model takes (MediaPipe's `kLandmarksSubsetIdxs`) through the blendshape model, which
//!    answers the 52 coefficients in `deck-core`'s order;
//! 4. the head's yaw/pitch/roll from the landmarks (`pose`).
//!
//! The bundle committed for this helper (`deck/camera-helper/model/face_landmarker.task`) is the browser's model with one
//! equivalent op rewrite: the graph's final `STRIDED_SLICE` squeezes `[1, 52]` to `[52]` with a non-zero `shrink_axis_mask`,
//! which `tract` refuses; `tools/patch-blendshapes.py` rewrites it to the same squeeze as `RESHAPE [-1]` and the README
//! records the change. Nothing else differs from the model the browser loads.
//!
//! Nothing here clamps, names or maps a value: `deck-core`'s `fold_camera` does that (A1, A6). What this module answers is
//! the same number shape the browser's tracker answers (`shared/live-deck/src/camera-model.ts`), so the wire, the fold and
//! the blink detector are shared with the browser's path.

use std::io::Read;
use std::path::{Path, PathBuf};

use tract_tflite::prelude::*;

use super::image::{Frame, Rect};
use super::{detect, pose, BLENDSHAPES};

/// The detector graph's file in the bundle.
pub const DETECTOR: &str = "face_detector.tflite";
/// The landmark graph's file in the bundle.
pub const LANDMARKS: &str = "face_landmarks_detector.tflite";
/// The blendshape graph's file in the bundle.
pub const BLENDSHAPES_GRAPH: &str = "face_blendshapes.tflite";
/// The landmark model's input side, in pixels (its `[1, 256, 256, 3]`).
pub const LANDMARK_INPUT: u32 = 256;
/// The landmark model's output: 478 landmarks of 3 numbers (x, y and a relative z), in the input's pixels.
pub const LANDMARKS_OUT: usize = 478;
/// The landmark graph's `min_detection_confidence`, the presence score a face must beat.
pub const MIN_PRESENCE: f32 = 0.5;
/// The environment variable that names the model file, ahead of every default.
pub const MODEL_ENV: &str = "DECK_FACE_MODEL";
/// The model's file name.
pub const MODEL_FILE: &str = "face_landmarker.task";

/// The 146 landmark indices MediaPipe's blendshape model takes, in the model's order
/// (`mediapipe/tasks/cc/vision/face_landmarker/face_blendshapes_graph.cc`, `kLandmarksSubsetIdxs`).
pub const SUBSET: [usize; 146] = [
    0, 1, 4, 5, 6, 7, 8, 10, 13, 14, 17, 21, 33, 37, 39, 40, 46, 52, 53, 54, 55, 58, 61, 63, 65,
    66, 67, 70, 78, 80, 81, 82, 84, 87, 88, 91, 93, 95, 103, 105, 107, 109, 127, 132, 133, 136,
    144, 145, 146, 148, 149, 150, 152, 153, 154, 155, 157, 158, 159, 160, 161, 162, 163, 168, 172,
    173, 176, 178, 181, 185, 191, 195, 197, 234, 246, 249, 251, 263, 267, 269, 270, 276, 282, 283,
    284, 285, 288, 291, 293, 295, 296, 297, 300, 308, 310, 311, 312, 314, 317, 318, 321, 323, 324,
    332, 334, 336, 338, 356, 361, 362, 365, 373, 374, 375, 377, 378, 379, 380, 381, 382, 384, 385,
    386, 387, 388, 389, 390, 397, 398, 400, 402, 405, 409, 415, 454, 466, 468, 469, 470, 471, 472,
    473, 474, 475, 476, 477,
];

/// What one frame says about the person in front of the camera: the 52 blendshape coefficients in `deck-core`'s order and
/// the head's yaw/pitch/roll in radians. `None` from `FaceModel::face` is "no face", which the caller sends as zeros.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub shapes: [f32; BLENDSHAPES],
    pub pose: pose::Pose,
}

/// What a tracker's model is: one frame in, the face in it (or none). A test's fake implements it, so the tracker's loop is
/// proven without a model, and `FaceModel` implements it with the real bundle.
pub trait Recognizer {
    fn face(&mut self, frame: &Frame) -> Result<Option<Face>, String>;
    /// what this model is, for the helper's one log line
    fn describe(&self) -> String;
}

/// The bundle's three compiled graphs, plus the model's path (a helper says which model it read once, in its log).
pub struct FaceModel {
    detector: std::sync::Arc<TypedRunnableModel>,
    landmarks: std::sync::Arc<TypedRunnableModel>,
    blend: std::sync::Arc<TypedRunnableModel>,
    path: PathBuf,
}

impl Recognizer for FaceModel {
    fn face(&mut self, frame: &Frame) -> Result<Option<Face>, String> {
        FaceModel::face(self, frame)
    }

    fn describe(&self) -> String {
        format!("MediaPipe Face Landmarker · {}", self.path.display())
    }
}

/// The model file to read: `DECK_FACE_MODEL` when it names a file, else beside this program, then the two development
/// paths (a deck run from the repository's root and this crate's own committed copy). None = this build has no model and
/// the helper says so; the deck plays on.
pub fn discover() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os(MODEL_ENV).map(PathBuf::from) {
        if path.is_file() {
            return Some(path);
        }
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(MODEL_FILE));
            candidates.push(dir.join("models/face_landmarker").join(MODEL_FILE));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(
            cwd.join("viewer/static/models/face_landmarker")
                .join(MODEL_FILE),
        );
        candidates.push(cwd.join("deck/camera-helper/model").join(MODEL_FILE));
    }
    candidates.push(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("model")
            .join(MODEL_FILE),
    );
    candidates.into_iter().find(|path| path.is_file())
}

impl FaceModel {
    /// Open `path` (the `.task` bundle) and compile its three graphs. A graph `tract` cannot run is an error with the
    /// graph's name: the caller reports `camera.face: unavailable` and the deck plays on.
    pub fn load(path: &Path) -> Result<FaceModel, String> {
        let mut files = read_bundle(path)?;
        let mut take = |name: &str| {
            files
                .remove(name)
                .ok_or_else(|| format!("{}: the bundle has no {name}", path.display()))
        };
        let detector = compile(&take(DETECTOR)?, DETECTOR)?;
        let landmarks = compile(&take(LANDMARKS)?, LANDMARKS)?;
        let blend = compile(&take(BLENDSHAPES_GRAPH)?, BLENDSHAPES_GRAPH)?;
        Ok(FaceModel {
            detector,
            landmarks,
            blend,
            path: path.to_path_buf(),
        })
    }

    /// the model file this tracker reads (the licence and version sit beside it: `LICENSE`, `VERSION`)
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The face in `frame`, or `None` when the detector finds none (or the landmarks say the face is not there).
    pub fn face(&mut self, frame: &Frame) -> Result<Option<Face>, String> {
        let (width, height) = (frame.width(), frame.height());
        // 1. the detector: the whole frame, letterboxed to its input and normalised (mean 127.5, std 127.5)
        let (whole, whole_padding) =
            Rect::whole(width, height).padded(detect::INPUT, detect::INPUT);
        let input: Vec<f32> = whole
            .crop(frame, detect::INPUT, detect::INPUT)
            .iter()
            .map(|v| v / 255.0 * 2.0 - 1.0)
            .collect();
        let outputs = run(&self.detector, input, detect::INPUT, detect::INPUT)?;
        let regressors = floats(&outputs, 0)?;
        let scores = floats(&outputs, 1)?;
        if regressors.len() != detect::ANCHORS * detect::COORDS || scores.len() != detect::ANCHORS {
            return Err(format!(
                "the detector wrote {} numbers for {} anchors",
                regressors.len(),
                detect::ANCHORS
            ));
        }
        let decoded = detect::decode(&regressors, &scores, detect::INPUT);
        let Some(detection) = decoded.first() else {
            return Ok(None);
        };
        // the detector saw the letterboxed frame; remove the bands so its box and keypoints are the frame's own
        let (center_x, center_y) =
            whole_padding.unpad(detection.rect.center_x, detection.rect.center_y);
        let rect = Rect {
            center_x,
            center_y,
            width: detection.rect.width / (1.0 - whole_padding.left - whole_padding.right),
            height: detection.rect.height / (1.0 - whole_padding.top - whole_padding.bottom),
            rotation: 0.0,
        };
        let mut keypoints = detection.keypoints;
        for keypoint in &mut keypoints {
            let (x, y) = whole_padding.unpad(keypoint[0], keypoint[1]);
            *keypoint = [x, y];
        }
        let detection = detect::Detection {
            rect,
            score: detection.score,
            keypoints,
        };
        // 2. the landmark model: the face's region in pixels, letterboxed to 256 x 256 and normalised to 0..1
        let roi = detect::landmark_roi(&detection, width, height);
        let roi = Rect {
            center_x: roi.center_x * width as f32,
            center_y: roi.center_y * height as f32,
            width: roi.width * width as f32,
            height: roi.height * height as f32,
            rotation: roi.rotation,
        };
        if roi.width < 1.0 || roi.height < 1.0 {
            return Ok(None);
        }
        let (crop, padding) = roi.padded(LANDMARK_INPUT, LANDMARK_INPUT);
        let input: Vec<f32> = crop
            .crop(frame, LANDMARK_INPUT, LANDMARK_INPUT)
            .iter()
            .map(|v| v / 255.0)
            .collect();
        let outputs = run(&self.landmarks, input, LANDMARK_INPUT, LANDMARK_INPUT)?;
        let raw = floats(&outputs, 0)?;
        let presence = floats(&outputs, 1)?;
        if raw.len() != LANDMARKS_OUT * 3 || presence.is_empty() {
            return Err(format!(
                "the landmark model wrote {} numbers and {} presence scores",
                raw.len(),
                presence.len()
            ));
        }
        if 1.0 / (1.0 + (-presence[0]).exp()) < MIN_PRESENCE {
            return Ok(None);
        }
        // the model's landmarks are relative to its own 256 x 256 input; the letterbox's bands come off, then the rect
        // puts them back on the frame
        let landmark = |index: usize| -> (f32, f32) {
            let base = index * 3;
            let (x, y) = padding.unpad(
                raw[base] / LANDMARK_INPUT as f32,
                raw[base + 1] / LANDMARK_INPUT as f32,
            );
            let (px, py) = roi.to_frame(x, y);
            (px / width as f32, py / height as f32)
        };
        let mut landmarks = [(0.0f32, 0.0f32); LANDMARKS_OUT];
        for (index, point) in landmarks.iter_mut().enumerate() {
            *point = landmark(index);
        }
        // 3. the blendshape model: 146 landmarks in the frame's pixels (the model's own normalisation)
        let mut points = vec![0.0f32; SUBSET.len() * 2];
        // MediaPipe's FaceBlendshapesGraph takes the projected landmarks in the image's pixels (`x * width`, `y * height`);
        // the model subtracts their mean and normalises them itself (its LayerNorm), which is why the scale is not a value
        // this side may choose differently.
        for (slot, &index) in SUBSET.iter().enumerate() {
            points[slot * 2] = landmarks[index].0 * width as f32;
            points[slot * 2 + 1] = landmarks[index].1 * height as f32;
        }
        let shape = (1, SUBSET.len(), 2);
        let tensor = tract_ndarray::Array3::from_shape_vec(shape, points)
            .map_err(|e| format!("the blendshape model's input: {e}"))?
            .into_tvalue();
        let outputs = self
            .blend
            .run(tvec!(tensor))
            .map_err(|e| format!("the blendshape model: {e}"))?;
        let coefficients = floats(&outputs, 0)?;
        if coefficients.len() != BLENDSHAPES {
            return Err(format!(
                "the blendshape model wrote {} coefficients, not {BLENDSHAPES}",
                coefficients.len()
            ));
        }
        let mut shapes = [0.0f32; BLENDSHAPES];
        shapes.copy_from_slice(&coefficients[..BLENDSHAPES]);
        let pose = pose::of(&landmarks, width, height);
        Ok(Some(Face { shapes, pose }))
    }
}

/// The bundle's `.tflite` members by name, read into memory (the whole bundle is under 4 MB; a helper reads it once).
fn read_bundle(path: &Path) -> Result<std::collections::HashMap<String, Vec<u8>>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("{}: not a model bundle: {e}", path.display()))?;
    let mut files = std::collections::HashMap::new();
    for index in 0..zip.len() {
        let mut member = zip
            .by_index(index)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let name = member.name().to_string();
        if !name.ends_with(".tflite") {
            continue;
        }
        let mut bytes = Vec::with_capacity(member.size() as usize);
        member
            .read_to_end(&mut bytes)
            .map_err(|e| format!("{}: {name}: {e}", path.display()))?;
        files.insert(name, bytes);
    }
    Ok(files)
}

/// Compile one graph: read, optimise, make runnable. `tract`'s errors name the op it could not take, so a bundle this
/// build cannot run says why. The plan is `Typed` as well: a float32 bundle stays float32.
fn compile(bytes: &[u8], name: &str) -> Result<std::sync::Arc<TypedRunnableModel>, String> {
    let mut reader = std::io::Cursor::new(bytes);
    let model = tract_tflite::tflite()
        .model_for_read(&mut reader)
        .map_err(|e| format!("{name}: {e}"))?;
    let model = model.into_optimized().map_err(|e| format!("{name}: {e}"))?;
    model.into_runnable().map_err(|e| format!("{name}: {e}"))
}

/// Run one square RGB input through a graph and answer its output tensors.
fn run(
    runnable: &std::sync::Arc<TypedRunnableModel>,
    input: Vec<f32>,
    width: u32,
    height: u32,
) -> Result<TVec<TValue>, String> {
    let input =
        tract_ndarray::Array4::from_shape_vec((1, height as usize, width as usize, 3), input)
            .map_err(|e| format!("the model's input: {e}"))?
            .into_tvalue();
    runnable
        .run(tvec!(input))
        .map_err(|e| format!("the model: {e}"))
}

/// Output `index` of a run, as floats in its logical order.
fn floats(outputs: &TVec<TValue>, index: usize) -> Result<Vec<f32>, String> {
    let tensor = outputs.get(index).ok_or_else(|| {
        format!(
            "the model wrote {} outputs, not {}",
            outputs.len(),
            index + 1
        )
    })?;
    Ok(tensor
        .to_plain_array_view::<f32>()
        .map_err(|e| format!("output {index}: {e}"))?
        .iter()
        .copied()
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_subset_is_146_distinct_landmarks_of_478() {
        assert_eq!(SUBSET.len(), 146);
        let mut seen = std::collections::HashSet::new();
        for index in SUBSET {
            assert!(index < LANDMARKS_OUT, "{index}");
            assert!(seen.insert(index), "{index} twice");
        }
    }

    #[test]
    fn the_model_is_looked_for_where_a_deck_would_ship_it() {
        // the committed copy this crate carries is the first that exists in a test run
        let found = discover();
        assert!(
            found.is_some(),
            "the crate's own model/face_landmarker.task should be found"
        );
    }
}
