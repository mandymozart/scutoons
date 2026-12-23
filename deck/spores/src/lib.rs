pub mod add;
pub mod authoring;
pub mod builtin;
pub mod clearance;
#[cfg(feature = "widget")]
pub mod card;
#[cfg(feature = "widget")]
pub mod focus;
#[cfg(feature = "widget")]
pub mod hand;
#[cfg(feature = "widget")]
pub mod host;
#[cfg(feature = "widget")]
pub mod input;
pub mod inputs;
pub mod menu;
#[cfg(feature = "widget")]
pub mod paint;
#[cfg(feature = "widget")]
pub mod pick;
pub mod registry;
pub mod results;
pub mod startup;
#[cfg(feature = "widget")]
pub mod state;
#[cfg(feature = "widget")]
pub mod view;
pub mod weave;
pub mod wildcard;

#[cfg(feature = "widget")]
pub use state::{At, Motion, State, FLASH};

pub const FADE_IN: f32 = 0.35;
pub const FADE_OUT: f32 = 1.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Flow(deck_kit::base::graph::Direction),
    Fit,
    Level(usize),
    OpenEditor(usize),
    More(usize),
    Stub(usize),
    HiddenPorts(usize),
    Play(usize),
    Control(usize, usize, protocol::spore_network::Control),
    Text(usize, usize),
    Canvas,
    Node(usize),
    NodeAlso(usize),
    Fold(usize),
    Group,
    Note,
    GroupName(usize),
    GroupColour(usize),
    GroupFold(usize),
    NoteText(usize),
    Pin(usize, bool, usize),
}

pub trait Seen {
    fn selected(&self, id: &str) -> bool;
    fn control_value(&self, _spore: &str, _item: &str) -> Option<f64> {
        None
    }
    fn hovered(&self, _id: &str) -> bool {
        false
    }
    fn flashing(&self, id: &str) -> Option<f32>;
    fn previews(&self) -> bool;
    fn picture(&self, key: &str) -> Option<u64>;
    fn secs(&self) -> f32;
    fn blob(&self) -> Option<(f32, f32)>;
}
pub mod reveal_trace;
