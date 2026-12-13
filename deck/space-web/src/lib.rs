//! space-web (#198): deck-space's being and set in a browser canvas – the same code as the deck's stage, compiled to
//! wasm32. The page (shared/space-web's `SpaceView` wrapper, the viewer's /live/deck) drives it:
//!
//! - **The being** comes from the deck's `deck.graph` (what the page streams to the relay, wire.rs `from_wire`), in the
//!   staging's space (#427: its character's home set, none yet – the neutral staging, scenes/staging.toml) with the
//!   staging's look; the page's values seed its buttons.
//! - **One state:** every frame the page writes its values (`set` – the paths it streams, inputs and outputs) and its
//!   mood; the being's buttons turn the same values (a drag, a double click's ease back) and the page reads them back
//!   (`changes`) – into its sliders, its sound and its stream.
//! - **Assets:** the page fetches the set's .glb and the portraits (scene-content + the CDN) and lets the browser
//!   decode the images (`encoded_images` → `give_set`, `portrait_requests` → `give_portrait`); the glb is parsed here.
//! - **Input:** pointer and touch events go to the stage's own picking, drag and double click (`Space`).
//! - **Rigs** (#191): `rig_play` – a character's rig played for a persona and a mood, as the page's scene and knobs;
//!   `core_rig` (the image's) and `scene_rig` (scene-content's, #271) hand it the bundle.
//! - **Controls (#209):** a tap selects a knob / the being / nothing (`take_tap`, `select` – a white ring), the knobs
//!   face the camera (deck-space). `DeckControls` – deck-space's `controls` without a GPU (it works when the 3D can't):
//!   what the selection gives the two corner sticks, the sticks' relative moves, MIDI learn and the mappings' text.
//! - **GPU:** WebGPU when the browser has an adapter (wgpu's detection asks for one – a `navigator.gpu` without an
//!   adapter, like the S22's Chrome, counts as none), else WebGL2; `prefer` = "webgl2" skips WebGPU.
//! - **Quality (#220, deck-space quality.rs):** the page gives the display size (`resize`) and every drawn frame's
//!   interval (`govern`; `due` = the preset's frame rate cap – an early frame is skipped); the governor steps the rung,
//!   and the view sets the canvas' own size to the rung's render size – the browser stretches it, the page's UI stays
//!   sharp, pointer positions are read in canvas pixels. `quality` for the panel, `quality_report` = the
//!   `deck.quality` the page sends, `set_quality` the panel's level / Auto, `presets` / `set_presets` the settings
//!   sheet's table (the same presets as the stage's quality file – TOML or JSON), `pixel_ratio` their pixel cap.
//! - **Monitor (#364):** `DeckMonitor` – deck-core's `monitor` on the page's frame thread, beside the governor (no GPU:
//!   it works when the 3D can't, and before the sound): the page feeds each animation frame (drawn or skipped), the
//!   worker's audio window (its words) and the dropout count; `report` is the stats bar's and the sound report's numbers,
//!   judgement and words.
//! - **The deck's state (#367, #368):** `DeckState` – deck-space's `deck::Deck` without a GPU: the mood's energy ladder (the
//!   native being's walk) from the level, the clock and a hand, and what plays (its own scene or a rig, replayed on every
//!   mood); the page applies its turns.
//! - **Scenes (#463, #465):** `SceneView` – a scene drawn by the renderer every deck uses (deck-space `stage`), its control
//!   domain deck-engine's, its set, portraits and chapters fetched by the page; the idle scene when none is given.
//! - **The phone's voting screen (#549):** `VoteView` – the audience start (deck-space `audience`: its own relay client as
//!   an audience phone, `device: phone`, its proof) on the light start (deck-space `stage::Light`: the ballot on deck-kit's
//!   2D, no scene, no sound); the page brings the socket, the proof's fetch and the wake lock.
//! - **The Library (#698):** `Library` – deck-catalog's shelf for the creator's Library (library.rs).
//! - **The Log (#767):** `Log` – deck-ui's messages for the creator's Log tab and status bar (log.rs).
//! - **A model's facts (#773):** `model_facts` – a GLB's bones, clips, spots and what it lacks, for the creator's 3D place (model.rs).
#![cfg(target_arch = "wasm32")]

mod library;
mod link;
mod log;
mod model;
mod outlet;
mod scene;
mod vote;
/// the way-B measurement (a build of its own)
#[cfg(feature = "way-b")]
mod way_b;
/// the browser's video decoders behind deck-media
mod webcodecs;

use deck_core::sensors::{CameraSample, MotionSample};
use deck_space::controls::{Controls, Midi, Selection};
use deck_space::graph::{Graph, Kind};
use deck_space::quality::{Governor, Gpu, Level, Presets};
use deck_space::scene::staging;
use deck_space::space::being::Look;
use deck_space::space::glb;
use deck_space::space::portrait::Portraits;
use deck_space::space::values::{self, Knobs, Mirror, Path as ValuePath, Values};
use deck_space::space::{wire, Cursor, Space, Touch};
use deck_space::splash::Fade;
use deck_space::stage::{Over, Stage, Tick};
use deck_space::tempo;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

/// The page's values as the being sees them: a mirror of the deck's graph the page writes every frame, and what the
/// being's hand turned since the page last asked (`changes`).
struct Page {
    mirror: Mirror,
    turned: Vec<ValuePath>,
}

impl Page {
    fn touched(&mut self, p: ValuePath) {
        if !self.turned.contains(&p) {
            self.turned.push(p);
        }
    }
}

impl Knobs for Page {
    fn input(&self, node: usize, port: &str, default: f32) -> f32 {
        Values::input(&self.mirror, node, port, default)
    }
    fn outputs(&self, node: usize) -> &[f32] {
        self.mirror.outputs_of(node)
    }
    fn lfo_shape(&self, node: usize) -> Option<usize> {
        Values::lfo_shape(&self.mirror, node)
    }
    fn set(&mut self, node: usize, port: usize, value: f32) -> bool {
        // a linked input's knob turns its base (#188): the page sways it on top (its LFO on the cutoff)
        let ok = if self.mirror.linked(node, port) { self.mirror.set_base(node, port, value) } else { self.mirror.set_input(node, port, value) };
        if ok {
            self.touched(ValuePath::Input(node, port));
        }
        ok
    }
    fn base(&self, node: usize, port: usize) -> Option<f32> {
        self.mirror.base(node, port)
    }
    fn set_lfo_shape(&mut self, node: usize, shape: usize) -> bool {
        let ok = self.mirror.set_shape(node, shape);
        if ok {
            self.touched(ValuePath::Shape(node));
        }
        ok
    }
}

pub(crate) fn err(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

fn json(v: &impl serde::Serialize) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

/// The deck's being from its wire graph, in the staging (#427): the space node takes the staging's (the set – its
/// character's home set, none yet –, the camera, the light – not its `join`, the page streams), the look the staging's (its drift, breath …)
/// with the wire's character, moods, size and exposed parameters; the page's starting values become the nodes' params
/// (what a double click eases back to) – a linked input's its link's offset, its base (#188). No feelings: the page's mood is the head's.
fn being_of(deck_graph: &str, values_json: &str) -> anyhow::Result<(Graph, Look)> {
    let g: protocol::DeckGraph = serde_json::from_str(deck_graph)?;
    let (mut graph, wired) = wire::from_wire(&g)?;
    let room = staging(None);
    if let (Some(s), Some(c)) = (graph.first(Kind::Space), room.nodes.iter().find(|n| n.kind == "space")) {
        let mut params = c.params.clone();
        params.remove("join");
        graph.nodes[s].params = params;
    }
    let start: HashMap<String, f64> = if values_json.is_empty() { HashMap::new() } else { serde_json::from_str(values_json)? };
    for (path, v) in start {
        if let Some(ValuePath::Input(n, k)) = values::resolve(&graph, &path) {
            // a linked input's start value is its base: the link's offset (#188 – what its knob turns, a double click
            // eases back to)
            if let Some(l) = graph.links.iter_mut().find(|l| l.to == (n, k)) {
                l.offset = v as f32;
                continue;
            }
            let name = graph.nodes[n].kind.inputs()[k].name;
            graph.nodes[n].params.insert(name.into(), toml::Value::Float(v));
        }
    }
    let look = Look { size: wired.size, character: wired.character, moods: wired.moods, expose: wired.expose, feel: Vec::new(), react: Vec::new(), ..room.being };
    Ok((graph, look))
}

/// a mirror holding the graph's params (the page's starting values) until the page writes its own
fn mirror_of(graph: &Graph) -> Mirror {
    let mut m = Mirror::new(graph);
    for (n, node) in graph.nodes.iter().enumerate() {
        for (k, port) in node.kind.inputs().iter().enumerate() {
            if node.params.contains_key(port.name) {
                m.set_input(n, k, node.f32(port.name, 0.0));
            }
        }
    }
    // a linked input's base until the page writes its own: the link's offset
    for l in &graph.links {
        m.set_base(l.to.0, l.to.1, l.offset);
    }
    m
}

/// The core's Spores weave for a rig draft, without starting audio or a renderer.
#[wasm_bindgen]
pub fn rig_spores(bundle: &str, context: &str, locale: Option<String>) -> Result<String, JsValue> {
    let result = (|| -> Result<String, String> {
        let bundle: deck_space::rig::Bundle = serde_json::from_str(bundle).map_err(|why| why.to_string())?;
        let language = protocol::spore_text::Language::from_tag(locale.as_deref().unwrap_or("en"));
        let weave = deck_spores::results::rig::project(&bundle, context, language)?;
        serde_json::to_string(&weave).map_err(|why| why.to_string())
    })();
    result.map_err(|why| JsValue::from_str(&why))
}

#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum RigCableEdit {
    Weave { from: protocol::spore_network::End, to: protocol::spore_network::End },
    Cut { expected: protocol::spore_network::Thread },
    Set { spore: String, item: String, value: f64 },
    Face { spore: String, face: Option<deck_space::rig::spore_face::AuthoredFaces> },
    Group { spores: Vec<String> },
    Reconnect { expected: protocol::spore_network::Thread, to: protocol::spore_network::End },
    AddSpore(protocol::spore_checks::SporeAddition),
    ResultEdit { rig: String, level: String, command: deck_spores::results::edit::Command },
}

/// Apply a Spores cable edit using the same Rust methods as the native editor. The caller owns draft persistence.
#[wasm_bindgen]
pub fn rig_spores_edit(bundle: &str, context: &str, edit: &str) -> Result<String, JsValue> {
    let result = (|| -> Result<String, String> {
        let bundle: deck_space::rig::Bundle = serde_json::from_str(bundle).map_err(|why| why.to_string())?;
        let edit: RigCableEdit = serde_json::from_str(edit).map_err(|why| why.to_string())?;
        let next = match edit {
            RigCableEdit::Weave { from, to } => bundle.connect_spore_wire(context, &from, &to),
            RigCableEdit::Cut { expected } => bundle.cut_spore_wire(context, &expected),
            RigCableEdit::Set { spore, item, value } => bundle.set_spore_control(context, &spore, &item, value),
            RigCableEdit::Group { spores } => bundle.group_spores(context, &spores),
            RigCableEdit::Face { spore, face } => {
                let view = bundle.spores(context).map_err(|why| format!("{why:#}"))?;
                let body = view.spores.into_iter().find(|node| node.id == spore)
                    .and_then(|node| node.faces.map(|faces| faces.body)).unwrap_or_default();
                if face.as_ref().map_or(&[][..], |face| face.body.as_slice()) != body.as_slice() {
                    return Err("The body face is edited in Deck.".into());
                }
                bundle.set_spore_face(context, &spore, face)
            }
            RigCableEdit::Reconnect { expected, to } => bundle.reconnect_spore_wire(context, &expected, &to),
            RigCableEdit::AddSpore(addition) => bundle.add_spore(context, &addition),
            RigCableEdit::ResultEdit { rig, level, command } => deck_spores::results::rig::edit_from_view(&bundle, context, &rig, &level, command),
        }?;
        let mut docs = Vec::new();
        if bundle.rig != next.rig {
            docs.push(serde_json::json!({ "key": format!("rig:{}", next.rig.subject), "content": next.rig }));
        }
        for (before, after) in bundle.instruments.iter().zip(&next.instruments) {
            if before != after {
                docs.push(serde_json::json!({ "key": format!("instrument:{}", after.id), "content": after }));
            }
        }
        for (before, after) in bundle.presets.iter().zip(&next.presets) {
            if before != after {
                docs.push(serde_json::json!({ "key": format!("preset:{}", after.id), "content": after }));
            }
        }
        if docs.len() > 1 {
            return Err("This edit needs an atomic save across documents.".into());
        }
        serde_json::to_string(&docs.pop()).map_err(|why| why.to_string())
    })();
    result.map_err(|why| JsValue::from_str(&why))
}

#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum RigWireQuery {
    Candidates { from: Option<protocol::spore_network::End> },
    Fire { spore: String, item: String },
    Preview {
        from: protocol::spore_network::End,
        targets: Vec<protocol::spore_network::End>,
        lifted: Option<String>,
    },
}

