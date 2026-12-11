//! Adding and taking away in Build: a node in a track (its kind from the core's list; a far world node with its holder
//! from the address book), a track (an instrument of the toon's catalog or the rig's own, or a catalog module wrapped as
//! one). The kinds, the ids and whether
//! the result may stand are the core's (rig/edit.rs, validate); this offers them and says what happened.
use crate::inspector::Sel;
use crate::wires::{self, Port};
use deck_kit::editor::typeahead::{Item, Typeahead};
use deck_space::piece::Found;
use deck_space::rig::address::Place;
use deck_space::rig::edit::node_kinds;
use deck_catalog::Descriptor;
use deck_space::rig::{Bundle, Instrument};
use deck_space::scene_edit::Part;
use protocol::spore_checks::{Candidate, SporeAddition};

/// whose canvas an add menu belongs to
#[derive(Debug, Clone, PartialEq)]
pub enum AddAt {
    /// the rig's, at the revision it was opened on and the canvas place the menu stood
    Rig { revision: u64, near: protocol::spore_network::Point },
    /// the slot canvas's, at the canvas place a spore lands, with the Library sources its rows were built with
    Story { near: protocol::spore_network::Point, library: std::rc::Rc<[deck_spores::registry::LibraryItem]> },
}

/// a row of the Add typeahead
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Node { track: String, kind: &'static str },
    /// its holder is picked from the address book next
    Far { track: String },
    Track(Box<Instrument>),
    /// a module of the catalog as a track: the instrument that wraps it, its descriptor
    Module(Box<(Instrument, Descriptor)>),
    Spore { revision: u64, near: protocol::spore_network::Point, addition: SporeAddition, candidate: Candidate },
    /// a row of the add menu that adds nothing: the one sentence says why (the menu stays open)
    Refused(String),
    /// a spore added on the open chapter's slot canvas, where its menu stood
    StorySpore { near: protocol::spore_network::Point, addition: SporeAddition, candidate: Candidate },
    /// the let-go wire's folded rows opened, the filter kept
    ShowAll { at: AddAt, list: std::rc::Rc<deck_spores::menu::AddList> },
    Header,
    SporeAction { revision: u64, id: String, action: deck_spores::menu::Action },
    Result { revision: u64, command: deck_spores::results::edit::Command },
}

/// what may be added: nodes into `track` when there is one, tracks of `instruments` and `modules` at the rig
pub fn choices(track: Option<&str>, at_rig: bool, instruments: &[Instrument], modules: &[(Instrument, Descriptor)]) -> (Vec<Item>, Vec<Choice>) {
    let mut rows: Vec<(String, String, Choice)> = Vec::new();
    if let Some(t) = track {
        rows.push(("world · far".into(), format!("node in {t} · its holder from the address book"), Choice::Far { track: t.to_string() }));
        rows.extend(node_kinds().into_iter().map(|k| (k.to_string(), format!("node in {t}"), Choice::Node { track: t.to_string(), kind: k })));
    } else if at_rig {
        rows.extend(instruments.iter().map(|i| (i.id.clone(), format!("track · {}", format!("{:?}", i.kind).to_lowercase()), Choice::Track(Box::new(i.clone())))));
        rows.extend(modules.iter().map(|m| (format!("module:{}", m.1.name), format!("track · {}", if m.0.out.is_some() { "sound" } else { "events" }), Choice::Module(Box::new(m.clone())))));
    }
    rows.into_iter().enumerate().map(|(id, (label, detail, c))| (Item { id, label, detail }, c)).unzip()
}

