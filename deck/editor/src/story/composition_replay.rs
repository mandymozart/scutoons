use crate::App;
use deck_ui::story_editor::{
    ChapterKey, ComposePress as Action, InspectorPress, PagePress, Pick, StoryFilter,
};
use serde_json::Value;

impl super::Native {
    pub(super) fn open_composition_preview(&mut self) {
        use std::{
            io::Write,
            path::Path,
            process::{Command, Stdio},
        };
        let Some(snapshot) = self.story.preview_snapshot() else {
            return;
        };
        if self.preview_reader.is_some() {
            return;
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let result = (|| {
            let mut reader = Command::new("node")
                .current_dir(root)
                .args(["scripts/dev/story-reader-check.mjs", "--fixture-preview"])
                .stdin(Stdio::piped())
                .spawn()?;
            if let Err(why) = writeln!(reader.stdin.as_mut().expect("piped stdin"), "{snapshot}") {
                let _ = reader.kill();
                let _ = reader.wait();
                return Err(why);
            }
            Ok(reader)
        })();
        match result {
            Ok(reader) => self.preview_reader = Some(reader),
            Err(why) => self.story.status = Some(format!("Reader could not open: {why}")),
        }
    }

    pub(super) fn close_composition_preview(&mut self) {
        if let Some(child) = self.preview_reader.as_mut() {
            child.stdin.take();
        }
    }

    pub(super) fn poll_composition_preview(&mut self) {
        let Some(child) = self.preview_reader.as_mut() else {
            return;
        };
        if let Ok(Some(exit)) = child.try_wait() {
            self.preview_reader = None;
            self.story.page_press(PagePress::Compose(Action::Return));
            if !exit.success() {
                self.story.status = Some(format!("Reader exited with {exit}"));
            }
        }
    }
}

impl App {
    fn compose_button(&mut self, action: Action) -> Result<(), String> {
        let r = self
            .story_editor
            .controls
            .inspector
            .iter()
            .find(|(_, p)| p == &InspectorPress::Compose(action.clone()))
            .map(|(r, _)| *r)
            .ok_or_else(|| format!("Missing Inspector button {action:?}"))?;
        self.compose_click((r.x + r.w * 0.5, r.y + r.h * 0.5));
        Ok(())
    }

    fn compose_tree_click(&mut self, pick: Pick) -> Result<(), String> {
        let rect = self
            .story_editor
            .controls
            .tree
            .iter()
            .find(|(_, target)| *target == pick)
            .map(|(r, _)| *r)
            .ok_or_else(|| format!("Tree cannot select {pick:?}"))?;
        self.compose_click((rect.x + rect.w * 0.5, rect.y + rect.h * 0.5));
        Ok(())
    }

    fn compose_click(&mut self, at: (f32, f32)) {
        self.pointer(at.0, at.1);
        self.story_press(at.0, at.1);
        self.story_timeline_input(deck_kit::editor::timeline::Event::Release);
    }

    fn compose_hit(&self, action: &Action) -> Result<(f32, f32), String> {
        let r = self
            .story_editor
            .controls
            .page
            .iter()
            .find(|(_, p)| p == &PagePress::Compose(action.clone()))
            .map(|(r, _)| *r)
            .ok_or_else(|| format!("Missing Page target {action:?}"))?;
        Ok((r.x + r.w * 0.5, r.y + r.h * 0.5))
    }

    fn compose_art_point(&self, x: f32, y: f32) -> Result<(f32, f32), String> {
        let surface = self
            .story_editor
            .controls
            .page
            .iter()
            .find_map(|(_, action)| match action {
                PagePress::Compose(Action::Surface(1, art)) => Some(*art),
                _ => None,
            })
            .ok_or("Second picture is outside the viewport")?;
        Ok((surface.x + x * surface.w, surface.y + y * surface.h))
    }

    fn composition_slice(&self) -> Result<&Value, String> {
        self.story_editor
            .story
            .page()
            .and_then(|p| p.slices.get(1).map(|s| s.value))
            .ok_or_else(|| "Missing Cathedral page".into())
    }

