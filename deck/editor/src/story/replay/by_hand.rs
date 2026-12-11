//! "By hand" for one shot or all, replayed (U18): `--gesture story,by-hand --frames 24` on
//! `deck/ui/src/story_editor/fixtures/by-hand.json` (`--story-fixture`). Story scene 25 with five shots; its blocking is
//! an instance of "Script to scene", version 1 picked, `{extra}` set for 25-2 and 25-4. Shot 25-2 is picked on the
//! timeline: the card offers it and all shots, and the play runs 25-2 alone. All shots chosen: the play is refused in
//! the core's words, because three shots lack their value.
use super::{App, ChapterKey, InspectorPress, MouseButton, Pick, ShotKey, CHAPTER, INSIDE, SCENE};
use crate::show;
use deck_kit::base::draw::Rect;
use deck_spores::Hit;
use protocol::spore_network::Control;

const LEVEL: &str = "story-25/blocking";
const H_LAST: u64 = 23;

impl App {
    pub(in crate::story) fn replay_story_by_hand(&mut self, frames: u64) -> Result<(), String> {
        if frames != H_LAST + 1 {
            return Err(format!("--gesture story,by-hand requires --frames {}", H_LAST + 1));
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
            10 => {
                if self.by_hand_rows().len() != 1 {
                    return Err("With no shot picked the card offers more than all shots".into());
                }
                self.story_click(&Pick::Shot(ShotKey { scene: SCENE.into(), shot: "25-2".into() }), false, MouseButton::Left)?;
            }
            // the card near enough to read
            11 => {
                for _ in 0..4 {
                    let at = super::mid(self.by_hand_play()?);
                    self.story_editor.canvas.wheel(at, (0.0, 1.0));
                }
            }
            15 => {
                if self.by_hand_rows().len() != 2 {
                    return Err("The card does not offer the picked shot and all shots".into());
                }
                let play = self.by_hand_play()?;
                self.replay_story_click(super::mid(play), MouseButton::Left);
            }
            16 => {
                let items = self.saved_versions()?;
                if items.len() != 2 || items[1]["part"]["shot"] != "25-2" || items[1]["part"]["rest"]["run"] != 1 {
                    return Err(format!("The play did not run shot 25-2 alone: {items:?}"));
                }
                let all = self.by_hand_rows()[1];
                self.replay_story_click(super::mid(all), MouseButton::Left);
            }
            17 => {
                let play = self.by_hand_play()?;
                self.replay_story_click(super::mid(play), MouseButton::Left);
            }
            18 => {
                let said = self.story_editor.story.status.clone().unwrap_or_default();
                if !["25-1", "25-3", "25-5"].iter().all(|shot| said.contains(shot)) || self.saved_versions()?.len() != 2 {
                    return Err(format!("A run for all shots was not refused in words: {said}"));
                }
            }
            H_LAST => println!("Story by hand accepted {CHAPTER} {LEVEL}: 25-2 picked on the timeline runs alone and takes the rest from version 1; all shots is refused, three shots named"),
            _ => {}
        }
        Ok(())
    }

    fn by_hand_play(&self) -> Result<Rect, String> {
        let hits = &self.story_editor.canvas.host.hits;
        hits.iter().find(|(_, hit)| matches!(hit, Hit::Play(_))).map(|(r, _)| *r).ok_or_else(|| "No drawn play on By hand".into())
    }

    /// the choice's rows on the card, as drawn
    fn by_hand_rows(&self) -> Vec<Rect> {
        let hits = &self.story_editor.canvas.host.hits;
        hits.iter().filter(|(_, hit)| matches!(hit, Hit::Control(_, _, Control::Button))).map(|(r, _)| *r).collect()
    }

    fn saved_versions(&self) -> Result<Vec<serde_json::Value>, String> {
        let saved = self.story_editor.story.saved_fixture().ok_or("No chapter draft saved")?;
        let saved: serde_json::Value = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
        let results = saved["chapters"][CHAPTER]["spore_results"][LEVEL].as_str().ok_or("No results saved")?;
        let results: serde_json::Value = serde_json::from_str(results).map_err(|e| e.to_string())?;
        results["items"].as_array().cloned().ok_or_else(|| "No versions saved".into())
    }
}
