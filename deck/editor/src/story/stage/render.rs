//! Render's video (deck-spores `results::story::render`): a pressed Render's run waits; its clip is drawn here frame by
//! frame by a story stage of its own (deck-space `Clip`, `Frame::clip_frame`, the shot's own stretch or the whole story
//! scene), every frame goes to the one ffmpeg adapter (deck-video, the preset the slot's Render names), the file is
//! uploaded into the Library's folder for the open item and landed on the slot as its new version of kind video – or as
//! a failed one that says why (an unknown preset, no ffmpeg, a look this build lacks, a scene that never loads, a refused
//! upload).
use super::still::Slot;
use super::{target, Paint};
use crate::show::api::Api;
use deck_kit::base::tokens::Tokens;
use deck_space::story_stage::{Clip, Stage};
use deck_spores::results::story::render::{self, Wanted};
use deck_spores::results::Tool;
use deck_ui::story_editor::Story;
use deck_video::{Encoder, Ffmpeg, Job as Encode, Made, Presets, Search};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// The video's size: Render draws at this size, whatever the stage's camera card is (the still's size).
const SIZE: (u32, u32) = super::still::SIZE;

/// how often a frame is asked again while the scene's models and pictures load, before the clip gives up
const LOADING_TRIES: usize = 600;

/// how long one UI frame may go on drawing frames of the clip before it hands the screen back
const BUDGET: std::time::Duration = std::time::Duration::from_millis(40);

/// Runs `one` again and again within `budget` for as long as it makes progress (`at` moves) and has no next state to
/// give: a clip's frames are drawn many to a UI frame, not one. A scene read, a load wait or a hand-over ends the turn.
fn spend<D, S>(budget: std::time::Duration, d: &mut D, at: impl Fn(&D) -> usize, mut one: impl FnMut(&mut D) -> Option<S>) -> Option<S> {
    let started = std::time::Instant::now();
    loop {
        let before = at(d);
        if let Some(next) = one(d) {
            return Some(next);
        }
        if at(d) == before || started.elapsed() >= budget {
            return None;
        }
    }
}

/// the clip being drawn: the encoder takes frame `k` next
struct Drawing {
    wanted: Wanted,
    clip: Option<Clip>,
    stage: Box<Stage>,
    read: Option<(String, Receiver<Result<Value, String>>)>,
    encoder: Option<Encoder>,
    /// the file's name in the Library's folder (the preset's container, `render::file_name`)
    name: String,
    file: PathBuf,
    k: usize,
    tries: usize,
}

