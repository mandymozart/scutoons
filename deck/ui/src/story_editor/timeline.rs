use super::edits::{KeyChange, KeyEdit, KeyField, KeyLayer, SceneKeys};
use super::{DraftTarget, Level, Pick, Read, Story};
use deck_core::tempo::Config;
use deck_core::units::Unit;
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::timeline::{Clip, CutEdit, Event, KeyRow, LaneText, Timeline};
use deck_story::story::Representation;
use projection::{action_texts, camera_of, ranges, CurveLane, MediaSlot};
use serde_json::{json, Value};

mod probe;
mod projection;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use projection::{origin_shot, shot_seconds};
#[cfg(not(target_arch = "wasm32"))]
pub(super) use projection::shot_spans;

pub(super) struct StoryLine {
    pub line: Timeline,
    chapter: DraftTarget,
    pub level: Level,
    clip_labels: Vec<String>,
    pub(super) ranges: Vec<(f64, f64)>,
    media: Vec<MediaSlot>,
    media_revision: Option<u64>,
    curve_target: Option<DraftTarget>,
    curves: Vec<CurveLane>,
    /// the added entities with fields not keyed yet, a lane each after the curves
    added: Vec<(String, Vec<String>)>,
    shown_base: bool,
    /// the first curve's lane: after the level's lane and, on the Shots level, the Action lane (#1184)
    first_curve: usize,
    pub tokens: Tokens,
}

impl StoryLine {
    pub fn for_story(story: &Story, old: Option<Self>, t: &Tokens) -> Option<Self> {
        let chapter = DraftTarget::Chapter(story.chapter.clone()?);
        let mut line = old
            .filter(|old| old.chapter == chapter && old.level == story.level)
            .unwrap_or_else(|| Self {
                line: Timeline::new(1.0, Vec::new(), Vec::new()),
                chapter,
                level: story.level.clone(),
                clip_labels: Vec::new(),
                ranges: Vec::new(),
                media: Vec::new(),
                media_revision: None,
                curve_target: None,
                curves: Vec::new(),
                added: Vec::new(),
                shown_base: false,
                first_curve: 1,
                tokens: t.clone(),
            });
        if line.tokens != *t {
            line.tokens = t.clone();
        }
        Some(line)
    }

