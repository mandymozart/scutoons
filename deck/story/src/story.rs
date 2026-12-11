//! A chapter's story as stored in `chapter:<toon>:<n>` (unification MODEL.md §2, round 2): the story scenes in reading
//! order, each with its representations, its one canon mark, its picks and its shots. The shape and the checks live here
//! once; shared/content/src/story.ts and shared/content/schema/story.schema.json are generated from these types
//! (bin/deck-schema.rs), and the creator asks these checks through the build service's `/validate` (kind `chapters`).
//! Shared vectors: server/tests/fixtures/story/story.json.
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use crate::masters::Uses;
use crate::pin::Pin;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The story part of a chapter document: what replaces its `groups`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoryChapter {
    /// the chapter's number: `chapter:<number>.<id>` names a representation of this chapter
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// the tempo carried down to every story scene that sets none
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing: Option<Timing>,
    /// the story scenes in reading order
    pub scenes: Vec<StoryScene>,
    /// a slot's spore canvas results per level, keyed `<scene>/<representation>` (#1114): the same results document a
    /// rig keeps per level in `rig.spore_results` (deck-spores' results); the JSON is the Spores canvas's document
    /// format. Empty = nothing ran or was picked there yet.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spore_results: BTreeMap<String, String>,
    /// a slot's own values for its canvas's prompt variables, keyed by the same `<scene>/<representation>` (or
    /// `<representation>/slices/<index>/image`) as `spore_results` (#1177, MASTERS.md rule 6): the instance's values of
    /// the names its master declares, one text or one for each shot, kept by the variable's name. Setting is an
    /// overwrite on the instance, never a copy of the canvas. Empty = no use set a value yet.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub own_values: BTreeMap<String, crate::variables::OwnValues>,
    /// the canvas bundles this chapter adds to its toon's or leaves out of them (masters.rs, MASTERS.md decision 5);
    /// none of its own = the toon's
    #[serde(default, skip_serializing_if = "Uses::is_empty")]
    pub bundles: Uses,
}

/// One story scene: whatever represents it, in any medium, with the one mark new work starts from.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoryScene {
    /// its address inside the chapter, `chapter:<n>.<id>` (`story-25`)
    pub id: String,
    /// a text per locale
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub title: BTreeMap<String, String>,
    /// the id of the one representation new work starts from and whose changes are reviewed first
    #[serde(deserialize_with = "one_canon")]
    pub canon: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing: Option<Timing>,
    pub representations: Vec<Representation>,
    /// who stands for this story scene where: the webtoon, a show, an experience
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<Pick>,
    /// the story's items (action, dialog, review, prompt …), each pointing at a camera shot of a scene
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shots: Vec<Shot>,
    /// what a person still has to place by hand
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// One representation of a story scene; `kind` tells which.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Representation {
    /// a scene of the season's script, by reference
    Script {
        id: String,
        /// the season script: `season-script:<toon>:<n>`, or `generator:<id>`
        #[serde(rename = "ref")]
        reference: String,
        /// the master's version the canvas instance took (`generator:<id>` only)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pin: Option<Pin>,
        /// the script scene's number
        scene: u32,
        /// The story scene's edited script text per locale; absent locales read the referenced script.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        text: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        based: Option<Based>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timing: Option<Timing>,
    },
    /// a song on the timeline
    Song {
        id: String,
        /// a Library address: `audio:<id>`, `generator:<id>`
        #[serde(rename = "ref")]
        reference: String,
        /// the master's version the canvas instance took (`generator:<id>` only)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pin: Option<Pin>,
        /// its place on the timeline, in seconds
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        based: Option<Based>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timing: Option<Timing>,
    },
    Sketch {
        id: String,
        /// a Library address: `image:<id>`, `generator:<id>`
        #[serde(rename = "ref")]
        reference: String,
        /// the master's version the canvas instance took (`generator:<id>` only)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pin: Option<Pin>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        based: Option<Based>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timing: Option<Timing>,
    },
    Still {
        id: String,
        /// a Library address: `image:<id>`, `generator:<id>`
        #[serde(rename = "ref")]
        reference: String,
        /// the master's version the canvas instance took (`generator:<id>` only)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pin: Option<Pin>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        based: Option<Based>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timing: Option<Timing>,
    },
    /// a video on the timeline
    Video {
        id: String,
        /// a Library address: `video:<id>`, `generator:<id>`
        #[serde(rename = "ref")]
        reference: String,
        /// the master's version the canvas instance took (`generator:<id>` only)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pin: Option<Pin>,
        /// its place on the timeline, in seconds
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        based: Option<Based>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timing: Option<Timing>,
    },
    /// a scene of the one scene format (a blocking, a deck scene, an experience scene); its "based on" lives in its row
    Scene {
        id: String,
        /// `scene:<id>`
        #[serde(rename = "ref")]
        reference: String,
        /// the master's version the canvas instance took (`generator:<id>` only)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pin: Option<Pin>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timing: Option<Timing>,
    },
    /// a webtoon scene: a chapter group as it was (renderer, slices, events, continues, end), its id its address
    Webtoon {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        based: Option<Based>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timing: Option<Timing>,
        /// the group's own fields, unchanged
        #[serde(flatten)]
        #[cfg_attr(feature = "schema", schemars(with = "BTreeMap<String, Value>"))]
        group: Map<String, Value>,
    },
}

/// "Based on": the base, the base's version last taken or reviewed, and what follows it per kind.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Based {
    /// a representation's id in this chapter, or its address `chapter:<n>.<id>`
    pub on: String,
    /// the base's version last taken or reviewed
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<Version>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_by: Option<MadeBy>,
    /// every kind on ask when not given
    #[serde(default, skip_serializing_if = "Follow::is_ask")]
    pub follow: Follow,
}

impl Based {
    /// Picking a run's result starts its review at the version the run used.
    pub fn pick_made(&mut self, made_by: MadeBy) {
        self.seen = Some(made_by.from);
        self.made_by = Some(made_by);
    }

    /// Keep a made result and advance only the review of its base.
    pub fn keep_made(&mut self, current: Version) {
        if self.made_by.as_ref().is_some_and(|made_by| made_by.base_needs_review(self.seen, current)) {
            self.seen = Some(current);
        }
    }
}

/// A canvas run's provenance, including the version of the base the run used.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MadeBy {
    /// the canvas's `generator:<id>` address
    pub canvas: String,
    /// the canvas's version at the run
    pub version: Version,
    /// the run number, starting at one
    pub run: u32,
    /// the take number when there are several, starting at one
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub take: Option<u32>,
    /// the base's version at the run, fixed when the result is made
    pub from: Version,
}

