use super::{draw::hit, scene_row_label, ChapterKey, Hits, Pick, Read, Story};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use deck_kit::editor::timeline::ordered;
use deck_story::story::{Representation, StoryChapter, StoryScene};
use serde_json::Value;

#[cfg(test)]
mod tests;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::{AnimaticFrame, SceneTimes, ShotTime};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShotKey {
    pub scene: String,
    pub shot: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SliceKey {
    /// the story scene holding the slice's webtoon scene
    pub(super) scene: String,
    /// the story shot the slice lies under; a slice without a shot under it is allowed (#1111)
    pub(super) shot: Option<String>,
    pub(super) representation: String,
    pub(super) index: usize,
}

impl SliceKey {
    /// the shot it lies under as a ShotKey, when it has one
    pub(super) fn shot_key(&self) -> Option<ShotKey> {
        Some(ShotKey { scene: self.scene.clone(), shot: self.shot.clone()? })
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum Level {
    #[default]
    Scenes,
    Shots(String),
    Slices(ShotKey),
    /// a webtoon scene's page: all of its slices in reading order (#1111)
    Page { scene: String, rep: String },
    Keys(SliceKey),
}

impl Level {
    pub(super) fn label(&self) -> &'static str {
        match self {
            Self::Scenes => "Story scenes",
            Self::Shots(_) => "Shots",
            Self::Slices(_) => "Slices",
            Self::Page { .. } => "The page",
            Self::Keys(_) => "Keys",
        }
    }

    fn parent(&self) -> Option<(Self, Pick)> {
        Some(match self {
            Self::Scenes => return None,
            Self::Shots(scene) => (Self::Scenes, Pick::Scene(scene.clone())),
            Self::Slices(key) => (Self::Shots(key.scene.clone()), Pick::Shot(key.clone())),
            Self::Page { scene, rep } => (Self::Shots(scene.clone()), Pick::Representation(rep.clone())),
            Self::Keys(key) => match key.shot_key() {
                Some(shot) => (Self::Slices(shot), Pick::Slice(key.clone())),
                None => (
                    Self::Page { scene: key.scene.clone(), rep: key.representation.clone() },
                    Pick::Slice(key.clone()),
                ),
            },
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
}

#[derive(Clone)]
enum Action {
    Inside(Pick),
    Outside,
    /// a field to key
    #[cfg(not(target_arch = "wasm32"))]
    Key(String),
}

impl Action {
    fn label(&self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::Inside(_) => "Go inside (Enter)".into(),
            Self::Outside => "Go outside (Exit)".into(),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Key(field) => super::timeline::field_name(field).into(),
        }
    }

    fn apply(self, story: &mut Story) -> Option<Read> {
        match self {
            Self::Inside(pick) => story.go_inside(pick),
            Self::Outside => {
                if let Some((parent, pick)) = story.level.parent() {
                    story.level = parent;
                    match &pick {
                        Pick::Shot(key) => story.show_shot(key),
                        Pick::Slice(key) => { if let Some(shot) = key.shot_key() { story.show_shot(&shot) } },
                        _ => story.clear_stage_pick(),
                    }
                    story.focused = Some(pick);
                }
                None
            }
            #[cfg(not(target_arch = "wasm32"))]
            Self::Key(field) => {
                story.start_keys(field);
                None
            }
        }
    }
}

impl Story {
    /// Resolve a native launch against the loaded chapter, using the same view as Go inside.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_linked_scene(&mut self, chapter: &ChapterKey, id: &str) -> Result<(), String> {
        if self.chapter.as_ref() != Some(chapter) {
            return Ok(());
        }
        let Some(canon) = self.scene_by_id(id).map(|scene| scene.canon.clone()) else {
            self.select_scene(None);
            self.focused = None;
            self.level = Level::Scenes;
            return Err(format!("{} has no story scene {id}", chapter.address()));
        };
        self.go_inside(Pick::Scene(id.into()));
        self.representation = Some(canon);
        Ok(())
    }

    pub fn level(&self) -> &Level {
        &self.level
    }

    pub(super) fn current_chapter(&self) -> Option<&StoryChapter> {
        self.chapters.get(self.chapter.as_ref()?)
    }

    pub(super) fn scene_by_id(&self, id: &str) -> Option<&StoryScene> {
        self.current_chapter()?
            .scenes
            .iter()
            .find(|scene| scene.id == id)
    }

    fn can_enter(&self, pick: &Pick) -> bool {
        match pick {
            Pick::Toon(_) | Pick::Season(_) | Pick::Chapter(_) => true,
            Pick::Scene(id) => self.scene_by_id(id).is_some(),
            Pick::Shot(key) => self
                .scene_by_id(&key.scene)
                .is_some_and(|scene| scene.shots.iter().any(|shot| shot.id == key.shot)),
            Pick::Slice(key) => self.scene_by_id(&key.scene).is_some_and(|scene| match &key.shot {
                Some(shot) => slices(scene, shot)
                    .any(|(rep, index)| rep == key.representation && index == key.index),
                None => scene
                    .page(&key.representation)
                    .is_some_and(|page| key.index < page.slices.len()),
            }),
            Pick::Representation(id) => self.current_chapter().is_some_and(|chapter| {
                chapter.scenes.iter().any(|scene| {
                    scene.representations.iter().any(|rep| rep.id() == id && rep.kind() == "webtoon")
                })
            }),
            Pick::Placement(..) | Pick::Shots | Pick::Add | Pick::Filter | Pick::FilterPick(_) => false,
        }
    }

    fn go_inside(&mut self, pick: Pick) -> Option<Read> {
        if !self.can_enter(&pick) {
            return None;
        }
        self.focused = None;
        match pick {
            Pick::Toon(toon) => {
                if self.toon.as_ref() != Some(&toon) {
                    self.toon = Some(toon.clone());
                    self.season = None;
                    self.reveal_season();
                }
                return Some(Read::Toon(toon));
            }
            Pick::Season(season) => self.season = Some(season),
            Pick::Chapter(key) => {
                self.open_chapter(key.clone());
                self.level = Level::Scenes;
                return Some(Read::Chapter(key));
            }
            Pick::Scene(scene) => {
                self.reveal_scene(&scene);
                self.clear_stage_pick();
                self.level = Level::Shots(scene);
            }
            Pick::Shot(key) => {
                self.reveal_scene(&key.scene);
                self.show_shot(&key);
                self.shots = true;
                self.level = Level::Slices(key);
            }
            Pick::Representation(rep) => {
                // a webtoon scene opens onto its page: all of its slices in reading order (#1111)
                let scene = self.scene.clone().filter(|id| {
                    self.scene_by_id(id).is_some_and(|s| s.representations.iter().any(|r| r.id() == rep))
                }).or_else(|| {
                    self.current_chapter()?.scenes.iter()
                        .find(|s| s.representations.iter().any(|r| r.id() == rep))
                        .map(|s| s.id.clone())
                })?;
                self.reveal_scene(&scene);
                self.clear_stage_pick();
                self.representation = Some(rep.clone());
                self.level = Level::Page { scene, rep };
            }
            Pick::Slice(key) => {
                if let Some(shot) = key.shot_key() { self.show_shot(&shot) }
                self.representation = Some(key.representation.clone());
                self.level = Level::Keys(key);
            }
            _ => {}
        }
        None
    }

    fn reveal_scene(&mut self, scene: &str) {
        if let Some(key) = &self.chapter {
            self.toon = Some(key.toon.clone());
            self.reveal_season();
        }
        self.chapter_open = true;
        if self.scene.as_deref() != Some(scene) {
            self.select_scene(Some(scene.into()));
        }
    }

    fn timeline_items(&self) -> Vec<(String, Pick)> {
        match &self.level {
            Level::Scenes => self
                .current_chapter()
                .into_iter()
                .flat_map(|chapter| &chapter.scenes)
                .map(|scene| (scene_row_label(scene), Pick::Scene(scene.id.clone())))
                .collect(),
            Level::Shots(id) => self
                .scene_by_id(id)
                .into_iter()
                .flat_map(|scene| &scene.shots)
                .map(|shot| {
                    (
                        if self.scene_by_id(id).is_some_and(|scene| scene.representations.iter().any(|rep| rep.kind() == "script")) {
                            format!("{} — Script", shot.id)
                        } else { shot.id.clone() },
                        Pick::Shot(ShotKey {
                            scene: id.clone(),
                            shot: shot.id.clone(),
                        }),
                    )
                })
                .collect(),
            Level::Slices(key) => self
                .scene_by_id(&key.scene)
                .into_iter()
                .flat_map(|scene| slices(scene, &key.shot))
                .map(|(rep, index)| {
                    (
                        format!("Slice {} ({rep})", index + 1),
                        Pick::Slice(SliceKey {
                            scene: key.scene.clone(),
                            shot: Some(key.shot.clone()),
                            representation: rep.into(),
                            index,
                        }),
                    )
                })
                .collect(),
            Level::Page { scene, rep } => self
                .scene_by_id(scene)
                .and_then(|scene| scene.page(rep))
                .into_iter()
                .flat_map(|page| page.slices)
                .map(|slice| {
                    (
                        match slice.shot {
                            Some(shot) => format!("Slice {} · {shot}", slice.index + 1),
                            None => format!("Slice {} · no shot", slice.index + 1),
                        },
                        Pick::Slice(SliceKey {
                            scene: scene.clone(),
                            shot: slice.shot.map(str::to_string),
                            representation: rep.clone(),
                            index: slice.index,
                        }),
                    )
                })
                .collect(),
            Level::Keys(_) => Vec::new(), // The chapter read carries no slice key curves.
        }
    }
}

fn slices<'a>(scene: &'a StoryScene, shot: &'a str) -> impl Iterator<Item = (&'a str, usize)> {
    scene
        .representations
        .iter()
        .filter_map(|rep| match rep {
            Representation::Webtoon { group, .. } => {
                Some((rep.id(), group.get("slices")?.as_array()?))
            }
            _ => None,
        })
        .flat_map(move |(rep, slices)| {
            slices.iter().enumerate().filter_map(move |(index, slice)| {
                (slice.get("shot").and_then(Value::as_str) == Some(shot)).then_some((rep, index))
            })
        })
}

struct Menu {
    actions: Vec<Action>,
    anchor: (f32, f32),
    /// the first line shown, where the window is too low for all
    first: usize,
    rows: Vec<Rect>,
}

impl Menu {
    fn new(actions: Vec<Action>, anchor: (f32, f32)) -> Self {
        Self { actions, anchor, first: 0, rows: Vec::new() }
    }

