use super::{post, Space};
use crate::{quality::Rung, story::SceneLook};

/// The decisions shared by the GPU and the headless deck. The chain is already
/// restricted to the passes carried by this build and requested by the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub clay: bool,
    pub clips: bool,
    pub fog: bool,
    pub glow: bool,
    pub lights: usize,
    pub shaders: bool,
    pub post: post::Plan,
}

impl Space {
    pub(crate) fn clay_light(&self) -> ClayLight {
        let shot = self
            .light_camera
            .as_deref()
            .or(self.dop.current.as_deref())
            .and_then(|id| self.dop.camera.shot(id))
            .or_else(|| self.dop.camera.opening());
        ClayLight::from_shot(
            self.shot_light
                .as_ref()
                .or_else(|| shot.and_then(|s| s.light.as_ref())),
            shot.map_or(0.0, |s| s.yaw.to_radians()),
        )
    }

    pub fn render_plan(&self, quality: Rung) -> Plan {
        let plain = Plan {
            clay: false,
            clips: true,
            fog: true,
            glow: false,
            lights: 0,
            shaders: false,
            post: post::Plan::default(),
        };
        match self.scene_look {
            SceneLook::Blocking => Plan {
                clay: true,
                clips: false,
                fog: false,
                ..plain
            },
            SceneLook::Previs => plain,
            SceneLook::Detail => Plan {
                glow: true,
                lights: quality.lights.min(crate::quality::MAX_LIGHTS),
                shaders: true,
                post: self
                    .post
                    .plan_quality(&self.post_knobs, quality.bloom, quality.fxaa),
                ..plain
            },
        }
    }
}

/// The shot light in the camera's horizontal frame. The story migration kept
/// these fields on the chapter shot, including on already migrated drafts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClayLight {
    pub key: [f32; 4],
    pub rim: [f32; 4],
}

impl ClayLight {
    pub fn from_shot(light: Option<&serde_json::Value>, yaw: f32) -> Self {
        let word = |field: &str| light.and_then(|l| l.get(field)).and_then(|v| v.as_str());
        let number = |field: &str| {
            light
                .and_then(|l| l.get(field))
                .and_then(|v| v.as_f64())
                .map(|v| v as f32)
        };
        let key = word("key");
        let azimuth = number("azimuth").unwrap_or(match key {
            Some("back") => 180.0,
            Some("right" | "top-right" | "bottom-right") => 90.0,
            Some("front") => 0.0,
            Some("left" | "top-left" | "bottom-left") => -90.0,
            _ => -45.0,
        });
        let elevation = number("elevation").unwrap_or(match (key, word("height")) {
            (Some("top"), _) => 90.0,
            (Some("bottom"), _) => -90.0,
            (_, Some("below")) => -25.0,
            (_, Some("low")) => 9.0,
            (_, Some("eye")) => 22.0,
            (_, Some("high")) => 50.0,
            (_, Some("overhead")) => 84.0,
            _ => 30.0,
        });
        let (a, b) = (yaw + azimuth.to_radians()).sin_cos();
        let (s, c) = elevation.to_radians().sin_cos();
        let dark = word("source") == Some("none");
        let rim =
            dark || key == Some("back") || light.and_then(|l| l["rim"].as_bool()) == Some(true);
        let soft = number("soft").unwrap_or(0.5).clamp(0.0, 1.0);
        let (y, z) = yaw.sin_cos();
        Self {
            key: [a * c, s, b * c, if dark { 0.0 } else { 1.0 }],
            rim: [
                if rim { -y } else { 0.0 },
                if rim { 0.3 } else { 0.0 },
                if rim { -z } else { 0.0 },
                soft,
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        graph::{Graph, Kind},
        pick_play::Picked,
        scene_document::SceneDocument,
        scene_resolve::{core_rigs, no_sets, resolve},
        space::{portrait::Portraits, values::Table},
        tempo::Now,
    };

    #[test]
    fn stored_look_holds_the_clip_clock_while_the_shot_keys_play() {
        let v: serde_json::Value = serde_json::from_str(include_str!(
            "../../../ui/src/story_editor/fixtures/looks.json"
        ))
        .unwrap();
        let chapter = v["chapters"]["chapter:catpope:3"].to_string();
        let pick = Picked::read(&chapter, "show:rehearsal", "blocking").unwrap();
        let doc =
            SceneDocument::from_value(v["scenes"][pick.reference.to_string()].clone()).unwrap();
        let mut scene = resolve(&doc, &Default::default(), true, &core_rigs, &no_sets)
            .unwrap()
            .scene;
        pick.apply(&mut scene);
        let graph = Graph::build(&scene).unwrap();
        let mut space = Space::new(
            &graph,
            graph.first(Kind::Space).unwrap(),
            &scene.being,
            std::path::Path::new(""),
            Portraits::manual(),
        );
        space.set_scene(&scene);
        space.look_through_shot("wide");
        let mut controls = Table::new(&graph);
        space.update(0.1, 1.0, &mut controls, &Now::default(), &|_, _| 0.0);
        assert_eq!(space.clip_time, 0.0);
        assert!((space.shot_view("wide").unwrap().distance - 4.5).abs() < 1e-4);
        let light = &scene.camera.as_ref().unwrap().shot("wide").unwrap().light;
        assert_eq!(light.as_ref().unwrap()["azimuth"], -80);
        space.scene_look = SceneLook::Previs;
        space.update(0.1, 1.5, &mut controls, &Now::default(), &|_, _| 0.0);
        assert_eq!(space.clip_time, 1.5);
        space.scene_look = SceneLook::Blocking;
        space.update(0.1, 2.0, &mut controls, &Now::default(), &|_, _| 0.0);
        assert_eq!(space.clip_time, 1.5);
        assert!((space.shot_view("wide").unwrap().distance - 5.0).abs() < 1e-4);
    }
}
