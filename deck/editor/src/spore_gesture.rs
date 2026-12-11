//! The existing --gesture check driver, using the actual painted pins and the
//! same press, move, release and document transactions as window input.
use crate::{App, Hit};
use deck_spores::menu::Action;

impl App {
    pub(crate) fn script_spore_gesture(&mut self) -> bool {
        let Some((source, destination)) = self.args.gesture.clone() else {
            return false;
        };
        if let Some(path) = source.strip_prefix("unfold:") {
            let (track, group) = path.split_once('/').expect("unfold expects TRACK/GROUP");
            let edit = match destination.as_str() {
                "edit" => true,
                "view" => false,
                _ => panic!("unfold expects edit or view"),
            };
            self.script_unfold(track, group, edit);
            return true;
        }
        if let Some(card) = source.strip_prefix("lifecycle:") {
            match self.frames {
                6 => self.rig_spores.navigate("rig/track:pulse"),
                12 => self.rig_spores.frame_pins(&format!("{card}.events"), "events.start"),
                20 => {
                    let echo = self.stage.strips.iter().find(|s| s.track == "echo").expect("fixture listener strip");
                    assert!(echo.max < 0.001, "listener sounded before the gesture: {}", echo.max);
                    let at = self.rig_spores.play_point(card).expect("painted event control");
                    self.cursor = at;
                    assert!(self.rig_spores.press(at, false, false, true));
                    assert!(self.rig_spores.take_release(true));
                    let prior = self.stage.bundle.clone();
                    assert_eq!(self.finish_spore_drag(), (card == "hand").then_some(1));
                    if card == "hand2" {
                        assert_eq!(self.log.all.newest().map(|message| message.text.as_str()),
                            Some("No playable event inlet is wired to this spore."));
                    }
                    assert_eq!(self.stage.bundle, prior);
                }
                110 => {
                    let echo = self.stage.strips.iter().find(|s| s.track == "echo").unwrap();
                    assert_eq!(echo.max > 0.001, destination == "sounds", "listener peak {}", echo.max);
                    println!("event-spore listener={destination} peak={}", echo.max);
                }
                _ => {}
            }
            return true;
        }
        if let Some(track) = source.strip_prefix("result:") {
            self.script_results(track, &destination);
            return true;
        }
        if let Some(track) = source.strip_prefix("event:") {
            match self.frames {
                6 => self.rig_spores.navigate(&format!("rig/track:{track}")),
                12 if destination == "play" || destination == "refusal" => self.rig_spores.frame_pins("hand.events", "events.start"),
                20 if destination == "play" || destination == "refusal" => {
                    let at = self.rig_spores.play_point("hand").expect("the painted By hand button");
                    self.cursor = at;
                    assert!(self.rig_spores.press(at, false, false, true));
                    assert!(self.rig_spores.take_release(true));
                    let prior = self.stage.bundle.clone();
                    if destination == "refusal" {
                        assert_eq!(self.finish_spore_drag(), None);
                        assert_eq!(self.log.all.newest().map(|message| message.text.as_str()),
                            Some("No playable event inlet is wired to this spore."));
                        println!("event-spore refused=disconnected draft=unchanged");
                    } else {
                        assert_eq!(self.finish_spore_drag(), Some(1), "one live receiver");
                        println!("event-spore delivered=1 draft=unchanged");
                    }
                    assert_eq!(self.stage.bundle, prior);
                }
                20 => {
                    let at = self.rig_spores.blank_point(self.cursor).expect("blank canvas");
                    let library = self.library.spore_sources();
                    assert!(self.rig_spores.context_with_library(at, &self.stage.bundle, true, &library));
                    self.open_spore_menu();
                    assert!(self.menu.is_some(), "right click opened Add");
                    if destination != "menu" && !destination.starts_with("find:") {
                        let row = self.menu.as_ref().unwrap().add.iter().position(|choice| matches!(choice,
                            crate::adding::Choice::Spore { addition, .. } if addition.spore_kind == destination
                        )).expect("offered event choice");
                        self.pick(row);
                    }
                }
                24 => {
                    if let Some(query) = destination.strip_prefix("find:") {
                        self.menu.as_mut().expect("the Add menu is open for its scripted filter").ta.insert(query);
                    }
                }
                _ => {}
            }
            return true;
        }
        if let Some(spore) = source.strip_prefix("pore:") {
            let (spore, item) = (spore.to_owned(), destination.to_owned());
            self.script_pore(&spore, &item);
            return true;
        }
        if let Some(path) = source.strip_prefix("face:") {
            let (path, dy) = (path.to_owned(), destination.parse().unwrap_or(0.0));
            self.script_face(&path, dy);
            return true;
        }
        let Some(path) = source.strip_prefix("spore:") else {
            return false;
        };
        let Some((context, from)) = path.split_once('/') else {
            return false;
        };
        let (action, to) = destination
            .split_once(':')
            .unwrap_or(("connect", &destination));
        match self.frames {
            6 => self.rig_spores.navigate(&format!("rig/track:{context}")),
            12 => self.rig_spores.frame_pins(from, if action == "add" { "mix.in1" } else { to }),
            20 if action != "view" => {
                let point = if action == "cut" {
                    self.rig_spores.wire_point(from, to)
                } else {
                    self.rig_spores.pin_point(from, true)
                };
                let at = point.expect("scripted Spores source is visible");
                self.cursor = at;
                assert!(self.rig_spores.press(at, action == "cut", false, true));
            }
            24 if action != "view" => {
                let at = if matches!(action, "add" | "cut") {
                    self.rig_spores.blank_point(self.cursor).expect("a blank spot on the canvas")
                } else {
                    self.rig_spores.pin_point(to, false).expect("scripted Spores target is visible")
                };
                self.cursor = at;
                self.rig_spores.pointer(at);
            }
            28 if action != "view" => {
                let prior = self.stage.bundle.clone();
                let undo_len = self.undo.len();
                assert!(self.rig_spores.take_release(true));
                self.finish_spore_drag();
                if action == "refuse" {
                    assert_eq!(prior, self.stage.bundle, "a refused wire must leave the document intact");
                    assert_eq!(self.undo.len(), undo_len, "a refusal must leave undo intact");
                    assert!(self.menu.is_none());
                    return true;
                }
                if action == "add" {
                    assert_eq!(prior, self.stage.bundle, "an unopened choice must not create anything");
                    let (kind, inlet) = to.rsplit_once('.').expect("add expects kind.inlet");
                    let menu = self.menu.as_ref().expect("a wire to blank opens the chooser");
                    let row = menu.add.iter().position(|choice| matches!(choice,
                        crate::adding::Choice::Spore { addition, .. } if addition.spore_kind == kind
                            && addition.wire.as_ref().is_some_and(|wire| wire.inlet == inlet)
                    )).expect("the exact compatible inlet is offered");
                    self.pick(row);
                }
                assert_ne!(
                    prior, self.stage.bundle,
                    "gesture did not change the host document"
                );
                assert_eq!(self.undo.last(), Some(&prior), "one host undo checkpoint");
                assert_eq!(self.undo.len(), undo_len + 1);
                if let crate::rigs::Copy::File(path) = &self.draft {
                    assert_eq!(
                        crate::wires::load_draft(path, &self.stage.base),
                        self.stage.bundle,
                        "reload of the written draft"
                    );
                }
            }
            34 if action == "add" => {
                let prior = self.undo.last().expect("one add-and-wire undo").clone();
                self.take_back();
                assert_eq!(self.stage.bundle, prior, "one Undo removes both the new spore and its wire");
            }
            _ => {}
        }
        true
    }
    fn script_unfold(&mut self, track: &str, group: &str, edit: bool) {
        let member = format!("{group}/second");
        match self.frames {
            6 => self.rig_spores.navigate(&format!("rig/track:{track}")),
            12 => self.script_group_action(group, Action::Unfold),
            20 if edit => {
                let at = self.rig_spores.pin_point(&format!("{member}.out"), true).expect("painted inside outlet");
                self.cursor = at;
                assert!(self.rig_spores.press(at, false, false, true));
            }
            24 if edit => {
                self.cursor = self.rig_spores.border_point("/route/0").expect("painted authored border row");
                self.rig_spores.pointer(self.cursor);
            }
            28 if edit => {
                assert!(self.rig_spores.take_release(true));
                self.finish_spore_drag();
                assert!(self.stage.bundle.rig.routes.iter().any(|edge| edge.from == "voices:second.out" && edge.to == "mix:mix.in1"));
            }
            34 if edit => {
                self.cursor = self.rig_spores.card_point(&member).expect("painted inside card");
                assert!(self.rig_spores.press(self.cursor, false, false, true));
                self.cursor.1 += 22.0;
                self.rig_spores.pointer(self.cursor);
            }
            38 if edit => {
                assert!(self.rig_spores.take_release(true));
                self.finish_spore_drag();
                assert_eq!(self.undo.len(), 2, "one undo entry per gesture");
            }
            44 => self.script_group_action(&member, Action::Fold),
            48 => {
                assert!(self.rig_spores.card_point(group).is_some());
                assert!(self.rig_spores.border_point("/route/2").is_some());
                self.script_group_action(group, Action::Unfold);
            }
            54 => {
                assert!(self.rig_spores.card_point(&member).is_some());
                assert!(self.rig_spores.border_point("/route/2").is_some());
                let saved = self.stage.bundle.rig.spore_groups.iter().find(|entry| entry.id == group).unwrap();
                assert!(saved.placed["second"].y > 0.0);
                if let crate::rigs::Copy::File(path) = &self.draft {
                    assert_eq!(crate::wires::load_draft(path, &self.stage.base), self.stage.bundle);
                }
            }
            _ => {}
        }
    }

