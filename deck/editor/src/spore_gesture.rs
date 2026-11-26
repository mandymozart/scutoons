//! The existing --gesture check driver, using the actual painted pins and the
//! same press, move, release and document transactions as window input.
use crate::{App, Hit};

impl App {
    pub(crate) fn script_spore_gesture(&mut self) -> bool {
        let Some((source, destination)) = self.args.gesture.as_ref() else {
            return false;
        };
        if let Some(spore) = source.strip_prefix("pore:") {
            let (spore, item) = (spore.to_owned(), destination.to_owned());
            self.script_pore(&spore, &item);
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
            .unwrap_or(("connect", destination));
        match self.frames {
            6 => self.rig_spores.navigate(&format!("rig/track:{context}")),
            12 => self.rig_spores.frame_pins(from, to),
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
                let mut at = self
                    .rig_spores
                    .pin_point(to, false)
                    .expect("scripted Spores target is visible");
                if action == "cut" {
                    at.1 += 30.;
                    at.0 -= 35.;
                }
                self.cursor = at;
                self.rig_spores.pointer(at);
            }
            28 if action != "view" => {
                let prior = self.stage.bundle.clone();
                assert!(self.rig_spores.take_release(true));
                self.finish_spore_drag();
                assert_ne!(
                    prior, self.stage.bundle,
                    "gesture did not change the host document"
                );
                assert_eq!(self.undo.last(), Some(&prior), "one host undo checkpoint");
                if let crate::rigs::Copy::File(path) = &self.draft {
                    assert_eq!(
                        crate::wires::load_draft(path, &self.stage.base),
                        self.stage.bundle,
                        "reload of the written draft"
                    );
                }
            }
            _ => {}
        }
        true
    }
    fn script_pore(&mut self, spore: &str, item: &str) {
        if self.frames == 20 && spore != "reload" {
            let point = self
                .rig_spores
                .control_point(spore, item)
                .expect("painted face control");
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
