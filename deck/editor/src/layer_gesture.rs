//! A check run's driver for the Scene layer picture pick (`--gesture layer:STEP,ARG`): the tree row, the Inspector's
//! picture row and pills, the Library's cards and buttons pressed where they were painted, through the window's own
//! pointer, press and release. Each frame it takes the scene's fingerprint as the autosave of a normal run does, so
//! ctrl+s sends exactly what was edited and nothing else.
use crate::scene::Field;
use crate::{App, Hit};
use deck_kit::editor::library::Hit as Lib;
use deck_space::scene_edit::Part;

impl App {
    pub(crate) fn script_layer_gesture(&mut self) -> bool {
        let Some((step, arg)) = self.args.gesture.clone() else { return false };
        if let Some(case) = step.strip_prefix("part:") {
            self.part_gesture(case, &arg);
            return true;
        }
        if let Some(case) = step.strip_prefix("drop:") {
            self.look_scene();
            self.drop_gesture(case, &arg);
            return true;
        }
        let Some(step) = step.strip_prefix("layer:").map(str::to_owned) else { return false };
        self.look_scene();
        match step.as_str() {
            "show" => self.layer_show(&arg),
            "pick" => self.layer_pick(&arg),
            "typed" => self.layer_typed(&arg),
            "clear" => self.layer_clear(),
            "refuse" => self.layer_refuse(&arg),
            "switch" => self.layer_switch(&arg),
            "remove" => self.layer_remove(&arg),
            "holder" => self.layer_holder(&arg),
            other => tracing::error!("--gesture layer:{other}: no such step"),
        }
        true
    }

    // --gesture part:drop,image | part:edit,model | part:reopen,model.
    // The host supplies an ordinary scene with a group "stand" and its light "key".
    // --library-drag uses the same painted card and stage release as a hand drop.
    fn part_gesture(&mut self, step: &str, kind: &str) {
        use deck_space::scene_parts::PartContent;
        self.script_slots();
        self.script_library();
        self.look_scene();
        let frame = self.frames;
        match (step, frame) {
            ("drop" | "edit", 166) => {
                let (address, _, _) = self.args.library_drag.as_ref().expect("a Library drag");
                let v = self.scene.as_ref().expect("open ordinary scene");
                let Part::Free(i) = v.sel else { panic!("stage drop did not select a free part") };
                let p = &v.edit.doc.parts[i];
                assert_eq!(p.content.name(), kind);
                assert_eq!(address.split_once(':'), Some((kind, p.content.file().expect("file part"))));
            }
            ("drop", 172) | ("edit", 229) => {
                assert!(self.pending(), "the normal save must see the edit");
                self.save();
            }
            ("edit", 171 | 176 | 181) => {
                let key = match frame { 171 => "w", 176 => "e", _ => "r" };
                self.part_drag(key);
            }
            ("edit", 187) => self.press_at("Set group", self.field_at(Field::Parent)),
            ("edit", 190) => {
                let menu = self.menu.as_mut().expect("Set group opened its chooser");
                menu.ta.insert("stand");
                let id = menu.ta.chosen().expect("stand group in the picker");
                self.pick(id);
                let v = self.scene.as_ref().unwrap();
                let Part::Free(i) = v.sel else { panic!("model selection lost") };
                assert_eq!(v.edit.doc.parts[i].parent.as_deref(), Some("stand"));
            }
            ("edit", 198) => {
                let v = self.scene.as_ref().unwrap();
                let i = v.edit.doc.parts.iter().position(|p| p.id == "stand" && p.content == PartContent::Group).unwrap();
                self.press_at("group tree row", self.row_at(Part::Free(i)));
            }
            ("edit", 202) => {
                let lights = |app: &App| {
                    let mut l = [[0.; 8]; 1];
                    assert_eq!(app.stage.space.write_lights(glam::Vec3::ZERO, &mut l), 1);
                    assert_eq!(l[0][3], -1., "directional light");
                    l[0]
                };
                let before = lights(self);
                self.part_drag("e");
                assert_ne!(before, lights(self), "group rotation changes the authored light direction");
            }
            ("edit" | "reopen", 380) => {
                let v = self.scene.as_ref().unwrap();
                let i = v.edit.doc.parts.iter().position(|p| p.content.name() == "model").expect("placed model");
                let p = &v.edit.doc.parts[i];
                assert_eq!(p.parent.as_deref(), Some("stand"));
                assert_ne!(p.transform.rotation, [0.; 3]);
                assert_ne!(p.transform.scale, [1.; 3]);
                let frame = deck_space::scene_parts::frames(&v.edit.doc.parts).unwrap()[i].0;
                let mut draws = Vec::new();
                self.stage.space.write_figures(&mut draws);
                assert!(draws.iter().any(|d| d.world.abs_diff_eq(frame, 1e-5)), "decoded GLB in its saved world pose");
                for part in &v.edit.doc.parts {
                    if matches!(part.content, PartContent::Image { .. } | PartContent::Video { .. }) {
                        let space = &self.stage.space;
                        let slot = space.portraits.slots.iter().position(|s| Some(s.picture.id.as_str()) == part.content.file())
                            .expect("media slot requested");
                        assert!(space.portraits.ready(slot), "media asset loaded for {}", part.id);
                    }
                }
                eprintln!("part-check frame {frame:?} model {} local {:?}", p.id, p.transform);
            }
            ("drop" | "edit" | "reopen", _) => {}
            _ => panic!("unknown part gesture {step}"),
        }
    }

