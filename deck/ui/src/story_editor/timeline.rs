use super::edits::{KeyChange, KeyEdit, KeyLayer, SceneKeys};
use super::{DraftTarget, Level, Pick, Read, Story};
use deck_core::tempo::Config;
use deck_core::units::Unit;
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::timeline::{Clip, CutEdit, Event, KeyRow, Timeline};
use deck_story::story::Representation;
use projection::{camera_of, ranges, CurveLane, MediaSlot};
use serde_json::{json, Value};

mod probe;
mod projection;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use projection::origin_shot;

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
        lanes.extend(curves.iter().map(|row| {
            let name = camera_of(&row.field).map_or_else(
                || row.field.clone(),
                |camera| format!("Distance · {camera}"),
            );
            match &row.layer {
                // the entity by its id, its list left out: the header is short
                Some(layer) if layer.added => {
                    let name = name.strip_prefix("holder.").or_else(|| name.strip_prefix("node.")).unwrap_or(&name);
                    format!("Added: {}", name.replace('.', " "))
                }
                _ => name,
            }
        }));
        let clip_labels: Vec<_> = items.iter().map(|(label, _)| label.clone()).collect();
        if self.ranges != ranges
            || self.clip_labels != clip_labels
            || self
                .curves
                .iter()
                .map(lane_of)
                .ne(curves.iter().map(lane_of))
            || self.curve_target != target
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
        let edit_keys = target
            .as_ref()
            .is_some_and(|target| story.timeline_editable(target));
        for (i, row) in curves.iter().enumerate() {
            self.line.sync_key_row(
                i + 1,
                row.curve.clone(),
                row.distance.map(|_| Unit::Metres),
                row.distance,
                edit_keys,
            );
            let (base, styles) = row.layer.as_ref().map_or_else(Default::default, |layer| (layer.base.clone(), layer.styles.clone()));
            self.line.sync_key_base(i + 1, base, styles);
        }
        self.curves = curves;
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
        let mark = self.line.take_mark_choice();
        if let Some(target) = self.curve_target.clone() {
            if let (DraftTarget::Scene(scene), Some(choice)) = (&target, mark) {
                if let Some(row) = choice.lane.checked_sub(1).and_then(|i| self.curves.get(i)) {
                    let change = KeyChange::Mark { key: choice.key, take: choice.take };
                    story.ask_key_edit(KeyEdit { scene: scene.clone(), field: row.field.clone(), change });
                }
            }
            for (i, row) in self.curves.iter_mut().enumerate() {
                let Some(curve) = self
                    .line
                    .key_row(i + 1)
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

fn lane_of(row: &CurveLane) -> (&str, bool) {
    (&row.field, row.layer.as_ref().is_some_and(|layer| layer.added))
}

fn find<'a>(rows: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    rows.as_array_mut()?.iter_mut().find(|row| row["id"] == id)
}
