//! The Show workspace's node view: the selected row as deck-show's graph (nodes.rs there), laid out left → right or top →
//! bottom (the workspace's setting) by deck-kit's graph, its pins and wires typed by deck-kit's signal table. Zoom and
//! pan as the stage: the wheel zooms round the pointer, a middle drag or space + drag pans, F frames the selection (or
//! everything). A click selects a node (shift adds), Tab moves the focus as a browser does; selected nodes group
//! (ctrl+G or Group), a note joins the focused node; groups, notes and folds are the row's (deck-show canvas.rs). A drag
//! on the empty canvas selects by a box, a click on a wire pins its value (node_pick.rs). Pins are wired by dragging,
//! wires cut, a node dropped on a wire (node_wire.rs): the wire in the hand, its let-go and the carried node are the
//! canvas host's (deck-spores hand.rs, host.rs), the row only says what they change. The painting is node_paint.rs.
use super::node_drop;
use super::node_paint;
use super::node_wire::{self, Hands};
use super::roles::Typing;
use super::{Hit, Host};
use deck_kit::base::draw::DrawList;
use deck_kit::base::graph::Graph;
use deck_kit::base::text::Field;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::Rect;
use deck_show::weave::{self, Edit, GROUP};
use deck_spores::input::{Event, Gesture, Key as SporeKey};
use protocol::spore_network::{Canvas, Weave};
use winit::keyboard::{Key, NamedKey};

/// the settings' switches, the frames of the groups: the Spores widget's
pub use deck_spores::state::{Frames, Motion};

/// a press in the node view: the Spores widget's
pub use deck_spores::Hit as NodeHit;

/// the view's state: the Spores widget's (zoom and pan, selection, focus, what was drawn), the weave drawn last as the
/// canvas host reads it, and what the hand holds – the host's wire or carry, the row's cut stroke (node_wire.rs)
#[derive(Default)]
pub struct NodeView {
    pub state: deck_spores::State,
    pub hand: Hands,
    /// the row's graph and weave as drawn last, the one the host's hand reads its pins and threads from
    pub weave: Option<deck_spores::weave::Drawn>,
    /// one canvas rem in logical pixels as drawn last (the stored places are rems)
    pub unit: f32,
}

impl std::ops::Deref for NodeView {
    type Target = deck_spores::State;
    fn deref(&self) -> &deck_spores::State {
        &self.state
    }
}

impl std::ops::DerefMut for NodeView {
    fn deref_mut(&mut self) -> &mut deck_spores::State {
        &mut self.state
    }
}

impl Host {
    /// the view may take input: drawn in 2D with no sheet over it, or taken full
    pub(super) fn nodes_free(&self) -> bool {
        (self.two_d && self.sheet.is_none()) || self.show_panels.full.as_deref() == Some(super::author::NODES)
    }

    /// the wheel over the canvas: a notch (or a pinch) zooms round the pointer, a touchpad's two fingers pan
    pub fn nodes_wheel(&mut self, at: (f32, f32), delta: (f32, f32), fingers: bool, pinch: bool) -> bool {
        self.nodes_free() && self.nodes.handle(Event::Wheel { at, delta, fingers, pinch }).0
    }

    /// a press that pans (the middle button, or the left with space held) taken on the canvas
    pub fn nodes_grab(&mut self, x: f32, y: f32) -> bool {
        self.nodes_free() && self.nodes.handle(Event::Grab { at: (x, y) }).0
    }

    pub(super) fn nodes_drag(&mut self, x: f32, y: f32) {
        self.nodes.handle(Event::Drag { at: (x, y) });
        self.hand_move((x, y));
    }

    /// space over the canvas (nothing typed): a left drag pans while it is held
    pub fn nodes_space(&mut self, down: bool) -> bool {
        let (x, y) = self.cursor;
        if !down {
            return std::mem::take(&mut self.nodes.space);
        }
        let free = self.typing.is_none() && self.context.is_none() && self.flashing.is_none() && self.asking.is_none();
        let take = free && self.nodes_free() && self.nodes.over(x, y);
        self.nodes.handle(Event::Space(take)).0
    }

    pub(super) fn nodes_release(&mut self, library: &[deck_spores::registry::LibraryItem]) {
        self.nodes.handle(Event::Release);
        self.hand_release(library);
    }

    /// F over the canvas frames the selected nodes, or everything when none is
    pub(super) fn nodes_frame(&mut self) -> bool {
        self.nodes_free() && self.nodes.handle(Event::Key { key: SporeKey::Frame, at: self.cursor }).0
    }

