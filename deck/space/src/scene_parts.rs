//! The parts of a scene, including its authored tracking anchors. Coordinates
//! are local to the parent, in metres, with XYZ Euler angles in degrees.
use deck_catalog::library::{family::kind_of_ext, Kind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Copy, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct PartTransform {
    #[serde(rename = "at", skip_serializing_if = "zero")]
    pub position: [f32; 3],
    #[serde(rename = "turn", skip_serializing_if = "zero")]
    pub rotation: [f32; 3],
    #[serde(skip_serializing_if = "unit")]
    pub scale: [f32; 3],
}

fn zero(value: &[f32; 3]) -> bool { *value == [0.; 3] }
fn unit(value: &[f32; 3]) -> bool { *value == [1.; 3] }

impl Default for PartTransform {
    fn default() -> Self {
        Self { position: [0.; 3], rotation: [0.; 3], scale: [1.; 3] }
    }
}

impl PartTransform {
    pub fn valid(self) -> bool {
        self.position.iter().chain(&self.rotation).all(|v| v.is_finite()) && self.scale.iter().all(|v| v.is_finite() && *v > 0.)
    }

    #[cfg(feature = "being")]
    pub fn matrix(self) -> glam::Mat4 {
        let [x, y, z] = self.rotation.map(f32::to_radians);
        glam::Mat4::from_scale_rotation_translation(self.scale.into(), glam::Quat::from_euler(glam::EulerRot::XYZ, x, y, z), self.position.into())
    }
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum PartContent {
    Model { #[serde(rename = "ref")] file: String },
    Image { #[serde(rename = "ref")] file: String },
    Video { #[serde(rename = "ref")] file: String },
    /// Directional light along local -Z. Colour components are linear RGB.
    Light {
        colour: [f32; 3],
        intensity: f32,
        /// how soft it is, 0 (one hard key, no fill) to 1 (soft); none = 0.5. The blocking clay reads it as its fill.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        soft: Option<f32>,
        /// the camera shots it lights (`camera.shot[].id`); none: every view. A shot that needs another light than the
        /// scene's keeps its own here (#1187: the storyboard's per-shot light, carried into the scene).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        shots: Vec<String>,
    },
    Group,
    Surface { width: f32, height: f32 },
    Target {
        width: f32,
        height: f32,
        image: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        corner: Option<[f32; 2]>,
        #[serde(default = "enabled")]
        enabled: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        recognition: Option<Recognition>,
        #[serde(rename = "recognitionOff", default, skip_serializing_if = "std::ops::Not::not")]
        recognition_off: bool,
    },
    Geo {
        latitude: f64,
        longitude: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        facing: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
    },
}

fn enabled() -> bool { true }

/// Paper presets a surface's Inspector offers (portrait, metres) – the print sizes named in XD2.
pub const SURFACE_PRESETS: &[(&str, f32, f32)] = &[
    ("Poster · A0", 0.841, 1.189),
    ("Poster · A1", 0.594, 0.841),
    ("Poster · A2", 0.420, 0.594),
    ("Poster · A3", 0.297, 0.420),
    ("Poster · A4", 0.210, 0.297),
    ("Poster · A5", 0.148, 0.210),
];

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Recognition {
    pub image: String,
    pub source_width_px: u32,
    pub source_height_px: u32,
}

impl PartContent {
    pub fn file(&self) -> Option<&str> {
        match self {
            Self::Model { file } => file.strip_prefix("model:"),
            Self::Image { file } => file.strip_prefix("image:"),
            Self::Video { file } => file.strip_prefix("video:"),
            _ => None,
        }
    }

    pub fn free(&self) -> bool {
        matches!(self, Self::Model { .. } | Self::Image { .. } | Self::Video { .. } | Self::Light { .. } | Self::Group)
    }

    pub fn is_experience_anchor(&self) -> bool {
        matches!(self, Self::Surface { .. } | Self::Target { .. } | Self::Geo { .. })
    }

    /// The file the tracker should use. A missing preparation falls back to the print.
    pub fn tracking_image(&self, available: impl Fn(&str) -> bool) -> Option<&str> {
        let Self::Target { image, enabled: true, recognition, recognition_off, .. } = self else { return None };
        let printed = image.strip_prefix("image:")?;
        if let Some(prepared) = recognition.as_ref().filter(|_| !recognition_off) {
            let path = prepared.image.strip_prefix("image:").unwrap_or(&prepared.image);
            if available(path) {
                return Some(path);
            }
        }
        Some(printed)
    }

    /// Preparation belongs to the printed image it was made from.
    pub fn set_target_image(&mut self, next: String) -> bool {
        let Self::Target { image, recognition, .. } = self else { return false };
        if *image != next {
            *image = next;
            *recognition = None;
        }
        true
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Model { .. } => "model",
            Self::Image { .. } => "image",
            Self::Video { .. } => "video",
            Self::Light { .. } => "light",
            Self::Group => "group",
            Self::Surface { .. } => "surface",
            Self::Target { .. } => "target",
            Self::Geo { .. } => "geo",
        }
    }
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScenePart {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(flatten)]
    pub transform: PartTransform,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// the module node whose look shades this part and what stands on it (#1140: a module's `shader` slot; space
    /// look_shading.rs); none: its parent's, else the core's own
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shading: Option<String>,
    #[serde(flatten)]
    pub content: PartContent,
}

impl<'de> Deserialize<'de> for ScenePart {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct StoredPart {
            id: String,
            parent: Option<String>,
            label: Option<String>,
            #[serde(default)]
            shading: Option<String>,
            #[serde(default, deserialize_with = "authored_coords")]
            at: Option<[f32; 3]>,
            #[serde(default, deserialize_with = "authored_coords")]
            turn: Option<[f32; 3]>,
            #[serde(default, deserialize_with = "authored_coords")]
            scale: Option<[f32; 3]>,
            #[serde(flatten)]
            content: PartContent,
        }
        let row = StoredPart::deserialize(deserializer)?;
        if matches!(row.content, PartContent::Target { corner: Some(_), .. }) && (row.at.is_some() || row.turn.is_some()) {
            return Err(serde::de::Error::custom(format!("item {}: corner cannot be combined with at or turn", row.id)));
        }
        Ok(ScenePart {
            id: row.id, parent: row.parent, label: row.label, shading: row.shading, content: row.content,
            transform: PartTransform {
                position: row.at.unwrap_or_default(),
                rotation: row.turn.unwrap_or_default(),
                scale: row.scale.unwrap_or([1.; 3]),
            },
        })
    }
}

fn authored_coords<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<[f32; 3]>, D::Error> {
    <[f32; 3]>::deserialize(d).map(Some)
}

impl ScenePart {
    pub fn can_parent(&self) -> bool {
        matches!(self.content, PartContent::Group | PartContent::Target { .. } | PartContent::Surface { .. } | PartContent::Geo { .. })
    }
}

/// Parent-first order shared by the tree and renderer. Parents can follow their
/// children in storage. Walk iteratively so imported nesting consumes no call stack.
pub fn hierarchy(parts: &[ScenePart], inherited: bool) -> Result<Vec<(usize, usize, Option<usize>)>, String> {
    let mut ids = HashMap::new();
    for (i, p) in parts.iter().enumerate() {
        if ids.insert(&p.id, i).is_some() {
            return Err(format!("item {}: duplicate id", p.id));
        }
    }
    let mut children = vec![Vec::new(); parts.len()];
    let mut pending = Vec::new();
    for (i, p) in parts.iter().enumerate().rev() {
        if let Some(id) = &p.parent {
            let Some(&j) = ids.get(id) else {
                if inherited {
                    // This stored row may refer to a parent supplied by its base.
                    // Resolve checks the complete tree once the base is loaded.
                    pending.push((i, 1, None));
                    continue;
                }
                return Err(format!("item {}: parent '{id}' is missing", p.id));
            };
            let allowed = match parts[i].content {
                PartContent::Target { .. } => matches!(parts[j].content, PartContent::Surface { .. }),
                PartContent::Surface { .. } | PartContent::Geo { .. } => false,
                _ => parts[j].can_parent(),
            };
            if !allowed {
                return Err(format!("item {}: parent '{id}' cannot hold a {}", p.id, p.content.name()));
            }
            children[j].push(i);
        } else {
            pending.push((i, 1, None));
        }
    }
    let mut order = Vec::with_capacity(parts.len());
    while let Some((i, depth, parent)) = pending.pop() {
        order.push((i, depth, parent));
        pending.extend(children[i].iter().map(|&j| (j, depth + 1, Some(i))));
    }
    if order.len() != parts.len() {
        let visited: std::collections::HashSet<_> = order.iter().map(|(index, _, _)| *index).collect();
        let first = (0..parts.len()).find(|index| !visited.contains(index)).expect("an unvisited item");
        let mut path = std::collections::HashSet::new();
        let mut index = first;
        while path.insert(index) {
            let parent = parts[index].parent.as_ref().expect("unvisited items have a parent");
            index = ids[parent];
        }
        return Err(format!("item {}: parent forms a cycle", parts[index].id));
    }
    Ok(order)
}

/// World and parent matrices in document order. This also resolves a target's
/// top-left corner against the centre of its printed sheet.
#[cfg(feature = "being")]
pub fn frames(parts: &[ScenePart]) -> Result<Vec<(glam::Mat4, glam::Mat4)>, String> {
    frames_with_tracking(parts, |_| None)
}

/// A sighting supplies the complete target frame in scene metres.
#[cfg(feature = "being")]
pub fn frames_with_tracking(
    parts: &[ScenePart],
    tracking: impl Fn(&str) -> Option<glam::Mat4>,
) -> Result<Vec<(glam::Mat4, glam::Mat4)>, String> {
    use glam::{Mat4, Vec3};
    let order = hierarchy(parts, false)?;
    let mut frames = vec![(Mat4::IDENTITY, Mat4::IDENTITY); parts.len()];
    for (i, _, parent) in order {
        let mut frame = parent.map_or(Mat4::IDENTITY, |j| frames[j].0);
        if let PartContent::Target { enabled, width, height, corner, .. } = parts[i].content {
            if let Some(frame) = enabled.then(|| tracking(&parts[i].id)).flatten() {
                frames[i] = (frame, Mat4::IDENTITY);
                continue;
            }
            if let (Some(j), Some([u, v])) = (parent, corner) {
                let PartContent::Surface { width: sw, height: sh } = parts[j].content else { unreachable!("checked by hierarchy") };
                frame *= Mat4::from_translation(Vec3::new(u + (width - sw) * 0.5, 0., v + (height - sh) * 0.5));
            }
        }
        frames[i] = (frame * parts[i].transform.matrix(), frame);
    }
    Ok(frames)
}

pub fn check(parts: &[ScenePart], inherited: bool, problems: &mut Vec<String>) {
    if let Err(why) = hierarchy(parts, inherited) {
        problems.push(why);
    }
    let by_id: HashMap<_, _> = parts.iter().map(|p| (p.id.as_str(), p)).collect();
    for p in parts {
        let problem = |field: &str, detail: &str| format!("item {}: {field} {detail}", p.id);
        if let Some(why) = crate::scene_document::id_problem(&p.id) {
            problems.push(problem("id", &why));
        }
        if !finite(&p.transform.position) {
            problems.push(problem("at", "must be finite"));
        }
        if !finite(&p.transform.rotation) {
            problems.push(problem("turn", "must be finite"));
        }
        if !p.transform.scale.iter().copied().all(positive) || (p.content.is_experience_anchor() && !unit(&p.transform.scale)) {
            problems.push(problem("scale", "must be positive and finite, and tracking anchors have unit scale"));
        }
        if matches!(p.content, PartContent::Model { .. } | PartContent::Image { .. } | PartContent::Video { .. }) && p.content.file().is_none() {
            problems.push(format!("{}: ref must start with '{}:'", p.id, p.content.name()));
        }
        if let Some(file) = p.content.file() {
            let ext = file.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
            let fits = match &p.content {
                PartContent::Model { .. } => ext.eq_ignore_ascii_case("glb"),
                PartContent::Image { .. } => kind_of_ext(ext) == Kind::Image,
                PartContent::Video { .. } => deck_catalog::background::is_video(file),
                _ => false,
            };
            if !fits || !file_path(file) {
                problems.push(format!("{}: invalid {} asset '{file}'", p.id, p.content.name()));
            }
        }
        if let PartContent::Light { colour, intensity, soft, shots } = &p.content {
            if !intensity.is_finite() || *intensity < 0. || !colour.iter().all(|v| (0.0..=1.0).contains(v)) {
                problems.push(format!("{}: invalid light colour or intensity", p.id));
            }
            if soft.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
                problems.push(problem("soft", "must be within 0 and 1"));
            }
            if shots.iter().any(|s| s.is_empty()) {
                problems.push(problem("shots", "must name camera shots"));
            }
        }
        match &p.content {
            PartContent::Surface { width, height } | PartContent::Target { width, height, .. } => {
                if !positive(*width) {
                    problems.push(problem("width", "must be positive and finite"));
                }
                if !positive(*height) {
                    problems.push(problem("height", "must be positive and finite"));
                }
            }
            _ => {}
        }
        match &p.content {
            PartContent::Target { corner, image, recognition, .. } => {
                match (p.parent.as_deref(), corner) {
                    (None, Some(_)) => problems.push(problem("corner", "needs a surface parent")),
                    (Some(_), None) => problems.push(problem("corner", "is required with a surface parent")),
                    (_, Some(corner)) => {
                        if !finite(corner) {
                            problems.push(problem("corner", "must be finite"));
                        }
                        if !zero(&p.transform.position) || !zero(&p.transform.rotation) {
                            problems.push(problem("corner", "cannot be combined with at or turn"));
                        }
                    }
                    _ => {}
                }
                if !image.is_empty() && !image.strip_prefix("image:").is_some_and(image_path) {
                    problems.push(problem("image", "must name a Library image"));
                }
                if let Some(prepared) = recognition {
                    if !image_path(prepared.image.strip_prefix("image:").unwrap_or(&prepared.image)) {
                        problems.push(problem("recognition.image", "must name an image file"));
                    }
                    if prepared.source_width_px == 0 {
                        problems.push(problem("recognition.sourceWidthPx", "must be positive"));
                    }
                    if prepared.source_height_px == 0 {
                        problems.push(problem("recognition.sourceHeightPx", "must be positive"));
                    }
                }
            }
            PartContent::Geo { latitude, longitude, height, facing, target } => {
                if !(-90.0..=90.0).contains(latitude) {
                    problems.push(problem("latitude", "must be within ±90°"));
                }
                if !(-180.0..=180.0).contains(longitude) {
                    problems.push(problem("longitude", "must be within ±180°"));
                }
                if height.is_some_and(|h| !h.is_finite() || h < 0.) {
                    problems.push(problem("height", "must be finite and at or above the floor"));
                }
                if facing.is_some_and(|heading| !heading.is_finite()) {
                    problems.push(problem("facing", "must be finite"));
                }
                if let Some(target) = target {
                    match by_id.get(target.as_str()) {
                        Some(p) if matches!(p.content, PartContent::Target { .. }) => {}
                        None if inherited => {}
                        _ => problems.push(problem("target", &format!("'{target}' must name a target in the scene"))),
                    }
                }
            }
            _ => {}
        }
    }
}

fn finite(coords: &[f32]) -> bool { coords.iter().all(|v| v.is_finite()) }
fn positive(value: f32) -> bool { value.is_finite() && value > 0. }

fn image_path(file: &str) -> bool {
    file_path(file) && file.rsplit_once('.').is_some_and(|(_, ext)| kind_of_ext(ext) == Kind::Image)
}

fn file_path(file: &str) -> bool {
    !file.contains(['\\', ':', '#', '?']) && file.split('/').all(|segment| !matches!(segment, "" | "." | ".."))
}

pub(crate) fn check_images(parts: &[ScenePart], kind_of: impl Fn(&str) -> Option<Kind>) -> Vec<String> {
    let mut problems = Vec::new();
    for part in parts {
        let PartContent::Target { image, recognition, .. } = &part.content else { continue };
        let images = [("image", Some(image.as_str())), ("recognition.image", recognition.as_ref().map(|r| r.image.as_str()))];
        for (field, image) in images {
            if let Some(image) = image {
                let file = image.strip_prefix("image:").unwrap_or(image);
                match kind_of(file) {
                    Some(Kind::Image) => {}
                    None => problems.push(format!("item {}: {field} '{image}' is missing from the Library", part.id)),
                    Some(kind) => problems.push(format!("item {}: {field} '{image}' is {}, expected image", part.id, kind.id())),
                }
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene_document::SceneDocument;
    use crate::scene_edit::SceneEdit;
    use crate::scene_resolve::{no_rigs, no_sets};
    use serde_json::json;

    // The imported poster-catpope export c7b277fd contains nineteen split meshes.
    // Its group maps the overlay's target-width units and upright XY plane to metres on the sheet.
    #[test]
    fn catpope_poster_roundtrips_and_accepts_twenty_one_model_instances() {
        let poster = include_str!("../tests/fixtures/catpope-poster.scene.json");
        let doc = SceneDocument::parse_json(poster).unwrap();
        assert!(doc.check_new().is_empty(), "{:?}", doc.check_new());
        let (mut edit, played) = SceneEdit::open(doc.clone(), None, &no_rigs, &no_sets).unwrap();
        assert_eq!(doc.parts, played.scene.parts);
        assert_eq!(doc.parts.iter().filter(|p| matches!(p.content, PartContent::Model { .. })).count(), 19);
        assert_eq!(doc.parts.iter().filter(|p| matches!(p.content, PartContent::Light { intensity: 10., .. })).count(), 1);
        assert_eq!(SceneDocument::parse_json(&edit.doc.to_json().unwrap()).unwrap(), doc);
        let file = doc.parts.iter().find_map(|p| p.content.file()).unwrap();
        for x in [-0.1, 0.1] {
            let i = edit.drop_part(Kind::Model, file, [x, 0., 0.2]).unwrap();
            edit.set_part_parent(i, Some("catpope-overlay".into())).unwrap();
        }
        let saved = SceneDocument::parse_json(&edit.doc.to_json().unwrap()).unwrap();
        let (_, played) = SceneEdit::open(saved, None, &no_rigs, &no_sets).unwrap();
        assert_eq!(played.scene.parts, edit.doc.parts);
        assert_eq!(played.scene.parts.iter().filter(|p| matches!(p.content, PartContent::Model { .. })).count(), 21);
    }

    #[test]
    fn free_parts_edit_save_and_reopen_in_an_ordinary_scene() {
        let doc = SceneDocument::new("studio", "Studio", vec!["catpope".into()]);
        let (mut edit, _) = SceneEdit::open(doc, None, &no_rigs, &no_sets).unwrap();
        let model = edit.drop_part(Kind::Model, "poster/robe.glb", [2., 1., 0.]).unwrap();
        let group = edit.add_part(PartContent::Group, [0.; 3], None).unwrap();
        let id = edit.doc.parts[group].id.clone();
        edit.set_part_parent(model, Some(id.clone())).unwrap();
        let pose = PartTransform { position: [1., 2., 3.], rotation: [15., 90., 0.], scale: [2., 1., 3.] };
        edit.set_part_transform(group, pose).unwrap();
        let old = edit.doc.clone();
        assert!(edit.set_part_parent(group, Some(id)).is_err());
        assert!(edit.drop_part(Kind::Model, "../bad.glb", [0.; 3]).is_err());
        assert_eq!(edit.doc, old);
        let back = SceneDocument::parse_json(&edit.doc.to_json().unwrap()).unwrap();
        let (edit, resolved) = SceneEdit::open(back, Some(2), &no_rigs, &no_sets).unwrap();
        assert_eq!(edit.doc, old);
        assert_eq!(resolved.scene.parts, old.parts);
        assert_eq!(edit.part_lines().iter().map(|line| line.depth).collect::<Vec<_>>(), [1, 2]);
        let played = crate::scene::Scene::parse(&toml::to_string(&resolved.scene).unwrap()).unwrap();
        assert_eq!(played.parts, old.parts);
        let saved = serde_json::to_value(&edit.doc).unwrap();
        assert_eq!(saved["item"][model]["ref"], "model:poster/robe.glb");
        assert!(saved["stage"].get("parts").is_none());
    }

    #[cfg(feature = "being")]
    #[test]
    fn free_parts_follow_the_printed_target_and_preserve_its_data() {
        let source = json!({"format":2,"id":"poster-wall","item":[
            {"id":"robe","kind":"model","parent":"figure","ref":"model:poster/robe.glb"},
            {"id":"sheet","kind":"surface","label":"A3","width":0.297,"height":0.420,"turn":[90,0,0]},
            {"id":"catpope","kind":"target","parent":"sheet","corner":[0,0],"width":0.297,"height":0.420,
             "image":"image:poster/catpope.png","enabled":false,"recognition":{"image":"poster/prepared.png","sourceWidthPx":848,"sourceHeightPx":1200}},
            {"id":"figure","kind":"group","parent":"catpope","at":[0,0.012,0]}
        ]});
        let doc = SceneDocument::from_value(source.clone()).unwrap();
        let back = SceneDocument::parse_json(&doc.to_json().unwrap()).unwrap();
        assert_eq!(back, doc);
        let target = &serde_json::to_value(&back).unwrap()["item"][2];
        assert_eq!(target["recognition"], source["item"][2]["recognition"]);
        assert_eq!(target["enabled"], false);
        let model = frames(&back.parts).unwrap()[0].0.transform_point3(glam::Vec3::ZERO);
        assert!(model.abs_diff_eq(glam::Vec3::Z * 0.012, 1e-6));
    }
}
