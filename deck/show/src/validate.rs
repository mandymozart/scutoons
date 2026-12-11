//! Validity is the core's (RULES A2). [`validate`] reads one document; [`resolve`] follows the seats from the top, the only
//! way a tree exists (the child does not name its parent, SHOW.md §4b), and writes down the exact versions a flash carries.
use crate::document::{Addressed, Cell, Face, OutletKind, Pinned, Question, Row, Seat, Show, READER};
use protocol::{Filter, PARENT};
use deck_space::rig::address::{Place, Target};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// What is wrong with a show. All of them are reported at once: the editor lists them (#91).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Duplicate { what: &'static str, id: String },
    /// a reference that finds nothing
    Unknown { what: &'static str, id: String, at: Spot },
    /// a cell or a field its place cannot hold
    Refused { at: Spot, why: String },
    /// a seat uses what the child's face does not show
    FaceLacks { seat: String, what: &'static str, id: String },
    /// `a › b › a`, by show id
    Cycle { path: Vec<String> },
}

/// Where in a document a problem is (#91: the problems list points at it, a click selects it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spot {
    /// the document as a whole (its id, its columns)
    Show,
    Face,
    Seat(String),
    Row(String),
    Cell { row: String, column: String },
}

impl fmt::Display for Spot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Spot::Show => write!(f, "show"),
            Spot::Face => write!(f, "the face"),
            Spot::Seat(s) => write!(f, "seat '{s}'"),
            Spot::Row(r) => write!(f, "row '{r}'"),
            Spot::Cell { row, column } => write!(f, "row '{row}', '{column}'"),
        }
    }
}

impl Problem {
    /// where it is
    pub fn spot(&self) -> Spot {
        match self {
            Problem::Unknown { at, .. } | Problem::Refused { at, .. } => at.clone(),
            Problem::Duplicate { what: "row", id } => Spot::Row(id.clone()),
            Problem::Duplicate { what: "seat", id } | Problem::FaceLacks { seat: id, .. } => Spot::Seat(id.clone()),
            Problem::Duplicate { .. } | Problem::Cycle { .. } => Spot::Show,
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::Duplicate { what, id } => write!(f, "two {what}s named '{id}'"),
            Problem::Unknown { what, id, at } => write!(f, "{at}: no {what} '{id}'"),
            Problem::Refused { at, why } => write!(f, "{at}: {why}"),
            Problem::FaceLacks { seat, what, id } => write!(f, "seat '{seat}': the child's face has no {what} '{id}'"),
            Problem::Cycle { path } => write!(f, "a cycle of shows: {}", path.join(" › ")),
        }
    }
}

/// what a show without its toon is told
pub const NO_TOON: &str = "it names no toon – pick the show's toon";

fn refused(at: &Spot, why: impl Into<String>) -> Problem {
    Problem::Refused { at: at.clone(), why: why.into() }
}

/// ids that must be unique among `seen`
fn unique<'a>(what: &'static str, ids: impl Iterator<Item = &'a String>, seen: &mut BTreeSet<&'a str>, out: &mut Vec<Problem>) {
    for id in ids {
        if id.is_empty() {
            out.push(refused(&Spot::Show, format!("an empty {what} id")));
        } else if !seen.insert(id) {
            out.push(Problem::Duplicate { what, id: id.clone() });
        }
    }
}

fn place(at: &Spot, text: &str, out: &mut Vec<Problem>) -> Option<Place> {
    Place::parse(text).map_err(|why| out.push(refused(at, why))).ok()
}

/// a Library file address (`image:<path>` / `video:<path>`), the same shape a story slot's upload accepts
fn file_reference(text: &str) -> bool {
    ["image:", "video:"].iter().any(|kind| {
        text.strip_prefix(kind).is_some_and(|path| !path.is_empty() && !path.contains(char::is_whitespace))
    })
}

/// a cell slot's output reference: a place as before (`scene:<id>` and the other places older shows may name), a
/// Library file, or a canvas (`generator:<id>`). A file is no `Place`, so it returns `None` after passing here.
fn output_reference(at: &Spot, text: &str, out: &mut Vec<Problem>) -> Option<Place> {
    if file_reference(text) {
        return None;
    }
    if (text.starts_with("image:") || text.starts_with("video:")) && !file_reference(text) {
        out.push(refused(at, "a Library file is image:<path> or video:<path>, without space"));
        return None;
    }
    place(at, text, out)
}