    /// The view's keys while it is drawn and nothing is typed: Tab (shift: back) moves the focus through the nodes,
    /// Escape lets the selection go; over the canvas ctrl+G groups the selection. True = taken.
    pub(super) fn nodes_key(&mut self, key: &Key, ctrl: bool) -> bool {
        if !self.nodes.shown || !self.nodes_free() || self.typing.is_some() || self.context.is_some() {
            return false;
        }
        let key = match key {
            Key::Named(NamedKey::Tab) => SporeKey::Tab,
            Key::Named(NamedKey::Escape) => SporeKey::Escape,
            Key::Character(c) if ctrl && c.eq_ignore_ascii_case("g") => SporeKey::Group,
            _ => return false,
        };
        let (took, gesture) = self.nodes.handle(Event::Key { key, at: self.cursor });
        if let Some(g) = gesture {
            self.nodes_gesture(g);
        }
        took
    }

    pub(super) fn nodes_press(&mut self, hit: Hit) {
        if let Hit::Nodes(h) = hit {
            self.nodes_hit(h);
        }
    }

    fn nodes_hit(&mut self, h: NodeHit) {
        let (_, gesture) = self.nodes.handle(Event::Press { hit: h, at: self.cursor });
        if let Some(g) = gesture {
            self.nodes_gesture(g);
        }
    }

    /// what the widget hands back, done to the row: its canvas through the core, the hand, the typing
    fn nodes_gesture(&mut self, g: Gesture) {
        let c = self.shown().rows.get(self.row).map(|r| r.weave.canvas.clone()).unwrap_or_default();
        match g {
            Gesture::OpenEditor(_) | Gesture::Level(_) | Gesture::Enter(_) | Gesture::Follow(_) | Gesture::Set { .. } | Gesture::Text { .. } | Gesture::Fire { .. } | Gesture::Menu { .. } | Gesture::Unfold { .. } | Gesture::Refused(_) => {}
            Gesture::TakeSpore { id, from } => self.node_take(id, from),
            Gesture::TakePin(at) => self.pin_press(at),
            Gesture::Fold(node) => {
                self.edit_canvas(&Edit::Fold { node });
            }
            Gesture::Group(nodes) => {
                self.edit_canvas(&Edit::Group { nodes });
            }
            Gesture::Note(node) => {
                let author = self.api.who();
                if self.edit_canvas(&Edit::Note { node, author }) {
                    let id = self.shown().rows.get(self.row).and_then(|r| r.weave.canvas.notes.as_deref()).and_then(|n| n.last()).map(|x| x.id.clone());
                    self.typing = id.map(|id| (Typing::Note(id), Field::with("")));
                }
            }
            Gesture::RenameGroup(k) => {
                self.typing = c.groups.as_deref().and_then(|g| g.get(k)).map(|g| (Typing::NodeGroup(g.id.clone()), Field::with(&g.label)));
            }
            Gesture::RecolourGroup(k) => {
                if let Some(g) = c.groups.as_deref().and_then(|g| g.get(k)) {
                    self.edit_canvas(&Edit::GroupColour { group: g.id.clone() });
                }
            }
            Gesture::FoldGroup(k) => {
                if let Some(g) = c.groups.as_deref().and_then(|g| g.get(k)) {
                    self.edit_canvas(&Edit::Fold { node: format!("{GROUP}{}", g.id) });
                }
            }
            Gesture::EditNote(k) => {
                self.typing = c.notes.as_deref().and_then(|n| n.get(k)).map(|x| (Typing::Note(x.id.clone()), Field::with(&x.text)));
            }
        }
    }

    /// the canvas place under a screen point, in the rems the row's canvas stores
    pub(super) fn row_canvas_point(&self, x: f32, y: f32) -> protocol::spore_network::Point {
        let local = self.nodes.local(x, y);
        let world = self.nodes.view.to_world(local);
        let unit = if self.nodes.unit.is_finite() && self.nodes.unit > 0.0 { self.nodes.unit } else { 16.0 };
        protocol::spore_network::Point { x: f64::from(world.0 / unit), y: f64::from(world.1 / unit) }
    }

