use super::{representation_style, scene_title, Controls, InspectorPress, Key, stage_hit, Pick, ScriptPanel, ScriptPress, StageHits, StageLayout, StagePicture, StageRequest, Story};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::{self, fit_sans};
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
/// the read-only season script view and the scene pick an Inspector's Attach / Open on a script piece gives
/// (#1097 D4): the fetched draft's real text and scene numbers, never a note instead of the script
pub const SCRIPT: Spec = Spec {
    id: "script", name: "Script", icon: "entry", about: "A story scene's script piece: the season script's scene, read-only.",
    place: Place::at(Corner::BottomRight, 0.0, 0.0).closed(), essential: false, inline: false,
};

pub use INSPECTOR as INSPECTOR_PANEL;
pub use SCRIPT as SCRIPT_PANEL;
pub use TREE as STORY_PANEL;

pub type Hits = Vec<(Rect, Pick)>;

/// the most script lines the float asks room for
const SCRIPT_ROWS: usize = 40;

impl Story {
    pub fn panels(&self, t: &Tokens) -> Vec<Shown> {
        let rows = self.rows().len() + usize::from(self.status.is_some());
        let mut shown = vec![
            Shown { id: TREE.id, content: (t.size.rem(24.0), t.size.tree_row * rows.max(1) as f32) },
            Shown { id: INSPECTOR.id, content: (t.size.rem(15.0), t.size.tree_row * self.inspector_rows().max(4) as f32) },
        ];
        if let Some(panel) = self.script_panel() {
            let rows = match panel {
                ScriptPanel::View(view) => 3 + view.text.lines().count(),
                ScriptPanel::Pick(pick) => pick.candidates.iter().map(|c| 1 + c.scenes.len()).sum::<usize>() + 1,
            };
            shown.push(Shown { id: SCRIPT.id, content: (t.size.rem(34.0), t.size.tree_row * rows.min(SCRIPT_ROWS).max(4) as f32) });
        }
        shown
    }

    pub fn draw_tree(&self, d: &mut DrawList, t: &Tokens, area: Rect, pointer: (f32, f32), hits: &mut Hits) {
        let (rows, actions): (Vec<_>, Vec<_>) = self.rows().into_iter().unzip();
        let rects = controls::tree(d, t, area.x, area.y, area.w, &rows, pointer);
        hits.extend(rects.into_iter().zip(actions).filter_map(|(r, action)| Some((r, action?))));
        if let Some(status) = &self.status {
            let y = area.y + rows.len() as f32 * t.size.tree_row;
            line(d, t, Rect { y, ..area }, status, t.color.muted);
        }
    }

    pub fn draw_inspector(&self, d: &mut DrawList, t: &Tokens, area: Rect, hits: &mut Vec<(Rect, InspectorPress)>) {
        hits.clear();
        if let Some(view) = self.inspector() {
            view.draw(d, t, area, hits);
        }
    }

    /// The Script float's content: the read-only scene text of an open script piece, or the attach pick's
    /// proven season scripts with a scene row each (`hits` takes the rows a press answers through
    /// `script_press`).
    pub fn draw_script(&self, d: &mut DrawList, t: &Tokens, area: Rect, hits: &mut Vec<(Rect, ScriptPress)>) {
        hits.clear();
        let Some(panel) = self.script_panel() else { return };
        let mut y = area.y;
        match panel {
            ScriptPanel::View(view) => {
                let where_ = view.locale.as_deref().map_or(view.reference.clone(), |locale| format!("{} · {locale}", view.reference));
                row(d, t, area, &mut y, &format!("Scene {}", view.scene), &where_);
                for text in view.text.lines().take(SCRIPT_ROWS) {
                    line(d, t, Rect { y, ..area }, text, t.color.text);
                    y += t.size.tree_row;
                }
            }
            ScriptPanel::Pick(pick) => {
                line(d, t, Rect { y, ..area }, "Attach a script scene", t.color.muted);
                y += t.size.tree_row;
                for candidate in &pick.candidates {
                    y += controls::section(d, t, area.x, y, area.w, &candidate.reference, false);
                    for (number, heading) in candidate.scenes.iter().take(SCRIPT_ROWS) {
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
    controls::row(d, t, area, y, label, &fit_sans(d, t.size.font, value, area.w - t.size.rem(6.0)));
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
}

impl Default for BrowserView {
    fn default() -> Self {
        Self { panels: Floats::new(&[TREE, INSPECTOR, SCRIPT]), controls: Controls::default(), stage_hits: Vec::new(), script_seen: 0 }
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
        let metrics = Metrics::of(t, d);
        self.panels.measure_names(|name| d.sans_width(t.size.font, name));
        let stage = self.controls.draw_timeline(story, d, t, area, pointer);
        self.panels.layout(stage, &[], &story.panels(t), metrics);
        (stage, story.stage_scene().and_then(|_| StageLayout::new(t, stage, &self.panels)))
    }

    pub fn draw_scene(&mut self, story: &Story, d: &mut DrawList, t: &Tokens, layout: StageLayout, picture: StagePicture<'_>, pointer: (f32, f32)) {
        story.draw_scene_stage(d, t, layout, picture, pointer, &mut self.stage_hits);
    }

    pub fn draw_panels(&mut self, story: &Story, d: &mut DrawList, t: &Tokens, area: Rect, pointer: (f32, f32)) {
        self.controls.inspector.clear();
        self.controls.script.clear();
        for id in self.panels.paint_order() {
            let (Some(spec), Some(view)) = (self.panels.spec(id), self.panels.view(id)) else { continue };
            floats::begin(d, t, spec, &view, pointer);
            if let Some(area) = self.panels.content(id) {
                if id == TREE.id {
                    story.draw_tree(d, t, area, pointer, &mut self.controls.tree);
                    floats::clip_hits(&view, &mut self.controls.tree, 0);
                    floats::clip_hits_under(&self.panels.above(id), &mut self.controls.tree, 0);
                } else if id == SCRIPT.id {
                    story.draw_script(d, t, area, &mut self.controls.script);
                    floats::clip_hits(&view, &mut self.controls.script, 0);
                    floats::clip_hits_under(&self.panels.above(id), &mut self.controls.script, 0);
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
        if panel {
            return None;
        }
        story.stage_action(stage_hit(&self.stage_hits, x, y)?, cameras)
    }

    pub fn replay_hits(&self) -> (&Hits, &Hits, &StageHits, Option<(&'static str, Rect)>) {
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

/// the Script float's control under a point
pub fn script_hit(hits: &[(Rect, ScriptPress)], x: f32, y: f32) -> Option<ScriptPress> {
    hits.iter().find(|(r, _)| r.has(x, y)).map(|(_, press)| press.clone())
}

pub fn hit(hits: &Hits, x: f32, y: f32) -> Option<Pick> {
    hits.iter().find(|(r, _)| r.has(x, y)).map(|(_, pick)| pick.clone())
}