/// the canvas use of a play cell: a generator piece needs the use's stable slot id; the use belongs to no other piece.
/// A master instance pin names the same master at an exact content version whose copy the show holds.
fn cell_canvas(show: &Show, at: &Spot, piece: Option<&str>, canvas: Option<&crate::document::CellCanvas>, out: &mut Vec<Problem>) {
    let generator = piece.and_then(|p| p.strip_prefix("generator:"));
    match (generator, canvas) {
        (Some(_), None) => out.push(refused(at, "a generator piece is a cell canvas: it needs its slot")),
        (None, Some(_)) => out.push(refused(at, "a cell canvas belongs to a generator:<id> piece")),
        (Some(id), Some(canvas)) => {
            if !deck_space::masters::valid_id(&canvas.slot) {
                out.push(refused(at, format!("'{}' is no cell-slot id (a-z, 0-9, _ . -, at most 64)", canvas.slot)));
            }
            if !deck_space::masters::valid_id(id) {
                out.push(refused(at, format!("'generator:{id}' is no master canvas id")));
            }
            if let Some(pin) = &canvas.pin {
                if pin.id != id {
                    out.push(refused(at, format!("the pin names '{}' but the piece is generator:{id}", pin.id)));
                }
                if !pin.exact() {
                    out.push(refused(at, "a cell canvas pins an exact master version (16 hex)"));
                } else if !show.canvases.contains_key(&pin.selector("generator")) {
                    out.push(refused(at, format!("{} is missing: the show does not hold the version this cell is pinned to", pin.selector("generator"))));
                }
            }
            if let Some(source) = &canvas.source {
                if source.trim().is_empty() {
                    out.push(refused(at, "an empty cell-canvas source"));
                } else if source.starts_with("generator:") {
                    out.push(refused(at, "a cell-canvas source is the direct piece or file it replaces, not another canvas"));
                } else {
                    drop(output_reference(at, source, out));
                }
            }
        }
        (None, None) => {}
    }
}

