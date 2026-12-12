//! The loop warning's marker on the canvas (#1197 unit 3): `--gesture story,loop-marker --frames 14` on
//! `deck/ui/src/story_editor/fixtures/loop-marker.json` (`--story-fixture`), night or day (`--theme`). Story scene 25's video
//! slot holds its own canvas – a copy of "Scene to video" – with a listener of the slot's own failed runs, still
//! unwired. A wire drawn from the listener's Events outlet to Render's Start inlet closes a loop of one: the status line
//! says it and the canvas marks that wire where the event would come back (the warning's colour and a ring at the
//! inlet). The change goes through – a hint, never a refusal. `native-loop-before.png` is the canvas before the wire;
//! the run's own screenshot (its last frame) is the wire marked.
use super::{App, ChapterKey, InspectorPress, MouseButton, Pick, CHAPTER};
use crate::show;

const SCENE: &str = "story-25";
const REP: &str = "render";
const LEVEL: &str = "story-25/render";
const LISTENER: &str = "again";
const L_LAST: u64 = 13;
/// the picture of the canvas before the wire closed the loop
pub(super) const L_BEFORE_SHOT: u64 = 9;

impl App {
    pub(in crate::story) fn replay_story_loop_marker(&mut self, frames: u64) -> Result<(), String> {
        if frames != L_LAST + 1 {
            return Err(format!("--gesture story,loop-marker requires --frames {}", L_LAST + 1));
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
            6 => self.story_click(&Pick::Representation(REP.into()), true, MouseButton::Left)?,
            7 => self.inspector_click(&InspectorPress::Canvas)?,
            9 => {
                // the picture before the wire: the canvas open, its listener drawn, nothing marked yet
                if !self.story_editor.canvas.marked().is_empty() {
                    return Err("The canvas is marked before any wire closes a loop".into());
                }
                let at = self.story_editor.canvas.pin_on(LISTENER, "events", true)
                    .ok_or("The listener's Events outlet is not drawn on the canvas")?;
                self.pointer(at.0, at.1);
                self.press();
                if !self.story_editor.canvas.held() {
                    return Err("The wire from the listener's Events outlet is not held".into());
                }
            }
            10 => {
                let at = self.story_editor.canvas.pin_on("render", "start", false)
                    .ok_or("Render's Start inlet is not drawn on the canvas")?;
                self.pointer(at.0, at.1);
            }
            11 => {
                let at = self.story_editor.canvas.pin_on("render", "start", false)
                    .ok_or("Render's Start inlet is not drawn on the canvas")?;
                self.pointer(at.0, at.1);
                self.story_timeline_input(deck_kit::editor::timeline::Event::Release);
                self.release();
            }
            12 => {
                let status = self.story_editor.story.status.clone().unwrap_or_default();
                if !status.starts_with("this would close a loop: ") || !status.contains(LEVEL) {
                    return Err(format!("The loop is not said in the status line: {status:?}"));
                }
                let marked = self.story_editor.canvas.marked().to_vec();
                if marked.is_empty() {
                    return Err("The wire that closes the loop is not marked on the canvas".into());
                }
                let drawn = self.story_editor.canvas.host.drawn.as_ref().ok_or("No canvas drawn")?;
                for id in &marked {
                    let thread = drawn.weave.threads.iter().find(|thread| &thread.id == id)
                        .ok_or_else(|| format!("The marked wire {id} is not on the canvas"))?;
                    if thread.to.spore != "render" || thread.to.port != "start" {
                        return Err(format!("The marked wire {id} does not end at Render's Start: {:?} > {:?}", thread.from, thread.to));
                    }
                }
                println!("Story loop marker accepted {CHAPTER} {LEVEL}: a wire from the listener's Events outlet to Render's Start inlet closed a loop of one; the change went through, the status line says {status:?}, and the canvas marks the wire(s) {} where the event would come back", marked.join(", "));
            }
            _ => {}
        }
        Ok(())
    }
}
