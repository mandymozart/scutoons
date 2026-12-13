//! A spore's menu (M1: one menu, opened by the right click and by the … alike): its lines, the same in every host – the
//! deck editor draws them with the kit's `actions`, the creator with its kit Menu – and what a chosen line does.
#[cfg(feature = "widget")]
use crate::input::Gesture;
use crate::weave::UNFOLDED;
#[cfg(feature = "widget")]
use crate::State;
use protocol::spore_checks::{self, Candidate, Relevance, Socket, SporeAddition, SporeJoin, WireRefusal};
use protocol::spore_network::{Direction, End, InterfaceItem, Signal, Weave};

pub struct WireChoice<'a> {
    pub candidate: &'a Candidate,
    pub inlets: Vec<&'a InterfaceItem>,
}

/// What can be made at the end of a wire let go: the candidates relevant here, with every matching inlet retained.
pub fn wire_choices<'a>(weave: &Weave, from: &End, candidates: &'a [Candidate]) -> Result<Vec<WireChoice<'a>>, WireRefusal> {
    let output = spore_checks::endpoint(weave, from, Direction::Out)?;
    Ok(candidates.iter().filter_map(|candidate| {
        let inlets: Vec<_> = candidate.items.iter().filter(|item| {
            spore_checks::check_pair(output, Socket::from(*item)).is_ok()
        }).collect();
        (!inlets.is_empty()).then_some(WireChoice { candidate, inlets })
    }).collect())
}

/// Who adds: what the member's rights on this canvas and the clearances they hold say about a row. The one place a row
/// is refused for who is adding; a hand that names no rights offers every row open.
#[derive(Debug, Clone, PartialEq)]
pub struct Access {
    pub edit: bool,
    pub cleared: Vec<String>,
    pub toon_scope: protocol::proof::ToonScope,
}

impl Default for Access {
    fn default() -> Self {
        Self { edit: true, cleared: Vec::new(), toon_scope: Default::default() }
    }
}

/// Where a row stands in the list: what fits the place (or takes the wire), what does not fit, or what a let-go wire folded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Fits,
    Elsewhere,
    Folded,
}

