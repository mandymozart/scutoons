//! A slice's text boxes on the text engine (#1112; owner 2026-12-03 on #775: Parley 0.14 with
//! cached text layouts, for the slice editor and the reader, the same layout in both). One `Spec`
//! reads a slice's `dialog` entry the way shared/reader dialog.svelte places it: `rect` in % of the
//! slice, `size` = % of the slice width, the three fit modes (@scutoons/content dialog-fit.ts), the
//! fixed-height shrink to 80 %, variant / font / align / valign defaults, `uppercase`, `lineHeight`,
//! `letterSpacing`. Parley lays it out: `word-break: keep-all` (a Korean text box breaks only at
//! spaces, owner 2026-12-03) with `overflow-wrap: anywhere` for a word wider than the box. The
//! faces are the reader's: Bangers ('lettering') and IBM Plex Mono Bold ('mono'), deck-outlet's OFL
//! files. Not laid out here: bubble tails, wobbly shapes, gradients, masks – the consumer's drawing.
use ab_glyph::{Font, FontRef, PxScale};
use parley::{Alignment, AlignmentOptions, FontContext, FontFamily, FontFamilyName, LayoutContext, OverflowWrap, PositionedLayoutItem, StyleProperty, WordBreak};
use serde_json::Value;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Bangers, the 'lettering' face (SIL OFL – the file is deck-outlet's).
const LETTERING: &[u8] = include_bytes!("../../outlet/assets/Bangers-latin.ttf");
/// IBM Plex Mono Bold, the 'mono' face.
const MONO: &[u8] = include_bytes!("../../outlet/assets/IBMPlexMono-Bold-latin.ttf");

/// the smallest scale the auto-fit pass shrinks the font to before it lets the text run past
/// (dialog.svelte MIN_FIT / FIT_STEP)
const MIN_FIT: f32 = 0.8;
const FIT_STEP: f32 = 0.025;

/// One `dialog` entry as the lettering engine reads it (the fields that place text).
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    /// the text in the locale asked for, `text[]` entries joined by line breaks, `uppercase` applied
    pub text: String,
    /// the fit mode (dialog-fit.ts): `width` hugs its lines up to `rect.width`, `height` wraps at
    /// `rect.width` and grows, `fixed` keeps both and shrinks the text to `rect.height`
    pub fit: String,
    /// the box in % of the slice (x, y, width; height only for `fixed`)
    pub rect: (f32, f32, Option<f32>, Option<f32>),
    /// 'lettering' (Bangers) or 'mono' (IBM Plex Mono): `font`, else the variant's default
    /// (bubble → lettering, the boxed variants → mono; dialog.svelte)
    pub font: String,
    /// text-align: `align`, else left for the boxed variants and center for a bubble
    pub align: String,
    /// `valign` (top / middle / bottom; middle is the default and only matters for `fixed`)
    pub valign: String,
    /// % of the slice width (dialog.svelte `--size`, default 4)
    pub size: f32,
    /// a framed paper box pads its text (0.8em × 1em): the boxed variants unless `frame: false`,
    /// a bubble only with `frame: true` (wobbly pads 1.1em on the sides)
    pub pad: Option<(f32, f32)>,
    /// the letters' fill (a #hex colour, default ink) – a gradient paints its first stop
    pub color: [u8; 4],
    /// the letters' outline and its em width (default 0.14em) when `stroke` is set
    pub stroke: Option<([u8; 4], f32)>,
    /// line-height × font size: `lineHeight`, else the font's own (lettering 1.1, mono 1.35)
    pub line_height: f32,
    /// `letterSpacing` in em, else the font's own (lettering 0.03em, mono 0)
    pub letter_spacing: f32,
    /// 700 sets the bold face's weight request (the faces are single-weight files; kept for parley)
    pub weight: f32,
}

