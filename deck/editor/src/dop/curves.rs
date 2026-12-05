use super::{pills_row, Field};
use crate::show::Workspace;
use deck_core::{curve::Curve, units::Unit};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::timeline::{Event, KeyRow, Timeline};
use deck_space::scene_camera::{EyeAxis, Length, Take};
use std::time::Instant;
use winit::event::{KeyEvent, MouseScrollDelta};
use winit::keyboard::{Key, NamedKey};

pub(crate) struct Editor {
    id: String,
    length: Length,
    saved: [Curve; 3],
    line: Timeline,
    area: Option<Rect>,
    previous_full: Option<String>,
    last_press: Option<(Instant, f32, f32)>,
}

impl Editor {
    fn new(id: String, take: &Take, tempo: Option<(f64, u32)>) -> Result<Self, String> {
        let length = take.length().ok_or("The take has no keys")?;
        let duration = seconds(length, tempo).ok_or("Start a tempo clock to edit this take")?;
        let [Some(x), Some(y), Some(z)] = EyeAxis::ALL.map(|axis| take.eye_curve(axis)) else {
            return Err("The take has no eye position".into());
        };
        let saved = [x, y, z];
        let mut line = Timeline::new(
            duration,
            ["Eye X", "Eye Y", "Eye Z"].map(String::from).into(),
            Vec::new(),
        );
        for (i, curve) in saved.iter().enumerate() {
            line.set_key_row(i, KeyRow::new(curve.clone()).with_value_unit(Unit::Metres));
        }
        line.set_clock_tempo(tempo);
        Ok(Self {
            id,
            length,
            saved,
            line,
            area: None,
            previous_full: None,
            last_press: None,
        })
    }

    fn changed(&self) -> Option<(usize, Curve)> {
        self.saved.iter().enumerate().find_map(|(i, before)| {
            let curve = self.line.key_row(i)?.curve();
            (curve != before).then(|| (i, curve.clone()))
        })
    }
}

fn seconds(length: Length, tempo: Option<(f64, u32)>) -> Option<f64> {
    match (length, tempo) {
        (Length::Seconds(value), _) => Some(f64::from(value)),
        (_, Some((bpm, per_bar))) => Some(length.seconds(per_bar, bpm)),
        _ => None,
    }
}

pub(crate) fn draw(
    d: &mut DrawList,
    t: &Tokens,
    area: Rect,
    editor: &mut Editor,
    tempo: Option<(f64, u32)>,
    editable: bool,
) -> Vec<(Rect, Field)> {
    let mut out = Vec::new();
    let mut y = area.y;
    pills_row(
        d,
        t,
        area,
        &mut y,
        &["Back"],
        usize::MAX,
        &[Field::CloseTakeEditor],
        &mut out,
    );
    if let Some((back, _)) = out.first() {
        d.sans(
            back.x + back.w + t.size.pad,
            back.y + t.size.pad * 0.5,
            t.size.font,
            &editor.id,
            t.color.text,
        );
    }
    editor.line.set_tempo_editable(editable);
    if !editor.line.dragging() {
        editor.line.set_clock_tempo(tempo);
        if let Some(duration) = seconds(editor.length, tempo) {
            editor.line.set_curve_duration(duration);
        }
    }
    let line = Rect {
        y,
        h: (area.y + area.h - y).max(0.0).min(editor.line.height(t)),
        ..area
    };
    editor.line.draw(d, t, line);
    editor.area = Some(line);
    out.push((line, Field::TakeTimeline));
    out
}

impl crate::App {
    pub(super) fn open_take_editor(&mut self, x: f32, y: f32) {
        let tempo = self.tempo();
        let Some(view) = self.scene.as_mut() else {
            return;
        };
        let Some(m) = view
            .dop
            .kept
            .and_then(|i| view.edit.doc.camera.as_ref()?.moves.get(i))
        else {
            return;
        };
        let Some(take) = &m.spec.take else { return };
        match Editor::new(m.id.clone(), take, tempo) {
            Ok(mut editor) => {
                editor.previous_full = self.build.full.replace("dop".into());
                self.session.set_full(deck_ui::workspaces::Workspace::Scene, Some("dop"));
                view.take_editor = Some(editor);
            }
            Err(why) => self.refuse(why, x, y),
        }
    }

    pub(super) fn close_take_editor(&mut self) {
        self.dop_curve_input(Event::Blur);
        if let Some(editor) = self.scene.as_mut().and_then(|view| view.take_editor.take()) {
            self.build.full = editor.previous_full;
            self.session.set_full(deck_ui::workspaces::Workspace::Scene, self.build.full.as_deref());
        }
    }

    fn dop_curve_editor(&mut self) -> Option<&mut Editor> {
        if self.workspace != Workspace::Stage || self.build.full.as_deref() != Some("dop") {
            return None;
        }
        let view = self.scene.as_mut()?;
        view.inside.is_none().then_some(())?;
        view.take_editor.as_mut().filter(|e| e.area.is_some())
    }

