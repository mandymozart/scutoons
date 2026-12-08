//! The slot whose spore canvas is open (#1114, TRANSFORMS §6): the Inspector's "Canvas" binds the selected
//! representation's slot (`<scene>/<representation>` inside the open chapter) and the hosts open the Story
//! workspace's Canvas float on `canvas_serial`. The deck editor draws and edits the canvas with deck-spores
//! (results::story); this model keeps only which slot is open and where its document lives (`canvas_doc`,
//! `edit_chapter`) – the widget itself stays host-side, like the story stage does.
use serde_json::Value;

/// The slot whose canvas is open inside the chapter. `representation` is a representation id,
/// `<id>/slices/<zero-based index>/image` for an inline webtoon picture, or `shots/<shot>/asset` for a story
/// shot's picture (#1184).
#[derive(Clone, Debug, PartialEq)]
pub struct CanvasSlot {
    pub scene: String,
    pub representation: String,
}

impl super::Story {
    /// The slot whose canvas is open in the Story workspace's Canvas float.
    pub fn canvas_slot(&self) -> Option<&CanvasSlot> {
        self.canvas_slot.as_ref()
    }

    /// The Inspector's "Canvas": the selected representation's spore canvas opens bound to its slot. It opens for
    /// every representation – a slot with nothing on its canvas yet shows the empty level (TRANSFORMS §6).
    pub fn open_canvas(&mut self) -> bool {
        let Some((scene, rep)) = self.selection() else {
            self.status = Some("Open a representation's canvas: none is selected".into());
            return false;
        };
        let slot = CanvasSlot {
            scene: scene.id.clone(),
            representation: rep.id().to_string(),
        };
        self.canvas_serial += 1;
        self.canvas_slot = Some(slot);
        self.leave_canvas_selection();
        true
    }

    /// Slices are inline in the chapter; their positional identity matches navigation's SliceKey.
    pub fn open_slice_canvas(&mut self, index: usize) -> bool {
        let Some((scene, deck_story::story::Representation::Webtoon { id, group, .. })) = self.selection() else {
            return false;
        };
        if group.get("slices").and_then(Value::as_array).and_then(|s| s.get(index)).is_none() {
            return false;
        }
        self.canvas_slot = Some(CanvasSlot {
            scene: scene.id.clone(),
            representation: format!("{id}/slices/{index}/image"),
        });
        self.canvas_serial += 1;
        self.leave_canvas_selection();
        true
    }

    /// A story shot's picture slot (#1184): its canvas opens bound to `shots/<shot>/asset` of its scene – the same
    /// float and machinery as every slot; an empty slot shows the empty level.
    pub fn open_shot_canvas(&mut self, key: &super::ShotKey) -> bool {
        if !self.scene_by_id(&key.scene).is_some_and(|scene| scene.shots.iter().any(|shot| shot.id == key.shot)) {
            return false;
        }
        self.canvas_slot = Some(CanvasSlot { scene: key.scene.clone(), representation: format!("shots/{}/asset", key.shot) });
        self.canvas_serial += 1;
        self.leave_canvas_selection();
        true
    }

    pub fn close_canvas(&mut self) {
        if self.canvas_slot.take().is_some() {
            self.canvas_serial += 1;
        }
        self.leave_canvas_selection();
    }

    /// bumps when the canvas opens, changes slot or closes; the hosts reopen the float on a rise
    pub fn canvas_serial(&self) -> u64 {
        self.canvas_serial
    }

    /// The chapter draft the canvas reads and writes (`spore_results` lives there), a pending proposal included.
    pub fn canvas_doc(&self) -> Option<&Value> {
        let key = self.chapter_key()?;
        self.timeline_document(&super::DraftTarget::Chapter(key))
    }

    /// One edit on the open chapter's draft for the slot's canvas (its `spore_results` document) – the same save
    /// and reload path as every chapter edit (#1114). `false` = the draft cannot take it now or the edit changed
    /// nothing; the caller sets the status.
    pub fn edit_chapter(
        &mut self,
        message: &'static str,
        edit: impl FnOnce(&mut Value) -> Option<()>,
    ) -> bool {
        let Some(key) = self.chapter_key() else {
            return false;
        };
        self.edit_timeline(super::DraftTarget::Chapter(key), message, edit)
    }
}