    fn script_group_action(&mut self, spore: &str, action: Action) {
        self.cursor = self.rig_spores.card_point(spore).expect("painted group or member card");
        assert!(self.rig_spores.context(self.cursor, &self.stage.bundle, true));
        self.open_spore_menu();
        let menu = self.menu.as_ref().expect("the native Spore menu");
        let row = menu.add.iter().position(|choice| matches!(choice,
            crate::adding::Choice::SporeAction { action: choice, .. } if *choice == action
        )).expect("the native menu offers the action");
        self.pick(row);
    }

    fn script_results(&mut self, track: &str, action: &str) {
        use deck_spores::results::edit::{Command, PICKER};
        use deck_spores::results::pick::Policy;
        let level = format!("rig/track:{track}");
        if self.frames == 6 { self.rig_spores.navigate(&level); }
        if action == "reload" && self.frames == 45 {
            let state: serde_json::Value = serde_json::from_str(&self.stage.bundle.rig.spore_results[&level]).unwrap();
            assert_eq!(state["picked"], serde_json::json!({ "run": 2, "take": 2 }));
            assert_eq!(state["policy"], "manual");
            assert_eq!(state["layout"]["groups"][0]["spores"], serde_json::json!(["result.1", "result.2.1"]));
            println!("result-reload {state}");
            return;
        }
        if action != "edit" { return; }
        if self.frames == 15 {
            let at = self.rig_spores.result_point("result.1").expect("painted version card");
            let prior = self.stage.bundle.clone();
            let undo = self.undo.len();
            let crate::rigs::Copy::File(path) = &self.draft else { panic!("Pass --draft") };
            let draft = path.clone();
            let bytes = std::fs::read(&draft).unwrap();
            assert!(self.rig_spores.press(at, false, false, true));
            self.cursor = (at.0 + 48.0, at.1 + 12.0);
            assert!(self.rig_spores.pointer(self.cursor));
            assert!(self.rig_spores.escape());
            assert!(self.rig_spores.take_release(true));
            self.finish_spore_drag();
            assert_eq!(self.stage.bundle, prior);
            assert_eq!(self.undo.len(), undo);
            assert_eq!(std::fs::read(draft).unwrap(), bytes);
            println!("result-cancel unchanged");
        }
        if self.frames == 25 {
            let at = self.rig_spores.result_point("result.2.1").expect("painted second result");
            let prior = self.stage.bundle.clone();
            self.cursor = at;
            assert!(self.rig_spores.press(at, true, false, true));
            assert!(self.rig_spores.take_release(true));
            self.finish_spore_drag();
            assert_eq!(self.stage.bundle, prior, "adding to a selection leaves the draft unchanged");
        }
        let menu = match self.frames {
            29 => Some(("result.1", "Group", Command::Group { ids: vec!["result.1".into(), "result.2.1".into()] })),
            35 => Some((PICKER, "Condition", Command::Policy { policy: Policy::Condition })),
            41 => Some((PICKER, "By hand", Command::Policy { policy: Policy::Manual })),
            47 => Some(("result.2.2", "Pick", Command::Pick { id: "result.2.2".into() })),
            _ => None,
        };
        let command = if let Some((id, label, command)) = menu {
            let at = self.rig_spores.result_point(id).expect("painted Spores result");
            let prior = self.stage.bundle.clone();
            self.cursor = at;
            self.press_view(winit::event::MouseButton::Right);
            let opened = self.menu.as_ref().expect("right click opened the result menu");
            let chosen = opened.add.iter().position(|choice| matches!(choice, crate::adding::Choice::Result { command: offered, .. } if offered == &command))
                .unwrap_or_else(|| panic!("The recommended menu row {label} is missing"));
            self.pick(chosen);
            Some((prior, command))
        } else if self.frames == 20 {
            let id = "result.1";
            let prior = self.stage.bundle.clone();
            let from = self.rig_spores.result_point(id).expect("painted version card");
            let to = (from.0 + 48.0, from.1 + 12.0);
            let scale = self.rig_spores.result_pixels_per_rem();
            self.cursor = from;
            assert!(self.rig_spores.press(from, false, false, true));
            self.cursor = to;
            assert!(self.rig_spores.pointer(to));
            assert_eq!(prior, self.stage.bundle, "the preview has no draft mutation");
            assert!(self.rig_spores.take_release(true));
            self.finish_spore_drag();
            Some((prior, Command::Move { ids: vec![id.into()], dx: ((to.0 - from.0) / scale).into(), dy: ((to.1 - from.1) / scale).into() }))
        } else { None };
        if let Some((prior, command)) = command {
            let expected = deck_spores::results::rig::edit(&prior, track, command.clone()).unwrap();
            assert_ne!(expected, prior, "one meaningful persisted edit");
            assert_eq!(self.stage.bundle, expected, "the native pointer/menu writes the exact Rust command");
            assert_eq!(self.undo.last(), Some(&prior));
            let crate::rigs::Copy::File(path) = &self.draft else { panic!("Pass --draft for the native proof") };
            assert_eq!(crate::wires::load_draft(path, &self.stage.base), expected, "TOML file reload");
            println!("result-edit {}", serde_json::to_string(&command).unwrap());
        }
    }

