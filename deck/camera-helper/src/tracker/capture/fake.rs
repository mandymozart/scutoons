//! #1215 U11: a camera for the checks – the frames a test gives, in order, then no more.
//!
//! The tracker's loop, its one-frame-at-a-time rule and its no-face reading are proven with this, not with a lens: no
//! machine that runs the checks has to have a camera (the owner measures the real one).

use super::super::image::Frame;

/// A camera that answers `frames` once each, then says it has none.
pub struct Fake {
    frames: std::vec::IntoIter<Frame>,
    described: usize,
    /// a state line the fake camera cannot reach: a read that fails after the frames, as a camera that went away does
    fail: Option<String>,
}

impl Fake {
    pub fn new(frames: Vec<Frame>) -> Fake {
        Fake {
            described: frames.len(),
            frames: frames.into_iter(),
            fail: None,
        }
    }

    /// a camera whose first read fails, as one that could not be opened
    pub fn failing(why: &str) -> Fake {
        Fake {
            described: 0,
            frames: Vec::new().into_iter(),
            fail: Some(why.to_string()),
        }
    }
}

impl super::Capture for Fake {
    fn next_frame(&mut self) -> Result<Frame, String> {
        if let Some(why) = &self.fail {
            return Err(why.clone());
        }
        self.frames
            .next()
            .ok_or_else(|| "the fake camera has no more frames".to_string())
    }

    fn describe(&self) -> String {
        format!(
            "fake camera: {} frame{}",
            self.described,
            if self.described == 1 { "" } else { "s" }
        )
    }
}
