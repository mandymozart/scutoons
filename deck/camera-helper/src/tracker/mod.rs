//! #1215 U11: the native tracker – the Face Landmarker's three graphs and the platform's camera, one frame at a time.
//!
//! The helper (`src/main.rs`) owns the wire; this module owns the numbers. `model` runs the bundle's graphs through
//! `tract` (pure Rust: no C++ toolchain and no prebuilt library to ship on Windows or Linux), `capture` takes one frame
//! from the platform's camera (Media Foundation on Windows, V4L2 on Linux), `analysis` measures the frame's movement and
//! brightness, and `pose` reads the head's angles from the landmarks. `Tracker::sample` is what joins them: one frame in,
//! one [`CameraSample`] out.
//!
//! A frame is never stored: it lives from `Capture::next_frame` to the sample it makes, and the next call replaces it.
//! A tracker that arrives while the model still runs cannot exist here – the loop is one frame at a time, so the newest
//! frame is the one being measured (latest wins, A10). Nothing here maps a value: `deck-core`'s `fold_camera` does that
//! (A1, A6); this module answers the same number shape the browser's tracker answers (`shared/live-deck/src/camera-model.ts`).

pub mod analysis;
pub mod capture;
pub mod detect;
pub mod image;
pub mod model;
pub mod pose;

use std::time::Instant;

use deck_core::sensors::CameraSample;

pub use capture::Capture;
pub use image::Frame;
pub use model::{Face, FaceModel, Recognizer};

/// The blendshape count `deck-core`'s sample takes (its one list, A6).
pub const BLENDSHAPES: usize = deck_core::sensors::FACE_NAMES.len();
/// The frame's source addresses in wire order, for a log line that names what it measured.
pub const FRAME_NAMES: [&str; 4] = deck_core::sensors::CAMERA_MOTION_ORDER;

/// One tracker: a camera, a model and the frame analysis, on this thread.
pub struct Tracker {
    camera: Box<dyn Capture>,
    model: Box<dyn Recognizer>,
    analysis: analysis::Analysis,
    started: Instant,
}

impl Tracker {
    pub fn new(camera: Box<dyn Capture>, model: Box<dyn Recognizer>) -> Tracker {
        Tracker {
            camera,
            model,
            analysis: analysis::Analysis::new(),
            started: Instant::now(),
        }
    }

    /// the camera this tracker reads, for the log line
    pub fn camera(&self) -> String {
        self.camera.describe()
    }

    /// the model this tracker runs, for the log line
    pub fn model(&self) -> String {
        self.model.describe()
    }

    /// Take one frame and answer its sample: the face's 52 coefficients and pose, and the frame's movement energy, moving
    /// content's centroid and mean luma. A frame with no face reads zeros for the face (the frame's values still move,
    /// which is what a brightness or movement mapping needs).
    pub fn sample(&mut self) -> Result<CameraSample, String> {
        let frame = self.camera.next_frame()?;
        let at_ms = self.started.elapsed().as_secs_f64() * 1000.0;
        let frame_values = self.analysis.push(&frame);
        let face = self.model.face(&frame)?;
        Ok(match face {
            Some(face) => CameraSample {
                shapes: face.shapes,
                yaw: face.pose.yaw,
                pitch: face.pose.pitch,
                roll: face.pose.roll,
                energy: frame_values.energy,
                centroid: frame_values.centroid,
                luma: frame_values.luma,
                at_ms,
            },
            None => CameraSample {
                shapes: [0.0; BLENDSHAPES],
                yaw: 0.0,
                pitch: 0.0,
                roll: 0.0,
                energy: frame_values.energy,
                centroid: frame_values.centroid,
                luma: frame_values.luma,
                at_ms,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a camera that answers the frames it was given, then says it has none
    struct Fixed(std::vec::IntoIter<Frame>);
    impl Capture for Fixed {
        fn next_frame(&mut self) -> Result<Frame, String> {
            self.0
                .next()
                .ok_or_else(|| "the test camera has no more frames".to_string())
        }
        fn describe(&self) -> String {
            "test camera".to_string()
        }
    }

    /// a model that reads the frame's first pixel's red as `jawOpen`, so a test can follow a frame to a sample
    struct RedJaw;
    impl Recognizer for RedJaw {
        fn face(&mut self, frame: &Frame) -> Result<Option<Face>, String> {
            let mut shapes = [0.0f32; BLENDSHAPES];
            shapes[deck_core::sensors::FACE_JAW_OPEN] = frame.rgb()[0] as f32 / 255.0;
            Ok(Some(Face {
                shapes,
                pose: pose::Pose {
                    yaw: 0.25,
                    pitch: -0.5,
                    roll: 0.0,
                },
            }))
        }
        fn describe(&self) -> String {
            "test model".to_string()
        }
    }

    fn grey(value: u8) -> Frame {
        Frame::new(2, 2, vec![value; 12])
    }

    #[test]
    fn one_frame_makes_one_sample_and_the_next_frame_replaces_it() {
        let camera = Fixed(vec![grey(51), grey(204)].into_iter());
        let mut tracker = Tracker::new(Box::new(camera), Box::new(RedJaw));
        let first = tracker.sample().unwrap();
        assert!((first.shapes[deck_core::sensors::FACE_JAW_OPEN] - 0.2).abs() < 1e-6);
        assert_eq!((first.yaw, first.pitch, first.roll), (0.25, -0.5, 0.0));
        assert_eq!(
            first.energy, 0.0,
            "the first frame has nothing to compare with"
        );
        assert!(
            (first.luma - 51.0 / 255.0).abs() < 1e-4,
            "luma {}",
            first.luma
        );
        let second = tracker.sample().unwrap();
        assert!((second.shapes[deck_core::sensors::FACE_JAW_OPEN] - 0.8).abs() < 1e-6);
        assert!(second.energy > 0.0, "the brightness moved");
        assert!(
            second.at_ms >= first.at_ms,
            "the adapter's clock only grows"
        );
        assert_eq!(
            tracker.sample().unwrap_err(),
            "the test camera has no more frames"
        );
    }

    #[test]
    fn no_face_reads_zeros_for_the_face_and_the_frame_still_moves() {
        struct NoFace;
        impl Recognizer for NoFace {
            fn face(&mut self, _frame: &Frame) -> Result<Option<Face>, String> {
                Ok(None)
            }
            fn describe(&self) -> String {
                "no face".to_string()
            }
        }
        let mut tracker = Tracker::new(
            Box::new(Fixed(vec![grey(0), grey(255)].into_iter())),
            Box::new(NoFace),
        );
        let dark = tracker.sample().unwrap();
        let bright = tracker.sample().unwrap();
        assert_eq!(dark.shapes, [0.0; BLENDSHAPES]);
        assert_eq!((bright.yaw, bright.pitch, bright.roll), (0.0, 0.0, 0.0));
        assert!(bright.luma > dark.luma);
        assert!(bright.energy > 0.0);
    }

    #[test]
    fn a_model_failure_is_the_caller_s_to_report() {
        struct Broken;
        impl Recognizer for Broken {
            fn face(&mut self, _frame: &Frame) -> Result<Option<Face>, String> {
                Err("the model cannot read this frame".to_string())
            }
            fn describe(&self) -> String {
                "broken model".to_string()
            }
        }
        let mut tracker =
            Tracker::new(Box::new(Fixed(vec![grey(0)].into_iter())), Box::new(Broken));
        assert_eq!(
            tracker.sample().unwrap_err(),
            "the model cannot read this frame"
        );
    }
}