    /// `face:CONTEXT/SPORE.ITEM,DY`: the track's weave framed on the voice's wire into the folded group, the face
    /// control pressed and dragged DY pixels up (0: a press that only selects), released, then the wire hovered
    fn script_face(&mut self, path: &str, dy: f32) {
        let Some((context, address)) = path.split_once('/') else { return };
        let Some((spore, item)) = address.rsplit_once('.') else { return };
        match self.frames {
            6 => self.rig_spores.navigate(&format!("rig/track:{context}")),
            12 => self.rig_spores.frame_pins(&format!("{spore}.out"), "folded.audio"),
            // a click on the card's head, left of its face control's row: the spore selected
            16 => {
                let (x, y) = self.rig_spores.control_point(spore, item).expect("painted face control");
                let at = (x - 150.0, y - 36.0);
                self.cursor = at;
                assert!(self.rig_spores.press(at, false, false, true));
            }
            17 => {
                assert!(self.rig_spores.take_release(true));
                self.finish_spore_drag();
            }
            20 => {
                let at = self.rig_spores.control_point(spore, item).expect("painted face control");
                self.cursor = at;
                assert!(self.rig_spores.press(at, false, false, true));
            }
            22 | 24 | 26 if dy != 0.0 => {
                let at = (self.cursor.0, self.cursor.1 - dy / 3.0);
                self.cursor = at;
                self.rig_spores.pointer(at);
            }
            28 => {
                let prior = self.stage.bundle.clone();
                assert!(self.rig_spores.take_release(true));
                self.finish_spore_drag();
                if dy != 0.0 {
                    assert_ne!(prior, self.stage.bundle, "the face gesture did not change the rig");
                    if let crate::rigs::Copy::File(path) = &self.draft {
                        assert_eq!(crate::wires::load_draft(path, &self.stage.base), self.stage.bundle, "reload of the written draft");
                        eprintln!("face gesture saved {}:\n{}", path.display(), std::fs::read_to_string(path).unwrap_or_default());
                    }
                }
            }
            32 => {
                if let Some(at) = self.rig_spores.wire_point(&format!("{spore}.out"), "folded.audio") {
                    self.cursor = at;
                    self.rig_spores.pointer(at);
                }
            }
            _ => {}
        }
    }

