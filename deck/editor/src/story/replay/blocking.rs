//! Scene 25's blocking signed in to a server (`--gesture story,blocking-live`, no fixture: `--api` and `SCUTOONS_TOKEN`):
//! the Blocking slot's picked version on the stage in the look `SCUTOONS_LOOK` names (previs, detail, ink; none: Blocking), and through the camera of the shot
//! `SCUTOONS_SHOT` names (none: the scene camera). Accepted once its seven cameras, both figures and the set's parts
//! are on the stage.
use super::{mid, App, ChapterKey, MouseButton, Pick, CHAPTER};
use crate::show;
use deck_story::story::SceneLook;
use deck_ui::story_editor::StageAction;

const SCENE: &str = "story-25";
const REP: &str = "story-25-blocking";
const WAIT: u64 = 400;

static STEP: std::sync::Mutex<(usize, u64)> = std::sync::Mutex::new((0, 0));

impl App {
    pub(in crate::story) fn replay_story_blocking_live(&mut self) -> Result<(), String> {
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        let (step, since) = *STEP.lock().map_err(|e| e.to_string())?;
        if self.frames < since + 3 {
            return Ok(());
        }
        let shot = std::env::var("SCUTOONS_SHOT").ok().filter(|s| !s.is_empty());
        let look: deck_story::story::Look = match std::env::var("SCUTOONS_LOOK").as_deref() {
            Ok("previs") => SceneLook::Previs.into(),
            Ok("detail") => SceneLook::Detail.into(),
            Ok("ink") => deck_story::story::Look::parse(deck_story::story::INK).ok_or("Ink's address")?,
            _ => SceneLook::Blocking.into(),
        };
        let tree = |app: &mut Self, pick: Pick| app.story_click(&pick, true, MouseButton::Left).is_ok();
        let press = |app: &mut Self, action: StageAction| {
            let rect = app.story_editor.stage.hits.iter().find(|(_, hit)| *hit == action).map(|(r, _)| *r);
            rect.map(|r| app.replay_story_click(mid(r), MouseButton::Left)).is_some()
        };
        let done = match step {
            0 => tree(self, Pick::Toon("catpope".into())),
            1 => tree(self, Pick::Season(1)),
            2 => tree(self, Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap())),
            3 => tree(self, Pick::Scene(SCENE.into())),
            4 => tree(self, Pick::Representation(REP.into())),
            5 => self.story_editor.stage.scene.cameras().len() == 7 && press(self, StageAction::ViewLook(look.clone())),
            // the camera arrows until it is shown
            6 => match &shot {
                Some(id) if self.story_editor.stage.scene.rendered_shot() == Some(id.as_str()) => true,
                Some(_) => {
                    if (self.frames - since) % 12 == 0 {
                        press(self, StageAction::Next);
                    }
                    false
                }
                None => true,
            },
            7 => {
                let stage = &self.story_editor.stage.scene;
                let rendered = stage.rendered_shot().map(str::to_string);
                if shot.is_some() && rendered != shot {
                    false
                } else {
                    println!("Story blocking-live: {} on the stage, {:?} look, through {:?}; {:?}", self.story_editor.story.stage_scene().unwrap_or("no scene"), stage.rendered_look(), rendered, stage.status());
                    true
                }
            }
            _ => return Ok(()),
        };
        if done {
            *STEP.lock().map_err(|e| e.to_string())? = (step + 1, self.frames);
        } else if self.frames > since + WAIT {
            let stage = &self.story_editor.stage.scene;
            return Err(format!("Step {step} waited {WAIT} frames: {:?} on the stage, {} cameras, {:?}", self.story_editor.story.stage_scene(), stage.cameras().len(), stage.status()));
        }
        Ok(())
    }
}
