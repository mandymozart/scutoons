use super::{post, Space};
use crate::{quality::Rung, scene_camera::ShotDef, story::SceneLook};

/// The decisions shared by the GPU and the headless deck. The chain is already
/// restricted to the passes carried by this build and requested by the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub clay: bool,
    pub clips: bool,
    pub fog: bool,
    pub glow: bool,
    pub lights: usize,
    /// the core's own key lights the frame: no light object lights the shot (a light object switches it off)
    pub key: bool,
    pub shaders: bool,
    pub post: post::Plan,
    /// the scene's passes for a look's picture module (look.rs `Pass`, space/prepass.rs); none of the built-in three
    pub passes: bool,
}

impl Space {
    /// the camera shot the view is lit for: the one looked through, else the director's, else the opening shot
    fn lit_shot(&self) -> Option<&ShotDef> {
        self.light_camera
            .as_deref()
            .or(self.dop.current.as_deref())
            .and_then(|id| self.dop.camera.shot(id))
            .or_else(|| self.dop.camera.opening())
    }

    /// a move between two shots on its way, unless the view is lit for another shot: the shot it left, the one it
    /// goes to and the share of the way
    fn lit_between(&self) -> Option<(&ShotDef, &ShotDef, f32)> {
        let (from, to, u) = self.dop.lit_shots()?;
        if self.light_camera.as_deref().is_some_and(|c| c != to) {
            return None;
        }
        Some((self.dop.camera.shot(from)?, self.dop.camera.shot(to)?, u))
    }

    /// the light parts lighting the view: the lit shot's, or both shots' on a move between them, each by its share
    pub(super) fn shot_lights(&self) -> impl Iterator<Item = (glam::Vec3, [f32; 3], Option<f32>)> + '_ {
        match self.lit_between() {
            Some((from, to, u)) => self.part_lights_between(Some(&from.id), Some(&to.id), u),
            None => {
                let shot = self.lit_shot().map(|s| s.id.as_str());
                self.part_lights_between(shot, shot, 1.0)
            }
        }
    }

    /// A scene without a light is lit by the core's own key, in every look and on every host; the first light object
    /// lighting the shot switches it off.
    pub fn core_key(&self) -> bool {
        self.shot_lights().next().is_none()
    }

    /// The blocking clay's key and rim, from the scene's light objects: the first light lighting the shot is the key,
    /// the second the rim; the key's softness the fill. A shot no light lights takes the core's own key. On a move
    /// between two shots the light goes over from the one to the other with the camera; a cut switches it.
    pub(crate) fn clay_light(&self) -> ClayLight {
        match self.lit_between() {
            Some((from, to, u)) => self.clay_for(Some(from)).toward(self.clay_for(Some(to)), u),
            None => self.clay_for(self.lit_shot()),
        }
    }

    fn clay_for(&self, shot: Option<&ShotDef>) -> ClayLight {
        let mut lights = self.part_lights_for(shot.map(|s| s.id.as_str()));
        match lights.next() {
            Some(key) => ClayLight::from_parts(key, lights.next()),
            None => ClayLight::plain(shot.map_or(0.0, |s| s.yaw.to_radians())),
        }
    }

    pub fn render_plan(&self, quality: Rung) -> Plan {
        let plain = Plan {
            clay: false,
            clips: true,
            fog: true,
            glow: false,
            lights: 0,
            key: self.core_key(),
            shaders: false,
            post: post::Plan::default(),
            passes: false,
        };
        // Ink: the scene in the clay of its own light objects into the lit pass (where the key reaches), the clips
        // playing, then the passes and the picture module (space/ink.rs); no glow, no shader nodes, no post
        if self.ink.is_some() {
            return Plan { clay: true, fog: false, passes: true, ..plain };
        }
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

/// The blocking clay's light: the key (xyz toward the light, w its strength) and the rim (xyz toward it times its
/// strength, w the fill).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClayLight {
    pub key: [f32; 4],
    pub rim: [f32; 4],
}

/// a light part as the clay reads it: the direction toward it, its colour times its intensity, its softness
type PartLight = (glam::Vec3, [f32; 3], Option<f32>);