/// A text box's laid-out lines at one slice size (`Set` is the cached unit – one per box per size).
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    /// the shrink applied (1.0 … `MIN_FIT`): the drawn font size is `size` × `fit`
    pub fit: f32,
    /// the font size the layout ran at, in px of the slice given
    pub px: f32,
    /// the line height in px
    pub line_height: f32,
    /// the padding of a framed box in px ((x, y); none = 0)
    pub pad: (f32, f32),
    /// the laid-out content box in px: the text's extent plus its padding. `width` for a `width`
    /// box is the hugged width (its lines' widest, capped by `rect.width`); else `rect.width`.
    pub content: (f32, f32),
    /// the lines in order: the text's byte range and the line's box inside the content (px)
    pub lines: Vec<SetLine>,
    /// the glyphs, positioned on their baselines in the content's px: (face, glyph id, x, y) –
    /// face 0 = `LETTERING`, 1 = `MONO`. What Story rasters; the reader takes `lines`.
    pub glyphs: Vec<Glyph>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetLine {
    /// byte range into `Spec.text` (a paragraph's own \n is its break; trailing space trimmed)
    pub text: std::ops::Range<usize>,
    /// the line's left inside the content's text area (alignment applied), in px
    pub x: f32,
    /// the line's top inside the content, in px (the text area's top is `valign`'s share)
    pub top: f32,
    /// the line's advance in px
    pub width: f32,
    /// its height (`line_height`)
    pub height: f32,
}

/// a glyph to stamp: the face it came from (0 lettering, 1 mono), its id and its baseline point
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    pub face: u8,
    pub id: u16,
    pub x: f32,
    pub y: f32,
}

pub fn editable_text(value: &Value, locale: &str) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(lines) => lines.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"),
        Value::Object(map) => map.get(locale).and_then(Value::as_str).unwrap_or_default().into(),
        _ => String::new(),
    }
}

pub fn set_localized_text(value: &mut Value, source: &str, locale: &str, text: &str) -> Option<()> {
    if !value.is_object() {
        if !matches!(value, Value::String(_) | Value::Array(_) | Value::Null) { return None; }
        let original = editable_text(value, source);
        *value = serde_json::json!({source: original});
    }
    value.as_object_mut()?.insert(locale.into(), Value::String(text.into()));
    Some(())
}

/// What one dialog reads as; `None` = nothing to draw (no text).
pub fn spec(dialog: &Value, locale: Option<&str>) -> Option<Spec> {
    let get = |key: &str| dialog.get(key);
    let text = match get("text") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(lines)) => lines.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"),
        Some(Value::Object(map)) => {
            locale.and_then(|l| map.get(l).and_then(Value::as_str)).map(str::to_string)
                .or_else(|| map.get("en").and_then(Value::as_str).map(str::to_string))
                .or_else(|| map.values().find_map(Value::as_str).map(str::to_string))?
        }
        _ => return None,
    };
    if text.trim().is_empty() {
        return None;
    }
    let text = if get("uppercase").and_then(Value::as_bool).unwrap_or(false) { text.to_uppercase() } else { text };
    let variant = get("variant").and_then(Value::as_str).unwrap_or("bubble");
    let boxed = matches!(variant, "caption" | "narration" | "lyrics");
    let font = get("font").and_then(Value::as_str).unwrap_or(if boxed { "mono" } else { "lettering" }).to_string();
    let framed = if boxed { get("frame").and_then(Value::as_bool) != Some(false) } else { get("frame").and_then(Value::as_bool) == Some(true) };
    let wobbly = !boxed && framed && get("shape").and_then(Value::as_str) == Some("wobbly");
    let rect = get("rect")?;
    let num = |v: Option<&Value>| v.and_then(Value::as_f64).map(|v| v as f32);
    let fit = match get("fit").and_then(Value::as_str) {
        Some(f @ ("width" | "height" | "fixed")) => f.to_string(),
        _ => if num(rect.get("height")).is_some() { "fixed" } else { "height" }.to_string(),
    };
    Some(Spec {
        text,
        fit,
        rect: (
            num(rect.get("x")).unwrap_or(0.0),
            num(rect.get("y")).unwrap_or(0.0),
            num(rect.get("width")),
            num(rect.get("height")),
        ),
        align: get("align").and_then(Value::as_str).unwrap_or(if boxed { "left" } else { "center" }).to_string(),
        valign: get("valign").and_then(Value::as_str).unwrap_or("middle").to_string(),
        size: num(get("size")).unwrap_or(4.0),
        pad: framed.then_some(if wobbly { (1.1, 0.8) } else { (1.0, 0.8) }),
        color: get("color").and_then(paint).and_then(|s| parse_color(&s)).unwrap_or([0, 0, 0, 255]),
        stroke: get("stroke").and_then(paint).and_then(|s| parse_color(&s))
            .map(|c| (c, num(get("strokeWidth")).unwrap_or(0.14))),
        line_height: num(get("lineHeight")).unwrap_or(if font == "lettering" { 1.1 } else { 1.35 }),
        letter_spacing: num(get("letterSpacing")).unwrap_or(if font == "lettering" { 0.03 } else { 0.0 }),
        weight: num(get("weight")).unwrap_or(400.0),
        font,
    })
}

