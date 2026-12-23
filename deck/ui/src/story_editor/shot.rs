//! The Inspector on a picked shot (#1184, U16): the story's own words of the shot – under its camera and length,
//! its action in the chapter's languages and its view (real, belief, narration, memory). A canvas reads both; no
//! prompt, light, review, note or any other storyboard field is shown or written here (MASTERS.md §6, the owner's
//! words 1, 2, 23, 24). Edits go through deck-story's one writer (`deck_story::shot`) and the one chapter-draft save,
//! as the slices' do (#1111). Native editor only: on wasm the Inspector stays as it was.
use super::inspector::{line, num, row, text_area, InspectorAnswer, InspectorPress};
use super::way_in::{WayIn, WayInChange};
use super::{DraftTarget, Pick, ShotKey, Story};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::text::Field;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use deck_story::shot::{Action, VIEWS};
use deck_story::story::{Shot, StoryScene};

/// The picked shot's action being typed: in which language, and the field.
pub(super) struct ActionEdit {
    key: ShotKey,
    locale: String,
    field: Field,
}

/// The shot Inspector's read model, also what the tests see.
#[derive(Clone, Debug, PartialEq)]
pub struct ShotView {
    pub key: ShotKey,
    /// the camera shot it is seen through, as stored
    pub camera: Option<String>,
    /// seconds, as the timeline plays it
    pub length: Option<f64>,
    /// the languages its action is offered in: the chapter's, then any other it holds a text in; empty when the
    /// action is one plain text (the same in every language – written back as one text)
    pub locales: Vec<String>,
    /// the language shown and edited
    pub locale: String,
    /// the action's text in `locale`
    pub action: String,
    /// the view, when it is one of `VIEWS`
    pub view: Option<&'static str>,
    /// how the play comes onto it from the shot before (#1192): read from the shown scene by the core
    pub way_in: Option<WayIn>,
    /// the picture slot's value as stored (`asset`: a file's `image:` / `video:` address or a canvas's `generator:`)
    pub picture: Option<String>,
    pub cursor: Option<usize>,
    pub selection: Option<(usize, usize)>,
}

impl Story {
    /// The Inspector's content for the picked shot: a shot picked in the tree, on the timeline's Shots lane or
    /// stepped to – not while a slice is focused (the slice has its own section). Native only.
    pub fn shot_inspector(&self) -> Option<ShotView> {
        if cfg!(target_arch = "wasm32") || matches!(self.focused, Some(Pick::Slice(_))) {
            return None;
        }
        let key = self.shot_key()?.clone();
        let scene = self.scene_by_id(&key.scene)?;
        let shot = scene.shots.iter().find(|shot| shot.id == key.shot)?;
        let chain = self.script_locales();
        let locales: Vec<String> = match shot.action() {
            Action::Plain(_) => Vec::new(),
            _ => {
                let mut locales = chain.clone();
                for held in shot.action_locales() {
                    if !locales.iter().any(|locale| locale == held) {
                        locales.push(held.to_string());
                    }
                }
                locales
            }
        };
        let locale = self
            .action_locale
            .clone()
            .filter(|locale| locales.contains(locale))
            .or_else(|| locales.first().cloned())
            .or_else(|| chain.first().cloned())
            .unwrap_or_else(|| deck_story::script::DEFAULT_SOURCE_LANGUAGE.into());
        let edit = self.action_edit.as_ref().filter(|edit| edit.key == key && edit.locale == locale);
        Some(ShotView {
            camera: shot.camera.clone(),
            length: self.shot_seconds(scene, shot),
            action: shot.action_in(&locale).unwrap_or_default().to_string(),
            view: shot.view(),
            way_in: self.way_in_view(),
            picture: shot.rest.get("asset").and_then(serde_json::Value::as_str).map(str::to_string),
            cursor: edit.map(|edit| edit.field.cursor),
            selection: edit.and_then(|edit| edit.field.selection()),
            locales,
            locale,
            key,
        })
    }

    /// the shot's length as the timeline plays it
    #[cfg(not(target_arch = "wasm32"))]
    fn shot_seconds(&self, scene: &StoryScene, shot: &Shot) -> Option<f64> {
        super::timeline::shot_seconds(self, scene, &shot.id)
    }