enum State {
    Drawing(Box<Drawing>),
    /// the file is made; its bytes go up, the file it was made as is named for the status line, and the tools that made
    /// it are carried to the landed version (#1225)
    Uploading(Receiver<Result<String, String>>, String, Vec<Tool>),
    Landing(Result<String, String>, Vec<Tool>),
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
            State::Drawing(drawing) => {
                spend(BUDGET, drawing, |d| d.k, |d| draw(d, t, paint))
            }
            State::Uploading(receive, made, tools) => match receive.try_recv() {
                Ok(Ok(path)) => {
                    story.status = Some(format!("Render: {made}."));
                    Some(State::Landing(Ok(format!("video:{path}")), tools.clone()))
                }
                Ok(Err(why)) => Some(State::Landing(Err(format!("Render: the video could not be stored: {why}")), tools.clone())),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(State::Landing(Err("Render: the video's upload was interrupted.".into()), tools.clone())),
            },
            State::Landing(..) => None,
        };
        if let Some(next) = next {
            running.state = next;
        }
        if matches!(running.state, State::Landing(..)) {
            self.land(story);
        }
    }

    /// the result onto the slot through the chapter draft; tried again on a later frame while the draft cannot take it
    fn land(&mut self, story: &mut Story) {
        let Some(Running { slot, run, state: State::Landing(result, tools) }) = &self.running else { return };
        let (chapter, scene, representation, run, result, tools) =
            (slot.chapter.clone(), slot.scene.clone(), slot.representation.clone(), *run, result.clone(), tools.clone());
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        let taken = story.edit_chapter("Render's video", move |doc| match render::land(doc, &chapter, &scene, &representation, run, result, tools) {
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
        if taken || why.is_some() || self.waits_no_more(story) {
            self.done = self.running.take().map(|running| (format!("{}/{}", running.slot.scene, running.slot.representation), run));
        }
    }

    /// whether the open slot's Render no longer waits for the run being landed
    fn waits_no_more(&self, story: &Story) -> bool {
        let Some(running) = &self.running else { return true };
        let (Some(doc), Some(key)) = (story.canvas_doc(), story.chapter_key()) else { return true };
        render::wanted(doc, &key.address(), &running.slot.scene, &running.slot.representation)
            .ok()
            .flatten()
            .is_none_or(|w| w.run != running.run)
    }

    /// the open slot's Render waiting for a video this job has not drawn yet; one that can no longer render fails with why
    fn start(&mut self, story: &mut Story) -> Option<Running> {
        let slot = story.canvas_slot()?.clone();
        let chapter = story.chapter_key()?.address();
        let doc = story.canvas_doc()?;
        let run = render::waiting(doc, &chapter, &slot.scene, &slot.representation).ok()??;
        if self.done.as_ref() == Some(&(format!("{}/{}", slot.scene, slot.representation), run)) {
            return None;
        }
        let state = match render::wanted(doc, &chapter, &slot.scene, &slot.representation) {
            Ok(Some(wanted)) => match chosen(&wanted.preset) {
                Ok(preset) => {
                    let clip = match &wanted.shot {
                        Some(shot) => Clip::of_shot(story, &slot.scene, shot, render::FPS),
                        None => Clip::of_scene(story, &slot.scene, render::FPS),
                    };
                    match clip {
                        Ok(clip) => {
                            let name = render::file_name(&slot.representation, run, &preset.container);
                            let file = crate::cache_dir().join("renders").join(&name);
                            State::Drawing(Box::new(Drawing {
                                wanted,
                                clip: Some(clip),
                                stage: Box::default(),
                                read: None,
                                encoder: None,
                                name,
                                file,
                                k: 0,
                                tries: 0,
                            }))
                        }
                        Err(why) => State::Landing(Err(why), Vec::new()),
                    }
                }
                Err(why) => State::Landing(Err(why), Vec::new()),
            },
            Ok(None) => return None,
            Err(why) => State::Landing(Err(why), Vec::new()),
        };
        Some(Running { slot: Slot { chapter, scene: slot.scene, representation: slot.representation }, run, state })
    }
}

/// The preset a run makes its file with: the name the slot's Render holds (its Interface's `preset` item, `share` unless
/// set), checked by deck-video's `presets.toml` – the one place that knows the names, so an unknown name fails the run by
/// name. Only a file preset is taken: the Library stores the run as one file, so a sequence preset (a folder of pictures)
/// is refused by the registry's own sentence.
fn chosen(preset: &str) -> Result<deck_video::Preset, String> {
    Ok(Presets::builtin().file(preset)?.clone())
}

/// The encoder for the clip: ffmpeg found on this machine (named by where it looked when it is not), the preset the
/// Render names.
fn encoder(preset: &str, file: &std::path::Path) -> Result<Encoder, String> {
    let ffmpeg = Ffmpeg::find(&Search::machine(None))?;
    let job = Encode { width: SIZE.0, height: SIZE.1, fps: render::FPS, preset: preset.to_string(), output: file.to_path_buf() };
    Encoder::start(&ffmpeg, &Presets::builtin(), job)
}

/// One UI frame of Render: the scene read, then one frame of the clip drawn and given to the encoder; at the last frame
/// the file is closed, read and sent up. The next state, if any.
fn draw(d: &mut Drawing, t: &Tokens, paint: &mut Paint<'_>) -> Option<State> {
    let give_up = |d: &mut Drawing, why: String| {
        d.encoder = None;
        let _ = std::fs::remove_file(&d.file);
        Some(State::Landing(Err(why), Vec::new()))
    };
    if let Some((path, receive)) = &d.read {
        match receive.try_recv() {
            Ok(reply) => {
                d.stage.answer(path.clone(), reply);
                d.read = None;
            }
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => return give_up(d, "Render: the scene's read was interrupted.".into()),
        }
    }
    if let Some(path) = d.stage.prepare(Some(&d.wanted.scene)) {
        let api = Api::new(paint.api.into());
        let (send, receive) = mpsc::channel();
        let request = path.clone();
        std::thread::spawn(move || {
            let _ = send.send(api.read_story_scene(&request));
        });
        d.read = Some((path, receive));
        return None;
    }
    let cache = crate::cache_dir();
    let cdn = paint.cdn.to_string();
    let Some(clip) = d.clip.take() else { return give_up(d, "Render: the clip is gone.".into()) };
    let Some(shown) = d.stage.frame() else {
        d.clip = Some(clip);
        return match d.stage.status() {
            Some(why) if !why.starts_with("Loading") => give_up(d, format!("Render: {why}")),
            _ => None,
        };
    };
    if d.encoder.is_none() {
        match encoder(&d.wanted.preset, &d.file) {
            Ok(started) => d.encoder = Some(started),
            Err(why) => return give_up(d, why),
        }
    }
    let sets = cache.join("sets");
    let mut at = target(paint, t, &sets);
    at.time = clip.moment(d.k) as f32;
    let made = shown.clip_frame(&mut at, &clip, d.k, (&d.wanted.look, d.wanted.controls), SIZE, |files| crate::part_files::loaders_for(&cache, &cdn, files));
    let still = match made {
        Ok(Some(still)) => still,
        Ok(None) => {
            d.tries += 1;
            d.clip = Some(clip);
            return if d.tries > LOADING_TRIES { give_up(d, format!("Render: frame {} never loaded its models and pictures.", d.k)) } else { None };
        }
        Err(why) => return give_up(d, why),
    };
    d.tries = 0;
    if let Some(Err(why)) = d.encoder.as_mut().map(|encoder| encoder.push(&still.rgba)) {
        return give_up(d, why);
    }
    d.k += 1;
    if d.k < clip.len() {
        d.clip = Some(clip);
        return None;
    }
    // the last frame: the file is closed and sent up
    let Some(encoder) = d.encoder.take() else { return give_up(d, "Render: no encoder ran.".into()) };
    let made = match encoder.finish() {
        Ok(made) => made,
        Err(why) => return give_up(d, why),
    };
    let bytes = std::fs::read(&d.file);
    let _ = std::fs::remove_file(&d.file);
    let bytes = match bytes {
        Ok(bytes) => bytes,
        Err(why) => return Some(State::Landing(Err(format!("Render: the made file cannot be read: {why}")), Vec::new())),
    };
    let Some(path) = (paint.upload_to)(&d.name) else {
        return Some(State::Landing(Err("Render: there is no Library folder to keep the video in.".into()), Vec::new()));
    };
    let api = Api::new(paint.api.into());
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(api.upload_asset(&path, &bytes));
    });
    let note = format!("{} frames at {} fps by {} ({}), preset {}", made.frames, made.fps, made.encoder, made.ffmpeg, made.preset);
    Some(State::Uploading(receive, note, tools(&made)))
}