/// a cell on a stage outlet
fn stage_cell(show: &Show, at: &Spot, cell: &Cell, out: &mut Vec<Problem>) {
    match cell {
        Cell::Play { piece, send, shot, pick, canvas, .. } => {
            cell_canvas(show, at, piece.as_deref(), canvas.as_ref(), out);
            match piece {
                Some(p) if pick.is_some() => {
                    // #1106: a picked cell names a story scene or one of its representations, `chapter:<n>.<id>` – the
                    // conductor resolves it against the fed chapters, so no `Place` check here
                    match p.strip_prefix("chapter:").and_then(|r| r.split_once('.')) {
                        Some((n, id)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && !id.is_empty() => {}
                        _ => out.push(refused(at, "a pick plays a chapter:<n>.<id> piece – the story scene or its representation")),
                    }
                    if let Some(s) = shot {
                        if let Some(Err(why)) = deck_space::rig::address::CameraWord::parse(&format!("{}:{s}", deck_space::rig::address::SHOT)) {
                            out.push(refused(at, why));
                        }
                    }
                }
                Some(p) => {
                    let p = output_reference(at, p, out);
                    if let Some(s) = shot {
                        if !p.is_some_and(|p| p.kind == "scene") {
                            out.push(refused(at, "a shot belongs to a scene's camera – the piece is no scene"));
                        }
                        if let Some(Err(why)) = deck_space::rig::address::CameraWord::parse(&format!("{}:{s}", deck_space::rig::address::SHOT)) {
                            out.push(refused(at, why));
                        }
                    }
                }
                None => out.push(refused(at, "`play` on a stage outlet names a piece")),
            }
            if !send.is_empty() {
                out.push(refused(at, "`send` belongs to a device outlet"));
            }
        }
        Cell::Values { piece, .. } => drop(place(at, piece, out)),
        Cell::Mirror { of } => match show.outlet(of) {
            None => out.push(Problem::Unknown { what: "outlet", id: of.clone(), at: at.clone() }),
            Some(o) if o.kind == OutletKind::Device => out.push(refused(at, "a device outlet cannot be mirrored")),
            Some(_) => {}
        },
        Cell::Keep | Cell::Black => {}
        Cell::Go { .. } | Cell::Free => out.push(refused(at, "`go` and `free` are for a seat's column")),
        Cell::Look { .. } => out.push(refused(at, "a look is for a device outlet's lamps")),
        Cell::Ask { question } if show.question(question).is_none() => out.push(Problem::Unknown { what: "question", id: question.clone(), at: at.clone() }),
        Cell::Ask { .. } => {}
    }
}

/// a cell on a device outlet: `play` with messages, a look that lights a fixture there, or `keep`
fn device_cell(show: &Show, outlet: &str, at: &Spot, cell: &Cell, out: &mut Vec<Problem>) {
    match cell {
        Cell::Play { piece: None, send, .. } if !send.is_empty() => {}
        Cell::Keep => {}
        Cell::Look { look, .. } => match show.look(look) {
            None => out.push(Problem::Unknown { what: "look", id: look.clone(), at: at.clone() }),
            Some(l) if l.dmx(show, outlet, None).is_empty() => out.push(refused(at, format!("the look '{look}' lights no fixture on '{outlet}'"))),
            Some(_) => {}
        },
        _ => out.push(refused(at, "a device outlet takes `play` with `send`, a `look`, or `keep`")),
    }
}

/// the fixtures (on a device outlet, inside the universe, each channel once) and the looks (known fixtures and channels)
fn lights(show: &Show, out: &mut Vec<Problem>) {
    let mut ids = BTreeSet::new();
    unique("fixture", show.fixtures.iter().map(|f| &f.id), &mut ids, out);
    let mut taken: BTreeMap<(&str, u16), &str> = BTreeMap::new();
    for f in &show.fixtures {
        let at = Spot::Show;
        match show.outlet(&f.outlet) {
            None => out.push(Problem::Unknown { what: "outlet", id: f.outlet.clone(), at: at.clone() }),
            Some(o) if o.kind != OutletKind::Device => out.push(refused(&at, format!("fixture '{}': '{}' is no device outlet", f.id, f.outlet))),
            Some(_) => {}
        }
        let last = f.address as usize + f.profile.channels().len() - 1;
        if f.address == 0 || last > 512 {
            out.push(refused(&at, format!("fixture '{}': channels {}–{last} are outside 1–512", f.id, f.address)));
        }
        for ch in f.address..=(last.min(512) as u16) {
            if let Some(other) = taken.insert((f.outlet.as_str(), ch), &f.id) {
                out.push(refused(&at, format!("fixture '{}': channel {ch} is already '{other}'s", f.id)));
                break;
            }
        }
    }
    let mut looks = BTreeSet::new();
    unique("look", show.looks.iter().map(|l| &l.id), &mut looks, out);
    for l in &show.looks {
        for (fixture, set) in &l.values {
            let Some(f) = show.fixture(fixture) else {
                out.push(Problem::Unknown { what: "fixture", id: fixture.clone(), at: Spot::Show });
                continue;
            };
            for c in set.keys().filter(|c| !f.profile.channels().contains(&c.as_str())) {
                out.push(refused(&Spot::Show, format!("look '{}': fixture '{fixture}' has no channel '{c}'", l.id)));
            }
        }
    }
}

/// a cell on a seat's column: a row the seat uses, `free` or `keep`
fn seat_cell(seat: &Seat, at: &Spot, cell: &Cell, out: &mut Vec<Problem>) {
    match cell {
        Cell::Go { row } if !seat.uses.rows.contains(row) => out.push(Problem::Unknown { what: "row in the seat's `uses`", id: row.clone(), at: at.clone() }),
        Cell::Go { .. } | Cell::Free | Cell::Keep => {}
        _ => out.push(refused(at, "a seat takes `go`, `free` or `keep`")),
    }
}

/// `a.of = b, b.of = a` inside one row; reported once, from the smallest member of the circle
fn mirror_circles(row: &Row, out: &mut Vec<Problem>) {
    for (start, cell) in &row.cells {
        let Cell::Mirror { of } = cell else { continue };
        let mut path = vec![start.as_str()];
        let mut next = of.as_str();
        while !path.contains(&next) {
            path.push(next);
            match row.cells.get(next) {
                Some(Cell::Mirror { of }) => next = of,
                _ => break,
            }
        }
        if next == start.as_str() && path.len() > 1 && path.iter().min() == Some(&start.as_str()) {
            out.push(refused(&Spot::Row(row.id.clone()), format!("mirrors go in a circle: {}", path.join(" › "))));
        }
    }
}

/// an address a row sends to: the one parser's address and action (RULES A14); a filter names something
fn addressed(at: &Spot, a: &Addressed, out: &mut Vec<Problem>) {
    if let Err(why) = Target::parse(&a.address) {
        out.push(refused(at, why));
    }
    if let Err(why) = Target::action(&a.action) {
        out.push(refused(at, format!("{}: {why}", a.address)));
    }
    if let Some(Err(why)) = deck_space::rig::address::PhoneCamera::parse(&a.address, &a.action) {
        out.push(refused(at, why));
    }
    if let Some(f) = &a.filter {
        filter(at, &a.address, f, out);
    }
}

/// #546: a filter (an address's `where`, a column's in a row): no empty group or device, an account list that names someone,
/// each account once
fn filter(at: &Spot, of: &str, f: &Filter, out: &mut Vec<Problem>) {
    if f.group.as_deref() == Some("") || f.device.as_deref() == Some("") {
        out.push(refused(at, format!("{of}: an empty filter")));
    }
    if let Some(list) = &f.account {
        if list.is_empty() {
            out.push(refused(at, format!("{of}: the filter's account list names nobody (leave it out: every account)")));
        }
        let mut seen = BTreeSet::new();
        for a in list.iter().filter(|a| !seen.insert(a.as_str())) {
            out.push(refused(at, format!("{of}: 'account:{}' twice", a.as_str())));
        }
    }
}

/// #546: a question of the show – an id, typed or the story's (one of them), its options' labels, the form's checks (deck-ui
/// `vote::problem`, the one place)
fn question(q: &Question, out: &mut Vec<Problem>) {
    let at = Spot::Show;
    let id = &q.id;
    match (&q.typed, &q.story) {
        (Some(_), Some(_)) => out.push(refused(&at, format!("question '{id}': typed or the story's, not both"))),
        (None, None) => out.push(refused(&at, format!("question '{id}': neither typed nor the story's"))),
        (None, Some(s)) if s.toon.is_empty() || s.event.is_empty() => out.push(refused(&at, format!("question '{id}': the story's choice names no toon or event"))),
        _ => {}
    }
    let options = q.options();
    for (i, o) in options.iter().enumerate() {
        if protocol::content_text::pick_text(o, "en", None).is_none() {
            out.push(refused(&at, format!("question '{id}': option {} has no label", i + 1)));
        }
    }
    let rule = crate::vote::rule(q.rule);
    if let Some(why) = deck_ui::vote::problem(options.len(), rule, q.n.unwrap_or(0), q.seconds, q.fallback) {
        out.push(refused(&at, format!("question '{id}': {why}")));
    }
}

/// #546: a row's questions – one per row (the relay runs one vote at a time), the same filter on every column that asks it
/// (the relay tests one per vote); a column's filter on a stage outlet of the show
fn asks(show: &Show, row: &Row, out: &mut Vec<Problem>) {
    let at = Spot::Row(row.id.clone());
    let asked: BTreeSet<&str> = row.cells.values().filter_map(|c| if let Cell::Ask { question } = c { Some(question.as_str()) } else { None }).collect();
    if asked.len() > 1 {
        let names: Vec<String> = asked.iter().map(|q| format!("'{q}'")).collect();
        out.push(refused(&at, format!("one question per row, it asks {}", names.join(" and "))));
    }
    for q in asked {
        let columns: Vec<&str> = row.cells.iter().filter(|(_, c)| matches!(c, Cell::Ask { question } if question == q)).map(|(k, _)| k.as_str()).collect();
        let first = row.r#where.get(columns[0]);
        if columns.iter().any(|c| row.r#where.get(*c) != first) {
            out.push(refused(&at, format!("the columns of question '{q}' ({}) carry different filters", columns.join(", "))));
        }
    }
    for (column, f) in &row.r#where {
        let at = Spot::Cell { row: row.id.clone(), column: column.clone() };
        match show.outlet(column) {
            Some(o) if o.kind == OutletKind::Stage => {}
            Some(_) => out.push(refused(&at, "a filter is for a stage outlet's column, a device outlet has no audience")),
            None if show.seat(column).is_some() => out.push(refused(&at, "a filter is for a stage outlet's column, not a seat's")),
            None => out.push(Problem::Unknown { what: "outlet", id: column.clone(), at: at.clone() }),
        }
        filter(&at, &format!("the filter of '{column}'"), f, out);
    }
}

