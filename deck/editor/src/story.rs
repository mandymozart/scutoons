use crate::{panels, show, App};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_ui::story_editor::{self as view, AnimaticFrame, ChapterKey, Controls, Key, Pick, Read, Story};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};

mod beside;
mod by_hand;
mod far;
mod make;
pub(crate) mod masters;
pub(crate) mod canvas;
mod replay;
mod composition_replay;
mod stage;
mod timeline;
#[cfg(test)]
mod script_tests;
#[cfg(test)]
mod history_tests;
pub(crate) use stage::Paint;
pub(crate) use replay::navigation_shot;

const PANELS: [deck_kit::editor::floats::Spec; 9] = [
    view::STORY_PANEL, view::INSPECTOR_PANEL, view::SCRIPT_PANEL, view::CANVAS_PANEL, view::PAGE_PANEL, panels::HOME[0], panels::HOME[1], panels::BUILD[8],
    // the Inspector's Attach opens it as the full-screen pick of an existing file (closed else)
    deck_kit::editor::floats::Spec {
        id: crate::library::PANEL,
        name: "Library",
        icon: "grid",
        about: "The toon's files: an Inspector's Attach picks an existing one for a piece.",
        place: deck_kit::editor::floats::Place::at(deck_kit::editor::floats::Corner::BottomLeft, 0.0, 0.0).closed(),
        essential: false,
        inline: false,
    },
];

type Reading = (Read, Receiver<Result<show::api::Draft, String>>);
type ScriptReading = (view::ScriptRequest, Receiver<Result<Vec<(String, Option<String>, serde_json::Value)>, String>>);

pub struct Native {
    pub(crate) story: Story,
    pub panels: panels::Panels,
    controls: Controls,
    preview_reader: Option<std::process::Child>,
    reads: Vec<Reading>,
    script_reads: Vec<ScriptReading>,
    script_seen: u64,
    /// the slot canvas's widget state (canvas.rs, #1114) and the serial it last reopened the float for
    canvas: canvas::StoryCanvas,
    far_sources: Option<far::Discovery>,
    canvas_seen: u64,
    next_loop_turn: std::time::Instant,
    /// the masters and bundles of the catalog, the review of a newer version (masters.rs)
    masters: masters::Masters,
    linked_scene: Option<(ChapterKey, String)>,
    awaiting_login: Option<ChapterKey>,
    pub(crate) fixture: bool,
    stage: stage::NativeStage,
    timeline: timeline::Host,
    making: Option<make::Reply>,
    animatic_frame: Option<AnimaticFrame>,
    animatic_trace: Vec<serde_json::Value>,
}

impl Native {
    /// the Story Inspector's control under a point (file_drop.rs reads the shot's picture row, #1184)
    pub(crate) fn inspector_at(&self, (x, y): (f32, f32)) -> Option<view::InspectorPress> {
        view::inspector_hit(&self.controls.inspector, x, y)
    }

    pub fn new(fixture: Option<&Path>) -> Self {
        let mut story = Story::with_inspector_review(|doc, chapter, scene, rep| {
            deck_spores::results::story::review(doc, chapter, scene, rep)
                .map(|review| review.map(|review| review.orphaned))
        })
        .with_canvas_core(beside::CORE);
        let mut stage = stage::NativeStage::default();
        let mut masters = masters::Masters::default();
        if let Some(file) = fixture {
            if let Err(why) = std::fs::read_to_string(file).map_err(|why| why.to_string()).and_then(|text| {
                stage.scene.load_fixture(&text)?;
                masters.load_fixture(&text)?;
                story.load_native_fixture(&text)
            }) {
                story.status = Some(format!("Story fixture: {why}"));
            }
        }
        Self { story, panels: panels::Panels::new(&PANELS), controls: Controls::default(), preview_reader: None, reads: Vec::new(), script_reads: Vec::new(), script_seen: 0, canvas: canvas::StoryCanvas::default(), far_sources: None, canvas_seen: 0, next_loop_turn: std::time::Instant::now(), masters, linked_scene: None, awaiting_login: None, fixture: fixture.is_some(), stage, timeline: timeline::Host::default(), making: None, animatic_frame: None, animatic_trace: Vec::new() }
    }

