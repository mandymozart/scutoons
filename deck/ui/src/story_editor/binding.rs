use super::{ChapterKey, Read, ShotKey, Story};
use deck_story::story::{Representation, Shot, StoryScene};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Bindings {
    pub(super) drafts: BTreeMap<ChapterKey, (Value, Option<u64>)>,
    shot: Option<ShotKey>,
    pub(super) fixture: Option<Value>,
    pub(super) fixture_saved: bool,
    preview: Option<String>,
    pending: Option<SaveCamera>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) compare: Option<super::Compare>,
    stale: BTreeSet<ChapterKey>,
    pub message: Option<String>,
    storyfront: Option<String>,
    look: Option<(String, deck_story::story::SceneLook)>,
}

#[derive(Debug, Clone)]
pub struct SaveCamera {
    pub message: &'static str,
    pub chapter: ChapterKey,
    pub base: u64,
    pub content: Value,
}

pub const SAVE_CAMERA_MESSAGE: &str = "Assign story shot camera";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageAction {
    #[cfg(not(target_arch = "wasm32"))]
    ViewLook(deck_story::story::Look),
    #[cfg(not(target_arch = "wasm32"))]
    OpenPick(String),
    #[cfg(not(target_arch = "wasm32"))]
    PickLook(String, deck_story::story::Look),
    #[cfg(not(target_arch = "wasm32"))]
    AddPick(String),
    #[cfg(not(target_arch = "wasm32"))]
    Compare(super::CompareAction),
    Look(deck_story::story::SceneLook),
    Storyfront(String),
    Camera(String),
    Previous,
    Next,
    Save,
    Reload,
}