/// The tools a finished encode ran with (#1225): ffmpeg and its version, and the encoder by its name – the build names no
/// x264 version, so that one is empty and the Inspector shows the name alone.
fn tools(made: &Made) -> Vec<Tool> {
    vec![
        Tool { name: "ffmpeg".into(), version: made.ffmpeg.clone() },
        Tool { name: made.encoder.clone(), version: String::new() },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_preset_the_spore_names_is_what_the_run_makes() {
        assert_eq!(chosen("share").unwrap().container, "mp4");
        assert_eq!(chosen("edit-prores").unwrap().container, "mov");
        // an unknown name fails by name, and the sentence lists the presets there are
        let why = chosen("no-such").unwrap_err();
        assert!(why.contains("No preset named no-such") && why.contains("share"), "{why}");
        // the Library takes one file: the exact master's sequence is refused by the registry, naming the file presets
        let why = chosen("master-png").unwrap_err();
        assert!(why.contains("master-png") && why.contains("file presets") && why.contains("share"), "{why}");
    }

    #[test]
    fn a_turn_draws_frames_until_its_budget_is_spent() {
        let mut k = 0usize;
        let out: Option<()> = spend(Duration::from_millis(30), &mut k, |k| *k, |k| {
            std::thread::sleep(Duration::from_millis(10));
            *k += 1;
            None
        });
        assert!(out.is_none());
        assert!((2..=4).contains(&k), "drew {k} frames");
    }

    #[test]
    fn a_turn_without_progress_ends_at_once() {
        let mut calls = 0usize;
        let out: Option<()> = spend(Duration::from_secs(5), &mut calls, |_| 0, |c| {
            *c += 1;
            None
        });
        assert!(out.is_none());
        assert_eq!(calls, 1);
    }

    #[test]
    fn the_next_state_ends_the_turn_with_it() {
        let mut k = 0usize;
        let out = spend(Duration::from_secs(5), &mut k, |k| *k, |k| {
            *k += 1;
            (*k == 3).then_some("done")
        });
        assert_eq!(out, Some("done"));
        assert_eq!(k, 3);
    }

    #[test]
    fn the_tools_that_made_the_clip_name_ffmpeg_its_version_and_the_encoder() {
        let made = Made {
            output: PathBuf::from("render-render-1.mp4"),
            preset: "share".into(),
            encoder: "libx264".into(),
            ffmpeg: "2020-04-17".into(),
            frames: 3,
            fps: render::FPS,
        };
        // #1225: ffmpeg says which build ran; the encoder is named without a version, because the build names none
        assert_eq!(
            tools(&made),
            [
                Tool { name: "ffmpeg".into(), version: "2020-04-17".into() },
                Tool { name: "libx264".into(), version: String::new() },
            ]
        );
    }
}
