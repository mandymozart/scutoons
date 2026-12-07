//! A placement's pin (#1143): the exact version of a Library thing a use took – a rig, a module, a preset, a master
//! canvas (#1179) – and the factory release that supplied it. Publishing freezes it; taking a newer one is a deliberate
//! "Update to newest". Here once, so the story's instances and the space's placements pin alike.
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub id: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_version: Option<String>,
}

impl Pin {
    pub fn selector(&self, kind: &str) -> String {
        format!("{kind}:{}", self.key())
    }

    pub fn key(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }

    /// the version is one the server keeps: 16 hex of the stored content's SHA-256
    pub fn exact(&self) -> bool {
        self.version.len() == 16 && self.version.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    }
}
