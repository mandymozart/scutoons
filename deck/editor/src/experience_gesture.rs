//! A check run's driver for an experience (`--gesture experience:STEP,ARG`, #1139): the Library's +, the prompt, scene
//! cards carried from the Library onto the tree, a row and the Inspector's pills, the bar's Publish and its dialog –
//! each pressed where it was painted, through the window's own pointer, press and release. A step waits for what it
//! needs (the served Library, a save's answer, the publish plan), so the run follows the server's pace.
//! - `make,NAME`: + Experience, NAME typed, Enter; the new experience saves itself
//! - `add,scene:a+scene:b`: on the experience open, each scene card dragged onto the tree, then ctrl+s
//! - `up,N`: scene row N (from 1) selected and moved up, then ctrl+s
//! - `publish`: Publish, the list confirmed and sent; the report is said
use crate::{App, Hit};
use deck_kit::editor::library::Hit as Lib;

/// whether a run's gesture is an experience's (it saves and publishes, main.rs)
pub fn saves(gesture: Option<&(String, String)>) -> bool {
    gesture.is_some_and(|(step, _)| step.starts_with("experience:"))
}

/// how far the run is: its step and the frame the step began
static RUN: std::sync::Mutex<(usize, u64)> = std::sync::Mutex::new((0, 0));

impl App {
    pub(crate) fn script_experience_gesture(&mut self) -> bool {
        let Some((step, arg)) = self.args.gesture.clone() else { return false };
        let Some(step) = step.strip_prefix("experience:").map(str::to_owned) else { return false };
        self.script_library();
        let (at, since) = *RUN.lock().expect("the run");
        if self.frames < 30 || self.frames < since + 3 {
            return true;
        }
        let next = match step.as_str() {
            "make" => self.ex_make(at, &arg),
            "add" => self.ex_add(at, &arg),
            "up" => self.ex_up(at, &arg),
            "publish" => self.ex_publish(at),
            other => {
                tracing::error!("--gesture experience:{other}: no such step");
                false
            }
        };
        if next {
            *RUN.lock().expect("the run") = (at + 1, self.frames);
        }
        true
    }

    fn ex_say(&self, what: &str) {
        let doc = self.experience.as_ref().map(|v| format!("{} {:?} {}", v.key(), v.doc.scenes, v.auto.pill()));
        eprintln!("experience-check frame {} {what}: {}", self.frames, doc.unwrap_or_else(|| "no experience open".into()));
    }

    fn ex_tap(&mut self, what: &str, at: Option<(f32, f32)>) -> bool {
        let Some((x, y)) = at else { return false };
        eprintln!("experience-check frame {} press {what} at {x:.0},{y:.0}", self.frames);
        self.pointer(x, y);
        self.press();
        self.release();
        true
    }

    /// a press on the Publish dialog, as the window's press reaches it (it answers before anything under it)
    fn ex_dialog(&mut self, what: &str, at: Option<(f32, f32)>) -> bool {
        let Some((x, y)) = at else { return false };
        eprintln!("experience-check frame {} press {what} at {x:.0},{y:.0}", self.frames);
        self.pointer(x, y);
        self.publish_press()
    }

    fn ex_hit(&self, hit: Hit) -> Option<(f32, f32)> {
        self.panel.hits.iter().find(|(_, h)| *h == hit).map(|(r, _)| (r.x + r.w * 0.5, r.y + r.h * 0.5))
    }

    fn ex_card(&self, address: &str) -> Option<(f32, f32)> {
        let i = self.library.entries.iter().position(|e| e.address == address)?;
        self.library.browser.hits.iter().find(|(_, h)| *h == Lib::Card(i)).map(|(r, _)| (r.x + r.w * 0.5, r.y + r.h * 0.5))
    }