    pub(crate) fn history_doc(&self) -> Option<(show::api::Route, Option<u64>)> {
        if self.fixture {
            return None;
        }
        let key = self.story.chapter_key()?;
        Some((show::api::Route::Entity(key.address()), self.story.chapter_draft_version(&key)))
    }

    pub(crate) fn history_settled(&self) -> bool {
        self.story.chapter_key().is_none_or(|key| {
            self.story.chapter_history_settled(&key)
                && !self.reads.iter().any(|(read, _)| read == &Read::Chapter(key.clone()))
        })
    }

    pub(crate) fn history_reopen(&mut self, key: &ChapterKey, api: &show::api::Api) -> Result<(), String> {
        let draft = api.read_story(&Read::Chapter(key.clone()))?;
        let version = draft.version.ok_or("Chapter draft has no version ID")?;
        self.story.receive_history_chapter(key, draft.content, version)
    }

    pub(super) fn write_saved_fixture(&self, path: &Path) -> Result<(), String> {
        let saved = self.story.saved_fixture().ok_or("No Story saves")?;
        std::fs::write(path, saved).map_err(|why| why.to_string())
    }

    pub(crate) fn cancel_scene_link(&mut self) {
        self.linked_scene = None;
    }

    /// The loops a change beside the canvas – a canvas picked into its slot – would close (#1197): the canvas float
    /// marks the wires of the slot it shows, a hint beside a change the pick already went through.
    pub(crate) fn mark_canvas_loops(&mut self, found: &[deck_spores::results::story::loops::LoopWarning], scene: &str, representation: &str) {
        self.canvas.mark_loops(found, scene, representation);
    }

    fn read_chapter(&mut self, key: ChapterKey, api: &show::api::Api) {
        self.read(Read::Toons, api);
        self.read(Read::Toon(key.toon.clone()), api);
        self.request(Read::Chapter(key), api);
    }

    fn read(&mut self, what: Read, api: &show::api::Api) {
        if self.story.has(&what) { return; }
        self.request(what, api);
    }

