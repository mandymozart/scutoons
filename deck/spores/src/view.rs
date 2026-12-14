//! The widget on screen: its head (the direction, Fit, Group and Note, the zoom, the legend of the signals shown), then
//! the canvas in two phases – `lay` (the layout, the framing, what the pointer is on, where spores, ports and threads
//! are) and `paint` (frames, reveals, threads, cards, notes, values, the box), which returns what can be pressed. A host
//! draws its own overlays (a wire in the hand, a drop) between `paint` and clearing the clip.
use crate::card::FaceRow;
use crate::focus;
use crate::paint::{self, Cam, Frame};
use crate::pick;
use crate::state::{At, Frames};
use crate::weave::{self, BorderRow};
use crate::{Hit, State};
use deck_kit::base::canvas::to_line;
use deck_kit::base::draw::DrawList;
use deck_kit::base::graph::{self, Direction, Graph, Metrics, Placed};
use deck_kit::base::signal::{Signal, SignalTable};
use deck_kit::base::tokens::Tokens;
use deck_kit::base::wire::Wire;
use deck_kit::editor::colour;
use deck_kit::editor::controls::{self, Rect};
use protocol::spore_network::{Canvas, Direction as Side, Level, Point, Weave};

/// The head in `a` (its height is the row's): the direction, Fit, Group (with a selection) and Note, the zoom and the
/// signals the graph shows. What can be pressed.
pub fn head(d: &mut DrawList, t: &Tokens, s: &State, (g, levels): (&Graph, &[Level]), a: Rect, pointer: (f32, f32)) -> Vec<(Rect, Hit)> {
    let (hits, x) = head_controls(d, t, s, levels, a, pointer);
    legend(d, t, g, a, x);
    hits
}

/// The head's controls and the zoom, without the legend: what can be pressed and where they end, for a host that puts
/// words of its own into the head and gives the `legend` what is left.
pub fn head_controls(d: &mut DrawList, t: &Tokens, s: &State, levels: &[Level], a: Rect, pointer: (f32, f32)) -> (Vec<(Rect, Hit)>, f32) {
    let (pad, small) = (t.size.pad, t.size.small);
    let head = t.size.row;
    let mut hits = Vec::new();
    let before = d.current_clip();
    d.clip(Some(a));
    let y = a.y + 2.0;
    let h = head - 8.0;
    let mut x = a.x;
    for (i, level) in levels.iter().enumerate() {
        if i > 0 {
            x += d.sans(x, y + (h - small * 1.25) * 0.5, small, "›", t.color.muted);
        }
        let r = Rect { x, y, w: d.sans_width(small, &level.label) + 2.0 * pad, h };
        let active = i + 1 == levels.len();
        let state = if r.has(pointer.0, pointer.1) { "hover" } else if active { "on" } else { "rest" };
        controls::tab_frame(d, t, r, h * 0.5, state);
        d.sans(x + pad, y + (h - small * 1.25) * 0.5, small, &level.label, if active { t.color.text } else { t.color.muted });
        if r.x < a.x + a.w {
            hits.push((Rect { w: r.w.min(a.x + a.w - r.x), ..r }, Hit::Level(i)));
        }
        x += r.w;
    }
    if !levels.is_empty() {
        x += pad;
    }
    let dir = s.direction;
    let names = [Direction::Lr.word(), Direction::Tb.word()];
    let pills = controls::segments(d, t, (x, y, h), &names, if dir == Direction::Lr { 0 } else { 1 }, (f32::MIN, f32::MIN));
    for (r, dir) in pills.iter().zip([Direction::Lr, Direction::Tb]) {
        hits.push((*r, Hit::Flow(dir)));
    }
    let mut x = pills.last().map_or(x, |r| r.x + r.w) + pad;
    let mut buttons: Vec<(&str, Hit)> = vec![("Fit", Hit::Fit)];
    if !s.selected.is_empty() {
        buttons.push(("Group", Hit::Group));
    }
    buttons.push(("Note", Hit::Note));
    for (word, hit) in buttons {
        let r = controls::pills(d, t, x, a.y + 2.0, head - 8.0, &[word], usize::MAX)[0];
        hits.push((r, hit));
        x = r.x + r.w + pad * 0.5;
    }
    x += pad * 0.5;
    x += d.text(x, a.y + (head - small * 1.25) * 0.5 - 2.0, small, &format!("{:.0} %", s.view.zoom * 100.0), t.color.muted) + 2.0 * pad;
    d.clip(before);
    (hits, x)
}

/// The signals the graph shows, from `x` on in the head `a`: as many as have room.
pub fn legend(d: &mut DrawList, t: &Tokens, g: &Graph, a: Rect, mut x: f32) {
    let (pad, small, head) = (t.size.pad, t.size.small, t.size.row);
    let before = d.current_clip();
    d.clip(Some(a));
    let mut used: Vec<Signal> = g.nodes.iter().flat_map(|n| n.ins.iter().chain(&n.outs)).map(|p| p.signal).collect();
    // the table's order (the contract's enum derives no Ord): every signal by its place in ALL
    used.sort_by_key(|s| Signal::ALL.iter().position(|a| a == s).unwrap_or(usize::MAX));
    used.dedup();
    let r = small * 0.45;
    for sig in used {
        let w = d.advance(small) * sig.word().chars().count() as f32;
        if x + 3.0 * r + w > a.x + a.w {
            break;
        }
        d.pin((x + r, a.y + head * 0.5 - 2.0), r, (sig.shape(), (1.0, 0.0)), t.color.signals.of(sig), t.color.surface);
        x += 2.0 * r + pad * 0.5;
        x += d.text(x, a.y + (head - small * 1.25) * 0.5 - 2.0, small, sig.word(), t.color.muted) + pad * 1.5;
    }
    d.clip(before);
}

/// where the ports of the open spores are pressed on screen (`reach` round each), those on the canvas only
pub fn pins(g: &Graph, placed: &[Placed], cam: &Cam, canvas: Rect, reach: f32) -> Vec<(At, Rect)> {
    let mut out = Vec::new();
    for (i, (_, p)) in g.nodes.iter().zip(placed).enumerate().filter(|(_, (n, _))| !n.collapsed) {
        for (spots, outlet) in [(&p.ins, false), (&p.outs, true)] {
            for (k, q) in spots.iter().enumerate() {
                let q = cam.s(*q);
                if canvas.has(q.0, q.1) {
                    out.push(((i, outlet, k), Rect { x: q.0 - reach, y: q.1 - reach, w: 2.0 * reach, h: 2.0 * reach }));
                }
            }
        }
    }
    out
}