    /// ctrl+s, then the answer: true once the save is in
    fn ex_saved(&mut self, at: usize, first: usize) -> bool {
        let Some(v) = self.experience.as_ref() else { return false };
        if at == first {
            self.save_now();
            return true;
        }
        // said once, the frame the answer is in; the run then stands still
        let done = v.auto.settled() && at == first + 1;
        if done {
            self.ex_say("saved");
        }
        done
    }

    fn ex_make(&mut self, at: usize, name: &str) -> bool {
        match at {
            0 => {
                let plus = self.library.browser.hits.iter().find(|(_, h)| *h == Lib::Action).map(|(r, _)| (r.x + r.w * 0.5, r.y + r.h * 0.5));
                self.ex_tap("the Library's + Experience", plus)
            }
            1 => {
                let Some(p) = self.scene_prompt.as_mut() else { return false };
                for c in name.chars() {
                    let t = c.to_string();
                    p.key(winit::keyboard::Key::Character(t.as_str()), Some(&t), false, false);
                }
                true
            }
            2 => {
                let Some(p) = self.scene_prompt.as_mut() else { return false };
                let outcome = p.key(winit::keyboard::Key::Named(winit::keyboard::NamedKey::Enter), None, false, false);
                self.scene_prompt_done(outcome);
                self.ex_say("created");
                self.experience.is_some()
            }
            3 => self.ex_saved(at, 99),
            _ => false,
        }
    }

    fn ex_add(&mut self, at: usize, arg: &str) -> bool {
        let scenes: Vec<&str> = arg.split('+').filter(|s| !s.is_empty()).collect();
        if self.experience.is_none() {
            return false;
        }
        let (k, phase) = (at / 3, at % 3);
        if let Some(address) = scenes.get(k) {
            return match phase {
                0 => {
                    let Some((x, y)) = self.ex_card(address) else { return false };
                    eprintln!("experience-check frame {} carry {address} from {x:.0},{y:.0}", self.frames);
                    self.pointer(x, y);
                    self.press();
                    true
                }
                1 => {
                    let Some((x, y)) = self.ex_hit(Hit::ExperienceRow(0)) else { return false };
                    self.pointer(x + 4.0, y + 4.0);
                    self.pointer(x, y + 8.0);
                    true
                }
                _ => {
                    self.release();
                    self.ex_say(&format!("{address} let go on the tree"));
                    true
                }
            };
        }
        self.ex_saved(at, scenes.len() * 3)
    }

    fn ex_up(&mut self, at: usize, arg: &str) -> bool {
        let n: usize = arg.parse().unwrap_or(2);
        match at {
            0 => {
                let row = self.ex_hit(Hit::ExperienceRow(n));
                self.ex_tap(&format!("scene row {n}"), row)
            }
            1 => {
                let up = self.ex_hit(Hit::Experience(crate::experience::Press::Up));
                let pressed = self.ex_tap("Move up", up);
                self.ex_say("moved up");
                pressed
            }
            _ => self.ex_saved(at, 2),
        }
    }

    fn ex_publish(&mut self, at: usize) -> bool {
        if at == 0 {
            if self.experience.as_ref().is_none_or(|v| !v.auto.settled()) {
                return false;
            }
            let publish = self.ex_hit(Hit::Publish);
            return self.ex_tap("Publish", publish);
        }
        let Some(crate::publish_panel::Probe { step, primary, lines, out }) = self.publish.as_ref().map(crate::publish_panel::Publish::probe) else { return false };
        match (at, step.as_str()) {
            (1, "list") => {
                eprintln!("experience-check frame {} publish lists {lines:?}", self.frames);
                self.ex_dialog("Publish's primary", primary)
            }
            (2, "confirm") => self.ex_dialog("Publish's confirm", primary),
            (3, "report") => {
                eprintln!("experience-check frame {} published: {out:?}", self.frames);
                true
            }
            (_, "report") if at < 3 => {
                eprintln!("experience-check frame {} publish ended early: {out:?} {lines:?}", self.frames);
                *RUN.lock().expect("the run") = (9, self.frames);
                false
            }
            _ => false,
        }
    }
}
