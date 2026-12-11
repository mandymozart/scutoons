//! The way into the picked shot in the shot Inspector (#1192): a cut, or one of the core's moves with its length. It is
//! the shown scene's own move onto the shot's camera (deck-space way_in.rs), which this crate cannot call: the host
//! reads it for `way_in_wanted` and answers each `WayInEdit` with the scene's row as the core wrote it.
use super::{DraftTarget, Story};
use serde_json::Value;

/// The way in as the core reads it from the scene: the kinds it can take (the cut first), the one it takes and its
/// length, when it moves.
#[derive(Clone, Debug, PartialEq)]
pub struct WayIn {
    /// the scene (`scene:<id>`'s id) and the camera shot it comes onto
    pub scene: String,
    pub camera: String,
    pub kinds: Vec<&'static str>,
    pub on: usize,
    /// the move's length as it reads ("2 bars"); none for a cut
    pub length: Option<String>,
    /// the row can take an edit here (a scene that follows a base cannot)
    pub editable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum WayInChange {
    /// the kind at this place of `WayIn::kinds`
    Kind(usize),
    /// one step longer (true) or shorter
    Length(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct WayInEdit {
    pub scene: String,
    pub camera: String,
    pub change: WayInChange,
}

#[derive(Default)]
pub(super) struct Held {
    read: Option<WayIn>,
    asked: Vec<WayInEdit>,
}

impl Story {
    /// The shown scene (`scene:<id>`'s id) and the camera of the picked shot whose way in the Inspector shows.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn way_in_wanted(&self) -> Option<(String, String)> {
        let key = self.shot_key()?;
        let (shown, _) = self.cut_context()?;
        if shown.id != key.scene {
            return None;
        }
        let DraftTarget::Scene(scene) = self.curve_target()? else { return None };
        let camera = shown.shots.iter().find(|shot| shot.id == key.shot)?.camera.clone()?;
        Some((scene, camera))
    }

    #[cfg(target_arch = "wasm32")]
    pub fn way_in_wanted(&self) -> Option<(String, String)> {
        None
    }

    /// the host's reading of `way_in_wanted`, every frame
    pub fn receive_way_in(&mut self, way_in: Option<WayIn>) {
        self.way_in.read = way_in;
    }

    /// the way in the Inspector shows: the host's reading while it is of the picked shot
    pub(super) fn way_in_view(&self) -> Option<WayIn> {
        let (scene, camera) = self.way_in_wanted()?;
        self.way_in.read.clone().filter(|w| w.scene == scene && w.camera == camera)
    }

    /// an Inspector press on the way in: asked of the host, which writes it through the core
    pub(super) fn ask_way_in(&mut self, change: WayInChange) -> bool {
        let Some(view) = self.way_in_view().filter(|w| w.editable) else { return false };
        let fits = match change {
            WayInChange::Kind(at) => at < view.kinds.len() && at != view.on,
            WayInChange::Length(_) => view.length.is_some(),
        };
        if fits {
            self.way_in.asked.push(WayInEdit { scene: view.scene, camera: view.camera, change });
        }
        fits
    }

    pub fn take_way_in_edits(&mut self) -> Vec<WayInEdit> {
        std::mem::take(&mut self.way_in.asked)
    }

    /// the scene's row as the core wrote the way in, or why it did not
    pub fn finish_way_in_edit(&mut self, scene: &str, result: Result<Value, String>) {
        match result {
            Ok(row) => {
                if !self.edit_timeline(DraftTarget::Scene(scene.into()), "Set the way into the shot", |doc| {
                    *doc = row;
                    Some(())
                }) {
                    self.status = Some(format!("scene:{scene} cannot take the way in now"));
                }
            }
            Err(why) => self.status = Some(why),
        }
    }
}

impl WayIn {
    /// Its section of the shot Inspector from `area.y`: the kinds as chips, the one taken on, and the length with a
    /// step shorter and longer; read only, the kind and the length as rows. Where the next section starts.
    pub(super) fn draw(
        &self,
        d: &mut deck_kit::base::draw::DrawList,
        t: &deck_kit::base::tokens::Tokens,
        area: deck_kit::base::draw::Rect,
        hits: &mut Vec<(deck_kit::base::draw::Rect, super::InspectorPress)>,
    ) -> f32 {
        use super::inspector::{row, InspectorPress};
        use deck_kit::editor::controls;
        let mut y = area.y + controls::section(d, t, area.x, area.y, area.w, "WAY IN", false);
        if self.editable {
            let on: Vec<bool> = (0..self.kinds.len()).map(|at| at == self.on).collect();
            let (places, used) = controls::chips(d, t, (area.x + t.size.pad, y + 2.0, area.w - 2.0 * t.size.pad), &self.kinds, &on);
            hits.extend(places.into_iter().enumerate().map(|(at, r)| (r, InspectorPress::WayIn(at))));
            y += used + t.size.pad;
        } else {
            row(d, t, area, &mut y, "Move", self.kinds.get(self.on).copied().unwrap_or("cut"));
        }
        if let Some(length) = &self.length {
            row(d, t, area, &mut y, "Length", length);
            if self.editable {
                let steps = controls::pills(d, t, area.x, y + 2.0, t.size.row - 4.0, &["Shorter", "Longer"], usize::MAX);
                hits.extend(steps.into_iter().zip([false, true]).map(|(r, longer)| (r, InspectorPress::WayInLength(longer))));
                y += t.size.row;
            }
        }
        y
    }
}