/// what `lay` worked out for `paint` (and a host's overlays): the canvas on screen, where the spores are, the camera, the
/// open groups' frames, the threads on screen
pub struct Border {
    pub side: Side,
    pub rect: Rect,
    pub rows: Vec<BorderRow>,
    pub row_height: f32,
    pub head_height: f32,
}

fn borders(w: Option<&Weave>, bounds: Rect, metrics: &Metrics) -> Vec<Border> {
    let Some(w) = w else { return Vec::new() };
    let (inlets, outlets): (Vec<_>, Vec<_>) = weave::border_rows(w).into_iter().partition(|row| row.side == Side::In);
    let row_height = metrics.line * 1.5;
    [(Side::In, inlets), (Side::Out, outlets)].into_iter().filter_map(|(side, rows)| {
        if rows.is_empty() {
            return None;
        }
        let w = metrics.width;
        let h = metrics.head + row_height * rows.len() as f32;
        let x = match side {
            Side::In => bounds.x - metrics.gap - w,
            Side::Out => bounds.x + bounds.w + metrics.gap,
        };
        let y = bounds.y + (bounds.h - h) * 0.5;
        Some(Border { side, rect: Rect { x, y, w, h }, rows, row_height, head_height: metrics.head })
    }).collect()
}

pub fn border_pin(border: &Border, i: usize) -> (f32, f32) {
    let r = border.rect;
    let x = if border.side == Side::In { r.x + r.w } else { r.x };
    (x, r.y + border.head_height + (i as f32 + 0.5) * border.row_height)
}

fn move_card(card: &mut Placed, x: f32, y: f32) {
    let (dx, dy) = (x - card.rect.x, y - card.rect.y);
    card.rect.x = x;
    card.rect.y = y;
    for pin in card.ins.iter_mut().chain(&mut card.outs) {
        pin.0 += dx;
        pin.1 += dy;
    }
}

fn layout_positions(frames: &Frames, doc: &Canvas, g: &Graph, placed: &mut [Placed], state: &mut State, unit: f32) {
    let groups = doc.groups.as_deref().unwrap_or_default();
    let inside: Vec<_> = frames.iter().filter(|(k, members)| !members.is_empty() &&
        groups.get(*k).is_some_and(|group| group.id.starts_with(weave::UNFOLDED))).collect();
    let members: std::collections::HashSet<_> = inside.iter().flat_map(|(_, members)| members.iter().copied()).collect();
    let stored = |id: &str| doc.placed.as_ref().and_then(|points| points.get(id))
        .filter(|point| [point.x, point.y].into_iter().all(|value| (value as f32 * unit).is_finite()));
    state.inside_positions.clear();
    for (i, card) in placed.iter_mut().enumerate().filter(|(i, _)| !members.contains(i)) {
        if let Some(point) = stored(&g.nodes[i].id) {
            move_card(card, point.x as f32 * unit, point.y as f32 * unit);
        }
    }
    let outer = graph::bounds_of(placed.iter().enumerate().filter(|(i, _)| !members.contains(i)).map(|(_, p)| p.rect));
    let mut below = outer.y + outer.h + 4.0 * unit;
    for (_, members) in inside {
        let mut x = 0.0;
        for &i in members {
            let id = &g.nodes[i].id;
            let preview = state.moving_inside.as_ref().filter(|(moving, _)| moving == id).map(|(_, point)| point);
            let point = preview.or_else(|| stored(id)).cloned().unwrap_or(Point { x: f64::from(x / unit), y: 0.0 });
            move_card(&mut placed[i], point.x as f32 * unit, point.y as f32 * unit);
            state.inside_positions.insert(id.clone(), point);
            x += placed[i].rect.w + 2.0 * unit;
        }
        let frame = paint::frame_rect(members, placed, unit);
        let dy = below - frame.y.min(0.0);
        for &i in members {
            let rect = placed[i].rect;
            move_card(&mut placed[i], rect.x + outer.x, rect.y + dy);
        }
        below = frame.y + frame.h + dy + 2.0 * unit;
    }
}

/// Find room for a newly placed card using the same rectangles the canvas draws.
pub fn vacant_position(drawn: &weave::Drawn, state: &State, id: &str) -> Option<Point> {
    let index = drawn.graph.node(id)?;
    let tokens = Tokens::default();
    let unit = tokens.size.rem(1.0);
    let mut state = state.clone();
    let canvas = state.canvas;
    let default_doc = Canvas::default();
    let doc = drawn.weave.canvas.as_ref().unwrap_or(&default_doc);
    let laid = lay(&tokens, &mut state, (&drawn.graph, &drawn.frames, doc, Some(&drawn.weave)), (-1.0, -1.0), canvas);
    let mut card = laid.placed[index].rect;
    let spacing = Metrics::of(unit).spacing;
    while let Some(right) = laid.placed.iter().enumerate().filter_map(|(i, occupied)| {
        let other = occupied.rect;
        let right = other.x + other.w + spacing;
        (i != index && card.x < right && other.x < card.x + card.w + spacing
            && card.y < other.y + other.h + spacing && other.y < card.y + card.h + spacing)
            .then_some(right)
    }).max_by(f32::total_cmp) {
        card.x = right;
    }
    Some(Point { x: f64::from(card.x / unit), y: f64::from(card.y / unit) })
}

pub struct Laid<'a> {
    pub canvas: Rect,
    pub placed: Vec<Placed>,
    pub cam: Cam,
    pub frames: Vec<Frame>,
    pub wires: Vec<(usize, Wire)>,
    pub borders: Vec<Border>,
    pub hidden_counts: Vec<usize>,
    pub faces: Vec<Vec<FaceRow<'a>>>,
    pub problems: Vec<Vec<&'a protocol::spore_network::Problem>>,
    /// a condition spore's expression, in the graph's order (#1199)
    pub expressions: Vec<Option<&'a str>>,
    broken: Vec<bool>,
}