impl Group {
    pub const fn id(self) -> &'static str {
        match self {
            Group::Fits => "fits",
            Group::Elsewhere => "elsewhere",
            Group::Folded => "folded",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AddRow {
    pub label: String,
    /// the candidate this row was built from; the one landing uses its declaration, not a second lookup
    pub candidate: Candidate,
    /// the type it carries, as a word
    pub detail: String,
    /// the pin the type is drawn with; none on a row without a type
    pub pin: Option<Signal>,
    pub family: &'static str,
    pub group: Group,
    /// the one small word after the type: what is missing, or that nothing runs it here yet
    pub chip: Option<String>,
    pub addition: SporeAddition,
    /// why choosing it adds nothing (a wire type, missing rights, missing clearance); none: it is added
    pub reason: Option<String>,
}

impl AddRow {
    /// whether picking the row adds its spore; a chip is only a fact and never disables it
    pub fn addable(&self) -> bool {
        self.reason.is_none()
    }

    /// the right-hand text of its line: the type, then the chip
    pub fn side(&self) -> String {
        match (&self.chip, self.detail.is_empty()) {
            (Some(chip), false) => format!("{}, {chip}", self.detail),
            (Some(chip), true) => chip.clone(),
            (None, _) => self.detail.clone(),
        }
    }

    /// the detail a host shows when it has no separate chip column: the refusal where there is one,
    /// else the socket words with a non-disabling chip beside them
    pub fn shown_detail(&self) -> String {
        self.reason.clone().unwrap_or_else(|| self.side())
    }

    fn found_by(&self, words: &[String]) -> bool {
        let hay = format!("{} {} {} {}", self.label, self.detail, self.chip.as_deref().unwrap_or_default(), self.family).to_lowercase();
        words.iter().all(|word| hay.contains(word.as_str()))
    }
}

/// what a missing right or clearance says: the chip and the one sentence
fn refusal(candidate: &Candidate, access: &Access, toons: &[String], german: bool) -> Option<(String, String)> {
    let word = |en: &str, de: &str| if german { de } else { en }.to_string();
    if !access.edit {
        return Some((word("no rights", "keine Rechte"), word("You may not change this canvas.", "Du darfst diesen Canvas nicht ändern.")));
    }
    if let Some(address) = candidate.id.strip_prefix(crate::builtin::LIBRARY) {
        let known_toons = || toons.iter().filter(|toon| !toon.is_empty());
        let unknown = known_toons().next().is_none();
        let granted = address.split_once('/').is_some_and(|(source, _)| {
            !source.is_empty() && if unknown {
                access.toon_scope.allows(&[source])
            } else {
                known_toons().all(|toon| toon == source || access.toon_scope.allows(&[toon, source]))
            }
        });
        if !granted {
            let reason = if unknown {
                word(
                    "This canvas has no known toon. You need access to the Library item's toon.",
                    "Für diesen Canvas ist kein Toon bekannt. Du brauchst Zugriff auf den Toon des Bibliothekseintrags.",
                )
            } else {
                word(
                    "You need access to the Library item's toon and every toon on this canvas.",
                    "Du brauchst Zugriff auf den Toon des Bibliothekseintrags und alle Toons dieses Canvas.",
                )
            };
            return Some((word("no rights", "keine Rechte"), reason));
        }
    }
    let needed = candidate.clearance.as_ref().filter(|needed| !access.cleared.contains(*needed))?;
    Some((word("needs clearance", "braucht Freigabe"), if german {
        format!("{} braucht die Freigabe {needed}.", candidate.label)
    } else {
        format!("{} needs the clearance {needed}.", candidate.label)
    }))
}

/// Every spore of the registry as a row, none hidden: on an empty canvas those that fit the place first; at a wire let
/// go the inlets that take its type, then every other one folded, each with the sentence for what stops it.
pub fn add_rows(weave: &Weave, from: Option<&End>, candidates: &[Candidate], language: protocol::spore_text::Language, access: &Access) -> Result<AddList, WireRefusal> {
    let german = matches!(language, protocol::spore_text::Language::German);
    let word = |en, de| if german { de } else { en };
    let toons = weave.toons.as_deref().unwrap_or_default();
    let row = |candidate: &Candidate, label: String, detail: String, group: Group, inlet: Option<&InterfaceItem>, chip: Option<String>, reason: Option<String>| {
        // the wire's type stops a row first; who is adding stops the rest
        let blocked = refusal(candidate, access, toons, german);
        let (chip, reason) = match (reason, blocked) {
            (None, Some((chip, reason))) => (Some(chip), Some(reason)),
            (reason, _) => (chip, reason),
        };
        // a spore whose driver is not on this canvas stays addable; the chip only names the fact
        let chip = if reason.is_none() && !candidate.runs_here {
            Some(language.text().not_running_here.into())
        } else {
            chip
        };
        AddRow {
            pin: inlet.map(|item| item.signal).filter(|_| !detail.is_empty()),
            candidate: candidate.clone(),
            label, detail, group, chip, reason, family: crate::weave::family(candidate.family),
            addition: SporeAddition {
                spore_kind: candidate.id.clone(),
                wire: from.zip(inlet).map(|(from, inlet)| SporeJoin { from: from.clone(), inlet: inlet.id.clone() }),
            },
        }
    };
    let Some(from) = from else {
        let rows = candidates.iter().map(|candidate| {
            let shown = candidate.items.iter().find(|item| item.dir == Direction::Out).or_else(|| candidate.items.first());
            let detail = shown.map_or_else(String::new, kinds);
            let (group, chip) = match candidate.relevance {
                Relevance::Here => (Group::Fits, None),
                Relevance::Elsewhere => (Group::Elsewhere, Some(word("nothing runs it here yet", "hier läuft es noch nicht").to_string())),
            };
            row(candidate, candidate.label.clone(), detail, group, shown, chip, None)
        }).collect();
        return Ok(AddList::new(rows, None, german));
    };
    let output = spore_checks::endpoint(weave, from, Direction::Out)?;
    let carried = output.wire_kinds().next().map_or("", |kind| kind.as_str());
    let mut rows = Vec::new();
    for candidate in candidates {
        let inlets: Vec<_> = candidate.items.iter().filter(|item| item.dir == Direction::In).collect();
        if inlets.is_empty() {
            let reason = WireRefusal::Direction.sentence(language);
            rows.push(row(candidate, candidate.label.clone(), String::new(), Group::Folded, None, Some(word("no inlet", "kein Eingang").into()), Some(reason)));
        }
        for item in inlets {
            let label = format!("{}, {}", candidate.label, item.label);
            match spore_checks::check_pair(output, Socket::from(item)) {
                Ok(()) => rows.push(row(candidate, label, kinds(item), Group::Fits, Some(item), None, None)),
                Err(why) => rows.push(row(candidate, label, kinds(item), Group::Folded, Some(item), Some(format!("{carried} {} {}", word("into", "in"), kinds(item))), Some(why.sentence(language)))),
            }
        }
    }
    // fits first, in the registry's order, then the folded
    rows.sort_by_key(|row| row.group == Group::Folded);
    Ok(AddList::new(rows, Some(carried.to_string()), german))
}

/// The rows of one add menu and the order a host shows them in. Ids: a row is its index; then the headers; then "Show all".
#[derive(Debug, Clone, PartialEq)]
pub struct AddList {
    pub rows: Vec<AddRow>,
    /// the kind a let-go wire carries; none on an empty canvas
    wire: Option<String>,
    german: bool,
    families: Vec<&'static str>,
}

/// what an id of the list is
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pick<'a> {
    Add(&'a AddRow),
    /// nothing is added; this is what the status says
    Refuse(&'a str),
    ShowAll,
    Header,
}

const HEADERS: usize = 4;

impl AddList {
    fn new(rows: Vec<AddRow>, wire: Option<String>, german: bool) -> Self {
        let mut families = Vec::new();
        for row in rows.iter().filter(|row| row.group != Group::Fits) {
            if !families.contains(&row.family) {
                families.push(row.family);
            }
        }
        Self { rows, wire, german, families }
    }

    fn folded(&self) -> usize {
        self.rows.iter().filter(|row| row.group == Group::Folded).count()
    }

    /// the number of ids: rows, headers, Show all
    pub fn slots(&self) -> usize {
        // one id is kept for "Show all" and one for the typed list's Fits header, whether the current order uses them or not
        self.rows.len() + HEADERS + self.families.len() + 2
    }

    fn header_id(&self, n: usize) -> usize {
        self.rows.len() + n
    }

    fn show_all_id(&self) -> usize {
        self.rows.len() + HEADERS + self.families.len()
    }

    /// A wire menu's empty list says what the wire carries ("Takes event"); typed, the owner's two groups are both
    /// named by place, so its fitting half needs this second Fits header id.
    fn typed_fits_id(&self) -> usize {
        self.show_all_id() + 1
    }

    /// the words of a header id
    pub fn header(&self, id: usize) -> Option<String> {
        let word = |en: &str, de: &str| if self.german { de } else { en }.to_string();
        if id == self.typed_fits_id() {
            return Some(word("Fits here", "Passt hierher"));
        }
        let n = id.checked_sub(self.rows.len())?;
        Some(match n {
            0 => match &self.wire {
                Some(kind) => if self.german { format!("Nimmt {kind}") } else { format!("Takes {kind}") },
                None => word("Fits here", "Passt hierher"),
            },
            1 => word("Elsewhere", "Anderswo"),
            2 => word("Everything else", "Alles andere"),
            3 => word("Show all", "Alle zeigen"),
            n => (*self.families.get(n - HEADERS)?).to_string(),
        })
    }

    pub fn pick(&self, id: usize) -> Pick<'_> {
        match self.rows.get(id) {
            Some(row) => row.reason.as_deref().map_or(Pick::Add(row), Pick::Refuse),
            None if id == self.show_all_id() && self.folded() > 0 => Pick::ShowAll,
            None => Pick::Header,
        }
    }

    /// The ids in the order shown for `query`. Empty: "fits here", then the rest under its families (a let-go wire: what
    /// takes it, then "Show all" or, opened, the folded). Typed: only "Fits here" and "Elsewhere", the folded rows among them.
    pub fn order(&self, query: &str, show_all: bool) -> Vec<usize> {
        let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_string).collect();
        let mut out = Vec::new();
        let ids = |group: fn(&AddRow) -> bool| (0..self.rows.len()).filter(|&i| group(&self.rows[i]) && self.rows[i].found_by(&words)).collect::<Vec<_>>();
        let fits = ids(|row| row.group == Group::Fits);
        if !words.is_empty() {
            let rest = ids(|row| row.group != Group::Fits);
            let fits_header = if self.wire.is_some() { self.typed_fits_id() } else { self.header_id(0) };
            for (header, rows) in [(fits_header, fits), (self.header_id(1), rest)] {
                if !rows.is_empty() {
                    out.push(header);
                    out.extend(rows);
                }
            }
            return out;
        }
        if !fits.is_empty() {
            out.push(self.header_id(0));
            out.extend(fits);
        }
        let folded = self.folded() > 0;
        if self.wire.is_some() {
            if show_all && folded {
                out.push(self.header_id(3));
                out.extend(ids(|row| row.group == Group::Folded));
            } else if folded {
                out.push(self.show_all_id());
            }
        } else if !self.families.is_empty() {
            out.push(self.header_id(2));
            for (n, family) in self.families.iter().enumerate() {
                out.push(self.header_id(HEADERS + n));
                out.extend((0..self.rows.len()).filter(|&i| self.rows[i].group != Group::Fits && self.rows[i].family == *family));
            }
        }
        out
    }

    /// The kit's typeahead over the list: every row is findable, a header is no place to stand, a refused row is dim but
    /// chosen (its sentence is the answer), `show_all` and `query` carry over when a host opens it again.
    #[cfg(feature = "widget")]
    pub fn typeahead(self: &std::rc::Rc<Self>, x: f32, y: f32, show_all: bool, query: &str) -> deck_kit::editor::typeahead::Typeahead {
        use deck_kit::editor::typeahead::{Item, Typeahead};
        let items = (0..self.slots()).map(|id| match (self.rows.get(id), self.pick(id)) {
            (Some(row), _) => Item { id, label: row.label.clone(), detail: row.side() },
            (None, Pick::ShowAll) => Item { id, label: self.header(self.header_id(3)).unwrap_or_default(), detail: format!("{} {}", self.folded(), if self.german { "weitere" } else { "more" }) },
            (None, _) => Item { id, label: self.header(id).unwrap_or_default(), detail: String::new() },
        }).collect();
        let disabled = (self.rows.len()..self.slots()).filter(|&id| id != self.show_all_id() || self.folded() == 0).collect();
        let dim = (0..self.rows.len()).filter(|&id| self.rows[id].reason.is_some()).collect();
        let pins = self.rows.iter().enumerate().filter_map(|(id, row)| row.pin.map(|pin| (id, pin))).collect();
        let list = self.clone();
        Typeahead::found_by(items, x, y, move |query| list.order(query, show_all))
            .with_disabled(disabled).with_dim(dim).with_pins(pins).with_query(query)
    }
}

/// what an outside event spore says when its source cannot be reached from here (TRANSFORMS section 7, number 19)
pub const UNREACHABLE: &str = "source unreachable: no far event transport bound";

/// an outside event spore whose source this deck cannot reach, so its canvas draws it as a far one
pub fn is_unreachable(spore: &protocol::spore_network::Spore) -> bool {
    spore.detail.as_deref().is_some_and(|detail| detail.contains(UNREACHABLE))
}

pub fn is_outside_event(spore: &protocol::spore_network::Spore) -> bool {
    spore.kind == "event:address" || is_far_event(spore)
}

pub fn listener_key(spore: &protocol::spore_network::Spore) -> String {
    serde_json::to_string(&(&spore.id, &spore.kind, &spore.address)).expect("strings serialize")
}

pub fn listener_label(on: bool) -> &'static str {
    if on { "Switch listener off" } else { "Switch listener on" }
}

