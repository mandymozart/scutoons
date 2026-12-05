use super::{DraftTarget, Level, Pick, Read, Story};
use deck_core::curve::{Curve, TimeBase};
use deck_story::story::{Representation, StoryChapter, StoryScene};
use serde_json::Value;

const STILL_SECONDS: f64 = 5.0;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct MediaSlot {
    pub(super) id: String,
    pub(super) reference: String,
    pub(super) start: f64,
}

#[derive(PartialEq)]
pub(super) struct CurveLane {
    pub(super) field: String,
    pub(super) curve: Curve,
    pub(super) distance: Option<f64>,
}

impl Story {
    pub(super) fn cut_context(&self) -> Option<(&StoryScene, Option<&Representation>)> {
        let id = match &self.level {
            Level::Scenes => return None,
            Level::Shots(id) => id,
            Level::Slices(key) => &key.scene,
            Level::Keys(key) => &key.shot.scene,
        };
        let scene = self.scene_by_id(id)?;
        let rep = self
            .stage_selection()
            .filter(|(s, _)| s.id == *id)
            .map(|(_, r)| r)
            .or_else(|| {
                scene
                    .representations
                    .iter()
                    .find(|rep| rep.id() == scene.canon)
            });
        Some((scene, rep))
    }

    pub(super) fn media_slots(&self) -> impl Iterator<Item = MediaSlot> + '_ {
        self.cut_context()
            .into_iter()
            .flat_map(|(scene, _)| &scene.representations)
            .filter_map(|rep| {
                let (id, reference, at) = match rep {
                    Representation::Song {
                        id, reference, at, ..
                    }
                    | Representation::Video {
                        id, reference, at, ..
                    } => (id, reference, at),
                    _ => return None,
                };
                Some(MediaSlot {
                    id: id.clone(),
                    reference: reference.clone(),
                    start: at.unwrap_or(0.0),
                })
            })
    }

    pub fn timeline_media_refs(&self) -> Vec<String> {
        let mut refs: Vec<_> = self.media_slots().map(|slot| slot.reference).collect();
        refs.sort();
        refs.dedup();
        refs
    }

    pub fn timeline_history_reads(&self) -> Vec<Read> {
        let (Some(key), Some(chapter), Some((scene, Some(rep)))) =
            (&self.chapter, self.current_chapter(), self.cut_context())
        else {
            return Vec::new();
        };
        let versions = std::cell::RefCell::new(std::collections::BTreeSet::new());
        chapter.timing(&scene.id, None, Some(rep.id()), &|_, version| {
            versions.borrow_mut().insert(version);
            None
        });
        versions
            .into_inner()
            .into_iter()
            .map(|id| Read::ChapterAt(key.clone(), id))
            .filter(|read| !self.has(read))
            .collect()
    }

    pub(super) fn historical_representation(
        &self,
        id: &str,
        version: u32,
    ) -> Option<Representation> {
        self.chapter_history
            .get(&(self.chapter.clone()?, version))?
            .as_ref()?
            .representation(id)
            .cloned()
    }

    pub(super) fn curve_projection(&self) -> (Option<DraftTarget>, Vec<CurveLane>) {
        let Some((_, Some(Representation::Scene { reference, .. }))) = self.cut_context() else {
            return (None, Vec::new());
        };
        let target = reference
            .strip_prefix("scene:")
            .filter(|id| !id.contains('@'))
            .map(|id| DraftTarget::Scene(id.into()));
        let doc = target
            .as_ref()
            .and_then(|target| self.timeline_document(target));
        if doc.is_none_or(|doc| !doc["based"].is_null()) {
            if let Some((_, curves)) = self
                .stage_curves
                .as_ref()
                .filter(|(name, _)| name == reference)
            {
                return (
                    target,
                    curves
                        .iter()
                        .map(|(field, curve)| CurveLane {
                            field: field.clone(),
                            curve: curve.clone(),
                            distance: doc.and_then(|doc| camera_distance(doc, field)).or_else(
                                || {
                                    field
                                        .starts_with("camera.shot.")
                                        .then_some(0.0)
                                        .filter(|_| field.ends_with(".distance"))
                                },
                            ),
                        })
                        .collect(),
                );
            }
        }
        let Some(doc) = doc else {
            return (target, Vec::new());
        };
        let mut rows = Vec::new();
        if let Some(curves) = doc["curve"].as_object() {
            rows.extend(curves.iter().filter_map(|(field, curve)| {
                Some(CurveLane {
                    field: field.clone(),
                    curve: serde_json::from_value(curve.clone()).ok()?,
                    distance: camera_distance(doc, field),
                })
            }));
        }
        if let Some(camera) = self.selected_shot().and_then(|shot| shot.camera.as_deref()) {
            let field = format!("camera.shot.{camera}.distance");
            if !rows.iter().any(|row| row.field == field) {
                if let Some(value) = camera_distance(doc, &field) {
                    rows.insert(
                        0,
                        CurveLane {
                            field,
                            curve: Curve::new(TimeBase::Seconds),
                            distance: Some(value),
                        },
                    );
                }
            }
        }
        (target, rows)
    }
}

fn camera_distance(doc: &Value, field: &str) -> Option<f64> {
    let id = field
        .strip_prefix("camera.shot.")?
        .strip_suffix(".distance")?;
    doc.pointer("/camera/shot")?
        .as_array()?
        .iter()
        .find(|camera| camera["id"] == id)?["distance"]
        .as_f64()
}

fn shot_length(
    story: &Story,
    chapter: &StoryChapter,
    scene: &str,
    shot: &str,
    rep: Option<&Representation>,
) -> f64 {
    chapter
        .timing(
            scene,
            Some(shot),
            rep.map(Representation::id),
            &|id, version| story.historical_representation(id, version),
        )
        .and_then(|t| t.length)
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(STILL_SECONDS)
}

pub(super) fn ranges(story: &Story, items: &[(String, Pick)]) -> Vec<(f64, f64)> {
    let Some(chapter) = story.current_chapter() else {
        return Vec::new();
    };
    let rep = story.cut_context().and_then(|(_, rep)| rep);
    let mut at = 0.0;
    items
        .iter()
        .map(|(_, pick)| {
            let length = match pick {
                Pick::Scene(id) => story
                    .scene_by_id(id)
                    .into_iter()
                    .flat_map(|s| &s.shots)
                    .map(|shot| shot_length(story, chapter, id, &shot.id, None))
                    .sum::<f64>(),
                Pick::Shot(key) => shot_length(story, chapter, &key.scene, &key.shot, rep),
                _ => STILL_SECONDS,
            };
            let start = at;
            at += if length > 0.0 { length } else { STILL_SECONDS };
            (start, at)
        })
        .collect()
}
