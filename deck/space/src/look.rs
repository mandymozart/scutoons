//! A look from the Library (default-scene DEFAULT-SCENE.md §7): a small canvas of its own that ends in one picture. The
//! core hands it the scene's passes, a picture module turns them into the frame. The stage, Frame and Render use the same
//! canvas with the same values, so a still is one frame of the video. What a build carries is decided here once.
use crate::story::{Look, SceneLook};

/// whether this core build carries Ink. A host asks this rather than only its own forwarding cargo feature: cargo
/// features are additive, so another part of the same binary may already have built the implementation in.
pub const INK_BUILT: bool = cfg!(feature = "ink");

/// How a deck draws a look: a built-in look by its fixed plan, or Ink, its picture module over the scene's passes with
/// its controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drawing {
    Builtin(SceneLook),
    Ink(ink::Controls),
}

impl Drawing {
    /// the look as stored
    pub fn look(&self) -> Look {
        match self {
            Self::Builtin(look) => Look::Builtin(*look),
            Self::Ink(_) => Look::Library(crate::story::INK.into()),
        }
    }

    /// The show-clock time the picture at `seconds` is drawn from: Ink's held stretch's start (`ink::Controls::held`),
    /// for a built-in look `seconds` itself.
    pub fn held(&self, seconds: f64) -> f64 {
        match self {
            Self::Builtin(_) => seconds,
            Self::Ink(controls) => controls.held(seconds),
        }
    }
}

/// The drawing a deck draws `look` with, `controls` its canvas's values (Frame's and Render's Line and Hold, the
/// defaults where no canvas sets them): a built-in look as it is; Ink where this build carries it (the `ink` feature,
/// the full tier). A Library look this build does not carry is refused by its name (RULES L3, `Look::refusal`), never
/// drawn in another look and never by a second pipeline.
pub fn carried(look: &Look, controls: ink::Controls) -> Result<Drawing, String> {
    if let Some(builtin) = look.builtin() {
        return Ok(Drawing::Builtin(builtin));
    }
    if INK_BUILT && look.word() == crate::story::INK {
        return Ok(Drawing::Ink(controls));
    }
    Err(look.refusal())
}

/// How many times the target's size, each way, the passes are drawn at (space/prepass.rs); the picture module brings its
/// picture down once, so no line is thinner than a pixel. The same on the stage and in Frame.
pub const SCALE: u32 = 2;

/// A pass of the scene the core hands a look's picture module (RULES L5: one prepass, built once in the core). Every pass
/// is drawn at `SCALE` times the target's size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    /// the scene lit by its light objects: where the key reaches (the forward pass's colour as it draws it, display values
    /// in the target's format)
    Lit,
    /// the distance from the eye along the pixel's ray, in metres; where nothing is, none
    Depth,
    /// which way the surface faces: a unit vector in world space, turned toward the eye
    Normal,
    /// which thing a pixel shows: its `ObjectId` (space/object.rs, derived from the thing's address, the same on every
    /// deck and for every frame), 0 where nothing is; each id's frame (object.rs's table) is where its dots lie
    Object,
}

impl Pass {
    pub const ALL: [Self; 4] = [Self::Lit, Self::Depth, Self::Normal, Self::Object];

    pub fn word(self) -> &'static str {
        match self {
            Self::Lit => "lit",
            Self::Depth => "depth",
            Self::Normal => "normal",
            Self::Object => "object",
        }
    }
}

/// Ink, the first picture module: line where one thing ends (the object id changes), where the depth jumps or a surface
/// turns (the normal bends); black where the key does not reach; dots on the far floor. In: `Pass::ALL`. Out: one picture
/// at the target's size. Its controls are ports like any module's (RULES L6): sound reaches them as values (A10).
pub mod ink {
    /// The line's width in pixels of the target picture (the still's, the clip's), from 0 (no line) to `LINE_MAX`.
    pub const LINE: &str = "line";
    pub const LINE_DEFAULT: f32 = 1.0;
    pub const LINE_MAX: f32 = 8.0;

