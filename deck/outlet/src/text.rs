//! CPU text: slice boxes use deck-story's shared renderer; live overlay captions keep their own layout.
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

static BANGERS: &[u8] = include_bytes!("../assets/Bangers-latin.ttf");
static MONO: &[u8] = include_bytes!("../assets/IBMPlexMono-Bold-latin.ttf");
fn font(name: &str) -> &'static FontRef<'static> {
    static F: OnceLock<(FontRef<'static>,FontRef<'static>)> = OnceLock::new();
    let (a,b) = F.get_or_init(|| (FontRef::try_from_slice(BANGERS).unwrap(),FontRef::try_from_slice(MONO).unwrap()));
    if name == "lettering" { a } else { b }
}
pub fn mono() -> &'static FontRef<'static> { font("mono") }
pub fn mono_ttf() -> &'static [u8] { MONO }
pub fn mono_per_px() -> f32 { let f = mono(); f.h_advance_unscaled(f.glyph_id('M'))/f.units_per_em().unwrap_or(1000.0) }
pub use deck_story::lettering::parse_color;

/// Keep the stored dialog intact, including paints, free tails and future authoring fields.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Dialog {
    pub rect: Rect,
    pub text: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(flatten)]
    pub look: serde_json::Map<String,serde_json::Value>,
}
#[derive(Debug, Clone, Copy, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
}
impl Dialog {
    pub fn text(&self) -> String {
        let value = serde_json::to_value(self).unwrap_or_default();
        deck_story::lettering::spec(&value,Some("de")).map_or_else(String::new,|s| s.text)
    }
}

/// Composite the exact shared stage renderer, without another slice layout or geometry path.
pub fn bake_dialog(img: &mut RgbaImage, dialog: &[Dialog]) {
    let mut engine = deck_story::lettering::Lettering::new();
    for d in dialog {
        let value = serde_json::to_value(d).unwrap_or_default();
        if let Some(rgba) = deck_story::text_box::render(&mut engine,&value,img.dimensions(),Some("de")) {
            if let Some(layer) = RgbaImage::from_raw(img.width(),img.height(),rgba) {
                image::imageops::overlay(img,&layer,0,0);
            }
        }
    }
}

fn line_width<F: Font>(sf: &ab_glyph::PxScaleFont<&F>, text: &str) -> f32 {
    let mut w = 0.0; let mut prev = None;
    for c in text.chars() {
        let id = sf.glyph_id(c);
        if let Some(p) = prev { w += sf.kern(p,id); }
        w += sf.h_advance(id); prev = Some(id);
    }
    w
}
pub fn wrap(font: &FontRef, px: f32, text: &str, width: f32) -> Vec<String> {
    let sf = font.as_scaled(PxScale::from(px));
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ').filter(|s| !s.is_empty()) {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if line_width(&sf,&candidate) <= width { line = candidate; continue; }
            if !line.is_empty() { lines.push(std::mem::take(&mut line)); }
            for ch in word.chars() {
                let candidate = format!("{line}{ch}");
                if !line.is_empty() && line_width(&sf,&candidate) > width { lines.push(std::mem::take(&mut line)); }
                line.push(ch);
            }
        }
        lines.push(line);
    }
    lines
}