pub fn is_far_event(spore: &protocol::spore_network::Spore) -> bool {
    spore.kind == "world" && crate::weave::event_outlet(spore).is_some()
        && deck_space::rig::address::Address::parse(&spore.label).is_ok_and(|address| !address.is_relative())
}

fn kinds(item: &InterfaceItem) -> String {
    Socket::from(item).wire_kinds().map(|kind| kind.as_str()).collect::<Vec<_>>().join(" / ")
}

/// what a line of a spore's menu does
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// into the spore's own level (the double click's `Gesture::Enter`)
    StepIn,
    /// its inside drawn inline on this canvas (weave.rs `with_unfolded`)
    Unfold,
    /// an unfolded spore's frame: the spore again
    Fold,
}

impl Action {
    pub const ALL: [Action; 3] = [Action::StepIn, Action::Unfold, Action::Fold];

    /// the line's id between the core and a host
    pub const fn id(self) -> &'static str {
        match self {
            Action::StepIn => "step-in",
            Action::Unfold => "unfold",
            Action::Fold => "fold",
        }
    }

    pub fn parse(id: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|action| action.id() == id)
    }

    fn label(self, german: bool) -> &'static str {
        match (self, german) {
            (Action::StepIn, false) => "Step in",
            (Action::StepIn, true) => "Hineingehen",
            (Action::Unfold, false) => "Unfold in place",
            (Action::Unfold, true) => "Hier aufklappen",
            (Action::Fold, false) => "Fold back",
            (Action::Fold, true) => "Wieder zuklappen",
        }
    }
}

