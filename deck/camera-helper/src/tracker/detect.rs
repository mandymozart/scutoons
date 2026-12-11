//! #1215 U11: the bundle's first graph — MediaPipe's BlazeFace short-range face detector.
//!
//! One 128 x 128 RGB image in, one face rectangle out. The pieces are MediaPipe's own and are named where they come from:
//!
//! - the anchors are the legacy short-range set (`SsdAnchorsCalculator`: 4 layers, strides 8/16/16/16, fixed anchor size,
//!   896 anchors), which is also what the model's 896 x 16 regressors count;
//! - the decode is `TensorsToDetectionsCalculator`'s (`reverse_output_order` = true, so the box is `x, y, w, h` in the
//!   letterboxed input's normalised space, and the six keypoints follow);
//! - the score is the class score clipped to +-100 and passed through a sigmoid, and the minimum is the graph's
//!   `min_detection_confidence` (0.5);
//! - the cluster step is `NonMaxSuppressionCalculator`'s WEIGHTED algorithm: overlapping boxes are averaged by score into
//!   one box instead of dropped, with intersection-over-union above the graph's `min_suppression_threshold` (0.3);
//! - the face rectangle is `NormRectFromKeyPoints` (the keypoints' box) turned by the eye line and grown 1.5 x
//!   (`DetectionsToRectsCalculator` + `RectTransformationCalculator` with `scale_x = scale_y = 1.5`), which is the region
//!   the landmark graph crops.
//!
//! Every coordinate this module answers is normalised to the frame (`0..=1`), the space `Rect` takes when scaled by the
//! frame's size.

use super::image::Rect;

/// The detector's input side, in pixels (the model's `[1, 128, 128, 3]`).
pub const INPUT: u32 = 128;
/// The regressors' values per anchor: 4 box coordinates and 6 keypoints of 2.
pub const COORDS: usize = 16;
/// The anchors MediaPipe's short-range BlazeFace has (a 16 x 16 cell layer, then three 8 x 8 ones, two anchors each).
pub const ANCHORS: usize = 896;
/// The detector graph's `min_detection_confidence`.
pub const MIN_SCORE: f32 = 0.5;
/// The detector graph's `min_suppression_threshold`.
pub const MIN_SUPPRESSION: f32 = 0.3;
/// The rect the landmark graph crops is this much larger than the detected face.
pub const ROI_SCALE: f32 = 1.5;
/// How many keypoints BlazeFace predicts.
pub const KEYPOINTS: usize = 6;

/// One decoding anchor: its centre and size in the input's normalised coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// The 896 anchors of the short-range detector at `input` x `input` pixels.
///
/// MediaPipe's `SsdAnchorsCalculator` merges the layers that share a stride into one feature map whose cells carry every
/// merged layer's anchors: `strides = [8, 16, 16, 16]` is a 16 x 16 map with two anchors per cell (the aspect-ratio one and
/// the interpolated-scale one), then one 8 x 8 map with **six** anchors per cell (those two, once for each of the three
/// stride-16 layers, in layer order). The model's 896 regressors are in that order; any other order decodes a prediction at
/// the wrong anchor. The model was converted with `fixed_anchor_size`, so every anchor is the unit square and its size only
/// says two anchors of a cell share the cell's centre.
pub fn anchors(input: u32) -> Vec<Anchor> {
    const GROUPS: [u32; 2] = [8, 16];
    const LAYERS: [u32; 2] = [1, 3];
    const OFFSET: f32 = 0.5;
    let mut out = Vec::with_capacity(ANCHORS);
    for (group, layers) in GROUPS.into_iter().zip(LAYERS) {
        let cells = input.div_ceil(group);
        for y in 0..cells {
            for x in 0..cells {
                let centre = Anchor {
                    x: (x as f32 + OFFSET) / cells as f32,
                    y: (y as f32 + OFFSET) / cells as f32,
                    w: 1.0,
                    h: 1.0,
                };
                for _ in 0..layers * 2 {
                    out.push(centre);
                }
            }
        }
    }
    out
}

/// One decoded face: its box, the score that kept it, and BlazeFace's six keypoints, all normalised to the detector's
/// input (the letterbox's space, which `Padding::unpad` turns back into the frame's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detection {
    pub rect: Rect,
    pub score: f32,
    pub keypoints: [[f32; 2]; KEYPOINTS],
}

