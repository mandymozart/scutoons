//! The trolley track as a path: Bézier segments between its points, walked by arc length so a move along it keeps an even
//! speed – or, when its points have arrival times, reaches each point on its time with the way's ease (`timing`, a curve of
//! the share of the track's length over the share of the move's time). Every way is read on the core's curve (`cubic`).
//! Built once when the scene's camera arrives; `at` and `tangent` allocate nothing.
use crate::scene_camera::{smooth_slope, Ease, Length, Track};
use deck_core::curve::{way_at, Curve, Handle, Key, Mode, TimeBase};
use glam::Vec3;

/// samples per segment for the arc length
const SAMPLES: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    segs: Vec<[Vec3; 4]>,
    /// the length walked at each sample, from 0; `SAMPLES` per segment and the end
    walked: Vec<f32>,
    /// each point's arrival time and the ease of the way there (the track's)
    times: Vec<Option<Length>>,
    eases: Vec<Option<Ease>>,
}

fn v(a: [f32; 3]) -> Vec3 {
    Vec3::from_array(a)
}

/// each segment's four control points: a point's handle, else a smooth curve through its neighbours (scene_camera.rs
/// `smooth_slope`, the points one apart)
pub fn controls(track: &Track) -> Vec<[Vec3; 4]> {
    let p = &track.points;
    let at: Vec<Vec3> = p.iter().map(|x| v(x.at)).collect();
    let apart: Vec<f64> = (0..p.len()).map(|i| i as f64).collect();
    let handle = |i: usize| p[i].handle.map_or_else(|| smooth_slope(&at, &apart, i) / 3.0, v);
    (0..p.len().saturating_sub(1)).map(|i| [at[i], at[i] + handle(i), at[i + 1] - handle(i + 1), at[i + 1]]).collect()
}

/// The cubic through four control values at `u` (0..1, evenly): the core curve's Bezier way with its handles a third long.
pub fn cubic(c: [f32; 4], u: f32) -> f32 {
    const THIRD: f64 = 1.0 / 3.0;
    let (a, b) = (f64::from(c[0]), f64::from(c[3]));
    let from = Key { id: 0, time: 0.0, value: a, mode: Mode::Bezier, in_handle: Handle::FLAT, out_handle: Handle::new(THIRD, f64::from(c[1]) - a) };
    let to = Key { id: 1, time: 1.0, value: b, mode: Mode::Bezier, in_handle: Handle::new(-THIRD, f64::from(c[2]) - b), out_handle: Handle::FLAT };
    match u {
        u if u <= 0.0 => c[0],
        u if u >= 1.0 => c[3],
        u => way_at(&from, &to, f64::from(u)) as f32,
    }
}

/// a segment's point at `t` (0..1), each axis on the core's curve
pub fn bezier(c: &[Vec3; 4], t: f32) -> Vec3 {
    let axis = |f: fn(&Vec3) -> f32| cubic([f(&c[0]), f(&c[1]), f(&c[2]), f(&c[3])], t);
    Vec3::new(axis(|p| p.x), axis(|p| p.y), axis(|p| p.z))
}

/// the way a segment runs at `t`: the cubic's own derivative
pub(crate) fn bezier_tangent(c: &[Vec3; 4], t: f32) -> Vec3 {
    let u = 1.0 - t;
    (c[1] - c[0]) * (3.0 * u * u) + (c[2] - c[1]) * (6.0 * u * t) + (c[3] - c[2]) * (3.0 * t * t)
}

impl Path {
    /// None: fewer than two points
    pub fn of(track: &Track) -> Option<Path> {
        if track.points.len() < 2 {
            return None;
        }
        let segs = controls(track);
        let mut walked = Vec::with_capacity(segs.len() * SAMPLES + 1);
        let mut total = 0.0;
        walked.push(0.0);
        for c in &segs {
            let mut last = c[0];
            for k in 1..=SAMPLES {
                let p = bezier(c, k as f32 / SAMPLES as f32);
                total += p.distance(last);
                last = p;
                walked.push(total);
            }
        }
        Some(Path { segs, walked, times: track.points.iter().map(|p| p.time).collect(), eases: track.points.iter().map(|p| p.ease).collect() })
    }

    pub fn len(&self) -> f32 {
        *self.walked.last().unwrap_or(&0.0)
    }

    /// whether a point has its own arrival time
    pub fn timed(&self) -> bool {
        self.times.iter().any(Option::is_some)
    }

    /// how long a fly-through along it takes: the end's time, else the move's `length`
    pub fn length(&self, length: Length) -> Length {
        self.times.last().copied().flatten().unwrap_or(length)
    }