/// a line of the menu: what it does, its words, whether it can be done now
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub action: Action,
    pub label: &'static str,
    pub enabled: bool,
}

/// The menu of spore `id` in `w`: Step in where the spore has an inside, Unfold in place too where the host can fetch
/// it (`State::can_unfold`); Fold back on an unfolded spore's frame (`unfold:<id>`) and on every spore inside it.
#[cfg(feature = "widget")]
pub fn lines(s: &State, w: &Weave, id: &str, german: bool) -> Vec<Line> {
    let line = |action: Action, enabled| Line { action, label: action.label(german), enabled };
    if id.starts_with(UNFOLDED) {
        return vec![line(Action::Fold, true)];
    }
    let enterable = w.spores.iter().any(|spore| spore.id == id && spore.enter.is_some());
    let mut out = vec![line(Action::StepIn, enterable), line(Action::Unfold, enterable && s.allows_unfold(id))];
    if s.unfolded_around(id).is_some() {
        out.push(line(Action::Fold, true));
    }
    out
}

/// what the widget says when a change is asked of an unfolded inside: drawn here, edited where it lives
pub fn refused_text(german: bool) -> &'static str {
    if german { "Aufgeklappt nur gezeigt – zum Ändern hineingehen." } else { "Unfolded here to look at – step in to change it." }
}

#[cfg(feature = "widget")]
impl State {
    fn allows_unfold(&self, id: &str) -> bool {
        self.unfoldable.as_ref().map_or(self.can_unfold, |ids| ids.contains(id))
    }

