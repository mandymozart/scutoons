use super::{mid, App, ChapterKey, MouseButton, Pick, CHAPTER};
use deck_space::story::SceneLook::{Blocking, Detail, Previs};
use deck_ui::story_editor::StageAction;

fn ink() -> deck_space::story::Look {
    deck_space::story::Look::parse(deck_space::story::INK).expect("Ink's address")
}

impl App {
    pub(in crate::story) fn replay_story_looks(&mut self, frames: u64) -> Result<(), String> {
        if frames != 70 {
            return Err("The Story looks replay needs 70 frames".into());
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
            30 => click(self, StageAction::ViewLook(Previs.into()))?,
            40 => click(self, StageAction::ViewLook(Detail.into()))?,
            29 | 39 | 49 => {
                let look = match self.frames {
                    29 => Blocking,
                    39 => Previs,
                    _ => Detail,
                };
                let host = &self.story_editor;
                if host.stage.scene.rendered_look() != Some(look.into())
                    || host.story.saved_fixture().is_some()
                {
                    return Err(format!(
                        "Expected {look:?} from the renderer with the chapter untouched"
                    ));
                }
            }
            50 => click(self, StageAction::PickLook("show:matinee".into(), Detail.into()))?,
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
            // the fourth pill: Ink from the Library, drawn from the scene's passes
            55 => click(self, StageAction::ViewLook(ink()))?,
            69 => {
                let host = &self.story_editor;
                let stage = &host.stage.scene;
                if stage.status().is_some() || stage.rendered_look() != Some(ink()) {
                    return Err(format!("Expected Ink from the renderer, found {:?}: {:?}", stage.rendered_look(), stage.status()));
                }
            }
            _ => {}
        }
        Ok(())
    }
}