    fn part_drag(&mut self, key: &str) {
        use crate::tools::Tool;
        use winit::keyboard::Key;
        let v = self.scene.as_ref().unwrap();
        let Part::Free(i) = v.sel else { panic!("select a part for {key}") };
        let before = v.edit.doc.parts[i].transform;
        let (r, _) = v.marks.iter().find(|(_, mark)| *mark == crate::scene_stage::Mark::Free(i)).expect("painted part handle");
        let (x, y) = (r.x + 8., r.y + 10.);
        let tool = self.tool_shortcut(&Key::Character(key.into())).expect("stage tool shortcut");
        self.tools.tool = tool;
        self.pointer(x, y);
        self.press();
        assert!(matches!(self.panel.drag, Some(crate::Drag::FreePart(index, active, ..)) if index == i && active == tool));
        self.pointer(x + 24., y - 12.);
        self.release();
        let after = self.scene.as_ref().unwrap().edit.doc.parts[i].transform;
        match tool {
            Tool::Move => assert_ne!(before.position, after.position),
            Tool::Rotate => assert_ne!(before.rotation, after.rotation),
            Tool::Scale => assert_ne!(before.scale, after.scale),
            Tool::Pick => unreachable!(),
        }
    }

    fn look_scene(&mut self) {
        if self.play.playing() {
            return;
        }
        if let Some(v) = self.scene.as_mut().filter(|v| v.inside.is_none()) {
            v.auto.look(crate::autosave::fingerprint(&v.edit.doc), std::time::Instant::now());
        }
    }

    fn tap(&mut self, (x, y): (f32, f32)) {
        self.pointer(x, y);
        self.press();
        self.release();
    }

    fn centre(r: deck_kit::base::draw::Rect) -> (f32, f32) {
        (r.x + r.w * 0.5, r.y + r.h * 0.5)
    }

    fn row_at(&self, part: Part) -> Option<(f32, f32)> {
        let i = self.scene.as_ref()?.rows.iter().position(|p| *p == part)?;
        self.panel.hits.iter().find(|(_, h)| *h == Hit::Row(i)).map(|(r, _)| Self::centre(*r))
    }

    fn field_at(&self, f: Field) -> Option<(f32, f32)> {
        self.panel.hits.iter().find(|(_, h)| *h == Hit::SceneField(f)).map(|(r, _)| Self::centre(*r))
    }

    fn card_at(&self, address: &str) -> Option<(f32, f32)> {
        let i = self.library.entries.iter().position(|e| e.address == address)?;
        self.library.browser.hits.iter().find(|(_, h)| *h == Lib::Card(i)).map(|(r, _)| Self::centre(*r))
    }

    fn lib_at(&self, hit: Lib) -> Option<(f32, f32)> {
        self.library.browser.hits.iter().find(|(_, h)| *h == hit).map(|(r, _)| Self::centre(*r))
    }

    fn picking(&self) -> bool {
        self.build.full.as_deref() == Some(crate::library::PANEL) && self.library.browser.hits.iter().any(|(_, h)| *h == Lib::Action)
    }

