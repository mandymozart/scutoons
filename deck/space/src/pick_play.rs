//! A sequence step as it goes to the scene loader on any deck.
use crate::{
    published::SceneRef,
    scene::Scene,
    story::{StoryChapter, StoryScene},
};
use deck_sequence::{containers::chapter_address, ScenePick, Sequence};
use serde_json::Value;

#[derive(Clone)]
pub struct Picked {
    pub reference: SceneRef,
    pub look: crate::story::SceneLook,
    lights: Vec<(String, Value)>,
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