/// what each id of an add menu's list does when chosen
pub(crate) fn spore_choices(at: &AddAt, list: &std::rc::Rc<deck_spores::menu::AddList>) -> Vec<Choice> {
    use deck_spores::menu::Pick;
    (0..list.slots()).map(|id| match (list.pick(id), at) {
        (Pick::Add(row), AddAt::Rig { revision, near }) => Choice::Spore { revision: *revision, near: near.clone(), addition: row.addition.clone(), candidate: row.candidate.clone() },
        (Pick::Add(row), AddAt::Story { near, .. }) => Choice::StorySpore { near: near.clone(), addition: row.addition.clone(), candidate: row.candidate.clone() },
        (Pick::Refuse(why), _) => Choice::Refused(why.into()),
        (Pick::ShowAll, _) => Choice::ShowAll { at: at.clone(), list: list.clone() },
        _ => Choice::Header,
    }).collect()
}

/// the catalog's instruments and the rig's own, one each, by id
pub fn instruments(bundle: &Bundle, catalog: Vec<Instrument>) -> Vec<Instrument> {
    let mut all = catalog;
    for i in &bundle.instruments {
        if !all.iter().any(|x| x.id == i.id) {
            all.push(i.clone());
        }
    }
    all.sort_by(|a, b| a.id.cmp(&b.id));
    all
}

/// a choice made (not `Far`: that waits for its holder): the bundle as the core checks it, and the words
pub fn apply(bundle: &Bundle, c: &Choice) -> Result<(Bundle, String), String> {
    let (next, words) = match c {
        Choice::Node { track, kind } => bundle.node_added(track, kind).map(|(b, id)| (b, format!("{track}:{id} added")))?,
        Choice::Track(i) => bundle.track_added(i).map(|(b, id)| (b, format!("track {id} added, playing {}", i.id)))?,
        Choice::Module(m) => bundle.module_track_added(&m.0, &m.1).map(|(b, id)| (b, format!("track {id} added, playing module:{}", m.1.name)))?,
        Choice::Far { track } => return Err(format!("a far node in {track} needs its holder first")),
        Choice::Spore { .. } | Choice::SporeAction { .. } | Choice::Result { .. } | Choice::Refused(_) | Choice::ShowAll { .. } | Choice::StorySpore { .. } | Choice::Header => return Err("This add action belongs to the Spores canvas.".into()),
    };
    Ok((wires::checked(next)?, words))
}

/// a far world node into `track`, listening to `holder` (its rig `held`)
pub fn far(bundle: &Bundle, track: &str, holder: &Place, held: &Bundle) -> Result<(Bundle, String), String> {
    let (next, id) = bundle.far_added(track, holder, held)?;
    Ok((wires::checked(next)?, format!("{track}:{id} listens to {holder}")))
}

/// the track and the node id of graph node `id` (`<track>_<node>`), from its ports
pub fn of_node(ports: &[Port], id: &str) -> Option<(String, String)> {
    let p = ports.iter().find(|p| p.node == id && !p.track.is_empty())?;
    Some((p.track.clone(), id.strip_prefix(&format!("{}_", p.track))?.to_string()))
}

/// a node taken away
pub fn remove_node(bundle: &Bundle, track: &str, node: &str) -> Result<(Bundle, String), String> {
    Ok((wires::checked(bundle.node_removed(track, node)?)?, format!("{track}:{node} removed")))
}

/// a track taken away
pub fn remove_track(bundle: &Bundle, track: &str) -> Result<(Bundle, String), String> {
    Ok((wires::checked(bundle.track_removed(track)?)?, format!("track {track} removed")))
}