    fn layers(&self) -> Vec<Option<String>> {
        self.scene.as_ref().map(|v| v.edit.doc.stage.layers.iter().map(|l| l.image.clone()).collect()).unwrap_or_default()
    }

    fn scene_id(&self) -> String {
        self.scene.as_ref().map(|v| v.edit.doc.id.clone()).unwrap_or_default()
    }

    fn pending(&self) -> bool {
        self.scene.as_ref().is_some_and(|v| v.auto.now())
    }

    fn say(&self, what: &str) {
        eprintln!("layer-check frame {} scene {} {what}: layers {:?}, picking {}, unsaved edit {}", self.frames, self.scene_id(), self.layers(), self.picking(), self.pending());
    }

    fn press_at(&mut self, what: &str, at: Option<(f32, f32)>) {
        let at = at.unwrap_or_else(|| panic!("layer-check: {what} is not painted at frame {}", self.frames));
        eprintln!("layer-check frame {} press {what} at {:.0},{:.0}", self.frames, at.0, at.1);
        self.tap(at);
    }

    fn select_layer(&mut self, l: usize) {
        let at = self.row_at(Part::Layer(l));
        self.press_at(&format!("tree row layer {}", l + 1), at);
        assert_eq!(self.scene.as_ref().map(|v| v.sel), Some(Part::Layer(l)), "the layer row selects the layer");
    }

    fn open_picker(&mut self) {
        let at = self.field_at(Field::Picture);
        self.press_at("Inspector picture row", at);
    }

    fn picker_shown(&self) {
        assert!(self.picking(), "the Library is the full picture picker");
        let kinds: Vec<String> = self.library.entries.iter().map(|e| format!("{} ({})", e.address, e.kind.word())).collect();
        assert!(self.library.entries.iter().all(|e| e.kind == deck_catalog::library::Kind::Image), "the picker lists pictures only: {kinds:?}");
        eprintln!("layer-check frame {} picker lists {kinds:?}", self.frames);
    }

    fn save(&mut self) {
        let edited = self.pending();
        self.save_now();
        self.say(&format!("ctrl+s (an edit to send: {edited})"));
    }

    /// `show,EXPECTED`: layer 2 selected; its picture is EXPECTED (empty: an empty place)
    fn layer_show(&mut self, expected: &str) {
        if self.frames == 40 {
            self.select_layer(1);
            let want = Some(expected.to_string()).filter(|e| !e.is_empty());
            assert_eq!(self.layers().get(1).cloned().flatten(), want, "layer 2 as reopened");
            self.say("reopened");
        }
    }

    /// `pick,PATH`: layer 2's picture row opens the picker, PATH's card chosen and used, then ctrl+s
    fn layer_pick(&mut self, path: &str) {
        match self.frames {
            40 => self.select_layer(1),
            50 => {
                self.open_picker();
            }
            55 => self.picker_shown(),
            60 => {
                let at = self.card_at(&format!("image:{path}"));
                self.press_at("picture card", at);
                self.say("card chosen");
            }
            70 => {
                let before = self.layers();
                let at = self.lib_at(Lib::Action);
                self.press_at("Use picture", at);
                let after = self.layers();
                assert_eq!(after.first(), before.first(), "layer 1 untouched");
                assert_eq!(after.get(1).cloned().flatten().as_deref(), Some(path), "layer 2 takes the picked path");
                assert!(!self.picking(), "Use closes the picker");
                self.say("used");
            }
            75 => self.save(),
            _ => {}
        }
    }

    /// `typed,TEXT`: Type path on layer 2, TEXT typed over the old path, Enter, then ctrl+s
    fn layer_typed(&mut self, text: &str) {
        match self.frames {
            40 => self.select_layer(1),
            50 => {
                let at = self.field_at(Field::Fill);
                self.press_at("Type path", at);
                assert!(self.edit.is_some(), "Type path starts typing");
            }
            55 => {
                let f = &mut self.edit.as_mut().expect("typing").field;
                f.select_all();
                f.insert(text);
                self.say("typed");
            }
            60 => {
                self.commit_edit();
                assert_eq!(self.layers().get(1).cloned().flatten().as_deref(), Some(text), "layer 2 takes the typed path");
                self.say("entered");
            }
            65 => self.save(),
            _ => {}
        }
    }

