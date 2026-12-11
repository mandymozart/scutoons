//! The way-B measurement (agents/research/XR-DECK-RENDERER.md §9): 8th Wall tracks, the deck draws the phone camera's
//! picture and one primitive on one printed target. A disposable experiment behind the feature `way-b`; no published
//! build carries it.
//!
//! The page forwards what the tracker and the camera say, as numbers; everything decided is here: the tracker's
//! conventions in the deck's (convert.rs), which picture a pose is drawn with (ring.rs), what is found (the core's
//! `Tracking`), when a run starts and ends and how it reads (report.rs).
use crate::scene_document::SceneDocument;
use crate::scene_targets::{TargetInput, Tracking};
use crate::space::camera::Held;
use crate::space::Space;
use convert::{Sighting, Tracked};
use glam::{EulerRot, Mat4, Quat, Vec3};
use report::{Drawn, Mode, Run};
use ring::{Picture, Ring};

pub mod convert;
pub mod picture;
pub mod report;
pub mod ring;

/// device pixels a CSS pixel at most, as today's reader draws
const PIXELS: f64 = 2.0;
const TARGET: &str = "poster";
/// the primitive's picture: a frame and a cross on the print, see-through between
const MARK: (u32, u32) = (297, 420);

/// The scene: the A3 poster as a target, one flat picture lying on it. No cast, no post, no logic.
pub fn scene() -> SceneDocument {
    let (width, height) = (MARK.0 as f32 * 1e-3, MARK.1 as f32 * 1e-3);
    SceneDocument::from_value(serde_json::json!({"format": 2, "id": "way-b", "item": [
        {"id": TARGET, "kind": "target", "width": width, "height": height, "image": ""},
        {"id": "mark", "kind": "image", "parent": TARGET, "ref": "image:way-b/mark.png", "turn": [-90, 0, 0], "scale": [height, height, height]}
    ]}))
    .expect("the measurement's scene")
}

/// the stage it plays on: a space, nothing else
pub const STAGE: &str = "[stage]\nname = \"way-b\"\n[[node]]\nid = \"space\"\nkind = \"space\"\n[[node]]\nid = \"screen\"\nkind = \"screen\"\n[[link]]\nfrom = \"space\"\nto = \"screen.in\"\n";

/// the primitive's picture, a pixel a millimetre
fn mark() -> image::RgbaImage {
    let (w, h) = MARK;
    image::RgbaImage::from_fn(w, h, |x, y| {
        let edge = x.min(w - 1 - x).min(y).min(h - 1 - y);
        let (cx, cy) = (x.abs_diff(w / 2), y.abs_diff(h / 2));
        if edge < 4 {
            image::Rgba([255, 255, 255, 255])
        } else if (cx < 2 && cy < 40) || (cy < 2 && cx < 40) || (x < 44 && y < 44) {
            // the filled corner says which way up the print is read
            image::Rgba([255, 230, 0, 255])
        } else {
            image::Rgba([255, 255, 255, 0])
        }
    })
}

