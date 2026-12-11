//! Build's DOP panel steers and records with a phone (LIVE-CAMERAS.md §7): while a scene's camera has the source Handheld,
//! the phone holding the selected camera steers the stage's view, and goes along when another is selected; Record in the
//! panel, or the phone's own Record (`hand.record` from the camera's holder), keeps its poses and Stop turns them into a move
//! of the scene's draft. The follow, the recording, its keys and the move are the core's (deck-space space/dop take.rs,
//! scene_dop.rs `add_take`); here the phones' words are handed in and the stage looks through the view while it runs.
use crate::autosave::fingerprint;
use crate::scene::SceneView;
use deck_space::live_cameras::{camera_id, camera_of, offered, Held};
use deck_space::scene_camera::{Phones, ShotDef, Source};
use deck_space::space::dop::take::Recorder;
use deck_space::space::dop::View;
use deck_space::space::Space;
use protocol::{HandPose, Message};
use std::time::Instant;

/// what the panel shows of a take being recorded: the camera, how long so far (s), the poses kept
#[derive(Debug, Clone, PartialEq)]
pub struct Rec {
    pub camera: String,
    pub secs: f32,
    pub poses: usize,
}

/// The phone that steers follows the DOP panel's selection.
#[derive(Debug, Default)]
pub(crate) struct Steer {
    /// the live camera selected when last looked
    selected: Option<String>,
    /// the selection left the camera a phone steered; none again once a phone steers the one selected now
    moving: Option<Moving>,
}

#[derive(Debug)]
struct Moving {
    phone: String,
    /// the camera the relay was last asked to move it to
    asked: Option<String>,
    /// the camera it was last said not to get
    said: Option<String>,
}

/// the editor's parts a take works on
pub(crate) struct Parts<'a> {
    pub take: &'a mut Option<Recorder>,
    pub steer: &'a mut Steer,
    pub show: &'a mut crate::show::Host,
    pub scene: &'a mut Option<SceneView>,
    pub space: &'a mut Space,
    pub cursor: (f32, f32),
    /// the editor's clock (s)
    pub now: f64,
}

/// Steering and recording with a phone, on the parts of whoever has them: the editor, or a test without a window and sound.
pub(crate) trait Taking {
    fn parts(&mut self) -> Parts<'_>;
    fn note(&mut self, text: String);
    fn refuse(&mut self, text: String, x: f32, y: f32);
    /// the scene's camera changed: the stage takes it, `said` is noted
    fn dop_done(&mut self, done: Result<(), String>, said: String, x: f32, y: f32);

    /// the live camera the DOP panel has selected: the picked shot's, else the scene's primary camera
    fn take_camera(&mut self) -> Option<String> {
        let view = self.parts().scene.as_ref()?;
        let shot = view.dop.shot.and_then(|i| view.edit.camera().shots.get(i).map(|s| s.id.clone()));
        Some(camera_id(&view.edit.key(), shot.as_deref()))
    }

    /// Record in the DOP panel: the selected camera's phone is recorded; pressed while recording, the take is kept
    fn take_toggle(&mut self, x: f32, y: f32) {
        self.take_selected();
        if let Some(rec) = self.parts().take {
            return if rec.keeping() { self.take_keep(x, y) } else { self.take_record() };
        }
        let Some(camera) = self.take_camera() else { return };
        if self.parts().show.holder_of(&camera).is_none() {
            return self.refuse(format!("no phone holds {camera} – its QR: Perform › Session"), x, y);
        }
        self.take_begin(camera);
    }

    /// Record while the phone only steers: its next poses are kept
    fn take_record(&mut self) {
        let Some(rec) = self.parts().take else { return };
        rec.keep(true);
        let camera = rec.camera().to_string();
        self.note(format!("recording {camera}: the phone's moves become a take"));
    }

    /// the open scene's camera takes its view from a phone
    fn steered_by_phone(&mut self) -> bool {
        self.parts().scene.as_ref().is_some_and(|v| v.edit.camera().source == Source::Handheld)
    }

    /// Another camera selected while a phone steers: the phone goes there, by the conductor's force, unless another phone
    /// holds it (that one steers it then). A take being kept goes on, its phone goes after Stop.
    fn take_selected(&mut self) {
        let (now, steered, holder) = (self.take_camera(), self.steered_by_phone(), self.take_holder());
        let p = self.parts();
        let was = std::mem::replace(&mut p.steer.selected, now.clone());
        if was != now && p.take.as_ref().is_some_and(|r| Some(r.camera()) == was.as_deref()) {
            p.steer.moving = holder.map(|phone| Moving { phone, asked: None, said: None });
        }
        if p.take.as_ref().is_some_and(|r| !r.keeping() && Some(r.camera()) != now.as_deref()) {
            *p.take = None;
        }
        let Some(m) = p.steer.moving.as_mut() else { return };
        let held = p.show.held_by(&m.phone);
        let (Some(to), Some(from)) = (now.filter(|_| steered), held) else { return p.steer.moving = None };
        if camera_of(&from).0 != camera_of(&to).0 {
            return p.steer.moving = None;
        }
        // held by the phone itself: only a move still on its way has to be taken back
        let stays = p.show.holder_of(&to).is_some_and(|h| h != m.phone || m.asked.is_none());
        if p.take.is_some() || stays || m.asked.as_ref() == Some(&to) {
            return;
        }
        if p.show.phone_may_go(&from, &to) {
            p.show.move_phone(&m.phone, &to);
            m.asked = Some(to);
        } else if m.said.as_ref() != Some(&to) {
            m.said = Some(to.clone());
            let (x, y) = p.cursor;
            self.refuse(format!("{to} is not open to the phone on {from}"), x, y);
        }
    }

    /// Add shot: a shot from the view, selected. While a phone steers, it is open to phones as the camera that phone holds,
    /// so the phone goes along; the session hears of it here, before the phone is moved.
    fn take_add_shot(&mut self, now: View, x: f32, y: f32) {
        let phones = self.steering_phones();
        let p = self.parts();
        let Some(view) = p.scene else { return };
        match view.edit.add_shot(ShotDef { phones, ..now.shot("") }) {
            Ok(i) => {
                view.dop.shot = Some(i);
                p.show.offer_cameras(view.edit.key(), offered(&view.edit.key(), &view.edit.camera()));
                self.dop_done(Ok(()), "a shot from the view".into(), x, y);
            }
            Err(e) => self.refuse(e, x, y),
        }
    }

