// What deck-kit's editor text does today (deck/kit base/screen.rs): egui's context with our faces, a wrapped layout job
// with two styled sections, painted and tessellated into meshes. Shared by the probes that build on egui.
use egui::epaint::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Color32, Context, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

pub fn context(font: &[u8]) -> Context {
    let ctx = Context::default();
    let mut fonts = FontDefinitions::empty();
    fonts.font_data.insert("face".into(), Arc::new(FontData::from_owned(font.to_vec())));
    fonts.families.insert(FontFamily::Proportional, vec!["face".into()]);
    fonts.families.insert(FontFamily::Monospace, vec!["face".into()]);
    ctx.set_fonts(fonts);
    ctx
}

pub fn job(text: &str, width: f32) -> LayoutJob {
    let mut job = LayoutJob { wrap: TextWrapping::wrap_at_width(width), ..Default::default() };
    let mid = (0..=text.len() / 2).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
    let (a, b) = text.split_at(mid);
    job.append(a, 0.0, TextFormat::simple(FontId::proportional(16.0), Color32::WHITE));
    job.append(b, 0.0, TextFormat { underline: egui::Stroke::new(1.0, Color32::WHITE), ..TextFormat::simple(FontId::proportional(20.0), Color32::YELLOW) });
    job
}

/// one pass that lays `text` out and paints it; the number of meshes and vertices, so nothing is optimised away
pub fn lay(ctx: &Context, text: &str) -> u32 {
    let mut raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };
    raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.0);
    let out = ctx.run_pass(raw, |ctx| {
        let galley = ctx.fonts_mut(|f| f.layout_job(job(text, 300.0)));
        ctx.layer_painter(egui::LayerId::background()).galley(egui::pos2(10.0, 10.0), galley, Color32::WHITE);
    });
    let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
    prims.len() as u32 * 1000 + out.textures_delta.set.len() as u32
}
