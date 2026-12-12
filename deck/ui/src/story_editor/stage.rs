use super::{StageAction, Story, Through};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::{controls, floats::Floats};
use deck_story::story::{Look, SceneLook, INK, INK_NAME};

pub type StageHits = Vec<(Rect, StageAction)>;

pub fn stage_hit(hits: &StageHits, x: f32, y: f32) -> Option<StageAction> {
    hits.iter()
        .rev()
        .find(|(r, _)| r.has(x, y))
        .map(|(_, action)| action.clone())
}

/// The looks a stage offers: the three built-in ones, then Ink from the Library. A picked Library look is its own
/// value after them: even one this deck does not carry stays visible as itself, never narrowed or dropped.
pub(super) fn look_pills(
    d: &mut DrawList,
    t: &Tokens,
    (x, y): (f32, f32),
    current: &Look,
    action: impl Fn(Look) -> StageAction,
    hits: &mut StageHits,
) {
    let ink = Look::parse(INK).expect("Ink's address");
    let mut values = vec![SceneLook::Blocking.into(), SceneLook::Previs.into(), SceneLook::Detail.into(), ink.clone()];
    if current.builtin().is_none() && *current != ink {
        values.push(current.clone());
    }
    let names: Vec<&str> = values.iter().map(|look| if look.word() == INK { INK_NAME } else { look.name() }).collect();
    let on = values.iter().position(|look| look == current).unwrap_or(usize::MAX);
    let rects = controls::pills(d, t, x, y, t.size.row, &names, on);
    hits.extend(rects.into_iter().zip(values.into_iter().map(action)));
}

#[derive(Clone, Copy)]
pub struct StageLayout {
    /// the 3D stage itself: the whole window or host surface, under the floating chrome
    pub scene: Rect,
    pub camera: Rect,
    side: Rect,
    /// the room the floating stage controls take: between the panels, never under them
    free: Rect,
}

impl StageLayout {
    /// the room compare takes, both pictures' places together
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn whole(&self) -> Rect {
        self.free
    }

    /// `stage` is the whole window or host surface the 3D picture fills. `area` is the workspace's
    /// free chrome inside it (below the bar, above the timeline): the camera card and controls stay there.
    pub fn new(t: &Tokens, stage: Rect, area: Rect, panels: &Floats) -> Option<Self> {
        let gap = t.size.gap;
        let mut left = area.x + gap;
        let mut right = area.x + area.w - gap;
        if let Some(tree) = panels.view(super::STORY_PANEL.id).map(|p| p.whole) {
            if tree.x < area.x + area.w * 0.3 {
                left = left.max(tree.x + tree.w + gap);
            }
        }
        if let Some(inspector) = panels.view(super::INSPECTOR_PANEL.id).map(|p| p.whole) {
            if inspector.x > area.x + area.w * 0.6 && inspector.x - gap - left >= t.size.rem(20.0) {
                right = right.min(inspector.x - gap);
            }
        }
        let w = right - left;
        let h = area.h - 2.0 * gap;
        if stage.w <= 0.0 || stage.h <= 0.0 || w < t.size.rem(20.0) || h < 7.0 * t.size.row {
            return None;
        }
        let side_w = (w * 0.36).clamp(t.size.rem(12.0), t.size.rem(20.0));
        let y = area.y + gap;
        let header = 2.0 * t.size.row;
        let footer = 3.0 * t.size.row;
        let side = Rect {
            x: right - side_w,
            y,
            w: side_w,
            h,
        };
        Some(Self {
            scene: stage,
            camera: Rect {
                x: side.x + t.size.pad,
                y: y + header,
                w: side_w - 2.0 * t.size.pad,
                h: h - header - footer,
            },
            side,
            free: Rect { x: left, y, w, h },
        })
    }
}

pub struct CameraMark {
    pub id: String,
    /// Projection in the overview, in fractions of the viewport.
    pub eye: (f32, f32),
    pub sight: Option<((f32, f32), (f32, f32))>,
}

/// A line of the working floor in the overview, in fractions of the viewport; true: its rim.
pub type FloorLine = ((f32, f32), (f32, f32), bool);

