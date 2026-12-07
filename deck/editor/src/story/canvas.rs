//! The Story workspace's Canvas float (#1114, TRANSFORMS §6): the one spore canvas of a representation's slot,
//! drawn and touched by the same deck-spores widget the rig canvas uses. The canvas is the story-scope level
//! `<scene>/<representation>` projected from the chapter draft (`results::story`, owner `story:<chapter>/<level>`);
//! picking, moving, grouping and deleting its run results writes back into the draft's `spore_results` through the
//! story's one draft mechanism (`story.edit_chapter`), so the usual save and reload follow. The authored spores and
//! wires come from the canvas the slot's `ref` names – the shipped Render canvas (`generator:render`, the Library's
//! "Scene to video" example): its "by hand" event spore's play runs the stub, which leaves a failed version marked
//! "not wired" until the render backend and the clone-for-slot picks land (later units of #1114). Gestures that
//! would edit the authored spores still do nothing.
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use deck_spores::input::{Event, Gesture};
use deck_spores::results::edit as result_edit;
use deck_spores::results::projection;
use deck_spores::results::story as result_story;
use deck_spores::weave::{self, Drawn};
use deck_spores::{view, Hit, State};
use deck_ui::story_editor::Story;
use protocol::spore_network::{End, Point};
use serde_json::Value;

/// The canvas's right-click offer: the result menu's rows and the command each asks (result_edit::menu).
struct CanvasMenu {
    at: (f32, f32),
    rows: Vec<(result_edit::Row, result_edit::Command)>,
    rects: Vec<Rect>,
}

/// A head button of the mark (#1154, TRANSFORMS §7a): Keep moves the review's `seen` up to the
/// base's current version (carried, as the mark computed it); Run again presses the play of the
/// canvas's "by hand" event spore.
#[derive(Clone, Copy)]
enum HeadButton {
    Keep(u32),
    RunAgain,
}

/// What the mark in the head says and offers (TRANSFORMS §5, §7a).
struct Mark {
    text: String,
    keep: Option<u32>,
    run: bool,
}

/// The Canvas float's state: the widget's view state, the projected level and its hits, the result pointer's drag
/// and an open menu. `source` redraws only when the slot's stored results change.
#[derive(Default)]
pub(crate) struct StoryCanvas {
    state: State,
    drawn: Option<Drawn>,
    source: Option<String>,
    pub(crate) hits: Vec<(Rect, Hit)>,
    pointer: result_edit::Pointer,
    /// a result item's drag is held (the pointer started on one)
    moving: bool,
    rem: f32,
    menu: Option<CanvasMenu>,
    last_at: (f32, f32),
    /// the mark's Keep / Run again pills in the head, laid out by `draw`
    head_buttons: Vec<(Rect, HeadButton)>,
}

impl StoryCanvas {
    fn chapter(story: &Story) -> Option<String> {
        story.chapter_key().map(|key| key.address())
    }

    /// One command of the canvas on the slot's results – a pick, a move, a group, a delete – through the same
    /// chapter draft save as every story edit.
    fn command(&self, story: &mut Story, command: result_edit::Command) -> bool {
        let Some(slot) = story.canvas_slot().cloned() else {
            return false;
        };
        let Some(chapter) = Self::chapter(story) else {
            return false;
        };
        if !story.edit_chapter("Save canvas results", move |doc| {
            result_story::edit(doc, &chapter, &slot.scene, &slot.representation, command)
                .ok()
                .filter(|changed| *changed)
                .map(|_| ())
        }) {
            story.status = Some("the chapter draft cannot take it now".into());
            return false;
        }
        true
    }

    /// A canvas event spore's play (`Gesture::Fire`): the run the wired start asks for, written into the draft's
    /// `spore_results` like a result edit – the stub marks it failed, "not wired".
    fn fire(&mut self, story: &mut Story, fire: End) {
        let Some(slot) = story.canvas_slot().cloned() else {
            return;
        };
        let Some(chapter) = Self::chapter(story) else {
            return;
        };
        let producer = self.drawn.as_ref().and_then(|drawn| {
            drawn
                .weave
                .threads
                .iter()
                .find(|t| t.from == fire)
                .map(|t| t.to.spore.clone())
        });
        let Some(producer) = producer else {
            story.status = Some("the event starts nothing on this canvas".into());
            return;
        };
        let near = projection::producer_anchor(&self.state, &producer, self.rem)
            .unwrap_or(Point { x: 0.0, y: 0.0 });
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        if !story.edit_chapter("Run the canvas", move |doc| {
            match result_story::run(doc, &chapter, &slot.scene, &slot.representation, &fire, near) {
                Ok(true) => Some(()),
                Ok(false) => None,
                Err(e) => {
                    *why_too.borrow_mut() = Some(e);
                    None
                }
            }
        }) || why.borrow().is_some()
        {
            let why = why.borrow_mut().take();
            story.status =
                Some(why.unwrap_or_else(|| "the chapter draft cannot take it now".into()));
        }
    }

