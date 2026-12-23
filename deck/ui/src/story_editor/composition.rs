use super::{DraftTarget, InspectorAnswer, InspectorPress, PagePress, Story};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::text::Field;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use serde_json::{json, Value};

mod question;
use question::QuestionForm;

#[derive(Debug, Clone, PartialEq)]
pub enum ComposePress {
    Library,
    Place(String),
    Item(String),
    Box(String),
    Cursor(usize),
    SaveLettering,
    Reveal,
    Question,
    QuestionText(usize),
    QuestionDestination(usize),
    QuestionPick(String),
    QuestionBack,
    QuestionPage(usize),
    QuestionSave,
    Pick,
    New,
    NewBox,
    Cancel,
    Locale(String),
    Preview,
    Return,
    Start,
    Finish,
    Surface(usize, Rect),
}

#[derive(Debug, Default, PartialEq)]
enum Tool {
    #[default]
    Select,
    Place(String),
    Reveal,
    Question,
    Pick,
    New,
}

type Drag = (String, usize, Rect, (f32, f32), (f32, f32));

#[derive(Default)]
pub(super) struct Composition {
    pub(super) locale: Option<String>,
    pub(super) field: Option<Field>,
    original: Option<Value>,
    question: Option<QuestionForm>,
    box_drag: Option<(String, usize, Rect, (f32, f32))>,
    item: Option<String>,
    dialog: Option<String>,
    tool: Tool,
    zoom: f32,
    scroll: f32,
    drag: Option<Drag>,
    preview_version: Option<u64>,
    context: Option<(super::ChapterKey, String, String)>,
    pictures: std::collections::BTreeMap<String, String>,
}

fn array<'a>(doc: &'a Value, key: &str) -> &'a [Value] {
    doc[key].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn find<'a>(slices: &'a mut [Value], kind: &str, id: &str) -> Option<&'a mut Value> {
    slices
        .iter_mut()
        .filter_map(|s| s.get_mut(kind)?.as_array_mut())
        .flatten()
        .find(|row| row["id"] == id)
}

fn next_id(slices: &[Value], key: &str, prefix: &str) -> String {
    (1..)
        .map(|i| format!("{prefix}-{i}"))
        .find(|id| {
            !slices
                .iter()
                .flat_map(|s| array(s, key))
                .any(|v| v["id"] == *id)
        })
        .unwrap()
}

fn append(slice: &mut Value, kind: &str, value: Value) -> Option<()> {
    slice
        .as_object_mut()?
        .entry(kind)
        .or_insert_with(|| json!([]))
        .as_array_mut()?
        .push(value);
    Some(())
}

fn pos(rect: Rect, at: (f32, f32)) -> (f32, f32) {
    (
        (at.0 - rect.x) * 100.0 / rect.w,
        (at.1 - rect.y) * 100.0 / rect.h,
    )
}

fn object_rect(art: Rect, value: &Value) -> Rect {
    let n = |key: &str, fallback| value["rect"][key].as_f64().unwrap_or(fallback) as f32 * 0.01;
    Rect {
        x: art.x + n("x", 0.0) * art.w,
        y: art.y + n("y", 0.0) * art.h,
        w: n("width", 25.0) * art.w,
        h: n("height", 10.0) * art.h,
    }
}

impl Story {
    pub fn composing(&self) -> bool {
        self.compose.context.as_ref().is_some_and(|(key, scene, rep)| {
            self.chapter_key().as_ref() == Some(key) && self.selection().is_some_and(|(s, r)| &s.id == scene && r.id() == rep)
        }) || self.binding
            .fixture
            .as_ref()
            .and_then(|f| f.get("composition"))
            .is_some_and(|study| {
                self.selection().is_some_and(|(scene, rep)| {
                    study["scene"] == scene.id && study["representation"] == rep.id()
                })
            })
    }

    pub fn composition_library(&self) -> Vec<String> {
        if !self.composing() {
            return Vec::new();
        }
        self.study()["library"]
            .as_object()
            .into_iter()
            .flat_map(|library| library.keys().cloned())
            .collect()
    }

    pub fn preview_snapshot(&self) -> Option<Value> {
        let version = self.compose.preview_version?;
        let key = self.chapter_key()?;
        let (doc, current) = self.binding.drafts.get(&key)?;
        if *current != Some(version) {
            return None;
        }
        Some(
            json!({"revision": version, "chapter": doc, "scene": self.selection()?.0.id,
            "representation": self.selection()?.1.id(), "locale": self.locale(), "item": self.compose.item,
            "zoom": self.compose.zoom, "scroll": self.compose.scroll}),
        )
    }

    pub fn receive_placement_picture(&mut self, item: &str, path: &str) {
        if self.compose.pictures.get(item).is_none_or(|held| held != path) {
            self.compose.pictures.insert(item.into(), path.into());
        }
    }

    pub(super) fn placement_picture(&self, item: &str) -> Option<&str> {
        self.study()["library"][item].as_str().or_else(|| self.compose.pictures.get(item).map(String::as_str))
    }

    pub(super) fn selected_placement(&self) -> Option<&str> { self.compose.item.as_deref() }

    pub fn placing_asset(&self) -> Option<&str> {
        match &self.compose.tool {
            Tool::Place(id) => Some(id),
            _ => None,
        }
    }

    fn study(&self) -> &Value {
        self.binding.fixture.as_ref().map(|fixture| &fixture["composition"]).unwrap_or(&Value::Null)
    }

