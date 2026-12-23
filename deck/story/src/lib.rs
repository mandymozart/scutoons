//! The one model's story types, no screen and no IO: a chapter's story scenes (story.rs) and what follows a
//! representation's base (follow.rs).
// ink's inline expressions: ast + parse + evaluate + registry + analyse (@scutoons/content expr/, #1169);
// positions are UTF-16 code units, byte-exact with the TS
pub mod expr;
// a chapter's story-flow graph: groups in reading order, script key points, branching triggers, exits
// (@scutoons/content flow.ts, #1169) – the group / slice / toon / universe levels too
pub mod flow;
pub mod follow;
// a stored JSON value keeping its object key order (serde_json's map sorts) – the locale maps' order is stored data
pub mod json;
// the one content-language list + default, generated from server/schema/tables/languages.json
pub mod languages;
// the story tree's level addresses (`toon:<t>` · `season:<t>/<n>` · `chapter:<t>[/<s>]/<n>[/g<g>[/s<s>]]`,
// spore-network `Level.address`) – the one parser (creator story.ts's regexes retired here, #1126)
pub mod level;
// the language-neutral documents' resolution + the per-locale → neutral conversion (@scutoons/content neutral.ts / neutralize.ts)
pub mod neutral;
pub mod neutralize;
// a slice's text boxes on the text engine (#1112): parley layout, cached, one for Story and the reader
pub mod lettering;
// master canvases, their bundles and which a level uses (#1179, MASTERS.md)
pub mod masters;
// a use's pin to the exact version of a Library thing (#1143), shared by placements and canvas instances
pub mod pin;
pub mod text_box;
// a chapter's reachability graph + the toon's variable/label facts (@scutoons/content reach.ts, #1169)
pub mod reach;
pub mod reveal;
pub mod script;
// a story shot's own words (#1184): its action in the chapter's languages and its view – the one writer of both
pub mod shot;
pub mod story;
// the content validator (@scutoons/content validate.ts + leaves, #1168): leaf checks and the document
// orchestration (validate_file / validate_locales / validate_neutral)
pub mod validate;
// a prompt's variables: context values and an instance's own values through the one text engine (#1177)
pub mod variables;
// the VN script's rules (@scutoons/content vn-script.ts, #1169): conditions, labels, jumps – the reader's runner,
// the creator's forms and the validator share them
pub mod vn;
