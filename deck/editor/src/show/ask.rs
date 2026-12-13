//! A vote as cells of the launcher, in the Show workspace (#551; SHOW.md §15 points 5, 6; owner 2026-11-14 [live]): a press
//! selects a cell, shift and a press add a column of the same row (a set within one row); the right click on the selection
//! opens deck-kit's typeahead – the Build workspace's context menu, the one element (owner: "the context typeahead we used
//! for the address") – with "New question …", the story's questions, "Add to question <q>" and "Leave the question", found
//! as typed. The question of the selected cell shows in the cell inspector: #533's form without groups for a typed one, the
//! story question's snapshot read-only with its warning. What is offered, what a pick and a field do and every word are
//! deck-show's (`question.rs`: `offers`, `inspect`, the `rows::Edit`s checked by validate); this file opens the typeahead,
//! lays the form out and hands the presses and the typed text in (RULES A1, A2).
use super::roles::{line, Typing};
use super::rows::field;
use super::{Header, Hit, Host};
use deck_kit::base::draw::DrawList;
use deck_kit::base::text::Field;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::{self, Rect};
use deck_kit::editor::typeahead::{Item, Typeahead};
use deck_show::question::{self, Offers, QuestionView, Set};
use deck_show::rows::{self, Edit, PieceView};
use deck_show::view;
use deck_spores::menu::{AddList, Pick};
use deck_ui::vote::{self as words, RULES};
use std::sync::Arc;
use winit::keyboard::{Key, NamedKey};

/// the language of the labels (the editor's own words are English, main.rs)
const LOCALE: &str = "en";

/// The typeahead open in the rows band, and what its lines do.
pub struct Context {
    ta: Typeahead,
    offered: Offered,
}

/// What the typeahead offers: on cells by the right click, the questions; in the cell, its content (the book's published
/// scenes – without a book the typed text is the piece); on column heads, grouping and naming; on a row head, its name,
/// a new row after it and its remove.
pub(super) enum Offered {
    Questions(Arc<Offers>),
    Pieces(Vec<PieceView>),
    /// the cell's scene's camera shots (`None`: its own opening)
    Shots(Vec<Option<String>>),
    /// #1106: the storyfronts the cell's story-scene piece offers (`"show"` first: the show's own)
    Fronts(Vec<String>),
    Columns(Vec<ColumnAct>),
    Rows(Vec<RowAct>),
    /// a spore add on the inspected row's node canvas: the canvas place, the menu's screen place, its rows, the
    /// Library sources the offer was built with and the outlet of the wire let go there (none: a right click)
    Spores { at: protocol::spore_network::Point, screen: (f32, f32), list: std::rc::Rc<AddList>, library: std::rc::Rc<[deck_spores::registry::LibraryItem]>, from: Option<protocol::spore_network::End> },
}

/// a line of a row head's typeahead
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RowAct {
    Rename,
    Add,
    Remove,
}

impl RowAct {
    fn label(self) -> &'static str {
        match self {
            RowAct::Rename => "Rename",
            RowAct::Add => "New row",
            RowAct::Remove => rows::REMOVE,
        }
    }

    fn detail(self) -> &'static str {
        match self {
            RowAct::Rename => "ctrl+r · in place",
            RowAct::Add => "after this one",
            RowAct::Remove => "asks first",
        }
    }
}

/// a front's line in the pick chooser: `"show"` (the own `show:<id>` front) is said as the show's own
fn front_label(f: &str) -> String {
    match f {
        "show" => rows::OWN_FRONT.to_string(),
        other => other.to_string(),
    }
}

/// a line of a column head's typeahead
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ColumnAct {
    Group,
    Ungroup,
    Rename,
}

impl ColumnAct {
    fn label(self) -> &'static str {
        match self {
            ColumnAct::Group => "Group the selected columns",
            ColumnAct::Ungroup => "Ungroup",
            ColumnAct::Rename => "Rename",
        }
    }

    fn detail(self) -> &'static str {
        match self {
            ColumnAct::Group => "ctrl+g · adjacent columns, then named",
            ColumnAct::Ungroup => "the selected columns leave their group",
            ColumnAct::Rename => "ctrl+r · in place",
        }
    }
}

/// A typed field of the question's form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskField {
    Text,
    Options,
    N,
    Seconds,
}

/// A press on the question's form in the cell inspector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AskHit {
    Field(AskField),
    Rule(usize),
    Fallback(usize),
    Counts,
}

impl Host {
    /// the column whose cell the cell inspector shows: the one selected last
    pub fn cell(&self) -> Option<&String> {
        self.cells.last()
    }

    /// the row inspected and its selected columns that the document shown has, in the matrix's order
    pub(super) fn selection(&self) -> (Option<String>, Vec<String>) {
        let show = self.shown();
        let row = show.rows.get(self.row).map(|r| r.id.clone());
        let columns = view::plan(show).columns.into_iter().map(|c| c.id).filter(|c| self.cells.contains(c)).collect();
        (row, columns)
    }

    /// A press on a cell: it alone is selected; with shift (`also`) a column of the same row joins the selection, or
    /// leaves it – a cell of another row starts over there.
    pub(super) fn select_cell(&mut self, r: usize, c: usize, also: bool) {
        let Some(column) = view::plan(self.shown()).columns.get(c).map(|c| c.id.clone()) else { return };
        if r != self.row {
            self.address = None;
        }
        let same = r == self.row && self.role.is_none();
        self.row = r;
        self.role = None;
        match (also && same, self.cells.iter().position(|x| *x == column)) {
            (true, Some(at)) if self.cells.len() > 1 => {
                self.cells.remove(at);
            }
            (true, Some(_)) => {}
            (true, None) => self.cells.push(column),
            (false, _) => self.cells = vec![column],
        }
        // a story question's warning needs the toon's list: asked once, when such a cell is first looked at
        if self.asked_question().is_some_and(|q| q.story.is_some()) {
            self.story_load();
        }
    }

    /// the question the inspected cell asks, as the cell inspector shows it (deck-show `question::inspect`)
    pub(super) fn asked_question(&self) -> Option<QuestionView> {
        let (row, column) = (self.shown().rows.get(self.row)?, self.cell()?);
        let toon = self.story_toon();
        let listed = match (&toon, &self.story) {
            (Some(toon), Some(Ok(s))) => Some((toon.as_str(), s.choices.as_slice())),
            _ => None,
        };
        question::inspect(self.shown(), &row.id, column, listed, LOCALE)
    }

    /// The right click at `(x, y)`: on a cell of the rows band (one outside the selection is selected alone first) the
    /// typeahead opens there with what deck-show offers for the selected cells; on a column, group or row head that
    /// head's menu; anywhere else an open one closes.
    pub fn context(&mut self, x: f32, y: f32) -> bool {
        self.context_with_library(x, y, &[])
    }