    fn edit_page(
        &mut self,
        message: &'static str,
        edit: impl FnOnce(&mut Vec<Value>) -> Option<()>,
    ) -> bool {
        if !self.composing() || self.compose.preview_version.is_some() {
            return false;
        }
        let Some((scene, rep)) = self.selection() else {
            return false;
        };
        let (scene, rep) = (scene.id.clone(), rep.id().to_owned());
        self.edit_chapter(message, |doc| {
            let scene = doc["scenes"]
                .as_array_mut()?
                .iter_mut()
                .find(|s| s["id"] == scene)?;
            let rep = scene["representations"]
                .as_array_mut()?
                .iter_mut()
                .find(|r| r["id"] == rep)?;
            edit(rep["slices"].as_array_mut()?)
        })
    }

    fn object(&self, kind: &str, id: &str) -> Option<&Value> {
        self.page()?
            .slices
            .into_iter()
            .flat_map(|s| array(s.value, kind))
            .find(|v| v["id"] == id)
    }

    fn locale(&self) -> String {
        self.compose
            .locale
            .clone()
            .or_else(|| self.script_locales().into_iter().next())
            .unwrap_or_else(|| "en".into())
    }

    fn type_in(&mut self, id: String) {
        let locale = self.locale();
        let Some(dialog) = self.object("dialog", &id) else {
            return;
        };
        let text = &dialog["text"];
        let mut field = Field::with(&deck_story::lettering::editable_text(text, &locale));
        field.end(false);
        self.compose.original = Some(text.clone());
        self.compose.dialog = Some(id);
        self.compose.field = Some(field);
    }

    pub(super) fn edit_compose_field(&mut self, edit: impl FnOnce(&mut Field)) -> InspectorAnswer {
        if !self.composing() { return InspectorAnswer::Ignored; }
        let Some(field) = self.compose.field.as_mut() else {
            return InspectorAnswer::Ignored;
        };
        edit(field);
        InspectorAnswer::Edited
    }

    pub fn lettering_typing(&self) -> bool { self.composing() && self.compose.field.is_some() }

    pub fn finish_lettering(&mut self) -> bool {
        if self.compose.field.is_some() && !self.composing() { return false; }
        let Some(field) = self.compose.field.take() else { return true };
        if self.compose.question.is_some() { return self.finish_question_field(field); }
        let Some(original) = self.compose.original.take() else { return false };
        let Some(id) = self.compose.dialog.clone() else { return false };
        let locale = self.locale();
        let before = deck_story::lettering::editable_text(&original, &locale);
        if field.text == before { return true; }
        let source = self.script_locales().first().cloned().unwrap_or_else(|| locale.clone());
        if self.edit_page("Edit lettering", |slices| {
            let value = &mut find(slices, "dialog", &id)?["text"];
            if *value != original { return None; }
            deck_story::lettering::set_localized_text(value, &source, &locale, &field.text)?;
            Some(())
        }) { true } else {
            self.compose.original = Some(original);
            self.compose.field = Some(field);
            self.status = Some("The lettering could not be saved. Retry or cancel typing.".into());
            false
        }
    }

    pub(crate) fn compose_press(&mut self, press: ComposePress) {
        if press == ComposePress::Start {
            if let (Some(key), Some((scene, rep))) = (self.chapter_key(), self.selection()) {
                if rep.kind() == "webtoon" {
                    self.compose = Composition { context: Some((key, scene.id.clone(), rep.id().into())), ..Default::default() };
                }
            }
            return;
        }
        if !self.composing() {
            return;
        }
        if self.compose.preview_version.is_some() && !matches!(press, ComposePress::Return) {
            return;
        }
        if !matches!(press, ComposePress::Cursor(_) | ComposePress::Cancel | ComposePress::Box(_)) && !self.finish_lettering() { return; }
        match press {
            ComposePress::Start | ComposePress::SaveLettering => {},
            ComposePress::Finish => self.compose = Composition::default(),
            ComposePress::Library => {}
            ComposePress::Place(asset) => self.compose.tool = Tool::Place(asset),
            ComposePress::Item(id) => {
                if self.compose.tool == Tool::Select {
                    self.compose.field = None;
                    self.compose.item = Some(id);
                    self.compose.dialog = None;
                }
            }
            ComposePress::Box(id) if self.compose.tool == Tool::Pick => {
                let Some(item) = self.compose.item.clone() else {
                    return;
                };
                if self.canvas_doc().is_none_or(|doc| placements(doc).filter(|v| v["id"] == item).count() != 1) {
                    self.status = Some("This placement's identity is ambiguous.".into());
                    return;
                }
                let mut linked = false;
                self.edit_page("Link placement to lettering", |slices| {
                    linked = link(slices, &item, &id).is_some();
                    linked.then_some(())
                });
                if linked {
                    self.compose.tool = Tool::Select;
                    self.status = None;
                } else {
                    self.status = Some("The lettering link could not be saved.".into());
                }
            }
            ComposePress::Box(id) if self.compose.tool == Tool::Select => {
                if (self.compose.dialog.as_deref() != Some(&id) || self.compose.field.is_none()) && self.finish_lettering() {
                    self.type_in(id);
                }
            },
            ComposePress::Cursor(byte) => {
                if let Some(field) = self
                    .compose
                    .field
                    .as_mut()
                    .filter(|f| f.preedit.is_none() && f.text.is_char_boundary(byte))
                {
                    field.go(byte, false);
                }
            }
            ComposePress::Reveal => self.compose.tool = Tool::Reveal,
            ComposePress::Question => self.open_question(),
            ComposePress::QuestionText(_) | ComposePress::QuestionDestination(_) | ComposePress::QuestionPick(_) | ComposePress::QuestionBack | ComposePress::QuestionPage(_) | ComposePress::QuestionSave => self.question_press(press),
            ComposePress::Pick => self.compose.tool = Tool::Pick,
            ComposePress::New => self.compose.tool = Tool::New,
            ComposePress::NewBox => { self.compose.item = None; self.compose.tool = Tool::New; }
            ComposePress::Cancel => {
                self.compose.tool = Tool::Select;
                self.compose.drag = None;
                self.compose.box_drag = None;
                self.compose.original = None;
                self.compose.question = None;
                self.compose.field = None;
            }
            ComposePress::Locale(locale) => {
                self.compose.locale = Some(locale);
                self.compose.field = None;
            }
            ComposePress::Preview => {
                let Some(key) = self.chapter_key() else {
                    return;
                };
                if self.timeline_pending(&DraftTarget::Chapter(key.clone())) {
                    self.status = Some("Preview is waiting for the current edit to save".into());
                    return;
                }
                self.status = None;
                self.compose.preview_version = self
                    .binding
                    .drafts
                    .get(&key)
                    .and_then(|(_, version)| *version);
                self.compose.field = None;
            }
            ComposePress::Return => {
                self.compose.preview_version = None;
            }
            ComposePress::Surface(..) | ComposePress::Box(_) => {}
        }
    }

