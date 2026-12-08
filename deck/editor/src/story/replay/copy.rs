//! An instance turned copy, replayed (MASTERS.md rule 7): `--gesture story,copy --frames 22` on
//! `deck/ui/src/story_editor/fixtures/canvas.json` (`--story-fixture`), night or day (`--theme`). The video slot `render`
//! of story scene 25 holds an instance of the master "Scene to video"; its canvas opens from the Inspector and the head
//! says "Instance of …" clear of its controls. A right click on the master's canon prompt offers Remove; chosen, the
//! canvas is a copy named after its slot, without that prompt, and the master keeps it. Shots:
//! `native-copy-instance.png` and `native-copy-made.png`.
use super::{mid, App, ChapterKey, InspectorPress, MouseButton, Pick, CHAPTER};
use crate::show;
use deck_spores::results::story as result_story;

const SCENE: &str = "story-25";
const REP: &str = "render";
const TAKEN_OUT: &str = "canon-prompt";
const K_LAST: u64 = 21;
pub(super) const K_INSTANCE_SHOT: u64 = 11;
pub(super) const K_COPY_SHOT: u64 = 18;

impl App {
    pub(in crate::story) fn replay_story_copy(&mut self, frames: u64) -> Result<(), String> {
        if frames != K_LAST + 1 {
            return Err(format!("--gesture story,copy requires --frames {}", K_LAST + 1));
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
            K_INSTANCE_SHOT => self.expect_canvas_label("Instance of Scene to video")?,
            12 => {
                let at = self.story_editor.canvas.point_on(Some(TAKEN_OUT)).ok_or("The master's canon prompt is not drawn")?;
                self.replay_story_click(at, MouseButton::Right);
            }
            14 => {
                let rows = self.story_editor.canvas.menu_rows();
                let labels: Vec<&str> = rows.iter().map(|(_, label)| label.as_str()).collect();
                if labels != ["Remove"] {
                    return Err(format!("Unexpected rows on a master's spore of an instance: {labels:?}"));
                }
                self.replay_story_click(mid(rows[0].0), MouseButton::Left);
            }
            K_COPY_SHOT => self.expect_canvas_label("copy of Scene to video")?,
            K_LAST => {
                let doc = self.story_editor.story.canvas_doc().ok_or("No chapter draft")?;
                let copy = result_story::canvas(doc, SCENE, REP).ok_or("The slot lost its canvas")?;
                let holds = |canvas: &str| {
                    let stored = result_story::canvas_doc(doc, canvas)?.ok_or_else(|| format!("{canvas} is not stored"))?;
                    Ok::<_, String>(stored.spores.iter().any(|spore| spore.id == TAKEN_OUT))
                };
                let master = result_story::canvas_doc(doc, copy)?.and_then(|stored| stored.clone_of).ok_or("The copy has no note of its master")?;
                if holds(copy)? || !holds(&master.canvas)? {
                    return Err("The canon prompt left the master instead of the copy".into());
                }
                println!("Story copy accepted {CHAPTER} {SCENE}/{REP}: taking the master's {TAKEN_OUT} out on the instance made {copy}, a copy of {} v{}; the master keeps its spore", master.name, master.version);
            }
            _ => {}
        }
        Ok(())
    }

    /// what the canvas's head says of the use starts with `want`
    pub(super) fn expect_canvas_label(&self, want: &str) -> Result<(), String> {
        match self.story_editor.canvas.label() {
            Some(label) if label.starts_with(want) => Ok(()),
            other => Err(format!("The canvas's head says {other:?}, not {want:?}")),
        }
    }
}