    pub fn sync(&mut self, story: &Story, items: &[(String, Pick)]) {
        if self.line.dragging() {
            return;
        }
        let ranges = ranges(story, items);
        let mut duration = ranges.last().map_or(1.0, |(_, end)| *end);
        let slots: Vec<_> = story.media_slots().collect();
        let (target, curves) = story.curve_projection();
        let scene = match &target {
            Some(DraftTarget::Scene(id)) => Some(id.as_str()),
            _ => None,
        };
        let added = scene.map_or_else(Vec::new, |id| story.unkeyed(id, &curves));
        let (names, on) = scene.and_then(|id| story.key_layers(id)).unwrap_or_default();
        self.line.set_layers(names, on);
        let media_changed =
            self.media_revision != Some(story.media_revision()) || slots != self.media;
        if media_changed {
            self.line.set_media_lanes(
                slots
                    .iter()
                    .filter_map(|slot| story.media.lane(&slot.reference, slot.start))
                    .collect(),
            );
            self.media = slots;
            self.media_revision = Some(story.media_revision());
        }
        for slot in &self.media {
            duration = duration.max(slot.start + story.media.duration(&slot.reference));
        }
        let config = Config::default();
        let context = story.cut_context();
        let timing = story.current_chapter().and_then(|chapter| {
            let Some((scene, rep)) = context else {
                return chapter.timing.as_ref()?.tempo;
            };
            let shot = story
                .shot_key()
                .filter(|key| key.scene == scene.id)
                .map(|key| key.shot.as_str());
            chapter
                .timing(
                    &scene.id,
                    shot,
                    rep.map(Representation::id),
                    &|id, version| story.historical_representation(id, version),
                )?
                .tempo
        });
        let bpm = timing.unwrap_or(config.bpm);
        let refs = deck_core::units::Refs {
            bpm: Some(deck_core::tempo::clamp_bpm(bpm)),
            per_bar: Some(config.per_bar),
            ..Default::default()
        };
        for row in &curves {
            if let Some(last) = row.curve.keys().last() {
                if let Some(end) = deck_core::units::convert(
                    last.time,
                    row.curve.time_base().unit(),
                    Unit::Seconds,
                    &refs,
                ) {
                    duration = duration.max(end);
                }
            }
        }
        let label = self.level.label();
        let mut lanes = vec![label.into()];
        // the Action lane: each shot's action under its clip, read only (the Inspector edits it)
        let actions = action_texts(story, items, &ranges);
        if actions.is_some() {
            lanes.push("Action".into());
        }
        let first = lanes.len();
        lanes.extend(curves.iter().map(|row| {
            let name = camera_of(&row.field).map_or_else(
                || row.field.clone(),
                |camera| format!("Distance · {camera}"),
            );
            match &row.layer {
                Some(layer) if layer.added => format!("Added: {}", field_name(&row.field)),
                _ => name,
            }
        }));
        lanes.extend(added.iter().map(|(name, _)| format!("+ Added: {name}")));
        let clip_labels: Vec<_> = items.iter().map(|(label, _)| label.clone()).collect();
        if self.ranges != ranges
            || self.clip_labels != clip_labels
            || self
                .curves
                .iter()
                .map(lane_of)
                .ne(curves.iter().map(lane_of))
            || self.curve_target != target
            || self.added != added
            || self.line.duration() != duration
        {
            let clips = clip_labels
                .iter()
                .zip(&ranges)
                .map(|(label, &(start, end))| Clip {
                    lane: 0,
                    label: label.clone(),
                    start,
                    end,
                })
                .collect();
            if self.curve_target != target {
                self.line.clear_key_rows();
            }
            self.line.sync_content(duration, lanes, clips);
            self.ranges = ranges;
            self.clip_labels = clip_labels;
        }
        self.first_curve = first;
        self.line.set_lane_texts(
            actions
                .unwrap_or_default()
                .into_iter()
                .map(|(label, start, end, bright)| LaneText { lane: 1, label, start, end, bright })
                .collect(),
        );
        let edit_keys = target
            .as_ref()
            .is_some_and(|target| story.timeline_editable(target))
            && scene.is_none_or(|id| !story.shows_base(id));
        for (i, row) in curves.iter().enumerate() {
            self.line.sync_key_row(
                i + first,
                row.curve.clone(),
                row.plain.and_then(|plain| plain.unit),
                row.plain.map(|plain| plain.value),
                edit_keys,
            );
            let (base, styles) = row.layer.as_ref().map_or_else(Default::default, |layer| (layer.base.clone(), layer.styles.clone()));
            self.line.sync_key_base(i + first, base, styles);
        }
        // a field just chosen: its row opens for the first key
        let known = |field: &str| self.curves.iter().any(|row| row.field == field);
        let fresh = |row: &CurveLane| row.curve.is_empty() && !known(&row.field) && scene.is_some_and(|id| story.keys_started(id, &row.field));
        if let Some(i) = curves.iter().position(fresh).filter(|_| self.curve_target == target && !self.shown_base) {
            self.line.open_key_row(i + first);
        }
        self.shown_base = scene.is_some_and(|id| story.shows_base(id));
        self.curves = curves;
        self.added = added;
        self.curve_target = target;

        self.line.set_clock_tempo(Some((bpm, config.per_bar)));
        let chapter_editable = story.timeline_editable(&self.chapter);
        let origin = context.is_some_and(|(scene, rep)| {
            rep.is_none_or(|r| r.id() == scene.canon && r.based().is_none())
        });
        let shadowed_tempo = context.is_some_and(|(_, rep)| {
            rep.is_some_and(|r| r.timing().is_some_and(|t| t.tempo.is_some()))
        }) || story
            .selected_shot()
            .is_some_and(|shot| shot.timing.as_ref().is_some_and(|t| t.tempo.is_some()));
        self.line.set_tempo_editable(
            chapter_editable && (context.is_none() || origin) && !shadowed_tempo,
        );
        self.line
            .set_clips_read_only(!matches!(self.level, Level::Shots(_)));
        self.line
            .set_ordered_cut(chapter_editable && origin && matches!(self.level, Level::Shots(_)));
        self.line
            .set_media_editable(chapter_editable && matches!(self.level, Level::Shots(_)));
    }