    #[cfg(target_arch = "wasm32")]
    fn shot_seconds(&self, _: &StoryScene, _: &Shot) -> Option<f64> {
        None
    }

    /// An Inspector press on the picked shot: the language shown, the action's field focused, the view set.
    pub(super) fn shot_press(&mut self, press: InspectorPress) -> InspectorAnswer {
        let Some(view) = self.shot_inspector() else { return InspectorAnswer::Ignored };
        match press {
            InspectorPress::ActionLocale(locale) => {
                if view.locales.contains(&locale) && locale != view.locale {
                    self.action_edit = None;
                    self.action_locale = Some(locale);
                    return InspectorAnswer::Edited;
                }
                InspectorAnswer::Ignored
            }
            InspectorPress::EditAction | InspectorPress::ActionCursor(_) => {
                if !self.action_edit.as_ref().is_some_and(|edit| edit.key == view.key && edit.locale == view.locale) {
                    self.script_edit = None;
                    self.action_edit = Some(ActionEdit { key: view.key.clone(), locale: view.locale.clone(), field: Field::with(&view.action) });
                }
                if let (InspectorPress::ActionCursor(cursor), Some(edit)) = (press, &mut self.action_edit) {
                    if edit.field.text.is_char_boundary(cursor) {
                        edit.field.go(cursor, false);
                    }
                }
                InspectorAnswer::Ignored
            }
            InspectorPress::PictureLibrary => {
                self.status = Some(format!("Choose a picture or a canvas for shot {}", view.key.shot));
                self.picture_request = Some(view.key);
                InspectorAnswer::Ignored
            }
            InspectorPress::PictureCanvas => {
                if self.open_shot_canvas(&view.key) { InspectorAnswer::Canvas } else { InspectorAnswer::Ignored }
            }
            InspectorPress::WayIn(at) => self.way_in_answer(WayInChange::Kind(at)),
            InspectorPress::WayInLength(longer) => self.way_in_answer(WayInChange::Length(longer)),
            InspectorPress::View(pressed) => {
                // the picked view pressed again: the shot has none
                let next = pressed.filter(|pressed| view.view != Some(*pressed));
                let ShotKey { scene, shot } = view.key;
                self.shot_edit("Set the shot's view", move |doc| deck_story::shot::set_view(doc, &scene, &shot, next))
            }
            _ => InspectorAnswer::Ignored,
        }
    }

    fn way_in_answer(&mut self, change: WayInChange) -> InspectorAnswer {
        if self.ask_way_in(change) { InspectorAnswer::Edited } else { InspectorAnswer::Ignored }
    }

    /// One edit of the picked shot through the one chapter-draft save; a refusal lands in the status.
    fn shot_edit(&mut self, message: &'static str, edit: impl FnOnce(&mut serde_json::Value) -> Option<()>) -> InspectorAnswer {
        let Some(key) = self.chapter_key() else { return InspectorAnswer::Ignored };
        let said = self.status.clone();
        if self.edit_timeline(DraftTarget::Chapter(key), message, edit) {
            return InspectorAnswer::Edited;
        }
        // the story's check says why when it refused the document; else the draft could not take it
        if self.status == said {
            self.status = Some("the chapter draft cannot take it now".into());
        }
        InspectorAnswer::Ignored
    }

    /// The Inspector text being typed – a script's or the picked shot's action – for the host's keys.
    pub fn text_field(&self) -> Option<&Field> {
        self.compose.field.as_ref().or(self.script_field()).or(self.action_edit.as_ref().map(|edit| &edit.field)).or(self.own_field()).or(self.expr_field())
    }

    pub fn blur_text_field(&mut self) {
        self.compose.field = None;
        self.blur_script_text();
        self.action_edit = None;
        self.own_edit = None;
        self.expr_edit = None;
    }

