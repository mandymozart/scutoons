//! The canvas tab, the review of a newer master version and New master, replayed (#1180, U17, U8): `--gesture
//! story,masters --frames 40` on `deck/ui/src/story_editor/fixtures/masters.json` (`--story-fixture`), night or day
//! (`--theme`). The video slot `render` of story scene 25 is an instance of "Scene to video" pinned to v4; the fixture's
//! catalog has v5. The tab opens its menu; "New version" opens the review beside the canvas: the prompt's text taken, the
//! taken-out canon prompt kept, the rest taken, and the pin moves. Then New master in a bundle makes the canvas its first
//! instance. Shots: `native-masters-tab.png`, `native-masters-review.png` and `native-masters-new.png`.
use super::{mid, App, ChapterKey, InspectorPress, MouseButton, Pick, CHAPTER};
use crate::show;
use deck_spores::results::story as result_story;
use winit::keyboard::{Key, NamedKey};

const SCENE: &str = "story-25";
const REP: &str = "render";
const NEWEST: &str = "00000000000000a5";
const M_LAST: u64 = 39;
pub(super) const M_TAB_SHOT: u64 = 13;
pub(super) const M_REVIEW_SHOT: u64 = 22;
pub(super) const M_PROMPT_SHOT: u64 = 34;

impl App {
    pub(in crate::story) fn replay_story_masters(&mut self, frames: u64) -> Result<(), String> {
        if frames != M_LAST + 1 {
            return Err(format!("--gesture story,masters requires --frames {}", M_LAST + 1));
        }
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        let at = |path: &[&str]| path.iter().map(|part| part.to_string()).collect::<Vec<_>>();
        let text = at(&["spores", "prompt", "interface", "items", "prompt", "text"]);
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(&Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()), true, MouseButton::Left)?,
            5 => self.story_click(&Pick::Scene(SCENE.into()), true, MouseButton::Left)?,
            6 => self.story_click(&Pick::Representation(REP.into()), true, MouseButton::Left)?,
            7 => self.inspector_click(&InspectorPress::Canvas)?,
            10 | 29 => {
                let tab = self.story_editor.canvas.tab_button().ok_or("The canvas has no tab")?;
                self.replay_story_click(mid(tab), MouseButton::Left);
            }
            M_TAB_SHOT => self.tab_rows(&["Instance, follows its master", "Copy, its own from here on", "New master in Cat Pope noir", "New master in Animatic, rough"])?,
            14 => {
                let row = self.story_editor.canvas.menu_rows()[0].0;
                self.replay_story_click(mid(row), MouseButton::Left);
            }
            16 => {
                self.expect_canvas_label("Instance of Scene to video")?;
                let newer = self.story_editor.canvas.newer_button().ok_or("The head does not say that a newer version exists")?;
                self.replay_story_click(mid(newer), MouseButton::Left);
            }
            18 => {
                let review = self.story_editor.story.canvas_inspector().and_then(|view| view.review).ok_or("No review beside the canvas")?;
                if (review.waiting.len(), review.not_taken.len(), review.taken.len()) != (4, 0, 0) || review.base != "Scene to video v5" {
                    return Err(format!("Unexpected review: {review:?}"));
                }
                self.inspector_click(&InspectorPress::ReviewPick(text))?;
            }
            23 => self.inspector_click(&InspectorPress::ReviewAnswer { at: text, take: true })?,
            25 => self.inspector_click(&InspectorPress::ReviewAnswer { at: at(&["spores", "canon-prompt"]), take: false })?,
            27 => {
                let review = self.story_editor.story.canvas_inspector().and_then(|view| view.review).ok_or("The review closed early")?;
                if (review.waiting.len(), review.not_taken.len(), review.taken.len()) != (2, 1, 1) {
                    return Err(format!("The answers did not land: {review:?}"));
                }
                self.inspector_click(&InspectorPress::ReviewTakeAll)?;
            }
            28 => {
                let doc = self.story_editor.story.canvas_doc().ok_or("No chapter draft")?;
                let pin = result_story::pinned::pin(doc, SCENE, REP)?.ok_or("The slot lost its pin")?;
                let read = result_story::use_canvas(doc, SCENE, REP)?.ok_or("The slot lost its canvas")?;
                let has = |id: &str| read.spores.iter().any(|spore| spore.id == id);
                if pin.version != NEWEST || !has("canon-prompt") || !has("second-take") || !read.variables.is_empty() {
                    return Err(format!("The review did not close as answered: {pin:?}, {:?}", self.story_editor.story.status));
                }
                if self.story_editor.canvas.newer_button().is_some() {
                    return Err("On the newest version the head still offers one".into());
                }
            }
            31 => {
                self.tab_rows(&["Instance, follows its master", "Copy, its own from here on", "New master in Cat Pope noir", "New master in Animatic, rough"])?;
                let row = self.story_editor.canvas.menu_rows()[2].0;
                self.replay_story_click(mid(row), MouseButton::Left);
            }
            36 => {
                let prompt = self.scene_prompt.as_mut().ok_or("New master did not ask for its name")?;
                let outcome = prompt.key(Key::Named(NamedKey::Enter), None, false, false);
                self.scene_prompt_done(outcome);
            }
            M_LAST => {
                self.expect_canvas_label("Instance of Scene to video 2")?;
                let doc = self.story_editor.story.canvas_doc().ok_or("No chapter draft")?;
                if result_story::canvas(doc, SCENE, REP) != Some("generator:scene-to-video-2") || result_story::pinned::pin(doc, SCENE, REP)?.is_some() {
                    return Err(format!("The canvas is not the new master's first instance: {:?}", self.story_editor.story.status));
                }
                println!("Story masters accepted {CHAPTER} {SCENE}/{REP}: the tab's menu, v5 reviewed with the text taken and the canon prompt kept, the pin moved, and a new master in Cat Pope noir with this canvas as its first instance");
            }
            _ => {}
        }
        Ok(())
    }

    fn tab_rows(&self, want: &[&str]) -> Result<(), String> {
        let rows: Vec<String> = self.story_editor.canvas.menu_rows().into_iter().map(|(_, label)| label).collect();
        if rows != want {
            return Err(format!("The tab's menu reads {rows:?}"));
        }
        Ok(())
    }
}