    /// point `i`'s share of the track's length
    fn s_of(&self, i: usize) -> f32 {
        let len = self.len();
        if len <= 0.0 {
            return i as f32 / self.segs.len().max(1) as f32;
        }
        self.walked[(i * SAMPLES).min(self.walked.len() - 1)] / len
    }

    /// The timed fly-through for a move of `length` on a clock of `per_bar` and `bpm`: where along the track (0..1 of its
    /// length) it is at each share of its time (0..1) – every point at its time, a point without one by the track's length
    /// between its timed neighbours, each way with the ease of the point it arrives at. None: no point has a time, or no
    /// time passes.
    pub fn timing(&self, length: Length, per_bar: u32, bpm: f64) -> Option<Curve> {
        if !self.timed() {
            return None;
        }
        let n = self.times.len();
        let secs = |l: Length| l.seconds(per_bar, bpm) as f32;
        let mut t: Vec<Option<f32>> = self.times.iter().map(|x| x.map(secs)).collect();
        t[0] = Some(0.0);
        t[n - 1] = Some(secs(self.length(length)));
        let s: Vec<f32> = (0..n).map(|i| self.s_of(i)).collect();
        let mut a = 0;
        for b in 1..n {
            let Some(tb) = t[b] else { continue };
            let ta = t[a].unwrap_or(0.0).min(tb);
            for i in a + 1..b {
                let share = if s[b] > s[a] { (s[i] - s[a]) / (s[b] - s[a]) } else { (i - a) as f32 / (b - a) as f32 };
                t[i] = Some(ta + (tb - ta) * share);
            }
            t[b] = Some(tb.max(ta));
            a = b;
        }
        let total = t[n - 1].unwrap_or(0.0);
        if total <= 0.0 {
            return None;
        }
        let at = |i: usize| (f64::from(t[i].unwrap_or(0.0) / total), f64::from(s[i]));
        let mut curve = Curve::new(TimeBase::Seconds);
        for i in 1..n {
            self.eases[i].unwrap_or(Ease::Linear).way(&mut curve, at(i - 1), at(i));
        }
        Some(curve)
    }

    pub fn is_empty(&self) -> bool {
        self.len() <= 0.0
    }

    /// the segment and its parameter at `s` (0..1 of the length)
    fn locate(&self, s: f32) -> (usize, f32) {
        let goal = s.clamp(0.0, 1.0) * self.len();
        let i = self.walked.partition_point(|w| *w < goal).clamp(1, self.walked.len() - 1);
        let (a, b) = (self.walked[i - 1], self.walked[i]);
        let f = if b > a { (goal - a) / (b - a) } else { 0.0 };
        let sample = (i - 1) as f32 + f;
        let seg = ((sample / SAMPLES as f32) as usize).min(self.segs.len() - 1);
        (seg, (sample - (seg * SAMPLES) as f32) / SAMPLES as f32)
    }

    /// the point at `s` (0 the start, 1 the end, by length)
    pub fn at(&self, s: f32) -> Vec3 {
        if s <= 0.0 {
            return self.segs[0][0];
        }
        if s >= 1.0 {
            return self.segs[self.segs.len() - 1][3];
        }
        let (seg, t) = self.locate(s);
        bezier(&self.segs[seg], t)
    }

    /// the way the track runs at `s` (unit length; a degenerate spot: towards the end)
    pub fn tangent(&self, s: f32) -> Vec3 {
        let (seg, t) = self.locate(s);
        bezier_tangent(&self.segs[seg], t).try_normalize().unwrap_or_else(|| (self.at(1.0) - self.at(0.0)).try_normalize().unwrap_or(Vec3::NEG_Z))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene_camera::TrackPoint;

    fn track(points: &[[f32; 3]]) -> Track {
        Track { points: points.iter().map(|p| TrackPoint::at(*p)).collect() }
    }

    #[test]
    fn timed_points_are_reached_on_their_time_and_untimed_ones_by_length() {
        let mut t = track(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [6.0, 0.0, 0.0]]);
        assert!(Path::of(&t).unwrap().timing(Length::Bars(4.0), 4, 120.0).is_none(), "no times: an even walk");
        t.points[1].time = Some(Length::Bars(3.0));
        t.points[3].ease = Some(Ease::InOut);
        let p = Path::of(&t).unwrap();
        let c = p.timing(Length::Bars(4.0), 4, 120.0).unwrap();
        let warp = |lin: f64| c.value_at(lin).unwrap() as f32;
        // the end has no time: the move's 4 bars; point 3 between point 2 (bar 3) and the end by length: 1 of 5 m
        let lins: Vec<f64> = c.keys().iter().map(|k| k.time).collect();
        let s: Vec<f32> = c.keys().iter().map(|k| k.value as f32).collect();
        assert!((lins[1] - 0.75).abs() < 1e-4 && (lins[2] - 0.8).abs() < 1e-3 && lins[3] == 1.0, "{lins:?}");
        for (i, x) in [0.0, 1.0, 2.0, 6.0].iter().enumerate() {
            assert!((p.at(warp(lins[i])).x - x).abs() < 0.02, "point {i} on its time");
        }
        assert!((warp(0.375) - s[1] * 0.5).abs() < 1e-4, "an even speed on the way to point 2 (no ease)");
        let mid = (lins[2] + 1.0) * 0.5;
        assert!((warp(mid) - (s[2] + 1.0) * 0.5).abs() < 1e-3, "in-out: halfway in time is halfway there");
        assert!(warp(lins[2] + 0.01) - s[2] < (1.0 - s[2]) * 0.01, "in-out: slow out of point 3");
    }