/// The canvas in `canvas` laid out: the graph's layout in the view's direction, framed while it was not zoomed or panned
/// by hand, the reveals following what the pointer (`cursor`) is on, and the state's record of what is where.
pub fn lay<'a>(t: &Tokens, s: &mut State, (g, frames, doc, weave): (&Graph, &Frames, &Canvas, Option<&'a Weave>), cursor: (f32, f32), canvas: Rect) -> Laid<'a> {
    let unit = t.size.rem(1.0);
    let dir = s.direction;
    let metrics = Metrics { preview: if s.motion.previews { 5.0 * unit } else { 0.0 }, ..Metrics::of(unit) };
    let hidden_counts: Vec<_> = g.nodes.iter().map(|node| {
        weave.and_then(|w| w.spores.iter().find(|s| s.id == node.id).map(|s| weave::hidden_count(w, s))).unwrap_or(0)
    }).collect();
    let faces: Vec<Vec<_>> = g.nodes.iter().map(|node| {
        let Some((w, spore)) = weave.and_then(|w| w.spores.iter().find(|spore| spore.id == node.id).map(|spore| (w, spore))) else { return Vec::new() };
        let Some(interface) = spore.interface.as_ref() else { return Vec::new() };
        let pin = |item: &protocol::spore_network::InterfaceItem| {
            weave::visible_ports(w, spore, s.opened_ports.contains(&spore.id))
                .filter(|port| port.dir == item.dir).position(|port| port.id == item.id).map(|i| (item.dir, i))
        };
        if let Some(rows) = spore.faces.as_ref().and_then(|face| face.spore.as_ref()) {
            return rows.iter().filter_map(|entry| {
                let (item_index, item) = interface.items.iter().enumerate().find(|(_, item)| item.id == entry.item)?;
                Some(FaceRow { item, item_index, control: entry.control, pin: if entry.port { pin(item) } else { None }, text_edit: crate::weave::look_text(spore, item) })
            }).collect();
        }
        interface.items.iter().enumerate().filter_map(|(item_index, item)| {
            let pin = pin(item)?;
            Some(FaceRow { item, item_index, control: weave::default_control(item), pin: Some(pin), text_edit: crate::weave::look_text(spore, item) })
        }).collect()
    }).collect();
    let problems: Vec<Vec<_>> = g.nodes.iter().map(|node| {
        weave.into_iter().flat_map(|w| &w.problems).filter(|problem| problem.at == node.id).collect()
    }).collect();
    let expressions: Vec<Option<&str>> = g.nodes.iter().map(|node| {
        let spore = weave?.spores.iter().find(|spore| spore.id == node.id)?;
        crate::builtin::condition_text(spore).filter(|_| !node.collapsed)
    }).collect();
    let footers: Vec<_> = g.nodes.iter().zip(&faces).zip(&hidden_counts).map(|((node, face), count)| {
        let footer = if *count > 0 { 2.0 * unit } else { 0.0 };
        let card_rows = face.len();
        let unmatched = |dir, count| (0..count).filter(|&i| !face.iter().any(|r| r.pin == Some((dir, i)))).count();
        let additional = if dir == Direction::Lr {
            let unlisted = unmatched(Side::In, node.ins.len()).max(unmatched(Side::Out, node.outs.len()));
            (card_rows + unlisted).saturating_sub(node.ins.len().max(node.outs.len()))
        } else { card_rows };
        footer + (additional as f32 * metrics.line / unit).ceil() * unit
    }).zip(&problems).zip(&expressions).map(|((footer, problems), expression)| {
        footer + (problems.len() + usize::from(expression.is_some())) as f32 * 2.0 * unit
    }).collect();
    let mut placed = crate::results::projection::layout(g, dir, &metrics, &footers, doc);
    if dir == Direction::Lr {
        for ((p, face), node) in placed.iter_mut().zip(&faces).zip(&g.nodes) {
            if node.collapsed || face.is_empty() { continue; }
            for (side, pins) in [(Side::In, &mut p.ins), (Side::Out, &mut p.outs)] {
                let mut extra = face.len();
                for (i, pin) in pins.iter_mut().enumerate() {
                    let row = face.iter().position(|r| r.pin == Some((side, i))).unwrap_or_else(|| {
                        let row = extra;
                        extra += 1;
                        row
                    });
                    pin.1 = p.rect.y + metrics.head + (row as f32 + 0.7) * metrics.line;
                }
            }
        }
    }
    layout_positions(frames, doc, g, &mut placed, s, unit);
    s.shown = true;
    s.canvas = canvas;
    let bounds = graph::bounds(&placed);
    let borders = borders(weave, bounds, &metrics);
    let frame_bounds = frames.iter().filter_map(|(k, members)| {
        let group = doc.groups.as_ref()?.get(*k)?;
        group.id.starts_with(weave::UNFOLDED).then(|| paint::frame_rect(members, &placed, unit))
    });
    s.bounds = graph::bounds_of(std::iter::once(bounds).chain(frame_bounds).chain(borders.iter().map(|border| border.rect)));
    s.drawn = g.nodes.iter().zip(&placed).map(|(x, p)| (x.id.clone(), p.rect)).collect();
    s.order = graph::order(&placed, dir);
    s.tones = g.nodes.iter().map(focus::tone).collect();
    s.wanted = g.nodes.iter().filter_map(|x| x.picture.clone()).collect();
    let size = (canvas.w, canvas.h);
    let extent = (s.bounds.w, s.bounds.h);
    let new_dir = s.framed.map(|f| f.0) != Some(dir);
    if new_dir || (s.framed != Some((dir, size, extent)) && !s.touched) {
        s.frame();
        s.framed = Some((dir, size, extent));
        s.touched &= !new_dir;
        if let Some(z) = s.zoom_once {
            s.view.zoom_to((canvas.w * 0.5, canvas.h * 0.5), z);
        }
    }
    let cam = Cam { at: (canvas.x, canvas.y), view: s.view, unit, dir };
    let frames: Vec<Frame> = frames.iter().filter_map(|(k, members)| paint::frame_of(doc, *k, members, g, &placed, &cam)).collect();
    let wires = paint::wires(g, &placed, &cam);
    let broken = weave.map_or_else(Vec::new, |w| {
        use protocol::spore_checks::{check_pair, socket, WireRefusal};
        let at = |pin| {
            let (spore, port) = weave::pin_port(w, g, &s.opened_ports, pin).ok_or(WireRefusal::MissingPort)?;
            socket(spore, &port.id, port.dir)
        };
        g.links.iter().map(|link| {
            at((link.from.0, true, link.from.1))
                .and_then(|output| check_pair(output, at((link.to.0, false, link.to.1))?))
                .is_err()
        }).collect()
    });
    s.graph = g.clone();
    s.wires.clone_from(&wires);
    s.pins = pins(g, &placed, &cam, canvas, (t.size.rem(0.64) * cam.view.zoom).max(8.0));
    s.wire_keys = (0..g.links.len()).map(|i| pick::wire_key(g, i)).collect();
    s.wire_mids = vec![None; g.links.len()];
    for (i, w) in &wires {
        s.wire_mids[*i] = Some(w.at(0.5));
    }
    // what the pointer is on: a spore, else a thread, else a group's frame
    let hover = s
        .over(cursor.0, cursor.1)
        .then(|| {
            let node = placed.iter().zip(&g.nodes).rev().find(|(p, _)| cam.rect(p.rect).has(cursor.0, cursor.1)).map(|(_, x)| (format!("node:{}", x.id), paint::main_colour(t, x)));
            let wire = || wires.iter().find(|(_, w)| to_line(&w.points(), cursor) < 5.0).map(|(i, _)| (format!("wire:{i}"), t.color.signals.of(g.links[*i].signal)));
            let group = || frames.iter().find(|f| f.rect.has(cursor.0, cursor.1)).map(|f| (format!("group:{}", f.id), f.colour));
            node.or_else(wire).or_else(group)
        })
        .flatten();
    s.hover = hover.as_ref().map(|(k, _)| k.clone());
    let world = cam.view.to_world((cursor.0 - canvas.x, cursor.1 - canvas.y));
    s.blob = Some(s.blob.map_or(world, |b| (b.0 + (world.0 - b.0) * 0.12, b.1 + (world.1 - b.1) * 0.12)));
    let (on, now) = (s.motion.reveal, s.secs);
    paint::follow(&mut s.reveals, hover.filter(|_| on), now);
    Laid { canvas, placed, cam, frames, wires, borders, hidden_counts, faces, problems, expressions, broken }
}

