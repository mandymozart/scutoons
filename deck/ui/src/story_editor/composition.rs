use super::{DraftTarget, InspectorAnswer, InspectorPress, PagePress, Story};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::text::Field;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum ComposePress {
    Library,
    Place(String),
    Item(String),
    Box(String),
    Cursor(usize),
    Reveal,
    Pick,
    New,
    Cancel,
    Locale(String),
    Preview,
    Return,
    Surface(usize, Rect),
}

#[derive(Debug, Default, PartialEq)]
enum Tool {
    #[default]
    Select,
    Place(String),
    Reveal,
    Pick,
    New,
}

#[derive(Default)]
pub(super) struct Composition {
    pub(super) locale: Option<String>,
    pub(super) field: Option<Field>,
    item: Option<String>,
    dialog: Option<String>,
    tool: Tool,
    zoom: f32,
    scroll: f32,
    drag: Option<(String, Rect, (f32, f32), (f32, f32))>,
    preview_version: Option<u64>,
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
        self.binding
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
            json!({"revision": version, "chapter": doc, "scene": self.study()["scene"],
            "representation": self.study()["representation"], "locale": self.locale(), "item": self.compose.item,
            "zoom": self.compose.zoom, "scroll": self.compose.scroll}),
        )
    }

    pub fn placing_asset(&self) -> Option<&str> {
        match &self.compose.tool {
            Tool::Place(id) => Some(id),
            _ => None,
        }
    }

    fn study(&self) -> &Value {
        &self.binding.fixture.as_ref().unwrap()["composition"]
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
        let mut field = Field::with(text[&locale].as_str().or(text.as_str()).unwrap_or_default());
        field.end(false);
        self.compose.dialog = Some(id);
        self.compose.field = Some(field);
    }

    pub(super) fn edit_compose_field(&mut self, edit: impl FnOnce(&mut Field)) -> InspectorAnswer {
        let Some(field) = self.compose.field.as_mut() else {
            return InspectorAnswer::Ignored;
        };
        let before = field.text.clone();
        edit(field);
        if before == field.text {
            return InspectorAnswer::Ignored;
        }
        let text = field.text.clone();
        let Some(id) = self.compose.dialog.clone() else {
            return InspectorAnswer::Ignored;
        };
        let locale = self.locale();
        let source = self
            .script_locales()
            .first()
            .cloned()
            .unwrap_or_else(|| locale.clone());
        if self.edit_page("Edit lettering", |slices| {
            let value = &mut find(slices, "dialog", &id)?["text"];
            if !value.is_object() {
                let original = value.take();
                *value = json!({source:original});
            }
            value[locale] = text.into();
            Some(())
        }) {
            InspectorAnswer::Edited
        } else {
            self.compose.field = None;
            InspectorAnswer::Ignored
        }
    }

    pub(crate) fn compose_press(&mut self, press: ComposePress) {
        if !self.composing() {
            return;
        }
        if self.compose.preview_version.is_some() && !matches!(press, ComposePress::Return) {
            return;
        }
        match press {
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
                if self.edit_page("Link placement to lettering", |slices| {
                    find(slices, "dialog", &id)?;
                    link(slices, &item, &id)
                }) {
                    self.compose.tool = Tool::Select;
                }
            }
            ComposePress::Box(id) if self.compose.tool == Tool::Select => self.type_in(id),
            ComposePress::Cursor(byte) => {
                if let Some(field) = self
                    .compose
                    .field
                    .as_mut()
                    .filter(|f| f.text.is_char_boundary(byte))
                {
                    field.go(byte, false);
                }
            }
            ComposePress::Reveal => self.compose.tool = Tool::Reveal,
            ComposePress::Pick => self.compose.tool = Tool::Pick,
            ComposePress::New => self.compose.tool = Tool::New,
            ComposePress::Cancel => {
                self.compose.tool = Tool::Select;
                self.compose.drag = None;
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
        if let Some((index, rect)) = art {
            let (x, y) = pos(rect, at);
            match &self.compose.tool {
                Tool::Place(asset) => {
                    let asset = asset.clone();
                    let mut placed = None;
                    if self.edit_page("Place Library item", |slices| {
                        let id = next_id(slices, "items", &asset);
                        append(slices.get_mut(index)?, "items", json!({"id":id,"item":asset,"rect":{"x":x,"y":y,"width":18,"height":10}}))?;
                        placed = Some(id);
                        Some(())
                    }) { self.compose.item = placed; self.compose.tool = Tool::Select; }
                    return true;
                }
                Tool::New => {
                    let Some(item) = self.compose.item.clone() else {
                        return false;
                    };
                    let locale = self.locale();
                    let mut created = None;
                    if self.edit_page("Create linked lettering", |slices| {
                        let id = next_id(slices, "dialog", "line");
                        append(slices.get_mut(index)?, "dialog", json!({"id":id,"text":{locale:""},"frame":true,"rect":{"x":x,"y":y,"width":38,"height":12}}))?;
                        link(slices, &item, &id)?;
                        created = Some(id);
                        Some(())
                    }) { self.compose.tool = Tool::Select; self.type_in(created.unwrap()); }
                    return true;
                }
                Tool::Select if self.compose.preview_version.is_none() => {
                    if let ComposePress::Item(id) = action {
                        if let Some(item) = self.object("items", id) {
                            let origin = (
                                item["rect"]["x"].as_f64().unwrap_or_default() as f32,
                                item["rect"]["y"].as_f64().unwrap_or_default() as f32,
                            );
                            self.compose.drag = Some((id.clone(), rect, (x, y), origin));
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
        self.compose.drag.is_some()
    }

    pub fn compose_release(&mut self, at: (f32, f32)) {
        let Some((id, rect, start, origin)) = self.compose.drag.take() else {
            return;
        };
        let to = pos(rect, at);
        if (to.0 - start.0).abs() + (to.1 - start.1).abs() < 0.1 {
            return;
        }
        self.edit_page("Move placement", |slices| {
            let r = &mut find(slices, "items", &id)?["rect"];
            r["x"] = json!(origin.0 + to.0 - start.0);
            r["y"] = json!(origin.1 + to.1 - start.1);
            Some(())
        });
    }

    pub fn compose_cancel(&mut self) -> bool {
        if !self.composing() || (self.compose.tool == Tool::Select && !self.compose_dragging()) {
            return false;
        }
        self.compose_press(ComposePress::Cancel);
        true
    }

    pub fn compose_wheel(&mut self, delta: f32, zoom: bool, area: Rect, y: f32) {
        if self.compose.preview_version.is_some() {
            return;
        }
        let old = self.compose.zoom.max(1.0);
        if zoom {
            let next = (old * (1.0 + delta * 0.003)).clamp(1.0, 4.0);
            self.compose.scroll =
                ((self.compose.scroll + y - area.y) * next / old - y + area.y).max(0.0);
            self.compose.zoom = next;
        } else {
            let total: f32 = self
                .page()
                .into_iter()
                .flat_map(|p| p.slices)
                .map(|s| area.w * old * aspect(s.value))
                .sum();
            self.compose.scroll =
                (self.compose.scroll - delta).clamp(0.0, (total - area.h).max(0.0));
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
        let mut y = area.y - self.compose.scroll;
        let width = area.w * self.compose.zoom.max(1.0);
        for slice in &page.slices {
            let art = Rect {
                x: area.x - (width - area.w) * 0.5,
                y,
                w: width,
                h: width * aspect(slice.value),
            };
            y += art.h;
            if art.y + art.h < area.y || art.y > area.y + area.h {
                continue;
            }
            if let Some(path) = slice.image {
                d.picture(
                    art.x,
                    art.y,
                    art.w,
                    art.h,
                    super::page::page_picture_key(path),
                );
            }
            for item in array(slice.value, "items") {
                let Some(id) = item["id"].as_str() else {
                    continue;
                };
                let mut rect = object_rect(art, item);
                if let Some((held, _, start, _)) = &self.compose.drag {
                    if held == id {
                        let current = pos(art, pointer);
                        rect.x += (current.0 - start.0) * art.w / 100.0;
                        rect.y += (current.1 - start.1) * art.h / 100.0;
                    }
                }
                let label = item["item"].as_str().unwrap_or(id);
                if let Some(path) = self.study()["library"][label].as_str() {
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
                if self.compose.tool != Tool::Pick {
                    hits.push((rect, PagePress::Compose(ComposePress::Item(id.into()))));
                }
            }
            for (i, dialog) in array(slice.value, "dialog").iter().enumerate() {
                let Some(id) = dialog["id"].as_str() else {
                    continue;
                };
                let rect = object_rect(art, dialog);
                let key = Self::lettering_key(slice.index, i);
                if let Some(field) = self
                    .compose
                    .field
                    .as_ref()
                    .filter(|_| self.compose.dialog.as_deref() == Some(id))
                {
                    let mut top = rect.y;
                    super::inspector::text_area(
                        d,
                        t,
                        rect,
                        &mut top,
                        &field.text,
                        (Some(field.cursor), field.selection()),
                        hits,
                        |at| PagePress::Compose(ComposePress::Cursor(at)),
                        PagePress::Compose(ComposePress::Box(id.into())),
                    );
                } else if self.lettering_sets.contains_key(&key) {
                    deck_kit::editor::text_box::draw(d, art, key);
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
            Tool::Pick | Tool::New | Tool::Place(_) => {
                button(d, "Cancel", ComposePress::Cancel);
            }
            Tool::Select => {
                button(d, "Library", ComposePress::Library);
                if self.compose.item.is_some() {
                    button(d, "Reveal", ComposePress::Reveal);
                }
                for locale in self.script_locales() {
                    button(d, &locale, ComposePress::Locale(locale.clone()));
                }
                button(d, "Preview", ComposePress::Preview);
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

fn aspect(slice: &Value) -> f32 {
    (slice["height"].as_f64().unwrap_or(624.0).max(1.0)
        / slice["width"].as_f64().unwrap_or(390.0).max(1.0)) as f32
}

fn link(slices: &mut [Value], item: &str, id: &str) -> Option<()> {
    let value = find(slices, "items", item)?;
    let event = json!({"type":"showTextBox","id":format!("{item}-reveal"),"params":{"dialog":id}});
    if let Some(existing) = value
        .get_mut("events")
        .and_then(Value::as_array_mut)
        .and_then(|e| e.iter_mut().find(|v| v["type"] == "showTextBox"))
    {
        existing["params"]["dialog"] = id.into();
    } else {
        append(value, "events", event)?;
    }
    value["action"] = "events".into();
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story_editor::{ChapterKey, Pick, RowKind, StoryFilter};

    #[test]
    fn first_link_and_retarget_only_change_the_chosen_copy() {
        let first = json!({"id":"asset-1","item":"asset"});
        let second = json!({"id":"asset-2","item":"asset"});
        let mut slices = vec![json!({"image":"top"}), json!({"items":[first,second]})];
        link(&mut slices, "asset-2", "same-words-b").unwrap();
        link(&mut slices, "asset-2", "same-words-a").unwrap();
        assert_eq!(slices[0], json!({"image":"top"}));
        assert_eq!(slices[1]["items"][0], first);
        assert_eq!(
            slices[1]["items"][1]["events"],
            json!([{"id":"asset-2-reveal","type":"showTextBox","params":{"dialog":"same-words-a"}}])
        );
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
