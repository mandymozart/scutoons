//! Show's side of the library (library.rs): what it lists – the book's published scenes, then the toon's drafts never
//! published (marked: new_scene.rs) –, the panel's content while the show names no toon or has no book, and a card
//! dropped on a cell: deck-show's `Edit::Piece`, the same edit as a pick in the picker; a refusal shows the core's
//! sentence where it was dropped. Nothing here decides which cell takes a piece (RULES A1, A2).
use super::rows::LOCALE;
use super::Host;
use crate::library::{Library, PANEL};
use deck_kit::base::draw::DrawList;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use deck_show::rows::{self, Edit, PieceView};
use deck_show::view;

/// what the panel says without a book
pub const NO_BOOK: &str = "the address book is still on its way";

impl Host {
    /// the book's published scenes, then the drafts (none without a book)
    pub(crate) fn scene_list(&self) -> Vec<PieceView> {
        let Some(b) = self.book.as_ref() else { return Vec::new() };
        let mut list = rows::pieces(b, "", LOCALE);
        list.extend(rows::draft_pieces(&self.drafts_unlisted(), ""));
        list
    }

    /// the library's entries for Show
    pub fn library_entries(&self) -> Vec<deck_catalog::library::Entry> {
        let mut entries = crate::library::of_show(self.scene_list(), self.book.as_deref());
        entries.extend(self.canvas_entries());
        entries
    }

    /// #1211: the canvases a cell can hold, as Library cards – the ones the show holds and the shipped ones – each with
    /// its output's word; a picture first: only a canvas whose output a show plays (a still, a scene) is offered
    fn canvas_entries(&self) -> Vec<deck_catalog::library::Entry> {
        use deck_catalog::library::{Entry, Kind, Preview};
        let doc = serde_json::to_value(self.shown()).unwrap_or_default();
        let held = doc.get("canvases").and_then(serde_json::Value::as_object).map(|m| m.keys().filter(|k| !k.contains('@')).cloned().collect::<Vec<_>>()).unwrap_or_default();
        let shipped = [deck_spores::builtin::INK.to_string()];
        let mut out: Vec<Entry> = Vec::new();
        for address in held.into_iter().chain(shipped) {
            if out.iter().any(|e| e.address == address) {
                continue;
            }
            let Ok(canvas) = deck_spores::authoring::resolve(&doc, &address, None, &address) else { continue };
            let output = deck_spores::results::show::output_of(&canvas).unwrap_or_default();
            if output != "still" && output != "scene" {
                continue;
            }
            out.push(Entry { address, label: canvas.name.clone(), detail: format!("canvas, {output}"), kind: Kind::Generator, preview: Preview::Kind, made_for: Vec::new() });
        }
        out
    }

    /// the cell under the pointer (row, column as the matrix counts) – where a piece would land
    pub(super) fn drop_target(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        self.hits.iter().rev().find_map(|(r, h)| match h {
            super::Hit::Cell(row, col) if r.has(x, y) => Some((*row, *col)),
            _ => None,
        })
    }

    /// Pieces let go at (x, y): on a cell of the rows band, or in the node view where the core says the first lands
    /// (node_drop.rs), the first selects the cell and becomes its piece, each next one the piece of the cell below (as
    /// far as the rows go), or the core says why not, there; the last cell landed on stays selected. False = neither a
    /// cell nor the node view there.
    pub fn drop_pieces(&mut self, pieces: &[String], x: f32, y: f32) -> bool {
        let plan = view::plan(self.shown());
        let in_nodes = || pieces.first().and_then(|p| self.node_drop(p, (x, y)));
        let target = self.drop_target(x, y).map(Ok).or_else(in_nodes);
        let (r, c) = match target {
            Some(Ok(_)) if self.locked => return self.drop_refused(super::live::LOCKED.into(), (x, y)),
            Some(Ok(at)) => at,
            Some(Err(why)) => return self.drop_refused(why, (x, y)),
            None => return false,
        };
        let Some(column) = plan.columns.get(c).map(|x| x.id.clone()) else { return true };
        let rows: Vec<String> = plan.rows.iter().skip(r).take(pieces.len()).map(|x| x.id.clone()).collect();
        for (k, (row, piece)) in rows.into_iter().zip(pieces).enumerate() {
            self.select_cell(r + k, c, false);
            // #1211: a canvas card makes the cell hold that canvas (a cell is a slot), every other card is its piece
            let landed = if piece.starts_with("generator:") {
                self.cell_canvas(&row, &column, piece)
            } else {
                self.edit_rows(&Edit::Piece { row, column: column.clone(), piece: piece.clone() })
            };
            if !landed {
                self.refused = Some((x, y));
                break;
            }
        }
        true
    }

