//! cosmic-text on top of egui's text: its FontSystem (fontdb), Buffer (shaping, wrapping, bidi), Editor (cursor,
//! selection, actions; no compose state – a preedit is the host's) and SwashCache, its own rasteriser.
use cosmic_text::{Action, Attrs, Buffer, Edit, Editor, FontSystem, Metrics, Motion, Shaping, SwashCache};
use wasm_bindgen::prelude::*;

#[path = "../../common/egui_text.rs"]
mod egui_text;

#[wasm_bindgen]
pub fn run(font: &[u8], text: &str) -> u32 {
    let ctx = egui_text::context(font);
    let mut n = egui_text::lay(&ctx, text);

    let mut db = cosmic_text::fontdb::Database::new();
    db.load_font_data(font.to_vec());
    let mut fs = FontSystem::new_with_locale_and_db("ko-KR".into(), db);
    let mut buffer = Buffer::new(&mut fs, Metrics::new(16.0, 20.0));
    buffer.set_size(Some(300.0), None);
    buffer.set_text(text, &Attrs::new(), Shaping::Advanced, None);
    let mut ed = Editor::new(buffer);
    ed.action(&mut fs, Action::Motion(Motion::BufferEnd));
    ed.insert_string("한", None);
    ed.action(&mut fs, Action::Motion(Motion::PreviousWord));
    ed.action(&mut fs, Action::Backspace);
    ed.action(&mut fs, Action::Insert('글'));
    ed.shape_as_needed(&mut fs, false);
    n += ed.copy_selection().map_or(0, |s| s.len() as u32) + ed.cursor_position().map_or(0, |p| p.0 as u32);
    let mut cache = SwashCache::new();
    ed.with_buffer(|b| {
        for run in b.layout_runs() {
            for g in run.glyphs {
                let phys = g.physical((0.0, 0.0), 1.0);
                if let Some(img) = cache.get_image_uncached(&mut fs, phys.cache_key) {
                    n += img.data.len() as u32;
                }
            }
        }
    });
    n
}