    pub fn compose_pointer_press(
        &mut self,
        hit: &PagePress,
        art: Option<(usize, Rect)>,
        at: (f32, f32),
    ) -> bool {
        let PagePress::Compose(action) = hit else {
            return false;
        };
        if !self.composing() {
            return false;
        }
        if self.compose.question.is_some() { return true; }
        if let Some((index, rect)) = art {
            let (x, y) = pos(rect, at);
            match &self.compose.tool {
                Tool::Place(asset) => {
                    let asset = asset.clone();
                    if !(0.0..=82.0).contains(&x) || !(0.0..=90.0).contains(&y) {
                        self.status = Some("Place the item entirely inside the slice.".into());
                        return true;
                    }
                    let Some(doc) = self.canvas_doc() else { return true };
                    let id = chapter_placement_id(doc, &asset);
                    let mut placed = None;
                    if self.edit_page("Place Library item", |slices| {
                        append(slices.get_mut(index)?, "items", json!({"id":id,"item":asset,"rect":{"x":x,"y":y,"width":18,"height":10}}))?;
                        placed = Some(id);
                        Some(())
                    }) { self.compose.item = placed; self.compose.dialog = None; self.compose.field = None; self.compose.tool = Tool::Select; self.status = None; }
                    return true;
                }
                Tool::New => {
                    let item = self.compose.item.clone();
                    let locale = self.locale();
                    let mut created = None;
                    if self.edit_page("Create linked lettering", |slices| {
                        let id = next_id(slices, "dialog", "line");
                        append(slices.get_mut(index)?, "dialog", json!({"id":id,"text":{locale:""},"frame":true,"rect":{"x":x,"y":y,"width":38,"height":12}}))?;
                        if let Some(item) = &item { link(slices, item, &id)?; }
                        created = Some(id);
                        Some(())
                    }) { self.compose.tool = Tool::Select; self.type_in(created.unwrap()); }
                    return true;
                }
                Tool::Select if self.compose.preview_version.is_none() => {
                    if let ComposePress::Box(id) = action {
                        if self.compose.field.is_none() || self.compose.dialog.as_deref() != Some(id) {
                            if !self.finish_lettering() { return true; }
                            self.compose.dialog = Some(id.clone());
                            self.compose.box_drag = Some((id.clone(), index, rect, at));
                            return true;
                        }
                    }
                    if let ComposePress::Item(id) = action {
                        if let Some(item) = self.object("items", id) {
                            let origin = (
                                item["rect"]["x"].as_f64().unwrap_or_default() as f32,
                                item["rect"]["y"].as_f64().unwrap_or_default() as f32,
                            );
                            self.compose.drag = Some((id.clone(), index, rect, (x, y), origin));
                        }
                    }
                }
                _ => {}
            }
        }
        self.compose_press(action.clone());
        true
    }

    pub fn compose_dragging(&self) -> bool {
        self.compose.drag.is_some() || self.compose.box_drag.is_some()
    }

    pub fn compose_release(&mut self, at: (f32, f32)) {
        self.compose_release_on(at, None);
    }