    /// `clear`: Clear on layer 2, then ctrl+s
    fn layer_clear(&mut self) {
        match self.frames {
            40 => self.select_layer(1),
            50 => {
                let at = self.field_at(Field::Empty);
                self.press_at("Clear", at);
                assert_eq!(self.layers().get(1).cloned().flatten(), None, "Clear empties layer 2");
                self.say("cleared");
            }
            55 => self.save(),
            _ => {}
        }
    }

    /// `refuse,PATH`: the picker on layer 2, PATH (a card called a picture whose file is not one) used and refused,
    /// Cancel, then ctrl+s with nothing to send
    fn layer_refuse(&mut self, path: &str) {
        match self.frames {
            40 => self.select_layer(1),
            50 => self.open_picker(),
            55 => self.picker_shown(),
            60 => {
                let at = self.card_at(&format!("image:{path}"));
                self.press_at("mislabelled card", at);
            }
            70 => {
                let before = self.layers();
                let at = self.lib_at(Lib::Action);
                self.press_at("Use picture", at);
                assert_eq!(self.layers(), before, "a refused file fills nothing");
                assert!(self.picking(), "the picker stays open after a refusal");
                assert!(!self.pending(), "no edit to send after a refusal");
                self.say("refused");
            }
            80 => {
                let before = self.layers();
                let at = self.lib_at(Lib::Back);
                self.press_at("Cancel", at);
                assert_eq!(self.layers(), before, "Cancel fills nothing");
                self.say("cancelled");
            }
            85 => {
                assert!(!self.picking(), "Cancel closes the picker");
                assert!(!self.pending(), "no edit to send after Cancel");
                self.save();
            }
            _ => {}
        }
    }

    /// `switch,PATH`: the picker on A's layer 2 with PATH chosen; Scene B taken to the front as its tab press does, then the
    /// old Use pressed before the next frame's check
    fn layer_switch(&mut self, path: &str) {
        match self.frames {
            40 => self.select_layer(1),
            50 => self.open_picker(),
            60 => {
                let at = self.card_at(&format!("image:{path}"));
                self.press_at("picture card", at);
            }
            70 => {
                let use_at = self.lib_at(Lib::Action);
                let b = self.tabs.find("scene:fixture-b").expect("Scene B's tab");
                self.activate(b);
                self.follow_cell();
                assert_eq!(self.scene_id(), "fixture-b", "Scene B in front");
                let before = self.layers();
                if let Some(v) = self.scene.as_mut() {
                    v.sel = Part::Layer(1);
                }
                self.press_at("the old Use picture", use_at);
                assert_eq!(self.layers(), before, "the old pick fills nothing on Scene B");
                assert!(!self.pending(), "nothing to send for Scene B");
                self.say("old Use on Scene B");
            }
            80 => {
                assert!(!self.picking(), "the picker is closed");
                self.save();
            }
            _ => {}
        }
    }

    /// `remove,PATH`: the picker on layer 2 with PATH chosen; layer 2 removed and a new empty layer added through the
    /// Inspector's handlers, then the old Use pressed
    fn layer_remove(&mut self, path: &str) {
        match self.frames {
            40 => self.select_layer(1),
            50 => self.open_picker(),
            60 => {
                let at = self.card_at(&format!("image:{path}"));
                self.press_at("picture card", at);
            }
            70 => {
                let use_at = self.lib_at(Lib::Action);
                let (x, y) = self.cursor;
                self.scene_field(Field::Remove, x, y);
                self.scene_field(Field::AddLayer, x, y);
                let after = self.layers();
                assert_eq!(after.len(), 2, "one layer left and one new");
                assert_eq!(self.scene.as_ref().map(|v| v.sel), Some(Part::Layer(1)), "the replacement sits at the old index");
                self.press_at("the old Use picture", use_at);
                assert_eq!(self.layers(), after, "the old pick fills no replacement layer");
                assert_eq!(after.get(1).cloned().flatten(), None, "the replacement stays empty");
                self.say("old Use after removal");
            }
            80 => assert!(!self.picking(), "the picker is closed"),
            _ => {}
        }
    }

    fn holder_json(&self) -> String {
        self.scene.as_ref().and_then(|v| v.edit.doc.holders.first()).map(|h| serde_json::to_string(h).unwrap_or_default()).unwrap_or_default()
    }

    fn takes(&self, address: &str) -> String {
        match self.library.entries.iter().find(|e| e.address == address) {
            Some(e) => format!("{:?}", self.library.takes(e)),
            None => "not listed".into(),
        }
    }