/// what the host lends a frame of `paint`: the flowing beads' clock (none: still), the thread its hand lifted (not
/// drawn) and those it marks as the wires of a loop that would close (#1197), the text of a note being typed
pub struct Lent<'a> {
    pub weave: Option<&'a Weave>,
    pub runtime: Option<protocol::spore_network::Driver>,
    pub german: bool,
    pub flow: Option<f32>,
    pub lifted: Option<usize>,
    pub marked: &'a [usize],
    pub editing: &'a dyn Fn(&str) -> Option<String>,
}

pub fn paint_hand(
    d: &mut DrawList, t: &Tokens, cam: &Cam, state: &State,
    hand: crate::hand::Hand, preview: Option<&crate::hand::WirePreview>, cursor: (f32, f32),
) {
    let zoom = cam.view.zoom;
    let ink = t.color.signals.of(hand.signal);
    let radius = t.size.rem(0.32) * zoom;
    for (pin, r) in &state.pins {
        let mid = (r.x + r.w * 0.5, r.y + r.h * 0.5);
        if *pin == hand.from {
            let step = cam.unit * zoom;
            let wire = if cam.dir == Direction::Lr { Wire::hang(mid, cursor, step) } else { Wire::drop(mid, cursor, step) };
            d.wire(&wire, 1.6 * zoom * hand.signal.weight(), ink, &[]);
        } else if preview.is_some_and(|preview| preview.allows(*pin)) {
            d.disc(mid.0, mid.1, radius * 2.2, paint::faded(ink, 0.25));
            d.ring(mid.0, mid.1, radius * 1.7, paint::faded(ink, 0.9));
        }
    }
}

pub fn paint_border_targets(
    d: &mut DrawList, t: &Tokens, laid: &Laid<'_>, allows: impl Fn(usize) -> bool,
) {
    for border in &laid.borders {
        for (i, row) in border.rows.iter().enumerate().filter(|(_, row)| allows(row.stub)) {
            let at = laid.cam.s(border_pin(border, i));
            let ink = t.color.signals.of(row.signal);
            let radius = t.size.rem(0.64) * laid.cam.view.zoom;
            d.ring(at.0, at.1, radius, paint::faded(ink, 0.9));
        }
    }
}

