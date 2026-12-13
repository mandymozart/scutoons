use super::{DraftTarget, KeyField, KeyLayer, Level, Pick, Read, SceneKeys, Story};
use deck_core::curve::{Curve, TimeBase};
use deck_core::units::Unit;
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
    /// the value without keys, and what it is in; none where it is not known
    pub(super) plain: Option<KeyField>,
    /// how a based scene's keys stand to its base's
    pub(super) layer: Option<KeyLayer>,
}

impl Story {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn animatic_songs(&self, scene: &str) -> impl Iterator<Item = (&str, &str, f64)> + '_ {
        self.scene_by_id(scene).into_iter().flat_map(|scene| &scene.representations)
            .filter_map(|rep| match rep {
                Representation::Song { id, reference, at, .. } => Some((id.as_str(), reference.as_str(), at.unwrap_or(0.0))),
                _ => None,
            })
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn animatic_song(&self, scene: &str, seconds: f64) -> Option<(&str, &str, f64)> {
        let mut playing = self.animatic_songs(scene).filter_map(|(id, reference, start)| {
            Some((id, reference, self.media.lane(reference, start)?.source_time(seconds)?))
        });
        let song = playing.next()?;
        playing.next().is_none().then_some(song)
    }

    pub(in crate::story_editor) fn cut_context(&self) -> Option<(&StoryScene, Option<&Representation>)> {
        let id = match &self.level {
            Level::Scenes => return None,
            Level::Shots(id) => id,
            Level::Slices(key) => &key.scene,
            Level::Page { scene, .. } => scene,
            Level::Keys(key) => &key.scene,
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

    /// The media lanes of the cut: each song and video with its file. A canvas slot (`generator:<id>`) plays the
    /// version its pick names, as the host set it from the core (`set_canvas_shows`); with nothing picked it keeps its
    /// `generator:` address, which no file answers, so its lane shows the "Not rendered" gap (#1121).
    pub(super) fn media_slots(&self) -> impl Iterator<Item = MediaSlot> + '_ {
        self.cut_context()
            .into_iter()
            .flat_map(|(scene, _)| scene.representations.iter().map(move |rep| (scene, rep)))
            .filter_map(|(scene, rep)| {
                let (id, reference, at) = match rep {
                    Representation::Song {
                        id, reference, at, ..
                    }
                    | Representation::Video {
                        id, reference, at, ..
                    } => (id, reference, at),
                    _ => return None,
                };
                let shown = reference
                    .starts_with("generator:")
                    .then(|| self.canvas_shows.get(&(scene.id.clone(), id.clone())))
                    .flatten();
                Some(MediaSlot {
                    id: id.clone(),
                    reference: shown.unwrap_or(reference).clone(),
                    start: at.unwrap_or(0.0),
                })
            })
    }

    /// The media slots of the cut that a canvas fills (`generator:<id>`), as (story scene, representation): the host
    /// asks the core what each shows and hands the answers to `set_canvas_shows`.
    pub fn canvas_media_slots(&self) -> Vec<(String, String)> {
        self.cut_context()
            .into_iter()
            .flat_map(|(scene, _)| scene.representations.iter().map(move |rep| (scene, rep)))
            .filter_map(|(scene, rep)| match rep {
                Representation::Song { id, reference, .. } | Representation::Video { id, reference, .. }
                    if reference.starts_with("generator:") =>
                {
                    Some((scene.id.clone(), id.clone()))
                }
                _ => None,
            })
            .collect()
    }

    /// What the canvas slots of the cut show now (`canvas_media_slots`, answered by the core); a slot left out shows
    /// nothing picked. `true` = it changed.
    pub fn set_canvas_shows(&mut self, shows: std::collections::BTreeMap<(String, String), String>) -> bool {
        if self.canvas_shows == shows {
            return false;
        }
        self.canvas_shows = shows;
        true
    }

    pub fn timeline_media_refs(&self) -> Vec<String> {
        let mut refs: Vec<_> = self.media_slots().map(|slot| slot.reference).collect();
        refs.sort();
        refs.dedup();
        refs
    }

    pub fn timeline_history_reads(&self) -> Vec<Read> {
        let (Some(key), Some(chapter)) = (&self.chapter, self.current_chapter()) else {
            return Vec::new();
        };
        let versions = std::cell::RefCell::new(std::collections::BTreeSet::new());
        let read = |scene: &StoryScene, rep: &Representation| {
            chapter.timing(&scene.id, None, Some(rep.id()), &|_, version| {
                versions.borrow_mut().insert(version);
                None
            });
        };
        match self.cut_context() {
            Some((scene, Some(rep))) => read(scene, rep),
            None if matches!(self.level, Level::Scenes) => {
                for scene in &chapter.scenes {
                    if let Some(rep) = origin(scene) {
                        read(scene, rep);
                    }
                }
            }
            _ => {}
        }
        versions
            .into_inner()
            .into_iter()
            .map(|id| Read::ChapterAt(key.clone(), id))
            .filter(|read| !self.has(read))
            .collect()
    }

    pub(in crate::story_editor) fn historical_representation(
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

    /// the scene row whose curves the timeline shows; none for a scene at a fixed version
    pub(in crate::story_editor) fn curve_target(&self) -> Option<DraftTarget> {
        let (_, Some(Representation::Scene { reference, .. })) = self.cut_context()? else {
            return None;
        };
        let id = reference.strip_prefix("scene:").filter(|id| !id.contains('@'))?;
        Some(DraftTarget::Scene(id.into()))
    }

    pub(super) fn curve_projection(&self) -> (Option<DraftTarget>, Vec<CurveLane>) {
        let Some((_, Some(Representation::Scene { reference, .. }))) = self.cut_context() else {
            return (None, Vec::new());
        };
        let target = self.curve_target();
        let doc = target
            .as_ref()
            .and_then(|target| self.timeline_document(target));
        if doc.is_none_or(|doc| !doc["based"].is_null()) {
            if let Some(keys) = doc.and(reference.strip_prefix("scene:")).and_then(|id| self.scene_keys(id)) {
                return (target, self.layered(reference, keys));
            }
            let curves = self.stage_curves.as_ref().filter(|(name, _)| name == reference);
            let rows = curves.into_iter().flat_map(|(_, curves)| curves).map(|(field, curve)| CurveLane {
                field: field.clone(),
                curve: curve.clone(),
                plain: camera_of(field).map(|_| metres(0.0)),
                layer: None,
            });
            return (target, rows.collect());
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
                    plain: camera_distance(doc, field).map(metres),
                    layer: None,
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
                            plain: Some(metres(value)),
                            layer: None,
                        },
                    );
                }
            }
        }
        (target, rows)
    }

    /// A based scene's curves: the base's entities first, the added ones after them; the camera looked through has its
    /// distance to key, and a field of an added entity chosen to be keyed its lane. With the base's keys shown: those alone.
    fn layered(&self, reference: &str, keys: &SceneKeys) -> Vec<CurveLane> {
        let scene = reference.strip_prefix("scene:").unwrap_or(reference);
        let added = |field: &str| keys.added.iter().flat_map(|e| &e.fields).find(|(address, _)| address == field).map(|(_, plain)| *plain);
        let plain = |field: &str| added(field).or_else(|| camera_of(field).map(|id| metres(keys.distances.get(id).copied().unwrap_or_default())));
        if let Some((_, curves)) = keys.base.as_ref().filter(|_| self.shows_base(scene)) {
            let row = |(field, curve): (&String, &Curve)| CurveLane { field: field.clone(), curve: curve.clone(), plain: plain(field), layer: None };
            return curves.iter().map(row).collect();
        }
        let lane = |field: &str, layer: &KeyLayer| CurveLane {
            field: field.into(),
            curve: layer.curve.clone(),
            plain: plain(field),
            layer: Some(layer.clone()),
        };
        let mut curves = keys.curves.clone();
        for (field, _) in keys.added.iter().flat_map(|e| &e.fields).filter(|(field, _)| self.keys_started(scene, field)) {
            curves.entry(field.clone()).or_insert_with(|| KeyLayer { curve: Curve::new(TimeBase::Seconds), added: true, ..KeyLayer::default() });
        }
        let mut rows: Vec<_> = curves.iter().map(|(field, layer)| lane(field, layer)).collect();
        rows.sort_by_key(|row| row.layer.as_ref().is_some_and(|layer| layer.added));
        if let Some(camera) = self.camera().filter(|id| keys.distances.contains_key(*id)) {
            let field = format!("camera.shot.{camera}.distance");
            if !curves.contains_key(&field) {
                rows.insert(0, lane(&field, &KeyLayer { curve: Curve::new(TimeBase::Seconds), ..KeyLayer::default() }));
            }
        }
        rows
    }
}