/// The Spores widget asks once per drag, with the displayed target IDs in order.
#[wasm_bindgen]
pub fn rig_spores_wire_options(bundle: &str, context: &str, query: &str, locale: &str) -> Result<String, JsValue> {
    let bundle: deck_space::rig::Bundle = serde_json::from_str(bundle).map_err(err)?;
    let checks = bundle.spore_wire_checks(context).map_err(err)?;
    let query = serde_json::from_str(query).map_err(err)?;
    match query {
        RigWireQuery::Fire { spore, item } => bundle.event_button(context, &protocol::spore_network::End { spore, port: item }).map_err(err),
        RigWireQuery::Candidates { from } => serde_json::to_string(&deck_spores::registry::on_rig(&checks, from.as_ref())).map_err(err),
        RigWireQuery::Preview { from, targets, lifted } => {
            let language = protocol::spore_text::Language::from_tag(locale);
            let reasons: Vec<_> = targets.iter().map(|to| checks.check(&from, to, lifted.as_deref(), language).err()).collect();
            serde_json::to_string(&reasons).map_err(err)
        }
    }
}

/// A character's rig played for a persona and a mood (#191, deck-space `rig::Bundle`): `bundle` = the rig with its
/// instruments and presets as JSON (scene-content's answer), `persona` / `mood` empty = none. Returns JSON: the
/// flattened scene (`scene` TOML, `nodes`, `links`), `character`, `knobs` (path, label, min, max, value, log) and
/// `tracks` (which preset each plays). The page calls it again on a mood change and applies what differs.
#[wasm_bindgen]
pub fn rig_play(bundle: &str, persona: &str, mood: &str) -> Result<String, JsValue> {
    deck_space::rig::Bundle::play_json(bundle, persona, mood).map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

/// The core rig of `subject` (`character.<id>` / `item.<id>`) the deck carries without an account (#191): the bundle as
/// JSON for `rig_play`, empty when there is none.
#[wasm_bindgen]
pub fn core_rig(subject: &str) -> Result<String, JsValue> {
    deck_space::rig::Bundle::core_json(subject).map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

/// The catalog's rig of one holder from scene-content's answer (#271): `answer` = the answer's JSON, `group` =
/// `characters` / `items`, `id` = the id as asked – the bundle as JSON for `rig_play`, empty when it has no rig.
#[wasm_bindgen]
pub fn scene_rig(answer: &str, group: &str, id: &str) -> Result<String, JsValue> {
    deck_space::rig::content::scene_rig_json(answer, group, id).map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

/// The mannequin a persona's `body` preset stands as when it has no model (deck-space `cast::Body::mannequin`): none or
/// an unknown word = `two-legs`, the same resolve scene-content answers; the CDN path of its .glb.
#[wasm_bindgen]
pub fn persona_mannequin(body: &str) -> String {
    deck_space::cast::Body::parse(body)
        .unwrap_or(deck_space::cast::Body::TwoLegs)
        .mannequin()
        .to_string()
}

/// An instrument / preset / rig document checked with what it names (#313, deck-space `rig::validate`) – the same check
/// the API asks the build service for before a catalog write, here as a hint on a draft: `request` = `{ kind, id,
/// document, instruments?, presets? }` as JSON, the answer `{ problems: [..] }` (none = valid).
#[wasm_bindgen]
pub fn rig_problems(request: &str) -> Result<String, JsValue> {
    deck_space::rig::validate::problems_json(request).map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

/// #283: every character's default rig – plays, drafted or missing – and its personas' own (deck-space
/// `rig::assign::coverage`): `request` = `{ characters: [{ id, personas }], rigs: [{ id, live, draft, removed }] }` as
/// JSON (the registry and the catalog's rig list), the answer `[{ character, subject, default, personas?, missing }]`.
#[wasm_bindgen]
pub fn rig_coverage(request: &str) -> Result<String, JsValue> {
    deck_space::rig::assign::coverage_json(request).map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

/// #283: a rig document with what it names from the catalog (`{ rig, instruments, presets }` as JSON, every entry's
/// document) – the bundle as JSON for `rig_play`, so a draft is heard before it is published.
#[wasm_bindgen]
pub fn rig_catalog_bundle(request: &str) -> Result<String, JsValue> {
    deck_space::rig::assign::catalog_bundle_json(request).map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

/// deck-story `level::Level::parse` (#1126): what a story level address names (`network` · `toon:<t>` ·
/// `season:<t>/<n>` · `chapter:<t>[/<s>]/<n>[/g<g>[/s<s>]]`, spore-network `Level.address`), as JSON
/// `{ kind, toon?, season?, chapter?, group?, slice? }` – null where the text is no level. The one parser: no
/// regex in a page splits it.
#[wasm_bindgen]
pub fn story_level_parse(address: &str) -> Option<String> {
    deck_space::level::Level::parse(address).ok().map(|level| level.to_json().to_string())
}

/// deck-story `level::Level::of_json` + `Display`: the level the fields name written as its address; throws why
/// the fields name no level.
#[wasm_bindgen]
pub fn story_level_address(level: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let v: serde_json::Value = serde_json::from_str(level).map_err(|e| e.to_string())?;
        Ok(deck_space::level::Level::of_json(&v)?.to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// The one content-language list and its default (deck-story `script`, generated from server/schema/tables/
/// languages.json) – the same values the TS `Language` enum carries. JSON `{ languages, default }`.
#[wasm_bindgen]
pub fn script_languages() -> String {
    json(&serde_json::json!({ "languages": deck_space::script::LANGUAGES, "default": deck_space::script::DEFAULT_SOURCE_LANGUAGE }))
}

/// deck-story `script::is_language`: `code` is a content language (of the list) – a region like `en-US` or an unknown
/// code stays a stored locale, not a toon's language.
#[wasm_bindgen]
pub fn script_is_language(code: &str) -> bool {
    deck_space::script::is_language(code)
}

/// deck-story `script::toon_languages`: `request` = the index entry's fields as JSON – `{ sourceLanguage?, languages?,
/// titleLocales?, i18nLocales? }`, the locale maps' keys handed over as ordered lists (a stored order is kept, never
/// sorted) – the answer `{ source, languages }`. Only codes in the content-language list count.
#[wasm_bindgen]
pub fn script_toon_languages(request: &str) -> Result<String, JsValue> {
    let result = (|| -> Result<String, String> {
        let entry: serde_json::Value = serde_json::from_str(request).map_err(|why| why.to_string())?;
        let list = |name: &str| -> Vec<String> {
            entry.get(name).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|l| l.as_str().map(String::from)).collect()).unwrap_or_default()
        };
        let (source, languages) = deck_space::script::toon_languages(entry.get("sourceLanguage").and_then(|v| v.as_str()), &list("languages"), &list("titleLocales"), &list("i18nLocales"));
        serde_json::to_string(&serde_json::json!({ "source": source, "languages": languages })).map_err(|why| why.to_string())
    })();
    result.map_err(|why| JsValue::from_str(&why))
}

/// deck-story `script::locale_chain`: the locales to try – served, source, the toon's languages, no repeats.
#[wasm_bindgen]
pub fn script_locale_chain(served: Option<String>, source: &str, languages: Vec<String>) -> Vec<String> {
    deck_space::script::locale_chain(served.as_deref(), source, &languages)
}

/// deck-story `script::script_outline`: the chapters, scenes and songs of a screenplay (the screenplay editor's rules;
/// `chapter` = a chapter's own script, whose scenes count from the first line) as JSON, actual scene numbers kept.
#[wasm_bindgen]
pub fn script_outline(text: &str, chapter: bool) -> String {
    json(&deck_space::script::script_outline(text, chapter))
}

/// deck-story `script::scene_text`: scene `number`'s block of the script, null when the outline has no such scene.
#[wasm_bindgen]
pub fn script_scene_text(text: &str, chapter: bool, number: u32) -> Option<String> {
    deck_space::script::scene_text(text, &deck_space::script::script_outline(text, chapter), number).map(String::from)
}

/// deck-story `script::is_script_kind`: `season-script` / `chapter-script` only.
#[wasm_bindgen]
pub fn script_kind(kind: &str) -> bool {
    deck_space::script::is_script_kind(kind)
}

/// deck-story `script::chapter_script_entities`: where a chapter's screenplay is, in the order to try.
#[wasm_bindgen]
pub fn script_chapter_entities(toon: &str, chapter: u32, season: Option<u32>) -> Vec<String> {
    deck_space::script::chapter_script_entities(toon, chapter, season)
}

/// deck-story `script::with_toon_languages`: `source` first, then the rest of `languages` as written (codes kept, no
/// repeats) – the stored `languages` list's calculation.
#[wasm_bindgen]
pub fn script_with_toon_languages(source: &str, languages: Vec<String>) -> Vec<String> {
    deck_space::script::with_toon_languages(source, &languages)
}

/// deck-story `script::with_toon_languages_entry` (@scutoons/content `withToonLanguages`): `request` = `{ entry,
/// source, languages }` as JSON – the answer is the entry copy carrying `sourceLanguage` and the ordered `languages`
/// list, every other field kept (object key order is stored data, never sorted).
#[wasm_bindgen]
pub fn script_with_toon_languages_entry(request: &str) -> Result<String, JsValue> {
    let result = (|| -> Result<String, String> {
        let request = deck_space::json::Json::parse(request)?;
        let entry = request.get("entry").cloned().unwrap_or(deck_space::json::Json::Null);
        let source = request.get("source").and_then(|v| v.as_str()).unwrap_or_default();
        let languages = request.get("languages").map(|v| v.strings()).unwrap_or_default();
        Ok(deck_space::script::with_toon_languages_entry(&entry, source, &languages).to_string())
    })();
    result.map_err(|why| JsValue::from_str(&why))
}

/// deck-story `script::script_keys`: the entity's per-locale keys (`<reference>:<locale>`).
#[wasm_bindgen]
pub fn script_keys(reference: &str, locales: Vec<String>) -> Vec<String> {
    deck_space::script::script_keys(reference, &locales)
}

/// deck-story `script::parse_season_script`: `season-script:<toon>:<season>` → `[toon, season]`, null otherwise (a
/// locale-qualified key is no reference).
#[wasm_bindgen]
pub fn script_season_reference(reference: &str) -> Option<String> {
    deck_space::script::parse_season_script(reference).map(|(toon, season)| json(&serde_json::json!([toon, season])))
}

/// deck-core `units` for the web kit's unit-switch field (@scutoons/ui `UnitField`): `refs` is `Refs::from_wire`'s
/// `[fps, bpm, per_bar, pixels, metres, web, em]`, NaN = not known. The ids of `dimension`'s units it can be read in.
#[wasm_bindgen]
pub fn units_offered(dimension: &str, refs: &[f64]) -> Vec<String> {
    use deck_core::units::{Dimension, Refs};
    Dimension::of_id(dimension).map_or_else(Vec::new, |d| d.offered(&Refs::from_wire(refs)).iter().map(|u| u.id().to_string()).collect())
}

/// `v` from the unit `from` into `to` (ids); NaN when it cannot be
#[wasm_bindgen]
pub fn units_convert(v: f64, from: &str, to: &str, refs: &[f64]) -> f64 {
    use deck_core::units::{convert, Refs, Unit};
    Unit::of_id(from).zip(Unit::of_id(to)).and_then(|(a, b)| convert(v, a, b, &Refs::from_wire(refs))).unwrap_or(f64::NAN)
}

/// the unit a value is shown in: `chosen` (an id, may be empty) if it can be offered, else `fallback`'s dimension's
#[wasm_bindgen]
pub fn units_pick(chosen: &str, fallback: &str, refs: &[f64]) -> String {
    use deck_core::units::{pick, Refs, Unit};
    Unit::of_id(fallback).map_or_else(String::new, |f| pick(Unit::of_id(chosen), f, &Refs::from_wire(refs)).id().to_string())
}

/// `v` in `unit` as a person reads it ("12 px"), its number alone (`number`), its word, on its steps (`round`)
#[wasm_bindgen]
pub fn units_show(v: f64, unit: &str) -> String {
    deck_core::units::Unit::of_id(unit).map_or_else(|| v.to_string(), |u| deck_core::units::show(v, u))
}

#[wasm_bindgen]
pub fn units_number(v: f64, unit: &str) -> String {
    deck_core::units::Unit::of_id(unit).map_or_else(|| v.to_string(), |u| deck_core::units::number(v, u))
}

#[wasm_bindgen]
pub fn units_word(unit: &str) -> String {
    deck_core::units::Unit::of_id(unit).map_or("", |u| u.word()).to_string()
}

#[wasm_bindgen]
pub fn units_decimals(unit: &str) -> u32 {
    deck_core::units::Unit::of_id(unit).map_or(2, |u| u.decimals() as u32)
}

#[wasm_bindgen]
pub fn units_step(unit: &str) -> f64 {
    deck_core::units::Unit::of_id(unit).map_or(1.0, |u| u.step())
}

#[wasm_bindgen]
pub fn units_round(v: f64, unit: &str) -> f64 {
    deck_core::units::Unit::of_id(unit).map_or(v, |u| u.round(v))
}

/// a typed value in `unit` (or a unit of its dimension it names): `[value, unit id]`, empty when it is no value
#[wasm_bindgen]
pub fn units_parse(text: &str, unit: &str) -> Vec<String> {
    use deck_core::units::{parse, Unit};
    Unit::of_id(unit).and_then(|u| parse(text, u)).map_or_else(Vec::new, |(v, u)| vec![v.to_string(), u.id().to_string()])
}

/// deck-core `places::chapter_labels`: a chapter document (JSON) → the ids of the webtoon scenes its webtoon reads, in order, each once
#[wasm_bindgen]
pub fn jump_labels(chapter: &str) -> Result<Vec<String>, JsValue> {
    let c: serde_json::Value = serde_json::from_str(chapter).map_err(err)?;
    Ok(deck_core::places::chapter_labels(&c))
}

/// deck-core `history` for the creator's History (#687): `versions` = `[{ id, author, at_ms, message }]` → its steps as JSON
#[wasm_bindgen]
pub fn history_steps(versions: &str) -> Result<String, JsValue> {
    let v: Vec<deck_core::history::Saved> = serde_json::from_str(versions).map_err(err)?;
    Ok(json(&deck_core::history::steps(&v)))
}

/// what changed between two documents, in words (deck-core `history::describe`) as JSON
#[wasm_bindgen]
pub fn history_describe(before: &str, after: &str) -> Result<String, JsValue> {
    let (a, b): (serde_json::Value, serde_json::Value) = (serde_json::from_str(before).map_err(err)?, serde_json::from_str(after).map_err(err)?);
    Ok(json(&deck_core::history::describe(&a, &b)))
}

/// the change `before` → `after` undone on `current` (deck-core `history::revert`): `{ doc, applied, kept }` as JSON
#[wasm_bindgen]
pub fn history_revert(before: &str, after: &str, current: &str) -> Result<String, JsValue> {
    let parse = |s: &str| serde_json::from_str::<serde_json::Value>(s).map_err(err);
    Ok(json(&deck_core::history::revert(&parse(before)?, &parse(after)?, &parse(current)?)))
}

/// the prompt's numbers for going back to version `point` (deck-core `history::back_to`) as JSON
#[wasm_bindgen]
pub fn history_back_to(versions: &str, point: f64, me: &str) -> Result<String, JsValue> {
    let v: Vec<deck_core::history::Saved> = serde_json::from_str(versions).map_err(err)?;
    Ok(json(&deck_core::history::back_to(&v, point as i64, me)))
}

/// #1186: the driver's seam on a story slot's canvas (deck-spores `results::story::driver`): `chapter` = the chapter
/// document, `address` its key (`chapter:<toon>:<n>`), `request` one driver request (`{ "op": "view", … }`). A read
/// answers with its view, a write with `{ changed, doc, … }` – the caller saves `doc` as a new draft. JSON in and out.
#[wasm_bindgen]
pub fn story_canvas(chapter: &str, address: &str, request: &str) -> Result<String, JsValue> {
    let mut doc: serde_json::Value = serde_json::from_str(chapter).map_err(err)?;
    let request = serde_json::from_str(request).map_err(err)?;
    let answer = deck_spores::results::story::driver::request(&mut doc, address, request).map_err(|why| JsValue::from_str(&why))?;
    Ok(json(&answer))
}

/// #412: a bundle's face (deck-space `Rig::describe`): its tracks and what a code rig's policy owns of them, as JSON – the
/// Assignment tab marks the rows from it.
#[wasm_bindgen]
pub fn rig_face(bundle: &str) -> Result<String, JsValue> {
    deck_space::rig::face::face_json(bundle).map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

/// #412: a rig's policy template (deck-space `rig_policy_template`): `request` = `{ module, rig, instruments, presets }` as
/// JSON (the rig document and the catalog's documents), the answer `{ "lib.rs": … }` – the first files of `module:<module>`.
#[wasm_bindgen]
pub fn rig_policy_template(request: &str) -> Result<String, JsValue> {
    deck_space::rig::template::template_json(request).map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

/// #425: the instrument that wraps one module (`{ module: <the catalog's module document> }` as JSON → the instrument
/// document as JSON) – the rig page's "start from existing modules" adds it to the catalog and a track of it to the rig;
/// throws why a module cannot be one (no descriptor yet, no audio output).
#[wasm_bindgen]
pub fn rig_module_instrument(request: &str) -> Result<String, JsValue> {
    deck_space::rig::assign::module_instrument_json(request).map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

/// a .glb's images as the browser decoded them (`encoded_images`): [index, width, height, RGBA8, …] by glTF index
fn decoded_images(images: js_sys::Array) -> HashMap<usize, image::RgbaImage> {
    let mut decoded = HashMap::new();
    let items: Vec<JsValue> = images.iter().collect();
    for c in items.chunks_exact(4) {
        let (Some(i), Some(w), Some(h)) = (c[0].as_f64(), c[1].as_f64(), c[2].as_f64()) else { continue };
        let px = js_sys::Uint8Array::new(&c[3]).to_vec();
        if let Some(img) = image::RgbaImage::from_raw(w as u32, h as u32, px) {
            decoded.insert(i as usize, img);
        }
    }
    decoded
}

/// a set's .glb and its images as the browser decoded them (`encoded_images`) into the space
pub(crate) fn set_from_page(space: &mut Space, glb_bytes: &[u8], images: js_sys::Array) -> Result<(), JsValue> {
    let mut decoded = decoded_images(images);
    let (max, hide) = space.set_options();
    let hide = hide.to_vec();
    let model = glb::parse_with(glb_bytes, max, &hide, &mut |i, _| decoded.remove(&i).ok_or_else(|| anyhow::anyhow!("not decoded by the browser")));
    let ok = model.is_ok();
    space.set_arrived(model);
    if ok {
        Ok(())
    } else {
        Err(err(&space.set_status))
    }
}

/// the pictures the stage asks for (the heads' portraits, #495 the cards' full views and item pictures), `ASK` values
/// each: slot, then where scene-content holds it – the entry's kind (`characters`, `items`), its id, the field, the
/// mood ("" = the field is the file); a media picture's kind is "" and its id its path; a character without art is asked
/// as the default character (the space's `drawn_as`) – so the page only looks up and fetches what the core named
pub(crate) fn portrait_asks(space: &mut Space) -> js_sys::Array {
    let out = js_sys::Array::new();
    for (slot, p) in space.portraits.requests() {
        let id = if p.kind == "characters" { space.drawn_as(&p.id) } else { &p.id };
        out.push(&JsValue::from(slot as u32));
        out.push(&JsValue::from_str(if p.kind == deck_space::cast::MEDIA { "" } else { p.kind }));
        out.push(&JsValue::from_str(id));
        out.push(&JsValue::from_str(p.field()));
        out.push(&JsValue::from_str(&p.mood));
    }
    out
}

/// the values of one ask in `portrait_asks`
pub(crate) const ASK: usize = 5;

/// the cast's 3D models the stage asks for, `FIGURE_ASK` values each: slot, then where scene-content holds the file – the
/// kind (`characters`), the character whose model it is (`drawn_as`), the field (`model`), the field of its idle (`idle`,
/// #817: a library animation, when the entry names one); a rig's body: kind "", its model's CDN path, no fields
pub(crate) fn figure_asks(space: &mut Space) -> js_sys::Array {
    let out = js_sys::Array::new();
    for (slot, file) in space.figures.requests() {
        let entry = !file.kind().is_empty();
        out.push(&JsValue::from(slot as u32));
        out.push(&JsValue::from_str(file.kind()));
        out.push(&JsValue::from_str(file.id()));
        out.push(&JsValue::from_str(if entry { "model" } else { "" }));
        out.push(&JsValue::from_str(if entry { "idle" } else { "" }));
    }
    out
}

/// the values of one ask in `figure_asks`
pub(crate) const FIGURE_ASK: usize = 5;

/// a figure's .glb and its images as the browser decoded them (`encoded_images`) into its slot, with its idle's .glb
pub(crate) fn figure_from_page(space: &mut Space, slot: usize, glb_bytes: &[u8], images: js_sys::Array, idle: Option<&[u8]>) {
    let mut decoded = decoded_images(images);
    let figure = deck_space::space::figure::read(glb_bytes, idle, &mut |i, _| decoded.remove(&i).ok_or_else(|| anyhow::anyhow!("not decoded by the browser")));
    if let Err(e) = &figure {
        web_sys::console::warn_1(&JsValue::from_str(&format!("figure: {e:#} – the member keeps its being")));
    }
    space.figures.deliver(slot, figure.map_err(|e| format!("{e:#}")));
}

/// a set that does not come does not hold the splash longer than this (s)
pub(crate) const SPLASH_AT_MOST: f32 = 5.0;

/// A canvas' GPU, as `SpaceView` and `SceneView` draw on it.
struct CanvasGpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    alpha: wgpu::CompositeAlphaMode,
    backend: &'static str,
    /// the adapter's name (a browser's WebGPU often gives none: privacy)
    name: String,
}

/// `prefer`: "auto" (WebGPU if the browser has an adapter, else WebGL2) or "webgl2".
async fn open_canvas(canvas: web_sys::HtmlCanvasElement, prefer: &str) -> Result<CanvasGpu, JsValue> {
    let backends = if prefer == "webgl2" { wgpu::Backends::GL } else { wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL };
    let instance = wgpu::util::new_instance_with_webgpu_detection(wgpu::InstanceDescriptor { backends, ..wgpu::InstanceDescriptor::new_without_display_handle() }).await;
    let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(err)?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
            apply_limit_buckets: false,
        })
        .await
        .map_err(err)?;
    let info = adapter.get_info();
    let backend = match info.backend {
        wgpu::Backend::BrowserWebGpu => "webgpu",
        wgpu::Backend::Gl => "webgl2",
        _ => "other",
    };
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("space-web"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
        })
        .await
        .map_err(err)?;
    let caps = surface.get_capabilities(&adapter);
    let first = *caps.formats.first().ok_or_else(|| err("the canvas offers no format"))?;
    // the space's shaders write display values (the stage's offscreen target is Rgba8Unorm): a non-sRGB surface –
    // BGRA8Unorm on Chrome's WebGPU, RGBA8Unorm on WebGL2; the post stack's textures take the same format (#277)
    let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(first);
    Ok(CanvasGpu { surface, device, queue, format, alpha: caps.alpha_modes[0], backend, name: info.name })
}

#[wasm_bindgen]
pub struct SpaceView {
    space: Space,
    graph: Graph,
    page: Page,
    /// the audio outputs' peaks the page writes (the hoses' bubbles)
    meters: Vec<Vec<f32>>,
    beat: tempo::Now,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// the renderer every deck draws with (deck-space `stage`, #463)
    stage: Stage,
    /// the splash until the set is there, at most `SPLASH_AT_MOST` seconds
    fade: Fade,
    cover: bool,
    age: f32,
    backend: String,
    adapter: String,
    /// #220: the canvas (its size = the render size), the display size the page gives, the governor
    canvas: web_sys::HtmlCanvasElement,
    display: (u32, u32),
    governor: Governor,
    presets: Presets,
    gpu_class: Gpu,
    /// the engine's build is not drawn on the picture (the page shows it in a menu of its own)
    label_hidden: bool,
}

#[wasm_bindgen]
impl SpaceView {
    /// The view on `canvas` (its size in device pixels is the canvas' width / height): the being of `deck_graph` (a
    /// `deck.graph` as JSON) with the page's starting `values` (JSON: path → value). `prefer`: "auto" (WebGPU if the
    /// browser has an adapter, else WebGL2) or "webgl2". A canvas that once had a WebGPU context can't give WebGL2 –
    /// the page retries on a fresh canvas with "webgl2" if this fails.
    pub async fn create(canvas: web_sys::HtmlCanvasElement, deck_graph: String, values: String, prefer: String) -> Result<SpaceView, JsValue> {
        let display = (canvas.width().max(1), canvas.height().max(1));
        let element = canvas.clone();
        let CanvasGpu { surface, device, queue, format, alpha, backend, name } = open_canvas(canvas, &prefer).await?;
        let gpu = if backend == "webgpu" { Gpu::WebGpu } else { Gpu::WebGl2 };
        let presets = Presets::default();
        let mut governor = Governor::with(&presets, gpu);
        governor.set_display(display.0, display.1);
        let (w, h) = governor.render_size();
        element.set_width(w);
        element.set_height(h);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: w,
            height: h,
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: alpha,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        let (graph, look) = being_of(&deck_graph, &values).map_err(err)?;
        let node = graph.first(Kind::Space).ok_or_else(|| err("the deck's graph has no space node"))?;
        let mut stage = Stage::new(&device, &queue, format, (w, h), 1.0, 1.0, false).await.map_err(err)?;
        stage.set_host_quality(*governor.rung());
        stage.load(&device, format, &graph, Vec::new()).await.map_err(err)?;
        let mut space = Space::new(&graph, node, &look, std::path::Path::new(""), Portraits::manual());
        space.fit_screen(w as f32, h as f32);
        let page = Page { mirror: mirror_of(&graph), turned: Vec::new() };
        let meters = graph.nodes.iter().map(|n| vec![0.0; n.kind.outputs().len()]).collect();
        // a browser's WebGPU adapter often has no name (privacy): the backend alone then
        let adapter = if name.is_empty() { backend.to_string() } else { format!("{name} ({backend})") };
        Ok(SpaceView { space, graph, page, meters, beat: tempo::Now::default(), surface, device, queue, config, stage, fade: Fade { alpha: 1.0 }, cover: true, age: 0.0, backend: backend.into(), adapter, canvas: element, display, governor, presets, gpu_class: gpu, label_hidden: false })
    }

    /// no set is coming: the splash goes
    pub fn uncover(&mut self) {
        self.cover = false;
    }

    /// "webgpu" or "webgl2"
    pub fn backend(&self) -> String {
        self.backend.clone()
    }

    /// the adapter's name and backend (the page's status line)
    pub fn adapter(&self) -> String {
        self.adapter.clone()
    }

    /// hide the build label the stage draws in its corner (the page shows `build()` itself); drawn by default
    pub fn set_label_hidden(&mut self, hidden: bool) {
        self.label_hidden = hidden;
    }

    /// the engine's build (`0.1.0.r…`), the string the label draws
    pub fn build(&self) -> String {
        deck_space::BUILD.to_string()
    }

    /// the display's new size in device pixels (the canvas' box × the page's pixel ratio); the canvas itself gets the
    /// quality rung's render size
    pub fn resize(&mut self, w: u32, h: u32) {
        self.display = (w.max(1), h.max(1));
        self.fit();
    }

    /// the canvas, the surface, the camera and the GPU's targets at the render size (only when it changed)
    fn fit(&mut self) {
        self.governor.set_display(self.display.0, self.display.1);
        let (w, h) = self.governor.render_size();
        self.stage.set_host_quality(*self.governor.rung());
        if (w, h) == (self.config.width, self.config.height) {
            return;
        }
        self.canvas.set_width(w);
        self.canvas.set_height(h);
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.space.fit_screen(w as f32, h as f32);
        self.stage.resize(&self.device, (w, h));
    }

    /// Another being (the character switcher): a new `deck.graph` and the page's values now; the set and the camera
    /// stay. Its portraits are asked for anew (`portrait_requests`).
    pub fn set_being(&mut self, deck_graph: String, values: String) -> Result<(), JsValue> {
        let (graph, look) = being_of(&deck_graph, &values).map_err(err)?;
        self.space.replace_being(&graph, &look);
        if let Some(node) = graph.first(Kind::Space) {
            self.stage.set_space_node(&self.device, node);
        }
        self.page = Page { mirror: mirror_of(&graph), turned: Vec::new() };
        self.meters = graph.nodes.iter().map(|n| vec![0.0; n.kind.outputs().len()]).collect();
        self.graph = graph;
        Ok(())
    }

    /// One of the page's values (a `node.port` path it streams: an input, a control output, an audio output's peak,
    /// `node.shape`); false = the being has no such path.
    pub fn set(&mut self, path: &str, value: f32) -> bool {
        match values::resolve(&self.graph, path) {
            Some(ValuePath::Output(n, k)) if self.graph.nodes[n].kind.outputs()[k].ty == deck_space::graph::PortType::Audio => {
                self.meters[n][k] = value;
                true
            }
            Some(_) => self.page.mirror.apply(&self.graph, path, &[value]),
            None => false,
        }
    }

    /// A linked input's base – the page's own value under its modulation (#188: the knob turns it, `changes` hands it
    /// back); false = the being has no such linked input.
    pub fn set_base(&mut self, path: &str, value: f32) -> bool {
        match values::resolve(&self.graph, path) {
            Some(ValuePath::Input(n, k)) => self.page.mirror.set_base(n, k, value),
            _ => false,
        }
    }

    /// The output limiter's gain reduction (dB, the deepest since the last call – live-core's analysis frame): the
    /// head's red flush (#188). Call it once a frame before `frame`.
    pub fn set_strain(&mut self, reduction_db: f32, dt: f32) {
        self.space.being.strain(dt.clamp(0.0, 0.1), reduction_db);
    }

    /// The head's mood (the deck's – `DeckState`'s ladder); an unknown one leaves the head as it is.
    pub fn set_mood(&mut self, mood: &str) {
        if let Some(i) = self.space.being.moods.iter().position(|m| m == mood) {
            self.space.being.head.fixed = Some(i);
        }
    }

    /// the core's tempo clock as its last frame left it – bpm, the beat (counted from the start) heard at the page's
    /// `heard_ms`, beats per bar, running – drawn at the page's `now_ms` (the beat between two clock frames, #387)
    pub fn set_beat(&mut self, bpm: f64, beat: f64, heard_ms: f64, now_ms: f64, per_bar: u32, running: bool) {
        let per_bar = per_bar.max(1);
        let beat = deck_core::tempo::beat_after(beat, bpm, running, (now_ms - heard_ms) * 1e-3);
        self.beat = tempo::Now { bpm, pos: tempo::position(beat, per_bar), per_bar, running };
    }

    /// What the being's hand turned since the last call (a drag, a double click's ease back): JSON, path → value.
    pub fn changes(&mut self) -> String {
        if self.page.turned.is_empty() {
            return String::new();
        }
        let mut out = serde_json::Map::new();
        for p in std::mem::take(&mut self.page.turned) {
            let v = match p {
                ValuePath::Input(n, k) => self.page.mirror.base(n, k).unwrap_or_else(|| self.page.mirror.raw_input(n, k)),
                ValuePath::Shape(n) => Values::lfo_shape(&self.page.mirror, n).unwrap_or(0) as f32,
                ValuePath::Output(..) => continue,
            };
            out.insert(values::path_name(&self.graph, p), serde_json::Value::from(v as f64));
        }
        serde_json::Value::Object(out).to_string()
    }

    /// One frame: `dt` since the last (s), `time` the page's clock (s). Updates the being and draws.
    pub fn frame(&mut self, dt: f32, time: f32) -> Result<(), JsValue> {
        let meters = &self.meters;
        let meter = |n: usize, p: usize| meters.get(n).and_then(|m| m.get(p)).copied().unwrap_or(0.0);
        self.space.update(dt.clamp(0.0, 0.1), time, &mut self.page, &self.beat, &meter);
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            other => return Err(err(format!("the canvas's surface: {other:?}"))),
        };
        let view = frame.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        self.age += dt;
        self.fade.step(self.cover && self.age < SPLASH_AT_MOST, dt);
        let tick = Tick { graph: &self.graph, input: &|_, _, d| d, tempo: &self.beat, time, dt };
        self.stage.frame(&self.device, &self.queue, &mut enc, &view, &tick, &Over { hud: None, splash: (self.fade.alpha, false), label_centred: true, label_hidden: self.label_hidden, hud_at: None }, Some(&mut self.space));
        self.queue.submit([enc.finish()]);
        self.queue.present(frame);
        Ok(())
    }

    /// #220: one frame's interval for the governor – `now` the page's monotonic clock (s), `dt_ms` since the last
    /// frame (unclamped: a long stall is a hitch, not load), `glitches` the audio's running dropout count. A step
    /// resizes the canvas; returns whether the quality changed.
    pub fn govern(&mut self, now: f64, dt_ms: f32, glitches: u32) -> bool {
        let changed = self.governor.frame(now, dt_ms, glitches as u64);
        if changed {
            self.fit();
        }
        changed
    }

    /// #220: the quality now, for the panel – JSON { level, ceiling, auto, scale, frame, fps, width, height }
    pub fn quality(&self) -> String {
        let r = self.governor.report();
        serde_json::json!({
            "level": r.level.name(),
            "ceiling": r.ceiling.name(),
            "auto": r.auto,
            "scale": r.scale,
            "frame": (r.frame_ms * 10.0).round() / 10.0,
            "fps": self.governor.rung().fps,
            "width": self.config.width,
            "height": self.config.height,
        })
        .to_string()
    }

    /// #220: the preset's frame rate cap – draw now, `since_ms` after the last drawn frame? (false: skip this one)
    pub fn due(&self, since_ms: f32) -> bool {
        self.governor.due(since_ms)
    }

    /// #220: the presets as the stage's quality file (TOML) – the sheet's "Copy as text"
    pub fn presets_text(&self) -> String {
        self.presets.to_text()
    }

    /// #220: the presets as JSON (the settings sheet's table)
    pub fn presets_json(&self) -> String {
        serde_json::to_string(&self.presets).unwrap_or_default()
    }

    /// #375: the option lists the settings offer – levels (id, label), fps caps, scales, heights, pixel ratios, the
    /// lights and size limits – JSON, deck-space's `quality::options_json`; the page lists exactly these
    pub fn options_json(&self) -> String {
        deck_space::quality::options_json()
    }

    /// #220: presets from TOML (the stage's file, or only what it changes) – "" or why not (they stay as they were)
    pub fn set_presets(&mut self, text: &str) -> String {
        match Presets::parse(text) {
            Ok(p) => self.use_presets(p),
            Err(e) => e,
        }
    }

    /// #220: presets from the sheet's JSON – "" or why not
    pub fn set_presets_json(&mut self, json: &str) -> String {
        match serde_json::from_str::<Presets>(json) {
            // through the text: the same clamping as the file
            Ok(p) => self.set_presets(&p.to_text()),
            Err(e) => e.to_string(),
        }
    }

    fn use_presets(&mut self, p: Presets) -> String {
        self.presets = p;
        self.governor.set_presets(&self.presets, self.gpu_class);
        self.fit();
        String::new()
    }

    /// #220: the presets' device pixels per CSS pixel at most (0 = none: the page's own cap)
    pub fn pixel_ratio(&self) -> f32 {
        self.presets.pixel_ratio.unwrap_or(0.0)
    }

    /// #220: the `deck.quality` to send now (JSON), or "" – at once on a change, else at most every 2 s
    pub fn quality_report(&mut self, now: f64) -> String {
        self.governor.report_due(now).map(|r| serde_json::to_string(&r.wire()).unwrap_or_default()).unwrap_or_default()
    }

    /// #220: the panel's choice – a level ("low" … "ultra"; another word keeps the level) and whether the governor
    /// steps below it
    pub fn set_quality(&mut self, level: &str, auto: bool) {
        if let Some(l) = Level::parse(level) {
            self.presets.level = Some(l);
            if l != self.governor.ceiling() {
                self.governor.set_level(l);
            }
        }
        self.presets.auto = auto;
        if auto != self.governor.auto() {
            self.governor.set_auto(auto);
        }
        self.fit();
    }

    /// The set's .glb images still encoded, for the browser to decode: [index, bytes, index, bytes …]
    pub fn encoded_images(glb_bytes: &[u8]) -> Result<js_sys::Array, JsValue> {
        let out = js_sys::Array::new();
        for (i, bytes) in glb::encoded_images(glb_bytes).map_err(err)? {
            out.push(&JsValue::from(i as u32));
            out.push(&js_sys::Uint8Array::from(bytes.as_slice()));
        }
        Ok(out)
    }

    /// The set has arrived: its .glb and its images decoded by the browser – `images` = [index, width, height, RGBA
    /// bytes, …] (an image the browser couldn't decode is left out: it draws untextured grey).
    pub fn give_set(&mut self, glb_bytes: &[u8], images: js_sys::Array) -> Result<(), JsValue> {
        self.cover = false;
        set_from_page(&mut self.space, glb_bytes, images)
    }

    /// The pictures the stage asks for: [slot, kind, id, field, mood, …] (`portrait_asks`) – the page fetches and decodes
    /// each and answers with `give_portrait` (or `no_portrait`).
    pub fn portrait_requests(&mut self) -> js_sys::Array {
        portrait_asks(&mut self.space)
    }

    /// a portrait sprite decoded by the browser (RGBA8)
    pub fn give_portrait(&mut self, slot: u32, width: u32, height: u32, rgba: Vec<u8>) {
        let img = image::RgbaImage::from_raw(width, height, rgba).ok_or_else(|| "a sprite of the wrong size".to_string());
        self.space.portraits.deliver(slot as usize, img);
    }

    /// a portrait the page couldn't get (the head shows the nearest mood it has)
    pub fn no_portrait(&mut self, slot: u32, why: String) {
        self.space.portraits.deliver(slot as usize, Err(why));
    }

    // ── input: the stage's own picking, drag, double click ──

    /// the pointer at device pixel x, y (a mouse or a pen)
    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.space.pointer_moved(x, y, &mut self.page);
    }

    pub fn pointer_down(&mut self) {
        self.space.press();
    }

    pub fn pointer_up(&mut self) {
        self.space.release();
    }

    pub fn pointer_leave(&mut self) {
        self.space.pointer_left();
    }

    /// a finger (the page's pointer event with its `pointerId`): `phase` 0 = down, 1 = moved, 2 = up – the first drives
    /// the pointer with a bigger reach than the mouse, two pinch the camera (deck-space gesture.rs)
    pub fn pointers(&mut self, id: u32, phase: u32, x: f32, y: f32) {
        self.space.pointers(id as u64, Touch::from_code(phase), x, y, &mut self.page);
    }

    /// zoom in (+) or out (−) by wheel steps (a wheel notch is 1)
    pub fn zoom(&mut self, steps: f32) {
        self.space.camera.zoom(steps);
    }

    /// the camera back home
    pub fn home(&mut self) {
        self.space.camera.reset();
    }

    /// the CSS cursor for where the pointer is
    pub fn cursor(&self) -> String {
        match self.space.cursor() {
            Cursor::Default => "default",
            Cursor::Grab => "grab",
            Cursor::Grabbing => "grabbing",
            Cursor::Locked => "not-allowed",
        }
        .into()
    }

    /// the stage HUD's line: the hovered button (its value – a linked one's base – and source), else the set's state
    pub fn hud_line(&self) -> String {
        self.space.hud_line(&self.graph)
    }

    /// the head's mood now
    pub fn mood(&self) -> String {
        self.space.being.moods.get(self.space.being.head.mood).cloned().unwrap_or_default()
    }

    /// #209: the selection a tap made since the last call – `""` (empty space: deselected), `being`, `knob:node.port` –
    /// or undefined (no tap)
    pub fn take_tap(&mut self) -> Option<String> {
        self.space.take_tap().map(|_| self.space.selection_name())
    }

    /// #209: select by name (`""`, `being`, `knob:node.port` – the page's knob tapped): the being rings it
    pub fn select(&mut self, name: &str) {
        self.space.select_named(name);
    }
}

/// #209: the deck's controls – what the hands drive (deck-space `controls`: the selection → the two sticks, MIDI learn,
/// the mappings as text for a preset; #369: the knobs' value ↔ 0..1, a drag's and a key's turn, the gamepad, the panel's
/// line). No GPU: the page has it even when the 3D can't start.
#[wasm_bindgen]
pub struct DeckControls {
    c: Controls,
    /// the last MIDI message's 0..1 and whether it learned
    value: f32,
    learned: bool,
}

#[wasm_bindgen]
impl DeckControls {
    /// no knobs yet: `set_deck` hands them in
    #[wasm_bindgen(constructor)]
    pub fn new() -> DeckControls {
        DeckControls { c: Controls::new::<&str>(&[]), value: 0.0, learned: false }
    }

    /// Another deck's knobs – `DeckState.sliders` as it answered (JSON: `[{path, min, max, value, log, label}]`: a rig's, or
    /// the deck's own scene's again) – and the being's stick pairs on them (#191): `sticks` = x, y of the left stick then x,
    /// y of the right ("" = no axis); fewer than four = the defaults. Throws on sliders that are no such JSON.
    pub fn set_deck(&mut self, sliders: &str, sticks: Vec<String>) -> Result<(), JsValue> {
        let knobs: Vec<deck_space::deck::Slider> = serde_json::from_str(sliders).map_err(|e| JsValue::from_str(&format!("the sliders: {e}")))?;
        let s = |i: usize| sticks.get(i).map_or("", String::as_str);
        let pairs = (sticks.len() >= 4).then(|| [[s(0), s(1)], [s(2), s(3)]]);
        self.c.set_knobs(&knobs, pairs);
        Ok(())
    }

    /// #369: where `value` sits on knob `path`'s range, 0..1 on its curve (NaN: the knob's default; no such knob: 0)
    pub fn norm(&self, path: &str, value: f32) -> f32 {
        self.c.norm(path, value)
    }

    /// #369: knob `path`'s value at `t` (0..1); undefined: no such knob
    pub fn value_at(&self, path: &str, t: f32) -> Option<f32> {
        self.c.value(path, t)
    }

    /// #369: a knob dragged by `dy` (screen y: up = more) from its value `start` – `travel` turns it end to end, `fine` a
    /// tenth as fast: its value (undefined: no such knob)
    pub fn turn(&self, path: &str, start: f32, dy: f32, travel: f32, fine: bool) -> Option<f32> {
        self.c.turn(path, start, dy, travel, fine)
    }

    /// #369: a key (the DOM's `key`) on a knob at `value`: its new value (undefined: no such knob, or a key that doesn't turn it)
    pub fn step(&self, path: &str, value: f32, key: &str, fine: bool) -> Option<f32> {
        self.c.step(path, value, key, fine)
    }

    /// #228, #369: one poll of the first connected gamepad (the standard mapping's axes, its buttons pressed = non-zero;
    /// empty = no pad) – what the page does, four numbers an event: `[kind, side, dx, dy]`, kind 0 a stick down · 1 its
    /// deflection (y up) · 2 up · 3 the selection moved on (already: `selection`)
    pub fn pad(&mut self, axes: Vec<f32>, buttons: Vec<u8>) -> Vec<f32> {
        let mut pressed = [false; 16];
        for (p, b) in pressed.iter_mut().zip(&buttons) {
            *p = *b != 0;
        }
        self.c.pad(&axes, &pressed[..buttons.len().min(16)]).iter().flat_map(|e| e.code()).collect()
    }

    /// #209, #369: what the sticks drive in one line – `being` / `master` in the page's language
    pub fn selection_line(&self, being: &str, master: &str) -> String {
        self.c.selection_line(being, master)
    }

    /// #369: stick `side`'s [x, y] labels ("–" for an axis that drives nothing)
    pub fn stick_labels(&self, side: usize) -> Vec<String> {
        self.c.stick_labels(side).map(String::from).to_vec()
    }

    /// the knob that owns the sticks ("" none)
    pub fn knob(&self) -> String {
        self.c.knob().to_string()
    }

    /// `""` (the master section), `being`, `knob:<path>`, `object:<id>`
    pub fn select(&mut self, name: &str) {
        self.c.select(Selection::parse(name));
    }

    pub fn selection(&self) -> String {
        self.c.selection().name()
    }

    /// stick `side` (0 left, 1 right): its [x, y] paths now ("" = none)
    pub fn stick_paths(&self, side: usize) -> Vec<String> {
        self.c.stick_paths(side).map(String::from).to_vec()
    }

    /// a thumb lands on stick `side`; `x`, `y` = its paths' 0..1 now
    pub fn stick_down(&mut self, side: usize, x: f32, y: f32) {
        self.c.stick_down(side, x, y);
    }

    /// the thumb's deflection (−1..1, y up) → [x, y] 0..1 for `stick_driving`'s paths
    pub fn stick_move(&self, side: usize, dx: f32, dy: f32) -> Vec<f32> {
        self.c.stick_move(side, dx, dy).to_vec()
    }

    /// the [x, y] paths the stick drives while the thumb is down
    pub fn stick_driving(&self, side: usize) -> Vec<String> {
        self.c.stick_driving(side).map(String::from).to_vec()
    }

    pub fn stick_up(&mut self, side: usize) {
        self.c.stick_up(side);
    }

    /// assign stick `side`'s axis (0 x, 1 y) to `path` for the being ("" = its default)
    pub fn assign(&mut self, side: usize, axis: usize, path: &str) {
        self.c.assign(side, axis, path);
    }

    /// arm MIDI learn for `path` ("" disarms)
    pub fn learn(&mut self, path: &str) {
        self.c.learn(path);
    }

    /// the path MIDI learn waits for ("" none)
    pub fn learning(&self) -> String {
        self.c.learning().unwrap_or_default().to_string()
    }

    /// One MIDI message: the path it moved or learned ("" = ignored); then `value` (its 0..1) and `learned`.
    pub fn midi(&mut self, msg: &[u8]) -> String {
        let (path, value, learned) = match self.c.midi(msg) {
            Midi::Ignored => (String::new(), 0.0, false),
            Midi::Learned(p) => (p.to_string(), 0.0, true),
            Midi::Set(p, v) => (p.to_string(), v, false),
        };
        (self.value, self.learned) = (value, learned);
        path
    }

    /// One motion sample in deck-core's channel semantics (acceleration x/y/z, rotation x/y/z, orientation x/y/z/w,
    /// the adapter's ms): `[path, 0..1]` per motion mapping it drives, like a bound MIDI control.
    pub fn motion(&self, accel: Vec<f32>, rotation: Vec<f32>, orientation: Vec<f32>, at_ms: f64) -> js_sys::Array {
        let xyz = |v: &[f32]| [v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0), v.get(2).copied().unwrap_or(0.0)];
        let q = |v: &[f32]| [
            v.first().copied().unwrap_or(0.0),
            v.get(1).copied().unwrap_or(0.0),
            v.get(2).copied().unwrap_or(0.0),
            v.get(3).copied().unwrap_or(1.0),
        ];
        let sample = MotionSample::new(xyz(&accel), xyz(&rotation), q(&orientation), at_ms);
        let out = js_sys::Array::new();
        for (path, norm) in self.c.motion(&sample) {
            let hit = js_sys::Array::new();
            hit.push(&JsValue::from_str(path));
            hit.push(&JsValue::from_f64(norm as f64));
            out.push(&hit);
        }
        out
    }

    /// One camera sample in deck-core's channel semantics (the 52 blendshape coefficients in the model's order, the head's
    /// yaw, pitch and roll in radians, the frame's movement energy, the moving content's centroid x/y and the mean luma):
    /// `[path, 0..1]` per camera mapping it drives, like a bound MIDI control.
    pub fn camera(&self, shapes: Vec<f32>, yaw: f32, pitch: f32, roll: f32, energy: f32, centroid_x: f32, centroid_y: f32, luma: f32) -> js_sys::Array {
        let mut coefficients = [0.0f32; 52];
        for (i, value) in coefficients.iter_mut().enumerate() {
            *value = shapes.get(i).copied().unwrap_or(0.0);
        }
        let sample = CameraSample { shapes: coefficients, yaw, pitch, roll, energy, centroid: [centroid_x, centroid_y], luma, at_ms: 0.0 };
        let out = js_sys::Array::new();
        for (path, norm) in self.c.camera(&sample) {
            let hit = js_sys::Array::new();
            hit.push(&JsValue::from_str(path));
            hit.push(&JsValue::from_f64(norm as f64));
            out.push(&hit);
        }
        out
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn learned(&self) -> bool {
        self.learned
    }

    /// what drives `path` ("CC 7 · 1", "" none)
    pub fn mapped(&self, path: &str) -> String {
        self.c.mapped(path).unwrap_or_default()
    }

    pub fn unmap(&mut self, path: &str) {
        self.c.unmap(path);
    }

    /// the mappings as text (a preset's – #191; the page keeps it per deck in localStorage)
    pub fn to_text(&self) -> String {
        self.c.to_text()
    }

    /// #1255: the mappings without the rig's own lines (its canvas's sensor wires): what the page's store keeps
    pub fn own_text(&self, rig: &str) -> String {
        self.c.own_text(rig)
    }

    /// load `to_text`'s lines; the lines it couldn't use come back (the page says so)
    pub fn load_text(&mut self, text: &str) -> Vec<String> {
        self.c.load_text(text)
    }
}

impl Default for DeckControls {
    fn default() -> Self {
        DeckControls::new()
    }
}

/// #364: deck-core's monitor – samples in, the report out (JSON: deck-core `monitor::Report`). No GPU.
#[wasm_bindgen]
pub struct DeckMonitor {
    m: deck_core::monitor::Monitor,
    /// #373: the scene's device messages as a monitor reads them – their words and the lamps' activity (deck-core `devices`)
    devices: deck_core::devices::DeviceMonitor,
}

#[wasm_bindgen]
impl DeckMonitor {
    #[wasm_bindgen(constructor)]
    pub fn new() -> DeckMonitor {
        DeckMonitor { m: deck_core::monitor::Monitor::new(), devices: deck_core::devices::DeviceMonitor::new() }
    }

    /// #373: a device message the scene's outputs resolved to, at `now_ms`, as the page decoded it (JSON, deck-space
    /// `devices::push_json`): the core words it and lights the protocol's lamp
    pub fn signal(&mut self, now_ms: f64, json: &str) {
        if let Ok(v) = serde_json::from_str(json) {
            deck_space::devices::push_json(&mut self.devices, &v, now_ms);
        }
    }

    /// #373: a row per protocol that carried a message (JSON: deck-core `devices::Row`) as of `now_ms`
    pub fn devices(&self, now_ms: f64) -> String {
        serde_json::to_string(&self.devices.rows(now_ms)).unwrap_or_default()
    }

    /// #373: a new sound starts – the monitor of the device messages starts again
    pub fn reset_devices(&mut self) {
        self.devices.reset();
    }

    /// the frame target: the quality rung's fps cap (0 = none)
    pub fn target(&mut self, fps: f32) {
        self.m.target(fps);
    }

    /// an animation frame at `now_ms` with `work_ms` of the page's work; `drawn` = the 3D drew (not skipped by the cap)
    pub fn frame(&mut self, now_ms: f64, work_ms: f32, drawn: bool) {
        self.m.frame(now_ms, work_ms, drawn);
    }

    /// the worker's audio window (live-core `lc_monitor_take`'s words) at `now_ms`
    pub fn audio(&mut self, now_ms: f64, words: &[f64]) {
        if let Some(w) = deck_core::monitor::AudioWindow::from_words(words) {
            self.m.audio(now_ms, w);
        }
    }

    /// the worklet's dropouts so far (underruns – the browser sees no other cause)
    pub fn underruns(&mut self, now_ms: f64, total: f64) {
        self.m.glitches(now_ms, [0, 0, total as u64]);
    }

    /// the sound stopped
    pub fn silent(&mut self) {
        self.m.silent();
    }

    /// everything now, as JSON
    pub fn report(&mut self, now_ms: f64) -> String {
        serde_json::to_string(&self.m.report(now_ms)).unwrap_or_default()
    }

    /// the first seconds of the sound as the report's table, one line each
    pub fn series(&self) -> Vec<String> {
        self.m.series_table()
    }
}

impl Default for DeckMonitor {
    fn default() -> Self {
        DeckMonitor::new()
    }
}

/// #371: the deck's answer to the conductor's push (deck-space push.rs `Run`, the machine the native deck's sync worker
/// drives too): the page fetches what it is told and hands the replies in; the items, the plan at the deck's quality,
/// each file's check, the answer (`deck.synced`) and the PUSH line are the core's.
#[wasm_bindgen]
pub struct DeckPush {
    api: String,
    cdn: String,
    run: Option<deck_space::push::Run>,
}

#[wasm_bindgen]
impl DeckPush {
    /// the library API (scene-content) and the CDN root
    #[wasm_bindgen(constructor)]
    pub fn new(api: String, cdn: String) -> DeckPush {
        DeckPush { api, cdn, run: None }
    }

    /// a push (`scene.sync`, JSON) at the deck's 3D `quality` ('' = the core's default) – the older one is dropped; the
    /// URL to ask
    pub fn start(&mut self, sync: &str, quality: &str) -> Result<String, JsValue> {
        let sync: protocol::SceneSync = serde_json::from_str(sync).map_err(err)?;
        let (run, url) = deck_space::push::Run::new(&self.api, &self.cdn, quality, sync);
        self.run = Some(run);
        Ok(url)
    }

    /// the API's reply: its HTTP status (0: the network is gone) and body; the next URL to ask (#513: a published
    /// scene's loader asks first), undefined: none – the files follow
    pub fn asked(&mut self, status: u16, body: &str) -> Option<String> {
        self.run.as_mut()?.asked(status, body)
    }

    /// the next file to fetch, `[number, url]` (JSON); undefined: none left
    pub fn next_fetch(&mut self) -> Option<String> {
        self.run.as_mut()?.next_fetch().map(|f| json(&f))
    }

    /// file `n` came: its HTTP status (0: the network is gone), its length and first bytes (`push::HEAD` of them)
    pub fn received(&mut self, n: u32, status: u16, len: f64, head: &[u8]) {
        if let Some(r) = &mut self.run {
            r.received(n as usize, status, len as u64, head);
        }
    }

    /// the answer now (`deck.synced`, JSON); '' before a push
    pub fn answer(&self) -> String {
        self.run.as_ref().map(|r| json(&r.answer())).unwrap_or_default()
    }

    /// the answer's PUSH line; '' before a push
    pub fn line(&self) -> String {
        self.run.as_ref().map(deck_space::push::Run::line).unwrap_or_default()
    }
}

/// #367, #368: the deck's state without a GPU (deck-space `deck::Deck`) – the mood's energy ladder (mood.rs, the walk the
/// native being's head runs) and what plays: the deck's own scene or a rig, replayed on every mood (the lifecycle, the
/// facts: streamed paths, knob targets, the diff). The page passes the level, the clock and a hand each frame and
/// applies the turns it answers (JSON: deck-space `deck::Turn` / `Step`).
#[wasm_bindgen]
pub struct DeckState {
    d: deck_space::deck::Deck,
}

#[wasm_bindgen]
impl DeckState {
    #[wasm_bindgen(constructor)]
    pub fn new() -> DeckState {
        DeckState { d: deck_space::deck::Deck::new() }
    }

    /// #425: the rig editor's deck – the same, on an empty rigging stage (`room` answers "": no set behind the being)
    pub fn rigging() -> DeckState {
        DeckState { d: deck_space::deck::Deck::rigging() }
    }

    /// #425: the set the being floats in (the page loads its model); "" = none, the empty rigging stage
    pub fn room(&self) -> String {
        self.d.room().to_string()
    }

    /// the character's portraits (their moods): the ladder anew
    pub fn set_portraits(&mut self, moods: Vec<String>) {
        self.d.ladder.set_portraits(&moods);
    }

    /// hold the mood on `mood`; "" = the energy walks it again
    pub fn pin(&mut self, mood: &str) {
        self.d.ladder.pin(Some(mood));
    }

    /// One animation frame: the analysis level (0..1), the clock's bpm and whether it runs, a hand (0..1), `dt` s since
    /// the last, and a code rig's preset outputs as heard (#410: the played scene's `presets` paths in order – what the
    /// engine streamed as `policy.<out>`, NaN = not heard; empty without a code rig) – when the mood changed or the
    /// policy chose another preset its `Step` as JSON (the mood, the rig's turn for it or why not), else ""
    /// (deck-space `Deck::frame`).
    pub fn step(&mut self, level: f32, bpm: f32, running: bool, touch: f32, dt: f32, heard: Vec<f32>) -> String {
        self.d.frame(level, bpm, running, touch, dt, &heard).map(|s| json(&s)).unwrap_or_default()
    }

    /// #410: the paths of a code rig's preset outputs (`policy.<out>`) the page hands to `step` as heard, in order (none
    /// without a code rig)
    pub fn preset_paths(&self) -> Vec<String> {
        self.d.preset_paths().map(String::from).collect()
    }

    /// #368: what plays now, as a `Turn` to load whole (JSON)
    pub fn now(&self) -> String {
        json(&self.d.now())
    }

    /// #368: play a rig bundle (JSON: rig + instruments + presets) for `persona` and the mood now ("" = the deck's own
    /// scene) – the `Turn` (JSON); throws on a bad bundle, what played stays.
    pub fn play(&mut self, bundle: &str, persona: &str) -> Result<String, JsValue> {
        self.d.play_json(bundle, persona).map(|t| json(&t)).map_err(|e| JsValue::from_str(&format!("{e:#}")))
    }

    /// #368: the core rig of a character (`catpope`) or a subject – the deck's own scene when there is none or it fails
    /// (the `Turn`'s note says which)
    pub fn play_core(&mut self, character: &str, persona: &str) -> String {
        json(&self.d.play_core(character, persona))
    }

    /// #368: the knobs as sliders labelled in `locale` (JSON: `[{path, min, max, value, log, label}]`)
    pub fn sliders(&self, locale: &str) -> String {
        json(&self.d.sliders(locale))
    }

    /// #369: where `value` sits on knob `path`'s range, 0..1 on its curve (NaN: its default; no such knob: 0)
    pub fn norm(&self, path: &str, value: f32) -> f32 {
        self.d.norm(path, value)
    }

    /// #369: knob `path`'s value at `t` (0..1); undefined: no such knob
    pub fn value_at(&self, path: &str, t: f32) -> Option<f32> {
        self.d.value_at(path, t)
    }

    /// #368: the being on the wire (a `deck.graph`, JSON) – the deck's own scene wears `character`
    pub fn graph(&self, character: &str) -> String {
        json(&self.d.graph(character))
    }

    /// #282: the played scene's wiring (JSON: deck-space `rig::wiring::Wiring` – nodes with their ports and depth, links
    /// with the paths of their values) for the rig designer's Nodes tab
    pub fn wiring(&self) -> String {
        json(&self.d.wiring())
    }

    /// #368: where a value of `path` goes in the engine ("" = nowhere: a node the engine does not play)
    pub fn target(&self, path: &str) -> String {
        self.d.target(path).unwrap_or_default().to_string()
    }

    /// the mood now
    pub fn mood(&self) -> String {
        self.d.mood().to_string()
    }

    /// the energy now (0..1)
    pub fn energy(&self) -> f32 {
        self.d.ladder.energy()
    }

    /// the moods on the wire (the being's palette): the ladder, then the other portraits
    pub fn moods(&self) -> Vec<String> {
        self.d.ladder.wire()
    }

    /// the moods a picker offers
    pub fn choices(&self) -> Vec<String> {
        self.d.ladder.choices()
    }

    /// #370: the clock picker's choices (deck-core `ClockMode::ALL`), in the order the clock frame's `mode` index counts
    pub fn clock_modes(&self) -> Vec<String> {
        deck_core::tempo::ClockMode::ALL.iter().map(|m| m.name().to_string()).collect()
    }

    /// the portrait `mood` shows ("" = none)
    pub fn face(&self, mood: &str) -> String {
        self.d.ladder.face(mood).unwrap_or_default().to_string()
    }
}

impl Default for DeckState {
    fn default() -> Self {
        DeckState::new()
    }
}

// ── The language-neutral documents (deck-story `neutral` / `neutralize`, @scutoons/content's twins; #1167) ─────────
// Pure JSON getters: documents in and out as JSON text with their stored key order kept (serde maps sort – the
// locale maps' order is data), `languages` = `{ source, languages? }`.

use deck_space::json::Json as J;

fn parse(text: &str) -> Result<J, String> {
    J::parse(text)
}

fn leaf_path(path: &[deck_space::json::Seg]) -> Vec<serde_json::Value> {
    path.iter().map(|s| match s {
        deck_space::json::Seg::Key(k) => serde_json::json!(k),
        deck_space::json::Seg::Index(i) => serde_json::json!(i),
    }).collect()
}

/// The core's stuck points, with paths in the content API's JSON shape.
#[wasm_bindgen]
pub fn validate_stuck_points(groups: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let groups = parse(groups)?;
        Ok(json(&deck_space::validate::stuck::stuck_points(groups.as_array().unwrap_or(&[])).iter().map(|p| {
            serde_json::json!({ "path": leaf_path(&p.path), "code": p.code, "choices": p.choices.iter().map(|c| leaf_path(c)).collect::<Vec<_>>() })
        }).collect::<Vec<_>>()))
    })().map_err(err)
}

/// Kanon section diagnostics, without a second heading validator in the editor.
#[wasm_bindgen]
pub fn validate_kanon_problems(text: &str, role: &str) -> String {
    json(&deck_space::validate::kanon::kanon_problems(text, role).into_iter().map(|(line, message)| {
        serde_json::json!({ "line": line, "message": message })
    }).collect::<Vec<_>>())
}

/// Collage diagnostics; absent pieces/presets stay absent rather than becoming JSON null.
#[wasm_bindgen]
pub fn validate_collage_problems(request: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        use deck_space::validate::collage::{collage_problems, CollageHost};
        let request = parse(request)?;
        let host = match request.get("host").and_then(J::as_str) {
            Some("slice") => CollageHost::Slice,
            Some("score") => CollageHost::Score,
            _ => return Err("unknown collage host".into()),
        };
        Ok(json(&collage_problems(request.get("pieces"), host, request.get("presets")).iter().map(|p| {
            serde_json::json!({ "level": p.level, "path": leaf_path(&p.path), "message": p.message })
        }).collect::<Vec<_>>()))
    })().map_err(err)
}

