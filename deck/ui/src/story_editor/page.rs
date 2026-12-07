//! A webtoon scene's page (#1111, unification U5): the selected webtoon representation's slices in
//! their renderer – stacked top-down for `vertical`, side by side for `horizontal` (a choice per
//! webtoon scene, MODEL.md §2.7). Each cell says what the slice shows: another representation
//! through a camera (`from: { rep, camera }` – a scene, a still, a picture rep), the slice's own
//! picture, or nothing; a slice without a shot under it is allowed. The head's Vertical /
//! Horizontal choice writes `renderer.type` through the chapter draft like every chapter edit.
use super::{Pick, Read, SliceKey, Story};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::{self, fit_sans};
use deck_story::story::{Page, PageFlow, SliceShows};
use serde_json::Value;

/// a pressable control of the Page panel
#[derive(Clone, Debug, PartialEq)]
pub enum PagePress {
    /// focus slice n (0-based)
    Slice(usize),
    /// the page's renderer flow
    Flow(PageFlow),
}

/// the slice cell or flow choice at x/y of the Page panel's hits
pub fn page_hit(hits: &[(Rect, PagePress)], x: f32, y: f32) -> Option<PagePress> {
    hits.iter().find(|(r, _)| r.has(x, y)).map(|(_, press)| press.clone())
}

/// the words a cell carries for what its slice shows
fn shows_text(slice: &deck_story::story::PageSlice<'_>) -> String {
    match &slice.shows {
        SliceShows::Rep(rep, camera) => match camera {
            Some(camera) => format!("{} · camera {camera}", rep.id()),
            None => format!("{} ({})", rep.id(), rep.kind()),
        },
        SliceShows::Picture => "its picture".into(),
        SliceShows::Empty => "empty".into(),
    }
}