/// #478: a role's filter – a stage outlet's only (proposal, no owner word yet: a device outlet is a bridge's, no deck takes
/// it, so it is no role); every fact once, each a
/// place the one parser reads (`device:<word>`, `group:<word>`, RULES A14); a filter that names nothing lets nobody in.
fn admits(outlet: &crate::document::Outlet, out: &mut Vec<Problem>) {
    let Some(a) = &outlet.admits else { return };
    let at = Spot::Show;
    let id = &outlet.id;
    if outlet.kind == OutletKind::Device {
        out.push(refused(&at, format!("outlet '{id}': a device outlet is no role, it takes no `for`")));
    }
    let accounts = a.account.iter().flatten().map(|x| ("account", x.as_str().to_string()));
    let facts: Vec<(&str, String)> = accounts.chain(a.device.iter().flatten().map(|d| ("device", d.clone()))).chain(a.group.iter().flatten().map(|g| ("group", g.clone()))).collect();
    if facts.is_empty() && a.approved != Some(true) {
        out.push(refused(&at, format!("outlet '{id}': `for` names nobody (leave it out: anyone with the code)")));
    }
    let mut seen = BTreeSet::new();
    for (kind, value) in facts {
        let fact = format!("{kind}:{value}");
        match Place::parse(&fact) {
            Err(why) => out.push(refused(&at, format!("outlet '{id}': {why}"))),
            Ok(_) if !seen.insert(fact.clone()) => out.push(refused(&at, format!("outlet '{id}': '{fact}' twice"))),
            Ok(_) => {}
        }
    }
}

/// A column group is one head over adjacent outlets: named, and not split by another column.
fn groups(show: &Show, out: &mut Vec<Problem>) {
    let mut ended = BTreeSet::new();
    let mut last: Option<&str> = None;
    for o in &show.outlets {
        let group = o.group.as_deref();
        if group.is_some_and(|g| g.trim().is_empty()) {
            out.push(refused(&Spot::Show, format!("outlet '{}': an empty group (leave it out: no group)", o.id)));
        }
        if group != last {
            if let Some(g) = group.filter(|g| ended.contains(*g)) {
                out.push(refused(&Spot::Show, format!("outlet '{}': the group '{g}' is split, its columns stand apart", o.id)));
            }
            ended.extend(last);
        }
        last = group;
    }
}

/// The reader the show says it needs: no more than this deck's, and no less than what it uses – else an older deck would
/// take a show it misreads (the editor stamps it on every edit, `Show::stamp`).
fn reader(show: &Show, out: &mut Vec<Problem>) {
    reader_of(show, READER, out);
}

