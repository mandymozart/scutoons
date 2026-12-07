//! A take (LIVE-CAMERAS.md §7): a phone's pose stream recorded as a camera move. The `Recorder` follows the phone the way
//! a deck does (live_cameras.rs `Follow`: anchored on the held camera's view, Recenter re-anchors, the short ease against
//! the sensor's jitter is the smoothing) and keeps every view; `take` reduces them to keys with the core curve's Reduce – a
//! key stays where leaving it out would move the eye or the look more than a hair from the straight way between its
//! neighbours in time – and times them in beats (the tempo clock running: the take stays on the music) or seconds. Played
//! back, scene_camera.rs `TakeCurves` reads the keys on the core's curve (a smooth curve through the eyes, the look turned the shorter way).
use super::{back, wrap_pi, View};
use crate::live_cameras::Follow;
use crate::scene_camera::{reduce_poses, Length, Take, TakeKey, TAKE_EYE_TOL, TAKE_LOOK_TOL, TAKE_MAX_KEYS};
use glam::{Quat, Vec3};
/// the longest take kept (s); poses after it are dropped
pub const MAX_SECS: f32 = 600.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Sample {
    secs: f32,
    eye: Vec3,
    rot: Quat,
}

/// A take being recorded from the phone holding `camera`.
#[derive(Debug, Clone)]
pub struct Recorder {
    camera: String,
    /// the held camera's view when the take began: the first pose is it, the lens and the aim's distance are its
    anchor: View,
    follow: Follow,
    /// the holding phone's first kept pose: its time (the phone's clock, ms) and where in the take it stands (s)
    t0: Option<(f64, f32)>,
    /// the last pose's time (the phone's clock, ms)
    last: Option<f64>,
    /// the host's clock (s) now and at the last kept pose: what passes between two phones' poses
    now: f64,
    heard: f64,
    samples: Vec<Sample>,
    /// poses are kept as samples (a live follow that is not taking yet only moves the view)
    keeping: bool,
    /// phone metres → scene metres
    scale: f32,
}

/// a kept pose as a page draws it: seconds from the take's start, the eye, the camera's rotation (x y z w)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    pub secs: f32,
    pub eye: Vec3,
    pub rot: Quat,
}

/// A page's camera (position, rotation x y z w; looks down -Z) as the view a take starts on. None: malformed.
pub fn anchor_of(position: &[f64], quaternion: &[f64]) -> Option<View> {
    if position.len() != 3 || quaternion.len() != 4 || !position.iter().chain(quaternion).all(|v| v.is_finite()) {
        return None;
    }
    let eye = Vec3::new(position[0] as f32, position[1] as f32, position[2] as f32);
    let rot = Quat::from_xyzw(quaternion[0] as f32, quaternion[1] as f32, quaternion[2] as f32, quaternion[3] as f32).normalize();
    Some(View::from_eye(eye, eye + rot * Vec3::NEG_Z, crate::scene_camera::Lens::focal(50.0)))
}

/// a pose for a page: position (3), rotation (4), the eye rounded to 0.1 mm and the rotation to 1e-5
pub fn flat(eye: Vec3, rot: Quat) -> [f64; 7] {
    let r = |v: f32, k: f64| (v as f64 * k).round() / k;
    [r(eye.x, 1e4), r(eye.y, 1e4), r(eye.z, 1e4), r(rot.x, 1e5), r(rot.y, 1e5), r(rot.z, 1e5), r(rot.w, 1e5)]
}

/// the eye's look as a shot's yaw and pitch (rad): the eye stands that way from its aim
pub(crate) fn angles(rot: Quat) -> (f32, f32) {
    let b = (rot * Vec3::Z).normalize_or_zero();
    (b.x.atan2(b.z), b.y.clamp(-1.0, 1.0).asin())
}

impl Recorder {
    /// a take of the phone holding `camera`, starting on `anchor` (that camera's view now)
    pub fn new(camera: &str, anchor: View) -> Recorder {
        Recorder { camera: camera.to_string(), anchor, follow: Follow::default(), t0: None, last: None, now: 0.0, heard: 0.0, samples: Vec::new(), keeping: true, scale: 1.0 }
    }

