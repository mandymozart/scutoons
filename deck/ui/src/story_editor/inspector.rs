//! A representation's Inspector: origin, provenance, downstream representations, picks and fields.
//! Values come from the chapter draft; edits use the one draft mechanism in edits.rs.
use super::edits::{ReviewAction, ReviewEdit, ReviewFate, ReviewRow};
use super::{DraftTarget, ScriptRequest, Story};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::{self, fit_sans};
use deck_story::story::{Based, Follow, FollowKind, FollowMode, Representation, StoryChapter, StoryScene, Timing};
use serde_json::{json, Value};

/// a pressable control of the Inspector
#[derive(Clone, Debug, PartialEq)]
pub enum InspectorPress {
    /// move the origin mark to the shown representation; nothing else moves
    MakeOrigin,
    Rendering { by: String, look: deck_story::story::SceneLook },
    /// open the piece the shown representation points at
    Open,
    /// Focus the script text held by this chapter draft.
    EditScript,
    ScriptCursor(usize),
    /// attach a piece of this kind to the story scene
    Attach(Piece),
    /// show the representation based on this one
    Focus(String),
    /// open the representation's spore canvas in the Story workspace's Canvas float (#1114)
    Canvas,
    /// Open one inline webtoon slice's picture slot.
    SliceCanvas(usize),
    /// an edit of the picked slice of a webtoon scene's page (#1111): what it shows, the camera a
    /// scene shows through, the shot it lies under, its size
    Slice(usize, SliceChange),
    /// the follow setting of one kind of a reviewed scene's base (U8's per-kind selects)
    ReviewFollow { kind: FollowKind, mode: FollowMode },
    /// answer one listed change of the base: take it over, or keep what the row reads
    ReviewAnswer { at: Vec<String>, take: bool },
    /// every waiting change of the base taken at once
    ReviewTakeAll,
    /// the review closes: what is not taken stays as the row reads it
    Reviewed,
    /// a listed change picked: its before/after shows under the lists
    ReviewPick(Vec<String>),
    /// the language the picked shot's action shows in (#1184, shot.rs)
    ActionLocale(String),
    /// focus the picked shot's action text
    EditAction,
    /// the picked shot's action text, the cursor placed at this byte
    ActionCursor(usize),
    /// the picked shot's view: one of `deck_story::shot::VIEWS`, or none
    View(Option<&'static str>),
    /// the picked shot's picture slot (#1184): its row, where a file dropped on it is uploaded into the slot
    PictureRow,
    /// the slot's Library pick: a file or a canvas for the shot's picture
    PictureLibrary,
    /// the slot's spore canvas in the Canvas float
    PictureCanvas,
    /// beside a canvas: a line of an own value, the cursor placed at this byte (focusing the line)
    OwnCursor { name: String, part: Option<String>, at: usize },
    /// beside a canvas: the line's value taken back, the master's again
    OwnClear { name: String, part: Option<String> },
    /// beside a canvas: a version's scene opened in the Scene workspace
    OpenResult(String),
}

/// One change of a picked slice (`InspectorPress::Slice`), as the creator's slice editor maps it:
/// what it shows (`from: { rep, camera? }` – a scene through a camera, a still, a picture rep – or
/// its own picture, or nothing), the storyboard shot it lies under, and its frame's size.
#[derive(Clone, Debug, PartialEq)]
pub enum SliceChange {
    /// show this representation of the same story scene (`slice.from.rep`); a scene rep also asks
    /// for `from.camera` (the first story shot's camera when the slice has none yet)
    Rep(String),
    /// show the slice's own picture: `from` goes, the image stays (the canvas fills it)
    Picture,
    /// stand empty: `from` and the picture go
    Empty,
    /// the camera shot the shown scene rep is seen through (`slice.from.camera`)
    Camera(String),
    /// the storyboard shot the slice lies under (`slice.shot`), none = it stands alone
    Shot(Option<String>),
    /// the slice's size in the group (`width` / `height` px)
    Size(f64, f64),
}

/// the piece kinds a story scene takes: script, song, sketch, still, video
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Script,
    Song,
    Sketch,
    Still,
    Video,
}

impl Piece {
    pub const ALL: [Piece; 5] = [Self::Script, Self::Song, Self::Sketch, Self::Still, Self::Video];

    /// the stored `kind` word
    pub fn kind(self) -> &'static str {
        match self {
            Self::Script => "script",
            Self::Song => "song",
            Self::Sketch => "sketch",
            Self::Still => "still",
            Self::Video => "video",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Script => "Script",
            Self::Song => "Song",
            Self::Sketch => "Sketch",
            Self::Still => "Still",
            Self::Video => "Video",
        }
    }

    /// the kind word of the Library file it is attached from, for the host's picker; a script is not a file –
    /// it attaches from a proven season script's scene pick (`story.script_request` / `script_pick`)
    pub fn file(self) -> Option<&'static str> {
        match self {
            Self::Script => None,
            Self::Song => Some("audio"),
            Self::Sketch | Self::Still => Some("image"),
            Self::Video => Some("video"),
        }
    }

    /// whether `reference` is an existing asset key a piece of this kind stores (the `ref` shapes of deck-story's
    /// model, never a fabricated id)
    pub fn accepts(self, reference: &str) -> bool {
        match self {
            Self::Script => reference.starts_with("season-script:"),
            Self::Song => reference.starts_with("audio:"),
            Self::Sketch | Self::Still => {
                reference.starts_with("image:") || reference.starts_with("generator:")
            }
            Self::Video => reference.starts_with("video:"),
        }
    }
}

/// what an Inspector press answered
#[derive(Clone, Debug, PartialEq)]
pub enum InspectorAnswer {
    /// the chapter draft carries the change; a save follows
    Edited,
    /// open this deck address (`scene:<id>`, `audio:<id>` …); the native host opens its tab,
    /// a wasm host reads `story.open_request`
    Open(String),
    /// choose an existing file of this piece kind: `story.attach_request` carries it to the host's picker,
    /// whose answer calls `attach_piece` with the chosen asset's key
    Choose(Piece),
    /// the slot's spore canvas opened in the Story workspace's Canvas float (#1114)
    Canvas,
    /// nothing changed: the status says why, or the press did not apply
    Ignored,
}

/// The host supplies the results core's orphan check without a UI → spores → space → UI cycle.
pub type ReviewLookup = fn(&Value, &str, &str, &str) -> Result<Option<bool>, String>;

