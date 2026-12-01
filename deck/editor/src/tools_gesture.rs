//! A check run's driver for Build's Tools panel (`--gesture tools:STEP,FIXTURE`): the grip, the chevron, the wrench, the
//! Edit / Play switch and the tool buttons pressed where they were painted, through the window's own pointer, press and
//! release; a tool's key through the key handler's own shortcut. Such a run keeps the panels in its cache (a private
//! `DECK_CACHE`) as a normal run does, so a later run reopens what this one left.
use crate::panels::{Remembered, DOP, TOOLS};
use crate::tools::{Press, Tool};
use crate::{App, Hit};
use deck_kit::base::draw::Rect;
use deck_kit::editor::floats::Place;
use winit::keyboard::Key;

/// whether a check run drives the Tools (and so keeps its panels in the cache)
pub fn wanted(gesture: Option<&(String, String)>) -> bool {
    gesture.is_some_and(|(s, _)| s.starts_with("tools:"))
}

impl App {
    pub(crate) fn script_tools_gesture(&mut self) -> bool {
        let Some((step, fixture)) = self.args.gesture.clone() else { return false };
        let Some(step) = step.strip_prefix("tools:").map(str::to_owned) else { return false };
        let fixture = (!fixture.is_empty()).then(|| crate::panels::load(std::path::Path::new(&fixture)));
        match step.as_str() {
            "fresh" => self.tools_fresh(),
            "cycle" => self.tools_cycle(fixture.as_ref(), false),
            "play" => self.tools_cycle(fixture.as_ref(), true),
            "handle" => self.tools_handle(false),
            "folded" => self.tools_handle(true),
            "place" => self.tools_clear(None),
            "saved" => self.tools_clear(fixture.as_ref()),
            other => tracing::error!("--gesture tools:{other}: no such step"),
        }
        true
    }

    fn tools_place(&self) -> Place {
        self.build.floats.places()[TOOLS]
    }

    fn tools_view(&self) -> deck_kit::editor::floats::View {
        self.build.floats.view(TOOLS).unwrap_or_else(|| panic!("tools-check: Tools not shown at frame {}", self.frames))
    }

    fn tools_say(&self, what: &str) {
        let v = self.build.floats.view(TOOLS);
        eprintln!(
            "tools-check frame {} {what}: place {:?}, whole {:?}, window centre {:.1}, playing {}, tool {:?}",
            self.frames,
            self.tools_place(),
            v.map(|v| v.whole),
            self.window_size().0 * 0.5,
            self.playing(),
            self.tools.tool
        );
    }

    fn tools_tap(&mut self, what: &str, r: Rect) {
        let (x, y) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
        eprintln!("tools-check frame {} press {what} at {x:.0},{y:.0}", self.frames);
        self.pointer(x, y);
        self.press();
        self.release();
    }

    fn tools_switch(&mut self, play: bool) {
        let r = self.panel.hits.iter().find(|(_, h)| *h == Hit::Switch).map(|(r, _)| *r);
        self.tools_tap("Edit · Play", r.expect("tools-check: the Edit · Play switch is painted"));
        assert_eq!(self.playing(), play, "the switch plays / stops");
    }

    fn tools_button(&mut self, tool: Tool) {
        let r = self.tools.place_of(Press::Tool(tool)).unwrap_or_else(|| panic!("tools-check: {tool:?} is not painted"));
        self.tools_tap(&format!("tool button {tool:?}"), r);
        assert_eq!(self.tools.tool, tool, "the button picks its tool");
    }

    fn tools_key(&mut self, key: &str, tool: Tool) {
        eprintln!("tools-check frame {} key {key}", self.frames);
        let picked = self.tool_shortcut(&Key::Character(key.into())).expect("tools-check: a tool's key");
        self.tools.tool = picked;
        assert_eq!(self.tools.tool, tool, "the key picks its tool");
    }

    fn tools_expect(&self, fixture: Option<&Remembered>, key: &str) {
        let Some(want) = fixture.and_then(|f| f.get(key)).and_then(|p| p.get(TOOLS)) else { return };
        assert_eq!(self.tools_place(), *want, "{key}'s Tools as the fixture keeps them");
        let v = self.tools_view();
        assert_eq!(v.collapsed, want.collapsed, "{key}'s fold as the fixture keeps it");
        self.tools_say(&format!("{key} matches the fixture"));
    }