    #[test]
    fn a_segment_is_the_cubic_through_its_controls() {
        let c = [Vec3::ZERO, Vec3::new(1.0, 2.0, 0.0), Vec3::new(3.0, 2.0, -1.0), Vec3::new(4.0, 0.0, 0.0)];
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            let s = 1.0 - t;
            let want = c[0] * (s * s * s) + c[1] * (3.0 * s * s * t) + c[2] * (3.0 * s * t * t) + c[3] * (t * t * t);
            assert!(bezier(&c, t).distance(want) < 1e-5, "{t}");
        }
        let d = bezier_tangent(&c, 0.0).normalize();
        assert!(d.distance(Vec3::new(1.0, 2.0, 0.0).normalize()) < 1e-2, "leaves along its first handle: {d:?}");
    }

    #[test]
    fn every_ease_of_a_timed_point_shapes_its_way() {
        let mut t = Track::between([0.0, 0.0, 0.0], [4.0, 0.0, 0.0]);
        t.points[1].time = Some(Length::Seconds(2.0));
        for e in Ease::ALL {
            t.points[1].ease = Some(e);
            let c = Path::of(&t).unwrap().timing(Length::Seconds(2.0), 4, 120.0).unwrap();
            for i in 0..=20 {
                let u = i as f32 / 20.0;
                assert!((c.value_at(f64::from(u)).unwrap() as f32 - e.at(u)).abs() < 1e-5, "{e:?} at {u}");
            }
        }
    }

    #[test]
    fn a_straight_track_is_walked_evenly() {
        let p = Path::of(&Track::between([0.0, 1.0, 0.0], [4.0, 1.0, 0.0])).unwrap();
        assert!((p.len() - 4.0).abs() < 1e-3);
        for i in 0..=10 {
            let s = i as f32 / 10.0;
            assert!((p.at(s).x - 4.0 * s).abs() < 1e-3, "{s}: {:?}", p.at(s));
        }
        assert!(p.tangent(0.5).distance(Vec3::X) < 1e-4);
    }

    #[test]
    fn a_curved_track_runs_through_its_points_from_start_to_end() {
        let pts = [[0.0, 1.0, 0.0], [2.0, 1.0, -2.0], [4.0, 2.0, 0.0], [6.0, 1.0, 2.0]];
        let p = Path::of(&track(&pts)).unwrap();
        assert_eq!(p.at(0.0), Vec3::from_array(pts[0]));
        assert_eq!(p.at(1.0), Vec3::from_array(pts[3]));
        for mid in &pts[1..3] {
            let near = (0..=1000).map(|i| p.at(i as f32 / 1000.0).distance(Vec3::from_array(*mid))).fold(f32::MAX, f32::min);
            assert!(near < 0.02, "passes {mid:?}: {near}");
        }
        // even speed: equal steps of s cover nearly equal lengths
        let steps: Vec<f32> = (0..20).map(|i| p.at((i + 1) as f32 / 20.0).distance(p.at(i as f32 / 20.0))).collect();
        let (lo, hi) = steps.iter().fold((f32::MAX, 0.0f32), |(lo, hi), s| (lo.min(*s), hi.max(*s)));
        assert!(hi / lo < 1.05, "{lo} … {hi}");
    }

    #[test]
    fn a_handle_bends_the_track() {
        let mut t = Track::between([0.0, 0.0, 0.0], [4.0, 0.0, 0.0]);
        t.points[0].handle = Some([0.0, 0.0, -3.0]);
        let p = Path::of(&t).unwrap();
        assert!(p.at(0.3).z < -0.5, "pulled towards the handle: {:?}", p.at(0.3));
        assert!(p.tangent(0.0).z < -0.9, "leaves along the handle");
        assert!(Path::of(&track(&[[0.0; 3]])).is_none(), "one point is no track");
    }
}