    pub fn input(
        &mut self,
        story: &mut Story,
        items: &[(String, Pick)],
        area: Rect,
        event: Event<'_>,
    ) -> bool {
        let used = self.line.input(&self.tokens, area, event);
        if !used || self.line.dragging() {
            return used;
        }
        if let Some(tempo) = self.line.take_tempo_change() {
            let scene = story.cut_context().map(|(scene, _)| scene.id.clone());
            story.edit_timeline(self.chapter.clone(), "Set Story tempo", |doc| {
                let at = match scene.as_deref() {
                    Some(id) => find(doc.get_mut("scenes")?, id)?,
                    None => doc,
                };
                at["timing"]["tempo"] = json!(tempo);
                Some(())
            });
        }
        if let Some(edit) = self.line.take_cut_edit() {
            self.cut(story, items, edit);
            self.clip_labels.clear();
            self.media_revision = None;
        }
        if let (Some(DraftTarget::Scene(scene)), Some(layer)) = (&self.curve_target, self.line.take_layer_choice()) {
            story.show_base(scene, layer == 0);
            return used;
        }
        let mark = self.line.take_mark_choice();
        if let Some(target) = self.curve_target.clone() {
            if let (DraftTarget::Scene(scene), Some(choice)) = (&target, mark) {
                if let Some(row) = choice.lane.checked_sub(self.first_curve).and_then(|i| self.curves.get(i)) {
                    let change = KeyChange::Mark { key: choice.key, take: choice.take };
                    story.ask_key_edit(KeyEdit { scene: scene.clone(), field: row.field.clone(), change });
                }
            }
            for (i, row) in self.curves.iter_mut().enumerate() {
                let Some(curve) = self
                    .line
                    .key_row(i + self.first_curve)
                    .map(KeyRow::curve)
                    .filter(|curve| **curve != row.curve)
                else {
                    continue;
                };
                if let (DraftTarget::Scene(scene), Some(_)) = (&target, &row.layer) {
                    let change = KeyChange::Curve(curve.clone());
                    story.ask_key_edit(KeyEdit { scene: scene.clone(), field: row.field.clone(), change });
                    continue;
                }
                if story.edit_timeline(target.clone(), "Edit Story camera curve", |doc| {
                    doc["curve"][&row.field] = serde_json::to_value(curve).ok()?;
                    Some(())
                }) {
                    row.curve = curve.clone();
                }
            }
        }
        used
    }

    /// the added entity whose lane's header is at a point: its fields to choose from
    pub fn entity_at(&self, story: &Story, area: Rect, (x, y): (f32, f32)) -> Option<&[String]> {
        self.curve_target.as_ref().filter(|target| story.timeline_editable(target))?;
        let hit = |i: usize| self.line.lane_header_rect(&self.tokens, area, self.curves.len() + self.first_curve + i).is_some_and(|r| r.has(x, y));
        self.added.iter().enumerate().find(|(i, _)| hit(*i)).map(|(_, (_, fields))| fields.as_slice())
    }

    fn cut(&self, story: &mut Story, items: &[(String, Pick)], edit: CutEdit) {
        let Level::Shots(scene) = &self.level else {
            return;
        };
        let shot = |i: usize| match &items.get(i)?.1 {
            Pick::Shot(key) => Some(key.shot.as_str()),
            _ => None,
        };
        let reason = match edit {
            CutEdit::Move { .. } => "Move Story shot",
            CutEdit::Length { .. } => "Trim Story shot",
            CutEdit::Media { .. } => "Place Story media",
        };
        let rep = story.cut_context().and_then(|(_, rep)| rep);
        let length_override = match edit {
            CutEdit::Length { clip, .. } => shot(clip).and_then(|id| {
                let rep = rep?;
                rep.timing()?
                    .lengths
                    .contains_key(id)
                    .then_some(rep.id().to_owned())
            }),
            _ => None,
        };
        story.edit_timeline(self.chapter.clone(), reason, |doc| {
            let scene = find(doc.get_mut("scenes")?, scene)?;
            match edit {
                CutEdit::Move { from, to } => {
                    let shots = scene.get_mut("shots")?.as_array_mut()?;
                    let id = shot(from)?;
                    let from = shots.iter().position(|row| row["id"] == id)?;
                    if to >= shots.len() {
                        return None;
                    }
                    let moved = shots.remove(from);
                    shots.insert(to, moved);
                }
                CutEdit::Length { clip, seconds } => {
                    let id = shot(clip)?;
                    if let Some(rep) = &length_override {
                        find(scene.get_mut("representations")?, rep)?["timing"]["length"][id] =
                            json!(seconds);
                    } else {
                        find(scene.get_mut("shots")?, id)?["length"] = json!(seconds);
                    }
                }
                CutEdit::Media { lane, start } => {
                    find(scene.get_mut("representations")?, &self.media.get(lane)?.id)?["at"] =
                        json!(start);
                }
            }
            Some(())
        });
    }