/// the same check through another build's eyes: `deck` is the reader that build carries (this build's [`READER`]), so
/// #1207 u3's close-out pins what a `reads: 3` show meets on a reader-2 deck.
fn reader_of(show: &Show, deck: u32, out: &mut Vec<Problem>) {
    let (says, needs) = (show.reads.unwrap_or(1), show.reader_needed());
    if says > deck {
        out.push(refused(&Spot::Show, format!("it needs a newer deck: show reader {says}, this deck reads {deck} – update the deck")));
    } else if says < needs {
        out.push(refused(&Spot::Show, format!("it uses show reader {needs} storage: it needs \"reads\": {needs}, so an older deck refuses it")));
    }
}

/// a key in a home document's `canvases` map: the canvas address, or an exact pinned copy as
/// `generator:<id>@<16 hex>` (the story slot pinning rule, reused for show cells)
fn canvas_key(key: &str) -> Option<&str> {
    let (base, version) = key.split_once('@').map_or((key, None), |(base, version)| (base, Some(version)));
    deck_space::masters::master_id(base)?;
    if let Some(version) = version {
        if !(version.len() == 16 && version.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))) {
            return None;
        }
    }
    Some(base)
}

/// The reader-4 canvas storage: canvases are keyed by their own `generator:<id>` or an exact pinned copy's selector
/// and hold a readable canvas document naming the canvas address; results and own values are keyed by a well-formed
/// slot id. Orphaned keys are allowed here on purpose (the archive-or-delete-on-demand rule), but broken JSON is not.
fn canvas_storage(show: &Show, out: &mut Vec<Problem>) {
    for (key, text) in &show.canvases {
        let Some(base) = canvas_key(key) else {
            out.push(refused(&Spot::Show, format!("canvases key '{key}' is no generator:<id> or generator:<id>@<version>")));
            continue;
        };
        match serde_json::from_str::<serde_json::Value>(text) {
            Ok(doc) if doc.is_object() => {
                if doc.get("id").and_then(serde_json::Value::as_str) != Some(base) {
                    out.push(refused(&Spot::Show, format!("canvas '{key}' names another id inside")));
                }
            }
            _ => out.push(refused(&Spot::Show, format!("canvas '{key}' is no readable JSON object"))),
        }
    }
    for key in show.spore_results.keys().chain(show.own_values.keys()) {
        if !deck_space::masters::valid_id(key) {
            out.push(refused(&Spot::Show, format!("canvas-use key '{key}' is no cell-slot id")));
        }
    }
    for (key, text) in &show.spore_results {
        if !serde_json::from_str::<serde_json::Value>(text).is_ok_and(|doc| doc.is_object()) {
            out.push(refused(&Spot::Show, format!("spore results '{key}' are no readable JSON object")));
        }
    }
}

