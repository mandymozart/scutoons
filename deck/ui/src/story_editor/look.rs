use super::{SaveCamera, StageAction, StageHits, Story};
use deck_kit::base::{
    draw::{DrawList, Rect},
    tokens::Tokens,
};
use deck_kit::editor::controls;
use deck_story::story::{Look, Representation, SceneLook, INK, INK_NAME};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// The looks a stage offers: the three built-in ones, then Ink from the Library.
pub(super) fn look_pills(
    d: &mut DrawList,
    t: &Tokens,
    (x, y): (f32, f32),
    current: &Look,
    action: impl Fn(Look) -> StageAction,
    hits: &mut StageHits,
) {
    let ink = Look::parse(INK).expect("Ink's address");
    let values = [SceneLook::Blocking.into(), SceneLook::Previs.into(), SceneLook::Detail.into(), ink];
    let names = ["Blocking", "Previs", "Detail", INK_NAME];
    let on = values.iter().position(|look| look == current).unwrap_or(usize::MAX);
    let rects = controls::pills(d, t, x, y, t.size.row, &names, on);
    hits.extend(rects.into_iter().zip(values.map(action)));
}

impl Story {
    pub fn stage_shot(
        &self,
        animatic: Option<&super::AnimaticFrame>,
    ) -> Option<(
        &deck_story::story::StoryScene,
        Option<&deck_story::story::Shot>,
    )> {
        if let Some(frame) = animatic {
            let scene = self.scene_by_id(&frame.scene)?;
            let shot = frame
                .shot
                .as_deref()
                .and_then(|id| scene.shots.iter().find(|shot| shot.id == id));
            Some((scene, shot))
        } else {
            Some((self.stage_selection()?.0, self.selected_shot()))
        }
    }

    pub(super) fn open_scene_pick(&mut self, by: &str) {
        let Some((scene, rep)) = self.selection() else {
            return;
        };
        if let Some(look) = scene
            .picks
            .iter()
            .find(|p| p.by == by && p.rep == rep.id())
            .and_then(|p| p.look.clone())
        {
            self.clear_stage_pick();
            self.view_look = Some(look);
        }
    }

    pub(super) fn fronts(&self) -> BTreeSet<&str> {
        self.current_chapter()
            .into_iter()
            .flat_map(|ch| &ch.scenes)
            .flat_map(|s| &s.picks)
            .map(|p| p.by.as_str())
            .filter(|by| *by != "webtoon")
            .collect()
    }

    pub(super) fn look_rows(&self) -> usize {
        // a picked shot's Inspector shows the shot, not its representation's picks (#1184)
        if self.shot_inspector().is_some() {
            return 0;
        }
        if matches!(self.selection(), Some((_, Representation::Scene { .. }))) {
            self.fronts().len() * 2
        } else {
            0
        }
    }

    pub fn draw_pick_looks(&self, d: &mut DrawList, t: &Tokens, area: Rect, hits: &mut StageHits) {
        let Some((scene, rep @ Representation::Scene { .. })) = self.selection().filter(|_| self.shot_inspector().is_none()) else {
            return;
        };
        let x = area.x + t.size.pad;
        let mut y = area.y + 3.0 * t.size.tree_row;
        for by in self.fronts() {
            if let Some(look) = scene
                .picks
                .iter()
                .find(|p| p.by == by && p.rep == rep.id())
                .and_then(|p| p.look.as_ref())
            {
                let r = controls::button(d, t, (x, y, t.size.row), by, "quiet", "rest");
                hits.push((r, StageAction::OpenPick(by.into())));
                y += t.size.row;
                look_pills(d, t, (x, y), look, |v| StageAction::PickLook(by.into(), v), hits);
            } else {
                let label = format!("Pick for {by}");
                let r = controls::button(d, t, (x, y, t.size.row), &label, "quiet", "rest");
                hits.push((r, StageAction::AddPick(by.into())));
            }
            y += t.size.row;
        }
    }

    pub(super) fn look_save(&self, action: StageAction) -> Option<SaveCamera> {
        let (scene, rep @ Representation::Scene { .. }) = self.selection()? else {
            return None;
        };
        self.pick_save(&scene.id, |picks| {
            match action {
                StageAction::AddPick(by) => {
                    if scene.picks.iter().any(|p| p.by == by && p.rep == rep.id()) {
                        return None;
                    }
                    picks.push(json!({"by": by, "rep": rep.id(), "look": self.stage_look()}));
                }
                StageAction::PickLook(by, look) => {
                    let pick = picks
                        .iter_mut()
                        .find(|p| p["by"] == by && p["rep"] == rep.id())?;
                    let value = serde_json::to_value(look).ok()?;
                    if pick.get("look") == Some(&value) {
                        return None;
                    }
                    pick["look"] = value;
                }
                _ => return None,
            }
            Some(())
        })
    }

    /// whether a pick of this chapter can be saved now
    pub(super) fn can_pick(&self) -> bool {
        self.chapter.as_ref().is_some_and(|key| {
            self.camera_draft_available(key) && !self.timeline_pending(&super::DraftTarget::Chapter(key.clone()))
        })
    }

    /// the chapter's save with `edit` made in the story scene's picks
    pub(super) fn pick_save(&self, scene: &str, edit: impl FnOnce(&mut Vec<Value>) -> Option<()>) -> Option<SaveCamera> {
        if !self.can_pick() {
            return None;
        }
        let key = self.chapter.as_ref()?;
        let (original, base) = self.binding.drafts.get(key)?;
        let mut content = original.clone();
        let entry = content["scenes"]
            .as_array_mut()?
            .iter_mut()
            .find(|s| s["id"] == scene)?;
        edit(entry
            .as_object_mut()?
            .entry("picks")
            .or_insert_with(|| json!([]))
            .as_array_mut()?)?;
        deck_story::story::StoryChapter::read(&content).ok()?;
        Some(SaveCamera {
            chapter: key.clone(),
            base: (*base)?,
            content,
            message: "Set story scene pick",
        })
    }
}
