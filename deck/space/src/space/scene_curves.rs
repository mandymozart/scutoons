use super::{dop::Viewing, values::Knobs, Space};
use crate::{graph::Graph, scene::StageSettings, scene_camera::ShotDef, tempo::Now};
use deck_core::curve::{Curve, TimeBase};

pub(super) struct Binding {
    target: Target,
    curve: Curve,
}

enum Target {
    Input(usize, usize),
    Holder(String, usize),
    Camera(String, ShotField),
}

enum ShotField {
    Yaw,
    Pitch,
    Distance,
    Aim(usize),
    Focal,
    Size,
    Focus,
}

fn axis(index: &str) -> Option<usize> {
    match index {
        "0" | "x" => Some(0),
        "1" | "y" => Some(1),
        "2" | "z" => Some(2),
        _ => None,
    }
}

pub(super) fn bindings(stage: &StageSettings, graph: &Graph) -> Vec<Binding> {
    stage
        .keys
        .iter()
        .filter_map(|(path, curve)| {
            let path: Vec<_> = path.split('.').collect();
            let target = match path.as_slice() {
                ["node", id, port] => {
                    let i = graph.nodes.iter().position(|n| n.id == *id)?;
                    Target::Input(i, graph.nodes[i].kind.input(port)?)
                }
                ["holder", id, "at", part] => Target::Holder((*id).into(), axis(part)?),
                ["camera", "shot", id, tail @ ..] => Target::Camera(
                    (*id).into(),
                    match tail {
                        ["target", part] => ShotField::Aim(axis(part)?),
                        ["yaw"] => ShotField::Yaw,
                        ["pitch"] => ShotField::Pitch,
                        ["distance"] => ShotField::Distance,
                        ["lens", "focal"] => ShotField::Focal,
                        ["lens", "size"] => ShotField::Size,
                        ["lens", "focus"] => ShotField::Focus,
                        _ => return None,
                    },
                ),
                _ => return None,
            };
            Some(Binding {
                target,
                curve: curve.clone(),
            })
        })
        .collect()
}

impl ShotField {
    fn apply(&self, s: &mut ShotDef, v: f32) {
        use crate::scene_camera::{DISTANCE_RANGE, FOCAL_RANGE, FOCUS_RANGE, SIZE_RANGE};
        match self {
            Self::Yaw => s.yaw = v,
            Self::Pitch => s.pitch = v.clamp(-90.0, 90.0),
            Self::Distance => s.distance = v.clamp(DISTANCE_RANGE.0, DISTANCE_RANGE.1),
            Self::Aim(i) => s.target[*i] = v,
            Self::Focal => s.lens.focal = v.clamp(FOCAL_RANGE.0, FOCAL_RANGE.1),
            Self::Size => s.lens.size = v.clamp(SIZE_RANGE.0, SIZE_RANGE.1),
            Self::Focus => s.lens.focus = Some(v.clamp(FOCUS_RANGE.0, FOCUS_RANGE.1)),
        }
    }
}

impl Space {
    pub(super) fn sample_curves(&mut self, time: f32, beat: &Now, ctl: &mut dyn Knobs) {
        let mut moved = false;
        let mut camera = false;
        for binding in &self.curves {
            let at = match binding.curve.time_base() {
                TimeBase::Seconds => f64::from(time),
                TimeBase::Beats => beat.pos.beat,
                TimeBase::Bars => beat.pos.beat / f64::from(beat.per_bar.max(1)),
            };
            let Some(v) = binding.curve.value_at(at).map(|v| v as f32) else {
                continue;
            };
            match &binding.target {
                Target::Input(node, port) => {
                    ctl.set(*node, *port, v);
                }
                Target::Holder(id, i) => {
                    for member in self.cast.iter_mut().filter(|m| &m.holder == id) {
                        moved |= member.at[*i] != v;
                        member.at[*i] = v;
                    }
                }
                Target::Camera(id, field) => {
                    if let Some(shot) = self.dop.camera.shots.iter_mut().find(|s| &s.id == id) {
                        field.apply(shot, v);
                        camera = true;
                    }
                }
            }
        }
        if moved {
            self.place_cast();
        }
        if camera && !self.dop.director.active() {
            let shot = match &self.dop.viewing {
                Viewing::Shot(id) => self.shot_view(id),
                Viewing::Primary => self
                    .dop
                    .camera
                    .opening()
                    .and_then(|s| self.shot_view(&s.id)),
                Viewing::Free => None,
            };
            if let Some(view) = shot {
                view.apply(&mut self.camera);
            }
        }
    }
}