/// The canvas painted as `lay` left it: the line under the head, the groups' grounds, the reveals, the threads, the
/// cards, the groups' labels, the notes, the pinned values, a hovered thread's value, the box. The clip stays on the
/// canvas for the host's overlays (it clears it). What can be pressed, the canvas first.
pub fn paint(d: &mut DrawList, t: &Tokens, s: &mut State, (g, laid, doc): (&Graph, &Laid<'_>, &Canvas), lent: Lent<'_>, cursor: (f32, f32)) -> Vec<(Rect, Hit)> {
    let Laid { canvas, placed, cam, frames, wires, borders, hidden_counts, faces, problems, expressions, broken } = laid;
    s.expressions.clear();
    let canvas = *canvas;
    let mut hits = vec![(canvas, Hit::Canvas)];
    d.rect(canvas.x, canvas.y, canvas.w, 1.0, t.color.line);
    d.clip(Some(canvas));
    paint::field(d, t, cam, canvas);
    for f in frames {
        paint::ground(d, t, f, cam, canvas, s.hover.as_deref().and_then(|h| h.strip_prefix("group:")) == Some(f.id.as_str()));
    }
    for r in &s.reveals {
        paint::reveal(d, r, (&*s, cam, canvas), (frames, wires, g, placed));
    }
    let pinned = |i: usize| s.wire_keys.get(i).cloned().flatten().is_some_and(|k| s.pinned.contains(&k));
    for (i, w) in wires.iter().filter(|(i, _)| Some(*i) != lent.lifted) {
        let l = &g.links[*i];
        let lit = s.hover.as_deref() == Some(&format!("wire:{i}")) || pinned(*i);
        if broken.get(*i) == Some(&true) {
            paint::broken_wire(d, t, cam, l, w);
        } else if lent.marked.contains(i) {
            // a loop that would close through it: the warning's marker where the event would come back
            paint::looped(d, t, cam, l, w);
        } else if g.nodes[l.from.0].far && g.nodes[l.from.0].kind == "event" && l.signal == Signal::Event {
            for pair in w.points().windows(2).step_by(2) {
                d.segment(pair[0], pair[1], cam.view.zoom * l.signal.weight() * if lit { 2.4 } else { 1.4 }, t.color.signals.of(l.signal));
            }
        } else {
            paint::wire(d, t, (l, w), (cam, s.motion.activity, lent.flow), lit);
        }
    }
    for border in borders {
        let inlet = border.side == Side::In;
        for (i, row) in border.rows.iter().enumerate() {
            let local = (|| {
                let w = lent.weave?;
                let local = row.local.as_ref()?;
                let spore = w.spores.iter().find(|s| s.id == local.spore)?;
                let node = g.node(&local.spore)?;
                let ports = weave::visible_ports(w, spore, s.opened_ports.contains(&spore.id));
                let index = ports.filter(|p| p.dir == row.side).position(|p| p.id == local.port)?;
                let spots = if inlet { &placed[node].ins } else { &placed[node].outs };
                spots.get(index).map(|p| cam.s(*p))
            })();
            if let Some(local) = local {
                let pin = cam.s(border_pin(border, i));
                let (from, to) = if inlet { (pin, local) } else { (local, pin) };
                let wire = Wire::hang(from, to, cam.unit * cam.view.zoom);
                let link = graph::Link::new((0, 0), (0, 0), row.signal);
                paint::wire(d, t, (&link, &wire), (cam, false, None), false);
            }
        }
    }
    let groups = doc.groups.as_deref().unwrap_or_default();
    for (i, (node, p)) in g.nodes.iter().zip(placed).enumerate() {
        let tint = node.id.strip_prefix(graph::PILL).and_then(|id| groups.iter().find(|grp| grp.id == id)).and_then(|grp| grp.colour.as_deref().and_then(colour::rgb));
        let spore = lent.weave.and_then(|w| w.spores.iter().find(|spore| spore.id == node.id));
        // the … only where the host draws the menu it opens
        let enterable = s.menus && spore.is_some_and(|spore| spore.enter.is_some());
        let openable = spore.is_some_and(|spore| spore.can_open_editor == Some(true));
        let has_footer = hidden_counts[i] > 0 && !node.collapsed;
        let playable = spore.and_then(weave::event_outlet).is_some();
        let worded = spore.is_some_and(|spore| crate::wildcard::Wildcard::of(spore).is_some() || ((spore.kind == crate::builtin::CONDITION || spore.kind == crate::builtin::LOOP) && spore.detail.is_some()));
        let not_running = spore.filter(|spore| !protocol::spore_checks::spore_runs_with(spore, |driver| lent.runtime == Some(driver))).map(|_| {
            if lent.german { protocol::spore_text::Language::German } else { protocol::spore_text::Language::English }.text().not_running_here
        });
        let stacked = if node.collapsed { 0 } else { problems[i].len() + usize::from(expressions[i].is_some()) };
        let card = crate::card::Card { node, placed: p, tint, playable, enterable, openable, worded, not_running, problem_rows: stacked, has_footer, face: &faces[i] };
        let r = crate::card::card(d, t, card, cam, &*s);
        if !node.collapsed {
            let z = cam.view.zoom;
            let pad = t.size.pad * z;
            let row = t.size.rem(2.0) * z;
            let bottom = r.body.y + r.body.h - if has_footer { row } else { 0.0 };
            let top = bottom - problems[i].len() as f32 * row;
            for (line, problem) in problems[i].iter().enumerate() {
                let rect = Rect { x: r.body.x + pad, y: top + line as f32 * row, w: (r.body.w - 2.0 * pad).max(0.0), h: row };
                controls::status_chip(d, t, rect, z, &problem.text, problem.severity == protocol::spore_network::Severity::Error);
            }
            if let Some(text) = expressions[i] {
                let rect = Rect { x: r.body.x + pad, y: top - row, w: (r.body.w - 2.0 * pad).max(0.0), h: row };
                let typing = s.typing.as_ref().filter(|(id, _)| *id == node.id).map(|(_, caret)| *caret);
                let bad = problems[i].iter().any(|problem| problem.severity == protocol::spore_network::Severity::Error);
                crate::card::expression(d, t, rect, z, text, typing, bad);
                s.expressions.push((rect, node.id.clone()));
            }
        }
        hits.push((r.body, Hit::Node(i)));
        if let Some(play) = r.play { hits.push((play, Hit::Play(i))); }
        if let Some(editor) = r.editor {
            hits.push((editor, Hit::OpenEditor(i)));
        }
        if let Some(more) = r.more {
            hits.push((more, Hit::More(i)));
        }
        if has_footer {
            let chip = crate::card::hidden_ports(d, t, r.body, cam.view.zoom, hidden_counts[i], s.opened_ports.contains(&node.id), cursor);
            hits.push((chip, Hit::HiddenPorts(i)));
        }
        hits.extend(r.controls.into_iter().map(|(rect, hit)| (rect, match hit {
            crate::card::FaceHit::Control(item, action) => Hit::Control(i, item, action),
            crate::card::FaceHit::Text(item) => Hit::Text(i, item),
        })));
        if let Some(f) = r.fold {
            hits.push((f, Hit::Fold(i)));
        }
    }
    for border in borders {
        hits.extend(crate::card::border(d, t, border, cam, lent.german));
    }
    for ((i, out, k), r) in &s.pins {
        hits.push((*r, Hit::Pin(*i, *out, *k)));
    }
    for f in frames {
        hits.extend(paint::label(d, t, f, cam));
    }
    let notes = paint::notes(d, t, (doc, &s.drawn, s.bounds), cam, lent.editing);
    hits.extend(notes.into_iter().map(|(k, r)| (r, Hit::NoteText(k))));
    let cards: Vec<Rect> = placed.iter().map(|p| cam.rect(p.rect)).collect();
    let mut tags = Vec::new();
    for (i, w) in wires.iter().filter(|(i, _)| pinned(*i)) {
        let l = &g.links[*i];
        let size = paint::tag_size(d, t, l.value.as_deref().unwrap_or(""));
        let r = graph::tag_spot(w, size, &cards, cam.dir, t.size.pad * 0.5);
        paint::pin_tag(d, t, l, r);
        tags.push((*i, r));
    }
    if let Some(i) = s.hover.as_deref().and_then(|h| h.strip_prefix("wire:")).and_then(|i| i.parse::<usize>().ok()).filter(|&i| !pinned(i)) {
        if let Some(l) = g.links.get(i) {
            paint::value_label(d, t, l, cursor);
        }
    }
    if let Some(b) = &s.boxing {
        pick::draw_box(d, t, b);
    }
    s.pin_tags = tags;
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Event, Gesture};
    use deck_kit::base::tokens::{BASE, Theme};

    #[test]
    fn cathedral_face_lays_three_rows_and_leaves_unfaced_cards_alone() {
        use protocol::spore_network::Control;
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        let t = Tokens::new(Theme::Night, BASE);
        let area = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 };
        let doc = Canvas::default();
        let raw = file["weaves"].as_array().unwrap().iter().find(|w| w["context"] == "rig:catpope").unwrap();
        let w: Weave = serde_json::from_value(raw.clone()).unwrap();
        let drawn = weave::graph(&w);
        let mut state = State::default();
        let laid = lay(&t, &mut state, (&drawn.graph, &drawn.frames, &doc, Some(&w)), (-1.0, -1.0), area);
        let face = &laid.faces[drawn.graph.node("cathedral_voice").unwrap()];
        assert_eq!(face.len(), 3);
        assert_eq!(face.iter().filter(|r| r.control == Some(Control::Knob)).count(), 1);
        assert!(face.iter().all(|r| r.pin.is_some()));

        let mut story: Weave = serde_json::from_value(file["weaves"][0].clone()).unwrap();
        story.problems.clear();
        let plain = weave::graph(&story);
        let laid = lay(&t, &mut state, (&plain.graph, &plain.frames, &doc, Some(&story)), (-1.0, -1.0), area);
        assert!(laid.faces.iter().all(Vec::is_empty));
        assert_eq!(laid.placed, graph::layout(&plain.graph, state.direction, &Metrics::of(t.size.rem(1.0))));
    }

    #[test]
    fn the_widget_paints_a_story_problem_on_its_spore() {
        use protocol::spore_network::{Problem, Severity};
        let vectors: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        let mut w: Weave = serde_json::from_value(vectors["weaves"][0].clone()).unwrap();
        w.problems.push(Problem { at: w.spores[0].id.clone(), severity: Severity::Warning, text: "Unreachable".into() });
        let drawn = weave::graph(&w);
        let t = Tokens::new(Theme::Night, BASE);
        let mut state = State::default();
        let doc = Canvas::default();
        let area = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 };
        let pointer = (-1.0, -1.0);
        let laid = lay(&t, &mut state, (&drawn.graph, &drawn.frames, &doc, Some(&w)), pointer, area);
        let first = drawn.graph.node(&w.spores[0].id).unwrap();
        let metrics = Metrics::of(t.size.rem(1.0));
        let base = graph::layout(&drawn.graph, state.direction, &metrics);
        let rows = w.problems.iter().filter(|problem| problem.at == w.spores[0].id).count();
        assert_eq!(laid.placed[first].rect.h, base[first].rect.h + rows as f32 * 2.0 * t.size.rem(1.0));
        let mut d = DrawList::new(0.6);
        let lent = Lent { weave: Some(&w), runtime: drawn.runtime, german: false, flow: None, lifted: None, marked: &[], editing: &|_| None };
        paint(&mut d, &t, &mut state, (&drawn.graph, &laid, &doc), lent, pointer);
        assert!(d.texts().contains(&"Unreachable"));
    }

    #[test]
    fn the_hidden_port_chip_opens_unused_ports_and_wired_ports_stay_visible() {
        use protocol::spore_network::Signal;
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        let mut w: Weave = serde_json::from_value(file["weaves"][1].clone()).unwrap();
        let spore = w.spores.iter_mut().find(|s| s.id == "voice_osc").unwrap();
        spore.ports[0].hidden = Some(true);
        let hidden = spore.ports[1].clone();
        spore.ports.push(protocol::spore_network::Port { id: "fine".into(), ..hidden.clone() });
        spore.ports.push(protocol::spore_network::Port { id: "gain".into(), signal: Signal::Control, hidden: None, ..hidden });
        let drawn = weave::graph(&w);
        let index = drawn.graph.node("voice_osc").unwrap();
        let t = Tokens::new(Theme::Night, BASE);
        let mut state = State::default();
        let area = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 };
        let doc = w.canvas.as_ref().unwrap();
        let laid = lay(&t, &mut state, (&drawn.graph, &drawn.frames, doc, Some(&w)), (-1.0, -1.0), area);
        assert_eq!(laid.placed[index].ins.len() + laid.placed[index].outs.len(), 3);
        let mut d = DrawList::new(0.6);
        let lent = Lent { weave: Some(&w), runtime: drawn.runtime, german: false, flow: None, lifted: None, marked: &[], editing: &|_| None };
        let hits = paint(&mut d, &t, &mut state, (&drawn.graph, &laid, doc), lent, (-1.0, -1.0));
        let (r, hit) = hits.into_iter().find(|(_, hit)| *hit == Hit::HiddenPorts(index)).unwrap();
        state.handle_weave(Event::Press { hit, at: (r.x, r.y) }, Some(&w));
        let shown = weave::graph_with_hidden(&w, &state.opened_ports);
        let laid = lay(&t, &mut state, (&shown.graph, &shown.frames, doc, Some(&w)), (-1.0, -1.0), area);
        assert_eq!(laid.placed[index].ins.len() + laid.placed[index].outs.len(), 5);
    }

    #[test]
    fn stub_cards_are_centred_outside_the_spores() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        let mut w: Weave = serde_json::from_value(file["weaves"].as_array().unwrap().iter().find(|w| w["scope"] == "xr").unwrap().clone()).unwrap();
        for stub in &mut w.stubs {
            stub.side = Side::In;
            let t = w.threads.iter_mut().find(|t| t.id == stub.thread).unwrap();
            std::mem::swap(&mut t.from, &mut t.to);
        }
        let source: Weave = serde_json::from_value(file["weaves"].as_array().unwrap().iter().find(|w| w["context"] == "rig:catpope").unwrap().clone()).unwrap();
        w.spores.extend(source.spores);
        w.threads.push(source.threads[0].clone());
        w.stubs.push(source.stubs[0].clone());
        let drawn = weave::graph(&w);
        let t = Tokens::new(Theme::Night, BASE);
        let mut state = State::default();
        let area = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 };
        let laid = lay(&t, &mut state, (&drawn.graph, &drawn.frames, &Canvas::default(), Some(&w)), (-1.0, -1.0), area);
        assert_eq!(laid.borders.iter().map(|b| b.rows.len()).collect::<Vec<_>>(), [2, 1]);
        let [left, right] = laid.borders.as_slice() else { panic!("expected two border cards") };
        for p in &laid.placed {
            assert!(left.rect.x + left.rect.w < p.rect.x);
            assert!(right.rect.x > p.rect.x + p.rect.w);
        }
        assert_eq!(left.rect.y + left.rect.h * 0.5, right.rect.y + right.rect.h * 0.5);
        assert!(matches!(&right.rows[0].target, weave::StubTarget::Audio(Some(bus)) if bus.channels == Some(2)));
        let mut d = DrawList::new(0.6);
        let lent = Lent { weave: Some(&w), runtime: drawn.runtime, german: false, flow: None, lifted: None, marked: &[], editing: &|_| None };
        let hits = paint(&mut d, &t, &mut state, (&drawn.graph, &laid, &Canvas::default()), lent, (-1.0, -1.0));
        let rows: Vec<_> = hits.into_iter().filter(|(_, h)| matches!(h, Hit::Stub(_))).collect();
        assert_eq!(rows.len(), 3);
        let (r, hit) = rows[0];
        assert_eq!(state.handle_weave(Event::Press { hit, at: (r.x, r.y) }, Some(&w)).1,
                   Some(Gesture::Follow(w.stubs[0].far.clone().unwrap())));
    }

    #[test]
    fn a_border_stub_draws_its_far_ends_name_or_its_address() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        let mut w: Weave = serde_json::from_value(file["weaves"].as_array().unwrap().iter().find(|w| w["context"] == "rig:catpope").unwrap().clone()).unwrap();
        w.stubs[1].far = Some("toon:deck/out".into());
        let drawn = weave::graph(&w);
        let t = Tokens::new(Theme::Night, BASE);
        let mut state = State::default();
        let area = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 };
        let laid = lay(&t, &mut state, (&drawn.graph, &drawn.frames, &Canvas::default(), Some(&w)), (-1.0, -1.0), area);
        let mut d = DrawList::new(0.6);
        let lent = Lent { weave: Some(&w), runtime: drawn.runtime, german: false, flow: None, lifted: None, marked: &[], editing: &|_| None };
        paint(&mut d, &t, &mut state, (&drawn.graph, &laid, &Canvas::default()), lent, (-1.0, -1.0));
        let texts = d.texts();
        assert!(texts.contains(&"out · deck"), "far port · its home: {texts:?}");
        assert!(texts.contains(&"Sequencer · catpope"), "the far card's label where the weave carries it: {texts:?}");
        w.stubs[1].far = Some("show:sandbox-demo/row/4".into());
        let laid = lay(&t, &mut state, (&drawn.graph, &drawn.frames, &Canvas::default(), Some(&w)), (-1.0, -1.0), area);
        let mut d = DrawList::new(0.6);
        let lent = Lent { weave: Some(&w), runtime: drawn.runtime, german: false, flow: None, lifted: None, marked: &[], editing: &|_| None };
        paint(&mut d, &t, &mut state, (&drawn.graph, &laid, &Canvas::default()), lent, (-1.0, -1.0));
        assert!(d.texts().iter().any(|text| text.starts_with("show:sandbox")), "an address not read stays drawn: {:?}", d.texts());
    }

    #[test]
    fn a_spore_with_an_inside_paints_its_dots_which_open_its_menu_and_step_in() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        let w: Weave = serde_json::from_value(file["weaves"].as_array().unwrap().iter().find(|w| w["scope"] == "story").unwrap().clone()).unwrap();
        let drawn = weave::graph(&w);
        let t = Tokens::new(Theme::Night, BASE);
        let mut state = State { menus: true, ..State::default() };
        let area = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 };
        let doc = Canvas::default();
        let laid = lay(&t, &mut state, (&drawn.graph, &drawn.frames, &doc, Some(&w)), (-1.0, -1.0), area);
        let mut d = DrawList::new(0.6);
        let lent = Lent { weave: Some(&w), runtime: drawn.runtime, german: false, flow: None, lifted: None, marked: &[], editing: &|_| None };
        let hits = paint(&mut d, &t, &mut state, (&drawn.graph, &laid, &doc), lent, (-1.0, -1.0));
        let dots: Vec<_> = hits.iter().filter_map(|(r, h)| if let Hit::More(i) = h { Some((*r, *i)) } else { None }).collect();
        let inside: Vec<_> = drawn.graph.nodes.iter().enumerate()
            .filter(|(_, n)| w.spores.iter().any(|s| s.id == n.id && s.enter.is_some())).map(|(i, _)| i).collect();
        assert_eq!(dots.iter().map(|(_, i)| *i).collect::<Vec<_>>(), inside, "the … on each spore with an inside, none elsewhere");
        let (r, i) = dots[0];
        let id = drawn.graph.nodes[i].id.clone();
        let hit = hits.iter().rev().find(|(rect, _)| rect.has(r.x + 1.0, r.y + 1.0)).unwrap().1;
        let menu = state.handle_weave(Event::Press { hit, at: (r.x, r.y + r.h) }, Some(&w)).1;
        assert_eq!(menu, Some(Gesture::Menu { spore: id.clone(), at: (r.x, r.y + r.h) }));
        let node = hits.iter().find(|(_, h)| *h == Hit::Node(i)).unwrap().0;
        assert_eq!(state.handle_weave(Event::Context { hit: Hit::Node(i), at: (node.x, node.y) }, Some(&w)).1,
                   Some(Gesture::Menu { spore: id.clone(), at: (node.x, node.y) }), "the right click opens the same menu");
        assert_eq!(state.run(&w, &id, crate::menu::Action::StepIn), w.spores.iter().find(|s| s.id == id).unwrap().enter.clone().map(Gesture::Enter));
    }

    #[test]
    fn an_unfolded_spore_draws_its_inside_framed_in_place_and_folds_back() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        let pick = |scope: &str| -> Weave { serde_json::from_value(file["weaves"].as_array().unwrap().iter().find(|w| w["scope"] == scope).unwrap().clone()).unwrap() };
        let (outer, inner) = (pick("network"), pick("story"));
        let spore = outer.spores.iter().find(|s| s.enter.is_some()).unwrap().clone();
        let mut state = State { can_unfold: true, ..State::default() };
        let address = spore.enter.clone().unwrap();
        assert_eq!(state.run(&outer, &spore.id, crate::menu::Action::Unfold), Some(Gesture::Unfold { spore: spore.id.clone(), address }));
        state.unfold(&spore.id, inner.clone());
        let merged = weave::with_unfolded(&outer, &state.unfolded);
        assert_eq!((&merged.context, &merged.levels), (&outer.context, &outer.levels), "the view stays on its level");
        let drawn = weave::graph(&merged);
        let ids: Vec<_> = drawn.graph.nodes.iter().map(|n| n.id.as_str()).collect();
        assert!(!ids.contains(&spore.id.as_str()), "the spore gives way to its inside");
        for inside in inner.spores.iter().filter(|s| s.family != protocol::spore_network::Family::Far) {
            assert!(ids.contains(&format!("{}/{}", spore.id, inside.id).as_str()), "{} drawn inline", inside.id);
        }
        for thread in inner.threads.iter().filter(|t| !inner.stubs.iter().any(|stub| stub.thread == t.id)) {
            assert!(drawn.thread_ids.contains(&format!("{}/{}", spore.id, thread.id)), "the inside's thread {} comes along", thread.id);
        }
        let t = Tokens::new(Theme::Night, BASE);
        let area = Rect { x: 0.0, y: 0.0, w: 1400.0, h: 900.0 };
        let doc = merged.canvas.clone().unwrap();
        let laid = lay(&t, &mut state, (&drawn.graph, &drawn.frames, &doc, Some(&merged)), (-1.0, -1.0), area);
        let k = doc.groups.as_ref().unwrap().iter().position(|g| g.id == format!("unfold:{}", spore.id)).unwrap();
        let frame = laid.frames.iter().find(|f| f.k == k && f.label == spore.label).unwrap();
        let outside = |node: &deck_kit::base::graph::Node| !node.id.starts_with(&format!("{}/", spore.id));
        for (_, placed) in drawn.graph.nodes.iter().zip(&laid.placed).filter(|(node, _)| outside(node)) {
            let outer = laid.cam.rect(placed.rect);
            assert!(outer.x + outer.w <= frame.rect.x || outer.x >= frame.rect.x + frame.rect.w ||
                outer.y + outer.h <= frame.rect.y || outer.y >= frame.rect.y + frame.rect.h, "{outer:?} meets the inside frame");
        }
        let mut d = DrawList::new(0.6);
        let lent = Lent { weave: Some(&merged), runtime: drawn.runtime, german: false, flow: None, lifted: None, marked: &[], editing: &|_| None };
        let hits = paint(&mut d, &t, &mut state, (&drawn.graph, &laid, &doc), lent, (-1.0, -1.0));
        let name = hits.iter().find(|(_, h)| *h == Hit::GroupName(k)).unwrap().0;
        assert_eq!(state.handle_weave(Event::Context { hit: Hit::GroupName(k), at: (name.x, name.y) }, Some(&merged)).1,
                   Some(Gesture::Menu { spore: format!("unfold:{}", spore.id), at: (name.x, name.y) }), "a second right click: Fold back");
        assert_eq!(state.handle_weave(Event::Press { hit: Hit::GroupName(k), at: (name.x, name.y) }, Some(&merged)).1, None, "not renamed in the host");
        let fold = hits.iter().find(|(_, h)| *h == Hit::GroupFold(k)).unwrap().0;
        assert_eq!(state.handle_weave(Event::Press { hit: Hit::GroupFold(k), at: (fold.x, fold.y) }, Some(&merged)).1, None);
        assert!(state.unfolded.is_empty(), "the fold returns it");
        assert_eq!(weave::with_unfolded(&outer, &state.unfolded), outer);
    }

    #[test]
    fn breadcrumbs_are_ordered_and_open_the_pressed_level() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        let story = file["weaves"].as_array().unwrap().iter().find(|w| w["scope"] == "story").unwrap();
        let mut w: Weave = serde_json::from_value(story.clone()).unwrap();
        w.levels.truncate(3);
        assert_eq!(w.levels.len(), 3);
        let g = crate::weave::graph(&w).graph;
        let t = Tokens::new(Theme::Night, BASE);
        let mut d = DrawList::new(0.6);
        let mut state = State::default();
        let area = Rect { x: 0.0, y: 0.0, w: 1000.0, h: t.size.row };
        let levels: Vec<_> = head(&mut d, &t, &state, (&g, &w.levels), area, (-1.0, -1.0))
            .into_iter().filter(|(_, h)| matches!(h, Hit::Level(_))).collect();
        assert_eq!(levels.iter().map(|(_, h)| *h).collect::<Vec<_>>(), [Hit::Level(0), Hit::Level(1), Hit::Level(2)]);
        assert!(levels.windows(2).all(|pair| pair[0].0.x < pair[1].0.x));
        let (r, hit) = levels[1];
        assert_eq!(state.handle_weave(Event::Press { hit, at: (r.x, r.y) }, Some(&w)).1,
                   Some(Gesture::Level(w.levels[1].address.clone())));
    }
}