    /// a card dragged from the Library onto the first holder's mark on the stage, through press, moves and release
    fn drag_to_holder(&mut self, address: &str) {
        let from = self.card_at(address);
        let to = self.scene.as_ref().and_then(|v| v.marks.iter().find(|(_, m)| *m == crate::scene_stage::Mark::Slot(0))).map(|(r, _)| Self::centre(*r));
        let (from, to) = (from.unwrap_or_else(|| panic!("{address} card not painted")), to.expect("the holder's mark on the stage"));
        eprintln!("layer-check frame {} drag {address} from {:.0},{:.0} to the holder at {:.0},{:.0}", self.frames, from.0, from.1, to.0, to.1);
        self.pointer(from.0, from.1);
        self.press();
        for k in 1..=4 {
            let f = k as f32 / 4.0;
            self.pointer(from.0 + (to.0 - from.0) * f, from.1 + (to.1 - from.1) * f);
        }
        self.release();
    }

    /// `holder,ITEM+CHARACTER`: the typed holder's filter and fit read, CHARACTER dropped on it (refused); the picker
    /// opened and cancelled on layer 2; the filter and fit again, ITEM dropped on it (fills)
    fn layer_holder(&mut self, arg: &str) {
        let (item, character) = arg.split_once('+').expect("holder,ITEM+CHARACTER");
        match self.frames {
            40 => {
                let at = self.row_at(Part::Slot(0));
                self.press_at("tree row holder", at);
                eprintln!("layer-check frame 40 holder before {} · takes {item}: {} · takes {character}: {}", self.holder_json(), self.takes(item), self.takes(character));
            }
            45 => {
                let before = self.holder_json();
                self.drag_to_holder(character);
                assert_eq!(self.holder_json(), before, "the holder's filter refuses {character}");
                self.say("character dropped on the holder");
            }
            50 => self.select_layer(1),
            55 => self.open_picker(),
            60 => self.picker_shown(),
            65 => {
                let at = self.lib_at(Lib::Back);
                self.press_at("Cancel", at);
            }
            70 => {
                assert!(!self.picking(), "Cancel closes the picker");
                let at = self.row_at(Part::Slot(0));
                self.press_at("tree row holder", at);
                eprintln!("layer-check frame 70 holder after {} · takes {item}: {} · takes {character}: {}", self.holder_json(), self.takes(item), self.takes(character));
            }
            75 => {
                let before = self.holder_json();
                self.drag_to_holder(item);
                assert_ne!(self.holder_json(), before, "{item} fills the holder");
                self.say(&format!("holder after the drop {}", self.holder_json()));
            }
            _ => {}
        }
    }
}

/// the drop check's run: the held upload let go, the held Library answer let go, the frame it all settled
static DROP_RUN: std::sync::Mutex<(bool, bool, Option<u64>)> = std::sync::Mutex::new((false, false, None));

/// A check run's driver for a disk file dropped on a Scene layer's picture row (`--gesture drop:CASE,FILE|EXPECT`):
/// the window's own drop handler with a real file, the rows and pills pressed where they were painted. The fixture holds
/// the upload's answer (and in `stale` the Library's answer after it) until a file of that name appears in
/// `DECK_DROP_RELEASE`.
impl App {
    fn release_held(&self, name: &str) {
        let dir = std::env::var("DECK_DROP_RELEASE").expect("DECK_DROP_RELEASE: where the fixture waits for its release");
        std::fs::write(std::path::Path::new(&dir).join(name), b"go").expect("the release file");
        eprintln!("drop-check frame {} let go the held {name} answer", self.frames);
    }

    fn drop_say(&self, what: &str) {
        let target = self.layer_drop.as_ref().map(|t| t.layer + 1);
        let (mode, sel) = (if self.play.playing() { "Play" } else { "Edit" }, self.scene.as_ref().map(|v| v.sel));
        eprintln!("drop-check frame {} scene {} {mode} selected {sel:?} {what}: layers {:?}, upload pending {}, target layer {target:?}, unsaved edit {}, Library chosen {:?}", self.frames, self.scene_id(), self.layers(), self.library.upload_pending(), self.pending(), self.library.browser.chosen);
    }