    /// The right click with the Library items the host holds.
    pub fn context_with_library(&mut self, x: f32, y: f32, library: &[deck_spores::registry::LibraryItem]) -> bool {
        self.context = None;
        let hit = self.hit(x, y);
        // the node canvas's blank ground has the host's add menu (deck-spores input.rs: the canvas itself has none)
        if matches!(hit, Some(Hit::Nodes(super::nodes::NodeHit::Canvas))) && self.nodes_free() && self.nodes.shown {
            return self.open_row_spore_add((x, y), None, false, "", library);
        }
        let Some(Hit::Cell(r, c)) = hit else {
            let header = match hit {
                Some(Hit::More(header)) => header,
                Some(Hit::Column(i)) => Header::Column(i),
                Some(Hit::Group(i)) => Header::Group(i),
                Some(Hit::Row(i)) => Header::Row(i),
                Some(Hit::RowName) => Header::Row(self.row),
                _ => return false,
            };
            self.header_context(header, (x, y));
            return true;
        };
        let column = view::plan(self.shown()).columns.get(c).map(|c| c.id.clone());
        if r != self.row || self.role.is_some() || !column.is_some_and(|c| self.cells.contains(&c)) {
            self.select_cell(r, c, false);
        }
        let (Some(row), columns) = self.selection() else { return false };
        self.story_load();
        let toon = self.story_toon().unwrap_or_default();
        let listed = match &self.story {
            Some(Ok(s)) => Ok((toon.as_str(), s.choices.as_slice())),
            Some(Err(why)) => Err(why.as_str()),
            None => Err(""),
        };
        let offers = Arc::new(question::offers(self.shown(), &row, &columns, listed, LOCALE));
        tracing::trace!(?row, ?columns, "cell context");
        let items = offers.list.iter().enumerate().map(|(id, o)| Item { id, label: o.label.clone(), detail: o.detail.clone() }).collect();
        let found = offers.clone();
        self.typing = None;
        self.context = Some(Context { ta: Typeahead::found_by(items, x, y, move |q| found.find(q)), offered: Offered::Questions(offers) });
        true
    }

    /// The row canvas's Add typeahead at `screen`: deck-spores' one `add_rows` offer on the row's projected weave,
    /// the registry's row candidates, wired to `from`'s outlet when a wire was let go there. A picked row becomes one
    /// `rows::Edit::AddSpore` (its join included) in `context_pick`; an outlet the offer refuses says why.
    pub(super) fn open_row_spore_add(&mut self, screen: (f32, f32), from: Option<&protocol::spore_network::End>, show_all: bool, query: &str, library: &[deck_spores::registry::LibraryItem]) -> bool {
        let show = self.shown();
        if show.rows.get(self.row).is_none() {
            return false;
        }
        let weave = deck_show::weave::show_weave(show, self.row);
        let sources = deck_spores::registry::Sources { library, ..deck_spores::registry::Sources::default() };
        let candidates = deck_spores::registry::candidates(&sources, &deck_spores::registry::Place::Row);
        let at = self.row_canvas_point(screen.0, screen.1);
        let offer = match deck_spores::add::offer(&weave, from, &candidates, protocol::spore_text::Language::English, screen, at.clone()) {
            Ok(offer) => offer,
            Err(why) => {
                self.refuse(why.sentence(protocol::spore_text::Language::English));
                return false;
            }
        };
        let (library, from) = (std::rc::Rc::from(library), from.cloned());
        self.typing = None;
        self.context = Some(Context { ta: offer.typeahead(show_all, query), offered: Offered::Spores { at, screen, list: offer.list, library, from } });
        true
    }

    /// Both header triggers resolve selection before opening the existing action list.
    pub(super) fn header_context(&mut self, header: Header, (x, y): (f32, f32)) {
        let select = match header {
            Header::Row(i) if i != self.row || self.role.is_some() || !self.columns.is_empty() || self.group.is_some() => Some(Hit::Row(i)),
            Header::Column(i) => {
                let picked = view::plan(self.shown()).columns.get(i).is_some_and(|c| self.columns.contains(&c.id));
                (!picked).then_some(Hit::Column(i))
            }
            Header::Group(i) => Some(Hit::Group(i)),
            Header::Row(_) => None,
        };
        if let Some(hit) = select {
            self.press(hit);
        }
        let (items, offered) = match header {
            Header::Row(_) => {
                let acts = vec![RowAct::Rename, RowAct::Add, RowAct::Remove];
                let items = acts.iter().enumerate().map(|(id, a)| Item { id, label: a.label().into(), detail: a.detail().into() }).collect();
                (items, Offered::Rows(acts))
            }
            Header::Column(_) | Header::Group(_) => {
                let acts = vec![ColumnAct::Group, ColumnAct::Ungroup, ColumnAct::Rename];
                let items = acts.iter().enumerate().map(|(id, a)| Item { id, label: a.label().into(), detail: a.detail().into() }).collect();
                (items, Offered::Columns(acts))
            }
        };
        tracing::trace!(?header, row = ?self.shown().rows.get(self.row).map(|r| &r.id), columns = ?self.columns, "header context");
        self.typing = None;
        self.context = Some(Context { ta: Typeahead::new(items, x, y), offered });
    }

    /// The selected cell's content picked in place: the typeahead opens on the cell with the book's published scenes,
    /// found as typed (without a book it lists nothing and Enter takes the typed `scene:<id>`; the core reads it).
    pub(super) fn open_pieces(&mut self) {
        let (Some(_), Some(column)) = self.selected() else { return };
        let Some(c) = view::plan(self.shown()).columns.iter().position(|x| x.id == column) else { return };
        let at = self.hits.iter().rev().find(|(_, h)| *h == Hit::Cell(self.row, c)).map_or((self.cursor.0, self.cursor.1), |(r, _)| (r.x, r.y + r.h));
        let pieces = self.book.as_ref().map(|b| rows::pieces(b, "", super::rows::LOCALE)).unwrap_or_default();
        let items = pieces.iter().enumerate().map(|(id, p)| Item { id, label: p.label.clone(), detail: p.detail.clone() }).collect();
        let note = if self.book.is_none() { rows::TYPE_IT.to_string() } else { String::new() };
        let book = self.book.clone();
        let addresses: Vec<String> = pieces.iter().map(|p| p.address.clone()).collect();
        let find = move |q: &str| match &book {
            Some(b) => rows::pieces(b, q, super::rows::LOCALE).iter().filter_map(|p| addresses.iter().position(|a| *a == p.address)).collect(),
            None => vec![],
        };
        self.typing = None;
        self.context = Some(Context { ta: Typeahead::found_by(items, at.0, at.1, find).with_note(note), offered: Offered::Pieces(pieces) });
    }