/// The Inspector's read model for one representation, also what the tests see.
#[derive(Clone, Debug, PartialEq)]
pub struct InspectorView {
    /// its stored `kind` word
    pub kind: &'static str,
    pub id: String,
    /// it is the story scene's origin: the mark new work starts from
    pub origin: bool,
    /// its "based on", if the chapter stores one (a scene's lives in its row)
    pub based: Option<Based>,
    pub based_rows: Vec<(String, String)>,
    /// the ids of this chapter's representations based on it
    pub downstream: Vec<String>,
    /// the storyfronts that pick it (`webtoon`, `show:<id>`, `experience:<id>`), each with its look if it has one
    pub picks: Vec<String>,
    pub rendering: Vec<(String, deck_story::story::SceneLook)>,
    /// its own fields, (label, value) rows
    pub fields: Vec<(String, String)>,
    pub script_text: Option<String>,
    pub script_cursor: Option<usize>,
    pub script_selection: Option<(usize, usize)>,
    /// Picture slots in an inline webtoon representation, in reading order.
    pub slice_pictures: Vec<String>,
    /// the slice picked on the page or the strip, with the choices its edits offer (#1111)
    pub slice: Option<SliceSection>,
    /// where its piece opens in the deck, if anywhere
    pub open: Option<String>,
    /// why `open` is none (a webtoon scene holds its own slices)
    pub open_note: Option<&'static str>,
    /// the review of its scene row's base (U8), when the row follows one
    pub review: Option<ReviewSection>,
}

/// The picked slice's editable section of the Inspector (#1111, the creator's slice editor): what
/// it shows and the choices each row offers.
#[derive(Clone, Debug, PartialEq)]
pub struct SliceSection {
    /// its place in the group's `slices` (0-based)
    pub index: usize,
    /// the representations it may show (`id`, `kind`): every rep of the same story scene but a
    /// webtoon scene (a slice never shows a webtoon scene, and never its own page)
    pub reps: Vec<(String, &'static str)>,
    /// what it shows now: a rep id, `None` = its picture or empty
    pub shows: Option<String>,
    /// it has a picture of its own (`image`)
    pub has_picture: bool,
    /// the camera shot ids a shown scene rep may be seen through: the story shots' cameras, the
    /// stored one kept if it is not among them
    pub cameras: Vec<String>,
    /// `from.camera` as stored (a scene rep shown without one fails the check on save)
    pub camera: Option<String>,
    /// the storyboard shot ids it may lie under
    pub shots: Vec<String>,
    /// `slice.shot` as stored
    pub shot: Option<String>,
    /// its stored `width` / `height` (the reader's standard 390 × 624 when unset)
    pub size: (f64, f64),
}

/// The review section of an Inspector: what follows the base per kind, and its changes since `seen` in their
/// three groups – the waiting, the not taken and the taken.
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewSection {
    /// the base scene's id
    pub base: String,
    /// the base's version the row last took or reviewed
    pub seen: Option<u32>,
    /// the setting per kind
    pub follow: Follow,
    /// ask: held back until the review answers it
    pub waiting: Vec<ReviewRow>,
    /// never: held back, listed
    pub not_taken: Vec<ReviewRow>,
    /// taken automatically, each undoable
    pub taken: Vec<ReviewRow>,
    /// the change the before/after rows show
    pub picked: Option<Vec<String>>,
}

impl ReviewSection {
    /// the follow kinds in their stored order, with their words on screen
    pub const KINDS: [(FollowKind, &'static str); 5] = [
        (FollowKind::Pieces, "pieces"),
        (FollowKind::Keys, "keys"),
        (FollowKind::Cameras, "cameras"),
        (FollowKind::Script, "script"),
        (FollowKind::Timing, "timing"),
    ];
}

/// the select's choices, in the order they sit on screen
const MODES: [FollowMode; 3] = [FollowMode::Take, FollowMode::Ask, FollowMode::Never];

/// the scene row the representation points at (`scene:<id>`; a versioned `scene:<id>@<n>` is not edited here)
fn scene_row_id(rep: &Representation) -> Option<&str> {
    let Representation::Scene { reference, .. } = rep else { return None };
    reference.strip_prefix("scene:").filter(|id| !id.contains('@'))
}

/// The Inspector's content for the shown representation; `chapter` for the downstream list.
pub fn inspector_view(chapter: Option<&StoryChapter>, scene: &StoryScene, rep: &Representation) -> InspectorView {
    let (open, open_note) = open_target(rep);
    let mut fields: Vec<(String, String)> = Vec::new();
    match rep {
        Representation::Script { reference, scene: number, .. } => {
            fields.push(("piece".into(), reference.clone()));
            fields.push(("scene".into(), number.to_string()));
        }
        Representation::Song { reference, at, .. } | Representation::Video { reference, at, .. } => {
            fields.push(("piece".into(), reference.clone()));
            fields.push(("at".into(), at.map_or("from the timeline".into(), num)));
        }
        Representation::Sketch { reference, .. } | Representation::Still { reference, .. } | Representation::Scene { reference, .. } => {
            fields.push(("piece".into(), reference.clone()));
        }
        Representation::Webtoon { group, .. } => {
            fields.push(("slices".into(), group.get("slices").and_then(Value::as_array).map_or(0, Vec::len).to_string()));
            if let Some(renderer) = group.get("renderer").and_then(|r| r["type"].as_str()) {
                fields.push(("renderer".into(), renderer.into()));
            }
        }
    }
    if let Some(timing) = rep.timing() {
        fields.push(("timing".into(), timing_text(timing)));
    }
    let picks = scene
        .picks
        .iter()
        .filter(|pick| pick.rep == rep.id())
        .map(|pick| match &pick.look {
            Some(look) => format!("{} ({})", pick.by, look.word()),
            None => pick.by.clone(),
        })
        .collect();
    let downstream = chapter.map_or_else(Vec::new, |chapter| chapter.downstream(rep.id()));
    InspectorView {
        kind: rep.kind(),
        id: rep.id().into(),
        origin: scene.canon == rep.id(),
        based: rep.based().cloned(),
        based_rows: rep.based().map(based_rows).unwrap_or_default(),
        downstream,
        picks,
        rendering: scene.picks.iter().filter(|pick| pick.rep == rep.id())
            .filter_map(|pick| Some((pick.by.clone(), pick.look?))).collect(),
        fields,
        script_text: None,
        script_cursor: None,
        script_selection: None,
        slice_pictures: match rep {
            Representation::Webtoon { group, .. } => group.get("slices").and_then(Value::as_array)
                .map(|slices| slices.iter().map(|slice| slice.get("image").and_then(Value::as_str).unwrap_or("").to_string()).collect())
                .unwrap_or_default(),
            _ => Vec::new(),
        },
        slice: None,
        open,
        open_note,
        review: None,
    }
}

/// Where a representation's piece opens: a deck address for the piece kinds that hold one; a script piece opens
/// its `season-script:<toon>:<n>` in the Script view; the Inspector edits its chapter-local text.
fn open_target(rep: &Representation) -> (Option<String>, Option<&'static str>) {
    match rep {
        Representation::Webtoon { .. } => (None, Some("a webtoon scene holds its own slices")),
        _ => (rep.reference().map(str::to_string), None),
    }
}

fn timing_text(timing: &Timing) -> String {
    let mut parts = Vec::new();
    if let Some(tempo) = timing.tempo {
        parts.push(format!("{} bpm", num(tempo)));
    }
    if !timing.lengths.is_empty() {
        parts.push(format!("{} lengths", timing.lengths.len()));
    }
    parts.join(" · ")
}

fn based_rows(based: &Based) -> Vec<(String, String)> {
    let mut rows = vec![("base".into(), based.on.clone())];
    if let Some(made) = &based.made_by {
        rows.push(("made by".into(), format!("{} v{}", made.canvas, made.version)));
        rows.push(("run".into(), made.run.to_string()));
        if let Some(take) = made.take {
            rows.push(("take".into(), take.to_string()));
        }
        rows.push(("made from".into(), format!("{} v{}", based.on, made.from)));
    }
    if let Some(seen) = based.seen {
        rows.push(("reviewed up to".into(), format!("v{seen}")));
    }
    rows.push(("follow".into(), follow_text(&based.follow)));
    rows
}

fn follow_text(follow: &Follow) -> String {
    let mode = |m: FollowMode| match m {
        FollowMode::Take => "take",
        FollowMode::Ask => "ask",
        FollowMode::Never => "never",
    };
    format!(
        "pieces {} · keys {} · cameras {} · script {} · timing {}",
        mode(follow.pieces),
        mode(follow.keys),
        mode(follow.cameras),
        mode(follow.script),
        mode(follow.timing),
    )
}

/// The scene object of a chapter document by its story id.
fn story_scene<'a>(doc: &'a mut Value, scene: &str) -> Option<&'a mut Value> {
    doc["scenes"].as_array_mut()?.iter_mut().find(|s| s["id"] == scene)
}

