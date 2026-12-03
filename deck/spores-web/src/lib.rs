//! The Spores widget in the browser (#763): one weave (the spore contract's JSON) drawn by deck-spores into a canvas –
//! the head, the canvas laid out and painted, the press, wheel, drag and keys handled by the widget's own input – and
//! the gestures the creator carries out handed back as JSON from each frame. The page drives it: `create` on a canvas,
//! `resize` in device pixels, the pointer in CSS pixels, `frame` on every animation frame.
#![cfg(target_arch = "wasm32")]

mod surface;
mod timeline;
mod timeline_media;

use deck_kit::base::graph::Graph;
use deck_kit::base::tokens::{Theme, Tokens, BASE};
use deck_kit::editor::controls::Rect;
use deck_spores::input::{Event, Gesture, Key};
use deck_spores::{view, Hit, State};
use protocol::spore_network::{Canvas, Weave};
use surface::{err, CanvasSurface};
use wasm_bindgen::prelude::*;

type WeaveView = (Graph, Vec<(usize, Vec<usize>)>, Canvas);

#[wasm_bindgen]
pub struct Spores {
    surface: CanvasSurface,
    tokens: Tokens,
    state: State,
    weave: Option<WeaveView>,
    hits: Vec<(Rect, Hit)>,
    cursor: (f32, f32),
    gestures: Vec<serde_json::Value>,
}

#[wasm_bindgen]
impl Spores {
    /// The widget on the canvas, with WebGPU or WebGL2.
    pub async fn create(
        canvas: web_sys::HtmlCanvasElement,
        prefer: String,
    ) -> Result<Spores, JsValue> {
        Ok(Self {
            surface: CanvasSurface::create(canvas, &prefer).await?,
            tokens: Tokens::new(Theme::Night, BASE),
            state: State::default(),
            weave: None,
            hits: Vec::new(),
            cursor: (0.0, 0.0),
            gestures: Vec::new(),
        })
    }

    pub fn backend(&self) -> String {
        self.surface.backend.to_string()
    }

    pub fn set_theme(&mut self, night: bool) {
        self.tokens = Tokens::new(if night { Theme::Night } else { Theme::Day }, BASE);
        self.surface.repaint();
    }

    pub fn resize(&mut self, w: u32, h: u32, scale: f32) {
        self.surface.resize(w, h, scale);
    }

    /// The weave to show (the spore contract's JSON); a new level lets the selection go.
    pub fn set_weave(&mut self, json: &str) -> Result<(), JsValue> {
        let w: Weave = serde_json::from_str(json).map_err(err)?;
        let (g, frames) = deck_spores::weave::graph(&w);
        let canvas = w.canvas.clone().unwrap_or_default();
        if self.weave.as_ref().is_none_or(|(old, _, _)| old.nodes.iter().map(|n| &n.id).ne(g.nodes.iter().map(|n| &n.id))) {
            self.state.selected.clear();
            self.state.focus = None;
        }
        self.weave = Some((g, frames, canvas));
        Ok(())
    }

