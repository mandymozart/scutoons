use protocol::spore_network as sp;
use serde::{Deserialize, Serialize};

/// The face the author chose for one spore. An absent entry uses the Interface.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthoredFaces {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<Vec<FaceEntrySchema>>"))]
    pub spore: Option<Vec<sp::FaceEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<Vec<FaceEntrySchema>>"))]
    pub inspector: Option<Vec<sp::FaceEntry>>,
    #[cfg_attr(feature = "schema", schemars(with = "Vec<FaceEntrySchema>"))]
    pub body: Vec<sp::FaceEntry>,
}

#[cfg(feature = "schema")]
#[allow(dead_code)]
#[derive(schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct FaceEntrySchema {
    item: String,
    port: bool,
    control: Option<String>,
    anchor: Option<String>,
}

impl From<&AuthoredFaces> for sp::Faces {
    fn from(face: &AuthoredFaces) -> Self {
        Self { spore: face.spore.clone(), inspector: face.inspector.clone(), body: face.body.clone() }
    }
}

pub(super) fn face_key(view: &super::wiring::View, node: &super::wiring::ViewNode) -> String {
    if node.kind == "track" {
        format!("track:{}", node.id)
    } else if view.context.contains(':') {
        format!("module:{}", view.context)
    } else if view.levels.last().is_some_and(|level| level.starts_with("track:")) {
        format!("module:{}:{}", view.context, node.id)
    } else {
        format!("own:{}", node.id)
    }
}