/// the canvas for a page `css` pixels big
pub fn canvas_size(css: (f64, f64), ratio: f64) -> (u32, u32) {
    let ratio = if ratio.is_finite() { ratio.clamp(1.0, PIXELS) } else { 1.0 };
    let side = |v: f64| ((v * ratio).round() as u32).clamp(1, crate::quality::MAX_SIDE);
    (side(css.0), side(css.1))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Seen {
    At(Sighting),
    Lost,
}

pub struct Show {
    pub run: Run,
    doc: SceneDocument,
    tracking: Tracking,
    ring: Ring,
    /// what the tracker said of the target since the last pose that was drawn
    seen: Option<Seen>,
    /// metres per unit of the tracker's, from the last sighting
    metres: f32,
    camera: Option<Held>,
    changed: bool,
    /// the last frame the tracker answered: its texture and the time of its picture
    last: Option<(u32, f64)>,
}

impl Show {
    pub fn new(mode: Mode, minutes: f64) -> Show {
        Show { run: Run::new(mode, minutes), doc: scene(), tracking: Tracking::default(), ring: Ring::default(), seen: None, metres: 1.0, camera: None, changed: true, last: None }
    }

    /// The camera's picture now: the slot it goes into, none when it is here already. `count`: the browser's count of
    /// pictures; `time` the camera's clock, `taken` the page's (ms).
    pub fn picture(&mut self, time: f64, taken: Option<f64>, count: f64, now: f64) -> Option<usize> {
        self.run.camera(count, now);
        let slot = self.ring.offer(Picture { time, taken })?;
        self.run.mark("picture", now);
        Some(slot)
    }

    /// the camera's picture now, `size` pixels, on the tracker's own canvas
    pub fn drawn_elsewhere(&mut self, size: (u32, u32), count: f64, now: f64) {
        self.run.camera(count, now);
        self.run.fact("camera", serde_json::json!([size.0, size.1]));
        self.run.mark("picture", now);
    }

    /// another size of the camera's pictures (the phone turned): the ones here are gone
    pub fn forget_pictures(&mut self) {
        self.ring.clear();
    }

    /// the tracker's texture now holds the picture of `time`
    pub fn filled(&mut self, texture: u32, time: f64) {
        self.ring.filled(texture, time);
    }

    /// the tracker sees the target (`Sighting`'s numbers), or (none) lost it
    pub fn target(&mut self, numbers: Option<&[f64]>, now: f64) {
        self.seen = match numbers {
            None => Some(Seen::Lost),
            Some(n) => Sighting::read(n).map(Seen::At).or(self.seen),
        };
        if matches!(self.seen, Some(Seen::At(_))) {
            self.run.mark("found", now);
        }
        if self.run.mode == Mode::Tracking {
            self.take_seen();
        }
    }

    /// The tracker's camera (`Tracked`'s numbers), computed from the picture in `texture`. The same frame again changes
    /// nothing; a frame whose picture is gone is dropped whole, the target's news kept for the next.
    pub fn pose(&mut self, texture: u32, numbers: &[f64], now: f64) {
        let (Some(camera), Some(time)) = (Tracked::read(numbers), self.ring.time(texture)) else { return };
        if self.last.replace((texture, time)) == Some((texture, time)) {
            return;
        }
        if self.run.mode == Mode::Tracking {
            return self.run.pose(None);
        }
        let Some(found) = self.ring.find(texture) else {
            return self.run.pose(None);
        };
        self.ring.show(found.slot);
        self.take_seen();
        self.camera = Some(camera.held(self.metres));
        self.changed = true;
        let Some((_, picture)) = self.ring.shown() else { return };
        self.run.pose(Some(Drawn { skew: found.skew, behind: found.behind, age: picture.taken.map(|t| now - t) }));
        if self.tracking.seen(TARGET) {
            self.run.mark("drawn on the target", now);
        }
    }

    fn take_seen(&mut self) {
        let input = match self.seen.take() {
            None => return,
            Some(Seen::Lost) => TargetInput::Lost { target: TARGET.into() },
            Some(Seen::At(s)) => {
                self.metres = s.metres(MARK.0 as f32 * 1e-3);
                TargetInput::Found { target: TARGET.into(), pose: Some(s.pose(self.metres)) }
            }
        };
        self.tracking.apply(&self.doc, input);
    }

    /// The deck alone: the newest picture, and a poster swinging in front of the camera, said in the tracker's numbers.
    pub fn stand_in(&mut self, now: f64, aspect: f32) {
        let Some(newest) = self.ring.newest() else { return };
        let (sighting, camera) = stand_in(now, aspect);
        self.filled(0, newest.time);
        self.target(Some(&sighting), now);
        self.pose(0, &camera, now);
    }

    /// The frame's state into the space; the slot of the picture to draw. Before the first pose it is the newest one.
    pub fn apply(&mut self, space: &mut Space) -> Option<usize> {
        if std::mem::take(&mut self.changed) {
            space.camera.held = Some(self.camera.unwrap_or(Held { pose: Mat4::IDENTITY, proj: Mat4::perspective_rh(1.0, 1.0, 0.01, 100.0) }));
            space.set_parts_found(&self.doc.parts, &self.tracking);
            for (slot, _) in space.portraits.requests() {
                space.portraits.deliver(slot, Ok(mark()));
            }
        }
        match self.camera {
            Some(_) => self.ring.shown().map(|(slot, _)| slot),
            None => self.ring.newest_slot(),
        }
    }

    pub fn line(&self) -> String {
        format!("{}, {}", self.run.line(), if self.tracking.seen(TARGET) { "poster found" } else { "poster not in view" })
    }

    /// one animation frame is over
    pub fn frame(&mut self, now: f64) {
        let found = self.tracking.seen(TARGET);
        self.run.frame(now, found);
    }
}

/// a poster half a metre and more away, turning slowly: the tracker's numbers for `Sighting` and `Tracked`
fn stand_in(now: f64, aspect: f32) -> ([f64; Sighting::NUMBERS], [f64; Tracked::NUMBERS]) {
    let t = (now * 1e-3 % 3600.0) as f32;
    let p = Vec3::new(0.15 * (t * 0.7).sin(), 0.1 * (t * 0.9).sin(), -2.6);
    let q = Quat::from_euler(EulerRot::YXZ, 0.4 * (t * 0.5).sin(), 0.2 * (t * 0.8).sin(), 0.2 * (t * 0.3).sin());
    let lens = Mat4::perspective_rh_gl(1.1, aspect.max(1e-3), 0.01, 1000.0);
    let mut sighting = [1.0; Sighting::NUMBERS];
    let mut camera = [0.0; Tracked::NUMBERS];
    let put = |to: &mut [f64], from: &[f32]| to.iter_mut().zip(from).for_each(|(t, f)| *t = f64::from(*f));
    put(&mut sighting, &[p.x, p.y, p.z, q.x, q.y, q.z, q.w]);
    camera[6] = 1.0;
    put(&mut camera[7..], &lens.to_cols_array());
    (sighting, camera)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{Graph, Kind};
    use crate::scene::Scene;
    use crate::space::being::Look;
    use crate::space::portrait::Portraits;

    fn space() -> Space {
        let graph = Graph::build(&Scene::parse(STAGE).unwrap()).unwrap();
        let mut s = Space::new(&graph, graph.first(Kind::Space).unwrap(), &Look::default(), std::path::Path::new(""), Portraits::manual());
        s.fit_screen(720.0, 1560.0);
        s
    }

    #[test]
    fn the_scene_is_one_target_and_one_primitive() {
        let doc = scene();
        let mut problems = Vec::new();
        crate::scene_parts::check(&doc.parts, false, &mut problems);
        assert_eq!((doc.parts.len(), problems), (2, Vec::new()));
    }

    #[test]
    fn the_stage_shows_nothing_of_its_own_and_the_mark_once_found() {
        let (mut show, mut space) = (Show::new(Mode::Deck, 5.0), space());
        assert_eq!(show.apply(&mut space), None);
        assert_eq!(space.beings().count(), 0, "no being on a tracked stage");
        space.portraits.poll();
        let planes = |space: &Space| {
            let mut out = Vec::new();
            space.part_planes(&mut out);
            out.into_iter().filter(|p| p.picture.is_some()).collect::<Vec<_>>()
        };
        assert!(planes(&space).is_empty(), "not found yet");
        let slot = show.picture(0.0, Some(0.0), 1.0, 10.0).unwrap();
        show.stand_in(10.0, 0.46);
        assert_eq!(show.apply(&mut space), Some(slot));
        let mark = planes(&space)[0];
        assert!((mark.across.length() * 2.0 - 0.297).abs() < 1e-3 && (mark.up.length() * 2.0 - 0.42).abs() < 1e-3, "as big as the print: {mark:?}");
        let top = space.to_pixel(mark.middle + mark.up).unwrap();
        let bottom = space.to_pixel(mark.middle - mark.up).unwrap();
        assert!(top.1 < bottom.1 && (0.0..1560.0).contains(&top.1), "upright and in view: {top:?} {bottom:?}");
    }

    #[test]
    fn a_pose_waits_for_no_picture_and_the_news_of_a_dropped_one_stays() {
        let (mut show, mut space) = (Show::new(Mode::Combined, 5.0), space());
        let (sighting, camera) = stand_in(0.0, 0.46);
        let first = show.picture(0.0, None, 1.0, 0.0).unwrap();
        show.filled(1, 0.0);
        show.filled(2, 33.0);
        show.target(Some(&sighting), 40.0);
        show.pose(2, &camera, 40.0);
        assert!(!show.tracking.seen(TARGET), "the picture of 33 ms never came: nothing of that frame is drawn");
        show.pose(1, &camera, 50.0);
        assert!(show.tracking.seen(TARGET));
        assert_eq!(show.apply(&mut space), Some(first));
        show.picture(66.0, None, 2.0, 60.0);
        show.filled(1, 66.0);
        show.target(None, 70.0);
        show.pose(1, &camera, 70.0);
        assert!(!show.tracking.seen(TARGET), "lost");
    }

    #[test]
    fn the_canvas_keeps_the_pages_shape() {
        assert_eq!(canvas_size((360.0, 780.0), 3.0), (720, 1560));
        assert_eq!(canvas_size((390.0, 844.0), 2.0), (780, 1688));
        assert_eq!(canvas_size((0.0, 10.0), f64::NAN), (1, 10));
    }
}