impl Story {
    pub fn with_inspector_review(review: ReviewLookup) -> Self {
        Self { inspector_review: Some(review), ..Self::default() }
    }

    /// the Inspector's content for the selected representation, if one is shown
    pub fn inspector(&self) -> Option<InspectorView> {
        let (scene, rep) = self.selection()?;
        let mut view = inspector_view(self.current_chapter(), scene, rep);
        // a slice picked on the page or the strip: what it shows, the shot it lies under (#1111)
        if let Some(super::Pick::Slice(key)) = &self.focused {
            if key.representation == view.id {
                if let Some(slice) = scene.page(&view.id).and_then(|page| page.slices.into_iter().find(|s| s.index == key.index)) {
                    let shows = match &slice.shows {
                        deck_story::story::SliceShows::Rep(shown, camera) => match camera {
                            Some(camera) => format!("{} ({}) · camera {camera}", shown.id(), shown.kind()),
                            None => format!("{} ({})", shown.id(), shown.kind()),
                        },
                        deck_story::story::SliceShows::Picture => "its picture".into(),
                        deck_story::story::SliceShows::Empty => "nothing yet".into(),
                    };
                    let shot = slice.shot.map_or("none – stands alone".into(), |shot| format!("{shot} · lies under it"));
                    // unit 2's edits: the choices of what it shows, its camera, its shot, its size
                    let shows_rep = match &slice.shows {
                        deck_story::story::SliceShows::Rep(rep, _) => Some(rep.id().to_string()),
                        _ => None,
                    };
                    let mut seen = std::collections::HashSet::new();
                    let mut cameras: Vec<String> = scene
                        .shots
                        .iter()
                        .filter_map(|shot| shot.camera.clone())
                        .filter(|camera| seen.insert(camera.clone()))
                        .collect();
                    match &slice.shows {
                        deck_story::story::SliceShows::Rep(rep, camera) if rep.kind() == "scene" => {
                            if let Some(camera) = camera.filter(|camera| !cameras.iter().any(|id| id == camera)) {
                                cameras.insert(0, camera.to_string());
                            }
                        }
                        _ => cameras.clear(),
                    }
                    view.slice = Some(SliceSection {
                        index: slice.index,
                        reps: scene
                            .representations
                            .iter()
                            .filter(|rep| rep.kind() != "webtoon")
                            .map(|rep| (rep.id().to_string(), rep.kind()))
                            .collect(),
                        shows: shows_rep,
                        has_picture: slice.image.is_some(),
                        cameras,
                        camera: match &slice.shows {
                            deck_story::story::SliceShows::Rep(_, camera) => camera.map(str::to_string),
                            _ => None,
                        },
                        shots: scene.shots.iter().map(|shot| shot.id.clone()).collect(),
                        shot: slice.shot.map(str::to_string),
                        size: {
                            let px = |key: &str| slice.value.get(key).and_then(Value::as_f64).filter(|v| *v > 0.0);
                            (px("width").unwrap_or(390.0), px("height").unwrap_or(624.0))
                        },
                    });
                    view.fields = [
                        vec![("slice".into(), format!("s{}", key.index + 1)), ("shows".into(), shows), ("shot".into(), shot)],
                        view.fields,
                    ]
                    .concat();
                }
            }
        }
        if rep.kind() == "script" {
            view.script_text = self.script_text().map(|(_, text)| text);
            if let Some((_, field)) = &self.script_edit {
                view.script_cursor = Some(field.cursor);
                view.script_selection = field.selection();
            }
        }
        if let Some(made) = rep.based().and_then(|based| based.made_by.as_ref()) {
            if let (Some(review), Some(doc), Some(key)) = (self.inspector_review, self.canvas_doc(), self.chapter_key()) {
                let canvas = &made.canvas;
                // Slices share their parent's based, but keep separate result levels.
                let mut slots: Vec<_> = view.slice_pictures.iter().enumerate()
                    .filter(|(_, picture)| *picture == canvas)
                    .map(|(index, _)| format!("{}/slices/{index}/image", rep.id())).collect();
                if slots.is_empty() { slots.push(rep.id().to_string()); }
                let reviews: Vec<_> = slots.iter().map(|slot| review(doc, &key.address(), &scene.id, slot)).collect();
                if !reviews.contains(&Ok(Some(false))) {
                    if let Some(Err(why)) = reviews.iter().find(|review| review.is_err()) {
                        view.based_rows.push(("review error".into(), why.clone()));
                    } else if reviews.contains(&Ok(Some(true))) {
                        view.based_rows.push(("state".into(), "orphaned — the made version is gone".into()));
                    }
                }
            }
        }
        if let Some(review) = scene_row_id(rep)
            .filter(|id| self.review_target().as_deref() == Some(*id))
            .and_then(|id| self.scene_review(id))
        {
            let picked = self.review_picked().map(<[String]>::to_vec);
            let group = |fate| {
                review.changes.iter().filter(|c| c.fate == fate).cloned().collect()
            };
            view.review = Some(ReviewSection {
                base: review.base.clone(),
                seen: review.seen,
                follow: review.follow,
                waiting: group(ReviewFate::Waiting),
                not_taken: group(ReviewFate::NotTaken),
                taken: group(ReviewFate::Taken),
                picked,
            });
        }
        Some(view)
    }