/// Decode the detector's two tensors (`regressors` of `ANCHORS * COORDS` and `scores` of `ANCHORS`) into faces kept by
/// `MIN_SCORE`, clustered by `MIN_SUPPRESSION`, best first.
pub fn decode(regressors: &[f32], scores: &[f32], input: u32) -> Vec<Detection> {
    let anchors = anchors(input);
    assert_eq!(
        regressors.len(),
        anchors.len() * COORDS,
        "the detector writes {COORDS} numbers per anchor"
    );
    assert_eq!(scores.len(), anchors.len(), "one score per anchor");
    let scale = input as f32;
    let mut out = Vec::new();
    for (i, anchor) in anchors.iter().enumerate() {
        let score = sigmoid(regressors_are_not_scores(scores[i]));
        if score < MIN_SCORE {
            continue;
        }
        let raw = &regressors[i * COORDS..(i + 1) * COORDS];
        // `reverse_output_order`: the box is x, y, w, h rather than y, x, h, w
        let x_center = raw[0] / scale * anchor.w + anchor.x;
        let y_center = raw[1] / scale * anchor.h + anchor.y;
        let width = raw[2] / scale * anchor.w;
        let height = raw[3] / scale * anchor.h;
        let mut keypoints = [[0.0f32; 2]; KEYPOINTS];
        for (k, keypoint) in keypoints.iter_mut().enumerate() {
            keypoint[0] = raw[4 + k * 2] / scale * anchor.w + anchor.x;
            keypoint[1] = raw[5 + k * 2] / scale * anchor.h + anchor.y;
        }
        out.push(Detection {
            rect: Rect {
                center_x: x_center,
                center_y: y_center,
                width,
                height,
                rotation: 0.0,
            },
            score,
            keypoints,
        });
    }
    weighted_nms(out)
}

