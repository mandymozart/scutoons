use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use deck_spores::authoring::edit as canvas_edit;
use deck_spores::builtin;
use deck_spores::results::story::loops::{self, LoopWarning};
use deck_spores::host::{Canvas, Head, Host, Let};
use deck_spores::input::{Event, Gesture};
use deck_spores::menu as spore_menu;
use deck_spores::registry;
use deck_spores::results::edit as result_edit;
use deck_spores::results::projection;
use deck_spores::results::story as result_story;
use deck_spores::results::story::master as result_master;
use deck_spores::results::story::{pinned, tab};
use deck_spores::weave::{self, Drawn};
use deck_spores::Hit;
use deck_ui::story_editor::Story;
use protocol::spore_checks;
use protocol::spore_network::{Direction, End, Point};
use protocol::spore_text::Language;
use serde_json::Value;

#[derive(Clone)]
enum Action {
    Results(result_edit::Command),
    SwitchListener(String),
    Remove(Vec<String>),
    TakeBack(String),
    Text { spore: String, item: String, text: String, label: String },
    TryOn(result_master::Use),
    Is(tab::Holds),
    Copy,
    NewMaster(Option<(String, String)>),
}

impl Action {
    fn words(&self, row: &result_edit::Row) -> String {
        match self {
            Action::TryOn(slot) => slot.label.clone(),
            Action::Is(holds) => holds.words().into(),
            Action::Copy => tab::Holds::Copy.words().into(),
            Action::NewMaster(Some((_, bundle))) => format!("New master in {bundle}"),
            Action::NewMaster(None) => "New master".into(),
            Action::Text { label, .. } => label.clone(),
            _ => row.label.into(),
        }
    }
}

pub(super) enum Ask {
    Newer(Value),
    NewMaster { bundle: String, name: String },
}

struct CanvasMenu {
    at: (f32, f32),
    rows: Vec<(result_edit::Row, Action)>,
    rects: Vec<Rect>,
}

#[derive(Clone, Copy)]
enum HeadButton {
    Keep(u32),
    RunAgain,
    Tab,
    Newer,
    TryOn,
}

struct Mark {
    text: String,
    keep: Option<u32>,
    run: bool,
}

struct Said {
    label: Option<String>,
    tab: bool,
    mark: Option<String>,
    buttons: Vec<(HeadButton, &'static str)>,
}

impl Said {
    fn buttons_width(&self, d: &DrawList, t: &Tokens) -> f32 {
        self.buttons.iter().map(|(_, word)| d.sans_width(t.size.small, word) + 2.5 * t.size.pad).sum()
    }

    fn width(&self, d: &DrawList, t: &Tokens) -> f32 {
        let label = self.label.as_ref().map_or(0.0, |label| d.sans_width(t.size.small, label) + t.size.pad);
        let mark = self.mark.as_ref().map_or(0.0, |mark| d.sans_width(t.size.small, mark) + t.size.pad);
        label + mark + self.buttons_width(d, t)
    }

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

#[derive(Default)]
struct Marker {
    at: Option<(String, String)>,
    wires: Vec<String>,
}

impl Marker {
    fn set(&mut self, found: &[LoopWarning], scene: &str, representation: &str) {
        self.at = Some((scene.to_string(), representation.to_string()));
        self.wires = loops::wires(found, scene, representation);
    }

    fn clear(&mut self) {
        self.at = None;
        self.wires.clear();
    }