/// Build's Add and Remove on the editor (main.rs): the typeahead, the pick, the selection taken away, a check run's
impl crate::App {
    pub(crate) fn open_spore_menu(&mut self) {
        if let Some(menu) = self.rig_spores.take_card_menu() {
            let disabled = menu.lines.iter().enumerate().filter_map(|(id, line)| (!line.enabled).then_some(id)).collect();
            let (items, actions): (Vec<_>, Vec<_>) = menu.lines.into_iter().enumerate().map(|(id, line)| (
                Item { id, label: line.label.into(), detail: String::new() },
                Choice::SporeAction { revision: menu.revision, id: menu.spore.clone(), action: line.action },
            )).unzip();
            let (x, y) = menu.at;
            if !items.is_empty() {
                self.menu = Some(crate::Menu { ta: Typeahead::new(items, x, y).with_disabled(disabled), from: None, far: None, rigs: false, add: actions, far_new: None, scene: None, preset: None });
            }
            return;
        }
        if let Some((revision, ((x, y), rows))) = self.rig_spores.take_result_menu() {
            if rows.is_empty() { return; }
            let (items, add) = rows.into_iter().enumerate().map(|(id, (row, command))| {
                (Item { id, label: row.label.into(), detail: String::new() }, Choice::Result { revision, command })
            }).unzip();
            self.menu = Some(crate::Menu { ta: Typeahead::new(items, x, y), from: None, far: None, rigs: false, add, far_new: None, scene: None, preset: None });
            return;
        }
        let Some((revision, (x, y), near, list)) = self.rig_spores.take_add_menu() else { return };
        let at = AddAt::Rig { revision, near };
        self.menu = Some(crate::Menu { ta: list.typeahead(x, y, false, ""), from: None, far: None, rigs: false, add: spore_choices(&at, &list), far_new: None, scene: None, preset: None });
    }

    /// whether the tree's plus can add at the level picked now: the scene's own levels but a member (members are
    /// authored, not added), the rig, a track or a node in one
    pub(crate) fn tree_add_available(&self) -> bool {
        if self.play.playing() {
            return false;
        }
        if let Some(view) = self.scene.as_ref().filter(|v| v.inside.is_none()) {
            return !matches!(view.sel, Part::Member(_));
        }
        match &self.sel {
            Sel::Rig | Sel::Track(_) => true,
            Sel::Node(n) => self.stage.node_ids.get(*n).and_then(|id| of_node(&self.stage.ports, id)).is_some(),
            Sel::Part(_) => false,
        }
    }

    /// the Add typeahead at the picked tree level: a picked track or node its nodes, the rig a new track
    pub(crate) fn open_add(&mut self, x: f32, y: f32) {
        let track = match &self.sel {
            Sel::Track(t) => Some(t.clone()),
            Sel::Node(n) => match self.stage.node_ids.get(*n).and_then(|id| of_node(&self.stage.ports, id)) {
                Some((t, _)) => Some(t),
                None => return self.refuse("this node is the rig's own, not a track's: nothing to add into".into(), x, y),
            },
            Sel::Rig | Sel::Part(_) => None,
        };
        let all = instruments(&self.stage.bundle, self.rigs.instruments());
        let (items, add) = choices(track.as_deref(), track.is_none(), &all, &self.rigs.modules().0);
        self.menu = Some(crate::Menu { ta: Typeahead::new(items, x, y), from: None, far: None, rigs: false, add, far_new: None, scene: None, preset: None });
    }

    /// the tree footer's plus pressed: the scene's Add at the scene, the rig's at its picked level
    pub(crate) fn open_picked_add(&mut self, x: f32, y: f32) {
        if self.scene.as_ref().is_some_and(|v| v.inside.is_none()) {
            self.scene_add(x, y);
        } else {
            self.open_add(x, y);
        }
    }

    /// a row of Add chosen: a far node asks for its holder next, the rest lands at once
    pub(crate) fn added(&mut self, c: Choice, x: f32, y: f32) {
        if let Choice::SporeAction { revision, id, action } = &c {
            if let Err(why) = self.rig_spores.card_action(&self.stage.bundle, *revision, id, *action) {
                self.refuse(why, x, y);
            }
            return;
        }
        if let Choice::Result { revision, command } = c {
            if !self.play.playing() && self.scene.is_none() {
                let changed = self.rig_spores.apply_result(&self.stage.bundle, revision, command);
                if changed.as_ref().is_ok_and(|next| next == &self.stage.bundle) { return; }
                self.change_spores(changed, "Edited a canvas result".into(), x, y);
            }
            return;
        }
        if let Choice::StorySpore { near, addition, candidate } = &c {
            if !self.story_add(near.clone(), candidate, addition.wire.clone()) {
                self.refuse("Nothing was added.".into(), x, y);
            }
            return;
        }
        if let Choice::Spore { revision, near, addition, candidate } = &c {
            if !self.play.playing() && self.scene.is_none() {
                let done = self.rig_spores.apply_add(&self.stage.bundle, *revision, candidate, near.clone(), addition);
                self.change_spores(done, "Added spore".into(), x, y);
            }
            return;
        }
        if let Choice::Far { track } = c {
            let ta = self.holders(x, y);
            self.menu = Some(crate::Menu { ta, from: None, far: None, rigs: false, add: Vec::new(), far_new: Some(track), scene: None, preset: None });
            return;
        }
        match apply(&self.stage.bundle, &c) {
            Ok((next, words)) => self.change(Ok(next), words, x, y),
            Err(why) => self.refuse(why, x, y),
        }
    }

