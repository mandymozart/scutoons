use crate::surface::{err, pictures, CanvasSurface, PICTURES_W};
use deck_kit::base::tokens::{Theme, Tokens, BASE};
use deck_space::story_stage::{Stage, Target};
use deck_ui::story_editor::{BrowserView, Key, StagePicture, StageRequest, Story};
use std::path::Path;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct StoryWorkspace {
    surface: CanvasSurface,
    story: Story,
    stage: Stage,
    view: BrowserView,
    tokens: Tokens,
    pointer: (f32, f32),
}

#[wasm_bindgen]
impl StoryWorkspace {
    pub async fn create(canvas: web_sys::HtmlCanvasElement, prefer: String) -> Result<StoryWorkspace, JsValue> {
        Ok(Self {
            surface: CanvasSurface::create(canvas, &prefer).await?,
            story: Story::with_inspector_review(|doc, chapter, scene, rep| {
                deck_spores::results::story::review(doc, chapter, scene, rep)
                    .map(|review| review.map(|review| review.orphaned))
            }),
            stage: Stage::default(),
            view: BrowserView::default(),
            tokens: Tokens::new(Theme::Night, BASE),
            pointer: (-1.0, -1.0),
        })
    }

    pub fn load_fixture(&mut self, text: &str) -> Result<(), JsValue> {
        let mut story = Story::with_inspector_review(|doc, chapter, scene, rep| {
            deck_spores::results::story::review(doc, chapter, scene, rep)
                .map(|review| review.map(|review| review.orphaned))
        });
        let mut stage = Stage::default();
        story.load_fixture(text).map_err(err)?;
        stage.load_fixture(text).map_err(err)?;
        self.story = story;
        self.stage = stage;
        self.view = BrowserView::default();
        self.surface.repaint();
        Ok(())
    }

    pub fn saved_fixture(&self) -> Option<String> {
        self.story.saved_fixture()
    }

    pub fn fixture_probe(&self) -> String {
        use deck_kit::base::draw::Rect;
        use serde_json::json;
        let point = |r: Rect| [r.x + r.w * 0.5, r.y + r.h * 0.5];
        let (tree, timeline, stage, menu) = self.view.replay_hits();
        let picks = |hits: &deck_ui::story_editor::Hits| {
            hits.iter().map(|(r, pick)| (format!("{pick:?}"), point(*r))).collect::<std::collections::BTreeMap<_, _>>()
        };
        json!({
            "tree": picks(tree),
            "timeline": picks(timeline),
            "stage": stage.iter().map(|(r, action)| (format!("{action:?}"), point(*r))).collect::<std::collections::BTreeMap<_, _>>(),
            "menu": menu.map(|(label, r)| (label, point(r))),
            "scene": self.story.stage_scene(),
            "open": self.story.open_request,
            "attach": self.story.attach_request.map(|piece| piece.kind()),
            "script": self.story.script_request.as_ref().map(|request| json!({
                "reference": request.reference,
                "scene": request.scene,
                "attach": request.attach,
            })),
            "scriptPanel": self.story.script_panel().map(|panel| match panel {
                deck_ui::story_editor::ScriptPanel::View(view) => json!({"view": {"reference": view.reference, "scene": view.scene, "heading": view.heading, "text": view.text}}),
                deck_ui::story_editor::ScriptPanel::Pick(pick) => json!({"pick": pick.candidates.iter().map(|c| json!({"reference": c.reference, "scenes": c.scenes.iter().map(|(n, _)| *n).collect::<Vec<_>>()})).collect::<Vec<_>>()}),
            }),
            "shot": self.story.shot_key().map(|key| [&key.scene, &key.shot]),
            "stored": self.story.selected_shot().and_then(|shot| shot.camera.as_deref()),
            "rendered": self.stage.rendered_shot(),
            "cameras": self.stage.cameras(),
            "status": self.stage.status(),
            "level": format!("{:?}", self.story.level()),
        }).to_string()
    }

    pub fn set_theme(&mut self, day: bool) {
        self.tokens = Tokens::new(if day { Theme::Day } else { Theme::Night }, BASE);
        self.surface.repaint();
    }