    fn request(&mut self, what: Read, api: &show::api::Api) {
        if self.reads.iter().any(|(pending, _)| pending == &what) || self.fixture {
            return;
        }
        let api = api.clone();
        let request = what.clone();
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(api.read_story(&request));
        });
        if !matches!(what, Read::ChapterAt(..)) {
            self.story.status = Some("Loading…".into());
        }
        self.reads.push((what, receive));
    }

    fn read_script(&mut self, request: view::ScriptRequest, api: &show::api::Api) {
        if self.fixture {
            return;
        }
        let locales = self.story.script_locales();
        let references = if request.attach { self.story.script_candidates() } else { vec![request.reference.clone()] };
        let api = api.clone();
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let mut found = Vec::new();
            for reference in references {
                for key in view::script::script_keys(&reference, &locales) {
                    match api.draft(&key) {
                        Ok(Some(draft)) => {
                            let locale = key.rsplit(':').next().map(str::to_string);
                            found.push((reference.clone(), locale, draft.content));
                            break;
                        }
                        Ok(None) => continue,
                        Err(why) => {
                            let _ = send.send(Err(why));
                            return;
                        }
                    }
                }
            }
            let _ = send.send(Ok(found));
        });
        self.script_reads.push((request, receive));
    }

    fn poll_scripts(&mut self) {
        self.script_reads.retain(|(request, receive)| {
            if !self.story.script_target_live(request.epoch) { return false; }
            let reply = match receive.try_recv() {
                Ok(reply) => reply,
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => Err("Story script read was interrupted".into()),
            };
            match reply {
                Ok(found) if found.is_empty() => {
                    self.story.status = Some(if request.attach {
                        "No season script of this toon has a draft to attach".into()
                    } else {
                        format!("{}: no script draft exists", request.reference)
                    });
                }
                Ok(found) => {
                    for (reference, locale, content) in found {
                        if let Err(why) = self.story.receive_script(reference, locale, content) {
                            self.story.status = Some(why);
                        }
                    }
                    if request.attach {
                        self.story.begin_script_pick();
                    } else if let Some(scene) = request.scene {
                        self.story.show_script_scene(&request.reference, scene);
                    }
                }
                Err(why) => self.story.status = Some(why),
            }
            false
        });
    }

    fn poll(&mut self) {
        self.reads.retain(|(read, receive)| {
            let reply = match receive.try_recv() {
                Ok(reply) => reply,
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => Err("Story read was interrupted".into()),
            };
            let result = reply.and_then(|draft| {
                if let Read::Scene(id) = read {
                    let version = draft.version.ok_or("Scene draft has no version ID")?;
                    if self.story.receive_scene_draft(id, draft.content.clone(), version)? {
                        self.stage.reload_scene(id, draft.content, version);
                    }
                    return Ok(());
                }
                self.story.receive_versioned(read, draft.content, draft.version)?;
                if let Read::Chapter(key) = read {
                    if let Some((_, scene)) = self.linked_scene.take_if(|(target, _)| target == key) {
                        self.story.open_linked_scene(key, &scene)?;
                    }
                }
                Ok(())
            });
            if result.is_ok() || !self.story.story_read_failed(read) {
                self.story.status = result.err();
            }
            false
        });
    }

    fn poll_loops(&mut self) {
        use deck_spores::results::story::{advance_loops, loops_due, LOOP_TURN_INTERVAL};
        let now = std::time::Instant::now();
        if now < self.next_loop_turn {
            return;
        }
        self.next_loop_turn = now + LOOP_TURN_INTERVAL;
        let Some(chapter) = self.story.chapter_key() else { return };
        if !self.story.canvas_doc().is_some_and(loops_due) {
            return;
        }
        let mut problem = None;
        self.story.edit_chapter("Run the next loop round", |doc| match advance_loops(doc, &chapter.address()) {
            Ok(changed) => changed.then_some(()),
            Err(error) => {
                problem = Some(error);
                None
            }
        });
        if problem.is_some() {
            self.story.status = problem;
        }
    }

    pub fn draw(&mut self, d: &mut crate::ui::Ui, t: &Tokens, (w, h): (f32, f32), top: f32, paint: Paint<'_>) {
        if self.awaiting_login.is_some() && crate::sign_in::current().token().is_some() {
            if let Some(key) = self.awaiting_login.take() {
                self.read_chapter(key, &show::api::Api::new(paint.api.into()));
            }
        }
        if self.script_seen == self.story.script_serial() && self.story.script_panel().is_some()
            && self.panels.floats.closed(view::SCRIPT_PANEL.id)
        {
            self.story.cancel_script();
            self.controls.script.clear();
        }
        self.poll_composition_preview();
        self.poll();
        self.poll_loops();
        self.poll_scripts();
        self.poll_make(paint.api);
        self.poll_timeline(paint.api);
        self.poll_masters(paint.api);
        if !self.fixture {
            for read in self.story.timeline_history_reads() {
                self.request(read, &show::api::Api::new(paint.api.into()));
            }
        }
        let pointer = paint.pointer;
        let area = story_area(t, (w, h), top);
        let stage = self.controls.draw_native_timeline(&self.story, d, t, area, pointer, paint.clock_seconds);
        let animatic = self.controls.animatic(&self.story);
        self.poll_media(paint.api, animatic.as_ref());
        self.poll_page_pictures(paint.api);
        self.play_song(animatic.as_ref(), paint.volume, paint.live);
        let mut shown: Vec<(&'static str, f32, Option<f32>)> = self.story.panels(d, t).into_iter().map(|p| (p.id, p.content.0, Some(p.content.1))).collect();
        if paint.picking {
            shown.push((crate::library::PANEL, crate::library::WIDTH, None));
        }
        let previous_stage = self.panels.stage.clone();
        if self.story.composing() {
            self.panels.stage = deck_ui::stage::StageState::default().add(view::PAGE_PANEL.id).add(view::STORY_PANEL.id).add(view::INSPECTOR_PANEL.id);
        }
        self.panels.layout(d, t, ((w, h), top), self.controls.timeline_area().as_slice(), &shown);
        self.panels.stage = previous_stage;
        self.stage.look_hits.clear();
        if paint.dark || self.story.composing() {
            self.stage.hits.clear();
        } else {
            let backdrop = Rect { x: 0.0, y: 0.0, w, h };
            self.stage.draw(&mut self.story, d, t, (stage, backdrop, &self.panels.floats), paint, animatic.as_ref());
        }
        self.animatic_frame = animatic;
        if self.script_seen != self.story.script_serial() {
            self.script_seen = self.story.script_serial();
            if self.story.script_panel().is_some() {
                self.panels.floats.reopen(view::SCRIPT_PANEL.id);
            }
        }
        // the base's draft version bump reaches the chapter's `event:changed` listeners (#1151)
        self.canvas.listen(&mut self.story);
        if self.canvas_seen != self.story.canvas_serial() {
            self.canvas_seen = self.story.canvas_serial();
            if self.story.canvas_open() {
                self.panels.floats.reopen(view::CANVAS_PANEL.id);
            }
        }
        if self.story.follows_canvas() {
            self.story.canvas_selected(self.canvas.selected());
        }
        self.controls.inspector.clear();
        self.controls.script.clear();
        self.controls.page.clear();
        for id in self.panels.floats.paint_order() {
            if !shown.iter().any(|p| p.0 == id) { continue; }
            // the host's Library fills its own float (the pick's cards are the editor's, not the model's)
            if id == crate::library::PANEL { continue; }
            if let Some(open) = self.panels.open(d, t, id, pointer, 0) {
                if id == view::STORY_PANEL.id {
                    self.story.draw_tree(d, t, (open.area, open.visible_area()), pointer, &mut self.controls.tree);
                    self.panels.close(d, open, &mut self.controls.tree);
                } else if id == view::SCRIPT_PANEL.id {
                    self.story.draw_script(d, t, open.area, &mut self.controls.script);
                    self.panels.close(d, open, &mut self.controls.script);
                } else if id == view::CANVAS_PANEL.id {
                    self.canvas.draw(&self.story, d, t, open.area, pointer);
                    self.panels.close(d, open, &mut self.canvas.host.hits);
                } else if id == view::PAGE_PANEL.id {
                    self.story.draw_page(d, t, if self.story.composing() { open.visible_area() } else { open.area }, pointer, &mut self.controls.page);
                    self.panels.close(d, open, &mut self.controls.page);
                } else {
                    self.story.draw_inspector(d, t, open.area, &mut self.controls.inspector);
                    self.story.draw_pick_looks(d, t, open.area, &mut self.stage.look_hits);
                    if let Some(view) = self.panels.floats.view(id) {
                        deck_kit::editor::floats::clip_hits(&view, &mut self.stage.look_hits, 0);
                        deck_kit::editor::floats::clip_hits_under(&self.panels.floats.above(id), &mut self.stage.look_hits, 0);
                    }
                    self.panels.close(d, open, &mut self.controls.inspector);
                }
            }
        }
    }

    pub fn draw_menu(&mut self, d: &mut DrawList, t: &Tokens, size: (f32, f32), top: f32, pointer: (f32, f32)) {
        self.controls.draw_menu(d, t, story_area(t, size, top), pointer);
    }

    pub fn wheel(&mut self, at: (f32, f32), delta: (f32, f32), zoom: bool) -> bool {
        if self.story.composing() {
            if let Some(page) = self.panels.floats.view(view::PAGE_PANEL.id).filter(|v| v.content.has(at.0, at.1)) {
                self.story.compose_wheel(delta, zoom, page.content, at);
                return true;
            }
        }
        self.canvas.wheel(at, delta)
            || self.controls.native_wheel(&mut self.story, at, delta, zoom, self.panels.floats.covers(at.0, at.1))
    }

    pub(crate) fn animatic_stopped(&self) -> Option<bool> {
        (self.story.level() == &view::Level::Scenes && self.controls.animatic_ready())
            .then(|| !self.controls.animatic_playing())
    }
}

