use super::{mid, App, ChapterKey, MouseButton, Pick, CHAPTER};
use deck_space::story::SceneLook::{Blocking, Detail, Previs};
use deck_ui::story_editor::StageAction;

impl App {
    pub(in crate::story) fn replay_story_looks(&mut self, frames: u64) -> Result<(), String> {
        if frames != 60 {
            return Err("The Story looks replay needs 60 frames".into());
        }
        let click = |app: &mut Self, action: StageAction| {
            let stage = &app.story_editor.stage;
            let (r, _) = stage
                .hits
                .iter()
                .chain(&stage.look_hits)
                .find(|(_, a)| a == &action)
                .ok_or_else(|| format!("No drawn control for {action:?}"))?;
            app.replay_story_click(mid(*r), MouseButton::Left);
            Ok::<_, String>(())
        };
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(
                &Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()),
                true,
                MouseButton::Left,
            )?,
            5 => self.story_click(
                &Pick::Scene("story-fixture".into()),
                true,
                MouseButton::Left,
            )?,
            6 => self.story_click(
                &Pick::Representation("blocking".into()),
                true,
                MouseButton::Left,
            )?,
            8 => click(self, StageAction::OpenPick("show:rehearsal".into()))?,
            30 => click(self, StageAction::ViewLook(Previs))?,
            40 => click(self, StageAction::ViewLook(Detail))?,
            29 | 39 | 49 => {
                let look = match self.frames {
                    29 => Blocking,
                    39 => Previs,
                    _ => Detail,
                };
                let host = &self.story_editor;
                if host.stage.scene.rendered_look() != Some(look)
                    || host.story.saved_fixture().is_some()
                {
                    return Err(format!(
                        "Expected {look:?} from the renderer with the chapter untouched"
                    ));
                }
            }
            50 => click(self, StageAction::PickLook("show:matinee".into(), Detail))?,
            51 => {
                let saved = self
                    .story_editor
                    .story
                    .saved_fixture()
                    .ok_or("No pick saved")?;
                let fixture: serde_json::Value =
                    serde_json::from_str(&saved).map_err(|why| why.to_string())?;
                if fixture["chapters"][CHAPTER]["scenes"][0]["picks"][1]["look"] != "detail" {
                    return Err("Wrong saved pick".into());
                }
            }
            _ => {}
        }
        Ok(())
    }
}