/// One document on its own. Empty = valid.
pub fn validate(show: &Show) -> Vec<Problem> {
    let mut out = vec![];
    if show.id.is_empty() {
        out.push(refused(&Spot::Show, "an empty id"));
    }
    if show.toons.is_empty() {
        out.push(refused(&Spot::Show, NO_TOON));
    }
    for (i, toon) in show.toons.iter().enumerate() {
        if toon.is_empty() || !toon.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_') {
            out.push(refused(&Spot::Show, format!("the toon '{toon}' is no toon id")));
        } else if show.toons[..i].contains(toon) {
            out.push(refused(&Spot::Show, format!("the toon '{toon}' is named twice")));
        }
    }
    if let Some(e) = show.background.as_ref().and_then(deck_space::Background::check) {
        out.push(refused(&Spot::Show, format!("background: {e}")));
    }
    if let Some(e) = show.tempo.as_ref().and_then(crate::document::Tempo::check) {
        out.push(refused(&Spot::Show, e));
    }
    // outlets and seats are the matrix's columns, one name for each
    let mut columns = BTreeSet::new();
    unique("outlet", show.outlets.iter().map(|o| &o.id), &mut columns, &mut out);
    unique("seat", show.seats.iter().map(|s| &s.id), &mut columns, &mut out);
    let mut rows = BTreeSet::new();
    unique("row", show.rows.iter().map(|r| &r.id), &mut rows, &mut out);

    // #90: `foyer/wall` is an outlet of the child in a seat, `parent` is the far end of the link
    for id in show.outlets.iter().map(|o| &o.id).chain(show.seats.iter().map(|s| &s.id)) {
        if id == PARENT || id.contains('/') {
            out.push(refused(&Spot::Show, format!("a column cannot be named '{id}'")));
        }
    }
    for outlet in &show.outlets {
        admits(outlet, &mut out);
    }
    groups(show, &mut out);

    for seat in &show.seats {
        let at = Spot::Seat(seat.id.clone());
        if seat.show.id.is_empty() {
            out.push(refused(&at, "it names no show"));
        }
        if let Some(p) = seat.sits.as_deref().and_then(|s| place(&at, s, &mut out)) {
            if p.kind != "deck" && p.kind != "member" {
                out.push(refused(&at, format!("a deck or a member sits on a seat, not a {}", p.kind)));
            }
        }
    }

    reader(show, &mut out);
    canvas_storage(show, &mut out);
    let mut cell_slots: BTreeMap<&str, Spot> = BTreeMap::new();
    for row in &show.rows {
        for (column, cell) in &row.cells {
            let Cell::Play { canvas: Some(canvas), .. } = cell else { continue };
            let at = Spot::Cell { row: row.id.clone(), column: column.clone() };
            if let Some(first) = cell_slots.get(canvas.slot.as_str()) {
                out.push(refused(&at, format!("cell slot '{}' is already used at {}", canvas.slot, first)));
            } else {
                cell_slots.insert(canvas.slot.as_str(), at);
            }
        }
    }
    for (i, row) in show.rows.iter().enumerate() {
        // several rows may listen to one event, a row to several; a row's fire names a row of this show, not its own
        let at = Spot::Row(row.id.clone());
        for (i, event) in row.fire.event.iter().enumerate() {
            if event.trim().is_empty() {
                out.push(refused(&at, "an empty event id"));
            } else if row.fire.event.iter().take(i).any(|e| e == event) {
                out.push(refused(&at, format!("the event '{event}' is named twice")));
            } else if let Some(other) = event.strip_prefix(crate::document::ROW_FIRED) {
                if other == row.id {
                    out.push(refused(&at, "a row cannot fire on its own fire"));
                } else if show.row(other).is_none() {
                    out.push(Problem::Unknown { what: "row", id: other.to_string(), at: at.clone() });
                }
            }
        }
        for (column, cell) in &row.cells {
            let at = Spot::Cell { row: row.id.clone(), column: column.clone() };
            if let Some(outlet) = show.outlet(column) {
                match outlet.kind {
                    OutletKind::Stage => stage_cell(show, &at, cell, &mut out),
                    OutletKind::Device => device_cell(show, column, &at, cell, &mut out),
                }
                if matches!(cell, Cell::Mirror { of } if of == column) {
                    out.push(refused(&at, "an outlet cannot mirror itself"));
                }
            } else if let Some(seat) = show.seat(column) {
                seat_cell(seat, &at, cell, &mut out);
            } else {
                out.push(Problem::Unknown { what: "outlet or seat", id: column.clone(), at });
            }
        }
        mirror_circles(row, &mut out);
        for a in &row.addresses {
            addressed(&Spot::Row(row.id.clone()), a, &mut out);
        }
        asks(show, row, &mut out);
        // the hand wires: the shared check on the row's projected weave (#1206 unit 3), a twin named as one of two
        let weave = crate::weave::show_weave(show, i);
        let mut spores = BTreeSet::new();
        for s in &row.weave.spores {
            if s.id.is_empty() {
                out.push(refused(&at, "an empty spore id"));
            } else if !spores.insert(s.id.as_str()) || weave.spores.iter().filter(|known| known.id == s.id).count() > 1 {
                out.push(refused(&at, format!("two spores named '{}'", s.id)));
            }
            for problem in protocol::spore_checks::interface_problems(s) {
                out.push(refused(&at, format!("spore '{}': {}", s.id, problem.text)));
            }
        }
        for t in &row.weave.threads {
            if row.weave.threads.iter().filter(|x| x.id == t.id).count() > 1 {
                out.push(refused(&at, format!("{}: wired twice", crate::wiring::words(t))));
            } else if let Err(why) = protocol::spore_checks::check_wire(&weave, &t.from, &t.to, |id| id == t.id) {
                out.push(refused(&at, crate::wiring::says(&weave, t, why)));
            }
        }
    }

    // #546: each question once, checked, and asked somewhere
    let mut questions = BTreeSet::new();
    unique("question", show.questions.iter().map(|q| &q.id), &mut questions, &mut out);
    for q in &show.questions {
        question(q, &mut out);
        if !show.rows.iter().any(|r| r.cells.values().any(|c| matches!(c, Cell::Ask { question } if *question == q.id))) {
            out.push(refused(&Spot::Show, format!("question '{}' is asked in no row", q.id)));
        }
    }

    lights(show, &mut out);
    for id in show.face.rows.iter().filter(|r| show.row(r).is_none()) {
        out.push(Problem::Unknown { what: "row", id: id.clone(), at: Spot::Face });
    }
    for id in show.face.outlets.iter().filter(|o| show.outlet(o).is_none()) {
        out.push(Problem::Unknown { what: "outlet", id: id.clone(), at: Spot::Face });
    }
    out
}

