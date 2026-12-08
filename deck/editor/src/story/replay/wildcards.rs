//! The wildcard spores' replay (#1176 unit 2): `--gesture story,wildcards --frames 18` on
//! `deck/ui/src/story_editor/fixtures/wildcards.json` (`--story-fixture`), night or day (`--theme`). A master – the
//! shipped Render kept in the Library with "this scene's canon" and "this slot" on it – is used as the video slot
//! `render`'s instance; its canvas opens in the slot, the wildcards' cards reading "here: blocking" and "here: render".
//! Then the same master opens as the Library's "Open" opens it, with no slot: both cards read "unresolved", the
//! problem rows say why, and "Pick a slot to try it on" stands where Run would. Its menu lists the slot; choosing
//! it opens the canvas there again. Shots: `native-wildcards-slot.png` and `native-wildcards-master.png`.
use super::{mid, App, ChapterKey, MouseButton, Pick, CHAPTER};
use crate::show;
use deck_spores::results::story as result_story;
use deck_spores::results::story::master as result_master;
use deck_spores::wildcard::Wildcard;
use deck_spores::{authoring, builtin};
use serde_json::Value;

const SCENE: &str = "story-fixture";
const SLOT: &str = "render";
pub(crate) const MASTER: &str = "generator:script-to-video";
pub(in crate::story) const W_LAST: u64 = 17;
pub(in crate::story) const W_SLOT_SHOT: u64 = 10;
pub(in crate::story) const W_MASTER_SHOT: u64 = 13;

/// The master of the replay and the tests, stored in the chapter `doc` and used as the instance of
/// `story-fixture/render`: the shipped Render with "this scene's canon" (`canon`) and "this slot" (`here`).
pub(crate) fn store_master(doc: &mut Value) -> Option<()> {
    let mut master = authoring::resolve(doc, builtin::RENDER, None, "output").ok()?;
    master.id = MASTER.into();
    master.name = "Script to video".into();
    master.home = authoring::LIBRARY.into();
    master.spores.push(Wildcard::Canon.spore("canon"));
    master.spores.push(Wildcard::Slot.spore("here"));
    authoring::store(doc, &master).ok()?;
    result_story::use_as_instance(doc, SCENE, SLOT, MASTER).ok().filter(|changed| *changed).map(|_| ())
}

impl App {
    pub(in crate::story) fn replay_story_wildcards(&mut self, frames: u64) -> Result<(), String> {
        if frames != W_LAST + 1 {
            return Err(format!("--gesture story,wildcards requires --frames {}", W_LAST + 1));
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
            5 => self.story_click(&Pick::Scene(SCENE.into()), true, MouseButton::Left)?,
            6 => {
                if !self.story_editor.story.edit_chapter("Use the master", store_master) {
                    return Err("The master did not land in the chapter draft".into());
                }
            }
            7 => self.story_click(&Pick::Representation(SLOT.into()), true, MouseButton::Left)?,
            8 => {
                if !self.story_editor.story.open_canvas() {
                    return Err("The slot's canvas did not open".into());
                }
            }
            W_SLOT_SHOT => self.expect_wildcard_words(&[("canon", "here: blocking"), ("here", "here: render")], false)?,
            11 => {
                // the Library's "Open" on the chosen canvas tile (`open_master_pick`): a fixture holds no Library,
                // so the replay makes the one call that button makes
                if !self.story_editor.story.open_master(MASTER) {
                    return Err("The master did not open with no slot".into());
                }
            }
            W_MASTER_SHOT => self.expect_wildcard_words(&[("canon", "unresolved"), ("here", "unresolved")], true)?,
            14 => {
                let button = self.story_editor.canvas.try_on_button().ok_or("No \"Pick a slot to try it on\" in the head")?;
                self.replay_story_click(mid(button), MouseButton::Left);
            }
            16 => {
                let rows = self.story_editor.canvas.menu_rows();
                let (rect, label) = rows.first().cloned().ok_or("The try-on menu did not open")?;
                if rows.len() != 1 || label != "story-fixture · render" {
                    let labels: Vec<&str> = rows.iter().map(|(_, l)| l.as_str()).collect();
                    return Err(format!("Unexpected try-on rows {labels:?}"));
                }
                self.replay_story_click(mid(rect), MouseButton::Left);
            }
            W_LAST => {
                let slot = self.story_editor.story.canvas_slot().ok_or("The try-on opened no slot")?;
                if slot.scene != SCENE || slot.representation != SLOT || self.story_editor.story.canvas_master().is_some() {
                    return Err(format!("The try-on opened another slot: {slot:?}"));
                }
                println!("Story wildcards accepted {CHAPTER} {SCENE}/{SLOT}: in the slot the master's wildcards read here: blocking and here: render; opened with no slot they read unresolved with the reasons, \"{}\" stands where Run would and its one row opened the slot", result_master::TRY_ON);
            }
            _ => {}
        }
        Ok(())
    }

    fn expect_wildcard_words(&self, want: &[(&str, &str)], master: bool) -> Result<(), String> {
        let canvas = &self.story_editor.canvas;
        for (id, word) in want {
            let shown = canvas.node_detail(id).ok_or_else(|| format!("No card {id} on the canvas"))?;
            if shown != *word {
                return Err(format!("The card {id} reads {shown:?}, not {word:?}"));
            }
        }
        if canvas.try_on_button().is_some() != master {
            return Err(format!("The try-on offer is {}", if master { "missing" } else { "shown in a slot" }));
        }
        Ok(())
    }
}
