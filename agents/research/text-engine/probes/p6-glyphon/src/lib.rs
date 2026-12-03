//! The widget's floor (p5) plus cosmic-text drawn by glyphon in the same pass: what "cosmic-text with glyphon" adds.
use glyphon::{Attrs, Buffer, Cache, Color, FontSystem, Metrics, Resolution, Shaping, SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport};
use wasm_bindgen::prelude::*;

#[path = "../../common/egui_text.rs"]
mod egui_text;
#[path = "../../common/gpu.rs"]
mod gpu;

#[wasm_bindgen]
pub async fn run(canvas: web_sys::HtmlCanvasElement, font: Vec<u8>, text: String) -> Result<u32, JsValue> {
    let mut g = gpu::init(canvas).await.map_err(|e| JsValue::from_str(&e))?;
    let ctx = egui_text::context(&font);
    let n = egui_text::lay(&ctx, &text);

    let mut db = glyphon::fontdb::Database::new();
    db.load_font_data(font.clone());
    let mut fs = FontSystem::new_with_locale_and_db("ko-KR".into(), db);
    let mut swash = SwashCache::new();
    let cache = Cache::new(&g.device);
    let mut viewport = Viewport::new(&g.device, &cache);
    let mut atlas = TextAtlas::new(&g.device, &g.queue, &cache, g.config.format);
    let mut tr = TextRenderer::new(&mut atlas, &g.device, wgpu::MultisampleState::default(), None);
    let mut buffer = Buffer::new(&mut fs, Metrics::new(16.0, 20.0));
    buffer.set_size(Some(300.0), Some(200.0));
    buffer.set_text(&text, &Attrs::new(), Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut fs, false);
    viewport.update(&g.queue, Resolution { width: g.config.width, height: g.config.height });
    let area = TextArea { buffer: &buffer, left: 10.0, top: 200.0, scale: 1.0, bounds: TextBounds::default(), default_color: Color::rgb(255, 255, 255), custom_glyphs: &[] };
    tr.prepare(&g.device, &g.queue, &mut fs, &mut atlas, &viewport, [area], &mut swash).map_err(|e| JsValue::from_str(&e.to_string()))?;

    let out = ctx.run_pass(Default::default(), |ctx| {
        let galley = ctx.fonts_mut(|f| f.layout_job(egui_text::job(&text, 300.0)));
        ctx.layer_painter(egui::LayerId::background()).galley(egui::pos2(10.0, 10.0), galley, egui::Color32::WHITE);
    });
    g.draw(&ctx, out, |rp| {
        let _ = tr.render(&atlas, &viewport, rp);
    })
    .map_err(|e| JsValue::from_str(&e))?;
    Ok(n)
}
