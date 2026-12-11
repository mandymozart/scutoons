//! #1215 U11: one frame, and the crop every model of the Face Landmarker bundle takes from it.
//!
//! MediaPipe's image preprocessing crops a rotated rectangle out of the frame and letterboxes it to the model's square
//! input (FIT: the rectangle grows to the tensor's aspect, nothing is stretched). This module is that crop and nothing
//! else: an RGB frame in, floats in the model's input layout out. The rectangle maths is MediaPipe's
//! (`GetRotatedSubRectToRectTransformMatrix`, `PadRoi`, `calulators/tensor/image_to_tensor_utils.cc`) written out as a
//! point transform instead of a 4x4 matrix: for a unit square point `(u, v)` of the rect,
//!
//! ```text
//! x = center_x + (cos(rotation) * (u - 0.5) - sin(rotation) * (v - 0.5)) * width
//! y = center_y + (sin(rotation) * (u - 0.5) + cos(rotation) * (v - 0.5)) * height
//! ```
//!
//! which is the same mapping `LandmarkProjectionCalculator` uses to put the model's landmarks back on the frame.

/// One frame of the camera: RGB8, `width * height * 3` bytes, rows top down.
///
/// The camera gives one of these per read and keeps no other: a frame lives from the capture to the sample it makes
/// (U11: "one frame at a time, latest wins, nothing stored").
#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    width: u32,
    height: u32,
    rgb: Vec<u8>,
}

impl Frame {
    /// A frame from `rgb` (RGB8, rows top down). `rgb` must be exactly `width * height * 3` bytes; a camera that says
    /// another size is a programming error in the adapter, not something a sample can be made of.
    pub fn new(width: u32, height: u32, rgb: Vec<u8>) -> Frame {
        assert_eq!(
            rgb.len(),
            width as usize * height as usize * 3,
            "an RGB frame is width * height * 3 bytes"
        );
        assert!(width > 0 && height > 0, "a frame has pixels");
        Frame { width, height, rgb }
    }

    /// An all-black frame of `width` x `height` (a camera that opened but has not delivered yet; a test's first frame).
    pub fn black(width: u32, height: u32) -> Frame {
        Frame::new(width, height, vec![0; width as usize * height as usize * 3])
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// the frame's pixels as RGB8, rows top down
    pub fn rgb(&self) -> &[u8] {
        &self.rgb
    }

    /// Bilinear RGB at pixel coordinates `(x, y)`, where a pixel's centre is at `(i + 0.5, j + 0.5)` and a sample outside
    /// the frame reads black: the same convention MediaPipe's CPU image converter uses for the letterbox's border.
    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let x = x - 0.5;
        let y = y - 0.5;
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let x0 = x0 as i64;
        let y0 = y0 as i64;
        let mut out = [0.0f32; 3];
        for (dx, dy, weight) in [
            (0i64, 0i64, (1.0 - fx) * (1.0 - fy)),
            (1, 0, fx * (1.0 - fy)),
            (0, 1, (1.0 - fx) * fy),
            (1, 1, fx * fy),
        ] {
            let px = x0 + dx;
            let py = y0 + dy;
            if px < 0 || py < 0 || px >= self.width as i64 || py >= self.height as i64 {
                continue;
            }
            let i = (py as usize * self.width as usize + px as usize) * 3;
            for (c, value) in out.iter_mut().enumerate() {
                *value += self.rgb[i + c] as f32 * weight;
            }
        }
        out
    }
}

/// A rotated rectangle in frame pixels: MediaPipe's `RotatedRect` / `NormalizedRect` scaled by the frame's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub center_x: f32,
    pub center_y: f32,
    pub width: f32,
    pub height: f32,
    /// radians, the same sense as MediaPipe's: a point of the rect at `(u, v)` turns by this angle about the centre
    pub rotation: f32,
}

/// The letterbox bands `PadRoi` adds on the four sides of a rect, as fractions of the padded rect (MediaPipe's
/// `LETTERBOX_PADDING`: left, top, right, bottom).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Padding {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Padding {
    pub const NONE: Padding = Padding {
        left: 0.0,
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
    };

    /// a landmark's rect coordinate from its letterboxed tensor coordinate (`LandmarkLetterboxRemovalCalculator`)
    pub fn unpad(&self, x: f32, y: f32) -> (f32, f32) {
        (
            (x - self.left) / (1.0 - self.left - self.right),
            (y - self.top) / (1.0 - self.top - self.bottom),
        )
    }
}

impl Rect {
    /// The whole frame as a rect (rotation 0): what the face detector looks at when no region is given.
    pub fn whole(width: u32, height: u32) -> Rect {
        Rect {
            center_x: width as f32 / 2.0,
            center_y: height as f32 / 2.0,
            width: width as f32,
            height: height as f32,
            rotation: 0.0,
        }
    }

    /// MediaPipe's `PadRoi`: the rect grown on the short side until it has the tensor's aspect, and the bands that growth
    /// was (the model sees no stretch; a landmark maps back by `Padding::unpad`).
    pub fn padded(&self, out_width: u32, out_height: u32) -> (Rect, Padding) {
        let tensor_aspect = out_height as f32 / out_width as f32;
        let roi_aspect = self.height / self.width;
        let (width, height, padding) = if tensor_aspect > roi_aspect {
            let vertical = (1.0 - roi_aspect / tensor_aspect) / 2.0;
            (
                self.width,
                self.width * tensor_aspect,
                Padding {
                    left: 0.0,
                    top: vertical,
                    right: 0.0,
                    bottom: vertical,
                },
            )
        } else {
            let horizontal = (1.0 - tensor_aspect / roi_aspect) / 2.0;
            (
                self.height / tensor_aspect,
                self.height,
                Padding {
                    left: horizontal,
                    top: 0.0,
                    right: horizontal,
                    bottom: 0.0,
                },
            )
        };
        (
            Rect {
                width,
                height,
                ..*self
            },
            padding,
        )
    }

