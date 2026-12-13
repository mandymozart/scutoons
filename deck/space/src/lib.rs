//! deck-space (#188, #198): the 3D space and the deck's being, shared by the native stage (deck-native) and the browser
//! (deck/space-web, wasm32). The core is the scene model the being is built from – the node graph (graph.rs), the
//! parameters' ranges (params.rs), the scene document (scene.rs) – and the tempo's `Now`; the space itself
//! (space/) is the feature `being`, its GPU passes and the scene renderer every deck draws with (stage.rs) `gpu`, the loaders on threads and from files `native`. rig/ = the
//! instruments, presets and character rigs a being's sound is made of (#191, research/INSTRUMENTS.md).
pub use deck_catalog::{background, Background, Layer};
pub mod asset_edits;
pub mod asset_spots;
pub mod cast;
pub mod character_art;
pub mod context;
pub mod controls;
pub mod deck;
pub mod device_preset;
pub mod devices;
pub mod edit_play;
pub mod experience;
pub mod far;
pub mod far_poses;
pub mod fetched;
pub mod gamepad;
pub mod gesture;
pub mod holders;
pub mod instances;
pub mod linked;
pub mod live_cameras;
pub mod graph;
pub mod library;
pub mod look;
pub mod world;
pub mod modreg;
pub mod mood;
pub mod node_assets;
pub mod params;
pub mod piece;
pub mod placement_edit;
pub mod published;
pub mod problem;
pub mod push;
pub mod quality;
pub mod relay;
pub mod resolver;
pub mod rig;
pub mod scene;
// the one model's story types live in deck-story (no space, no UI): read here as they always were
// the chapter story-flow graph (deck-story `flow`, #1169)
pub use deck_story::flow;
pub use deck_story::follow;
// the screenplay's language list, outline and helpers (deck-story `script`), for the pure wasm getters
pub use deck_story::script;
// the language-neutral documents' resolve + convert (deck-story `neutral` / `neutralize`)
pub use deck_story::json;
pub use deck_story::neutral;
pub use deck_story::neutralize;
// the story tree's level addresses (deck-story `level`, spore-network `Level.address`, #1126)
pub use deck_story::level;
// the chapter reachability graph + toon facts + variable rules (deck-story `reach`, #1169)
pub use deck_story::reach;
// the content validator (deck-story `validate`, #1168): leaf checks and the document orchestration
pub use deck_story::validate;
// a prompt's variables (deck-story `variables`, #1177): context and own values through the one text engine
pub use deck_story::variables;
// master canvases, bundles and what a run for one part may be (deck-story `masters`, #1182)
pub use deck_story::masters;
// the VN script's rules (deck-story `vn`, #1169): conditions, labels, jumps
pub use deck_story::vn;
// ink's inline expressions: parse / analyse / evaluate / registry (deck-story `expr`, #1169) – the wasm
// getters are space-web's `expr_*` over expr::json
pub use deck_story::expr;
pub mod scene_based;
// a run for one shot of a blocked scene: that shot written, the rest from the picked version (#1182)
pub mod shot_run;
pub mod scene_camera;
pub mod way_in;
pub mod scene_dop;
pub mod scene_document;
pub mod scene_starter;
pub mod scene_edit;
pub mod scene_fields;
pub mod scene_keys;
pub mod scene_layers;
pub mod scene_parts;
pub mod scene_modules;
pub mod scene_slots;
pub mod scene_targets;
pub mod scene_video;
pub mod scene_play;
pub mod pick_play;
pub mod scene_resolve;
pub mod snap;
pub use deck_story::story;
pub mod story_derive;
#[cfg(feature = "story-stage")]
pub mod story_stage;
#[cfg(test)]
mod story_rows;
pub mod tempo;
pub mod veil;

#[cfg(feature = "being")]
pub mod space;
#[cfg(feature = "media")]
pub mod video;

/// #549: the audience start – a deck that is only there to vote (a phone), with its own relay client and its proof
#[cfg(feature = "gpu")]
pub mod audience;
#[cfg(feature = "gpu")]
pub mod build_label;
#[cfg(feature = "gpu")]
pub mod chapter;
#[cfg(feature = "gpu")]
pub mod hud;
#[cfg(feature = "gpu")]
pub mod pairing;
/// #531: the deck editor's Session panel as deck-ui's plain data (the readers, the core's link, its QR)
#[cfg(feature = "gpu")]
pub mod session_panel;
#[cfg(feature = "gpu")]
pub mod splash;
#[cfg(feature = "gpu")]
pub mod stage;
/// the way-B measurement: a phone's tracked camera and its picture on the stage (no published build carries it)
#[cfg(any(feature = "way-b", all(test, feature = "gpu")))]
pub mod way_b;

/// #423: this build's version (`0.1.0.r3093.g8eccc753[.dirty]`, `dev` outside git), every deck draws it top right: the
/// update bundle's version string, from the env DECK_BUILD_VERSION or git at build time (build.rs)
pub const BUILD: &str = env!("DECK_BUILD");
