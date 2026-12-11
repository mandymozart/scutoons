//! The camera feed's probe (#1215 U9): a control-domain module that needs `camera.face` and writes, every block it runs,
//! `jaw` = the mouth's blend (deck-core's `FACE_JAW_OPEN`) and `yaw` = the head's yaw, and – a `wants`, so it never makes
//! the block skip – `luma` = the frame's mean luma, which is `camera.motion`. Without a live `camera.face` the host does
//! not run it (its outputs hold), so a test sees the deck's reading arrive and a block without one skipped.
//!
//! A test module (deck-native tests/modules.rs builds it for wasm32 and plays it in the engine), not a factory module.
#![allow(clippy::duplicated_attributes)]
use deck_core::sensors::FACE_JAW_OPEN;
use deck_module::{Ctx, Module, Outputs};

#[derive(Module)]
#[module(name = "camera_probe", domain = "control", doc = "writes the face it reads", needs = "camera.face", wants = "camera.motion")]
#[port(output, control, name = "jaw")]
#[port(output, control, name = "yaw")]
#[port(output, control, name = "luma")]
pub struct CameraProbe {}

impl Module for CameraProbe {
    fn control(&mut self, ctx: &Ctx, out: &mut Outputs) {
        let face = ctx.face();
        out.set(Self::JAW, face.shapes.get(FACE_JAW_OPEN).copied().unwrap_or(0.0));
        out.set(Self::YAW, face.yaw);
        out.set(Self::LUMA, ctx.camera_motion().luma);
    }
}
