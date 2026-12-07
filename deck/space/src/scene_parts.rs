//! Free parts of any scene. A parent names a group in the same scene. Coordinates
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
    Light { colour: [f32; 3], intensity: f32 },
    Group,
    // Preserve the XR rows beside free parts. Tracking, recognition and
    // authoring these rows belong to the XR editor and reader.
    Surface { width: f32, height: f32, #[serde(flatten)] fields: std::collections::BTreeMap<String, serde_json::Value> },
    Target { width: f32, height: f32, #[serde(default, skip_serializing_if = "Option::is_none")] corner: Option<[f32; 2]>, #[serde(flatten)] fields: std::collections::BTreeMap<String, serde_json::Value> },
    Geo { #[serde(flatten)] fields: std::collections::BTreeMap<String, serde_json::Value> },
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
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ScenePart {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(flatten)]
    pub transform: PartTransform,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(flatten)]
    pub content: PartContent,
}

/// Parent-first order shared by the tree and renderer. Parents can follow their
/// children in storage. Walk iteratively so imported nesting consumes no call stack.
pub fn hierarchy(parts: &[ScenePart], inherited: bool) -> Result<Vec<(usize, usize, Option<usize>)>, String> {
    let mut ids = HashMap::new();
    for (i, p) in parts.iter().enumerate() {
        if ids.insert(&p.id, i).is_some() {
            return Err(format!("duplicate scene part '{}'", p.id));
        }
    }
    let mut children = vec![Vec::new(); parts.len()];
    let mut pending = Vec::new();
    for (i, p) in parts.iter().enumerate().rev() {
        if let Some(id) = &p.parent {
            let Some(&j) = ids.get(id) else {
                if inherited {
                    // This stored row may refer to a group supplied by its base.
                    // Resolve checks the complete tree once the base is loaded.
                    pending.push((i, 1, None));
                    continue;
                }
                return Err(format!("{}: missing group '{id}'", p.id));
            };
            let allowed = match parts[i].content {
                PartContent::Target { .. } => matches!(parts[j].content, PartContent::Surface { .. }),
                _ => matches!(parts[j].content, PartContent::Group | PartContent::Target { .. } | PartContent::Surface { .. } | PartContent::Geo { .. }),
            };
            if !allowed {
                return Err(format!("{}: '{id}' is not a group", p.id));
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
        return Err("a scene group contains itself".into());
    }
    Ok(order)
}

/// World and parent matrices in document order. This also resolves a target's
/// top-left corner against the centre of its printed sheet.
#[cfg(feature = "being")]
pub fn frames(parts: &[ScenePart]) -> Result<Vec<(glam::Mat4, glam::Mat4)>, String> {
    use glam::{Mat4, Vec3};
    let order = hierarchy(parts, false)?;
    let mut frames = vec![(Mat4::IDENTITY, Mat4::IDENTITY); parts.len()];
    for (i, _, parent) in order {
        let mut frame = parent.map_or(Mat4::IDENTITY, |j| frames[j].0);
        if let (Some(j), PartContent::Target { width, height, corner, .. }) = (parent, &parts[i].content) {
            if let PartContent::Surface { width: sw, height: sh, .. } = parts[j].content {
                let [u, v] = corner.unwrap_or([0.; 2]);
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
    for p in parts {
        if let Some(why) = crate::scene_document::id_problem(&p.id) {
            problems.push(why);
        }
        if !p.transform.valid() {
            problems.push(format!("{}: a transform needs finite coordinates and positive scale", p.id));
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
            if !fits || file.contains(['\\', ':', '#', '?']) || file.split('/').any(|s| matches!(s, "" | "." | "..")) {
                problems.push(format!("{}: invalid {} asset '{file}'", p.id, p.content.name()));
            }
        }
        if let PartContent::Light { colour, intensity } = &p.content {
            if !intensity.is_finite() || *intensity < 0. || !colour.iter().all(|v| (0.0..=1.0).contains(v)) {
                problems.push(format!("{}: invalid light colour or intensity", p.id));
            }
        }
    }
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