    /// The canvas's "by hand" event: the Deck-driven event spore's play outlet that a thread leaves
    /// (`weave::event_outlet` answers it; `run` takes the thread's end). None = nothing to press.
    fn run_end(&self) -> Option<End> {
        let drawn = self.drawn.as_ref()?;
        drawn.weave.spores.iter().find_map(|spore| {
            let outlet = weave::event_outlet(spore)?;
            let end = End {
                spore: spore.id.clone(),
                port: outlet.id.clone(),
            };
            drawn
                .weave
                .threads
                .iter()
                .any(|thread| thread.from == end)
                .then_some(end)
        })
    }

    /// The base mark of TRANSFORMS §5 (#1154): "a new version waits for review" when an unpicked newer
    /// version exists (the pick spore by hand, or a wired pick that has not fired); "the made version
    /// is gone" when `made_by` names a take the results no longer hold (the pick cleared or the take
    /// deleted – the downstream result is orphaned, §7a); else "the base is at v…, reviewed up to v…"
    /// when the base moved past `based.seen`, offering Keep and Run again (§7a). The base's version is
    /// what the held drafts tell – a `scene:` base's draft version; a base the draft cannot date shows
    /// no mark.
    fn mark(&self, story: &Story) -> Option<Mark> {
        let slot = story.canvas_slot()?;
        let doc = story.canvas_doc()?;
        let chapter = Self::chapter(story)?;
        let review =
            result_story::review(doc, &chapter, &slot.scene, &slot.representation).ok()??;
        let run = self.run_end().is_some();
        if review.orphaned {
            return Some(Mark {
                text: "the made version is gone".into(),
                keep: None,
                run,
            });
        }
        if review.waiting {
            return Some(Mark {
                text: "a new version waits for review".into(),
                keep: None,
                run,
            });
        }
        let seen = review.seen.or(review.made_from)?;
        let base = result_story::base_of(doc, &slot.scene, &slot.representation)?;
        let at = base
            .address
            .strip_prefix("scene:")
            .and_then(|id| story.scene_draft_version(id))
            .and_then(|v| u32::try_from(v).ok())?;
        (at > seen).then(|| Mark {
            text: format!("the {} is at v{at}, reviewed up to v{seen}", base.label),
            keep: Some(at),
            run,
        })
    }

    /// Keep (#1154, TRANSFORMS §7a): the review's `seen` moves up to the base's current version through
    /// the same chapter draft save as every canvas edit.
    fn keep(&mut self, story: &mut Story, current: u32) {
        let Some(slot) = story.canvas_slot().cloned() else {
            return;
        };
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        if !story.edit_chapter("Keep the made result", move |doc| {
            match result_story::keep(doc, &slot.scene, &slot.representation, current) {
                Ok(true) => Some(()),
                Ok(false) => None,
                Err(e) => {
                    *why_too.borrow_mut() = Some(e);
                    None
                }
            }
        }) || why.borrow().is_some()
        {
            let why = why.borrow_mut().take();
            story.status =
                Some(why.unwrap_or_else(|| "the chapter draft cannot take it now".into()));
        }
    }

    /// Run again (#1154, TRANSFORMS §7a): presses the play of the canvas's "by hand" event spore –
    /// the same run as its play in the canvas.
    fn run_again(&mut self, story: &mut Story) {
        let Some(end) = self.run_end() else {
            story.status = Some("the canvas has no by-hand event to press".into());
            return;
        };
        self.fire(story, end);
    }

    /// Let go of what belonged to a slot no longer shown (a chapter or slot change, a new results document).
    fn sync(&mut self, story: &Story) {
        let signature = story.canvas_slot().map(|slot| {
            let level = result_story::level(&slot.scene, &slot.representation);
            let chapter = Self::chapter(story).unwrap_or_default();
            let canvas = story
                .canvas_doc()
                .and_then(|doc| result_story::canvas(doc, &slot.scene, &slot.representation))
                .unwrap_or("");
            let results = story
                .canvas_doc()
                .map(|doc| {
                    doc.get("spore_results")
                        .and_then(|map| map.get(&level))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                })
                .unwrap_or("<no-doc>");
            format!("{chapter}|{level}|{canvas}|{results}")
        });
        if self.source.as_deref() == signature.as_deref() {
            return;
        }
        self.source = signature;
        self.hits.clear();
        self.pointer.cancel();
        self.moving = false;
        self.menu = None;
        self.drawn = (|| {
            let slot = story.canvas_slot()?;
            let doc = story.canvas_doc()?;
            let chapter = Self::chapter(story)?;
            result_story::project(
                doc,
                &chapter,
                &slot.scene,
                &slot.representation,
                &slot.representation,
            )
            .ok()
            .map(|w| weave::graph(&w))
        })();
    }

