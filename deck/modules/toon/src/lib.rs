//! `toon` – the Cat Pope poster's toon look (#1140, XR step 7) as a module: OSCT's `toon` plugin (the Demo Book's Code
//! tab, read 2026-12-08: the overlay group uses it with its default values) moved over. The look itself is the WGSL in
//! the slot `look` (this crate's `look.wgsl`, from the library); the core shades the scene's parts that name this
//! module's node in `shading` with it (deck-space look_shading.rs) and hands it the parameters below as its knobs, in
//! their order. The module computes nothing on its own: its parameters are the look's knobs.
//!
//! Build: `cargo build --release --target wasm32-unknown-unknown -p toon-module`.
#![allow(clippy::duplicated_attributes)]
use deck_module::Module;

/// the look's text, as the library holds it (the slot `look`)
pub const LOOK: &str = include_str!("../look.wgsl");

#[derive(Module)]
#[module(name = "toon", domain = "control", doc = "a toon look for the scene's models: their colours in two flat tones, light and shade, and a drawn outline")]
#[asset(name = "look", kind = "shader", max_bytes = 16384, doc = "the look's shading (.wgsl, deck-space look_shading.rs): the toon's tones and its outline")]
pub struct Toon {
    #[param(range = 0.0..1.0, default = 0.4157, doc = "the shade tone's red (sRGB): the colour the shaded side is multiplied with")]
    pub shade_red: f32,
    #[param(range = 0.0..1.0, default = 0.3725, doc = "the shade tone's green (sRGB)")]
    pub shade_green: f32,
    #[param(range = 0.0..1.0, default = 0.6196, doc = "the shade tone's blue (sRGB)")]
    pub shade_blue: f32,
    #[param(range = -1.0..1.0, default = 0.05, doc = "where light turns to shade: -1 all light, 1 all shade")]
    pub edge: f32,
    #[param(range = 0.0..0.5, default = 0.03, doc = "how soft the edge between light and shade is")]
    pub softness: f32,
    #[param(range = 0.0..1.0, default = 1.0, doc = "0 the core's own shading, 1 toon")]
    pub amount: f32,
    #[param(range = 0.0..2.0, default = 1.0, doc = "how bright the colours are")]
    pub brightness: f32,
    #[param(choices = "off|on", default = 1, doc = "an outline around every part")]
    pub outline: f32,
    #[param(range = 0.0..1.0, default = 0.1059, doc = "the line colour's red (sRGB)")]
    pub line_red: f32,
    #[param(range = 0.0..1.0, default = 0.0706, doc = "the line colour's green (sRGB)")]
    pub line_green: f32,
    #[param(range = 0.0..1.0, default = 0.149, doc = "the line colour's blue (sRGB)")]
    pub line_blue: f32,
    #[param(range = 0.0..0.03, default = 0.004, doc = "the outline's width in the model's own units")]
    pub line_width: f32,
}

impl Module for Toon {}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_module::Describe;

    /// the descriptor a host reads: a control module with the shader slot and its twelve knobs in the look's order
    #[test]
    fn it_declares_the_look_slot_and_its_knobs_in_order() {
        let d: serde_json::Value = serde_json::from_str(Toon::DESCRIPTOR).unwrap();
        assert_eq!(d["domain"], "control");
        assert_eq!((d["assets"][0]["name"].as_str(), d["assets"][0]["kind"].as_str()), (Some("look"), Some("shader")));
        let names: Vec<&str> = d["params"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["shade_red", "shade_green", "shade_blue", "edge", "softness", "amount", "brightness", "outline", "line_red", "line_green", "line_blue", "line_width"]);
        assert!(LOOK.contains("fn look_shade(") && LOOK.contains("fn look_outline("));
    }
}
