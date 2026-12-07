//! Story's keys over a base: what the timeline and the Inspector show of the picked scene, and its edits written into the
//! scene's row by scene_keys.rs and scene_review.rs. The editor's drafts stand before the rows read here, so a base's key
//! changed in Story marks at once.
use super::{scene_ref, Stage, Waiting};
use crate::published::SceneRef;
use crate::scene_based::{self, Clear, Marked, Resolved};
use crate::scene_document::SceneDocument;
use crate::scene_keys::{self, Held};
use crate::{scene_fields, scene_review};
use deck_kit::editor::timeline::KeyStyle;
use deck_ui::story_editor::{AddedEntity, KeyField, KeyLayer, MarkedChange, SceneBase, SceneChange, SceneEdit, SceneKeys, Story};
use serde_json::Value;

impl Stage {
    /// Writes the edits Story asks for and reads the keys on its timeline again when a row changed; the shown scene plays
    /// them. A scene whose rows are not read yet waits for them.
    pub fn sync_keys(&mut self, story: &mut Story) {
        for edit in story.take_scene_edits() {
            let row = self.edited(story, &edit);
            if row.is_ok() && moves_more_than_keys(&edit.change) {
                self.rebuild.insert(edit.scene.clone());
            }
            story.finish_scene_edit(&edit.scene, row);
        }
        let Some(id) = story.keys_wanted(self.revision) else { return };
        let Ok((row, shown)) = self.drafted(story, &id) else { return };
        let keys = shown_keys(&row, &shown);
        if self.selected.as_deref().and_then(|s| s.strip_prefix("scene:")) == Some(id.as_str()) {
            match &mut self.frame {
                Some(Ok(frame)) => frame.set_curves(shown.doc.curves),
                Some(Err(_)) => {}
                None => return,
            }
        }
        story.receive_keys(id, self.revision, keys);
    }

    fn drafted(&self, story: &Story, id: &str) -> Result<(SceneDocument, Resolved), String> {
        let waiting = |why| match why {
            Waiting::Read(_) => format!("scene:{id} is still loading"),
            Waiting::Error(why) => why,
        };
        let draft = |id: &str| story.scene_draft(id);
        let root: SceneRef = scene_ref(&format!("scene:{id}")).map_err(waiting)?;
        let row = self.document(&root, &draft).map_err(waiting)?;
        Ok((row, self.resolved(&root, &draft).map_err(waiting)?))
    }

    fn edited(&self, story: &Story, edit: &SceneEdit) -> Result<Value, String> {
        let (mut row, shown) = self.drafted(story, &edit.scene)?;
        let how = |take| if take { Clear::TakeBase } else { Clear::KeepMine };
        let done = match &edit.change {
            SceneChange::Curve { field, curve } => scene_keys::edit_curve(&mut row, &shown, field, curve).map(|()| true)?,
            SceneChange::KeyMark { field, key, take } => scene_keys::clear_key_mark(&mut row, &shown, field, *key, how(*take)),
            SceneChange::Mark { at, take } => scene_based::clear_mark(&mut row, &shown, at, how(*take)),
            SceneChange::Follow { kind, mode } => scene_review::set_follow(&mut row, &shown, *kind, *mode),
            SceneChange::Answer { at, take } => scene_review::answer(&mut row, &shown, at, *take),
            SceneChange::AnswerWaiting(take) => scene_review::answer_waiting(&mut row, &shown, *take),
        };
        if !done {
            return Err("The base has changed here again: look once more".into());
        }
        let text = row.to_json().map_err(|why| why.to_string())?;
        serde_json::from_str(&text).map_err(|why| why.to_string())
    }
}

/// whether a change can move what the shown scene is built from, not its curves alone
fn moves_more_than_keys(change: &SceneChange) -> bool {
    match change {
        SceneChange::Curve { .. } | SceneChange::KeyMark { .. } => false,
        SceneChange::Mark { at, .. } | SceneChange::Answer { at, .. } => at.first().is_none_or(|root| root != "curve"),
        SceneChange::Follow { .. } | SceneChange::AnswerWaiting(_) => true,
    }
}

fn shown_keys(row: &SceneDocument, shown: &Resolved) -> SceneKeys {
    let curves = shown.doc.curves.iter().map(|(field, curve)| {
        let styles = shown.keys.iter().filter(|key| key.field == *field);
        let layer = KeyLayer {
            curve: curve.clone(),
            base: shown.base_curve(field),
            added: shown.base.is_some() && scene_keys::is_own(row, field),
            styles: styles.map(|key| (key.id, KeyStyle { hollow: key.held == Held::Taken, marked: key.mark.is_some() })).collect(),
        };
        (field.clone(), layer)
    });
    let cameras = shown.doc.camera.iter().flat_map(|camera| &camera.shots);
    SceneKeys {
        curves: curves.collect(),
        distances: cameras.map(|shot| (shot.id.clone(), scene_fields::as_written(shot.distance))).collect(),
        base_curves: shown.base_curves(),
        added: if shown.base.is_some() { added(row) } else { Vec::new() },
        base: shown.base.as_ref().and(row.based.as_ref()).map(|based| SceneBase {
            on: based.on.clone(),
            follow: based.follow,
            review: shown.review.clone(),
            marks: marks(row, shown),
        }),
    }
}

/// the row's own entities and the fields a curve plays
fn added(row: &SceneDocument) -> Vec<AddedEntity> {
    let holders = row.holders.iter().map(|h| ("holder", &h.id));
    let nodes = row.nodes.iter().map(|n| ("node", &n.id));
    let shots = row.camera.iter().flat_map(|c| &c.shots).map(|s| ("camera shot", &s.id));
    let fields = |list, id| scene_fields::of(row, list, id).into_iter().map(|f| (f.address, KeyField { value: f.value, unit: f.unit })).collect();
    holders.chain(nodes).chain(shots).map(|(list, id)| AddedEntity { name: id.clone(), fields: fields(list, id) }).collect()
}

fn marks(row: &SceneDocument, shown: &Resolved) -> Vec<MarkedChange> {
    let marks = shown.marks.iter().filter(|mark| mark.scene == row.id);
    marks
        .filter_map(|mark| {
            let mine = row.overwrites.iter().find(|o| o.at == mark.at)?.value.clone();
            let (now, gone) = match &mark.why {
                Marked::Changed { now } => (now.clone(), false),
                Marked::Gone => (None, true),
            };
            Some(MarkedChange { at: mark.at.clone(), mine, now, gone })
        })
        .collect()
}
