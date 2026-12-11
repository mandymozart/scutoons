//! #1215 U11 (U4's rule, native): one frame's movement energy, the moving content's centroid and the mean luma.
//!
//! The browser's tracker draws each frame to a 32 x 24 canvas and reads the luma grid (`shared/live-deck/src/camera-tracker.ts`,
//! `analyseGrid`). This module is the same measurement on the native side: the frame is averaged into the same 32 x 24 grid
//! and three numbers come out, which are exactly the `frame:` values U1 folds:
//!
//! - `energy` – the mean absolute change of the grid since the previous frame, 0 at rest … 1; the first frame has nothing to
//!   compare with, so it reads 0;
//! - `centroid` – the centre of the changed cells weighted by how much each changed, as fractions of the frame (x across,
//!   y down); a still frame reads the centre of the frame, as the browser's does;
//! - `luma` – the grid's mean brightness, 0 dark … 1 bright.
//!
//! The measurement is the adapter's, like the browser's: no clamp, threshold or scale is a deck rule here (U1's `fold_camera`
//! clamps and normalises). The numbers are what a mapping sees, and the two adapters answer the same shape.

use super::image::Frame;

/// the luma grid's width: the adapter's measurement size, not a deck rule (the browser's `GRID_W`)
pub const GRID_W: usize = 32;
/// the luma grid's height (the browser's `GRID_H`)
pub const GRID_H: usize = 24;
/// a still frame's centroid: the frame's own centre, the browser's `REST_CENTROID`
pub const REST_CENTROID: [f32; 2] = [0.5, 0.5];

/// the three frame values one sample carries
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameValues {
    pub energy: f32,
    pub centroid: [f32; 2],
    pub luma: f32,
}

/// The frame analysis across a run: the previous grid, so the next frame has something to compare with.
#[derive(Debug, Default)]
pub struct Analysis {
    previous: Option<Vec<f32>>,
}

impl Analysis {
    pub fn new() -> Analysis {
        Analysis { previous: None }
    }

    /// measure `frame` and remember its grid as the next frame's comparison
    pub fn push(&mut self, frame: &Frame) -> FrameValues {
        let grid = grid_of(frame);
        let values = analyse(&grid, self.previous.as_deref());
        self.previous = Some(grid);
        values
    }
}

/// `luma` (a `GRID_W` x `GRID_H` grid, 0 … 1 each) against the previous grid: the mean change, where it changed and the
/// mean brightness. The same arithmetic as the browser's `analyseGrid`.
pub fn analyse(luma: &[f32], previous: Option<&[f32]>) -> FrameValues {
    let mut sum = 0.0f32;
    let mut moved = 0.0f32;
    let mut wx = 0.0f32;
    let mut wy = 0.0f32;
    for y in 0..GRID_H {
        for x in 0..GRID_W {
            let index = y * GRID_W + x;
            let value = luma.get(index).copied().unwrap_or(0.0);
            sum += value;
            if let Some(previous) = previous {
                let delta = (value - previous.get(index).copied().unwrap_or(0.0)).abs();
                moved += delta;
                wx += delta * (x as f32 + 0.5);
                wy += delta * (y as f32 + 0.5);
            }
        }
    }
    let cells = (GRID_W * GRID_H) as f32;
    let centroid = if moved > 0.0 {
        [wx / moved / GRID_W as f32, wy / moved / GRID_H as f32]
    } else {
        REST_CENTROID
    };
    FrameValues {
        energy: if previous.is_some() {
            moved / cells
        } else {
            0.0
        },
        centroid,
        luma: sum / cells,
    }
}

/// `frame`'s brightness as the browser reads it: each grid cell is the mean of its pixels' `(r + g + b) / (255 * 3)`.
/// The cell's pixels are averaged with equal weight (the browser's draw scales with its own smoothing; a box average is
/// the same measurement at this size and stays deterministic on every machine).
pub fn grid_of(frame: &Frame) -> Vec<f32> {
    let width = frame.width() as usize;
    let height = frame.height() as usize;
    let rgb = frame.rgb();
    let mut grid = vec![0.0f32; GRID_W * GRID_H];
    for cy in 0..GRID_H {
        let y0 = cy * height / GRID_H;
        let y1 = ((cy + 1) * height / GRID_H).max(y0 + 1).min(height);
        for cx in 0..GRID_W {
            let x0 = cx * width / GRID_W;
            let x1 = ((cx + 1) * width / GRID_W).max(x0 + 1).min(width);
            let mut sum = 0.0f32;
            let mut pixels = 0u32;
            for y in y0..y1 {
                for x in x0..x1 {
                    let base = (y * width + x) * 3;
                    sum += (rgb[base] as f32 + rgb[base + 1] as f32 + rgb[base + 2] as f32)
                        / (255.0 * 3.0);
                    pixels += 1;
                }
            }
            grid[cy * GRID_W + cx] = if pixels > 0 { sum / pixels as f32 } else { 0.0 };
        }
    }
    grid
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uniform(width: u32, height: u32, value: u8) -> Frame {
        Frame::new(width, height, vec![value; (width * height * 3) as usize])
    }

    /// the left half black, the right half white, each pixel a colour
    fn halves(width: u32, height: u32, left: u8, right: u8) -> Frame {
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        for _ in 0..height {
            for x in 0..width {
                rgb.extend_from_slice(&[if x < width / 2 { left } else { right }; 3]);
            }
        }
        Frame::new(width, height, rgb)
    }

    #[test]
    fn a_first_uniform_frame_reads_its_brightness_and_no_movement() {
        let mut analysis = Analysis::new();
        let values = analysis.push(&uniform(64, 48, 255));
        assert_eq!(values.energy, 0.0);
        assert_eq!(values.centroid, REST_CENTROID);
        assert!((values.luma - 1.0).abs() < 1e-6);
        let dark = analysis.push(&uniform(64, 48, 0));
        assert!((dark.luma - 0.0).abs() < 1e-6);
        assert!(
            (dark.energy - 1.0).abs() < 1e-6,
            "the whole frame changed from white to black"
        );
    }

    #[test]
    fn the_centroid_is_where_the_change_is() {
        let mut analysis = Analysis::new();
        analysis.push(&halves(64, 48, 0, 0));
        let changed = analysis.push(&halves(64, 48, 0, 255));
        assert!(changed.energy > 0.0);
        assert!(
            changed.centroid[0] > 0.6,
            "the change is on the right half: {}",
            changed.centroid[0]
        );
        assert!((changed.centroid[1] - 0.5).abs() < 0.05);
        // the next identical frame reads no movement again
        let still = analysis.push(&halves(64, 48, 0, 255));
        assert_eq!(still.energy, 0.0);
        assert_eq!(still.centroid, REST_CENTROID);
    }

    #[test]
    fn the_grid_is_the_browser_s_luma_measurement() {
        let grid = grid_of(&halves(64, 48, 10, 250));
        assert_eq!(grid.len(), GRID_W * GRID_H);
        assert!((grid[0] - 10.0 / 255.0).abs() < 1e-6);
        assert!((grid[GRID_W - 1] - 250.0 / 255.0).abs() < 1e-6);
        let mean: f32 = grid.iter().sum::<f32>() / grid.len() as f32;
        assert!(
            (mean - (10.0 + 250.0) / 2.0 / 255.0).abs() < 1e-5,
            "mean {mean}"
        );
    }
}