    /// The pointer moved to (x, y), CSS pixels in the canvas.
    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.cursor = (x, y);
        self.handle(Event::Drag { at: (x, y) });
    }

    /// A button pressed: 0 the left, 1 the middle (pans; the left pans while space is held).
    pub fn pointer_down(&mut self, x: f32, y: f32, button: u8, shift: bool) {
        self.cursor = (x, y);
        self.handle(Event::Shift(shift));
        if button == 1 || self.state.space {
            self.handle(Event::Grab { at: (x, y) });
            return;
        }
        let hit = self.hits.iter().rev().find(|(r, _)| r.has(x, y)).map(|(_, h)| *h);
        if let Some(hit) = hit {
            let hit = match hit {
                Hit::Node(i) if shift => Hit::NodeAlso(i),
                other => other,
            };
            self.handle(Event::Press { hit, at: (x, y) });
        }
    }

    pub fn pointer_up(&mut self) {
        self.handle(Event::Release);
    }

    /// the wheel at (x, y): `pinch` a trackpad's pinch (zooms), a trackpad's scroll pans (`fingers`), a mouse's notch zooms
    pub fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32, fingers: bool, pinch: bool) -> bool {
        self.handle(Event::Wheel { at: (x, y), delta: (dx, dy), fingers, pinch })
    }

    /// A key ("Tab", "Escape", "f", "g" with ctrl, " " for space down / up). True = the widget took it.
    pub fn key(&mut self, key: &str, down: bool, shift: bool, ctrl: bool) -> bool {
        self.handle(Event::Shift(shift));
        if key == " " {
            return self.handle(Event::Space(down && self.state.over(self.cursor.0, self.cursor.1)));
        }
        if !down {
            return false;
        }
        let key = match key {
            "Tab" => Key::Tab,
            "Escape" => Key::Escape,
            "f" | "F" => Key::Frame,
            "g" | "G" if ctrl => Key::Group,
            _ => return false,
        };
        self.handle(Event::Key { key, at: self.cursor })
    }

    /// what is selected, the focused spore first when there is one (JSON: ids)
    pub fn selection(&self) -> String {
        let mut ids: Vec<&String> = self.state.focus.iter().collect();
        ids.extend(self.state.selected.iter().filter(|s| Some(*s) != self.state.focus.as_ref()));
        serde_json::to_string(&ids).unwrap_or_default()
    }

    fn handle(&mut self, e: Event) -> bool {
        let (took, g) = self.state.handle(e);
        if let Some(g) = g {
            self.gestures.push(gesture_json(&g));
        }
        took
    }

    /// One frame at `secs` (the page's clock): the widget drawn; the gestures since the last frame (JSON array).
    pub fn frame(&mut self, secs: f64) -> Result<String, JsValue> {
        self.state.secs = secs as f32;
        let area = self.surface.area();
        let t = &self.tokens;
        let mut d = self.surface.draw_list();
        let empty = Graph::default();
        let (g, frames, doc) = match &self.weave {
            Some((g, f, c)) => (g, f.as_slice(), c),
            None => (&empty, &[][..], &Canvas::default()),
        };
        let mut hits = view::head(&mut d, t, &self.state, g, area);
        let canvas = Rect { x: 0.0, y: t.size.row, w: area.w, h: (area.h - t.size.row).max(0.0) };
        let laid = view::lay(t, &mut self.state, (g, frames, doc), self.cursor, canvas);
        let none = |_: &str| None;
        let lent = view::Lent { flow: Some(secs as f32), lifted: None, marked: &[], editing: &none };
        hits.extend(view::paint(&mut d, t, &mut self.state, (g, &laid, doc), lent, self.cursor));
        d.clip(None);
        self.hits = hits;
        if !self.surface.paint(d, t.color.surface)? {
            return Ok("[]".into());
        }
        let out = serde_json::Value::Array(std::mem::take(&mut self.gestures));
        Ok(out.to_string())
    }
}

/// a gesture as the page reads it: `{ "kind": …, … }`
fn gesture_json(g: &Gesture) -> serde_json::Value {
    use serde_json::json;
    match g {
        Gesture::Fold(id) => json!({ "kind": "fold", "spore": id }),
        Gesture::Group(ids) => json!({ "kind": "group", "spores": ids }),
        Gesture::Note(near) => json!({ "kind": "note", "near": near }),
        Gesture::RenameGroup(k) => json!({ "kind": "renameGroup", "group": k }),
        Gesture::RecolourGroup(k) => json!({ "kind": "recolourGroup", "group": k }),
        Gesture::FoldGroup(k) => json!({ "kind": "foldGroup", "group": k }),
        Gesture::EditNote(k) => json!({ "kind": "editNote", "note": k }),
        Gesture::TakePin((spore, out, port)) => json!({ "kind": "takePort", "spore": spore, "outlet": out, "port": port }),
        Gesture::TakeSpore { id, from } => json!({ "kind": "takeSpore", "spore": id, "at": [from.0, from.1] }),
    }
}