    /// The selected cell's camera shot picked in place: the typeahead opens on the cell with the shots of the scene it
    /// plays (as far as the editor knows its camera – Build's open scene); a typed `shot:<id>` and Enter take any.
    pub(super) fn open_shots(&mut self) {
        let (Some(row), Some(column)) = self.selected() else { return };
        let Some(piece) = self.shown().row(&row).and_then(|r| r.cells.get(&column)).and_then(|c| match c {
            deck_show::Cell::Play { piece: Some(p), .. } => Some(p.clone()),
            _ => None,
        }) else {
            self.status = rows::NO_SCENE_SHOT.into();
            return;
        };
        let Some(c) = view::plan(self.shown()).columns.iter().position(|x| x.id == column) else { return };
        let at = self.hits.iter().rev().find(|(_, h)| *h == Hit::Cell(self.row, c)).map_or((self.cursor.0, self.cursor.1), |(r, _)| (r.x, r.y + r.h));
        let known = self.cameras.get(&piece).cloned().unwrap_or_default();
        let mut shots: Vec<Option<String>> = vec![None];
        let mut items = vec![Item { id: 0, label: "the scene's opening".into(), detail: format!("{piece} · its first shot") }];
        for (i, (id, detail)) in known.iter().enumerate() {
            shots.push(Some(id.clone()));
            let words = if detail.is_empty() { String::new() } else { format!(" · {detail}") };
            items.push(Item { id: i + 1, label: id.clone(), detail: format!("{piece} > shot:{id}{words}") });
        }
        let note = if known.is_empty() { rows::TYPE_SHOT.to_string() } else { String::new() };
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        let find = move |q: &str| labels.iter().enumerate().filter(|(_, l)| l.contains(q.trim().trim_start_matches("shot:"))).map(|(i, _)| i).collect();
        self.typing = None;
        self.context = Some(Context { ta: Typeahead::found_by(items, at.0, at.1, find).with_note(note), offered: Offered::Shots(shots) });
    }

    /// The selected cell's storyfront picked in place (#1106): the typeahead opens on the cell with the fronts the
    /// chapter of its story-scene piece offers – the show's own first, then every pick's `by` in the chapter's order
    /// (deck-show `fronts`). The chapter (`chapter:<n>` of the story toon) is fetched once per number and fed to the
    /// sub conductor, so a cell's pick resolves on this stage too.
    pub(super) fn open_fronts(&mut self) {
        let (Some(row), Some(column)) = self.selected() else { return };
        let piece = self.shown().row(&row).and_then(|r| r.cells.get(&column)).and_then(|c| match c {
            deck_show::Cell::Play { piece: Some(p), .. } if p.starts_with("chapter:") => Some(p.clone()),
            _ => None,
        });
        let n = piece.as_deref().and_then(|p| p.strip_prefix("chapter:")).and_then(|r| r.split_once('.')).and_then(|(n, _)| n.parse::<u32>().ok());
        let (Some(piece), Some(n)) = (piece, n) else {
            self.status = rows::NO_STORY_PICK.into();
            return;
        };
        let chapter = match self.pick_chapter(n) {
            Ok(c) => c.clone(),
            Err(why) => {
                self.status = why.clone();
                self.bad = true;
                return;
            }
        };
        let fronts = rows::fronts(self.shown(), &piece, &chapter);
        let Some(c) = view::plan(self.shown()).columns.iter().position(|x| x.id == column) else { return };
        let at = self.hits.iter().rev().find(|(_, h)| *h == Hit::Cell(self.row, c)).map_or((self.cursor.0, self.cursor.1), |(r, _)| (r.x, r.y + r.h));
        let items: Vec<Item> = fronts.iter().enumerate().map(|(id, f)| Item { id, label: front_label(f), detail: format!("{piece} on {f}") }).collect();
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        let find = move |q: &str| labels.iter().enumerate().filter(|(_, l)| l.contains(q.trim())).map(|(i, _)| i).collect();
        let note = if fronts.is_empty() { rows::NO_FRONT.to_string() } else { String::new() };
        self.typing = None;
        self.context = Some(Context { ta: Typeahead::found_by(items, at.0, at.1, find).with_note(note), offered: Offered::Fronts(fronts) });
    }

    /// #1106: the `chapter:<n>` document the pick chooser reads, kept by number – each of `story_toons` asked in turn
    /// (the first that has it wins, as the conductor reads chapters by number alone). Fetched once; on the way in it
    /// is fed to the sub conductor, which resolves the cells' picks against it.
    fn pick_chapter(&mut self, n: u32) -> Result<&deck_space::story::StoryChapter, &String> {
        let toons = self.story_toons();
        if let std::collections::btree_map::Entry::Vacant(e) = self.chapters.entry(n) {
            let mut found: Result<deck_space::story::StoryChapter, String> = if toons.is_empty() { Err(deck_show::story::no_toon()) } else { Err(format!("chapter {n}: not found")) };
            for toon in toons {
                let key = format!("chapter:{toon}:{n}");
                match self.api.draft(&key) {
                    Ok(Some(d)) => match deck_space::story::StoryChapter::read(&d.content) {
                        Ok(c) => {
                            let _ = self.sub.chapter(&d.content.to_string());
                            found = Ok(c);
                            break;
                        }
                        Err(why) => found = Err(format!("{key}: {}", why.join("; "))),
                    },
                    Ok(None) => {}
                    Err(why) => found = Err(why),
                }
            }
            e.insert(found);
        }
        self.chapters.get(&n).expect("just inserted").as_ref()
    }

    /// the pointer over the open typeahead highlights its line
    pub fn pointer(&mut self, x: f32, y: f32) {
        self.cursor = (x, y);
        self.nodes_drag(x, y);
        self.knob_moved(x);
        self.mix_moved(x, self.mix_width);
        self.edge_moved(x, y);
        if let Some(c) = self.context.as_mut() {
            c.ta.hover(x, y);
        }
    }

    /// A left press while the typeahead is open: its line is picked, a press beside it closes it. True = taken.
    pub fn context_press(&mut self, x: f32, y: f32) -> bool {
        let Some(c) = self.context.as_ref() else { return false };
        match c.ta.id_at(x, y) {
            Some(id) => self.context_pick(id),
            None => self.context = None,
        }
        true
    }