/// a colour string, or a gradient's first stop (the layout cares about the letters' paint only)
fn paint(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        g => g.get("stops").and_then(|s| s.get(0)).and_then(|s| s.get("color")).and_then(Value::as_str).map(str::to_string),
    }
}

/// the reader's colour strings (#rgb, #rrggbb, #rrggbbaa); anything else = the caller's default
pub fn parse_color(s: &str) -> Option<[u8; 4]> {
    let h = s.strip_prefix('#')?;
    let v = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        6 => Some([v(0)?, v(2)?, v(4)?, 255]),
        8 => Some([v(0)?, v(2)?, v(4)?, v(6)?]),
        3 => {
            let c = |i: usize| u8::from_str_radix(&h[i..i + 1], 16).ok().map(|x| x * 17);
            Some([c(0)?, c(1)?, c(2)?, 255])
        }
        _ => None,
    }
}

/// The lettering engine: the two faces registered once (fontique resolves `Named` families) and a
/// layout cache per box — a cell redraws its text without laying it out again until the dialog or
/// the slice size changes.
pub struct Lettering {
    fcx: FontContext,
    lcx: LayoutContext<u8>,
    /// family names as registered (face index: 0 lettering, 1 mono)
    faces: [String; 2],
    cache: HashMap<u64, Arc<Set>>,
}

impl Default for Lettering {
    fn default() -> Self {
        Self::new()
    }
}

impl Lettering {
    pub fn new() -> Lettering {
        let mut fcx = FontContext::new();
        let name = |fcx: &mut FontContext, bytes: &[u8]| {
            let families = fcx.collection.register_fonts(parley::fontique::Blob::from(bytes.to_vec()), None);
            families.first().and_then(|(id, _)| fcx.collection.family_name(*id)).unwrap_or("sans-serif").to_string()
        };
        let lettering = name(&mut fcx, LETTERING);
        let mono = name(&mut fcx, MONO);
        Lettering { fcx, lcx: LayoutContext::new(), faces: [lettering, mono], cache: HashMap::new() }
    }

    /// the cache key of a box at a slice size: what the callers keep to drop entries on a chapter edit
    pub fn key(spec: &Spec, slice: (f32, f32)) -> u64 {
        let mut h = DefaultHasher::new();
        (spec.text.as_str(), spec.fit.as_str(), spec.font.as_str(), spec.align.as_str(), spec.valign.as_str()).hash(&mut h);
        (spec.size.to_bits(), spec.rect.2.map(f32::to_bits), spec.rect.3.map(f32::to_bits), spec.line_height.to_bits()).hash(&mut h);
        (spec.letter_spacing.to_bits(), spec.weight.to_bits(), slice.0.to_bits(), slice.1.to_bits()).hash(&mut h);
        spec.pad.map(|(x, y)| (x.to_bits(), y.to_bits())).hash(&mut h);
        h.finish()
    }