fn metres(value: f64) -> KeyField {
    KeyField { value, unit: Some(Unit::Metres) }
}

pub(super) fn camera_of(field: &str) -> Option<&str> {
    field.strip_prefix("camera.shot.")?.strip_suffix(".distance")
}

fn camera_distance(doc: &Value, field: &str) -> Option<f64> {
    let id = camera_of(field)?;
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

/// A shot's length as the timeline plays it (the shot Inspector's Length, #1184): through the representation the
/// timeline shows for its scene, else its origin.
pub(in crate::story_editor) fn shot_seconds(story: &Story, scene: &StoryScene, shot: &str) -> Option<f64> {
    let rep = story.cut_context().filter(|(shown, _)| shown.id == scene.id).and_then(|(_, rep)| rep).or_else(|| origin(scene));
    Some(shot_length(story, story.current_chapter()?, &scene.id, shot, rep))
}

/// The Action lane (#1184, U16): each shot's action under its clip, read along the chapter's languages; the picked
/// shot's bright. `None` off the Shots level.
pub(super) fn action_texts(story: &Story, items: &[(String, Pick)], ranges: &[(f64, f64)]) -> Option<Vec<(String, f64, f64, bool)>> {
    let Level::Shots(_) = &story.level else { return None };
    let chain = story.script_locales();
    let picked = story.shot_key();
    Some(
        items
            .iter()
            .zip(ranges)
            .filter_map(|((_, pick), &(start, end))| {
                let Pick::Shot(key) = pick else { return None };
                let shot = story.scene_by_id(&key.scene)?.shots.iter().find(|shot| shot.id == key.shot)?;
                let text = shot.action_text(&chain).unwrap_or_default().to_string();
                Some((text, start, end, picked == Some(key)))
            })
            .collect(),
    )
}

fn origin(scene: &StoryScene) -> Option<&Representation> {
    scene.representations.iter().find(|rep| rep.id() == scene.canon)
}

fn shot_lengths<'a>(
    story: &'a Story,
    chapter: &'a StoryChapter,
    scene: &'a StoryScene,
    rep: Option<&'a Representation>,
) -> impl Iterator<Item = f64> + 'a {
    scene.shots.iter().map(move |shot| shot_length(story, chapter, &scene.id, &shot.id, rep))
}

