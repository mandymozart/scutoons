use super::{hit, Controls, DrawList, Pick, Read, Rect, Story, Tokens};
use crate::story_editor::timeline::StoryLine;
use deck_kit::editor::timeline::Event;
use serde_json::Value;

#[derive(Default)]
pub(super) struct NativeTimeline {
    line: Option<StoryLine>,
    rows: Vec<(String, Pick)>,
    pointer_focus: bool,
}

impl NativeTimeline {
    pub(super) fn probe(&self, area: Rect) -> Option<Value> {
        Some(self.line.as_ref()?.probe(area))
    }

    pub(super) fn navigation_changed(&mut self) {
        self.line = None;
        self.pointer_focus = false;
    }
}

impl Controls {
    pub fn draw_native_timeline(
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
        self.errors.clear();
        self.native.line = StoryLine::for_story(story, self.native.line.take(), t);
        let Some(widget) = &mut self.native.line else { return area };
        if !widget.line.dragging() {
            self.native.rows = story.timeline_items();
        }
        widget.sync(story, &self.native.rows);
        let h = (widget.line.height(t) + t.size.row).min(area.h * 0.6);
        let line = Rect { y: area.y + area.h - h, h, ..area };
        widget.line.draw(d, t, line);
        self.errors = widget.error_buttons(story, d, t, line, pointer);
        self.items.extend(widget.line.clip_rects(t, line).into_iter().zip(&self.native.rows)
            .filter_map(|(rect, (_, pick))| Some((rect?, pick.clone()))));
        self.timeline = Some(line);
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
        if let Some(pick) = hit(&self.tree, x, y) {
            return Some(story.pick(pick));
        }
        if inside {
            if let Some((_, target, conflict)) = self.errors.iter().find(|(r, _, _)| r.has(x, y)) {
                if *conflict { return Some(Some(target.read())); }
                story.retry_timeline_save(target);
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
        line.input(story, &self.native.rows, area, event)
    }

    pub fn timeline_key(&mut self, story: &mut Story, key: &str, shift: bool, command: bool) -> bool {
        if self.menu.is_some() {
            return false;
        }
        (key == "Escape" && self.timeline_input(story, Event::Cancel))
            || (self.native.pointer_focus && self.timeline_input(story, Event::Key { key, shift, command }))
    }

    pub fn native_wheel(&mut self, story: &mut Story, (x, y): (f32, f32), delta: (f32, f32), zoom: bool, panel: bool) -> bool {
        if self.menu.is_some() {
            return true;
        }
        if panel || !self.timeline.is_some_and(|r| r.has(x, y)) {
            return false;
        }
        self.timeline_input(story, Event::Wheel { at: (x, y), delta, zoom });
        true
    }

}