    pub(crate) fn dop_curve_input(&mut self, event: Event<'_>) -> bool {
        let editable = !self.stage.held() && !self.stage.live;
        let t = &self.tokens.tokens;
        let (x, y) = self.cursor;
        let Some(view) = self.scene.as_mut().filter(|v| v.inside.is_none()) else {
            return false;
        };
        let Some(editor) = view.take_editor.as_mut().filter(|e| e.area.is_some()) else {
            return false;
        };
        if self.workspace != Workspace::Stage || self.build.full.as_deref() != Some("dop") {
            return false;
        }
        editor.line.set_tempo_editable(editable);
        let check = !matches!(event, Event::Move(..) | Event::Wheel { .. } | Event::Leave);
        let taken = editor.line.input(t, editor.area.unwrap_or_default(), event);
        if let Some(bpm) = editor.line.take_tempo_change() {
            self.tempo_typed(&bpm.to_string());
            return taken;
        }
        if taken && check && !editor.line.dragging() {
            if let Some((i, curve)) = editor.changed() {
                let done = view
                    .edit
                    .set_take_eye_curve(&editor.id, EyeAxis::ALL[i], curve.clone());
                if done.is_ok() {
                    editor.saved[i] = curve;
                    if let Some(m) = view
                        .edit
                        .doc
                        .camera
                        .as_ref()
                        .and_then(|cam| cam.find_move(&editor.id))
                    {
                        view.dop.draft = m.spec.clone();
                    }
                } else {
                    editor.line.set_key_row(
                        i,
                        KeyRow::new(editor.saved[i].clone()).with_value_unit(Unit::Metres),
                    );
                }
                self.dop_done(done, "Edited the camera take".into(), x, y);
            }
        }
        taken
    }

    fn dop_curve_double_press(&mut self, x: f32, y: f32) -> bool {
        let tol = self.tokens.tokens.size.edge * 3.0;
        let Some(editor) = self.dop_curve_editor() else {
            return false;
        };
        let now = Instant::now();
        let double = editor
            .last_press
            .replace((now, x, y))
            .is_some_and(|(then, px, py)| {
                now.duration_since(then).as_millis() < 400
                    && (x - px).abs() <= tol
                    && (y - py).abs() <= tol
            });
        if double {
            editor.last_press = None;
        }
        double
    }

    pub(super) fn take_timeline_press(&mut self, x: f32, y: f32) {
        if self.dop_curve_double_press(x, y) && self.dop_curve_input(Event::AddKeyAt(x, y)) {
            return;
        }
        self.dop_curve_input(Event::PressAt {
            at: (x, y),
            now_ns: self.started.elapsed().as_nanos() as u64,
        });
    }

    pub(crate) fn dop_curve_press(&mut self, x: f32, y: f32) -> bool {
        if self.dop_curve_editor().is_none() {
            return false;
        }
        let hit = self.panel.hits.iter().find_map(|&(rect, hit)| match hit {
            crate::Hit::Dop(field @ (Field::TakeTimeline | Field::CloseTakeEditor))
                if rect.has(x, y) =>
            {
                Some(field)
            }
            _ => None,
        });
        if let Some(field) = hit {
            self.dop_field(field, x, y);
        } else if !crate::panels::Panels::full_box(self.window_size(), self.tokens.tokens.size.gap)
            .has(x, y)
        {
            self.close_take_editor();
        } else {
            self.dop_curve_input(Event::Blur);
        }
        true
    }

    pub(crate) fn dop_curve_move(&mut self, x: f32, y: f32) -> bool {
        if self.dop_curve_editor().is_none() {
            return false;
        }
        self.dop_curve_input(Event::Move(x, y));
        true
    }

    pub(crate) fn dop_curve_key(&mut self, event: &KeyEvent) -> bool {
        let Some(editor) = self.dop_curve_editor() else {
            return false;
        };
        if event.logical_key == Key::Named(NamedKey::Escape) && !editor.line.typing() {
            if editor.line.dragging() {
                self.dop_curve_input(Event::Cancel);
            } else {
                self.close_take_editor();
            }
            return true;
        }
        crate::media_tab::timeline_key(event, self.mods)
            .is_some_and(|key| self.dop_curve_input(key))
    }

    pub(crate) fn dop_curve_wheel(&mut self, delta: MouseScrollDelta) -> bool {
        if self.dop_curve_editor().is_none() {
            return false;
        }
        let step = self.tokens.tokens.size.row;
        let (x, y) = match delta {
            MouseScrollDelta::LineDelta(x, y) => (x * step, y * step),
            MouseScrollDelta::PixelDelta(p) => {
                (p.x as f32 / self.scale(), p.y as f32 / self.scale())
            }
        };
        let delta = if self.mods.shift_key() && x == 0.0 {
            (y, 0.0)
        } else {
            (x, y)
        };
        self.dop_curve_input(Event::Wheel {
            at: self.cursor,
            delta,
            zoom: self.mods.control_key() || self.mods.super_key(),
        });
        true
    }
}