    /// A phone's follow that takes nothing until `keep(true)`: the view it holds moves with the phone (a page's live view), and
    /// `scale` scene metres go for a phone metre.
    pub fn live(camera: &str, anchor: View, scale: f32) -> Recorder {
        Recorder { keeping: false, scale: if scale.is_finite() && scale > 0.0 { scale } else { 1.0 }, ..Recorder::new(camera, anchor) }
    }

    /// Start (true: a new take from the next pose, what was kept goes) or end (false) the keeping of poses.
    pub fn keep(&mut self, on: bool) {
        if on && !self.keeping {
            (self.samples, self.t0) = (Vec::new(), None);
        }
        self.keeping = on;
    }

    pub fn keeping(&self) -> bool {
        self.keeping
    }

    /// the view the follow holds now (eye, rotation); none before the first pose
    pub fn held(&self) -> Option<(Vec3, Quat)> {
        self.follow.view()
    }

    /// the live camera it records (`scene:<id>` or `scene:<id> > shot:<id>`)
    pub fn camera(&self) -> &str {
        &self.camera
    }

    /// A pose of the phone at `t` (its clock, ms): position (3), rotation (x y z w). False: late, malformed or past the
    /// longest take – dropped.
    pub fn pose(&mut self, t: f64, p: &[f64], q: &[f64]) -> bool {
        let secs = self.secs_at(t);
        if self.keeping && secs > MAX_SECS {
            return false;
        }
        let eye = self.anchor.eye();
        let anchor = (eye, crate::live_cameras::look_rotation(eye, self.anchor.target));
        let scaled: Vec<f64> = p.iter().map(|v| v * self.scale as f64).collect();
        if !self.follow.pose(t, &scaled, q, anchor) {
            return false;
        }
        let dt = self.last.map_or(0.0, |l| ((t - l) / 1000.0) as f32);
        self.last = Some(t);
        let Some((eye, rot)) = self.follow.step(dt) else { return false };
        if self.keeping {
            self.t0.get_or_insert((t, secs));
            self.heard = self.now;
            self.samples.push(Sample { secs, eye, rot });
        }
        true
    }

    /// where in the take a pose at `t` stands (s): by its phone's clock, a phone's first after what passed since the one before
    fn secs_at(&self, t: f64) -> f32 {
        match self.t0 {
            Some((t0, from)) => from + ((t - t0) / 1000.0) as f32,
            None if self.samples.is_empty() => 0.0,
            None => self.secs() + (self.now - self.heard).max(0.0) as f32,
        }
    }

    /// the host's clock (s) as the next poses come
    pub fn at(&mut self, now: f64) {
        self.now = now;
    }

    /// Another phone took the camera: the take goes on from the view held now, on the new phone's own clock
    pub fn handover(&mut self) {
        self.follow.handover();
        (self.t0, self.last) = (None, None);
    }

    /// the phone's Recenter: its next pose is the view now
    pub fn recenter(&mut self) {
        self.follow.recenter();
    }

    /// A page's Recenter (the storyboard's): the follow goes back to the camera it began from, so a camera never stays stuck
    pub fn recenter_on_shot(&mut self) {
        self.follow.reanchor();
    }

    /// how long it runs so far (s) and how many poses it kept
    pub fn secs(&self) -> f32 {
        self.samples.last().map_or(0.0, |s| s.secs)
    }

    pub fn poses(&self) -> usize {
        self.samples.len()
    }

    /// the view the follow is on now (the anchor's lens, its aim as far ahead as the anchor's); a take shows its last kept
    /// pose, a live follow that keeps nothing yet the phone's. None before the first pose.
    pub fn view(&self) -> Option<View> {
        let (eye, rot) = self.samples.last().map(|s| (s.eye, s.rot)).or_else(|| self.follow.view())?;
        let (yaw, pitch) = angles(rot);
        let d = self.anchor.distance;
        Some(View { target: eye - back(yaw, pitch) * d, yaw, pitch, distance: d, lens: self.anchor.lens })
    }

