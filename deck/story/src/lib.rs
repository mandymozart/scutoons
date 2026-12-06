//! The one model's story types, no screen and no IO: a chapter's story scenes (story.rs) and what follows a
//! representation's base (follow.rs).
// ink's inline expressions: ast + parse + evaluate + registry (@scutoons/content expr/, #1169) – analyse is the
// next cut; positions are UTF-16 code units, byte-exact with the TS
pub mod expr;
// a chapter's story-flow graph: groups in reading order, script key points, branching triggers, exits
// (@scutoons/content flow.ts `chapterFlow`, #1169) – the group / slice / toon levels are not ported yet
pub mod flow;
pub mod follow;
// a stored JSON value keeping its object key order (serde_json's map sorts) – the locale maps' order is stored data
pub mod json;
// the one content-language list + default, generated from server/schema/tables/languages.json
pub mod languages;
// the language-neutral documents' resolution + the per-locale → neutral conversion (@scutoons/content neutral.ts / neutralize.ts)
pub mod neutral;
pub mod neutralize;
// a chapter's reachability graph + the toon's variable/label facts (@scutoons/content reach.ts, #1169)
pub mod reach;
pub mod script;
pub mod story;
// the content validator's pure leaf helpers (@scutoons/content validate.ts + leaves, #1168) – no orchestration yet
pub mod validate;
