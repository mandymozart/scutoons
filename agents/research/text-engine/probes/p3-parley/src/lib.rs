//! parley on top of what the editor already carries (egui's text): rich layout (styles, bidi, UAX #14 breaking) and
//! its editing core `PlainEditor` (selection, compose / IME, word moves), the glyph runs walked for drawing. The glyphs
//! themselves are rastered by what egui links already (skrifa, vello_cpu), so no second rasteriser is counted.
use parley::{FontContext, LayoutContext, PlainEditor, StyleProperty};
use wasm_bindgen::prelude::*;

#[path = "../../common/egui_text.rs"]
mod egui_text;

#[wasm_bindgen]
pub fn run(font: &[u8], text: &str) -> u32 {
    let ctx = egui_text::context(font);
    let mut n = egui_text::lay(&ctx, text);

    let mut fcx = FontContext::new();
    let families = fcx.collection.register_fonts(parley::fontique::Blob::from(font.to_vec()), None);
    let name = families.first().and_then(|(id, _)| fcx.collection.family_name(*id)).unwrap_or("sans-serif").to_string();
    let mut lcx: LayoutContext<[u8; 4]> = LayoutContext::new();
    let mut ed: PlainEditor<[u8; 4]> = PlainEditor::new(16.0);
    ed.set_text(text);
    ed.set_width(Some(300.0));
    ed.edit_styles().insert(StyleProperty::FontFamily(parley::FontFamily::Source(name.into())));
    {
        let mut d = ed.driver(&mut fcx, &mut lcx);
        d.move_to_text_end();
        d.set_compose("한", None);
        d.finish_compose();
        d.move_word_left();
        d.select_word_right();
        d.backdelete();
        d.insert_or_replace_selection("글");
    }
    for line in ed.layout(&mut fcx, &mut lcx).lines() {
        for item in line.items() {
            if let parley::PositionedLayoutItem::GlyphRun(run) = item {
                n += run.positioned_glyphs().map(|g| g.id as u32 + (g.x as u32)).sum::<u32>();
            }
        }
    }
    n + ed.selection_geometry().len() as u32 + ed.cursor_geometry(1.0).map_or(0, |b| b.x0 as u32) + ed.ime_cursor_area().y1 as u32
}
