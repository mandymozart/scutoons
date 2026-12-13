//! Render's live proof on story scene 26 signed in to a server (#1225 unit 12, `--gesture story,render-live`, no fixture:
//! `--api` and `SCUTOONS_TOKEN`; `--frames` as a ceiling, the run ends itself once accepted). Shot sb-26-1's picture slot
//! is an instance of the shipped Ink canvas and Frame's play makes its still; the scene's video slot is an instance of the
//! shipped Render canvas, its look set to Ink on the canvas, and its play makes the `share` video; the preset set to
//! `master-png` on the canvas and a second play makes the master zip. A slot that is missing or holds nothing is pointed
//! at the shipped canvas first, as the Library's pick of it would (`use_as_instance`). Each landed version is printed as
//! `Story render-live <what>: <work>`, so a check script finds the files the proof compares (frame 0 against the still).
use super::{mid, App, ChapterKey, InspectorPress, MouseButton, Pick, ShotKey, CHAPTER};
use crate::show;
use deck_spores::results::story::{self as result_story, driver};
use deck_spores::authoring::edit::Command;
use deck_spores::{builtin, registry, Hit};
use protocol::spore_network as sp;
use serde_json::{json, Value};

const SCENE: &str = "story-26";
const SHOT: &str = "sb-26-1";
const PICTURE: &str = "shots/sb-26-1/asset";
/// the video slot the run makes when the scene has none
const VIDEO: &str = "story-26-render";
/// frames a step waits for the server (a tree read, a save)
const WAIT: u64 = 900;
/// frames a play waits for its landed version (a clip is drawn, encoded and uploaded meanwhile)
const RUN_WAIT: u64 = 20_000;

/// the live run's step, the frame it began and the versions the open slot held when its play was pressed
static STEP: std::sync::Mutex<(usize, u64, usize)> = std::sync::Mutex::new((0, 0, 0));