    /// the holder picked from the book for a new far node in `track`: its rig is the core's, the check run's folder's or
    /// the catalog's
    pub(crate) fn far_added(&mut self, track: &str, entry: usize, x: f32, y: f32) {
        let Some(address) = self.book.book.as_ref().and_then(|b| b.entry(entry)).and_then(|e| e.address.clone()) else { return };
        let dir = self.show.knobs.rigs.clone();
        let find = |p: &Place| crate::show::values::rig_file(dir.as_deref(), p).or_else(|| self.rigs.bundle_of(p).map(|b| Found::Bundle(Box::new(b))));
        let done = deck_space::holders::opened(&address, find).and_then(|o| {
            let holder = Place::parse(&address).map_err(|e| format!("{address}: {e}"))?;
            far(&self.stage.bundle, track, &holder, &o.bundle)
        });
        match done {
            Ok((next, words)) => self.change(Ok(next), words, x, y),
            Err(why) => self.refuse(why, x, y),
        }
    }

    /// the selected node or track taken away
    pub(crate) fn remove_selected(&mut self) {
        let (x, y) = self.cursor;
        let done = match self.sel.clone() {
            Sel::Track(t) => {
                if self.stage.path.first() == Some(&t) {
                    self.up_to(0);
                }
                remove_track(&self.stage.bundle, &t)
            }
            Sel::Node(n) => match self.stage.node_ids.get(n).and_then(|id| of_node(&self.stage.ports, id)) {
                Some((t, node)) => remove_node(&self.stage.bundle, &t, &node),
                None => Err("this node is the rig's own, not a track's: nothing to remove".into()),
            },
            Sel::Rig | Sel::Part(_) => return,
        };
        match done {
            Ok((next, words)) => {
                self.sel = Sel::Rig;
                self.change(Ok(next), words, x, y);
            }
            Err(why) => self.refuse(why, x, y),
        }
    }