    /// A key while the typeahead is open: true = taken. Typed text narrows it, the arrows move, Enter picks, Escape closes.
    pub(super) fn context_key(&mut self, key: &Key) -> bool {
        let Some(c) = self.context.as_mut() else { return false };
        match key {
            Key::Named(NamedKey::Escape) => self.context = None,
            Key::Named(NamedKey::Enter) => match (c.ta.chosen(), &c.offered) {
                (Some(id), _) => self.context_pick(id),
                (None, Offered::Pieces(_)) if !c.ta.query().trim().is_empty() => {
                    let typed = c.ta.query().trim().to_string();
                    if self.pick_piece(&typed) {
                        self.context = None;
                    }
                }
                (None, Offered::Pieces(_)) if self.book.is_some() => self.status = rows::NONE_FOUND.into(),
                (None, Offered::Shots(_)) if !c.ta.query().trim().is_empty() => {
                    let typed = c.ta.query().trim().to_string();
                    if self.pick_shot(Some(&typed)) {
                        self.context = None;
                    }
                }
                _ => {}
            },
            Key::Named(NamedKey::ArrowUp) => c.ta.step(-1),
            Key::Named(NamedKey::ArrowDown) => c.ta.step(1),
            Key::Named(NamedKey::ArrowLeft) => c.ta.left(),
            Key::Named(NamedKey::ArrowRight) => c.ta.right(),
            Key::Named(NamedKey::Backspace) => c.ta.backspace(),
            Key::Named(NamedKey::Delete) => c.ta.delete(),
            Key::Named(NamedKey::Space) => c.ta.insert(" "),
            Key::Character(t) => c.ta.insert(t),
            _ => {}
        }
        true
    }

    /// the lines the open typeahead shows now (their labels), for a check
    #[cfg(test)]
    pub fn context_lines(&self) -> Vec<String> {
        let Some(c) = self.context.as_ref() else { return vec![] };
        let labels: Vec<String> = match &c.offered {
            Offered::Questions(o) => o.list.iter().map(|o| o.label.clone()).collect(),
            Offered::Pieces(p) => p.iter().map(|p| p.label.clone()).collect(),
            Offered::Shots(s) => s.iter().map(|s| s.clone().unwrap_or_else(|| "the scene's opening".into())).collect(),
            Offered::Fronts(f) => f.iter().map(|f| front_label(f)).collect(),
            Offered::Columns(a) => a.iter().map(|a| a.label().to_string()).collect(),
            Offered::Rows(a) => a.iter().map(|a| a.label().to_string()).collect(),
            Offered::Spores { list, .. } => (0..list.slots()).map(|id| list.rows.get(id).map_or_else(|| list.header(id).unwrap_or_default(), |row| row.label.clone())).collect(),
        };
        labels.into_iter().enumerate().filter(|(i, _)| c.ta.shows(*i)).map(|(_, l)| l).collect()
    }

    /// A line picked: deck-show makes the edit (checked there; a line that cannot be picked says why). A new question's
    /// words are typed next: its field opens.
    fn context_pick(&mut self, id: usize) {
        let Some(c) = self.context.take() else { return };
        tracing::trace!(id, query = c.ta.query(), "context pick");
        let offers = match c.offered {
            Offered::Questions(o) => o,
            Offered::Pieces(p) => {
                if let Some(piece) = p.get(id) {
                    if !self.pick_piece(&piece.address.clone()) {
                        self.context = Some(Context { ta: c.ta, offered: Offered::Pieces(p) });
                    }
                }
                return;
            }
            Offered::Shots(s) => {
                if let Some(shot) = s.get(id) {
                    if !self.pick_shot(shot.clone().as_deref()) {
                        self.context = Some(Context { ta: c.ta, offered: Offered::Shots(s) });
                    }
                }
                return;
            }
            Offered::Fronts(f) => {
                if let Some(by) = f.get(id) {
                    if !self.pick_front(&by.clone()) {
                        self.context = Some(Context { ta: c.ta, offered: Offered::Fronts(f) });
                    }
                }
                return;
            }
            Offered::Columns(a) => {
                match a.get(id) {
                    Some(ColumnAct::Group) => self.group_selected(),
                    Some(ColumnAct::Ungroup) => self.ungroup_selected(),
                    Some(ColumnAct::Rename) => self.rename_selected(),
                    None => {}
                }
                return;
            }
            Offered::Rows(a) => {
                if let Some(act) = a.get(id) {
                    self.rows_press(match act {
                        RowAct::Rename => Hit::RowName,
                        RowAct::Add => Hit::RowAdd,
                        RowAct::Remove => Hit::RowRemove,
                    });
                }
                return;
            }
            Offered::Spores { at, screen, list, library, from } => {
                match list.pick(id) {
                    Pick::Add(row) => match self.row_spore_add(&row.candidate, &row.addition, at) {
                        Ok(edit) => {
                            self.edit_rows(&edit);
                        }
                        Err(why) => self.refuse(why),
                    },
                    Pick::Refuse(why) => {
                        self.refuse(why.into());
                        self.context = Some(Context { ta: c.ta, offered: Offered::Spores { at, screen, list, library, from } });
                    }
                    Pick::ShowAll => {
                        let query = c.ta.query().to_string();
                        self.open_row_spore_add(screen, from.as_ref(), true, &query, &library);
                    }
                    Pick::Header => {}
                }
                return;
            }
        };
        let new = offers.list.get(id).is_some_and(|o| o.act == Some(question::Act::New));
        match offers.pick(self.shown(), id) {
            Ok(done) => {
                self.status = done.said;
                self.changed(done.show);
                if let Some(q) = self.asked_question().filter(|_| new) {
                    self.typing = Some((Typing::Ask(q.id, AskField::Text), Field::with("")));
                }
            }
            Err(why) => self.refuse(why),
        }
    }

    pub(super) fn ask_press(&mut self, hit: AskHit) {
        let Some(q) = self.asked_question() else { return };
        let set = match hit {
            AskHit::Field(f) => {
                let now = match f {
                    AskField::Text => q.form.question.clone(),
                    AskField::Options => q.form.options.clone(),
                    AskField::N => q.form.n.to_string(),
                    AskField::Seconds => q.form.seconds.to_string(),
                };
                self.typing = Some((Typing::Ask(q.id, f), Field::with(&now)));
                return;
            }
            AskHit::Rule(i) => Set::Rule(RULES.get(i).copied().unwrap_or_default()),
            AskHit::Fallback(i) => Set::Fallback(i),
            AskHit::Counts => Set::Counts,
        };
        self.edit_rows(&Edit::Question { question: q.id, set });
    }