    /// One add row as the row edit the host applies: the same candidate and `SporeAddition` in as every canvas, one
    /// `Command::Add`-shaped op out (`rows::Edit::AddSpore`: spore, place, optional join). deck-show checks it.
    pub(super) fn row_spore_add(&self, candidate: &protocol::spore_checks::Candidate, addition: &protocol::spore_checks::SporeAddition, at: protocol::spore_network::Point) -> Result<deck_show::rows::Edit, String> {
        let show = self.shown();
        let Some(row) = show.rows.get(self.row).map(|r| r.id.clone()) else { return Err("no row selected".into()) };
        let projected = deck_show::weave::show_weave(show, self.row);
        let taken: Vec<String> = projected.spores.iter().map(|spore| spore.id.clone()).collect();
        let canvas = format!("show:{}/{}", show.id, row);
        let place = deck_spores::add::Place { canvas: &canvas, spore_ids: &taken };
        let landing = deck_spores::add::land(&place, candidate, at, addition.wire.clone());
        Ok(deck_show::rows::Edit::AddSpore { row, spore: landing.spore, at: landing.at, join: landing.join })
    }

    /// a blank place on the row canvas as drawn last, scanned on a grid across it (a check run's and a test's)
    pub(super) fn nodes_blank(&self) -> Option<(f32, f32)> {
        let c = self.nodes.canvas;
        (1..12).flat_map(|ix| (1..12).map(move |iy| (c.x + c.w * ix as f32 / 12.0, c.y + c.h * iy as f32 / 12.0)))
            .find(|at| matches!(self.hit(at.0, at.1), Some(Hit::Nodes(NodeHit::Canvas))))
    }

    /// a check run: `ids` selected as shift + clicks would, then F over the canvas frames them
    pub(super) fn script_nodes(&mut self, ids: &[String], frame: bool) {
        for id in ids {
            if let Some(i) = self.nodes.drawn.iter().position(|(x, _)| x == id) {
                self.press(Hit::Nodes(NodeHit::NodeAlso(i)));
            }
        }
        if frame {
            let c = self.nodes.canvas;
            self.cursor = (c.x + c.w * 0.5, c.y + c.h * 0.5);
            self.nodes_frame();
        }
    }

    /// an edit of the row's canvas (groups, notes, folds): through the core, refused in its words. True = done.
    pub(super) fn edit_canvas(&mut self, e: &Edit) -> bool {
        let Some(row) = self.shown().rows.get(self.row).map(|r| r.id.clone()) else { return false };
        match weave::edit(self.shown(), &row, e) {
            Ok(done) => {
                self.status = done.said;
                self.changed(done.show);
                true
            }
            Err(why) => {
                self.refuse(why);
                false
            }
        }
    }
}

/// The view in `a` (the panel's content): the Spores widget's head and canvas (deck-spores view.rs) over the row's
/// graph and the projector's weave `w` (#1206 unit 2: its levels, its canvas and the weave itself are the widget's
/// input), the show's hand and drops over it, a group's label while it is typed.
pub fn draw(d: &mut DrawList, t: &Tokens, host: &mut Host, (g, frames, w): (&Graph, &Frames, &Weave), a: Rect) {
    let (pad, small) = (t.size.pad, t.size.small);
    host.nodes.unit = t.size.rem(1.0);
    host.nodes.weave = Some(node_wire::drawn(g, frames, w));
    let head = t.size.row;
    for (r, hit) in deck_spores::view::head(d, t, &host.nodes, (g, &w.levels), a, host.cursor) {
        host.hits.push((r, Hit::Nodes(hit)));
    }
    let canvas = Rect { x: a.x, y: a.y + head, w: a.w, h: (a.h - head).max(0.0) };
    let empty = Canvas::default();
    let doc = w.canvas.as_ref().unwrap_or(&empty);
    let (typing, cursor, flow) = (host.typing.clone(), host.cursor, host.flow);
    let laid = deck_spores::view::lay(t, &mut host.nodes, (g, frames, doc, Some(w)), cursor, canvas);
    let (lifted, marked) = node_wire::marks(host);
    let editing = |id: &str| match &typing {
        Some((Typing::Note(x), field)) if x == id => Some(field.text.clone()),
        _ => None,
    };
    let runtime = host.nodes.weave.as_ref().and_then(|drawn| drawn.runtime);
    let lent = deck_spores::view::Lent { weave: Some(w), runtime, german: false, flow, lifted, marked: &marked, editing: &editing };
    let hits = deck_spores::view::paint(d, t, &mut host.nodes, (g, &laid, doc), lent, cursor);
    host.hits.extend(hits.into_iter().map(|(r, h)| (r, Hit::Nodes(h))));
    node_wire::draw(d, t, host, &laid.cam, canvas);
    node_drop::draw(d, t, host, canvas);
    d.clip(None);
    if let Some((Typing::NodeGroup(id), field)) = &typing {
        if let Some(f) = laid.frames.iter().find(|f| f.id == *id) {
            node_paint::typed_label(d, t, f, &field.text);
        }
    }
    if g.nodes.is_empty() {
        d.text(canvas.x + pad, canvas.y + pad, small, "No row selected: pick one in the rows band.", t.color.muted);
    }
}

