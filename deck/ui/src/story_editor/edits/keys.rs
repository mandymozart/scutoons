//! A scene's keys over its base's. Which key is taken, overwritten, own or marked, and what an edit writes into the row,
//! is the core's (deck-space scene_keys.rs), which this crate cannot call: the host reads the picked scene for
//! `keys_wanted` and answers each `KeyEdit` with the row as the core wrote it.
use super::{DraftTarget, Story};
use deck_core::curve::Curve;
use deck_core::units::Unit;
use deck_kit::editor::timeline::KeyStyle;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// A scene's curves as they play, read from the drafts held here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneKeys {
    pub curves: BTreeMap<String, KeyLayer>,
    /// each camera shot's distance, the value its curve starts from
    pub distances: BTreeMap<String, f64>,
    /// the scene this one is based on, and that one's curves now
    pub base: Option<(String, BTreeMap<String, Curve>)>,
    /// the entities this scene adds to its base's
    pub added: Vec<AddedEntity>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AddedEntity {
    pub name: String,
    /// the fields a curve plays, by address
    pub fields: Vec<(String, KeyField)>,
}

/// a field's value without keys, and what it is in
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyField {
    pub value: f64,
    pub unit: Option<Unit>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyLayer {
    pub curve: Curve,
    /// the base's curve now
    pub base: Option<Curve>,
    /// of an entity this scene adds to its base's
    pub added: bool,
    pub styles: BTreeMap<u32, KeyStyle>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyEdit {
    pub scene: String,
    pub field: String,
    pub change: KeyChange,
}

#[derive(Clone, Debug, PartialEq)]
pub enum KeyChange {
    Curve(Curve),
    /// a marked key answered: take the base's, or keep mine
    Mark { key: u32, take: bool },
}

/// what the keys were read from: the scene, the drafts' revision here and the host's of its own rows
type Source = (String, u64, u64);

#[derive(Default)]
pub(super) struct Held {
    /// counts the drafts' changes
    revision: u64,
    read: Option<(Source, SceneKeys)>,
    asked: Vec<KeyEdit>,
    /// the scene whose base's keys are shown in place of its own
    of_base: Option<String>,
    /// fields chosen to be keyed, by scene; each has its lane before its first key
    started: BTreeSet<(String, String)>,
}

impl Held {
    pub(super) fn changed(&mut self) {
        self.revision += 1;
    }
}

impl Story {
    /// a scene's draft as it stands here, with what is not saved yet
    pub fn scene_draft(&self, id: &str) -> Option<&Value> {
        self.timeline_document(&DraftTarget::Scene(id.into()))
    }

    /// The scene on the timeline when its keys are not read yet, or a draft or one of the host's rows (`rows`) changed.
    pub fn keys_wanted(&self, rows: u64) -> Option<String> {
        let DraftTarget::Scene(id) = self.curve_target()? else { return None };
        let held = self.edits.keys.read.as_ref();
        held.is_none_or(|((scene, drafts, read), _)| (scene, *drafts, *read) != (&id, self.edits.keys.revision, rows)).then_some(id)
    }

    pub fn receive_keys(&mut self, scene: String, rows: u64, keys: SceneKeys) {
        self.edits.keys.read = Some(((scene, self.edits.keys.revision, rows), keys));
    }

    pub(in crate::story_editor) fn scene_keys(&self, id: &str) -> Option<&SceneKeys> {
        let ((scene, ..), keys) = self.edits.keys.read.as_ref()?;
        (scene == id).then_some(keys)
    }

    pub(in crate::story_editor) fn ask_key_edit(&mut self, edit: KeyEdit) {
        self.edits.keys.asked.push(edit);
    }

    /// whether the timeline shows the keys of `scene`'s base
    pub(in crate::story_editor) fn shows_base(&self, scene: &str) -> bool {
        self.edits.keys.of_base.as_deref() == Some(scene)
    }

    pub(in crate::story_editor) fn show_base(&mut self, scene: &str, base: bool) {
        self.edits.keys.of_base = base.then(|| scene.into());
    }

    /// a lane for a field of the scene on the timeline, ready for its first key
    pub(in crate::story_editor) fn start_keys(&mut self, field: String) {
        if let Some(DraftTarget::Scene(id)) = self.curve_target() {
            self.edits.keys.started.insert((id, field));
        }
    }

    pub(in crate::story_editor) fn keys_started(&self, scene: &str, field: &str) -> bool {
        self.edits.keys.started.contains(&(scene.into(), field.into()))
    }

    pub fn take_key_edits(&mut self) -> Vec<KeyEdit> {
        std::mem::take(&mut self.edits.keys.asked)
    }

    /// the row as the core wrote the edit into it, or why it did not
    pub fn finish_key_edit(&mut self, scene: &str, result: Result<Value, String>) {
        match result {
            Ok(row) => {
                self.edit_timeline(DraftTarget::Scene(scene.into()), "Edit Story keys", |doc| {
                    *doc = row;
                    Some(())
                });
            }
            Err(why) => self.status = Some(why),
        }
    }
}