    /// who may take the camera held by the phone that steers, or is on its way to the selection; none: no phone steers
    fn steering_phones(&mut self) -> Option<Phones> {
        if !self.steered_by_phone() {
            return None;
        }
        let holder = self.take_holder();
        let p = self.parts();
        let phone = holder.or_else(|| p.steer.moving.as_ref().map(|m| m.phone.clone()))?;
        let held = p.show.held_by(&phone)?;
        let edit = &p.scene.as_ref()?.edit;
        let (scene, shot) = camera_of(&held);
        let cam = edit.camera();
        match shot {
            _ if scene != edit.key() => None,
            Some(id) => cam.shot(id)?.phones.clone(),
            None => cam.phones,
        }
    }

    /// `camera`'s own view: its shot's, else where the scene opens, else the stage's
    fn take_view(&mut self, camera: &str) -> View {
        let p = self.parts();
        let dop = &p.space.dop;
        let own = match camera_of(camera).1 {
            Some(shot) => dop.view(shot),
            None => dop.camera.opening().map(View::of_shot),
        };
        own.unwrap_or_else(|| View::of(&p.space.camera))
    }

    /// The stage's view now: a steered camera begins from where it stands, so nothing jumps. One the selection moved the
    /// steering to begins on its own view, the stage may still be on its way there.
    fn take_follow(&mut self, camera: String) {
        let moved = self.parts().steer.moving.take().is_some();
        let anchor = if moved { self.take_view(&camera) } else { View::of(&self.parts().space.camera) };
        *self.parts().take = Some(Recorder::live(&camera, anchor, 1.0));
    }

    /// the take of `camera`'s phone begins on that camera's view
    fn take_begin(&mut self, camera: String) {
        let anchor = self.take_view(&camera);
        let p = self.parts();
        if p.steer.selected.as_ref() == Some(&camera) {
            p.steer.moving = None;
        }
        *p.take = Some(Recorder::new(&camera, anchor));
        self.note(format!("recording {camera}: the phone's moves become a take"));
    }

    /// Stop: the take kept as a move of the scene (in beats while the tempo clock runs), or why not
    fn take_keep(&mut self, x: f32, y: f32) {
        let p = self.parts();
        let Some(rec) = p.take.take() else { return };
        let bpm = p.space.dop.clock.filter(|c| c.running).map(|c| c.bpm);
        if let Some(view) = p.scene {
            view.dop.rec = None;
        }
        // only ever into the scene it was recorded in (`take_leave` keeps it before that scene goes)
        let place = camera_of(rec.camera()).0;
        let Some(view) = p.scene.as_mut().filter(|v| v.edit.key() == place) else { return self.refuse(format!("the take was dropped: its scene {place} is not open"), x, y) };
        let Some((take, end)) = rec.take(bpm) else { return self.refuse("the take is too short to be a move: no poses came".into(), x, y) };
        let keys = take.keys.len();
        match view.edit.add_take(take, end.shot("")) {
            Ok(i) => {
                view.dop.kept = Some(i);
                let id = view.edit.camera().moves[i].id.clone();
                let place = view.edit.key();
                self.dop_done(Ok(()), format!("kept as {place} > move:{id} – {} s, {keys} keys", crate::number(rec.secs())), x, y);
            }
            Err(e) => self.refuse(e, x, y),
        }
    }

    /// The open scene is about to go (another tab, its tab closed, quitting): its take is kept in it first, a steer ends.
    fn take_leave(&mut self) {
        let p = self.parts();
        let (x, y) = p.cursor;
        match p.take.as_ref().map(Recorder::keeping) {
            Some(true) => self.take_keep(x, y),
            Some(false) => return *p.take = None,
            None => return,
        }
        // an edit like any other, also while a member is open as its rig: it goes up with the scene
        if let Some(view) = self.parts().scene {
            view.auto.look(fingerprint(&view.edit.doc), Instant::now());
        }
    }

    /// Discard: the take is dropped
    fn take_discard(&mut self) {
        let p = self.parts();
        if p.take.take().is_some() {
            if let Some(view) = p.scene {
                view.dop.rec = None;
            }
            self.note("the take was dropped".into());
        }
    }

    /// a pose of the phone that steers or records
    fn take_pose(&mut self, pose: &HandPose) {
        let p = self.parts();
        if let Some(rec) = p.take {
            rec.at(p.now);
            rec.pose(pose.t, &pose.p, &pose.q);
        }
    }

    /// No phone holds the camera any more: what it did while recording is kept (a session that ended leaves it to Stop), a
    /// view it only steered goes.
    fn take_let_go(&mut self) {
        if self.take_holder().is_some() {
            return;
        }
        let p = self.parts();
        let (x, y) = p.cursor;
        match p.take.as_ref().map(Recorder::keeping) {
            Some(true) if p.show.relay().is_some() => self.take_keep(x, y),
            Some(false) => *p.take = None,
            _ => {}
        }
    }