    /// how many tree rows the Inspector wants for its panel
    pub fn inspector_rows(&self) -> usize {
        if let Some(view) = self.canvas_inspector() {
            return view.rows();
        }
        if let Some(view) = self.shot_inspector() {
            return self.shot_rows(&view);
        }
        let Some(view) = self.inspector() else { return 2 };
        let based = 2 * usize::from(!view.based_rows.is_empty()) + view.based_rows.len();
        let review = view.review.as_ref().map_or(0, |review| {
            let groups = [&review.waiting, &review.not_taken, &review.taken]
                .iter()
                .map(|changes| {
                    usize::from(!changes.is_empty())
                        + changes.len() * 2
                        + changes
                            .iter()
                            .filter(|c| review.picked.as_ref() == Some(&c.at))
                            .count()
                            * 3
                })
                .sum::<usize>();
            // the section's head, the base row, "reviewed up to", the five kind rows (a little higher than
            // the tree's), the groups, the close row
            2 + usize::from(review.seen.is_some()) + ReviewSection::KINDS.len() + 1 + groups + usize::from(groups > 0)
        });
        let downstream = usize::from(!view.downstream.is_empty()) + view.downstream.len().min(4);
        let picks = usize::from(!view.picks.is_empty()) + view.picks.len();
        let open = usize::from(view.open.is_some() || view.open_note.is_some());
        let slice = view.slice.as_ref().map_or(0, |slice| {
            // shows · camera (a shown rep asks one) · shot · size
            3 + usize::from(slice.shows.is_some())
        });
        4 + view.fields.len() + slice + based + review + downstream + picks + open + 3 + 2 * view.rendering.len()
            + 2 * view.slice_pictures.len()
            + if view.kind == "script" { 2 + view.script_text.as_deref().unwrap_or("").split('\n').count() } else { 0 }
    }

    /// A press on an Inspector control: edits go to the chapter draft (nothing else moves), an open names the
    /// piece's deck address in `open_request`, a refusal lands in the status.
    pub fn inspector_press(&mut self, press: InspectorPress) -> InspectorAnswer {
        match press {
            InspectorPress::Open => self.inspector_open(),
            InspectorPress::ScriptCursor(cursor) => {
                if self.script_edit.is_none() { self.inspector_press(InspectorPress::EditScript); }
                if let Some((_, field)) = &mut self.script_edit {
                    if field.text.is_char_boundary(cursor) { field.go(cursor, false); }
                }
                InspectorAnswer::Ignored
            },
            InspectorPress::EditScript => {
                if let Some((locale, text)) = self.script_text() {
                    self.script_edit = Some((locale, deck_kit::base::text::Field::with(&text)));
                    InspectorAnswer::Ignored
                } else {
                    self.inspector_open()
                }
            },
            InspectorPress::Rendering { by, look } => self.inspector_edit("Set pick rendering", |doc, scene, rep| {
                let scene = story_scene(doc, scene)?;
                if !scene["representations"].as_array()?.iter().any(|r| r["id"] == rep && r["kind"] == "scene") { return None; }
                let pick = scene.get_mut("picks")?.as_array_mut()?.iter_mut()
                    .find(|pick| pick["by"] == by && pick["rep"] == rep)?;
                pick["look"] = json!(look);
                Some(())
            }),
            InspectorPress::MakeOrigin => self.inspector_edit("Move the origin mark", |doc, scene, rep| {
                let scene = story_scene(doc, scene)?;
                scene["canon"] = json!(rep);
                Some(())
            }),
            InspectorPress::Attach(piece) => self.inspector_attach(piece),
            InspectorPress::Focus(rep) => {
                self.focus_representation(&rep);
                InspectorAnswer::Edited
            }
            InspectorPress::Canvas => if self.open_canvas() { InspectorAnswer::Canvas } else { InspectorAnswer::Ignored },
            InspectorPress::SliceCanvas(index) => if self.open_slice_canvas(index) { InspectorAnswer::Canvas } else { InspectorAnswer::Ignored },
            InspectorPress::Slice(index, change) => self.slice_change(index, change),
            InspectorPress::ReviewFollow { kind, mode } => {
                self.review_edit(ReviewAction::Follow { kind, mode }, "Set what follows the base")
            }
            InspectorPress::ReviewAnswer { at, take } => self.review_edit(
                if take { ReviewAction::Take { at } } else { ReviewAction::Keep { at } },
                "Answer the base's change",
            ),
            InspectorPress::ReviewTakeAll => {
                self.review_edit(ReviewAction::TakeAll, "Take the base's waiting changes")
            }
            InspectorPress::Reviewed => self.review_edit(ReviewAction::Reviewed, "Reviewed the base's changes"),
            InspectorPress::ReviewPick(at) => {
                self.pick_review_change(&at);
                InspectorAnswer::Edited
            }
            InspectorPress::ActionLocale(_) | InspectorPress::EditAction | InspectorPress::ActionCursor(_) | InspectorPress::View(_)
            | InspectorPress::PictureRow | InspectorPress::PictureLibrary | InspectorPress::PictureCanvas => {
                self.shot_press(press)
            }
            InspectorPress::OwnCursor { .. } | InspectorPress::OwnClear { .. } | InspectorPress::OpenResult(_) => self.beside_press(press),
        }
    }

    /// One review answer asked on the shown representation's scene row; the host writes it through the core and
    /// `finish_review_edit` lands it in the row's draft as every scene edit does.
    fn review_edit(&mut self, action: ReviewAction, message: &'static str) -> InspectorAnswer {
        let Some(scene) = self.review_target() else { return InspectorAnswer::Ignored };
        self.ask_review_edit(ReviewEdit { scene, message, action });
        InspectorAnswer::Edited
    }

    /// Attaching asks the host's picker for an existing file of the piece's kind (`attach_request`); the answer
    /// comes back through `attach_piece` with the chosen asset's key. A script is not a file: it asks for a
    /// proven season script (`script_request`); the pick's scene rows answer through `attach_script`.
    fn inspector_attach(&mut self, piece: Piece) -> InspectorAnswer {
        if self.current_scene().is_none() {
            self.status = Some("Attach a piece to a story scene: none is selected".into());
            return InspectorAnswer::Ignored;
        }
        if piece == Piece::Script {
            if !self.capture_script_target() { return InspectorAnswer::Ignored; }
            if self.binding.fixture.is_none() {
                self.script_request = Some(ScriptRequest { epoch: self.script_epoch, reference: String::new(), scene: None, attach: true });
                self.status = Some("Proving the toon's season scripts…".into());
                return InspectorAnswer::Choose(piece);
            }
            self.begin_script_pick();
            if self.script_pick.is_some() {
                return InspectorAnswer::Choose(piece);
            }
            return InspectorAnswer::Ignored;
        }
        let Some(file) = piece.file() else { return InspectorAnswer::Ignored };
        self.attach_request = Some(piece);
        self.status = Some(format!("Choose an existing {file} file for the {}", piece.label().to_lowercase()));
        InspectorAnswer::Choose(piece)
    }