    /// a typed field of the question's form applied (Enter): deck-show reads and checks it
    pub(super) fn ask_typed(&mut self, question: String, field: AskField, text: &str) {
        let set = match field {
            AskField::Text => Set::Text(text.to_string()),
            AskField::Options => Set::Options(text.to_string()),
            AskField::N => Set::N(text.to_string()),
            AskField::Seconds => Set::Seconds(text.to_string()),
        };
        self.edit_rows(&Edit::Question { question, set });
    }

    /// The wheel over a cell's knob turns it (anywhere else a panel scrolls: main.rs). True = taken.
    pub fn wheel(&mut self, x: f32, y: f32, steps: f32) -> bool {
        if let Some(Hit::Knob(super::values::KnobHit::Turn(i))) = self.hit(x, y) {
            self.knob_wheel(i, steps);
            return true;
        }
        false
    }

    /// A check run (`--question [QUERY][,pick]`): the right click on the selected cells – the typeahead opens on the
    /// selection's first cell in the rows band, `query` is typed, the first line found is picked if asked.
    pub(super) fn script_question(&mut self, query: &str, pick: bool) {
        let plan = view::plan(self.shown());
        let Some(c) = plan.columns.iter().position(|c| self.cells.contains(&c.id)) else { return };
        let Some((r, _)) = self.hits.iter().rev().find(|(_, h)| *h == Hit::Cell(self.row, c)).copied() else { return };
        if !self.context(r.x + r.w * 0.5, r.y + r.h * 0.5) {
            return;
        }
        for ch in query.chars() {
            self.context_key(&Key::Character(ch.to_string().into()));
        }
        if pick {
            self.context_key(&Key::Named(NamedKey::Enter));
            // a check run types nothing more: the new question's field closes
            self.typing = None;
        }
    }
}

fn fit(d: &DrawList, text: &str, px: f32, w: f32) -> String {
    controls::fit(text, (w / d.advance(px)).max(0.0) as usize)
}