    /// The view gizmo and the Camera tools laid out as one column in the free space, clear of every other panel; with a
    /// fixture, the Camera tools stay where it keeps them (its #1036 default `TopLeft 340,0` counts as never moved),
    /// otherwise they hang a gap under the gizmo, right edges in line. At frame 45 a plain click on their head saves
    /// nothing.
    fn tools_clear(&mut self, fixture: Option<&Remembered>) {
        let gap = self.tokens.tokens.size.gap;
        match self.frames {
            40 => {}
            45 => {
                let before = self.build.floats.places()[DOP];
                let h = self.build.floats.view(DOP).expect("tools-check: Camera tools shown").handle;
                self.tools_tap("Camera tools' head", Rect { w: 8.0, ..h });
                assert_eq!(self.build.floats.places()[DOP], before, "a plain click on the head saves nothing");
                eprintln!("tools-check frame {} click on the Camera tools' head kept {before:?}", self.frames);
                return;
            }
            _ => return,
        }
        let dop = self.build.floats.view(DOP).unwrap_or_else(|| panic!("tools-check: Camera tools not shown at frame {}: workspace {:?}, shown {:?}, dop place {:?}", self.frames, self.workspace, self.build.floats.paint_order(), self.build.floats.places().get(DOP))).whole;
        let gizmo = self.build.gizmo_at.expect("tools-check: the view gizmo has a place");
        let (w, h) = self.window_size();
        let others: Vec<(&str, Rect)> = self.build.floats.paint_order().into_iter().filter(|id| *id != DOP).filter_map(|id| Some((id, self.build.floats.view(id)?.whole))).collect();
        eprintln!("tools-check frame {} clear at {w:.0}x{h:.0}: gizmo {gizmo:?}, dop {dop:?}, gap {gap}, dop place {:?}, others {others:?}", self.frames, self.build.floats.places()[DOP]);
        let apart = |a: Rect, b: Rect| a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
        assert!(apart(dop, gizmo), "the Camera tools clear of the gizmo");
        for (id, r) in &others {
            assert!(apart(gizmo, *r), "the gizmo clear of {id}");
        }
        let saved = fixture.and_then(|f| f.get("build")).and_then(|p| p.get(DOP)).filter(|p| p.dx >= 0.0 && **p != Place::at(deck_kit::editor::floats::Corner::TopLeft, 340.0, 0.0));
        match saved {
            Some(want) => assert_eq!(self.build.floats.places()[DOP], *want, "a saved Camera tools place stays"),
            None => {
                for (id, r) in &others {
                    assert!(apart(dop, *r), "the Camera tools clear of {id}");
                }
                assert!((dop.x + dop.w - (gizmo.x + gizmo.w)).abs() < 0.5, "one column: right edges in line");
                assert!((dop.y - (gizmo.y + gizmo.h + gap)).abs() < 0.5, "a gap under the gizmo");
            }
        }
    }

    /// a fresh cache: Tools at the top centre; a button and a key pick tools
    fn tools_fresh(&mut self) {
        match self.frames {
            40 => {
                let v = self.tools_view().whole;
                // the room's top: where the Inspector, held at the top right, begins
                let top = self.build.floats.view("inspector").map_or(f32::NAN, |i| i.whole.y);
                self.tools_say("fresh");
                assert!(((v.x + v.w * 0.5) - self.window_size().0 * 0.5).abs() < 1.0 && (v.y - top).abs() < 0.5, "the stage's top centre");
            }
            45 => self.tools_button(Tool::Rotate),
            50 => {
                self.tools_key("q", Tool::Pick);
                self.tools_say("dispatched");
            }
            _ => {}
        }
    }

    /// the cache's Edit and Play Tools as the fixture keeps them: Edit → Play → Edit (`play`: it ends in Play)
    fn tools_cycle(&mut self, fixture: Option<&Remembered>, play: bool) {
        match self.frames {
            40 => self.tools_expect(fixture, "build"),
            45 => self.tools_switch(true),
            50 => self.tools_expect(fixture, "build.play.asset"),
            55 if !play => self.tools_switch(false),
            60 if !play => self.tools_expect(fixture, "build"),
            _ => {}
        }
    }

    /// the wrench opened, moved by the grip, folded, refused hiding, opened, a tool by button and by key (`folded`: it
    /// ends folded after the refused hide)
    fn tools_handle(&mut self, folded: bool) {
        match self.frames {
            40 => {
                self.tools_say("reopened");
                let v = self.tools_view();
                assert!(v.collapsed, "the wrench as it was left");
                self.tools_tap("wrench", v.whole);
                assert!(!self.build.floats.collapsed(TOOLS), "a click on the wrench opens it");
            }
            45 => {
                let before = self.tools_place();
                let h = self.tools_view().handle;
                let (x, y) = (h.x + h.w * 0.5, h.y + h.h * 0.5);
                eprintln!("tools-check frame {} grip at {x:.0},{y:.0}", self.frames);
                self.pointer(x, y);
                self.press();
                assert!(self.build.floats.dragging(), "the grip takes it in the hand");
                // towards the middle, clear of the edges where a let-go panel takes the stage
                let (sx, sy) = (if x > self.window_size().0 * 0.5 { -1.0 } else { 1.0 }, if y > self.window_size().1 * 0.5 { -1.0 } else { 1.0 });
                for k in 1..=4 {
                    self.pointer(x + sx * 60.0 * k as f32, y + sy * 45.0 * k as f32);
                }
                self.release();
                assert_ne!(self.tools_place(), before, "moved by the grip");
                self.tools_say("moved");
            }
            50 => {
                let f = self.tools_view().fold;
                self.tools_tap("fold", f);
                assert!(self.build.floats.collapsed(TOOLS), "folded again");
            }
            52 => {
                self.view_to(TOOLS, deck_ui::stage::ViewState::Hidden);
                assert!(!self.build.floats.closed(TOOLS) && self.build.floats.view(TOOLS).is_some_and(|v| v.collapsed), "an essential panel only folds");
                self.tools_say("hide refused");
            }
            56 if !folded => {
                let v = self.tools_view();
                self.tools_tap("wrench", v.whole);
                assert!(!self.build.floats.collapsed(TOOLS));
            }
            60 if !folded => self.tools_button(Tool::Scale),
            62 if !folded => {
                self.tools_key("w", Tool::Move);
                self.tools_say("dispatched");
            }
            _ => {}
        }
    }
}
