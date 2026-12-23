use super::{hit, Controls, DrawList, Pick, Read, Rect, Story, Tokens};
use crate::story_editor::timeline::{origin_shot, shot_spans, StoryLine};
use deck_core::tempo::{clamp_bpm, Config};
use deck_kit::editor::timeline::Event;
use deck_sequence::playhead::Playhead;
use deck_story::story::Representation;
use serde_json::Value;

#[derive(Default)]
pub(super) struct NativeTimeline {
    line: Option<StoryLine>,
    rows: Vec<(String, Pick)>,
    pointer_focus: bool,
    playhead: Option<Playhead>,
    clock: f64,
    active: bool,
    seeked: bool,
}

pub struct AnimaticFrame {
    pub scene: String,
    pub shot: Option<String>,
    pub reference: Option<String>,
    pub camera: Option<String>,
    /// the way into the shot: the camera of the shot played before it in the same story scene, and when this shot
    /// began (s); none for a scene's first shot or the same camera
    pub way_from: Option<(String, f64)>,
    pub next_scene: Option<String>,
    pub next_reference: Option<String>,
    pub seconds: f64,
    pub bpm: f64,
    pub per_bar: u32,
    pub playing: bool,
    pub seeked: bool,
}

/// the camera of the shot before `shot` in `scene` and when `shot` begins, when the two shots have different cameras
fn way_from(story: &Story, scene: &deck_story::story::StoryScene, shot: &str) -> Option<(String, f64)> {
    let spans = shot_spans(story, scene)?;
    let at = spans.iter().position(|(s, ..)| s.id == shot)?;
    let (before, (now, start, _)) = (spans.get(at.checked_sub(1)?)?.0, &spans[at]);
    let (from, to) = (before.camera.as_ref()?, now.camera.as_ref()?);
    (from != to).then(|| (from.clone(), *start))
}

impl NativeTimeline {
    pub(super) fn probe(&self, area: Rect) -> Option<Value> {
        Some(self.line.as_ref()?.probe(area))
    }

    pub(super) fn navigation_changed(&mut self) {
        self.line = None;
        self.pointer_focus = false;
        self.playhead = None;
        self.active = false;
        self.seeked = false;
    }

    fn advance(&mut self, story: &Story, widget: &mut StoryLine, now: f64) {
        self.clock = now;
        let Some(chapter) = story.current_chapter().filter(|_| widget.level == super::Level::Scenes) else {
            self.playhead = None;
            self.active = false;
            return;
        };
        if self.playhead.as_ref().is_none_or(|head| !head.matches(chapter)) {
            self.playhead = Some(Playhead::new(chapter));
            self.active = false;
        }
        let head = self.playhead.as_mut().expect("chapter playhead");
        if widget.line.dragging() {
            head.seek(now, widget.line.playhead());
        }
        if self.active {
            head.frame(now, &widget.ranges);
            widget.line.set_playhead(head.seconds());
        }
    }
}

/// One shot of a story scene as the animatic plays it: from `at` (scene seconds) on, through `camera`, at `bpm`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShotTime {
    pub shot: String,
    pub camera: Option<String>,
    pub at: f64,
    pub bpm: f64,
}

/// A story scene's stretch as the animatic plays it: its shots in order from 0 s up to `until`, `per_bar` beats a bar.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneTimes {
    pub shots: Vec<ShotTime>,
    pub until: f64,
    pub per_bar: u32,
}

impl Story {
    /// Story scene `scene`'s shots, starts and tempi, the numbers the animatic plays (its lengths, its per-shot tempo).
    pub fn scene_times(&self, scene: &str) -> Option<SceneTimes> {
        let scene = self.scene_by_id(scene)?;
        let chapter = self.current_chapter()?;
        let config = Config::default();
        let spans = shot_spans(self, scene)?;
        let until = spans.last().map_or(0.0, |(_, start, length)| start + length);
        let shots = spans
            .into_iter()
            .map(|(shot, at, _)| {
                let bpm = chapter
                    .timing(&scene.id, Some(&shot.id), Some(&scene.canon), &|id, version| self.historical_representation(id, version))
                    .and_then(|timing| timing.tempo);
                ShotTime { shot: shot.id.clone(), camera: shot.camera.clone(), at, bpm: clamp_bpm(bpm.unwrap_or(config.bpm)) }
            })
            .collect();
        Some(SceneTimes { shots, until, per_bar: config.per_bar })
    }

