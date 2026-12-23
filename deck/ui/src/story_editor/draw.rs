use super::{representation_style, scene_title, Controls, InspectorPress, Key, stage_hit, Pick, ScriptPanel, ScriptPress, StageHits, StageLayout, StagePicture, StageRequest, Story};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::{self, fit_sans, TreeRow};
use deck_kit::editor::floats::{self, Corner, Floats, Metrics, Place, Shown, Spec};
use deck_story::story::Representation;

pub const TREE: Spec = Spec {
    id: "story", name: "Story", icon: "tree", about: "Toons, chapters and their representations.",
    place: Place::at(Corner::TopLeft, 0.0, 0.0), essential: true, inline: false,
};
pub const INSPECTOR: Spec = Spec {
    id: "inspector", name: "Inspector", icon: "inspector", about: "The selected representation.",
    place: Place::at(Corner::TopRight, 0.0, 0.0), essential: true, inline: false,
};
pub const SCRIPT: Spec = Spec {
    id: "script", name: "Script", icon: "entry", about: "A story scene's script piece; edit its text in the Inspector.",
    place: Place::at(Corner::BottomRight, 0.0, 0.0).closed(), essential: false, inline: false,
};
pub const CANVAS: Spec = Spec {
    id: "canvas", name: "Canvas", icon: "nodes", about: "The selected representation's spore canvas: its run results and pick (#1114).",
    place: Place::at(Corner::BottomLeft, 0.0, 0.0).closed(), essential: false, inline: false,
};
pub const PAGE: Spec = Spec {
    id: "page", name: "Page", icon: "book", about: "A webtoon scene's page: its slices in the renderer, vertical or horizontal (#1111).",
    place: Place::at(Corner::BottomRight, 0.0, 0.0), essential: false, inline: false,
};

pub use CANVAS as CANVAS_PANEL;
pub use PAGE as PAGE_PANEL;
pub use INSPECTOR as INSPECTOR_PANEL;
pub use SCRIPT as SCRIPT_PANEL;
pub use TREE as STORY_PANEL;

pub type Hits = Vec<(Rect, Pick)>;

impl Story {
    pub fn panels(&self, d: &DrawList, t: &Tokens) -> Vec<Shown> {
        let text = match (self.canvas_inspector(), self.shot_inspector()) {
            (Some(view), _) => view.words(),
            (None, Some(view)) => Some(view.action),
            (None, None) => self.inspector().and_then(|view| view.script_text),
        };
        let wrapped = text.map_or(0, |text| {
            controls::text_lines(d, t.size.font, &text, t.size.rem(13.0) - 2.0 * t.size.pad).len()
                .saturating_sub(text.split('\n').count())
        });
        let rows = self.rows().len() + usize::from(self.status.is_some());
        #[cfg(not(target_arch = "wasm32"))]
        let inspector = (t.size.rem(16.0), t.size.tree_row * (self.inspector_rows() + wrapped).max(4) as f32 + t.size.row * self.look_rows() as f32);
        #[cfg(target_arch = "wasm32")]
        let inspector = (t.size.rem(15.0), t.size.tree_row * (self.inspector_rows() + wrapped).max(4) as f32);
        let mut shown = vec![
            Shown { id: TREE.id, content: (t.size.rem(24.0), t.size.tree_row * rows.max(1) as f32 + t.size.edge + t.size.row) },
            Shown { id: INSPECTOR.id, content: inspector },
        ];
        if let Some(panel) = self.script_panel() {
            let height = match panel {
                ScriptPanel::View(view) => t.size.tree_row * (1 + view.text.lines().count()) as f32,
                ScriptPanel::Pick(pick) => t.size.tree_row * (1 + pick.candidates.iter().map(|c| c.scenes.len()).sum::<usize>()) as f32
                    + t.size.row * pick.candidates.len() as f32,
            };
            shown.push(Shown { id: SCRIPT.id, content: (t.size.rem(34.0), height.max(t.size.tree_row * 4.0)) });
        }
        if self.canvas_open() {
            shown.push(Shown { id: CANVAS.id, content: (t.size.rem(34.0), t.size.rem(20.0)) });
        }
        if self.page().is_some() {
            shown.push(Shown { id: PAGE.id, content: (t.size.rem(34.0), self.page_height(t).clamp(t.size.rem(6.0), t.size.rem(36.0))) });
        }
        shown
    }