    fn drop_file(&mut self, file: &str, at: (f32, f32)) {
        let (mode, sel) = (if self.play.playing() { "Play" } else { "Edit" }, self.scene.as_ref().map(|v| v.sel));
        eprintln!("drop-check frame {} {mode} selected {sel:?}: drop {file} at {:.0},{:.0} on {} (the OS pointer reads {:?})", self.frames, at.0, at.1, self.recipient(at), self.drop_point());
        self.file_dropped(std::path::Path::new(file), at);
    }

    /// what lies at `at`: the panel control, a float over it, the Library, the stage mark
    fn recipient(&self, at: (f32, f32)) -> String {
        let hit = self.panel.hits.iter().find(|(r, _)| r.has(at.0, at.1)).map(|(_, h)| match h {
            Hit::SceneField(f) => format!("Inspector {f:?}"),
            Hit::Row(i) => format!("tree row {i}"),
            Hit::Stage => "the stage".to_string(),
            Hit::Ground => "a panel's ground".to_string(),
            Hit::Nothing => "nothing".to_string(),
            Hit::Switch => "the Edit / Play switch".to_string(),
            _ => "another panel control".to_string(),
        });
        let float = self.panels().floats.covers(at.0, at.1);
        let library = self.library.browser.hit(at.0, at.1).is_some();
        let mark = self.scene.as_ref().and_then(|v| crate::scene_stage::under(&v.marks, at.0, at.1));
        format!("[panel hit {hit:?}, under a float {float}, Library {library}, stage mark {mark:?}]")
    }

    fn handle_of(&self, l: usize) -> Option<(f32, f32)> {
        self.scene.as_ref()?.marks.iter().find(|(_, m)| *m == crate::scene_stage::Mark::Layer(l)).map(|(r, _)| Self::centre(*r))
    }

    /// a Library card pressed, carried in four moves and let go at `to`, through the window's own pointer calls
    fn drag_card(&mut self, address: &str, to: (f32, f32)) {
        let from = self.card_at(address).unwrap_or_else(|| panic!("{address} card not painted"));
        assert!(!self.panels().floats.covered(crate::library::PANEL, from.0, from.1), "no panel lies over the {address} card");
        let (mode, sel) = (if self.play.playing() { "Play" } else { "Edit" }, self.scene.as_ref().map(|v| v.sel));
        eprintln!("drop-check frame {} {mode} selected {sel:?}: drag {address} from {:.0},{:.0} to {:.0},{:.0} on {}", self.frames, from.0, from.1, to.0, to.1, self.recipient(to));
        self.pointer(from.0, from.1);
        self.press();
        for k in 1..=4 {
            let f = k as f32 / 4.0;
            self.pointer(from.0 + (to.0 - from.0) * f, from.1 + (to.1 - from.1) * f);
        }
        self.release();
    }