/// The score the detector writes is a logit: MediaPipe clips it to +-100 and passes it through a sigmoid.
fn regressors_are_not_scores(raw: f32) -> f32 {
    raw.clamp(-100.0, 100.0)
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// `NonMaxSuppressionCalculator`'s WEIGHTED algorithm: the best box of a cluster is replaced by the score-weighted mean
/// of the boxes that overlap it, and the cluster keeps the best score.
fn weighted_nms(mut detections: Vec<Detection>) -> Vec<Detection> {
    detections.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut suppressed = vec![false; detections.len()];
    let mut kept = Vec::new();
    for i in 0..detections.len() {
        if suppressed[i] {
            continue;
        }
        let mut cluster = vec![i];
        for j in (i + 1)..detections.len() {
            if !suppressed[j] && iou(&detections[i].rect, &detections[j].rect) > MIN_SUPPRESSION {
                suppressed[j] = true;
                cluster.push(j);
            }
        }
        let mut best = detections[i];
        if cluster.len() > 1 {
            let total: f32 = cluster.iter().map(|&j| detections[j].score).sum();
            if total > 0.0 {
                let weighted = |pick: &dyn Fn(&Detection) -> f32| {
                    cluster
                        .iter()
                        .map(|&j| pick(&detections[j]) * detections[j].score)
                        .sum::<f32>()
                        / total
                };
                best.rect = Rect {
                    center_x: weighted(&|d| d.rect.center_x),
                    center_y: weighted(&|d| d.rect.center_y),
                    width: weighted(&|d| d.rect.width),
                    height: weighted(&|d| d.rect.height),
                    rotation: 0.0,
                };
                for k in 0..KEYPOINTS {
                    best.keypoints[k] = [
                        weighted(&|d| d.keypoints[k][0]),
                        weighted(&|d| d.keypoints[k][1]),
                    ];
                }
            }
        }
        kept.push(best);
    }
    kept
}

/// intersection over union of two axis-aligned rects in the same normalised space
fn iou(a: &Rect, b: &Rect) -> f32 {
    let ax0 = a.center_x - a.width / 2.0;
    let ay0 = a.center_y - a.height / 2.0;
    let ax1 = a.center_x + a.width / 2.0;
    let ay1 = a.center_y + a.height / 2.0;
    let bx0 = b.center_x - b.width / 2.0;
    let by0 = b.center_y - b.height / 2.0;
    let bx1 = b.center_x + b.width / 2.0;
    let by1 = b.center_y + b.height / 2.0;
    let w = (ax1.min(bx1) - ax0.max(bx0)).max(0.0);
    let h = (ay1.min(by1) - ay0.max(by0)).max(0.0);
    let intersection = w * h;
    let union = a.width * a.height + b.width * b.height - intersection;
    if union <= 0.0 {
        0.0
    } else {
        intersection / union
    }
}

/// The region the landmark graph crops for `detection`: the detector's own bounding box (MediaPipe's
/// `DetectionsToRectsCalculator` default: `USE_BOUNDING_BOX`), grown `ROI_SCALE` times along the rect's own axes and turned
/// by the eye line (keypoints 0 and 1, in pixels so the frame's aspect is not lost). It is not the keypoints' box: MediaPipe's
/// face detector graph converts the detection's bounding box, not its keypoints, and the keypoints only give the rotation.
pub fn landmark_roi(detection: &Detection, frame_width: u32, frame_height: u32) -> Rect {
    let dx = (detection.keypoints[1][0] - detection.keypoints[0][0]) * frame_width as f32;
    let dy = (detection.keypoints[1][1] - detection.keypoints[0][1]) * frame_height as f32;
    let rotation = normalize_radians(dy.atan2(dx));
    Rect {
        center_x: detection.rect.center_x,
        center_y: detection.rect.center_y,
        width: detection.rect.width * ROI_SCALE,
        height: detection.rect.height * ROI_SCALE,
        rotation,
    }
}

/// `NormalizeRadians`: the angle in `(-pi, pi]`.
fn normalize_radians(angle: f32) -> f32 {
    let two_pi = std::f32::consts::TAU;
    let angle = angle % two_pi;
    if angle > std::f32::consts::PI {
        angle - two_pi
    } else if angle <= -std::f32::consts::PI {
        angle + two_pi
    } else {
        angle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_short_range_detector_has_its_896_anchors_in_cell_order() {
        let anchors = anchors(INPUT);
        assert_eq!(anchors.len(), ANCHORS);
        // the first layer is 16 x 16 cells with two anchors each, the first at (0.5/16, 0.5/16)
        assert!((anchors[0].x - 0.5 / 16.0).abs() < 1e-6);
        assert!((anchors[0].y - 0.5 / 16.0).abs() < 1e-6);
        assert_eq!(
            anchors[0], anchors[1],
            "both anchors of a cell share the fixed unit size and centre"
        );
        // 512 anchors in the first map, then one 8 x 8 map carrying the three stride-16 layers' anchors: six per cell
        assert_eq!(anchors[512], anchors[517]);
        assert!((anchors[512].x - 0.5 / 8.0).abs() < 1e-6);
        assert!((anchors[518].x - 1.5 / 8.0).abs() < 1e-6, "the next cell");
        assert!(anchors[518].x > anchors[512].x);
        assert_eq!(
            anchors.iter().filter(|a| a.w == 1.0 && a.h == 1.0).count(),
            ANCHORS
        );
    }

    #[test]
    fn a_zero_regression_at_one_anchor_reads_its_own_cell() {
        let mut regressors = vec![0.0f32; ANCHORS * COORDS];
        let mut scores = vec![-100.0f32; ANCHORS];
        scores[0] = 20.0;
        let decoded = decode(&regressors, &scores, INPUT);
        assert_eq!(decoded.len(), 1);
        assert!((decoded[0].rect.center_x - 0.5 / 16.0).abs() < 1e-6);
        assert_eq!(
            decoded[0].rect.width, 0.0,
            "a zero size prediction is the anchor's own size, which is 1 / 128"
        );
        regressors[2] = 64.0; // half the input's width, so half the frame
        let decoded = decode(&regressors, &scores, INPUT);
        assert!(
            (decoded[0].rect.width - 0.5).abs() < 1e-5,
            "{}",
            decoded[0].rect.width
        );
    }

    #[test]
    fn the_score_is_a_clipped_sigmoid() {
        assert!((sigmoid(regressors_are_not_scores(0.0)) - 0.5).abs() < 1e-6);
        assert!(sigmoid(regressors_are_not_scores(1000.0)) > 0.999);
        assert!(sigmoid(regressors_are_not_scores(-1000.0)) < 0.001);
    }

    #[test]
    fn two_overlapping_faces_cluster_into_one_and_a_distant_one_stays() {
        let one = |x: f32, score: f32| Detection {
            rect: Rect {
                center_x: x,
                center_y: 0.5,
                width: 0.2,
                height: 0.2,
                rotation: 0.0,
            },
            score,
            keypoints: [[0.0; 2]; KEYPOINTS],
        };
        let kept = weighted_nms(vec![one(0.10, 0.9), one(0.12, 0.6), one(0.80, 0.8)]);
        assert_eq!(kept.len(), 2, "the two overlapping boxes are one");
        assert!((kept[0].score - 0.9).abs() < 1e-6);
        assert!(
            (kept[0].rect.center_x - (0.10 * 0.9 + 0.12 * 0.6) / 1.5).abs() < 1e-5,
            "the weighted centre"
        );
        assert!((kept[1].rect.center_x - 0.8).abs() < 1e-6);
    }

    #[test]
    fn the_landmark_roi_is_the_detection_box_turned_and_grown() {
        let mut keypoints = [[0.0f32; 2]; KEYPOINTS];
        keypoints[0] = [0.3, 0.4];
        keypoints[1] = [0.6, 0.4];
        let detection = Detection {
            rect: Rect {
                center_x: 0.45,
                center_y: 0.5,
                width: 0.5,
                height: 0.2,
                rotation: 0.0,
            },
            score: 1.0,
            keypoints,
        };
        let roi = landmark_roi(&detection, 640, 480);
        assert!((roi.center_x - 0.45).abs() < 1e-6);
        assert!((roi.center_y - 0.5).abs() < 1e-6);
        assert!(
            (roi.width - 0.75).abs() < 1e-6,
            "the detection box, 1.5 times"
        );
        assert!((roi.height - 0.3).abs() < 1e-6);
        assert_eq!(roi.rotation, 0.0, "a level eye line is no turn");
        // the eye line turned by a tenth of a radian in the frame's pixels turns the rect by the same angle
        keypoints[1] = [0.6, 0.5];
        let turned = landmark_roi(
            &Detection {
                keypoints,
                ..detection
            },
            640,
            480,
        );
        assert!((turned.rotation - (0.1f32 * 480.0).atan2(0.3f32 * 640.0)).abs() < 1e-5);
    }
}