pub enum StageRequest {
    Read(Read),
    Save(SaveCamera),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Through<'a> {
    Scene,
    Shot(&'a str),
    Unassigned,
}

impl Story {
    pub(super) fn camera_draft_available(&self, key: &ChapterKey) -> bool {
        self.binding.pending.as_ref().is_none_or(|pending| pending.chapter != *key)
            && !self.binding.stale.contains(key)
    }
    pub(super) fn show_shot(&mut self, key: &ShotKey) {
        if !self.scene_by_id(&key.scene).is_some_and(|scene| scene.shots.iter().any(|shot| shot.id == key.shot)) {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.binding.compare.take_if(|compare| compare.scene != key.scene);
        self.binding.shot = Some(key.clone());
        self.binding.preview = None;
    }

    pub fn shot_key(&self) -> Option<&ShotKey> {
        self.binding.shot.as_ref()
    }

    pub fn selected_shot(&self) -> Option<&Shot> {
        let key = self.shot_key()?;
        self.scene_by_id(&key.scene)?.shots.iter().find(|shot| shot.id == key.shot)
    }

    pub fn stage_selection(&self) -> Option<(&StoryScene, &Representation)> {
        let Some(key) = self.shot_key() else { return self.selection() };
        let scene = self.scene_by_id(&key.scene)?;
        let canon = scene.representations.iter().find(|rep| rep.id() == scene.canon)?;
        Some((scene, canon))
    }

    /// the story scene and the representation the stage shows, by their ids
    pub fn stage_slot(&self) -> Option<(&str, &str)> {
        self.stage_selection().map(|(scene, rep)| (scene.id.as_str(), rep.id()))
    }

    pub fn stage_scene(&self) -> Option<&str> {
        match self.stage_selection()?.1 {
            Representation::Scene { reference, .. } => Some(reference),
            _ => None,
        }
    }

    fn look_context(&self) -> Option<String> {
        let (scene, rep) = self.stage_selection()?;
        Some(format!("{:?}", (self.chapter_key(), &scene.id, rep.id(), &self.binding.storyfront)))
    }

    pub fn stage_storyfront(&self) -> Option<&str> { self.binding.storyfront.as_deref() }

    /// the look the stage draws in: the one chosen on the stage, else the storyfront's pick's
    pub fn stage_look(&self) -> deck_story::story::Look {
        if let Some((context, look)) = &self.binding.look {
            if self.look_context().as_ref() == Some(context) { return (*look).into(); }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(look) = &self.view_look { return look.clone(); }
        self.stage_selection().and_then(|(scene, rep)| scene.picks.iter()
            .find(|pick| Some(pick.by.as_str()) == self.stage_storyfront() && pick.rep == rep.id())
            .and_then(|pick| pick.look.clone())).unwrap_or_default()
    }

    pub fn camera(&self) -> Option<&str> {
        self.binding
            .preview
            .as_deref()
            .or_else(|| self.selected_shot()?.camera.as_deref())
    }

    pub fn through(&self) -> Through<'_> {
        match self.camera() {
            Some(id) => Through::Shot(id),
            None if self.selected_shot().is_some() => Through::Unassigned,
            None => Through::Scene,
        }
    }

    pub(super) fn clear_stage_pick(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.leave_compare();
        self.binding.shot = None;
        self.binding.preview = None;
    }

    pub fn stage_action(
        &mut self,
        action: StageAction,
        cameras: &[String],
    ) -> Option<StageRequest> {
        match action {
            #[cfg(not(target_arch = "wasm32"))]
            StageAction::ViewLook(look) => {
                self.binding.look = None;
                self.view_look = Some(look);
            }
            #[cfg(not(target_arch = "wasm32"))]
            StageAction::OpenPick(by) => {
                self.open_scene_pick(&by);
            }
            #[cfg(not(target_arch = "wasm32"))]
            StageAction::Compare(super::CompareAction::Show(compare)) => self.binding.compare = Some(compare),
            #[cfg(not(target_arch = "wasm32"))]
            StageAction::Compare(super::CompareAction::Leave) => {
                self.leave_compare();
            }
            #[cfg(not(target_arch = "wasm32"))]
            StageAction::PickLook(_, _) | StageAction::AddPick(_) | StageAction::Compare(super::CompareAction::Pick { .. }) => {
                if self.binding.pending.is_some() || self.stale_chapter() { return None; }
                let save = match action {
                    StageAction::Compare(super::CompareAction::Pick { by, side }) => self.compare_save(&by, side)?,
                    action => self.look_save(action)?,
                };
                self.binding.pending = Some(save.clone());
                self.binding.message = Some("Saving pick".into());
                return Some(StageRequest::Save(save));
            }
            StageAction::Look(look) if self.stage_scene().is_some() => {
                self.binding.look = self.look_context().map(|context| (context, look));
            }
            StageAction::Storyfront(by) => {
                self.binding.storyfront = Some(by);
                self.binding.look = None;
            }
            StageAction::Camera(id) if cameras.contains(&id) && self.stage_scene().is_some() => {
                self.binding.preview = Some(id);
            }
            StageAction::Previous | StageAction::Next if !cameras.is_empty() => {
                let i = self
                    .camera()
                    .and_then(|id| cameras.iter().position(|camera| camera == id));
                let n = cameras.len();
                let index = match action {
                    StageAction::Previous => i.map_or(n - 1, |i| (i + n - 1) % n),
                    _ => i.map_or(0, |i| (i + 1) % n),
                };
                self.binding.preview = Some(cameras[index].clone());
            }
            StageAction::Save => {
                let save = self.camera_save(cameras)?;
                self.binding.pending = Some(save.clone());
                self.binding.message = Some("Saving camera shot…".into());
                return Some(StageRequest::Save(save));
            }
            StageAction::Reload => {
                let key = self.chapter.as_ref()?.clone();
                if self.binding.stale.contains(&key) {
                    return Some(StageRequest::Read(Read::Chapter(key)));
                }
            }
            _ => {}
        }
        None
    }

    pub fn finish_camera_save(&mut self, result: Result<u64, (String, bool)>) {
        let Some(save) = self.binding.pending.take() else {
            return;
        };
        self.binding.message = match result {
            Ok(version) => self
                .receive_versioned(&Read::Chapter(save.chapter), save.content, Some(version))
                .err()
                .or_else(|| Some(if save.message == SAVE_CAMERA_MESSAGE { "Camera shot saved" } else { "Pick saved" }.into())),
            Err((why, conflict)) => {
                if conflict {
                    self.binding.stale.insert(save.chapter);
                }
                Some(why)
            }
        };
    }

    pub fn finish_fixture_save(&mut self) {
        let Some(save) = self.binding.pending.as_ref() else { return };
        let Some(fixture) = self.binding.fixture.as_mut() else { return };
        fixture["chapters"][save.chapter.address()] = save.content.clone();
        let version = save.base + 1;
        let camera = save.message == SAVE_CAMERA_MESSAGE;
        self.finish_camera_save(Ok(version));
        self.binding.fixture_saved = true;
        self.binding.message = Some(if camera { "Camera shot saved in fixture session" } else { "Pick saved in fixture session" }.into());
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn is_fixture(&self) -> bool {
        self.binding.fixture.is_some()
    }

    pub fn saved_fixture(&self) -> Option<String> {
        if !self.binding.fixture_saved {
            return None;
        }
        Some(self.binding.fixture.as_ref()?.to_string())
    }

    pub(super) fn received_chapter(&mut self, key: &ChapterKey, data: Value, version: Option<u64>) {
        self.binding.drafts.insert(key.clone(), (data, version));
        if self.binding.stale.remove(key) && self.chapter.as_ref() == Some(key) {
            self.binding.preview = None;
            self.binding.message = None;
        }
    }

    pub(super) fn stale_chapter(&self) -> bool {
        self.chapter
            .as_ref()
            .is_some_and(|key| self.binding.stale.contains(key))
    }

    pub(super) fn can_assign(&self, cameras: &[String]) -> bool {
        self.assignment(cameras).is_some()
    }

    fn assignment(
        &self,
        cameras: &[String],
    ) -> Option<(&ChapterKey, &StoryScene, &Shot, &str, &Value, u64)> {
        let key = self.chapter.as_ref()?;
        if self.binding.pending.is_some() || self.stale_chapter() {
            return None;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.timeline_pending(&super::DraftTarget::Chapter(key.clone())) {
            return None;
        }
        let (scene, rep) = self.stage_selection()?;
        if scene.canon != rep.id() || self.stage_scene().is_none() {
            return None;
        }
        let shot = self.selected_shot()?;
        let camera = self.camera()?;
        if shot.camera.as_deref() == Some(camera) || !cameras.iter().any(|id| id == camera) {
            return None;
        }
        let (draft, base) = self.binding.drafts.get(key)?;
        let base = (*base)?;
        Some((key, scene, shot, camera, draft, base))
    }

    fn camera_save(&self, cameras: &[String]) -> Option<SaveCamera> {
        let (key, scene, shot, camera, draft, base) = self.assignment(cameras)?;
        let mut content = draft.clone();
        let entry = shot_entry(&mut content, scene, shot)?;
        entry["camera"] = camera.into();
        Some(SaveCamera {
            message: SAVE_CAMERA_MESSAGE,
            chapter: key.clone(),
            base,
            content,
        })
    }
}

fn shot_entry<'a>(draft: &'a mut Value, scene: &StoryScene, shot: &Shot) -> Option<&'a mut Value> {
    let scene = draft["scenes"]
        .as_array_mut()?
        .iter_mut()
        .find(|s| s["id"] == scene.id)?;
    scene["shots"]
        .as_array_mut()?
        .iter_mut()
        .find(|s| s["id"] == shot.id)
}
