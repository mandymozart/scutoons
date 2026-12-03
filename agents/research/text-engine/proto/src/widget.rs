//! The prototype's widget: a Flow node whose label is edited in place and a speech balloon whose text is lettered in
//! place, both on deck-kit's base (egui's context, its shaped text and its painter; the kit's tokens, night and day).
//! Editing is ours: a tiny model (text, cursor, anchor, preedit, undo) fed egui's events – typed text, keys, the IME's
//! preedit and commit, copy, cut and paste – the same events natively (winit) and in the browser (the page's textarea).
//! The widget says where the caret is (`IMEOutput`), so the platform puts the IME's candidate window there.
use deck_kit::base::fonts::Faces;
use deck_kit::base::tokens::{Rgba, Theme, Tokens};
use deck_kit::egui::epaint::text::{cursor::CCursor, Galley, LayoutJob, TextFormat, TextWrapping, VariationCoords};
use deck_kit::egui::{self, pos2, vec2, Align, Color32, Context, CornerRadius, Event, FontData, FontDefinitions, FontFamily, FontId, ImeEvent, Key, Painter, PointerButton, Pos2, Rect, Shape, Stroke, StrokeKind};
use std::sync::Arc;

/// the creator's base, 1rem in CSS px (shared/tokens/editor.css)
pub const BASE: f32 = 14.0;

/// Our faces with a Korean face behind each: the kit's sans (Noto Sans, Latin) and bold, then `kr` (a CJK face).
pub fn fonts(ctx: &Context, kr: Vec<u8>) {
    let faces = Faces::shipped(&[]);
    let mut defs = FontDefinitions::empty();
    defs.font_data.insert("sans".into(), Arc::new(FontData::from_static(faces.sans)));
    defs.font_data.insert("bold".into(), Arc::new(FontData::from_static(faces.bold)));
    defs.font_data.insert("kr".into(), Arc::new(FontData::from_owned(kr)));
    defs.families.insert(FontFamily::Proportional, vec!["sans".into(), "kr".into()]);
    defs.families.insert(FontFamily::Monospace, vec!["sans".into(), "kr".into()]);
    defs.families.insert(FontFamily::Name("bold".into()), vec!["bold".into(), "kr".into()]);
    ctx.set_fonts(defs);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Which {
    Label = 0,
    Balloon = 1,
}

/// One editable text: chars, not bytes, for the cursor; the preedit lives beside the text until the IME commits it.
#[derive(Default, Clone)]
pub struct Field {
    pub text: String,
    cursor: usize,
    anchor: usize,
    pub preedit: String,
    undo: Vec<(String, usize)>,
}

impl Field {
    fn new(text: &str) -> Field {
        let n = text.chars().count();
        Field { text: text.into(), cursor: n, anchor: n, ..Default::default() }
    }
    fn len(&self) -> usize {
        self.text.chars().count()
    }
    fn byte(&self, c: usize) -> usize {
        self.text.char_indices().nth(c).map_or(self.text.len(), |(b, _)| b)
    }
    fn sel(&self) -> (usize, usize) {
        (self.cursor.min(self.anchor), self.cursor.max(self.anchor))
    }
    pub fn selected(&self) -> &str {
        let (a, b) = self.sel();
        &self.text[self.byte(a)..self.byte(b)]
    }
    fn insert(&mut self, s: &str) {
        let (a, b) = self.sel();
        if a == b && s.is_empty() {
            return;
        }
        self.undo.push((self.text.clone(), self.cursor));
        let (ba, bb) = (self.byte(a), self.byte(b));
        self.text.replace_range(ba..bb, s);
        self.cursor = a + s.chars().count();
        self.anchor = self.cursor;
    }
    fn delete(&mut self, back: bool) {
        let (a, b) = self.sel();
        if a == b {
            if back && a > 0 {
                self.anchor = a - 1;
            } else if !back && a < self.len() {
                self.anchor = a + 1;
            }
        }
        self.insert("");
    }
    fn go(&mut self, c: usize, extend: bool) {
        self.cursor = c.min(self.len());
        if !extend {
            self.anchor = self.cursor;
        }
    }
    fn undo(&mut self) {
        if let Some((t, c)) = self.undo.pop() {
            self.text = t;
            self.go(c, false);
        }
    }
    pub fn set(&mut self, text: &str) {
        if text != self.text {
            self.undo.push((self.text.clone(), self.cursor));
            self.text = text.into();
            let n = self.len();
            self.go(n, false);
        }
    }
}

/// The DOM overlay mode's box: where the page lays its visible textarea while that field is edited.
#[derive(Debug, Clone)]
pub struct Overlay {
    pub which: Which,
    pub rect: Rect,
    pub size: f32,
    pub center: bool,
    pub text: String,
    pub ink: Color32,
}

#[derive(Default, Debug, Clone)]
pub struct Out {
    /// the edited box and the caret, for the platform's IME window
    pub ime: Option<(Rect, Rect)>,
    pub overlay: Option<Overlay>,
}

pub struct Proto {
    pub fields: [Field; 2],
    pub focus: Option<Which>,
    pub night: bool,
    /// the hybrid: a focused field is edited in the page's visible textarea, the canvas leaves its text out
    pub overlay: bool,
    hits: [Rect; 2],
    origins: [Pos2; 2],
    galleys: [Option<Arc<Galley>>; 2],
    dragging: bool,
}

fn c32(c: Rgba) -> Color32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(b(c[0]), b(c[1]), b(c[2]), b(c[3]))
}

