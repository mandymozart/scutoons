//! A check run's driver for Build's view navigation (`--gesture view:STEP,`): the gizmo's balls clicked where they were
//! painted and the stage pressed and dragged through the window's own pointer, press and release; the numpad through the
//! key handler's own `numpad`. Each step starts once the flight before it has landed.
//! - `view:all` – gizmo Top, the same ball again (Bottom), numpad 1 / 3 / 7 and Ctrl+1 / 3 / 7, 9, an orbit back to
//!   perspective, numpad 5 held through an orbit, a press mid-flight, Alt + numpad;
//! - `view:mid` – the gizmo's Top ball, the run ending mid-flight (its screenshot);
//! - `view:ortho` – numpad 7, the run ending in the orthographic top view.
use crate::{App, Hit};
use deck_space::space::camera::{AxisView, FLIGHT_S};
use std::time::Instant;
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};

/// the step a check run is at, and when its flight began
#[derive(Default)]
pub struct Probe {
    phase: usize,
    flight: Option<(Instant, u64, String)>,
    /// the frame the next step may start at
    next: u64,
    /// mid-flight frames seen orthographic in the current flight
    mid: u32,
    /// the last frame's time, and the longest frame since the flight began (the frame it began in included)
    tick: Option<Instant>,
    longest: f32,
    /// the frames' time since the flight began as the camera counts it: each frame at most 250 ms (the editor's cap)
    clocked: f32,
}

impl App {
    pub(crate) fn script_view_gesture(&mut self) -> bool {
        let Some((step, _)) = self.args.gesture.clone() else { return false };
        let Some(step) = step.strip_prefix("view:").map(str::to_owned) else { return false };
        let now = Instant::now();
        let frame_ms = self.view_probe.tick.map_or(0.0, |t| (now - t).as_secs_f32() * 1000.0).min(250.0);
        self.view_probe.tick = Some(now);
        self.view_probe.longest = self.view_probe.longest.max(frame_ms);
        self.view_probe.clocked += frame_ms;
        if self.frames < 40 {
            return true;
        }
        if !self.view_follow() {
            return true;
        }
        match step.as_str() {
            "all" => self.view_all(),
            "mid" | "ortho" => {
                if self.view_probe.phase == 0 {
                    self.view_probe.phase = 1;
                    if step == "mid" {
                        self.view_ball(1, AxisView::Top);
                    } else {
                        self.view_key(KeyCode::Numpad7, ModifiersState::empty(), Some(AxisView::Top));
                    }
                } else if self.view_probe.phase == 1 {
                    self.view_say("arrived");
                    self.view_probe.phase = 2;
                }
            }
            other => tracing::error!("--gesture view:{other}: no such step"),
        }
        true
    }

    fn view_say(&self, what: &str) {
        let c = &self.stage.space.camera;
        let (fov, d, ortho) = c.lens();
        eprintln!(
            "view-check frame {} {what}: view {:?}, flying {}, ortho flag {} (hand {}, auto {}), lens fov {:.2}° distance {:.2} ortho {:?}, eye {:?}",
            self.frames,
            c.axis_view,
            c.flying(),
            c.orthographic(),
            c.ortho_hand,
            c.ortho_auto,
            fov.to_degrees(),
            d,
            ortho,
            (c.eye() - c.aim()).normalize()
        );
    }

