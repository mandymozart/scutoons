//! The browser widget's floor (spores-web without spores): wgpu, egui-wgpu and egui's text, one frame drawn.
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
    let out = ctx.run_pass(Default::default(), |ctx| {
        let galley = ctx.fonts_mut(|f| f.layout_job(egui_text::job(&text, 300.0)));
        ctx.layer_painter(egui::LayerId::background()).galley(egui::pos2(10.0, 10.0), galley, egui::Color32::WHITE);
    });
    g.draw(&ctx, out, |_| {}).map_err(|e| JsValue::from_str(&e))?;
    Ok(n)
}
