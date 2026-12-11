//! The sensor feed's probe (#1214): a control-domain module that needs `motion` and writes, every block it runs,
//! `accel` = the x acceleration and `w` = the orientation's w. Without a live reading the host does not run it.
//!
//! A test module (deck-native tests/modules.rs builds it for wasm32 and plays it in the engine), not a factory module.
#![allow(clippy::duplicated_attributes)]
use deck_module::{Ctx, Module, Outputs};

#[derive(Module)]
#[module(name = "motion_probe", domain = "control", doc = "writes the motion it reads", needs = "motion")]
#[port(output, control, name = "accel")]
#[port(output, control, name = "w")]
pub struct MotionProbe {}

impl Module for MotionProbe {
    fn control(&mut self, ctx: &Ctx, out: &mut Outputs) {
        let m = ctx.motion();
        out.set(Self::ACCEL, m.accel[0]);
        out.set(Self::W, m.orientation[3]);
    }
}