    fn on(&self, scene: &str, representation: &str) -> Vec<String> {
        match &self.at {
            Some((marked_scene, marked_representation)) if marked_scene == scene && marked_representation == representation => self.wires.clone(),
            _ => Vec::new(),
        }
    }
}

#[derive(Default)]
pub(crate) struct StoryCanvas {
    pub(crate) host: Host,
    pub(super) far_sources: Vec<registry::FarUse>,
    marker: Marker,
    source: Option<String>,
    reveal_projection: bool,
    reveal_revision: Option<u64>,
    pointer: result_edit::Pointer,
    moving: bool,
    menu: Option<CanvasMenu>,
    add: Option<deck_spores::add::Offer>,
    tab: Option<tab::Tab>,
    pub(super) newer: Option<pinned::Update>,
    pub(super) bundles: Vec<(String, String)>,
    pub(super) asked: Option<Ask>,
    head_buttons: Vec<(Rect, HeadButton)>,
    master: Option<result_master::Master>,
    pub(super) by_hand: super::by_hand::Choice,
    last_expression: Option<(std::time::Instant, String)>,
}

impl StoryCanvas {
    fn chapter(story: &Story) -> Option<String> {
        story.chapter_key().map(|key| key.address())
    }

    fn command(&mut self, story: &mut Story, command: result_edit::Command) -> bool {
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
        self.marker.clear();
        true
    }

