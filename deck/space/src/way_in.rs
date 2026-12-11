//! The way into a shot: how the scene's camera comes onto one of its shots when Story or a show goes to it – a cut, or
//! one of the core's moves with its length. It is the scene's own first move that ends on the shot (a blocking writes
//! one per shot, shot_run.rs); none, or a cut, is a cut. The move starts from the shot played before.
use crate::scene_camera::{Length, MoveDef, MoveKind, MoveSpec, SceneCamera};

impl MoveKind {
    /// the kinds a way into a shot can take, the cut first: a follow and a rack focus do not come onto a frame
    pub const WAYS_IN: [MoveKind; 16] = [
        MoveKind::Cut,
        MoveKind::Glide,
        MoveKind::In,
        MoveKind::Fly,
        MoveKind::CraneDown,
        MoveKind::CraneUp,
        MoveKind::Spiral,
        MoveKind::Push,
        MoveKind::Pull,
        MoveKind::Orbit,
        MoveKind::Truck,
        MoveKind::Tilt,
        MoveKind::Zoom,
        MoveKind::DollyZoom,
        MoveKind::Whip,
        MoveKind::Shake,
    ];
}

impl Length {
    /// one step longer or shorter: a beat or a bar on the tempo clock, half a second; never below one step
    pub fn stepped(self, longer: bool) -> Length {
        let step = match self {
            Length::Seconds(_) => 0.5,
            _ => 1.0,
        };
        let v = (self.value() / step).round() * step + if longer { step } else { -step };
        self.with(v.max(step))
    }
}

impl SceneCamera {
    /// the move that comes onto shot `id`: the first that ends on it, unless it is a cut (none: a cut)
    pub fn way_in(&self, id: &str) -> Option<&MoveDef> {
        self.moves.iter().find(|m| m.to == id).filter(|m| m.spec.kind != MoveKind::Cut)
    }

    /// The way into shot `id` becomes `kind`: the first move ending on it takes the kind (its length kept when it
    /// moved before, else the kind's own); a shot without one gets a move `into-<id>`. A cut keeps the move's name, so
    /// a camera word or a chain naming it still finds it.
    pub fn set_way_in(&mut self, id: &str, kind: MoveKind) -> Result<(), String> {
        if self.shot(id).is_none() {
            return Err(format!("The camera has no shot {id}."));
        }
        if !MoveKind::WAYS_IN.contains(&kind) {
            return Err(format!("A {} is no way into a shot.", kind.word()));
        }
        match self.moves.iter_mut().find(|m| m.to == id) {
            Some(m) if m.spec.kind == kind => {}
            Some(m) => {
                let length = (m.spec.kind != MoveKind::Cut && kind != MoveKind::Cut).then_some(m.spec.length);
                m.spec = MoveSpec { length: length.unwrap_or(kind.length()), ..MoveSpec::of(kind) };
                m.then = None;
            }
            None if kind == MoveKind::Cut => {}
            None => {
                let stem = format!("into-{id}");
                let name = (1..).map(|n| if n == 1 { stem.clone() } else { format!("{stem}-{n}") }).find(|n| self.find_move(n).is_none()).unwrap_or(stem);
                self.moves.push(MoveDef { id: name, to: id.into(), spec: MoveSpec::of(kind), then: None });
            }
        }
        Ok(())
    }

    /// the way into shot `id` one step longer or shorter; a cut has no length
    pub fn step_way_in(&mut self, id: &str, longer: bool) -> Result<(), String> {
        let Some(m) = self.moves.iter_mut().find(|m| m.to == id).filter(|m| m.spec.kind != MoveKind::Cut) else {
            return Err(format!("The way into {id} is a cut: it has no length."));
        };
        m.spec.length = m.spec.length.stepped(longer);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene_camera::{Lens, ShotDef};

    fn camera() -> SceneCamera {
        let shot = |id: &str| ShotDef { id: id.into(), label: Default::default(), target: [0.0, 1.0, 0.0], yaw: 0.0, pitch: 5.0, distance: 4.0, lens: Lens::default(), aim: None, focus_on: None, phones: None };
        SceneCamera { shots: vec![shot("wide"), shot("close")], ..SceneCamera::default() }
    }

    #[test]
    fn a_shot_without_a_move_onto_it_is_cut_to_and_a_glide_set_makes_one() {
        let mut c = camera();
        assert!(c.way_in("close").is_none(), "a cut by default");
        c.set_way_in("close", MoveKind::Cut).unwrap();
        assert!(c.moves.is_empty(), "a cut set on a shot without a move writes nothing");
        c.set_way_in("close", MoveKind::Glide).unwrap();
        let m = c.way_in("close").unwrap();
        assert_eq!((m.id.as_str(), m.spec.kind, m.spec.length), ("into-close", MoveKind::Glide, MoveKind::Glide.length()));
        assert!(c.set_way_in("nowhere", MoveKind::Glide).is_err());
        assert!(c.set_way_in("close", MoveKind::Follow).is_err(), "a follow comes onto no frame");
    }

    #[test]
    fn another_kind_keeps_the_length_and_a_cut_keeps_the_name() {
        let mut c = camera();
        c.set_way_in("close", MoveKind::Glide).unwrap();
        c.step_way_in("close", true).unwrap();
        assert_eq!(c.way_in("close").unwrap().spec.length, Length::Bars(3.0));
        c.set_way_in("close", MoveKind::CraneDown).unwrap();
        assert_eq!(c.way_in("close").unwrap().spec.length, Length::Bars(3.0), "the length stays with the way in");
        c.set_way_in("close", MoveKind::Cut).unwrap();
        assert!(c.way_in("close").is_none());
        assert_eq!(c.moves[0].id, "into-close", "the move keeps its name");
        assert!(c.step_way_in("close", true).is_err(), "a cut has no length");
        c.set_way_in("close", MoveKind::Orbit).unwrap();
        assert_eq!(c.way_in("close").unwrap().spec.length, MoveKind::Orbit.length(), "from a cut the kind's own length");
        assert!(c.check_problems().is_empty(), "{:?}", c.check_problems());
    }

    #[test]
    fn a_length_steps_by_its_unit_and_never_below_one_step() {
        assert_eq!(Length::Bars(2.0).stepped(false), Length::Bars(1.0));
        assert_eq!(Length::Bars(1.0).stepped(false), Length::Bars(1.0));
        assert_eq!(Length::Beats(1.0).stepped(true), Length::Beats(2.0));
        assert_eq!(Length::Seconds(1.2).stepped(true), Length::Seconds(1.5));
        assert_eq!(Length::Seconds(0.5).stepped(false), Length::Seconds(0.5));
    }

    impl SceneCamera {
        fn check_problems(&self) -> Vec<String> {
            let mut out = Vec::new();
            self.problems(&[], &mut out);
            out
        }
    }
}
