//! A new scene starts as a copy of a Library starter (default scene paper section 5, #1223). The Starter is content, a
//! scene in the Library (RULES A4, E3): this file only knows how a copy is made from it, not what it holds. A copy, not an
//! instance: a starter that moves on does not move the scenes that grew out of it, so the copy keeps no `based`.
use crate::scene_document::SceneDocument;

/// the Library scene a new scene starts from, until a bundle names its own (MASTERS.md rule 4)
pub const STARTER_ID: &str = "starter";

/// the word the editor shows beside a scene that began as a copy of `starter`
pub fn started_as(starter: &SceneDocument) -> String {
    match starter.version {
        Some(v) => format!("started as {} v{v}", starter.stage.name),
        None => format!("started as {}", starter.stage.name),
    }
}

impl SceneDocument {
    /// A new scene as a copy of `starter`: everything it holds (floor, backdrop, light, camera and shots, open holders), under
    /// a new id and name and the toons whose books list it. No version, no base, no overwrites: it is its own scene.
    pub fn started_from(starter: &SceneDocument, id: &str, name: &str, toons: Vec<String>) -> SceneDocument {
        let mut doc = starter.clone();
        doc.id = id.to_string();
        doc.version = None;
        doc.toons = toons;
        doc.based = None;
        doc.overwrites = Vec::new();
        doc.stage.name = name.trim().to_string();
        doc
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene_parts::PartContent;

    fn starter() -> SceneDocument {
        serde_json::from_str(include_str!("../tests/fixtures/starter.scene.json")).expect("the Starter is a scene document")
    }

    #[test]
    fn the_starter_is_well_formed_and_holds_what_every_scene_needs() {
        let s = starter();
        assert!(s.check().is_empty(), "{:?}", s.check());
        let part = |id: &str| s.parts.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("no part {id}"));
        assert!(matches!(part("floor").content, PartContent::Surface { width, height } if width == 12. && height == 12.));
        assert!(matches!(part("backdrop").content, PartContent::Surface { width, height } if width == 4. && height == 3.));
        // one key light, hard, a scene object like any other
        let lights: Vec<_> = s.parts.iter().filter(|p| matches!(p.content, PartContent::Light { .. })).collect();
        assert_eq!(lights.len(), 1);
        assert!(matches!(lights[0].content, PartContent::Light { soft: Some(0.), ref shots, .. } if shots.is_empty()));
        // one camera, one shot, 35 mm, wide
        let camera = s.camera.as_ref().expect("a camera");
        assert_eq!((camera.shots.len(), camera.lens.focal), (1, 35.));
        assert_eq!(camera.shots[0].lens.focal, 35.);
        // two open holders, left and right, and no cast, no rig, no sound
        assert_eq!(s.holders.iter().map(|h| (h.id.as_str(), h.spot.as_deref(), h.filler.is_none(), h.fill.is_some(), h.rig.is_none())).collect::<Vec<_>>(), [("a", Some("spot_left"), true, true, true), ("b", Some("spot_right"), true, true, true)]);
        assert!(s.location.is_none() && s.parts.iter().all(|p| !matches!(p.content, PartContent::Model { .. })));
    }

    #[test]
    fn the_floor_lies_flat_and_the_key_comes_from_the_top_left_toward_the_camera_side_back() {
        let s = starter();
        let part = |id: &str| s.parts.iter().find(|p| p.id == id).unwrap();
        let up = part("floor").transform.matrix().transform_vector3(glam::Vec3::Z);
        assert!((up - glam::Vec3::Y).length() < 1e-5, "the floor's face looks up: {up}");
        let key = part("key-light");
        assert!(key.transform.position[0] < 0. && key.transform.position[1] > 0., "top left");
        let travels = key.transform.matrix().transform_vector3(-glam::Vec3::Z).normalize();
        assert!(travels.x > 0. && travels.y < 0., "its light goes right and down: {travels}");
    }

    #[test]
    fn a_new_scene_is_a_copy_with_its_own_id_name_and_toons_and_nothing_inherited() {
        let mut s = starter();
        s.version = Some(3);
        let copy = SceneDocument::started_from(&s, "duet", " Duet ", vec!["catpope".into()]);
        assert_eq!((copy.id.as_str(), copy.stage.name.as_str(), copy.toons.as_slice(), copy.version), ("duet", "Duet", &["catpope".to_string()][..], None));
        assert!(copy.based.is_none() && copy.overwrites.is_empty());
        assert_eq!((copy.parts, copy.holders, copy.camera), (s.parts.clone(), s.holders.clone(), s.camera.clone()));
        assert_eq!(started_as(&s), "started as Starter v3");
        assert!(SceneDocument::started_from(&s, "duet", "Duet", vec!["catpope".into()]).check_new().is_empty());
    }
}
