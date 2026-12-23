use super::{ChapterKey, Story};
#[cfg(not(target_arch = "wasm32"))]
use super::Read;
use deck_story::story::StoryChapter;
use serde_json::Value;
use std::collections::BTreeMap;

#[cfg(not(target_arch = "wasm32"))]
mod keys;
#[cfg(not(target_arch = "wasm32"))]
pub use keys::{AddedEntity, KeyChange, KeyEdit, KeyField, KeyLayer, SceneKeys};
mod review;
pub use review::{ReviewAction, ReviewEdit, ReviewFate, ReviewRow, ReviewSaid, SceneReview};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DraftTarget {
    Chapter(ChapterKey),
    Scene(String),
}

impl DraftTarget {
    /// the read that reloads this draft; scene drafts are read by the native host only
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(&self) -> Read {
        match self {
            Self::Chapter(key) => Read::Chapter(key.clone()),
            Self::Scene(id) => Read::Scene(id.clone()),
        }
    }
}

pub struct TimelineSave {
    pub target: DraftTarget,
    pub base: u64,
    pub content: Value,
    pub message: &'static str,
}

pub enum TimelineSaveError {
    Conflict { latest: Option<u64> },
    Failed(String),
}

#[derive(Default)]
pub(super) struct Edits {
    scene_drafts: BTreeMap<String, (Value, u64)>,
    pending: BTreeMap<DraftTarget, Pending>,
    #[cfg(not(target_arch = "wasm32"))]
    keys: keys::Held,
    review: review::Held,
}

struct Pending {
    proposal: Value,
    message: &'static str,
    in_flight: bool,
    error: Option<TimelineSaveError>,
}

impl Story {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn timeline_needs_reload(&self, read: &Read) -> bool {
        let target = match read {
            Read::Chapter(key) => DraftTarget::Chapter(key.clone()),
            Read::Scene(id) => DraftTarget::Scene(id.clone()),
            _ => return false,
        };
        matches!(self.timeline_error(&target), Some((_, true)))
    }

    pub fn receive_scene_draft(
        &mut self,
        id: &str,
        data: Value,
        version: u64,
    ) -> Result<bool, String> {
        if data["id"] != id || data["format"] != 2 {
            return Err(format!("scene:{id} returned a different scene"));
        }
        let target = DraftTarget::Scene(id.into());
        if !self.accept_timeline_read(&target, Some(version)) {
            return Ok(false);
        }
        self.edits.scene_drafts.insert(id.into(), (data, version));
        #[cfg(not(target_arch = "wasm32"))]
        self.edits.keys.changed();
        self.edits.review.changed();
        Ok(true)
    }

