//! The events a canvas publishes about its own runs: the one list of their names, for the sound canvases of a rig and the
//! canvases of a slot alike. Which of them a canvas can publish is its runner's (`deck_space::world::sound_events`).

pub const STARTED: &str = "canvas.started";
pub const SUCCEEDED: &str = "canvas.succeeded";
pub const FAILED: &str = "canvas.failed";
pub const REFUSED: &str = "canvas.refused";
pub const PICKED: &str = "canvas.picked";

pub const ALL: [&str; 5] = [STARTED, SUCCEEDED, FAILED, REFUSED, PICKED];

/// the kind prefix of the spore that hears one: `event:canvas:failed` is this canvas's own, `event:canvas:<track>:canvas.started`
/// a track's of the rig
pub const KIND: &str = "event:canvas:";
