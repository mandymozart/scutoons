//! The review of a scene row's base (unification U8): the base's changes since `seen`, each with its fate by the
//! row's follow setting, and the answers an Inspector press asks for. What a change is and what an answer writes is
//! the core's (deck-space scene_based.rs), which this crate cannot call: the host reads the shown scene for
//! `review_wanted` and answers each `ReviewEdit` with the row as the core wrote it.
use super::{DraftTarget, Story};
use deck_story::story::{Follow, FollowKind, FollowMode, Representation};
use serde_json::Value;

/// What became of one listed change of the base, by the setting for its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewFate {
    /// take: applied
    Taken,
    /// ask: held back until the review answers it
    Waiting,
    /// never: held back, listed
    NotTaken,
}

/// One change of the base listed in the review: where, its kind, what it was and what it is now.
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewRow {
    /// where, from the document's top (the overwrite path's shape)
    pub at: Vec<String>,
    pub kind: FollowKind,
    pub fate: ReviewFate,
    /// none: not there at `seen`
    pub was: Option<Value>,
    /// none: gone since
    pub now: Option<Value>,
    /// a canvas master's change in the core's words; none: the kind and the path say it
    pub said: Option<ReviewSaid>,
}

/// A change in words: what happened, where, and the overwrite that lies there.
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewSaid {
    pub what: &'static str,
    pub place: String,
    pub yours: Option<Value>,
}

/// A scene row's review as the Inspector shows it: the base, what follows of it per kind, and every change since
/// `seen` with its fate.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneReview {
    /// the base scene's id
    pub base: String,
    /// the base's version the row last took or reviewed
    pub seen: Option<u32>,
    /// the setting per kind
    pub follow: Follow,
    pub changes: Vec<ReviewRow>,
}

/// What an Inspector press asks a scene row's review to do; the host writes it through the core.
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewEdit {
    /// the scene row's id
    pub scene: String,
    /// the save's history line
    pub message: &'static str,
    pub action: ReviewAction,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReviewAction {
    /// bring one change of the base over – "take", and "take once" for a kind set to never
    Take { at: Vec<String> },
    /// keep what the row reads there – a taken one undone, a waiting or held-back one kept out
    Keep { at: Vec<String> },
    /// every waiting change of the base taken at once
    TakeAll,
    /// the review closes: what is not taken stays as the row reads it, `seen` moves up
    Reviewed,
    /// the follow setting of one kind
    Follow { kind: FollowKind, mode: FollowMode },
}

/// what the review was read from: the scene, the drafts' revision here and the host's of its own rows
type Source = (String, u64, u64);

#[derive(Default)]
pub(super) struct Held {
    /// counts the drafts' changes
    revision: u64,
    read: Option<(Source, SceneReview)>,
    asked: Vec<ReviewEdit>,
    /// the listed change whose before/after the Inspector shows
    picked: Option<Vec<String>>,
}

impl Held {
    pub(super) fn changed(&mut self) {
        self.revision += 1;
    }
}

impl Story {
    /// The scene row the Inspector's review is about: the shown representation's `scene:` row with a `based` it
    /// inherits (a made scene's base is provenance, not followed).
    pub(in crate::story_editor) fn review_target(&self) -> Option<String> {
        let (_, Representation::Scene { reference, .. }) = self.selection()? else { return None };
        let id = reference.strip_prefix("scene:").filter(|id| !id.contains('@'))?;
        let doc = self.timeline_document(&DraftTarget::Scene(id.into()))?;
        (doc["based"].is_object() && doc["based"]["made_by"].is_null()).then(|| id.to_string())
    }

    /// The scene whose review the host reads again: the shown one when its drafts or the host's rows changed, or
    /// none was read yet.
    pub fn review_wanted(&self, rows: u64) -> Option<String> {
        let id = self.review_target()?;
        let held = self.edits.review.read.as_ref();
        held.is_none_or(|((scene, drafts, read), _)| (scene, *drafts, *read) != (&id, self.edits.review.revision, rows))
            .then_some(id)
    }

    /// the review the host read for a scene
    pub fn receive_review(&mut self, scene: String, rows: u64, review: SceneReview) {
        let held = &mut self.edits.review;
        if held.read.as_ref().map(|((id, ..), _)| id) != Some(&scene) {
            held.picked = None;
        }
        held.read = Some(((scene, held.revision, rows), review));
        if held
            .picked
            .as_ref()
            .is_some_and(|at| !held.read.as_ref().is_some_and(|(_, r)| r.changes.iter().any(|c| c.at == *at)))
        {
            held.picked = None;
        }
    }

    /// the scene row's review as the host last read it
    pub(in crate::story_editor) fn scene_review(&self, id: &str) -> Option<&SceneReview> {
        let ((scene, ..), review) = self.edits.review.read.as_ref()?;
        (scene == id).then_some(review)
    }

    /// the listed change the before/after rows show
    pub(in crate::story_editor) fn review_picked(&self) -> Option<&[String]> {
        self.edits.review.picked.as_deref()
    }

    /// a listed change picked for the before/after rows; picking it again lets it go
    pub(in crate::story_editor) fn pick_review_change(&mut self, at: &[String]) {
        let target = self.review_target();
        let held = &mut self.edits.review;
        let Some(((scene, ..), review)) = &held.read else { return };
        if target.as_deref() != Some(scene.as_str()) || !review.changes.iter().any(|c| c.at == at) {
            return;
        }
        held.picked = if held.picked.as_deref() == Some(at) { None } else { Some(at.to_vec()) };
    }

    pub(in crate::story_editor) fn ask_review_edit(&mut self, edit: ReviewEdit) {
        self.edits.review.asked.push(edit);
    }

    /// the answers the Inspector's presses asked for; the host writes each into the row through the core and calls
    /// `finish_review_edit` with what it wrote (or why it would not)
    pub fn take_review_edits(&mut self) -> Vec<ReviewEdit> {
        std::mem::take(&mut self.edits.review.asked)
    }

    /// the row as the core wrote the answer into it, or why it did not
    pub fn finish_review_edit(&mut self, edit: &ReviewEdit, result: Result<Value, String>) {
        match result {
            Ok(row) => {
                let scene = edit.scene.clone();
                self.edit_timeline(DraftTarget::Scene(scene), edit.message, move |doc| {
                    *doc = row;
                    Some(())
                });
            }
            Err(why) => self.status = Some(why),
        }
    }
}