    fn scroll(&mut self, steps: f32) {
        let last = self.actions.len().saturating_sub(self.rows.len());
        self.first = if steps > 0.0 { self.first.saturating_sub(1) } else { (self.first + usize::from(steps < 0.0)).min(last) };
    }
}

/// Hit targets from the shared Story surfaces and the current context menu.
#[derive(Default)]
pub struct Controls {
    pub tree: Hits,
    /// the Inspector's pressable controls (inspector.rs)
    pub inspector: Vec<(Rect, super::InspectorPress)>,
    /// the Page panel's pressable controls (page.rs)
    pub page: Vec<(Rect, super::PagePress)>,
    pub script: Vec<(Rect, super::ScriptPress)>,
    items: Hits,
    timeline: Option<Rect>,
    menu: Option<Menu>,
    chapter: Option<ChapterKey>,
    first: usize,
    last_start: usize,
    #[cfg(not(target_arch = "wasm32"))]
    native: native::NativeTimeline,
    #[cfg(not(target_arch = "wasm32"))]
    errors: Vec<(Rect, super::DraftTarget, bool)>,
}

impl Controls {
    pub fn draw_timeline(
        &mut self,
        story: &Story,
        d: &mut DrawList,
        t: &Tokens,
        area: Rect,
        pointer: (f32, f32),
    ) -> Rect {
        self.tree.clear();
        self.items.clear();
        self.timeline = None;
        if self.chapter != story.chapter {
            self.chapter.clone_from(&story.chapter);
            self.first = 0;
        }
        if story.chapter.is_none() {
            return area;
        }
        let line = ordered::area(t, area);
        let items = story.timeline_items();
        let count = ordered::visible(t, line);
        self.last_start = items.len().saturating_sub(count);
        self.first = self.first.min(self.last_start);
        let labels = items
            .iter()
            .skip(self.first)
            .take(count)
            .map(|(label, pick)| (label.as_str(), story.focused.as_ref() == Some(pick)));
        let rects = ordered::draw(d, t, line, story.level.label(), labels, pointer);
        self.items.extend(
            rects
                .into_iter()
                .map(|(i, r)| (r, items[self.first + i].1.clone())),
        );
        self.timeline = Some(line);
        Rect {
            h: (line.y - area.y).max(0.0),
            ..area
        }
    }