fn story_area(t: &Tokens, (w, h): (f32, f32), top: f32) -> Rect {
    Rect { x: 0.0, y: top, w, h: (h - top - deck_kit::editor::status::reserve(t)).max(0.0) }
}

impl App {
    pub(crate) fn story_play(&mut self) {
        if !self.stage.dark && self.story_editor.animatic_stopped().is_some() {
            self.story_editor.controls.toggle_animatic();
        }
    }

    pub(crate) fn enter_story(&mut self, chapter: Option<ChapterKey>) {
        self.workspace = show::Workspace::Story;
        self.story_editor.leave_animatic();
        self.story_editor.controls = Controls::default();
        self.stage.rest();
        self.scene = None;
        let api = show::api::Api::new(self.args.api.clone());
        self.story_editor.cancel_scene_link();
        self.story_editor.awaiting_login = None;
        if let Some(key) = chapter {
            self.story_editor.story.open_chapter(key.clone());
            if self.autosaves && self.auth.token().is_none() {
                self.story_editor.awaiting_login = Some(key);
            } else {
                self.story_editor.read_chapter(key, &api);
            }
        } else {
            self.story_editor.read(Read::Toons, &api);
            self.story_editor.story.close_chapter();
        }
    }

    pub(crate) fn open_story_link(&mut self, chapter: ChapterKey, scene: Option<String>) {
        let address = chapter.address();
        // An explicit launch starts at the chapter overview, even if this tab already shows a shot.
        self.story_editor.story.close_chapter();
        if self.tabs.front().is_some_and(|tab| tab.key == address) {
            // open_item normally leaves the front tab alone. A launch needs a fresh chapter.
            self.enter_story(Some(chapter.clone()));
        } else {
            self.open_item(&address, &crate::tabs::name_of(&address));
        }
        let Some(scene) = scene else { return };
        if self.story_editor.fixture {
            self.story_editor.story.status = self.story_editor.story.open_linked_scene(&chapter, &scene).err();
        } else {
            self.story_editor.linked_scene = Some((chapter, scene));
        }
    }