    /// `visible` is the panel's viewport: the footer stays at its foot while the rows scroll
    pub fn draw_tree(&self, d: &mut DrawList, t: &Tokens, (area, visible): (Rect, Rect), pointer: (f32, f32), hits: &mut Hits) {
        let all = self.rows();
        // #1122: the one filter icon of every editor tree; here its entries are all, the origin, what a storyfront
        // picks and each representation kind the context holds
        let (entries, choices, selected) = self.filter_entries(&all);
        let filter_now = self.filter_now(&all);
        let tree_rows: Vec<TreeRow> = all.iter().map(|(row, _, _)| row.clone()).collect();
        let matched: Vec<bool> = all.iter().map(|(_, _, kind)| self.filter_matches(kind, filter_now)).collect();
        let keep = controls::kept_rows_with_ancestors(&tree_rows, &matched);
        let (rows, actions): (Vec<TreeRow>, Vec<Option<Pick>>) = all
            .into_iter()
            .zip(keep)
            .filter(|(_, keep)| *keep)
            .map(|((row, pick, _), _)| (row, pick))
            .unzip();
        let add = self.can_add();
        let filter = controls::TreeFilter { entries: &entries, selected, open: self.filter_open };
        let laid = controls::tree_with_footer_filter(d, t, area, &rows, visible, pointer, controls::TreeActions { add, filter: Some(filter) });
        hits.extend(laid.rows.into_iter().zip(actions).filter_map(|(r, action)| Some((r, action?))));
        for (i, r) in laid.filter_choices.into_iter().enumerate() {
            if let Some(choice) = choices.get(i) {
                hits.push((r, Pick::FilterPick(*choice)));
            }
        }
        if let Some(r) = laid.filter_button {
            hits.push((r, Pick::Filter));
        }
        if add {
            hits.push((laid.add, Pick::Add));
        }
        if let Some(status) = &self.status {
            let y = area.y + laid.height;
            line(d, t, Rect { y, ..area }, status, t.color.muted);
        }
    }

    pub fn draw_inspector(&self, d: &mut DrawList, t: &Tokens, area: Rect, hits: &mut Vec<(Rect, InspectorPress)>) {
        hits.clear();
        if self.composing() {
            self.draw_compose_inspector(d, t, area, hits);
        } else if let Some(view) = self.canvas_inspector() {
            view.draw(d, t, area, hits);
        } else if let Some(view) = self.shot_inspector() {
            view.draw(d, t, area, hits);
        } else if let Some(view) = self.inspector() {
            let mut view_area = area;
            if self.page().is_some() {
                let r = controls::button(d, t, (area.x, area.y, t.size.row), "Compose page", "button_plain", "rest");
                hits.push((r, InspectorPress::Compose(super::ComposePress::Start)));
                view_area.y += t.size.row;
                view_area.h -= t.size.row;
            }
            view.draw(d, t, view_area, hits);
        }
    }

    pub fn draw_script(&self, d: &mut DrawList, t: &Tokens, area: Rect, hits: &mut Vec<(Rect, ScriptPress)>) {
        hits.clear();
        let Some(panel) = self.script_panel() else { return };
        let mut y = area.y;
        match panel {
            ScriptPanel::View(view) => {
                let where_ = view.locale.as_deref().map_or(view.reference.clone(), |locale| format!("{} · {locale}", view.reference));
                row(d, t, area, &mut y, &format!("Scene {}", view.scene), &where_);
                for text in view.text.lines() {
                    line(d, t, Rect { y, ..area }, text, t.color.text);
                    y += t.size.tree_row;
                }
            }
            ScriptPanel::Pick(pick) => {
                line(d, t, Rect { y, ..area }, "Attach a script scene", t.color.muted);
                y += t.size.tree_row;
                for candidate in &pick.candidates {
                    y += controls::section(d, t, area.x, y, area.w, &candidate.reference, false);
                    for (number, heading) in candidate.scenes.iter() {
                        let top = y;
                        row(d, t, area, &mut y, &format!("Scene {number}"), heading);
                        hits.push((Rect { x: area.x, y: top, w: area.w, h: y - top },
                            ScriptPress::Scene { reference: candidate.reference.clone(), number: *number }));
                    }
                }
            }
        }
    }