    /// The host's picker answered with `reference`, the key of an existing asset: the story scene takes it as a
    /// `piece` representation through the one draft mechanism (a save and a reload follow as for every chapter
    /// edit). A key of another kind, or no selected story scene, is refused – no phantom `ref` is ever written.
    pub fn attach_piece(&mut self, piece: Piece, reference: &str) -> InspectorAnswer {
        if piece == Piece::Script {
            self.status = Some("a script piece attaches from the Script pick's scene rows, not a file key".into());
            return InspectorAnswer::Ignored;
        }
        if !piece.accepts(reference) {
            self.status = Some(format!("{reference} is no {} piece", piece.label().to_lowercase()));
            return InspectorAnswer::Ignored;
        }
        let Some(scene) = self.current_scene() else {
            self.status = Some("Attach a piece to a story scene: none is selected".into());
            return InspectorAnswer::Ignored;
        };
        let id = self.fresh_piece_id(&scene.id, piece.kind());
        let reference = reference.to_string();
        let answer = self.inspector_edit("Attach a piece", move |doc, scene, _| {
            let scene = story_scene(doc, scene)?;
            scene["representations"].as_array_mut()?.push(json!({
                "id": id,
                "kind": piece.kind(),
                "ref": reference,
            }));
            Some(())
        });
        if answer == InspectorAnswer::Ignored {
            self.status = Some("the chapter draft cannot take it now".into());
        }
        answer
    }

    fn fresh_piece_id(&self, scene: &str, kind: &str) -> String {
        let taken: std::collections::BTreeSet<&str> = self
            .current_chapter()
            .map(|chapter| {
                chapter
                    .scenes
                    .iter()
                    .flat_map(|s| std::iter::once(s.id.as_str()).chain(s.representations.iter().map(Representation::id)))
                    .collect()
            })
            .unwrap_or_default();
        let base = format!("{scene}-{kind}");
        let mut id = base.clone();
        let mut n = 2;
        while taken.contains(id.as_str()) {
            id = format!("{base}-{n}");
            n += 1;
        }
        id
    }

    pub fn attach_script(&mut self, reference: &str, number: u32) -> InspectorAnswer {
        if !self.script_target_live(self.script_epoch)
            || !self.script_pick.as_ref().is_some_and(|pick| pick.candidates.iter().any(|c| c.reference == reference && c.scenes.iter().any(|(n, _)| *n == number)))
            || deck_story::script::parse_season_script(reference).is_none_or(|(toon, _)| Some(toon) != self.chapter_toon())
        {
            self.status = Some(format!("{reference} is no season script"));
            return InspectorAnswer::Ignored;
        }
        let Some(doc) = self.scripts.get(reference) else {
            self.status = Some(format!("{reference}: the draft must be proven before its scenes attach"));
            return InspectorAnswer::Ignored;
        };
        let outline = deck_story::script::script_outline(&doc.text, false);
        if !outline.iter().any(|item| item.kind == deck_story::script::OutlineKind::Scene && item.number == number) {
            self.status = Some(format!("{reference} has no scene {number}"));
            return InspectorAnswer::Ignored;
        }
        let Some(scene) = self.current_scene() else {
            self.status = Some("Attach a piece to a story scene: none is selected".into());
            return InspectorAnswer::Ignored;
        };
        let id = self.fresh_piece_id(&scene.id, Piece::Script.kind());
        let reference = reference.to_string();
        let answer = self.inspector_edit("Attach a script scene", move |doc, scene, _| {
            let scene = story_scene(doc, scene)?;
            scene["representations"].as_array_mut()?.push(json!({
                "id": id,
                "kind": Piece::Script.kind(),
                "ref": reference,
                "scene": number,
            }));
            Some(())
        });
        if answer == InspectorAnswer::Edited {
            self.script_pick = None;
        } else {
            self.status = Some("the chapter draft cannot take it now".into());
        }
        answer
    }

    /// One edit of slice `index` of the shown webtoon scene's page (#1111): the same chapter-draft
    /// save as every chapter edit; the group's `check_slice` and the story's `from` checks surface
    /// what a change breaks.
    fn slice_change(&mut self, index: usize, change: SliceChange) -> InspectorAnswer {
        let message = match &change {
            SliceChange::Rep(_) | SliceChange::Picture | SliceChange::Empty => "Set what the slice shows",
            SliceChange::Camera(_) => "Set the camera the slice shows through",
            SliceChange::Shot(_) => "Set the shot the slice lies under",
            SliceChange::Size(_, _) => "Set the slice's size",
        };
        let answer = self.inspector_edit(message, move |doc, scene, rep| {
            let scene = story_scene(doc, scene)?;
            let rep_index = scene["representations"]
                .as_array()?
                .iter()
                .position(|r| r["id"] == rep && r["kind"] == "webtoon")?;
            // the kind of the rep a Rep change names and the camera a scene shows through when the
            // slice has none yet (the first story shot's camera) – read before the mutable borrow
            let shown_kind = match &change {
                SliceChange::Rep(shown) => scene["representations"]
                    .as_array()?
                    .iter()
                    .find(|r| r["id"] == *shown)?["kind"]
                    .as_str()
                    .map(str::to_string),
                _ => None,
            };
            let default_camera = if shown_kind.as_deref() == Some("scene") {
                scene["shots"]
                    .as_array()
                    .and_then(|shots| shots.iter().find_map(|shot| shot["camera"].as_str().map(str::to_string)))
            } else {
                None
            };
            let slices = scene["representations"][rep_index].get_mut("slices")?.as_array_mut()?;
            let slice = slices.get_mut(index)?;
            match change {
                SliceChange::Rep(shown) => {
                    // a scene shows through a camera: the stored one stays, else the default; the
                    // story's check refuses a scene shown without one
                    let camera = slice["from"]["camera"].as_str().map(str::to_string).or(default_camera);
                    slice["from"] = match camera {
                        Some(camera) => json!({ "rep": shown, "camera": camera }),
                        None => json!({ "rep": shown }),
                    };
                }
                SliceChange::Picture => {
                    slice.as_object_mut()?.remove("from");
                }
                SliceChange::Empty => {
                    let object = slice.as_object_mut()?;
                    object.remove("from");
                    object.remove("image");
                    object.remove("imageVariants");
                }
                SliceChange::Camera(camera) => {
                    if slice["from"]["rep"].as_str().is_none() {
                        return None;
                    }
                    slice["from"]["camera"] = Value::String(camera);
                }
                SliceChange::Shot(shot) => match shot {
                    Some(shot) => slice["shot"] = Value::String(shot),
                    None => {
                        slice.as_object_mut()?.remove("shot");
                    }
                },
                SliceChange::Size(width, height) => {
                    slice["width"] = json!(width);
                    slice["height"] = json!(height);
                }
            }
            Some(())
        });
        if answer == InspectorAnswer::Ignored {
            self.status = Some("the chapter draft cannot take it now".into());
        }
        answer
    }

