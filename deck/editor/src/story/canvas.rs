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
//! own spores or wires makes the canvas a copy named after its slot, on which it lands. The core decides which
//! (`results::story::canvas_edit`), and the float's head says what it is – "Instance of <name>", "copy of <name>
//! v<version>" – as the canvas's tab: a press on it opens its menu (U17), a copy made there and then, New master asked of
//! the host, as a newer version of the master is (masters.rs).
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::base::wire::Wire;
use deck_kit::editor::controls;
use deck_spores::authoring::edit as canvas_edit;
use deck_spores::results::story::loops::LoopWarning;
use deck_spores::builtin;
use deck_spores::hand::{self, DropTarget, WireDrop};
use deck_spores::input::{Event, Gesture};
use deck_spores::menu as spore_menu;
use deck_spores::registry;
use deck_spores::results::edit as result_edit;
use deck_spores::results::projection;
use deck_spores::results::story as result_story;
use deck_spores::results::story::master as result_master;
use deck_spores::results::story::{pinned, tab};
use deck_spores::weave::{self, Drawn};
use deck_spores::{view, At, Hit, State};
use deck_ui::story_editor::Story;
use protocol::spore_checks;
use protocol::spore_network::{End, Point};
use protocol::spore_text::Language;
use serde_json::Value;

/// What a row of the canvas's right-click menu asks: a result command (the pick card's, a version's), the
/// authored spore's removal, or an instance's take-back of a spore's overwrites.
#[derive(Clone)]
enum Action {
    Results(result_edit::Command),
    SwitchListener(String),
    Remove(Vec<String>),
    TakeBack(String),
    /// the master's try-on (#1176): the slot that uses it opens in its place
    TryOn(result_master::Use),
    /// the tab's menu: what the canvas is
    Is(tab::Holds),
    Copy,
    /// a new master in this bundle (its id and name); none takes one yet
    NewMaster(Option<(String, String)>),
}

impl Action {
    /// what its row reads
    fn words(&self, row: &result_edit::Row) -> String {
        match self {
            Action::TryOn(slot) => slot.label.clone(),
            Action::Is(holds) => holds.words().into(),
            Action::Copy => tab::Holds::Copy.words().into(),
            Action::NewMaster(Some((_, bundle))) => format!("New master in {bundle}"),
            Action::NewMaster(None) => "New master".into(),
            _ => row.label.into(),
        }
    }
}

/// What a press on the canvas's head or tab asks of the host.
pub(super) enum Ask {
    /// the version of its master (its scene-content entry) reviewed and taken
    Newer(Value),
    /// the canvas kept as a new master in `bundle`, `name` offered
    NewMaster { bundle: String, name: String },
}

/// The canvas's menu, opened by a right click or its tab: the rows and the action each asks.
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

/// A head button of the mark (#1154, TRANSFORMS §7a): Keep moves the review's `seen` up to the
/// base's current version (carried, as the mark computed it); Run again presses the play of the
/// canvas's "by hand" event spore.
#[derive(Clone, Copy)]
enum HeadButton {
    Keep(u32),
    RunAgain,
    /// the tab: the label opens its menu
    Tab,
    /// a newer version of the master, or the first one of a draft's
    Newer,
    /// a master with wildcards opened with no slot: "Pick a slot to try it on" stands where Run would (#1176)
    TryOn,
}

/// What the mark in the head says and offers (TRANSFORMS §5, §7a).
struct Mark {
    text: String,
    keep: Option<u32>,
    run: bool,
}

/// What the head says of the canvas shown (§6a.3): "Instance of …", "copy of …" or the master with no slot (#1176),
/// the base's mark, and their buttons.
struct Said {
    label: Option<String>,
    /// the label is a slot's canvas tab: a press opens its menu
    tab: bool,
    mark: Option<String>,
    buttons: Vec<(HeadButton, &'static str)>,
}

impl Said {
    fn buttons_width(&self, d: &DrawList, t: &Tokens) -> f32 {
        self.buttons.iter().map(|(_, word)| d.sans_width(t.size.small, word) + 2.5 * t.size.pad).sum()
    }