impl MadeBy {
    pub fn base_needs_review(&self, seen: Option<Version>, current: Version) -> bool {
        current > seen.unwrap_or(self.from)
    }

    pub fn problems(&self, who: &str, out: &mut Vec<String>) {
        if !is_canvas_address(&self.canvas) {
            out.push(format!("{who}: made_by.canvas must be a generator:<id> address"));
        }
        if self.run == 0 {
            out.push(format!("{who}: made_by.run starts at one"));
        }
        if self.take == Some(0) {
            out.push(format!("{who}: made_by.take starts at one"));
        }
    }
}

/// A stored version the server stamps (a scene row's, a chapter's): what a base's `seen` names, in a scene row and in the
/// chapter's list alike.
pub type Version = u32;

/// What follows the base, per kind.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Follow {
    #[serde(default)]
    pub pieces: FollowMode,
    #[serde(default)]
    pub keys: FollowMode,
    #[serde(default)]
    pub cameras: FollowMode,
    #[serde(default)]
    pub script: FollowMode,
    #[serde(default)]
    pub timing: FollowMode,
}

/// What a change of the base does here: take applies it, ask holds it back for the review, never holds it back.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FollowMode {
    Take,
    #[default]
    Ask,
    Never,
}

/// The kinds of a base's changes, each with its own follow setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowKind {
    Pieces,
    Keys,
    Cameras,
    Script,
    Timing,
}

/// A storyfront's pick: which representation stands for the story scene there.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pick {
    /// `webtoon`, `show:<id>` or `experience:<id>`
    pub by: String,
    /// a representation's id in this story scene
    pub rep: String,
    /// how a picked scene is drawn; on a pick of a scene only, and required there
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
}

/// The Library address of the look Ink: a canvas from the scene's passes to one inked picture.
pub const INK: &str = "generator:ink";

/// The look Ink's name, as a deck refuses it.
pub const INK_NAME: &str = "Ink";

/// Whether `address` is a canvas's Library address, `generator:<id>`: the id a lowercase word of letters and digits,
/// `.`, `_` and `-` after the first.
pub fn is_canvas_address(address: &str) -> bool {
    let word = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    address.strip_prefix("generator:").is_some_and(|id| {
        let mut chars = id.chars();
        chars.next().is_some_and(word) && chars.all(|c| word(c) || matches!(c, '.' | '_' | '-'))
    })
}

/// How a picked scene is drawn, as stored: one of the three built-in looks by its word, or a look from the Library by
/// its canvas's address (`generator:<id>`), a canvas that ends in one picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Look {
    Builtin(SceneLook),
    Library(String),
}

impl Default for Look {
    fn default() -> Self {
        Self::Builtin(SceneLook::default())
    }
}

impl From<SceneLook> for Look {
    fn from(look: SceneLook) -> Self {
        Self::Builtin(look)
    }
}

impl Look {
    /// a stored word or address as a look; anything else is none
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "blocking" => Some(Self::Builtin(SceneLook::Blocking)),
            "previs" => Some(Self::Builtin(SceneLook::Previs)),
            "detail" => Some(Self::Builtin(SceneLook::Detail)),
            address if is_canvas_address(address) => Some(Self::Library(address.into())),
            _ => None,
        }
    }

    /// the stored word or address
    pub fn word(&self) -> &str {
        match self {
            Self::Builtin(look) => look.word(),
            Self::Library(address) => address,
        }
    }

    /// the built-in look, if it is one
    pub fn builtin(&self) -> Option<SceneLook> {
        match self {
            Self::Builtin(look) => Some(*look),
            Self::Library(_) => None,
        }
    }

    /// the name a person reads: a built-in look's label, Ink's name, another Library look's address
    pub fn name(&self) -> &str {
        match self {
            Self::Builtin(look) => look.label(),
            Self::Library(address) if address == INK => INK_NAME,
            Self::Library(address) => address,
        }
    }

    /// Why a deck built without this look does not draw it (RULES L3): refused by its name, never drawn in another look.
    pub fn refusal(&self) -> String {
        format!("The look {} is not built into this deck.", self.name())
    }
}

impl Serialize for Look {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.word())
    }
}

impl<'de> Deserialize<'de> for Look {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let word = String::deserialize(d)?;
        Self::parse(&word).ok_or_else(|| {
            serde::de::Error::custom(format!("the look {word:?} is neither blocking, previs, detail nor a Library look's generator:<id>"))
        })
    }
}

/// `generator:<id>`, as `is_canvas_address` reads it
#[cfg(feature = "schema")]
const CANVAS_PATTERN: &str = "^generator:[a-z0-9][a-z0-9._-]*$";

#[cfg(feature = "schema")]
impl schemars::JsonSchema for Look {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Look".into()
    }

    fn json_schema(g: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "How a picked scene is drawn: a built-in look by its word, or a Library look by its canvas's `generator:<id>`.",
            "anyOf": [g.subschema_for::<SceneLook>(), { "type": "string", "pattern": CANVAS_PATTERN }]
        })
    }
}

/// How a scene is drawn (unification LOOKS.md): grey clay, previs, or everything it has.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SceneLook {
    Blocking,
    Previs,
    #[default]
    Detail,
}

impl SceneLook {
    pub const ALL: [Self; 3] = [Self::Blocking, Self::Previs, Self::Detail];

    pub fn label(self) -> &'static str {
        match self { Self::Blocking => "Blocking", Self::Previs => "Previs", Self::Detail => "Detail" }
    }

    pub fn clips(self) -> bool { self != Self::Blocking }
    pub fn effects(self) -> bool { self == Self::Detail }
    pub fn fog(self) -> bool { self != Self::Blocking }
    pub fn clay(self) -> bool { self == Self::Blocking }

    /// the stored word
    pub fn word(&self) -> &'static str {
        match self {
            Self::Blocking => "blocking",
            Self::Previs => "previs",
            Self::Detail => "detail",
        }
    }
}

/// How a webtoon page reads its renderer (`renderer.type`): the slices stack vertically or stand
/// side by side (MODEL.md §2.7: a choice per webtoon scene; anything else reads as vertical).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageFlow {
    Vertical,
    Horizontal,
}

impl PageFlow {
    /// the stored `renderer.type` word
    pub fn word(&self) -> &'static str {
        match self {
            Self::Vertical => "vertical",
            Self::Horizontal => "horizontal",
        }
    }
}