    /// How many frames of the show clock, at `RATE`, line and tone hold: 1 draws them every frame, 2 "on twos".
    pub const HOLD: &str = "hold";
    pub const HOLD_DEFAULT: u32 = 1;
    pub const HOLD_MAX: u32 = 4;

    /// the drawing rate a hold counts in, frames per second of the show clock
    pub const RATE: f64 = 24.0;

    /// Ink's controls as set on a canvas (a Frame's overwrite, the stage's pill): out of range is brought in.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Controls {
        pub line: f32,
        pub hold: u32,
    }

    impl Default for Controls {
        fn default() -> Self {
            Self { line: LINE_DEFAULT, hold: HOLD_DEFAULT }
        }
    }

    impl Controls {
        pub fn new(line: f32, hold: u32) -> Self {
            let line = if line.is_finite() { line.clamp(0.0, LINE_MAX) } else { LINE_DEFAULT };
            Self { line, hold: hold.clamp(1, HOLD_MAX) }
        }

        /// The show-clock time line and tone at `time` (seconds) are drawn from: the start of the held stretch it lies in.
        /// What is not line or tone follows `time` itself. No wall clock and no noise: the same time gives the same picture,
        /// on the stage, in Frame and in Render.
        pub fn held(&self, time: f64) -> f64 {
            let frame = (time * RATE + 1e-6).floor().max(0.0) as u64;
            (frame - frame % u64::from(self.hold)) as f64 / RATE
        }
    }

    /// Where the dots lie (owner 2026-12-09, #1221 question 4): on the thing. A dot's place is the pixel's position,
    /// rebuilt from depth and the camera, carried into the frame of the thing its object id names (that thing's transform
    /// at the held time); so tone moves with the thing and stays still under a moving camera. A deforming body keeps
    /// its dots on its root's frame. Dots fixed to the picture like print are a second value for stills, not built.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Dots {
        #[default]
        OnTheThing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::INK;

    #[test]
    fn a_build_draws_the_built_in_looks_and_ink_only_where_it_carries_it() {
        let set = ink::Controls::new(4.0, 2);
        assert_eq!(carried(&SceneLook::Previs.into(), set), Ok(Drawing::Builtin(SceneLook::Previs)));
        assert_eq!(Drawing::Builtin(SceneLook::Previs).held(0.07), 0.07, "a built-in look holds nothing");
        let ink = Look::parse(INK).unwrap();
        if cfg!(feature = "ink") {
            assert_eq!(carried(&ink, ink::Controls::default()), Ok(Drawing::Ink(ink::Controls::default())));
            assert_eq!(carried(&ink, set), Ok(Drawing::Ink(set)), "the canvas's Line and Hold reach the drawing");
            assert_eq!(carried(&ink, set).unwrap().look(), ink);
            assert_eq!(carried(&ink, set).unwrap().held(3.0 / ink::RATE), 2.0 / ink::RATE);
        } else {
            assert_eq!(carried(&ink, set), Err("The look Ink is not built into this deck.".into()));
        }
        let other = Look::parse("generator:sumi").unwrap();
        assert_eq!(carried(&other, set), Err("The look generator:sumi is not built into this deck.".into()));
    }

    #[test]
    fn line_and_tone_hold_on_the_show_clock_and_controls_stay_in_range() {
        let twos = ink::Controls::new(1.0, 2);
        let held: Vec<f64> = (0..5).map(|f| twos.held(f as f64 / ink::RATE)).collect();
        assert_eq!(held, [0.0, 0.0, 2.0 / ink::RATE, 2.0 / ink::RATE, 4.0 / ink::RATE], "on twos");
        assert_eq!(ink::Controls::default().held(0.5), 0.5, "on ones every frame is its own");
        assert_eq!(ink::Controls::new(f32::NAN, 0), ink::Controls::default());
        assert_eq!(ink::Controls::new(20.0, 9), ink::Controls { line: ink::LINE_MAX, hold: ink::HOLD_MAX });
    }
}