/// `text` on lines of at most `w` at `px`, broken at spaces
fn wrap(d: &DrawList, text: &str, px: f32, w: f32) -> Vec<String> {
    let cols = ((w / d.advance(px)) as usize).max(8);
    let mut lines: Vec<String> = vec![];
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(l) if l.chars().count() + 1 + word.chars().count() <= cols => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// small quiet text over the lines it needs; the height used
fn note(d: &mut DrawList, t: &Tokens, (x, y, w): (f32, f32, f32), text: &str, color: [f32; 4]) -> f32 {
    let small = t.size.small;
    let lines = wrap(d, text, small, w);
    for (i, l) in lines.iter().enumerate() {
        d.text(x, y + i as f32 * small * 1.5, small, l, color);
    }
    lines.len() as f32 * small * 1.5 + 4.0
}

/// a small label, then chips on the next line; their places and the height used
fn chips(d: &mut DrawList, t: &Tokens, (x, y, w): (f32, f32, f32), label: &str, names: &[String], on: &[bool]) -> (Vec<Rect>, f32) {
    let small = t.size.small;
    d.text(x, y + 2.0, small, label, t.color.muted);
    let words: Vec<&str> = names.iter().map(String::as_str).collect();
    let (r, used) = controls::chips(d, t, (x, y + small * 1.7, w), &words, on);
    (r, small * 1.7 + used + t.size.pad * 0.5)
}

/// The question of the selected cell in the cell inspector: #533's form without groups (a typed question's words and
/// options are fields, the story's a read-only snapshot with its warning), how its vote runs. The height used.
pub fn question_side(d: &mut DrawList, t: &Tokens, host: &mut Host, (x, y, w): (f32, f32, f32), q: &QuestionView) -> f32 {
    let (pad, row) = (t.size.pad, t.size.tree_row);
    let top = y;
    let mut y = y + controls::section(d, t, x, y, w, &q.title.to_uppercase(), false);
    let typing = |host: &Host, f: AskField| host.typing.as_ref().filter(|(what, _)| *what == Typing::Ask(q.id.clone(), f)).map(|(_, f)| f.text.clone());
    let mut hits: Vec<(Rect, AskHit)> = vec![];
    let f = &q.form;
    match &q.story {
        Some(source) => {
            // the story's: its options as they were when picked, read-only
            // the snapshot whole (wrapped): the chapter, the event and the version it was picked at
            y += note(d, t, (x, y + 2.0, w), &format!("story · {source}"), t.color.text);
            line(d, t, (x, y, w), words::OPTIONS, &f.options);
            y += row;
            if let Some(warning) = &q.warning {
                y += note(d, t, (x, y + 2.0, w), warning, t.color.warn);
            }
        }
        None => {
            let (text, empty) = (typing(host, AskField::Text), f.question.is_empty());
            let r = field(d, t, (x, y, w), words::QUESTION, if empty { words::NO_QUESTION } else { &f.question }, text.as_deref());
            hits.push((r, AskHit::Field(AskField::Text)));
            y += row;
            let text = typing(host, AskField::Options);
            let r = field(d, t, (x, y, w), words::OPTIONS, if f.options.is_empty() { words::OPTIONS_HINT } else { &f.options }, text.as_deref());
            hits.push((r, AskHit::Field(AskField::Options)));
            y += row;
        }
    }
    y += pad * 0.5;
    let rules: Vec<String> = RULES.iter().map(|r| r.name().to_string()).collect();
    let lit: Vec<bool> = RULES.iter().map(|r| *r == f.rule).collect();
    let (rects, used) = chips(d, t, (x, y, w), words::RULE, &rules, &lit);
    hits.extend(rects.into_iter().enumerate().map(|(i, r)| (r, AskHit::Rule(i))));
    y += used;
    y += note(d, t, (x, y, w), f.rule.help(), t.color.muted);
    if f.rule == words::Rule::First {
        let text = typing(host, AskField::N);
        hits.push((field(d, t, (x, y, w), words::N, &f.n.to_string(), text.as_deref()), AskHit::Field(AskField::N)));
        y += row;
    }
    let text = typing(host, AskField::Seconds);
    hits.push((field(d, t, (x, y, w), words::SECONDS, &f.seconds.to_string(), text.as_deref()), AskHit::Field(AskField::Seconds)));
    y += row + pad * 0.5;
    let options = f.option_list();
    let lit: Vec<bool> = (0..options.len()).map(|i| i == f.fallback).collect();
    let (rects, used) = chips(d, t, (x, y, w), words::FALLBACK, &options, &lit);
    hits.extend(rects.into_iter().enumerate().map(|(i, r)| (r, AskHit::Fallback(i))));
    y += used;
    let counts = Rect { x, y, w, h: row - 4.0 };
    controls::toggle(d, t, counts, words::counts_word(f.show), false);
    hits.push((counts, AskHit::Counts));
    y += row;
    // how it runs, or what is wrong with it
    d.text(x, y + 2.0, t.size.small, &fit(d, &q.line, t.size.small, w), if q.wrong { t.color.warn } else { t.color.muted });
    y += t.size.small * 1.8;
    host.hits.extend(hits.into_iter().map(|(r, h)| (r, Hit::Ask(h))));
    y - top
}

impl Host {
    /// Draw the menu after the window has composed the floating or full Rows panel.
    pub fn draw_context(&mut self, d: &mut DrawList, t: &Tokens, limit: (f32, f32)) {
        if let Some(c) = self.context.as_mut() {
            c.ta.draw(d, t, limit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::rows::tests::{fake_api, host_with, press, typed, H, W};
    use super::super::{api, author, link, Hit, Host};
    use super::*;
    use deck_show::document::Cell;

    const VOTE: &str = include_str!("../../../show/fixtures/vote-cell.show.json");
    const EVENTS: &str = include_str!("../../../demos/story-events.json");

    /// one frame of the Show workspace: its texts
    fn frame(host: &mut Host) -> Vec<String> {
        let (mut d, t) = (DrawList::new(0.6), Tokens::default());
        host.hits.clear();
        author::draw(&mut d, &t, host, W, H, (0.0, 0.0));
        host.draw_context(&mut d, &t, (W, H));
        d.texts().into_iter().map(str::to_string).collect()
    }

    /// the middle of the place a hit has this frame
    fn at(host: &mut Host, want: Hit) -> (f32, f32) {
        frame(host);
        let r = host.hits.iter().rev().find(|(_, h)| *h == want).map(|(r, _)| *r).unwrap_or_else(|| panic!("no place {want:?}"));
        (r.x + r.w * 0.5, r.y + r.h * 0.5)
    }

    /// a cell pressed with shift held, as main.rs hands it in
    fn shift(host: &mut Host, r: usize, c: usize) {
        let (x, y) = at(host, Hit::Cell(r, c));
        let h = host.hit(x, y).unwrap();
        host.press(h.with_shift());
    }

    /// the right click on a cell, as main.rs hands it in
    fn right_click(host: &mut Host, r: usize, c: usize) {
        let (x, y) = at(host, Hit::Cell(r, c));
        assert!(host.context(x, y), "the typeahead opens on a cell");
    }

    fn column(host: &Host, id: &str) -> usize {
        view::plan(host.shown()).columns.iter().position(|c| c.id == id).unwrap()
    }

    /// #1208 U2: the row host feeds the Library items it holds into the one add list; the fixture item is a row.
    #[test]
    fn a_library_item_is_in_the_rows_add_rows() {
        let mut host = host_with(VOTE);
        let library = [deck_spores::registry::LibraryItem { toon: "catpope".into(), item: "scene:nave".into(), label: "Nave".into() }];
        assert!(host.open_row_spore_add((12.0, 10.0), None, false, "", &library));
        let Some(context) = host.context.as_ref() else { panic!("the add menu opens") };
        let Offered::Spores { list, .. } = &context.offered else { panic!("the spore add menu opens") };
        let row = list.rows.iter().find(|row| row.addition.spore_kind == "library:catpope/scene:nave")
            .expect("the Library item is one of menu::add_rows' rows");
        assert_eq!(row.label, "catpope · Nave");
        assert!(row.addable(), "{}", row.shown_detail());
    }

    /// #1208 U8, the row's third: an event, a module and a Library source from another toon are each picked from the
    /// row canvas's one add list and land through the one landing; each is stored with its place, validates and is
    /// projected. The module and the Library source say "not running here" in the list and still stand on the canvas.
    #[test]
    fn an_event_a_module_and_a_library_source_are_added_on_a_row_canvas() {
        let mut host = host_with(VOTE);
        let library = [deck_spores::registry::LibraryItem { toon: "catpope".into(), item: "scene:nave".into(), label: "Nave".into() }];
        let wanted = [("event:canvas:succeeded", true), ("mixer", false), ("library:catpope/scene:nave", false)];
        for (n, (kind, runs)) in wanted.into_iter().enumerate() {
            assert!(host.open_row_spore_add((12.0 + 40.0 * n as f32, 10.0), None, false, "", &library));
            let Some(Context { offered: Offered::Spores { list, .. }, .. }) = host.context.as_ref() else { panic!("the spore add menu opens") };
            let id = list.rows.iter().position(|row| row.candidate.id == kind).unwrap_or_else(|| panic!("{kind} is a row of the one list"));
            let row = &list.rows[id];
            assert!(row.addable(), "{kind}: {}", row.shown_detail());
            assert_eq!(row.chip.as_deref() == Some("not running here"), !runs, "{kind}: {:?}", row.chip);
            let before = host.shown().rows[host.row].weave.spores.len();
            host.context_pick(id);
            assert!(!host.bad, "{kind}: {}", host.status);
            let show = host.shown();
            let stored = &show.rows[host.row].weave.spores;
            assert_eq!(stored.len(), before + 1, "{kind}: one spore stored");
            let added = stored.last().unwrap();
            assert_eq!(added.kind, if kind.starts_with("library:") { protocol::spore_checks::LIBRARY_SOURCE } else { kind });
            assert!(show.rows[host.row].weave.canvas.placed.as_ref().is_some_and(|p| p.contains_key(&added.id)), "{kind}: its place");
            let weave = deck_show::weave::show_weave(show, host.row);
            let projected = weave.spores.iter().find(|s| s.id == added.id).unwrap_or_else(|| panic!("{kind} projected"));
            assert_eq!(protocol::spore_checks::spore_runs_in_scope(weave.scope, projected), runs, "{kind}: runs on a row");
            assert!(deck_show::validate::validate(show).is_empty(), "{kind}: {:?}", deck_show::validate::validate(show));
        }
        let source = host.shown().rows[host.row].weave.spores.last().unwrap();
        assert_eq!(source.address, "library:catpope/scene:nave", "the Library source keeps its A14 address");
    }

    /// step 1: a press selects a cell alone; shift adds a column of the same row (also one not adjacent) or takes it out
    /// again; a cell of another row starts over there; each selected cell is outlined
    #[test]
    fn shift_adds_a_column_of_the_same_row_to_the_selection() {
        let mut host = host_with(VOTE);
        let (left, middle, right) = (column(&host, "left"), column(&host, "middle"), column(&host, "right"));
        press(&mut host, |h| *h == Hit::Cell(0, left));
        shift(&mut host, 0, right);
        assert_eq!(host.selection(), (Some("opening".into()), vec!["left".to_string(), "right".to_string()]));
        assert_eq!(host.cell().map(String::as_str), Some("right"), "the inspector shows the cell added last");
        shift(&mut host, 0, middle);
        shift(&mut host, 0, left);
        assert_eq!(host.selection().1, ["middle", "right"], "shift on a selected cell takes it out");
        // visible: an outline per selected cell (the text colour at 1.5 px)
        let (mut d, t) = (DrawList::new(0.6), Tokens::default());
        author::draw(&mut d, &t, &mut host, W, H, (0.0, 0.0));
        let outlined = d.prims().iter().filter(|p| matches!(p, deck_kit::base::draw::Prim::Outline { thick, .. } if *thick == 1.5)).count();
        assert!(outlined >= 2, "{outlined} outlines");
        shift(&mut host, 1, left);
        assert_eq!(host.selection(), (Some("crossroads".into()), vec!["left".to_string()]), "another row: it starts over");
        press(&mut host, |h| *h == Hit::Cell(1, middle));
        assert_eq!(host.selection().1, ["middle"], "a press without shift: the cell alone");
    }

    /// #551's done-when, the editor's half: two cells that are not adjacent become one question by the right click, its
    /// words typed in the cell inspector; saved and loaded through /api/shows; the cell's ▶ opens the vote through the
    /// relay link and the Vote sheet's panel shows it
    #[test]
    fn two_cells_apart_become_one_question_by_right_click_saved_loaded_and_opened_by_its_play() {
        let cache = std::env::temp_dir().join(format!("deck-editor-ask-{}", std::process::id()));
        let base = fake_api();
        let mut host = host_with(VOTE);
        host.api = api::Api::with_cache(base, cache.join("shows"));
        let (left, right) = (column(&host, "left"), column(&host, "right"));
        press(&mut host, |h| *h == Hit::Cell(0, left));
        shift(&mut host, 0, right);
        right_click(&mut host, 0, right);
        // no toon: the story's questions say why in one line
        assert_eq!(host.context_lines(), [question::NEW, question::STORY]);
        assert!(frame(&mut host).iter().any(|t| t == question::NEW), "the typeahead is drawn");
        typed(&mut host, "new");
        assert_eq!(host.status, "row 1 opening: left · right ask the new question q2 – device phone");
        assert!(host.context.is_none(), "a pick closes it");
        // the new question's words are typed next, in the cell inspector's form; then its options
        typed(&mut host, "Which door?");
        press(&mut host, |h| *h == Hit::Ask(AskHit::Field(AskField::Options)));
        for _ in 0.."Yes, No".len() {
            host.type_key(&Key::Named(NamedKey::Backspace));
        }
        typed(&mut host, "Red, Blue");
        assert_eq!(host.status, "question q2: Which door? · Red, Blue · majority · 30 s · fallback Red");
        let r = host.shown().row("opening").unwrap();
        assert_eq!((r.cells.get("left"), r.cells.get("right")), (Some(&Cell::Ask { question: "q2".into() }), Some(&Cell::Ask { question: "q2".into() })));
        assert!(matches!(r.cells.get("middle"), Some(Cell::Play { .. })), "the column between plays on");
        assert_eq!(r.r#where.get("left"), Some(&question::new_filter()), "a new question starts with device: phone");
        // the cell inspector: the form without groups, the cell's filter with the shared control (scrolled to), no piece field
        frame(&mut host);
        let side = host.show_panels.floats.view("inspector").unwrap().content;
        host.show_panels.floats.wheel(side.x + 4.0, side.y + 4.0, -100.0);
        let texts = frame(&mut host);
        assert!(texts.iter().any(|t| t == "QUESTION Q2 · LEFT · RIGHT"), "{texts:?}");
        assert!(host.hits.iter().any(|(_, h)| matches!(h, Hit::CellFact(_))), "the cell's filter chips");
        assert!(!host.hits.iter().any(|(_, h)| *h == Hit::CellPiece), "an ask cell has no piece field");
        let made = host.shown().clone();
        assert!(deck_show::validate::validate(&made).is_empty(), "{:?}", deck_show::validate::validate(&made));
        let fixture = deck_show::parse(include_str!("../../../show/fixtures/asked-by-right-click.show.json")).unwrap();
        assert_eq!(made, fixture, "the document headless scenario 43 launches: {}", serde_json::to_string(&made).unwrap());

        host.show_panels.floats.wheel(side.x + 4.0, side.y + 4.0, 100.0);
        host.save_waiting();
        assert_eq!(host.save_pill(), "saved · v2");
        host.sub = deck_show::Subtree::new(deck_show::parse(r#"{ "id": "vote-cell", "version": 1, "toons": ["catpope"], "outlets": [{ "id": "left" }], "rows": [] }"#).unwrap(), deck_show::ClockChoice::Parent);
        host.reload();
        assert_eq!(host.shown(), &made, "loaded as saved");

        // the cell's ▶ – the conductor opens the question's vote for both columns, through the relay
        let (l, sent, relay) = link::Link::loopback();
        host.link = Some(l);
        press(&mut host, |h| *h == Hit::Launch(0, left));
        let open = sent.try_iter().find(|e| matches!(e.message, protocol::Message::VoteOpen(_))).expect("a vote.open went out");
        let protocol::Message::VoteOpen(v) = &open.message else { unreachable!() };
        assert_eq!((v.groups.clone(), v.options.clone(), v.r#where.clone()), (Some(vec!["left".to_string(), "right".to_string()]), vec!["Red".to_string(), "Blue".to_string()], Some(question::new_filter())));
        relay.send(protocol::Envelope { from: "relay".into(), ..open }).unwrap();
        host.frame();
        let p = host.vote_panel().expect("the panel shows the vote");
        assert_eq!((p.question.as_str(), p.state), ("Which door?", deck_ui::vote::State::Open));
        let _ = std::fs::remove_dir_all(&cache);
    }

    /// a story question picked by the same right click: the snapshot read-only in the inspector, the warning when the
    /// published choice changed; an id-less one listed with its reason
    #[test]
    fn a_story_question_is_picked_by_right_click_and_read_only_in_the_inspector() {
        let mut host = host_with(VOTE);
        host.toon = Some("catpope".into());
        host.story = Some(deck_show::story::read(EVENTS, "catpope"));
        let (left, right) = (column(&host, "left"), column(&host, "right"));
        press(&mut host, |h| *h == Hit::Cell(0, left));
        shift(&mut host, 0, right);
        right_click(&mut host, 0, left);
        assert_eq!(host.context_lines(), [question::NEW, "ch3.door", "no id", "ch3.empty"]);
        typed(&mut host, "bleiben");
        assert_eq!(host.status, "row 1 opening: q2 asks catpope ch 3 ch3.door (version 812)");
        let texts = frame(&mut host);
        assert!(texts.join(" ").contains("story · catpope ch 3 · ch3.door · version 812"), "{texts:?}");
        assert!(!host.hits.iter().any(|(_, h)| matches!(h, Hit::Ask(AskHit::Field(AskField::Text | AskField::Options)))), "its words are the chapter's");
        assert!(host.hits.iter().any(|(_, h)| matches!(h, Hit::Ask(AskHit::Rule(_)))), "how its vote runs is not");
        // the published choice changed: the inspector warns in story::changed's words
        if let Some(Ok(s)) = host.story.as_mut() {
            s.choices[0].version = 815;
            s.choices[0].options[1].label.insert("en".into(), "Leave".into());
        }
        assert!(frame(&mut host).join(" ").contains("question 'q2': ch3.door changed since it was picked (version 812 → 815) – pick it again"));
        // the id-less line: a pick says why
        right_click(&mut host, 0, left);
        typed(&mut host, "crypt");
        assert!(host.status.starts_with("no id – the chapter editor gives the question one"), "{}", host.status);
        // Escape closes it without a pick
        right_click(&mut host, 0, left);
        host.type_key(&Key::Named(NamedKey::Escape));
        assert!(host.context.is_none());
    }

    /// step 4: cells of one question apart are each marked (`q1 · 2 of 2`); adjacent ones are one wide cell in the rows
    /// band; its ▶ opens the vote of the whole question
    #[test]
    fn the_question_is_one_wide_cell_and_its_play_opens_the_vote() {
        let mut host = host_with(VOTE);
        let (left, middle) = (column(&host, "left"), column(&host, "middle"));
        let marks = |texts: &[String], prefix: &str| texts.iter().filter(|t| t.starts_with(prefix)).count();
        let texts = frame(&mut host);
        assert_eq!((marks(&texts, "q1 · 1 of 2"), marks(&texts, "q1 · 2 of 2")), (1, 1), "two cells apart: {texts:?}");
        // the column between joins: one wide cell over three columns, said once
        press(&mut host, |h| *h == Hit::Cell(1, middle));
        right_click(&mut host, 1, middle);
        typed(&mut host, "add");
        assert_eq!(host.status, "row 2 crossroads: middle asks q1 – device phone · member · live");
        let texts = frame(&mut host);
        assert_eq!((marks(&texts, "q1 · Which way?"), marks(&texts, "q1 · ")), (1, 1), "one wide cell: {texts:?}");
        let launches: Vec<usize> = host.hits.iter().filter_map(|(_, h)| if let Hit::Launch(1, c) = h { Some(*c) } else { None }).collect();
        assert!(launches.contains(&left), "the wide cell's ▶ sits in its first column: {launches:?}");
        let (l, sent, _relay) = link::Link::loopback();
        host.link = Some(l);
        press(&mut host, |h| *h == Hit::Launch(1, left));
        let groups = sent.try_iter().find_map(|e| if let protocol::Message::VoteOpen(v) = e.message { v.groups } else { None });
        assert_eq!(groups, Some(vec!["left".to_string(), "middle".to_string(), "right".to_string()]), "the whole question votes");
    }

    /// step 5: nothing opens a vote outside a row – the Vote sheet has no form and no Open; a fired row's question opens
    /// it and the sheet keeps the live panel with Hold, Override and Close now
    #[test]
    fn the_vote_sheet_opens_nothing_a_rows_question_does_and_the_panel_stays() {
        let mut host = host_with(VOTE);
        let (l, sent, relay) = link::Link::loopback();
        host.link = Some(l);
        // the Vote view, as the ☰ Views opens it
        host.press(Hit::Sheet(super::super::Sheet::Vote));
        let texts = frame(&mut host);
        assert!(texts.iter().any(|t| t == deck_ui::vote::NONE) && texts.iter().any(|t| t.starts_with("A vote opens from a row's question")), "{texts:?}");
        assert!(!host.hits.iter().any(|(_, h)| matches!(h, Hit::Vote(_))), "no form, no Open: {:?}", host.hits.iter().map(|(_, h)| h).collect::<Vec<_>>());
        assert!(sent.try_iter().all(|e| !matches!(e.message, protocol::Message::VoteOpen(_))));
        // the row crossroads fires: its question's vote opens, the panel shows it
        press(&mut host, |h| *h == Hit::Fire(1));
        let open = sent.try_iter().find(|e| matches!(e.message, protocol::Message::VoteOpen(_))).expect("the row's question opened its vote");
        relay.send(protocol::Envelope { from: "relay".into(), ..open }).unwrap();
        host.frame();
        let texts = frame(&mut host);
        assert!(texts.iter().any(|t| t == "Which way?"), "{texts:?}");
        for want in [super::super::vote::VoteHit::Hold, super::super::vote::VoteHit::Override, super::super::vote::VoteHit::Close] {
            assert!(host.hits.iter().any(|(_, h)| *h == Hit::Vote(want)), "{want:?}");
        }
    }

    /// #553's finding: the cell inspector with the question's form is taller than its panel – the panel scrolls inside;
    /// nothing it draws past its edge answers a press
    #[test]
    fn the_inspector_scrolls_inside_its_panel() {
        let mut host = host_with(VOTE);
        let left = column(&host, "left");
        press(&mut host, |h| *h == Hit::Cell(1, left));
        press(&mut host, |h| *h == Hit::Ask(AskHit::Rule(2)));
        assert!(host.status.contains("first to 20"), "{}", host.status);
        frame(&mut host);
        frame(&mut host);
        let v = host.show_panels.floats.view("inspector").unwrap();
        assert!(v.over > 0.0, "the inspector is taller than its place");
        let side = v.content;
        let w = v.whole;
        let on = |r: &deck_kit::base::draw::Rect| r.x < w.x + w.w && r.x + r.w > w.x && r.y < w.y + w.h && r.y + r.h > w.y;
        assert!(host.hits.iter().filter(|(r, _)| on(r)).all(|(r, _)| r.y >= side.y - 0.5 && r.y + r.h <= side.y + side.h + 0.5), "nothing past the edge");
        let counts = |host: &Host| host.hits.iter().any(|(_, h)| *h == Hit::Ask(AskHit::Counts));
        for _ in 0..40 {
            assert!(host.show_panels.floats.wheel(side.x + 10.0, side.y + 10.0, -1.0));
        }
        frame(&mut host);
        let v = host.show_panels.floats.view("inspector").unwrap();
        assert!(v.scroll > 0.0 && v.scroll <= v.over);
        assert!(counts(&host), "scrolled: the form's last toggle answers");
        assert!(!host.show_panels.floats.wheel(5.0, 5.0, -1.0), "the wheel on the toolbar scrolls nothing");
    }
}
