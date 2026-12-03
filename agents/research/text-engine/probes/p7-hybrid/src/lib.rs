//! The hybrid: egui's text draws (p1); editing happens in a DOM textarea laid exactly over the box, wired from Rust
//! (in the prototype the page wires it in a few lines of TS instead, which costs the wasm nothing).
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

#[path = "../../common/egui_text.rs"]
mod egui_text;

#[wasm_bindgen]
pub fn run(font: &[u8], text: &str) -> Result<u32, JsValue> {
    let ctx = egui_text::context(font);
    let n = egui_text::lay(&ctx, text);
    let doc = web_sys::window().and_then(|w| w.document()).ok_or("no document")?;
    let ta: web_sys::HtmlTextAreaElement = doc.create_element("textarea")?.dyn_into()?;
    ta.set_value(text);
    let s = ta.style();
    for (k, v) in [("position", "absolute"), ("left", "10px"), ("top", "10px"), ("width", "300px"), ("font", "16px sans-serif"), ("background", "transparent")] {
        s.set_property(k, v)?;
    }
    let on = Closure::<dyn FnMut(web_sys::CompositionEvent)>::new(|e: web_sys::CompositionEvent| {
        web_sys::console::log_1(&e.data().unwrap_or_default().into());
    });
    for ev in ["compositionstart", "compositionupdate", "compositionend"] {
        ta.add_event_listener_with_callback(ev, on.as_ref().unchecked_ref())?;
    }
    on.forget();
    let input = Closure::<dyn FnMut(web_sys::InputEvent)>::new(|e: web_sys::InputEvent| {
        web_sys::console::log_1(&e.data().unwrap_or_default().into());
    });
    ta.add_event_listener_with_callback("input", input.as_ref().unchecked_ref())?;
    input.forget();
    doc.body().ok_or("no body")?.append_child(&ta)?;
    ta.focus()?;
    Ok(n)
}