fn strength(rgb: [f32; 3]) -> f32 {
    rgb.into_iter().fold(0.0, f32::max)
}

impl ClayLight {
    /// the core's own key where no light object lights the shot, the same in every look: 45° left of the camera (`yaw`,
    /// rad) and 30° up, no rim, half soft
    pub fn plain(yaw: f32) -> Self {
        let (a, b) = (yaw - 45f32.to_radians()).sin_cos();
        let (s, c) = 30f32.to_radians().sin_cos();
        Self { key: [a * c, s, b * c, 1.0], rim: [0.0, 0.0, 0.0, 0.5] }
    }

    /// the key and the rim from light objects (their brightest channel is their strength)
    pub fn from_parts(key: PartLight, rim: Option<PartLight>) -> Self {
        let (k, rgb, soft) = key;
        let r = rim.map_or(glam::Vec3::ZERO, |(dir, rgb, _)| dir * strength(rgb));
        Self { key: [k.x, k.y, k.z, strength(rgb)], rim: [r.x, r.y, r.z, soft.unwrap_or(0.5).clamp(0.0, 1.0)] }
    }

    /// the light `u` (0..1) of the way from this one to `to`: the key turns over, strengths and the fill go over
    pub fn toward(self, to: ClayLight, u: f32) -> Self {
        let u = u.clamp(0.0, 1.0);
        let mix = |a: [f32; 4], b: [f32; 4]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * u);
        let [x, y, z, w] = mix(self.key, to.key);
        let dir = glam::Vec3::new(x, y, z).try_normalize().unwrap_or_else(|| glam::Vec3::new(to.key[0], to.key[1], to.key[2]));
        Self { key: [dir.x, dir.y, dir.z, w], rim: mix(self.rim, to.rim) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene_parts::ScenePart;
    use crate::{
        graph::{Graph, Kind},
        pick_play::Picked,
        scene_document::SceneDocument,
        scene_resolve::{core_rigs, no_sets, resolve},
        space::{portrait::Portraits, values::Table},
        space::dop::View,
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
        pick.apply(&mut scene).unwrap();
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
        // #1187: the storyboard's light of the shot, now the scene's light objects for it, lights the clay as it did
        let stored = serde_json::json!({ "azimuth": -80, "elevation": 30, "rim": true, "soft": 0.3 });
        let was = legacy_clay(Some(&stored), (-45f32).to_radians());
        assert_close(space.clay_light(), was);
        space.look_through_shot("close");
        assert_close(space.clay_light(), ClayLight::plain(25f32.to_radians()));
        space.look_through_shot("wide");
        space.scene_look = SceneLook::Previs;
        space.update(0.1, 1.5, &mut controls, &Now::default(), &|_, _| 0.0);
        assert_eq!(space.clip_time, 1.5);
        space.scene_look = SceneLook::Blocking;
        space.update(0.1, 2.0, &mut controls, &Now::default(), &|_, _| 0.0);
        assert_eq!(space.clip_time, 1.5);
        assert!((space.shot_view("wide").unwrap().distance - 5.0).abs() < 1e-4);
    }

    fn assert_close(a: ClayLight, b: ClayLight) {
        let near = |x: [f32; 4], y: [f32; 4]| x.iter().zip(y).all(|(x, y)| (x - y).abs() < 1e-3);
        assert!(near(a.key, b.key) && near(a.rim, b.rim), "{a:?} != {b:?}");
    }

    /// The light a story shot stored (the storyboard's, read by the stage until #1187), as the clay drew it: kept here
    /// to hold the migration (server/migrations/mysql/2026-12-07-shot-lights.mysql.sql) to it.
    fn legacy_clay(light: Option<&serde_json::Value>, yaw: f32) -> ClayLight {
        let word = |field: &str| light.and_then(|l| l.get(field)).and_then(|v| v.as_str());
        let number = |field: &str| light.and_then(|l| l.get(field)).and_then(|v| v.as_f64()).map(|v| v as f32);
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
        let rim = dark || key == Some("back") || light.and_then(|l| l["rim"].as_bool()) == Some(true);
        let soft = number("soft").unwrap_or(0.5).clamp(0.0, 1.0);
        let (y, z) = yaw.sin_cos();
        ClayLight {
            key: [a * c, s, b * c, if dark { 0.0 } else { 1.0 }],
            rim: [if rim { -y } else { 0.0 }, if rim { 0.3 } else { 0.0 }, if rim { -z } else { 0.0 }, soft],
        }
    }

    /// the migration's arithmetic (the SQL file's, line for line): a stored light seen from a shot turned `yaw` (deg)
    /// becomes a key light turned so its -Z points away from the light, and a rim light behind the subject
    fn migrated(light: &serde_json::Value, yaw: f32) -> Vec<ScenePart> {
        let word = |f: &str| light.get(f).and_then(|v| v.as_str());
        let num = |f: &str| light.get(f).and_then(|v| v.as_f64());
        let key = word("key");
        let az = num("azimuth").unwrap_or(match key {
            Some("back") => 180.0,
            Some("right" | "top-right" | "bottom-right") => 90.0,
            Some("front") => 0.0,
            Some("left" | "top-left" | "bottom-left") => -90.0,
            _ => -45.0,
        });
        let el = num("elevation").unwrap_or(match (key, word("height")) {
            (Some("top"), _) => 90.0,
            (Some("bottom"), _) => -90.0,
            (_, Some("below")) => -25.0,
            (_, Some("low")) => 9.0,
            (_, Some("eye")) => 22.0,
            (_, Some("high")) => 50.0,
            (_, Some("overhead")) => 84.0,
            _ => 30.0,
        });
        let turn = |theta: f64, el: f64| {
            let (t, e) = (theta.to_radians(), el.to_radians());
            let round = |v: f64| ((v * 1e4).round() / 1e4) as f32;
            [round((-e.sin()).atan2(t.cos() * e.cos()).to_degrees()), round((t.sin() * e.cos()).asin().to_degrees()), 0.0]
        };
        let dark = word("source") == Some("none");
        let soft = num("soft").map(|v| v.clamp(0.0, 1.0) as f32);
        let part = |id: &str, turn: [f32; 3], intensity: f32, soft: Option<f32>| -> ScenePart {
            let mut p = serde_json::json!({ "id": id, "kind": "light", "turn": turn, "colour": [1, 1, 1], "intensity": intensity, "shots": ["s"] });
            if let Some(soft) = soft {
                p["soft"] = soft.into();
            }
            serde_json::from_value(p).unwrap()
        };
        let mut parts = vec![part("key", turn(f64::from(yaw) + az, el), if dark { 0.0 } else { 1.0 }, soft)];
        if dark || key == Some("back") || light.get("rim").and_then(|v| v.as_bool()) == Some(true) {
            parts.push(part("rim", turn(f64::from(yaw) + 180.0, 0.3f64.atan().to_degrees()), 1.044, None));
        }
        parts
    }

    #[test]
    fn a_glide_between_two_shots_takes_the_light_along_and_a_cut_switches_it() {
        use crate::scene_camera::{Lens, MoveKind, MoveSpec, SceneCamera, ShotDef};
        use crate::space::dop::{Clock, Dop};
        let shot = |id: &str, yaw: f32| ShotDef { id: id.into(), label: Default::default(), target: [0.0, 1.0, 0.0], yaw, pitch: 5.0, distance: 4.0, lens: Lens::focal(35.0), aim: None, focus_on: None, phones: None };
        let light = |id: &str, turn: [f32; 3], shot: &str| -> ScenePart {
            serde_json::from_value(serde_json::json!({ "id": id, "kind": "light", "turn": turn, "colour": [1, 1, 1], "intensity": 1, "shots": [shot] })).unwrap()
        };
        let scene = crate::scene::Scene::parse("[[node]]\nid = \"space\"\nkind = \"space\"\n").unwrap();
        let graph = Graph::build(&scene).unwrap();
        let mut space = Space::new(&graph, graph.first(Kind::Space).unwrap(), &scene.being, std::path::Path::new(""), Portraits::manual());
        space.set_parts(&[light("left", [0.0, -60.0, 0.0], "wide"), light("right", [-20.0, 70.0, 0.0], "close")]);
        let camera = SceneCamera { shots: vec![shot("wide", 0.0), shot("close", 40.0)], ..SceneCamera::default() };
        let clock = |secs: f64| Clock { secs, beat: 0.0, bpm: 120.0, per_bar: 4, running: false };
        let (wide, close) = {
            space.dop = Dop::new(None, camera.clone());
            space.look_through_shot("wide");
            let wide = space.clay_light();
            space.look_through_shot("close");
            (wide, space.clay_light())
        };
        let key = |c: ClayLight| glam::Vec3::new(c.key[0], c.key[1], c.key[2]);
        assert!(key(wide).dot(key(close)) < 0.5, "two shots, two lights: {wide:?} {close:?}");
        let mut play = |kind: MoveKind| {
            space.look_through_shot("wide");
            let cue = space.dop.cue(MoveSpec::of(kind), "close").unwrap();
            space.dop.play(vec![cue]);
            let mut now = View::of_shot(&camera.shots[0]);
            let mut lights = Vec::new();
            for f in 0..2000 {
                let Some(v) = space.dop.step(&clock(f64::from(f) / 60.0), now, &|_| None) else { break };
                now = v;
                lights.push((space.dop.lit_shots().map(|(_, _, u)| u), space.clay_light(), space.shot_lights().count()));
                if !space.dop.director.active() {
                    break;
                }
            }
            lights
        };
        let glide = play(MoveKind::Glide);
        assert!(glide.len() > 10, "a glide takes its time: {} frames", glide.len());
        let (_, first, _) = glide[0];
        assert!(key(first).dot(key(wide)) > 0.99, "it leaves with the light of the shot it left: {first:?}");
        let half = glide.iter().find(|(u, ..)| u.is_some_and(|u| u >= 0.5)).expect("half way");
        let (k, w, c) = (key(half.1), key(wide), key(close));
        assert!(k.dot(w) < 0.99 && k.dot(c) < 0.99 && k.dot(w + c) > 0.0, "half way the key is between the two: {half:?}");
        assert_eq!(half.2, 2, "both shots' lights light the view on the way");
        let (u, last, _) = glide[glide.len() - 1];
        assert!(u.is_none() && key(last).dot(key(close)) > 0.999, "it arrives with the light of its shot: {last:?}");
        let cut = play(MoveKind::Cut);
        assert!(cut.iter().all(|(u, l, ..)| u.is_none() && key(*l).dot(key(close)) > 0.999), "a cut switches the light: {cut:?}");
    }

    #[test]
    fn a_way_into_a_shot_on_a_sought_clock_is_the_same_pose_and_light_at_every_moment() {
        use crate::scene_camera::{Lens, MoveKind, SceneCamera, ShotDef};
        use crate::space::dop::{Clock, Dop};
        let shot = |id: &str, yaw: f32| ShotDef { id: id.into(), label: Default::default(), target: [0.0, 1.0, 0.0], yaw, pitch: 5.0, distance: 4.0, lens: Lens::focal(35.0), aim: None, focus_on: None, phones: None };
        let light = |id: &str, turn: [f32; 3], shot: &str| -> ScenePart {
            serde_json::from_value(serde_json::json!({ "id": id, "kind": "light", "turn": turn, "colour": [1, 1, 1], "intensity": 1, "shots": [shot] })).unwrap()
        };
        let scene = crate::scene::Scene::parse("[[node]]\nid = \"space\"\nkind = \"space\"\n").unwrap();
        let graph = Graph::build(&scene).unwrap();
        let mut space = Space::new(&graph, graph.first(Kind::Space).unwrap(), &scene.being, std::path::Path::new(""), Portraits::manual());
        space.set_parts(&[light("left", [0.0, -60.0, 0.0], "wide"), light("right", [-20.0, 70.0, 0.0], "close")]);
        let mut camera = SceneCamera { shots: vec![shot("wide", 0.0), shot("close", 40.0)], ..SceneCamera::default() };
        camera.set_way_in("close", MoveKind::Glide).unwrap();
        space.dop = Dop::new(None, camera.clone());
        let key = |c: ClayLight| glam::Vec3::new(c.key[0], c.key[1], c.key[2]);
        space.look_through_shot("wide");
        let wide = key(space.clay_light());
        space.look_through_shot("close");
        let close = key(space.clay_light());
        // the glide is two bars: 4 s at 120 bpm, begun with the shot at 10 s
        let clock = |secs: f64| Clock { secs, beat: secs * 2.0, bpm: 120.0, per_bar: 4, running: true };
        let mut at = |secs: f64| {
            let on_way = space.enter_shot("wide", "close", 10.0, &clock(secs));
            let view = space.dop.step(&clock(secs), View::of_shot(&camera.shots[1]), &|_| None);
            (on_way, view.map(|v| v.yaw), space.dop.lit_shots().map(|(.., u)| u), key(space.clay_light()))
        };
        let (on_way, yaw, u, half) = at(12.0);
        assert!(on_way && u.is_some_and(|u| (u - 0.5).abs() < 0.01), "half way at 12 s: {u:?}");
        assert!(yaw.is_some_and(|y| y > 5f32.to_radians() && y < 35f32.to_radians()), "the camera is between the two: {yaw:?}");
        assert!(half.dot(wide) < 0.99 && half.dot(close) < 0.99, "the light is between the two shots': {half:?}");
        let start = at(10.0);
        assert!(start.0 && start.3.dot(wide) > 0.99, "it begins in the light of the shot before: {start:?}");
        assert_eq!(at(12.0).1, yaw, "sought back to 12 s, the same pose");
        let end = at(14.5);
        assert!(!end.0 && end.2.is_none(), "past its length the shot is looked through: {end:?}");
        assert!(!space.enter_shot("close", "close", 10.0, &clock(12.0)), "from the same shot nothing moves");
        space.dop.camera.set_way_in("close", MoveKind::Cut).unwrap();
        assert!(!space.enter_shot("wide", "close", 10.0, &clock(12.0)), "a cut plays nothing: the shot is looked through");
    }

    #[test]
    fn a_stored_shot_light_carried_into_light_objects_lights_the_clay_as_before() {
        let lights = [
            serde_json::json!({}),
            serde_json::json!({ "azimuth": -80, "elevation": 30, "rim": true, "soft": 0.3 }),
            serde_json::json!({ "key": "top", "height": "overhead", "shadow": "short" }),
            serde_json::json!({ "key": "top-right", "height": "high", "source": "window" }),
            serde_json::json!({ "key": "top-left", "height": "low", "source": "sun", "soft": 0.1 }),
            serde_json::json!({ "key": "back", "height": "eye" }),
            serde_json::json!({ "key": "bottom", "soft": 1.5 }),
            serde_json::json!({ "key": "front", "height": "below", "rim": true }),
            serde_json::json!({ "source": "none", "shadow": "none" }),
            serde_json::json!({ "key": "right", "elevation": 5 }),
        ];
        for light in &lights {
            for yaw in [-170.0f32, -45.0, 0.0, 25.0, 90.0, 180.0] {
                let parts = migrated(light, yaw);
                let scene = crate::scene::Scene::parse("[[node]]
id = \"space\"
kind = \"space\"
").unwrap();
                let graph = Graph::build(&scene).unwrap();
                let mut space = Space::new(&graph, graph.first(Kind::Space).unwrap(), &scene.being, std::path::Path::new(""), Portraits::manual());
                space.set_parts(&parts);
                let lit: Vec<_> = space.part_lights_for(Some("s")).collect();
                let now = ClayLight::from_parts(lit[0], lit.get(1).copied());
                assert_close(now, legacy_clay(Some(light), yaw.to_radians()));
                assert_eq!(space.part_lights_for(Some("other")).count(), 0, "a shot's own light lights only it");
            }
        }
        assert_close(ClayLight::plain(0.3), legacy_clay(None, 0.3));
    }
}