    /// Each frame: the phones' pose, Record and Recenter heard to the take; the stage looks through it while it runs.
    fn take_frame(&mut self) {
        let p = self.parts();
        let hands = std::mem::take(&mut p.show.hands);
        let (x, y) = p.cursor;
        // a camera that is no longer the phone's to steer lets its follow go; a take being kept goes on
        if self.parts().take.as_ref().is_some_and(|r| !r.keeping()) && !self.steered_by_phone() {
            *self.parts().take = None;
        }
        self.take_selected();
        for e in hands {
            let p = self.parts();
            let scene = p.scene.as_ref().map(|v| v.edit.key());
            let held = p.show.held_by(&e.from).filter(|c| Some(camera_of(c).0) == scene.as_deref());
            match &e.message {
                // another phone took the camera: it goes on from here, the one before is heard no more
                Message::Cameras(c) => {
                    let before = self.take_holder();
                    let p = self.parts();
                    let changed = p.show.heard_cameras(&c.cameras);
                    if let Some(rec) = p.take {
                        let next = changed.iter().find_map(|h| match h {
                            Held::Holder { camera, holder: Some(next) } if camera == rec.camera() => Some(next),
                            _ => None,
                        });
                        if let Some(next) = next {
                            rec.handover();
                            if let Some(m) = p.steer.moving.as_mut().filter(|m| Some(&m.phone) == before.as_ref()) {
                                m.phone.clone_from(next);
                            }
                        }
                    }
                    self.take_let_go();
                }
                // the phone's own Record: a camera of the open scene it holds; its Stop keeps the take
                Message::HandRecord(r) if r.on => match (p.take.as_ref().map(Recorder::keeping), held) {
                    (None, Some(camera)) => self.take_begin(camera),
                    (Some(false), Some(_)) if self.take_holder() == Some(e.from.clone()) => self.take_record(),
                    _ => {}
                },
                Message::HandRecord(r) if !r.on && self.take_holder() == Some(e.from.clone()) => self.take_keep(x, y),
                // a phone holding the selected camera of a Handheld scene camera steers the view before any Record
                Message::HandPose(pose) if self.parts().take.is_none() && self.steered_by_phone() => {
                    if let Some(camera) = held.filter(|c| self.take_camera().as_ref() == Some(c)) {
                        self.take_follow(camera);
                        self.take_pose(pose);
                    }
                }
                Message::HandPose(pose) if self.take_holder() == Some(e.from.clone()) => self.take_pose(pose),
                Message::HandRecenter(_) if self.take_holder() == Some(e.from.clone()) => {
                    if let Some(rec) = self.parts().take {
                        rec.recenter();
                    }
                }
                _ => {}
            }
        }
        // also without a list: the session ended
        self.take_let_go();
        let p = self.parts();
        let Some(rec) = p.take else { return };
        let shown = rec.keeping().then(|| Rec { camera: rec.camera().to_string(), secs: rec.secs(), poses: rec.poses() });
        if let Some(v) = rec.view() {
            v.apply(&mut p.space.camera);
        }
        if let Some(view) = p.scene {
            view.dop.rec = shown;
        }
    }

    /// the client holding the camera being recorded
    fn take_holder(&mut self) -> Option<String> {
        let p = self.parts();
        p.take.as_ref().and_then(|r| p.show.holder_of(r.camera()))
    }
}

#[cfg(test)]
mod relay;

