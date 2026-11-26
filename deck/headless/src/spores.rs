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
    let lent = view::Lent { weave: Some(&weave), german: false, flow: None, lifted: None, marked: &[], editing: &|_| None };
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