    pub fn resize(&mut self, w: u32, h: u32, scale: f32) {
        self.surface.resize(w, h, scale);
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) {
        if matches!(self.view.press(&mut self.story, (x, y), self.stage.cameras()), Some(StageRequest::Save(_))) {
            self.story.finish_fixture_save();
        }
        self.story.finish_fixture_timeline_saves();
        self.pointer_move(x, y);
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
        self.view.move_to(x, y);
        self.surface.repaint();
    }

    pub fn pointer_up(&mut self) {
        self.view.release();
        self.surface.repaint();
    }

    pub fn context(&mut self, x: f32, y: f32) -> bool {
        let used = self.view.context(&self.story, x, y);
        if used {
            self.pointer = (x, y);
            self.surface.repaint();
        }
        used
    }

    pub fn key(&mut self, key: &str, repeat: bool) -> bool {
        let key = match key {
            "Enter" => Key::Enter,
            "Escape" => Key::Escape,
            _ => return false,
        };
        let used = self.view.key(&mut self.story, key, repeat);
        if used {
            self.surface.repaint();
        }
        used
    }

    pub fn wheel(&mut self, x: f32, y: f32, steps: f32) -> bool {
        let used = self.view.wheel(x, y, steps);
        if used {
            self.surface.repaint();
        }
        used
    }

    pub fn frame(&mut self) -> Result<bool, JsValue> {
        // the slice text boxes' rastered letters (#1112) and the cells' live pictures (#1111 u6):
        // the atlas is repacked when either changed
        if self.story.refresh_lettering() | self.story.take_page_pictures_changed() {
            let mut atlas = pictures();
            let letters = self.story.lettering_pictures();
            if !letters.is_empty() {
                atlas = atlas.pack(PICTURES_W as usize, letters);
            }
            let page = self.story.page_cell_pictures();
            if !page.is_empty() {
                atlas = atlas.pack(PICTURES_W as usize, page);
            }
            self.surface.set_pictures(atlas);
        }
        self.stage.prepare(self.story.stage_scene());
        let mut d = self.surface.draw_list();
        let area = self.surface.area();
        let mut images = Vec::new();
        let (stage_area, layout) = self.view.layout(&self.story, &mut d, &self.tokens, area, self.pointer);
        if let Some(layout) = layout {
            let status = self.stage.status().map(str::to_string);
            let cameras = self.stage.cameras().to_vec();
            let (mut marks, mut floor, mut open) = (Vec::new(), Vec::new(), Vec::new());
            if let Some(frame) = self.stage.frame() {
                let (device, queue, scale) = self.surface.graphics();
                let mut encoder = device.create_command_encoder(&Default::default());
                let [r, g, b, _] = self.tokens.color.stage;
                let mut target = Target { device, queue, encoder: &mut encoder, scale, ground: [r, g, b], sets: Path::new("") };
                let picture = frame.draw(&mut target, (Some(layout.scene), layout.camera), self.story.through(), &self.story.stage_look(), |_| {
                    use deck_space::space::{figure::Figures, portrait::Portraits};
                    (Portraits::manual(), Figures::manual())
                });
                queue.submit([encoder.finish()]);
                if let Some((view, fresh)) = picture.overview {
                    images.push((layout.scene, view, fresh));
                }
                if let Some((view, fresh)) = picture.camera {
                    images.push((layout.camera, view, fresh));
                }
                marks = picture.marks;
                floor = picture.floor;
                open = picture.open;
            }
            let picture = StagePicture { cameras: &cameras, marks: &marks, floor: &floor, open: &open, error: status.as_deref() };
            self.view.draw_scene(&self.story, &mut d, &self.tokens, layout, picture, self.pointer);
        } else {
            self.story.draw_stage(&mut d, &self.tokens, stage_area);
        }
        self.view.draw_panels(&self.story, &mut d, &self.tokens, area, self.pointer);
        self.surface.paint_with(d, self.tokens.color.stage, &images)
    }
}
