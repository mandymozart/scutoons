//! egui's own editing: its TextEdit widget (cursor, selection, undo, clipboard, IME events) fed a composition.
use egui::{Event, ImeEvent, RawInput};
use wasm_bindgen::prelude::*;

#[path = "../../common/egui_text.rs"]
mod egui_text;

#[wasm_bindgen]
pub fn run(font: &[u8], text: &str) -> u32 {
    let ctx = egui_text::context(font);
    let mut s = text.to_string();
    let mut n = egui_text::lay(&ctx, text);
    let events = [vec![], vec![Event::Ime(ImeEvent::Preedit { text: "한".into(), active_range_chars: None })], vec![Event::Ime(ImeEvent::Commit("한".into())), Event::Copy]];
    for ev in events {
        let mut raw = RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), events: ev, ..Default::default() };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.0);
        let out = ctx.run_ui(raw, |ui| {
            let r = ui.text_edit_multiline(&mut s);
            r.request_focus();
        });
        n += ctx.tessellate(out.shapes, out.pixels_per_point).len() as u32;
    }
    n + s.len() as u32
}
