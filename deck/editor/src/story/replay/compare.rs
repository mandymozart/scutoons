use super::{mid, App, ChapterKey, MouseButton, Pick, ShotKey, CHAPTER};
use deck_space::story::SceneLook;
use deck_ui::story_editor::{CompareAction, StageAction};

const SCENE: &str = "story-fixture";
const FRONT: &str = "show:matinee";

impl App {
    /// Compare on the looks fixture: two variants at one shot, the second picked, compare left.
    pub(in crate::story) fn replay_story_compare(&mut self, frames: u64) -> Result<(), String> {
        if frames != 60 {
            return Err("The Story compare replay needs 60 frames".into());
        }
        let click = |app: &mut Self, name: &str, of: &dyn Fn(&CompareAction) -> bool| {
            let r = app.story_editor.stage.compare_hit(of).ok_or_else(|| format!("No drawn control to {name}"))?;
            app.replay_story_click(mid(r), MouseButton::Left);
            Ok::<_, String>(())
        };
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(&Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()), true, MouseButton::Left)?,
            5 => self.story_click(&Pick::Scene(SCENE.into()), true, MouseButton::Left)?,
            6 => self.story_click(&Pick::Shots, true, MouseButton::Left)?,
            7 => self.story_click(&Pick::Shot(ShotKey { scene: SCENE.into(), shot: "first".into() }), true, MouseButton::Left)?,
            10 => click(self, "compare", &|a| matches!(a, CompareAction::Show(_)))?,
            12 => {
                // two stills have no look to choose
                let blocking = StageAction::ViewLook(SceneLook::Blocking.into());
                if let Some((r, _)) = self.story_editor.stage.hits.iter().find(|(_, action)| *action == blocking) {
                    self.replay_story_click(mid(*r), MouseButton::Left);
                }
            }
            39 => {
                let host = &self.story_editor;
                let (_, reps) = host.story.comparing(None).ok_or("Story does not compare")?;
                if reps.iter().all(|rep| rep.kind() == "scene") {
                    if host.story.stage_look() != SceneLook::Blocking.into() {
                        return Err(format!("Compare's look did not change: {:?}", host.story.stage_look()));
                    }
                    let [left, right] = host.stage.scene.compared_shots();
                    if left.is_none() || left != right || left.is_some_and(|(shot, _)| shot != "wide") {
                        return Err(format!("Expected both sides on one shot at one time, found {left:?} and {right:?}"));
                    }
                }
                if host.story.saved_fixture().is_some() {
                    return Err("Looking changed the chapter".into());
                }
            }
            40 => click(self, "pick the right side", &|a| matches!(a, CompareAction::Pick { by, side: 1 } if by == FRONT))?,
            41 => {
                let saved = self.story_editor.story.saved_fixture().ok_or("No pick saved")?;
                let fixture: serde_json::Value = serde_json::from_str(&saved).map_err(|why| why.to_string())?;
                let pick = &fixture["chapters"][CHAPTER]["scenes"][0]["picks"][1];
                if pick["by"] != FRONT || pick["rep"] != "alternate" {
                    return Err(format!("Wrong saved pick: {pick}"));
                }
            }
            50 => click(self, "leave", &|a| *a == CompareAction::Leave)?,
            51 => {
                if self.story_editor.story.comparing(None).is_some() {
                    return Err("Compare is still open".into());
                }
                println!("Story compare accepted {CHAPTER} {SCENE}: both variants at one shot, the pick saved, the stage back");
            }
            _ => {}
        }
        Ok(())
    }
}