    /// a running flight's frames: the orthographic flag held mid-flight; on landing its time and lens. False while one
    /// runs or the pause after it lasts.
    fn view_follow(&mut self) -> bool {
        let c = &self.stage.space.camera;
        if let Some((at, frame, what)) = self.view_probe.flight.clone() {
            if c.flying() {
                if c.orthographic() {
                    self.view_probe.mid += 1;
                }
                if self.frames == frame + 1 {
                    self.view_say(&format!("{what} mid-flight"));
                }
                return false;
            }
            let ms = at.elapsed().as_secs_f32() * 1000.0;
            self.view_say(&format!("{what} landed after {ms:.0} ms ({} frames, {} mid-flight frames orthographic)", self.frames - frame, self.view_probe.mid));
            // the camera's clock is the frames' (a frame's step counts the time since the frame before): the snap and the
            // landing each fall somewhere in a frame
            let (clocked, slack) = (self.view_probe.clocked, self.view_probe.longest + 5.0);
            eprintln!("view-check frame {} {what}: {clocked:.0} ms on the frames' clock ({ms:.0} ms wall) against {:.0} ms, the longest frame {:.0} ms", self.frames, FLIGHT_S * 1000.0, self.view_probe.longest);
            // a stalled frame (a shader compiled, a capture) holds the stage's clock back: then only the frames' count says it
            if self.view_probe.longest < 100.0 {
                assert!((clocked - FLIGHT_S * 1000.0).abs() <= slack, "{what}: the flight lasts about 350 ms, not {clocked:.0}");
            }
            self.view_probe.flight = None;
            self.view_probe.next = self.frames + 3;
        }
        self.frames >= self.view_probe.next
    }

    fn view_started(&mut self, what: &str, want: Option<AxisView>) {
        let c = &self.stage.space.camera;
        self.view_say(&format!("{what} pressed"));
        if let Some(v) = want {
            assert_eq!(c.axis_view, Some(v), "{what}: the view");
            assert!(c.flying() && c.orthographic(), "{what}: a flight, the orthographic flag set at once");
        }
        self.view_probe.flight = c.flying().then(|| (Instant::now(), self.frames, what.to_string()));
        self.view_probe.mid = 0;
        self.view_probe.longest = self.view_probe.tick.map_or(0.0, |t| t.elapsed().as_secs_f32() * 1000.0).min(250.0);
        self.view_probe.clocked = 0.0;
    }

    /// click the gizmo's ball of `axis` (0 1 2 = +x +y +z, 3 4 5 the minus sides) where it was painted
    fn view_ball(&mut self, axis: usize, want: AxisView) {
        let r = self.panel.hits.iter().find(|(_, h)| *h == Hit::Axis(Some(axis))).map(|(r, _)| *r).expect("view-check: the ball is painted");
        let (x, y) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
        eprintln!("view-check frame {} click the gizmo's ball {axis} at {x:.0},{y:.0}", self.frames);
        self.pointer(x, y);
        self.press();
        self.pointer(x + 1.0, y);
        self.release();
        self.view_started("gizmo ball", Some(want));
    }

    fn view_key(&mut self, code: KeyCode, mods: ModifiersState, want: Option<AxisView>) {
        let was = self.mods;
        self.mods = mods;
        let taken = self.numpad(PhysicalKey::Code(code));
        self.mods = was;
        assert!(taken, "{code:?} is the numpad's");
        let what = format!("{code:?}{}", if mods.is_empty() { String::new() } else { format!(" {mods:?}") });
        self.view_started(&what, want);
    }

    /// a place on the stage no panel covers
    fn view_stage_point(&self) -> (f32, f32) {
        let (w, h) = self.window_size();
        (1..12).flat_map(|i| (1..8).map(move |j| (w * i as f32 / 12.0, h * j as f32 / 8.0))).find(|&(x, y)| self.hit(x, y) == Hit::Stage).expect("view-check: some stage is free")
    }

    fn view_orbit(&mut self) {
        let (x, y) = self.view_stage_point();
        eprintln!("view-check frame {} orbit drag at {x:.0},{y:.0}", self.frames);
        self.pointer(x, y);
        self.press();
        for k in 1..=4 {
            self.pointer(x + 30.0 * k as f32, y - 20.0 * k as f32);
        }
        self.release();
        self.view_say("orbited");
    }

    fn view_eye(&self, want: AxisView) {
        let c = &self.stage.space.camera;
        let (axis, plus) = match want {
            AxisView::Right => (0, true),
            AxisView::Left => (0, false),
            AxisView::Top => (1, true),
            AxisView::Bottom => (1, false),
            AxisView::Front => (2, true),
            AxisView::Back => (2, false),
        };
        let eye = (c.eye() - c.aim()).normalize();
        let along = eye.to_array()[axis] * if plus { 1.0 } else { -1.0 };
        assert!(along > 0.99, "the eye on the {} side: {eye:?}", want.name());
        assert!(c.lens().2.is_some(), "{}: it ends orthographic", want.name());
        assert!(self.view_probe.mid > 0 || self.view_probe.phase == 0, "the flag set mid-flight");
    }