/// What one slice of the page shows (#1111): another representation through `from` – a scene
/// through a camera, a still, a picture rep – the slice's own picture, or nothing (a slice
/// without a shot under it is allowed).
#[derive(Debug, Clone, PartialEq)]
pub enum SliceShows<'a> {
    /// `from: { rep, camera? }` resolved to a representation of the same story scene; `camera` is
    /// the camera shot a scene rep is seen through
    Rep(&'a Representation, Option<&'a str>),
    /// the slice's own drawn picture (`image`)
    Picture,
    /// no `from` and no picture: it stands empty
    Empty,
}

/// One slice of a webtoon page, in reading order.
#[derive(Debug, Clone, PartialEq)]
pub struct PageSlice<'a> {
    /// its place in the group's `slices` (0-based)
    pub index: usize,
    /// the story shot it lies under, when the slice names one
    pub shot: Option<&'a str>,
    /// its inline picture (`image`), when the slice has one
    pub image: Option<&'a str>,
    pub shows: SliceShows<'a>,
    /// the group's slice object itself, for everything the page does not read
    pub value: &'a Value,
}

/// A webtoon scene's page: its renderer's flow and its slices in reading order.
#[derive(Debug, Clone, PartialEq)]
pub struct Page<'a> {
    pub flow: PageFlow,
    pub slices: Vec<PageSlice<'a>>,
}

impl StoryScene {
    /// The page of one of its webtoon representations: `from` naming a representation held by this
    /// story scene shows that representation (a scene through `from.camera`, a still, a picture
    /// rep); without a `from` the slice's own `image` is its picture, and a slice may stand empty.
    /// None for a rep this scene does not hold or that is not a webtoon scene.
    pub fn page<'a>(&'a self, rep: &str) -> Option<Page<'a>> {
        let Representation::Webtoon { group, .. } = self.representations.iter().find(|r| r.id() == rep)? else {
            return None;
        };
        let flow = match group.get("renderer").and_then(|r| r["type"].as_str()) {
            Some("horizontal") => PageFlow::Horizontal,
            _ => PageFlow::Vertical,
        };
        let list = group
            .get("slices")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let slices = list
            .iter()
            .enumerate()
            .map(|(index, slice)| {
                let image = slice.get("image").and_then(Value::as_str).filter(|s| !s.is_empty());
                let shown = slice
                    .get("from")
                    .and_then(|from| from["rep"].as_str())
                    .and_then(|id| self.representations.iter().find(|rep| rep.id() == id));
                let shows = match shown {
                    Some(rep) => SliceShows::Rep(rep, slice["from"]["camera"].as_str().filter(|s| !s.is_empty())),
                    None if image.is_some() => SliceShows::Picture,
                    None => SliceShows::Empty,
                };
                PageSlice {
                    index,
                    shot: slice.get("shot").and_then(Value::as_str).filter(|s| !s.is_empty()),
                    image,
                    shows,
                    value: slice,
                }
            })
            .collect();
        Some(Page { flow, slices })
    }

    /// The concrete picture a slice's `from` shows, resolved against this scene's stored representations
    /// (#1111 unit 3: the server resolves, the reader reads – RULES A6, MODEL.md §2.9): a still or sketch rep
    /// shows its Library file (its `image:` ref's path), a scene through `from.camera` the still of the story
    /// shot that holds that camera (its `asset` slot, #1184). None when `from` names nothing with a file to
    /// serve (a script, song or video rep, a `generator:` ref, a camera no shot still answers) – the slice
    /// keeps its own fields, as before. The serve seam (`StoryScenes::forReader`) mirrors this rule in PHP;
    /// both are held to the same shared vectors (`fromPictures` in server/tests/fixtures/story/story.json).
    pub fn from_picture(&self, slice: &Value) -> Option<String> {
        let from = slice.get("from")?;
        let id = from.get("rep").and_then(Value::as_str)?;
        let file = |reference: &str| {
            reference.strip_prefix("image:").filter(|path| !path.is_empty()).map(str::to_string)
        };
        match self.representations.iter().find(|rep| rep.id() == id)? {
            Representation::Still { reference, .. } | Representation::Sketch { reference, .. } => file(reference),
            Representation::Scene { .. } => {
                let camera = from.get("camera").and_then(Value::as_str).filter(|c| !c.is_empty())?;
                self.shots
                    .iter()
                    .find(|shot| shot.camera.as_deref() == Some(camera))
                    .and_then(|shot| shot.rest.get("asset"))
                    .and_then(Value::as_str)
                    .and_then(file)
            }
            _ => None,
        }
    }
}

/// A shot of the story: its fields as the storyboard wrote them, pointing at a camera shot of a scene.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<String>,
    /// the master's version the picture slot's canvas instance took (`asset` a `generator:<id>` only)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<Pin>,
    /// the tempo of this shot; its own length is its `length`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing: Option<Timing>,
    #[serde(flatten)]
    #[cfg_attr(feature = "schema", schemars(with = "BTreeMap<String, Value>"))]
    pub rest: Map<String, Value>,
}

/// The tempo and the shots' lengths, carried down from the chapter to the story scene, the shot and the representation:
/// the level nearest the storyfront that sets one counts.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    /// beats per minute
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tempo: Option<f64>,
    /// a shot's id → its length in seconds, over the shot's own `length`; not on a shot
    #[serde(default, rename = "length", skip_serializing_if = "BTreeMap::is_empty")]
    pub lengths: BTreeMap<String, f64>,
}

/// The timing one shot plays with in one representation, and what of its base's timing waits for the review.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Timed {
    pub tempo: Option<f64>,
    /// seconds
    pub length: Option<f64>,
    /// the base's timing changes since `seen`, each with its fate by the setting for timing
    pub review: Vec<crate::follow::BaseChange>,
}

fn one_canon<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match Value::deserialize(d)? {
        Value::String(s) => Ok(s),
        Value::Array(marks) => Err(serde::de::Error::custom(format!(
            "a story scene has exactly one canon mark, not {} ({})",
            marks.len(),
            marks.iter().map(|m| m.as_str().map_or_else(|| m.to_string(), str::to_string)).collect::<Vec<_>>().join(", ")
        ))),
        other => Err(serde::de::Error::custom(format!("the canon is a representation's id, not {other}"))),
    }
}

impl Follow {
    pub fn is_ask(&self) -> bool {
        *self == Self::default()
    }

    /// the setting for one kind
    pub fn mode(&self, kind: FollowKind) -> FollowMode {
        match kind {
            FollowKind::Pieces => self.pieces,
            FollowKind::Keys => self.keys,
            FollowKind::Cameras => self.cameras,
            FollowKind::Script => self.script,
            FollowKind::Timing => self.timing,
        }
    }