    pub fn error_buttons(
        &self,
        story: &Story,
        d: &mut DrawList,
        t: &Tokens,
        area: Rect,
        pointer: (f32, f32),
    ) -> Vec<(Rect, DraftTarget, bool)> {
        let mut x = area.x + t.size.pad;
        let mut hits = Vec::new();
        for target in std::iter::once(&self.chapter).chain(self.curve_target.as_ref()) {
            let Some((error, conflict)) = story.timeline_error(target) else {
                continue;
            };
            let label = match (target, conflict) {
                (DraftTarget::Chapter(_), true) => "Reload chapter",
                (DraftTarget::Scene(_), true) => "Reload scene",
                (DraftTarget::Chapter(_), false) => "Retry chapter save",
                (DraftTarget::Scene(_), false) => "Retry scene save",
            };
            let y = area.y + area.h - t.size.row;
            let r = deck_kit::editor::controls::button(
                d,
                t,
                (x, y, t.size.row),
                label,
                "button",
                "rest",
            );
            let ink = if r.has(pointer.0, pointer.1) {
                t.color.text
            } else {
                t.color.warn
            };
            let error = deck_kit::editor::controls::fit_sans(
                d,
                t.size.small,
                error,
                (area.w / 2.0 - r.w - 3.0 * t.size.pad).max(0.0),
            );
            d.sans(
                r.x + r.w + t.size.pad,
                y + t.size.pad,
                t.size.small,
                &error,
                ink,
            );
            x += area.w / 2.0;
            hits.push((r, target.clone(), conflict));
        }
        hits
    }
}

impl Story {
    /// whose keys the timeline can show of a based scene: the base's, or its own over them
    fn key_layers(&self, scene: &str) -> Option<(Vec<String>, usize)> {
        let (base, _) = self.scene_keys(scene)?.base.as_ref()?;
        Some((vec![self.variant_name(base), self.variant_name(scene)], usize::from(!self.shows_base(scene))))
    }

    /// a scene by the variant that stands for it in the open chapter
    fn variant_name(&self, scene: &str) -> String {
        let reps = self.current_chapter().into_iter().flat_map(|c| &c.scenes).flat_map(|s| &s.representations);
        let is = |rep: &&Representation| matches!(rep, Representation::Scene { reference, .. } if reference.strip_prefix("scene:") == Some(scene));
        reps.into_iter().find(is).map_or(scene, Representation::id).into()
    }

    /// the entities a based scene adds, each with its fields that have no lane in `curves`
    fn unkeyed(&self, scene: &str, curves: &[CurveLane]) -> Vec<(String, Vec<String>)> {
        let Some(keys) = self.scene_keys(scene).filter(|_| !self.shows_base(scene)) else { return Vec::new() };
        let left = |fields: &[(String, KeyField)]| -> Vec<String> {
            fields.iter().map(|(field, _)| field.clone()).filter(|field| !curves.iter().any(|row| row.field == *field)).collect()
        };
        keys.added.iter().map(|e| (e.name.clone(), left(&e.fields))).filter(|(_, fields)| !fields.is_empty()).collect()
    }
}

/// a field's address as people read it: its entity by its id, the list left out
pub(super) fn field_name(address: &str) -> String {
    let address = ["holder.", "node.", "camera.shot."].iter().find_map(|list| address.strip_prefix(list)).unwrap_or(address);
    address.replace('.', " ")
}

fn lane_of(row: &CurveLane) -> (&str, bool) {
    (&row.field, row.layer.as_ref().is_some_and(|layer| layer.added))
}

fn find<'a>(rows: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    rows.as_array_mut()?.iter_mut().find(|row| row["id"] == id)
}