fn neutral_languages<'a>(json: &'a J, list: &'a mut Vec<String>) -> deck_space::neutral::NeutralLanguages<'a> {
    *list = json.get("languages").map(J::strings).unwrap_or_default();
    deck_space::neutral::NeutralLanguages { source: json.get("source").and_then(J::as_str).unwrap_or_default(), languages: list }
}

/// Structural and locale validation – expr diagnostics are native now (#1169).
/// Context targets are data maps: chapters by toon, labels by `toon/number`.
#[wasm_bindgen]
pub fn validate_neutral(kind: &str, doc: &str, languages: &str, ctx: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let mut list = Vec::new();
        let languages_json = parse(languages)?;
        let languages = neutral_languages(&languages_json, &mut list);
        let result = deck_space::validate::document::validate_neutral(kind, &parse(doc)?, &languages, &parse(ctx)?);
        serde_json::to_string(&result).map_err(|why| why.to_string())
    })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutral::neutral_locales`: the locales a neutral document's `title` has, in its own order.
#[wasm_bindgen]
pub fn neutral_locales(doc: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(json(&deck_space::neutral::neutral_locales(&parse(doc)?))) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutral::served_locale`: `{ locale, fallback }` for an asked locale.
#[wasm_bindgen]
pub fn neutral_served(doc: &str, locale: &str, languages: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let mut list = Vec::new();
        let languages_json = parse(languages)?;
        let languages = neutral_languages(&languages_json, &mut list);
        let (served, fallback) = deck_space::neutral::served_locale(&parse(doc)?, locale, &languages);
        Ok(serde_json::json!({ "locale": served, "fallback": fallback }).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutral::resolve_neutral`: `{ locale, fallback, doc }` for `kind` (`chapter` / `season` / `toon`);
/// `status` = a chapter's season status when given.
#[wasm_bindgen]
pub fn neutral_resolve(kind: &str, doc: &str, locale: &str, languages: &str, status: Option<String>) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let mut list = Vec::new();
        let languages_json = parse(languages)?;
        let languages = neutral_languages(&languages_json, &mut list);
        Ok(deck_space::neutral::resolve_neutral(kind, &parse(doc)?, locale, &languages, status.as_deref()).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutral::resolve_text`: the locale map's value in the chain (or as it is) – `undefined` when there is
/// none (the TS contract distinguishes it from an explicit `null` value, which resolves to `null`).
#[wasm_bindgen]
pub fn neutral_resolve_text(value: &str, chain: Vec<String>) -> Result<JsValue, JsValue> {
    (|| -> Result<JsValue, String> {
        match deck_space::neutral::resolve_text(&parse(value)?, &chain) {
            Some(text) => js_sys::JSON::parse(&text.to_string()).map_err(|_| "resolve_text: unserializable value".to_string()),
            None => Ok(JsValue::UNDEFINED),
        }
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `flow::chapter_flow` (#1169 C10): the chapter's story-flow graph `{nodes, edges, reach}`. `groups` =
/// the chapter's groups (each scene in place of its ref), `options` = `{chapter?, toon?, facts?, reach?,
/// nextChapter?}` – `facts` / `reach` in their plain-data form. The `FlowOptions.name` / `text` callbacks cannot be
/// passed (the defaults always apply: a group's id / "#n", a locale map's first text).
#[wasm_bindgen]
pub fn flow_chapter(groups: &str, options: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let groups = parse(groups)?;
        let groups = groups.as_array().ok_or("flow_chapter: groups must be a list")?;
        Ok(deck_space::flow::chapter_flow(groups, &deck_space::flow::FlowOptions::from_json(&parse(options)?)).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

#[wasm_bindgen]
pub fn flow_group(groups: &str, group: usize, options: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let groups = parse(groups)?;
        Ok(deck_space::flow::group_flow(groups.as_array().ok_or("flow_group: groups must be a list")?, group, &deck_space::flow::FlowOptions::from_json(&parse(options)?)).to_string())
    })().map_err(|why| JsValue::from_str(&why))
}

#[wasm_bindgen]
pub fn flow_slice(groups: &str, group: usize, slice: usize, options: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let groups = parse(groups)?;
        Ok(deck_space::flow::slice_flow(groups.as_array().ok_or("flow_slice: groups must be a list")?, group, slice, &deck_space::flow::FlowOptions::from_json(&parse(options)?)).to_string())
    })().map_err(|why| JsValue::from_str(&why))
}

#[wasm_bindgen]
pub fn flow_toon(input: &str, options: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::flow::toon_flow(&parse(input)?, &parse(options)?).to_string()) })().map_err(|why| JsValue::from_str(&why))
}

#[wasm_bindgen]
pub fn flow_universe(index: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::flow::universe_flow(&parse(index)?).to_string()) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `flow::group_layout` (#1169): `vertical` / `strip` / `endless` for a group JSON
#[wasm_bindgen]
pub fn flow_group_layout(group: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::flow::group_layout_of(&parse(group)?).to_string()) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `flow::renderer_of` (#1169): the group's `renderer` for a layout (`groupLayout`'s inverse)
#[wasm_bindgen]
pub fn flow_renderer_of(layout: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::flow::renderer_of(&parse(layout)?).to_string()) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `flow::variables_elsewhere` (#1169): `{ sets, reads }` the OTHER toons do with story variables
#[wasm_bindgen]
pub fn flow_variables_elsewhere(index: &str, toon: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::flow::variables_elsewhere(&parse(index)?, toon).to_string()) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `flow::incoming_jumps` (#1169): `{ chapters, labels }` other toons' jumps lead into `toon`
#[wasm_bindgen]
pub fn flow_incoming_jumps(index: &str, toon: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::flow::incoming_jumps(&parse(index)?, toon).to_string()) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `flow::dead_things` (#1169): `{ unread, unset, points, labels }` over `[{ number, groups }]`
/// with the plain-data ToonFacts (or null)
#[wasm_bindgen]
pub fn flow_dead_things(chapters: &str, facts: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let facts = parse(facts)?;
        Ok(deck_space::flow::dead_things(&parse(chapters)?, if facts.is_object() { Some(&facts) } else { None }).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `reach::toon_facts` (#1169): `docs` = a JSON list of documents, `options` =
/// `{ toon?, incoming?: string[], elsewhere?: { sets?: string[], reads?: string[] } }` → the plain-data
/// `{ toon?, variables, labels, reads? }`
#[wasm_bindgen]
pub fn reach_toon_facts(docs: &str, options: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let docs = parse(docs)?;
        let options = parse(options)?;
        let incoming = options.get("incoming").map(J::strings);
        let elsewhere = options.get("elsewhere");
        let sets = elsewhere.and_then(|e| e.get("sets")).map(J::strings);
        let reads = elsewhere.and_then(|e| e.get("reads")).map(J::strings);
        let facts = deck_space::reach::toon_facts(
            docs.as_array().ok_or("reach_toon_facts: docs must be a list")?,
            &deck_space::reach::ToonFactsOptions {
                toon: options.get("toon").and_then(J::as_str),
                incoming: incoming.as_deref(),
                elsewhere_sets: sets.as_deref(),
                elsewhere_reads: reads.as_deref(),
            },
        );
        let mut out = vec![];
        if let Some(toon) = &facts.toon {
            out.push(("toon".to_string(), J::String(toon.clone())));
        }
        out.push(("variables".to_string(), J::Array(facts.variables.iter().map(|v| J::String(v.clone())).collect())));
        out.push(("labels".to_string(), J::Array(facts.labels.iter().map(|v| J::String(v.clone())).collect())));
        if let Some(reads) = &facts.reads {
            out.push(("reads".to_string(), J::Array(reads.iter().map(|v| J::String(v.clone())).collect())));
        }
        Ok(J::Object(out).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

// ── the flag-day getters (#1169): every algorithm the deleted TS twins carried ────────────────────────────────
//
// The rest of @scutoons/content's `validate.ts` / `reach.ts` / `flow.ts` / `variables.ts` / `vn-script.ts`
// surface: the per-locale validator orchestration and the flow / reach / variable / VN helpers the creator,
// the viewer's runner and the MCP tools call. JSON in and out, like the matrix in core.ts.

/// deck-story `validate::document::validate_file`: one per-locale document's problems
#[wasm_bindgen]
pub fn validate_file(kind: &str, data: &str, locale: &str, ctx: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        serde_json::to_string(&deck_space::validate::document::validate_file(kind, &parse(data)?, locale, &parse(ctx)?)).map_err(|why| why.to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `validate::document::validate_locales`: `files` = `{ locale: doc }`, `primary` = the source locale
#[wasm_bindgen]
pub fn validate_locales(kind: &str, file: &str, files: &str, primary: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        serde_json::to_string(&deck_space::validate::document::validate_locales(kind, file, &parse(files)?, primary)).map_err(|why| why.to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `validate::document::scene_cast_suggestions`: `scene` = character ids, `cast` = id → persona ids
#[wasm_bindgen]
pub fn validate_scene_cast(scene: &str, cast: &str, file: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let scene = parse(scene)?;
        let cast = parse(cast)?;
        serde_json::to_string(&deck_space::validate::document::scene_cast_suggestions(
            &scene.strings(),
            if cast.is_object() { Some(&cast) } else { None },
            file,
        ))
        .map_err(|why| why.to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `validate::group::stage_problems`: `event` / `at` as Path JSON
#[wasm_bindgen]
pub fn validate_stage_problems(g: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let seg = |s: &deck_space::json::Seg| match s {
            deck_space::json::Seg::Key(k) => J::String(k.clone()),
            deck_space::json::Seg::Index(i) => J::Number(serde_json::Number::from(*i as u64)),
        };
        let path = |p: &[deck_space::json::Seg]| J::Array(p.iter().map(seg).collect());
        let got = deck_space::validate::group::stage_problems(&parse(g)?);
        Ok(J::Array(
            got.iter()
                .map(|p| {
                    J::Object(vec![
                        ("kind".into(), J::String(p.kind.to_string())),
                        ("id".into(), J::String(p.id.clone())),
                        ("event".into(), path(&p.event)),
                        ("at".into(), path(&p.at)),
                    ])
                })
                .collect(),
        )
        .to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `validate::document::expr_level`: an analyser problem's level in validation (`{code, severity}`)
#[wasm_bindgen]
pub fn validate_expr_level(problem: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let p = parse(problem)?;
        Ok(deck_space::validate::document::expr_level_of(p.get("code").and_then(J::as_str).unwrap_or_default(), p.get("severity").and_then(J::as_str).unwrap_or("error")))
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `validate::text_of` (validate.ts `textOf`): a dialog / event text as one string (arrays joined)
#[wasm_bindgen]
pub fn validate_text_of(value: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::validate::text_of(&parse(value)?)) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `reach::chapter_reach`: a chapter's reachability (`facts` = plain-data ToonFacts or null)
#[wasm_bindgen]
pub fn reach_chapter(groups: &str, facts: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let groups = parse(groups)?;
        let facts = parse(facts)?;
        let owned;
        let facts = if facts.is_object() {
            owned = deck_space::flow::facts_from_json(&facts);
            Some(&owned)
        } else {
            None
        };
        Ok(deck_space::flow::reach_to_json(&deck_space::reach::chapter_reach(groups.as_array().ok_or("reach_chapter: groups must be a list")?, facts)).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `reach::fact_key` / `fact_names` / `similar_variable` / `ask_variable` / `is_conditional` /
/// `trigger_key` / `run_repeat` / `never_true` – the reach.ts helpers the deleted twin exported
#[wasm_bindgen]
pub fn reach_fact_key(toon: Option<String>, written: &str) -> String {
    deck_space::reach::fact_key(toon.as_deref(), written)
}

#[wasm_bindgen]
pub fn reach_fact_names(toon: Option<String>, keys: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let keys = parse(keys)?;
        Ok(J::Array(deck_space::reach::fact_names(toon.as_deref(), keys.strings().iter().map(String::as_str)).into_iter().map(J::String).collect()).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

#[wasm_bindgen]
pub fn reach_similar_variable(name: &str, known: &str) -> Result<JsValue, JsValue> {
    (|| -> Result<JsValue, String> {
        let known = parse(known)?;
        match deck_space::reach::similar_variable(name, known.strings().iter().map(String::as_str)) {
            Some(found) => Ok(JsValue::from_str(&found)),
            None => Ok(JsValue::UNDEFINED),
        }
    })()
    .map_err(|why| JsValue::from_str(&why))
}

#[wasm_bindgen]
pub fn reach_ask_variable(e: &str) -> Result<JsValue, JsValue> {
    (|| -> Result<JsValue, String> {
        match deck_space::reach::ask_variable(&parse(e)?) {
            Some(name) => Ok(JsValue::from_str(name)),
            None => Ok(JsValue::UNDEFINED),
        }
    })()
    .map_err(|why| JsValue::from_str(&why))
}

#[wasm_bindgen]
pub fn reach_is_conditional(e: &str) -> Result<bool, JsValue> {
    (|| -> Result<bool, String> { Ok(deck_space::reach::is_conditional(&parse(e)?)) })().map_err(|why| JsValue::from_str(&why))
}

#[wasm_bindgen]
pub fn reach_trigger_key(trigger: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::reach::trigger_key(&parse(trigger)?)) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `reach::run_repeat`: a holder's `repeat` normalized (`{ mode, every? }`)
#[wasm_bindgen]
pub fn reach_run_repeat(holder: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let r = deck_space::reach::run_repeat(&parse(holder)?);
        let mut out = vec![("mode".to_string(), J::String(r.mode.as_str().to_string()))];
        if let Some(every) = r.every {
            out.push(("every".to_string(), every));
        }
        Ok(J::Object(out).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `reach::never_true`: a condition that can never hold under `facts` (plain-data or null)
#[wasm_bindgen]
pub fn reach_never_true(condition: &str, facts: &str) -> Result<bool, JsValue> {
    (|| -> Result<bool, String> {
        let facts = parse(facts)?;
        let owned;
        let facts = if facts.is_object() {
            owned = deck_space::flow::facts_from_json(&facts);
            Some(&owned)
        } else {
            None
        };
        let condition = parse(condition)?;
        Ok(deck_space::reach::never_true(if condition.is_object() { Some(&condition) } else { None }, facts))
    })()
    .map_err(|why| JsValue::from_str(&why))
}

// ── variables.ts (`reach::variable_*`, #1169): the written-name ↔ storage-key rules ───────────────────────────

#[wasm_bindgen]
pub fn reach_variable_key(written: &str, toon: &str) -> String {
    deck_space::reach::variable_key(written, toon)
}

#[wasm_bindgen]
pub fn reach_written_variable(key: &str, toon: &str) -> String {
    deck_space::reach::written_variable(key, toon)
}

/// `{ domain, toon?, name, key }` for a written name seen from `toon` (variables.ts `variableRef`)
#[wasm_bindgen]
pub fn reach_variable_ref(written: &str, toon: &str) -> String {
    deck_space::reach::variable_ref(written, toon).to_string()
}

/// a path an expression reads is a story variable when its head isn't a namespace (variables.ts `isStoryPath`)
#[wasm_bindgen]
pub fn reach_is_story_path(path: &str) -> Result<bool, JsValue> {
    (|| -> Result<bool, String> { Ok(deck_space::reach::is_story_path(&parse(path)?.strings())) })().map_err(|why| JsValue::from_str(&why))
}

#[wasm_bindgen]
pub fn reach_is_written_variable(written: &str) -> bool {
    deck_space::reach::is_written_variable(written)
}

// ── flow.ts helpers (#1169): the pieces the flow levels test and the MCP story tool read ─────────────────────

/// deck-story `flow::condition_text`: one line per test (`coins >= 3`, `met set`, the expr itself)
#[wasm_bindgen]
pub fn flow_condition_text(c: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let c = parse(c)?;
        Ok(deck_space::flow::condition_text(if c.is_object() { Some(&c) } else { None }))
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `flow::script_faces`: everyone acting in a script, in order of appearance
#[wasm_bindgen]
pub fn flow_script_faces(events: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let events = parse(events)?;
        Ok(deck_space::flow::script_faces(events.as_array().ok_or("flow_script_faces: events must be a list")?).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `flow::slice_image`: a slice's picture (its low variant); `extra` = `{ toon?, group? }`
#[wasm_bindgen]
pub fn flow_slice_image(slice: &str, k: usize, extra: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let extra = parse(extra)?;
        let image = deck_space::flow::slice_image(
            &parse(slice)?,
            k,
            extra.get("toon").and_then(J::as_str),
            extra.get("group").and_then(J::as_f64).map(|g| g as usize),
        );
        Ok(match image {
            Some(image) => image.to_string(),
            None => "null".to_string(),
        })
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `flow::target_pictures`: where a jump / an end outside the chapter lands, as pictures
#[wasm_bindgen]
pub fn flow_target_pictures(target: &str, own: Option<String>) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let entries = deck_space::flow::target_pictures(&parse(target)?, own.as_deref());
        Ok(J::Object(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect()).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `flow::chapter_exits`: the ways out of a ChapterFlow JSON with the best status
#[wasm_bindgen]
pub fn flow_chapter_exits(flow: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(J::Array(deck_space::flow::chapter_exits(&parse(flow)?)).to_string()) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `flow::chapter_pictures`: a chapter's pictures from its groups and thumbnail (the flow index's)
#[wasm_bindgen]
pub fn flow_chapter_pictures(groups: &str, thumbnail: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let groups = parse(groups)?;
        let thumbnail = parse(thumbnail)?;
        Ok(deck_space::flow::chapter_pictures(
            groups.as_array().ok_or("flow_chapter_pictures: groups must be a list")?,
            if matches!(thumbnail, J::Null) { None } else { Some(&thumbnail) },
        )
        .to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `flow::toon_reach` (flow.ts `toonReach`): `[[chapter, {reach, dead, flow, exits}], …]` pairs
#[wasm_bindgen]
pub fn flow_toon_reach(input: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let pairs = deck_space::flow::toon_reach(&parse(input)?);
        Ok(J::Array(pairs.into_iter().map(|(n, r)| J::Array(vec![J::Number(serde_json::Number::from_f64(n).unwrap_or_else(|| 0.into())), r])).collect()).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `expr::analyse::expr_message`: the English wording of an analyser problem (`{code, args?, suggestion?}`)
#[wasm_bindgen]
pub fn expr_message(problem: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let p = parse(problem)?;
        Ok(deck_space::expr::analyse::expr_message(
            p.get("code").and_then(J::as_str).unwrap_or_default(),
            &p.get("args").map(J::strings).unwrap_or_default(),
            p.get("suggestion").and_then(J::as_str),
        ))
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `expr::analyse::did_you_mean`: the typo hint (`candidates` = a string list)
#[wasm_bindgen]
pub fn expr_did_you_mean(word: &str, candidates: &str) -> Result<JsValue, JsValue> {
    (|| -> Result<JsValue, String> {
        let candidates = parse(candidates)?;
        match deck_space::expr::analyse::did_you_mean(word, candidates.strings().iter().map(String::as_str)) {
            Some(found) => Ok(JsValue::from_str(&found)),
            None => Ok(JsValue::UNDEFINED),
        }
    })()
    .map_err(|why| JsValue::from_str(&why))
}

// ── vn-script.ts (deck-story `vn`, #1169): the VN script's rules the reader / creator / validator share ────────

/// deck-story `vn::is_expr_condition`: this `if` is `{ expr }` (the advanced form)
#[wasm_bindgen]
pub fn vn_is_expr_condition(condition: &str) -> Result<bool, JsValue> {
    (|| -> Result<bool, String> { Ok(deck_space::vn::is_expr_condition(&parse(condition)?)) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `vn::test_condition`: the simple variable–op–value test over the value `get` answered
/// (`null` = missing). The `{ expr }` form is the caller's `expr_evaluate_expression`.
#[wasm_bindgen]
pub fn vn_test_condition(condition: &str, value: &str) -> Result<bool, JsValue> {
    (|| -> Result<bool, String> { Ok(deck_space::vn::test_condition(&parse(condition)?, &parse(value)?)) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `vn::actions_of`: a choice's actions as a list
#[wasm_bindgen]
pub fn vn_actions_of(on_select: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let v = parse(on_select)?;
        Ok(J::Array(deck_space::vn::actions_of(if matches!(v, J::Null) { None } else { Some(&v) })).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `vn::label_index`: the index of the named point in a script (-1 when there is none)
#[wasm_bindgen]
pub fn vn_label_index(events: &str, name: &str) -> Result<f64, JsValue> {
    Ok(deck_space::vn::label_index(parse(events).ok().as_ref(), name))
}

/// deck-story `vn::script_labels`: every named point of a script, in order
#[wasm_bindgen]
pub fn vn_script_labels(events: &str) -> Result<String, JsValue> {
    Ok(J::Array(deck_space::vn::script_labels(parse(events).ok().as_ref()).into_iter().map(J::String).collect()).to_string())
}

/// deck-story `vn::target_toon`: the toon a jump target leads into
#[wasm_bindgen]
pub fn vn_target_toon(target: &str, here: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::vn::target_toon(&parse(target)?, here)) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `vn::into_other_toon`: a chapter target into another toon than `here` (null = unknown)
#[wasm_bindgen]
pub fn vn_into_other_toon(target: &str, here: Option<String>) -> Result<bool, JsValue> {
    (|| -> Result<bool, String> { Ok(deck_space::vn::into_other_toon(&parse(target)?, here.as_deref())) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `vn::pick_jump_label`: a random group label from `anyOf`, never `current`; `rand` = the caller's
/// [0,1) draw. null / undefined answers stay undefined.
#[wasm_bindgen]
pub fn vn_pick_jump_label(any_of: &str, current: Option<String>, rand: f64) -> Result<JsValue, JsValue> {
    match deck_space::vn::pick_jump_label(parse(any_of).ok().as_ref(), current.as_deref(), rand) {
        Some(label) => Ok(JsValue::from_str(&label)),
        None => Ok(JsValue::UNDEFINED),
    }
}

/// deck-story `vn::format_clock`: minutes since midnight as a clock (330 → "5:30")
#[wasm_bindgen]
pub fn vn_format_clock(minutes: f64) -> String {
    deck_space::vn::format_clock(minutes)
}

// ── expressions (deck-story `expr`, #1169): ink's inline `{…}` – parse / analyse / evaluate / registry ────────
//
// Resolvers can't cross the boundary as closures, so `expr_evaluate_*` take the resolver as a data map (the
// vectors' shape: `names` / `calls` / `visits` keyed as the fixtures key them, `seed`, `language`) and add a
// `requests` object listing the lookups the map didn't answer; the adapter resolves those with its live
// callbacks and calls again until `requests` comes back empty (expr/json.rs's protocol note).

/// deck-story `expr::parse::parse_text`: `{ nodes, problems, constructs, lists }` (UTF-16 spans)
#[wasm_bindgen]
pub fn expr_parse_text(text: &str) -> String {
    deck_space::expr::json::parse_text_json(text).to_string()
}

/// deck-story `expr::parse::parse_expression`: `{ expr | null, problems }`
#[wasm_bindgen]
pub fn expr_parse_expression(source: &str) -> String {
    deck_space::expr::json::parse_expression_json(source).to_string()
}

/// deck-story `expr::analyse::analyse_text` / `analyse_expression`: `options` = `{ knownNames?, knownItems? }` JSON
#[wasm_bindgen]
pub fn expr_analyse_text(text: &str, options: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::expr::json::analyse_text_json(text, &parse(options)?)) })().map_err(|why| JsValue::from_str(&why))
}

#[wasm_bindgen]
pub fn expr_analyse_expression(source: &str, options: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::expr::json::analyse_expression_json(source, &parse(options)?)) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `expr::evaluate::evaluate_text`: `{ text, problems, visited, requests }`
#[wasm_bindgen]
pub fn expr_evaluate_text(text: &str, resolver: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::expr::json::evaluate_text_json(text, &parse(resolver)?).to_string()) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `expr::evaluate::evaluate_expression`: `{ value | null, missing, problems, requests }`
#[wasm_bindgen]
pub fn expr_evaluate_expression(source: &str, resolver: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::expr::json::evaluate_expression_json(source, &parse(resolver)?).to_string()) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `expr::evaluate::show_value`: a value JSON as the reader sees it
#[wasm_bindgen]
pub fn expr_show_value(value: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::expr::json::show_value_json(&parse(value)?)) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `expr::evaluate::is_truthy`: 0, "", false, missing are false
#[wasm_bindgen]
pub fn expr_is_truthy(value: &str) -> Result<bool, JsValue> {
    (|| -> Result<bool, String> { Ok(deck_space::expr::json::is_truthy_json(&parse(value)?)) })().map_err(|why| JsValue::from_str(&why))
}

/// the registry the TS exports as `EXPR_FUNCTIONS` / `EXPR_NAMESPACES` (descriptions + examples included)
#[wasm_bindgen]
pub fn expr_registry() -> String {
    deck_space::expr::json::registry_json().to_string()
}

/// deck-story `expr::analyse::edit_distance` (reach.ts `similarVariable`'s typo hint)
#[wasm_bindgen]
pub fn expr_edit_distance(a: &str, b: &str) -> usize {
    deck_space::expr::analyse::edit_distance(a, b)
}

// ── the XR dialect (deck-story `expr::xr`): an experience's rules and texts over plain variables ──────────────
//
// `variables` = a name → value map JSON; `requests` lists the variables it lacks (a second call answers them).

/// `{ expr | null, problems }`
#[wasm_bindgen]
pub fn xr_expr_parse(source: &str) -> String {
    deck_space::expr::xr::parse_json(source).to_string()
}

/// the variables an expression reads → string[] JSON
#[wasm_bindgen]
pub fn xr_expr_reads(source: &str) -> String {
    deck_space::expr::xr::reads_json(source).to_string()
}

/// `{ ok, value | null, problems, requests }`
#[wasm_bindgen]
pub fn xr_expr_evaluate(source: &str, variables: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::expr::xr::evaluate_json(source, &parse(variables)?).to_string()) })().map_err(|why| JsValue::from_str(&why))
}

/// the same for a tree `xr_expr_parse` gave (a rule is parsed once)
#[wasm_bindgen]
pub fn xr_expr_evaluate_tree(tree: &str, variables: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::expr::xr::evaluate_tree_json(&parse(tree)?, &parse(variables)?)?.to_string()) })().map_err(|why| JsValue::from_str(&why))
}

/// a problem JSON in the words an XR author reads
#[wasm_bindgen]
pub fn xr_expr_message(problem: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::expr::xr::message_json(&parse(problem)?)) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutral::is_locale_value`: a locale map's value is a text (a non-blank string, or a list with a
/// non-blank line).
#[wasm_bindgen]
pub fn neutral_is_locale_value(value: &str) -> Result<bool, JsValue> {
    (|| -> Result<bool, String> { Ok(deck_space::neutral::is_locale_value(&parse(value)?)) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutral::preview_text`: a text leaf as one list / preview line.
#[wasm_bindgen]
pub fn neutral_preview_text(value: &str, chain: Vec<String>) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(serde_json::to_string(&deck_space::neutral::preview_text(&parse(value)?, &chain)).unwrap_or_default()) })()
        .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutral::resolve_slice` – the creator's canvas and previews.
#[wasm_bindgen]
pub fn neutral_resolve_slice(slice: &str, locale: &str, languages: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let mut list = Vec::new();
        let languages_json = parse(languages)?;
        let languages = neutral_languages(&languages_json, &mut list);
        Ok(deck_space::neutral::resolve_slice(&parse(slice)?, locale, &languages).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutral::resolve_group` – the reader's `Group`.
#[wasm_bindgen]
pub fn neutral_resolve_group(doc: &str, locale: &str, languages: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let mut list = Vec::new();
        let languages_json = parse(languages)?;
        let languages = neutral_languages(&languages_json, &mut list);
        Ok(deck_space::neutral::resolve_group(&parse(doc)?, locale, &languages).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutral::toon_name`: the toon's name in a locale (title → i18n name → id).
#[wasm_bindgen]
pub fn neutral_toon_name(entry: Option<String>, locale: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let entry = entry.map(|e| parse(&e)).transpose()?;
        Ok(serde_json::to_string(&deck_space::neutral::toon_name(entry.as_ref(), locale)).unwrap_or_default())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutralize::for_each_text`: every locale-map leaf `[{ path, value, leaf }]`.
#[wasm_bindgen]
pub fn neutral_for_each_text(kind: &str, doc: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let leaves = deck_space::neutralize::for_each_text(kind, &parse(doc)?);
        Ok(J::Array(
            leaves
                .into_iter()
                .map(|l| J::Object(vec![("path".to_string(), J::Array(l.path)), ("value".to_string(), l.value), ("leaf".to_string(), J::String(l.leaf))]))
                .collect(),
        )
        .to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutralize::neutralize_docs`: `docs` = the per-locale documents `{ de: …, en: … }` (null = absent) in
/// their stored order – the answer `{ doc, report, locales, base }`, or an error when there is no document.
#[wasm_bindgen]
pub fn neutralize_docs(kind: &str, docs: &str, source: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let docs = parse(docs)?;
        let docs: Vec<(String, J)> = docs.entries().map(|e| e.to_vec()).unwrap_or_default();
        Ok(deck_space::neutralize::neutralize_docs(kind, &docs, source)?.to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutralize::neutralize_toon`: the per-language toon settings folded into the toon entry.
#[wasm_bindgen]
pub fn neutralize_toon(entry: &str, docs: &str, source: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let docs = parse(docs)?;
        let docs: Vec<(String, J)> = docs.entries().map(|e| e.to_vec()).unwrap_or_default();
        Ok(deck_space::neutralize::neutralize_toon(&parse(entry)?, &docs, source)?.to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutralize::plan_conversion`: what converting one entity stores (`ConversionInput` JSON → steps).
#[wasm_bindgen]
pub fn neutralize_plan(input: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::neutralize::plan_conversion(&parse(input)?)?.to_string()) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutralize::plan_toon_conversion`: what folding a toon's settings into its entry stores.
#[wasm_bindgen]
pub fn neutralize_plan_toon(input: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::neutralize::plan_toon_conversion(&parse(input)?)?.to_string()) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutralize::fold_toon_name`: the deprecated `i18n.<l>.name` folded into `title` – `{ doc, report }`.
#[wasm_bindgen]
pub fn neutralize_fold_toon_name(entry: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> {
        let (doc, report) = deck_space::neutralize::fold_toon_name(&parse(entry)?);
        Ok(J::Object(vec![("doc".to_string(), doc), ("report".to_string(), J::Array(report))]).to_string())
    })()
    .map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutralize::has_legacy_toon_name`: the entry still stores the deprecated `i18n`.
#[wasm_bindgen]
pub fn neutralize_has_legacy_toon_name(entry: &str) -> Result<bool, JsValue> {
    (|| -> Result<bool, String> { Ok(deck_space::neutralize::has_legacy_toon_name(&parse(entry)?)) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutralize::has_toon_texts`: the entry already holds the toon's texts.
#[wasm_bindgen]
pub fn neutralize_has_toon_texts(entry: &str) -> Result<bool, JsValue> {
    (|| -> Result<bool, String> { Ok(deck_space::neutralize::has_toon_texts(&parse(entry)?)) })().map_err(|why| JsValue::from_str(&why))
}

/// deck-story `neutralize::visible_differences`: `report` = a conversion's report rows – the ones a reader would see.
#[wasm_bindgen]
pub fn neutralize_visible_differences(report: &str) -> Result<String, JsValue> {
    (|| -> Result<String, String> { Ok(deck_space::neutralize::visible_differences(&parse(report)?).to_string()) })().map_err(|why| JsValue::from_str(&why))
}