/// a balloon is content, not UI: white with black ink by night and by day, like the page it is lettered on
const PAPER: Color32 = Color32::WHITE;
const INK: Color32 = Color32::from_rgb(0x17, 0x19, 0x16);

impl Proto {
    pub fn new(night: bool) -> Proto {
        Proto {
            fields: [Field::new("장면 3 — 옥상"), Field::new("거기 누구야?\n…대답해!")],
            focus: None,
            night,
            overlay: false,
            hits: [Rect::NOTHING; 2],
            origins: [Pos2::ZERO; 2],
            galleys: [None, None],
            dragging: false,
        }
    }

    /// where a field was laid out in the last frame (its box, a little grown)
    pub fn rect(&self, w: Which) -> Rect {
        self.hits[w as usize]
    }

    fn hit(&self, p: Pos2) -> Option<Which> {
        [Which::Label, Which::Balloon].into_iter().find(|w| self.hits[*w as usize].contains(p))
    }

    fn cursor_at(&self, w: Which, p: Pos2) -> usize {
        self.galleys[w as usize].as_ref().map_or(0, |g| g.cursor_from_pos(p - self.origins[w as usize]).index.0)
    }

    fn handle(&mut self, ctx: &Context) {
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            match e {
                Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers } => {
                    let to = self.hit(pos);
                    if to != self.focus {
                        if let Some(f) = self.focus {
                            self.fields[f as usize].preedit.clear();
                        }
                    }
                    self.focus = to;
                    if let Some(w) = to {
                        let c = self.cursor_at(w, pos);
                        self.fields[w as usize].go(c, modifiers.shift);
                        self.dragging = true;
                    }
                }
                Event::PointerButton { button: PointerButton::Primary, pressed: false, .. } => self.dragging = false,
                Event::PointerMoved(pos) if self.dragging => {
                    if let Some(w) = self.focus {
                        let c = self.cursor_at(w, pos);
                        self.fields[w as usize].go(c, true);
                    }
                }
                _ => {
                    if let Some(w) = self.focus {
                        self.edit(ctx, w, e);
                    }
                }
            }
        }
    }

    fn edit(&mut self, ctx: &Context, w: Which, e: Event) {
        let multiline = w == Which::Balloon;
        let f = &mut self.fields[w as usize];
        match e {
            Event::Ime(ImeEvent::Preedit { text, .. }) => {
                if f.preedit.is_empty() && !text.is_empty() {
                    // a composition starts: what is selected goes, as when typing over it
                    f.insert("");
                }
                f.preedit = text;
            }
            Event::Ime(ImeEvent::Commit(s)) => {
                f.preedit.clear();
                f.insert(&s);
            }
            Event::Text(s) if f.preedit.is_empty() => {
                let s: String = s.chars().filter(|c| multiline || *c != '\n').collect();
                f.insert(&s);
            }
            Event::Paste(s) => {
                let s = if multiline { s } else { s.replace(['\n', '\r'], " ") };
                f.insert(&s);
            }
            Event::Copy => ctx.copy_text(f.selected().to_string()),
            Event::Cut => {
                ctx.copy_text(f.selected().to_string());
                f.insert("");
            }
            // keys while the IME composes are the IME's
            Event::Key { key, pressed: true, modifiers, .. } if f.preedit.is_empty() => {
                let (a, b) = f.sel();
                let ext = modifiers.shift;
                match key {
                    Key::Backspace => f.delete(true),
                    Key::Delete => f.delete(false),
                    Key::ArrowLeft => f.go(if a != b && !ext { a } else { f.cursor.saturating_sub(1) }, ext),
                    Key::ArrowRight => f.go(if a != b && !ext { b } else { f.cursor + 1 }, ext),
                    Key::Home => f.go(0, ext),
                    Key::End => f.go(f.len(), ext),
                    Key::A if modifiers.command => {
                        f.anchor = 0;
                        f.cursor = f.len();
                    }
                    Key::Z if modifiers.command => f.undo(),
                    Key::Enter if multiline && !modifiers.command => f.insert("\n"),
                    Key::Enter | Key::Escape => self.focus = None,
                    Key::Tab => self.focus = Some(if w == Which::Label { Which::Balloon } else { Which::Label }),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// One frame: input handled, the canvas painted into `area`; `ground` paints the stage (natively; the creator's
    /// panel brings its own see-through ground in the browser).
    pub fn ui(&mut self, ctx: &Context, painter: &Painter, area: Rect, ground: bool) -> Out {
        self.handle(ctx);
        let t = Tokens::new(if self.night { Theme::Night } else { Theme::Day }, BASE);
        let c = &t.color;
        let s = &t.size;
        if ground {
            painter.rect_filled(area, CornerRadius::ZERO, c32(c.stage));
        }
        // the canvas's dots
        let dot = c32(c.line);
        let step = 24.0;
        let mut y = area.min.y + step / 2.0;
        while y < area.max.y {
            let mut x = area.min.x + step / 2.0;
            while x < area.max.x {
                painter.circle_filled(pos2(x, y), 1.0, dot);
                x += step;
            }
            y += step;
        }

        let text_c = c32(c.text);
        let mut out = Out::default();

        // the node: a card with its kind, the label edited in place, two ports
        let node = Rect::from_min_size(area.min + vec2(2.0 * s.row, 2.0 * s.row), vec2(15.0 * s.base, 4.4 * s.row));
        painter.rect_filled(node, CornerRadius::same(s.radius as u8), c32(c.control));
        painter.rect_stroke(node, CornerRadius::same(s.radius as u8), Stroke::new(1.0, c32(c.line)), StrokeKind::Inside);
        let kind = ctx.fonts_mut(|f| f.layout_no_wrap("SCENE".into(), FontId::proportional(s.label), c32(c.muted)));
        painter.galley(node.min + vec2(s.pad, s.pad * 0.8), kind, text_c);
        let scene = c32(c.signals.scene);
        painter.circle_filled(pos2(node.min.x, node.center().y), 4.0, scene);
        let port = pos2(node.max.x, node.center().y);
        painter.circle_filled(port, 4.0, scene);
        let label_box = Rect::from_min_max(pos2(node.min.x + s.pad * 0.5, node.center().y - s.row * 0.1), pos2(node.max.x - s.pad * 0.5, node.center().y + s.row * 0.9));
        let job = self.job(Which::Label, &t, FontId::new(s.font, FontFamily::Name("bold".into())), text_c, None);
        self.place(ctx, painter, Which::Label, job, label_box, false, text_c, &t, &mut out);

        // the balloon: an ellipse and its tail, lettered centred
        let centre = pos2(area.min.x + 26.0 * s.base + 30.0, area.min.y + 12.0 * s.base);
        let r = vec2(9.5 * s.base, 5.6 * s.base);
        let tail = [centre + vec2(-0.55 * r.x, 0.55 * r.y), centre + vec2(-0.25 * r.x, 0.75 * r.y), centre + vec2(-1.05 * r.x, 1.45 * r.y)];
        let wire = Stroke::new(1.5, scene);
        painter.add(Shape::CubicBezier(egui::epaint::CubicBezierShape::from_points_stroke(
            [port, port + vec2(4.0 * s.base, 0.0), tail[2] + vec2(-4.0 * s.base, 0.0), tail[2]],
            false,
            Color32::TRANSPARENT,
            wire,
        )));
        painter.add(Shape::convex_polygon(tail.to_vec(), PAPER, Stroke::new(1.5, INK)));
        painter.add(Shape::ellipse_filled(centre, r, PAPER));
        painter.add(Shape::ellipse_stroke(centre, r, Stroke::new(1.5, INK)));
        painter.add(Shape::convex_polygon(vec![tail[0] + vec2(1.5, -2.0), tail[1] + vec2(-1.5, -2.0), tail[2] + vec2(1.0, -2.5)], PAPER, Stroke::NONE));
        let inner = Rect::from_center_size(centre, vec2(r.x * 1.45, r.y * 1.3));
        let job = self.job(Which::Balloon, &t, FontId::new(1.3 * s.font, FontFamily::Name("bold".into())), INK, Some(inner.width()));
        self.place(ctx, painter, Which::Balloon, job, inner, true, INK, &t, &mut out);
        out
    }

    /// the field's text as a layout job: before the selection, the selection on its ground, after; the preedit
    /// underlined at the cursor
    fn job(&self, w: Which, t: &Tokens, font: FontId, ink: Color32, wrap: Option<f32>) -> LayoutJob {
        let f = &self.fields[w as usize];
        let focused = self.focus == Some(w);
        let weight = VariationCoords::new([(b"wght", 700.0)]);
        let plain = TextFormat { font_id: font.clone(), color: ink, coords: weight.clone(), valign: Align::Center, ..Default::default() };
        let sel_ground = if w == Which::Balloon { Color32::from_rgba_unmultiplied(0x17, 0x19, 0x16, 0x40) } else { c32(t.color.selection) };
        let selected = TextFormat { background: sel_ground, ..plain.clone() };
        let composing = TextFormat { underline: Stroke::new(1.5, ink), ..plain.clone() };
        let mut job = LayoutJob { halign: if w == Which::Balloon { Align::Center } else { Align::LEFT }, keep_trailing_whitespace: true, ..Default::default() };
        if let Some(width) = wrap {
            job.wrap = TextWrapping::wrap_at_width(width);
        }
        let (a, b) = f.sel();
        let (ba, bb, bc) = (f.byte(a), f.byte(b), f.byte(f.cursor));
        if !focused || a == b {
            job.append(&f.text[..bc], 0.0, plain.clone());
            if focused && !f.preedit.is_empty() {
                job.append(&f.preedit, 0.0, composing);
            }
            job.append(&f.text[bc..], 0.0, plain);
        } else {
            job.append(&f.text[..ba], 0.0, plain.clone());
            job.append(&f.text[ba..bb], 0.0, selected);
            job.append(&f.text[bb..], 0.0, plain);
        }
        job
    }

    #[allow(clippy::too_many_arguments)]
    fn place(&mut self, ctx: &Context, painter: &Painter, w: Which, job: LayoutJob, rect: Rect, centre: bool, ink: Color32, t: &Tokens, out: &mut Out) {
        let galley = ctx.fonts_mut(|f| f.layout_job(job));
        let size = galley.size();
        // a centred galley's rows sit round x = 0; its rect says where
        let min = if centre { pos2(rect.center().x, rect.center().y - size.y / 2.0) } else { pos2(rect.min.x, rect.center().y - size.y / 2.0) };
        let origin = min - vec2(if centre { 0.0 } else { galley.rect.min.x }, galley.rect.min.y);
        let focused = self.focus == Some(w);
        self.hits[w as usize] = rect.expand(4.0);
        self.origins[w as usize] = origin;
        if focused {
            painter.rect_stroke(rect.expand(4.0), CornerRadius::same(t.size.radius as u8), Stroke::new(1.0, ink), StrokeKind::Inside);
        }
        let f = &self.fields[w as usize];
        if focused && self.overlay {
            out.overlay = Some(Overlay { which: w, rect, size: galley.job.sections.first().map_or(t.size.font, |s| s.format.font_id.size), center: centre, text: f.text.clone(), ink });
            self.galleys[w as usize] = Some(galley);
            return;
        }
        if focused {
            let at = f.cursor + f.preedit.chars().count();
            let caret = galley.pos_from_cursor(CCursor::new(at)).translate(origin.to_vec2());
            let caret = Rect::from_min_max(pos2(caret.min.x - 0.75, caret.min.y), pos2(caret.min.x + 0.75, caret.max.y));
            out.ime = Some((rect, caret));
            ctx.output_mut(|o| o.ime = Some(egui::output::IMEOutput { purpose: Default::default(), rect, cursor_rect: caret, should_interrupt_composition: false }));
            painter.galley(origin, galley.clone(), ink);
            painter.rect_filled(caret, CornerRadius::ZERO, ink);
        } else {
            painter.galley(origin, galley.clone(), ink);
        }
        self.galleys[w as usize] = Some(galley);
    }
}