    /// `spec` laid out at a slice of `slice` px (w, h): the cached `Set`, laid out again only when
    /// the key is new.
    pub fn set(&mut self, spec: &Spec, slice: (f32, f32)) -> Arc<Set> {
        let key = Self::key(spec, slice);
        if let Some(set) = self.cache.get(&key) {
            return set.clone();
        }
        let set = Arc::new(self.layout(spec, slice));
        self.cache.insert(key, set.clone());
        set
    }

    /// forgets every laid-out box (a chapter edit re-reads the dialog; callers rebuild the keys)
    pub fn clear(&mut self) {
        self.cache.clear();
    }

    /// the cached `Set` as JSON for the wasm adapters (the reader's `lettering`, sequence-web):
    /// the lines' texts and their boxes, the drawn font size, the shrink applied – all in px of
    /// the slice given, so the caller maps to its own units
    pub fn set_json(&mut self, spec: &Spec, slice: (f32, f32)) -> String {
        let set = self.set(spec, slice);
        let lines: Vec<Value> = set
            .lines
            .iter()
            .map(|l| serde_json::json!({ "text": &spec.text[l.text.clone()], "x": l.x, "y": l.top, "w": l.width, "h": l.height }))
            .collect();
        serde_json::json!({
            "fit": set.fit,
            "px": set.px,
            "lineHeight": set.line_height,
            "pad": [set.pad.0, set.pad.1],
            "content": [set.content.0, set.content.1],
            "lines": lines,
        })
        .to_string()
    }

    fn layout(&mut self, spec: &Spec, (sw, sh): (f32, f32)) -> Set {
        let base = spec.size / 100.0 * sw;
        let mut fit = 1.0;
        let mut set = self.lay(spec, base, (sw, sh));
        // a fixed box shrinks its text until it stands inside `rect.height` (down to MIN_FIT)
        if spec.fit == "fixed" {
            if let Some(h) = spec.rect.3 {
                let room = h / 100.0 * sh;
                while set.content.1 > room + 0.5 && fit > MIN_FIT {
                    fit = (fit - FIT_STEP).max(MIN_FIT);
                    set = self.lay(spec, base * fit, (sw, sh));
                }
            }
        }
        set.fit = fit;
        set
    }