    pub fn draw_menu(&mut self, d: &mut DrawList, t: &Tokens, area: Rect, pointer: (f32, f32)) {
        let Some(menu) = &mut self.menu else { return };
        let labels: Vec<_> = menu.actions.iter().map(Action::label).collect();
        let widest = labels.iter().map(|label| d.sans_width(t.size.font, label)).fold(0.0, f32::max);
        let w = (widest + t.size.rem(2.0)).min(area.w);
        let room = (area.h - controls::choice_menu_height(t, 0)) / t.size.tree_row;
        let count = labels.len().min(room.max(0.0) as usize);
        let h = controls::choice_menu_height(t, count);
        if w <= 0.0 || count == 0 {
            menu.rows.clear();
            return;
        }
        menu.first = menu.first.min(labels.len() - count);
        let (x, y) = menu.anchor;
        let at = (
            x.clamp(area.x, area.x + area.w - w),
            y.clamp(area.y, area.y + area.h - h),
        );
        let shown: Vec<_> = labels.iter().skip(menu.first).take(count).map(AsRef::as_ref).collect();
        menu.rows = controls::menu(d, t, at, w, &shown, &[], pointer);
    }

    pub fn context(&mut self, story: &Story, (x, y): (f32, f32), panel: bool) -> bool {
        let dismissed = self.menu.take().is_some();
        let item =
            hit(&self.tree, x, y).or_else(|| (!panel).then(|| hit(&self.items, x, y)).flatten());
        let action = match item {
            Some(pick) if story.can_enter(&pick) => Action::Inside(pick),
            None if !panel
                && self.timeline.is_some_and(|r| r.has(x, y))
                && story.level != Level::Scenes =>
            {
                Action::Outside
            }
            _ => return dismissed,
        };
        self.menu = Some(Menu::new(vec![action], (x, y)));
        true
    }

