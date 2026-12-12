//! A far listener on the canvas, replayed (#1194 unit 2): `--gesture story,far --frames 21` on
//! `deck/ui/src/story_editor/fixtures/far.json` (`--story-fixture`). The by-hand fixture with one more spore on story
//! scene 25's blocking canvas: a listener of `deck:right/story:chapter:catpope:3/story-25/blocking#canvas.finished`,
//! wired to Render's start. First the relay is down: the card is dashed and says "source unreachable". Then the host says
//! the relay is up and the listener is switched on: the card says only "Listener on". Last the other deck's event arrives
//! and Render runs, a version appears and what the run published is handed back for the link to send.
use super::{App, ChapterKey, InspectorPress, MouseButton, Pick, CHAPTER, INSIDE, SCENE};
use crate::show;
use deck_spores::results::story as result_story;

const LEVEL: &str = "story-25/blocking";
const FAR: &str = "deck:right/story:chapter:catpope:3/story-25/blocking#canvas.finished";
const F_LAST: u64 = 20;
pub(super) const F_DOWN_SHOT: u64 = 11;
pub(super) const F_UP_SHOT: u64 = 16;
pub(super) const F_HEARD_SHOT: u64 = 19;

impl App {
    pub(in crate::story) fn replay_story_far(&mut self, frames: u64) -> Result<(), String> {
        if frames != F_LAST + 1 {
            return Err(format!("--gesture story,far requires --frames {}", F_LAST + 1));
        }
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        match self.frames {
            2 => {
                result_story::far::set_relay(false);
                self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?;
            }
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(&Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()), true, MouseButton::Left)?,
            5 => self.story_click(&Pick::Scene(SCENE.into()), true, MouseButton::Right)?,
            6 => self.choose_story_menu(INSIDE)?,
            7 => self.story_click(&Pick::Representation("blocking".into()), true, MouseButton::Left)?,
            8 => self.inspector_click(&InspectorPress::Canvas)?,
            // the canvas is drawn from the frame after it opened: come in on the far card, then the picture
            10 => self.far_zoom(),
            F_DOWN_SHOT => {
                let said = self.far_card()?;
                if !said.contains("source unreachable") || !said.starts_with("Listener off") {
                    return Err(format!("With the relay down the far card should say it cannot be reached: {said}"));
                }
            }
            12 => result_story::far::set_relay(true),
            13 => {
                let story = &mut self.story_editor.story;
                let on = story.edit_chapter("Switch the far listener", |doc| {
                    result_story::switch_listener(doc, CHAPTER, SCENE, "blocking", "far").ok().filter(|changed| *changed).map(|_| ())
                });
                if !on {
                    return Err("The far listener did not switch on".into());
                }
            }
            15 => self.far_zoom(),
            F_UP_SHOT => {
                let said = self.far_card()?;
                if said != "Listener on" {
                    return Err(format!("With the relay up and the listener on the card should only say so: {said}"));
                }
            }
            17 => {
                let event = protocol::DeckEvent {
                    address: FAR.into(),
                    name: "canvas.finished".into(),
                    props: Default::default(),
                    dur_s: None,
                    origin: Some("right".into()),
                    trail: Some(vec!["00000000000000aa".into()]),
                    rounds: None,
                };
                let sent = self.story_far_heard("left", &event);
                if !sent.iter().all(|event| event.address.starts_with("deck:left/story:chapter:catpope:3/story-25/blocking#")) {
                    return Err(format!("What the run published is not handed back as left's far events: {sent:?}"));
                }
            }
            18 => {
                let saved = self.story_editor.story.saved_fixture().ok_or("No chapter draft saved")?;
                let saved: serde_json::Value = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
                let results: serde_json::Value = serde_json::from_str(saved["chapters"][CHAPTER]["spore_results"][LEVEL].as_str().unwrap_or("{}")).map_err(|e| e.to_string())?;
                if results["items"].as_array().is_none_or(|items| items.is_empty()) {
                    return Err(format!("The far event did not start Render: {results}"));
                }
            }
            F_LAST => println!("Story far accepted {CHAPTER} {LEVEL}: the far listener dashed and unreachable with the relay down, only \"Listener on\" with it up, and the other deck's event started Render and handed back what the run published"),
            _ => {}
        }
        Ok(())
    }

    /// the canvas comes in near the far card so a picture can be read
    fn far_zoom(&mut self) {
        if let Some(at) = self.story_editor.canvas.point_on(Some("far")) {
            for _ in 0..5 {
                self.story_editor.canvas.wheel(at, (0.0, 1.0));
            }
        }
    }

    /// what the canvas shows on the far card, as the core says it
    fn far_card(&self) -> Result<String, String> {
        let story = &self.story_editor.story;
        let doc = story.canvas_doc().ok_or("No chapter document")?;
        let weave = result_story::project(doc, CHAPTER, SCENE, "blocking", "blocking")?;
        let spore = weave.spores.iter().find(|spore| spore.id == "far" && spore.address == FAR).ok_or("The far spore is not on the canvas")?;
        Ok(spore.detail.clone().unwrap_or_default())
    }
}
