//! Frame's still (deck-spores `results::story::frame`): a pressed Frame's run waits; its still is drawn by a story stage
//! of its own through the stage's own path (deck-space `Frame::still`), at the moment the shot starts in the animatic,
//! written as PNG, uploaded into the Library's folder for the open item, and landed on the slot as its new version – or
//! as a failed one that says why.
use super::{target, Paint};
use crate::show::api::Api;
use deck_kit::base::tokens::Tokens;
use deck_space::story_stage::{PlayheadTime, Stage};
use deck_spores::results::story::frame::{self, Wanted};
use deck_ui::story_editor::Story;
use serde_json::Value;
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// The still's size: Frame draws at this size, whatever the stage's camera card is.
pub(crate) const SIZE: (u32, u32) = (1280, 720);

pub(super) struct Slot {
    pub(super) chapter: String,
    pub(super) scene: String,
    pub(super) representation: String,
}

enum State {
    /// drawn by `stage` at `moment`; the scene's draft read on its way
    Drawing { wanted: Wanted, moment: PlayheadTime, stage: Box<Stage>, read: Option<(String, Receiver<Result<Value, String>>)> },
    Uploading(Receiver<Result<String, String>>),
    /// the result waits for the chapter draft to take it
    Landing(Result<String, String>),
}

struct Running {
    slot: Slot,
    run: u32,
    state: State,
}

#[derive(Default)]
pub(crate) struct Job {
    running: Option<Running>,
    /// the run last landed or given up, so it is not drawn again
    done: Option<(String, u32)>,
}

impl Job {
    pub(crate) fn step(&mut self, story: &mut Story, t: &Tokens, paint: &mut Paint<'_>) {
        if self.running.is_none() {
            self.running = self.start(story);
        }
        let Some(running) = &mut self.running else { return };
        let next = match &mut running.state {
            State::Drawing { wanted, moment, stage, read } => draw(&running.slot.representation, wanted, *moment, stage, read, t, paint),
            State::Uploading(receive) => match receive.try_recv() {
                Ok(Ok(path)) => Some(State::Landing(Ok(format!("image:{path}")))),
                Ok(Err(why)) => Some(State::Landing(Err(format!("Frame: the still could not be stored: {why}")))),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(State::Landing(Err("Frame: the still's upload was interrupted.".into()))),
            },
            State::Landing(_) => None,
        };
        if let Some(next) = next {
            running.state = next;
        }
        if matches!(running.state, State::Landing(_)) {
            self.land(story);
        }
    }

    /// the result onto the slot through the chapter draft; tried again on a later frame while the draft cannot take it
    fn land(&mut self, story: &mut Story) {
        let Some(Running { slot, run, state: State::Landing(result) }) = &self.running else { return };
        let (chapter, scene, representation, run, result) = (slot.chapter.clone(), slot.scene.clone(), slot.representation.clone(), *run, result.clone());
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        let taken = story.edit_chapter("Frame's still", move |doc| match frame::land(doc, &chapter, &scene, &representation, run, result) {
            Ok(true) => Some(()),
            Ok(false) => None,
            Err(e) => {
                *why_too.borrow_mut() = Some(e);
                None
            }
        });
        let why = why.borrow_mut().take();
        if let Some(why) = &why {
            story.status = Some(why.clone());
        }
        // landed, refused, or the slot no longer waits for this run: done; else the draft takes it later
        if taken || why.is_some() || self.waits_no_more(story) {
            self.done = self.running.take().map(|running| (format!("{}/{}", running.slot.scene, running.slot.representation), run));
        }
    }

    /// whether the open slot's Frame no longer waits for the run being landed
    fn waits_no_more(&self, story: &Story) -> bool {
        let Some(running) = &self.running else { return true };
        let (Some(doc), Some(key)) = (story.canvas_doc(), story.chapter_key()) else { return true };
        frame::wanted(doc, &key.address(), &running.slot.scene, &running.slot.representation)
            .ok()
            .flatten()
            .is_none_or(|w| w.run != running.run)
    }

    /// the open slot's Frame waiting for a still this job has not drawn yet; one that can no longer frame fails with why
    fn start(&mut self, story: &mut Story) -> Option<Running> {
        let slot = story.canvas_slot()?.clone();
        let chapter = story.chapter_key()?.address();
        let doc = story.canvas_doc()?;
        let run = frame::waiting(doc, &chapter, &slot.scene, &slot.representation).ok()??;
        if self.done.as_ref() == Some(&(format!("{}/{}", slot.scene, slot.representation), run)) {
            return None;
        }
        let state = match frame::wanted(doc, &chapter, &slot.scene, &slot.representation) {
            Ok(Some(wanted)) => {
                let shot = wanted.shot.clone();
                let (seconds, bpm, per_bar) = shot.and_then(|shot| story.shot_moment(&slot.scene, &shot)).unwrap_or((0.0, 120.0, 4));
                let moment = PlayheadTime { seconds, bpm, per_bar, playing: false };
                State::Drawing { wanted, moment, stage: Box::default(), read: None }
            }
            Ok(None) => return None,
            Err(why) => State::Landing(Err(why)),
        };
        Some(Running { slot: Slot { chapter, scene: slot.scene, representation: slot.representation }, run, state })
    }
}

/// One frame of drawing the still: the scene read, then asked of the stage until it is made; the next state, if any.
fn draw(
    representation: &str,
    wanted: &Wanted,
    moment: PlayheadTime,
    stage: &mut Stage,
    read: &mut Option<(String, Receiver<Result<Value, String>>)>,
    t: &Tokens,
    paint: &mut Paint<'_>,
) -> Option<State> {
    if let Some((path, receive)) = read {
        match receive.try_recv() {
            Ok(reply) => {
                stage.answer(path.clone(), reply);
                *read = None;
            }
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => return Some(State::Landing(Err("Frame: the scene's read was interrupted.".into()))),
        }
    }
    if let Some(path) = stage.prepare(Some(&wanted.scene)) {
        let api = Api::new(paint.api.into());
        let (send, receive) = mpsc::channel();
        let request = path.clone();
        std::thread::spawn(move || {
            let _ = send.send(api.read_story_scene(&request));
        });
        *read = Some((path, receive));
        return None;
    }
    let cache = crate::cache_dir();
    let cdn = paint.cdn.to_string();
    let Some(shown) = stage.frame() else {
        return match stage.status() {
            Some(why) if !why.starts_with("Loading") => Some(State::Landing(Err(format!("Frame: {why}")))),
            _ => None,
        };
    };
    let sets = cache.join("sets");
    let made = shown.still(&mut target(paint, t, &sets), &wanted.camera, (&wanted.look, wanted.controls), moment, SIZE, |files| crate::part_files::loaders_for(&cache, &cdn, files));
    let still = match made {
        Ok(Some(still)) => still,
        Ok(None) => return None,
        Err(why) => return Some(State::Landing(Err(why))),
    };
    let png = match still.png() {
        Ok(png) => png,
        Err(why) => return Some(State::Landing(Err(why))),
    };
    let Some(path) = (paint.upload_to)(&frame::file_name(representation, wanted.run)) else {
        return Some(State::Landing(Err("Frame: there is no Library folder to keep the still in.".into())));
    };
    let api = Api::new(paint.api.into());
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(api.upload_asset(&path, &png));
    });
    Some(State::Uploading(receive))
}