    /// the setting for one kind changed (U8's per-kind selects)
    pub fn set(&mut self, kind: FollowKind, mode: FollowMode) {
        match kind {
            FollowKind::Pieces => self.pieces = mode,
            FollowKind::Keys => self.keys = mode,
            FollowKind::Cameras => self.cameras = mode,
            FollowKind::Script => self.script = mode,
            FollowKind::Timing => self.timing = mode,
        }
    }
}

impl Representation {
    pub fn id(&self) -> &str {
        match self {
            Self::Script { id, .. }
            | Self::Song { id, .. }
            | Self::Sketch { id, .. }
            | Self::Still { id, .. }
            | Self::Video { id, .. }
            | Self::Scene { id, .. }
            | Self::Webtoon { id, .. } => id,
        }
    }

    /// the stored word of its kind
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Script { .. } => "script",
            Self::Song { .. } => "song",
            Self::Sketch { .. } => "sketch",
            Self::Still { .. } => "still",
            Self::Video { .. } => "video",
            Self::Scene { .. } => "scene",
            Self::Webtoon { .. } => "webtoon",
        }
    }

    /// what it refers to (`scene:<id>`, `audio:<id>` …); a webtoon scene holds its own slices
    pub fn reference(&self) -> Option<&str> {
        match self {
            Self::Script { reference, .. }
            | Self::Song { reference, .. }
            | Self::Sketch { reference, .. }
            | Self::Still { reference, .. }
            | Self::Video { reference, .. }
            | Self::Scene { reference, .. } => Some(reference),
            Self::Webtoon { .. } => None,
        }
    }

    /// the group's fields of a webtoon scene
    pub fn group(&self) -> Option<&Map<String, Value>> {
        match self {
            Self::Webtoon { group, .. } => Some(group),
            _ => None,
        }
    }

    /// its base, when the chapter stores it (a scene's lives in its row)
    pub fn based(&self) -> Option<&Based> {
        match self {
            Self::Script { based, .. }
            | Self::Song { based, .. }
            | Self::Sketch { based, .. }
            | Self::Still { based, .. }
            | Self::Video { based, .. }
            | Self::Webtoon { based, .. } => based.as_ref(),
            Self::Scene { .. } => None,
        }
    }

    pub fn timing(&self) -> Option<&Timing> {
        match self {
            Self::Script { timing, .. }
            | Self::Song { timing, .. }
            | Self::Sketch { timing, .. }
            | Self::Still { timing, .. }
            | Self::Video { timing, .. }
            | Self::Scene { timing, .. }
            | Self::Webtoon { timing, .. } => timing.as_ref(),
        }
    }
}

impl Timing {
    fn problems(&self, who: &str, on_shot: bool, out: &mut Vec<String>) {
        if self.tempo.is_some_and(|t| !t.is_finite() || t <= 0.0) {
            out.push(format!("{who}: a tempo is a number of beats per minute above 0"));
        }
        if on_shot && !self.lengths.is_empty() {
            out.push(format!("{who}: a shot's own length is its `length`, not a timing's"));
        }
        for (shot, l) in &self.lengths {
            if !l.is_finite() || *l <= 0.0 {
                out.push(format!("{who}: the length of {shot} is a number of seconds above 0"));
            }
        }
    }
}

impl StoryChapter {
    /// A chapter document's story, or why it cannot be read. The groups went with the move to story scenes
    /// (server/migrations/mysql/2026-12-03-story-scenes): a document that still holds them is refused, not read.
    pub fn read(doc: &Value) -> Result<Self, Vec<String>> {
        if doc.get("groups").is_some() {
            return Err(vec!["a chapter holds story scenes, not groups".into()]);
        }
        if doc.get("scenes").is_none() {
            let bundles = doc.get("bundles").map_or(Ok(Uses::default()), |b| serde_json::from_value(b.clone()).map_err(|e| vec![format!("the chapter's bundles: {e}")]))?;
            return Ok(Self { number: doc.get("number").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()), timing: None, scenes: Vec::new(), spore_results: BTreeMap::new(), own_values: BTreeMap::new(), bundles });
        }
        serde_json::from_value(doc.clone()).map_err(|e| vec![e.to_string()])
    }

    /// Everything the core refuses in a chapter document, in words; empty = valid.
    pub fn problems_of(doc: &Value) -> Vec<String> {
        Self::read(doc).map_or_else(|problems| problems, |story| story.problems())
    }
}

fn slug(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric()) && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn chapter_representation(address: &str) -> Option<(u32, &str)> {
    let (n, id) = address.split_once('.')?;
    Some((n.parse().ok()?, slug(id).then_some(id)?))
}

/// Whether a stored source names a representation, locally or by chapter address.
pub fn is_representation_address(on: &str) -> bool {
    slug(on) || on.strip_prefix("chapter:").and_then(chapter_representation).is_some()
}

/// where a base lives, seen from this chapter
enum BaseAt<'a> {
    Here(&'a str),
    Elsewhere,
    Bad,
}