    pub fn draw_stage(&self, d: &mut DrawList, t: &Tokens, area: Rect) {
        let Some((scene, rep)) = self.stage_selection() else { return };
        let (kind, icon) = representation_style(rep);
        let icon_size = t.size.rem(2.5);
        let middle = area.x + area.w * 0.5;
        let y = area.y + (area.h - icon_size - 3.0 * t.size.tree_row) * 0.5;
        d.icon(middle - icon_size * 0.5, y, icon_size, icon, t.color.text);
        for (i, (text, ink)) in [
            (kind.to_string(), t.color.text),
            (scene_title(scene).to_string(), t.color.muted),
            (description(rep), t.color.muted),
        ].into_iter().enumerate() {
            let text = fit_sans(d, t.size.font, &text, area.w - t.size.gap);
            let x = middle - d.sans_width(t.size.font, &text) * 0.5;
            d.sans(x, y + icon_size + (i as f32 + 0.4) * t.size.tree_row, t.size.font, &text, ink);
        }
        if self.selected_shot().is_some() && self.stage_scene().is_none() {
            let text = "The canon has no scene camera";
            let x = middle - d.sans_width(t.size.font, text) * 0.5;
            d.sans(x, y + icon_size + 3.4 * t.size.tree_row, t.size.font, text, t.color.muted);
        }
    }
}

fn row(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, label: &str, value: &str) {
    controls::row(d, t, area, y, label, value);
}

fn line(d: &mut DrawList, t: &Tokens, area: Rect, text: &str, ink: [f32; 4]) {
    let text = fit_sans(d, t.size.font, text, area.w - 2.0 * t.size.pad);
    d.sans(area.x + t.size.pad, area.y + t.size.pad, t.size.font, &text, ink);
}

fn description(rep: &Representation) -> String {
    match rep {
        Representation::Script { reference, scene, .. } => format!("Scene {scene} ({reference})"),
        Representation::Webtoon { group, .. } => {
            let slices = group.get("slices").and_then(serde_json::Value::as_array).map_or(0, Vec::len);
            match group.get("renderer").and_then(|r| r["type"].as_str()) {
                Some(renderer) => format!("{slices} slices ({renderer})"),
                None => format!("{slices} slices"),
            }
        }
        _ => rep.reference().unwrap_or(rep.id()).into(),
    }
}

/// The canvas host uses the same content and kit panels as the editor.
pub struct BrowserView {
    panels: Floats,
    controls: Controls,
    stage_hits: StageHits,
    script_seen: u64,
    canvas_seen: u64,
}

impl Default for BrowserView {
    fn default() -> Self {
        Self { panels: Floats::new(&[TREE, INSPECTOR, SCRIPT, CANVAS, PAGE]), controls: Controls::default(), stage_hits: Vec::new(), script_seen: 0, canvas_seen: 0 }
    }
}

impl BrowserView {
    pub fn layout(&mut self, story: &Story, d: &mut DrawList, t: &Tokens, area: Rect, pointer: (f32, f32)) -> (Rect, Option<StageLayout>) {
        self.stage_hits.clear();
        if self.script_seen != story.script_serial() {
            self.script_seen = story.script_serial();
            if story.script_panel().is_some() {
                self.panels.reopen(SCRIPT.id);
            }
        }
        if self.canvas_seen != story.canvas_serial() {
            self.canvas_seen = story.canvas_serial();
            if story.canvas_open() {
                self.panels.reopen(CANVAS.id);
            }
        }
        let metrics = Metrics::of(t, d);
        self.panels.measure_names(|name| d.sans_width(t.size.font, name));
        let stage = self.controls.draw_timeline(story, d, t, area, pointer);
        self.panels.layout(stage, &[], &story.panels(d, t), metrics);
        (stage, story.stage_scene().and_then(|_| StageLayout::new(t, area, stage, &self.panels)))
    }

    pub fn draw_scene(&mut self, story: &Story, d: &mut DrawList, t: &Tokens, layout: StageLayout, picture: StagePicture<'_>, pointer: (f32, f32)) {
        story.draw_scene_stage(d, t, layout, picture, pointer, &mut self.stage_hits);
    }