#[allow(clippy::too_many_arguments)]
fn draw_lines(img: &mut RgbaImage, f: &FontRef, px: f32, lh: f32, lines: &[String], x: f32, y: f32, width: f32, fill: [u8;4], radius: f32) {
    let sf = f.as_scaled(PxScale::from(px));
    let mut glyphs = Vec::new();
    for (i,line) in lines.iter().enumerate() {
        let mut cx = x+(width-line_width(&sf,line))/2.0;
        let base = y+i as f32*lh+(lh-(sf.ascent()-sf.descent()))/2.0+sf.ascent();
        let mut prev = None;
        for ch in line.chars() {
            let id = sf.glyph_id(ch);
            if let Some(p) = prev { cx += sf.kern(p,id); }
            glyphs.push(id.with_scale_and_position(px,ab_glyph::point(cx,base)));
            cx += sf.h_advance(id); prev = Some(id);
        }
    }
    let mut stamp = |g: &ab_glyph::Glyph,dx: f32,dy: f32,rgba: [u8;4]| {
        let mut g = g.clone(); g.position.x += dx; g.position.y += dy;
        if let Some(o) = f.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|gx,gy,c| {
                let (x,y) = (b.min.x as i32+gx as i32,b.min.y as i32+gy as i32);
                if x >= 0 && y >= 0 && x < img.width() as i32 && y < img.height() as i32 {
                    use image::Pixel;
                    let mut p = rgba; p[3] = (p[3] as f32*c) as u8;
                    img.get_pixel_mut(x as u32,y as u32).blend(&Rgba(p));
                }
            });
        }
    };
    let steps = ((radius*4.0) as usize).clamp(8,24);
    for g in &glyphs { for k in 0..steps { let a = k as f32/steps as f32*std::f32::consts::TAU; stamp(g,a.cos()*radius,a.sin()*radius,[0,0,0,fill[3]]); } }
    for g in &glyphs { stamp(g,0.0,0.0,fill); }
}
pub fn caption(text: &str, width: u32, max_lines: usize) -> Option<RgbaImage> {
    if text.trim().is_empty() { return None; }
    let mut px = width as f32/7.0;
    while wrap(font("lettering"),px,text,width as f32*0.92).len() > max_lines && px > width as f32/24.0 { px *= 0.9; }
    overlay_text(text,width,px,[255;4],u32::MAX,max_lines,width as f32*0.04)
}
pub fn text_lines(text: &str, width: u32, px: f32, fill: [u8;4], max_h: u32) -> Option<RgbaImage> {
    if text.trim().is_empty() || width < 8 || px < 4.0 { return None; }
    overlay_text(text,width,px,fill,max_h,usize::MAX,px*0.25)
}
fn overlay_text(text: &str, width: u32, px: f32, fill: [u8;4], max_h: u32, max_lines: usize, margin: f32) -> Option<RgbaImage> {
    let f = font("lettering"); let lh = px*1.05;
    let mut lines = wrap(f,px,text.trim(),width as f32-2.0*margin);
    lines.truncate(max_lines.min((((max_h as f32-2.0*margin)/lh).floor() as usize).max(1)));
    let h = ((lines.len() as f32*lh+2.0*margin).ceil() as u32).min(max_h.max(1));
    let mut img = RgbaImage::new(width,h);
    draw_lines(&mut img,f,px,lh,&lines,margin,margin,width as f32-2.0*margin,fill,px*0.06);
    Some(img)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outlet_preserves_and_draws_the_shared_box() {
        let v = serde_json::json!({"rect":{"x":10,"y":20,"width":80},"text":["Hello","World"],"variant":"bubble","frame":true,"shape":"wobbly","fit":"height","scale":1.2,"tail":{"kind":"thought","base":{"side":"bottom","at":0.3},"tip":{"x":30,"y":70}},"color":{"type":"linear","angle":90,"stops":[{"at":0,"color":"#f00"},{"at":100,"color":"#00f"}]}});
        let d: Dialog = serde_json::from_value(v.clone()).unwrap();
        for key in ["shape", "fit", "scale", "tail", "color"] {
            assert_eq!(d.look[key], v[key]);
        }
        let mut img = RgbaImage::new(195,312); bake_dialog(&mut img,&[d]);
        let expected = deck_story::text_box::render(&mut Default::default(),&v,(195,312),Some("de")).unwrap();
        assert_eq!(img.as_raw(),&expected);
    }
    #[test]
    fn colours_parse() {
        assert_eq!(parse_color("#ffffff"), Some([255, 255, 255, 255]));
        assert_eq!(parse_color("#000"), Some([0, 0, 0, 255]));
        assert_eq!(parse_color("#11223380"), Some([0x11, 0x22, 0x33, 0x80]));
        assert_eq!(parse_color("red"), None);
    }
    #[test]
    fn wrapping_keeps_newlines_and_fits_the_width() {
        let f = font("mono");
        let lines = wrap(f, 20.0, "EIN NEUER TAG,\nEIN ALTES SPIEL!", 1000.0);
        assert_eq!(lines, vec!["EIN NEUER TAG,", "EIN ALTES SPIEL!"]);
        let narrow = wrap(f, 20.0, "An jedem Morgen ging die Sonne auf", 120.0);
        assert!(narrow.len() > 2, "{narrow:?}");
        let sf = f.as_scaled(PxScale::from(20.0));
        assert!(narrow.iter().all(|l| line_width(&sf, l) <= 120.0 + 0.5), "{narrow:?}");
    }
    #[test]
    fn outlet_text_wraps_into_its_box() {
        let img = text_lines("Liebe Gemeinde, die Predigt steht bevor", 300, 40.0, [255, 200, 0, 255], 400).unwrap();
        assert_eq!(img.width(), 300);
        assert!(img.height() > 80);
        assert!(img.pixels().any(|p| p.0 == [255, 200, 0, 255]));
        assert!(text_lines("  ", 300, 40.0, [255; 4], 60).is_none());
    }
    #[test]
    fn captions_and_live_text_stay_visible() {
        assert!(caption(" ",800,2).is_none());
        let img = caption("ZZZZZ",800,2).unwrap();
        assert!(img.pixels().any(|p| p.0 == [255;4]));
        let img = text_lines("Liebe Gemeinde, die Predigt steht bevor",300,40.0,[255,200,0,255],60).unwrap();
        assert!(img.height() <= 60);
        assert!(img.pixels().any(|p| p.0 == [255,200,0,255]));
    }
}
