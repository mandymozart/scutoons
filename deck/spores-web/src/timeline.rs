use super::surface::CanvasSurface;
use super::timeline_media;
use deck_core::curve::{Curve, Mode};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::{Theme, Tokens, BASE};
use deck_kit::editor::timeline::{
    Clip, CurveEdit, Event, KeyRow, KeyStyle, RulerMode, Timeline, NOT_RENDERED,
};
use wasm_bindgen::prelude::*;

const RULER_MODES: [(&str, RulerMode); 3] = [
    ("time", RulerMode::Time),
    ("beats", RulerMode::Beats),
    ("both", RulerMode::Both),
];
fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Step => "Step",
        Mode::Linear => "Linear",
        Mode::Bezier => "Bezier",
        Mode::Ease => "Ease",
    }
}

#[wasm_bindgen]
pub struct TimelineSample {
    surface: CanvasSurface,
    tokens: Tokens,
    timeline: Timeline,
    video_aspect: f32,
}

#[wasm_bindgen]
impl TimelineSample {
    pub async fn create(
        canvas: web_sys::HtmlCanvasElement,
        prefer: String,
    ) -> Result<TimelineSample, JsValue> {
        let lanes = ["Picture", "Sound", "Titles"].map(str::to_string).to_vec();
        let clips = [
            (0, "Opening", 0.1, 1.2),
            (0, "Wide shot", 1.5, 2.7),
            (1, "Room tone", 0.3, 2.4),
            (1, "Music", 2.6, 3.9),
            (2, "Intro", 0.4, 1.1),
            (2, "Credits", 3.0, 3.9),
        ]
        .into_iter()
        .map(|(lane, label, start, end)| Clip {
            lane,
            label: label.into(),
            start,
            end,
        })
        .collect();
        let mut timeline = Timeline::new(4.0, lanes, clips);
        timeline.set_key_row(0, opacity_keys());
        let sound = timeline_media::sound()?;
        let (video, pictures, video_aspect) = timeline_media::video()?;
        timeline.add_media_lane(sound);
        timeline.add_media_lane(video);
        timeline.set_playhead(0.25);
        let mut surface = CanvasSurface::create(canvas, &prefer).await?;
        surface.set_pictures(pictures);
        Ok(Self {
            surface,
            tokens: Tokens::new(Theme::Night, BASE),
            timeline,
            video_aspect,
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

    pub fn curve_open(&self) -> bool {
        self.timeline.curve_open()
    }

    pub fn picked_keys(&self) -> usize {
        self.timeline
            .curve_selection()
            .map_or(0, |row| row.picked().len())
    }

    pub fn curve_modes(&self) -> Vec<String> {
        Mode::ALL
            .into_iter()
            .map(|mode| mode_name(mode).into())
            .collect()
    }

    pub fn curve_mode(&self) -> Option<String> {
        let row = self.timeline.curve_selection()?;
        let first = row.curve().key(*row.picked().first()?)?.mode;
        if row
            .picked()
            .iter()
            .any(|&id| row.curve().key(id).is_some_and(|key| key.mode != first))
        {
            return None;
        }
        Some(mode_name(first).into())
    }

    pub fn set_curve_mode(&mut self, name: &str) -> Result<(), JsValue> {
        let mode = Mode::ALL
            .into_iter()
            .find(|&mode| mode_name(mode) == name)
            .ok_or("Unknown curve mode")?;
        self.edit_curve(CurveEdit::Mode(mode))
    }

    pub fn normalise_keys(&mut self, low: f64, high: f64) -> Result<(), JsValue> {
        self.edit_curve(CurveEdit::Normalise { low, high })
    }

    pub fn reduce_keys(&mut self, tolerance: f64) -> Result<(), JsValue> {
        self.edit_curve(CurveEdit::Reduce { tolerance })
    }

    pub fn smooth_keys(&mut self, width: f64) -> Result<(), JsValue> {
        self.edit_curve(CurveEdit::Smooth { width })
    }

    pub fn retime_keys(&mut self, scale: f64, offset: f64) -> Result<(), JsValue> {
        self.edit_curve(CurveEdit::Retime { scale, offset })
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

    pub fn add_key_at(&mut self, x: f32, y: f32) -> bool {
        self.send(Event::AddKeyAt(x, y))
    }

    pub fn key(&mut self, key: &str) -> bool {
        match key {
            "Insert" => self.send(Event::AddKey),
            "Delete" => self.send(Event::DeleteKeys),
            _ => false,
        }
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
        let (timeline, preview) = self.areas();
        self.timeline.draw(&mut list, &self.tokens, timeline);
        self.draw_preview(&mut list, preview);
        self.surface.paint(list, self.tokens.color.stage)
    }
}

fn opacity_keys() -> KeyRow {
    let mut curve = Curve::default();
    let keys = [(0.5, 0.2), (1.0, 0.5), (1.5, 0.8), (2.5, 0.4), (3.5, 0.9)].map(|(time, value)| {
        let id = curve.insert(time, value).expect("a finite sample key");
        curve.set_mode(id, Mode::Linear);
        id
    });
    let mut row = KeyRow::new(curve);
    for id in [keys[0], keys[4]] {
        row.set_style(
            id,
            KeyStyle {
                hollow: true,
                marked: false,
            },
        );
    }
    row.set_style(
        keys[3],
        KeyStyle {
            hollow: false,
            marked: true,
        },
    );
    row
}

impl TimelineSample {
    fn edit_curve(&mut self, edit: CurveEdit) -> Result<(), JsValue> {
        self.timeline
            .edit_curve(edit)
            .map_err(|why| JsValue::from_str(&why))
    }

    fn send(&mut self, event: Event) -> bool {
        self.timeline.input(&self.tokens, self.areas().0, event)
    }

    fn areas(&self) -> (Rect, Rect) {
        let canvas = self.surface.area();
        let preview = self.tokens.size.rem(14.0).min(canvas.w * 0.28);
        let timeline = Rect {
            w: canvas.w - preview,
            ..canvas
        };
        (
            timeline,
            Rect {
                x: timeline.w,
                w: preview,
                ..canvas
            },
        )
    }

    fn draw_preview(&self, d: &mut DrawList, area: Rect) {
        let t = &self.tokens;
        d.rect(area.x, area.y, t.size.edge, area.h, t.color.line);
        let x = area.x + t.size.pad;
        let y = area.y + t.size.row;
        let w = (area.w - 2.0 * t.size.pad).max(0.0);
        let h = w / self.video_aspect;
        d.clip(Some(area));
        d.sans(
            x,
            area.y + t.size.pad,
            t.size.small,
            "Video preview",
            t.color.muted,
        );
        if let Some(frame) = self.timeline.media_lanes()[1].frame_at(self.timeline.playhead()) {
            d.picture(x, y, w, h, frame.picture);
        } else {
            d.outline(x, y, w, h, (0.0, t.size.edge), t.color.line);
            let label = deck_kit::editor::controls::fit_sans(
                d,
                t.size.small,
                NOT_RENDERED,
                w - 2.0 * t.size.pad,
            );
            d.sans(
                x + t.size.pad,
                y + (h - t.size.small) * 0.5,
                t.size.small,
                &label,
                t.color.muted,
            );
        }
        d.clip(None);
    }
}