    pub(super) fn replay_lettering_latency(&mut self) -> Result<(), String> {
        use winit::event::Ime;
        match self.frames {
            2 => {
                let story = &mut self.story_editor.story;
                story.open_chapter(ChapterKey { toon: "catpope".into(), number: 1 });
                story.pick(Pick::Scene("story-scenes-1-to-10".into()));
                story.pick(Pick::Representation("scenes-1-to-10".into()));
                story.page_press(PagePress::Compose(Action::Start));
                if story.page().map(|p| p.slices.len()) != Some(95) { return Err("Expected the 95-slice chapter".into()); }
                story.page_press(PagePress::Compose(Action::NewBox));
            }
            12 => {
                let area = self.story_editor.controls.page.iter().find_map(|(_, action)| match action {
                    PagePress::Compose(Action::Surface(0, art)) => Some(*art),
                    _ => None,
                }).ok_or("The first image is not visible")?;
                self.compose_click((area.x + area.w * 0.2, area.y + area.h * 0.2));
                if !self.story_editor.story.lettering_typing() { return Err("New text box did not focus".into()); }
            }
            20..=79 => {
                if self.frames % 3 == 2 {
                    self.story_ime(Ime::Preedit("u".into(), Some((0, 1))));
                } else if self.frames % 3 == 0 {
                    self.story_ime(Ime::Commit("\u{fc}".into()));
                }
            }
            85 if !self.story_editor.story.finish_lettering() => return Err("Lettering did not save".into()),
            _ => {}
        }
        Ok(())
    }

