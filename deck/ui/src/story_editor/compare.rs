//! Compare: two variants (representations) of one story scene side by side on the stage, at the same shot or playhead.
//! Looking changes nothing stored; a pick from here goes the way every pick goes.
use super::look::look_pills;
use super::{representation_style, AnimaticFrame, SaveCamera, StageAction, StageHits, StageLayout, Story, Through};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use deck_story::story::{Pick, Representation, StoryScene};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compare {
    pub scene: String,
    pub reps: [String; 2],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompareAction {
    Show(Compare),
    Leave,
    /// the storyfront `by` picks this side's variant instead of the other's
    Pick { by: String, side: usize },
}

/// Where compare draws: the stage between the panels, a picture for each side, all of one size.
#[derive(Clone, Copy)]
pub struct CompareLayout {
    head: Rect,
    pub pictures: [Rect; 2],
    foot: f32,
}

/// the variants that have a picture to compare
fn variants(scene: &StoryScene) -> Vec<&Representation> {
    let drawn = |rep: &&Representation| matches!(rep, Representation::Scene { .. } | Representation::Still { .. } | Representation::Sketch { .. });
    scene.representations.iter().filter(drawn).collect()
}

impl CompareLayout {
    pub fn new(t: &Tokens, stage: StageLayout, fronts: usize) -> Self {
        let whole = stage.whole();
        let (row, gap) = (t.size.row, t.size.gap);
        let top = whole.y + 2.0 * row + gap;
        // a row for each storyfront and one for what the save says
        let h = (whole.h - 2.0 * row - 2.0 * gap - (fronts + 1) as f32 * (row + t.size.pad)).max(2.0 * row);
        let w = (whole.w - gap) * 0.5;
        Self {
            head: Rect { h: row, ..whole },
            pictures: [whole.x, whole.x + w + gap].map(|x| Rect { x, y: top, w, h }),
            foot: top + h + t.size.pad,
        }
    }
}

impl Story {
    /// The two variants on the stage, if it compares: those of the story scene it stands at.
    pub fn comparing(&self, animatic: Option<&AnimaticFrame>) -> Option<(&StoryScene, [&Representation; 2])> {
        let compare = self.binding.compare.as_ref()?;
        if self.compare_at(animatic)? != compare.scene {
            return None;
        }
        let scene = self.scene_by_id(&compare.scene)?;
        let of = |id: &str| variants(scene).into_iter().find(|rep| rep.id() == id);
        Some((scene, [of(&compare.reps[0])?, of(&compare.reps[1])?]))
    }

    fn compare_at<'a>(&'a self, animatic: Option<&'a AnimaticFrame>) -> Option<&'a str> {
        animatic.map(|frame| frame.scene.as_str()).or_else(|| Some(self.shot_key()?.scene.as_str())).or(self.scene.as_deref())
    }

    /// What Compare would show here: the variant on the stage and the next one. None with fewer than two.
    pub fn to_compare(&self, animatic: Option<&AnimaticFrame>) -> Option<Compare> {
        let scene = self.scene_by_id(self.compare_at(animatic)?)?;
        let variants = variants(scene);
        if variants.len() < 2 {
            return None;
        }
        let shown = if animatic.is_some() || self.shot_key().is_some() { Some(scene.canon.as_str()) } else { self.representation.as_deref() };
        let first = variants.iter().position(|rep| Some(rep.id()) == shown).unwrap_or(0);
        let reps = [first, (first + 1) % variants.len()].map(|i| variants[i].id().to_string());
        Some(Compare { scene: scene.id.clone(), reps })
    }

    /// The camera both sides are seen through: the shot's, or each scene's own where the shot has none.
    pub fn compare_through<'a>(&'a self, animatic: Option<&'a AnimaticFrame>) -> Through<'a> {
        let camera = match animatic {
            Some(frame) => frame.camera.as_deref(),
            None => self.camera(),
        };
        camera.map_or(Through::Scene, Through::Shot)
    }

    /// `side` with the next (or the previous) variant the other side does not show
    fn turned(&self, side: usize, step: usize) -> Option<Compare> {
        let mut compare = self.binding.compare.clone()?;
        let ids: Vec<&str> = variants(self.scene_by_id(&compare.scene)?).iter().map(|rep| rep.id()).collect();
        let at = ids.iter().position(|id| *id == compare.reps[side])?;
        let next = (1..ids.len()).map(|n| ids[(at + n * step) % ids.len()]).find(|id| *id != compare.reps[1 - side])?;
        compare.reps[side] = next.into();
        Some(compare)
    }

    pub(super) fn leave_compare(&mut self) -> bool {
        self.binding.compare.take().is_some()
    }

    /// The chapter with `by`'s pick on this side's variant. A pick of the other side's moves here and keeps its look;
    /// `by`'s picks of further representations stay.
    pub(super) fn compare_save(&self, by: &str, side: usize) -> Option<SaveCamera> {
        let compare = self.binding.compare.as_ref()?;
        let scene = self.scene_by_id(&compare.scene)?;
        let [rep, other] = [side, 1 - side].map(|i| compare.reps[i].as_str());
        if picked(scene, by, rep) {
            return None;
        }
        let is_scene = matches!(scene.representations.iter().find(|r| r.id() == rep)?, Representation::Scene { .. });
        let moved = scene.picks.iter().position(|p| p.by == by && p.rep == other);
        let look = is_scene.then(|| moved.and_then(|i| scene.picks[i].look.clone()).unwrap_or_else(|| self.stage_look().into()));
        let pick = serde_json::to_value(Pick { by: by.into(), rep: rep.into(), look }).ok()?;
        self.pick_save(&scene.id, |picks: &mut Vec<Value>| {
            match moved {
                Some(i) => *picks.get_mut(i)? = pick,
                None => picks.push(pick),
            }
            Some(())
        })
    }

    /// the stage's way into compare, where its story scene has two variants
    pub fn draw_compare_button(&self, d: &mut DrawList, t: &Tokens, stage: StageLayout, animatic: Option<&AnimaticFrame>, pointer: (f32, f32), hits: &mut StageHits) {
        let Some(compare) = self.to_compare(animatic) else { return };
        let (label, row) = ("Compare", t.size.row);
        let w = controls::button_width(d, t, label);
        let room = stage.whole();
        let r = Rect { x: room.x + room.w - t.size.pad - w, y: room.y + t.size.pad, w, h: row };
        let state = if r.has(pointer.0, pointer.1) { "hover" } else { "rest" };
        controls::button(d, t, (r.x, r.y, row), label, "button_plain", state);
        hits.push((r, StageAction::Compare(CompareAction::Show(compare))));
    }

    pub fn compare_layout(&self, t: &Tokens, stage: StageLayout) -> CompareLayout {
        CompareLayout::new(t, stage, self.fronts().len())
    }

    /// Everything of compare but the pictures; `status` = why a side has none.
    pub fn draw_compare(&self, d: &mut DrawList, t: &Tokens, layout: &CompareLayout, (animatic, status): (Option<&AnimaticFrame>, [Option<String>; 2]), pointer: (f32, f32), hits: &mut StageHits) {
        let Some((scene, reps)) = self.comparing(animatic) else { return };
        let (row, pad) = (t.size.row, t.size.pad);
        let head = layout.head;
        let state = |r: Rect| if r.has(pointer.0, pointer.1) { "hover" } else { "rest" };
        let close = Rect { x: head.x + head.w - row, w: row, ..head };
        if reps.iter().any(|rep| matches!(rep, Representation::Scene { .. })) {
            look_pills(d, t, (head.x, head.y), self.stage_look(), StageAction::ViewLook, hits);
            let shot = self.stage_shot(animatic).and_then(|(_, shot)| shot).map_or("Scene camera", |shot| shot.id.as_str());
            let right = layout.pictures[1];
            let shot = controls::fit_sans(d, t.size.font, shot, (close.x - right.x - pad).max(0.0));
            d.sans(right.x, head.y + pad, t.size.font, &shot, t.color.muted);
        }
        controls::icon_button_in(d, t, close, "close", state(close));
        hits.push((close, StageAction::Compare(CompareAction::Leave)));

        let ready = self.can_pick();
        for (side, (rep, picture)) in reps.into_iter().zip(layout.pictures).enumerate() {
            let mut x = picture.x;
            let y = picture.y - row;
            for (text, step) in [("‹", variants(scene).len() - 1), ("›", 1)] {
                let Some(next) = self.turned(side, step) else { continue };
                let r = controls::button(d, t, (x, y, row), text, "button_quiet", "rest");
                x = r.x + r.w + pad;
                hits.push((r, StageAction::Compare(CompareAction::Show(next))));
            }
            let by_any = scene.picks.iter().any(|pick| pick.rep == rep.id());
            let (kind, _) = representation_style(rep);
            let name = controls::fit_sans(d, t.size.font, &format!("{kind} ({})", rep.id()), (picture.x + picture.w - x).max(0.0));
            d.sans(x, y + pad, t.size.font, &name, if by_any { t.color.text } else { t.color.muted });
            let ink = if by_any { t.color.text } else { t.color.line };
            d.outline(picture.x, picture.y, picture.w, picture.h, (t.size.radius, t.size.rem(0.06)), ink);
            if let Some(why) = &status[side] {
                let why = controls::fit_sans(d, t.size.font, why, picture.w - 2.0 * pad);
                let at = picture.x + (picture.w - d.sans_width(t.size.font, &why)) * 0.5;
                d.sans(at, picture.y + picture.h * 0.5, t.size.font, &why, t.color.muted);
            }
            let mut y = layout.foot;
            for by in self.fronts() {
                let on = picked(scene, by, rep.id());
                let label = if on { format!("Picked for {by}") } else { format!("Pick for {by}") };
                let label = controls::fit_sans(d, t.size.font, &label, picture.w - 3.0 * pad);
                let r = Rect { x: picture.x, y, w: controls::button_width(d, t, &label), h: row };
                let look = if on { "on" } else if ready { state(r) } else { "disabled" };
                controls::button(d, t, (r.x, r.y, row), &label, "button_plain", look);
                if ready && !on {
                    hits.push((r, StageAction::Compare(CompareAction::Pick { by: by.into(), side })));
                }
                y += row + pad;
            }
        }
        let y = layout.foot + self.fronts().len() as f32 * (row + pad);
        let mut x = head.x;
        if self.stale_chapter() {
            let r = controls::button(d, t, (x, y, row), "Reload chapter", "button_plain", "rest");
            x = r.x + r.w + pad;
            hits.push((r, StageAction::Reload));
        }
        if let Some(message) = &self.binding.message {
            let message = controls::fit_sans(d, t.size.small, message, (head.x + head.w - x).max(0.0));
            d.sans(x, y + pad, t.size.small, &message, t.color.muted);
        }
    }
}

fn picked(scene: &StoryScene, by: &str, rep: &str) -> bool {
    scene.picks.iter().any(|pick| pick.by == by && pick.rep == rep)
}