    pub fn draw_panels(&mut self, story: &Story, d: &mut DrawList, t: &Tokens, area: Rect, pointer: (f32, f32)) {
        self.controls.inspector.clear();
        self.controls.script.clear();
        self.controls.page.clear();
        for id in self.panels.paint_order() {
            let (Some(spec), Some(view)) = (self.panels.spec(id), self.panels.view(id)) else { continue };
            floats::begin(d, t, spec, &view, pointer);
            if let Some(area) = self.panels.content(id) {
                if id == TREE.id {
                    story.draw_tree(d, t, (area, view.content), pointer, &mut self.controls.tree);
                    floats::clip_hits(&view, &mut self.controls.tree, 0);
                    floats::clip_hits_under(&self.panels.above(id), &mut self.controls.tree, 0);
                } else if id == SCRIPT.id {
                    story.draw_script(d, t, area, &mut self.controls.script);
                    floats::clip_hits(&view, &mut self.controls.script, 0);
                    floats::clip_hits_under(&self.panels.above(id), &mut self.controls.script, 0);
                } else if id == CANVAS.id {
                    // the slot's canvas itself is drawn by the deck editor (deck-spores); the browser workspace
                    // joins it when its side of #1114 lands
                    let text = fit_sans(d, t.size.font, "The slot's canvas opens in the deck editor.", area.w - 2.0 * t.size.pad);
                    d.sans(area.x + t.size.pad, area.y + t.size.pad, t.size.font, &text, t.color.muted);
                } else if id == PAGE.id {
                    story.draw_page(d, t, area, pointer, &mut self.controls.page);
                    floats::clip_hits(&view, &mut self.controls.page, 0);
                    floats::clip_hits_under(&self.panels.above(id), &mut self.controls.page, 0);
                } else {
                    story.draw_inspector(d, t, area, &mut self.controls.inspector);
                    floats::clip_hits(&view, &mut self.controls.inspector, 0);
                    floats::clip_hits_under(&self.panels.above(id), &mut self.controls.inspector, 0);
                }
            }
            floats::end(d, &view);
        }
        self.controls.draw_menu(d, t, area, pointer);
    }

    pub fn press(&mut self, story: &mut Story, (x, y): (f32, f32), cameras: &[String]) -> Option<StageRequest> {
        if let Some(request) = self.controls.menu_press(story, (x, y)) {
            self.stage_hits.clear();
            return request.map(StageRequest::Read);
        }
        if self.panels.press(x, y) {
            if self.panels.closed(SCRIPT.id) {
                story.cancel_script();
                self.controls.script.clear();
            }
            return None;
        }
        self.panels.raise_at(x, y);
        let panel = self.panels.covers(x, y);
        if let Some(request) = self.controls.press(story, (x, y), panel) {
            self.stage_hits.clear();
            return request.map(StageRequest::Read);
        }
        if let Some(press) = super::inspector_hit(&self.controls.inspector, x, y) {
            story.inspector_press(press);
            self.stage_hits.clear();
            return None;
        }
        if let Some(press) = script_hit(&self.controls.script, x, y) {
            story.script_press(press);
            self.stage_hits.clear();
            return None;
        }
        if let Some(press) = super::page_hit(&self.controls.page, x, y) {
            story.page_press(press);
            self.stage_hits.clear();
            return None;
        }
        if panel {
            return None;
        }
        story.stage_action(stage_hit(&self.stage_hits, x, y)?, cameras)
    }

    pub fn replay_hits(&self) -> (&Hits, &Hits, &StageHits, Option<(String, Rect)>) {
        (&self.controls.tree, self.controls.timeline_hits(), &self.stage_hits, self.controls.context_hit())
    }

    pub fn context(&mut self, story: &Story, x: f32, y: f32) -> bool {
        self.controls.context(story, (x, y), self.panels.covers(x, y))
    }

    pub fn key(&mut self, story: &mut Story, key: Key, repeat: bool) -> bool {
        let used = self.controls.key(story, key, repeat).is_some();
        if used {
            self.stage_hits.clear();
        }
        used
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.panels.drag_to(x, y);
    }

    pub fn release(&mut self) {
        self.panels.release();
    }

    pub fn wheel(&mut self, x: f32, y: f32, steps: f32) -> bool {
        self.controls.wheel((x, y), steps, self.panels.covers(x, y)) || self.panels.wheel(x, y, steps)
    }
}

pub fn script_hit(hits: &[(Rect, ScriptPress)], x: f32, y: f32) -> Option<ScriptPress> {
    hits.iter().find(|(r, _)| r.has(x, y)).map(|(_, press)| press.clone())
}

pub fn hit(hits: &Hits, x: f32, y: f32) -> Option<Pick> {
    hits.iter().rev().find(|(r, _)| r.has(x, y)).map(|(_, pick)| pick.clone())
}

#[cfg(test)]
mod script_tests {
    use super::*;
    use crate::story_editor::{tests::vector_story, InspectorPress, Piece};
    use deck_kit::base::tokens::{Theme, BASE};