impl App {
    pub(in crate::story) fn replay_story_render_live(&mut self) -> Result<(), String> {
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        let (step, since, before) = *STEP.lock().map_err(|e| e.to_string())?;
        if self.frames < since + 3 {
            return Ok(());
        }
        let tree = |app: &mut Self, pick: Pick| app.story_click(&pick, true, MouseButton::Left).is_ok();
        let mut versions = before;
        let done = match step {
            0 => tree(self, Pick::Toon("catpope".into())),
            1 => tree(self, Pick::Season(1)),
            2 => tree(self, Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap())),
            3 => tree(self, Pick::Scene(SCENE.into())),
            // the shot's picture: This shot into Frame in Ink, Frame's play, its still
            4 => self.frame_slot()?,
            5 => self.story_editor.story.open_shot_canvas(&ShotKey { scene: SCENE.into(), shot: SHOT.into() }),
            6 => self.press_play(PICTURE, &mut versions)?,
            7 => self.landed(PICTURE, before, "still")?,
            // the scene's video: the shipped Render canvas in Ink, `share` first
            8 => {
                self.story_editor.story.close_canvas();
                let video = video_slot(self.story_editor.story.canvas_doc().ok_or("No chapter draft")?);
                match video {
                    Some(_) => true,
                    None => self.render_slot(VIDEO, builtin::RENDER)?,
                }
            }
            9 => {
                let video = video_slot(self.story_editor.story.canvas_doc().ok_or("No chapter draft")?).ok_or("No video slot")?;
                tree(self, Pick::Representation(video))
            }
            10 => self.inspector_click(&InspectorPress::Canvas).is_ok(),
            11 => self.choose_text(builtin::FRAME_LOOK, "Ink")?,
            12 => self.press_play("", &mut versions)?,
            13 => self.landed("", before, "share")?,
            // the master: the preset on the canvas, a second play
            14 => self.choose_text(builtin::RENDER_PRESET, "master-png")?,
            15 => self.press_play("", &mut versions)?,
            16 => {
                let landed = self.landed("", before, "master-png")?;
                if landed {
                    println!("Story render-live accepted {CHAPTER} {SCENE}: {SHOT}'s still by Frame in Ink, the scene's video by Render in Ink as share and as master-png, each landed signed in");
                    // the run ends itself: the screenshot is the next frame, the last
                    self.args.frames = Some(self.frames + 2);
                }
                landed
            }
            _ => return Ok(()),
        };
        let wait = if matches!(step, 7 | 13 | 16) { RUN_WAIT } else { WAIT };
        if done {
            *STEP.lock().map_err(|e| e.to_string())? = (step + 1, self.frames, versions);
        } else if self.frames > since + wait {
            return Err(format!("Step {step} waited {wait} frames: {:?}", self.story_editor.story.status));
        }
        Ok(())
    }

    /// The slot `representation` (the scene's video slot made when missing) points at the shipped `canvas`, as a Library
    /// pick of it would, unless it does already. `true` once the chapter draft says so.
    fn render_slot(&mut self, representation: &str, canvas: &'static str) -> Result<bool, String> {
        let doc = self.story_editor.story.canvas_doc().ok_or("No chapter draft")?;
        let wanted = if representation == VIDEO { video_slot(doc).unwrap_or_else(|| VIDEO.into()) } else { representation.into() };
        if result_story::canvas(doc, SCENE, &wanted) == Some(canvas) {
            return Ok(true);
        }
        let (missing, base) = (scene_rep(doc, &wanted).is_none(), canon(doc).ok_or("The scene has no canon")?);
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        self.story_editor.story.edit_chapter("Render's live proof", move |doc| {
            if missing {
                let scene = doc["scenes"].as_array_mut()?.iter_mut().find(|s| s["id"] == SCENE)?;
                scene["representations"].as_array_mut()?.push(json!({ "id": wanted, "kind": "video", "ref": "", "based": { "on": base, "seen": 1 } }));
            }
            match result_story::use_as_instance(doc, SCENE, &wanted, canvas) {
                Ok(true) => Some(()),
                Ok(false) => None,
                Err(e) => {
                    *why_too.borrow_mut() = Some(e);
                    None
                }
            }
        });
        let why = why.borrow_mut().take();
        match why {
            Some(why) => Err(why),
            None => Ok(false),
        }
    }

    /// Shot sb-26-1's picture slot as its canvas's Weave, Add and Connect would make it (the shot-picture tests'
    /// "Frame alone to the pick"): a canvas of its own, This shot into Frame's scene, Frame in Ink into the pick, the
    /// play into Frame. `true` once the chapter draft holds it.
    fn frame_slot(&mut self) -> Result<bool, String> {
        let doc = self.story_editor.story.canvas_doc().ok_or("No chapter draft")?;
        if frame_wired(doc) {
            return Ok(true);
        }
        if result_story::canvas(doc, SCENE, PICTURE).is_some() {
            return Err(format!("{SHOT}'s picture holds {:?}, not Frame alone", result_story::canvas(doc, SCENE, PICTURE)));
        }
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        self.story_editor.story.edit_chapter("Render's live proof", move |doc| {
            let made = (|| -> Result<(), String> {
                result_story::weave_for_slot(doc, CHAPTER, SCENE, PICTURE)?;
                let canvas = result_story::canvas(doc, SCENE, PICTURE).ok_or("The weave made no canvas")?.to_string();
                let shipped = registry::candidates(&registry::Sources::default(), &registry::Place::Master);
                let mut add = |kind: &str, id: &str, at: (f64, f64)| -> Result<(), String> {
                    let candidate = shipped.iter().find(|c| c.id == kind).ok_or_else(|| format!("{kind} is not offered"))?;
                    let mut spore = builtin::candidate_spore(candidate, id, &canvas);
                    if let Some(look) = spore.interface.as_mut().and_then(|i| i.items.iter_mut().find(|item| item.id == builtin::FRAME_LOOK)) {
                        look.text = Some(builtin::INK.into());
                    }
                    let command = Command::Add { spore: Box::new(spore), at: sp::Point { x: at.0, y: at.1 }, join: None };
                    result_story::canvas_edit(doc, CHAPTER, SCENE, PICTURE, &command).map(|_| ())
                };
                add("wildcard:shot", "shot", (0.0, 8.0))?;
                add(builtin::FRAME, "frame", (22.0, 2.0))?;
                let end = |(spore, port): (&str, &str)| sp::End { spore: spore.into(), port: port.into() };
                for (from, to) in [(("by-hand", "events"), ("frame", "start")), (("shot", "out"), ("frame", "scene")), (("frame", "out"), ("pick", deck_spores::results::pick::TAKES))] {
                    result_story::canvas_edit(doc, CHAPTER, SCENE, PICTURE, &Command::Connect { from: end(from), to: end(to) })?;
                }
                Ok(())
            })();
            match made {
                Ok(()) => Some(()),
                Err(e) => {
                    *why_too.borrow_mut() = Some(e);
                    None
                }
            }
        });
        let why = why.borrow_mut().take();
        match why {
            Some(why) => Err(why),
            None => Ok(false),
        }
    }

    /// The open canvas's play (its "by hand" event), once it is drawn; `versions` = what the slot held before.
    fn press_play(&mut self, representation: &str, versions: &mut usize) -> Result<bool, String> {
        let Some(view) = self.open_view(representation)? else { return Ok(false) };
        if view.running.is_some() {
            return Err(format!("A run is open on {} before the play", view.representation));
        }
        let hits = &self.story_editor.canvas.host.hits;
        let Some(play) = hits.iter().find(|(_, hit)| matches!(hit, Hit::Play(_))).map(|(r, _)| *r) else { return Ok(false) };
        *versions = view.versions.len();
        self.replay_story_click(mid(play), MouseButton::Left);
        Ok(true)
    }

    /// Whether the run the play started has landed: no run open and one version more. A failed one ends the proof with
    /// its sentence; a landed one is printed with its file.
    fn landed(&mut self, representation: &str, before: usize, what: &str) -> Result<bool, String> {
        let Some(view) = self.open_view(representation)? else { return Ok(false) };
        if view.running.is_some() || view.versions.len() <= before {
            return Ok(false);
        }
        let newest = view.versions.iter().max_by_key(|v| (v.run, v.take)).ok_or("No version")?;
        let work = newest.result.artifact().map(|a| a.work.clone()).ok_or_else(|| format!("{what} failed: {:?}", newest.result))?;
        let fits = match what {
            "still" => work.starts_with("image:"),
            "master-png" => work.starts_with("video:") && work.ends_with("-master.zip"),
            _ => work.starts_with("video:") && work.ends_with(".mp4"),
        };
        if !fits {
            return Err(format!("{what} landed as {work}"));
        }
        let tools = self.landed_tools(&view.representation, newest.run);
        println!("Story render-live {what}: run {} {work}{tools}", newest.run);
        Ok(true)
    }

    /// the tools the landed item names, as `; tools a b, c` (empty when it names none)
    fn landed_tools(&self, representation: &str, run: u32) -> String {
        let Some(doc) = self.story_editor.story.canvas_doc() else { return String::new() };
        let Ok(Some(results)) = result_story::results(doc, CHAPTER, SCENE, representation) else { return String::new() };
        let tools: Vec<String> = results
            .items()
            .iter()
            .filter(|item| item.id.run == run)
            .flat_map(|item| item.tools.iter().map(|t| format!("{} {}", t.name, t.version).trim().to_string()))
            .collect();
        if tools.is_empty() { String::new() } else { format!("; tools {}", tools.join(", ")) }
    }

    /// The open canvas's slot as the core reads it, when it is the one wanted (`""` = the scene's video slot).
    fn open_view(&self, representation: &str) -> Result<Option<driver::View>, String> {
        let Some(slot) = self.story_editor.story.canvas_slot() else { return Ok(None) };
        let doc = self.story_editor.story.canvas_doc().ok_or("No chapter draft")?;
        let wanted = if representation.is_empty() { video_slot(doc).ok_or("No video slot")? } else { representation.to_string() };
        if slot.scene != SCENE || slot.representation != wanted || self.story_editor.canvas.host.drawn.is_none() {
            return Ok(None);
        }
        driver::view(doc, CHAPTER, SCENE, &wanted).map(Some)
    }

    /// Render's text item `item` set from its menu row `label` by two presses on the canvas; `true` once the core's
    /// wanted run would carry it (checked at the play) – here once the row was pressed.
    fn choose_text(&mut self, item: &str, label: &str) -> Result<bool, String> {
        let rows = self.story_editor.canvas.menu_rows();
        if let Some((row, _)) = rows.iter().find(|(_, words)| words == label) {
            self.replay_story_click(mid(*row), MouseButton::Left);
            return Ok(true);
        }
        if self.open_view("")?.is_none() {
            return Ok(false);
        }
        if rows.is_empty() {
            let at = self.story_editor.canvas.point_on_text(builtin::RENDER_SPORE, item).ok_or_else(|| format!("Render's {item} text was not drawn"))?;
            self.replay_story_click(at, MouseButton::Left);
            return Ok(false);
        }
        Err(format!("Render's {item} menu offers no {label}: {rows:?}"))
    }
}