    /// where the rect's unit coordinate `(u, v)` lands on the frame, in pixels
    pub fn to_frame(&self, u: f32, v: f32) -> (f32, f32) {
        let (sin, cos) = self.rotation.sin_cos();
        let dx = u - 0.5;
        let dy = v - 0.5;
        (
            self.center_x + (cos * dx - sin * dy) * self.width,
            self.center_y + (sin * dx + cos * dy) * self.height,
        )
    }

    /// the rect's unit coordinate of a frame point (the inverse of `to_frame`)
    pub fn to_local(&self, x: f32, y: f32) -> (f32, f32) {
        let (sin, cos) = self.rotation.sin_cos();
        let nx = (x - self.center_x) / self.width;
        let ny = (y - self.center_y) / self.height;
        (cos * nx + sin * ny + 0.5, -sin * nx + cos * ny + 0.5)
    }

    /// The rect's pixels as the model's input tensor: `out_height` rows of `out_width * 3` floats, RGB in `0..=1`,
    /// row-major (the `[1, height, width, 3]` layout every image tensor of the bundle takes).
    pub fn crop(&self, frame: &Frame, out_width: u32, out_height: u32) -> Vec<f32> {
        let mut out = vec![0.0f32; out_width as usize * out_height as usize * 3];
        for j in 0..out_height {
            let v = (j as f32 + 0.5) / out_height as f32;
            for i in 0..out_width {
                let u = (i as f32 + 0.5) / out_width as f32;
                let (x, y) = self.to_frame(u, v);
                let rgb = frame.at(x, y);
                let base = (j as usize * out_width as usize + i as usize) * 3;
                out[base..base + 3].copy_from_slice(&rgb);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_frame_is_the_identity_rect() {
        let frame = Frame::new(4, 2, (0..24).collect());
        let rect = Rect::whole(4, 2);
        assert_eq!(rect.to_frame(0.0, 0.0), (0.0, 0.0));
        assert_eq!(rect.to_frame(0.5, 0.5), (2.0, 1.0));
        let (u, v) = rect.to_local(3.0, 2.0);
        assert!((u - 0.75).abs() < 1e-6 && (v - 1.0).abs() < 1e-6);
        assert_eq!(
            frame.at(0.5, 0.5),
            [0.0, 1.0, 2.0],
            "the top-left pixel, centre at (0.5, 0.5)"
        );
        assert_eq!(
            frame.at(-1.0, -1.0),
            [0.0, 0.0, 0.0],
            "outside the frame reads black"
        );
    }

    #[test]
    fn a_square_tensor_pads_the_short_side_and_the_bands_give_the_rect_back() {
        // a 4 x 2 frame in a square tensor: the rect grows to 4 x 4, a quarter band top and bottom
        let rect = Rect::whole(4, 2);
        let (padded, padding) = rect.padded(8, 8);
        assert_eq!(padded.width, 4.0);
        assert_eq!(padded.height, 4.0);
        assert!((padding.top - 0.25).abs() < 1e-6 && (padding.bottom - 0.25).abs() < 1e-6);
        let (u, v) = padding.unpad(0.5, 0.25);
        assert!(
            (u - 0.5).abs() < 1e-6 && v.abs() < 1e-6,
            "the top of the padded rect is the top of the frame"
        );
        // a 2 x 4 frame: the bands are left and right instead
        let (padded, padding) = Rect::whole(2, 4).padded(8, 8);
        assert_eq!((padded.width, padded.height), (4.0, 4.0));
        assert!((padding.left - 0.25).abs() < 1e-6);
    }

    #[test]
    fn a_rotated_rect_crops_its_own_corner() {
        // a frame whose left half is red and right half blue, read through a rect rotated a quarter turn
        let mut rgb = Vec::new();
        for _ in 0..4 {
            for x in 0..4 {
                let c = if x < 2 { [255u8, 0, 0] } else { [0u8, 0, 255] };
                rgb.extend_from_slice(&c);
            }
        }
        let _frame = Frame::new(4, 4, rgb);
        let rect = Rect {
            center_x: 2.0,
            center_y: 2.0,
            width: 4.0,
            height: 4.0,
            rotation: std::f32::consts::FRAC_PI_2,
        };
        let (u, v) = rect.to_frame(0.0, 0.0);
        // a quarter turn clockwise (the frame's y points down) sends the rect's top-left to the frame's top-right
        assert!((u - 4.0).abs() < 1e-4 && v.abs() < 1e-4, "({u}, {v})");
        let (x, y) = rect.to_frame(0.75, 0.5);
        assert!((x - 2.0).abs() < 1e-4, "({x}, {y})");
        assert!((y - 3.0).abs() < 1e-4, "({x}, {y})");
    }

    #[test]
    fn the_crop_is_the_model_s_layout() {
        let frame = Frame::black(6, 6);
        let out = Rect::whole(6, 6).crop(&frame, 4, 3);
        assert_eq!(out.len(), 4 * 3 * 3);
        assert!(out.iter().all(|v| *v == 0.0));
    }
}