    /// one layout at font size `px`: the text's lines inside the content's text area (pads off),
    /// `valign` placing the text area in a fixed box
    fn lay(&mut self, spec: &Spec, px: f32, (sw, sh): (f32, f32)) -> Set {
        let pad = spec.pad.map_or((0.0, 0.0), |(x, y)| (x * px, y * px));
        let width = spec.rect.2.unwrap_or(100.0).max(1.0) / 100.0 * sw - 2.0 * pad.0;
        let fixed_h = (spec.fit == "fixed").then(|| spec.rect.3.map(|h| h / 100.0 * sh - 2.0 * pad.1)).flatten();
        let max_advance = if spec.fit == "width" { spec.rect.2.map(|_| width.max(1.0)) } else { Some(width.max(1.0)) };
        let family = if spec.font == "lettering" { 0 } else { 1 };
        let mut builder = self.lcx.ranged_builder(&mut self.fcx, &spec.text, 1.0, true);
        builder.push_default(StyleProperty::FontSize(px));
        builder.push_default(FontFamily::Single(FontFamilyName::named(self.faces[family].as_str())));
        builder.push_default(parley::LineHeight::FontSizeRelative(spec.line_height));
        builder.push_default(WordBreak::KeepAll);
        builder.push_default(OverflowWrap::Anywhere);
        if spec.letter_spacing != 0.0 {
            builder.push_default(StyleProperty::LetterSpacing(spec.letter_spacing * px));
        }
        if spec.weight >= 600.0 {
            builder.push_default(parley::FontWeight::BOLD);
        }
        builder.push_default(StyleProperty::Brush(0u8));
        let mut layout = builder.build(&spec.text);
        let alignment = match spec.align.as_str() {
            "center" => Alignment::Center,
            "right" | "end" => Alignment::End,
            _ => Alignment::Start,
        };
        layout.set_alignment(alignment, AlignmentOptions { align_when_overflowing: true, ..Default::default() });
        layout.break_all_lines(max_advance);
        let mut lines = Vec::new();
        let mut glyphs = Vec::new();
        for line in layout.lines() {
            let range: std::ops::Range<usize> = line.text_range();
            let m = line.metrics();
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else { continue };
                let face = if run.run().font().data.as_ref() == LETTERING { 0u8 } else { 1u8 };
                for g in run.positioned_glyphs() {
                    glyphs.push(Glyph { face, id: g.id as u16, x: g.x, y: g.y });
                }
            }
            // trailing breaks and spaces stay out of the line's text (the reader's blocks)
            let end = range.start + spec.text[range.clone()].trim_end().len();
            lines.push(SetLine {
                text: range.start..end,
                x: m.inline_min_coord.max(0.0),
                top: m.block_min_coord,
                width: m.advance,
                height: m.line_height,
            });
        }
        let text_h = layout.height();
        let text_w = layout.width();
        // valign inside a fixed box's text area; the auto modes' box is the text's height
        let top = match (spec.valign.as_str(), fixed_h) {
            (_, None) => 0.0,
            ("top" | "start", Some(_)) => 0.0,
            ("bottom" | "end", Some(h)) => (h - text_h).max(0.0),
            (_, Some(h)) => ((h - text_h) / 2.0).max(0.0),
        };
        for g in &mut glyphs {
            g.y += top;
        }
        for line in &mut lines {
            line.top += top;
        }
        let line_height = lines.first().map_or(px * spec.line_height, |l| l.height);
        let box_w = if spec.fit == "width" { text_w + 2.0 * pad.0 } else { width + 2.0 * pad.0 };
        Set {
            fit: 1.0,
            px,
            line_height,
            pad,
            content: (box_w, text_h + 2.0 * pad.1 + top),
            lines,
            glyphs,
        }
    }
}

/// `set`'s letters as an RGBA layer of its content size, on transparent: the stroke first (the
/// glyphs stamped around a circle, `strokeWidth` em of the laid-out size), then the fill – what
/// Story's cells draw over their paper prims and the reader's canvas could draw instead of spans.
pub fn raster(set: &Set, spec: &Spec) -> (u32, u32, Vec<u8>) {
    let faces = [
        FontRef::try_from_slice(LETTERING).expect("Bangers"),
        FontRef::try_from_slice(MONO).expect("IBM Plex Mono"),
    ];
    let grow = spec.stroke.map_or(0.0, |(_, w)| w * set.px).ceil() as u32 + 2;
    let (w, h) = (set.content.0.ceil() as u32 + 2 * grow, (set.content.1 + set.line_height * 0.25).ceil() as u32 + 2 * grow);
    let mut img = vec![0u8; w as usize * h as usize * 4];
    let stamp = |img: &mut Vec<u8>, g: &Glyph, dx: f32, dy: f32, rgba: [u8; 4]| {
        let font = &faces[g.face as usize];
        let glyph = ab_glyph::GlyphId(g.id).with_scale_and_position(PxScale::from(set.px), ab_glyph::point(g.x + grow as f32 + dx, g.y + grow as f32 + dy));
        if let Some(o) = font.outline_glyph(glyph) {
            let b = o.px_bounds();
            o.draw(|gx, gy, c| blend(img, w, h, b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32, rgba, c));
        }
    };
    if let Some((rgba, em)) = spec.stroke {
        let r = em * set.px;
        if r >= 0.5 {
            let steps = ((r * 4.0) as usize).clamp(8, 24);
            for g in &set.glyphs {
                for k in 0..steps {
                    let a = k as f32 / steps as f32 * std::f32::consts::TAU;
                    stamp(&mut img, g, a.cos() * r, a.sin() * r, rgba);
                }
            }
        }
    }
    for g in &set.glyphs {
        stamp(&mut img, g, 0.0, 0.0, spec.color);
    }
    (w, h, img)
}