    /// The canvas in the float's `area`: head, laid-out canvas, the slot's items drawn like the rig canvas's.
    pub(crate) fn draw(
        &mut self,
        story: &Story,
        d: &mut DrawList,
        t: &Tokens,
        area: Rect,
        cursor: (f32, f32),
    ) {
        self.sync(story);
        self.rem = t.size.rem(1.0);
        self.hits.clear();
        let Some(drawn) = &self.drawn else {
            let why = if story.canvas_slot().is_some() {
                "Load the chapter draft to see the slot's canvas."
            } else {
                "A representation's canvas opens from its Inspector."
            };
            let text = controls::fit_sans(d, t.size.font, why, area.w - 2.0 * t.size.pad);
            d.sans(
                area.x + t.size.pad,
                area.y + t.size.pad,
                t.size.font,
                &text,
                t.color.muted,
            );
            return;
        };
        let head = Rect {
            h: t.size.row.min(area.h),
            ..area
        };
        let canvas = Rect {
            y: area.y + head.h,
            h: (area.h - head.h).max(0.0),
            ..area
        };
        let empty = protocol::spore_network::Canvas::default();
        let preview = self
            .pointer
            .preview(cursor)
            .and_then(|edit| result_edit::preview_canvas(&drawn.weave, edit));
        let doc = preview
            .as_ref()
            .or(drawn.weave.canvas.as_ref())
            .unwrap_or(&empty);
        d.clip(Some(area));
        self.hits = view::head(
            d,
            t,
            &self.state,
            (&drawn.graph, &drawn.weave.levels),
            head,
            cursor,
        );
        self.head_buttons.clear();
        if let Some(mark) = self.mark(story) {
            // The mark text sits at the head's right edge, its Keep and Run again pills before it.
            let text = controls::fit_sans(d, t.size.font, &mark.text, head.w - 2.0 * t.size.pad);
            let w = d.sans_width(t.size.font, &text);
            let tx = (head.x + head.w - t.size.pad - w).max(head.x + t.size.pad);
            d.sans(
                tx,
                head.y + (head.h - t.size.font).max(0.0) / 2.0,
                t.size.font,
                &text,
                t.color.warn,
            );
            let buttons: Vec<(HeadButton, &str)> = [
                mark.run.then_some((HeadButton::RunAgain, "Run again")),
                mark.keep.map(|at| (HeadButton::Keep(at), "Keep")),
            ]
            .into_iter()
            .flatten()
            .collect();
            let width = buttons
                .iter()
                .map(|(_, word)| d.sans_width(t.size.small, word) + 2.0 * t.size.pad)
                .sum::<f32>()
                + t.size.pad * 0.5 * buttons.len().saturating_sub(1) as f32;
            let mut x = tx - t.size.pad - width;
            if x >= head.x + t.size.pad {
                for (button, word) in buttons {
                    let r = controls::pills(d, t, x, head.y + 2.0, head.h - 8.0, &[word], usize::MAX)[0];
                    self.head_buttons.push((r, button));
                    x = r.x + r.w + t.size.pad * 0.5;
                }
            }
        }
        let laid = view::lay(
            t,
            &mut self.state,
            (&drawn.graph, &drawn.frames, doc, Some(&drawn.weave)),
            cursor,
            canvas,
        );
        let lent = view::Lent {
            weave: Some(&drawn.weave),
            german: false,
            flow: None,
            lifted: None,
            marked: &[],
            editing: &|_| None,
        };
        self.hits.extend(view::paint(
            d,
            t,
            &mut self.state,
            (&drawn.graph, &laid, doc),
            lent,
            cursor,
        ));
        d.clip(None);
        self.draw_menu(d, t, area, cursor);
    }

    fn draw_menu(&mut self, d: &mut DrawList, t: &Tokens, area: Rect, cursor: (f32, f32)) {
        let Some(menu) = &mut self.menu else { return };
        let labels: Vec<&str> = menu.rows.iter().map(|(row, _)| row.label).collect();
        let w = labels
            .iter()
            .map(|l| d.sans_width(t.size.font, l))
            .fold(0.0, f32::max)
            + t.size.rem(2.0);
        let w = w.min(area.w);
        let at = (
            menu.at.0.clamp(area.x, area.x + area.w - w),
            menu.at.1.clamp(
                area.y,
                (area.y + area.h - controls::choice_menu_height(t, labels.len())).max(area.y),
            ),
        );
        menu.rects = controls::menu(d, t, at, w, &labels, &[], cursor);
    }

    /// Whether the point is over a drawn canvas part (the open menu, a result item, the head, the canvas ground).
    pub(crate) fn at(&self, (x, y): (f32, f32)) -> bool {
        self.menu.is_some()
            || self.head_buttons.iter().any(|(r, _)| r.has(x, y))
            || self.hits.iter().any(|(r, _)| r.has(x, y))
    }

