use super::*;
use deck_story::vn::choice::{self, Answer};

pub(super) struct QuestionForm {
    answers: [Answer; 2],
    destinations: Vec<String>,
    editing: Option<usize>,
    picking: Option<usize>,
    first: usize,
}

impl Story {
    pub(super) fn open_question(&mut self) {
        let Some(placement) = self.compose.item.as_deref() else {
            return;
        };
        if self.canvas_doc().is_none_or(|doc| {
            placements(doc)
                .filter(|item| item["id"] == placement)
                .count()
                != 1
        }) {
            self.status = Some("This placement's identity is ambiguous.".into());
            return;
        }
        let Some((_, rep)) = self.selection() else {
            return;
        };
        let Some(group) = rep.group().map(|group| Value::Object(group.clone())) else {
            return;
        };
        let Some(answers) = choice::answers(&group, placement, &self.locale()) else {
            self.status =
                Some("This placement has an existing action that cannot be changed here.".into());
            return;
        };
        let destinations = choice::destinations(&group, placement);
        if destinations.len() < 2 {
            self.status = Some("Two existing script destinations are required.".into());
            return;
        }
        self.compose.dialog = None;
        self.compose.question = Some(QuestionForm {
            answers,
            destinations,
            editing: None,
            picking: None,
            first: 0,
        });
        self.compose.tool = Tool::Question;
        self.status = None;
    }

    pub(super) fn finish_question_field(&mut self, field: Field) -> bool {
        let Some(form) = self.compose.question.as_mut() else {
            return false;
        };
        let Some(index) = form.editing.take() else {
            return false;
        };
        form.answers[index].label = field.text;
        true
    }

    pub(super) fn question_press(&mut self, press: ComposePress) {
        let Some(form) = self.compose.question.as_mut() else {
            return;
        };
        match press {
            ComposePress::QuestionText(index) if index < 2 => {
                let mut field = Field::with(&form.answers[index].label);
                field.end(false);
                form.editing = Some(index);
                self.compose.field = Some(field);
            }
            ComposePress::QuestionDestination(index) if index < 2 => {
                form.picking = Some(index);
                form.first = 0;
            }
            ComposePress::QuestionPage(first) => form.first = first,
            ComposePress::QuestionPick(destination) => {
                if let Some(index) = form.picking.take() {
                    form.answers[index].destination = destination;
                }
            }
            ComposePress::QuestionBack => form.picking = None,
            ComposePress::QuestionSave => self.save_question(),
            _ => {}
        }
    }

    fn save_question(&mut self) {
        let Some(placement) = self.compose.item.clone() else {
            return;
        };
        let Some(form) = self.compose.question.as_ref() else {
            return;
        };
        let answers = form.answers.clone();
        let Some((scene, rep)) = self.selection() else {
            return;
        };
        let (scene, rep) = (scene.id.clone(), rep.id().to_owned());
        let locale = self.locale();
        let source = self
            .script_locales()
            .first()
            .cloned()
            .unwrap_or_else(|| locale.clone());
        let mut valid = false;
        let mut changed = false;
        let mut attempted = false;
        let saved = self.edit_chapter("Author question", |doc| {
            attempted = true;
            if placements(doc)
                .filter(|item| item["id"] == placement)
                .count()
                != 1
            {
                return None;
            }
            let scene = doc["scenes"]
                .as_array_mut()?
                .iter_mut()
                .find(|row| row["id"] == scene)?;
            let group = scene["representations"]
                .as_array_mut()?
                .iter_mut()
                .find(|row| row["id"] == rep)?;
            let original = group.clone();
            choice::save(group, &placement, &source, &locale, &answers)?;
            valid = true;
            changed = *group != original;
            Some(())
        });
        if saved || (valid && !changed) {
            self.compose.question = None;
            self.compose.tool = Tool::Select;
            self.status = None;
        } else if !attempted {
            self.status = Some("The chapter draft cannot take the question now.".into());
        } else if !valid {
            self.status =
                Some("Enter both labels and select two different existing destinations.".into());
        }
    }