    /// The indices of the samples that stay, at most TAKE_MAX_KEYS (the tolerances doubled until they fit): the eye's
    /// axes and the rotation's four numbers each reduced on its own. A rotation's numbers within a quarter of the look's
    /// tolerance keep the turn within it. None: too short to be a move.
    fn kept(&self) -> Option<Vec<usize>> {
        let s = &self.samples;
        if s.len() < 2 || self.secs() <= 0.0 {
            return None;
        }
        let times: Vec<f64> = s.iter().map(|x| f64::from(x.secs)).collect();
        let eye = f64::from(TAKE_EYE_TOL) / 3f64.sqrt();
        let look = f64::from(TAKE_LOOK_TOL) / 4.0;
        let mut rot: Vec<[f32; 4]> = Vec::with_capacity(s.len());
        for x in s {
            // the same turn as the one before, not its other sign
            let q = if rot.last().is_some_and(|r| Quat::from_array(*r).dot(x.rot) < 0.0) { -x.rot } else { x.rot };
            rot.push(q.to_array());
        }
        let mut channels: Vec<(Vec<f64>, f64)> = (0..3).map(|a| (s.iter().map(|x| f64::from(x.eye[a])).collect(), eye)).collect();
        channels.extend((0..4).map(|a| (rot.iter().map(|r| f64::from(r[a])).collect(), look)));
        let mut scale = 1.0;
        loop {
            let kept = reduce_poses(&times, &channels, scale);
            if kept.len() <= TAKE_MAX_KEYS {
                return Some(kept);
            }
            scale *= 2.0;
        }
    }

    /// The take's keys as a page that draws its own camera takes them: the reduced poses, their time in seconds from the
    /// first one, the eye and the rotation as kept (the phone's roll too). None: too short to be a move.
    pub fn keys(&self) -> Option<Vec<Key>> {
        let kept = self.kept()?;
        Some(kept.into_iter().map(|i| Key { secs: self.samples[i].secs, eye: self.samples[i].eye, rot: self.samples[i].rot }).collect())
    }

    /// The take: its keys timed in beats at `bpm` (the tempo clock ran), else in seconds, and the view it ends on (the
    /// anchor's lens, its aim as far ahead as the anchor's). None: too short to be a move.
    pub fn take(&self, bpm: Option<f64>) -> Option<(Take, View)> {
        let s = &self.samples;
        let kept = self.kept()?;
        let r = |v: f32, k: f32| (v * k).round() / k;
        let time = |secs: f32| match bpm {
            Some(bpm) => Length::Beats(r(secs * (bpm / 60.0) as f32, 1000.0)),
            None => Length::Seconds(r(secs, 1000.0)),
        };
        let mut keys: Vec<TakeKey> = Vec::with_capacity(kept.len());
        for i in kept {
            let (yaw, pitch) = angles(s[i].rot);
            let key = TakeKey { at: s[i].eye.to_array().map(|v| r(v, 1000.0)), yaw: r(wrap_pi(yaw).to_degrees(), 100.0), pitch: r(pitch.to_degrees(), 100.0), time: time(s[i].secs) };
            // two keys rounded onto one moment: the later stays
            match keys.last_mut() {
                Some(k) if k.time.value() >= key.time.value() => *k = TakeKey { time: k.time, ..key },
                _ => keys.push(key),
            }
        }
        if keys.len() < 2 {
            return None;
        }
        let take = Take { keys, ..Take::default() };
        let end = key_view(take.keys.last()?, self.anchor.distance, self.anchor);
        Some((take, end))
    }
}