    fn script_pore(&mut self, spore: &str, item: &str) {
        if self.frames == 20 && spore != "reload" {
            let point = self
                .rig_spores
                .control_point(spore, item)
                .or_else(|| self.rig_spores.pin_point(&format!("{spore}.{item}"), false))
                .expect("painted face control or audio pin");
            assert!(self.rig_spores.press(point, false, true, true));
            assert!(self.rig_spores.take_release(true));
            self.rig_spores.release(point, &self.stage.bundle, true);
            assert!(
                self.rig_spores.body_target.is_some(),
                "Alt-click arms body placement"
            );
        }
        if self.frames == 40 && spore != "reload" {
            let view = self
                .pore_view
                .expect("stage is visible next to the Inspector");
            let body = self
                .stage
                .bundle
                .rig
                .body
                .as_ref()
                .expect("fixture has a model");
            let mut target = None;
            for row in 1..20 {
                for col in 1..20 {
                    let x = view.w * col as f32 / 20.;
                    let y = view.h * row as f32 / 20.;
                    if !matches!(self.hit(view.x + x, view.y + y), Hit::Stage | Hit::Port(_)) {
                        continue;
                    }
                    let ray = self.stage.space.camera.ray(x, y, view.w, view.h);
                    if self
                        .stage
                        .space
                        .pick_body_surface(&body.model, &ray, self.started.elapsed().as_secs_f32())
                        .is_some()
                    {
                        target = Some((view.x + x, view.y + y));
                        break;
                    }
                }
                if target.is_some() {
                    break;
                }
            }
            self.cursor = target.expect("visible body surface");
            let prior = self.stage.bundle.clone();
            assert!(self.body_pore_press());
            assert_eq!(self.undo.last(), Some(&prior));
        }
        if self.frames == 55 {
            assert_eq!(self.pore_hits.len(), 1, "placed pore painted on the model");
            let pore = &self.stage.bundle.rig.body.as_ref().unwrap().pores[0];
            assert_eq!(pore.item, item);
        }
    }
}