    /// What a chosen line does: Fold back here; the gesture the host carries out (Step in: enter; Unfold: fetch the
    /// inside and hand it to [`State::unfold`]); none for a line that cannot be done.
    pub fn run(&mut self, w: &Weave, id: &str, action: Action) -> Option<Gesture> {
        if action == Action::Fold {
            let outer = id.strip_prefix(UNFOLDED).map(str::to_string).or_else(|| self.unfolded_around(id).map(str::to_string))?;
            self.fold(&outer);
            return None;
        }
        let spore = w.spores.iter().find(|spore| spore.id == id)?;
        let enter = spore.enter.clone()?;
        match action {
            Action::StepIn => Some(Gesture::Enter(enter)),
            _ if self.allows_unfold(id) => Some(Gesture::Unfold { spore: id.to_string(), address: enter }),
            _ => None,
        }
    }

    /// spore `id` folded again, and every spore unfolded inside it
    pub fn fold(&mut self, id: &str) {
        let inside = format!("{id}/");
        self.unfolded.retain(|key, _| key != id && !key.starts_with(&inside));
    }

    /// the innermost unfolded spore whose inside `id` is drawn in (`<spore>/<id>`)
    pub fn unfolded_around(&self, id: &str) -> Option<&str> {
        self.unfolded.keys().filter(|key| id.strip_prefix(key.as_str()).is_some_and(|rest| rest.starts_with('/')))
            .max_by_key(|key| key.len()).map(String::as_str)
    }

    /// `g` as the host may carry it out: a change asked of an unfolded inside (its ids `<spore>/<id>`) is refused – the
    /// spore flashes and `Gesture::Refused` says so; a press that would carry an inside spore is only a pick (none)
    pub fn screen(&mut self, g: Gesture) -> Option<Gesture> {
        let ids: Vec<&str> = match &g {
            Gesture::TakeSpore { id, .. } if self.unfolded_around(id).is_some() => return None,
            Gesture::Group(ids) => ids.iter().map(String::as_str).collect(),
            Gesture::Set { spore, .. } | Gesture::Text { spore, .. } | Gesture::Fire { spore, .. } | Gesture::Fold(spore) => vec![spore.as_str()],
            _ => Vec::new(),
        };
        match ids.into_iter().find(|id| self.unfolded_around(id).is_some()).map(str::to_string) {
            Some(id) => Some(self.refuse(id)),
            None => Some(g),
        }
    }

    /// a cable drawn, cut or moved: refused where an end lies in an unfolded inside
    pub fn refuses(&mut self, intent: &crate::hand::WireIntent) -> Option<Gesture> {
        use crate::hand::WireIntent;
        let ids = match intent {
            WireIntent::Connect { from, to } => vec![from.spore.as_str(), to.spore.as_str()],
            WireIntent::Cut { thread } => vec![thread.as_str()],
            WireIntent::Reconnect { thread, to } => vec![thread.as_str(), to.spore.as_str()],
        };
        let id = ids.into_iter().find(|id| self.unfolded_around(id).is_some())?.to_string();
        Some(self.refuse(id))
    }

    fn refuse(&mut self, id: String) -> Gesture {
        self.flash = Some((id.clone(), self.secs));
        Gesture::Refused(id)
    }

    /// spore `id`'s inside, as the host fetched it, drawn in place from now on
    pub fn unfold(&mut self, id: &str, inside: Weave) {
        self.unfolded.insert(id.to_string(), inside);
    }
}

#[cfg(all(test, feature = "widget"))]
mod tests {
    use super::*;
    use crate::input::Event;
    use crate::{Hit, State};
    use deck_kit::editor::controls::Rect;

    fn story() -> Weave {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        serde_json::from_value(file["weaves"].as_array().unwrap().iter().find(|w| w["scope"] == "story").unwrap().clone()).unwrap()
    }

    #[test]
    fn step_in_and_unfold_are_there_for_a_spore_with_an_inside_and_the_frame_folds_back() {
        let w = story();
        let inside = w.spores.iter().find(|spore| spore.enter.is_some()).unwrap();
        let leaf = w.spores.iter().find(|spore| spore.enter.is_none()).unwrap();
        let mut s = State { can_unfold: true, ..State::default() };
        let lines = lines(&s, &w, &inside.id, false);
        assert_eq!(lines.iter().map(|line| (line.action.id(), line.label, line.enabled)).collect::<Vec<_>>(),
                   [("step-in", "Step in", true), ("unfold", "Unfold in place", true)]);
        assert_eq!(super::lines(&s, &w, &inside.id, true)[0].label, "Hineingehen");
        assert!(super::lines(&s, &w, &leaf.id, false).iter().all(|line| !line.enabled));
        let enter = inside.enter.clone().unwrap();
        assert_eq!(s.run(&w, &inside.id, Action::StepIn), Some(Gesture::Enter(enter.clone())));
        assert_eq!(s.run(&w, &inside.id, Action::Unfold), Some(Gesture::Unfold { spore: inside.id.clone(), address: enter }));
        assert_eq!(s.run(&w, &leaf.id, Action::StepIn), None);
        s.unfold(&inside.id, w.clone());
        let frame = format!("{UNFOLDED}{}", inside.id);
        assert_eq!(super::lines(&s, &w, &frame, false).iter().map(|line| (line.action, line.enabled)).collect::<Vec<_>>(), [(Action::Fold, true)]);
        assert_eq!(s.run(&w, &frame, Action::Fold), None);
        assert!(s.unfolded.is_empty(), "folded back");
        assert_eq!(Action::parse("step-in"), Some(Action::StepIn));
        assert_eq!(Action::parse("nothing"), None);
    }