    pub(super) fn draw_question(
        &self,
        d: &mut DrawList,
        t: &Tokens,
        area: Rect,
        hits: &mut Vec<(Rect, InspectorPress)>,
    ) {
        let Some(form) = self.compose.question.as_ref() else {
            return;
        };
        let mut y = area.y;
        let button = |d: &mut DrawList,
                      hits: &mut Vec<(Rect, InspectorPress)>,
                      y: &mut f32,
                      text: &str,
                      action| {
            let rect =
                controls::button(d, t, (area.x, *y, t.size.row), text, "button_plain", "rest");
            hits.push((rect, InspectorPress::Compose(action)));
            *y += t.size.row + t.size.pad;
        };
        if let Some(index) = form.picking {
            button(d, hits, &mut y, "Back", ComposePress::QuestionBack);
            let names: Vec<_> = form
                .destinations
                .iter()
                .filter(|name| form.answers[1 - index].destination.as_str() != name.as_str())
                .collect();
            let row = t.size.row + t.size.pad;
            let count = ((area.h - row * 3.0) / row).floor().max(1.0) as usize;
            let total = names.len();
            let first = form.first.min(total.saturating_sub(1));
            if first > 0 {
                button(
                    d,
                    hits,
                    &mut y,
                    "Previous",
                    ComposePress::QuestionPage(first.saturating_sub(count)),
                );
            }
            for name in names.into_iter().skip(first).take(count) {
                button(
                    d,
                    hits,
                    &mut y,
                    name,
                    ComposePress::QuestionPick(name.clone()),
                );
            }
            if first + count < total {
                button(
                    d,
                    hits,
                    &mut y,
                    "Next",
                    ComposePress::QuestionPage(first + count),
                );
            }
            return;
        }
        d.sans(
            area.x,
            y,
            t.size.font,
            &format!("Question {}", self.locale().to_uppercase()),
            t.color.text,
        );
        y += t.size.row;
        for (index, answer) in form.answers.iter().enumerate() {
            d.sans(
                area.x,
                y,
                t.size.font,
                &format!("Answer {}", index + 1),
                t.color.text,
            );
            y += t.size.row;
            let active = form.editing == Some(index);
            let (shown, cursor, selection) =
                if let Some(field) = self.compose.field.as_ref().filter(|_| active) {
                    let (shown, col) = field.shown();
                    let cursor = shown
                        .char_indices()
                        .nth(col)
                        .map_or(shown.len(), |(byte, _)| byte);
                    (
                        shown.to_string(),
                        Some(cursor),
                        field.selection().filter(|_| field.preedit.is_none()),
                    )
                } else {
                    (answer.label.clone(), None, None)
                };
            super::super::inspector::text_area(
                d,
                t,
                area,
                &mut y,
                &shown,
                (cursor, selection),
                hits,
                |byte| {
                    InspectorPress::Compose(if active {
                        ComposePress::Cursor(byte)
                    } else {
                        ComposePress::QuestionText(index)
                    })
                },
                InspectorPress::Compose(ComposePress::QuestionText(index)),
            );
            y += t.size.pad;
            let destination = if answer.destination.is_empty() {
                "Destination".to_owned()
            } else {
                format!("To {}", answer.destination)
            };
            button(
                d,
                hits,
                &mut y,
                &destination,
                ComposePress::QuestionDestination(index),
            );
        }
        button(d, hits, &mut y, "Save question", ComposePress::QuestionSave);
        button(d, hits, &mut y, "Cancel", ComposePress::Cancel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story_editor::{ChapterKey, Pick, TimelineSaveError};

    #[test]
    fn story_question_save_reopen_revision_invalid_destination_and_conflict() {
        let fixture = json!({"toons":[{"id":"catpope"}],"details":{"catpope":{"entry":{"sourceLanguage":"en","languages":["en","de"]},"seasons":[{"number":1,"chapters":[{"number":2}]}]}},"chapters":{"chapter:catpope:2":{"number":2,"scenes":[{"id":"cathedral","canon":"cathedral-page","representations":[{"id":"cathedral-page","kind":"webtoon","events":[
            {"id":"skip","type":"divert","params":{"to":"end"}},
            {"id":"stay","type":"label","params":{"name":"stay"}},
            {"id":"stayed","type":"showMessage","params":{"text":{"en":"Stayed","de":"Geblieben"},"wait":false}},
            {"id":"stay-end","type":"divert","params":{"to":"end"}},
            {"id":"go","type":"label","params":{"name":"go"}},
            {"id":"went","type":"showMessage","params":{"text":{"en":"Went","de":"Gegangen"},"wait":false}},
            {"id":"end","type":"label","params":{"name":"end"}}
        ],"slices":[{"image":"s1c2-slice-39.webp","width":390,"height":624,"items":[{"id":"first","item":"catpope","rect":{"x":15,"y":25,"width":18,"height":20}},{"id":"second","item":"catpope","rect":{"x":60,"y":25,"width":18,"height":20}}]}]}]}]}}});
        let key = ChapterKey {
            toon: "catpope".into(),
            number: 2,
        };
        let open = |fixture: &str| {
            let mut story = Story::default();
            story.load_fixture(fixture).unwrap();
            story.open_chapter(key.clone());
            story.pick(Pick::Scene("cathedral".into()));
            story.pick(Pick::Representation("cathedral-page".into()));
            story.compose_press(ComposePress::Start);
            story.compose_press(ComposePress::Item("second".into()));
            story
        };
        let type_answer = |story: &mut Story, index, text: &str| {
            story.compose_press(ComposePress::QuestionText(index));
            story.edit_text_field(|field| {
                field.select_all();
                field.insert(text);
            });
        };
        let destination = |story: &mut Story, index, name: &str| {
            story.compose_press(ComposePress::QuestionDestination(index));
            story.compose_press(ComposePress::QuestionPick(name.into()));
        };
        let mut story = open(&fixture.to_string());
        let before = story.canvas_doc().unwrap().clone();
        story.compose_press(ComposePress::Question);
        type_answer(&mut story, 0, "Stay");
        destination(&mut story, 0, "missing");
        type_answer(&mut story, 1, "Go");
        destination(&mut story, 1, "go");
        story.compose_press(ComposePress::QuestionSave);
        assert_eq!(story.canvas_doc(), Some(&before));
        assert!(story.take_timeline_saves().is_empty());
        destination(&mut story, 0, "stay");
        story.compose_press(ComposePress::QuestionSave);
        let linked = story.canvas_doc().unwrap().clone();
        let group = &linked["scenes"][0]["representations"][0];
        assert_eq!(group["events"][9]["type"], "addChoice");
        assert_eq!(group["events"][10]["type"], "addChoice");
        assert_eq!(group["events"][11]["type"], "showChoices");
        assert_ne!(group["events"][9]["id"], group["events"][10]["id"]);
        assert_eq!(
            group["slices"][0]["items"][0],
            before["scenes"][0]["representations"][0]["slices"][0]["items"][0]
        );
        story.finish_fixture_timeline_saves();
        let mut reopened = open(&story.saved_fixture().unwrap());
        assert_eq!(reopened.canvas_doc(), Some(&linked));
        reopened.compose_press(ComposePress::Locale("de".into()));
        reopened.compose_press(ComposePress::Question);
        type_answer(&mut reopened, 0, "Bleiben");
        type_answer(&mut reopened, 1, "Gehen");
        reopened.compose_press(ComposePress::QuestionSave);
        reopened.finish_fixture_timeline_saves();
        let mut revised = open(&reopened.saved_fixture().unwrap());
        let mut expected = revised.canvas_doc().unwrap().clone();
        revised.compose_press(ComposePress::Question);
        type_answer(&mut revised, 0, "Stay here");
        revised.compose_press(ComposePress::QuestionSave);
        expected["scenes"][0]["representations"][0]["events"][9]["params"]["label"]["en"] =
            json!("Stay here");
        assert_eq!(revised.canvas_doc(), Some(&expected));
        revised.finish_fixture_timeline_saves();
        let mut conflict = open(&revised.saved_fixture().unwrap());
        assert_eq!(conflict.canvas_doc(), Some(&expected));
        conflict.compose_press(ComposePress::Question);
        type_answer(&mut conflict, 1, "Go now");
        conflict.compose_press(ComposePress::QuestionSave);
        let proposed = conflict.canvas_doc().unwrap().clone();
        let save = conflict.take_timeline_saves().pop().unwrap();
        conflict.finish_timeline_save(save, Err(TimelineSaveError::Conflict { latest: Some(20) }));
        assert_eq!(conflict.canvas_doc(), Some(&proposed));
        assert!(conflict.take_timeline_saves().is_empty());
        if let Some(path) = std::env::var_os("SCUTOONS_QUESTION_READER_FIXTURE") {
            let languages = deck_story::neutral::NeutralLanguages {
                source: "en",
                languages: &["en".into(), "de".into()],
            };
            let resolve = |doc: &Value| {
                deck_story::neutral::resolve_group(
                    &deck_story::json::Json::parse(
                        &doc["scenes"][0]["representations"][0].to_string(),
                    )
                    .unwrap(),
                    "en",
                    &languages,
                )
            };
            std::fs::write(
                path,
                format!("[{},{}]", resolve(&linked), resolve(&expected)),
            )
            .unwrap();
        }
    }
}
