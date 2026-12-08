//! Story's review of a scene's base (unification U8): what the Inspector lists of the shown scene's base changes,
//! and its answers written into the scene's row by scene_based.rs. The editor's drafts stand before the rows read
//! here, so a base's change marks the review at once.
use super::Stage;
use crate::scene_based::{self, answer_change, reviewed, Resolved};
use crate::scene_document::SceneDocument;
use deck_ui::story_editor::{ReviewAction, ReviewEdit, ReviewFate, ReviewRow, SceneReview, Story};
use serde_json::Value;

impl Stage {
    /// Writes the answers Story's review asks for and reads the listed changes again when a draft or a row changed;
    /// a scene whose rows are not read yet waits for them.
    pub fn sync_review(&mut self, story: &mut Story) {
        for edit in story.take_review_edits() {
            let row = self.review_applied(story, &edit);
            let keys_only = matches!(&edit.action, ReviewAction::Take { at } | ReviewAction::Keep { at } if at.first().is_some_and(|root| root == "curve"));
            if row.is_ok() && !keys_only {
                self.rebuild.insert(edit.scene.clone());
            }
            story.finish_review_edit(&edit, row);
        }
        let Some(id) = story.review_wanted(self.revision) else { return };
        let Ok((row, shown)) = self.drafted(story, &id) else { return };
        story.receive_review(id, self.revision, shown_review(&row, &shown));
    }

    /// the row with one review answer written in, or why the core refused it
    fn review_applied(&self, story: &Story, edit: &ReviewEdit) -> Result<Value, String> {
        let (mut row, shown) = self.drafted(story, &edit.scene)?;
        match &edit.action {
            ReviewAction::Take { at } => answer_change(&mut row, &shown, at, scene_based::ReviewAnswer::Take)?,
            ReviewAction::Keep { at } => answer_change(&mut row, &shown, at, scene_based::ReviewAnswer::Keep)?,
            ReviewAction::TakeAll => {
                for change in &shown.review {
                    // a removal is taken with the review (`reviewed`)
                    if change.fate != crate::follow::Fate::Taken && change.now.is_some() {
                        answer_change(&mut row, &shown, &change.at, scene_based::ReviewAnswer::Take)?;
                    }
                }
            }
            ReviewAction::Reviewed => {
                reviewed(&mut row, &shown)?;
            }
            ReviewAction::Follow { kind, mode } => {
                let Some(based) = row.based.as_mut().filter(|b| b.made_by.is_none()) else {
                    return Err(format!("{}: it follows no base", edit.scene));
                };
                based.follow.set(*kind, *mode);
                let problems = row.check();
                if !problems.is_empty() {
                    return Err(problems.join("; "));
                }
            }
        }
        let text = row.to_json().map_err(|why| why.to_string())?;
        serde_json::from_str(&text).map_err(|why| why.to_string())
    }
}

/// the row's review as the Inspector shows it
fn shown_review(row: &SceneDocument, shown: &Resolved) -> SceneReview {
    let based = scene_based::inherited_base(row);
    SceneReview {
        base: based.map(|b| b.on.clone()).unwrap_or_default(),
        seen: based.and_then(|b| b.seen),
        follow: based.map(|b| b.follow).unwrap_or_default(),
        changes: shown
            .review
            .iter()
            .map(|c| ReviewRow {
                at: c.at.clone(),
                kind: c.kind,
                fate: match c.fate {
                    crate::follow::Fate::Taken => ReviewFate::Taken,
                    crate::follow::Fate::Waiting => ReviewFate::Waiting,
                    crate::follow::Fate::NotTaken => ReviewFate::NotTaken,
                },
                was: c.was.clone(),
                now: c.now.clone(),
                said: None,
            })
            .collect(),
    }
}