    /// the room all of it takes, its right margin included; nothing said takes none
    fn width(&self, d: &DrawList, t: &Tokens) -> f32 {
        let label = self.label.as_ref().map_or(0.0, |label| d.sans_width(t.size.small, label) + t.size.pad);
        let mark = self.mark.as_ref().map_or(0.0, |mark| d.sans_width(t.size.small, mark) + t.size.pad);
        label + mark + self.buttons_width(d, t)
    }

    /// Drawn against the right end of `row`: the buttons, the mark, the label last. Words too long for the row are
    /// cut, the label's first; the buttons stay. Where each button lies, the tab with them.
    fn draw(&self, d: &mut DrawList, t: &Tokens, row: Rect, cursor: (f32, f32)) -> Vec<(Rect, HeadButton)> {
        let (pad, small) = (t.size.pad, t.size.small);
        let y = row.y + (t.size.row - small * 1.25) * 0.5 - 2.0;
        let mut x = (row.x + row.w - self.width(d, t)).max(row.x + if self.buttons.is_empty() { pad } else { 0.0 });
        let mut placed = Vec::new();
        for (button, word) in &self.buttons {
            let r = controls::pills(d, t, x, row.y + 2.0, t.size.row - 8.0, &[word], usize::MAX)[0];
            placed.push((r, *button));
            x = r.x + r.w + pad * 0.5;
        }
        for (words, colour, tab) in [(&self.mark, t.color.warn, false), (&self.label, t.color.muted, self.tab)] {
            let Some(words) = words else { continue };
            // half a pixel of slack: the sums of widths round
            let shown = controls::fit_sans(d, small, words, (row.x + row.w - pad - x).max(0.0) + 0.5);
            let r = Rect { x: x - pad * 0.5, y: row.y + 2.0, w: d.sans_width(small, &shown) + pad, h: t.size.row - 8.0 };
            let over = tab && r.has(cursor.0, cursor.1);
            if tab {
                placed.push((r, HeadButton::Tab));
            }
            if over {
                d.outline(r.x, r.y, r.w, r.h, (r.h * 0.5, 1.0), t.color.line);
            }
            x += d.sans(x, y, small, &shown, if over { t.color.text } else { colour }) + pad;
        }
        placed
    }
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
    /// the slot's canvas tab: what the canvas is (§6a.3), "Instance of <name>", "copy of <name> v<version>"
    tab: Option<tab::Tab>,
    /// the version of its master the slot may take, and the bundles a new master may go into (the host's, masters.rs)
    pub(super) newer: Option<pinned::Update>,
    pub(super) bundles: Vec<(String, String)>,
    pub(super) asked: Option<Ask>,
    carry: Option<Carry>,
    hand: hand::WireDrag,
    last_at: (f32, f32),
    /// the mark's Keep / Run again pills in the head, laid out by `draw`
    head_buttons: Vec<(Rect, HeadButton)>,
    /// a master opened from the Library with no slot (#1176): what the core says of it
    master: Option<result_master::Master>,
    /// what "By hand" runs where the output is made of parts: the picked shot, or all
    pub(super) by_hand: super::by_hand::Choice,
    /// the last press on a condition's expression, for the double press that types it
    last_expression: Option<(std::time::Instant, String)>,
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
    /// same chapter draft save. What it is here – a change at home, an overwrite, an addition or a copy – the core
    /// decides; a refusal is the status.
    fn canvas_command(&self, story: &mut Story, command: canvas_edit::Command) -> bool {
        let Some(slot) = story.canvas_slot().cloned() else {
            return false;
        };
        let Some(chapter) = Self::chapter(story) else {
            return false;
        };
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        let hint = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let hint_too = hint.clone();
        let is_wire = matches!(command, canvas_edit::Command::Connect { .. } | canvas_edit::Command::Reconnect { .. });
        if !story.edit_chapter("Edit the canvas", move |doc| {
            if is_wire {
                // First moment (#1197): a hint on the loop the wire would close, asked of the document before it is changed.
                let found = result_story::loops::wiring(doc, &chapter, &slot.scene, &slot.representation, &command);
                *hint_too.borrow_mut() = loop_hint(&found.unwrap_or_default());
            }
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
        if let Some(hint) = hint.borrow_mut().take() {
            story.status = Some(hint);
        }
        true
    }

    /// A canvas event spore's play (`Gesture::Fire`): the run the wired start asks for, written into the draft's
    /// `spore_results` like a result edit – the stub marks it failed, "not wired". "By hand" runs the picked shot or all
    /// (`by_hand`); a refused run says why in the core's words.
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
        // the producer the event reaches, through any condition on the way (the core's walk, no value read)
        let producer = self.drawn.as_ref().and_then(|drawn| {
            protocol::event_rules::ends_reached(&drawn.weave, &fire)
                .into_iter()
                .next()
                .map(|end| end.spore)
                .or_else(|| drawn.weave.threads.iter().find(|t| t.from == fire).map(|t| t.to.spore.clone()))
        });
        let Some(producer) = producer else {
            story.status = Some("the event starts nothing on this canvas".into());
            return;
        };
        let near = projection::producer_anchor(&self.state, &producer, self.rem)
            .unwrap_or(Point { x: 0.0, y: 0.0 });
        self.by_hand.played(story, &fire);
        let shot = self.by_hand.offer(story).and_then(|offer| offer.shot);
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        if !story.edit_chapter("Run the canvas", move |doc| {
            match result_story::by_hand::press(doc, &chapter, &slot.scene, &slot.representation, &fire, near, shot.as_deref()) {
                Ok(refused) => {
                    *why_too.borrow_mut() = (!refused.is_empty()).then(|| refused.join(" "));
                    Some(())
                }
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

    /// What the head says of the canvas shown: the use's label, the base's mark with Run again and Keep; for a master
    /// with no slot its name and, instead of Run, "Pick a slot to try it on".
    fn said(&self, story: &Story) -> Said {
        if let Some(master) = &self.master {
            let buttons = master.try_on().map(|word| (HeadButton::TryOn, word)).into_iter().collect();
            return Said { label: Some(master.label()), tab: false, mark: None, buttons };
        }
        let mark = self.mark(story);
        let run = mark.as_ref().filter(|mark| mark.run).map(|_| (HeadButton::RunAgain, "Run again"));
        let keep = mark.as_ref().and_then(|mark| mark.keep).map(|at| (HeadButton::Keep(at), "Keep"));
        let newer = self.newer.as_ref().map(|newer| (HeadButton::Newer, if newer.first { "Pin" } else { "New version" }));
        Said {
            label: self.tab.as_ref().map(|tab| tab.label.clone()),
            tab: true,
            mark: mark.map(|mark| mark.text),
            buttons: run.into_iter().chain(keep).chain(newer).collect(),
        }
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
            self.tab = None;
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
            let pin = story
                .canvas_doc()
                .and_then(|doc| result_story::pinned::pin(doc, &slot.scene, &slot.representation).ok().flatten())
                .map(|pin| pin.version)
                .unwrap_or_default();
            format!("{chapter}|{level}|{canvas}|{pin}|{results}|{canvases}|{}", self.by_hand.signature(story))
        });
        if self.source.as_deref() == signature.as_deref() {
            return;
        }
        self.source = signature;
        self.let_go();
        self.tab = (|| {
            let slot = story.canvas_slot()?;
            let chapter = Self::chapter(story)?;
            tab::tab(story.canvas_doc()?, &chapter, &slot.scene, &slot.representation).ok()?
        })();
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
            .map(|mut w| {
                self.by_hand.show(story, &mut w);
                weave::graph(&w)
            })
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

    /// The tab's menu (U17): what the canvas is, then what can be made of it – a copy of an instance, a new master in
    /// each bundle that takes one.
    fn offer_tab(&mut self, at: (f32, f32)) {
        let Some(tab) = &self.tab else { return };
        let copy = (tab.holds == tab::Holds::Instance).then_some(Action::Copy);
        let bundles: Vec<Action> = if self.bundles.is_empty() {
            vec![Action::NewMaster(None)]
        } else {
            self.bundles.iter().cloned().map(|bundle| Action::NewMaster(Some(bundle))).collect()
        };
        let row = |action| (result_edit::Row { id: "canvas_tab", label: "", enabled: true }, action);
        let rows = [Action::Is(tab.holds)].into_iter().chain(copy).chain(bundles).map(row).collect();
        self.menu = Some(CanvasMenu { at, rows, rects: Vec::new() });
    }

    /// The slot's canvas made a copy without a change of it, from the tab's menu.
    fn make_copy(&self, story: &mut Story) {
        let (Some(slot), Some(chapter)) = (story.canvas_slot().cloned(), Self::chapter(story)) else { return };
        let mut why = None;
        let copied = story.edit_chapter("Make the canvas a copy", |doc| {
            match result_story::clone_for_slot(doc, &chapter, &slot.scene, &slot.representation) {
                Ok(copy) => copy.map(|_| ()),
                Err(refused) => {
                    why = Some(refused);
                    None
                }
            }
        });
        if !copied {
            story.status = Some(why.unwrap_or_else(|| "the chapter draft cannot take it now".into()));
        }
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

    /// The one add list (`registry`), with the open chapter's canvases and the targets of its held scene drafts.
    fn candidates(story: &Story) -> Vec<spore_checks::Candidate> {
        let targets = |id: &str| {
            story
                .scene_draft(id)
                .and_then(|draft| deck_space::scene_document::SceneDocument::from_value(draft.clone()).ok())
                .map(|scene| result_story::scene_targets(&scene))
                .unwrap_or_default()
        };
        let address = Self::chapter(story).unwrap_or_default();
        let chapter = story
            .canvas_doc()
            .filter(|_| !address.is_empty())
            .map(|doc| registry::Chapter { doc, address: &address, targets: &targets });
        let place = story.canvas_slot().map_or(registry::Place::Master, |slot| registry::Place::Slot {
            chapter: &address,
            scene: &slot.scene,
            representation: &slot.representation,
        });
        registry::candidates(&registry::Sources { chapter, rig: None }, &place)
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
        let Some(canvas) = result_story::canvas(doc, &slot.scene, &slot.representation) else {
            return false;
        };
        let Some(candidate) = Self::candidates(story)
            .into_iter()
            .find(|candidate| candidate.id == addition.spore_kind)
        else {
            return false;
        };
        let Ok(id) = result_story::free_spore_id(doc, &slot.scene, &slot.representation, &candidate.label) else {
            return false;
        };
        let spore = builtin::candidate_spore(&candidate, &id, canvas);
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
        self.state.typing = story.expression_typing().map(|(spore, caret)| (spore.to_string(), caret));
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
        let (hits, end) = view::head_controls(d, t, &self.state, &drawn.weave.levels, head, cursor);
        self.hits = hits;
        // what the head says of the use stands behind the controls and the legend takes what is left; where it has no
        // room there it takes a row of its own under the head
        let said = self.said(story);
        let width = said.width(d, t);
        let below = width > head.x + head.w - end;
        let row = if below {
            Rect { y: head.y + head.h, h: t.size.row.min((area.h - head.h).max(0.0)), ..head }
        } else {
            Rect { x: end, w: head.x + head.w - end, ..head }
        };
        let legend = Rect { w: if below { head.w } else { head.w - width }, ..head };
        view::legend(d, t, &drawn.graph, legend, end);
        self.head_buttons = said.draw(d, t, row, cursor);
        let top = head.h + if below { row.h } else { 0.0 };
        let canvas = Rect { y: area.y + top, h: (area.h - top).max(0.0), ..area };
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
        self.by_hand.draw(story, d, t, canvas);
        self.draw_hand(d, t, drawn, canvas, cursor);
        self.draw_menus(d, t, area, cursor);
    }

    /// The wire the hand holds: from its outlet to the pointer, the inlets it may land in lit. On an instance the
    /// core lays the let-go over the master where it touches the use's additions and else makes the copy.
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
        let words: Vec<String> = menu.rows.iter().map(|(row, action)| action.words(row)).collect();
        let labels: Vec<&str> = words.iter().map(String::as_str).collect();
        let ticked: Vec<bool> = menu.rows.iter().map(|(_, action)| matches!(action, Action::Is(_))).collect();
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
        menu.rects = controls::menu(d, t, at, w, &labels, &ticked, cursor);
    }

    /// what the head says of the use: "Instance of …", "copy of …"
    pub(crate) fn label(&self) -> Option<&str> {
        self.tab.as_ref().map(|tab| tab.label.as_str())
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

    /// the canvas's selection let go: the Inspector beside it shows the open review
    pub(super) fn select_nothing(&mut self) {
        self.state.selected.clear();
    }

    /// the tab and the newer version's button as last drawn, for the check run
    pub(crate) fn tab_button(&self) -> Option<Rect> {
        self.head_buttons.iter().find(|(_, b)| matches!(b, HeadButton::Tab)).map(|(r, _)| *r)
    }

    pub(crate) fn newer_button(&self) -> Option<Rect> {
        self.head_buttons.iter().find(|(_, b)| matches!(b, HeadButton::Newer)).map(|(r, _)| *r)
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
            .map(|(r, (row, action))| (*r, action.words(row)))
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
    /// spore taken (what that is on an instance the core says on the let-go), then the
    /// widget's own selection and pan. Returns true when the canvas took it.
    pub(crate) fn press(&mut self, story: &mut Story, (x, y): (f32, f32), shift: bool) -> bool {
        self.last_at = (x, y);
        if self.at((x, y)) {
            self.by_hand.dismiss();
        }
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
                    Action::Is(_) => {}
                    Action::Copy => self.make_copy(story),
                    Action::NewMaster(Some((bundle, _))) => {
                        let name = self.tab.as_ref().map(|tab| tab.master_name.clone()).unwrap_or_default();
                        self.asked = Some(Ask::NewMaster { bundle, name });
                    }
                    Action::NewMaster(None) => story.status = Some("No bundle takes a new master yet".into()),
                    Action::TryOn(slot) => {
                        story.try_on(&slot.scene, &slot.representation);
                    }
                    Action::SwitchListener(id) => {
                        if let (Some(slot), Some(chapter)) = (story.canvas_slot().cloned(), Self::chapter(story)) {
                            // Third moment (#1197): the loop the switch would close, a hint beside the change.
                            let hint = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
                            let hint_too = hint.clone();
                            story.edit_chapter("Switch canvas listener", move |doc| {
                                let found = result_story::loops::listening(doc, &chapter, &slot.scene, &slot.representation, &id);
                                *hint_too.borrow_mut() = loop_hint(&found.unwrap_or_default());
                                result_story::switch_listener(doc, &chapter, &slot.scene, &slot.representation, &id)
                                    .ok().filter(|changed| *changed).map(|_| ())
                            });
                            let hint = hint.borrow_mut().take();
                            if let Some(hint) = hint {
                                story.status = Some(hint);
                            }
                        }
                    }
                }
            }
            return true;
        }
        // The mark's head buttons (Keep, Run again) answer before the widget's own press.
        if let Some((at, button)) = self.head_buttons.iter().find(|(r, _)| r.has(x, y)).copied() {
            match button {
                HeadButton::Tab => self.offer_tab((at.x, at.y + at.h)),
                HeadButton::Newer => {
                    self.state.selected.clear();
                    self.asked = self.newer.take().map(|newer| Ask::Newer(newer.placement));
                }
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
        if self.press_expression(story, (x, y)) {
            return true;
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
        // a shift+press on a wire lifts it (to move or cut it)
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
            Some(Gesture::Fire { item, .. }) if self.by_hand.press(story, &item) => {}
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

    /// the middle of a condition's expression as drawn last, for the replay's presses
    pub(crate) fn expression_at(&self, id: &str) -> Option<(f32, f32)> {
        self.state.expressions.iter().find(|(_, known)| known == id).map(|(r, _)| (r.x + r.w * 0.5, r.y + r.h * 0.5))
    }

    /// A second press on a condition's expression within a blink types it in place (the first selected its card); the
    /// expression is the core's text on the canvas, typed through the story's keys.
    fn press_expression(&mut self, story: &mut Story, (x, y): (f32, f32)) -> bool {
        let Some(id) = self.state.expressions.iter().find(|(r, _)| r.has(x, y)).map(|(_, id)| id.clone()) else {
            self.last_expression = None;
            return false;
        };
        let twice = self
            .last_expression
            .replace((std::time::Instant::now(), id.clone()))
            .is_some_and(|(then, last)| last == id && then.elapsed() < std::time::Duration::from_millis(500));
        if !twice || self.master.is_some() {
            return false;
        }
        let Some(text) = self.drawn.as_ref().and_then(|drawn| drawn.weave.spores.iter().find(|spore| spore.id == id)).and_then(|spore| deck_spores::builtin::condition_text(spore).map(str::to_string)) else {
            return false;
        };
        self.last_expression = None;
        self.state.selected = vec![id.clone()];
        story.canvas_selected(std::slice::from_ref(&id));
        story.begin_expression(&id, &text);
        true
    }

    /// The right click in the canvas: the result item's menu (pick, group, delete, fold, the pick spore's
    /// policy), an authored spore's "Remove" – and on an instance "Take back" where it is overwritten – or the add
    /// menu on the empty canvas.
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
            let overwritten = story.canvas_slot().zip(story.canvas_doc()).zip(Self::chapter(story)).is_some_and(|((slot, doc), chapter)| {
                result_story::overwrites(doc, &chapter, &slot.scene, &slot.representation)
                    .is_ok_and(|own| own.iter().any(|o| o.spore.as_deref() == Some(id.as_str())))
            });
            let ids: Vec<String> = if self.state.selected.contains(&id) {
                self.state
                    .selected
                    .iter()
                    .filter(|id| self.authored(drawn, id))
                    .cloned()
                    .collect()
            } else {
                vec![id.clone()]
            };
            let mut rows = vec![row("canvas_remove", "Remove", Action::Remove(ids))];
            if overwritten {
                rows.insert(0, row("canvas_take_back", "Take back", Action::TakeBack(id)));
            }
            if let Some(listener) = listener { rows.insert(0, listener); }
            self.menu = Some(CanvasMenu {
                at: (x, y),
                rows,
                rects: Vec::new(),
            });
            return true;
        }
        // the empty canvas: the add menu – on an instance what it adds lies over the master
        self.offer_add(story, None, (x, y), spore_menu::AddPage::Palette)
    }

    /// A drag of a held item, spore or wire (its preview shows in `draw`). Returns true while a drag is held.
    pub(crate) fn move_to(&mut self, (x, y): (f32, f32)) -> bool {
        self.last_at = (x, y);
        self.held()
    }

    /// The button let go: a held result item's move is the results command the draft takes; a carried spore
    /// lands with a canvas `Move` (on an instance the use's overwrite); the hand's wire ends as the connect, cut
    /// or reconnect it asks – or the add menu a let-go on the empty canvas offers.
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

/// The hint a change's new loops make (#1197): the core's sentences, one status. A hint, never a refusal.
pub(crate) fn loop_hint(found: &[LoopWarning]) -> Option<String> {
    let texts: Vec<&str> = found.iter().map(|w| w.text.as_str()).collect();
    (!texts.is_empty()).then(|| texts.join(" "))
}
