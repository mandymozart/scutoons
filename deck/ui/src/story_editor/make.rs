//! A scene made from the picked one, saved in the order that never leaves a chapter naming a scene that is not there: the
//! host saves the new row first (`take_make`, `finish_make`), then the chapter's draft names it (`place_made`). A made row
//! is kept until the server has a chapter that names it, so a refused or conflicting chapter save does not lose it.
use super::{ChapterKey, DraftTarget, Representation, Story};
use serde_json::Value;

/// a scene to make: where it was asked for, whatever is picked by the time it is saved
#[derive(Clone, Debug, PartialEq)]
pub struct MakeScene {
    pub chapter: ChapterKey,
    pub story_scene: String,
    /// the representation it is made from, and that one's scene row
    pub from: String,
    pub base: String,
    /// the row an earlier try may have saved without an answer
    pub tried: Option<String>,
}

/// a row the server has
#[derive(Clone, Debug)]
pub struct MadeScene {
    pub make: MakeScene,
    pub scene: String,
    /// the base as the row saw it
    pub base: Value,
    pub base_version: u64,
}

#[derive(Default)]
pub(super) struct Makes {
    asked: Option<MakeScene>,
    running: bool,
    failed: Vec<MakeScene>,
    made: Vec<MadeScene>,
}

impl Story {
    pub(super) fn scene_to_make(&self) -> Option<MakeScene> {
        let chapter = self.chapter.clone()?;
        let (scene, rep) = self.selection()?;
        let Representation::Scene { reference, .. } = rep else { return None };
        let base = reference.strip_prefix("scene:").filter(|id| !id.contains('@'))?;
        let busy = self.makes.asked.is_some()
            || self.makes.running
            || self.makes.made.iter().any(|made| made.make.chapter == chapter)
            || self.timeline_pending(&DraftTarget::Scene(base.into()));
        if busy || self.shot_key().is_some() || !self.timeline_editable(&DraftTarget::Chapter(chapter.clone())) {
            return None;
        }
        Some(MakeScene { story_scene: scene.id.clone(), from: rep.id().into(), base: base.into(), tried: None, chapter })
    }

    pub(super) fn make_scene(&mut self) {
        let Some(mut make) = self.scene_to_make() else { return };
        let same = |m: &MakeScene| (&m.chapter, &m.story_scene, &m.from, &m.base) == (&make.chapter, &make.story_scene, &make.from, &make.base);
        if let Some(i) = self.makes.failed.iter().position(same) {
            make = self.makes.failed.remove(i);
        }
        self.makes.asked = Some(make);
    }

    /// the scene asked for and its chapter as it stands: the host saves the row and answers with `finish_make`
    pub fn take_make(&mut self) -> Option<(MakeScene, Value)> {
        let make = self.makes.asked.take()?;
        let chapter = self.timeline_document(&DraftTarget::Chapter(make.chapter.clone()))?.clone();
        self.makes.running = true;
        self.status = Some("Making a scene…".into());
        Some((make, chapter))
    }

    pub fn finish_make(&mut self, result: Result<MadeScene, (Box<MakeScene>, String)>) {
        self.makes.running = false;
        self.status = None;
        match result {
            Ok(made) => self.makes.made.push(made),
            Err((make, why)) => {
                self.status = Some(why);
                if make.tried.is_some() {
                    self.makes.failed.push(*make);
                }
            }
        }
    }

    /// Every made row its chapter does not name yet goes into the chapter's draft as soon as that takes an edit, after a
    /// reload again. `derive` is the core's: the chapter with the row named, and the new representation's id.
    pub fn place_made(&mut self, derive: impl Fn(&Value, &MadeScene) -> Result<(Value, String), String>) {
        for made in std::mem::take(&mut self.makes.made) {
            let target = DraftTarget::Chapter(made.make.chapter.clone());
            if self.acknowledged(&target).is_some_and(|(doc, _)| names(doc, &made.scene)) {
                continue;
            }
            let Some(now) = self.timeline_document(&target) else {
                self.makes.made.push(made);
                continue;
            };
            if names(now, &made.scene) || !self.timeline_editable(&target) {
                self.makes.made.push(made);
                continue;
            }
            match derive(now, &made) {
                Ok((next, rep)) => {
                    let placed = self.edit_timeline(target, "Make a scene from a scene", |doc| {
                        *doc = next;
                        Some(())
                    });
                    if placed && self.still_at(&made.make) {
                        self.representation = Some(rep);
                    }
                    if placed {
                        self.makes.made.push(made);
                    }
                }
                Err(why) => self.status = Some(format!("scene:{} is saved, but {} does not take it: {why}", made.scene, made.make.chapter.address())),
            }
        }
    }

    fn still_at(&self, make: &MakeScene) -> bool {
        self.chapter.as_ref() == Some(&make.chapter)
            && self.scene.as_ref() == Some(&make.story_scene)
            && self.representation.as_ref() == Some(&make.from)
            && self.shot_key().is_none()
    }

    /// a fixture session's scene row: its document, when it has one
    pub fn fixture_scene(&self, id: &str) -> Option<&Value> {
        self.binding.fixture.as_ref()?["scenes"].get(format!("scene:{id}"))
    }

    pub fn save_fixture_scene(&mut self, id: &str, content: Value) {
        if let Some(fixture) = &mut self.binding.fixture {
            fixture["scenes"][format!("scene:{id}")] = content;
            self.binding.fixture_saved = true;
        }
    }
}

fn names(chapter: &Value, scene: &str) -> bool {
    let reference = format!("scene:{scene}");
    chapter["scenes"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|s| s["representations"].as_array().into_iter().flatten())
        .any(|rep| rep["ref"] == reference.as_str())
}
