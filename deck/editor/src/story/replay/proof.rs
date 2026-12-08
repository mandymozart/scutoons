//! The proof on story scene 25, replayed in the editor (#1183, MASTERS.md section 5, U18): `--gesture story,proof --frames
//! 16` on a fixture of the chapter as a stack left it after the proof (`--story-fixture`): its Blocking slot an instance
//! of "Script to scene", pinned, with three versions – one run of all seven shots, shot 3 run alone with its own line, a
//! designer's upload – and the second picked. The slot's canvas opens; a press on the prompt gives the Inspector its seven
//! lines. Shot: `native-proof-canvas.png`.
use super::{App, ChapterKey, InspectorPress, MouseButton, Pick, CHAPTER};
use crate::show;
use deck_spores::results::story::{driver, pinned};

const SCENE: &str = "story-25";
const REP: &str = "story-25-blocking";
const P_LAST: u64 = 15;
pub(super) const P_SHOT: u64 = 12;

impl App {
    pub(in crate::story) fn replay_story_proof(&mut self, frames: u64) -> Result<(), String> {
        if frames != P_LAST + 1 {
            return Err(format!("--gesture story,proof requires --frames {}", P_LAST + 1));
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
                self.expect_canvas_label("Instance of Script to scene")?;
                let doc = self.story_editor.story.canvas_doc().ok_or("No chapter draft")?;
                let view = driver::view(doc, CHAPTER, SCENE, REP)?;
                if view.shots.len() != 7 || view.versions.len() != 3 || view.picked.as_deref() != Some("result.2") || pinned::pin(doc, SCENE, REP)?.is_none() {
                    return Err(format!("The slot is not as the proof left it: {} shots, {} versions, {:?} picked", view.shots.len(), view.versions.len(), view.picked));
                }
                self.canvas_click(Some("prompt"))?;
            }
            11 => {
                let values = self.beside_values()?;
                let lines: Vec<(Option<&str>, Option<&str>)> = values.names.iter().flat_map(|n| &n.lines).map(|l| (l.part.as_deref(), l.value.as_deref())).collect();
                let third = lines.iter().find(|(part, _)| *part == Some("sb-25-3")).and_then(|(_, value)| *value);
                if lines.len() != 7 || !third.is_some_and(|line| line.starts_with("PLF keeps left of the well")) {
                    return Err(format!("Unexpected lines beside the canvas: {lines:?}"));
                }
            }
            P_LAST => println!("Story proof accepted {CHAPTER} {SCENE}/{REP}: an instance of Script to scene, pinned; seven shots; three versions (all shots, sb-25-3 alone, a designer's upload), the second picked; the prompt's seven lines beside the canvas"),
            _ => {}
        }
        Ok(())
    }

    /// The same path signed in to a server (`--gesture story,proof-live`, no fixture: `--api` and `SCUTOONS_TOKEN`): each
    /// step waits for what the server sends first, then the run stands on the canvas with the Inspector beside it.
    pub(in crate::story) fn replay_story_proof_live(&mut self) -> Result<(), String> {
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        let (step, since) = *LIVE.lock().map_err(|e| e.to_string())?;
        if self.frames < since + 3 {
            return Ok(());
        }
        let tree = |app: &mut Self, pick: Pick| app.story_click(&pick, true, MouseButton::Left).is_ok();
        let done = match step {
            0 => tree(self, Pick::Toon("catpope".into())),
            1 => tree(self, Pick::Season(1)),
            2 => tree(self, Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap())),
            3 => tree(self, Pick::Scene(SCENE.into())),
            4 => tree(self, Pick::Representation(REP.into())),
            5 => self.inspector_click(&InspectorPress::Canvas).is_ok(),
            6 if self.expect_canvas_label("Instance of Script to scene").is_ok() => {
                let doc = self.story_editor.story.canvas_doc().ok_or("No chapter draft")?;
                let view = driver::view(doc, CHAPTER, SCENE, REP)?;
                let pin = pinned::pin(doc, SCENE, REP)?;
                if view.shots.len() != 7 || view.versions.len() < 2 || pin.is_none() {
                    return Err(format!("The slot is not as the pass left it: {} shots, {} versions, pin {pin:?}", view.shots.len(), view.versions.len()));
                }
                println!("Story proof-live: {} versions, {:?} picked, pinned to {pin:?}", view.versions.len(), view.picked);
                self.canvas_click(Some("prompt")).is_ok()
            }
            7 => match self.beside_values() {
                Ok(values) => {
                    let lines = values.names.iter().flat_map(|n| &n.lines).filter(|l| l.part.is_some()).count();
                    if lines != 7 {
                        return Err(format!("{lines} shot lines beside the canvas, not seven"));
                    }
                    println!("Story proof-live accepted {CHAPTER} {SCENE}/{REP} signed in: an instance of Script to scene, pinned; seven shots; the prompt's seven lines beside the canvas");
                    true
                }
                Err(_) => false,
            },
            _ => return Ok(()),
        };
        if done {
            *LIVE.lock().map_err(|e| e.to_string())? = (step + 1, self.frames);
        } else if self.frames > since + LIVE_WAIT {
            return Err(format!("Step {step} waited {LIVE_WAIT} frames for the server"));
        }
        Ok(())
    }
}

/// the live run's step and the frame it began
static LIVE: std::sync::Mutex<(usize, u64)> = std::sync::Mutex::new((0, 0));
const LIVE_WAIT: u64 = 900;