    /// The piece's deck address goes to `open_request` for the host to follow; a script piece's `script_request`
    /// asks for the proven draft and opens the read-only Script view; what the deck cannot open becomes a status.
    fn inspector_open(&mut self) -> InspectorAnswer {
        if let Some((_, Representation::Script { reference, scene, .. })) = self.selection() {
            let (reference, scene) = (reference.clone(), *scene);
            return self.open_script(reference, scene);
        }
        let Some(view) = self.inspector() else { return InspectorAnswer::Ignored };
        if let Some(address) = view.open {
            self.open_request = Some(address.clone());
            return InspectorAnswer::Open(address);
        }
        if let Some(note) = view.open_note {
            self.status = Some(format!("{}: {note}", view.id));
        }
        InspectorAnswer::Ignored
    }

    fn open_script(&mut self, reference: String, scene: u32) -> InspectorAnswer {
        if !self.capture_script_target() { return InspectorAnswer::Ignored; }
        if self.scripts.contains_key(&reference) {
            return if self.show_script_scene(&reference, scene) {
                InspectorAnswer::Open(reference)
            } else {
                InspectorAnswer::Ignored
            };
        }
        if self.binding.fixture.is_some() {
            self.status = Some(format!("{reference}: the fixture serves no script draft"));
            return InspectorAnswer::Ignored;
        }
        self.script_request = Some(ScriptRequest { epoch: self.script_epoch, reference: reference.clone(), scene: Some(scene), attach: false });
        self.status = Some(format!("Loading {reference}…"));
        InspectorAnswer::Open(reference)
    }

    /// The chapter's local wording wins; otherwise read the referenced scene in its proven locale.
    pub fn script_text(&self) -> Option<(String, String)> {
        let (_, Representation::Script { reference, scene, text, .. }) = self.selection()? else { return None };
        let loaded = self.scripts.get(reference);
        let locale = loaded.and_then(|doc| doc.locale.clone())
            .or_else(|| self.script_locales().into_iter().next())?;
        if let Some(text) = text.get(&locale) { return Some((locale, text.clone())); }
        let doc = loaded?;
        let outline = deck_story::script::script_outline(&doc.text, false);
        Some((locale, deck_story::script::scene_text(&doc.text, &outline, *scene)?.to_string()))
    }

    pub fn script_field(&self) -> Option<&deck_kit::base::text::Field> {
        self.script_edit.as_ref().map(|(_, field)| field)
    }

    pub fn blur_script_text(&mut self) { self.script_edit = None; }

    /// A host supplies text/selection events; only changed text creates a chapter-draft save.
    pub fn edit_script_field(&mut self, edit: impl FnOnce(&mut deck_kit::base::text::Field)) -> InspectorAnswer {
        let Some((locale, mut field)) = self.script_edit.take() else { return InspectorAnswer::Ignored };
        let before = field.text.clone();
        if self.script_text() != Some((locale.clone(), before.clone())) {
            self.status = Some("Script text changed; select the text again".into());
            return InspectorAnswer::Ignored;
        }
        edit(&mut field);
        if before == field.text {
            self.script_edit = Some((locale, field));
            return InspectorAnswer::Ignored;
        }
        let text = field.text.clone();
        let key = locale.clone();
        let answer = self.inspector_edit("Edit script text", move |doc, scene, rep| {
            let scene = story_scene(doc, scene)?;
            let rep = scene.get_mut("representations")?.as_array_mut()?.iter_mut()
                .find(|item| item["id"].as_str() == Some(rep) && item["kind"] == "script")?;
            let texts = rep.as_object_mut()?.entry("text").or_insert_with(|| json!({}));
            texts.as_object_mut()?.insert(key, Value::String(text));
            Some(())
        });
        if answer == InspectorAnswer::Edited {
            if let Some(view) = &mut self.script_view { view.text.clone_from(&field.text); }
            self.script_edit = Some((locale, field));
        }
        answer
    }

    /// One chapter-draft edit on the shown story scene; the re-read of the proposal happens inside
    /// `edit_timeline`, so a refused document leaves everything as it was.
    fn inspector_edit(
        &mut self,
        message: &'static str,
        edit: impl FnOnce(&mut Value, &str, &str) -> Option<()>,
    ) -> InspectorAnswer {
        let Some((scene, rep)) = self.selection() else { return InspectorAnswer::Ignored };
        let (scene, rep) = (scene.id.clone(), rep.id().to_string());
        let Some(key) = self.chapter_key() else { return InspectorAnswer::Ignored };
        if self.edit_timeline(DraftTarget::Chapter(key), message, |doc| edit(doc, &scene, &rep)) {
            InspectorAnswer::Edited
        } else {
            InspectorAnswer::Ignored
        }
    }
}