    /// The host's key on the Inspector text being typed; only a changed text makes a chapter-draft save.
    pub fn edit_text_field(&mut self, edit: impl FnOnce(&mut Field)) -> InspectorAnswer {
        if self.compose.field.is_some() { return self.edit_compose_field(edit); }
        if self.script_field().is_some() {
            return self.edit_script_field(edit);
        }
        if self.expr_edit.is_some() {
            return self.edit_expr_field(edit);
        }
        let Some(mut typing) = self.action_edit.take() else { return self.edit_own_field(edit) };
        let before = typing.field.text.clone();
        let stored = self
            .shot_inspector()
            .filter(|view| view.key == typing.key && view.locale == typing.locale)
            .map(|view| view.action);
        if stored.as_ref() != Some(&before) {
            self.status = Some("The shot's action changed; select it again".into());
            return InspectorAnswer::Ignored;
        }
        edit(&mut typing.field);
        if typing.field.text == before {
            self.action_edit = Some(typing);
            return InspectorAnswer::Ignored;
        }
        let (scene, shot, locale, text) = (typing.key.scene.clone(), typing.key.shot.clone(), typing.locale.clone(), typing.field.text.clone());
        let answer = self.shot_edit("Edit the shot's action", move |doc| deck_story::shot::set_action(doc, &scene, &shot, &locale, &text));
        if answer == InspectorAnswer::Edited {
            self.action_edit = Some(typing);
        }
        answer
    }

    /// how many tree rows the shot Inspector wants
    pub(super) fn shot_rows(&self, view: &ShotView) -> usize {
        // the head, camera, length, the action's head, its lines, the view's label and pills, the picture's head,
        // its row and pills, a spare row
        10 + view.action.split('\n').count().max(1) + view.way_in.as_ref().map_or(0, |way| 4 + usize::from(way.length.is_some()))
    }
}

impl ShotView {
    /// The shot's Inspector as U16 draws it; `hits` takes the pressable controls.
    pub(super) fn draw(&self, d: &mut DrawList, t: &Tokens, area: Rect, hits: &mut Vec<(Rect, InspectorPress)>) {
        let mut y = area.y;
        y += controls::section(d, t, area.x, y, area.w, &format!("SHOT {}", self.key.shot), true);
        row(d, t, area, &mut y, "Camera", self.camera.as_deref().unwrap_or("none"));
        row(d, t, area, &mut y, "Length", &self.length.map_or("–".into(), |seconds| format!("{} s", num(seconds))));
        // the action's head carries the chapter's languages as pills
        let head = y;
        y += controls::section(d, t, area.x, y, area.w, "ACTION", false);
        if !self.locales.is_empty() {
            let names: Vec<&str> = self.locales.iter().map(String::as_str).collect();
            let on = self.locales.iter().position(|locale| *locale == self.locale).unwrap_or(usize::MAX);
            for (r, locale) in controls::pills(d, t, area.x + t.size.rem(6.0), head + 2.0, t.size.row - 4.0, &names, on).into_iter().zip(&self.locales) {
                hits.push((r, InspectorPress::ActionLocale(locale.clone())));
            }
        }
        text_area(d, t, area, &mut y, &self.action, (self.cursor, self.selection), hits, InspectorPress::ActionCursor, InspectorPress::EditAction);
        // the view's label, its four pills on the row under it (they do not fit beside it in the panel's width)
        line(d, t, Rect { y, ..area }, "View", t.color.muted);
        y += t.size.row;
        let on = self.view.and_then(|view| VIEWS.iter().position(|known| *known == view)).unwrap_or(usize::MAX);
        for (r, view) in controls::pills(d, t, area.x, y + 2.0, t.size.row - 4.0, &VIEWS, on).into_iter().zip(VIEWS) {
            hits.push((r, InspectorPress::View(Some(view))));
        }
        y += t.size.row;
        if let Some(way) = &self.way_in {
            y = way.draw(d, t, Rect { y, ..area }, hits);
        }
        // the shot's picture, a slot like every other (#1114, #1153): a file dropped on its row is uploaded into it,
        // the Library picks a file or a canvas, the Canvas float holds its canvas
        y += controls::section(d, t, area.x, y, area.w, "PICTURE", false);
        let top = y;
        row(d, t, area, &mut y, "Picture", self.picture.as_deref().unwrap_or("none"));
        hits.push((Rect { y: top, h: y - top, ..area }, InspectorPress::PictureRow));
        for (r, press) in controls::pills(d, t, area.x, y + 2.0, t.size.row - 4.0, &["Library", "Canvas"], usize::MAX)
            .into_iter()
            .zip([InspectorPress::PictureLibrary, InspectorPress::PictureCanvas])
        {
            hits.push((r, press));
        }
    }
}