    pub(crate) fn story_timeline_blur(&mut self) {
        if self.workspace == show::Workspace::Story {
            let story = &mut self.story_editor;
            story.timeline.previous_press = None;
            story.controls.blur_timeline(&mut story.story);
        }
    }

    pub(crate) fn story_press(&mut self, x: f32, y: f32) -> bool {
        if self.story_editor.story.composing() && self.story_editor.panels.full.is_none() {
            if let Some(view::InspectorPress::Compose(action)) = self.story_editor.inspector_at((x,y)) {
                if action == view::ComposePress::Library {
                    self.pick_story_placement();
                } else {
                    self.story_editor.story.inspector_press(view::InspectorPress::Compose(action.clone()));
                    if action == view::ComposePress::Preview && self.args.gesture.is_none() {
                        self.story_editor.open_composition_preview();
                    } else if action == view::ComposePress::Return {
                        self.story_editor.close_composition_preview();
                    }
                }
                return true;
            }
            if self.story_editor.controls.page.iter().any(|(r, _)| r.has(x,y)) {
                let native = &mut self.story_editor;
                native.controls.press_at(&mut native.story, (x, y), true, self.started.elapsed().as_nanos() as u64);
                return true;
            }
        }
        if !matches!(view::inspector_hit(&self.story_editor.controls.inspector, x, y), Some(view::InspectorPress::EditScript | view::InspectorPress::ScriptCursor(_) | view::InspectorPress::EditAction | view::InspectorPress::ActionCursor(_) | view::InspectorPress::OwnCursor { .. })) {
            self.story_editor.story.blur_text_field();
        }
        if view::stage_hit(&self.story_editor.stage.look_hits, x, y).is_some() {
            self.story_timeline_blur();
            return self.story_stage_press(x, y);
        }
        // a panel of the host's takes its own presses; Story's are all read below
        let own = [view::STORY_PANEL.id, view::INSPECTOR_PANEL.id, view::SCRIPT_PANEL.id, view::CANVAS_PANEL.id, view::PAGE_PANEL.id];
        let float = self.panels_mut().floats.raise_at(x, y);
        if float.is_some_and(|id| !own.contains(&id)) {
            self.story_timeline_blur();
            return false;
        }
        let story = &mut self.story_editor;
        let panel = story.panels.floats.covers(x, y);
        let now_ns = self.started.elapsed().as_nanos() as u64;
        if !panel && story.controls.timeline_area().is_some_and(|r| r.has(x, y)) {
            let double = story.timeline.previous_press.replace((now_ns, (x, y))).is_some_and(|(then, (px, py))| {
                now_ns.saturating_sub(then) < 400_000_000 && (px - x).hypot(py - y) < 4.0
            });
            if double && story.controls.timeline_input(&mut story.story, deck_kit::editor::timeline::Event::AddKeyAt(x, y)) {
                story.timeline.previous_press = None;
                return true;
            }
        } else {
            story.timeline.previous_press = None;
        }
        if story.canvas.press(&mut story.story, (x, y), self.mods.shift_key()) {
            // beside a canvas the Inspector follows its selection; a press elsewhere gives it back
            story.story.canvas_selected(story.canvas.selected());
            if let Some(ask) = story.canvas.asked.take() {
                self.canvas_asked(ask);
            }
            return true;
        }
        if !matches!(float, Some(id) if id == view::INSPECTOR_PANEL.id || id == view::CANVAS_PANEL.id) {
            story.story.leave_canvas_selection();
        }
        let request = story.controls.press_at(&mut story.story, (x, y), panel, now_ns);
        if let Some(address) = story.story.open_request.take() {
            self.open_item(&address, &crate::tabs::name_of(&address));
            return true;
        }
        if let Some(piece) = story.story.attach_request.take() {
            self.pick_story_piece(piece);
            return true;
        }
        if let Some(key) = story.story.picture_request.take() {
            self.pick_story_slot(&key);
            return true;
        }
        if let Some(request) = story.story.script_request.take() {
            let api = show::api::Api::new(self.args.api.clone());
            story.read_script(request, &api);
            return true;
        }
        if self.story_request(request) { return true; }
        !panel && self.story_stage_press(x, y)
    }