impl Story {
    /// the page of the selected webtoon representation, if one is shown
    pub fn page(&self) -> Option<Page<'_>> {
        let (scene, rep) = self.selection()?;
        scene.page(rep.id())
    }

    /// how tall the Page panel's content wants to be: a vertical page asks for its slices stacked,
    /// a horizontal one for a single row
    pub fn page_height(&self, t: &Tokens) -> f32 {
        let Some(page) = self.page() else { return 0.0 };
        let head = t.size.tree_row + t.size.pad;
        let cells = match page.flow {
            PageFlow::Vertical => {
                let w = t.size.rem(34.0) - 2.0 * t.size.pad;
                page.slices
                    .iter()
                    .map(|slice| cell_size(slice, w).1)
                    .sum::<f32>()
                    + t.size.pad * page.slices.len().max(1) as f32
            }
            PageFlow::Horizontal => t.size.rem(14.0),
        };
        head + cells
    }

    /// a press on a Page control: a slice cell focuses it on the strip, a flow choice is a chapter
    /// draft edit (the same save and reload path as every chapter edit)
    pub fn page_press(&mut self, press: PagePress) -> Option<Read> {
        match press {
            PagePress::Slice(index) => {
                let (scene, rep) = self.selection()?;
                let slice = scene.page(rep.id())?.slices.into_iter().find(|s| s.index == index)?;
                self.pick(Pick::Slice(SliceKey {
                    scene: scene.id.clone(),
                    shot: slice.shot.map(str::to_string),
                    representation: rep.id().to_string(),
                    index,
                }))
            }
            PagePress::Flow(flow) => {
                let (scene, rep) = self.selection()?;
                if rep.kind() != "webtoon" {
                    return None;
                }
                let (scene, rep) = (scene.id.clone(), rep.id().to_string());
                self.edit_chapter("Set the page renderer", |doc| {
                    let scene = doc["scenes"].as_array_mut()?.iter_mut().find(|s| s["id"] == scene)?;
                    let rep = scene["representations"]
                        .as_array_mut()?
                        .iter_mut()
                        .find(|r| r["id"] == rep && r["kind"] == "webtoon")?;
                    rep["renderer"]["type"] = Value::String(flow.word().into());
                    Some(())
                });
                None
            }
        }
    }

    /// The page: the flow choice in its head, then the slices in their renderer. `area` is the
    /// panel's content; what does not fit is left out, the panel scrolls.
    pub fn draw_page(&self, d: &mut DrawList, t: &Tokens, area: Rect, pointer: (f32, f32), hits: &mut Vec<(Rect, PagePress)>) {
        hits.clear();
        let Some(page) = self.page() else { return };
        let (pad, row) = (t.size.pad, t.size.tree_row);
        let mut y = area.y + pad;
        // the head: the renderer choice per webtoon scene (U5's Vertical | Horizontal)
        d.sans(area.x + pad, y, t.size.font, "The page", t.color.muted);
        let mut x = area.x + area.w - pad;
        for (flow, name) in [(PageFlow::Horizontal, "Horizontal"), (PageFlow::Vertical, "Vertical")] {
            x -= d.sans_width(t.size.font, name) + 3.0 * pad;
            let state = if page.flow == flow {
                "on"
            } else if (Rect { x, y, w: d.sans_width(t.size.font, name) + 3.0 * pad, h: row }).has(pointer.0, pointer.1) {
                "hover"
            } else {
                "rest"
            };
            let r = controls::button(d, t, (x, y, row), name, "button_plain", state);
            hits.push((r, PagePress::Flow(flow)));
        }
        y += row + pad;
        let focused = match &self.focused {
            Some(Pick::Slice(key)) if Some(key.representation.as_str()) == self.selection().map(|(_, rep)| rep.id()) => Some(key.index),
            _ => None,
        };
        let body = Rect { y, h: (area.y + area.h - y).max(0.0), ..area };
        match page.flow {
            PageFlow::Vertical => {
                let w = body.w - 2.0 * pad;
                for slice in &page.slices {
                    let (cw, ch) = cell_size(slice, w);
                    let r = Rect { x: body.x + pad, y, w: cw, h: ch };
                    self.cell(d, t, r, slice, focused == Some(slice.index), pointer, hits);
                    y += ch + pad;
                    if y > body.y + body.h {
                        break;
                    }
                }
            }
            PageFlow::Horizontal => {
                let h = (body.h - pad).min(t.size.rem(12.0));
                let mut x = body.x + pad;
                for slice in &page.slices {
                    let (_, _, sw, sh) = size_of(slice);
                    let cw = if sh > 0.0 { (h * sw / sh).max(t.size.rem(3.0)) } else { t.size.rem(6.0) };
                    let r = Rect { x, y, w: cw.min(body.w), h };
                    self.cell(d, t, r, slice, focused == Some(slice.index), pointer, hits);
                    x += r.w + pad;
                    if x > body.x + body.w {
                        break;
                    }
                }
            }
        }
    }

    /// one slice on the page: a framed cell with its number and what it shows
    fn cell(&self, d: &mut DrawList, t: &Tokens, r: Rect, slice: &deck_story::story::PageSlice<'_>, focused: bool, pointer: (f32, f32), hits: &mut Vec<(Rect, PagePress)>) {
        let ground = match &slice.shows {
            SliceShows::Empty => t.color.control,
            _ => t.color.panel(),
        };
        d.rect(r.x, r.y, r.w, r.h, ground);
        let ink = if focused { t.color.text } else { t.color.line };
        d.outline(r.x, r.y, r.w, r.h, (t.size.edge, t.size.edge * if focused { 2.0 } else { 1.0 }), ink);
        let pad = t.size.pad;
        let label = format!("s{}", slice.index + 1);
        d.sans(r.x + pad, r.y + pad * 0.5, t.size.font, &label, if focused { t.color.text } else { t.color.muted });
        let text = match slice.shot {
            Some(shot) => format!("{} · {shot}", shows_text(slice)),
            None => shows_text(slice),
        };
        let text = fit_sans(d, t.size.font, &text, r.w - 2.0 * pad);
        d.sans(r.x + pad, r.y + r.h - t.size.font * 1.25 - pad * 0.5, t.size.font, &text, t.color.muted);
        let r = if r.has(pointer.0, pointer.1) {
            d.outline(r.x, r.y, r.w, r.h, (t.size.edge, t.size.edge), t.color.hover);
            r
        } else {
            r
        };
        hits.push((r, PagePress::Slice(slice.index)));
    }
}

/// a slice's pixel size from the group (`width`/`height`), defaulted like the reader's standard
fn size_of(slice: &deck_story::story::PageSlice<'_>) -> (f32, f32, f32, f32) {
    let num = |key: &str| slice.value.get(key).and_then(Value::as_f64).map(|v| v as f32).filter(|v| *v > 0.0);
    let w = num("width").unwrap_or(390.0);
    let h = num("height").unwrap_or(624.0);
    (0.0, 0.0, w, h)
}

/// a slice's cell in a vertical page: its stored aspect fitted into `width` (unseen sizes count
/// as the reader's standard 390 × 624)
fn cell_size(slice: &deck_story::story::PageSlice<'_>, width: f32) -> (f32, f32) {
    let (_, _, w, h) = size_of(slice);
    let h = if w > 0.0 { width * h / w } else { width };
    (width, h.clamp(28.0, 640.0))
}