    /// The moment `shot` starts in story scene `scene` as the animatic plays it: (scene seconds, tempo, beats per bar).
    /// Frame draws a shot's still there, so the animatic paused at the shot's start shows the same picture.
    pub fn shot_moment(&self, scene: &str, shot: &str) -> Option<(f64, f64, u32)> {
        let times = self.scene_times(scene)?;
        let shot = times.shots.iter().find(|each| each.shot == shot)?;
        Some((shot.at, shot.bpm, times.per_bar))
    }
}

impl Controls {
    pub fn animatic_ready(&self) -> bool {
        self.native.playhead.is_some() && self.native.line.as_ref().is_some_and(|widget| !widget.ranges.is_empty())
    }

    pub fn animatic_playing(&self) -> bool {
        self.native.playhead.as_ref().is_some_and(Playhead::playing)
    }

    pub fn toggle_animatic(&mut self) {
        let (Some(head), Some(widget)) = (&mut self.native.playhead, &self.native.line) else { return };
        let Some(&(_, end)) = widget.ranges.last() else { return };
        head.toggle(self.native.clock, end);
        self.native.active = true;
        self.native.seeked = true;
    }

    pub fn pause_animatic(&mut self) {
        if let Some(head) = &mut self.native.playhead {
            head.pause();
        }
    }

    pub fn animatic(&mut self, story: &Story) -> Option<AnimaticFrame> {
        let head = self.native.playhead.as_mut().filter(|_| self.native.active)?;
        let cursor = *head.frame(self.native.clock, &self.native.line.as_ref()?.ranges)?;
        let scene = story.scene_by_id(head.scene(cursor.step)?)?;
        let chapter = story.current_chapter()?;
        let shot = origin_shot(story, scene, cursor.at);
        let reference = |scene: &deck_story::story::StoryScene| match chapter.representation(&scene.canon) {
            Some(Representation::Scene { reference, .. }) => Some(reference.clone()),
            _ => None,
        };
        let config = Config::default();
        let bpm = chapter.timing(&scene.id, shot.map(|shot| shot.id.as_str()), Some(&scene.canon),
            &|id, version| story.historical_representation(id, version)).and_then(|timing| timing.tempo);
        let next = head.prepare_next();
        Some(AnimaticFrame {
            scene: scene.id.clone(),
            shot: shot.map(|shot| shot.id.clone()),
            reference: reference(scene),
            camera: shot.and_then(|shot| shot.camera.clone()),
            way_from: shot.and_then(|shot| way_from(story, scene, &shot.id)),
            next_scene: next.map(str::to_owned),
            next_reference: next.and_then(|id| story.scene_by_id(id)).and_then(reference),
            seconds: cursor.at,
            bpm: clamp_bpm(bpm.unwrap_or(config.bpm)),
            per_bar: config.per_bar,
            playing: head.playing(),
            seeked: std::mem::take(&mut self.native.seeked),
        })
    }

    pub fn draw_native_timeline(
        &mut self,
        story: &Story,
        d: &mut DrawList,
        t: &Tokens,
        area: Rect,
        pointer: (f32, f32),
        now: f64,
    ) -> Rect {
        self.tree.clear();
        self.items.clear();
        self.timeline = None;
        self.errors.clear();
        if story.composing() { self.native.navigation_changed(); return area; }
        let Some(mut widget) = StoryLine::for_story(story, self.native.line.take(), t) else {
            self.native.navigation_changed();
            return area;
        };
        if !widget.line.dragging() {
            self.native.rows = story.timeline_items();
        }
        widget.sync(story, &self.native.rows);
        self.native.advance(story, &mut widget, now);
        let h = (widget.line.height(t) + t.size.row).min(area.h * 0.6);
        let line = Rect { y: area.y + area.h - h, h, ..area };
        widget.line.draw(d, t, line);
        self.errors = widget.error_buttons(story, d, t, line, pointer);
        self.items.extend(widget.line.clip_rects(t, line).into_iter().zip(&self.native.rows)
            .filter_map(|(rect, (_, pick))| Some((rect?, pick.clone()))));
        self.timeline = Some(line);
        self.native.line = Some(widget);
        Rect {
            h: (line.y - area.y).max(0.0),
            ..area
        }
    }