    pub fn menu_press(&mut self, story: &mut Story, (x, y): (f32, f32)) -> Option<Option<Read>> {
        let mut menu = self.menu.take()?;
        Some(match menu.rows.iter().position(|r| r.has(x, y)) {
            Some(line) => self.run(story, menu.actions.swap_remove(menu.first + line)),
            None => None,
        })
    }

    pub fn press(
        &self,
        story: &mut Story,
        (x, y): (f32, f32),
        panel: bool,
    ) -> Option<Option<Read>> {
        if let Some(pick) = hit(&self.tree, x, y) {
            return Some(story.pick(pick));
        }
        if !panel && self.timeline.is_some_and(|r| r.has(x, y)) {
            self.focus_timeline_pick(story, x, y);
            return Some(None);
        }
        None
    }

    fn focus_timeline_pick(&self, story: &mut Story, x: f32, y: f32) {
        story.cancel_script();
        let pick = hit(&self.items, x, y);
        match &pick {
            Some(Pick::Shot(key)) => story.show_shot(key),
            Some(Pick::Slice(key)) => { if let Some(shot) = key.shot_key() { story.show_shot(&shot) } },
            _ => {}
        }
        story.focused = pick;
    }

    pub fn key(&mut self, story: &mut Story, key: Key, repeat: bool) -> Option<Option<Read>> {
        if repeat {
            return Some(None);
        }
        if key == Key::Escape && (story.script_panel().is_some() || story.script_target.is_some()) {
            story.cancel_script();
            self.script.clear();
            return Some(None);
        }
        let action = if let Some(mut menu) = self.menu.take() {
            if key == Key::Escape || menu.actions.len() != 1 {
                return Some(None);
            }
            menu.actions.remove(0)
        } else {
            match key {
                Key::Enter => {
                    Action::Inside(story.focused.clone().filter(|pick| story.can_enter(pick))?)
                }
                #[cfg(not(target_arch = "wasm32"))]
                Key::Escape if story.leave_compare() => return Some(None),
                Key::Escape if story.level != Level::Scenes => Action::Outside,
                Key::Escape => return None,
            }
        };
        Some(self.run(story, action))
    }

    pub fn wheel(&mut self, (x, y): (f32, f32), steps: f32, panel: bool) -> bool {
        if let Some(menu) = &mut self.menu {
            menu.scroll(steps);
            return true;
        }
        if panel || !self.timeline.is_some_and(|r| r.has(x, y)) {
            return false;
        }
        if steps > 0.0 {
            self.first = self.first.saturating_sub(1);
        } else if steps < 0.0 {
            self.first = (self.first + 1).min(self.last_start);
        }
        true
    }

    pub fn timeline_area(&self) -> Option<Rect> {
        self.timeline
    }

    pub fn timeline_hits(&self) -> &Hits {
        &self.items
    }

    pub fn context_hit(&self) -> Option<(String, Rect)> {
        self.menu_lines().into_iter().next()
    }

    /// the open menu's lines as drawn
    pub fn menu_lines(&self) -> Vec<(String, Rect)> {
        let lines = self.menu.iter().flat_map(|menu| menu.actions.iter().skip(menu.first).zip(&menu.rows));
        lines.map(|(action, r)| (action.label().into_owned(), *r)).collect()
    }

    fn run(&mut self, story: &mut Story, action: Action) -> Option<Read> {
        story.cancel_script();
        self.script.clear();
        let before = story.level.clone();
        let request = action.apply(story);
        if before != story.level {
            #[cfg(not(target_arch = "wasm32"))]
            self.native.navigation_changed();
            self.items.clear();
            self.tree.clear();
            self.first = story
                .timeline_items()
                .iter()
                .position(|(_, pick)| story.focused.as_ref() == Some(pick))
                .unwrap_or(0);
        }
        request
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Controls {
    pub fn timeline_probe(&self) -> Option<Value> {
        self.native.probe(self.timeline?)
    }
}