#[cfg(test)]
#[test]
fn a_long_default_face_expands_without_hiding_wired_items() {
    use protocol::spore_network::{Direction, Interface, InterfaceAccepts, InterfaceItem, Port, Signal};
    let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
    let mut weave: Weave = serde_json::from_value(fixture["weaves"][0].clone()).unwrap();
    let spore = &mut weave.spores[0];
    spore.ports = (0..8).map(|i| Port {
        id: format!("input{i}"), label: format!("Input {i}"), signal: Signal::Control, dir: Direction::In,
        hidden: None, many: None, matter: None,
    }).collect();
    spore.interface = Some(Interface { items: spore.ports.iter().map(|port| InterfaceItem {
        id: port.id.clone(), label: port.label.clone(), signal: port.signal, dir: port.dir,
        min: Some(0.0), max: Some(1.0), default: Some(0.0), value: None, unit: None, text: None, optional: None, also: None, kinds: None, accepts: InterfaceAccepts::One,
    }).collect() });
    spore.faces = None;
    let id = spore.id.clone();
    weave.threads[0].to = protocol::spore_network::End { spore: id.clone(), port: "input7".into() };
    let spore = &weave.spores[0];
    assert_eq!(weave::hidden_count(&weave, spore), 1);
    let compact: Vec<_> = weave::visible_ports(&weave, spore, false).map(|port| port.id.as_str()).collect();
    assert_eq!(compact, ["input0", "input1", "input2", "input3", "input4", "input5", "input7"]);
    assert_eq!(weave::visible_ports(&weave, spore, true).count(), 8);
    assert_eq!(spore.interface.as_ref().unwrap().items.len(), 8);
}
