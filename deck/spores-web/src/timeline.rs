use super::surface::CanvasSurface;
use deck_kit::base::tokens::{Theme, Tokens, BASE};
use deck_kit::editor::timeline::{Clip, Event, RulerMode, Timeline};
use wasm_bindgen::prelude::*;

const RULER_MODES: [(&str, RulerMode); 3] = [
    ("time", RulerMode::Time),
    ("beats", RulerMode::Beats),
    ("both", RulerMode::Both),
];

#[wasm_bindgen]
pub struct TimelineSample {
    surface: CanvasSurface,
    tokens: Tokens,
    timeline: Timeline,
}

#[wasm_bindgen]
impl TimelineSample {
    pub async fn create(
        canvas: web_sys::HtmlCanvasElement,
        prefer: String,
    ) -> Result<TimelineSample, JsValue> {
        let lanes = ["Picture", "Sound", "Titles"].map(str::to_string).to_vec();
        let clips = [
            (0, "Opening", 1.0, 9.0),
            (0, "Wide shot", 11.0, 20.0),
            (1, "Room tone", 2.0, 18.0),
            (1, "Music", 19.0, 29.0),
            (2, "Intro", 3.0, 8.0),
            (2, "Credits", 23.0, 29.0),
        ]
        .into_iter()
        .map(|(lane, label, start, end)| Clip {
            lane,
            label: label.into(),
            start,
            end,
        })
        .collect();
        let mut timeline = Timeline::new(30.0, lanes, clips);
        timeline.set_playhead(6.0);
        Ok(Self {
            surface: CanvasSurface::create(canvas, &prefer).await?,
            tokens: Tokens::new(Theme::Night, BASE),
            timeline,
        })
    }

    pub fn set_theme(&mut self, day: bool) {
        self.tokens = Tokens::new(if day { Theme::Day } else { Theme::Night }, BASE);
        self.surface.repaint();
    }

    pub fn resize(&mut self, w: u32, h: u32, scale: f32) {
        self.surface.resize(w, h, scale);
    }

    pub fn ruler_mode(&self) -> String {
        RULER_MODES
            .iter()
            .find(|(_, mode)| *mode == self.timeline.ruler_mode())
            .map_or_else(String::new, |(name, _)| (*name).into())
    }

    pub fn set_ruler_mode(&mut self, name: &str) {
        if let Some((_, mode)) = RULER_MODES.iter().find(|(id, _)| *id == name) {
            self.timeline.set_ruler_mode(*mode);
        }
    }

    pub fn bpm(&self) -> f64 {
        (self.timeline.bpm() * 100.0).round() / 100.0
    }

    pub fn set_bpm(&mut self, bpm: f64) {
        self.timeline.set_bpm(bpm);
    }

    pub fn tap_tempo(&mut self, now_ms: f64) {
        self.timeline.tap_tempo((now_ms * 1_000_000.0) as u64);
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) -> bool {
        self.send(Event::Press(x, y))
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) -> bool {
        self.send(Event::Move(x, y))
    }

    pub fn pointer_up(&mut self) {
        self.send(Event::Release);
    }

    pub fn pointer_cancel(&mut self) {
        self.send(Event::Cancel);
    }

    pub fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32, zoom: bool) -> bool {
        self.send(Event::Wheel {
            at: (x, y),
            delta: (dx, dy),
            zoom,
        })
    }

    pub fn frame(&mut self) -> Result<bool, JsValue> {
        let mut list = self.surface.draw_list();
        self.timeline
            .draw(&mut list, &self.tokens, self.surface.area());
        self.surface.paint(list, self.tokens.color.stage)
    }

    fn send(&mut self, event: Event) -> bool {
        self.timeline
            .input(&self.tokens, self.surface.area(), event)
    }
}
