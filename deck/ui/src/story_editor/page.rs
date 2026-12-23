//! A webtoon scene's page (#1111, unification U5): the selected webtoon representation's slices in
//! their renderer – stacked top-down for `vertical`, side by side for `horizontal` (a choice per
//! webtoon scene, MODEL.md §2.7). Each cell says what the slice shows: another representation
//! through a camera (`from: { rep, camera }` – a scene, a still, a picture rep), the slice's own
//! picture, or nothing; a slice without a shot under it is allowed, and the cell draws what it
//! shows live (#1111 u6): the picture's thumbnail, or the file the `from` resolves to – the same
//! rule the server serves. The head's Vertical / Horizontal choice writes `renderer.type` through
//! the chapter draft like every chapter edit.
use super::{Pick, Read, SliceKey, Story};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::{self, fit_sans};
use deck_story::story::{Page, PageFlow, SliceShows};
use serde_json::Value;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// a pressable control of the Page panel
#[derive(Clone, Debug, PartialEq)]
pub enum PagePress {
    Compose(super::ComposePress),
    /// focus slice n (0-based)
    Slice(usize),
    /// the page's renderer flow
    Flow(PageFlow),
    /// the footer's plus: a new empty slice at the end (the creator's add-last)
    Add,
    /// a new empty slice after slice n (the creator's per-slice Add)
    Insert(usize),
    /// slice n goes (the creator's Remove)
    Remove(usize),
    /// slice n takes place `to` (the creator's drag, one step at a time here)
    Move { index: usize, to: usize },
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

/// a page cell's live picture key in the kit atlas: its own range under the lettering text boxes',
/// clear of the media book's `u64::MAX - serial * 12 - i` keys and the library's stills
pub fn page_picture_key(path: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    path.hash(&mut hasher);
    0x7D00_0000_0000_0000 | (hasher.finish() & 0x00FF_FFFF_FFFF_FFFF)
}

impl Story {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn receive_history_chapter(&mut self, key: &super::ChapterKey, data: Value, version: u64) -> Result<(), String> {
        if !self.chapter_history_settled(key) {
            return Err("Story has a pending draft; reopen the chapter after resolving it.".into());
        }
        if self.chapter_draft_version(key).is_some_and(|held| version < held) {
            return Err("Story received an older history revision.".into());
        }
        let open = self.chapter_key().as_ref() == Some(key);
        let focused = match (&self.focused, open) {
            (Some(Pick::Slice(slice)), true) => self.scene_by_id(&slice.scene)
                .and_then(|scene| scene.page(&slice.representation))
                .and_then(|page| page.slices.get(slice.index).map(|s| (slice.clone(), s.value.clone()))),
            _ => None,
        };
        self.receive_versioned(&Read::Chapter(key.clone()), data, Some(version))?;
        if open {
            self.status = None;
            self.close_canvas();
            if let Some((mut slice, value)) = focused {
                let next = self.scene_by_id(&slice.scene).and_then(|scene| scene.page(&slice.representation)).and_then(|page| {
                    let mut matches = page.slices.iter().filter(|s| s.value == &value);
                    let found = matches.next()?;
                    matches.next().is_none().then(|| (found.index, found.shot.map(str::to_owned)))
                });
                if let Some((index, shot)) = next {
                    slice.index = index;
                    slice.shot = shot;
                    if matches!(self.level, super::Level::Keys(_)) {
                        self.level = super::Level::Keys(slice.clone());
                    }
                    self.focused = Some(Pick::Slice(slice));
                } else {
                    if matches!(self.level, super::Level::Keys(_)) {
                        self.level = super::Level::Page { scene: slice.scene, rep: slice.representation };
                    }
                    self.focused = None;
                }
            }
        }
        Ok(())
    }