    /// A press in the canvas: a menu row first, then a result item's drag or fold, then the widget's own selection
    /// and pan. Returns true when the canvas took it.
    pub(crate) fn press(&mut self, story: &mut Story, (x, y): (f32, f32), shift: bool) -> bool {
        self.last_at = (x, y);
        if let Some(menu) = self.menu.take() {
            if let Some((row, command)) = menu
                .rects
                .iter()
                .zip(menu.rows.iter())
                .find(|(r, (row, _))| r.has(x, y) && row.enabled)
                .map(|(_, entry)| entry)
            {
                let _ = row;
                self.command(story, command.clone());
            }
            return true;
        }
        // The mark's head buttons (Keep, Run again) answer before the widget's own press.
        if let Some(button) = self
            .head_buttons
            .iter()
            .find(|(r, _)| r.has(x, y))
            .map(|(_, button)| *button)
        {
            match button {
                HeadButton::Keep(at) => self.keep(story, at),
                HeadButton::RunAgain => self.run_again(story),
            }
            return true;
        }
        if !self.at((x, y)) {
            return false;
        }
        let hit = self
            .hits
            .iter()
            .rev()
            .find(|(r, _)| r.has(x, y))
            .map(|(_, hit)| *hit)
            .unwrap_or(Hit::Canvas);
        self.state.handle(Event::Shift(shift));
        let Some(drawn) = &self.drawn else {
            return true;
        };
        let scale = self.rem * self.state.view.zoom;
        self.moving = result_edit::target(&self.state, &drawn.weave, hit).is_some();
        if let Some(command) = self
            .pointer
            .press(&self.state, &drawn.weave, hit, (x, y), scale)
        {
            self.command(story, command);
            return true;
        }
        let (_, gesture) = self
            .state
            .handle_weave(Event::Press { hit, at: (x, y) }, Some(&drawn.weave));
        if let Some(Gesture::Fire { spore, item }) = gesture {
            self.fire(story, End { spore, port: item });
        }
        // Gestures that would change authored spores or wires stay for the canvas document unit; selection,
        // panning and the head's navigation the widget already did.
        true
    }

    /// The right click in the canvas: the result item's menu (pick, group, delete, fold, the pick spore's policy).
    pub(crate) fn context(&mut self, story: &Story, (x, y): (f32, f32)) -> bool {
        self.last_at = (x, y);
        if self.menu.take().is_some() {
            return true;
        }
        let Some(drawn) = &self.drawn else {
            return false;
        };
        let Some(hit) = self
            .hits
            .iter()
            .rev()
            .find(|(r, _)| r.has(x, y))
            .map(|(_, hit)| *hit)
        else {
            return false;
        };
        if let Some(id) = result_edit::target(&self.state, &drawn.weave, hit) {
            let rows = result_edit::menu(&drawn.weave, &id, &self.state.selected);
            if !rows.is_empty() {
                self.menu = Some(CanvasMenu {
                    at: (x, y),
                    rows,
                    rects: Vec::new(),
                });
                return true;
            }
        }
        let _ = story;
        false
    }

    /// A drag of a held result item (its preview shows in `draw`). Returns true while the drag is held.
    pub(crate) fn move_to(&mut self, (x, y): (f32, f32)) -> bool {
        self.last_at = (x, y);
        self.moving
    }

    /// The button let go: a held item's move is the command the draft takes; the widget's release ends its own drag.
    pub(crate) fn release(&mut self, story: &mut Story) -> bool {
        self.moving = false;
        let command = self.pointer.release(self.last_at);
        if let Some(drawn) = &self.drawn {
            let (_, _gesture) = self.state.handle_weave(Event::Release, Some(&drawn.weave));
        }
        command.is_some_and(|command| self.command(story, command))
    }

    /// A drag is held: the pointer stream belongs to the canvas until release or cancel.
    pub(crate) fn held(&self) -> bool {
        self.moving
    }

    /// A leave or cancel lets a held drag go without the move.
    pub(crate) fn cancel(&mut self) -> bool {
        self.moving = false;
        self.pointer.cancel()
    }

    /// A wheel over the canvas: the widget zooms and pans.
    pub(crate) fn wheel(&mut self, (x, y): (f32, f32), delta: (f32, f32)) -> bool {
        if self.drawn.is_none() || !self.at((x, y)) {
            return false;
        }
        self.state.handle(Event::Wheel {
            at: (x, y),
            delta,
            fingers: false,
            pinch: false,
        });
        true
    }

    /// Escape dismisses the open menu or lets a held drag go.
    pub(crate) fn escape(&mut self) -> bool {
        self.menu.take().is_some() || self.cancel()
    }
}
