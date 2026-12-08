//! The Story workspace's Canvas float (#1114, TRANSFORMS §6): the one spore canvas of a representation's slot,
//! drawn and touched by the same deck-spores widget the rig canvas uses. The canvas is the story-scope level
//! `<scene>/<representation>` projected from the chapter draft (`results::story`, owner `story:<chapter>/<level>`);
//! picking, moving, grouping and deleting its run results writes back into the draft's `spore_results` through the
//! story's one draft mechanism (`story.edit_chapter`), so the usual save and reload follow. The authored spores and
//! wires come from the canvas the slot's `ref` names; a stored canvas whose home is this slot takes the canvas
//! commands too (`authoring::edit`, #1153): spores carried, added and removed, wires drawn, cut and moved, each
//! bumping the canvas's `version` for every instance sharing the weave. On an instance what the use does lies over
//! its master (MASTERS.md rule 7): a spore carried is a place it overwrites, an overwritten spore's menu takes it
//! back; a spore added and the wires to and from it are its additions, its own to take out. A change of the master's
//! own spores or wires is refused by the core with "Clone it first", the menu's row of the same name clones it for the
//! slot (`clone_for_slot`), and the float's head says what it is – "Instance of <name>", "clone of <name> v<version>".
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::base::wire::Wire;
use deck_kit::editor::controls;
use deck_spores::authoring::edit as canvas_edit;
use deck_spores::builtin;
use deck_spores::hand::{self, DropTarget, WireDrop};
use deck_spores::input::{Event, Gesture};
use deck_spores::menu as spore_menu;
use deck_spores::results::edit as result_edit;
use deck_spores::results::projection;
use deck_spores::results::story as result_story;
use deck_spores::results::story::master as result_master;
use deck_spores::weave::{self, Drawn};
use deck_spores::{view, At, Hit, State};
use deck_ui::story_editor::Story;
use protocol::spore_checks;
use protocol::spore_network::{End, Point};
use protocol::spore_text::Language;
use serde_json::Value;

/// What a row of the canvas's right-click menu asks: a result command (the pick card's, a version's), the
/// authored spore's removal, an instance's take-back of a spore's overwrites, or its "Clone it first".
#[derive(Clone)]
enum Action {
    Results(result_edit::Command),
    SwitchListener(String),
    Remove(Vec<String>),
    TakeBack(String),
    Clone,
    /// the master's try-on (#1176): the slot that uses it opens in its place
    TryOn(result_master::Use),
}

/// The canvas's right-click offer: the rows and the action each asks.
struct CanvasMenu {
    at: (f32, f32),
    rows: Vec<(result_edit::Row, Action)>,
    rects: Vec<Rect>,
}

/// An authored spore carried by the pointer: where the press was and where each carried spore stood
/// (canvas rems) – a placed place or where the layout put it.
struct Carry {
    from: (f32, f32),
    bases: Vec<(String, Point)>,
}

impl Carry {
    /// Where the carry would put the spores were it let go at `at` (px → rems); none below the drag step.
    fn moves(&self, at: (f32, f32), scale: f32) -> Option<Vec<(String, Point)>> {
        let (x, y) = (at.0 - self.from.0, at.1 - self.from.1);
        if !x.is_finite() || !y.is_finite() || x.hypot(y) < deck_spores::pick::DRAG || scale <= 0.0 {
            return None;
        }
        let (dx, dy) = (f64::from(x / scale), f64::from(y / scale));
        Some(
            self.bases
                .iter()
                .map(|(id, base)| {
                    (
                        id.clone(),
                        Point {
                            x: base.x + dx,
                            y: base.y + dy,
                        },
                    )
                })
                .collect(),
        )
    }
}

/// The add menu a right click on the empty canvas – or a wire let go there – opens: the rows' labels and
/// additions, and the canvas-rem place a chosen spore lands.
struct Add {
    at: (f32, f32),
    near: Point,
    /// the let-go wire's outlet a chosen row joins, when the add grew from one
    from: Option<End>,
    rows: Vec<spore_menu::AddRow>,
    rects: Vec<Rect>,
}

/// How the slot holds the canvas (§6a.1): at home the weave may change; an instance lays its overwrites and
/// additions over its master, a change of the master's own weave hears "Clone it first", and the head says what it is.
#[derive(Default)]
struct Usage {
    editable: bool,
    label: Option<String>,
}

/// A head button of the mark (#1154, TRANSFORMS §7a): Keep moves the review's `seen` up to the
/// base's current version (carried, as the mark computed it); Run again presses the play of the
/// canvas's "by hand" event spore.
#[derive(Clone, Copy)]
enum HeadButton {
    Keep(u32),
    RunAgain,
    /// a master with wildcards opened with no slot: "Pick a slot to try it on" stands where Run would (#1176)
    TryOn,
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
    add: Option<Add>,
    usage: Usage,
    carry: Option<Carry>,
    hand: hand::WireDrag,
    last_at: (f32, f32),
    /// the mark's Keep / Run again pills in the head, laid out by `draw`
    head_buttons: Vec<(Rect, HeadButton)>,
    /// a master opened from the Library with no slot (#1176): what the core says of it
    master: Option<result_master::Master>,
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