    fn drop_refused(&mut self, why: String, at: (f32, f32)) -> bool {
        self.refuse(why);
        self.refused = Some(at);
        true
    }

    /// a scene opened from the library: Build edits it
    pub fn open_scene(&mut self, piece: &str) {
        self.ask_scene_build(piece);
    }
}

/// Show's library panel: the toon picker in place while the show names none, why there is no book yet, else the library
/// (a new scene is the ☰ menu's New …).
pub fn panel(d: &mut DrawList, t: &Tokens, host: &mut Host, lib: &mut Library, pointer: (f32, f32)) {
    let (pad, small) = (t.size.pad, t.size.small);
    if host.show_toon().is_some() && host.book.is_some() {
        if let Some(o) = host.show_panels.open(d, t, PANEL, pointer, 0) {
            lib.draw(d, t, o.area, pointer, None);
            host.show_panels.close(d, o, &mut lib.browser.hits);
        }
        return;
    }
    lib.browser.hits.clear();
    let Some(o) = host.show_panels.open(d, t, PANEL, pointer, host.hits.len()) else { return };
    let a = o.area;
    if host.show_toon().is_none() {
        super::toons::in_place(d, t, host, (a.x + pad, a.y + pad, a.w - 2.0 * pad));
    } else {
        let why = host.book_why.clone().unwrap_or_else(|| NO_BOOK.into());
        d.text(a.x + pad, a.y + pad, small, &controls::fit(&why, ((a.w - 2.0 * pad) / d.advance(small)).max(0.0) as usize), t.color.warn);
    }
    host.show_panels.close(d, o, &mut host.hits);
}

/// the panel's height while it only says why there is no book (else it measures itself)
pub fn note_height(t: &Tokens, host: &Host) -> Option<f32> {
    (host.show_toon().is_some() && host.book.is_none()).then_some(2.0 * t.size.pad + t.size.small * 1.6)
}

#[cfg(test)]
pub(in crate::show) mod tests {
    use super::super::rows::tests::{host_with, press, BOOK};
    use super::super::{Hit, Host};
    use crate::library::Library;
    use deck_catalog::library::Purpose;
    use deck_kit::editor::library::Did;
    use std::sync::Arc;

    const VOTE: &str = include_str!("../../../show/fixtures/vote-cell.show.json");

    fn with_book(doc: &str) -> Host {
        let mut host = host_with(doc);
        host.book = Some(Arc::new(deck_space::rig::book::Book::parse(BOOK).unwrap()));
        host
    }

    /// one Show frame with its library panel; the library's entries are the host's
    pub(in crate::show) fn frame(host: &mut Host, lib: &mut Library) {
        let (mut d, t) = (deck_kit::base::draw::DrawList::new(0.6), deck_kit::base::tokens::Tokens::default());
        host.hits.clear();
        super::super::author::draw(&mut d, &t, host, 2560.0, 1440.0, (0.0, 0.0));
        lib.set(Purpose::Show, host.library_entries());
        super::panel(&mut d, &t, host, lib, (0.0, 0.0));
    }

