use crate::surface::{err, CanvasSurface};
use deck_kit::base::tokens::{Theme, Tokens, BASE};
use deck_ui::story_editor::{BrowserView, Key, Story};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct StoryWorkspace {
    surface: CanvasSurface,
    story: Story,
    view: BrowserView,
    tokens: Tokens,
    pointer: (f32, f32),
}

#[wasm_bindgen]
impl StoryWorkspace {
    pub async fn create(canvas: web_sys::HtmlCanvasElement, prefer: String) -> Result<StoryWorkspace, JsValue> {
        Ok(Self {
            surface: CanvasSurface::create(canvas, &prefer).await?,
            story: Story::default(),
            view: BrowserView::default(),
            tokens: Tokens::new(Theme::Night, BASE),
            pointer: (-1.0, -1.0),
        })
    }

    pub fn load_fixture(&mut self, text: &str) -> Result<(), JsValue> {
        self.story.load_fixture(text).map_err(err)?;
        self.view = BrowserView::default();
        self.surface.repaint();
        Ok(())
    }

    pub fn set_theme(&mut self, day: bool) {
        self.tokens = Tokens::new(if day { Theme::Day } else { Theme::Night }, BASE);
        self.surface.repaint();
    }

    pub fn resize(&mut self, w: u32, h: u32, scale: f32) {
        self.surface.resize(w, h, scale);
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) {
        self.view.press(&mut self.story, (x, y));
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
        let mut d = self.surface.draw_list();
        self.view.draw(&self.story, &mut d, &self.tokens, self.surface.area(), self.pointer);
        self.surface.paint(d, self.tokens.color.stage)
    }
}