/// a key as a view: the eye, the aim `distance` ahead, `like`'s lens
fn key_view(k: &TakeKey, distance: f32, like: View) -> View {
    let (yaw, pitch) = (k.yaw.to_radians(), k.pitch.to_radians());
    let eye = Vec3::from_array(k.at);
    View { target: eye - back(yaw, pitch) * distance, yaw, pitch, distance, lens: like.lens }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene_camera::{Lens, TakeCurves};

    fn anchor() -> View {
        View::from_eye(Vec3::new(0.0, 1.6, 4.0), Vec3::new(0.0, 1.6, 0.0), Lens::focal(50.0))
    }

    /// a phone walking 2 m to its right over 4 s at 60 poses a second, turning a quarter to the left half way, its hand shaking a little
    fn walk(r: &mut Recorder) {
        for i in 0..=240 {
            let s = i as f64 / 60.0;
            let x = (s / 4.0 * 2.0).min(2.0);
            let jitter = 0.002 * ((i * 7919) % 13) as f64 / 13.0;
            let turn = if s < 2.0 { 0.0 } else { ((s - 2.0) / 2.0).min(1.0) * std::f64::consts::FRAC_PI_4 };
            let (sh, ch) = (turn / 2.0).sin_cos();
            assert!(r.pose(1000.0 + s * 1000.0, &[x, jitter, 0.0], &[0.0, sh, 0.0, ch]));
        }
    }

    #[test]
    fn a_take_starts_on_the_held_camera_and_keeps_few_keys() {
        let mut r = Recorder::new("scene:duet > shot:wide", anchor());
        walk(&mut r);
        assert_eq!(r.poses(), 241);
        assert!((r.secs() - 4.0).abs() < 1e-3);
        let (take, end) = r.take(None).expect("a take");
        let k = &take.keys;
        assert!(k.len() >= 3 && k.len() < 60, "thinned and smoothed: {} keys", k.len());
        assert_eq!(k[0].time, Length::Seconds(0.0));
        assert_eq!(k.last().unwrap().time, Length::Seconds(4.0));
        assert!(Vec3::from_array(k[0].at).distance(anchor().eye()) < 0.01, "the first key is the held camera's eye");
        assert!((k[0].yaw - 0.0).abs() < 0.5 && (k[0].pitch).abs() < 0.5, "looking along -Z: {:?}", k[0]);
        let last = k.last().unwrap();
        assert!((last.at[0] - 2.0).abs() < 0.05, "walked 2 m right: {:?}", last.at);
        assert!((last.yaw - 45.0).abs() < 2.0, "turned a quarter left: {}", last.yaw);
        let mut problems = Vec::new();
        let spec = crate::scene_camera::MoveSpec { take: Some(take.clone()), length: take.length().unwrap(), ..crate::scene_camera::MoveSpec::of(crate::scene_camera::MoveKind::Take) };
        spec.problems("move take1", &mut problems);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(end.eye().distance(Vec3::from_array(last.at)) < 1e-3 && (end.distance - 4.0).abs() < 1e-4, "ends on its last key, aimed as far ahead as the anchor");
        // every pose is near the keys' way
        for t in [0.5, 1.5, 2.5, 3.5] {
            let eye = Vec3::from_array(TakeCurves::of(&take).unwrap().at(t / 4.0).0);
            assert!((eye.x - t / 2.0).abs() < 0.08, "{t}: {eye:?}");
        }
    }

    #[test]
    fn a_reduced_take_plays_the_same_move_to_the_eye() {
        let mut r = Recorder::new("scene:duet > shot:wide", anchor());
        walk(&mut r);
        let (take, _) = r.take(None).unwrap();
        let was = TakeCurves::of(&take).unwrap();
        for tol in [0.01f32, 0.02, 0.05] {
            let fewer = take.reduced(tol).unwrap();
            assert!(fewer.keys.len() >= 2 && fewer.keys.len() < take.keys.len(), "{} of {} keys", fewer.keys.len(), take.keys.len());
            assert_eq!((fewer.keys.first(), fewer.keys.last()), (take.keys.first(), take.keys.last()), "its ends stay");
            let now = TakeCurves::of(&fewer).unwrap();
            let (mut eye, mut look) = (0.0f32, 0.0f32);
            for i in 0..=400 {
                let lin = i as f32 / 400.0;
                let ((e0, y0, p0), (e1, y1, p1)) = (was.at(lin), now.at(lin));
                eye = eye.max(Vec3::from_array(e0).distance(Vec3::from_array(e1)));
                look = look.max((y0 - y1).abs().max((p0 - p1).abs()));
            }
            assert!(eye <= tol && look < 0.03, "tol {tol}: the eye strays {eye}, the look {look}");
        }
    }

    #[test]
    fn the_channels_meet_every_key_and_run_smoothly_between() {
        let key = |x: f32, yaw: f32, t: f32| TakeKey { at: [x, 1.0, 0.0], yaw, pitch: 10.0, time: Length::Beats(t) };
        let take = Take { keys: vec![key(0.0, 170.0, 0.0), key(1.0, -170.0, 1.0), key(3.0, -150.0, 2.0), key(4.0, -150.0, 4.0)], ..Take::default() };
        let c = TakeCurves::of(&take).unwrap();
        for (k, lin) in take.keys.iter().zip([0.0, 0.25, 0.5, 1.0]) {
            let (eye, yaw, pitch) = c.at(lin);
            assert!(Vec3::from_array(eye).distance(Vec3::from_array(k.at)) < 1e-5, "{lin}: {eye:?}");
            assert!(wrap_pi(yaw - k.yaw.to_radians()).abs() < 1e-5 && (pitch - 10f32.to_radians()).abs() < 1e-6);
        }
        // the look turns 20 degrees across the back, not 340 the long way round
        let (_, yaw, _) = c.at(0.125);
        assert!((wrap_pi(yaw) - 180f32.to_radians()).abs() < 1e-3 || (wrap_pi(yaw) + 180f32.to_radians()).abs() < 1e-3, "{}", yaw.to_degrees());
        // a way between inner keys (t 1 to 2) leaves and arrives at its neighbours' slopes over their time apart:
        // (3 − 0) / 2 at t 1 and (4 − 1) / 3 at t 2 (Catmull-Rom over time)
        let (p1, p2, m1, m2) = (1.0f32, 3.0, 1.5, 1.0);
        let u = 0.4f32;
        let want = (2.0 * u.powi(3) - 3.0 * u * u + 1.0) * p1 + (u.powi(3) - 2.0 * u * u + u) * m1 + (3.0 * u * u - 2.0 * u.powi(3)) * p2 + (u.powi(3) - u * u) * m2;
        assert!((c.at(0.25 + 0.25 * u).0[0] - want).abs() < 1e-4, "{} {want}", c.at(0.25 + 0.25 * u).0[0]);
        assert!(TakeCurves::of(&Take { keys: vec![key(0.0, 0.0, 0.0)], ..Take::default() }).is_none());
    }

    #[test]
    fn a_live_follow_shows_the_phone_s_view_before_it_keeps_anything() {
        let mut r = Recorder::live("shot", anchor(), 1.0);
        assert_eq!(r.view(), None, "nothing before the first pose");
        let q = [0.0, 0.0, 0.0, 1.0];
        assert!(r.pose(0.0, &[0.0, 0.0, 0.0], &q));
        let from = r.view().expect("the first pose anchors on the camera");
        assert!(from.eye().distance(anchor().eye()) < 1e-3, "it starts where the camera is: {:?}", from.eye());
        assert!((from.distance - anchor().distance).abs() < 1e-4 && from.lens == anchor().lens, "the anchor's lens and aim");
        for i in 1..=30 {
            assert!(r.pose(i as f64 * 50.0, &[i as f64 * 0.05, 0.0, 0.0], &q));
        }
        let now = r.view().expect("a view");
        assert!(now.eye().x > from.eye().x + 0.5, "the stage follows the phone: {:?}", now.eye());
        assert_eq!((r.poses(), r.take(None).is_none()), (0, true), "a view is not a take");
    }

    #[test]
    fn a_live_follow_keeps_nothing_until_it_is_asked_and_scales_the_phone() {
        let anchor = anchor_of(&[0.0, 1.6, 4.0], &[0.0, 0.0, 0.0, 1.0]).expect("an anchor");
        let mut r = Recorder::live("shot", anchor, 2.0);
        assert!(r.pose(0.0, &[0.0, 0.0, 0.0], &[0.0, 0.0, 0.0, 1.0]));
        assert!(r.pose(1000.0, &[1.0, 0.0, 0.0], &[0.0, 0.0, 0.0, 1.0]));
        assert_eq!((r.poses(), r.keys()), (0, None), "nothing kept while it only follows");
        r.keep(true);
        for i in 0..=60 {
            assert!(r.pose(2000.0 + i as f64 * 50.0, &[1.0 + i as f64 / 60.0, 0.0, 0.0], &[0.0, 0.0, 0.0, 1.0]));
        }
        let keys = r.keys().expect("a take");
        assert_eq!(keys.first().unwrap().secs, 0.0);
        assert!((keys.last().unwrap().secs - 3.0).abs() < 1e-3);
        let (held, _) = r.held().unwrap();
        assert!((held.x - 4.0).abs() < 0.2, "2 phone metres at scale 2: {held:?}");
        assert!(keys.last().unwrap().eye.distance(held) < 0.3);
        assert!(anchor_of(&[0.0, f64::NAN, 0.0], &[0.0, 0.0, 0.0, 1.0]).is_none());
    }

    #[test]
    fn a_recenter_on_the_shot_jumps_back_to_the_shot_camera() {
        let anchor = anchor_of(&[0.0, 1.6, 4.0], &[0.0, 0.0, 0.0, 1.0]).unwrap();
        let mut r = Recorder::live("shot", anchor, 1.0);
        assert!(r.pose(0.0, &[0.0, 0.0, 0.0], &[0.0, 0.0, 0.0, 1.0]));
        for i in 1..=30 {
            assert!(r.pose(i as f64 * 100.0, &[i as f64 / 10.0, 0.0, 0.0], &[0.0, 0.0, 0.0, 1.0]));
        }
        assert!(r.held().unwrap().0.x > 2.0, "walked away");
        r.recenter_on_shot();
        assert!(r.pose(4000.0, &[9.0, 0.0, 9.0], &[0.0, 0.0, 0.0, 1.0]));
        let eye = r.held().unwrap().0;
        assert!(eye.distance(Vec3::new(0.0, 1.6, 4.0)) < 1e-3, "back on the shot camera: {eye:?}");
        // a plain recenter (a deck's) still stays where the view is
        assert!(r.pose(4100.0, &[10.0, 0.0, 9.0], &[0.0, 0.0, 0.0, 1.0]));
        let was = r.held().unwrap().0;
        r.recenter();
        assert!(r.pose(4200.0, &[0.0, 0.0, 0.0], &[0.0, 0.0, 0.0, 1.0]));
        assert!(r.held().unwrap().0.distance(was) < 0.5, "a deck's recenter keeps the view");
    }

    #[test]
    fn another_phone_continues_the_take_where_and_when_it_takes_over() {
        // the new phone's clock starts below or above the old one's
        for start in [0.0, 9e6] {
            let mut r = Recorder::new("scene:duet", anchor());
            r.at(10.0);
            walk(&mut r);
            let eye = r.view().unwrap().eye();
            r.handover();
            r.at(10.5);
            let q = [0.0, 0.0, 0.0, 1.0];
            assert!(r.pose(start, &[50.0, 3.0, -20.0], &q));
            assert!((r.secs() - 4.5).abs() < 1e-3, "the half second between them stays: {}", r.secs());
            assert!(r.view().unwrap().eye().distance(eye) < 1e-3, "nothing jumps");
            assert!(!r.pose(start, &[50.0, 3.0, -20.0], &q), "late on the new phone's own clock");
            assert!(r.pose(start + 1000.0, &[50.0, 4.0, -20.0], &q));
            assert_eq!(r.poses(), 243);
            assert!((r.secs() - 5.5).abs() < 1e-3 && (r.view().unwrap().eye().y - eye.y - 1.0).abs() < 0.01, "its metre up, a second on");
            r.handover();
            r.keep(false);
            r.keep(true);
            assert!(r.pose(0.0, &[0.0, 0.0, 0.0], &q) && r.secs() == 0.0, "a new take starts at its first pose");
        }
    }

    #[test]
    fn a_take_on_the_clock_is_timed_in_beats_and_a_recenter_reanchors() {
        let mut r = Recorder::new("scene:duet", anchor());
        walk(&mut r);
        let (take, _) = r.take(Some(120.0)).unwrap();
        assert_eq!(take.length(), Some(Length::Beats(8.0)), "4 s at 120 bpm");
        let mut r = Recorder::new("scene:duet", anchor());
        assert!(r.pose(0.0, &[5.0, 0.0, 5.0], &[0.0, 0.0, 0.0, 1.0]));
        assert!(!r.pose(0.0, &[5.0, 0.0, 5.0], &[0.0, 0.0, 0.0, 1.0]), "a late pose is dropped");
        assert!(!r.pose(10.0, &[f64::NAN, 0.0, 0.0], &[0.0, 0.0, 0.0, 1.0]), "a malformed one too");
        assert!(r.take(None).is_none(), "one pose is no move");
        assert!(r.pose(500.0, &[6.0, 0.0, 5.0], &[0.0, 0.0, 0.0, 1.0]));
        r.recenter();
        assert!(r.pose(1000.0, &[0.0, 0.0, 0.0], &[0.0, 0.0, 0.0, 1.0]), "a jump of the phone after a recenter");
        let (take, _) = r.take(None).unwrap();
        let end = Vec3::from_array(take.keys.last().unwrap().at);
        assert!(end.distance(Vec3::new(1.0, 1.6, 4.0)) < 0.3, "goes on from where the view was, not where the phone jumped: {end:?}");
    }
}
