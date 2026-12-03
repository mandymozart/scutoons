//! #775 prototype: the widget (shared) and its browser host. The native host is main.rs.
pub mod widget;
#[cfg(target_arch = "wasm32")]
mod web;