    pub(super) fn replay_composition(&mut self) -> Result<(), String> {
        match self.frames {
            97 => return self.compose_tree_click(Pick::FilterPick(Some(StoryFilter::Events))),
            98 => {
                let tree = &self.story_editor.controls.tree;
                if !tree
                    .iter()
                    .any(|(_, p)| matches!(p, Pick::Slice(_)))
                    || !tree
                        .iter()
                        .any(|(_, p)| p == &Pick::Representation("cathedral-cue".into()))
                {
                    return Err("Events did not show both the placement and the group".into());
                }
            }
            100 => return self.compose_tree_click(Pick::FilterPick(None)),
            _ => {}
        }
        if self.frames % 3 != 0 {
            return Ok(());
        }
        let step = self.frames / 3;
        match step {
            2 => {
                let story = &mut self.story_editor.story;
                story.open_chapter(ChapterKey {
                    toon: "catpope".into(),
                    number: 2,
                });
                story.pick(Pick::Scene("cathedral".into()));
                story.pick(Pick::Representation("cathedral-page".into()));
                if !story.composing() {
                    return Err("Cathedral fixture did not open".into());
                }
            }
            4 => {
                let area = self
                    .story_editor
                    .panels
                    .floats
                    .view(deck_ui::story_editor::PAGE_PANEL.id)
                    .ok_or("No Page")?
                    .content;
                let at = (area.x + area.w * 0.5, area.y + area.h * 0.5);
                self.story_editor.wheel(at, (0.0, 40.0), true);
                self.story_editor.wheel(
                    at,
                    (0.0, -area.w * 1.12 * 625.0 / 390.0 + area.h * 0.13),
                    false,
                );
            }
            6 | 9 => self.compose_button(Action::Library)?,
            7 | 10 => {
                let hit = self
                    .library
                    .browser
                    .hits
                    .iter()
                    .find(|(_, h)| matches!(h, deck_kit::editor::library::Hit::Card(0)))
                    .ok_or("Library has no visible fixture item")?
                    .0;
                let at = (hit.x + hit.w * 0.5, hit.y + hit.h * 0.5);
                let click = |app: &mut Self, at: (f32, f32)| -> Result<(), String> {
                    app.pointer(at.0, at.1);
                    app.press();
                    app.release();
                    Ok(())
                };
                click(self, at)?;
                if self.library.browser.chosen != ["item:catpope"] {
                    return Err(format!(
                        "Library chose {:?} from the first card",
                        self.library.browser.chosen
                    ));
                }
                let use_button = self
                    .library
                    .browser
                    .hits
                    .iter()
                    .find(|(_, h)| matches!(h, deck_kit::editor::library::Hit::Action))
                    .ok_or("Library has no Use button")?
                    .0;
                let use_at = (
                    use_button.x + use_button.w * 0.5,
                    use_button.y + use_button.h * 0.5,
                );
                let before = format!(
                    "full {:?}, composing {}, hit {:?}",
                    self.story_editor.panels.full,
                    self.story_editor.story.composing(),
                    self.library.browser.hit(use_at.0, use_at.1)
                );
                click(self, use_at)?;
                if self.story_editor.story.placing_asset() != Some("catpope") {
                    return Err(format!("Library Use at {use_at:?}: {before}; after: full {:?}, composing {}, placement {:?}",
                        self.story_editor.panels.full, self.story_editor.story.composing(), self.story_editor.story.placing_asset()));
                }
            }
            8 | 11 => {
                if self.story_editor.story.placing_asset() != Some("catpope") {
                    return Err(format!(
                        "Library Use left placement mode, full={:?}, status={:?}",
                        self.story_editor.panels.full, self.story_editor.story.status
                    ));
                }
                let at = self.compose_art_point(if step == 8 { 0.22 } else { 0.60 }, 0.12)?;
                self.compose_click(at);
                let slice = self.composition_slice()?;
                if !slice["items"]
                    .as_array()
                    .is_some_and(|v| v.len() == if step == 8 { 1 } else { 2 })
                {
                    return Err(format!("Library placement missing at {at:?}, Library selected {:?}, full {:?}, status {:?}, Page hit {:?}",
                        self.library.browser.chosen, self.story_editor.panels.full, self.story_editor.story.status,
                        deck_ui::story_editor::page_hit(&self.story_editor.controls.page, at.0, at.1)));
                }
            }
            13 => {
                let point = self.compose_hit(&Action::Item("catpope-2".into()))?;
                self.pointer(point.0, point.1);
                self.story_press(point.0, point.1);
                self.pointer(point.0 + 14.0, point.1 + 9.0);
                self.story_timeline_input(deck_kit::editor::timeline::Event::Release);
            }
            14 => {
                let slice = self.composition_slice()?;
                let items = slice["items"].as_array().ok_or("No placements")?;
                if items.len() != 2
                    || (items[0]["rect"]["x"].as_f64().unwrap_or_default() - 22.0).abs() > 0.01
                    || items[1]["rect"]["x"].as_f64().unwrap_or_default() <= 60.0
                {
                    return Err(format!("Unexpected placements {items:?}"));
                }
                self.compose_button(Action::Locale("de".into()))?;
            }
            15 => {
                self.compose_click(self.compose_hit(&Action::Box("dialog-b".into()))?);
                self.story_editor.story.edit_text_field(|f| f.select_all());
                self.story_ime(winit::event::Ime::Preedit("Kein Lau".into(), Some((0, 8))));
            },
            16 => {
                self.story_ime(winit::event::Ime::Commit("Kein Laut.".into()));
                self.story_editor.story.finish_lettering();
                if self.composition_slice()?["dialog"][1]["text"]["de"] != "Kein Laut." {
                    return Err("German line was not edited".into());
                }
            }
            17 => self.compose_click(self.compose_hit(&Action::Item("catpope-2".into()))?),
            18 | 22 | 25 | 28 => self.compose_button(Action::Reveal)?,
            19 | 23 => self.compose_button(Action::Pick)?,
            20 => self.compose_click(self.compose_hit(&Action::Box("dialog-b".into()))?),
            21 | 27 => {
                if step == 27 {
                    self.compose_button(Action::Cancel)?;
                }
                let slice = self.composition_slice()?;
                if slice["items"][0].get("events").is_some()
                    || slice["items"][1]["events"][0]["params"]["dialog"] != "dialog-b"
                    || slice["dialog"].as_array().unwrap().len() != 2
                {
                    return Err(format!(
                        "After step {step}, placements {:?}, boxes {:?}",
                        slice["items"], slice["dialog"]
                    ));
                }
            }
            24 => self.compose_button(Action::Cancel)?,
            26 | 29 => self.compose_button(Action::New)?,
            30 => self.compose_click(self.compose_art_point(0.37, 0.34)?),
            31 => {
                self.story_ime(winit::event::Ime::Commit("Ein Schritt.".into()));
                self.story_editor.story.finish_lettering();
                let slice = self.composition_slice()?;
                if slice["items"][1]["events"][0]["params"]["dialog"] != "line-1"
                    || slice["dialog"][2]["text"]["de"] != "Ein Schritt."
                {
                    return Err("New lettering or its placement link is missing".into());
                }
                self.story_editor
                    .story
                    .page_press(PagePress::Compose(Action::Preview));
                if !self
                    .story_editor
                    .story
                    .status
                    .as_deref()
                    .is_some_and(|s| s.contains("waiting"))
                {
                    return Err("Missing pending save".into());
                }
            }
            32 => {
                let area = self.story_editor.panels.floats.view(deck_ui::story_editor::PAGE_PANEL.id).ok_or("No Page")?.content;
                let top = self.compose_art_point(0.5, 0.0)?.1;
                let delta = area.y + area.h * 0.12 - top;
                self.story_editor.wheel((area.x + area.w * 0.5, area.y + area.h * 0.5), (0.0, delta), false);
                self.compose_tree_click(Pick::Filter)?;
            }
            33 => {
                let area = self.story_editor.panels.floats.view(deck_ui::story_editor::PAGE_PANEL.id).ok_or("No Page")?.content;
                let target = self.story_editor.controls.page.iter().find_map(|(_, action)| match action {
                    PagePress::Compose(Action::Surface(0, art)) => Some(*art),
                    _ => None,
                }).ok_or("First image is outside the viewport")?;
                let (x, y) = self.compose_hit(&Action::Box("line-1".into()))?;
                self.pointer(x, y);
                self.story_press(x, y);
                if !self.story_editor.story.compose_dragging() { return Err("The line did not start moving".into()); }
                self.pointer(target.x + target.w * 0.55, area.y + area.h * 0.025);
                self.story_timeline_input(deck_kit::editor::timeline::Event::Release);
                let page = self.story_editor.story.page().ok_or("Missing Cathedral page")?;
                if !page.slices[0].value["dialog"].as_array().is_some_and(|boxes| boxes.iter().any(|b| b["id"] == "line-1")) { return Err("The line did not move to the first image".into()); }
                self.compose_tree_click(Pick::Filter)?;
            },
            34 => self.compose_button(Action::Preview)?,
            35 => {
                let snapshot = self
                    .story_editor
                    .story
                    .preview_snapshot()
                    .ok_or("Preview has no saved revision")?;
                let output = self
                    .args
                    .screenshot
                    .as_ref()
                    .ok_or("Replay needs an output path")?
                    .with_extension("json");
                std::fs::write(output, snapshot.to_string()).map_err(|why| why.to_string())?;
            }
            38 => self.compose_button(Action::Return)?,
            39 => {
                self.compose_hit(&Action::Box("line-1".into()))?;
                let path = self
                    .args
                    .screenshot
                    .as_ref()
                    .unwrap()
                    .with_extension("json");
                let before: Value =
                    serde_json::from_slice(&std::fs::read(path).map_err(|why| why.to_string())?)
                        .map_err(|why| why.to_string())?;
                self.story_editor
                    .story
                    .page_press(PagePress::Compose(Action::Preview));
                let after = self
                    .story_editor
                    .story
                    .preview_snapshot()
                    .ok_or("Returned selection cannot preview")?;
                if before != after
                    || after["item"] != "catpope-2"
                    || after["locale"] != "de"
                    || after["scroll"].as_f64().unwrap_or_default() <= 0.0
                    || after["zoom"].as_f64().unwrap_or_default() <= 1.0
                {
                    return Err(
                        "Returning changed the saved revision or the editor position".into(),
                    );
                }
                self.story_editor
                    .story
                    .page_press(PagePress::Compose(Action::Return));
                println!("Native Cathedral replay complete. Pointer and text input were scripted. Preview uses the saved revision exported by the native editor.");
            }
            40 => {
                self.story_editor.story.page_press(PagePress::Compose(Action::Locale("en".into())));
                self.story_editor.story.page_press(PagePress::Compose(Action::Box("line-1".into())));
                self.story_editor.story.edit_text_field(|field| { field.select_all(); field.insert("One step."); });
                if !self.story_editor.story.finish_lettering() { return Err("English lettering did not save".into()); }
            }
            41 => {
                let story = &mut self.story_editor.story;
                story.close_chapter();
                story.open_chapter(ChapterKey { toon: "catpope".into(), number: 2 });
                story.pick(Pick::Scene("cathedral".into()));
                story.pick(Pick::Representation("cathedral-page".into()));
                story.page_press(PagePress::Compose(Action::Start));
                story.page_press(PagePress::Compose(Action::Locale("de".into())));
                story.page_press(PagePress::Compose(Action::Preview));
                let snapshot = story.preview_snapshot().ok_or("Reopened Story has no saved revision")?;
                let output = self.args.screenshot.as_ref().ok_or("Replay needs an output path")?.with_extension("first.json");
                std::fs::write(output, snapshot.to_string()).map_err(|why| why.to_string())?;
                story.page_press(PagePress::Compose(Action::Return));
            }
            42 => {
                let story = &mut self.story_editor.story;
                story.page_press(PagePress::Compose(Action::Box("line-1".into())));
                story.edit_text_field(|field| { field.select_all(); field.insert("Noch ein Schritt."); });
                if !story.finish_lettering() { return Err("Revised German lettering did not save".into()); }
            }
            44 => {
                let story = &mut self.story_editor.story;
                story.page_press(PagePress::Compose(Action::Preview));
                let snapshot = story.preview_snapshot().ok_or("Revised Story has no saved revision")?;
                let output = self.args.screenshot.as_ref().ok_or("Replay needs an output path")?.with_extension("revised.json");
                std::fs::write(output, snapshot.to_string()).map_err(|why| why.to_string())?;
                story.page_press(PagePress::Compose(Action::Return));
            }
            46 => {
                let story = &mut self.story_editor.story;
                story.page_press(PagePress::Compose(Action::Locale("en".into())));
                story.page_press(PagePress::Compose(Action::Item("catpope-1".into())));
            }
            47 => self.compose_button(Action::Question)?,
            48 | 51 => {
                let (index, label) = if step == 48 { (0, "Stay") } else { (1, "Go") };
                self.compose_button(Action::QuestionText(index))?;
                self.story_ime(winit::event::Ime::Commit(label.into()));
            }
            49 | 52 => self.compose_button(Action::QuestionDestination(if step == 49 { 0 } else { 1 }))?,
            50 => self.compose_button(Action::QuestionPick("stay".into()))?,
            53 => self.compose_button(Action::QuestionPick("go".into()))?,
            54 => self.compose_button(Action::QuestionSave)?,
            55 => {
                let story = &mut self.story_editor.story;
                story.close_chapter();
                story.open_chapter(ChapterKey { toon: "catpope".into(), number: 2 });
                story.pick(Pick::Scene("cathedral".into()));
                story.pick(Pick::Representation("cathedral-page".into()));
                story.page_press(PagePress::Compose(Action::Start));
                story.page_press(PagePress::Compose(Action::Item("catpope-1".into())));
                let group = &story.canvas_doc().ok_or("Missing saved chapter")?["scenes"][0]["representations"][0];
                let events = group["events"].as_array().ok_or("Missing saved question")?;
                let answers: Vec<_> = events.iter().filter(|event| event["type"] == "addChoice").collect();
                if answers.len() != 2 || answers[0]["params"]["label"]["en"] != "Stay" || answers[1]["params"]["label"]["en"] != "Go" || answers[0]["params"]["onSelect"]["divert"]["to"] != "stay" || answers[1]["params"]["onSelect"]["divert"]["to"] != "go" {
                    return Err("The reopened native question lost its answers or destinations".into());
                }
            }
            56 => self.compose_button(Action::Question)?,
            57 => println!("Native Story question replay: both existing destinations and localized labels reopened."),
            _ => {}
        }
        Ok(())
    }
}
