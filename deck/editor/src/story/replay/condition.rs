//! A condition spore on the canvas, replayed (#1199): `--gesture story,condition --frames 42` on
//! `deck/ui/src/story_editor/fixtures/condition.json` (`--story-fixture`). The by-hand fixture with a condition,
//! `view == "belief"`, between By hand and Render. Shot 25-2 (a real view) is picked: the condition does not hold, the
//! run is kept out, Render says why and no version is made. Shot 25-1 (a belief view): it holds and a version is made.
//! A second press on the expression types it in place; a wrong one is stored and its card says what is wrong.
use super::{App, ChapterKey, InspectorPress, MouseButton, Pick, ShotKey, CHAPTER, INSIDE, SCENE};
use crate::show;
use deck_spores::results::story as result_story;
use deck_ui::story_editor::Beside;

const LEVEL: &str = "story-25/blocking";
const K_LAST: u64 = 41;
pub(super) const K_STOP_SHOT: u64 = 19;
pub(super) const K_PASS_SHOT: u64 = 36;
pub(super) const K_WRONG_SHOT: u64 = 39;
/// the head word of the condition's card and the problems on every card, (spore, sentence)
type CardRead = (Option<String>, Vec<(String, String)>);

const WRONG: &str = "view = \"belief\"";

impl App {
    pub(in crate::story) fn replay_story_condition(&mut self, frames: u64) -> Result<(), String> {
        if frames != K_LAST + 1 {
            return Err(format!("--gesture story,condition requires --frames {}", K_LAST + 1));
        }
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(&Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()), true, MouseButton::Left)?,
            5 => self.story_click(&Pick::Scene(SCENE.into()), true, MouseButton::Right)?,
            6 => self.choose_story_menu(INSIDE)?,
            7 => self.story_click(&Pick::Representation("blocking".into()), true, MouseButton::Left)?,
            8 => self.inspector_click(&InspectorPress::Canvas)?,
            10 => self.story_click(&Pick::Shot(ShotKey { scene: SCENE.into(), shot: "25-2".into() }), false, MouseButton::Left)?,
            11 => {
                for _ in 0..4 {
                    let at = super::mid(self.condition_play()?);
                    self.story_editor.canvas.wheel(at, (0.0, 1.0));
                }
            }
            14 => self.canvas_click(Some("when"))?,
            15 => {
                let values = self.beside_values()?;
                let given: Vec<_> = values.names.iter().filter(|name| name.given).map(|name| name.name.as_str()).collect();
                let shown: Vec<_> = values.names[0].lines.iter().map(|line| line.value.as_deref()).collect();
                if values.label != "Condition" || given != ["view"] || shown != [Some("belief"), Some("real"), Some("belief"), Some("real"), Some("belief")] {
                    return Err(format!("The Inspector does not list the names the condition reads: {values:?}"));
                }
                if values.verdict.as_deref() != Some("does not hold") || !values.problems.is_empty() {
                    return Err(format!("The verdict over all five shots is not said: {values:?}"));
                }
                let play = self.condition_play()?;
                self.replay_story_click(super::mid(play), MouseButton::Left);
            }
            17 => {
                let saved = self.condition_saved()?;
                let stops = saved["chapters"][CHAPTER]["spore_results"][LEVEL].as_str().unwrap_or_default().to_string();
                let results: serde_json::Value = serde_json::from_str(&stops).map_err(|e| e.to_string())?;
                let items = results["items"].as_array().map_or(0, Vec::len);
                let said = "stopped, Condition does not hold: view == \"belief\"";
                if items != 1 || results["event_stops"][0]["text"] != said || results["conditions"][0]["holds"] != false {
                    return Err(format!("The condition did not stop the run for 25-2: {results}"));
                }
                let (_, problems) = self.condition_card()?;
                if !problems.iter().any(|(at, text)| at == "render" && text == said) {
                    return Err(format!("Render does not say why it did not run: {problems:?}"));
                }
            }
            K_STOP_SHOT => {}
            // a press on the timeline, where the shot shows beside the canvas panel (it lies partly under it)
            20 => self.story_click(&Pick::Shot(ShotKey { scene: SCENE.into(), shot: "25-1".into() }), false, MouseButton::Left)?,
            21 => {
                if self.story_editor.story.selected_shot().map(|shot| shot.id.as_str()) != Some("25-1") {
                    return Err("A press on shot 25-1 on the timeline did not pick it".into());
                }
                let play = self.condition_play()?;
                self.replay_story_click(super::mid(play), MouseButton::Left);
            }
            22 => {}
            35 => self.canvas_click(Some("when"))?,
            K_PASS_SHOT => {
                let saved = self.condition_saved()?;
                let results: serde_json::Value = serde_json::from_str(saved["chapters"][CHAPTER]["spore_results"][LEVEL].as_str().unwrap_or_default()).map_err(|e| e.to_string())?;
                let items = results["items"].as_array().map_or(0, Vec::len);
                if items != 2 || results["conditions"][0]["holds"] != true || !results["event_stops"].as_array().is_none_or(Vec::is_empty) {
                    return Err(format!("The condition did not let 25-1 through: status {:?} {results}", self.story_editor.story.status));
                }
                let (details, _) = self.condition_card()?;
                if details.as_deref() != Some("holds") {
                    return Err(format!("The card does not say it holds: {details:?}"));
                }
                let at = self.story_editor.canvas.expression_at("when").ok_or("No drawn expression on the card")?;
                self.replay_story_click(at, MouseButton::Left);
                self.replay_story_click(at, MouseButton::Left);
            }
            37 => {
                if self.story_editor.story.expression_typing().is_none_or(|(spore, _)| spore != "when") {
                    return Err("A second press on the expression did not type it".into());
                }
                self.story_editor.story.edit_text_field(|field| {
                    field.select_all();
                    field.insert(WRONG);
                });
            }
            38 => {
                let (_, problems) = self.condition_card()?;
                let said = problems.iter().find(|(at, _)| at == "when").map(|(_, text)| text.as_str()).unwrap_or_default();
                if !said.contains("==") || self.story_editor.story.expression_typing().is_none() {
                    return Err(format!("The wrong expression does not say what is wrong on its card: {problems:?}"));
                }
            }
            K_WRONG_SHOT => {}
            40 => {
                self.story_editor.story.blur_text_field();
                if self.story_editor.story.expression_typing().is_some() {
                    return Err("The typing did not end".into());
                }
                let Some(Beside::Values(values)) = self.story_editor.story.canvas_inspector().and_then(|view| view.shown) else {
                    return Err("The Inspector lost the condition".into());
                };
                if !values.problems.iter().any(|text| text.contains("==")) || values.verdict.is_some() {
                    return Err(format!("The Inspector does not say the wrong expression: {values:?}"));
                }
            }
            K_LAST => println!("Story condition accepted {CHAPTER} {LEVEL}: 25-2 stopped by `view == \"belief\"` (no version, Render says why, the card does not hold), 25-1 passed (version 2, the card holds), the expression typed in place and its wrong form said on the card"),
            _ => {}
        }
        Ok(())
    }

    fn condition_play(&self) -> Result<deck_kit::base::draw::Rect, String> {
        let hits = &self.story_editor.canvas.host.hits;
        hits.iter().find(|(_, hit)| matches!(hit, deck_spores::Hit::Play(_))).map(|(r, _)| *r).ok_or_else(|| "No drawn play on By hand".into())
    }

    fn condition_saved(&self) -> Result<serde_json::Value, String> {
        let saved = self.story_editor.story.saved_fixture().ok_or("No chapter draft saved")?;
        serde_json::from_str(&saved).map_err(|e| e.to_string())
    }

    /// what the saved canvas draws: the condition's head word and the problems on the cards, as the core finds them
    fn condition_card(&self) -> Result<CardRead, String> {
        let saved = self.condition_saved()?;
        let weave = result_story::project(&saved["chapters"][CHAPTER], CHAPTER, SCENE, "blocking", "blocking")?;
        let drawn = deck_spores::weave::graph(&weave).weave;
        let detail = drawn.spores.iter().find(|spore| spore.id == "when").and_then(|spore| spore.detail.clone());
        Ok((detail, drawn.problems.into_iter().map(|problem| (problem.at, problem.text)).collect()))
    }
}

#[cfg(test)]
mod tests {
    /// every Story fixture's scene leaves the stage ground to the theme: an invert node with an amount turns it over (night white, day black), RULES H11
    #[test]
    fn every_story_fixture_stage_keeps_the_themes_ground() {
        fn inverts<'a>(value: &'a serde_json::Value, found: &mut Vec<&'a serde_json::Value>) {
            match value {
                serde_json::Value::Object(map) => {
                    if map.get("effect").is_some_and(|effect| effect == "invert") {
                        found.push(value);
                    }
                    map.values().for_each(|inner| inverts(inner, found));
                }
                serde_json::Value::Array(items) => items.iter().for_each(|inner| inverts(inner, found)),
                _ => {}
            }
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/src/story_editor/fixtures");
        let mut seen = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let fixture: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            let mut found = Vec::new();
            inverts(&fixture, &mut found);
            assert!(found.iter().all(|node| node["a"] == 0.0), "{}: an invert node with an amount turns the stage ground over: {found:?}", path.display());
            seen += found.len();
        }
        assert!(seen >= 8, "the guard found only {seen} invert nodes: it is not reading the fixtures");
    }
}
