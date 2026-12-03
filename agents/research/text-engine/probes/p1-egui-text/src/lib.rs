//! egui's text as deck-kit's editor sets it (harfrust shaping, skrifa outlines, vello_cpu raster, epaint meshes).
use wasm_bindgen::prelude::*;

#[path = "../../common/egui_text.rs"]
mod egui_text;

#[wasm_bindgen]
pub fn run(font: &[u8], text: &str) -> u32 {
    let ctx = egui_text::context(font);
    egui_text::lay(&ctx, text)
}