/// One document and the tree under it, checked for the API (the build service, #90): the core's own words, one per problem.
pub fn problems(document: &serde_json::Value, shows: &[serde_json::Value]) -> Vec<String> {
    let Ok(root) = serde_json::from_value::<Show>(document.clone()) else {
        return match crate::document::parse(&document.to_string()) {
            Err(e) => vec![e.to_string()],
            Ok(_) => vec![],
        };
    };
    let mut library = BTreeMap::new();
    let mut out: Vec<String> = vec![];
    for s in shows {
        match serde_json::from_value::<Show>(s.clone()) {
            Ok(show) => {
                library.insert(Pinned { id: show.id.clone(), version: show.version }, show);
            }
            Err(e) => out.push(format!("a child show: {e}")),
        }
    }
    if let Err(problems) = resolve(&root, &library) {
        out.extend(problems.iter().map(Problem::to_string));
    }
    out
}

/// Where the shows of a tree come from (the API later, #90; a map of hand-written documents now).
pub trait Library {
    fn show(&self, pinned: &Pinned) -> Option<&Show>;
}

impl Library for BTreeMap<Pinned, Show> {
    fn show(&self, pinned: &Pinned) -> Option<&Show> {
        self.get(pinned)
    }
}

/// The tree in exact versions, the root first, each show once: what "the show at a pinned version" means for a tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lock {
    pub shows: Vec<Pinned>,
}

fn face_uses(seat: &Seat, face: &Face, out: &mut Vec<Problem>) {
    let lacks = |what: &'static str, used: &[String], has: &[String], out: &mut Vec<Problem>| {
        for id in used.iter().filter(|u| !has.contains(u)) {
            out.push(Problem::FaceLacks { seat: seat.id.clone(), what, id: id.clone() });
        }
    };
    lacks("row", &seat.uses.rows, &face.rows, out);
    lacks("event", &seat.uses.events, &face.events, out);
    lacks("outlet", &seat.uses.outlets, &face.outlets, out);
}

fn walk(show: &Show, library: &impl Library, path: &mut Vec<String>, lock: &mut Vec<Pinned>, out: &mut Vec<Problem>) {
    path.push(show.id.clone());
    let pinned = Pinned { id: show.id.clone(), version: show.version };
    if !lock.contains(&pinned) {
        lock.push(pinned);
    }
    out.extend(validate(show));
    for seat in &show.seats {
        let Some(child) = library.show(&seat.show) else {
            out.push(Problem::Unknown { what: "show", id: seat.show.to_string(), at: Spot::Seat(seat.id.clone()) });
            continue;
        };
        face_uses(seat, &child.face, out);
        if path.contains(&child.id) {
            let mut cycle = path.clone();
            cycle.push(child.id.clone());
            out.push(Problem::Cycle { path: cycle });
        } else {
            walk(child, library, path, lock, out);
        }
    }
    path.pop();
}

