//! #1215 U11: the camera, one frame at a time.
//!
//! `Capture` is the seam the tests and the tracker share: a real camera is a platform program (Media Foundation on Windows,
//! V4L2 on Linux) and a fake is a list of frames, so the tracker's loop can be proven without a camera. Nothing here stores
//! a frame: `next_frame` answers the newest frame, and the caller drops it after its sample (latest wins, A10).

pub mod fake;

#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
mod linux;

use super::image::Frame;

/// One camera. Frames are RGB8, rows top down, one at a time.
pub trait Capture {
    /// The next frame the camera has. This is where the loop waits: a camera answers at its own rate, and a camera that
    /// goes away is an error (the helper reports it and the deck plays on).
    fn next_frame(&mut self) -> Result<Frame, String>;

    /// what this camera is, for the helper's one log line
    fn describe(&self) -> String;
}

/// This platform's camera: the first video device Media Foundation or V4L2 offers.
pub fn open() -> Result<Box<dyn Capture>, String> {
    #[cfg(windows)]
    {
        windows::Camera::open().map(|camera| Box::new(camera) as Box<dyn Capture>)
    }
    #[cfg(target_os = "linux")]
    {
        linux::Camera::open().map(|camera| Box::new(camera) as Box<dyn Capture>)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err("no camera capture exists for this platform: the tracker runs on Windows (Media Foundation) and Linux (V4L2)".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::fake::Fake;
    use super::Capture;

    #[test]
    fn the_fake_camera_answers_its_frames_then_ends() {
        let mut camera = Fake::new(vec![super::Frame::black(2, 2)]);
        assert_eq!(camera.next_frame().unwrap().rgb().len(), 12);
        assert!(camera.next_frame().is_err());
        assert_eq!(camera.describe(), "fake camera: 1 frame");
    }
}