impl Taking for crate::App {
    fn parts(&mut self) -> Parts<'_> {
        Parts { take: &mut self.take, steer: &mut self.steer, show: &mut self.show, scene: &mut self.scene, space: &mut self.stage.space, cursor: self.cursor, now: self.started.elapsed().as_secs_f64() }
    }

    fn note(&mut self, text: String) {
        crate::App::note(self, text);
    }

    fn refuse(&mut self, text: String, x: f32, y: f32) {
        crate::App::refuse(self, text, x, y);
    }

    fn dop_done(&mut self, done: Result<(), String>, said: String, x: f32, y: f32) {
        crate::App::dop_done(self, done, said, x, y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::build::SceneOpen;
    use crate::show::Host;
    use deck_space::graph::{Graph, Kind};
    use deck_space::scene_camera::{Length, Lens};
    use deck_space::scene_document::SceneDocument;
    use deck_space::space::portrait::Portraits;
    use glam::Vec3;
    use protocol::{Cameras, Envelope, HandRecord, LiveCamera};
    use std::sync::mpsc::{Receiver, Sender};

    const WIDE: &str = "scene:duet > shot:shot1";
    const CLOSE: &str = "scene:duet > shot:shot2";

    /// the editor's parts without its window and sound: the real show host on a loopback link, the scene, its space
    struct Desk {
        take: Option<Recorder>,
        steer: Steer,
        show: Host,
        scene: Option<SceneView>,
        space: Space,
        sent: Receiver<Envelope>,
        relay: Sender<Envelope>,
        now: f64,
        noted: Vec<String>,
        refused: Vec<String>,
    }

    impl Taking for Desk {
        fn parts(&mut self) -> Parts<'_> {
            Parts { take: &mut self.take, steer: &mut self.steer, show: &mut self.show, scene: &mut self.scene, space: &mut self.space, cursor: (0.0, 0.0), now: self.now }
        }

        fn note(&mut self, text: String) {
            self.noted.push(text);
        }

        fn refuse(&mut self, text: String, _: f32, _: f32) {
            self.refused.push(text);
        }

        fn dop_done(&mut self, done: Result<(), String>, said: String, _: f32, _: f32) {
            let view = self.scene.as_mut().expect("a scene");
            done.and_then(|()| view.refresh()).expect("the changed scene plays");
            self.space.dop.edited(view.edit.camera());
            self.noted.push(said);
        }
    }

    fn open(id: &str) -> SceneView {
        let mut doc = SceneDocument::new(id, id, vec!["catpope".into()]);
        doc.recast(&["character:catpope".into()]);
        SceneView::open(SceneOpen { doc, base: Some(1), kept: None, note: None, save: None }, None).expect("it plays").0
    }

    impl Desk {
        /// scene:duet open with its shots shot1 (eye at x 0) and shot2 (x 10) open to phones, shot1 selected, maya on shot1,
        /// ben on shot2
        fn new(source: Source) -> Desk {
            let mut view = open("duet");
            for x in [0.0, 10.0] {
                let from = View::from_eye(Vec3::new(x, 1.6, 4.0), Vec3::new(x, 1.6, 0.0), Lens::focal(50.0));
                let i = view.edit.add_shot(from.shot("")).unwrap();
                view.edit.set_phones(Some(i), true).unwrap();
            }
            view.edit.set_source(source).unwrap();
            view.dop.shot = Some(0);
            let scene = view.scene().expect("it plays");
            let g = Graph::build(&scene).unwrap();
            let mut space = Space::new(&g, g.first(Kind::Space).unwrap(), &scene.being, std::path::Path::new("/nowhere"), Portraits::manual());
            space.dop.edited(view.edit.camera());
            // as each frame's autosave does
            view.auto.look(fingerprint(&view.edit.doc), Instant::now());
            let mut show = Host::new(None, None, None, "http://127.0.0.1:9/api".into());
            let (sent, relay) = show.join_loopback();
            let mut desk = Desk { take: None, steer: Steer::default(), show, scene: Some(view), space, sent, relay, now: 0.0, noted: Vec::new(), refused: Vec::new() };
            desk.hold(&[(WIDE, Some("maya")), (CLOSE, Some("ben"))]);
            desk.frame();
            desk
        }

        /// the relay's list of the cameras and who holds each
        fn hold(&mut self, cameras: &[(&str, Option<&str>)]) {
            let camera = |(id, who): &(&str, Option<&str>)| LiveCamera { id: id.to_string(), label: None, r#for: None, release_ms: None, holder: who.map(String::from), nick: None, away: None };
            self.say("relay", Message::Cameras(Cameras { cameras: cameras.iter().map(camera).collect() }));
        }

        fn say(&mut self, from: &str, message: Message) {
            self.relay.send(Envelope::new(from, message)).unwrap();
        }

        /// a frame of the editor, 50 ms: the relay's envelopes to the show, then the take
        fn frame(&mut self) {
            self.now += 0.05;
            self.show.frame();
            self.take_frame();
            if let Some(v) = &self.scene {
                self.show.offer_cameras(v.edit.key(), offered(&v.edit.key(), &v.edit.camera()));
            }
        }

        /// a shot picked in the panel: selected, the stage on its way to it
        fn select(&mut self, i: usize) {
            let view = self.view();
            view.dop.shot = Some(i);
            let id = view.edit.camera().shots[i].id.clone();
            self.space.look_through_shot(&id);
        }

        /// the phones the relay was told to move since last asked, each with its new camera
        fn moved(&self) -> Vec<(String, String)> {
            let force = |e: Envelope| if let Message::CameraForce(f) = e.message { Some((f.client, f.camera)) } else { None };
            self.sent.try_iter().filter_map(force).collect()
        }

        /// a pose of `from`'s phone, `x` m to its right, at second `s` of its clock
        fn pose(&mut self, from: &str, s: f64, x: f64) {
            self.say(from, Message::HandPose(HandPose { t: s * 1000.0, p: vec![x, 0.0, 0.0], q: vec![0.0, 0.0, 0.0, 1.0] }));
        }

        fn record(&mut self, from: &str, on: bool) {
            self.say(from, Message::HandRecord(HandRecord { on }));
            self.frame();
        }

        /// `from`'s phone walks 1 m to its right, from second `s` of its clock to `s` + 1, 21 poses
        fn walk(&mut self, from: &str, s: f64) {
            for i in 0..=20 {
                let u = f64::from(i) / 20.0;
                self.pose(from, s + u, s + u);
                self.frame();
            }
        }

        fn eye(&self) -> Vec3 {
            View::of(&self.space.camera).eye()
        }

        /// the camera the phone steers or records, and whether its poses are kept
        fn now(&self) -> Option<(&str, bool)> {
            self.take.as_ref().map(|r| (r.camera(), r.keeping()))
        }

        fn view(&mut self) -> &mut SceneView {
            self.scene.as_mut().unwrap()
        }

        /// what the panel's REC line shows: the camera and the poses kept
        fn rec(&self) -> Option<(String, usize)> {
            self.scene.as_ref().unwrap().dop.rec.as_ref().map(|r| (r.camera.clone(), r.poses))
        }

        /// the scene's moves: their ids and the eyes' x they start and end on
        fn moves(&self) -> Vec<(String, f32, f32)> {
            let ends = |k: &[deck_space::scene_camera::TakeKey]| (k[0].at[0], k[k.len() - 1].at[0]);
            self.scene.as_ref().unwrap().edit.camera().moves.iter().map(|m| (m.id.clone(), ends(&m.spec.take.as_ref().unwrap().keys))).map(|(id, (a, b))| (id, a, b)).collect()
        }
    }

    /// what a scene's draft holds, and whether it has something to send
    fn draft(v: &SceneView) -> (usize, bool, bool) {
        (v.edit.camera().moves.len(), v.edit.changed(), v.auto.pending())
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.15
    }

    #[test]
    fn only_the_selected_cameras_holder_steers_and_only_a_handheld_camera() {
        let mut d = Desk::new(Source::Scene);
        let stood = d.eye();
        d.walk("maya", 0.0);
        assert_eq!((d.now(), d.eye()), (None, stood), "the scene's own camera is no phone's");

        let mut d = Desk::new(Source::Handheld);
        let stood = d.eye();
        d.walk("ben", 0.0);
        d.walk("eve", 0.0);
        assert_eq!((d.now(), d.eye()), (None, stood), "ben holds the other shot, eve none");
        d.say("maya", Message::HandPose(HandPose { t: 0.0, p: vec![7.0, 1.0, 7.0], q: vec![0.0, 0.0, 0.0, 1.0] }));
        d.frame();
        assert_eq!(d.now(), Some((WIDE, false)));
        assert!(d.eye().distance(stood) < 1e-3, "the first pose moves nothing: {:?} from {stood:?}", d.eye());
        d.walk("maya", 1.0);
        let steered = d.eye();
        assert!(steered.distance(stood) > 0.5, "the stage follows the phone: {steered:?}");
        d.walk("ben", 2.0);
        d.walk("eve", 2.0);
        assert_eq!((d.now(), d.eye()), (Some((WIDE, false)), steered), "nobody else's pose moves it");
        assert_eq!((d.rec(), d.moves().len()), (None, 0), "steering records nothing");
    }

    #[test]
    fn a_steer_ends_when_the_phone_lets_go_or_the_source_changes() {
        let mut d = Desk::new(Source::Handheld);
        d.walk("maya", 0.0);
        let steered = d.eye();
        d.hold(&[(WIDE, None), (CLOSE, Some("ben"))]);
        d.frame();
        assert_eq!((d.now(), d.eye()), (None, steered), "the stage stays where the phone left it");

        d.hold(&[(WIDE, Some("maya"))]);
        d.walk("maya", 2.0);
        assert_eq!(d.now(), Some((WIDE, false)));
        d.view().edit.set_source(Source::Scene).unwrap();
        d.walk("maya", 4.0);
        assert_eq!(d.now(), None);
        assert_eq!((d.moves().len(), d.refused.len()), (0, 0));
    }

    #[test]
    fn a_steer_ends_with_the_session_and_a_take_waits_for_stop() {
        let mut d = Desk::new(Source::Handheld);
        d.walk("maya", 0.0);
        d.show.end_live();
        d.frame();
        assert_eq!(d.now(), None, "the stage is free again");

        let mut d = Desk::new(Source::Handheld);
        d.record("maya", true);
        d.walk("maya", 0.0);
        d.show.end_live();
        d.frame();
        assert_eq!((d.now(), d.rec()), (Some((WIDE, true)), Some((WIDE.into(), 21))));
        d.take_toggle(0.0, 0.0);
        assert_eq!((d.now(), d.moves().len()), (None, 1));
    }

    #[test]
    fn record_in_the_panel_keeps_a_steering_phones_next_poses_and_stop_makes_the_move() {
        let mut d = Desk::new(Source::Handheld);
        let stood = d.eye().x;
        d.walk("maya", 0.0);
        let from = d.eye().x;
        d.take_toggle(0.0, 0.0);
        assert_eq!(d.now(), Some((WIDE, true)));
        d.walk("maya", 1.1);
        let to = d.eye().x;
        assert_eq!(d.rec(), Some((WIDE.into(), 21)), "the poses before Record are not in it");
        d.take_toggle(0.0, 0.0);
        assert_eq!((d.now(), d.rec()), (None, None));
        assert_eq!(d.view().dop.kept, Some(0));
        let (id, a, b) = d.moves().remove(0);
        assert_eq!(id, "take1");
        assert!(near(a, from) && near(b, to) && (a - stood).abs() > 0.5 && (b - a).abs() > 0.5, "from where Record was pressed to where Stop was: {a} to {b}, the stage {stood}, {from}, {to}");
        let cam = d.view().edit.camera();
        assert_eq!((cam.moves[0].to.as_str(), cam.moves[0].spec.length), ("take1_end", Length::Seconds(1.0)));
        assert!(cam.shot("take1_end").is_some() && d.space.dop.camera.shot("take1_end").is_some());
        assert!(d.noted.last().unwrap().starts_with("kept as scene:duet > move:take1 – 1"), "{:?}", d.noted);
        d.walk("maya", 3.0);
        assert_eq!((d.now(), d.moves().len()), (Some((WIDE, false)), 1), "the phone steers on");
    }

    #[test]
    fn record_in_the_panel_begins_on_the_selected_shot_or_says_why_not() {
        let mut d = Desk::new(Source::Scene);
        d.hold(&[(WIDE, None), (CLOSE, Some("ben"))]);
        d.frame();
        d.take_toggle(0.0, 0.0);
        assert_eq!((d.now(), d.refused.len()), (None, 1));
        assert!(d.refused[0].starts_with(&format!("no phone holds {WIDE}")), "{:?}", d.refused);

        d.view().dop.shot = Some(1);
        d.take_toggle(0.0, 0.0);
        assert_eq!(d.now(), Some((CLOSE, true)));
        d.take_toggle(0.0, 0.0);
        assert_eq!((d.now(), d.moves().len()), (None, 0));
        assert!(d.refused[1].contains("too short"), "{:?}", d.refused);

        d.take_toggle(0.0, 0.0);
        d.walk("ben", 0.0);
        assert!(near(d.eye().x, 11.0), "the stage looks through shot2 as ben moves it: {:?}", d.eye());
        d.take_discard();
        assert_eq!((d.now(), d.rec(), d.moves().len()), (None, None, 0));

        d.space.dop.clock = Some(deck_space::space::dop::Clock { secs: 0.0, beat: 0.0, bpm: 120.0, per_bar: 4, running: true });
        d.take_toggle(0.0, 0.0);
        d.walk("ben", 2.0);
        d.take_toggle(0.0, 0.0);
        let (_, a, b) = d.moves().remove(0);
        assert!(near(a, 10.0) && near(b, 11.0), "from shot2, the phone's metre: {a} to {b}");
        assert_eq!(d.view().edit.camera().moves[0].spec.length, Length::Beats(2.0), "a second on the running clock");
    }

    #[test]
    fn a_phones_own_record_is_its_holders_alone() {
        // a phone records the camera it holds, selected or not, whatever the source
        let mut d = Desk::new(Source::Scene);
        d.record("eve", true);
        assert_eq!(d.now(), None, "eve holds no camera");
        d.hold(&[(WIDE, Some("maya")), (CLOSE, Some("ben")), ("scene:solo", Some("eve"))]);
        d.record("eve", true);
        assert_eq!(d.now(), None, "eve's camera is in a scene that is not open");
        d.record("ben", true);
        assert_eq!(d.now(), Some((CLOSE, true)));
        d.walk("ben", 0.0);
        d.record("maya", true);
        d.walk("maya", 5.0);
        d.say("maya", Message::HandRecenter(protocol::Empty {}));
        d.record("maya", false);
        assert_eq!((d.now(), d.rec()), (Some((CLOSE, true)), Some((CLOSE.into(), 21))), "maya neither joins nor ends ben's take");
        d.record("ben", false);
        let (_, a, b) = d.moves().remove(0);
        assert!(near(a, 10.0) && near(b, 11.0) && d.now().is_none(), "{a} to {b}");

        // while a phone steers, its Record keeps from there; the other phone's does nothing
        let mut d = Desk::new(Source::Handheld);
        d.walk("maya", 0.0);
        d.record("ben", true);
        assert_eq!(d.now(), Some((WIDE, false)));
        d.record("maya", true);
        assert_eq!(d.now(), Some((WIDE, true)));
        d.walk("maya", 1.1);
        assert_eq!(d.rec(), Some((WIDE.into(), 21)));
        d.record("maya", false);
        assert_eq!((d.now(), d.moves().len()), (None, 1));
    }

    #[test]
    fn a_take_outlives_the_source_and_the_selection_and_is_kept_when_the_phone_lets_go() {
        let mut d = Desk::new(Source::Handheld);
        d.record("maya", true);
        d.walk("maya", 0.0);
        d.view().edit.set_source(Source::Scene).unwrap();
        d.view().dop.shot = Some(1);
        d.walk("ben", 1.1);
        d.walk("maya", 1.1);
        assert_eq!(d.rec(), Some((WIDE.into(), 42)), "still maya's poses of shot1, none of ben's");
        d.hold(&[(WIDE, None), (CLOSE, Some("ben"))]);
        d.frame();
        assert_eq!((d.now(), d.rec(), d.refused.len()), (None, None, 0));
        let (_, a, b) = d.moves().remove(0);
        assert!(near(a, 0.0) && near(b, 2.1), "{a} to {b}");
    }

    /// maya's take of shot1 is taken over by eve, whose clock and place are her own: hers goes on from there, whatever of
    /// maya's comes late goes nowhere
    #[test]
    fn a_phone_that_takes_over_continues_the_take() {
        for eve in [0.0, 101.0, 9000.0] {
            let mut d = Desk::new(Source::Handheld);
            d.record("maya", true);
            d.walk("maya", 100.0);
            // in one frame: maya's last pose, the take-over, a late pose of hers, eve's first
            d.pose("maya", 101.05, 101.0);
            d.hold(&[(WIDE, Some("eve")), (CLOSE, Some("ben"))]);
            d.pose("maya", 101.1, 140.0);
            d.pose("eve", eve, eve);
            d.frame();
            assert_eq!((d.now(), d.rec()), (Some((WIDE, true)), Some((WIDE.into(), 23))), "maya's 22 and eve's first");
            let handed = d.eye().x;
            assert!(near(handed, 1.0), "from where maya was: {handed}");
            for i in 1..=20 {
                let u = f64::from(i) / 20.0;
                d.pose("maya", 101.1 + u, 140.0 + u);
                d.pose("eve", eve + u, eve - u);
                d.pose("ben", u, 70.0);
                d.frame();
                assert_eq!(d.rec(), Some((WIDE.into(), 23 + i as usize)), "eve's alone");
                assert!(d.eye().x <= handed + 1e-3 && d.eye().x > handed - 1.1, "no pose of maya's in between: {:?}", d.eye());
            }
            d.say("maya", Message::HandRecenter(protocol::Empty {}));
            d.record("maya", false);
            assert_eq!((d.now(), d.moves().len()), (Some((WIDE, true)), 0), "the take is eve's to stop");
            d.record("eve", false);
            assert_eq!((d.now(), d.refused.len(), d.moves().len()), (None, 0, 1), "one take");
            let spec = &d.view().edit.camera().moves[0].spec;
            let keys = &spec.take.as_ref().unwrap().keys;
            let far = keys.iter().map(|k| k.at[0]).fold(f32::MIN, f32::max);
            assert!(near(keys[0].at[0], 0.0) && near(far, 1.0) && near(keys[keys.len() - 1].at[0], 0.0), "a metre out with maya, back with eve: {keys:?}");
            assert!(keys.windows(2).all(|k| k[0].time.value() < k[1].time.value()));
            assert_eq!(spec.length, Length::Seconds(2.05));
        }
    }

    #[test]
    fn a_take_over_keeps_the_time_until_the_new_phones_first_pose() {
        let mut d = Desk::new(Source::Handheld);
        d.record("maya", true);
        d.walk("maya", 100.0);
        d.hold(&[(WIDE, Some("eve"))]);
        for _ in 0..40 {
            d.frame();
        }
        assert_eq!((d.now(), d.rec()), (Some((WIDE, true)), Some((WIDE.into(), 21))));
        d.walk("eve", 0.0);
        d.record("eve", false);
        let Length::Seconds(s) = d.view().edit.camera().moves[0].spec.length else { panic!("in seconds") };
        assert!((s - 4.05).abs() < 0.01, "a second of each and the 2 s between, so it stays on the music: {s}");
    }

    #[test]
    fn a_take_over_goes_on_steering_and_a_phone_that_left_first_ends_its_take() {
        let mut d = Desk::new(Source::Handheld);
        d.walk("maya", 100.0);
        let from = d.eye();
        d.hold(&[(WIDE, Some("eve"))]);
        d.walk("eve", 0.0);
        assert_eq!((d.now(), d.rec()), (Some((WIDE, false)), None));
        assert!(near(d.eye().distance(from), 1.0), "eve's metre from where maya was: {from} to {:?}", d.eye());

        // left and taken by the next phone within one frame is no take-over
        let mut d = Desk::new(Source::Handheld);
        d.record("maya", true);
        d.walk("maya", 0.0);
        d.pose("maya", 1.05, 1.0);
        d.hold(&[(WIDE, None)]);
        d.hold(&[(WIDE, Some("eve"))]);
        d.pose("eve", 0.0, 0.0);
        d.frame();
        assert_eq!((d.now(), d.moves().len()), (Some((WIDE, false)), 1), "maya's is kept, eve steers");
        assert_eq!(d.view().edit.camera().moves[0].spec.length, Length::Seconds(1.05), "with her last pose");
    }

    fn goes(phone: &str, camera: &str) -> Vec<(String, String)> {
        vec![(phone.into(), camera.into())]
    }

    #[test]
    fn a_shot_selected_while_a_phone_steers_takes_the_phone_along_and_record_records_it() {
        let mut d = Desk::new(Source::Handheld);
        d.hold(&[(WIDE, Some("maya")), (CLOSE, None)]);
        d.walk("maya", 0.0);
        assert_eq!((d.now(), d.moved()), (Some((WIDE, false)), vec![]));
        d.select(1);
        d.walk("maya", 1.1);
        assert_eq!((d.now(), d.moved()), (None, goes("maya", CLOSE)), "asked once; shot1 is steered no more");
        d.hold(&[(WIDE, None), (CLOSE, Some("maya"))]);
        d.pose("maya", 2.2, 2.2);
        d.frame();
        assert_eq!(d.now(), Some((CLOSE, false)));
        assert!(near(d.eye().x, 10.0), "on shot2, though the stage was still on its way: {:?}", d.eye());
        d.take_toggle(0.0, 0.0);
        assert_eq!(d.now(), Some((CLOSE, true)), "Record records the selected shot");
        d.walk("maya", 2.25);
        d.take_toggle(0.0, 0.0);
        let (_, a, b) = d.moves().remove(0);
        assert!(near(a, 10.0) && near(b, 11.0), "{a} to {b}");
        d.walk("maya", 4.0);
        assert_eq!((d.now(), d.moves().len(), d.moved(), d.refused.len()), (Some((CLOSE, false)), 1, vec![], 0), "she steers on");
    }

    #[test]
    fn record_pressed_right_after_the_selection_never_records_the_shot_before() {
        let mut d = Desk::new(Source::Handheld);
        d.hold(&[(WIDE, Some("maya")), (CLOSE, None)]);
        d.walk("maya", 0.0);
        d.select(1);
        d.take_toggle(0.0, 0.0);
        assert_eq!((d.now(), d.moved()), (None, goes("maya", CLOSE)));
        assert!(d.refused[0].starts_with(&format!("no phone holds {CLOSE}")), "not there yet: {:?}", d.refused);
        d.hold(&[(WIDE, None), (CLOSE, Some("maya"))]);
        d.frame();
        d.take_toggle(0.0, 0.0);
        assert_eq!(d.now(), Some((CLOSE, true)));
    }

    /// as before: a take outlives the selection
    #[test]
    fn a_shot_selected_mid_take_waits_for_stop_then_the_phone_goes_there() {
        for eve in [false, true] {
            let mut d = Desk::new(Source::Handheld);
            d.hold(&[(WIDE, Some("maya")), (CLOSE, None)]);
            d.record("maya", true);
            d.walk("maya", 0.0);
            d.select(1);
            let phone = if eve { "eve" } else { "maya" };
            if eve {
                d.hold(&[(WIDE, Some("eve")), (CLOSE, None)]);
            }
            d.walk(phone, 1.05);
            assert_eq!((d.now(), d.rec(), d.moved()), (Some((WIDE, true)), Some((WIDE.into(), 42)), vec![]), "the take of shot1 goes on");
            d.take_toggle(0.0, 0.0);
            let (_, a, b) = d.moves().remove(0);
            assert!(near(a, 0.0) && near(b, 2.0), "all of it is kept: {a} to {b}");
            d.frame();
            assert_eq!(d.moved(), goes(phone, CLOSE), "whoever holds it at Stop");
            d.hold(&[(WIDE, None), (CLOSE, Some(phone))]);
            d.pose(phone, 3.0, 3.0);
            d.frame();
            assert_eq!((d.now(), d.refused.len()), (Some((CLOSE, false)), 0));
            assert!(near(d.eye().x, 10.0), "from shot2, not from the take's end: {:?}", d.eye());
        }
    }

    #[test]
    fn a_selected_shot_another_phone_holds_is_steered_and_recorded_by_that_phone() {
        let mut d = Desk::new(Source::Handheld);
        d.walk("maya", 0.0);
        d.select(1);
        d.walk("maya", 1.1);
        assert_eq!((d.now(), d.moved()), (None, vec![]), "ben's camera is not taken from him, maya steers nothing");
        d.pose("ben", 0.0, 0.0);
        d.frame();
        assert!(near(d.eye().x, 10.0), "{:?}", d.eye());
        d.take_toggle(0.0, 0.0);
        d.walk("maya", 3.0);
        d.walk("ben", 0.05);
        assert_eq!(d.rec(), Some((CLOSE.into(), 21)), "ben's alone");
        d.take_toggle(0.0, 0.0);
        let (_, a, b) = d.moves().remove(0);
        assert!(near(a, 10.0) && near(b, 11.0), "{a} to {b}");
        d.select(0);
        d.walk("maya", 5.0);
        assert_eq!((d.now(), d.moved(), d.refused.len()), (Some((WIDE, false)), vec![], 0), "back on shot1 it is maya again");
    }

    #[test]
    fn a_phone_is_moved_only_to_a_shot_open_to_it() {
        use deck_ui::filter::Fact::Account;
        let (member, guest) = (Account(protocol::Account::Member), Account(protocol::Account::Guest));
        for members in [false, true] {
            let mut d = Desk::new(Source::Handheld);
            d.hold(&[(WIDE, Some("maya")), (CLOSE, None)]);
            let edit = &mut d.view().edit;
            if members { edit.phones_fact(Some(1), &member).and(edit.phones_fact(Some(1), &guest)) } else { edit.set_phones(Some(1), false) }.unwrap();
            d.walk("maya", 0.0);
            d.select(1);
            d.walk("maya", 1.1);
            assert_eq!((d.now(), d.moved(), d.refused.clone()), (None, vec![], vec![format!("{CLOSE} is not open to the phone on {WIDE}")]), "said once");
            let edit = &mut d.view().edit;
            if members { edit.phones_fact(Some(1), &guest) } else { edit.set_phones(Some(1), true) }.unwrap();
            d.walk("maya", 2.2);
            assert_eq!((d.moved(), d.refused.len()), (goes("maya", CLOSE), 1), "opened, the phone goes there");
        }
    }

    #[test]
    fn a_shot_added_while_a_phone_steers_is_open_to_it_and_takes_it_along() {
        use deck_ui::filter::Fact::Account;
        const NEW: &str = "scene:duet > shot:shot3";
        for primary in [false, true] {
            let mut d = Desk::new(Source::Handheld);
            let (from, at) = if primary { ("scene:duet", None) } else { (WIDE, Some(0)) };
            let view = d.view();
            view.dop.shot = at;
            // members only, back after 5 s without a pose
            let edit = &mut view.edit;
            edit.set_phones(at, true).unwrap();
            edit.phones_fact(at, &Account(protocol::Account::Member)).unwrap();
            edit.phones_fact(at, &Account(protocol::Account::Guest)).unwrap();
            edit.set_release(at, Some(5000)).unwrap();
            d.hold(&[(from, Some("maya")), (CLOSE, None)]);
            d.walk("maya", 0.0);
            assert_eq!(d.now(), Some((from, false)));
            d.sent.try_iter().for_each(drop);

            let stood = d.eye();
            d.take_add_shot(View::of(&d.space.camera), 0.0, 0.0);
            d.walk("maya", 1.1);
            let cam = d.view().edit.camera();
            let rule = at.map_or(cam.phones.clone(), |i| cam.shots[i].phones.clone());
            assert!(rule.as_ref().is_some_and(|p| p.admits.is_some() && p.release_ms == Some(5000)));
            assert_eq!(cam.shots[2].phones, rule, "the same people, the same release");
            let sent: Vec<Message> = d.sent.try_iter().map(|e| e.message).collect();
            let offer = sent.iter().position(|m| matches!(m, Message::Cameras(c) if c.cameras.iter().any(|c| c.id == NEW)));
            let force = sent.iter().position(|m| matches!(m, Message::CameraForce(f) if f.client == "maya" && f.camera == NEW));
            assert!(offer.is_some() && offer < force, "the relay knows the shot before the phone goes there: {sent:?}");
            assert!(d.refused.is_empty(), "{:?}", d.refused);

            // another one before the relay answered
            d.take_add_shot(View::of(&d.space.camera), 0.0, 0.0);
            assert_eq!(d.view().edit.camera().shots[3].phones, rule);
            d.view().dop.shot = Some(2);
            d.hold(&[(from, None), (NEW, Some("maya"))]);
            d.pose("maya", 2.2, 2.2);
            d.frame();
            assert_eq!(d.now(), Some((NEW, false)));
            assert!(d.eye().distance(stood) < 0.01, "nothing jumps: {stood} to {:?}", d.eye());
        }
    }

    #[test]
    fn a_shot_added_mid_take_is_open_to_its_phone_and_one_added_without_a_phone_stays_closed() {
        let mut d = Desk::new(Source::Handheld);
        d.record("maya", true);
        d.walk("maya", 0.0);
        d.take_add_shot(View::of(&d.space.camera), 0.0, 0.0);
        d.walk("maya", 1.05);
        assert_eq!((d.now(), d.moved()), (Some((WIDE, true)), vec![]), "the take goes on");
        d.take_toggle(0.0, 0.0);
        d.frame();
        assert_eq!((d.moved(), d.refused.len()), (goes("maya", "scene:duet > shot:shot3"), 0));

        // nobody steers yet; a phone only records a camera that is not Handheld
        for source in [Source::Handheld, Source::Scene] {
            let mut d = Desk::new(source);
            if source == Source::Scene {
                d.record("maya", true);
            }
            d.take_add_shot(View::of(&d.space.camera), 0.0, 0.0);
            d.frame();
            assert_eq!((d.view().edit.camera().shots[2].phones.clone(), d.view().dop.shot, d.moved()), (None, Some(2), vec![]));
        }
    }

    #[test]
    fn the_last_selection_wins_and_a_phone_that_left_is_not_moved() {
        let mut d = Desk::new(Source::Handheld);
        d.hold(&[(WIDE, Some("maya")), (CLOSE, None)]);
        d.walk("maya", 0.0);
        d.select(1);
        d.frame();
        d.select(0);
        d.frame();
        assert_eq!(d.moved(), [goes("maya", CLOSE), goes("maya", WIDE)].concat(), "back before the relay answered");
        d.hold(&[(WIDE, None), (CLOSE, Some("maya"))]);
        d.hold(&[(WIDE, Some("maya")), (CLOSE, None)]);
        d.walk("maya", 1.1);
        assert_eq!((d.now(), d.moved()), (Some((WIDE, false)), vec![]));

        d.hold(&[(WIDE, None), (CLOSE, None)]);
        d.frame();
        d.select(1);
        d.frame();
        assert_eq!((d.now(), d.moved()), (None, vec![]), "nobody steered");
    }

    #[test]
    fn another_scene_opened_mid_take_leaves_the_take_in_its_own() {
        let mut d = Desk::new(Source::Handheld);
        d.record("maya", true);
        d.walk("maya", 0.0);
        d.take_leave();
        let duet = d.scene.replace(open("solo")).unwrap();
        let cam = duet.edit.camera();
        assert_eq!((cam.moves.len(), duet.dop.rec.is_none(), duet.auto.pending()), (1, true, true), "kept, and goes up with the scene");
        assert!(d.noted.last().unwrap().starts_with("kept as scene:duet > move:take1"), "{:?}", d.noted);
        d.walk("maya", 1.1);
        d.record("maya", false);
        assert_eq!((d.now(), d.rec(), draft(d.scene.as_ref().unwrap())), (None, None, (0, false, false)), "the phone goes on, the other scene hears nothing");
    }

    #[test]
    fn a_scene_closed_mid_take_keeps_it_and_a_steer_ends() {
        let mut d = Desk::new(Source::Handheld);
        d.record("maya", true);
        d.walk("maya", 0.0);
        d.take_leave();
        let duet = d.scene.take().unwrap();
        assert_eq!((duet.edit.camera().moves.len(), duet.auto.pending()), (1, true));
        d.record("maya", false);
        assert_eq!((d.now(), d.refused.len()), (None, 0));
        d.scene = Some(open("solo"));
        d.frame();
        assert_eq!(draft(d.scene.as_ref().unwrap()), (0, false, false));

        let mut d = Desk::new(Source::Handheld);
        d.walk("maya", 0.0);
        d.take_leave();
        assert_eq!((d.now(), draft(d.scene.as_ref().unwrap()).0, d.noted.len() + d.refused.len()), (None, 0, 0), "a steer only ends");
    }

    /// an undo, or the newest opened after a conflict, opens the scene again in its place: nothing leaves
    #[test]
    fn the_same_scene_opened_again_mid_take_goes_on_into_the_new_document() {
        let mut d = Desk::new(Source::Handheld);
        d.record("maya", true);
        d.walk("maya", 0.0);
        let old = d.scene.replace(open("duet")).unwrap();
        d.walk("maya", 1.1);
        assert_eq!((d.now(), d.rec()), (Some((WIDE, true)), Some((WIDE.into(), 42))));
        d.record("maya", false);
        let (_, a, b) = d.moves().remove(0);
        assert!(near(a, 0.0) && near(b, 2.1), "the whole take: {a} to {b}");
        assert_eq!(old.edit.camera().moves.len(), 0);
    }

    /// whatever put another scene there without the take hearing of it
    #[test]
    fn a_take_is_never_written_into_another_scene_and_says_so() {
        for other in [Some("solo"), None] {
            let mut d = Desk::new(Source::Handheld);
            d.record("maya", true);
            d.walk("maya", 0.0);
            d.scene = other.map(open);
            d.record("maya", false);
            assert_eq!((d.now(), d.refused.len()), (None, 1), "{other:?}");
            assert!(d.refused[0].contains("scene:duet"), "{:?}", d.refused);
            assert_eq!(d.scene.as_ref().map(|v| (draft(v), v.dop.rec.is_none())), other.map(|_| ((0, false, false), true)));
        }
    }
}