/// An open holder's mark in the overview: the box where its blocking figure would stand, in fractions of the viewport
/// (left, top, width, height) and its name. The editor's hint (#1222, owner 2026-12-10): a playing deck shows nothing in
/// an open holder and the core's cast stays as it is; the editor draws the empty slot instead, as it does on every screen.
#[derive(Clone, Debug, PartialEq)]
pub struct HolderMark {
    pub id: String,
    pub at: (f32, f32, f32, f32),
}

pub struct StagePicture<'a> {
    pub cameras: &'a [String],
    pub marks: &'a [CameraMark],
    /// the working floor where the place has no set: the editor's mark, never in a playback
    pub floor: &'a [FloorLine],
    /// the holders this scene's use does not fill: the editor's hint, never in a playback
    pub open: &'a [HolderMark],
    pub error: Option<&'a str>,
}

impl Story {
    pub fn draw_scene_stage(
        &self,
        d: &mut DrawList,
        t: &Tokens,
        layout: StageLayout,
        picture: StagePicture<'_>,
        pointer: (f32, f32),
        hits: &mut StageHits,
    ) {
        self.draw_stage_picture(d, t, layout, picture, (pointer, None), hits);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn draw_animatic_stage(
        &self, d: &mut DrawList, t: &Tokens, layout: StageLayout,
        picture: StagePicture<'_>, through: Through<'_>, hits: &mut StageHits,
    ) {
        self.draw_stage_picture(d, t, layout, picture, ((f32::NAN, f32::NAN), Some(through)), hits);
    }

    fn draw_stage_picture(
        &self, d: &mut DrawList, t: &Tokens, layout: StageLayout,
        picture: StagePicture<'_>, (pointer, playback): ((f32, f32), Option<Through<'_>>),
        hits: &mut StageHits,
    ) {
        let StagePicture {
            cameras,
            marks,
            floor,
            open,
            error,
        } = picture;
        let camera = match playback.unwrap_or_else(|| self.through()) {
            Through::Shot(id) => Some(id),
            _ => None,
        };
        let editing = playback.is_none();
        let scene = layout.scene;
        let side = layout.side;
        let clip = d.current_clip();
        d.clip(Some(scene));
        let point = |(x, y): (f32, f32)| (scene.x + scene.w * x, scene.y + scene.h * y);
        if editing {
            for &(a, b, rim) in floor {
                let [r, g, bl, al] = t.color.text;
                d.segment(point(a), point(b), t.size.rem(0.06), [r, g, bl, al * if rim { 0.35 } else { 0.18 }]);
            }
            // an open holder: the dashed slot every screen marks an empty place with, where its figure would stand
            for mark in open {
                let (x, y, w, h) = mark.at;
                let r = Rect { x: scene.x + scene.w * x, y: scene.y + scene.h * y, w: scene.w * w, h: scene.h * h };
                if r.w < 2.0 || r.h < 2.0 || !scene.has(r.x + r.w * 0.5, r.y + r.h * 0.5) {
                    continue;
                }
                let [sr, sg, sb, sa] = t.color.surface;
                d.round_rect(r.x, r.y, r.w, r.h, t.size.radius, [sr, sg, sb, sa * 0.35]);
                let [ir, ig, ib, ia] = t.color.text;
                let ink = [ir, ig, ib, ia * 0.7];
                controls::dashed(d, r, t.size.rem(0.4), t.size.rem(0.09), ink);
                let icon = (r.w * 0.4).min(r.h * 0.6).min(t.size.row);
                d.icon(r.x + (r.w - icon) * 0.5, r.y + (r.h - icon) * 0.5, icon, "target", ink);
                let name = controls::fit_sans(d, t.size.small, &mark.id, r.w);
                d.sans(r.x + (r.w - d.sans_width(t.size.small, &name)) * 0.5, r.y + r.h + t.size.rem(0.25), t.size.small, &name, t.color.muted);
            }
        }
        for mark in marks {
            let (x, y) = point(mark.eye);
            if !scene.has(x, y) {
                continue;
            }
            let size = t.size.rem(1.25);
            let r = Rect {
                x: x - size * 0.5,
                y: y - size * 0.5,
                w: size,
                h: size,
            };
            let ink = if camera == Some(&mark.id) || r.has(pointer.0, pointer.1) {
                t.color.text
            } else {
                t.color.muted
            };
            if let Some((a, b)) = mark.sight {
                d.segment(point(a), point(b), t.size.rem(0.08), ink);
            }
            d.disc(x, y, size * 0.65, t.color.panel());
            d.icon(r.x, r.y, size, "camera", ink);
            if editing {
                hits.push((r, StageAction::Camera(mark.id.clone())));
            }
        }
        // looking is native-only and writes nothing; in editing the same row is drawn once more below with the
        // editing action on top, and the check runs still find the view action here
        #[cfg(not(target_arch = "wasm32"))]
        look_pills(d, t, (layout.free.x + t.size.pad, layout.free.y + t.size.pad), &self.stage_look(), StageAction::ViewLook, hits);
        d.clip(clip);
        if editing {
            look_pills(d, t, (layout.free.x + t.size.pad, layout.free.y + t.size.pad), &self.stage_look(), StageAction::Look, hits);
            if let Some((story_scene, rep)) = self.stage_selection() {
                let mut x = layout.free.x + t.size.pad;
                for pick in story_scene.picks.iter().filter(|pick| pick.rep == rep.id() && pick.look.is_some()) {
                    let r = controls::button(d, t, (x, layout.free.y + t.size.pad + t.size.row, t.size.row), &pick.by, "quiet",
                        if self.stage_storyfront() == Some(pick.by.as_str()) { "on" } else { "rest" });
                    x = r.x + r.w + t.size.pad;
                    hits.push((r, StageAction::Storyfront(pick.by.clone())));
                }
            }
        }
        d.outline(
            side.x,
            side.y,
            side.w,
            side.h,
            (t.size.radius, t.size.rem(0.06)),
            t.color.line,
        );
        let x = layout.camera.x;
        let row = t.size.row;
        d.sans(
            x,
            side.y + t.size.pad,
            t.size.font,
            "Through the camera",
            t.color.text,
        );
        let label = camera.unwrap_or(if playback == Some(Through::Unassigned) || self.selected_shot().is_some() {
            "Unassigned"
        } else {
            "Scene camera"
        });
        let can_step = editing && !cameras.is_empty();
        let y = layout.camera.y + layout.camera.h + t.size.pad;
        let mut label_x = x;
        if can_step {
            for (text, action) in [("‹", StageAction::Previous), ("›", StageAction::Next)] {
                let hit = controls::button(d, t, (label_x, y, row), text, "quiet", "rest");
                label_x = hit.x + hit.w + t.size.pad;
                hits.push((hit, action));
            }
        }
        let label = controls::fit_sans(
            d,
            t.size.font,
            label,
            (side.x + side.w - label_x - t.size.pad).max(0.0),
        );
        d.sans(label_x, y + t.size.pad, t.size.font, &label, t.color.text);
        let status = error
            .or(self.binding.message.as_deref().filter(|_| editing))
            .or_else(|| {
                camera
                    .filter(|id| !cameras.iter().any(|c| c == id))
                    .map(|_| "Camera shot is unavailable")
            })
            .or_else(|| {
                self.selected_shot()
                    .filter(|shot| editing && shot.camera.is_none())
                    .map(|_| "Choose a camera shot")
            });
        let action = if !editing {
            None
        } else if self.stale_chapter() {
            Some(("Reload chapter", StageAction::Reload))
        } else {
            self.can_assign(cameras)
                .then_some(("Assign camera shot", StageAction::Save))
        };
        if let Some((label, action)) = action {
            let hit = controls::button(d, t, (x, y + row, row), label, "primary", "rest");
            hits.push((hit, action));
        }
        if let Some(status) = status {
            let status = controls::fit_sans(d, t.size.small, status, layout.camera.w);
            d.sans(x, y + 2.0 * row, t.size.small, &status, t.color.muted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_kit::base::tokens::{Theme, BASE};

    #[test]
    fn stage_fills_the_window_while_its_controls_keep_the_workspace_room() {
        let t = Tokens::new(Theme::Night, BASE);
        let window = Rect { x: 0.0, y: 0.0, w: 1200.0, h: 800.0 };
        let workspace = Rect { x: 0.0, y: 48.0, w: 1200.0, h: 700.0 };
        let layout = StageLayout::new(&t, window, workspace, &Floats::new(&[])).unwrap();
        assert_eq!(layout.scene, window);
        assert!(layout.free.y >= workspace.y);
        assert!(layout.free.y + layout.free.h <= workspace.y + workspace.h);
        assert!(layout.camera.x >= layout.free.x);
        assert!(layout.camera.y >= layout.free.y);
        assert!(layout.camera.x + layout.camera.w <= layout.free.x + layout.free.w);
        assert!(layout.camera.y + layout.camera.h <= layout.free.y + layout.free.h);
    }

    /// #1222, owner 2026-12-10: the editor draws an open holder as a hint, a dashed slot with the Library's icon (DEFAULT-
    /// SCENE section 6: "on every screen an empty place is the dashed slot with the Library's icon"), where its figure would
    /// stand. A playback draws nothing there.
    #[test]
    fn an_open_holder_is_marked_only_in_the_editing_stage() {
        use deck_kit::base::draw::Prim;

        let story = Story::default();
        let window = Rect { x: 0.0, y: 0.0, w: 1200.0, h: 800.0 };
        let marks = [HolderMark { id: "a".into(), at: (0.25, 0.4, 0.1, 0.3) }];
        let marked = |theme, playback: bool| -> (Vec<Prim>, Vec<String>) {
            let t = Tokens::new(theme, BASE);
            let layout = StageLayout::new(&t, window, window, &Floats::new(&[])).unwrap();
            let picture = StagePicture { cameras: &[], marks: &[], floor: &[], open: &marks, error: None };
            let mut d = DrawList::new(0.5);
            let mut hits = Vec::new();
            if playback {
                story.draw_animatic_stage(&mut d, &t, layout, picture, Through::Scene, &mut hits);
            } else {
                story.draw_scene_stage(&mut d, &t, layout, picture, (f32::NAN, f32::NAN), &mut hits);
            }
            let prims = d.prims().to_vec();
            let texts = d
                .prims()
                .iter()
                .filter_map(|p| match p {
                    Prim::Text { start, end, .. } => Some(d.text_of(*start, *end).to_string()),
                    _ => None,
                })
                .collect();
            (prims, texts)
        };

        for theme in [Theme::Day, Theme::Night] {
            let (drawn, texts) = marked(theme, false);
            let target = drawn.iter().find_map(|p| match p {
                Prim::Icon { name: "target", .. } => Some(*p),
                _ => None,
            });
            let (x, y, size) = match target {
                Some(Prim::Icon { x, y, size, .. }) => (x, y, size),
                _ => panic!("{theme:?}: the open holder is no dashed slot with the Library's icon: {drawn:?}"),
            };
            assert!(x > window.w * 0.25 && y > window.h * 0.4, "{theme:?}: the icon sits in the mark's box, not at 0,0");
            assert!(size > 0.0 && size < window.w * 0.1, "{theme:?}: a small icon, not a picture");
            // a dashed slot: the box's outline is drawn as segments (the floor draws none here: it is empty)
            assert!(drawn.iter().filter(|p| matches!(p, Prim::Segment { .. })).count() >= 8, "{theme:?}: a dashed outline");
            assert!(texts.iter().any(|text| text == "a"), "{theme:?}: the open holder is named under its slot");
        }
        // a playback: the animatic draws no hint (a frame that goes out, a deck's picture, shows nothing in an open holder)
        let (played, texts) = marked(Theme::Day, true);
        assert!(!played.iter().any(|p| matches!(p, Prim::Icon { name: "target", .. })), "no hint in a playback");
        assert!(!texts.iter().any(|text| text == "a"), "no name in a playback");
    }
}