#[cfg(not(target_arch = "wasm32"))]
pub(in crate::story_editor) fn origin_shot<'a>(
    story: &'a Story, scene: &'a StoryScene, seconds: f64,
) -> Option<&'a deck_story::story::Shot> {
    let spans = shot_spans(story, scene)?;
    spans.iter().find(|(_, start, length)| seconds < start + length).or(spans.last()).map(|(shot, ..)| *shot)
}

/// Each shot of story scene `scene` with its start and length (s) as the animatic plays it, in order from 0 s.
#[cfg(not(target_arch = "wasm32"))]
pub(in crate::story_editor) fn shot_spans<'a>(
    story: &'a Story, scene: &'a StoryScene,
) -> Option<Vec<(&'a deck_story::story::Shot, f64, f64)>> {
    let mut at = 0.0;
    let lengths = shot_lengths(story, story.current_chapter()?, scene, origin(scene));
    Some(scene.shots.iter().zip(lengths).map(|(shot, length)| {
        let start = at;
        at += length;
        (shot, start, length)
    }).collect())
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
                    .map_or(0.0, |scene| shot_lengths(story, chapter, scene, origin(scene)).sum()),
                Pick::Shot(key) => shot_length(story, chapter, &key.scene, &key.shot, rep),
                _ => STILL_SECONDS,
            };
            let start = at;
            at += if length > 0.0 { length } else { STILL_SECONDS };
            (start, at)
        })
        .collect()
}