    fn slice_refusal(&self, press: &PagePress, scene: &str, rep: &str) -> Option<&'static str> {
        let page = self.page()?;
        let len = page.slices.len();
        // Include the new destination: an old result there would silently attach to a new picture.
        let affected = |i: usize| match *press {
            PagePress::Add => i == len,
            PagePress::Insert(after) => i > after && i <= len,
            PagePress::Remove(at) => (at..len).contains(&i),
            PagePress::Move { index, to } => i == index || i == to,
            _ => false,
        };
        if matches!(press, PagePress::Move { .. }) && page.slices.iter().any(|slice| affected(slice.index) && slice.value["items"].as_array().is_some_and(|items| !items.is_empty())) {
            return Some("Reordering slices with placements may change their tap priority or ownership.");
        }
        let doc = self.canvas_doc()?;
        let prefix = format!("{rep}/slices/");
        let level = format!("{scene}/{prefix}");
        let touches = |suffix: &str| {
            suffix.split_once('/').is_some_and(|(index, rest)| {
                rest.starts_with("image") && index.parse().is_ok_and(affected)
            })
        };
        if self.canvas_slot().is_some_and(|slot| {
            slot.scene == scene && slot.representation.strip_prefix(&prefix).is_some_and(touches)
        }) {
            return Some("Close the slice canvas before changing its position.");
        }
        // A canvas can have listeners outside this chapter. Moving just the local keys is unsafe.
        let owner = format!("story:{}/{level}", self.chapter_key()?.address());
        if page.slices.iter().any(|s| affected(s.index) && s.image.is_some_and(|v| v.starts_with("generator:")))
            || ["spore_results", "own_values"].iter().any(|field| {
                doc[field].as_object().is_some_and(|map| {
                    map.keys().any(|key| key.strip_prefix(&level).is_some_and(touches))
                })
            })
            || references_slot(doc, &owner, &touches)
        {
            return Some("This change would detach a slice's canvas or its events.");
        }
        if matches!(*press, PagePress::Remove(at) if page.slices.get(at)?.value != &new_slice()) {
            return Some("Only a new, empty slice can be removed. Other slices cannot be recovered here.");
        }
        None
    }