#[cfg(test)]
mod tests {
    use super::super::author;
    use super::super::rows::tests::{host_with, H, W};
    use super::*;
    use deck_kit::base::draw::Prim;
    use deck_kit::base::graph::Direction;
    use deck_spores::{FADE_IN, FADE_OUT};
    use deck_kit::base::tokens::Theme;

    const TOY: &str = include_str!("../../../show/fixtures/top-toy.show.json");

    fn night() -> Tokens {
        Tokens::new(Theme::Night, 16.0)
    }

    fn frame(host: &mut Host) -> DrawList {
        let mut d = DrawList::new(0.6);
        host.hits.clear();
        author::draw(&mut d, &night(), host, W, H, (0.0, 0.0));
        d
    }

    fn toy() -> Host {
        let mut host = host_with(TOY);
        host.row = host.shown().rows.iter().position(|r| r.id == "yellowmouse-enters").unwrap();
        host
    }

    /// the screen rect of the drawn node `id`
    fn node_at(host: &Host, id: &str) -> Rect {
        let i = host.nodes.drawn.iter().position(|(x, _)| x == id).unwrap();
        host.hits.iter().find(|(_, h)| *h == Hit::Nodes(NodeHit::Node(i))).map(|(r, _)| *r).unwrap()
    }

    #[test]
    fn the_rows_nodes_show_with_typed_pins_and_wires() {
        let mut host = toy();
        host.nodes.motion.activity = false;
        let d = frame(&mut host);
        let texts = d.texts();
        for want in ["reader", "clock", "on event", "LR", "TB", "event", "address", "Note"] {
            assert!(texts.contains(&want), "{want}: {texts:?}");
        }
        assert!(texts.iter().any(|x| x.starts_with("this row")), "what the row sends");
        let event = night().color.signals.event;
        assert!(d.prims().iter().any(|p| matches!(p, Prim::Poly { n: 3, color, .. } if *color == event)), "an event's triangle pin");
        let wire = d.prims().iter().filter(|p| matches!(p, Prim::Segment { color, .. } if color[..3] == event[..3])).count();
        assert!(wire >= deck_kit::base::wire::SAMPLES, "event wires drawn: {wire}");
    }

    #[test]
    fn a_pinned_value_never_covers_a_node_left_to_right_or_top_to_bottom() {
        let mut host = toy();
        frame(&mut host);
        host.nodes.pinned = host.nodes.wire_keys.iter().flatten().cloned().collect();
        assert!(!host.nodes.pinned.is_empty(), "wires with values");
        for dir in [Direction::Lr, Direction::Tb] {
            host.press(Hit::Nodes(NodeHit::Flow(dir)));
            frame(&mut host);
            assert_eq!(host.nodes.direction, dir);
            assert_eq!(host.nodes.pin_tags.len(), host.nodes.pinned.len(), "{dir:?}: every pin drawn");
            for (_, tag) in &host.nodes.pin_tags {
                for id in host.nodes.drawn.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>() {
                    let card = node_at(&host, &id);
                    let over = tag.x < card.x + card.w && card.x < tag.x + tag.w && tag.y < card.y + card.h && card.y < tag.y + tag.h;
                    assert!(!over, "{dir:?}: a pin on {id}: {tag:?} {card:?}");
                }
            }
        }
    }

    #[test]
    fn the_direction_switches_and_frames_again() {
        let mut host = toy();
        frame(&mut host);
        let lr = host.nodes.bounds;
        assert!(host.hits.iter().any(|(r, h)| *h == Hit::Nodes(NodeHit::Flow(Direction::Tb)) && r.w > 0.0), "the TB pill");
        host.press(Hit::Nodes(NodeHit::Flow(Direction::Tb)));
        frame(&mut host);
        assert_eq!(host.nodes.direction, Direction::Tb);
        assert_ne!(host.nodes.bounds, lr, "laid out again");
    }