    /// `card,-|EXPECT`: A1 selected, the Library picture card dropped on A2's uncovered stage handle (layer 2 becomes
    /// EXPECT, no upload). `card-play,FILE|-`: A2 selected, Play (its layout shows the DOP panel over the handles), the
    /// card dropped on the stage – A2's handle where it is uncovered, else open stage – and FILE on A2's Inspector picture
    /// row: both refused; Stop, then ctrl+s
    fn card_gesture(&mut self, case: &str, file: &str, expect: &str) {
        const CARD: &str = "image:fixture/chosen.png";
        let seed = |p: &str| Some(format!("fixture/{p}.png"));
        let open = |a: &Self, at: (f32, f32)| !a.panels().floats.covers(at.0, at.1) && a.library.browser.hit(at.0, at.1).is_none();
        let card_frame = if case == "card" { 45 } else { 47 };
        match self.frames {
            40 => self.select_layer(if case == "card" { 0 } else { 1 }),
            43 if case == "card-play" => {
                self.set_play(true);
                assert!(self.play.playing(), "Play");
                self.drop_say("Play on");
            }
            // Play's layout has no Library: the member opens it through Views
            44 if case == "card-play" => {
                self.view_to(crate::library::PANEL, deck_ui::stage::ViewState::Panel);
                // the Mixer of Play's layout lies over the Library's cards, its Camera tools over the layer handles
                self.view_to("mixer", deck_ui::stage::ViewState::Hidden);
                self.view_to("dop", deck_ui::stage::ViewState::Hidden);
                self.drop_say("the Library opened, the Mixer and the Camera tools hidden through Views");
            }
            f if f == card_frame => {
                let handle = self.handle_of(1).expect("A2's handle on the stage");
                if !open(self, handle) {
                    eprintln!("drop-check frame {} A2's handle at {handle:?} lies under {}: it cannot be hidden here", self.frames, self.recipient(handle));
                }
                assert!(open(self, handle), "A2's handle at {handle:?} is not covered (by a float, by the Library)");
                let to = handle;
                eprintln!("drop-check frame {} Library hits painted: {}, card {CARD} at {:?}, the Library panel shown {}", self.frames, self.library.browser.hits.len(), self.card_at(CARD), self.panels().floats.places().get(crate::library::PANEL).is_some_and(|p| !p.closed));
                if self.card_at(CARD).is_none() {
                    eprintln!("drop-check frame {} {CARD} is not painted: the stage-card route cannot start here", self.frames);
                    self.drop_say("no card to carry");
                    return;
                }
                self.drag_card(CARD, to);
                assert!(!self.library.upload_pending(), "a card uploads nothing");
                let want = if case == "card" { vec![seed("a1"), Some(expect.to_string()), seed("a3")] } else { vec![seed("a1"), seed("a2"), seed("a3")] };
                assert_eq!(self.layers(), want, "only A2 takes the card (Play: nothing)");
                assert!(case == "card" || self.play.playing(), "still Play");
                self.drop_say("card let go");
            }
            52 if case == "card-play" => {
                let at = self.field_at(Field::Picture).expect("A2's picture row is painted in Play");
                self.drop_file(file, at);
                assert!(!self.library.upload_pending() && self.layer_drop.is_none(), "Play: the Inspector drop starts no upload");
                assert_eq!(self.layers(), vec![seed("a1"), seed("a2"), seed("a3")], "Play: nothing fills");
                self.drop_say("file dropped in Play");
            }
            57 if case == "card-play" => {
                self.set_play(false);
                self.drop_say("Stop");
            }
            62 => self.save(),
            _ => {}
        }
    }

    fn front(&mut self, key: &str) {
        let i = self.tabs.find(key).unwrap_or_else(|| panic!("{key}'s tab"));
        self.activate(i);
        self.follow_cell();
    }

    fn pill(&mut self, f: Field) {
        let at = self.field_at(f);
        self.press_at(&format!("Inspector {f:?}"), at);
    }

    /// what happens while the upload is held
    fn drop_between(&mut self, case: &str, file: &str) {
        match case {
            "select" => self.select_layer(0),
            "b" => {
                self.front("scene:fixture-b");
                assert_eq!(self.scene_id(), "fixture-b", "Scene B in front");
            }
            "reopen" => {
                let a = self.tabs.find("scene:fixture-a").expect("Scene A's tab");
                self.close_tab(a);
            }
            "remove2" => self.pill(Field::Remove),
            "remove1" => {
                self.select_layer(0);
                self.pill(Field::Remove);
            }
            "edit" => {
                self.select_layer(0);
                self.pill(Field::Anchor);
            }
            "play" | "play-hold" => {
                self.set_play(true);
                assert!(self.play.playing(), "Play");
            }
            "twice" => {
                let at = self.field_at(Field::Picture).expect("the picture row");
                self.drop_file(file, at);
                assert!(self.layer_drop.as_ref().is_some_and(|t| t.layer == 1), "the second drop takes nothing over");
            }
            _ => return,
        }
        self.drop_say(case);
    }

    /// the way back to the same view and index before the upload is let go
    fn drop_return(&mut self, case: &str) {
        match case {
            "b" => self.front("scene:fixture-a"),
            "reopen" => self.open_item("scene:fixture-a", "Fixture A"),
            "remove2" | "remove1" | "edit" => self.select_layer(1),
            "play" => self.set_play(false),
            _ => return,
        }
        self.drop_say(&format!("{case}: back"));
    }