impl InspectorView {
    /// One content row each is drawn per field; `hits` takes the pressable controls.
    pub(super) fn draw(&self, d: &mut DrawList, t: &Tokens, area: Rect, hits: &mut Vec<(Rect, InspectorPress)>) {
        let mut y = area.y;
        let title = if self.origin { format!("{} (origin)", self.kind) } else { self.kind.into() };
        row(d, t, area, &mut y, &title, "");
        row(d, t, area, &mut y, "id", &self.id);
        if !self.origin {
            for r in controls::pills(d, t, area.x, y, t.size.row - 4.0, &["Make origin"], usize::MAX) {
                hits.push((r, InspectorPress::MakeOrigin));
            }
            y += t.size.row;
        } else {
            row(d, t, area, &mut y, "mark", "new work starts here");
        }
        for (label, value) in &self.fields {
            row(d, t, area, &mut y, label, value);
        }
        if let Some(slice) = &self.slice {
            // the picked slice's edits (#1111): what it shows, through which camera, under which
            // shot, at which size – the creator's slice editor's choices as pill rows
            let at = slice.index;
            let pills_row = |d: &mut DrawList, y: &mut f32, hits: &mut Vec<(Rect, InspectorPress)>, label: &str, names: &[&str], active: usize, presses: &[SliceChange]| {
                line(d, t, Rect { y: *y, ..area }, label, t.color.muted);
                for (r, press) in controls::pills(d, t, area.x + t.size.rem(6.0), *y + 2.0, t.size.row - 4.0, names, active)
                    .into_iter()
                    .zip(presses)
                {
                    hits.push((r, InspectorPress::Slice(at, press.clone())));
                }
                *y += t.size.row;
            };
            let mut names: Vec<String> = slice.reps.iter().map(|(id, kind)| format!("{id} ({kind})")).collect();
            names.push("its picture".into());
            names.push("empty".into());
            let mut presses: Vec<SliceChange> = slice.reps.iter().map(|(id, _)| SliceChange::Rep(id.clone())).collect();
            presses.push(SliceChange::Picture);
            presses.push(SliceChange::Empty);
            let active = match &slice.shows {
                Some(id) => slice.reps.iter().position(|(rep, _)| rep == id).unwrap_or(usize::MAX),
                None if slice.has_picture => slice.reps.len(),
                None => slice.reps.len() + 1,
            };
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            pills_row(d, &mut y, hits, "shows", &names, active, &presses);
            if slice.shows.is_some() {
                // a scene rep shows through a camera; other kinds take none
                let names: Vec<&str> = slice.cameras.iter().map(String::as_str).collect();
                if names.is_empty() {
                    line(d, t, Rect { y, ..area }, "camera · none in the story's shots", t.color.muted);
                    y += t.size.row;
                } else {
                    let active = slice.camera.as_ref().and_then(|camera| slice.cameras.iter().position(|id| id == camera)).unwrap_or(usize::MAX);
                    let presses: Vec<SliceChange> = slice.cameras.iter().map(|id| SliceChange::Camera(id.clone())).collect();
                    pills_row(d, &mut y, hits, "camera", &names, active, &presses);
                }
            }
            let mut names: Vec<&str> = vec!["none – stands alone"];
            names.extend(slice.shots.iter().map(String::as_str));
            let active = slice.shot.as_ref().and_then(|shot| slice.shots.iter().position(|id| id == shot)).map_or(0, |p| p + 1);
            let mut presses: Vec<SliceChange> = vec![SliceChange::Shot(None)];
            presses.extend(slice.shots.iter().map(|id| SliceChange::Shot(Some(id.clone()))));
            pills_row(d, &mut y, hits, "shot", &names, active, &presses);
            // the frame presets (content.ts FRAME_PRESETS): the size follows the ratio at the slice width
            let presets: [(&str, &str, f64, f64); 4] = [
                ("5:8", "slice", 390.0, 624.0),
                ("6:13", "keyvisual", 390.0, 845.0),
                ("9:16", "hd-portrait", 390.0, 693.0),
                ("1:1", "square", 390.0, 390.0),
            ];
            let label = format!("size · {:.0} × {:.0}", slice.size.0, slice.size.1);
            let names: Vec<&str> = presets.iter().map(|(ratio, name, _, _)| if name.is_empty() { *ratio } else { name }).collect();
            let active = presets.iter().position(|(_, _, w, h)| (*w - slice.size.0).abs() < 0.5 && (*h - slice.size.1).abs() < 0.5).unwrap_or(usize::MAX);
            let presses: Vec<SliceChange> = presets.iter().map(|(_, _, w, h)| SliceChange::Size(*w, *h)).collect();
            pills_row(d, &mut y, hits, &label, &names, active, &presses);
        }
        if self.kind == "script" {
            y += controls::section(d, t, area.x, y, area.w, "TEXT", false);
            if let Some(text) = &self.script_text {
                let edit = (self.script_cursor, self.script_selection);
                text_area(d, t, area, &mut y, text, edit, hits, InspectorPress::ScriptCursor, InspectorPress::EditScript);
            } else {
                let top = y;
                for r in controls::pills(d, t, area.x, y, t.size.row - 4.0, &["Load text"], usize::MAX) {
                    hits.push((r, InspectorPress::EditScript));
                }
                y += t.size.row;
                hits.push((Rect { y: top, h: y - top, ..area }, InspectorPress::EditScript));
            }
        }
        if !self.based_rows.is_empty() {
            y += controls::section(d, t, area.x, y, area.w, "BASED ON", false);
            for (label, value) in &self.based_rows {
                row(d, t, area, &mut y, label, value);
            }
        }
        if let Some(review) = &self.review {
            y += controls::section(d, t, area.x, y, area.w, "REVIEW", false);
            row(d, t, area, &mut y, "base", &review.base);
            if let Some(seen) = review.seen {
                row(d, t, area, &mut y, "reviewed up to", &format!("v{seen}"));
            }
            for (kind, name) in ReviewSection::KINDS {
                line(d, t, Rect { y, ..area }, name, t.color.muted);
                let active = MODES.iter().position(|m| *m == review.follow.mode(kind)).unwrap_or(usize::MAX);
                for (r, mode) in controls::pills(d, t, area.x + t.size.rem(6.0), y + 2.0, t.size.row - 4.0, &["take", "ask", "never"], active)
                    .into_iter()
                    .zip(MODES)
                {
                    hits.push((r, InspectorPress::ReviewFollow { kind, mode }));
                }
                y += t.size.row;
            }
            for (title, changes, buttons) in [
                ("Waiting for you", &review.waiting[..], &["Take", "Keep"][..]),
                ("Not taken", &review.not_taken[..], &["Take once"][..]),
                ("Taken automatically", &review.taken[..], &["Undo"][..]),
            ] {
                if changes.is_empty() {
                    continue;
                }
                line(d, t, Rect { y, ..area }, &format!("{title} · {}", changes.len()), t.color.muted);
                y += t.size.row;
                for change in changes {
                    let top = y;
                    row(d, t, area, &mut y, kind_word(change.kind), &change.at.join(" > "));
                    hits.push((Rect { x: area.x, y: top, w: area.w, h: y - top }, InspectorPress::ReviewPick(change.at.clone())));
                    for (r, label) in controls::pills(d, t, area.x, y, t.size.row - 4.0, buttons, usize::MAX)
                        .into_iter()
                        .zip(buttons)
                    {
                        hits.push((r, InspectorPress::ReviewAnswer { at: change.at.clone(), take: *label == "Take" || *label == "Take once" }));
                    }
                    y += t.size.row;
                    if review.picked.as_deref() == Some(&change.at[..]) {
                        let yours = if change.fate == ReviewFate::Taken { &change.now } else { &change.was };
                        for (label, value) in [("the base before", &change.was), ("the base now", &change.now), ("yours", yours)] {
                            row(d, t, area, &mut y, label, &value_text(value));
                        }
                    }
                }
            }
            if !(review.waiting.is_empty() && review.not_taken.is_empty() && review.taken.is_empty()) {
                for (r, press) in controls::pills(d, t, area.x, y, t.size.row - 4.0, &["Take all waiting", "Leave all waiting"], usize::MAX)
                    .into_iter()
                    .zip([InspectorPress::ReviewTakeAll, InspectorPress::Reviewed])
                {
                    hits.push((r, press));
                }
                y += t.size.row;
            }
        }
        if !self.downstream.is_empty() {
            y += controls::section(d, t, area.x, y, area.w, "BASED ON THIS", false);
            for id in self.downstream.iter().take(4) {
                let top = y;
                row(d, t, area, &mut y, "", id);
                hits.push((Rect { x: area.x, y: top, w: area.w, h: y - top }, InspectorPress::Focus(id.clone())));
            }
            if self.downstream.len() > 4 {
                row(d, t, area, &mut y, "", &format!("+ {}", self.downstream.len() - 4));
            }
        }
        if !self.picks.is_empty() {
            y += controls::section(d, t, area.x, y, area.w, "PICKED BY", false);
            for by in &self.picks {
                row(d, t, area, &mut y, "", by);
            }
        }
        for (by, selected) in &self.rendering {
            row(d, t, area, &mut y, "Rendering", by);
            let looks = deck_story::story::SceneLook::ALL;
            let labels: Vec<_> = looks.iter().map(|look| look.label()).collect();
            let active = looks.iter().position(|look| look == selected).unwrap();
            for (r, look) in controls::pills(d, t, area.x, y, t.size.row - 4.0, &labels, active).into_iter().zip(looks) {
                hits.push((r, InspectorPress::Rendering { by: by.clone(), look }));
            }
            y += t.size.row;
        }
        if self.open.is_some() {
            y += controls::section(d, t, area.x, y, area.w, "PIECE", false);
            for (r, press) in controls::pills(d, t, area.x, y, t.size.row - 4.0, &["Open", "Canvas"], usize::MAX)
                .into_iter()
                .zip([InspectorPress::Open, InspectorPress::Canvas])
            {
                hits.push((r, press));
            }
            y += t.size.row;
        } else {
            y += controls::section(d, t, area.x, y, area.w, "PIECE", false);
            for r in controls::pills(d, t, area.x, y, t.size.row - 4.0, &["Canvas"], usize::MAX) {
                hits.push((r, InspectorPress::Canvas));
            }
            y += t.size.row;
            if let Some(note) = self.open_note {
                line(d, t, Rect { y, ..area }, note, t.color.muted);
                y += t.size.tree_row;
            }
        }
        for (index, picture) in self.slice_pictures.iter().enumerate() {
            row(d, t, area, &mut y, &format!("Slice {}", index + 1), picture);
            for r in controls::pills(d, t, area.x, y, t.size.row - 4.0, &["Canvas"], usize::MAX) {
                hits.push((r, InspectorPress::SliceCanvas(index)));
            }
            y += t.size.row;
        }
        y += controls::section(d, t, area.x, y, area.w, "ATTACH", false);
        let labels: Vec<&str> = Piece::ALL.iter().map(|piece| piece.label()).collect();
        for (r, piece) in controls::pills(d, t, area.x, y, t.size.row - 4.0, &labels, usize::MAX).into_iter().zip(Piece::ALL) {
            if r.x + r.w <= area.x + area.w {
                hits.push((r, InspectorPress::Attach(piece)));
            }
        }
    }
}

