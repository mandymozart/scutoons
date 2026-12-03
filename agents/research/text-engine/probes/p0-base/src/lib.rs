//! The floor: wasm-bindgen and one function, nothing else.
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn run(font: &[u8], text: &str) -> u32 {
    (font.len() + text.len()) as u32
}
