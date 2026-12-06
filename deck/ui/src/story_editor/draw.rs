use super::{representation_style, scene_title, Controls, Key, stage_hit, Pick, StageHits, StageLayout, StagePicture, StageRequest, Story};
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

pub use INSPECTOR as INSPECTOR_PANEL;
pub use TREE as STORY_PANEL;

pub type Hits = Vec<(Rect, Pick)>;

impl Story {
    pub fn panels(&self, t: &Tokens) -> [Shown; 2] {
        let rows = self.rows().len() + usize::from(self.status.is_some());
        #[cfg(not(target_arch = "wasm32"))]
        let inspector = (t.size.rem(16.0), t.size.tree_row * 4.0 + t.size.row * self.look_rows() as f32);
        #[cfg(target_arch = "wasm32")]
        let inspector = (t.size.rem(15.0), t.size.tree_row * 4.0);
        [
            Shown { id: TREE.id, content: (t.size.rem(24.0), t.size.tree_row * rows as f32 + t.size.edge + t.size.row) },
            Shown { id: INSPECTOR.id, content: inspector },
        ]
    }

    /// `visible` is the panel's viewport: the footer stays at its foot while the rows scroll
    pub fn draw_tree(&self, d: &mut DrawList, t: &Tokens, (area, visible): (Rect, Rect), pointer: (f32, f32), hits: &mut Hits) {
        let (rows, actions): (Vec<_>, Vec<_>) = self.rows().into_iter().unzip();
        let add = self.can_add();
        let laid = controls::tree_with_footer(d, t, area, &rows, visible, pointer, add);
        hits.extend(laid.rows.into_iter().zip(actions).filter_map(|(r, action)| Some((r, action?))));
        if add {
            hits.push((laid.add, Pick::Add));
        }
        if let Some(status) = &self.status {
            let y = area.y + laid.height;
            line(d, t, Rect { y, ..area }, status, t.color.muted);
        }
    }

    pub fn draw_inspector(&self, d: &mut DrawList, t: &Tokens, mut area: Rect) {
        let Some((scene, rep)) = self.selection() else { return };
        let (kind, _) = representation_style(rep);
        let mark = if rep.id() == scene.canon { format!("{kind} (Canon)") } else { kind.into() };
        line(d, t, area, &mark, t.color.text);
        area.y += t.size.tree_row;
        line(d, t, area, rep.id(), t.color.muted);
        area.y += t.size.tree_row;
        line(d, t, area, &description(rep), t.color.muted);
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
}

impl Default for BrowserView {
    fn default() -> Self {
        Self { panels: Floats::new(&[TREE, INSPECTOR]), controls: Controls::default(), stage_hits: Vec::new() }
    }
}

impl BrowserView {
    pub fn layout(&mut self, story: &Story, d: &mut DrawList, t: &Tokens, area: Rect, pointer: (f32, f32)) -> (Rect, Option<StageLayout>) {
        self.stage_hits.clear();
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
        for id in self.panels.paint_order() {
            let (Some(spec), Some(view)) = (self.panels.spec(id), self.panels.view(id)) else { continue };
            floats::begin(d, t, spec, &view, pointer);
            if let Some(area) = self.panels.content(id) {
                if id == TREE.id {
                    story.draw_tree(d, t, (area, view.content), pointer, &mut self.controls.tree);
                    floats::clip_hits(&view, &mut self.controls.tree, 0);
                    floats::clip_hits_under(&self.panels.above(id), &mut self.controls.tree, 0);
                } else {
                    story.draw_inspector(d, t, area);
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

pub fn hit(hits: &Hits, x: f32, y: f32) -> Option<Pick> {
    hits.iter().find(|(r, _)| r.has(x, y)).map(|(_, pick)| pick.clone())
}
