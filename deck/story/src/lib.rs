//! The one model's story types, no screen and no IO: a chapter's story scenes (story.rs) and what follows a
//! representation's base (follow.rs).
pub mod follow;
// the one content-language list + default, generated from server/schema/tables/languages.json
pub mod languages;
pub mod script;
pub mod story;
