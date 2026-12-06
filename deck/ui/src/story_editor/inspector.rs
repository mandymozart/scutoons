//! The Inspector of a representation (#1097, D4; owner 2026-12-03: "origin, so only one. we can move it around.
//! anytime. so it just means, the others can be altered or have to follow at some point or may."): whether the shown
//! representation is the origin (the mark can be moved here, and nothing else moves), what it is based on, what is
//! based on it, who picks it, and its fields. Pieces (script, song, sketch, still, video) are attached and opened
//! here; nothing is derived from a song. The values are the chapter draft's; an edit goes through the one draft
//! mechanism (edits.rs), never around it.
use super::{DraftTarget, Story};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::{self, fit_sans};
use deck_story::story::{Based, Follow, FollowMode, Representation, StoryChapter, StoryScene, Timing};
use serde_json::{json, Value};

/// a pressable control of the Inspector
#[derive(Clone, Debug, PartialEq)]
pub enum InspectorPress {
    /// move the origin mark to the shown representation; nothing else moves
    MakeOrigin,
    /// open the piece the shown representation points at
    Open,
    /// attach a piece of this kind to the story scene
    Attach(Piece),
    /// show the representation based on this one
    Focus(String),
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

    /// the kind word of the Library file it is attached from, for the host's picker; a script is not a file
    /// (a season script opens in the Creator)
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
    /// nothing changed: the status says why, or the press did not apply
    Ignored,
}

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
    /// the ids of this chapter's representations based on it
    pub downstream: Vec<String>,
    /// the storyfronts that pick it (`webtoon`, `show:<id>`, `experience:<id>`), each with its look if it has one
    pub picks: Vec<String>,
    /// its own fields, (label, value) rows
    pub fields: Vec<(String, String)>,
    /// where its piece opens in the deck, if anywhere
    pub open: Option<String>,
    /// why `open` is none (script editing awaits #1109; a webtoon scene holds its own slices)
    pub open_note: Option<&'static str>,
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
        downstream,
        picks,
        fields,
        open,
        open_note,
    }
}

/// Where a representation's piece opens: a deck address for the piece kinds that hold one; the note else.
fn open_target(rep: &Representation) -> (Option<String>, Option<&'static str>) {
    match rep {
        Representation::Script { .. } => (None, Some("a season script opens in the Creator")),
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

fn based_text(based: &Based) -> String {
    let seen = based.seen.map_or_else(|| "the base now".into(), |v| format!("as of version {v}"));
    format!("{} · {seen}", based.on)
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
    /// the Inspector's content for the selected representation, if one is shown
    pub fn inspector(&self) -> Option<InspectorView> {
        let (scene, rep) = self.selection()?;
        Some(inspector_view(self.current_chapter(), scene, rep))
    }

    /// how many tree rows the Inspector wants for its panel
    pub fn inspector_rows(&self) -> usize {
        let Some(view) = self.inspector() else { return 2 };
        let based = view.based.is_some() as usize * 4;
        let downstream = usize::from(!view.downstream.is_empty()) + view.downstream.len().min(4);
        let picks = usize::from(!view.picks.is_empty()) + view.picks.len();
        let open = usize::from(view.open.is_some() || view.open_note.is_some());
        4 + view.fields.len() + based + downstream + picks + open + 3
    }

    /// A press on an Inspector control: edits go to the chapter draft (nothing else moves), an open names the
    /// piece's deck address in `open_request`, a refusal lands in the status.
    pub fn inspector_press(&mut self, press: InspectorPress) -> InspectorAnswer {
        match press {
            InspectorPress::Open => self.inspector_open(),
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
        }
    }

    /// Attaching asks the host's picker for an existing file of the piece's kind (`attach_request`); the answer
    /// comes back through `attach_piece` with the chosen asset's key. A script is not a file, so it is refused.
    fn inspector_attach(&mut self, piece: Piece) -> InspectorAnswer {
        let Some(file) = piece.file() else {
            self.status = Some("a script piece is not a Library file: a season script opens in the Creator".into());
            return InspectorAnswer::Ignored;
        };
        if self.current_scene().is_none() {
            self.status = Some("Attach a piece to a story scene: none is selected".into());
            return InspectorAnswer::Ignored;
        }
        self.attach_request = Some(piece);
        self.status = Some(format!("Choose an existing {file} file for the {}", piece.label().to_lowercase()));
        InspectorAnswer::Choose(piece)
    }

    /// The host's picker answered with `reference`, the key of an existing asset: the story scene takes it as a
    /// `piece` representation through the one draft mechanism (a save and a reload follow as for every chapter
    /// edit). A key of another kind, or no selected story scene, is refused – no phantom `ref` is ever written.
    pub fn attach_piece(&mut self, piece: Piece, reference: &str) -> InspectorAnswer {
        if !piece.accepts(reference) {
            self.status = Some(format!("{reference} is no {} piece", piece.label().to_lowercase()));
            return InspectorAnswer::Ignored;
        }
        let Some(scene) = self.current_scene() else {
            self.status = Some("Attach a piece to a story scene: none is selected".into());
            return InspectorAnswer::Ignored;
        };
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
        let base = format!("{}-{}", scene.id, piece.kind());
        let mut id = base.clone();
        let mut n = 2;
        while taken.contains(id.as_str()) {
            id = format!("{base}-{n}");
            n += 1;
        }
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
            self.status = Some(format!("{base}: the chapter draft cannot take it now"));
        }
        answer
    }

    /// The piece's deck address goes to `open_request` for the host to follow; what the deck cannot open
    /// becomes a status.
    fn inspector_open(&mut self) -> InspectorAnswer {
        let Some(view) = self.inspector() else { return InspectorAnswer::Ignored };
        if let Some(address) = view.open {
            self.open_request = Some(address.clone());
            return InspectorAnswer::Open(address);
        }
        if let Some(note) = view.open_note {
            // a season script's own reading and editing in Story is #1109's approved unit
            let dependency = if view.kind == "script" { " (#1109)" } else { "" };
            self.status = Some(format!("{}: {note}{dependency}", view.id));
        }
        InspectorAnswer::Ignored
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
        if let Some(based) = &self.based {
            y += controls::section(d, t, area.x, y, area.w, "BASED ON", false);
            row(d, t, area, &mut y, "base", &based_text(based));
            row(d, t, area, &mut y, "follow", &follow_text(&based.follow));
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
        if self.open.is_some() {
            y += controls::section(d, t, area.x, y, area.w, "PIECE", false);
            for r in controls::pills(d, t, area.x, y, t.size.row - 4.0, &["Open"], usize::MAX) {
                hits.push((r, InspectorPress::Open));
            }
            y += t.size.row;
        } else if let Some(note) = self.open_note {
            line(d, t, Rect { y, ..area }, note, t.color.muted);
            y += t.size.tree_row;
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

fn row(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, label: &str, value: &str) {
    controls::row(d, t, area, y, label, &fit_sans(d, t.size.font, value, area.w - t.size.rem(6.0)));
}

fn line(d: &mut DrawList, t: &Tokens, area: Rect, text: &str, ink: [f32; 4]) {
    let text = fit_sans(d, t.size.font, text, area.w - 2.0 * t.size.pad);
    d.sans(area.x + t.size.pad, area.y + t.size.pad, t.size.font, &text, ink);
}

/// a stored number as the Inspector says it
fn num(v: f64) -> String {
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
