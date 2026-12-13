//! Build's scene: its slots (placeholders) and its own video nodes. A slot's filter is drawn by the one condition control
//! – its kinds as chips, a hand-picked list and a parent picked from the toon's address book – and its preview is a pick
//! from the book; a video node's knobs are scrub bars, where it plays a pick of the free video inputs. Every rule – what
//! a slot admits, which kinds a scene adds, the ranges – is the core's (deck-space scene_slots.rs, scene_video.rs); a
//! refusal is said in the core's words.
use crate::scene::{Field, SceneView};
use deck_kit::base::draw::DrawList;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::{self, Rect};
use deck_kit::editor::typeahead::{Item, Typeahead};
use deck_space::scene_document::{FillerRef, HOLDER_KINDS};
use deck_space::scene_edit::Part;
use deck_space::scene_parts::PartContent;
use deck_catalog::layer::Anchor;
use deck_space::scene_layers::{depth_words, layer_name};
use deck_space::scene_slots::{fill_words, FillFact};
use deck_space::scene_video::{about, video_kinds, SCREEN};
use protocol::address_book::AddressKind;

/// what a pick in the scene's typeahead does
pub enum Pick {
    /// Build's Add at the scene: a slot of a kind, or a video node of a kind
    Add(Vec<Adding>),
    /// a book entry for slot `.0`: its preview, a reference of its list, its parent
    Book(usize, Ask, Vec<String>),
    /// where a video node plays: the targets offered
    Plays(usize, Vec<String>),
    Group(usize, Vec<Option<String>>),
    /// the surface a target lies on (`None` = it stands alone), the candidates by id
    LiesOn(usize, Vec<Option<String>>),
    /// a surface's paper preset, by its row in SURFACE_PRESETS
    SurfacePreset(usize),
    PlacementList(Vec<deck_space::placement_edit::Update>),
    PlacementDiff(Box<deck_space::placement_edit::Update>),
    /// #680: a DOP "points at" control's typeahead (dop.rs): the target addresses offered
    Points(crate::dop::Points, Vec<String>),
}