    /// One canvas command on the slot's stored canvas – spores moved, added, removed, wires – through the
    /// same chapter draft save; the stored canvas's `version` bumps for every instance sharing the weave.
    /// An instance is refused with "Clone it first" and the status says so.
    fn canvas_command(&self, story: &mut Story, command: canvas_edit::Command) -> bool {
        let Some(slot) = story.canvas_slot().cloned() else {
            return false;
        };
        let Some(chapter) = Self::chapter(story) else {
            return false;
        };
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        if !story.edit_chapter("Edit the canvas", move |doc| {
            match result_story::canvas_edit(doc, &chapter, &slot.scene, &slot.representation, &command) {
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
            return false;
        }
        true
    }

    /// The instance's "Clone it first" (§6a.1): the canvas cloned for the slot, the slot pointed at it, the
    /// runs the instance made here kept – the same chapter draft save.
    fn clone_first(&self, story: &mut Story) -> bool {
        let Some(slot) = story.canvas_slot().cloned() else {
            return false;
        };
        let Some(chapter) = Self::chapter(story) else {
            return false;
        };
        if !story.edit_chapter("Clone the canvas", move |doc| {
            result_story::clone_for_slot(doc, &chapter, &slot.scene, &slot.representation)
                .ok()
                .flatten()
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
        if let Some(master) = &self.master {
            story.status = Some(master.refusal());
            return;
        }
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
        if let Some(canvas) = story.canvas_master() {
            let part = |key: &str| {
                story
                    .canvas_doc()
                    .and_then(|doc| doc.get(key))
                    .map(Value::to_string)
                    .unwrap_or_default()
            };
            let signature = format!("master|{canvas}|{}|{}", part("canvases"), part("scenes"));
            if self.source.as_deref() == Some(signature.as_str()) {
                return;
            }
            self.source = Some(signature);
            self.let_go();
            self.master = story
                .canvas_doc()
                .and_then(|doc| result_master::open(doc, canvas).ok());
            // the master's own strip says what it is; the head keeps no use label
            self.usage = Usage::default();
            self.drawn = self.master.as_ref().map(|master| weave::graph(&master.weave));
            return;
        }
        if self.master.take().is_some() {
            self.source = None;
        }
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
            let canvases = story
                .canvas_doc()
                .map(|doc| doc.get("canvases").map(Value::to_string).unwrap_or_default())
                .unwrap_or_default();
            format!("{chapter}|{level}|{canvas}|{results}|{canvases}")
        });
        if self.source.as_deref() == signature.as_deref() {
            return;
        }
        self.source = signature;
        self.let_go();
        self.usage = (|| {
            let slot = story.canvas_slot()?;
            let doc = story.canvas_doc()?;
            let chapter = Self::chapter(story)?;
            let held =
                result_story::canvas_use(doc, &chapter, &slot.scene, &slot.representation).ok()??;
            let label =
                result_story::canvas_label(doc, &chapter, &slot.scene, &slot.representation).ok()?;
            Some(Usage {
                editable: !held.locked(),
                label,
            })
        })()
        .unwrap_or_default();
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

    /// Every held gesture and open menu let go: the canvas shown changed.
    fn let_go(&mut self) {
        self.hits.clear();
        self.pointer.cancel();
        self.moving = false;
        self.menu = None;
        self.add = None;
        self.carry = None;
        self.hand.cancel();
    }

    /// A change reaching for a master open with no slot: it is shown as stored, and the status says so. A slot's
    /// canvas is never read only here – what an instance may do with its master's weave the core decides.
    fn read_only(&self, story: &mut Story) -> bool {
        if self.master.is_some() {
            story.status = Some(result_master::READ_ONLY.into());
        }
        self.master.is_some()
    }

    /// The master's try-on menu (#1176): one row per slot that uses it, else the core's sentence why none.
    fn offer_try_on(&mut self, story: &mut Story, at: (f32, f32)) -> bool {
        let Some(master) = &self.master else {
            return false;
        };
        match master.try_on_rows() {
            Ok(uses) => {
                let rows = uses
                    .iter()
                    .map(|u| {
                        let row = result_edit::Row { id: "canvas_try_on", label: "", enabled: true };
                        (row, Action::TryOn(u.clone()))
                    })
                    .collect();
                self.menu = Some(CanvasMenu { at, rows, rects: Vec::new() });
            }
            Err(why) => story.status = Some(why.into()),
        }
        true
    }

    /// `id` is a spore the canvas authors – not a use's own results laid over it (those move, group and
    /// delete through `result_edit` whatever the use).
    fn authored(&self, drawn: &Drawn, id: &str) -> bool {
        !id.starts_with("result.")
            && !id.starts_with("result-group.")
            && id != result_edit::PICKER
            && drawn.weave.spores.iter().any(|spore| spore.id == id)
    }

    /// The canvas-rem place a spore stands: its hand-placed point, else where the layout put it.
    fn place_of(&self, drawn: &Drawn, id: &str) -> Option<Point> {
        drawn
            .weave
            .canvas
            .as_ref()
            .and_then(|doc| doc.placed.as_ref())
            .and_then(|placed| placed.get(id))
            .cloned()
            .or_else(|| {
                self.state
                    .drawn
                    .iter()
                    .find(|(known, _)| known == id)
                    .map(|(_, rect)| Point {
                        x: f64::from(rect.x / self.rem.max(1.0)),
                        y: f64::from(rect.y / self.rem.max(1.0)),
                    })
            })
    }

    /// The canvas-rem place under a screen point.
    fn world(&self, at: (f32, f32)) -> Point {
        let (x, y) = self.state.view.to_world(self.state.local(at.0, at.1));
        let unit = f64::from(self.rem.max(1.0));
        Point {
            x: f64::from(x) / unit,
            y: f64::from(y) / unit,
        }
    }

    /// What the slot's add menu may make: the shipped kinds and the Chapter scope's addressed events –
    /// the other canvas uses' own events of the open chapter (#1151, `result_story::chapter_events`)
    /// and the found, lost and tap of the printed targets in its scenes' held drafts (#1140,
    /// `result_story::target_events`).
    fn candidates(story: &Story) -> Vec<spore_checks::Candidate> {
        let mut candidates = builtin::candidates();
        if let (Some(slot), Some(doc), Some(chapter)) =
            (story.canvas_slot(), story.canvas_doc(), Self::chapter(story))
        {
            candidates.extend(result_story::chapter_events(
                doc,
                &chapter,
                &slot.scene,
                &slot.representation,
            ));
            let targets_of = |id: &str| {
                story
                    .scene_draft(id)
                    .and_then(|draft| deck_space::scene_document::SceneDocument::from_value(draft.clone()).ok())
                    .map(|scene| result_story::scene_targets(&scene))
                    .unwrap_or_default()
            };
            candidates.extend(result_story::target_events(doc, &chapter, targets_of));
        }
        candidates
    }

    /// The base's draft version bump heard (#1151, TRANSFORMS §4): every canvas use of the open
    /// chapter whose base – a `scene:` base, dated by its held draft – moved past what the use ran,
    /// reviewed or last heard fires its wired `event:changed` listeners, through the same chapter
    /// draft save as every canvas edit. Read-only until something is due, so a frame costs no edit.
    pub(crate) fn listen(&mut self, story: &mut Story) {
        let (Some(doc), Some(chapter)) = (story.canvas_doc(), Self::chapter(story)) else {
            return;
        };
        let version_of = |story: &Story| {
            let versions: Vec<(String, u32)> = story
                .canvas_doc()
                .map(|doc| {
                    doc.get("scenes")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|scene| scene.get("id")?.as_str())
                        .filter_map(|id| {
                            let v = story.scene_draft_version(id)?;
                            Some((format!("scene:{id}"), u32::try_from(v).ok()?))
                        })
                        .collect()
                })
                .unwrap_or_default();
            move |address: &str| {
                versions
                    .iter()
                    .find(|(known, _)| known == address)
                    .map(|(_, v)| *v)
            }
        };
        let due = result_story::changes_due(doc, &chapter, version_of(story))
            .map(|due| !due.is_empty())
            .unwrap_or(false);
        if !due {
            return;
        }
        let versions = version_of(story);
        if !story.edit_chapter("Run on the base's change", move |doc| {
            result_story::changed(doc, &chapter, versions)
                .ok()
                .filter(|changed| *changed)
                .map(|_| ())
        }) {
            story.status = Some("the chapter draft cannot take the change's run now".into());
        }
    }

    /// The add menu at `at`: the rows the canvas's candidates give – wired to `from`'s outlet when a let-go
    /// wire asked for them (§7: "a wire let go on the empty canvas offers what can be made and wired to it").
    fn offer_add(
        &mut self,
        story: &Story,
        from: Option<End>,
        at: (f32, f32),
        page: spore_menu::AddPage,
    ) -> bool {
        let candidates = Self::candidates(story);
        let Some(drawn) = &self.drawn else {
            return false;
        };
        let rows = spore_menu::add_rows(
            &drawn.weave,
            from.as_ref(),
            &candidates,
            Language::English,
            page,
        )
        .unwrap_or_default();
        if rows.is_empty() {
            return false;
        }
        let near = self.world(at);
        self.add = Some(Add {
            at,
            near,
            from,
            rows,
            rects: Vec::new(),
        });
        true
    }

    /// A chosen add row: the spore made of its candidate, placed where the menu stood (`near`), joined
    /// when the addition carries the let-go wire's join.
    fn add_row(&self, story: &mut Story, near: Point, addition: spore_checks::SporeAddition) -> bool {
        let Some(slot) = story.canvas_slot().cloned() else {
            return false;
        };
        let Some(doc) = story.canvas_doc() else {
            return false;
        };
        // the canvas as this use reads it: on an instance the master with what the use lays over it
        let Some(stored) = result_story::use_canvas(doc, &slot.scene, &slot.representation).ok().flatten() else {
            return false;
        };
        let Some(candidate) = Self::candidates(story)
            .into_iter()
            .find(|candidate| candidate.id == addition.spore_kind)
        else {
            return false;
        };
        let id = stored.free_spore_id(&candidate.label);
        let spore = builtin::candidate_spore(&candidate, &id, &stored.id);
        self.canvas_command(
            story,
            canvas_edit::Command::Add {
                spore: Box::new(spore),
                at: near,
                join: addition.wire,
            },
        )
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
            let why = if story.canvas_master().is_some() {
                "The master is no canvas of the open chapter."
            } else if story.canvas_slot().is_some() {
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
        // a master with no slot (#1176): its own strip under the head – what it is, and the try-on where Run would be
        let strip = self.master.as_ref().map(|_| Rect {
            y: head.y + head.h,
            h: t.size.row.min((area.h - head.h).max(0.0)),
            ..area
        });
        let top = head.h + strip.map_or(0.0, |s| s.h);
        let canvas = Rect {
            y: area.y + top,
            h: (area.h - top).max(0.0),
            ..area
        };
        let empty = protocol::spore_network::Canvas::default();
        let carry_preview = self
            .carry
            .as_ref()
            .and_then(|carry| carry.moves(cursor, self.rem * self.state.view.zoom))
            .map(|moves| canvas_edit::preview(&drawn.weave.canvas.clone().unwrap_or_default(), &moves));
        let result_preview = self
            .pointer
            .preview(cursor)
            .and_then(|edit| result_edit::preview_canvas(&drawn.weave, edit));
        let doc = carry_preview
            .as_ref()
            .or(result_preview.as_ref())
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
        // the use's mark over the canvas (§6a.3): "Instance of …" while it shares the weave, "clone of …" on a clone
        let mut right = head.x + head.w - t.size.pad;
        if let Some(label) = &self.usage.label {
            let w = d.sans_width(t.size.small, label);
            d.sans(
                (right - w).max(head.x),
                head.y + (head.h - t.size.small).max(0.0) * 0.5,
                t.size.small,
                label,
                t.color.muted,
            );
            right -= w + t.size.pad;
        }
        self.head_buttons.clear();
        if let (Some(master), Some(strip)) = (&self.master, strip) {
            let mut end = strip.x + strip.w - t.size.pad;
            if let Some(word) = master.try_on() {
                // instead of Run: a master's wildcards stand for nothing with no slot
                let w = d.sans_width(t.size.font, word) + 2.0 * t.size.pad;
                let x = (end - w).max(strip.x + t.size.pad);
                let r = controls::pills(d, t, x, strip.y + 2.0, strip.h - 8.0, &[word], usize::MAX)[0];
                self.head_buttons.push((r, HeadButton::TryOn));
                end = r.x - t.size.pad;
            }
            let label = controls::fit_sans(d, t.size.small, &master.label(), (end - strip.x - 2.0 * t.size.pad).max(0.0));
            d.sans(strip.x + t.size.pad, strip.y + (strip.h - t.size.small).max(0.0) * 0.5, t.size.small, &label, t.color.muted);
        }
        if let Some(mark) = self.mark(story) {
            // The mark text sits before the usage label, its Keep and Run again pills before it.
            let text = controls::fit_sans(d, t.size.font, &mark.text, right - head.x - t.size.pad);
            let w = d.sans_width(t.size.font, &text);
            let tx = (right - w).max(head.x + t.size.pad);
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
        self.draw_hand(d, t, drawn, canvas, cursor);
        self.draw_menus(d, t, area, cursor);
    }

    /// The wire the hand holds: from its outlet to the pointer, the inlets it may land in lit. On an instance the
    /// core takes the let-go where it touches the use's additions and refuses it on the master's own weave.
    fn draw_hand(&self, d: &mut DrawList, t: &Tokens, drawn: &Drawn, area: Rect, cursor: (f32, f32)) {
        let Some(hand) = self.hand.hand() else {
            return;
        };
        d.clip(Some(area));
        let z = self.state.view.zoom;
        let lifted = hand
            .lifted
            .and_then(|index| drawn.thread_ids.get(index).cloned());
        let pin_at = |at: At| {
            self.state
                .pins
                .iter()
                .find(|(known, _)| *known == at)
                .map(|(_, rect)| *rect)
        };
        let colour = drawn
            .graph
            .nodes
            .get(hand.from.0)
            .and_then(|node| {
                if hand.from.1 {
                    node.outs.get(hand.from.2)
                } else {
                    node.ins.get(hand.from.2)
                }
            })
            .map(|pin| pin.signal)
            .map(|signal| t.color.signals.of(signal))
            .unwrap_or(t.color.text);
        if let Some(targets) = hand.targets(drawn, &self.state.opened_ports) {
            let from = targets.from.clone();
            let lifted_id = targets.lifted.clone();
            let reasons: Vec<_> = targets
                .ends()
                .map(|to| {
                    spore_checks::check_wire(&drawn.weave, &from, to, |id| {
                        Some(id) == lifted_id.as_deref()
                    })
                    .err()
                    .map(|why| why.sentence(Language::English))
                })
                .collect();
            if let Some(preview) = targets.preview(reasons) {
                let radius = t.size.rem(0.64) * z;
                for (at, rect) in &self.state.pins {
                    if !at.1 && preview.allows(*at) {
                        d.ring(
                            rect.x + rect.w * 0.5,
                            rect.y + rect.h * 0.5,
                            radius,
                            colour,
                        );
                    }
                }
            }
        }
        if let Some(from) = pin_at(hand.from) {
            let from = (from.x + from.w * 0.5, from.y + from.h * 0.5);
            let step = self.rem * z;
            let wire = Wire::hang(from, cursor, step);
            d.wire(&wire, 1.6 * z, colour, &[]);
            let _ = lifted;
        }
        d.clip(None);
    }

    fn draw_menus(&mut self, d: &mut DrawList, t: &Tokens, area: Rect, cursor: (f32, f32)) {
        if let Some(add) = &mut self.add {
            let labels: Vec<String> = add
                .rows
                .iter()
                .map(|row| {
                    let detail = row.reason.as_deref().unwrap_or(&row.detail);
                    if detail.is_empty() {
                        row.label.clone()
                    } else {
                        format!("{}  {}", row.label, detail)
                    }
                })
                .collect();
            let labels_ref: Vec<&str> = labels.iter().map(String::as_str).collect();
            let w = labels_ref
                .iter()
                .map(|l| d.sans_width(t.size.font, l))
                .fold(0.0, f32::max)
                + t.size.rem(2.0);
            let w = w.min(area.w);
            let at = (
                add.at.0.clamp(area.x, area.x + area.w - w),
                add.at.1.clamp(
                    area.y,
                    (area.y + area.h - controls::choice_menu_height(t, labels_ref.len()))
                        .max(area.y),
                ),
            );
            add.rects = controls::menu(d, t, at, w, &labels_ref, &[], cursor);
            return;
        }
        let Some(menu) = &mut self.menu else { return };
        let labels: Vec<&str> = menu
            .rows
            .iter()
            .map(|(row, action)| match action {
                Action::TryOn(slot) => slot.label.as_str(),
                _ => row.label,
            })
            .collect();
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

    /// what is selected on the canvas: spore ids and result cards' keys (`result.<run>[.<take>]`)
    pub(crate) fn selected(&self) -> &[String] {
        &self.state.selected
    }

    /// A point on the canvas where a press lands on the spore or result card `id` (`None`: the empty ground), for
    /// the check run: a point inside its drawn place that nothing drawn over it takes.
    pub(crate) fn point_on(&self, id: Option<&str>) -> Option<(f32, f32)> {
        let index = match id {
            Some(id) => Some(self.state.drawn.iter().position(|(known, _)| known == id)?),
            None => None,
        };
        let wanted = |hit: &Hit| match index {
            Some(i) => matches!(hit, Hit::Node(n) | Hit::NodeAlso(n) if *n == i),
            None => matches!(hit, Hit::Canvas),
        };
        let top = |x: f32, y: f32| self.hits.iter().rev().find(|(r, _)| r.has(x, y)).map(|(_, hit)| hit);
        self.hits.iter().filter(|(_, hit)| wanted(hit)).find_map(|(r, _)| {
            (1..8).flat_map(|j| (1..8).map(move |i| (r.x + r.w * i as f32 / 8.0, r.y + r.h * j as f32 / 8.0)))
                .find(|(x, y)| top(*x, *y).is_some_and(wanted))
        })
    }

    /// The head's "Pick a slot to try it on" as last drawn (#1176): where a master with no slot offers its slots.
    pub(crate) fn try_on_button(&self) -> Option<Rect> {
        self.head_buttons.iter().find(|(_, b)| matches!(b, HeadButton::TryOn)).map(|(r, _)| *r)
    }

    /// The open menu's rows as last drawn: each row's rect and what it reads.
    pub(crate) fn menu_rows(&self) -> Vec<(Rect, String)> {
        let Some(menu) = &self.menu else { return Vec::new() };
        menu.rects
            .iter()
            .zip(&menu.rows)
            .map(|(r, (row, action))| {
                let label = match action {
                    Action::TryOn(slot) => slot.label.clone(),
                    _ => row.label.to_string(),
                };
                (*r, label)
            })
            .collect()
    }

    /// What the card `id` reads in its head's detail: a wildcard's "here: …" or "unresolved" (#1176).
    pub(crate) fn node_detail(&self, id: &str) -> Option<&str> {
        self.drawn.as_ref()?.graph.nodes.iter().find(|n| n.id == id).map(|n| n.detail.as_str())
    }

    /// Whether the point is over a drawn canvas part (the open menu, a result item, the head, the canvas ground).
    pub(crate) fn at(&self, (x, y): (f32, f32)) -> bool {
        self.menu.is_some()
            || self.add.is_some()
            || self.head_buttons.iter().any(|(r, _)| r.has(x, y))
            || self.hits.iter().any(|(r, _)| r.has(x, y))
    }

    /// A press in the canvas: an open menu's row first, then a result item's drag or fold, a wire or an authored
    /// spore taken (what an instance may do with it the core says on the let-go), then the
    /// widget's own selection and pan. Returns true when the canvas took it.
    pub(crate) fn press(&mut self, story: &mut Story, (x, y): (f32, f32), shift: bool) -> bool {
        self.last_at = (x, y);
        if let Some(add) = self.add.take() {
            if let Some(i) = add.rects.iter().position(|r| r.has(x, y)) {
                let row = &add.rows[i];
                // a greyed row only says why it does not fit; a scope row opens its page, the rest add
                if row.reason.is_none() {
                    if let Some(page) = spore_menu::AddPage::from_action(&row.addition.spore_kind) {
                        self.offer_add(story, add.from.clone(), add.at, page);
                    } else {
                        self.add_row(story, add.near, row.addition.clone());
                    }
                }
            }
            return true;
        }
        if let Some(menu) = self.menu.take() {
            if let Some((row, action)) = menu
                .rects
                .iter()
                .zip(menu.rows.iter())
                .find(|(r, (row, _))| r.has(x, y) && row.enabled)
                .map(|(_, entry)| entry)
            {
                let _ = row;
                match action.clone() {
                    Action::Results(command) => {
                        self.command(story, command);
                    }
                    Action::Remove(ids) => {
                        self.canvas_command(story, canvas_edit::Command::Remove { ids });
                    }
                    Action::TakeBack(id) => {
                        if let (Some(slot), Some(chapter)) = (story.canvas_slot().cloned(), Self::chapter(story)) {
                            story.edit_chapter("Take back the overwrite", move |doc| {
                                let which = result_story::TakeBack::Spore(id);
                                result_story::take_back(doc, &chapter, &slot.scene, &slot.representation, &which)
                                    .ok().filter(|changed| *changed).map(|_| ())
                            });
                        }
                    }
                    Action::Clone => {
                        self.clone_first(story);
                    }
                    Action::TryOn(slot) => {
                        story.try_on(&slot.scene, &slot.representation);
                    }
                    Action::SwitchListener(id) => {
                        if let (Some(slot), Some(chapter)) = (story.canvas_slot().cloned(), Self::chapter(story)) {
                            story.edit_chapter("Switch canvas listener", move |doc| {
                                result_story::switch_listener(doc, &chapter, &slot.scene, &slot.representation, &id)
                                    .ok().filter(|changed| *changed).map(|_| ())
                            });
                        }
                    }
                }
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
                HeadButton::TryOn => {
                    let at = self
                        .head_buttons
                        .iter()
                        .find(|(_, b)| matches!(b, HeadButton::TryOn))
                        .map_or((x, y), |(r, _)| (r.x, r.y + r.h));
                    self.offer_try_on(story, at);
                }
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
        // a shift+press on a wire lifts it (to move or cut it); on an instance the core takes the use's own wires
        // and refuses the master's
        if self
            .hand
            .press_wire(&drawn.graph, &self.state.wires, Some(hit), shift, (x, y))
        {
            if self.read_only(story) {
                self.hand.cancel();
            }
            return true;
        }
        let (_, gesture) = self
            .state
            .handle_weave(Event::Press { hit, at: (x, y) }, Some(&drawn.weave));
        match gesture {
            Some(Gesture::Fire { spore, item }) => self.fire(story, End { spore, port: item }),
            // a carry lands at home as a weave change, on an instance as the use's place overwrite
            Some(Gesture::TakeSpore { id, from }) if self.authored(drawn, &id) => {
                let ids: Vec<String> = if self.state.selected.contains(&id) {
                    self.state
                        .selected
                        .iter()
                        .filter(|id| self.authored(drawn, id))
                        .cloned()
                        .collect()
                } else {
                    vec![id]
                };
                let bases = ids
                    .iter()
                    .filter_map(|id| self.place_of(drawn, id).map(|point| (id.clone(), point)))
                    .collect();
                self.carry = Some(Carry { from, bases });
            }
            Some(Gesture::TakePin(pin)) => {
                if self.read_only(story) {
                    return true;
                }
                self.hand
                    .start(hand::Hand::take(&drawn.graph, pin), (x, y));
            }
            _ => {}
        }
        // Selection, panning and the head's navigation the widget already did; everything else waits for
        // the canvas picker unit.
        true
    }

    /// The right click in the canvas: the result item's menu (pick, group, delete, fold, the pick spore's
    /// policy), an authored spore's "Remove" – and on an instance "Take back" where it is overwritten and "Clone it
    /// first" – or the add menu on
    /// the empty canvas.
    pub(crate) fn context(&mut self, story: &mut Story, (x, y): (f32, f32)) -> bool {
        self.last_at = (x, y);
        if self.menu.take().is_some() || self.add.take().is_some() {
            return true;
        }
        if self.master.is_some() {
            // a master with no slot changes nowhere here: its right click offers the slots to try it on
            if self.master.as_ref().and_then(result_master::Master::try_on).is_some() {
                return self.offer_try_on(story, (x, y));
            }
            story.status = Some(result_master::READ_ONLY.into());
            return self.drawn.is_some();
        }
        let Some(drawn) = &self.drawn else {
            return false;
        };
        let hit = self
            .hits
            .iter()
            .rev()
            .find(|(r, _)| r.has(x, y))
            .map(|(_, hit)| *hit);
        if let Some(id) = hit.and_then(|hit| result_edit::target(&self.state, &drawn.weave, hit)) {
            let rows = result_edit::menu(&drawn.weave, &id, &self.state.selected)
                .into_iter()
                .map(|(row, command)| (row, Action::Results(command)))
                .collect::<Vec<_>>();
            if !rows.is_empty() {
                self.menu = Some(CanvasMenu {
                    at: (x, y),
                    rows,
                    rects: Vec::new(),
                });
                return true;
            }
        }
        let row = |id, label, action| (result_edit::Row { id, label, enabled: true }, action);
        let spore = hit.and_then(|hit| match hit {
            Hit::Node(i) | Hit::NodeAlso(i) | Hit::More(i) | Hit::Fold(i) => {
                drawn.graph.nodes.get(i).map(|node| node.id.clone())
            }
            _ => None,
        });
        if let Some(id) = spore.filter(|id| self.authored(drawn, id)) {
            let listener = drawn.weave.spores.iter().find(|spore| spore.id == id && spore_menu::is_outside_event(spore))
                .and_then(|spore| {
                    let slot = story.canvas_slot()?;
                    let on = result_story::listener_on(story.canvas_doc()?, &Self::chapter(story)?, &slot.scene, &slot.representation, spore).ok()?;
                    Some(row("listener_switch", spore_menu::listener_label(on), Action::SwitchListener(id.clone())))
                });
            let mut rows = if self.usage.editable {
                let ids: Vec<String> = if self.state.selected.contains(&id) {
                    self.state
                        .selected
                        .iter()
                        .filter(|id| self.authored(drawn, id))
                        .cloned()
                        .collect()
                } else {
                    vec![id]
                };
                vec![row("canvas_remove", "Remove", Action::Remove(ids))]
            } else {
                let here = story.canvas_slot().zip(story.canvas_doc()).zip(Self::chapter(story));
                let added: Vec<String> = here
                    .as_ref()
                    .and_then(|((slot, doc), chapter)| result_story::additions(doc, chapter, &slot.scene, &slot.representation).ok())
                    .map(|added| added.into_iter().filter(|a| !a.clash).filter_map(|a| a.spore).collect())
                    .unwrap_or_default();
                if added.contains(&id) {
                    // a spore the use added is the use's own to take out, with the selected ones it added too
                    let mut ids: Vec<String> = self.state.selected.iter().filter(|known| added.contains(known)).cloned().collect();
                    if !ids.contains(&id) {
                        ids = vec![id.clone()];
                    }
                    vec![row("canvas_remove", "Remove", Action::Remove(ids))]
                } else {
                    let overwritten = here.is_some_and(|((slot, doc), chapter)| {
                        result_story::overwrites(doc, &chapter, &slot.scene, &slot.representation)
                            .is_ok_and(|own| own.iter().any(|o| o.spore.as_deref() == Some(id.as_str())))
                    });
                    let mut rows = vec![row("canvas_clone", "Clone it first", Action::Clone)];
                    if overwritten {
                        rows.insert(0, row("canvas_take_back", "Take back", Action::TakeBack(id.clone())));
                    }
                    rows
                }
            };
            if let Some(listener) = listener { rows.insert(0, listener); }
            self.menu = Some(CanvasMenu {
                at: (x, y),
                rows,
                rects: Vec::new(),
            });
            return true;
        }
        // the empty canvas: the add menu – on an instance what it adds lies over the master – else the clone offer
        if self.offer_add(story, None, (x, y), spore_menu::AddPage::Palette) {
            return true;
        }
        if !self.usage.editable && self.drawn.is_some() {
            self.menu = Some(CanvasMenu {
                at: (x, y),
                rows: vec![row("canvas_clone", "Clone it first", Action::Clone)],
                rects: Vec::new(),
            });
            return true;
        }
        let _ = story;
        false
    }

    /// A drag of a held item, spore or wire (its preview shows in `draw`). Returns true while a drag is held.
    pub(crate) fn move_to(&mut self, (x, y): (f32, f32)) -> bool {
        self.last_at = (x, y);
        self.held()
    }

    /// The button let go: a held result item's move is the results command the draft takes; a carried spore
    /// lands with a canvas `Move` (on an instance the use's overwrite); the hand's wire ends as the connect, cut
    /// or reconnect it asks – or the add menu a let-go on the empty canvas offers. An instance hears "Clone it
    /// first" for a wire of the master's own.
    pub(crate) fn release(&mut self, story: &mut Story) -> bool {
        self.moving = false;
        let command = self.pointer.release(self.last_at);
        if let Some(drawn) = &self.drawn {
            let (_, _gesture) = self.state.handle_weave(Event::Release, Some(&drawn.weave));
        }
        if let Some(carry) = self.carry.take() {
            let scale = self.rem * self.state.view.zoom;
            return carry
                .moves(self.last_at, scale)
                .is_some_and(|at| self.read_only(story) || self.canvas_command(story, canvas_edit::Command::Move { at }));
        }
        if self.hand.hand().is_some() {
            let drop = self.finish_wire();
            if self.read_only(story) {
                return true;
            }
            return match drop {
                Some(WireDrop::Edit(intent)) => {
                    let command = match intent {
                        hand::WireIntent::Connect { from, to } => {
                            canvas_edit::Command::Connect { from, to }
                        }
                        hand::WireIntent::Cut { thread } => {
                            canvas_edit::Command::Cut { thread }
                        }
                        hand::WireIntent::Reconnect { thread, to } => {
                            canvas_edit::Command::Reconnect { thread, to }
                        }
                    };
                    self.canvas_command(story, command)
                }
                Some(WireDrop::Add { from, at }) => {
                    self.offer_add(story, Some(from), at, spore_menu::AddPage::Palette)
                }
                Some(WireDrop::Refused(why)) => {
                    story.status = Some(why);
                    true
                }
                None => true,
            };
        }
        command.is_some_and(|command| self.command(story, command))
    }

    /// The hand's let-go: the connect, cut or reconnect the drop asks, the add offer of a wire let go on
    /// the empty canvas, or the check's sentence where it was refused.
    fn finish_wire(&mut self) -> Option<WireDrop> {
        let drawn = self.drawn.as_ref()?;
        let lifted = self.hand.hand().and_then(|hand| hand.lifted);
        let target = DropTarget::at(&self.hits, &self.state.wires, self.last_at, lifted);
        self.hand.finish_checked(
            drawn,
            &self.state.opened_ports,
            target,
            self.last_at,
            Language::English,
            |from, to, lifted| {
                spore_checks::check_wire(&drawn.weave, from, to, |id| Some(id) == lifted)
                    .map_err(|why| why.sentence(Language::English))
            },
        )
    }

    /// A drag is held: the pointer stream belongs to the canvas until release or cancel.
    pub(crate) fn held(&self) -> bool {
        // a press on the empty ground holds the widget's box: its let-go clears the selection
        self.moving || self.carry.is_some() || self.hand.hand().is_some() || self.state.boxing.is_some()
    }

    /// A leave or cancel lets a held drag or wire go without the change.
    pub(crate) fn cancel(&mut self) -> bool {
        self.moving = false;
        let carry = self.carry.take().is_some();
        let hand = self.hand.cancel();
        self.pointer.cancel() || carry || hand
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

    /// Escape dismisses the open menus or lets a held drag or wire go.
    pub(crate) fn escape(&mut self) -> bool {
        self.menu.take().is_some() || self.add.take().is_some() || self.cancel()
    }
}

#[cfg(test)]
#[path = "canvas_tests.rs"]
mod tests;
