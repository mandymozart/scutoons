//! Target observations and subscriptions for a playing scene.
use crate::scene_document::SceneDocument;
use crate::scene_parts::{PartContent, PartTransform};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A sighting supplies a pose in scene metres and XYZ degrees. Manual controls
/// can acquire a target using its authored pose.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum TargetInput {
    Found {
        target: String,
        pose: Option<PartTransform>,
    },
    Pose {
        target: String,
        pose: PartTransform,
    },
    Lost {
        target: String,
    },
    /// The hit item or holder's scene-local id. A miss has no id.
    Tap {
        hit: Option<TargetHit>,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetHit {
    Item(String),
    Holder(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetEventKind {
    Found,
    Lost,
    Tap,
}

pub const TARGET_EVENTS: [&str; 3] = ["target.found", "target.lost", "target.tap"];

impl TargetEventKind {
    pub fn event_name(self) -> &'static str {
        match self {
            Self::Found => TARGET_EVENTS[0],
            Self::Lost => TARGET_EVENTS[1],
            Self::Tap => TARGET_EVENTS[2],
        }
    }

    fn from_event_name(name: &str) -> Option<Self> {
        [Self::Found, Self::Lost, Self::Tap].into_iter().find(|kind| kind.event_name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TargetEvent {
    pub scene: String,
    pub target: String,
    pub kind: TargetEventKind,
}

/// The one name a target's event wears outside a chapter (#1212): `scene:<deck scene>/targets/<target>#target.found`.
/// A rig's world node and a show row's listener store it; `TargetListener::from_rig_address` reads it back.
pub fn target_event_address(scene: &str, target: &str, kind: TargetEventKind) -> String {
    format!("scene:{scene}/targets/{target}#{}", kind.event_name())
}

impl TargetEvent {
    /// The address a rig or a show row listening to this event stores (`target_event_address`).
    pub fn address(&self) -> String {
        target_event_address(&self.scene, &self.target, self.kind)
    }
}

/// One subscription to a named target event in a named scene.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetListener {
    pub scene: String,
    pub target: String,
    pub on: TargetEventKind,
}

impl TargetListener {
    pub fn hears(&self, event: &TargetEvent) -> bool {
        self.scene == event.scene && self.target == event.target && self.on == event.kind
    }

    /// The rig listener uses the deck scene id, which can differ from a story's scene id.
    pub fn from_rig_address(address: &str) -> Result<Self, String> {
        let invalid = || format!("'{address}' is not a scene target event address");
        let (path, name) = address.split_once('#').ok_or_else(invalid)?;
        let path = path.strip_prefix("scene:").ok_or_else(invalid)?;
        let (scene, target) = path.split_once("/targets/").ok_or_else(invalid)?;
        crate::rig::address::word(scene, "target scene")?;
        crate::rig::address::word(target, "target id")?;
        let on = TargetEventKind::from_event_name(name).ok_or_else(invalid)?;
        Ok(Self { scene: scene.into(), target: target.into(), on })
    }

    /// The address this listener is stored under (`target_event_address`).
    pub fn address(&self) -> String {
        target_event_address(&self.scene, &self.target, self.on)
    }
}

/// The found targets of a playing scene: its id to the sighting pose (`None` = acquired at its authored pose – what a
/// manual find supplies). The phone adapter and the editor's found-by-hand feed the same `apply`.
#[derive(Debug, Clone, Default)]
pub struct Tracking {
    tracked: BTreeMap<String, Option<PartTransform>>,
}

impl Tracking {
    pub fn apply(&mut self, doc: &SceneDocument, input: TargetInput) -> Option<TargetEvent> {
        let (target, kind) = match input {
            TargetInput::Found { target, pose } => {
                if !doc.parts.iter().any(|p| {
                    p.id == target && matches!(p.content, PartContent::Target { enabled: true, .. })
                }) {
                    return None;
                }
                if pose.is_some_and(|p| !valid_pose(p)) {
                    return None;
                }
                let new = !self.tracked.contains_key(&target);
                if new || pose.is_some() {
                    self.tracked.insert(target.clone(), pose);
                }
                if !new {
                    return None;
                }
                (target, TargetEventKind::Found)
            }
            TargetInput::Pose { target, pose } => {
                if let Some(frame) = self.tracked.get_mut(&target).filter(|_| valid_pose(pose)) {
                    *frame = Some(pose);
                }
                return None;
            }
            TargetInput::Lost { target } => {
                self.tracked.remove(&target)?;
                (target, TargetEventKind::Lost)
            }
            TargetInput::Tap { hit } => {
                let target = hit_target(doc, &hit?)?;
                if !self.tracked.contains_key(target) {
                    return None;
                }
                (target.to_owned(), TargetEventKind::Tap)
            }
        };
        Some(TargetEvent {
            scene: doc.id.clone(),
            target,
            kind,
        })
    }

    pub fn pose(&self, target: &str) -> Option<PartTransform> {
        self.tracked.get(target).copied().flatten()
    }

    /// whether the target is found right now (a sighted `None` pose still counts: it lies where authored)
    pub fn seen(&self, target: &str) -> bool {
        self.tracked.contains_key(target)
    }
}

fn valid_pose(pose: PartTransform) -> bool {
    pose.valid() && pose.scale == [1.; 3]
}

fn hit_target<'a>(doc: &'a SceneDocument, hit: &TargetHit) -> Option<&'a str> {
    let mut id = match hit {
        TargetHit::Item(id) => id.as_str(),
        TargetHit::Holder(id) => doc
            .holders
            .iter()
            .find(|h| h.id == *id)?
            .parent
            .as_deref()?,
    };
    // Playing has already checked the complete scene tree.
    loop {
        let part = doc.parts.iter().find(|p| p.id == id)?;
        if matches!(part.content, PartContent::Target { .. }) {
            return Some(&part.id);
        }
        id = part.parent.as_deref()?;
    }
}

#[cfg(test)]
mod address_tests {
    use super::*;

    /// #1212: the address a rig or a row stores reads back as the listener that hears the event it was made from
    #[test]
    fn a_target_event_address_reads_back_as_its_listener() {
        let event = TargetEvent { scene: "poster-wall".into(), target: "catpope".into(), kind: TargetEventKind::Tap };
        assert_eq!(event.address(), "scene:poster-wall/targets/catpope#target.tap");
        let listener = TargetListener::from_rig_address(&event.address()).unwrap();
        assert!(listener.hears(&event));
        assert_eq!(listener.address(), event.address());
    }
}