/// what a slot asks the book for
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask {
    Fill,
    Ref,
    Parent,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Adding {
    Slot(AddressKind),
    Video(&'static str),
    Light,
    Group,
    Stack,
    Layer,
    /// the experience items (XD1): the printed thing, the picture a phone finds on it, the floor anchor (#714)
    Target,
    Surface,
    Geo,
}

/// the rows of Build's Add at the scene, the tree's picked level apart
fn adding_rows() -> Vec<(Adding, Item)> {
    let mut list: Vec<Adding> = vec![Adding::Target, Adding::Surface, Adding::Geo];
    list.extend(HOLDER_KINDS.iter().map(|k| Adding::Slot(*k)));
    list.extend(video_kinds().into_iter().map(Adding::Video));
    list.extend([Adding::Light, Adding::Group]);
    list.push(Adding::Stack);
    list.push(Adding::Layer);
    list.into_iter()
        .map(|a| {
            let item = match &a {
                Adding::Target => Item { id: 0, label: "Target".into(), detail: "the picture the phone finds".into() },
                Adding::Surface => Item { id: 0, label: "Surface".into(), detail: "the printed thing: a sheet or a wall".into() },
                Adding::Geo => Item { id: 0, label: "Geo location marker".into(), detail: "a surveyed floor anchor".into() },
                Adding::Light => Item { id: 0, label: "Light".into(), detail: "directional light".into() },
                Adding::Group => Item { id: 0, label: "Group".into(), detail: "transform parts together".into() },
                Adding::Slot(k) => Item { id: 0, label: format!("slot · {}", k.as_str()), detail: "a placeholder: filled by a use, previewed here".into() },
                Adding::Video(k) => Item { id: 0, label: format!("video · {k}"), detail: about(k).to_string() },
                Adding::Stack => Item { id: 0, label: "layers · parallax stack".into(), detail: "the default stack, empty: a far matte, layers and edge strips".into() },
                Adding::Layer => Item { id: 0, label: "layer · empty".into(), detail: "a parallax layer 4 m behind the 3D".into() },
            };
            (a, item)
        })
        .collect()
}

fn is_experience_item(a: &Adding) -> bool {
    matches!(a, Adding::Target | Adding::Surface | Adding::Geo)
}

/// the rows of Build's Add at the scene
#[cfg(test)]
pub fn adding(view: &SceneView) -> (Vec<Adding>, Vec<Item>) {
    let (list, items, _) = adding_at(Part::Scene, view).expect("the scene itself offers them all");
    (list, items)
}

/// the Add rows that fit the tree's picked level, section headers included ("Experience items", then "As in any
/// scene" – XD1): the scene itself offers them all, a picked slot only the slot kinds, a picked video node the video
/// kinds, a layer the parallax ones, a part that holds parts (a group) the parts; `None` where nothing can be added (a
/// picked member: the members are authored, not added from the tree). The third return is the items' disabled rows (the
/// headers).
pub fn adding_at(part: Part, view: &SceneView) -> Option<(Vec<Adding>, Vec<Item>, Vec<usize>)> {
    // a picked part that holds parts (a group) takes light and group under it; other parts take nothing
    let holds = matches!(part, Part::Free(i) if view.edit.doc.parts.get(i).is_some_and(|p| p.can_parent()));
    let fits = |a: &Adding| match (part, a) {
        (Part::Scene, _) => true,
        (Part::Slot(_), Adding::Slot(_)) => true,
        (Part::Video(_), Adding::Video(_)) => true,
        (Part::Layer(_), Adding::Stack | Adding::Layer) => true,
        (Part::Free(_), Adding::Light | Adding::Group) => holds,
        _ => false,
    };
    let mut list = Vec::new();
    let mut items = Vec::new();
    let mut disabled = Vec::new();
    let mut section: Option<bool> = None;
    for (a, mut item) in adding_rows() {
        if !fits(&a) {
            continue;
        }
        if part == Part::Scene && section != Some(is_experience_item(&a)) {
            section = Some(is_experience_item(&a));
            disabled.push(items.len());
            items.push(Item { id: usize::MAX, label: if is_experience_item(&a) { "Experience items".into() } else { "As in any scene".into() }, detail: String::new() });
        }
        item.id = list.len();
        list.push(a);
        items.push(item);
    }
    (!list.is_empty()).then_some((list, items, disabled))
}

/// pills on one line; where each landed with its field
fn pills(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, names: &[&str], fields: &[Field], out: &mut Vec<(Rect, Field)>) {
    for (r, f) in controls::pills(d, t, area.x, *y, t.size.row - 4.0, names, usize::MAX).into_iter().zip(fields) {
        out.push((r, *f));
    }
    *y += t.size.row;
}

/// The inspector of slot `s`: its id and spot, its filter as the condition control, its preview.
pub fn inspect_slot(d: &mut DrawList, t: &Tokens, area: Rect, view: &SceneView, s: usize) -> Vec<(Rect, Field)> {
    let mut out = Vec::new();
    let Some(h) = view.edit.doc.holders.get(s) else {
        return out;
    };
    let mut y = area.y;
    y += controls::section(d, t, area.x, y, area.w, "SLOT", true);
    controls::row(d, t, area, &mut y, "id", &h.id);
    controls::row(d, t, area, &mut y, "spot", h.spot.as_deref().unwrap_or("the scene's spot"));
    let takes = match (h.take, h.max) {
        (deck_space::scene_document::Take::One, _) => "one".to_string(),
        (_, Some(m)) => format!("many, at most {m}"),
        _ => "many".to_string(),
    };
    controls::row(d, t, area, &mut y, "takes", &takes);
    if let Some(q) = view.edit.question(s, &[]) {
        let (names, on) = q.chips();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let (chips, used) = crate::show::condition::chips(d, t, (area.x, y, area.w), "fill", &q.words, &names, &on);
        out.extend(chips.into_iter().enumerate().map(|(i, r)| (r, Field::Fact(i))));
        y += used;
    }
    pills(d, t, area, &mut y, &["One of", "Below"], &[Field::Refs, Field::Parent], &mut out);
    let preview = h.preview.as_ref().map_or_else(|| "empty – its spot stays empty".to_string(), |p| p.list().join(", "));
    controls::row(d, t, area, &mut y, "preview", &preview);
    pills(d, t, area, &mut y, &["Remove", "Empty", "Fill"], &[Field::Remove, Field::Empty, Field::Fill], &mut out);
    out
}

/// a millimetre value's field: typed, metres underneath (XD2 – "sizes are in millimetres, as they are printed")
fn mm_field(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, (label, metres): (&str, f32), (field, hot): (Field, Option<Field>), out: &mut Vec<(Rect, Field)>) {
    let x_w = 62.0;
    controls::label(d, t, area.x, *y + (t.size.row - t.size.label * 1.25) * 0.5, label, t.color.muted);
    let r = Rect { x: area.x + x_w, y: *y, w: area.w - x_w - t.size.row, h: t.size.row - 4.0 };
    let shown = metres * 1000.0;
    let rect = controls::field(d, t, r, &format!("{} mm", crate::number(shown)), ("field", if hot == Some(field) { "on" } else { "rest" }), false);
    out.push((rect, field));
    *y += t.size.row;
}

/// The inspector of target `index` (XD2): its printed image and size in mm, the surface it lies on with its corner,
/// the recognition data, what it sends, and whether it is in the experience.
fn inspect_target(d: &mut DrawList, t: &Tokens, area: Rect, view: &SceneView, index: usize, hot: Option<Field>, edits: bool) -> Vec<(Rect, Field)> {
    let mut out = Vec::new();
    let Some(part) = view.edit.doc.parts.get(index) else { return out };
    let PartContent::Target { width, height, image, corner, enabled, recognition, recognition_off } = part.content.clone() else { return out };
    let mut y = area.y;
    y += controls::section(d, t, area.x, y, area.w, "TARGET", true);
    controls::row(d, t, area, &mut y, "id", &part.id);
    if let Some(label) = part.label.as_deref().filter(|l| !l.is_empty()) {
        controls::row(d, t, area, &mut y, "label", label);
    }
    y += controls::section(d, t, area.x, y, area.w, "PRINTED IMAGE", false);
    controls::row(d, t, area, &mut y, "image", image.strip_prefix("image:").unwrap_or(&image).split('/').next_back().unwrap_or("–"));
    if edits {
        pills(d, t, area, &mut y, &["Pick", "Clear"], &[Field::ItemImage, Field::ItemImageClear], &mut out);
        mm_field(d, t, area, &mut y, ("width", width), (Field::ItemSize(0), hot), &mut out);
        mm_field(d, t, area, &mut y, ("height", height), (Field::ItemSize(1), hot), &mut out);
    } else {
        controls::row(d, t, area, &mut y, "size", &format!("{} × {} mm", crate::number(width * 1000.), crate::number(height * 1000.)));
    }
    y += controls::section(d, t, area.x, y, area.w, "LIES ON", false);
    let on = part.parent.as_deref().and_then(|id| view.edit.doc.parts.iter().find(|p| p.id == id));
    let surface = on.map_or_else(|| "no surface – stands alone".to_string(), |s| s.label.clone().unwrap_or_else(|| s.id.clone()));
    if edits {
        let r = controls::field(d, t, Rect { x: area.x + 62.0, y, w: area.w - 62.0, h: t.size.row - 4.0 }, &surface, ("select", "rest"), true);
        out.push((r, Field::ItemLiesOn));
        y += t.size.row;
        if corner.is_some() {
            controls::label(d, t, area.x, y + (t.size.row - t.size.label * 1.25) * 0.5, "from its corner", t.color.muted);
            for (axis, v) in corner.unwrap_or([0.; 2]).into_iter().enumerate() {
                let r = Rect { x: area.x + 62.0 + axis as f32 * (area.w - 62.0) * 0.5, y, w: (area.w - 62.0) * 0.5 - 4.0, h: t.size.row - 4.0 };
                let rect = controls::field(d, t, r, &format!("{} mm", crate::number(v * 1000.)), ("field", "rest"), false);
                out.push((rect, Field::ItemCorner(axis)));
            }
            y += t.size.row;
        }
    } else {
        controls::row(d, t, area, &mut y, "surface", &surface);
        if let Some([u, v]) = corner {
            controls::row(d, t, area, &mut y, "from its corner", &format!("{} mm · {} mm", crate::number(u * 1000.), crate::number(v * 1000.)));
        }
    }
    y += controls::section(d, t, area.x, y, area.w, "RECOGNITION", false);
    match &recognition {
        Some(prepared) => {
            controls::row(d, t, area, &mut y, "prepared", &format!("{} ({} × {} px)", prepared.image.strip_prefix("image:").unwrap_or(&prepared.image), prepared.source_width_px, prepared.source_height_px));
        }
        None => controls::row(d, t, area, &mut y, "prepared", "none – the printed picture is tracked"),
    }
    if edits {
        let r = Rect { x: area.x + area.w - t.size.row * 1.8, y, w: t.size.row * 1.8, h: t.size.row - 8.0 };
        controls::label(d, t, area.x, y + (t.size.row - t.size.label * 1.25) * 0.5, "made ahead", t.color.muted);
        let rect = controls::switch(d, t, r, !recognition_off);
        out.push((rect, Field::ItemRecognition));
        y += t.size.row;
    } else {
        controls::row(d, t, area, &mut y, "made ahead", if recognition.is_some() && !recognition_off { "on" } else { "off" });
    }
    y += controls::section(d, t, area.x, y, area.w, "SENDS", false);
    for event in ["found", "lost", "tap"] {
        controls::row(d, t, area, &mut y, event, "not woven");
    }
    let r = Rect { x: area.x + area.w - t.size.row * 1.8, y: y + 4.0, w: t.size.row * 1.8, h: t.size.row - 8.0 };
    controls::label(d, t, area.x, y + (t.size.row - t.size.label * 1.25) * 0.5 + 4.0, "in the experience", t.color.muted);
    let rect = controls::switch(d, t, r, enabled);
    out.push((rect, Field::ItemEnabled));
    y += t.size.row + 4.0;
    if edits {
        pills(d, t, area, &mut y, &["Remove"], &[Field::ItemRemove], &mut out);
    }
    out
}

/// The inspector of surface `index` (XD2): its paper preset or own size in mm, lying or on a wall, its place.
fn inspect_surface(d: &mut DrawList, t: &Tokens, area: Rect, view: &SceneView, index: usize, hot: Option<Field>, edits: bool) -> Vec<(Rect, Field)> {
    let mut out = Vec::new();
    let Some(part) = view.edit.doc.parts.get(index) else { return out };
    let PartContent::Surface { width, height } = part.content else { return out };
    let mut y = area.y;
    y += controls::section(d, t, area.x, y, area.w, "SURFACE", true);
    controls::row(d, t, area, &mut y, "id", &part.id);
    if let Some(label) = part.label.as_deref().filter(|l| !l.is_empty()) {
        controls::row(d, t, area, &mut y, "label", label);
    }
    let preset = deck_space::scene_parts::SURFACE_PRESETS.iter().find(|(_, w, h)| (*w - width).abs() < 0.001 && (*h - height).abs() < 0.001);
    let preset_name = preset.map_or("own size", |(name, _, _)| name);
    if edits {
        controls::label(d, t, area.x, y + (t.size.row - t.size.label * 1.25) * 0.5, "preset", t.color.muted);
        let r = controls::field(d, t, Rect { x: area.x + 62.0, y, w: area.w - 62.0, h: t.size.row - 4.0 }, preset_name, ("select", "rest"), true);
        out.push((r, Field::ItemPreset));
        y += t.size.row;
        mm_field(d, t, area, &mut y, ("width", width), (Field::ItemSize(0), hot), &mut out);
        mm_field(d, t, area, &mut y, ("height", height), (Field::ItemSize(1), hot), &mut out);
        controls::label(d, t, area.x, y + (t.size.row - t.size.label * 1.25) * 0.5, "it", t.color.muted);
        let hangs = part.transform.rotation[0].to_radians().cos().abs() < 0.5;
        for (k, rect) in controls::segments(d, t, (area.x + 62.0, y, t.size.row - 4.0), &["lies", "hangs on a wall"], usize::from(hangs), (0., 0.)).into_iter().enumerate() {
            out.push((rect, Field::ItemHang(k)));
        }
        y += t.size.row;
        for (axis, v) in part.transform.position.into_iter().enumerate() {
            let field = Field::Knob(axis);
            let rect = controls::scrub(d, t, Rect { x: area.x, y, w: area.w, h: t.size.row }, &format!("place {}", ["X", "Y", "Z"][axis]), &format!("{} m", crate::number(v)), 0.5, hot == Some(field));
            out.push((rect, field));
            y += t.size.row;
        }
        pills(d, t, area, &mut y, &["Remove"], &[Field::ItemRemove], &mut out);
    } else {
        controls::row(d, t, area, &mut y, "preset", preset_name);
        controls::row(d, t, area, &mut y, "size", &format!("{} × {} mm", crate::number(width * 1000.), crate::number(height * 1000.)));
    }
    out
}

pub fn inspect_part(d: &mut DrawList, t: &Tokens, area: Rect, view: &SceneView, index: usize, hot: Option<Field>, edits: bool) -> Vec<(Rect, Field)> {
    let Some(part) = view.edit.doc.parts.get(index) else { return Vec::new() };
    match part.content {
        PartContent::Target { .. } => return inspect_target(d, t, area, view, index, hot, edits),
        PartContent::Surface { .. } => return inspect_surface(d, t, area, view, index, hot, edits),
        _ => {}
    }
    let mut out = Vec::new();
    let mut y = area.y;
    y += controls::section(d, t, area.x, y, area.w, &part.content.name().to_uppercase(), true);
    controls::row(d, t, area, &mut y, "id", &part.id);
    if let Some(file) = part.content.file() {
        controls::row(d, t, area, &mut y, "file", file);
    }
    if let PartContent::Geo { latitude, longitude, height, facing, target } = &part.content {
        controls::row(d, t, area, &mut y, "latitude", &format!("{latitude}°"));
        controls::row(d, t, area, &mut y, "longitude", &format!("{longitude}°"));
        if let Some(h) = height {
            controls::row(d, t, area, &mut y, "above the floor", &format!("{} m", crate::number(*h)));
        }
        if let Some(f) = facing {
            controls::row(d, t, area, &mut y, "facing", &format!("{f}° from north"));
        }
        if let Some(target) = target {
            controls::row(d, t, area, &mut y, "marker", target);
        }
    }
    if let PartContent::Light { colour, intensity, soft, shots } = &part.content {
        // #1187: a light kept for some camera shots (the storyboard's per-shot light) says which, and how soft it is
        if let Some(soft) = soft {
            controls::row(d, t, area, &mut y, "soft", &crate::number(*soft));
        }
        if !shots.is_empty() {
            controls::row(d, t, area, &mut y, "lights shots", &shots.join(", "));
        }
        if edits {
            let field = Field::Knob(9);
            let rect = controls::scrub(d, t, Rect { x: area.x, y, w: area.w, h: t.size.row }, "Intensity", &crate::number(*intensity), 0.5, hot == Some(field));
            out.push((rect, field));
            y += t.size.row;
            for (channel, v) in colour.iter().enumerate() {
                let field = Field::Knob(10 + channel);
                let rect = controls::scrub(d, t, Rect { x: area.x, y, w: area.w, h: t.size.row }, &format!("Colour {}", ["R", "G", "B"][channel]), &crate::number(*v), 0.5, hot == Some(field));
                out.push((rect, field));
                y += t.size.row;
            }
        } else {
            controls::row(d, t, area, &mut y, "intensity", &crate::number(*intensity));
            controls::row(d, t, area, &mut y, "colour", &format!("{} {} {}", crate::number(colour[0]), crate::number(colour[1]), crate::number(colour[2])));
        }
    }
    controls::row(d, t, area, &mut y, "parent", part.parent.as_deref().unwrap_or("Scene root"));
    let anchor = !part.content.free();
    if edits && !anchor {
        pills(d, t, area, &mut y, &["Set group", "Remove"], &[Field::Parent, Field::ItemRemove], &mut out);
    }
    let tr = &part.transform;
    for (group, (name, values)) in [("Position", tr.position), ("Rotation", tr.rotation), ("Scale", tr.scale)].into_iter().enumerate() {
        if anchor && group == 2 {
            continue;
        }
        for (axis, v) in values.into_iter().enumerate() {
            if y + t.size.row > area.y + area.h { return out; }
            let field = Field::Knob(group * 3 + axis);
            let label = format!("{name} {}", ["X", "Y", "Z"][axis]);
            if edits {
                let rect = controls::scrub(d, t, Rect { x: area.x, y, w: area.w, h: t.size.row }, &label, &crate::number(v), 0.5, hot == Some(field));
                out.push((rect, field));
                y += t.size.row;
            } else {
                controls::row(d, t, area, &mut y, &label, &crate::number(v));
            }
        }
    }
    if edits && anchor {
        pills(d, t, area, &mut y, &["Remove"], &[Field::ItemRemove], &mut out);
    }
    out
}

/// The inspector of video node `v`: its kind, where it plays, its knobs as the scene sets them.
pub fn inspect_video(d: &mut DrawList, t: &Tokens, area: Rect, view: &SceneView, v: usize, hot: Option<Field>) -> Vec<(Rect, Field)> {
    let mut out = Vec::new();
    let e = &view.edit;
    let Some(n) = e.doc.nodes.get(v) else {
        return out;
    };
    let mut y = area.y;
    y += controls::section(d, t, area.x, y, area.w, "VIDEO", true);
    controls::row(d, t, area, &mut y, "id", &n.id);
    controls::row(d, t, area, &mut y, "kind", &n.kind);
    controls::row(d, t, area, &mut y, "plays at", e.plays_at(v).as_deref().unwrap_or("nowhere"));
    pills(d, t, area, &mut y, &["Remove", "Play at", "Open"], &[Field::Remove, Field::Plays, Field::Asset], &mut out);
    let knobs = e.video_knobs(v);
    if knobs.is_empty() {
        return out;
    }
    y += controls::section(d, t, area.x, y, area.w, "KNOBS", false);
    let row = t.size.row;
    for (i, k) in knobs.iter().enumerate() {
        if y + row > area.y + area.h {
            break;
        }
        let x_w = if k.set { row } else { 0.0 };
        let f = crate::fraction(k.value, k.min, k.max, k.log);
        let value = format!("{}{}", crate::number(k.value), if k.unit.is_empty() { String::new() } else { format!(" {}", k.unit) });
        let bar = controls::scrub(d, t, Rect { x: area.x, y, w: area.w - x_w, h: row }, &k.param, &value, f, hot == Some(Field::Knob(i)));
        out.push((bar, Field::Knob(i)));
        if k.set {
            let r = Rect { x: area.x + area.w - row, y, w: row, h: row };
            d.text(r.x + row * 0.35, y + (row - t.size.font * 1.25) * 0.5, t.size.font, "×", t.color.muted);
            out.push((r, Field::Clear(i)));
        }
        y += row;
    }
    out
}

/// a layer's handle on the stage: its picture's name and its depth
pub fn layer_handle(l: &deck_space::Layer) -> String {
    format!("{} · {}", layer_name(l), depth_words(l.depth))
}

/// The inspector of layer `l`: its picture (picked or typed), its anchor, where it lies, Remove, its depth
/// as a scrub bar.
pub fn inspect_layer(d: &mut DrawList, t: &Tokens, area: Rect, view: &SceneView, l: usize, hot: Option<Field>) -> Vec<(Rect, Field)> {
    let mut out = Vec::new();
    let e = &view.edit;
    let Some(layer) = e.doc.stage.layers.get(l) else {
        return out;
    };
    let mut y = area.y;
    y += controls::section(d, t, area.x, y, area.w, "PARALLAX LAYER", true);
    for (name, value, field) in [("picture", layer.image.as_deref().unwrap_or("Choose a picture"), Field::Picture), ("covers", layer.anchor.word(), Field::Anchor)] {
        let top = y;
        controls::row(d, t, area, &mut y, name, value);
        out.push((Rect { x: area.x, y: top, w: area.w, h: y - top }, field));
    }
    let place = if layer.depth < 0.0 { "in front of the 3D" } else { "behind the 3D" };
    controls::row(d, t, area, &mut y, "lies", &format!("{} · {place}", depth_words(layer.depth)));
    pills(d, t, area, &mut y, &["Type path", "Clear", "Remove"], &[Field::Fill, Field::Empty, Field::Remove], &mut out);
    y += controls::section(d, t, area.x, y, area.w, "KNOBS", false);
    let row = t.size.row;
    for (i, k) in e.layer_knobs(l).iter().enumerate() {
        let f = crate::fraction(k.value, k.min, k.max, k.log);
        let bar = controls::scrub(d, t, Rect { x: area.x, y, w: area.w, h: row }, &k.param, &format!("{} {}", crate::number(k.value), k.unit), f, hot == Some(Field::Knob(i)));
        out.push((bar, Field::Knob(i)));
        y += row;
    }
    out
}

/// a layer's depth knob dragged by `dx` from `v0`: the core moves it
pub fn layer_knob_to(view: &mut SceneView, l: usize, i: usize, dx: f32, v0: f32) {
    let Some(k) = view.edit.layer_knobs(l).get(i).cloned() else {
        return;
    };
    let _ = view.edit.move_layer(l, crate::scrub(v0, dx, k.min, k.max, k.log));
}

impl crate::App {
    /// layer `l`'s picture as typed: a media path, or empty = an empty place again
    pub(crate) fn scene_layer(&mut self, l: usize, text: &str) {
        let (x, y) = self.cursor;
        let Some(view) = self.scene.as_mut() else {
            return;
        };
        let path = Some(text.trim()).filter(|p| !p.is_empty());
        let done = view.edit.fill_layer(l, path);
        self.scene_changed(done, path.map_or_else(|| "the layer is an empty place".to_string(), |p| format!("{p} fills the layer")), x, y);
    }

    /// an item's printed width (axis 0) or height (axis 1) typed in millimetres – the scene keeps metres underneath
    pub(crate) fn scene_item_size(&mut self, i: usize, axis: usize, text: &str) {
        let (x, y) = self.cursor;
        let Some(view) = self.scene.as_mut() else { return };
        let Ok(mm) = text.trim().parse::<f32>() else { return self.refuse("type the size in millimetres".into(), x, y) };
        let Some((mut w, mut h)) = view.edit.doc.parts.get(i).and_then(|p| match p.content {
            PartContent::Surface { width, height } | PartContent::Target { width, height, .. } => Some((width, height)),
            _ => None,
        }) else { return };
        if axis == 0 { w = mm / 1000. } else { h = mm / 1000. }
        let done = view.edit.set_item_size(i, w, h);
        self.scene_changed(done, format!("{} × {} mm", crate::number(w * 1000.), crate::number(h * 1000.)), x, y);
    }

    /// a target's corner on its surface typed in millimetres (0 = right, 1 = down)
    pub(crate) fn scene_item_corner(&mut self, i: usize, axis: usize, text: &str) {
        let (x, y) = self.cursor;
        let Some(view) = self.scene.as_mut() else { return };
        let Ok(mm) = text.trim().parse::<f32>() else { return self.refuse("type the place in millimetres".into(), x, y) };
        let Some(mut c) = view.edit.doc.parts.get(i).and_then(|p| match p.content {
            PartContent::Target { corner, .. } => corner,
            _ => None,
        }) else { return };
        c[axis] = mm / 1000.;
        let done = view.edit.set_target_corner(i, c);
        self.scene_changed(done, format!("{} mm · {} mm", crate::number(c[0] * 1000.), crate::number(c[1] * 1000.)), x, y);
    }
}

/// a video knob dragged by `dx` from `v0`: the core sets it
pub fn video_knob_to(view: &mut SceneView, v: usize, i: usize, dx: f32, v0: f32) {
    let Some(k) = view.edit.video_knobs(v).get(i).cloned() else {
        return;
    };
    let x = crate::scrub(v0, dx, k.min, k.max, k.log);
    let _ = view.edit.set_video(v, &k.param, x);
}

/// the fillers offered without a book: what the deck's core rigs stand for
fn fallback_fillers() -> Vec<String> {
    deck_space::rig::bundle::CORE.iter().filter_map(|(s, _)| FillerRef::of_rig(s)).collect()
}

impl crate::App {
    fn scene_menu(&mut self, ta: Typeahead, pick: Pick) {
        self.menu = Some(crate::Menu { ta, from: None, far: None, rigs: false, add: Vec::new(), far_new: None, scene: Some(pick), preset: None });
    }

    /// the scene's parts onto the stage – through the phone when the tool says so (tracked poses, what stands on a
    /// target not found is not drawn)
    pub(crate) fn apply_scene_parts(&mut self) {
        let Some(view) = self.scene.as_ref() else { return };
        if view.phone {
            self.stage.space.set_parts_found(&view.edit.doc.parts, &view.tracking);
        } else {
            self.stage.space.set_parts(&view.edit.doc.parts);
        }
    }

    /// the tools pill's "through the phone" (XD1)
    pub(crate) fn scene_phone(&mut self, on: bool) {
        let Some(view) = self.scene.as_mut() else { return };
        view.phone = on;
        self.apply_scene_parts();
        self.note(if on { "through the phone: a found target carries what stands on it".into() } else { "the editor view".into() });
    }

    /// #1212: the deck scenes whose targets a rig's list offers: the scene open on the stage, then those the open
    /// chapter shows (its held drafts), each once with its enabled targets
    pub(crate) fn target_scenes(&self) -> Vec<deck_spores::registry::SceneTargets> {
        use deck_spores::results::story as result_story;
        let mut scenes: Vec<deck_spores::registry::SceneTargets> = Vec::new();
        if let Some(view) = self.scene.as_ref() {
            scenes.push(deck_spores::registry::SceneTargets { scene: view.edit.doc.id.clone(), targets: result_story::scene_targets(&view.edit.doc) });
        }
        let story = &self.story_editor.story;
        for id in story.canvas_doc().map(result_story::shown_scenes).unwrap_or_default() {
            if scenes.iter().any(|known| known.scene == id) {
                continue;
            }
            let targets = story.scene_draft(&id)
                .and_then(|draft| deck_space::scene_document::SceneDocument::from_value(draft.clone()).ok())
                .map(|scene| result_story::scene_targets(&scene))
                .unwrap_or_default();
            scenes.push(deck_spores::registry::SceneTargets { scene: id, targets });
        }
        scenes.retain(|scene| !scene.targets.is_empty());
        scenes
    }

    /// the selected target found or lost by hand – the same `apply` the phone adapter feeds (deck-space scene_targets.rs)
    pub(crate) fn scene_found_by_hand(&mut self) {
        let (x, y) = self.cursor;
        let Some(view) = self.scene.as_mut() else { return };
        let Some(id) = view.sel_target().map(str::to_string) else {
            return self.refuse("pick a target in the tree first".into(), x, y);
        };
        let found = view.tracking.seen(&id);
        let input = if found {
            deck_space::scene_targets::TargetInput::Lost { target: id.clone() }
        } else {
            deck_space::scene_targets::TargetInput::Found { target: id.clone(), pose: None }
        };
        match view.tracking.apply(&view.edit.doc, input) {
            Some(event) => {
                self.apply_scene_parts();
                let said = format!("{} {event:?}", id).to_lowercase();
                // the open chapter's weaves listening to this target's event play (#1140): the same chapter
                // draft save as every canvas edit; a chapter that does not show the scene stays untouched
                let story = &mut self.story_editor.story;
                let heard_in_chapter = event.clone();
                let played = story.chapter_key().map(|key| key.address()).is_some_and(|chapter| {
                    story.edit_chapter("Hear a target", move |doc| {
                        deck_spores::results::story::hear_target(doc, &chapter, &heard_in_chapter).ok().filter(|heard| *heard).map(|_| ())
                    })
                });
                // the same event on the rig's and the show's canvases (#1212): the playing rig's target world nodes
                // start their patches, the show's rows whose canvas listens to it fire on the next frame
                let rig = self.stage.target_input(&event).unwrap_or(0);
                let rows = self.show.sub.hear_target(&event);
                let mut heard = Vec::new();
                if played {
                    heard.push("the chapter's weave played".to_string());
                }
                if rig > 0 {
                    heard.push(format!("the rig started {rig} patch(es)"));
                }
                if !rows.is_empty() {
                    heard.push(format!("the show fires {}", rows.join(", ")));
                }
                self.note(if heard.is_empty() { said } else { format!("{said} \u{2014} {}", heard.join(", ")) });
            }
            None => self.note(if found { format!("{id}: already lost") } else { format!("{id}: stays silent (off or unknown)") }),
        }
    }

    /// the tree footer's plus: what fits the picked level – everything at the scene itself, a picked slot the slot
    /// kinds, a video node the video kinds, a layer the parallax ones, a part the parts (#1123)
    pub(crate) fn scene_add(&mut self, x: f32, y: f32) {
        let Some(view) = self.scene.as_ref() else { return };
        let Some((list, items, disabled)) = adding_at(view.sel, view) else {
            return self.refuse("a member is authored, not added here: nothing fits this level".into(), x, y);
        };
        self.scene_menu(Typeahead::new(items, x, y).with_disabled(disabled), Pick::Add(list));
    }

    /// a change the core made or refused: the members again and the stage, or the core's words
    pub(crate) fn scene_changed(&mut self, done: Result<(), String>, said: String, x: f32, y: f32) {
        let Some(view) = self.scene.as_mut() else {
            return;
        };
        match done.and_then(|()| view.refresh()) {
            Ok(()) => {
                self.end_pick();
                self.replay_scene();
                self.note(said);
            }
            Err(why) => self.refuse(why, x, y),
        }
    }

    /// a field of a slot's or a video node's inspector pressed
    pub(crate) fn scene_field(&mut self, f: Field, x: f32, y: f32) {
        let Some(view) = self.scene.as_mut() else {
            return;
        };
        match (f, view.sel) {
            (Field::UpdatePlacements, Part::Scene) => self.scene_placement_updates(x, y),
            (Field::Slot(_), _) => self.note("drop a module from the library on the slot".into()),
            (Field::Detach(i), _) => {
                if let Some(on) = crate::scene::member_slots(view) {
                    self.slot_detach(on, i, x, y);
                }
            }
            (Field::Fact(i), Part::Slot(s)) => {
                let Some(fact) = view.edit.question(s, &[]).and_then(|q| q.facts.get(i).map(|(f, _)| f.clone())) else {
                    return;
                };
                let done = view.edit.flip(s, &fact);
                self.scene_changed(done, format!("fill: {}", fact.word()), x, y);
            }
            (Field::Fill, Part::Slot(s)) => self.scene_book(s, Ask::Fill, x, y),
            (Field::Refs, Part::Slot(s)) => self.scene_book(s, Ask::Ref, x, y),
            (Field::Parent, Part::Slot(s)) => self.scene_book(s, Ask::Parent, x, y),
            (Field::Empty, Part::Slot(s)) => {
                let done = view.edit.empty(s);
                self.scene_changed(done, "the slot is empty: its spot stays empty".into(), x, y);
            }
            (Field::Plays, Part::Video(v)) => {
                let targets = view.edit.targets(v);
                let items = targets.iter().enumerate().map(|(id, t)| Item { id, label: t.clone(), detail: if t == SCREEN { "the window".into() } else { "a video input".into() } }).collect();
                self.scene_menu(Typeahead::new(items, x, y), Pick::Plays(v, targets));
            }
            (Field::Parent, Part::Free(i)) if !self.play.playing() => {
                let mut groups = vec![None];
                groups.extend(view.edit.doc.parts.iter().enumerate().filter(|(j, p)| *j != i && p.can_parent()).map(|(_, p)| Some(p.id.clone())));
                let items = groups.iter().enumerate().map(|(id, group)| {
                    let label = group.as_deref().map_or("Scene root".to_string(), |id| view.edit.doc.parts.iter().find(|p| p.id == id).map(|p| p.label.clone().unwrap_or_else(|| p.id.clone())).unwrap_or_else(|| id.to_string()));
                    Item { id, label, detail: String::new() }
                }).collect();
                self.scene_menu(Typeahead::new(items, x, y), Pick::Group(i, groups));
            }
            (Field::ItemImage, Part::Free(i)) if !self.play.playing() => self.pick_item_image(i),
            (Field::ItemImageClear, Part::Free(i)) => {
                let done = view.edit.set_target_image(i, String::new());
                self.scene_changed(done, "the printed image is off – a Library pick sets it".into(), x, y);
            }
            (Field::ItemSize(axis), Part::Free(i)) => {
                let Some(part) = view.edit.doc.parts.get(i) else { return };
                let now = match &part.content {
                    PartContent::Surface { width, height } | PartContent::Target { width, height, .. } => *[width, height].get(axis).unwrap_or(&&0.) * 1000.,
                    _ => return,
                };
                self.begin_edit(crate::Editing::SceneItemSize(i, axis), crate::Hit::SceneField(f), crate::number(now));
            }
            (Field::ItemCorner(axis), Part::Free(i)) => {
                let now = view.edit.doc.parts.get(i).and_then(|p| match &p.content {
                    PartContent::Target { corner: Some(c), .. } => Some(c[axis] * 1000.),
                    _ => None,
                }).unwrap_or_default();
                self.begin_edit(crate::Editing::SceneItemCorner(i, axis), crate::Hit::SceneField(f), crate::number(now));
            }
            (Field::ItemLiesOn, Part::Free(i)) if !self.play.playing() => {
                let mut surfaces = vec![None];
                surfaces.extend(view.edit.doc.parts.iter().enumerate().filter(|(j, p)| *j != i && matches!(p.content, PartContent::Surface { .. })).map(|(_, p)| Some(p.id.clone())));
                if surfaces.len() == 1 {
                    return self.refuse("no surface in the scene yet – add one first".into(), x, y);
                }
                let items = surfaces.iter().enumerate().map(|(id, s)| {
                    let label = s.as_deref().map_or("no surface – stands alone".to_string(), |id| view.edit.doc.parts.iter().find(|p| p.id == id).and_then(|p| p.label.clone()).unwrap_or_else(|| id.to_string()));
                    Item { id, label, detail: String::new() }
                }).collect();
                self.scene_menu(Typeahead::new(items, x, y), Pick::LiesOn(i, surfaces));
            }
            (Field::ItemPreset, Part::Free(i)) => {
                let items = deck_space::scene_parts::SURFACE_PRESETS.iter().enumerate().map(|(id, (name, w, h))| Item { id, label: (*name).to_string(), detail: format!("{} × {} mm", crate::number(w * 1000.), crate::number(h * 1000.)) }).collect();
                self.scene_menu(Typeahead::new(items, x, y), Pick::SurfacePreset(i));
            }
            (Field::ItemHang(k), Part::Free(i)) => {
                let Some(mut tr) = view.edit.doc.parts.get(i).map(|p| p.transform) else { return };
                tr.rotation[0] = if k == 1 { 90. } else { 0. };
                let done = view.edit.set_part_transform(i, tr);
                self.scene_changed(done, if k == 1 { "hangs on a wall".into() } else { "lies".into() }, x, y);
            }
            (Field::ItemRecognition, Part::Free(i)) => {
                let now = view.edit.doc.parts.get(i).and_then(|p| match p.content { PartContent::Target { recognition_off, .. } => Some(recognition_off), _ => None }).unwrap_or(false);
                let done = view.edit.set_target_recognition_off(i, !now);
                self.scene_changed(done, if now { "the prepared data is used".into() } else { "the printed picture is tracked".into() }, x, y);
            }
            (Field::ItemEnabled, Part::Free(i)) => {
                let now = view.edit.doc.parts.get(i).and_then(|p| match p.content { PartContent::Target { enabled, .. } => Some(enabled), _ => None }).unwrap_or(true);
                let done = view.edit.set_target_enabled(i, !now);
                self.scene_changed(done, if now { "out of the experience – its place and children stay".into() } else { "in the experience".into() }, x, y);
            }
            (Field::ItemRemove, Part::Free(i)) => {
                let done = view.edit.remove_part(i);
                if done.is_ok() {
                    view.sel = Part::Scene;
                }
                self.scene_changed(done, "the item left the scene".into(), x, y);
            }
            (Field::Remove, Part::Slot(s)) => {
                let done = view.edit.remove_slot(s);
                view.sel = Part::Scene;
                self.scene_changed(done, "the slot left the scene".into(), x, y);
            }
            (Field::Asset, Part::Video(v)) => self.open_video_use(v),
            (Field::Remove, Part::Video(v)) => {
                let done = view.edit.remove_video(v);
                view.sel = Part::Scene;
                self.scene_changed(done, "the video node left the scene".into(), x, y);
            }
            (Field::Remove, Part::Layer(l)) => {
                let done = view.edit.remove_layer(l);
                view.sel = Part::Scene;
                self.scene_changed(done, "the layer left the stage".into(), x, y);
            }
            (Field::Picture, Part::Layer(l)) if !self.play.playing() => self.pick_layer_picture(l),
            (Field::Picture | Field::Fill, Part::Layer(l)) => {
                let now = view.edit.doc.stage.layers.get(l).and_then(|layer| layer.image.clone()).unwrap_or_default();
                self.begin_edit(crate::Editing::SceneLayer(l), crate::Hit::SceneField(Field::Picture), now);
            }
            (Field::Empty, Part::Layer(l)) => self.scene_layer(l, ""),
            (Field::Anchor, Part::Layer(l)) => {
                let Some(now) = view.edit.doc.stage.layers.get(l).map(|layer| layer.anchor) else { return };
                let next = Anchor::ALL[(Anchor::ALL.iter().position(|a| *a == now).unwrap_or(0) + 1) % Anchor::ALL.len()];
                let done = view.edit.anchor_layer(l, next);
                self.scene_changed(done, format!("the layer covers {} of the view", if next == Anchor::Full { "all" } else { next.word() }), x, y);
            }
            (Field::AddStack, Part::Scene) => {
                let done = view.edit.add_stack();
                let said = done.as_ref().map_or_else(|_| String::new(), |n| format!("the parallax stack: {n} empty layers – drop pictures on their handles"));
                self.scene_changed(done.map(|_| ()), said, x, y);
            }
            (Field::AddLayer, Part::Scene) => {
                let done = view.edit.add_layer(4.0, Anchor::Full);
                if let Ok(l) = done {
                    view.sel = Part::Layer(l);
                }
                self.scene_changed(done.map(|_| ()), "an empty layer 4 m behind".into(), x, y);
            }
            (Field::BackgroundColour, Part::Scene) => self.colour_open(crate::colour::Target::Scene),
            (Field::Background, Part::Scene) => {
                let now = view.edit.doc.stage.background.as_ref().map_or("", |b| b.text()).to_string();
                self.begin_edit(crate::Editing::SceneBackground, crate::Hit::SceneField(Field::Background), now);
            }
            _ => {}
        }
    }

    /// The book's entries slot `s` asks for – of the kinds it takes (a preview, a reference of its list) or a character or
    /// persona (its parent) – with the core's sentence beside a preview it does not admit; without a book what the deck's
    /// core rigs stand for, and why inside.
    fn scene_book(&mut self, s: usize, ask: Ask, x: f32, y: f32) {
        self.book.poll();
        let why = self.book_why();
        let Some(fill) = self.scene.as_ref().and_then(|v| v.edit.doc.holders.get(s)?.fill.clone()) else {
            return;
        };
        let kinds = match ask {
            Ask::Parent => vec![AddressKind::Character, AddressKind::Persona],
            _ => fill.kind.clone(),
        };
        let (refs, labels): (Vec<String>, Vec<String>) = match self.book.book.as_ref() {
            Some(b) => b.find("", &kinds, crate::LOCALE).into_iter().filter_map(|i| Some((b.entry(i)?.r#ref.clone(), b.chain(i, crate::LOCALE)))).unzip(),
            None => fallback_fillers().into_iter().filter(|r| FillerRef::parse(r).is_ok_and(|f| kinds.contains(&f.kind))).map(|r| (r.clone(), r)).unzip(),
        };
        let detail = |r: &String| match ask {
            Ask::Fill => fill.admits(r).err().unwrap_or_else(|| r.clone()),
            Ask::Ref if fill.refs.contains(r) => format!("{r} · on the list"),
            Ask::Parent if fill.parent.as_ref() == Some(r) => format!("{r} · its parent"),
            _ => r.clone(),
        };
        let items = refs.iter().zip(labels).enumerate().map(|(id, (r, label))| Item { id, label, detail: detail(r) }).collect();
        let mut ta = Typeahead::new(items, x, y);
        if let Some(w) = why {
            ta = ta.with_note(w);
        }
        self.scene_menu(ta, Pick::Book(s, ask, refs));
    }

    fn scene_placement_updates(&mut self, x: f32, y: f32) {
        let Some(view) = self.scene.as_ref() else { return };
        let updates = match view.placement_updates(self.show.api()) {
            Ok(updates) => updates,
            Err(why) => return self.refuse(why, x, y),
        };
        if updates.is_empty() {
            self.note("No placement updates available".into());
            return;
        }
        let items = updates.iter().enumerate().map(|(id, update)| Item {
            id,
            label: update.label.clone(),
            detail: format!("{} differences", update.differences.len()),
        }).collect();
        self.scene_menu(Typeahead::new(items, x, y), Pick::PlacementList(updates));
    }

    fn scene_placement_diff(&mut self, update: deck_space::placement_edit::Update, x: f32, y: f32) {
        let mut items = Vec::new();
        for (path, values) in &update.differences {
            for line in [path, values] {
                let characters: Vec<_> = line.chars().collect();
                for chunk in characters.chunks(34) {
                    items.push(Item { id: items.len(), label: chunk.iter().collect(), detail: String::new() });
                }
            }
        }
        items.push(Item { id: usize::MAX, label: "Apply update".into(), detail: String::new() });
        let menu = Typeahead::new(items, x, y).with_note(format!("Changes to {}", update.label));
        self.scene_menu(menu, Pick::PlacementDiff(Box::new(update)));
    }

    /// a row of the scene's typeahead chosen
    pub(crate) fn scene_pick(&mut self, pick: Pick, id: usize, x: f32, y: f32) {
        if let Pick::Points(p, list) = pick {
            if let Some(to) = list.into_iter().nth(id) {
                self.dop_pointed(p, to, x, y);
            }
            return;
        }
        let Some(view) = self.scene.as_mut() else {
            return;
        };
        let (done, said) = match pick {
            Pick::Group(i, groups) => {
                let Some(parent) = groups.get(id) else { return };
                (view.edit.set_part_parent(i, parent.clone()), "group membership updated".into())
            }
            Pick::LiesOn(i, surfaces) => {
                let Some(surface) = surfaces.get(id) else { return };
                (view.edit.set_part_parent(i, surface.clone()), surface.as_ref().map_or("stands alone".into(), |s| format!("lies on {s}")))
            }
            Pick::SurfacePreset(i) => {
                let Some((name, w, h)) = deck_space::scene_parts::SURFACE_PRESETS.get(id) else { return };
                (view.edit.set_item_size(i, *w, *h), format!("{name}: {} × {} mm", crate::number(w * 1000.), crate::number(h * 1000.)))
            }
            Pick::PlacementList(updates) => {
                if let Some(update) = updates.into_iter().nth(id) { self.scene_placement_diff(update, x, y); }
                return;
            }
            Pick::PlacementDiff(update) => {
                if id != usize::MAX {
                    self.scene_placement_diff(*update, x, y);
                    return;
                }
                let done = view.confirm_placement(self.show.api(), &update);
                (done, format!("{} updated", update.label))
            }
            Pick::Add(list) => match list.get(id) {
                Some(Adding::Slot(k)) => match view.edit.add_slot(*k) {
                    Ok(s) => {
                        view.sel = Part::Slot(s);
                        (Ok(()), format!("a slot for {} – fill it to preview it", fill_words(view.edit.doc.holders[s].fill.as_ref().expect("a slot"))))
                    }
                    Err(e) => (Err(e), String::new()),
                },
                Some(Adding::Target | Adding::Surface | Adding::Geo) => {
                    let content = match list.get(id) {
                        Some(Adding::Target) => PartContent::Target { width: 0.297, height: 0.420, image: String::new(), corner: None, enabled: true, recognition: None, recognition_off: false },
                        Some(Adding::Geo) => PartContent::Geo { latitude: 0., longitude: 0., height: None, facing: None, target: None },
                        _ => PartContent::Surface { width: 0.210, height: 0.297 },
                    };
                    let done = view.edit.add_part(content, [0.; 3], None).map(|i| view.sel = Part::Free(i));
                    (done, "experience item added".into())
                }
                Some(kind @ (Adding::Light | Adding::Group)) => {
                    let content = match kind {
                        Adding::Light => PartContent::Light { colour: [1.; 3], intensity: 1., soft: None, shots: Vec::new() },
                        _ => PartContent::Group,
                    };
                    let at = if *kind == Adding::Group { [0.; 3] } else { self.stage.space.camera.target.to_array() };
                    // picked on a part that holds parts (a group): the new item stands under it
                    let parent = match view.sel {
                        Part::Free(i) => view.edit.doc.parts.get(i).filter(|p| p.can_parent()).map(|p| p.id.clone()),
                        _ => None,
                    };
                    let done = view.edit.add_part(content, at, parent.clone()).map(|i| view.sel = Part::Free(i));
                    (done, parent.map_or_else(|| "scene part added".into(), |p| format!("added under {p}")))
                }
                Some(Adding::Video(k)) => match view.edit.add_video(k) {
                    Ok(v) => {
                        view.sel = Part::Video(v);
                        let at = view.edit.plays_at(v).unwrap_or_else(|| "nowhere yet – Play at".into());
                        (Ok(()), format!("{k} plays at {at}"))
                    }
                    Err(e) => (Err(e), String::new()),
                },
                Some(Adding::Stack) => match view.edit.add_stack() {
                    Ok(n) => (Ok(()), format!("the parallax stack: {n} empty layers – drop pictures on their handles")),
                    Err(e) => (Err(e), String::new()),
                },
                Some(Adding::Layer) => match view.edit.add_layer(4.0, Anchor::Full) {
                    Ok(l) => {
                        view.sel = Part::Layer(l);
                        (Ok(()), "an empty layer 4 m behind".into())
                    }
                    Err(e) => (Err(e), String::new()),
                },
                None => return,
            },
            Pick::Book(s, ask, refs) => {
                let Some(r) = refs.get(id).cloned() else {
                    return;
                };
                match ask {
                    Ask::Fill => (view.edit.fill(s, &r), format!("previewed by {r}")),
                    Ask::Ref => (view.edit.flip(s, &FillFact::Ref(r.clone())), format!("fill: one of … {r}")),
                    Ask::Parent => (view.edit.flip(s, &FillFact::Parent(r.clone())), format!("fill: below {r}")),
                }
            }
            Pick::Plays(v, targets) => {
                let Some(target) = targets.get(id) else {
                    return;
                };
                (view.edit.play_at(v, target), format!("plays at {target}"))
            }
            // answered above, before the scene is borrowed
            Pick::Points(..) => return,
        };
        self.scene_changed(done, said, x, y);
    }

    /// A check run's `--member` steps, `+` between: `slot:<kind>[=<filler>]` adds a slot (previewed), `video:<kind>` a
    /// video node, any other word selects that slot or video node by its id.
    pub(crate) fn script_parts(&mut self, spec: &str) {
        if self.frames != 75 {
            return;
        }
        let (x, y) = self.cursor;
        let (mut orbit, mut camera) = (None, false);
        for step in spec.split('+').map(str::trim) {
            let Some(view) = self.scene.as_mut() else {
                return;
            };
            let done = if step == "camera" {
                camera = true;
                Ok(())
            } else if step == "stack" {
                view.edit.add_stack().map(|_| ())
            } else if let Some(fill) = step.strip_prefix("fill:") {
                let (l, path) = fill.split_once('=').unwrap_or((fill, ""));
                l.parse::<usize>().map_err(|e| e.to_string()).and_then(|l| view.edit.fill_layer(l, Some(path)).map(|()| view.sel = Part::Layer(l)))
            } else if let Some(part) = step.strip_prefix("part:") {
                view.edit.doc.parts.iter().position(|p| p.id == part)
                    .ok_or_else(|| format!("no scene part '{part}'")).map(|i| view.sel = Part::Free(i))
            } else if let Some(depth) = step.strip_prefix("layer:") {
                depth.parse::<f32>().map_err(|e| e.to_string()).and_then(|d| view.edit.add_layer(d, Anchor::Full)).map(|l| view.sel = Part::Layer(l))
            } else if let Some(typed) = step.strip_prefix("background:") {
                view.edit.set_background(typed).map(|_| ())
            } else if let Some(by) = step.strip_prefix("orbit:") {
                orbit = by.split_once(',').and_then(|(dx, dy)| Some((dx.trim().parse::<f32>().ok()?, dy.trim().parse::<f32>().ok()?)));
                Ok(())
            } else if let Some(rest) = step.strip_prefix("slot:") {
                let (kind, filler) = rest.split_once('=').map_or((rest, None), |(k, f)| (k, Some(f)));
                let kind = HOLDER_KINDS.iter().find(|k| k.as_str() == kind).copied().ok_or(format!("no slot kind {kind}"));
                kind.and_then(|k| view.edit.add_slot(k)).and_then(|s| filler.map_or(Ok(()), |f| view.edit.fill(s, f)))
            } else if let Some(kind) = step.strip_prefix("video:") {
                view.edit.add_video(kind).map(|_| ())
            } else {
                let e = &view.edit;
                let slot = e.doc.holders.iter().position(|h| h.id == step && h.is_placeholder()).map(Part::Slot);
                let video = e.videos().into_iter().find(|&i| e.doc.nodes[i].id == step).map(Part::Video);
                view.sel = slot.or(video).unwrap_or(Part::Scene);
                Ok(())
            };
            if let Err(why) = done {
                self.refuse(why, x, y);
            }
        }
        self.scene_changed(Ok(()), "the scene's slots, video and layers".into(), x, y);
        if camera {
            self.stage.space.look_through_scene();
        }
        if let Some((dx, dy)) = orbit {
            self.stage.space.camera.drag(dx, dy);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::build::SceneOpen;
    use deck_space::scene_document::SceneDocument;

    fn duet() -> SceneOpen {
        let mut doc = SceneDocument::new("duet", "Duet", vec!["catpope".into()]);
        doc.recast(&["character:catpope".into()]);
        SceneOpen { doc, base: Some(3), kept: None, note: None, save: None }
    }

    #[test]
    fn layer_picture_target_rejects_another_scene_and_a_reindexed_stack() {
        let (mut view, _, _) = SceneView::open(duet(), None).unwrap();
        view.edit.add_stack().unwrap();
        view.sel = Part::Layer(1);
        let target = crate::slots::LayerTarget::capture(&view, 1).unwrap();
        assert!(target.matches(&view));
        let mut other = duet();
        other.doc.id = "other".into();
        other.doc.stage.layers = view.edit.doc.stage.layers.clone();
        let (mut other, _, _) = SceneView::open(other, None).unwrap();
        other.sel = Part::Layer(1);
        assert!(!target.matches(&other));
        view.edit.remove_layer(0).unwrap();
        assert!(!target.matches(&view));
    }

    /// the panel model: Add offers the slot kinds, the built video kinds and the layers; a slot added shows its filter as chips and its
    /// preview, filled through the core it plays; a video node shows where it plays and its knobs
    #[test]
    fn a_slot_and_a_video_node_in_the_scenes_panel() {
        let (mut view, _, _) = SceneView::open(duet(), None).expect("it plays");
        let (list, items) = adding(&view);
        assert_eq!(list.len() + 2, items.len(), "the two section headers take a row");
        assert_eq!(items.first().map(|i| i.label.as_str()), Some("Experience items"));
        assert!(items.iter().any(|i| i.label == "As in any scene"));
        assert!(items.iter().any(|i| i.label == "Target") && items.iter().any(|i| i.label == "Surface") && items.iter().any(|i| i.label == "Geo location marker"));
        assert!(items.iter().any(|i| i.label == "slot · character") && items.iter().any(|i| i.label == "video · test_pattern") && items.iter().any(|i| i.label == "layers · parallax stack") && items.iter().any(|i| i.label == "layer · empty"));
        let s = view.edit.add_slot(AddressKind::Item).unwrap();
        view.sel = Part::Slot(s);
        let (mut d, t) = (DrawList::new(0.6), Tokens::default());
        let area = Rect { x: 0.0, y: 0.0, w: 320.0, h: 2000.0 };
        let fields = crate::scene::inspect(&mut d, &t, area, &view, (None, true), &crate::inspector::PresetLine::default());
        let facts = fields.iter().filter(|(_, f)| matches!(f, Field::Fact(_))).count();
        assert_eq!(facts, HOLDER_KINDS.len(), "one chip a kind, nothing named yet");
        assert!([Field::Fill, Field::Empty, Field::Remove, Field::Refs, Field::Parent].iter().all(|f| fields.iter().any(|(_, x)| x == f)));
        view.edit.flip(s, &FillFact::Ref("item:incense_burner".into())).unwrap();
        let named = crate::scene::inspect(&mut d, &t, area, &view, (None, true), &crate::inspector::PresetLine::default()).iter().filter(|(_, f)| matches!(f, Field::Fact(_))).count();
        assert_eq!(named, HOLDER_KINDS.len() + 1, "a reference on the list is a chip");
        assert!(view.edit.fill(s, "character:catpope").is_err(), "an item slot refuses a character");
        view.edit.fill(s, "item:incense_burner").unwrap();
        view.refresh().unwrap();
        let played = view.scene().unwrap();
        assert!(played.nodes.iter().any(|n| n.id.starts_with("slot_")), "the preview's rig plays: {:?}", played.nodes.iter().map(|n| &n.id).collect::<Vec<_>>());
        let v = view.edit.add_video("test_pattern").unwrap();
        view.sel = Part::Video(v);
        let fields = crate::scene::inspect(&mut d, &t, area, &view, (None, true), &crate::inspector::PresetLine::default());
        assert!(fields.iter().any(|(_, f)| *f == Field::Plays) && fields.iter().any(|(_, f)| *f == Field::Knob(0)));
        let k = view.edit.video_knobs(v)[0].clone();
        video_knob_to(&mut view, v, 0, crate::SCRUB_PX, k.value);
        assert!(view.edit.video_knobs(v)[0].set, "a drag sets the scene's value");
        assert!(crate::scene::inspect(&mut d, &t, area, &view, (None, true), &crate::inspector::PresetLine::default()).iter().any(|(_, f)| *f == Field::Clear(0)));
        deck_space::graph::Graph::build(&view.scene().unwrap()).expect("the stage builds it");
    }

    /// #1123: the footer's plus adds what fits the picked level – a picked slot only slot kinds, a video node only
    /// video kinds, a layer only the parallax adds, a part only the parts, the scene everything; a member nothing
    #[test]
    fn the_plus_offers_what_fits_the_picked_level() {
        let (mut view, _, _) = SceneView::open(duet(), None).expect("it plays");
        let (all, _) = adding(&view);
        let kinds = |list: &[Adding]| -> Vec<&'static str> {
            list.iter().map(|a| match a {
                Adding::Slot(_) => "slot",
                Adding::Video(_) => "video",
                Adding::Light => "light",
                Adding::Group => "group",
                Adding::Stack => "stack",
                Adding::Layer => "layer",
                Adding::Target => "target",
                Adding::Surface => "surface",
                Adding::Geo => "geo",
            }).collect()
        };
        assert_eq!(kinds(&all).len(), all.len());
        assert_eq!(&kinds(&all)[..3], ["target", "surface", "geo"], "the experience items lead at the scene");
        let (_, scene_items, headers) = adding_at(Part::Scene, &view).unwrap();
        assert_eq!(scene_items[headers[0]].label, "Experience items");
        assert_eq!(scene_items[headers[1]].label, "As in any scene");
        let (slots, items, _) = adding_at(Part::Slot(0), &view).expect("a slot's level adds slots");
        assert!(slots.iter().all(|a| matches!(a, Adding::Slot(_))) && slots.len() == HOLDER_KINDS.len(), "{slots:?}");
        assert_eq!(items.iter().map(|i| i.id).collect::<Vec<_>>(), (0..slots.len()).collect::<Vec<_>>(), "the items name the rows");
        let (videos, _, _) = adding_at(Part::Video(0), &view).expect("a video's level adds video nodes");
        assert!(videos.iter().all(|a| matches!(a, Adding::Video(_))) && !videos.is_empty());
        let (layers, _, _) = adding_at(Part::Layer(0), &view).expect("a layer's level adds layers");
        assert_eq!(kinds(&layers), ["stack", "layer"]);
        // a group holds parts under it; a model, image or light holds nothing
        let group = view.edit.add_part(PartContent::Group, [0.; 3], None).unwrap();
        let (parts, _, _) = adding_at(Part::Free(group), &view).expect("a group's level adds parts");
        assert_eq!(kinds(&parts), ["light", "group"], "a group's level keeps the parts alone");
        let model = view.edit.add_part(PartContent::Model { file: "model:a.glb".into() }, [0.; 3], None).unwrap();
        assert!(adding_at(Part::Free(model), &view).is_none(), "a part that holds nothing adds nothing");
        assert!(adding_at(Part::Member(0), &view).is_none(), "the members are authored, not added from the tree");
    }
}