    #[test]
    fn unfold_is_offered_only_where_the_host_can_fetch_an_inside() {
        let w = story();
        let inside = w.spores.iter().find(|spore| spore.enter.is_some()).unwrap();
        let mut s = State::default();
        let unfold = |s: &State| lines(s, &w, &inside.id, false).into_iter().find(|line| line.action == Action::Unfold).unwrap().enabled;
        assert!(!unfold(&s), "native and the rig offer: no inside to fetch");
        assert_eq!(s.run(&w, &inside.id, Action::Unfold), None);
        s.can_unfold = true;
        assert!(unfold(&s));
    }

    #[test]
    fn a_spore_inside_an_unfolded_one_folds_it_back_from_the_keyboard_and_nested_ones_go_too() {
        let w = story();
        let r = Rect { x: 10.0, y: 20.0, w: 40.0, h: 30.0 };
        let mut s = State { drawn: vec![("toon/s1/c2".into(), r)], ..State::default() };
        s.unfold("toon", w.clone());
        s.unfold("toon/s1", w.clone());
        s.unfold("toonish", w.clone());
        assert_eq!(s.unfolded_around("toon/s1/c2"), Some("toon/s1"), "the innermost");
        assert_eq!(s.unfolded_around("toonish"), None);
        s.focus = Some("toon/s1/c2".into());
        let mut w = w.clone();
        w.spores[0].id = "toon/s1/c2".into();
        let (_, menu) = s.handle_weave(Event::Key { key: crate::input::Key::Menu, at: (0.0, 0.0) }, Some(&w));
        let Some(Gesture::Menu { spore, .. }) = menu else { panic!("the menu key opens the focused inside spore's menu") };
        let fold = lines(&s, &w, &spore, false).into_iter().find(|line| line.action == Action::Fold).expect("Fold back on a spore inside");
        assert!(fold.enabled);
        assert_eq!(s.run(&w, &spore, Action::Fold), None);
        assert_eq!(s.unfolded.keys().collect::<Vec<_>>(), ["toon", "toonish"], "the frame it sits in folds, and what is unfolded inside it");
        s.unfold("toon/s1", w.clone());
        s.fold("toon");
        assert_eq!(s.unfolded.keys().collect::<Vec<_>>(), ["toonish"], "folding a spore drops what is unfolded inside it");
    }

    #[test]
    fn a_change_asked_of_an_unfolded_inside_is_refused_and_flashes() {
        use crate::hand::WireIntent;
        use protocol::spore_network::End;
        let w = story();
        let mut s = State::default();
        s.unfold("toon", w.clone());
        let end = |spore: &str| End { spore: spore.into(), port: "in".into() };
        for g in [
            Gesture::Group(vec!["a".into(), "toon/b".into()]),
            Gesture::Set { spore: "toon/b".into(), item: "x".into(), value: 1.0 },
            Gesture::Fire { spore: "toon/b".into(), item: "x".into() },
            Gesture::Fold("toon/b".into()),
        ] {
            assert_eq!(s.screen(g), Some(Gesture::Refused("toon/b".into())));
            assert_eq!(s.flash.as_ref().map(|(id, _)| id.as_str()), Some("toon/b"), "the spore flashes");
        }
        assert_eq!(s.screen(Gesture::TakeSpore { id: "toon/b".into(), from: (0.0, 0.0) }), None, "a press on an inside spore only picks it");
        assert_eq!(s.screen(Gesture::Fold("a".into())), Some(Gesture::Fold("a".into())), "outside the inside: as asked");
        assert_eq!(s.refuses(&WireIntent::Connect { from: end("a"), to: end("toon/b") }), Some(Gesture::Refused("toon/b".into())));
        assert_eq!(s.refuses(&WireIntent::Cut { thread: "toon/t1".into() }), Some(Gesture::Refused("toon/t1".into())));
        assert_eq!(s.refuses(&WireIntent::Reconnect { thread: "t".into(), to: end("b") }), None);
        let mut rig = State::default();
        assert_eq!(rig.handle_weave(Event::Press { hit: Hit::Group, at: (0.0, 0.0) }, Some(&w)).1, Some(Gesture::Group(Vec::new())), "no inside unfolded: nothing refused");
    }