    #[test]
    fn inspector_draws_every_script_byte_as_editable_wrapped_rows_and_shots_show_script() {
        let mut story = vector_story();
        story.open_chapter(super::super::ChapterKey::parse("chapter:catpope:3").unwrap());
        story.pick(Pick::Scene("story-25".into()));
        story.pick(Pick::Representation("story-25-script".into()));
        story.inspector_press(InspectorPress::EditScript);
        let text = "Ä very long script line with enough words to wrap across many inspector rows 日本語.\n\nEnd.";
        story.edit_script_field(|field| { field.select_all(); field.insert(text); });
        let t = Tokens::new(Theme::Night, BASE);
        let mut d = DrawList::new(0.6);
        let lines = controls::text_lines(&d, t.size.font, text, t.size.rem(13.0) - 2.0 * t.size.pad);
        assert!(lines.len() > text.split('\n').count());
        for (offset, line) in lines { assert_eq!(text.get(offset..offset+line.len()), Some(line)); }
        let mut hits = Vec::new();
        story.draw_inspector(&mut d, &t, Rect { x:0.0, y:0.0, w:t.size.rem(16.0), h:2000.0 }, &mut hits);
        assert!(hits.iter().any(|(_, press)| *press == InspectorPress::ScriptCursor(text.len())));
        assert!(d.texts().contains(&"End."));
        story.pick(Pick::Shots);
        assert!(story.rows().iter().any(|(row, pick, _)| matches!(pick, Some(Pick::Shot(_))) && row.detail == "Script"));
    }

    #[test]
    fn shared_float_scroll_reaches_later_real_scene_and_long_text_and_close_clears_hits() {
        let mut story = vector_story();
        story.open_chapter(super::super::ChapterKey::parse("chapter:catpope:3").unwrap());
        story.pick(Pick::Scene("story-25".into()));
        story.pick(Pick::Representation("story-25-blocking".into()));
        let mut text = "# 1. Chapter\n".to_string();
        for n in 101..=160 {
            text.push_str(&format!("{n}  INT. ROOM {n}\n"));
            for line in 0..80 { text.push_str(&format!("scene {n} line {line}\n")); }
        }
        story.receive_script("season-script:catpope:1".into(), Some("en".into()), serde_json::json!({"text":text})).unwrap();
        story.inspector_press(InspectorPress::Attach(Piece::Script));
        let t = Tokens::new(Theme::Night, BASE);
        let area = Rect { x:0.0, y:0.0, w:1200.0, h:800.0 };
        let mut d = DrawList::new(0.6);
        let mut browser = BrowserView::default();
        browser.layout(&story, &mut d, &t, area, (-1.0,-1.0));
        browser.draw_panels(&story, &mut d, &t, area, (-1.0,-1.0));
        assert!(!browser.controls.script.iter().any(|(_, p)| matches!(p, ScriptPress::Scene {number:160,..})));
        let v = browser.panels.view(SCRIPT.id).unwrap();
        assert!(v.over > 0.0);
        let at = (v.content.x + 10.0, v.content.y + 10.0);
        for _ in 0..300 { browser.wheel(at.0, at.1, -1.0); }
        browser.layout(&story, &mut d, &t, area, at);
        browser.draw_panels(&story, &mut d, &t, area, at);
        let (r, _) = browser.controls.script.iter().find(|(_, p)| matches!(p, ScriptPress::Scene {number:160,..})).expect("last real scene after 60 choices");
        let at = (r.x+r.w/2.0, r.y+r.h/2.0);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut native = Controls::default();
            native.script = browser.controls.script.clone();
            assert_eq!(native.press_at(&mut story, at, true, 1), Some(None));
        }
        #[cfg(target_arch = "wasm32")]
        browser.press(&mut story, at, &[]);
        let saves = story.take_timeline_saves();
        assert_eq!(saves[0].content["scenes"][0]["representations"].as_array().unwrap().last().unwrap()["scene"], 160);
        assert!(story.show_script_scene("season-script:catpope:1",160));
        browser.layout(&story, &mut d, &t, area, at);
        browser.draw_panels(&story, &mut d, &t, area, at);
        let v = browser.panels.view(SCRIPT.id).unwrap();
        assert!(v.over > 0.0);
        let at = (v.content.x+10.0,v.content.y+10.0);
        for _ in 0..300 { browser.wheel(at.0, at.1,-1.0); }
        browser.layout(&story,&mut d,&t,area,at);
        let v = browser.panels.view(SCRIPT.id).unwrap();
        assert_eq!(v.scroll, v.over);
        browser.draw_panels(&story,&mut d,&t,area,at);
        let close = browser.panels.view(SCRIPT.id).unwrap().close;
        browser.press(&mut story,(close.x+close.w/2.0,close.y+close.h/2.0),&[]);
        assert!(story.script_panel().is_none());
        assert!(browser.controls.script.is_empty());
    }
}
