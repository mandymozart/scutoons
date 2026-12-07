//! A sequence step as it goes to the scene loader on any deck.
use crate::{
    published::SceneRef,
    scene::Scene,
    story::{Representation, SceneLook, StoryChapter, StoryScene},
};
use deck_sequence::{containers::chapter_address, ScenePick, Sequence};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone)]
pub struct Picked {
    pub reference: SceneRef,
    pub look: crate::story::SceneLook,
    /// the story scene's lights (light id → its value), inherited by the scene's camera
    pub lights: Vec<(String, Value)>,
}

/// What a storyfront's pick of a story scene plays (#1106): the scene it names in the pick's look, or the script's
/// text as it stands in the representation.
pub enum Front {
    Scene(Picked),
    /// a script representation: its own text by locale (the script it references is not read here)
    Script(BTreeMap<String, String>),
    /// a representation of another kind: its id (a deck has no player for it yet)
    Other(String),
}

impl Picked {
    pub fn read(chapter: &str, by: &str, rep: &str) -> Result<Self, String> {
        let doc = serde_json::from_str(chapter).map_err(|why| format!("Chapter: {why}"))?;
        let chapter = StoryChapter::read(&doc).map_err(|why| why.join("\n"))?;
        Self::of(&chapter, by, rep)
    }

    pub fn of(chapter: &StoryChapter, by: &str, rep: &str) -> Result<Self, String> {
        let sequence = Sequence::of_picks(chapter_address(chapter), chapter, by);
        let step = sequence
            .index(rep)
            .and_then(|i| sequence.steps.get(i))
            .ok_or_else(|| format!("{by} has no pick of {rep}"))?;
        let picture = step
            .picture
            .as_ref()
            .ok_or_else(|| format!("{rep} is not a scene pick"))?;
        let scene = chapter
            .scenes
            .iter()
            .find(|s| Some(&s.id) == step.scene.as_ref())
            .ok_or("The picked story scene is unavailable")?;
        Self::new(picture, scene)
    }

    pub fn new(picture: &ScenePick, story: &StoryScene) -> Result<Self, String> {
        let reference =
            SceneRef::parse(&picture.reference).ok_or("A scene pick needs a scene reference")??;
        let lights = crate::scene_camera::story_lights(story)
            .map(|(id, light)| (id.to_owned(), light.clone()))
            .collect();
        Ok(Self {
            reference,
            look: picture.look,
            lights,
        })
    }

    /// #1106: the pick as the wire carries it (protocol `StoryPick`): the look and the story lights, to apply to the
    /// scene `reference` the conductor resolved.
    pub fn drawn(reference: SceneRef, look: SceneLook, lights: Vec<(String, Value)>) -> Self {
        Self { reference, look, lights }
    }

    /// #1106: what a cell's pick plays – `scene_or_rep` is the story scene's id or one of its representations'
    /// (`chapter:<n>.<id>` without the `chapter:<n>.`). The story scene's pick for `by` names the representation; it
    /// picked none: its canon. A scene rep plays in the pick's look (the canon's own when the rep is the canon or the
    /// pick carries none), a script rep as its text.
    pub fn of_front(chapter: &StoryChapter, by: &str, scene_or_rep: &str) -> Result<Front, String> {
        let scene = chapter
            .scenes
            .iter()
            .find(|s| s.id == scene_or_rep)
            .or_else(|| chapter.scenes.iter().find(|s| s.representations.iter().any(|r| r.id() == scene_or_rep)))
            .ok_or_else(|| format!("{scene_or_rep} is no story scene or representation of this chapter"))?;
        // the rep the storyfront picked; it picked none of this scene: the canon, or the named rep itself
        let rep = if scene.id == scene_or_rep {
            scene.picks.iter().find(|p| p.by == by).map_or_else(|| scene.canon.clone(), |p| p.rep.clone())
        } else {
            scene_or_rep.to_string()
        };
        let rep = scene
            .representations
            .iter()
            .find(|r| r.id() == rep)
            .ok_or_else(|| format!("{by} picks {rep:?} of {scene_or_rep}, which this story scene does not hold"))?;
        match rep {
            Representation::Scene { reference, .. } => {
                let look = scene.picks.iter().find(|p| p.by == by && p.rep == rep.id()).and_then(|p| p.look).unwrap_or_default();
                let picture = ScenePick { reference: reference.clone(), look };
                Ok(Front::Scene(Self::new(&picture, scene)?))
            }
            Representation::Script { text, .. } => Ok(Front::Script(text.clone())),
            other => Ok(Front::Other(other.id().to_string())),
        }
    }

    pub fn apply(&self, scene: &mut Scene) {
        self.apply_stage(&mut scene.stage, scene.camera.as_mut());
    }

    pub fn apply_stage(
        &self,
        stage: &mut crate::scene::StageSettings,
        camera: Option<&mut crate::scene_camera::SceneCamera>,
    ) {
        stage.pick_look = Some(self.look);
        if let Some(camera) = camera {
            camera.inherit_lights(self.lights.iter().map(|(id, l)| (id.as_str(), l)));
        }
    }

    pub fn apply_text(&self, text: &str) -> Result<String, String> {
        let mut scene = Scene::parse(text).map_err(|why| why.to_string())?;
        self.apply(&mut scene);
        toml::to_string(&scene).map_err(|why| why.to_string())
    }
}
