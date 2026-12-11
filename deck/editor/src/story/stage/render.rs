//! Render's video (deck-spores `results::story::render`): a pressed Render's run waits; its clip is drawn here frame by
//! frame by a story stage of its own (deck-space `Clip`, `Frame::clip_frame`, the shot's own stretch or the whole story
//! scene), every frame goes to the one ffmpeg adapter (deck-video, the preset the slot's Render names), the file is
//! uploaded into the Library's folder for the open item and landed on the slot as its new version of kind video – or as
//! a failed one that says why (an unknown preset, no ffmpeg, a look this build lacks, a scene that never loads, a refused
//! upload).
//!
//! A file preset (`share`, `edit-prores`) makes one container file. A sequence preset (`master-png`) makes a folder of
//! pictures; since the Library stores one file, the folder is archived into `<shot>-render-<run>-master.zip` and that
//! zip is uploaded and landed, so the master reaches the Library as one file rather than not at all (#1225 unit 10).
use super::still::Slot;
use super::{target, Paint};
use crate::show::api::Api;
use deck_kit::base::tokens::Tokens;
use deck_space::story_stage::{Clip, Stage};
use deck_spores::results::story::render::{self, Wanted};
use deck_spores::results::Tool;
use deck_ui::story_editor::Story;
use deck_video::{archive, Encoder, Ffmpeg, Job as Encode, Kind, Made, Presets, Search};
use serde_json::Value;
use std::path::{Path, PathBuf};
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
    /// what the preset makes: one container file, or a folder of pictures that is zipped when the clip is done
    kind: Kind,
    /// the file's name in the Library's folder (a file preset's container, `render::file_name`; a sequence's zip,
    /// `render::master_name`)
    name: String,
    /// where the encoder writes: the file, or the sequence's folder
    file: PathBuf,
    /// where a sequence's folder is archived, beside the pictures (none for a file preset)
    zip: Option<PathBuf>,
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
                            let renders = crate::cache_dir().join("renders");
                            let (name, file, zip) = match preset.kind {
                                Kind::File => {
                                    let name = render::file_name(&slot.representation, run, &preset.container);
                                    let file = renders.join(&name);
                                    (name, file, None)
                                }
                                Kind::Sequence => {
                                    // the pictures go into a folder named for the zip they become
                                    let name = render::master_name(&slot.representation, run);
                                    let folder = name.strip_suffix(".zip").unwrap_or(&name).to_string();
                                    let zip = renders.join(&name);
                                    (name, renders.join(folder), Some(zip))
                                }
                            };
                            State::Drawing(Box::new(Drawing {
                                wanted,
                                clip: Some(clip),
                                stage: Box::default(),
                                read: None,
                                encoder: None,
                                kind: preset.kind,
                                name,
                                file,
                                zip,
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
/// name. A sequence preset is taken as well: its folder of pictures is zipped before it is uploaded (#1225 unit 10).
fn chosen(preset: &str) -> Result<deck_video::Preset, String> {
    Ok(Presets::builtin().get(preset)?.clone())
}

/// Removes what a run made: the one file, or the folder a sequence wrote its pictures into.
fn discard(kind: Kind, made: &Path) {
    match kind {
        Kind::File => {
            let _ = std::fs::remove_file(made);
        }
        Kind::Sequence => {
            let _ = std::fs::remove_dir_all(made);
        }
    }
}

/// After the encode: the one file that goes up. A file preset's file is read; a sequence's folder is archived into `zip`.
/// What the run made is removed either way, and a failure leaves neither the folder nor the zip behind.
fn after(kind: Kind, made: &Path, zip: Option<&Path>) -> Result<Vec<u8>, String> {
    let bytes = match kind {
        Kind::File => std::fs::read(made).map_err(|e| format!("Render: the made file cannot be read: {e}")),
        Kind::Sequence => match zip {
            Some(zip) => archive(made, zip).and_then(|_| std::fs::read(zip).map_err(|e| format!("Render: the master zip cannot be read: {e}"))),
            None => Err("Render: a sequence has no archive to make.".into()),
        },
    };
    discard(kind, made);
    if let (Kind::Sequence, Some(zip)) = (kind, zip) {
        let _ = std::fs::remove_file(zip);
    }
    bytes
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
        discard(d.kind, &d.file);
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
    // the last frame: the file is closed, and what it made becomes the one file that goes up
    let Some(encoder) = d.encoder.take() else { return give_up(d, "Render: no encoder ran.".into()) };
    let made = match encoder.finish() {
        Ok(made) => made,
        Err(why) => return give_up(d, why),
    };
    let bytes = match after(d.kind, &d.file, d.zip.as_deref()) {
        Ok(bytes) => bytes,
        Err(why) => return Some(State::Landing(Err(why), Vec::new())),
    };
    let Some(path) = (paint.upload_to)(&d.name) else {
        return Some(State::Landing(Err("Render: there is no Library folder to keep the video in.".into()), Vec::new()));
    };
    let api = Api::new(paint.api.into());
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(api.upload_asset(&path, &bytes));
    });
    let note = match d.kind {
        Kind::Sequence => format!(
            "{} frames at {} fps by {} ({}), preset {}, archived as {}",
            made.frames, made.fps, made.encoder, made.ffmpeg, made.preset, d.name
        ),
        Kind::File => format!("{} frames at {} fps by {} ({}), preset {}", made.frames, made.fps, made.encoder, made.ffmpeg, made.preset),
    };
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
        // #1225 unit 10: a sequence preset is taken too, and the drawing keeps its kind so the folder is zipped
        let master = chosen("master-png").unwrap();
        assert_eq!((master.kind, master.container.as_str()), (Kind::Sequence, "png"));
        // an unknown name fails by name, and the sentence lists the presets there are
        let why = chosen("no-such").unwrap_err();
        assert!(why.contains("No preset named no-such") && why.contains("share"), "{why}");
    }

    #[test]
    fn a_master_png_run_uploads_one_zip() {
        // the upload name ends in .zip: the folder of pictures becomes the one file the Library stores
        assert_eq!(render::master_name("render", 1), "render-render-1-master.zip");
        assert!(render::master_name("render", 1).ends_with(".zip"));
        assert_eq!(render::file_name("render", 1, "mp4"), "render-render-1.mp4", "a file preset still names its container");
    }

    /// a folder of its own for one test, emptied first
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("deck-editor-render-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// the entries named in a store-only zip's central directory
    fn entries(zip: &[u8]) -> Vec<String> {
        let eocd = zip.len() - 22;
        assert_eq!(&zip[eocd..eocd + 4], b"PK\x05\x06", "the archive ends with the central directory's record");
        let count = u16::from_le_bytes([zip[eocd + 10], zip[eocd + 11]]) as usize;
        let mut at = u32::from_le_bytes([zip[eocd + 16], zip[eocd + 17], zip[eocd + 18], zip[eocd + 19]]) as usize;
        let mut names = Vec::new();
        for _ in 0..count {
            assert_eq!(&zip[at..at + 4], b"PK\x01\x02", "a central directory entry");
            let len = u16::from_le_bytes([zip[at + 28], zip[at + 29]]) as usize;
            names.push(String::from_utf8(zip[at + 46..at + 46 + len].to_vec()).unwrap());
            at += 46 + len;
        }
        names
    }

    #[test]
    fn the_after_finish_step_reads_the_file_and_zips_the_folder() {
        let dir = scratch("after");
        // a file preset: its file is read, and gone
        let file = dir.join("clip.mp4");
        std::fs::write(&file, b"a video").unwrap();
        assert_eq!(after(Kind::File, &file, None).unwrap(), b"a video".to_vec());
        assert!(!file.exists(), "the made file is cleaned up");
        // a sequence preset: its folder becomes one zip of the pictures, and both are gone
        let folder = dir.join("master");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("frame-00000.png"), b"\x89PNG\r\n\x1a\none").unwrap();
        std::fs::write(folder.join("frame-00001.png"), b"\x89PNG\r\n\x1a\ntwo").unwrap();
        let zip = dir.join("master.zip");
        let bytes = after(Kind::Sequence, &folder, Some(&zip)).unwrap();
        assert_eq!(entries(&bytes), ["frame-00000.png", "frame-00001.png"], "the zip holds the pictures the encoder wrote");
        assert!(!folder.exists() && !zip.exists(), "what the run made is cleaned up");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failed_run_leaves_neither_folder_nor_zip() {
        let dir = scratch("failed");
        let folder = dir.join("empty");
        std::fs::create_dir_all(&folder).unwrap();
        let zip = dir.join("master.zip");
        let why = after(Kind::Sequence, &folder, Some(&zip)).unwrap_err();
        assert!(why.contains("empty"), "{why}");
        assert!(!folder.exists() && !zip.exists(), "a failed run leaves neither folder nor zip");
        let _ = std::fs::remove_dir_all(dir);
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