    #[test]
    fn the_wheel_zooms_round_the_pointer_and_a_drag_pans() {
        let mut host = toy();
        frame(&mut host);
        let c = host.nodes.canvas;
        let at = (c.x + c.w * 0.5, c.y + c.h * 0.5);
        let (z0, under) = (host.nodes.view.zoom, host.nodes.view.to_world(host.nodes.local(at.0, at.1)));
        assert!(host.nodes_wheel(at, (0.0, 2.0), false, false));
        assert!(host.nodes.view.zoom > z0);
        let back = host.nodes.view.to_screen(under);
        assert!((back.0 - (at.0 - c.x)).abs() < 1e-2 && (back.1 - (at.1 - c.y)).abs() < 1e-2, "the point stays under the pointer");
        assert!(!host.nodes_wheel((c.x - 50.0, c.y), (0.0, 1.0), false, false), "beside the canvas the wheel is not the view's");
        let pan = host.nodes.view.pan;
        assert!(host.nodes_grab(at.0, at.1));
        host.pointer(at.0 + 30.0, at.1 - 10.0);
        host.release();
        host.pointer(at.0 + 90.0, at.1);
        assert_eq!(host.nodes.view.pan, (pan.0 + 30.0, pan.1 - 10.0), "panned while held, not after");
        host.cursor = at;
        assert!(host.nodes_frame());
        assert!(host.nodes.view.zoom <= deck_kit::base::canvas::FRAME_MAX);
    }

    #[test]
    fn a_click_selects_shift_adds_tab_moves_the_focus_and_f_frames_the_selection() {
        let mut host = toy();
        frame(&mut host);
        let r = node_at(&host, "reader");
        host.press(Hit::Nodes(NodeHit::Node(host.nodes.drawn.iter().position(|(x, _)| x == "reader").unwrap())));
        assert_eq!(host.nodes.selected, ["reader"]);
        assert!(host.nodes.flashing("reader").is_some(), "the focus flashes");
        let clock = host.nodes.drawn.iter().position(|(x, _)| x == "clock").unwrap();
        host.press(Hit::Nodes(NodeHit::Node(clock)).with_shift());
        assert_eq!(host.nodes.selected, ["reader", "clock"]);
        host.cursor = (r.x + 2.0, r.y + 2.0);
        let all = host.nodes.view;
        assert!(host.nodes_frame());
        assert!(host.nodes.view.zoom >= all.zoom, "framed on the two: closer");
        // Tab goes on from the focus in reading order, shift + Tab back
        let order: Vec<String> = host.nodes.order.iter().map(|&i| host.nodes.drawn[i].0.clone()).collect();
        let at = order.iter().position(|x| x == "clock").unwrap();
        assert!(host.key(&Key::Named(NamedKey::Tab), false));
        assert_eq!(host.nodes.focus.as_deref(), Some(order[(at + 1) % order.len()].as_str()));
        assert_eq!(host.nodes.selected.len(), 1);
        host.nodes.shift = true;
        host.key(&Key::Named(NamedKey::Tab), false);
        assert_eq!(host.nodes.focus.as_deref(), Some("clock"));
        assert!(host.key(&Key::Named(NamedKey::Escape), false));
        assert!(host.nodes.selected.is_empty());
    }

    #[test]
    fn a_node_folds_by_hand_and_the_row_keeps_it() {
        let mut host = toy();
        frame(&mut host);
        let i = host.nodes.drawn.iter().position(|(x, _)| x == "reader").unwrap();
        let before = host.nodes.drawn[i].1;
        assert!(host.hits.iter().any(|(_, h)| *h == Hit::Nodes(NodeHit::Fold(i))), "a fold on the node");
        host.press(Hit::Nodes(NodeHit::Fold(i)));
        assert_eq!(host.shown().rows[host.row].weave.canvas.folded.as_ref().unwrap().get("reader"), Some(&true));
        frame(&mut host);
        let after = host.nodes.drawn.iter().find(|(x, _)| x == "reader").unwrap().1;
        assert!(after.h < before.h, "a pill now");
    }