/// The whole tree from its top document: valid, with every version it runs on.
pub fn resolve(root: &Show, library: &impl Library) -> Result<Lock, Vec<Problem>> {
    let (mut path, mut shows, mut problems) = (vec![], vec![], vec![]);
    walk(root, library, &mut path, &mut shows, &mut problems);
    if problems.is_empty() {
        Ok(Lock { shows })
    } else {
        Err(problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1207 u3's close-out: a row that stores a weave asks `reads: 3`; a reader-2 deck (the build before it) refuses
    /// the show with the one sentence instead of misreading it, and this deck (3) takes it.
    #[test]
    fn a_stored_weave_show_is_refused_by_an_older_deck_with_the_sentence() {
        let doc = r#"{ "id": "s", "version": 1, "toons": ["catpope"], "outlets": [{ "id": "left" }],
            "rows": [{ "id": "a", "weave": { "canvas": { "groups": [{ "id": "g", "label": "G", "spores": [] }] } } }] }"#;
        let mut show: Show = serde_json::from_str(doc).unwrap();
        assert_eq!(show.reader_needed(), 3, "a row that stores a weave needs reader 3");
        show.stamp();
        let mut older = vec![];
        reader_of(&show, 2, &mut older);
        assert_eq!(
            older,
            vec![refused(&Spot::Show, "it needs a newer deck: show reader 3, this deck reads 2 – update the deck")]
        );
        let mut mine = vec![];
        reader(&show, &mut mine);
        assert!(mine.is_empty(), "this deck (reader {READER}) reads the weave it stores");
    }

    fn canvas_doc(slot: &str) -> String {
        let canvas_json = serde_json::to_string(&serde_json::json!({ "id": "generator:shot-picture" }).to_string()).unwrap();
        let results_json = serde_json::to_string(&"{}".to_string()).unwrap();
        format!(
            r#"{{ "id": "s", "version": 1, "toons": ["catpope"], "outlets": [{{ "id": "left" }}], "reads": 4,
            "canvases": {{ "generator:shot-picture@0123456789abcdef": {canvas_json} }},
            "spore_results": {{ "{slot}": {results_json} }}, "own_values": {{ "{slot}": {{}} }},
            "rows": [{{ "id": "opening", "cells": {{ "left": {{ "mode": "play", "piece": "generator:shot-picture",
                "canvas": {{ "slot": "{slot}", "pin": {{ "id": "shot-picture", "version": "0123456789abcdef" }}, "source": "scene:nave" }} }} }} }}] }}"#
        )
    }

    /// a hand-written cell-canvas document is valid, asks reader 4, and round-trips with its use data.
    #[test]
    fn a_cell_canvas_show_validates_and_stamps_reader_four() {
        let doc = canvas_doc("cell-opening-left");
        let mut show: Show = serde_json::from_str(&doc).unwrap();
        assert!(validate(&show).is_empty(), "{}", validate(&show).iter().map(Problem::to_string).collect::<Vec<_>>().join("; "));
        assert_eq!(show.reader_needed(), 4);
        show.stamp();
        assert_eq!(show.reads, Some(4));
        let written = serde_json::to_string(&show).unwrap();
        assert!(written.contains(r#""reads":4"#) && written.contains(r#""canvas""#));
        assert_eq!(serde_json::from_str::<Show>(&written).unwrap(), show, "round trip");
    }

    /// reader 3 storage alone stays reader 3; a show without it keeps its old bytes (no empty new maps).
    #[test]
    fn reader_three_storage_stays_three_and_old_shows_write_no_canvas_fields() {
        let doc = r#"{ "id": "s", "version": 1, "toons": ["catpope"], "outlets": [{ "id": "left" }],
            "rows": [{ "id": "a", "weave": { "canvas": { "groups": [{ "id": "g", "label": "G", "spores": [] }] } } }] }"#;
        let show: Show = serde_json::from_str(doc).unwrap();
        assert_eq!(show.reader_needed(), 3);
        let written = serde_json::to_string(&show).unwrap();
        for field in ["canvases", "spore_results", "own_values"] {
            assert!(!written.contains(&format!(r#""{field}""#)), "{field} is skipped while empty");
        }
        let old = r#"{ "id": "s", "version": 1, "toons": ["catpope"], "outlets": [{ "id": "left" }], "rows": [] }"#;
        let show: Show = serde_json::from_str(old).unwrap();
        assert_eq!(serde_json::from_str::<Show>(&serde_json::to_string(&show).unwrap()).unwrap(), show, "old shows round-trip as data");
    }

    /// the document spine refuses ambiguous or broken canvas uses before they can be published.
    #[test]
    fn broken_cell_canvas_storage_is_refused_in_clear_words() {
        let mut show: Show = serde_json::from_str(&canvas_doc("cell-opening-left")).unwrap();
        let cell = &mut show.rows[0].cells.get_mut("left").unwrap();
        if let Cell::Play { canvas, .. } = cell { canvas.as_mut().unwrap().pin.as_mut().unwrap().version = "1".into() }
        assert!(validate(&show).iter().any(|p| p.to_string().contains("exact master version")));
        let cell = &mut show.rows[0].cells.get_mut("left").unwrap();
        if let Cell::Play { canvas, piece, .. } = cell {
            canvas.as_mut().unwrap().pin.as_mut().unwrap().version = "0123456789abcdef".into();
            piece.replace("scene:nave".into());
        }
        assert!(validate(&show).iter().any(|p| p.to_string().contains("belongs to a generator:<id> piece")));
        let cell = &mut show.rows[0].cells.get_mut("left").unwrap();
        if let Cell::Play { piece, .. } = cell { piece.replace("generator:shot-picture".into()); }
        show.canvases.insert("bad-key".into(), "{}".into());
        assert!(validate(&show).iter().any(|p| p.to_string().contains("no generator:<id>")));
    }

    /// a cell slot id is stable identity, so two cells may not share it.
    #[test]
    fn two_cells_cannot_share_one_cell_slot_id() {
        let mut show: Show = serde_json::from_str(&canvas_doc("cell-opening-left")).unwrap();
        show.outlets.push(crate::document::Outlet { id: "right".into(), kind: OutletKind::Stage, label: None, admits: None, group: None });
        let cell = show.rows[0].cells.get("left").unwrap().clone();
        show.rows[0].cells.insert("right".into(), cell);
        assert!(
            validate(&show).iter().any(|p| p.to_string().contains("already used")),
            "{}",
            validate(&show).iter().map(Problem::to_string).collect::<Vec<_>>().join("; ")
        );
    }

    /// direct Library picture and video output references are valid piece references; whitespace is not.
    #[test]
    fn a_direct_library_file_piece_validates() {
        for (piece, problems) in [("image:catpope/still.webp", 0), ("video:catpope/clip.mp4", 0), ("image:bad path.webp", 1)] {
            let doc = format!(
                r#"{{ "id": "s", "version": 1, "toons": ["catpope"], "outlets": [{{ "id": "left" }}],
                "rows": [{{ "id": "a", "cells": {{ "left": {{ "mode": "play", "piece": "{piece}" }} }} }}] }}"#
            );
            let show: Show = serde_json::from_str(&doc).unwrap();
            assert_eq!(
                validate(&show).len(),
                problems,
                "{piece}: {}",
                validate(&show).iter().map(Problem::to_string).collect::<Vec<_>>().join("; ")
            );
        }
    }
}