    /// `drop:CASE,FILE|EXPECT`: layer 2 selected, FILE dropped on its picture row (`window`: on the stage), the case's
    /// step while the upload is held, then let go; EXPECT is layer 2's picture after it all settled (`-`: no layer of
    /// the scene shows a dropped file), then ctrl+s
    fn drop_gesture(&mut self, case: &str, arg: &str) {
        let (file, expect) = arg.split_once('|').unwrap_or((arg, "-"));
        if case.starts_with("card") {
            return self.card_gesture(case, file, expect);
        }
        let (mut released, mut stale_done, done) = *DROP_RUN.lock().expect("the run");
        let f = self.frames;
        match f {
            40 => self.select_layer(1),
            45 => {
                let (w, h) = self.window_size();
                let at = match case {
                    "window" => (w * 0.5, h * 0.45),
                    // the grid floor right of the stage's middle: no panel, no mark
                    "window-audio" => (w * 0.62, h * 0.66),
                    _ => self.field_at(Field::Picture).expect("layer 2's picture row is painted"),
                };
                if case == "window-audio" {
                    assert!(!self.panels().floats.covers(at.0, at.1) && self.scene.as_ref().and_then(|v| crate::scene_stage::under(&v.marks, at.0, at.1)).is_none(), "empty window space");
                }
                self.drop_file(file, at);
                match case {
                    "refused" => assert!(!self.library.upload_pending() && self.layer_drop.is_none(), "a file whose name says no picture is refused before any upload"),
                    "window" | "window-audio" => assert!(self.library.upload_pending() && self.layer_drop.is_none(), "an ordinary drop uploads for no layer"),
                    _ => assert!(self.library.upload_pending() && self.layer_drop.as_ref().is_some_and(|t| t.layer == 1), "the drop on layer 2's picture row uploads for it"),
                }
                self.drop_say("dropped");
            }
            50 => self.drop_between(case, file),
            // the tree is painted anew the frame after a tab or Play changed
            51 if case == "b" => self.select_layer(1),
            53 => self.drop_return(case),
            54 if case == "b" || case == "play" => {
                self.select_layer(1);
                self.drop_say("selected layer 2 again");
            }
            _ => {}
        }
        if f > 53 && !released && case != "refused" {
            let back = case != "reopen" || (self.scene_id() == "fixture-a" && self.row_at(Part::Layer(1)).is_some());
            if back && case == "reopen" {
                self.select_layer(1);
                self.drop_say("reopen: back");
            }
            if back && f >= 56 {
                self.release_held("put");
                released = true;
            }
        }
        if matches!(case, "stale" | "twice-window") && released && !stale_done && self.library.refreshing() {
            self.drop_say("the Library is asked again");
            if case == "stale" {
                self.select_layer(0);
                self.pill(Field::Anchor);
                self.select_layer(1);
                self.drop_say("edited while the Library's answer is held");
            } else {
                let other = std::path::Path::new(file).with_file_name("drop-other.png");
                let (w, h) = self.window_size();
                self.drop_file(&other.to_string_lossy(), (w * 0.5, h * 0.45));
                assert!(self.library.refreshing() && self.layer_drop.as_ref().is_some_and(|t| t.layer == 1), "a drop elsewhere starts no second upload while the Library is asked again");
                self.drop_say("dropped another file on the stage while the Library's answer is held");
            }
            self.release_held("assets");
            stale_done = true;
        }
        let settled = (released || case == "refused") && !self.library.upload_pending() && self.layer_drop.is_none();
        let done = match done {
            None if f > 45 && settled => {
                self.drop_say("settled");
                let shown: Vec<String> = self.layers().into_iter().flatten().collect();
                if case == "play-hold" {
                    assert!(self.play.playing(), "the upload came back while Play is on");
                }
                if case == "window-audio" {
                    assert_eq!(self.library.browser.chosen, [expect.to_string()], "the refreshed family is chosen");
                    assert!(!shown.iter().any(|p| p.contains("drop")), "no layer changes: {shown:?}");
                } else if expect == "-" {
                    assert!(!shown.iter().any(|p| p.contains("drop")), "no layer shows a dropped file: {shown:?}");
                } else {
                    assert_eq!(self.layers().get(1).cloned().flatten().as_deref(), Some(expect), "layer 2 takes exactly the returned picture");
                    assert_eq!(shown.iter().filter(|p| p.contains("drop")).count(), 1, "only layer 2: {shown:?}");
                }
                Some(f)
            }
            d => d,
        };
        if done.is_some_and(|d| f == d + 2) && case == "play-hold" {
            self.set_play(false);
            self.drop_say("Stop after the late answer");
        }
        if done.is_some_and(|d| f == d + 5) {
            self.save();
        }
        *DROP_RUN.lock().expect("the run") = (released, stale_done, done);
    }
}