/// blend `rgba` with coverage `c` into the pixel (deck-outlet's text.rs blend)
fn blend(img: &mut [u8], w: u32, h: u32, x: i32, y: i32, rgba: [u8; 4], c: f32) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
        return;
    }
    let a = (c.clamp(0.0, 1.0) * rgba[3] as f32 / 255.0).clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let p = ((y as u32 * w + x as u32) * 4) as usize;
    let da = img[p + 3] as f32 / 255.0;
    let oa = a + da * (1.0 - a);
    for k in 0..3 {
        let v = (rgba[k] as f32 * a + img[p + k] as f32 * da * (1.0 - a)) / oa.max(1e-6);
        img[p + k] = v.round() as u8;
    }
    img[p + 3] = (oa * 255.0).round() as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dialog(v: &str) -> Value {
        serde_json::from_str(v).unwrap()
    }

    #[test]
    fn the_spec_reads_the_reader_s_defaults() {
        // a narration is boxed: mono, left, framed; a bubble: lettering, center, no frame
        let s = spec(&dialog(r#"{"rect":{"x":0,"y":0,"width":50},"text":"Tag"}"#), None).unwrap();
        assert_eq!((s.font.as_str(), s.align.as_str(), s.fit.as_str()), ("lettering", "center", "height"));
        let s = spec(&dialog(r#"{"rect":{"x":0,"y":0,"width":50,"height":20},"text":"Tag","variant":"narration"}"#), None).unwrap();
        assert_eq!((s.font.as_str(), s.align.as_str(), s.fit.as_str()), ("mono", "left", "fixed"));
        assert_eq!(s.pad, Some((1.0, 0.8)), "a framed box pads its text");
        // an array of lines joins by line breaks; uppercase applies; the locale map resolves
        let s = spec(&dialog(r#"{"rect":{"x":0,"y":0,"width":50},"text":["a","b"],"uppercase":true}"#), None).unwrap();
        assert_eq!(s.text, "A\nB");
        let s = spec(&dialog(r#"{"rect":{"x":0,"y":0,"width":50},"text":{"de":"Tag","en":"Day"}}"#), Some("de")).unwrap();
        assert_eq!(s.text, "Tag");
        assert!(spec(&dialog(r#"{"rect":{"x":0,"y":0,"width":50},"text":"  "}"#), None).is_none(), "no text, no box");
    }

    #[test]
    fn lines_wrap_at_the_box_width_and_keep_the_breaks() {
        let mut e = Lettering::new();
        let s = spec(&dialog(r#"{"rect":{"x":0,"y":0,"width":30},"text":"An jedem Morgen ging die Sonne auf","font":"mono","align":"left","size":4}"#), None).unwrap();
        let set = e.set(&s, (390.0, 624.0));
        assert!(set.lines.len() > 1, "{:?}", set.lines);
        assert!(set.lines.iter().all(|l| l.width <= 30.0 / 100.0 * 390.0 + 0.5), "{:?}", set.lines);
        // the box's own line break stays (white-space: pre-line)
        let s = spec(&dialog(r#"{"rect":{"x":0,"y":0,"width":90},"text":"EIN NEUER TAG,\nEIN ALTES SPIEL!","font":"mono","size":4}"#), None).unwrap();
        let set = e.set(&s, (390.0, 624.0));
        assert_eq!(set.lines.len(), 2, "{:?}", set.lines);
        assert_eq!(&s.text[set.lines[1].text.clone()], "EIN ALTES SPIEL!");
        // a word wider than the box splits anyway (overflow-wrap: anywhere)
        let s = spec(&dialog(r#"{"rect":{"x":0,"y":0,"width":8},"text":"Donaudampfschifffahrt","font":"mono","align":"left","size":4}"#), None).unwrap();
        let set = e.set(&s, (390.0, 624.0));
        assert!(set.lines.len() > 1, "{:?}", set.lines);
    }

    #[test]
    fn korean_breaks_only_between_words() {
        // keep-all: a Hangul word never splits inside (owner 2026-12-03); Bangers has no Hangul
        // glyphs, so the layout measures the missing-glyph face – the *breaks* are what is tested
        let mut e = Lettering::new();
        let s = spec(&dialog(r#"{"rect":{"x":0,"y":0,"width":12},"text":"안녕하세요 세계 평화","font":"mono","align":"left","size":4}"#), None).unwrap();
        let set = e.set(&s, (390.0, 624.0));
        let words: Vec<&str> = s.text.split(' ').collect();
        for line in &set.lines {
            // a line is whole words only – nothing inside a word broke (spaces are the boundaries)
            assert!(line.text.is_empty() || s.text[line.text.clone()].split(' ').all(|l| words.contains(&l)), "line {:?} splits a word", &s.text[line.text.clone()]);
        }
        assert!(set.lines.len() >= 2);
    }

    #[test]
    fn a_fixed_box_shrinks_its_text_to_the_height() {
        let mut e = Lettering::new();
        let s = spec(&dialog(r#"{"rect":{"x":0,"y":0,"width":30,"height":6},"text":"An jedem Morgen ging die Sonne auf und unter","font":"mono","size":6,"valign":"middle"}"#), None).unwrap();
        let set = e.set(&s, (390.0, 624.0));
        assert!(set.fit < 1.0 && set.fit >= MIN_FIT - 1e-6, "shrunk: {}", set.fit);
        assert!(set.px < s.size / 100.0 * 390.0);
        // the text still runs past the box at the floor instead of vanishing
        let s2 = spec(&dialog(r#"{"rect":{"x":0,"y":0,"width":30,"height":2},"text":"An jedem Morgen ging die Sonne auf und unter","font":"mono","size":6}"#), None).unwrap();
        let set2 = e.set(&s2, (390.0, 624.0));
        assert_eq!(set2.fit, MIN_FIT);
    }

    #[test]
    fn an_auto_width_box_hugs_its_lines_up_to_the_max() {
        let mut e = Lettering::new();
        let s = spec(&dialog(r#"{"rect":{"x":0,"y":0,"width":80},"text":"Tag","font":"mono","size":4,"fit":"width"}"#), None).unwrap();
        let set = e.set(&s, (390.0, 624.0));
        assert!(set.content.0 < 80.0 / 100.0 * 390.0, "hugged: {}", set.content.0);
        assert!(set.content.0 > 0.0);
    }

    #[test]
    fn the_set_is_cached_and_the_letters_raster() {
        let mut e = Lettering::new();
        let s = spec(&dialog(r##"{"rect":{"x":0,"y":0,"width":60},"text":"LEUGNEN","font":"lettering","size":8,"color":"#ffffff","stroke":"#000000","strokeWidth":0.14}"##), None).unwrap();
        let (a, b) = (e.set(&s, (390.0, 624.0)), e.set(&s, (390.0, 624.0)));
        assert!(Arc::ptr_eq(&a, &b), "the cached layout");
        let other = e.set(&s, (780.0, 1248.0));
        assert!(!Arc::ptr_eq(&a, &other), "another size lays out again");
        e.clear();
        assert!(!Arc::ptr_eq(&a, &e.set(&s, (390.0, 624.0))));
        let (w, h, img) = raster(&a, &s);
        assert!(w > 0 && h > 0 && img.len() == w as usize * h as usize * 4);
        assert!(img.chunks_exact(4).any(|p| p[..3] == [255, 255, 255] && p[3] > 200), "white letters");
        assert!(img.chunks_exact(4).any(|p| p[..3] == [0, 0, 0] && p[3] > 200), "the ink outline");
    }
}
