use deck_kit::base::{draw::{DrawList, Rect}, tokens::Tokens};
use deck_spores::{State, view, weave};
use protocol::spore_network::{Canvas, Weave};
use serde_json::json;

fn rect(rect: Rect) -> [i32; 4] {
    [rect.x, rect.y, rect.w, rect.h].map(|v| (v * 64.0).round() as i32)
}

/// Paint into the platform-independent display list and record the laid and clickable geometry.
pub fn answer(input: &[u8]) -> Result<String, String> {
    let weave: Weave = serde_json::from_slice(input).map_err(|e| e.to_string())?;
    let drawn = weave::graph(&weave);
    let tokens = Tokens::default();
    let mut state = State::default();
    let mut draw = DrawList::new(0.6);
    let area = Rect { x: 0.0, y: 0.0, w: 1440.0, h: tokens.size.row };
    let canvas = Rect { y: area.h, h: 960.0 - area.h, ..area };
    let cursor = (-1.0, -1.0);
    let empty = Canvas::default();
    let doc = weave.canvas.as_ref().unwrap_or(&empty);
    let graph = &drawn.graph;
    let mut hits = view::head(&mut draw, &tokens, &state, (graph, &weave.levels), area, cursor);
    let laid = view::lay(&tokens, &mut state, (graph, &drawn.frames, doc, Some(&weave)), cursor, canvas);
    let lent = view::Lent { weave: Some(&weave), runtime: drawn.runtime, german: false, flow: None, lifted: None, marked: &[], editing: &|_| None };
    hits.extend(view::paint(&mut draw, &tokens, &mut state, (graph, &laid, doc), lent, cursor));
    let hit_rects: Vec<_> = hits.iter().map(|(r, hit)| {
        let point = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let picked = hits.iter().rev().find(|(r, _)| r.has(point.0, point.1)).map(|(_, hit)| format!("{hit:?}"));
        (format!("{hit:?}"), rect(*r), picked)
    }).collect();
    let picture = format!("{:?}{:?}", draw.prims(), draw.texts());
    let hash = picture.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3));
    Ok(json!({
        "levels": weave.levels.len(),
        "borders": laid.borders.len(),
        "border_rects": laid.borders.iter().map(|b| rect(b.rect)).collect::<Vec<_>>(),
        "spore_rects": laid.placed.iter().map(|p| rect(p.rect)).collect::<Vec<_>>(),
        "hits": hit_rects,
        "picture": format!("{hash:016x}"),
    }).to_string())
}

#[cfg(test)]
mod rig_tests {
    use deck_space::rig::{Bundle, weave::rig_weave};
    use deck_spores::hand::{Hand, WireDrag, WireIntent};
    use deck_spores::weave::{Drawn, graph};
    use std::collections::HashSet;

    fn project(bundle: &Bundle) -> Drawn {
        graph(&rig_weave(&bundle.play(None, None).unwrap().wire_view("drone").unwrap()))
    }

    fn pin(drawn: &Drawn, name: &str, out: bool, port: &str) -> (usize, bool, usize) {
        let (index, node) = drawn.graph.nodes.iter().enumerate().find(|(_, node)| node.id == name).unwrap();
        let ports = if out { &node.outs } else { &node.ins };
        (index, out, ports.iter().position(|pin| pin.label == port).unwrap())
    }

    fn apply(bundle: &Bundle, drawn: &Drawn, intent: WireIntent) -> Bundle {
        let thread = |id: &str| drawn.weave.threads.iter().find(|thread| thread.id == id).unwrap();
        match intent {
            WireIntent::Connect { from, to } => bundle.connect_spore_wire("drone", &from, &to),
            WireIntent::Cut { thread: id } => bundle.cut_spore_wire("drone", thread(&id)),
            WireIntent::Reconnect { thread: id, to } => bundle.reconnect_spore_wire("drone", thread(&id), &to),
        }.unwrap()
    }

    #[test]
    fn the_spores_hand_edits_the_rig_and_reprojects_without_losing_an_adjacent_cable() {
        let bundle = Bundle::core("character.catpope").unwrap().unwrap();
        let initial = project(&bundle);
        let opened = HashSet::new();
        let mut drag = WireDrag::default();
        let start = (0.0, 0.0);
        let finish = (32.0, 0.0);
        drag.start(Hand::take(&initial.graph, pin(&initial, "fifth", true, "out")), start);
        let add = drag.finish(&initial.graph, Some(pin(&initial, "mix", false, "in1")), finish)
            .unwrap().intent(&initial, &opened).unwrap();
        let with_two = apply(&bundle, &initial, add);
        let drawn = project(&with_two);
        let inlet = pin(&drawn, "mix", false, "in1");
        let into: Vec<_> = drawn.graph.links.iter().enumerate()
            .filter(|(_, link)| link.to == (inlet.0, inlet.2)).map(|(index, _)| index).collect();
        assert_eq!(into.len(), 2);

        let wires = [
            (into[0], deck_kit::base::wire::Wire::hang((0., 40.), (100., 70.), 10.)),
            (into[1], deck_kit::base::wire::Wire::hang(start, (100., 70.), 10.)),
        ];
        let press = |drag: &mut WireDrag| assert!(drag.press_wire(&drawn.graph, &wires, Some(deck_spores::Hit::Canvas), true, start));
        press(&mut drag);
        assert!(drag.key(deck_spores::input::Key::Escape));
        assert!(drag.finish(&drawn.graph, None, finish).is_none());

        press(&mut drag);
        let cut = drag.finish(&drawn.graph, None, finish).unwrap().intent(&drawn, &opened).unwrap();
        assert_eq!(apply(&with_two, &drawn, cut), bundle);

        press(&mut drag);
        let move_to = pin(&drawn, "mix", false, "in3");
        let reconnect = drag.finish(&drawn.graph, Some(move_to), finish).unwrap().intent(&drawn, &opened).unwrap();
        let moved = project(&apply(&with_two, &drawn, reconnect));
        assert!(moved.weave.threads.iter().any(|edge| edge.from.spore == "drone" && edge.to.port == "in1"));
        assert!(moved.weave.threads.iter().any(|edge| edge.from.spore == "fifth" && edge.to.port == "in3"));
        assert!(!moved.weave.threads.iter().any(|edge| edge.from.spore == "fifth" && edge.to.port == "in1"));
    }
}