    fn view_all(&mut self) {
        let none = ModifiersState::empty();
        let ctrl = ModifiersState::CONTROL;
        let phase = self.view_probe.phase;
        self.view_probe.phase += 1;
        match phase {
            0 => self.view_ball(1, AxisView::Top),
            1 => {
                self.view_eye(AxisView::Top);
                self.view_ball(1, AxisView::Bottom);
            }
            2 => {
                self.view_eye(AxisView::Bottom);
                self.view_key(KeyCode::Numpad1, none, Some(AxisView::Front));
            }
            3 => {
                self.view_eye(AxisView::Front);
                self.view_key(KeyCode::Numpad3, none, Some(AxisView::Right));
            }
            4 => {
                self.view_eye(AxisView::Right);
                self.view_key(KeyCode::Numpad7, none, Some(AxisView::Top));
            }
            5 => {
                self.view_eye(AxisView::Top);
                self.view_key(KeyCode::Numpad1, ctrl, Some(AxisView::Back));
            }
            6 => {
                self.view_eye(AxisView::Back);
                self.view_key(KeyCode::Numpad3, ctrl, Some(AxisView::Left));
            }
            7 => {
                self.view_eye(AxisView::Left);
                self.view_key(KeyCode::Numpad7, ctrl, Some(AxisView::Bottom));
            }
            8 => {
                self.view_eye(AxisView::Bottom);
                self.view_key(KeyCode::Numpad9, none, Some(AxisView::Top));
            }
            9 => {
                self.view_eye(AxisView::Top);
                self.view_orbit();
                let c = &self.stage.space.camera;
                assert!(!c.orthographic() && c.axis_view.is_none(), "an orbit leaves the axis view and its orthographic view");
                self.view_probe.next = self.frames + 30;
            }
            10 => {
                assert!(self.stage.space.camera.lens().2.is_none(), "perspective again");
                self.view_say("perspective after the orbit");
                self.view_key(KeyCode::Numpad5, none, None);
                assert!(self.stage.space.camera.ortho_hand, "numpad 5: orthographic by hand");
                self.view_probe.next = self.frames + 30;
            }
            11 => {
                assert!(self.stage.space.camera.lens().2.is_some(), "numpad 5: orthographic");
                self.view_orbit();
                self.view_probe.next = self.frames + 5;
            }
            12 => {
                let c = &self.stage.space.camera;
                assert!(c.orthographic() && c.lens().2.is_some(), "numpad 5 holds orthographic through an orbit");
                self.view_say("orthographic held through the orbit");
                self.view_key(KeyCode::Numpad5, none, None);
                self.view_key(KeyCode::Numpad1, none, Some(AxisView::Front));
                // the next frame presses the stage mid-flight
                self.view_probe.flight = None;
            }
            13 => {
                assert!(self.stage.space.camera.flying(), "still flying a frame later");
                let (x, y) = self.view_stage_point();
                let before = self.stage.space.camera;
                eprintln!("view-check frame {} press on the stage mid-flight at {x:.0},{y:.0}", self.frames);
                self.pointer(x, y);
                self.press();
                let c = &self.stage.space.camera;
                assert!(!c.flying() && c.yaw == before.yaw && c.pitch == before.pitch, "a press stops the flight where it is");
                assert!(c.axis_view.is_none() && !c.orthographic(), "short of the front: no axis view, perspective");
                self.release();
                self.view_say("stopped mid-flight");
                self.view_probe.next = self.frames + 10;
            }
            14 => {
                let c = self.stage.space.camera;
                assert!(c.yaw.abs() > 1e-3 || c.pitch.abs() > 1e-3, "it stayed where the press stopped it, short of the front");
                self.view_key(KeyCode::Numpad7, ModifiersState::ALT, None);
                let now = &self.stage.space.camera;
                assert!(!now.flying() && now.yaw == c.yaw && now.pitch == c.pitch, "Alt + numpad does nothing");
                eprintln!("view-check frame {} done", self.frames);
            }
            _ => {}
        }
    }
}