    pub(super) fn accept_timeline_read(
        &mut self,
        target: &DraftTarget,
        version: Option<u64>,
    ) -> bool {
        if self
            .acknowledged(target)
            .is_some_and(|(_, held)| version.is_none_or(|v| v < held))
        {
            return false;
        }
        if let Some(pending) = self.edits.pending.get(target) {
            if !matches!(pending.error, Some(TimelineSaveError::Conflict { latest })
                if latest.is_none_or(|id| version.is_some_and(|v| v >= id)))
            {
                return false;
            }
            self.edits.pending.remove(target);
        }
        true
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn chapter_draft_version(&self, key: &ChapterKey) -> Option<u64> {
        self.acknowledged(&DraftTarget::Chapter(key.clone())).map(|(_, version)| version)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn chapter_history_settled(&self, key: &ChapterKey) -> bool {
        !self.timeline_pending(&DraftTarget::Chapter(key.clone())) && self.camera_draft_available(key)
    }

    /// The held draft version of a scene (`scene:<id>`), as the server last stamped it – a base's
    /// "is at v\u{2026}" for the canvas's review mark (#1154, TRANSFORMS §5).
    pub fn scene_draft_version(&self, id: &str) -> Option<u64> {
        self.edits.scene_drafts.get(id).map(|(_, version)| *version)
    }

    pub(super) fn acknowledged(&self, target: &DraftTarget) -> Option<(&Value, u64)> {
        match target {
            DraftTarget::Chapter(key) => {
                let (doc, version) = self.binding.drafts.get(key)?;
                Some((doc, (*version)?))
            }
            DraftTarget::Scene(id) => self
                .edits
                .scene_drafts
                .get(id)
                .map(|(doc, version)| (doc, *version)),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn timeline_pending(&self, target: &DraftTarget) -> bool {
        self.edits.pending.contains_key(target)
    }

    pub(super) fn timeline_document(&self, target: &DraftTarget) -> Option<&Value> {
        let (held, _) = self.acknowledged(target)?;
        Some(self.edits.pending.get(target).map_or(held, |p| &p.proposal))
    }

    #[cfg(target_arch = "wasm32")]
    fn scene_keys(&self, _: &str) -> Option<()> {
        None
    }

    /// a scene based on another is edited through the core (`KeyEdit`, `ReviewEdit`), so once its keys or its
    /// review are read
    pub(super) fn timeline_editable(&self, target: &DraftTarget) -> bool {
        self.acknowledged(target).is_some()
            && self
                .edits
                .pending
                .get(target)
                .is_none_or(|p| p.error.is_none())
            && match target {
                DraftTarget::Chapter(key) => self.camera_draft_available(key),
                DraftTarget::Scene(id) => self
                    .timeline_document(target)
                    .is_some_and(|doc| doc["based"].is_null() || self.scene_keys(id).is_some() || self.scene_review(id).is_some()),
            }
    }

    pub(super) fn edit_timeline(
        &mut self,
        target: DraftTarget,
        message: &'static str,
        edit: impl FnOnce(&mut Value) -> Option<()>,
    ) -> bool {
        if !self.timeline_editable(&target) {
            return false;
        }
        let Some(before) = self.timeline_document(&target) else {
            return false;
        };
        let mut proposal = before.clone();
        if edit(&mut proposal).is_none() || proposal == *before {
            return false;
        }
        if let (DraftTarget::Scene(_), Some((held, _))) = (&target, self.acknowledged(&target)) {
            restamp(held, &mut proposal);
        }
        if let DraftTarget::Chapter(key) = &target {
            match StoryChapter::read(&proposal) {
                Ok(chapter) => {
                    self.chapters.insert(key.clone(), chapter);
                }
                Err(problems) => {
                    self.status = Some(problems.join("\n"));
                    return false;
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.edits.keys.changed();
        self.edits.review.changed();
        let in_flight = self.edits.pending.get(&target).is_some_and(|p| p.in_flight);
        self.edits.pending.insert(
            target,
            Pending {
                proposal,
                message,
                in_flight,
                error: None,
            },
        );
        true
    }

    pub fn take_timeline_saves(&mut self) -> Vec<TimelineSave> {
        let candidates: Vec<_> = self
            .edits
            .pending
            .iter()
            .filter(|(_, pending)| !pending.in_flight && pending.error.is_none())
            .map(|(target, _)| target.clone())
            .collect();
        let mut saves = Vec::new();
        for target in candidates {
            let Some((held, base)) = self.acknowledged(&target) else {
                continue;
            };
            if *held == self.edits.pending[&target].proposal {
                self.edits.pending.remove(&target);
                continue;
            }
            let held = matches!(target, DraftTarget::Scene(_)).then(|| held.clone());
            let pending = self.edits.pending.get_mut(&target).expect("pending save");
            if let Some(held) = held {
                restamp(&held, &mut pending.proposal);
            }
            pending.in_flight = true;
            saves.push(TimelineSave {
                target,
                base,
                content: pending.proposal.clone(),
                message: pending.message,
            });
        }
        saves
    }

    pub fn finish_timeline_save(
        &mut self,
        save: TimelineSave,
        result: Result<u64, TimelineSaveError>,
    ) {
        let Some(pending) = self.edits.pending.get_mut(&save.target) else {
            return;
        };
        pending.in_flight = false;
        match result {
            Ok(version) => {
                if pending.proposal == save.content {
                    self.edits.pending.remove(&save.target);
                }
                match save.target {
                    DraftTarget::Chapter(key) => {
                        self.binding
                            .drafts
                            .insert(key, (save.content, Some(version)));
                    }
                    DraftTarget::Scene(id) => {
                        self.edits.scene_drafts.insert(id, (save.content, version));
                    }
                }
            }
            Err(error) => pending.error = Some(error),
        }
    }

    /// the scene rows it saved
    pub fn finish_fixture_timeline_saves(&mut self) -> Vec<(String, Value)> {
        let mut scenes = Vec::new();
        if self.binding.fixture.is_none() {
            return scenes;
        }
        for save in self.take_timeline_saves() {
            let fixture = self.binding.fixture.as_mut().expect("fixture");
            match &save.target {
                DraftTarget::Chapter(key) => {
                    fixture["chapters"][key.address()] = save.content.clone()
                }
                DraftTarget::Scene(id) => {
                    fixture["scenes"][format!("scene:{id}")] = save.content.clone();
                    scenes.push((id.clone(), save.content.clone()));
                }
            }
            self.binding.fixture_saved = true;
            let version = save.base + 1;
            self.finish_timeline_save(save, Ok(version));
        }
        scenes
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn timeline_error(&self, target: &DraftTarget) -> Option<(&str, bool)> {
        match self.edits.pending.get(target)?.error.as_ref()? {
            TimelineSaveError::Conflict { .. } => Some(("A newer draft was saved", true)),
            TimelineSaveError::Failed(why) => Some((why, false)),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn retry_timeline_save(&mut self, target: &DraftTarget) {
        if let Some(pending) = self.edits.pending.get_mut(target) {
            if matches!(pending.error, Some(TimelineSaveError::Failed(_))) {
                pending.error = None;
            }
        }
    }
}

/// The `version` the server will stamp on a scene row saved over `held`: one up when anything changed. What is based on
/// it sees a newer base at once, not only when the row is read again.
fn restamp(held: &Value, row: &mut Value) {
    let Some(version) = held["version"].as_u64() else { return };
    row["version"] = version.into();
    if *row != *held {
        row["version"] = (version + 1).into();
    }
}