/// the scene's video slot on the shipped Render canvas, or one that holds nothing yet
fn video_slot(doc: &Value) -> Option<String> {
    let scene = doc.get("scenes")?.as_array()?.iter().find(|s| s["id"] == SCENE)?;
    let reps = scene.get("representations")?.as_array()?;
    let video = |rep: &&Value| rep["kind"] == "video";
    reps.iter()
        .filter(video)
        .find(|rep| rep["ref"] == builtin::RENDER)
        .or_else(|| reps.iter().filter(video).find(|rep| rep["id"] == VIDEO))
        .and_then(|rep| rep["id"].as_str())
        .map(str::to_string)
}

/// whether shot sb-26-1's picture holds Frame fed by This shot
fn frame_wired(doc: &Value) -> bool {
    result_story::use_canvas(doc, SCENE, PICTURE).ok().flatten().is_some_and(|read| {
        read.spores.iter().any(|s| s.id == "frame") && read.threads.iter().any(|t| t.from.spore == "shot" && t.to.spore == "frame")
    })
}

fn scene_rep<'a>(doc: &'a Value, id: &str) -> Option<&'a Value> {
    if id.starts_with("shots/") {
        return doc.get("scenes")?.as_array()?.iter().find(|s| s["id"] == SCENE);
    }
    let scene = doc.get("scenes")?.as_array()?.iter().find(|s| s["id"] == SCENE)?;
    scene.get("representations")?.as_array()?.iter().find(|rep| rep["id"] == id)
}

/// the scene's canon (its blocking), the base a new video slot is made on
fn canon(doc: &Value) -> Option<String> {
    let scene = doc.get("scenes")?.as_array()?.iter().find(|s| s["id"] == SCENE)?;
    scene.get("canon")?.as_str().map(str::to_string)
}