    /// the middle of the cell on `column` in `row`, as the last frame drew it
    fn cell_at(host: &Host, row: &str, column: &str) -> (f32, f32) {
        let plan = deck_show::view::plan(host.shown());
        let (r, c) = (plan.rows.iter().position(|x| x.id == row).unwrap(), plan.columns.iter().position(|x| x.id == column).unwrap());
        let (rect, _) = host.hits.iter().find(|(_, h)| *h == Hit::Cell(r, c)).unwrap();
        (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
    }

    /// the library's card of `address` carried to the cell on `column` in `row` and let go there
    pub(in crate::show) fn drag(host: &mut Host, lib: &mut Library, address: &str, row: &str, column: &str) -> (f32, f32) {
        // twice: the second frame lays the library out at the height the first drew
        frame(host, lib);
        frame(host, lib);
        let i = lib.entries.iter().position(|e| e.address == address).unwrap_or_else(|| panic!("{address} in {:?}", lib.entries));
        let (r, _) = *lib.browser.hits.iter().find(|(_, h)| *h == deck_kit::editor::library::Hit::Card(i)).expect("its card");
        static CLOCK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let now = f64::from(CLOCK.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) * 10.0;
        lib.browser.press(r.x + 4.0, r.y + 4.0, now);
        let at = cell_at(host, row, column);
        lib.browser.drag_to(at.0, at.1);
        assert!(lib.carried().is_some_and(|(_, takes)| takes.is_ok()), "Show takes a scene");
        let Some(Did::Drop { entry, at }) = lib.browser.release(at.0, at.1) else { panic!("a drop") };
        assert!(host.drop_pieces(&[lib.entries[entry].address.clone()], at.0, at.1), "a cell under the pointer");
        at
    }

    #[test]
    fn the_library_lists_the_books_scenes_and_characters_or_why_there_are_none() {
        let mut host = host_with(VOTE);
        host.book_why = Some("no address book – it comes with a toon".into());
        let mut lib = Library::new(std::env::temp_dir().join("deck-editor-show-library"));
        frame(&mut host, &mut lib);
        assert!(lib.browser.hits.is_empty(), "without a book: the note, no card");
        let mut host = with_book(VOTE);
        frame(&mut host, &mut lib);
        let listed: Vec<&str> = lib.entries.iter().map(|e| e.address.as_str()).collect();
        assert_eq!(listed, ["scene:nave", "scene:vigil", "character:catpope", "generator:ink"], "#1211: a cell holds a canvas too");
        assert!(!lib.browser.hits.iter().any(|(_, h)| *h == deck_kit::editor::library::Hit::Action), "a new scene is the ☰ menu's");
    }

    #[test]
    fn a_scene_dropped_on_a_cell_is_its_piece() {
        let mut host = with_book(VOTE);
        let mut lib = Library::new(std::env::temp_dir().join("deck-editor-show-library"));
        drag(&mut host, &mut lib, "scene:vigil", "opening", "middle");
        assert_eq!(host.status, "row 1 opening, middle: scene:vigil");
        assert_eq!((host.row, host.cell().map(String::as_str)), (0, Some("middle")), "the cell it landed on is selected");
        assert_eq!(host.refused, None);
        let before = host.shown().clone();
        assert!(!host.drop_pieces(&["scene:nave".into()], 1.0, 1.0), "let go over nothing: nothing changes");
        assert_eq!(host.shown(), &before);
    }

    /// #1211: a cell is a slot – the Library's canvas card let go on a cell makes it hold that canvas as an instance (its
    /// scene kept as the canvas's source); the inspector says what a fire plays; once the canvas picked a still, the
    /// row's ▶ plays that picture on the outlet; a scene cell beside it plays as before
    #[test]
    fn a_canvas_dropped_on_a_cell_is_held_and_its_pick_plays_when_the_row_fires() {
        let mut host = with_book(VOTE);
        let mut lib = Library::new(std::env::temp_dir().join("deck-editor-show-library"));
        drag(&mut host, &mut lib, "generator:ink", "opening", "middle");
        assert_eq!(host.refused, None, "{}", host.status);
        assert_eq!(host.status, "generator:ink in opening middle, as an instance: a fire plays what it picks");
        let doc = serde_json::to_value(host.shown()).unwrap();
        let cell = &doc["rows"][0]["cells"]["middle"];
        assert_eq!(cell["piece"], "generator:ink");
        assert_eq!(cell["canvas"]["source"], "scene:choir", "the scene it played is the canvas's source");
        let slot = cell["canvas"]["slot"].as_str().unwrap().to_string();
        let texts = {
            let (mut d, t) = (deck_kit::base::draw::DrawList::new(0.6), deck_kit::base::tokens::Tokens::default());
            host.hits.clear();
            super::super::author::draw(&mut d, &t, &mut host, 2560.0, 1440.0, (0.0, 0.0));
            d.texts().into_iter().map(str::to_string).collect::<Vec<_>>()
        };
        assert!(texts.iter().any(|t| t == deck_show::rows::PLAYS), "the inspector's line: {texts:?}");
        assert!(texts.iter().any(|t| t.starts_with("nothing picked yet")), "{texts:?}");
        // the canvas picked a still (its results, as a run and a pick write them)
        let still = "image:catpope/show/opening-middle-frame-1.png";
        let results = serde_json::json!({
            "owner": format!("show:vote-cell/{slot}"), "issued": 1,
            "items": [{ "id": { "run": 1, "take": null }, "made_by": { "canvas": "generator:ink", "version": 1, "run": 1, "from": 1 },
                "producer": "frame", "take": { "passed": { "work": still, "preview": still } } }],
            "layout": {}, "next_group": 0, "picked": { "run": 1, "take": null }, "pick_revision": 1
        });
        let mut doc = doc;
        doc["spore_results"] = serde_json::json!({ slot.clone(): results.to_string() });
        host.changed(deck_show::parse(&doc.to_string()).unwrap());
        host.sub.media_cdn("https://cdn.test");
        assert_eq!(deck_show::rows::canvas_plays(host.shown(), "opening", "middle").as_deref(), Some(still));
        press(&mut host, |h| *h == Hit::Fire(0));
        let on = |c: &str| host.sub.conductor().on_stage(c).map(|s| s.playing.clone());
        assert_eq!(on("middle"), Some(deck_show::conductor::Playing::Picture { of: "generator:ink".into(), media: still.into() }));
        assert!(matches!(on("left"), Some(deck_show::conductor::Playing::Piece { piece, .. }) if piece == "scene:nave"), "a scene cell plays as before");
    }

    #[test]
    fn a_canvas_is_refused_on_a_device_column() {
        let mut host = with_book(VOTE);
        let mut lib = Library::new(std::env::temp_dir().join("deck-editor-show-library"));
        let before = host.shown().clone();
        drag(&mut host, &mut lib, "generator:ink", "opening", "lamps");
        assert!(host.status.contains("no stage outlet"), "{}", host.status);
        assert_eq!(host.shown(), &before);
    }

    #[test]
    fn several_scenes_dropped_fill_the_cell_and_the_ones_below() {
        let mut host = with_book(VOTE);
        let mut lib = Library::new(std::env::temp_dir().join("deck-editor-show-library"));
        frame(&mut host, &mut lib);
        let at = cell_at(&host, "opening", "middle");
        assert!(host.drop_pieces(&["scene:vigil".into(), "scene:nave".into()], at.0, at.1));
        let doc = serde_json::to_value(host.shown()).unwrap();
        let piece = |r: usize| doc["rows"][r]["cells"]["middle"]["piece"].as_str().map(str::to_string);
        assert_eq!((piece(0).as_deref(), piece(1).as_deref()), (Some("scene:vigil"), Some("scene:nave")), "one cell down each");
        assert_eq!((host.row, host.refused), (1, None), "the last cell landed on is selected");
    }

    #[test]
    fn a_cell_that_takes_no_piece_refuses_in_the_cores_words_where_it_was_dropped() {
        let mut host = with_book(VOTE);
        let mut lib = Library::new(std::env::temp_dir().join("deck-editor-show-library"));
        let before = host.shown().clone();
        let at = drag(&mut host, &mut lib, "scene:nave", "crossroads", "lamps");
        assert!(host.status.starts_with("not changed: "), "{}", host.status);
        assert_eq!(host.refused, Some(at), "the ring where it was dropped");
        assert_eq!(host.shown(), &before);
        drag(&mut host, &mut lib, "scene:nave", "crossroads", "left");
        assert!(host.status.starts_with("not changed: "), "an ask cell takes no piece: {}", host.status);
        assert_eq!(host.shown(), &before);
        press(&mut host, |h| *h == Hit::RowAdd);
        assert_eq!(host.refused, None, "the next press clears it");
    }
}