    #[test]
    fn selected_nodes_group_into_a_dotted_frame_that_folds_to_a_pill() {
        let mut host = toy();
        frame(&mut host);
        for id in ["reader", "clock"] {
            let i = host.nodes.drawn.iter().position(|(x, _)| x == id).unwrap();
            host.press(Hit::Nodes(NodeHit::Node(i)).with_shift());
        }
        let n = host.nodes.drawn.len();
        host.cursor = (host.nodes.canvas.x + 5.0, host.nodes.canvas.y + 5.0);
        assert!(host.key(&Key::Character("g".into()), true), "ctrl+G over the canvas groups the selection");
        let grp = host.shown().rows[host.row].weave.canvas.groups.as_ref().unwrap()[0].clone();
        assert_eq!(grp.spores, ["reader", "clock"]);
        let d = frame(&mut host);
        let colour = deck_kit::editor::colour::rgba(deck_kit::editor::colour::rgb(grp.colour.as_deref().unwrap()).unwrap(), 1.0);
        let dots = d.prims().iter().filter(|p| matches!(p, Prim::Rect { color, w, .. } if color[..3] == colour[..3] && *w < 4.0)).count();
        assert!(dots > 20, "the group's ground: dots in its colour, {dots}");
        assert!(d.texts().contains(&grp.label.as_str()));
        let fold = host.hits.iter().find(|(_, h)| *h == Hit::Nodes(NodeHit::GroupFold(0))).map(|(_, h)| *h).expect("the group's fold");
        host.press(fold);
        frame(&mut host);
        assert_eq!(host.nodes.drawn.len(), n - 1, "two nodes, one pill");
        assert!(host.nodes.drawn.iter().any(|(x, _)| *x == format!("{GROUP}{}", grp.id)));
    }

    #[test]
    fn a_note_is_written_beside_the_focused_node_with_its_author() {
        let mut host = toy();
        frame(&mut host);
        let i = host.nodes.drawn.iter().position(|(x, _)| x == "row").unwrap();
        host.press(Hit::Nodes(NodeHit::Node(i)));
        host.press(Hit::Nodes(NodeHit::Note));
        assert!(matches!(&host.typing, Some((Typing::Note(_), _))), "the note opens for typing");
        for c in ["l", "o", "u", "d"] {
            host.key(&Key::Character(c.into()), false);
        }
        host.key(&Key::Named(NamedKey::Enter), false);
        let note = host.shown().rows[host.row].weave.canvas.notes.as_ref().unwrap()[0].clone();
        assert_eq!((note.text.as_str(), note.near.as_deref()), ("loud", Some("row")));
        let d = frame(&mut host);
        assert!(d.texts().contains(&"loud"));
        assert!(host.hits.iter().any(|(_, h)| *h == Hit::Nodes(NodeHit::NoteText(0))));
    }

    /// #1208 U1: the blank row canvas's right click opens the shared add offer; entering By hand makes the row's one
    /// stored spore through the host's `SporeAddition` → `rows::Edit::AddSpore` path
    #[test]
    fn the_blank_row_canvas_adds_a_by_hand_spore() {
        let mut host = toy();
        frame(&mut host);
        let (x, y) = host.nodes_blank().expect("a blank place on the row canvas");
        assert!(host.context(x, y), "the right click opens the row's add offer");
        let lines = host.context_lines();
        assert!(lines.iter().any(|line| line == "By hand"), "{lines:?}");
        host.context_key(&Key::Named(NamedKey::Enter));
        let row = &host.shown().rows[host.row];
        let added = row.weave.spores.iter().find(|spore| spore.kind == "event:hand").expect("the stored By hand spore");
        assert_eq!(added.id, "by-hand");
        assert!(row.weave.canvas.placed.as_ref().is_some_and(|placed| placed.contains_key("by-hand")), "its canvas place is stored");
        let weave = deck_show::weave::show_weave(host.shown(), host.row);
        let projected = weave.spores.iter().find(|spore| spore.id == "by-hand").expect("the add projected");
        assert!(projected.home.is_some(), "the projection names its home in the row document");
    }

    #[test]
    fn hovering_a_node_reveals_the_grid_in_its_colour() {
        let mut host = toy();
        let d = frame(&mut host);
        let event = night().color.signals.event;
        let small = |d: &DrawList| d.prims().iter().filter(|p| matches!(p, Prim::Rect { color, w, .. } if color[..3] == event[..3] && *w < 4.0)).count();
        let before = small(&d);
        let r = node_at(&host, "row");
        host.cursor = (r.x + r.w * 0.5, r.y + r.h * 0.5);
        host.nodes.secs = 10.0;
        frame(&mut host);
        assert_eq!(host.nodes.hover.as_deref(), Some("node:row"));
        host.nodes.secs = 10.0 + FADE_IN;
        let dots = small(&frame(&mut host));
        assert!(dots > before + 10, "the latent grid round the row: {dots}");
        host.nodes.motion.reveal = false;
        frame(&mut host);
        host.nodes.secs += FADE_OUT * 2.0;
        assert_eq!(small(&frame(&mut host)), before, "switched off: it fades and no reveal stays");
    }
}