    pub fn compose_release_on(&mut self, at: (f32, f32), surface: Option<(usize, Rect)>) {
        if let Some((id, from, source, start)) = self.compose.box_drag.take() {
            if (at.0 - start.0).abs() + (at.1 - start.1).abs() < 3.0 {
                self.type_in(id);
                return;
            }
            let Some((to, target)) = surface.or_else(|| source.has(at.0, at.1).then_some((from, source))) else { return };
            let Some(dialog) = self.object("dialog", &id) else { return };
            let original = object_rect(source, dialog);
            let next = pos(target, (original.x + at.0 - start.0, original.y + at.1 - start.1));
            if self.edit_page("Move lettering", |slices| {
                deck_story::text_box::move_dialog(slices, &id, from, to, next, (source.w / target.w, source.h / target.h), pos(target, (source.x, source.y)))
            }) { self.status = None; }
            else { self.status = Some("The lettering could not be moved here.".into()); }
            return;
        }
        let Some((id, index, rect, start, origin)) = self.compose.drag.take() else {
            return;
        };
        let to = pos(rect, at);
        if (to.0 - start.0).abs() + (to.1 - start.1).abs() < 0.1 {
            return;
        }
        let next = (origin.0 + to.0 - start.0, origin.1 + to.1 - start.1);
        let Some(page) = self.page() else { return };
        let Some(slice) = page.slices.get(index) else { return };
        let items = array(slice.value, "items");
        let Some(doc) = self.canvas_doc() else { return };
        if placements(doc).filter(|v| v["id"] == id).take(2).count() != 1 {
            self.status = Some("This placement's identity is ambiguous.".into());
            return;
        }
        let Some(item) = items.iter().find(|v| v["id"] == id) else {
            self.status = Some("This placement has changed ownership.".into());
            return;
        };
        let Some(before) = tap_rect(item) else {
            self.status = Some("This placement's tap bounds cannot be verified.".into());
            return;
        };
        if item["rect"]["x"].as_f64().map(|x| x as f32) != Some(origin.0) || item["rect"]["y"].as_f64().map(|y| y as f32) != Some(origin.1) {
            self.status = Some("The placement changed while it was being moved.".into());
            return;
        }
        let after = Rect { x: before.x + next.0 - origin.0, y: before.y + next.1 - origin.1, ..before };
        if !rect.has(at.0, at.1) || after.x < 0.0 || after.y < 0.0 || after.x + after.w > 100.0 || after.y + after.h > 100.0 {
            self.status = Some("Moving outside the slice would change placement ownership.".into());
            return;
        }
        let targets = items.iter().filter(|other| other["id"] != id)
            .chain(array(slice.value, "events").iter().map(|event| &event["trigger"]).filter(|trigger| trigger["rect"].is_object()))
            .chain(array(&slice.value["audio"]["audio"], "samples").iter().map(|sample| &sample["trigger"]).filter(|trigger| trigger["rect"].is_object()));
        if targets.into_iter().any(|other| tap_rect(other).is_none_or(|bounds| overlaps(after, bounds) || overlaps(before, bounds))) {
            self.status = Some("This move would change overlapping tap targets.".into());
            return;
        }
        if self.edit_page("Move placement", |slices| {
            let item = slices.get_mut(index)?.get_mut("items")?.as_array_mut()?.iter_mut().find(|v| v["id"] == id)?;
            item["rect"]["x"] = json!(next.0);
            item["rect"]["y"] = json!(next.1);
            Some(())
        }) { self.status = None; }
    }

    pub fn compose_cancel_gesture(&mut self) -> bool {
        if !self.composing() || (self.compose.tool == Tool::Select && !self.compose_dragging()) { return false; }
        if self.compose.question.is_some() { self.compose_press(ComposePress::Cancel); return true; }
        self.compose.tool = Tool::Select;
        self.compose.drag = None;
        self.compose.box_drag = None;
        true
    }

    pub fn compose_cancel(&mut self) -> bool {
        if !self.composing() || (self.compose.tool == Tool::Select && !self.compose_dragging() && self.compose.field.is_none()) {
            return false;
        }
        self.compose_press(ComposePress::Cancel);
        true
    }

    pub fn compose_wheel(&mut self, delta: (f32, f32), zoom: bool, area: Rect, at: (f32, f32)) {
        if self.compose.preview_version.is_some() || self.compose_dragging() {
            return;
        }
        let Some(page) = self.page() else { return };
        let horizontal = page.flow == deck_story::story::PageFlow::Horizontal;
        let old = self.compose.zoom.max(1.0);
        let along = if horizontal { at.0 - area.x } else { at.1 - area.y };
        if zoom {
            let next = (old * (1.0 + delta.1 * 0.003)).clamp(1.0, 4.0);
            self.compose.scroll = ((self.compose.scroll + along) * next / old - along).max(0.0);
            self.compose.zoom = next;
        } else {
            let total: f32 = page.slices.iter().map(|slice| {
                if horizontal { area.h * old / aspect(slice.value) } else { area.w * old * aspect(slice.value) }
            }).sum();
            let viewport = if horizontal { area.w } else { area.h };
            let scroll = if horizontal && delta.0 != 0.0 { delta.0 } else { delta.1 };
            self.compose.scroll = (self.compose.scroll - scroll).clamp(0.0, (total - viewport).max(0.0));
        }
    }