    /// The add menu the slot canvas asked for, opened as the kit's typeahead where it was asked.
    pub(crate) fn open_story_add_menu(&mut self) {
        let Some(ask) = self.story_editor.canvas.take_add() else { return };
        let at = crate::adding::AddAt::Story { near: ask.near.clone() };
        self.menu = Some(crate::Menu {
            ta: ask.typeahead(false, ""), from: None, far: None, rigs: false,
            add: crate::adding::spore_choices(&at, &ask.list), far_new: None, scene: None, preset: None,
        });
    }

    pub(crate) fn story_add(&mut self, near: protocol::spore_network::Point, candidate: &protocol::spore_checks::Candidate, join: Option<protocol::spore_checks::SporeJoin>) -> bool {
        let story = &mut self.story_editor;
        story.canvas.add_row(&mut story.story, near, candidate, join)
    }

    pub(crate) fn story_context(&mut self, x: f32, y: f32) -> bool {
        let library = self.library.spore_sources();
        let story = &mut self.story_editor;
        story.canvas.context_with_library(&mut story.story, (x, y), &library)
            || story.controls.context(&story.story, (x, y), story.panels.floats.covers(x, y))
    }

    pub(crate) fn story_menu_press(&mut self, x: f32, y: f32) -> bool {
        let story = &mut self.story_editor;
        let request = story.controls.menu_press(&mut story.story, (x, y));
        self.story_request(request)
    }

    /// a key on the Inspector text being typed: a script's, or the picked shot's action (#1184)
    pub(crate) fn story_ime_active(&self) -> bool {
        self.workspace == show::Workspace::Story && !self.panel.field.focused
            && self.main_menu.is_none() && !self.tab_list && !self.switcher && self.panels().full.is_none()
            && self.history.asking.is_none() && self.scene_prompt.is_none() && self.edit.is_none()
            && self.menu.is_none() && self.library.browser.typing.is_none()
            && self.story_editor.story.text_field().is_some()
    }

    pub(crate) fn story_ime_cursor(&self) -> Option<Rect> {
        if !self.story_ime_active() || !self.story_editor.story.lettering_typing() { return None; }
        let cursor = self.story_editor.story.text_field()?.cursor;
        self.story_editor.controls.page.iter().find_map(|(rect, press)| match press {
            view::PagePress::Compose(view::ComposePress::Cursor(byte)) if *byte == cursor => Some(*rect),
            _ => None,
        })
    }

    pub(crate) fn story_ime(&mut self, ime: winit::event::Ime) {
        use winit::event::Ime;
        let typing = self.story_editor.story.lettering_typing();
        self.lettering_latency.event(typing && matches!(ime, Ime::Preedit(..) | Ime::Commit(_)));
        self.story_editor.story.edit_text_field(|field| match ime {
            Ime::Preedit(s, cursor) => field.preedit(s, cursor),
            Ime::Commit(s) => field.insert(&s),
            Ime::Disabled => field.preedit(String::new(), None),
            Ime::Enabled => {},
        });
    }