/// An editable text in the Inspector (a script's, a shot's action): its wrapped lines in a field, the selection and
/// the cursor drawn, a press on each character placing the cursor (`at`), the field's whole place focusing it (`focus`).
#[allow(clippy::too_many_arguments)]
pub(super) fn text_area(
    d: &mut DrawList,
    t: &Tokens,
    area: Rect,
    y: &mut f32,
    text: &str,
    (cursor, selection): (Option<usize>, Option<(usize, usize)>),
    hits: &mut Vec<(Rect, InspectorPress)>,
    at: impl Fn(usize) -> InspectorPress,
    focus: InspectorPress,
) {
    let top = *y;
    let mut lines = controls::text_lines(d, t.size.font, text, t.size.rem(13.0).min(area.w) - 2.0 * t.size.pad);
    if lines.is_empty() {
        lines.push((0, ""));
    }
    controls::field(d, t, Rect { y: *y, h: t.size.tree_row * lines.len() as f32, ..area }, "",
        ("text", if cursor.is_some() { "focus" } else { "" }), false);
    for (offset, text) in lines {
        let r = Rect { y: *y, h: t.size.tree_row, ..area };
        if let Some((start, end)) = selection {
            let start = start.saturating_sub(offset).min(text.len());
            let end = end.saturating_sub(offset).min(text.len());
            if start < end {
                let x = area.x + t.size.pad + d.sans_width(t.size.font, &text[..start]);
                let width = d.sans_width(t.size.font, &text[start..end]);
                d.round_rect(x, *y, width, t.size.tree_row, 0.0, t.color.within);
            }
        }
        d.sans(area.x + t.size.pad, *y + t.size.pad, t.size.font, text, t.color.text);
        if let Some(cursor) = cursor.filter(|cursor| *cursor >= offset && *cursor <= offset + text.len()) {
            let x = area.x + t.size.pad + d.sans_width(t.size.font, &text[..cursor-offset]);
            d.sans(x.min(area.x + area.w - t.size.pad), *y + t.size.pad, t.size.font, "|", t.color.text);
        }
        let mut x = area.x;
        for (byte, character) in text.char_indices() {
            let end = (area.x + t.size.pad + d.sans_width(t.size.font, &text[..byte + character.len_utf8()])).min(area.x + area.w);
            hits.push((Rect { x, w: (end - x).max(0.0), ..r }, at(offset + byte)));
            x = end;
        }
        hits.push((Rect { x, w: (area.x + area.w - x).max(0.0), ..r }, at(offset + text.len())));
        *y += t.size.tree_row;
    }
    hits.push((Rect { y: top, h: *y - top, ..area }, focus));
}

/// a kind's word on screen
fn kind_word(kind: FollowKind) -> &'static str {
    match kind {
        FollowKind::Pieces => "pieces",
        FollowKind::Keys => "keys",
        FollowKind::Cameras => "cameras",
        FollowKind::Script => "script",
        FollowKind::Timing => "timing",
    }
}

/// a listed change's value as one line says it
fn value_text(value: &Option<Value>) -> String {
    match value {
        None => "nothing".into(),
        Some(Value::Null) => "nothing".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(list)) => format!("{} entries", list.len()),
        Some(Value::Object(fields)) => format!("{} fields", fields.len()),
        Some(other) => other.to_string(),
    }
}

pub(super) fn row(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, label: &str, value: &str) {
    controls::row(d, t, area, y, label, &fit_sans(d, t.size.font, value, area.w - t.size.rem(6.0)));
}

pub(super) fn line(d: &mut DrawList, t: &Tokens, area: Rect, text: &str, ink: [f32; 4]) {
    let text = fit_sans(d, t.size.font, text, area.w - 2.0 * t.size.pad);
    d.sans(area.x + t.size.pad, area.y + t.size.pad, t.size.font, &text, ink);
}

/// a stored number as the Inspector says it
pub(super) fn num(v: f64) -> String {
    if v.abs() >= 100.0 {
        format!("{v:.0}")
    } else if v.abs() >= 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.3}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    }
}

/// the control under a point
pub fn inspector_hit(hits: &[(Rect, InspectorPress)], x: f32, y: f32) -> Option<InspectorPress> {
    hits.iter().find(|(r, _)| r.has(x, y)).map(|(_, press)| press.clone())
}