    /// the page of the selected webtoon representation, if one is shown
    pub fn page(&self) -> Option<Page<'_>> {
        let (scene, rep) = self.selection()?;
        scene.page(rep.id())
    }

    /// the picture file a page cell draws live (#1111 u6): what its `from` resolves to (the same
    /// rule the server serves, `StoryScene::from_picture`), or – when `from` names nothing with a
    /// file to serve – the slice's own `image`, as the reader reads it served as stored
    pub(super) fn slice_picture(&self, slice: &deck_story::story::PageSlice<'_>) -> Option<String> {
        let (scene, _) = self.selection()?;
        Some(match scene.from_picture(slice.value) {
            Some(path) => path,
            None => slice.image?.to_string(),
        })
    }

    /// the picture files the shown page's cells want (#1111 u6), once each: the host feeds every
    /// one; a slice whose `from` serves nothing and has no picture of its own asks for none
    pub fn page_picture_refs(&self) -> Vec<String> {
        let mut refs = Vec::new();
        let Some(page) = self.page() else { return refs };
        for slice in &page.slices {
            if let Some(path) = self.slice_picture(slice) {
                if !refs.contains(&path) {
                    refs.push(path);
                }
            }
            if self.composing() {
                for item in slice.value["items"].as_array().into_iter().flatten() {
                    if let Some(path) = item["item"].as_str().and_then(|item| self.placement_picture(item)) {
                        if !refs.iter().any(|held| held == path) { refs.push(path.into()); }
                    }
                }
            }
        }
        if self.composing() {
            if let Some(library) = self.binding.fixture.as_ref().and_then(|f| f["composition"]["library"].as_object()) {
                refs.extend(library.values().filter_map(Value::as_str).map(str::to_owned));
            }
        }
        refs
    }

    /// the cells' live pictures for the kit atlas, after the host fed them: (key, w, h, pixels)
    pub fn page_cell_pictures(&self) -> Vec<(u64, [u32; 2], &[u8])> {
        self.page_picture_refs()
            .iter()
            .filter_map(|path| {
                self.page_pictures.get(path).map(|(w, h, pixels)| (page_picture_key(path), [*w, *h], pixels.as_slice()))
            })
            .collect()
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
        head + cells + t.size.row + t.size.pad
    }

    /// a press on a Page control: a slice cell focuses it on the strip, a flow choice is a chapter
    /// draft edit (the same save and reload path as every chapter edit)
    pub fn page_press(&mut self, press: PagePress) -> Option<Read> {
        match press {
            PagePress::Compose(action) => { self.compose_press(action); None }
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
            PagePress::Add | PagePress::Insert(_) | PagePress::Remove(_) | PagePress::Move { .. } => {
                self.slice_edit(press);
                None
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

    /// Add / Insert / Remove / Move on the selected webtoon rep's `slices` – one chapter-draft edit
    /// like the renderer choice (the creator's slice list: a new slice is the standard's 390 × 624
    /// and stands empty until it gets a picture or a `from`). The focused slice follows the edit.
    fn slice_edit(&mut self, press: PagePress) {
        let Some((scene, rep)) = self.selection() else { return };
        if rep.kind() != "webtoon" {
            return;
        }
        let (scene, rep) = (scene.id.clone(), rep.id().to_string());
        if let Some(reason) = self.slice_refusal(&press, &scene, &rep) {
            self.status = Some(reason.into());
            return;
        }
        let message = match &press {
            PagePress::Add | PagePress::Insert(_) => "Add a slice",
            PagePress::Remove(_) => "Remove a slice",
            PagePress::Move { .. } => "Move a slice",
            _ => return,
        };
        let edited = self.edit_chapter(message, |doc| {
            let scene = doc["scenes"].as_array_mut()?.iter_mut().find(|s| s["id"] == scene)?;
            let rep = scene["representations"]
                .as_array_mut()?
                .iter_mut()
                .find(|r| r["id"] == rep && r["kind"] == "webtoon")?;
            let object = rep.as_object_mut()?;
            if !object.contains_key("slices") {
                object.insert("slices".into(), Value::Array(Vec::new()));
            }
            let slices = object.get_mut("slices")?.as_array_mut()?;
            match &press {
                PagePress::Add => slices.push(new_slice()),
                PagePress::Insert(index) if *index < slices.len() => slices.insert(*index + 1, new_slice()),
                PagePress::Remove(index) => {
                    if *index >= slices.len() {
                        return None;
                    }
                    slices.remove(*index);
                }
                PagePress::Move { index, to } => {
                    if *index >= slices.len() || *to >= slices.len() || index == to {
                        return None;
                    }
                    slices.swap(*index, *to);
                }
                _ => return None,
            }
            Some(())
        });
        if !edited {
            return;
        }
        self.status = None;
        // the focused slice keeps pointing at its slice: a remove drops the focus when the slice is
        // gone or lands on the slice that took its place, a move follows the slice
        let Some(super::Pick::Slice(key)) = &self.focused else { return };
        if key.scene != scene || key.representation != rep {
            return;
        }
        let at = key.index;
        let next = match press {
            PagePress::Remove(index) if at == index => {
                let len = self.page().map_or(0, |page| page.slices.len());
                if len == 0 {
                    self.focused = None;
                    return;
                }
                Some(at.min(len - 1))
            }
            PagePress::Remove(index) if at > index => Some(at - 1),
            PagePress::Insert(index) if at > index => Some(at + 1),
            PagePress::Move { index, to } if at == index => Some(to),
            PagePress::Move { index, to } if at == to => Some(index),
            _ => None,
        };
        if let Some(next) = next {
            let shot = self.page().and_then(|p| p.slices.get(next)?.shot.map(str::to_owned));
            let Some(Pick::Slice(key)) = &mut self.focused else { return };
            key.index = next;
            key.shot = shot;
        }
    }

    /// a slice text box's picture key in the kit atlas: its own range, clear of the media book's
    /// `u64::MAX - serial * 12 - i` keys and the library's stills
    pub(super) fn lettering_key(slice: usize, dialog: usize) -> u64 {
        0x7E00_0000_0000_0000 | ((slice as u64) << 20) | dialog as u64
    }

    /// Re-lay out and re-raster the page's text boxes when its slices changed (#1112). True when the
    /// pictures changed and the host should pack them into the kit atlas again. The fingerprint is
    /// the slices' JSON: any dialog, size or place edit rebuilds the whole page's letters.
    pub fn refresh_lettering(&mut self) -> bool {
        let doc = self.page().map(|page| {
            let mut hasher = DefaultHasher::new();
            self.compose.locale.hash(&mut hasher);
            for slice in &page.slices {
                slice.index.hash(&mut hasher);
                slice.value.to_string().hash(&mut hasher);
            }
            hasher.finish()
        });
        if self.lettering_doc == doc {
            return false;
        }
        self.lettering_doc = doc;
        self.lettering.clear();
        self.lettering_sets.clear();
        let dialogs: Vec<_> = self.page().map(|page| {
            page.slices.iter().flat_map(|slice| {
                let (_, _, w, h) = size_of(slice);
                slice.value["dialog"].as_array().into_iter().flatten().enumerate().map(move |(i, dialog)| {
                    (Self::lettering_key(slice.index, i), dialog.clone(), w as u32, h as u32)
                }).collect::<Vec<_>>()
            }).collect()
        }).unwrap_or_default();
        for (key, dialog, w, h) in dialogs {
            if let Some(pixels) = deck_story::text_box::render(&mut self.lettering, &dialog, (w, h), self.compose.locale.as_deref()) {
                self.lettering_sets.insert(key, (w, h, pixels));
            }
        }
        true
    }

    /// the letters' RGBA for the kit atlas, after `refresh_lettering`: (key, w, h, pixels)
    pub fn lettering_pictures(&self) -> Vec<(u64, [u32; 2], &[u8])> {
        self.lettering_sets.iter().map(|(key, (w, h, pixels))| (*key, [*w, *h], pixels.as_slice())).collect()
    }

    /// The page: the flow choice in its head, then the slices in their renderer. `area` is the
    /// panel's content; what does not fit is left out, the panel scrolls.
    pub fn draw_page(&self, d: &mut DrawList, t: &Tokens, area: Rect, pointer: (f32, f32), hits: &mut Vec<(Rect, PagePress)>) {
        hits.clear();
        if self.composing() { self.draw_composition(d, t, area, pointer, hits); return; }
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
        let count = page.slices.len();
        // the footer's plus (the creator's add-last) closes the cells
        let row_of = CellRow { t, count, flow: page.flow, pointer };
        let add = match page.flow {
            PageFlow::Vertical => {
                let w = body.w - 2.0 * pad;
                for slice in &page.slices {
                    let (cw, ch) = cell_size(slice, w);
                    let r = Rect { x: body.x + pad, y, w: cw, h: ch };
                    self.cell(d, r, slice, focused == Some(slice.index), row_of, hits);
                    y += ch + pad;
                    if y > body.y + body.h {
                        break;
                    }
                }
                Rect { x: body.x + pad, y: y.min(body.y + body.h - row), w: body.w - 2.0 * pad, h: row }
            }
            PageFlow::Horizontal => {
                let h = (body.h - pad - row).min(t.size.rem(12.0));
                let mut x = body.x + pad;
                for slice in &page.slices {
                    let (_, _, sw, sh) = size_of(slice);
                    let cw = if sh > 0.0 { (h * sw / sh).max(t.size.rem(3.0)) } else { t.size.rem(6.0) };
                    let r = Rect { x, y, w: cw.min(body.w), h };
                    self.cell(d, r, slice, focused == Some(slice.index), row_of, hits);
                    x += r.w + pad;
                    if x > body.x + body.w {
                        break;
                    }
                }
                Rect { x, y, w: t.size.rem(4.0).min(body.x + body.w - x), h }
            }
        };
        // a page with no slices invites the first one (the creator's dashed empty slot)
        if page.slices.is_empty() {
            d.outline(add.x, add.y, add.w.max(t.size.rem(6.0)), row, (t.size.edge, t.size.edge), t.color.line);
        }
        let state = if add.has(pointer.0, pointer.1) { "hover" } else { "rest" };
        let r = controls::button(d, t, (add.x, add.y, row), "+ a slice", "button_plain", state);
        hits.push((r, PagePress::Add));
    }

    /// one slice on the page: a framed cell with its number and what it shows – drawn live (#1111
    /// u6) when the host has fed its picture: its own image, or the file its `from` resolves to,
    /// fitted between the number and the caption, the letters over it; the focused one
    /// carries the slice tools of the creator's row menu – earlier / later one place (its drag, a
    /// step at a time), + a new empty slice after it, × removes it
    fn cell(&self, d: &mut DrawList, r: Rect, slice: &deck_story::story::PageSlice<'_>, focused: bool, row_of: CellRow, hits: &mut Vec<(Rect, PagePress)>) {
        let CellRow { t, count, flow, pointer } = row_of;
        let ground = match &slice.shows {
            SliceShows::Empty => t.color.control,
            _ => t.color.panel(),
        };
        d.rect(r.x, r.y, r.w, r.h, ground);
        let ink = if focused { t.color.text } else { t.color.line };
        d.outline(r.x, r.y, r.w, r.h, (t.size.edge, t.size.edge * if focused { 2.0 } else { 1.0 }), ink);
        // the live picture over the label (#1111 u6): what the slice shows – its own image, or the
        // file its `from` resolves to – fitted between the cell's number and its caption; the slice's
        // letters draw over it, the label says what it is
        if let Some(path) = self.slice_picture(slice) {
            if let Some((w, h, _)) = self.page_pictures.get(&path) {
                let pad = t.size.pad;
                let top = r.y + t.size.font * 1.25 + pad * 0.5;
                let bottom = r.y + r.h - t.size.font * 1.25 - pad * 0.5;
                let (aw, ah) = ((r.w - 2.0 * pad).max(0.0), (bottom - top).max(0.0));
                if aw > 0.0 && ah > 0.0 && *w > 0 && *h > 0 {
                    let aspect = *w as f32 / *h as f32;
                    let (fw, fh) = if aw / ah > aspect { (ah * aspect, ah) } else { (aw, aw / aspect) };
                    d.picture(r.x + pad + (aw - fw) * 0.5, top + (ah - fh) * 0.5, fw, fh, page_picture_key(&path));
                }
            }
        }
        if let Some(dialogs) = slice.value["dialog"].as_array() {
            for i in 0..dialogs.len() {
                let key = Self::lettering_key(slice.index, i);
                if self.lettering_sets.contains_key(&key) {
                    deck_kit::editor::text_box::draw(d, r, key);
                }
            }
        }
        let pad = t.size.pad;
        let label = format!("s{}", slice.index + 1);
        d.sans(r.x + pad, r.y + pad * 0.5, t.size.font, &label, if focused { t.color.text } else { t.color.muted });
        let text = match slice.shot {
            Some(shot) => format!("{} · {shot}", shows_text(slice)),
            None => shows_text(slice),
        };
        let text = fit_sans(d, t.size.font, &text, r.w - 2.0 * pad);
        d.sans(r.x + pad, r.y + r.h - t.size.font * 1.25 - pad * 0.5, t.size.font, &text, t.color.muted);
        if focused && r.h > t.size.row + pad {
            // the tool row in the cell's top-right (their hits land before the cell's, so they win)
            let (earlier, later) = match flow {
                PageFlow::Vertical => ("↑", "↓"),
                PageFlow::Horizontal => ("←", "→"),
            };
            let mut tools: Vec<(&str, PagePress)> = vec![
                ("×", PagePress::Remove(slice.index)),
                ("+", PagePress::Insert(slice.index)),
            ];
            if slice.index + 1 < count {
                tools.push((later, PagePress::Move { index: slice.index, to: slice.index + 1 }));
            }
            if slice.index > 0 {
                tools.push((earlier, PagePress::Move { index: slice.index, to: slice.index - 1 }));
            }
            let h = t.size.row - pad;
            let mut x = r.x + r.w - pad;
            for (word, press) in tools {
                x -= d.sans_width(t.size.font, word) + 3.0 * pad;
                let state = if (Rect { x, y: r.y + pad * 0.5, w: d.sans_width(t.size.font, word) + 3.0 * pad, h }).has(pointer.0, pointer.1) {
                    "hover"
                } else {
                    "rest"
                };
                let br = controls::button(d, t, (x, r.y + pad * 0.5, h), word, "button_quiet", state);
                hits.push((br, press));
            }
        }
        let r = if r.has(pointer.0, pointer.1) {
            d.outline(r.x, r.y, r.w, r.h, (t.size.edge, t.size.edge), t.color.hover);
            r
        } else {
            r
        };
        hits.push((r, PagePress::Slice(slice.index)));
    }
}

// Homes and event addresses may also occur inside serialized results on another slot.
fn references_slot(value: &Value, owner: &str, touches: &impl Fn(&str) -> bool) -> bool {
    match value {
        Value::String(text) => text.split(owner).skip(1).any(touches),
        Value::Array(items) => items.iter().any(|item| references_slot(item, owner, touches)),
        Value::Object(map) => map.values().any(|item| references_slot(item, owner, touches)),
        _ => false,
    }
}

/// An empty slice at the reader's standard size.
fn new_slice() -> Value {
    serde_json::json!({ "width": 390, "height": 624 })
}

/// a slice's pixel size from the group (`width`/`height`), defaulted like the reader's standard
fn size_of(slice: &deck_story::story::PageSlice<'_>) -> (f32, f32, f32, f32) {
    let num = |key: &str| slice.value.get(key).and_then(Value::as_f64).map(|v| v as f32).filter(|v| *v > 0.0);
    let w = num("width").unwrap_or(390.0);
    let h = num("height").unwrap_or(624.0);
    (0.0, 0.0, w, h)
}

/// what every cell of a page shares: the tokens, the page's slice count, its flow and the pointer
#[derive(Clone, Copy)]
struct CellRow<'t> {
    t: &'t Tokens,
    count: usize,
    flow: PageFlow,
    pointer: (f32, f32),
}

/// a slice's cell in a vertical page: its stored aspect fitted into `width` (unseen sizes count
/// as the reader's standard 390 × 624)
fn cell_size(slice: &deck_story::story::PageSlice<'_>, width: f32) -> (f32, f32) {
    let (_, _, w, h) = size_of(slice);
    let h = if w > 0.0 { width * h / w } else { width };
    (width, h.clamp(28.0, 640.0))
}