    pub(super) fn draw_composition(
        &self,
        d: &mut DrawList,
        t: &Tokens,
        area: Rect,
        pointer: (f32, f32),
        hits: &mut Vec<(Rect, PagePress)>,
    ) {
        let Some(page) = self.page() else { return };
        let horizontal = page.flow == deck_story::story::PageFlow::Horizontal;
        let mut along = if horizontal { area.x } else { area.y } - self.compose.scroll;
        let zoom = self.compose.zoom.max(1.0);
        for slice in &page.slices {
            let art = if horizontal {
                let height = area.h * zoom;
                Rect { x: along, y: area.y - (height - area.h) * 0.5, w: height / aspect(slice.value), h: height }
            } else {
                let width = area.w * zoom;
                Rect { x: area.x - (width - area.w) * 0.5, y: along, w: width, h: width * aspect(slice.value) }
            };
            along += if horizontal { art.w } else { art.h };
            if !overlaps(art, area) { continue; }
            if let Some(path) = self.slice_picture(slice) {
                d.picture(
                    art.x,
                    art.y,
                    art.w,
                    art.h,
                    super::page::page_picture_key(&path),
                );
            }
            for item in array(slice.value, "items") {
                let Some(id) = item["id"].as_str() else {
                    continue;
                };
                let mut rect = tap_rect(item).map(|r| Rect {
                    x: art.x + r.x * art.w / 100.0, y: art.y + r.y * art.h / 100.0,
                    w: r.w * art.w / 100.0, h: r.h * art.h / 100.0,
                }).unwrap_or_else(|| object_rect(art, item));
                if let Some((held, _, _, start, _)) = &self.compose.drag {
                    if held == id {
                        let current = pos(art, pointer);
                        rect.x += (current.0 - start.0) * art.w / 100.0;
                        rect.y += (current.1 - start.1) * art.h / 100.0;
                    }
                }
                let label = item["item"].as_str().unwrap_or(id);
                if let Some(path) = self.placement_picture(label) {
                    if let Some((w, h, _)) = self.page_pictures.get(path) {
                        let scale = (rect.w / *w as f32).min(rect.h / *h as f32);
                        let (width, height) = (*w as f32 * scale, *h as f32 * scale);
                        d.picture(
                            rect.x + (rect.w - width) * 0.5,
                            rect.y + (rect.h - height) * 0.5,
                            width,
                            height,
                            super::page::page_picture_key(path),
                        );
                    }
                }
                if self.compose.item.as_deref() == Some(id)
                    && self.compose.preview_version.is_none()
                {
                    d.outline(
                        rect.x,
                        rect.y,
                        rect.w,
                        rect.h,
                        (t.size.edge, t.size.edge),
                        t.color.text,
                    );
                }
                if self.placement_picture(label).is_none_or(|path| !self.page_pictures.contains_key(path)) {
                    d.sans(rect.x, rect.y, t.size.font, label, t.color.text);
                }
                if self.compose.tool != Tool::Pick {
                    hits.push((rect, PagePress::Compose(ComposePress::Item(id.into()))));
                }
            }
            for (i, dialog) in array(slice.value, "dialog").iter().enumerate() {
                let Some(id) = dialog["id"].as_str() else {
                    continue;
                };
                let mut rect = object_rect(art, dialog);
                if let Some((held, _, _, start)) = &self.compose.box_drag {
                    if held == id { rect.x += pointer.0 - start.0; rect.y += pointer.1 - start.1; }
                }
                let key = Self::lettering_key(slice.index, i);
                if let Some(field) = self
                    .compose
                    .field
                    .as_ref()
                    .filter(|_| self.compose.dialog.as_deref() == Some(id))
                {
                    let mut top = rect.y;
                    let (shown, col) = field.shown();
                    let cursor = shown.char_indices().nth(col).map_or(shown.len(), |(byte, _)| byte);
                    super::inspector::text_area(
                        d,
                        t,
                        rect,
                        &mut top,
                        &shown,
                        (Some(cursor), field.selection().filter(|_| field.preedit.is_none())),
                        hits,
                        |at| PagePress::Compose(ComposePress::Cursor(at)),
                        PagePress::Compose(ComposePress::Box(id.into())),
                    );
                } else if self.lettering_sets.contains_key(&key) {
                    let mut display = art;
                    if let Some((held, _, _, start)) = &self.compose.box_drag {
                        if held == id { display.x += pointer.0 - start.0; display.y += pointer.1 - start.1; }
                    }
                    deck_kit::editor::text_box::draw(d, display, key);
                }
                if self.compose.tool == Tool::Pick || self.compose.dialog.as_deref() == Some(id) {
                    d.outline(
                        rect.x,
                        rect.y,
                        rect.w,
                        rect.h,
                        (t.size.edge, t.size.edge),
                        t.color.text,
                    );
                }
                if self.compose.preview_version.is_none() {
                    hits.push((rect, PagePress::Compose(ComposePress::Box(id.into()))));
                }
            }
            hits.push((
                art,
                PagePress::Compose(ComposePress::Surface(slice.index, art)),
            ));
        }
    }

    pub(super) fn draw_compose_inspector(
        &self,
        d: &mut DrawList,
        t: &Tokens,
        area: Rect,
        hits: &mut Vec<(Rect, InspectorPress)>,
    ) {
        if self.compose.question.is_some() { self.draw_question(d, t, area, hits); return; }
        let mut y = area.y;
        let headline = match &self.compose.tool {
            Tool::Place(asset) => Some(format!("Place {asset}")),
            Tool::Pick => Some("Pick a text box".into()),
            Tool::New => Some("Place the new text box".into()),
            _ => self.compose.item.clone(),
        };
        if let Some(headline) = headline {
            d.sans(area.x, y, t.size.font, &headline, t.color.text);
            y += t.size.row;
        }
        if let Some(item) = self.compose.item.as_deref().and_then(|id| self.object("items", id)) {
            let rect = &item["rect"];
            let text = format!("{}   x {:.2}%   y {:.2}%", item["item"].as_str().unwrap_or_default(), rect["x"].as_f64().unwrap_or_default(), rect["y"].as_f64().unwrap_or_default());
            d.sans(area.x, y, t.size.font, &text, t.color.text);
            y += t.size.row;
        }
        let mut button = |d: &mut DrawList, text: &str, action| {
            let r = controls::button(d, t, (area.x, y, t.size.row), text, "button_plain", "rest");
            hits.push((r, InspectorPress::Compose(action)));
            y += t.size.row + t.size.pad;
        };
        if let Some(version) = self.compose.preview_version {
            button(d, "Return to editing", ComposePress::Return);
            d.sans(
                area.x,
                y,
                t.size.font,
                &format!("Simulated preview · revision {version}"),
                t.color.muted,
            );
            return;
        }
        match self.compose.tool {
            Tool::Reveal => {
                button(d, "Pick on page", ComposePress::Pick);
                button(d, "New box", ComposePress::New);
                button(d, "Cancel", ComposePress::Cancel);
            }
            Tool::Pick | Tool::New | Tool::Place(_) | Tool::Question => {
                button(d, "Cancel", ComposePress::Cancel);
            }
            Tool::Select => {
                if self.compose.field.is_some() {
                    button(d, "Save lettering", ComposePress::SaveLettering);
                    button(d, "Cancel typing", ComposePress::Cancel);
                }
                button(d, "New box", ComposePress::NewBox);
                button(d, "Library", ComposePress::Library);
                if self.compose.context.is_some() { button(d, "Return to page", ComposePress::Finish); }
                if self.compose.item.is_some() {
                    button(d, "Reveal", ComposePress::Reveal);
                    button(d, "Question", ComposePress::Question);
                }
                for locale in self.script_locales() {
                    button(d, &locale, ComposePress::Locale(locale.clone()));
                }
                if self.study().is_object() { button(d, "Preview", ComposePress::Preview); }
                if let Some(key) = self.chapter_key() {
                    let state = if self.timeline_pending(&DraftTarget::Chapter(key.clone())) {
                        "Save pending".to_owned()
                    } else {
                        self.binding
                            .drafts
                            .get(&key)
                            .and_then(|(_, version)| *version)
                            .map_or_else(
                                || "Waiting for draft".to_owned(),
                                |v| format!("Saved revision {v}"),
                            )
                    };
                    d.sans(
                        area.x,
                        y,
                        t.size.font,
                        &format!("{}, {state}", self.locale().to_uppercase()),
                        t.color.muted,
                    );
                }
            }
        }
    }
}