    pub fn press_at(&mut self, story: &mut Story, (x, y): (f32, f32), panel: bool, now_ns: u64) -> Option<Option<Read>> {
        let inside = !panel && self.timeline.is_some_and(|r| r.has(x, y));
        if inside {
            self.native.pointer_focus = true;
        } else {
            self.blur_timeline(story);
        }
        if let Some(press) = crate::story_editor::inspector_hit(&self.inspector, x, y) {
            story.inspector_press(press);
            return Some(None);
        }
        if let Some(press) = crate::story_editor::script_hit(&self.script, x, y) {
            story.script_press(press);
            return Some(None);
        }
        if let Some(press) = crate::story_editor::page_hit(&self.page, x, y) {
            let art = self.page.iter().find_map(|(r, action)| match action {
                crate::story_editor::PagePress::Compose(crate::story_editor::ComposePress::Surface(i, art)) if r.has(x, y) => Some((*i, *art)),
                _ => None,
            });
            if story.compose_pointer_press(&press, art, (x, y)) { return Some(None); }
            return Some(story.page_press(press));
        }
        if let Some(pick) = hit(&self.tree, x, y) {
            self.pause_animatic();
            self.native.active = false;
            return Some(story.pick(pick));
        }
        if inside {
            if let Some((_, target, conflict)) = self.errors.iter().find(|(r, _, _)| r.has(x, y)) {
                if *conflict { return Some(Some(target.read())); }
                story.retry_timeline_save(target);
                return Some(None);
            }
            let fields = self.native.line.as_ref().zip(self.timeline).and_then(|(line, area)| line.entity_at(story, area, (x, y)));
            if let Some(fields) = fields {
                let fields = fields.iter().cloned().map(super::Action::Key).collect();
                self.menu = Some(super::Menu::new(fields, (x, y)));
                return Some(None);
            }
            self.focus_timeline_pick(story, x, y);
            self.timeline_input(story, Event::PressAt { at: (x, y), now_ns });
            return Some(None);
        }
        None
    }

    pub fn blur_timeline(&mut self, story: &mut Story) {
        self.native.pointer_focus = false;
        self.timeline_input(story, Event::Blur);
    }

    pub fn timeline_input(&mut self, story: &mut Story, event: Event<'_>) -> bool {
        if self.menu.is_some() && matches!(event, Event::AddKeyAt(..)) {
            return false;
        }
        let (Some(line), Some(area)) = (&mut self.native.line, self.timeline) else { return false };
        let before = line.line.playhead();
        let used = line.input(story, &self.native.rows, area, event);
        if let Some(head) = &mut self.native.playhead {
            let at = line.line.playhead();
            if used && at != before {
                head.seek(self.native.clock, at);
                self.native.active = true;
                self.native.seeked = true;
            }
        }
        used
    }

    pub fn timeline_key(&mut self, story: &mut Story, key: &str, shift: bool, command: bool) -> bool {
        if key == "Escape" && !shift && !command && story.script_target.is_some() {
            story.cancel_script();
            self.script.clear();
            return true;
        }
        if self.menu.is_some() {
            return false;
        }
        (key == "Escape" && self.timeline_input(story, Event::Cancel))
            || (self.native.pointer_focus && self.timeline_input(story, Event::Key { key, shift, command }))
    }

    pub fn native_wheel(&mut self, story: &mut Story, (x, y): (f32, f32), delta: (f32, f32), zoom: bool, panel: bool) -> bool {
        if let Some(menu) = &mut self.menu {
            menu.scroll(-delta.1);
            return true;
        }
        if panel || !self.timeline.is_some_and(|r| r.has(x, y)) {
            return false;
        }
        self.timeline_input(story, Event::Wheel { at: (x, y), delta, zoom });
        true
    }

}