    fn listed(w: &Weave, from: Option<&End>, access: &Access) -> AddList {
        add_rows(w, from, &crate::registry::shipped(), protocol::spore_text::Language::English, access).unwrap()
    }

    fn names(list: &AddList, ids: Vec<usize>) -> Vec<String> {
        ids.into_iter().map(|id| list.rows.get(id).map_or_else(|| list.header(id).unwrap_or_else(|| "Show all".into()), |row| row.label.clone())).collect()
    }

    #[test]
    fn the_empty_canvas_lists_everything_fits_first_then_the_rest_by_family() {
        let list = listed(&story(), None, &Access::default());
        let all = names(&list, list.order("", false));
        assert_eq!(all[0], "Fits here");
        assert!(all.contains(&"Everything else".into()) && all.contains(&"DMX channel 1".into()), "nothing is hidden: {all:?}");
        assert!(!all.iter().any(|label| label.starts_with("Listen to")), "no scope page between the member and the entry");
        let dmx = list.rows.iter().find(|row| row.label == "DMX channel 1").unwrap();
        assert_eq!((dmx.group, dmx.reason.is_none()), (Group::Elsewhere, true), "another place's spore is listed and added like any other");
        assert!(dmx.chip.as_deref().is_some_and(|chip| !chip.contains("belong")));
        assert_eq!(list.pick(list.rows.iter().position(|row| row.label == "DMX channel 1").unwrap()), Pick::Add(dmx));
        let hand = list.rows.iter().find(|row| row.label == "By hand").unwrap();
        assert_eq!((hand.detail.as_str(), hand.pin), ("event", Some(Signal::Event)), "the type is carried as a pin plus its word");
        let toon = list.rows.iter().position(|row| row.label == "Toon event").expect("Toon is an ordinary row");
        let universe = list.rows.iter().position(|row| row.label == "Universe event").expect("Universe is an ordinary row");
        assert_eq!(list.pick(toon), Pick::Refuse("Toon event needs the clearance toon editor."));
        assert_eq!(list.pick(universe), Pick::Refuse("Universe event needs the clearance two-toon listener grant."));
        assert_eq!((list.rows[toon].detail.as_str(), list.rows[toon].pin), ("far", Some(Signal::Far)));
        assert_eq!(list.rows[universe].chip.as_deref(), Some("needs clearance"));
    }

    #[test]
    fn typing_finds_any_entry_under_only_fits_here_and_elsewhere() {
        let list = listed(&story(), None, &Access::default());
        let found = names(&list, list.order("dmx 12", false));
        assert_eq!(found[0], "Elsewhere");
        assert!(found.contains(&"DMX channel 12".into()) && found.contains(&"DMX channel 120".into()));
        let both = names(&list, list.order("event", false));
        assert_eq!(both.iter().filter(|name| matches!(name.as_str(), "Fits here" | "Elsewhere")).count(), 2);
        assert!(!both.contains(&"Everything else".into()));
        assert!(list.order("zzzz", false).is_empty());
    }

    #[test]
    fn library_add_needs_grants_for_both_toons_on_each_canvas() {
        let items = [crate::registry::LibraryItem {
            toon: "source".into(), item: "scene:nave".into(), label: "Nave".into(),
        }];
        let sources = crate::registry::Sources { library: &items, ..Default::default() };
        use crate::registry::Place;
        use protocol::spore_network::Scope;
        let cases = [
            (Place::Slot { chapter: "chapter:target:1", scene: "opening", representation: "film" }, Scope::Story),
            (Place::Rig { track: true }, Scope::Rig),
            (Place::Row, Scope::Show),
        ];
        for (place, scope) in cases {
            let mut weave = story();
            weave.scope = scope;
            weave.toons = Some(vec!["target".into()]);
            let list = crate::registry::candidates(&sources, &place);
            for (grants, all, allowed) in [
                (&[][..], false, false),
                (&["source"][..], false, false),
                (&["target"][..], false, false),
                (&["source", "target"][..], false, true),
                (&[][..], true, true),
            ] {
                let access = Access {
                    toon_scope: protocol::proof::ToonScope { all, toons: grants.iter().map(|toon| (*toon).into()).collect() },
                    ..Access::default()
                };
                let rows = add_rows(&weave, None, &list, protocol::spore_text::Language::English, &access).unwrap();
                let row = rows.rows.iter().find(|row| row.candidate.id == "library:source/scene:nave").unwrap();
                assert_eq!(row.addable(), allowed, "{place:?} {grants:?} {all}");
                for toons in [None, Some(Vec::new())] {
                    let mut unknown = weave.clone();
                    unknown.toons = toons;
                    let rows = add_rows(&unknown, None, &list, protocol::spore_text::Language::English, &access).unwrap();
                    let row = rows.rows.iter().find(|row| row.candidate.id == "library:source/scene:nave").unwrap();
                    let allowed = all || grants.contains(&"source");
                    assert_eq!(row.addable(), allowed, "{place:?} {grants:?} {all}");
                    if !allowed {
                        assert!(row.shown_detail().contains("no known toon"));
                    }
                }
            }
        }
    }