    /// a check run's Add: open it at the tree footer's plus, type, pick; a far node's holder then from `--far`
    pub(crate) fn script_add(&mut self) {
        const START: u64 = 60;
        let Some((query, pick)) = self.args.add.clone() else { return };
        let at = self.panel.hits.iter().find(|(_, h)| *h == crate::Hit::Add).map_or(self.cursor, |(r, _)| (r.x, r.y + r.h));
        let type_in = |app: &mut crate::App, q: &str| {
            if let Some(m) = app.menu.as_mut() {
                m.ta.insert(q);
            }
        };
        let choose = |app: &mut crate::App| {
            if let Some(id) = app.menu.as_ref().and_then(|m| m.ta.chosen()) {
                app.pick(id);
            }
        };
        match self.frames {
            f if f == START => {
                // the rig may have changed since frame 0 (a cell opened in Build): `--select` names a track of it
                if let Some(t) = self.args.select.clone().filter(|t| self.stage.bundle.rig.tracks.iter().any(|x| x.id == *t)) {
                    self.sel = Sel::Track(t);
                }
                self.open_picked_add(at.0, at.1);
            }
            f if f == START + 10 => type_in(self, &query),
            f if f == START + 20 && pick => choose(self),
            f if f == START + 30 => {
                if let Some((q, _)) = self.args.far.clone() {
                    type_in(self, &q);
                }
            }
            f if f == START + 40 && self.args.far.as_ref().is_some_and(|(_, p)| *p) => choose(self),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(text: &str) -> Bundle {
        toml::from_str(text).expect("a fixture rig")
    }

    fn keys() -> Bundle {
        fixture(include_str!("../../demos/rigs/keys.toml"))
    }

    fn bells() -> Bundle {
        fixture(include_str!("../../demos/rigs/bells.toml"))
    }

    #[test]
    fn inside_a_track_nodes_at_the_rig_tracks() {
        let all = instruments(&keys(), bells().instruments);
        let (items, rows) = choices(Some("tone"), false, &all, &[]);
        assert_eq!(items.len(), rows.len());
        assert_eq!(rows[0], Choice::Far { track: "tone".into() });
        assert!(items.iter().any(|i| i.label == "osc") && !items.iter().any(|i| i.label == "screen"));
        let (_, at_rig) = choices(None, true, &all, &[]);
        let ids: Vec<&str> = at_rig.iter().filter_map(|c| if let Choice::Track(i) = c { Some(i.id.as_str()) } else { None }).collect();
        assert_eq!(ids, ["bells_air", "from_bells", "from_keys", "keys_tone"]);
        let (_, picked_track) = choices(Some("tone"), true, &all, &[]);
        assert!(picked_track.iter().all(|c| matches!(c, Choice::Node { .. } | Choice::Far { .. })), "a picked track adds nodes, not another level");
    }

    #[test]
    fn a_node_and_a_track_come_and_go_through_the_core() {
        let b = keys();
        let (next, words) = apply(&b, &Choice::Node { track: "tone".into(), kind: "lfo" }).expect("a node");
        assert_eq!(words, "tone:lfo added");
        let ports = wires::ports(&next.play(None, None).expect("plays")).expect("wires");
        assert_eq!(of_node(&ports, "tone_lfo"), Some(("tone".into(), "lfo".into())));
        assert_eq!(remove_node(&next, "tone", "lfo").expect("removed").0.instruments, b.instruments);
        let air = bells().instruments.into_iter().find(|i| i.id == "bells_air").expect("bells_air");
        let (with, _) = apply(&b, &Choice::Track(Box::new(air))).expect("a track");
        assert_eq!(with.rig.tracks.len(), 3);
        assert_eq!(remove_track(&with, "bells_air").expect("removed").0.rig, b.rig);
        assert!(apply(&b, &Choice::Far { track: "tone".into() }).is_err(), "a far node waits for its holder");
    }

    #[test]
    fn a_new_track_and_its_instrument_come_back_from_the_draft() {
        let b = keys();
        let air = bells().instruments.into_iter().find(|i| i.id == "bells_air").expect("bells_air");
        let (with, _) = apply(&b, &Choice::Track(Box::new(air))).expect("a track");
        let file = std::env::temp_dir().join(format!("deck-editor-add-{}", std::process::id())).join("rig.toml");
        wires::save_draft(&file, &b, &with, None).expect("written");
        let read = wires::load_draft(&file, &b);
        assert_eq!((&read.rig, &read.instruments), (&with.rig, &with.instruments));
        std::fs::remove_file(&file).ok();
    }

    /// the done-when: in the far-outlets fixture a far node added to the keys listens to the bells
    #[test]
    fn a_far_node_added_to_the_keys_listens_to_the_bells() {
        let (next, words) = far(&keys(), "tone", &Place::new("character", "bells"), &bells()).expect("added");
        assert_eq!(words, "tone:far listens to character:bells");
        let reach = deck_space::holders::reach_of(&Place::new("character", "keys"), &next.play(None, None).expect("plays"));
        assert!(reach.far.iter().any(|f| f.node == "tone_far" && f.holder() == Some(&Place::new("character", "bells"))), "{:?}", reach.far);
    }
}