fn placements(doc: &Value) -> impl Iterator<Item = &Value> {
    array(doc, "scenes").iter()
        .flat_map(|scene| array(scene, "representations"))
        .flat_map(|rep| array(rep, "slices"))
        .flat_map(|slice| array(slice, "items"))
}

fn chapter_placement_id(doc: &Value, asset: &str) -> String {
    let used: std::collections::HashSet<&str> = placements(doc).filter_map(|item| item["id"].as_str()).collect();
    (1..).map(|i| format!("{asset}-{i}")).find(|id| !used.contains(id.as_str())).unwrap()
}

fn tap_rect(item: &Value) -> Option<Rect> {
    if item["rotation"].as_f64().unwrap_or_default() != 0.0 { return None; }
    let rect = &item["rect"];
    let anchor = deck_story::json::Json::parse(&item["anchor"].to_string()).ok()?;
    let bounds = deck_story::validate::anchor::anchored_rect(&deck_story::validate::anchor::PercentBox {
        x: rect["x"].as_f64()?, y: rect["y"].as_f64()?, width: rect["width"].as_f64()?, height: Some(rect["height"].as_f64()?),
    }, &anchor, None);
    Some(Rect { x: bounds.left as f32, y: bounds.top as f32, w: bounds.width as f32, h: bounds.height as f32 })
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

fn aspect(slice: &Value) -> f32 {
    (slice["height"].as_f64().unwrap_or(624.0).max(1.0)
        / slice["width"].as_f64().unwrap_or(390.0).max(1.0)) as f32
}

fn link(slices: &mut [Value], item: &str, id: &str) -> Option<()> {
    deck_story::reveal::link(slices, item, id).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story_editor::{ChapterKey, Pick, RowKind, StoryFilter};

    #[test]
    fn localized_lettering_composition_cancel_and_move_preserve_link() {
        let fixture = json!({"toons":[{"id":"catpope"}],"details":{"catpope":{"entry":{"sourceLanguage":"en","languages":["en","de"]},"seasons":[{"number":1,"chapters":[{"number":2}]}]}},"chapters":{"chapter:catpope:2":{"number":2,"scenes":[{"id":"cathedral","canon":"page","representations":[{"id":"page","kind":"webtoon","slices":[{"image":"top","dialog":[{"id":"words","text":{"en":"One","de":"Eins"},"rect":{"x":20,"y":20,"width":30,"height":10},"scale":1.2,"tail":{"kind":"speech","tip":{"x":25,"y":40}}}],"items":[{"id":"asset-1","item":"asset","action":"events","events":[{"id":"reveal","type":"showTextBox","params":{"dialog":"words"}}]}]},{"image":"bottom"}]}]}]}}});
        let mut story = Story::default();
        story.load_fixture(&fixture.to_string()).unwrap();
        story.open_chapter(ChapterKey { toon: "catpope".into(), number: 2 });
        story.pick(Pick::Scene("cathedral".into()));
        story.pick(Pick::Representation("page".into()));
        story.compose_press(ComposePress::Start);
        story.compose_press(ComposePress::Locale("de".into()));
        story.type_in("words".into());
        let before = story.canvas_doc().unwrap().clone();
        story.edit_text_field(|field| { field.select_all(); field.preedit("\u{65e5}\u{672c}".into(), None); });
        assert_eq!(story.canvas_doc(), Some(&before));
        story.edit_text_field(|field| field.insert("\u{65e5}\u{672c}\u{8a9e}"));
        assert!(story.finish_lettering());
        let mut expected = before;
        let slices = &mut expected["scenes"][0]["representations"][0]["slices"];
        slices[0]["dialog"][0]["text"]["de"] = json!("\u{65e5}\u{672c}\u{8a9e}");
        assert_eq!(story.canvas_doc(), Some(&expected));
        story.type_in("words".into());
        story.edit_text_field(|field| field.insert("!"));
        assert!(story.compose_cancel());
        assert_eq!(story.canvas_doc(), Some(&expected));
        let source = Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 };
        let target = Rect { y: 100.0, ..source };
        story.compose_pointer_press(&PagePress::Compose(ComposePress::Box("words".into())), Some((0, source)), (25.0, 25.0));
        story.compose_release_on((25.0, 125.0), Some((1, target)));
        let slices = &mut expected["scenes"][0]["representations"][0]["slices"];
        let mut moved = slices[0]["dialog"].as_array_mut().unwrap().remove(0);
        moved["rect"]["x"] = json!(20.0);
        moved["rect"]["y"] = json!(20.0);
        moved["tail"]["tip"] = json!({"x":25.0,"y":-60.0});
        slices[1]["dialog"] = json!([moved]);
        assert_eq!(story.canvas_doc(), Some(&expected));
        assert_eq!(story.compose.dialog.as_deref(), Some("words"));
    }

    #[test]
    fn placement_round_trip_uses_chapter_identity_and_preserves_other_data() {
        let fixture = json!({"toons":[{"id":"catpope","title":{"en":"Cat Pope"}}],
            "details":{"catpope":{"seasons":[{"number":1,"chapters":[{"number":2}]}]}},
            "chapters":{"chapter:catpope:2":{"number":2,"scenes":[
                {"id":"other","canon":"other","representations":[{"id":"other","kind":"webtoon","slices":[{"items":[{"id":"asset-1","item":"asset"}]}]}]},
                {"id":"cathedral","canon":"page","representations":[{"id":"page","kind":"webtoon","slices":[
                    {"image":"top","dialog":[{"id":"words","text":{"en":"One","de":"Eins"}}]}, {"image":"bottom"}]}]}
            ]}}});
        let key = ChapterKey { toon: "catpope".into(), number: 2 };
        let mut story = Story::default();
        story.load_fixture(&fixture.to_string()).unwrap();
        story.open_chapter(key.clone());
        story.pick(Pick::Scene("cathedral".into()));
        story.pick(Pick::Representation("page".into()));
        story.compose_press(ComposePress::Start);
        assert!(story.composing());
        let art = Rect { x: -100.0, y: -200.0, w: 400.0, h: 800.0 };
        for at in [(0.0, 0.0), (140.0, 120.0)] {
            story.compose_press(ComposePress::Place("asset".into()));
            story.compose_pointer_press(&PagePress::Compose(ComposePress::Surface(0, art)), Some((0, art)), at);
        }
        let first = story.object("items", "asset-2").unwrap().clone();
        assert_eq!(first, json!({"id":"asset-2","item":"asset","rect":{"x":25.0,"y":25.0,"width":18,"height":10}}));
        let second = story.object("items", "asset-3").unwrap().clone();
        assert_eq!(second["item"], "asset");
        let before = story.canvas_doc().unwrap().clone();
        story.compose_pointer_press(&PagePress::Compose(ComposePress::Item("asset-3".into())), Some((0, art)), (140.0, 120.0));
        story.compose_release((160.0, 136.0));
        let mut expected = before;
        expected["scenes"][1]["representations"][0]["slices"][0]["items"][1]["rect"]["x"] = json!(65.0);
        expected["scenes"][1]["representations"][0]["slices"][0]["items"][1]["rect"]["y"] = json!(42.0);
        assert_eq!(story.canvas_doc(), Some(&expected));
        story.compose_pointer_press(&PagePress::Compose(ComposePress::Item("asset-3".into())), Some((0, art)), (160.0, 136.0));
        story.compose_release((0.0, 0.0));
        assert!(story.status.as_deref().unwrap().contains("tap targets"));
        assert_eq!(story.canvas_doc(), Some(&expected));
        story.compose_pointer_press(&PagePress::Compose(ComposePress::Item("asset-3".into())), Some((0, art)), (160.0, 136.0));
        story.compose_release((320.0, 136.0));
        assert!(story.status.as_deref().unwrap().contains("ownership"));
        assert_eq!(story.canvas_doc(), Some(&expected));
        story.page_press(PagePress::Move { index: 0, to: 1 });
        assert_eq!(story.canvas_doc(), Some(&expected));
        story.finish_fixture_timeline_saves();
        let saved = story.binding.fixture.clone().unwrap();
        let mut reopened = Story::default();
        reopened.load_fixture(&saved.to_string()).unwrap();
        reopened.open_chapter(key);
        assert_eq!(reopened.canvas_doc(), Some(&expected));
        reopened.pick(Pick::Scene("cathedral".into()));
        reopened.pick(Pick::Representation("page".into()));
        reopened.compose_press(ComposePress::Start);
        reopened.compose_press(ComposePress::Place("asset".into()));
        reopened.compose_pointer_press(&PagePress::Compose(ComposePress::Surface(1, art)), Some((1, art)), (0.0, 0.0));
        let proposed = reopened.canvas_doc().unwrap().clone();
        let save = reopened.take_timeline_saves().pop().unwrap();
        reopened.finish_timeline_save(save, Err(crate::story_editor::TimelineSaveError::Conflict { latest: Some(2) }));
        assert_eq!(reopened.canvas_doc(), Some(&proposed));
        assert!(reopened.take_timeline_saves().is_empty());
    }

    #[test]
    fn first_link_and_retarget_only_change_the_chosen_copy() {
        let first = json!({"id":"asset-1","item":"asset"});
        let second = json!({"id":"asset-2","item":"asset"});
        let mut slices = vec![json!({"image":"top","dialog":[{"id":"same-words-a"},{"id":"same-words-b"}]}), json!({"items":[first,second]})];
        link(&mut slices, "asset-2", "same-words-b").unwrap();
        link(&mut slices, "asset-2", "same-words-a").unwrap();
        assert_eq!(slices[0], json!({"image":"top","dialog":[{"id":"same-words-a"},{"id":"same-words-b"}]}));
        assert_eq!(slices[1]["items"][0], first);
        assert_eq!(
            slices[1]["items"][1]["events"],
            json!([{"id":"asset-2-reveal","type":"showTextBox","params":{"dialog":"same-words-a"}}])
        );
    }

    #[test]
    fn pick_reveal_save_reopen_repeat_and_conflict() {
        let fixture = json!({"toons":[{"id":"catpope"}],"details":{"catpope":{"entry":{"sourceLanguage":"en","languages":["en","de"]},"seasons":[{"number":1,"chapters":[{"number":2}]}]}},"chapters":{"chapter:catpope:2":{"number":2,"scenes":[{"id":"cathedral","canon":"page","representations":[{"id":"page","kind":"webtoon","slices":[{"image":"top","items":[{"id":"first","item":"asset"},{"id":"second","item":"asset","action":"events","events":[{"id":"before","type":"label","params":{"name":"before"}}]}]},{"image":"bottom","dialog":[{"id":"words","text":{"en":"One","de":"Eins"}}]}]}]}]}}});
        let key = ChapterKey { toon: "catpope".into(), number: 2 };
        let open = |fixture: &str| {
            let mut story = Story::default();
            story.load_fixture(fixture).unwrap();
            story.open_chapter(key.clone());
            story.pick(Pick::Scene("cathedral".into()));
            story.pick(Pick::Representation("page".into()));
            story.compose_press(ComposePress::Start);
            story.compose_press(ComposePress::Item("second".into()));
            story
        };
        let mut story = open(&fixture.to_string());
        let before = story.canvas_doc().unwrap().clone();
        story.compose_press(ComposePress::Reveal);
        story.compose_press(ComposePress::Pick);
        story.compose_press(ComposePress::Box("missing".into()));
        assert_eq!(story.canvas_doc(), Some(&before));
        assert!(story.take_timeline_saves().is_empty());
        story.compose_press(ComposePress::Box("words".into()));
        let mut linked = before;
        linked["scenes"][0]["representations"][0]["slices"][0]["items"][1]["events"].as_array_mut().unwrap().push(json!({"id":"second-reveal","type":"showTextBox","params":{"dialog":"words"}}));
        assert_eq!(story.canvas_doc(), Some(&linked));
        story.finish_fixture_timeline_saves();
        let mut reopened = open(&story.saved_fixture().unwrap());
        assert_eq!(reopened.canvas_doc(), Some(&linked));
        reopened.compose_press(ComposePress::Reveal);
        reopened.compose_press(ComposePress::Pick);
        reopened.compose_press(ComposePress::Box("words".into()));
        assert_eq!(reopened.canvas_doc(), Some(&linked));
        assert!(reopened.take_timeline_saves().is_empty());
        reopened.compose_press(ComposePress::Locale("de".into()));
        reopened.compose_press(ComposePress::Box("words".into()));
        reopened.edit_text_field(|field| { field.select_all(); field.insert("Zwei"); });
        assert!(reopened.finish_lettering());
        let mut revised = linked.clone();
        revised["scenes"][0]["representations"][0]["slices"][1]["dialog"][0]["text"]["de"] = json!("Zwei");
        assert_eq!(reopened.canvas_doc(), Some(&revised));
        let save = reopened.take_timeline_saves().pop().unwrap();
        reopened.finish_timeline_save(save, Err(crate::story_editor::TimelineSaveError::Conflict { latest: Some(2) }));
        reopened.compose_press(ComposePress::Item("second".into()));
        reopened.compose_press(ComposePress::Reveal);
        reopened.compose_press(ComposePress::Pick);
        reopened.compose_press(ComposePress::Box("words".into()));
        assert_eq!(reopened.canvas_doc(), Some(&revised));
        assert!(reopened.take_timeline_saves().is_empty());
    }

    #[test]
    fn events_filter_keeps_independent_owners_and_restores_context() {
        let scene = |id: &str, events: Value, items: Value| {
            json!({"id":id, "canon":id,
            "representations":[{"id":id,"kind":"webtoon","events":events,"slices":[{"items":items}]}]})
        };
        for (events, items, label) in [
            (
                json!([{"id":"start","type":"label"}]),
                json!([]),
                "Group events",
            ),
            (
                json!([]),
                json!([{"id":"placement-2","events":[{"type":"showTextBox"}]}]),
                "placement-2 tap",
            ),
        ] {
            let fixture = json!({"toons":[{"id":"catpope","title":{"en":"Cat Pope"}}],
                "details":{"catpope":{"seasons":[{"number":1,"chapters":[{"number":2}]}]}},
                "chapters":{"chapter:catpope:2":{"number":2,"scenes":[scene("cathedral",events,items)]}}});
            let mut story = Story::default();
            story.load_fixture(&fixture.to_string()).unwrap();
            story.open_chapter(ChapterKey {
                toon: "catpope".into(),
                number: 2,
            });
            story.pick(Pick::Scene("cathedral".into()));
            let before = story.rows();
            let shown =
                |rows: &[(deck_kit::editor::controls::TreeRow, Option<Pick>, RowKind)]| {
                    rows.iter()
                        .map(|(row, _, _)| row.label.clone())
                        .collect::<Vec<_>>()
                };
            story.pick(Pick::FilterPick(Some(StoryFilter::Events)));
            let rows = story.rows();
            let filter = story.filter_now(&rows);
            assert_eq!(filter, Some(StoryFilter::Events));
            let matching: Vec<_> = rows
                .iter()
                .filter(|(_, _, kind)| story.filter_matches(kind, filter))
                .map(|(r, _, _)| r.label.as_str())
                .collect();
            assert_eq!(matching, [label]);
            story.pick(Pick::FilterPick(None));
            assert_eq!(shown(&story.rows()), shown(&before));
        }
    }
}