    #[test]
    fn missing_rights_and_clearance_dim_a_row_and_say_one_sentence() {
        let w = story();
        let mut candidates = crate::registry::shipped();
        candidates.iter_mut().find(|c| c.id == "render").unwrap().clearance = Some("paid".into());
        let rows = |access: &Access| add_rows(&w, None, &candidates, protocol::spore_text::Language::English, access).unwrap();
        let render = |list: &AddList| list.rows.iter().position(|row| row.label == "Render").unwrap();
        let list = rows(&Access::default());
        assert_eq!(list.pick(render(&list)), Pick::Refuse("Render needs the clearance paid."));
        assert_eq!(list.rows[render(&list)].chip.as_deref(), Some("needs clearance"));
        let cleared = rows(&Access { cleared: vec!["paid".into()], ..Access::default() });
        assert!(matches!(cleared.pick(render(&cleared)), Pick::Add(_)));
        let read_only = rows(&Access { edit: false, ..Access::default() });
        assert!(read_only.rows.iter().all(|row| row.reason.as_deref() == Some("You may not change this canvas.")));
    }

    #[test]
    fn a_let_go_wire_folds_what_does_not_take_it_and_names_the_wire_type() {
        let w = story();
        let outlets = w.spores.iter().flat_map(|spore| spore.ports.iter().filter(|port| port.dir == Direction::Out).map(|port| End { spore: spore.id.clone(), port: port.id.clone() }));
        let (from, list) = outlets.map(|from| { let list = listed(&w, Some(&from), &Access::default()); (from, list) })
            .find(|(_, list)| list.rows.iter().any(|row| row.group == Group::Fits))
            .expect("an outlet some spore takes");
        let _ = from;
        let fits = list.rows.iter().filter(|row| row.group == Group::Fits).count();
        let folded = list.rows.iter().filter(|row| row.group == Group::Folded).count();
        assert!(fits > 0 && folded > 0, "{fits} fit, {folded} folded");
        assert!(list.rows.iter().all(|row| (row.group == Group::Fits) == row.reason.is_none()), "only a wire type stops a row here");
        let shut = names(&list, list.order("", false));
        assert_eq!(shut.len(), 1 + fits + 1, "the header, what fits, Show all: {shut:?}");
        assert_eq!(list.pick(*list.order("", false).last().unwrap()), Pick::ShowAll);
        let open = list.order("", true);
        assert_eq!(open.len(), 1 + fits + 1 + folded);
        let refused = list.rows.iter().find(|row| row.group == Group::Folded && row.reason.as_deref().is_some_and(|why| why.starts_with("This outlet carries"))).expect("a wire type refusal");
        assert!(refused.chip.as_deref().is_some_and(|chip| chip.contains(" into ")), "{refused:?}");
        let typed = list.order(&refused.label.to_lowercase(), false);
        assert!(typed.iter().any(|id| list.rows.get(*id).is_some_and(|row| row.label == refused.label)), "the filter searches the folded rows too");
        let fitting = list.rows.iter().find(|row| row.group == Group::Fits).unwrap().label.to_lowercase();
        let typed = names(&list, list.order(&fitting, false));
        assert_eq!(typed.first().map(String::as_str), Some("Fits here"), "a typed wire menu does not call the group Takes …: {typed:?}");
    }

    #[test]
    fn the_right_click_the_dots_and_the_menu_key_open_the_one_menu_of_that_spore() {
        let w = story();
        let i = w.spores.iter().position(|spore| spore.enter.is_some()).unwrap();
        let id = w.spores[i].id.clone();
        let r = Rect { x: 10.0, y: 20.0, w: 40.0, h: 30.0 };
        let mut s = State { drawn: w.spores.iter().map(|spore| (spore.id.clone(), r)).collect(), menus: true, ..State::default() };
        let at = (12.0, 22.0);
        let menu = Some(Gesture::Menu { spore: id.clone(), at });
        assert_eq!(s.handle_weave(Event::Context { hit: Hit::Node(i), at }, Some(&w)), (true, menu.clone()));
        assert_eq!(s.focus.as_deref(), Some(id.as_str()), "the right-clicked spore is the focused one");
        assert_eq!(s.handle_weave(Event::Press { hit: Hit::More(i), at }, Some(&w)), (true, menu));
        assert_eq!(s.handle_weave(Event::Key { key: crate::input::Key::Menu, at }, Some(&w)).1,
                   Some(Gesture::Menu { spore: id, at: (r.x, r.y + r.h) }), "the menu key opens it under the focused spore");
        assert_eq!(s.handle_weave(Event::Context { hit: Hit::Canvas, at }, Some(&w)), (false, None), "the canvas has no menu: the host's own");
    }
}