    pub(crate) fn story_script_key(&mut self, event: &winit::event::KeyEvent) -> bool {
        use winit::keyboard::{Key, NamedKey};
        if self.story_editor.story.text_field().is_none() { return false; }
        if event.state != winit::event::ElementState::Pressed { return true; }
        let (command, shift) = (self.mods.control_key() || self.mods.super_key(), self.mods.shift_key());
        let key = event.logical_key.as_ref();
        if key == Key::Named(NamedKey::Escape) {
            self.story_editor.story.blur_text_field();
            return true;
        }
        let character = match key { Key::Character(c) => c.to_ascii_lowercase(), _ => String::new() };
        if command && character == "s" && self.story_editor.story.lettering_typing() {
            self.story_editor.story.finish_lettering();
            return true;
        }
        self.lettering_latency.event(self.story_editor.story.lettering_typing() && (!command || matches!(character.as_str(), "v" | "x")));
        if command && matches!(character.as_str(), "c" | "x") {
            let selected = self.story_editor.story.text_field().unwrap().selected().to_string();
            if !selected.is_empty() {
                if let Some(clipboard) = self.clipboard.as_mut() { let _ = clipboard.set_text(selected); }
            }
        }
        let paste = if command && character == "v" {
            self.clipboard.as_mut().and_then(|clipboard| clipboard.get_text().ok())
        } else { None };
        self.story_editor.story.edit_text_field(|field| match key {
            Key::Named(NamedKey::Backspace) => field.backspace(),
            Key::Named(NamedKey::Delete) => field.delete(),
            Key::Named(NamedKey::ArrowLeft) => field.left(command, shift),
            Key::Named(NamedKey::ArrowRight) => field.right(command, shift),
            Key::Named(NamedKey::ArrowUp) => field.vertical(false, shift),
            Key::Named(NamedKey::ArrowDown) => field.vertical(true, shift),
            Key::Named(NamedKey::Home) => field.home(shift),
            Key::Named(NamedKey::End) => field.end(shift),
            Key::Named(NamedKey::Enter) => field.insert("\n"),
            _ if command => match character.as_str() {
                "a" => field.select_all(),
                "x" => { if field.selection().is_some() { field.backspace(); } },
                "v" => { if let Some(text) = paste { field.insert(&text.replace("\r\n", "\n")); } },
                _ => {},
            },
            _ if !self.mods.alt_key() => {
                if let Some(text) = event.text.as_ref().filter(|text| !text.chars().any(char::is_control)) { field.insert(text); }
            },
            _ => {},
        });
        true
    }

    pub(crate) fn story_key(&mut self, logical_key: &winit::keyboard::Key, repeat: bool) -> bool {
        use winit::keyboard::{Key as WinitKey, NamedKey};
        if self.panel.field.focused || self.main_menu.is_some()
            || self.tab_list || self.switcher || self.panels().full.is_some()
            || self.mods.control_key() || self.mods.super_key() || self.mods.alt_key() || self.mods.shift_key()
        {
            return false;
        }
        let key = match logical_key {
            WinitKey::Named(NamedKey::Enter) => Key::Enter,
            WinitKey::Named(NamedKey::Escape) => Key::Escape,
            _ => return false,
        };
        let story = &mut self.story_editor;
        let request = story.controls.key(&mut story.story, key, repeat);
        self.story_request(request)
    }

    fn story_request(&mut self, request: Option<Option<Read>>) -> bool {
        let Some(request) = request else { return false };
        self.story_editor.cancel_scene_link();
        self.story_editor.stage.hits.clear();
        if let Some(request) = request {
            let api = show::api::Api::new(self.args.api.clone());
            if self.story_editor.story.timeline_needs_reload(&request) {
                self.story_editor.request(request.clone(), &api);
                return true;
            }
            self.story_editor.read(request.clone(), &api);
            if let Read::Chapter(key) = request {
                let address = key.address();
                self.open_item(&address, &crate::tabs::name_of(&address));
            }
        }
        true
    }

