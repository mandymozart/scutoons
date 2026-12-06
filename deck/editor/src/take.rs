//! Build's DOP panel steers and records with a phone (LIVE-CAMERAS.md §7): while a scene's camera has the source Handheld,
//! the phone holding the selected camera steers the stage's view; Record in the panel, or the phone's own Record
//! (`hand.record` from the camera's holder), keeps its poses and Stop turns them into a move of the scene's draft. The
//! follow, the recording, its keys and the move are the core's (deck-space space/dop take.rs, scene_dop.rs `add_take`);
//! here the phones' words are handed in and the stage looks through the view while it runs.
use deck_space::live_cameras::{camera_id, camera_of};
use deck_space::scene_camera::Source;
use deck_space::space::dop::take::Recorder;
use deck_space::space::dop::View;
use protocol::Message;

/// what the panel shows of a take being recorded: the camera, how long so far (s), the poses kept
#[derive(Debug, Clone, PartialEq)]
pub struct Rec {
    pub camera: String,
    pub secs: f32,
    pub poses: usize,
}

impl crate::App {
    /// the live camera the DOP panel has selected: the picked shot's, else the scene's primary camera
    fn take_camera(&self) -> Option<String> {
        let view = self.scene.as_ref()?;
        let shot = view.dop.shot.and_then(|i| view.edit.camera().shots.get(i).map(|s| s.id.clone()));
        Some(camera_id(&view.edit.key(), shot.as_deref()))
    }

    /// Record in the DOP panel: the selected camera's phone is recorded; pressed while recording, the take is kept
    pub(crate) fn take_toggle(&mut self, x: f32, y: f32) {
        if let Some(rec) = &self.take {
            return if rec.keeping() { self.take_keep(x, y) } else { self.take_record() };
        }
        let Some(camera) = self.take_camera() else { return };
        if self.show.holder_of(&camera).is_none() {
            return self.refuse(format!("no phone holds {camera} – its QR: Perform › Session"), x, y);
        }
        self.take_begin(camera);
    }

    /// Record while the phone only steers: its next poses are kept
    fn take_record(&mut self) {
        let Some(rec) = self.take.as_mut() else { return };
        rec.keep(true);
        let camera = rec.camera().to_string();
        self.note(format!("recording {camera}: the phone's moves become a take"));
    }

    /// the open scene's camera takes its view from a phone
    fn steered_by_phone(&self) -> bool {
        self.scene.as_ref().is_some_and(|v| v.edit.camera().source == Source::Handheld)
    }

    /// the stage's view now: a steered camera begins from where it stands, so nothing jumps
    fn take_follow(&mut self, camera: String) {
        let anchor = View::of(&self.stage.space.camera);
        self.take = Some(Recorder::live(&camera, anchor, 1.0));
    }

    /// the take of `camera`'s phone begins on that camera's view: its shot's, else where the scene opens, else the stage's
    pub(crate) fn take_begin(&mut self, camera: String) {
        let dop = &self.stage.space.dop;
        let anchor = match camera_of(&camera).1 {
            Some(shot) => dop.view(shot),
            None => dop.camera.opening().map(View::of_shot),
        };
        let anchor = anchor.unwrap_or_else(|| View::of(&self.stage.space.camera));
        self.note(format!("recording {camera}: the phone's moves become a take"));
        self.take = Some(Recorder::new(&camera, anchor));
    }

    /// Stop: the take kept as a move of the scene (in beats while the tempo clock runs), or why not
    pub(crate) fn take_keep(&mut self, x: f32, y: f32) {
        let Some(rec) = self.take.take() else { return };
        let bpm = self.stage.space.dop.clock.filter(|c| c.running).map(|c| c.bpm);
        let Some(view) = self.scene.as_mut() else { return };
        view.dop.rec = None;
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

    /// Discard: the take is dropped
    pub(crate) fn take_discard(&mut self) {
        if self.take.take().is_some() {
            if let Some(view) = self.scene.as_mut() {
                view.dop.rec = None;
            }
            self.note("the take was dropped".into());
        }
    }

    /// Each frame: the phones' pose, Record and Recenter heard to the take; the stage looks through it while it runs.
    pub(crate) fn take_frame(&mut self) {
        let hands = std::mem::take(&mut self.show.hands);
        let (x, y) = self.cursor;
        // a camera that is no longer the phone's to steer lets its follow go; a take being kept goes on
        if self.take.as_ref().is_some_and(|r| !r.keeping()) && !self.steered_by_phone() {
            self.take = None;
        }
        for e in hands {
            let scene = self.scene.as_ref().map(|v| v.edit.key());
            let held = self.show.held_by(&e.from).filter(|c| Some(camera_of(c).0) == scene.as_deref());
            match &e.message {
                // the phone's own Record: a camera of the open scene it holds; its Stop keeps the take
                Message::HandRecord(r) if r.on => match (self.take.as_ref().map(Recorder::keeping), held) {
                    (None, Some(camera)) => self.take_begin(camera),
                    (Some(false), Some(_)) if self.take_holder() == Some(e.from.clone()) => self.take_record(),
                    _ => {}
                },
                Message::HandRecord(r) if !r.on && self.take_holder() == Some(e.from.clone()) => self.take_keep(x, y),
                // a phone holding the selected camera of a Handheld scene camera steers the view before any Record
                Message::HandPose(p) if self.take.is_none() && self.steered_by_phone() => {
                    if let Some(camera) = held.filter(|c| self.take_camera().as_ref() == Some(c)) {
                        self.take_follow(camera);
                        if let Some(rec) = self.take.as_mut() {
                            rec.pose(p.t, &p.p, &p.q);
                        }
                    }
                }
                Message::HandPose(p) if self.take_holder() == Some(e.from.clone()) => {
                    if let Some(rec) = self.take.as_mut() {
                        rec.pose(p.t, &p.p, &p.q);
                    }
                }
                Message::HandRecenter(_) if self.take_holder() == Some(e.from.clone()) => {
                    if let Some(rec) = self.take.as_mut() {
                        rec.recenter();
                    }
                }
                _ => {}
            }
        }
        // the phone let go: what it did while recording is kept, a view it only steered goes
        if self.show.relay().is_some() && self.take_holder().is_none() && self.take.is_some() {
            match self.take.as_ref().is_some_and(Recorder::keeping) {
                true => self.take_keep(x, y),
                false => self.take = None,
            }
        }
        let Some(rec) = self.take.as_ref() else { return };
        let shown = rec.keeping().then(|| Rec { camera: rec.camera().to_string(), secs: rec.secs(), poses: rec.poses() });
        if let Some(v) = rec.view() {
            v.apply(&mut self.stage.space.camera);
        }
        if let Some(view) = self.scene.as_mut() {
            view.dop.rec = shown;
        }
    }

    /// the client holding the camera being recorded
    fn take_holder(&self) -> Option<String> {
        self.take.as_ref().and_then(|r| self.show.holder_of(r.camera()))
    }
}
