//! The Stop control on a running loop's card, replayed (#1198 unit 3): `--gesture story,loop --frames 17` on
//! `deck/ui/src/story_editor/fixtures/loops.json` (`--story-fixture`). Story scene 25's blocking is an instance of
//! "Script to scene" whose chain runs through a loop spore of three rounds, seeded running at round 2: the card reads
//! "round 2 of 3" and offers Stop. Pressed, the core stops the loop; the card then reads "stopped by hand after 2
//! rounds" with no Stop left.
use super::{App, ChapterKey, InspectorPress, MouseButton, Pick, CHAPTER, INSIDE, SCENE};
use crate::show;
use deck_kit::base::draw::Rect;
use deck_spores::Hit;
use protocol::spore_network::Control;

const LEVEL: &str = "story-25/blocking";
const L_LAST: u64 = 16;
/// the picture: the running loop's card, its Stop still on it
pub(super) const K_SHOT: u64 = 13;

impl App {
    pub(in crate::story) fn replay_story_loop(&mut self, frames: u64) -> Result<(), String> {
        if frames != L_LAST + 1 {
            return Err(format!("--gesture story,loop requires --frames {}", L_LAST + 1));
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
            // the loop's card near enough to read
            10 => {
                let at = self.story_editor.canvas.point_on(Some("around")).ok_or("No drawn loop card")?;
                for _ in 0..4 {
                    self.story_editor.canvas.wheel(at, (0.0, 1.0));
                }
            }
            12 => {
                let detail = self.story_editor.canvas.node_detail("around").unwrap_or_default().to_string();
                if detail != "round 2 of 3" {
                    return Err(format!("The loop's card reads {detail:?}, not the round it runs"));
                }
                if self.loop_stop().is_none() {
                    return Err("The running loop's card does not offer Stop".into());
                }
            }
            K_SHOT => {}
            14 => {
                let row = self.loop_stop().ok_or("No drawn Stop on the loop's card")?;
                self.replay_story_click(super::mid(row), MouseButton::Left);
            }
            15 => {
                if self.story_editor.canvas.node_detail("around") != Some("stopped by hand after 2 rounds") {
                    return Err(format!("The stopped loop's card does not say how far it got: {:?}", self.story_editor.canvas.node_detail("around")));
                }
                if self.loop_stop().is_some() {
                    return Err("A stopped loop still offers Stop".into());
                }
                let saved: serde_json::Value = serde_json::from_str(&self.story_editor.story.saved_fixture().ok_or("No chapter draft saved")?)
                    .map_err(|e| e.to_string())?;
                let results = saved["chapters"][CHAPTER]["spore_results"][LEVEL].as_str().ok_or("No results saved")?;
                let results: serde_json::Value = serde_json::from_str(results).map_err(|e| e.to_string())?;
                let run = &results["loops"][0];
                if run["spore"] != "around" || run["phase"] != "stopped" || run["round"] != 2 {
                    return Err(format!("The core did not stop the loop by hand: {results}"));
                }
            }
            L_LAST => println!("Story loop accepted {CHAPTER} {LEVEL}: the running loop's card read \"round 2 of 3\" and offered Stop; the press stopped it in the core and the card then read \"stopped by hand after 2 rounds\" with no Stop left"),
            _ => {}
        }
        Ok(())
    }

    /// The Stop row drawn on the loop spore's card ("around"), not the by-hand card's choice rows.
    fn loop_stop(&self) -> Option<Rect> {
        let canvas = &self.story_editor.canvas;
        let node = canvas.host.drawn.as_ref()?.graph.nodes.iter().position(|node| node.id == "around")?;
        canvas
            .host
            .hits
            .iter()
            .find(|(_, hit)| matches!(hit, Hit::Control(index, _, Control::Button) if *index == node))
            .map(|(r, _)| *r)
    }
}