    pub(crate) fn script_story_gesture(&mut self) -> bool {
        let (Some(frames), Some((from, representation))) = (self.args.frames, &self.args.gesture) else { return false };
        if from != "story" || (!self.story_editor.fixture && !matches!(representation.as_str(), "proof-live" | "blocking-live" | "render-live")) { return false; }
        let representation = representation.clone();
        if self.exit == 0 {
            let result = match representation.as_str() {
                "composition" => self.replay_composition(),
                "lettering-latency" => self.replay_lettering_latency(),
                "looks" => self.replay_story_looks(frames),
                "keys" => self.replay_story_keys(frames),
                "navigation" => self.replay_story_navigation(frames),
                "compare" => self.replay_story_compare(frames),
                "cameras" => self.replay_story_cameras(frames, false),
                "cameras-reopen" => self.replay_story_cameras(frames, true),
                "timeline" => self.replay_story_timeline(frames, false),
                "timeline-reopen" => self.replay_story_timeline(frames, true),
                "animatic" => self.replay_story_animatic(frames),
                "inspector" => self.replay_story_inspector(frames),
                "shot" => self.replay_story_shot(frames),
                "way-in" => self.replay_story_way_in(frames),
                "canvas" => self.replay_story_canvas(frames),
                "masters" => self.replay_story_masters(frames),
                "bundles" => self.replay_story_bundles(frames),
                "proof" => self.replay_story_proof(frames),
                "proof-live" => self.replay_story_proof_live(),
                "blocking-live" => self.replay_story_blocking_live(),
                "render-live" => self.replay_story_render_live(),
                "copy" => self.replay_story_copy(frames),
                "wildcards" => self.replay_story_wildcards(frames),
                "by-hand" => self.replay_story_by_hand(frames),
                "condition" => self.replay_story_condition(frames),
                "far" => self.replay_story_far(frames),
                "loop" => self.replay_story_loop(frames),
                "loop-marker" => self.replay_story_loop_marker(frames),
                "shot-picture" | "shot-frame" | "shot-unblocked" => self.replay_story_picture(frames, &representation),
                _ => self.replay_story_gesture(frames, &representation),
            };
            if let Err(why) = result {
                eprintln!("Story fixture failed on frame {}. {why}", self.frames);
                self.exit = 1;
            }
        }
        true
    }

    fn replay_story_gesture(&mut self, frames: u64, representation: &str) -> Result<(), String> {
        const FIRST_CLICK: u64 = 2;
        const FINAL_CHECK: u64 = FIRST_CLICK + 5;
        const CHAPTER: &str = "chapter:catpope:3";
        const SCENE: &str = "story-25";
        const CANON: &str = "story-25-blocking";

        if frames <= FINAL_CHECK {
            return Err(format!("--gesture story,{representation} needs at least {} frames", FINAL_CHECK + 1));
        }
        let (kind, reference) = match representation {
            "scene-25" => ("webtoon", None),
            CANON => ("scene", Some("scene:catpope-3-25-blocking")),
            _ => return Err(format!("expected scene-25 or {CANON}, got {representation}")),
        };
        if self.frames == FINAL_CHECK {
            let chapter = self.tabs.front().map(|tab| tab.key.as_str());
            let picked = self.story_editor.story.selection()
                .map(|(scene, rep)| (scene.id.as_str(), scene.canon.as_str(), rep.id(), rep.kind(), rep.reference()));
            let expected = (SCENE, CANON, representation, kind, reference);
            if chapter != Some(CHAPTER) || picked != Some(expected) {
                return Err(format!("Expected {CHAPTER} {expected:?}. Selected {chapter:?} {picked:?}."));
            }
            println!("Story fixture accepted {CHAPTER} {SCENE} {representation} ({kind}), canon {CANON}");
        } else if (FIRST_CLICK..FINAL_CHECK).contains(&self.frames) {
            let path = [
                Pick::Toon("catpope".into()),
                Pick::Season(1),
                Pick::Chapter(ChapterKey { toon: "catpope".into(), number: 3 }),
                Pick::Scene(SCENE.into()),
                Pick::Representation(representation.into()),
            ];
            let target = &path[(self.frames - FIRST_CLICK) as usize];
            if self.workspace != show::Workspace::Story {
                return Err(format!("expected Story to expose {target:?}, found {:?}", self.workspace));
            }
            let Some((rect, _)) = self.story_editor.controls.tree.iter().find(|(_, pick)| pick == target) else {
                let visible: Vec<_> = self.story_editor.controls.tree.iter().map(|(_, pick)| pick).collect();
                return Err(format!("No clickable row for {target:?}. Visible rows {visible:?}. Status {:?}", self.story_editor.story.status));
            };
            let (x, y) = (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
            println!("Story fixture clicking {target:?} at ({x:.1}, {y:.1})");
            self.pointer(x, y);
            self.press();
            self.release();
        }
        Ok(())
    }
}