    fn canvas_command(&mut self, story: &mut Story, command: canvas_edit::Command) -> bool {
        let slot = story.canvas_slot().cloned();
        let (took, found) = canvas_command(story, command);
        match (&slot, took) {
            (Some(slot), true) => self.marker.set(&found, &slot.scene, &slot.representation),
            _ => self.marker.clear(),
        }
        took
    }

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
        let producer = self.host.drawn.as_ref().and_then(|drawn| {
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
        let near = projection::producer_anchor(&self.host.state, &producer, self.host.rem)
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

    fn run_end(&self) -> Option<End> {
        let drawn = self.host.drawn.as_ref()?;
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

    fn said(&self, story: &Story) -> Said {
        if self.reveal_projection {
            return Said { label: Some("Item reveals".into()), tab: false, mark: None, buttons: Vec::new() };
        }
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

    fn run_again(&mut self, story: &mut Story) {
        let Some(end) = self.run_end() else {
            story.status = Some("the canvas has no by-hand event to press".into());
            return;
        };
        self.fire(story, end);
    }

    fn stop(&mut self, story: &mut Story, spore: String) {
        let (Some(slot), Some(chapter)) = (story.canvas_slot().cloned(), Self::chapter(story)) else { return };
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        let stopped = story.edit_chapter("Stop the loop", move |doc| {
            match result_story::stop_loop(doc, &chapter, &slot.scene, &slot.representation, &spore) {
                Ok(true) => Some(()),
                Ok(false) => None,
                Err(e) => {
                    *why_too.borrow_mut() = Some(e);
                    None
                }
            }
        });
        if !stopped {
            let why = why.borrow_mut().take();
            story.status = Some(why.unwrap_or_else(|| "The loop is not running.".into()));
        }
    }

    fn sync(&mut self, story: &Story) {
        let reveal = story.canvas_slot().and_then(|slot| {
            let doc = story.canvas_doc()?;
            if result_story::canvas(doc, &slot.scene, &slot.representation).is_some() {
                return None;
            }
            deck_spores::reveal_trace::project(doc, &Self::chapter(story)?, &slot.scene, &slot.representation)
        });
        if let Some(weave) = reveal {
            let signature = serde_json::to_string(&weave).ok();
            if self.source != signature || !self.reveal_projection {
                self.let_go();
                self.source = signature;
                self.master = None;
                self.tab = None;
                self.host.drawn = Some(weave::graph(&weave));
                self.reveal_projection = true;
            }
            return;
        }
        if self.reveal_projection {
            self.source = None;
            self.reveal_projection = false;
        }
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
            self.host.drawn = self.master.as_ref().map(|master| weave::graph(&master.weave));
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
            format!("{chapter}|{level}|{canvas}|{pin}|{results}|{canvases}|{}|{}", self.by_hand.signature(story), result_story::far::relay_up())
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
        self.host.drawn = (|| {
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

    fn let_go(&mut self) {
        self.host.let_go();
        self.reveal_revision = None;
        self.pointer.cancel();
        self.moving = false;
        self.menu = None;
        self.add = None;
    }

    fn read_only(&self, story: &mut Story) -> bool {
        if self.reveal_projection { return true; }
        if self.master.is_some() {
            story.status = Some(result_master::READ_ONLY.into());
        }
        self.master.is_some()
    }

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

    fn offer_text(&mut self, story: &mut Story, spore: String, item: String, at: (f32, f32)) {
        if self.read_only(story) {
            return;
        }
        let look_item = item == deck_spores::builtin::FRAME_LOOK;
        let preset_item = item == deck_spores::builtin::RENDER_PRESET;
        if !look_item && !preset_item {
            return;
        }
        let Some(drawn) = &self.host.drawn else { return };
        let Some(held) = drawn
            .weave
            .spores
            .iter()
            .find(|known| known.id == spore)
            .and_then(|spore| spore.interface.as_ref())
            .and_then(|interface| interface.items.iter().find(|known| known.id == item))
        else {
            return;
        };
        let rows: Vec<(result_edit::Row, Action)> = if look_item {
            let current = deck_space::story::Look::parse(held.text.as_deref().unwrap_or(""));
            let mut looks: Vec<deck_space::story::Look> =
                deck_space::story::SceneLook::ALL.into_iter().map(Into::into).collect();
            looks.push(deck_space::story::Look::Library(deck_space::story::INK.into()));
            if let Some(current) = current.clone().filter(|current| !looks.iter().any(|look| look.word() == current.word())) {
                looks.push(current);
            }
            looks
                .into_iter()
                .map(|look| {
                    let enabled = current.as_ref().is_none_or(|held| held.word() != look.word());
                    let row = result_edit::Row { id: "canvas_text", label: "", enabled };
                    (
                        row,
                        Action::Text {
                            spore: spore.clone(),
                            item: item.clone(),
                            text: look.word().to_string(),
                            label: look.name().to_string(),
                        },
                    )
                })
                .collect()
        } else {
            let current = held.text.as_deref().unwrap_or("");
            deck_video::Presets::builtin()
                .names()
                .into_iter()
                .map(|name| {
                    let enabled = name != current;
                    let row = result_edit::Row { id: "canvas_text", label: "", enabled };
                    (
                        row,
                        Action::Text {
                            spore: spore.clone(),
                            item: item.clone(),
                            text: name.to_string(),
                            label: name.to_string(),
                        },
                    )
                })
                .collect()
        };
        self.menu = Some(CanvasMenu { at, rows, rects: Vec::new() });
    }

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

    fn candidates(&self, story: &Story, library: &[registry::LibraryItem]) -> Vec<spore_checks::Candidate> {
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
        registry::candidates(&registry::Sources { chapter, rig: None, library, far: &self.far_sources, scenes: &[] }, &place)
    }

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

    fn offer_add(&mut self, story: &Story, from: Option<End>, at: (f32, f32), library: &[registry::LibraryItem]) -> bool {
        let candidates = self.candidates(story, library);
        let Some(Ok(offer)) = self.host.offer_add(from.as_ref(), at, &candidates, Language::English) else {
            return false;
        };
        self.add = Some(offer);
        true
    }

    pub(crate) fn take_add(&mut self) -> Option<deck_spores::add::Offer> {
        self.add.take()
    }

    pub(crate) fn add_row(&mut self, story: &mut Story, near: Point, candidate: &spore_checks::Candidate, join: Option<spore_checks::SporeJoin>) -> bool {
        let Some(slot) = story.canvas_slot().cloned() else {
            return false;
        };
        let Some(doc) = story.canvas_doc() else {
            return false;
        };
        let Some(canvas) = result_story::canvas(doc, &slot.scene, &slot.representation) else {
            return false;
        };
        let Ok(taken) = result_story::taken_spore_ids(doc, &slot.scene, &slot.representation) else {
            return false;
        };
        let place = deck_spores::add::Place { canvas, spore_ids: &taken };
        let landing = deck_spores::add::land(&place, candidate, near, join);
        self.canvas_command(
            story,
            canvas_edit::Command::Add {
                spore: landing.spore,
                at: landing.at,
                join: landing.join,
            },
        )
    }

    pub(crate) fn mark_loops(&mut self, found: &[LoopWarning], scene: &str, representation: &str) {
        self.marker.set(found, scene, representation);
    }

    pub(crate) fn draw(
        &mut self,
        story: &Story,
        d: &mut DrawList,
        t: &Tokens,
        area: Rect,
        cursor: (f32, f32),
    ) {
        self.sync(story);
        self.host.state.typing = story.expression_typing().map(|(spore, caret)| (spore.to_string(), caret));
        if self.host.drawn.is_none() {
            self.host.hits.clear();
            self.host.rem = t.size.rem(1.0);
            let why = if story.canvas_master().is_some() {
                "The master is no canvas of the open chapter."
            } else if story.canvas_slot().is_some() {
                "Load the chapter draft to see the slot's canvas."
            } else {
                "A representation's canvas opens from its Inspector."
            };
            let text = controls::fit_sans(d, t.size.font, why, area.w - 2.0 * t.size.pad);
            d.sans(area.x + t.size.pad, area.y + t.size.pad, t.size.font, &text, t.color.muted);
            return;
        }
        let said = self.said(story);
        let marked = story.canvas_slot().map_or_else(Vec::new, |slot| self.marker.on(&slot.scene, &slot.representation));
        self.host.marked = marked;
        let result_preview = self
            .host
            .drawn
            .as_ref()
            .and_then(|drawn| self.pointer.preview(cursor).and_then(|edit| result_edit::preview_canvas(&drawn.weave, edit)));
        let preview = result_preview.as_ref();
        let mut words = Words { said: &said, buttons: &mut self.head_buttons };
        let Some(canvas) = self.host.draw(d, t, area, cursor, preview, &mut words) else { return };
        if !self.reveal_projection { self.by_hand.draw(story, d, t, canvas); }
        self.host.draw_hand(d, t, canvas, cursor);
        self.draw_menus(d, t, area, cursor);
    }

    fn draw_menus(&mut self, d: &mut DrawList, t: &Tokens, area: Rect, cursor: (f32, f32)) {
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

    pub(crate) fn label(&self) -> Option<&str> {
        self.tab.as_ref().map(|tab| tab.label.as_str())
    }

    pub(crate) fn selected(&self) -> &[String] {
        &self.host.state.selected
    }

    pub(crate) fn point_on(&self, id: Option<&str>) -> Option<(f32, f32)> {
        let index = match id {
            Some(id) => Some(self.host.state.drawn.iter().position(|(known, _)| known == id)?),
            None => None,
        };
        let wanted = |hit: &Hit| match index {
            Some(i) => matches!(hit, Hit::Node(n) | Hit::NodeAlso(n) if *n == i),
            None => matches!(hit, Hit::Canvas),
        };
        let top = |x: f32, y: f32| self.host.hits.iter().rev().find(|(r, _)| r.has(x, y)).map(|(_, hit)| hit);
        self.host.hits.iter().filter(|(_, hit)| wanted(hit)).find_map(|(r, _)| {
            (1..8).flat_map(|j| (1..8).map(move |i| (r.x + r.w * i as f32 / 8.0, r.y + r.h * j as f32 / 8.0)))
                .find(|(x, y)| top(*x, *y).is_some_and(wanted))
        })
    }

    pub(super) fn select_nothing(&mut self) {
        self.host.state.selected.clear();
    }

    pub(crate) fn tab_button(&self) -> Option<Rect> {
        self.head_buttons.iter().find(|(_, b)| matches!(b, HeadButton::Tab)).map(|(r, _)| *r)
    }

    pub(crate) fn newer_button(&self) -> Option<Rect> {
        self.head_buttons.iter().find(|(_, b)| matches!(b, HeadButton::Newer)).map(|(r, _)| *r)
    }

    pub(crate) fn try_on_button(&self) -> Option<Rect> {
        self.head_buttons.iter().find(|(_, b)| matches!(b, HeadButton::TryOn)).map(|(r, _)| *r)
    }

    pub(crate) fn menu_rows(&self) -> Vec<(Rect, String)> {
        let Some(menu) = &self.menu else { return Vec::new() };
        menu.rects
            .iter()
            .zip(&menu.rows)
            .map(|(r, (row, action))| (*r, action.words(row)))
            .collect()
    }

    pub(crate) fn point_on_text(&self, id: &str, item: &str) -> Option<(f32, f32)> {
        let drawn = self.host.drawn.as_ref()?;
        let spore = drawn.weave.spores.iter().find(|spore| spore.id == id)?;
        let wanted = spore.interface.as_ref()?.items.iter().position(|one| one.id == item)?;
        self.host.hits.iter().find_map(|(rect, hit)| match hit {
            Hit::Text(node, index) if *index == wanted && self.host.state.drawn.get(*node).is_some_and(|(drawn_id, _)| drawn_id == id) => {
                Some((rect.x + rect.w * 0.5, rect.y + rect.h * 0.5))
            }
            _ => None,
        })
    }

    pub(crate) fn pin_on(&self, id: &str, port: &str, out: bool) -> Option<(f32, f32)> {
        let drawn = self.host.drawn.as_ref()?;
        let node = drawn.graph.nodes.iter().position(|node| node.id == id)?;
        let spore = drawn.weave.spores.iter().find(|spore| spore.id == id)?;
        let dir = if out { Direction::Out } else { Direction::In };
        let k = weave::visible_ports(&drawn.weave, spore, self.host.state.opened_ports.contains(id))
            .filter(|known| known.dir == dir)
            .position(|known| known.id == port)?;
        self.host.state.pins.iter()
            .find(|((n, o, i), _)| *n == node && *o == out && *i == k)
            .map(|(_, rect)| (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5))
    }

    pub(crate) fn marked(&self) -> &[String] {
        &self.host.marked
    }

    pub(crate) fn node_detail(&self, id: &str) -> Option<&str> {
        self.host.drawn.as_ref()?.graph.nodes.iter().find(|n| n.id == id).map(|n| n.detail.as_str())
    }

    pub(crate) fn at(&self, (x, y): (f32, f32)) -> bool {
        self.menu.is_some()
            || self.head_buttons.iter().any(|(r, _)| r.has(x, y))
            || self.host.hits.iter().any(|(r, _)| r.has(x, y))
    }

    pub(crate) fn press(&mut self, story: &mut Story, (x, y): (f32, f32), shift: bool) -> bool {
        self.host.last_at = (x, y);
        if self.reveal_projection {
            if !self.at((x, y)) { return false; }
            let hit = self.host.hit_at((x, y)).unwrap_or(Hit::Canvas);
            self.host.state.handle(Event::Shift(shift));
            if let Some(drawn) = &self.host.drawn {
                let lifted = self.host.hand.press_wire(&drawn.graph, &self.host.state.wires, Some(hit), shift, (x, y));
                if !lifted {
                    let (_, gesture) = self.host.state.handle_weave(Event::Press { hit, at: (x, y) }, Some(&drawn.weave));
                    if let Some(Gesture::TakePin(pin)) = gesture {
                        if !pin.1 && drawn.graph.links.iter().filter(|link| link.to == (pin.0, pin.2)).count() == 1 {
                            self.host.hand.start(deck_spores::hand::Hand::take(&drawn.graph, pin), (x, y));
                        } else {
                            story.status = Some("Pick one reveal connection.".into());
                        }
                    }
                }
                if let Some(hand) = self.host.hand.hand() {
                    let writable = hand.lifted.and_then(|index| drawn.thread_ids.get(index))
                        .is_some_and(|id| drawn.weave.threads.iter().any(|thread| &thread.id == id && thread.home.is_some()));
                    self.reveal_revision = story.chapter_key().filter(|key| story.chapter_history_settled(key))
                        .and_then(|key| story.chapter_draft_version(&key)).filter(|_| writable);
                    if self.reveal_revision.is_none() {
                        self.host.hand.cancel();
                        story.status = Some("This reveal link cannot be moved.".into());
                    }
                }
            }
            return true;
        }
        if self.at((x, y)) {
            self.by_hand.dismiss();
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
                    Action::Text { spore, item, text, .. } => {
                        self.canvas_command(story, canvas_edit::Command::SetItemText { spore, item, text });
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
                            let found = std::rc::Rc::new(std::cell::RefCell::new(Vec::<LoopWarning>::new()));
                            let found_too = found.clone();
                            let switched = std::rc::Rc::new(std::cell::Cell::new(false));
                            let switched_too = switched.clone();
                            let (scene_after, representation_after) = (slot.scene.clone(), slot.representation.clone());
                            story.edit_chapter("Switch canvas listener", move |doc| {
                                *found_too.borrow_mut() = result_story::loops::listening(doc, &chapter, &slot.scene, &slot.representation, &id).unwrap_or_default();
                                let changed = result_story::switch_listener(doc, &chapter, &slot.scene, &slot.representation, &id)
                                    .ok().filter(|changed| *changed).map(|_| ()).is_some();
                                switched_too.set(changed);
                                changed.then_some(())
                            });
                            let found = std::mem::take(&mut *found.borrow_mut());
                            let hint = loop_hint(&found);
                            if let Some(hint) = hint {
                                story.status = Some(hint);
                            }
                            if switched.get() {
                                self.marker.set(&found, &scene_after, &representation_after);
                            } else {
                                self.marker.clear();
                            }
                        }
                    }
                }
            }
            return true;
        }
        if let Some((at, button)) = self.head_buttons.iter().find(|(r, _)| r.has(x, y)).copied() {
            match button {
                HeadButton::Tab => self.offer_tab((at.x, at.y + at.h)),
                HeadButton::Newer => {
                    self.host.state.selected.clear();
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
        let hit = self.host.hit_at((x, y)).unwrap_or(Hit::Canvas);
        self.host.state.handle(Event::Shift(shift));
        let Some(drawn) = &self.host.drawn else {
            return true;
        };
        self.moving = result_edit::target(&self.host.state, &drawn.weave, hit).is_some();
        let scale = self.host.scale();
        if let Some(command) = self.pointer.press(&self.host.state, &drawn.weave, hit, (x, y), scale) {
            self.command(story, command);
            return true;
        }
        let mut edits = Edits { story: &mut *story, marker: &mut self.marker, master: self.master.is_some() };
        match self.host.press(&mut edits, hit, (x, y), shift) {
            Some(Gesture::Text { spore, item }) => self.offer_text(story, spore, item, (x, y)),
            Some(Gesture::Fire { spore, item }) if item == builtin::LOOP_STOP => self.stop(story, spore),
            Some(Gesture::Fire { item, .. }) if self.by_hand.press(story, &item) => {}
            Some(Gesture::Fire { spore, item }) => self.fire(story, End { spore, port: item }),
            _ => {}
        }
        true
    }

    pub(crate) fn expression_at(&self, id: &str) -> Option<(f32, f32)> {
        self.host.state.expressions.iter().find(|(_, known)| known == id).map(|(r, _)| (r.x + r.w * 0.5, r.y + r.h * 0.5))
    }

    fn press_expression(&mut self, story: &mut Story, (x, y): (f32, f32)) -> bool {
        let Some(id) = self.host.state.expressions.iter().find(|(r, _)| r.has(x, y)).map(|(_, id)| id.clone()) else {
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
        let Some(text) = self.host.drawn.as_ref().and_then(|drawn| drawn.weave.spores.iter().find(|spore| spore.id == id)).and_then(|spore| deck_spores::builtin::condition_text(spore).map(str::to_string)) else {
            return false;
        };
        self.last_expression = None;
        self.host.state.selected = vec![id.clone()];
        story.canvas_selected(std::slice::from_ref(&id));
        story.begin_expression(&id, &text);
        true
    }

    pub(crate) fn context_with_library(&mut self, story: &mut Story, (x, y): (f32, f32), library: &[registry::LibraryItem]) -> bool {
        self.host.last_at = (x, y);
        if self.reveal_projection { return self.at((x, y)); }
        if self.menu.take().is_some() {
            return true;
        }
        if self.master.is_some() {
            if self.master.as_ref().and_then(result_master::Master::try_on).is_some() {
                return self.offer_try_on(story, (x, y));
            }
            story.status = Some(result_master::READ_ONLY.into());
            return self.host.drawn.is_some();
        }
        let Some(drawn) = &self.host.drawn else {
            return false;
        };
        let hit = self.host.hit_at((x, y));
        if let Some(id) = hit.and_then(|hit| result_edit::target(&self.host.state, &drawn.weave, hit)) {
            let rows = result_edit::menu(&drawn.weave, &id, &self.host.state.selected)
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
        if let Some(id) = spore.filter(|id| authored(drawn, id)) {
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
            let ids: Vec<String> = if self.host.state.selected.contains(&id) {
                self.host.state
                    .selected
                    .iter()
                    .filter(|id| authored(drawn, id))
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
        self.offer_add(story, None, (x, y), library)
    }

    pub(crate) fn move_to(&mut self, at: (f32, f32)) -> bool {
        self.host.moved(at);
        self.held()
    }

    pub(crate) fn release_with_library(&mut self, story: &mut Story, library: &[registry::LibraryItem]) -> bool {
        self.moving = false;
        if self.reveal_projection {
            if let Some(drawn) = &self.host.drawn {
                self.host.state.handle_weave(Event::Release, Some(&drawn.weave));
            }
            if let Some(revision) = self.reveal_revision.take() {
                self.release_reveal(story, revision);
            }
            return true;
        }
        let command = self.pointer.release(self.host.last_at);
        let mut edits = Edits { story: &mut *story, marker: &mut self.marker, master: self.master.is_some() };
        let released = self.host.release(&mut edits);
        match released {
            Let::Nothing => command.is_some_and(|command| self.command(story, command)),
            Let::Done(taken) => taken,
            Let::Add { from, at } => self.offer_add(story, Some(from), at, library),
        }
    }

    fn release_reveal(&mut self, story: &mut Story, revision: u64) {
        use deck_spores::hand::{LetGo, WireIntent};
        let Some(key) = story.chapter_key() else { self.host.hand.cancel(); return };
        let Some(slot) = story.canvas_slot().cloned() else { self.host.hand.cancel(); return };
        let chapter = key.address();
        let current = story.canvas_doc().and_then(|doc| deck_spores::reveal_trace::project(doc, &chapter, &slot.scene, &slot.representation));
        if story.chapter_draft_version(&key) != Some(revision) || !story.chapter_history_settled(&key)
            || current.as_ref().and_then(|weave| serde_json::to_string(weave).ok()) != self.source {
            self.host.hand.cancel();
            story.status = Some("The draft changed. Pick the reveal again.".into());
            return;
        }
        let Some(weave) = current else { self.host.hand.cancel(); return };
        match self.host.finish_wire_with(None, Language::English, |from, to, lifted| {
            spore_checks::check_wire(&weave, from, to, |id| Some(id) == lifted)
                .map_err(|why| why.sentence(Language::English))
        }) {
            Some(LetGo::Edit(WireIntent::Reconnect { thread, to })) => {
                let saved = story.edit_chapter("Retarget item reveal", |doc| {
                    deck_spores::reveal_trace::retarget(doc, &chapter, &slot.scene, &slot.representation, &thread, &to)
                });
                story.status = (!saved).then(|| "The reveal target could not be saved.".into());
            }
            Some(LetGo::Refused(why)) => story.status = Some(why),
            Some(_) => story.status = Some("Pick a lettering box to move the reveal.".into()),
            None => {}
        }
    }

    pub(crate) fn held(&self) -> bool {
        self.moving || self.host.held()
    }

    pub(crate) fn cancel(&mut self) -> bool {
        self.moving = false;
        self.reveal_revision = None;
        let hand = self.host.cancel();
        self.pointer.cancel() || hand
    }

    pub(crate) fn wheel(&mut self, (x, y): (f32, f32), delta: (f32, f32)) -> bool {
        if self.host.drawn.is_none() || !self.at((x, y)) {
            return false;
        }
        self.host.wheel((x, y), delta)
    }

    pub(crate) fn escape(&mut self) -> bool {
        self.menu.take().is_some() || self.cancel()
    }
}

#[cfg(test)]
#[path = "canvas_tests.rs"]
mod tests;

pub(crate) fn loop_hint(found: &[LoopWarning]) -> Option<String> {
    let texts: Vec<&str> = found.iter().map(|w| w.text.as_str()).collect();
    (!texts.is_empty()).then(|| texts.join(" "))
}

fn canvas_command(story: &mut Story, command: canvas_edit::Command) -> (bool, Vec<LoopWarning>) {
    let Some(slot) = story.canvas_slot().cloned() else {
        return (false, Vec::new());
    };
    let Some(chapter) = StoryCanvas::chapter(story) else {
        return (false, Vec::new());
    };
    let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
    let why_too = why.clone();
    let found = std::rc::Rc::new(std::cell::RefCell::new(Vec::<LoopWarning>::new()));
    let found_too = found.clone();
    let is_wire = matches!(command, canvas_edit::Command::Connect { .. } | canvas_edit::Command::Reconnect { .. } | canvas_edit::Command::Add { join: Some(_), .. });
    if !story.edit_chapter("Edit the canvas", move |doc| {
        if is_wire {
            *found_too.borrow_mut() = result_story::loops::wiring(doc, &chapter, &slot.scene, &slot.representation, &command).unwrap_or_default();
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
        return (false, Vec::new());
    }
    let found = std::mem::take(&mut *found.borrow_mut());
    if let Some(hint) = loop_hint(&found) {
        story.status = Some(hint);
    }
    (true, found)
}

struct Edits<'a> {
    story: &'a mut Story,
    marker: &'a mut Marker,
    master: bool,
}

impl Canvas for Edits<'_> {
    fn command(&mut self, command: canvas_edit::Command) -> bool {
        let slot = self.story.canvas_slot().cloned();
        let (took, found) = canvas_command(self.story, command);
        match (&slot, took) {
            (Some(slot), true) => self.marker.set(&found, &slot.scene, &slot.representation),
            _ => self.marker.clear(),
        }
        took
    }

    fn read_only(&mut self) -> bool {
        if self.master {
            self.story.status = Some(result_master::READ_ONLY.into());
        }
        self.master
    }

    fn say(&mut self, words: String) {
        self.story.status = Some(words);
    }

    fn authored(&self, drawn: &Drawn, id: &str) -> bool {
        authored(drawn, id)
    }
}

fn authored(drawn: &Drawn, id: &str) -> bool {
    deck_spores::host::authored(drawn, id)
}

struct Words<'a> {
    said: &'a Said,
    buttons: &'a mut Vec<(Rect, HeadButton)>,
}

impl Head for Words<'_> {
    fn width(&self, d: &DrawList, t: &Tokens) -> f32 {
        self.said.width(d, t)
    }

    fn draw(&mut self, d: &mut DrawList, t: &Tokens, row: Rect, cursor: (f32, f32)) {
        *self.buttons = self.said.draw(d, t, row, cursor);
    }
}