impl StoryChapter {
    fn base_at<'a>(&self, on: &'a str) -> BaseAt<'a> {
        let Some(address) = on.strip_prefix("chapter:") else {
            return BaseAt::Here(on);
        };
        let Some((n, id)) = chapter_representation(address) else { return BaseAt::Bad };
        if self.number == Some(n) {
            BaseAt::Here(id)
        } else {
            BaseAt::Elsewhere
        }
    }

    /// a representation of this chapter by its id
    pub fn representation(&self, id: &str) -> Option<&Representation> {
        self.scenes.iter().flat_map(|s| &s.representations).find(|r| r.id() == id)
    }

    /// the ids of this chapter's representations based on `id`, in reading order; bases in other
    /// chapters are not read here
    pub fn downstream(&self, id: &str) -> Vec<String> {
        self.scenes
            .iter()
            .flat_map(|s| &s.representations)
            .filter(|r| matches!(r.based().map(|b| self.base_at(&b.on)), Some(BaseAt::Here(base)) if base == id))
            .map(|r| r.id().to_string())
            .collect()
    }

    /// The timing story scene `scene`'s shot `shot` plays with in representation `rep` (none: the story scene's own
    /// timing). Nearest first: the representation, its base's timing as its setting for timing lets it through (take:
    /// the base as it is now; ask, never: the base as it was at `seen`, which `then` gives as a version of its chapter –
    /// without one, the base now), then the base's base the same way, the shot, the story scene, the chapter. A base in
    /// another chapter is not read here. None: no such story scene, shot or representation.
    pub fn timing(&self, scene: &str, shot: Option<&str>, rep: Option<&str>, then: &dyn Fn(&str, Version) -> Option<Representation>) -> Option<Timed> {
        use crate::follow::{BaseChange, Fate};
        let s = self.scenes.iter().find(|s| s.id == scene)?;
        let shot = match shot {
            Some(id) => Some(s.shots.iter().find(|x| x.id == id)?),
            None => None,
        };
        let mut nearer: Vec<Option<Timing>> = Vec::new();
        let mut review = Vec::new();
        if let Some(id) = rep {
            let mut at = s.representations.iter().find(|r| r.id() == id)?;
            nearer.push(at.timing().cloned());
            let mut passed = HashSet::from([at.id()]);
            while let Some(b) = at.based() {
                let BaseAt::Here(base_id) = self.base_at(&b.on) else { break };
                let Some(base) = self.representation(base_id).filter(|r| passed.insert(r.id())) else { break };
                let now = base.timing().cloned();
                let fate = Fate::of(b.follow.timing);
                let was = b.seen.and_then(|v| then(base_id, v)).map(|r| r.timing().cloned());
                nearer.push(match was {
                    Some(was) if was != now => {
                        if passed.len() == 2 {
                            let value = |t: &Option<Timing>| t.as_ref().and_then(|t| serde_json::to_value(t).ok());
                            review.push(BaseChange { at: vec!["timing".into()], kind: FollowKind::Timing, was: value(&was), now: value(&now), fate });
                        }
                        if fate == Fate::Taken { now } else { was }
                    }
                    _ => now,
                });
                at = base;
            }
        }
        let length_of = |t: &Option<Timing>| shot.and_then(|sh| t.as_ref()?.lengths.get(&sh.id).copied());
        let own_length = shot.and_then(|sh| sh.rest.get("length").and_then(Value::as_f64));
        let above = [shot.and_then(|sh| sh.timing.clone()), s.timing.clone(), self.timing.clone()];
        let tempo = nearer.iter().chain(&above).find_map(|t| t.as_ref()?.tempo);
        let length = nearer.iter().find_map(length_of).or(own_length).or_else(|| above[1..].iter().find_map(length_of));
        Some(Timed { tempo, length, review })
    }

    /// Everything the core refuses in this story, each in words naming where; empty = valid.
    pub fn problems(&self) -> Vec<String> {
        let mut out: Vec<String> = self.bundles.problems(false).into_iter().map(|p| format!("the chapter's bundles: {p}")).collect();
        if let Some(t) = &self.timing {
            t.problems("the chapter's timing", false, &mut out);
        }
        for s in &self.scenes {
            let shots: HashSet<&str> = s.shots.iter().map(|x| x.id.as_str()).collect();
            let mut timed: Vec<(String, &Timing)> = s.timing.iter().map(|t| (format!("{}: its timing", s.id), t)).collect();
            timed.extend(s.representations.iter().filter_map(|r| Some((format!("{}: the timing of \"{}\"", s.id, r.id()), r.timing()?))));
            for (who, t) in timed {
                t.problems(&who, false, &mut out);
                for shot in t.lengths.keys().filter(|k| !shots.contains(k.as_str())) {
                    out.push(format!("{who}: \"{shot}\" is no shot of this story scene"));
                }
            }
            for sh in &s.shots {
                if let Some(t) = &sh.timing {
                    t.problems(&format!("{}: the timing of shot \"{}\"", s.id, sh.id), true, &mut out);
                }
            }
        }
        let mut seen: HashSet<&str> = HashSet::new();
        let mut reps: HashMap<&str, &Representation> = HashMap::new();
        let scene_ids: HashSet<&str> = self.scenes.iter().map(|s| s.id.as_str()).collect();
        for s in &self.scenes {
            for id in std::iter::once(s.id.as_str()).chain(s.representations.iter().map(Representation::id)) {
                if !slug(id) {
                    out.push(format!("{}: \"{id}\" is not an address (letters, digits, - and _)", s.id));
                }
                if !seen.insert(id) {
                    out.push(format!("{}: the id \"{id}\" is taken twice in this chapter", s.id));
                }
            }
            for r in &s.representations {
                reps.entry(r.id()).or_insert(r);
            }
        }

        for s in &self.scenes {
            let holds = |id: &str| s.representations.iter().find(|r| r.id() == id);
            if s.representations.is_empty() {
                out.push(format!("{}: holds no representation, so its canon has nothing to mark", s.id));
            } else if holds(&s.canon).is_none() {
                out.push(format!("{}: the canon names \"{}\", which this story scene does not hold", s.id, s.canon));
            }
            for p in &s.picks {
                let who = format!("{}: the pick by {} of \"{}\"", s.id, p.by, p.rep);
                let front_ok = p.by == "webtoon"
                    || ["show:", "experience:"].iter().any(|f| p.by.strip_prefix(f).is_some_and(|id| !id.is_empty()));
                if !front_ok {
                    out.push(format!("{who}: a pick is made by the webtoon, a show:<id> or an experience:<id>"));
                }
                let Some(r) = holds(&p.rep) else {
                    out.push(format!("{who}: this story scene holds no such representation"));
                    continue;
                };
                match (r.kind(), &p.look) {
                    ("scene", None) => out.push(format!("{who}: a pick of a scene needs its look (blocking, previs, detail or a Library look)")),
                    ("scene", Some(_)) => {}
                    (kind, Some(_)) => out.push(format!("{who}: only a pick of a scene has a look, this is a {kind}")),
                    _ => {}
                }
                if p.by == "webtoon" && r.kind() != "webtoon" {
                    out.push(format!("{who}: the webtoon picks webtoon scenes only, this is a {}", r.kind()));
                }
            }
            for r in &s.representations {
                let Some(b) = r.based() else { continue };
                let who = format!("{}: \"{}\" is based on \"{}\"", s.id, r.id(), b.on);
                if let Some(made_by) = &b.made_by {
                    made_by.problems(&who, &mut out);
                }
                match self.base_at(&b.on) {
                    BaseAt::Bad => out.push(format!("{who}, which is neither an id nor chapter:<n>.<id>")),
                    BaseAt::Elsewhere => {}
                    BaseAt::Here(id) if reps.contains_key(id) => {}
                    BaseAt::Here(id) if scene_ids.contains(id) => {
                        out.push(format!("{who}, a story scene; a base is a representation"))
                    }
                    BaseAt::Here(id) if b.made_by.is_some() && slug(id) => {}
                    BaseAt::Here(_) => out.push(format!("{who}, which this chapter does not hold")),
                }
            }
            for r in &s.representations {
                let Representation::Webtoon { id, group, .. } = r else { continue };
                for (i, slice) in group.get("slices").and_then(Value::as_array).into_iter().flatten().enumerate() {
                    let Some(shown) = slice.get("from").and_then(|f| f["rep"].as_str()) else { continue };
                    let who = format!("{}: slice {} of \"{}\"", s.id, i + 1, id);
                    if shown == id {
                        out.push(format!("{who}: a slice cannot show the webtoon scene it belongs to"));
                        continue;
                    }
                    let Some(rep) = holds(shown) else {
                        out.push(format!("{who}: shows \"{shown}\", which this story scene does not hold"));
                        continue;
                    };
                    match rep.kind() {
                        "scene" if slice["from"]["camera"].as_str().is_none_or(str::is_empty) => {
                            out.push(format!("{who}: a scene shows through a camera (from.camera)"));
                        }
                        "webtoon" => {
                            out.push(format!("{who}: a slice shows a scene, a still or a picture – not a webtoon scene"));
                        }
                        _ => {}
                    }
                }
            }
        }
        out.extend(self.loops(&reps));
        out
    }

    /// every loop of bases inside this chapter, once each
    fn loops(&self, reps: &HashMap<&str, &Representation>) -> Vec<String> {
        let base: HashMap<&str, &str> = reps
            .iter()
            .filter_map(|(id, r)| match self.base_at(&r.based()?.on) {
                BaseAt::Here(b) if reps.contains_key(b) => Some((*id, b)),
                _ => None,
            })
            .collect();
        let mut reported: HashSet<&str> = HashSet::new();
        let mut out = Vec::new();
        let order: Vec<&str> = self.scenes.iter().flat_map(|s| s.representations.iter().map(Representation::id)).collect();
        for start in order {
            let mut path = vec![start];
            let mut at = start;
            while let Some(&next) = base.get(at) {
                if let Some(i) = path.iter().position(|p| *p == next) {
                    let ring = &path[i..];
                    if ring.iter().all(|r| reported.insert(*r)) {
                        let mut words: Vec<&str> = ring.to_vec();
                        words.push(next);
                        out.push(format!("\"based on\" runs in a loop: {}", words.join(" > ")));
                    }
                    break;
                }
                path.push(next);
                at = next;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn vectors() -> Vec<Value> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/tests/fixtures/story/story.json");
        let text = std::fs::read_to_string(path).expect("the shared story vectors");
        let v: Value = serde_json::from_str(&text).unwrap();
        v["cases"].as_array().unwrap().clone()
    }

    #[test]
    fn the_shared_vectors_answer_as_recorded() {
        let cases = vectors();
        assert!(cases.len() >= 8);
        let mut wrong = Vec::new();
        for c in cases {
            let name = c["name"].as_str().unwrap();
            let want: Vec<String> = serde_json::from_value(c["problems"].clone()).unwrap();
            let got = StoryChapter::problems_of(&c["chapter"]);
            println!("{name}: {}", if got.is_empty() { "valid".to_string() } else { serde_json::to_string(&got).unwrap() });
            if got != want {
                wrong.push(name.to_string());
            }
        }
        assert!(wrong.is_empty(), "answered otherwise than recorded: {wrong:?}");
    }

    #[test]
    fn a_valid_story_round_trips_unchanged() {
        for c in vectors().into_iter().filter(|c| c["problems"].as_array().unwrap().is_empty()) {
            if let Ok(story) = StoryChapter::read(&c["chapter"]) {
                let back = serde_json::to_value(&story).unwrap();
                assert_eq!(back["scenes"], c["chapter"]["scenes"], "{}", c["name"]);
            }
        }
    }

    #[test]
    fn a_look_is_a_built_in_word_or_a_library_address_and_is_refused_by_its_name() {
        for word in ["blocking", "previs", "detail", INK, "generator:my-look.2"] {
            let look: Look = serde_json::from_value(json!(word)).unwrap();
            assert_eq!(serde_json::to_value(&look).unwrap(), json!(word), "stored as it was written");
        }
        assert_eq!(Look::parse("previs"), Some(Look::Builtin(SceneLook::Previs)));
        assert_eq!(Look::parse(INK).and_then(|l| l.builtin()), None);
        for bad in ["Detail", "toon", "generator:", "generator:Ink", "ink", "scene:ink"] {
            assert!(serde_json::from_value::<Look>(json!(bad)).is_err(), "{bad}");
        }
        assert_eq!(Look::parse(INK).unwrap().refusal(), "The look Ink is not built into this deck.");
        assert_eq!(Look::parse("generator:x").unwrap().refusal(), "The look generator:x is not built into this deck.");
        assert_eq!(Look::default(), Look::Builtin(SceneLook::Detail));
    }

    #[test]
    fn picking_and_keeping_record_different_base_versions() {
        let mut based: Based = serde_json::from_value(json!({ "on": "blocking", "seen": 3 })).unwrap();
        let made_by: MadeBy = serde_json::from_value(json!({
            "canvas": "generator:render", "version": 2, "run": 7, "from": 4
        })).unwrap();
        based.pick_made(made_by.clone());
        assert_eq!(based.seen, Some(4));
        assert!(!made_by.base_needs_review(based.seen, 4));
        assert!(made_by.base_needs_review(based.seen, 6));
        based.keep_made(6);
        based.keep_made(5);
        assert_eq!(based.seen, Some(6));
        assert_eq!(based.made_by.as_ref(), Some(&made_by));
        assert!(!made_by.base_needs_review(based.seen, 6));
        assert!(made_by.base_needs_review(based.seen, 7));
        based.pick_made(MadeBy { run: 8, take: Some(1), from: 7, ..made_by });
        assert_eq!(based.seen, Some(7));
    }

    #[test]
    fn a_chapter_names_the_bundles_it_adds_and_leaves_out() {
        let doc = json!({ "number": 3, "scenes": [], "bundles": { "add": ["rough"], "leave": ["shipped"] } });
        assert_eq!(StoryChapter::read(&doc).unwrap().bundles.add, ["rough"]);
        assert!(StoryChapter::problems_of(&doc).is_empty(), "{:?}", StoryChapter::problems_of(&doc));
        let p = StoryChapter::problems_of(&json!({ "number": 3, "bundles": { "add": ["rough", "rough"] } }));
        assert!(p.iter().any(|x| x.starts_with("the chapter's bundles:") && x.contains("twice")), "{p:?}");
        assert!(StoryChapter::problems_of(&json!({ "number": 3, "scenes": [], "bundles": { "use": [] } })).len() == 1);
        let stored = serde_json::to_value(StoryChapter::read(&json!({ "number": 3, "scenes": [] })).unwrap()).unwrap();
        assert!(stored.get("bundles").is_none(), "none of its own is not stored");
    }

    fn timed_story() -> StoryChapter {
        serde_json::from_value(json!({
            "number": 3, "timing": { "tempo": 96 },
            "scenes": [{
                "id": "story-25", "canon": "blocking",
                "representations": [
                    { "kind": "scene", "id": "blocking", "ref": "scene:b", "timing": { "tempo": 100, "length": { "sb-2": 6 } } },
                    { "kind": "webtoon", "id": "webtoon-1", "based": { "on": "blocking", "seen": 1, "follow": { "timing": "take" } }, "slices": [] },
                    { "kind": "webtoon", "id": "webtoon-2", "based": { "on": "blocking", "seen": 1, "follow": { "timing": "never" } }, "timing": { "length": { "sb-1": 2.5 } }, "slices": [] },
                    { "kind": "webtoon", "id": "webtoon-3", "based": { "on": "blocking", "seen": 1 }, "slices": [] },
                    { "kind": "sketch", "id": "sketch", "ref": "image:s" }
                ],
                "shots": [{ "id": "sb-1", "length": 4 }, { "id": "sb-2", "length": 3, "timing": { "tempo": 120 } }]
            }]
        }))
        .unwrap()
    }

    #[test]
    fn timing_is_carried_down_and_the_level_nearer_the_storyfront_wins() {
        let story = timed_story();
        assert_eq!(story.problems(), Vec::<String>::new());
        let none = |_: &str, _: Version| None;
        let at = |shot: Option<&str>, rep: Option<&str>| {
            let t = story.timing("story-25", shot, rep, &none).unwrap();
            (t.tempo, t.length)
        };
        assert_eq!(at(None, None), (Some(96.0), None), "the chapter's tempo, carried down");
        assert_eq!(at(Some("sb-1"), None), (Some(96.0), Some(4.0)), "the shot's own length");
        assert_eq!(at(Some("sb-2"), None), (Some(120.0), Some(3.0)), "the shot's tempo over the chapter's");
        assert_eq!(at(Some("sb-1"), Some("sketch")), (Some(96.0), Some(4.0)), "a representation without timing takes what is above");
        assert_eq!(at(Some("sb-2"), Some("blocking")), (Some(100.0), Some(6.0)), "the representation's over the shot's");
        assert_eq!(at(Some("sb-2"), Some("webtoon-1")), (Some(100.0), Some(6.0)), "its base's, taken");
        assert_eq!(at(Some("sb-1"), Some("webtoon-2")), (Some(100.0), Some(2.5)), "its own length over everything");
        assert_eq!(story.timing("story-25", Some("sb-9"), None, &none), None);
    }

    #[test]
    fn a_bases_timing_changes_follow_the_setting_for_timing() {
        use crate::follow::Fate;
        let story = timed_story();
        let earlier: Representation = serde_json::from_value(json!({ "kind": "scene", "id": "blocking", "ref": "scene:b", "timing": { "tempo": 90 } })).unwrap();
        let then = |id: &str, v: Version| (id == "blocking" && v == 1).then(|| earlier.clone());
        let read = |rep: &str| story.timing("story-25", Some("sb-2"), Some(rep), &then).unwrap();
        let fates = |t: &Timed| t.review.iter().map(|c| (c.kind, c.fate, c.was.as_ref().map(|w| w["tempo"].clone()))).collect::<Vec<_>>();
        let taken = read("webtoon-1");
        assert_eq!((taken.tempo, taken.length), (Some(100.0), Some(6.0)), "take: the base now");
        assert_eq!(fates(&taken), [(FollowKind::Timing, Fate::Taken, Some(json!(90.0)))]);
        let never = read("webtoon-2");
        assert_eq!((never.tempo, never.length), (Some(90.0), Some(3.0)), "never: the base as it was; the shot's length then counts");
        assert_eq!(fates(&never)[0].1, Fate::NotTaken);
        let asked = read("webtoon-3");
        assert_eq!((asked.tempo, fates(&asked)[0].1), (Some(90.0), Fate::Waiting), "ask, the default: held back for the review");
    }

    #[test]
    fn what_the_core_refuses_in_timing() {
        let mut v = serde_json::to_value(timed_story()).unwrap();
        v["timing"]["tempo"] = json!(0);
        v["scenes"][0]["shots"][1]["timing"]["length"] = json!({ "sb-1": 2 });
        v["scenes"][0]["representations"][0]["timing"]["length"]["sb-7"] = json!(-1);
        assert_eq!(
            StoryChapter::problems_of(&v),
            [
                "the chapter's timing: a tempo is a number of beats per minute above 0",
                "story-25: the timing of \"blocking\": the length of sb-7 is a number of seconds above 0",
                "story-25: the timing of \"blocking\": \"sb-7\" is no shot of this story scene",
                "story-25: the timing of shot \"sb-2\": a shot's own length is its `length`, not a timing's",
            ]
        );
    }

    #[test]
    fn an_old_chapter_of_groups_is_refused() {
        let doc = json!({ "number": 3, "groups": [{ "id": "scene-25", "slices": [] }] });
        assert_eq!(StoryChapter::read(&doc), Err(vec!["a chapter holds story scenes, not groups".to_string()]));
        assert_eq!(StoryChapter::read(&json!({ "number": 3 })).map(|s| s.scenes.len()), Ok(0));
    }

    /// a chapter with a webtoon scene of three slices: one through the blocking's camera, one a
    /// still rep, one with only its picture, one empty – a slice without a shot is allowed
    fn page_story(slices: Value) -> StoryChapter {
        serde_json::from_value(json!({
            "number": 3,
            "scenes": [{
                "id": "story-25", "canon": "blocking",
                "representations": [
                    { "kind": "scene", "id": "blocking", "ref": "scene:b" },
                    { "kind": "still", "id": "still", "ref": "image:st-1" },
                    { "kind": "webtoon", "id": "page", "renderer": { "type": "horizontal" }, "slices": slices }
                ],
                "shots": [{ "id": "sb-25-1", "camera": "wide" }]
            }]
        }))
        .unwrap()
    }

    #[test]
    fn the_page_reads_its_flow_and_what_each_slice_shows() {
        let story = page_story(json!([
            { "from": { "rep": "blocking", "camera": "close" }, "shot": "sb-25-1" },
            { "from": { "rep": "still" }, "image": "a/2.webp", "width": 390, "height": 624 },
            { "image": "a/3.webp", "width": 390, "height": 300 },
            {}
        ]));
        let scene = &story.scenes[0];
        let page = scene.page("page").unwrap();
        assert_eq!(page.flow, PageFlow::Horizontal, "the group's renderer chooses the flow");
        assert_eq!(page.slices.len(), 4);
        match &page.slices[0].shows {
            SliceShows::Rep(rep, camera) => {
                assert_eq!((rep.id(), rep.kind()), ("blocking", "scene"));
                assert_eq!(*camera, Some("close"));
            }
            shows => panic!("slice 1 shows the blocking through a camera, not {shows:?}"),
        }
        assert_eq!(page.slices[0].shot, Some("sb-25-1"));
        match &page.slices[1].shows {
            SliceShows::Rep(rep, camera) => {
                assert_eq!((rep.id(), rep.kind()), ("still", "still"));
                assert_eq!(*camera, None);
            }
            shows => panic!("slice 2 shows the still, not {shows:?}"),
        }
        assert!(matches!(page.slices[2].shows, SliceShows::Picture), "a slice without a from shows its picture");
        assert!(matches!(page.slices[3].shows, SliceShows::Empty), "a slice without a shot or picture stands empty");
        assert_eq!(scene.page("still"), None, "a rep that is not a webtoon scene has no page");
        assert_eq!(scene.page("page").unwrap().slices[2].image, Some("a/3.webp"));
    }

    #[test]
    fn a_slice_from_names_a_rep_of_the_same_story_scene() {
        for (slice, want) in [
            (json!({ "from": { "rep": "blocking" } }), "a scene shows through a camera (from.camera)"),
            (json!({ "from": { "rep": "page" } }), "a slice cannot show the webtoon scene it belongs to"),
            (json!({ "from": { "rep": "nowhere" } }), "shows \"nowhere\", which this story scene does not hold"),
        ] {
            let story = page_story(json!([slice]));
            let problems = story.problems();
            assert!(problems.iter().any(|p| p.contains(want)), "{want}: got {problems:?}");
        }
        let story = page_story(json!([{ "from": { "rep": "blocking", "camera": "close" } }]));
        assert!(story.problems().is_empty(), "{:?}", story.problems());
    }

    /// the shared vector with a renderer-less webtoon scene and a from-slice (#1111 u4): the page reads
    /// vertical as the reader does, and the from-slice needs no image of its own
    #[test]
    fn a_page_without_a_renderer_reads_vertical_and_a_from_slice_needs_no_image() {
        let case = vectors()
            .into_iter()
            .find(|c| c["name"].as_str().is_some_and(|n| n.contains("without a renderer")))
            .expect("the vector case");
        assert_eq!(case["problems"], json!([]), "the vector records no problems");
        let story = StoryChapter::read(&case["chapter"]).unwrap();
        let page = story.scenes[0].page("scene-31").unwrap();
        assert_eq!(page.flow, PageFlow::Vertical, "no renderer reads vertical, as in the reader");
        assert!(matches!(&page.slices[0].shows, SliceShows::Rep(rep, Some("wide")) if rep.id() == "story-31-blocking"));
        assert!(page.slices[0].image.is_none(), "a from-slice carries no image");
        assert!(matches!(page.slices[2].shows, SliceShows::Picture));
    }

    #[test]
    fn a_from_slice_resolves_to_its_representations_file_at_serve_time() {
        // the shared vectors' `fromPictures` (a webtoon rep id -> the concrete file each slice shows, null =
        // nothing to serve): what `StoryScene::from_picture` answers here, the server's `forReader` serves.
        let mut read = 0;
        for case in vectors().into_iter().filter(|c| c.get("fromPictures").is_some()) {
            let story = StoryChapter::read(&case["chapter"]).unwrap();
            for (rep, want) in case["fromPictures"].as_object().unwrap() {
                let scene = story
                    .scenes
                    .iter()
                    .find(|s| s.representations.iter().any(|r| r.id() == rep))
                    .unwrap_or_else(|| panic!("the scene holding {rep}"));
                let Representation::Webtoon { group, .. } =
                    scene.representations.iter().find(|r| r.id() == rep).unwrap()
                else {
                    panic!("{rep} is not a webtoon scene");
                };
                let slices = group.get("slices").and_then(Value::as_array).unwrap();
                for (i, slice) in slices.iter().enumerate() {
                    assert_eq!(
                        scene.from_picture(slice).as_deref(),
                        want.get(i).and_then(Value::as_str),
                        "slice {} of {rep}",
                        i + 1
                    );
                }
            }
            read += 1;
        }
        assert!(read >= 1, "a vector case pins the serve-time resolution");
    }

    /// #1111 unit 7 — the proof: the page Story places and orders is the page the reader is served. The shared
    /// vectors' `servedPage` records the served form's reading of one chapter (what `StoryScenes::forReader`
    /// serves, pinned by StoryScenesTest; read live by scripts/dev/story-reader-check.mjs): per slice in reading
    /// order the flow, the place, the from-resolution and the size agree with `StoryScene::page` — Story's
    /// Page panel and the reader read the same slices the same way.
    #[test]
    fn the_page_story_places_is_the_page_the_reader_is_served() {
        let mut read = 0;
        for case in vectors().into_iter().filter(|c| c.get("servedPage").is_some()) {
            let story = StoryChapter::read(&case["chapter"]).unwrap();
            for (rep, served) in case["servedPage"].as_object().unwrap() {
                let scene = story
                    .scenes
                    .iter()
                    .find(|s| s.representations.iter().any(|r| r.id() == rep))
                    .unwrap_or_else(|| panic!("the scene holding {rep}"));
                let page = scene.page(rep).expect("the webtoon scene's page");
                assert_eq!(page.flow.word(), served["flow"].as_str().unwrap(), "the flow of {rep}");
                let want = served["slices"].as_array().unwrap();
                assert_eq!(page.slices.len(), want.len(), "{rep} reads its slices in order");
                for (i, want) in want.iter().enumerate() {
                    let slice = &page.slices[i];
                    assert_eq!(slice.index, i, "slice {} of {rep} reads at its place", i + 1);
                    // what the slice shows is what the reader is served: the from-resolution (unit 3), else its own picture
                    let shown = scene.from_picture(slice.value).or_else(|| slice.image.map(str::to_string));
                    match want.get("image").and_then(Value::as_str) {
                        Some(served_image) => assert_eq!(
                            shown.as_deref(),
                            Some(served_image),
                            "slice {} of {rep} shows what the reader is served",
                            i + 1
                        ),
                        None => assert!(
                            scene.from_picture(slice.value).is_none() && slice.image.is_none(),
                            "slice {} of {rep} is served with no picture, as Story reads it",
                            i + 1
                        ),
                    }
                    assert_eq!(slice.value.get("width"), want.get("width"), "slice {} of {rep} keeps its width", i + 1);
                    assert_eq!(slice.value.get("height"), want.get("height"), "slice {} of {rep} keeps its height", i + 1);
                }
            }
            read += 1;
        }
        assert!(read >= 1, "a vector case pins the served page");
    }
}
