//! The world map's own validation (@scutoons/content map.ts `checkWorldMap`, agents/MAP.md §4.7): structure, ids,
//! references, positions of the `map` entity. The route / region drawing geometry is a reader matter, not ported;
//! `cells_connected` is here because a place's painted ground cells must be one patch with its home cell.

use crate::json::{Json, Seg};
use super::media_quality::MEDIA_QUALITIES;
use super::{is_int, js_round, js_text, num, Problem};

/// `[a-z0-9][a-z0-9_-]{0,63}$` (map.ts `ID`)
fn is_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && (s.as_bytes()[0].is_ascii_lowercase() || s.as_bytes()[0].is_ascii_digit())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// map.ts constants
pub const MAP_SOURCE_LANGUAGE: &str = "de";
pub const MAP_STYLES: [&str; 4] = ["road", "trail", "flight", "sea"];
pub const MAP_NETWORKS: [&str; 3] = ["subway", "tram", "train"];
pub const MAP_MIN_ZOOM: f64 = 0.25;
pub const MAP_MAX_ZOOM: f64 = 32.0;
pub const PLACE_ZOOM: f64 = 8.0;
pub const ZOOM_100: f64 = PLACE_ZOOM;
pub const PLACE_SIZE_MIN: f64 = 0.5;
pub const PLACE_SIZE_MAX: f64 = 32.0;
pub const TILE_PX_OPTIONS: [i64; 2] = [256, 512];
pub const TILE_LEVELS_MAX: i64 = 8;
pub const TILE_LEVEL_MIN: i64 = -4;
pub const FOG_RADIUS_MIN: f64 = 1.0;
pub const FOG_RADIUS_MAX: f64 = 1024.0;

/// `zoomPercent` (map.ts): a zoom factor as the percentage people see
fn zoom_percent(zoom: f64) -> f64 {
    js_round((zoom / ZOOM_100) * 100.0)
}

/// a place / free waypoint's hex cell in axial coordinates
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HexCell {
    pub q: i64,
    pub r: i64,
}

/// the six axial neighbours of a cell (map.ts `neighbours`)
fn neighbours(c: HexCell) -> [HexCell; 6] {
    const DIRS: [(i64, i64); 6] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, 1)];
    DIRS.map(|(dq, dr)| HexCell { q: c.q + dq, r: c.r + dr })
}

/// `cellsConnected` (map.ts): one patch – every cell reachable over shared edges (and `anchor` among them, when given)
pub fn cells_connected(cells: &[HexCell], anchor: Option<HexCell>) -> bool {
    if cells.is_empty() {
        return anchor.is_none();
    }
    if anchor.is_some_and(|a| !cells.contains(&a)) {
        return false;
    }
    let mut seen = vec![cells[0]];
    let mut queue = vec![cells[0]];
    while let Some(c) = queue.pop() {
        for n in neighbours(c) {
            if cells.contains(&n) && !seen.contains(&n) {
                seen.push(n);
                queue.push(n);
            }
        }
    }
    seen.len() == cells.iter().collect::<std::collections::HashSet<_>>().len()
}

/// `isPlaceWaypoint` (map.ts): a `{ location: <place id> }`
fn is_place_waypoint(w: &Json) -> bool {
    w.get("location").and_then(Json::as_str).is_some()
}

/// `finitePoint` (map.ts): `{ x, y }` finite numbers
fn finite_point(v: &Json) -> bool {
    v.get("x").and_then(num).is_some() && v.get("y").and_then(num).is_some()
}

/// what the caller knows beyond the document (map.ts `MapValidateOptions`)
#[derive(Clone, Copy, Debug, Default)]
pub struct MapValidateOptions<'a> {
    /// known toon ids (unknown ones in `toons` are warnings)
    pub toons: Option<&'a [String]>,
    /// the languages names should have (missing ones are info)
    pub languages: Option<&'a [String]>,
}

/// `w.id ?? fallback` for messages (any stored value interpolates like JS)
fn id_or(value: Option<&Json>, fallback: usize) -> String {
    value.filter(|v| !matches!(v, Json::Null)).map(js_text).unwrap_or_else(|| fallback.to_string())
}

fn ends_with_ci(text: &str, exts: &[&str]) -> bool {
    let lower = text.to_ascii_lowercase();
    exts.iter().any(|ext| lower.ends_with(ext))
}

/** `checkWorldMap` (map.ts): problems of the world map document (structure, ids, references, positions). `level` is
 * "error" | "warning" | "info"; the messages are verbatim. */
pub fn check_world_map(map: &Json, options: MapValidateOptions) -> Vec<Problem> {
    let mut out: Vec<Problem> = Vec::new();
    macro_rules! add {
        ($level:expr, $path:expr, $message:expr) => {
            out.push(Problem::new($level, $path, $message))
        };
    }
    if !map.is_object() {
        return vec![Problem::new("error", vec![], "the map must be an object { width, height, layers, locations, routes }".to_string())];
    }
    for key in ["width", "height"] {
        if num(map.get(key).unwrap_or(&Json::Null)).is_none_or(|v| v <= 0.0) {
            add!("error", vec![key.into()], format!("{key} must be a positive number (world units = px of the terrain)"));
        }
    }
    let (width, height) = (num(map.get("width").unwrap_or(&Json::Null)), num(map.get("height").unwrap_or(&Json::Null)));
    let inside = |x: Option<&Json>, y: Option<&Json>| -> bool {
        match (x.and_then(num), y.and_then(num)) {
            (Some(x), Some(y)) => x >= 0.0 && y >= 0.0 && width.is_none_or(|w| x <= w) && height.is_none_or(|h| y <= h),
            _ => false,
        }
    };
    let names = |name: Option<&Json>, path: &[Seg], what: &str, required: bool, out: &mut Vec<Problem>| {
        if name.is_none() && !required {
            return;
        }
        let some_text = name
            .and_then(Json::entries)
            .is_some_and(|entries| entries.iter().any(|(_, v)| v.as_str().is_some_and(|s| !s.trim().is_empty())));
        if !some_text {
            out.push(Problem::new(if required { "error" } else { "warning" }, path.to_vec(), format!("{what}: the name is empty")));
            return;
        }
        for l in options.languages.unwrap_or(&[]) {
            let mut p = path.to_vec();
            p.push(l.as_str().into());
            if !name
                .and_then(|n| n.get(l))
                .and_then(Json::as_str)
                .is_some_and(|s| !s.trim().is_empty())
            {
                out.push(Problem::new("info", p, format!("{what}: no {l} name (the reader shows {MAP_SOURCE_LANGUAGE})")));
            }
        }
    };
    let toon_list = |toons: Option<&Json>, path: &[Seg], what: &str, out: &mut Vec<Problem>| {
        if toons.is_none() || toons.and_then(Json::as_array).is_some_and(|a| a.is_empty()) {
            return out.push(Problem::new("warning", path.to_vec(), format!("{what} is used by no toon (the reader shows it to nobody)")));
        }
        let Some(list) = toons.and_then(Json::as_array) else {
            return out.push(Problem::new("error", path.to_vec(), format!("{what}: toons must be a list of toon ids")));
        };
        if !list.iter().all(|t| matches!(t, Json::String(_))) {
            return out.push(Problem::new("error", path.to_vec(), format!("{what}: toons must be a list of toon ids")));
        }
        if let Some(known) = options.toons {
            for t in list.iter().filter_map(Json::as_str) {
                if !known.iter().any(|k| k == t) {
                    out.push(Problem::new("warning", path.to_vec(), format!("{what}: unknown toon \"{t}\"")));
                }
            }
        }
    };

    let layers = map.get("layers").and_then(Json::as_array).unwrap_or(&[]);
    if map.get("layers").and_then(Json::as_array).is_none() {
        add!("error", vec!["layers".into()], "layers must be a list".to_string());
    }
    if let Some(bounded) = map.get("bounded") {
        if !matches!(bounded, Json::Bool(_)) {
            add!("error", vec!["bounded".into()], "bounded must be true or false".to_string());
        }
    }
    let mut layer_ids: Vec<&str> = Vec::new();
    for (i, l) in layers.iter().enumerate() {
        let path = vec![Seg::from("layers"), Seg::Index(i)];
        if !l.is_object() {
            add!("error", path, "a layer must be { id, image }".to_string());
            continue;
        }
        match l.get("id").and_then(Json::as_str) {
            Some(id) if is_id(id) => {
                if layer_ids.contains(&id) {
                    let mut p = path.clone();
                    p.push("id".into());
                    add!("error", p, format!("duplicate layer id \"{id}\""));
                } else {
                    layer_ids.push(id);
                }
            }
            _ => {
                let mut p = path.clone();
                p.push("id".into());
                add!("error", p, format!("layer {}: the id must be a slug (a–z, 0–9, -)", i + 1));
            }
        }
        let lid = id_or(l.get("id"), i + 1);
        let mut p = path.clone();
        p.push("image".into());
        match l.get("image").and_then(Json::as_str).filter(|s| !s.is_empty()) {
            None => add!("error", p, format!("layer {lid}: no image")),
            Some(image) if !ends_with_ci(image, &[".svg", ".webp", ".png", ".jpeg", ".jpg"]) => {
                add!("warning", p, format!("layer {}: not an image path", l.get("id").and_then(Json::as_str).unwrap_or(lid.as_str())))
            }
            _ => {}
        }
        for z in ["minZoom", "maxZoom"] {
            if let Some(v) = l.get(z) {
                if num(v).is_none_or(|v| v <= 0.0) {
                    let mut p = path.clone();
                    p.push(z.into());
                    add!("error", p, format!("layer {}: {z} must be a positive number", l.get("id").and_then(Json::as_str).unwrap_or(lid.as_str())));
                }
            }
        }
        if let Some(tiles) = l.get("tiles") {
            let levels = tiles.get("levels").and_then(num);
            let path_ok = tiles.get("path").and_then(Json::as_str).is_some_and(|s| !s.is_empty());
            let levels_ok = levels.is_some_and(|l| l.fract() == 0.0) && levels.is_some_and(|l| (0.0..=TILE_LEVELS_MAX as f64).contains(&l));
            if !tiles.is_object() || !path_ok || !levels_ok {
                let mut p = path.clone();
                p.push("tiles".into());
                add!("error", p, format!("layer {}: tiles must be {{ path, levels }} (levels 0–{TILE_LEVELS_MAX})", l.get("id").and_then(Json::as_str).unwrap_or(lid.as_str())));
            } else if let Some(px) = tiles.get("px") {
                if !num(px).is_some_and(|v| TILE_PX_OPTIONS.contains(&(v as i64)) && v.fract() == 0.0) {
                    let mut p = path.clone();
                    p.extend(["tiles".into(), "px".into()]);
                    add!("error", p, format!("layer {}: px must be one of {}", l.get("id").and_then(Json::as_str).unwrap_or(lid.as_str()), TILE_PX_OPTIONS.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")));
                }
            } else if let Some(ml) = tiles.get("minLevel") {
                let bad = !is_int(ml) || num(ml).is_some_and(|v| v < TILE_LEVEL_MIN as f64 || levels.is_some_and(|l| v > l));
                // `l.tiles.minLevel > l.tiles.levels` is false when levels is not a number (JS `>` on undefined)
                let bad = bad || num(ml).zip(levels).is_some_and(|(m, l)| m > l);
                if bad {
                    let mut p = path.clone();
                    p.extend(["tiles".into(), "minLevel".into()]);
                    add!("error", p, format!("layer {}: minLevel must be a whole number {TILE_LEVEL_MIN}…levels", l.get("id").and_then(Json::as_str).unwrap_or(lid.as_str())));
                }
            }
        }
        if let Some(fog) = l.get("fog") {
            let ok = fog.is_object() && num(fog.get("radius").unwrap_or(&Json::Null)).is_some_and(|r| (FOG_RADIUS_MIN..=FOG_RADIUS_MAX).contains(&r));
            if !ok {
                let mut p = path.clone();
                p.push("fog".into());
                add!("error", p, format!("layer {}: fog must be {{ radius }} ({FOG_RADIUS_MIN}–{FOG_RADIUS_MAX} world units)", l.get("id").and_then(Json::as_str).unwrap_or(lid.as_str())));
            }
        }
    }

    let places = map.get("locations").and_then(Json::as_array).unwrap_or(&[]);
    if map.get("locations").and_then(Json::as_array).is_none() {
        add!("error", vec!["locations".into()], "locations must be a list".to_string());
    }
    let mut place_ids: Vec<&str> = Vec::new();
    for (i, p) in places.iter().enumerate() {
        let path = vec![Seg::from("locations"), Seg::Index(i)];
        if !p.is_object() {
            add!("error", path, "a place must be an object".to_string());
            continue;
        }
        let what = format!("place \"{}\"", id_or(p.get("id"), i + 1));
        match p.get("id").and_then(Json::as_str) {
            Some(id) if is_id(id) => {
                if place_ids.contains(&id) {
                    let mut q = path.clone();
                    q.push("id".into());
                    add!("error", q, format!("duplicate place id \"{id}\""));
                } else {
                    place_ids.push(id);
                }
            }
            _ => {
                let mut q = path.clone();
                q.push("id".into());
                add!("error", q, format!("{what}: the id must be a slug (a–z, 0–9, -)"));
            }
        }
        let mut q = path.clone();
        q.push("name".into());
        names(p.get("name"), &q, &what, true, &mut out);
        match (num(p.get("x").unwrap_or(&Json::Null)), num(p.get("y").unwrap_or(&Json::Null))) {
            (Some(x), Some(y)) if !inside(p.get("x"), p.get("y")) => {
                let mut q = path.clone();
                q.push("x".into());
                add!("error", q, format!("{what}: the position ({x}, {y}) is outside the map"));
            }
            (Some(_), Some(_)) => {}
            _ => {
                let mut q = path.clone();
                q.push("x".into());
                add!("error", q, format!("{what}: x and y must be numbers"));
            }
        }
        let mut q = path.clone();
        q.push("toons".into());
        toon_list(p.get("toons"), &q, &what, &mut out);
        if let Some(hidden) = p.get("hidden") {
            if !matches!(hidden, Json::Bool(_)) {
                let mut q = path.clone();
                q.push("hidden".into());
                add!("error", q, format!("{what}: hidden must be true or false"));
            }
        }
        if p.get("unlock").is_some() {
            let mut q = path.clone();
            q.push("unlock".into());
            add!("error", q, format!("{what}: `unlock` is gone – an unlockLocation event on a slice or in a script unlocks the place (migration 2026-10-11-unlock-location-events)"));
        }
        if let Some(size) = p.get("size") {
            if num(size).is_none_or(|v| !(PLACE_SIZE_MIN..=PLACE_SIZE_MAX).contains(&v)) {
                let mut q = path.clone();
                q.push("size".into());
                add!("error", q, format!("{what}: the size is {PLACE_SIZE_MIN}–{PLACE_SIZE_MAX} world units"));
            }
        }
        if let Some(v) = p.get("view") {
            let mut q = path.clone();
            q.push("view".into());
            if !v.is_object() {
                add!("error", q, format!("{what}: the view must be {{ zoom?, offset? }}"));
            } else {
                if let Some(z) = v.get("zoom") {
                    if num(z).is_none_or(|z| !(MAP_MIN_ZOOM..=MAP_MAX_ZOOM).contains(&z)) {
                        let mut q2 = q.clone();
                        q2.push("zoom".into());
                        add!(
                            "error",
                            q2,
                            format!(
                                "{what}: the zoom must be a number from {} % to {} % ({MAP_MIN_ZOOM}–{MAP_MAX_ZOOM})",
                                zoom_percent(MAP_MIN_ZOOM),
                                zoom_percent(MAP_MAX_ZOOM)
                            )
                        );
                    }
                }
                if let Some(o) = v.get("offset") {
                    if !finite_point(o) {
                        let mut q2 = q.clone();
                        q2.push("offset".into());
                        add!("error", q2, format!("{what}: the view offset must be {{ x, y }} in world units"));
                    } else if let (Some(x), Some(y)) = (num(p.get("x").unwrap_or(&Json::Null)), num(p.get("y").unwrap_or(&Json::Null))) {
                        let (ox, oy) = (num(o.get("x").unwrap()).unwrap(), num(o.get("y").unwrap()).unwrap());
                        let pos = Json::Number(serde_json::Number::from_f64(x + ox).unwrap());
                        let posy = Json::Number(serde_json::Number::from_f64(y + oy).unwrap());
                        if !inside(Some(&pos), Some(&posy)) {
                            let mut q2 = q.clone();
                            q2.push("offset".into());
                            add!("warning", q2, format!("{what}: the view centre ({}, {}) is outside the map", x + ox, y + oy));
                        }
                    }
                }
            }
        }
        if let Some(cells) = p.get("cells") {
            let mut q = path.clone();
            q.push("cells".into());
            let cell = |c: &Json| -> Option<HexCell> {
                if !c.is_object() {
                    return None;
                }
                match (num(c.get("q").unwrap_or(&Json::Null)), num(c.get("r").unwrap_or(&Json::Null))) {
                    (Some(q), Some(r)) if q.fract() == 0.0 && r.fract() == 0.0 => Some(HexCell { q: q as i64, r: r as i64 }),
                    _ => None,
                }
            };
            let list = cells.as_array().unwrap_or(&[]);
            if list.is_empty() {
                add!("error", q.clone(), format!("{what}: the ground cells must be a non-empty list (or none: computed from the size)"));
            } else {
                let mut seen: Vec<HexCell> = Vec::new();
                for (i, c) in list.iter().enumerate() {
                    match cell(c) {
                        None => {
                            let mut q2 = q.clone();
                            q2.push(Seg::Index(i));
                            add!("error", q2, format!("{what}: a ground cell needs whole numbers q / r"));
                        }
                        Some(h) if seen.contains(&h) => {
                            let mut q2 = q.clone();
                            q2.push(Seg::Index(i));
                            add!("warning", q2, format!("{what}: the ground cell {} / {} is listed twice", h.q, h.r));
                        }
                        Some(h) => seen.push(h),
                    }
                }
                if list.iter().all(|c| cell(c).is_some()) {
                    let cells: Vec<HexCell> = list.iter().filter_map(|c| cell(c)).collect();
                    if !cells_connected(&cells, Some(HexCell { q: 0, r: 0 })) {
                        add!("error", q.clone(), format!("{what}: the ground cells must be one connected patch with the place's own cell (0 / 0) in it"));
                    }
                }
            }
        }
        if let Some(gates) = p.get("gates") {
            let mut q = path.clone();
            q.push("gates".into());
            if !gates.is_object() {
                add!("error", q, format!("{what}: the route gates must be an object {{ entry, exit }}"));
            } else {
                for which in ["entry", "exit"] {
                    if let Some(g) = gates.get(which) {
                        let mut q2 = q.clone();
                        q2.push(which.into());
                        if !g.is_object() || num(g.get("x").unwrap_or(&Json::Null)).is_none() || num(g.get("y").unwrap_or(&Json::Null)).is_none() {
                            add!("error", q2, format!("{what}: the {which} gate needs x / y numbers (or none: computed)"));
                        } else if g.get("handle").is_some_and(|h| !finite_point(h)) {
                            q2.push("handle".into());
                            add!("error", q2, format!("{what}: the {which} gate's handle needs x / y numbers (or none: computed)"));
                        }
                    }
                }
            }
        }
        if let Some(image) = p.get("image") {
            let mut q = path.clone();
            q.push("image".into());
            if image.get("src").and_then(Json::as_str).is_none_or(|s| s.is_empty()) {
                add!("error", q, format!("{what}: the image needs a path"));
            } else {
                let src = image.get("src").and_then(Json::as_str).unwrap();
                if !ends_with_ci(src, &[".webp", ".png", ".svg"]) {
                    let mut q2 = q.clone();
                    q2.push("src".into());
                    add!("warning", q2, format!("{what}: the image should be a transparent WebP"));
                }
                match image.get("plaster") {
                    Some(plaster) if plaster.as_str().is_none_or(|s| s.is_empty()) => {
                        let mut q2 = q.clone();
                        q2.push("plaster".into());
                        add!("error", q2, format!("{what}: the plaster model needs a path (or none)"));
                    }
                    Some(Json::String(plaster)) if !ends_with_ci(plaster, &[".webp", ".png", ".svg"]) => {
                        let mut q2 = q.clone();
                        q2.push("plaster".into());
                        add!("warning", q2, format!("{what}: the plaster model should be a transparent WebP"));
                    }
                    _ => {}
                }
                for key in ["variants", "plasterVariants"] {
                    if let Some(v) = image.get(key) {
                        let ok = v.entries().is_some_and(|entries| {
                            entries
                                .iter()
                                .all(|(q, f)| MEDIA_QUALITIES.contains(&q.as_str()) && f.as_str().is_some_and(|s| !s.is_empty()))
                        });
                        if !ok {
                            let mut q2 = q.clone();
                            q2.push(key.into());
                            add!("error", q2, format!("{what}: {key} must be {{ low, medium, high }} (1x / 2x / 3x paths)"));
                        }
                    }
                }
                if let Some(size) = image.get("size") {
                    if num(size).is_none_or(|v| v <= 0.0) {
                        let mut q2 = q.clone();
                        q2.push("size".into());
                        add!("error", q2, format!("{what}: the image size must be a positive number (px at zoom 1)"));
                    }
                }
                if let Some(a) = image.get("anchor") {
                    let ok = a.is_object()
                        && num(a.get("x").unwrap_or(&Json::Null)).is_some_and(|x| (0.0..=100.0).contains(&x))
                        && num(a.get("y").unwrap_or(&Json::Null)).is_some_and(|y| (0.0..=100.0).contains(&y));
                    if !ok {
                        let mut q2 = q.clone();
                        q2.push("anchor".into());
                        add!("error", q2, format!("{what}: the ground point must be {{ x, y }} in % (0–100)"));
                    }
                }
            }
        }
    }

    let routes = map.get("routes").and_then(Json::as_array).unwrap_or(&[]);
    if map.get("routes").and_then(Json::as_array).is_none() {
        add!("error", vec!["routes".into()], "routes must be a list".to_string());
    }
    let mut route_ids: Vec<&str> = Vec::new();
    for (i, r) in routes.iter().enumerate() {
        let path = vec![Seg::from("routes"), Seg::Index(i)];
        if !r.is_object() {
            add!("error", path, "a route must be an object".to_string());
            continue;
        }
        let what = format!("route \"{}\"", id_or(r.get("id"), i + 1));
        match r.get("id").and_then(Json::as_str) {
            Some(id) if is_id(id) => {
                if route_ids.contains(&id) {
                    let mut q = path.clone();
                    q.push("id".into());
                    add!("error", q, format!("duplicate route id \"{id}\""));
                } else {
                    route_ids.push(id);
                }
            }
            _ => {
                let mut q = path.clone();
                q.push("id".into());
                add!("error", q, format!("{what}: the id must be a slug (a–z, 0–9, -)"));
            }
        }
        let mut q = path.clone();
        q.push("name".into());
        names(r.get("name"), &q, &what, true, &mut out);
        let mut q = path.clone();
        q.push("toons".into());
        toon_list(r.get("toons"), &q, &what, &mut out);
        if let Some(style) = r.get("style") {
            if !style.as_str().is_some_and(|s| MAP_STYLES.contains(&s)) {
                let mut q = path.clone();
                q.push("style".into());
                add!("error", q, format!("{what}: style must be one of {}", MAP_STYLES.join(", ")));
            }
        }
        if let Some(network) = r.get("network") {
            let mut q = path.clone();
            q.push("network".into());
            if !network.as_str().is_some_and(|n| MAP_NETWORKS.contains(&n)) {
                add!("error", q, format!("{what}: network must be one of {}", MAP_NETWORKS.join(", ")));
            } else {
                let stops = r.get("waypoints").and_then(Json::as_array).map(|w| w.iter().filter(|w| is_place_waypoint(w)).count()).unwrap_or(0);
                if stops < 2 {
                    add!("warning", q, format!("{what}: a line needs at least two stops (places)"));
                }
            }
        }
        if let Some(hidden) = r.get("hidden") {
            if !matches!(hidden, Json::Bool(_)) {
                let mut q = path.clone();
                q.push("hidden".into());
                add!("error", q, format!("{what}: hidden must be true or false"));
            }
        }
        let waypoints = r.get("waypoints").and_then(Json::as_array).unwrap_or(&[]);
        if r.get("waypoints").and_then(Json::as_array).is_none_or(|w| w.len() < 2) {
            let mut q = path.clone();
            q.push("waypoints".into());
            add!("error", q, format!("{what}: a route needs at least 2 waypoints"));
        } else {
            if !is_place_waypoint(&waypoints[0]) {
                let mut q = path.clone();
                q.extend(["waypoints".into(), Seg::Index(0)]);
                add!("warning", q, format!("{what}: a route starts at a place – the first point is a free point"));
            }
            if !is_place_waypoint(&waypoints[waypoints.len() - 1]) {
                let mut q = path.clone();
                q.extend(["waypoints".into(), Seg::Index(waypoints.len() - 1)]);
                add!("warning", q, format!("{what}: a route ends at a place – the last point is a free point"));
            }
        }
        let mut free: Vec<&str> = Vec::new();
        for (j, w) in waypoints.iter().enumerate() {
            let mut wp = path.clone();
            wp.extend(["waypoints".into(), Seg::Index(j)]);
            if is_place_waypoint(w) {
                let location = w.get("location").and_then(Json::as_str).unwrap();
                if !place_ids.contains(&location) {
                    add!("error", wp, format!("{what}: waypoint {} is an unknown place \"{location}\"", j + 1));
                }
            } else if w.is_object() {
                match w.get("id").and_then(Json::as_str) {
                    Some(id) if is_id(id) => {
                        if free.contains(&id) || place_ids.contains(&id) {
                            let mut q = wp.clone();
                            q.push("id".into());
                            add!("error", q, format!("{what}: duplicate waypoint id \"{id}\""));
                        } else {
                            free.push(id);
                        }
                    }
                    _ => {
                        let mut q = wp.clone();
                        q.push("id".into());
                        add!("error", q, format!("{what}: waypoint {} needs an id (a slug)", j + 1));
                    }
                }
                if !inside(w.get("x"), w.get("y")) {
                    let mut q = wp.clone();
                    q.push("x".into());
                    add!("error", q, format!("{what}: waypoint {} is outside the map", id_or(w.get("id"), j + 1)));
                }
                let mut q = wp.clone();
                q.push("name".into());
                names(w.get("name"), &q, &format!("{what} waypoint {}", id_or(w.get("id"), j + 1)), false, &mut out);
                if let Some(h) = w.get("handle") {
                    if !finite_point(h) {
                        let mut q = wp.clone();
                        q.push("handle".into());
                        add!("error", q, format!("{what}: waypoint {}'s handle needs x / y numbers (or none: smooth)", id_or(w.get("id"), j + 1)));
                    }
                }
            } else {
                add!("error", wp, format!("{what}: waypoint {} must be {{ location }} or {{ id, x, y }}", j + 1));
            }
        }
    }

    // regions (agents/MAP.md §8.10): id, name, the cover's runs, the sign, colour, representative
    let regions = map.get("regions").and_then(Json::as_array).unwrap_or(&[]);
    if map.get("regions").is_some_and(|v| v.as_array().is_none()) {
        add!("error", vec!["regions".into()], "regions must be a list".to_string());
    }
    let mut region_ids: Vec<&str> = Vec::new();
    for (i, g) in regions.iter().enumerate() {
        let path = vec![Seg::from("regions"), Seg::Index(i)];
        if !g.is_object() {
            add!("error", path, "a region must be an object".to_string());
            continue;
        }
        let what = format!("region \"{}\"", id_or(g.get("id"), i + 1));
        match g.get("id").and_then(Json::as_str) {
            Some(id) if is_id(id) => {
                if region_ids.contains(&id) {
                    let mut q = path.clone();
                    q.push("id".into());
                    add!("error", q, format!("duplicate region id \"{id}\""));
                } else {
                    region_ids.push(id);
                }
            }
            _ => {
                let mut q = path.clone();
                q.push("id".into());
                add!("error", q, format!("{what}: the id must be a slug (a–z, 0–9, -)"));
            }
        }
        let mut q = path.clone();
        q.push("name".into());
        names(g.get("name"), &q, &what, true, &mut out);
        let runs_ok = |cells: &Json| -> bool {
            cells.as_array().is_some_and(|runs| {
                runs.iter().all(|c| {
                    c.as_array().is_some_and(|run| {
                        run.len() == 3
                            && run.iter().all(is_int)
                            && num(&run[1]).zip(num(&run[2])).is_some_and(|(a, b)| a <= b)
                    })
                })
            })
        };
        let mut q = path.clone();
        q.push("cells".into());
        match g.get("cells") {
            Some(cells) if runs_ok(cells) => {
                if cells.as_array().unwrap().is_empty() {
                    add!("warning", q, format!("{what}: no cells yet – paint its cover with the brush"));
                }
            }
            _ => add!("error", q, format!("{what}: the cover must be row runs [r, q0, q1] (whole numbers, q0 ≤ q1)")),
        }
        if let Some(sign) = g.get("sign") {
            if sign.get("src").and_then(Json::as_str).is_none_or(|s| s.is_empty()) {
                let mut q = path.clone();
                q.push("sign".into());
                add!("error", q, format!("{what}: the sign needs an image path"));
            }
        }
        if let Some(colour) = g.get("colour") {
            let ok = colour.as_str().is_some_and(|c| {
                c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
            });
            if !ok {
                let mut q = path.clone();
                q.push("colour".into());
                add!("error", q, format!("{what}: the colour must be #rrggbb"));
            }
        }
        if let Some(rep) = g.get("representative") {
            if rep.as_str().is_none_or(|s| s.is_empty()) {
                let mut q = path.clone();
                q.push("representative".into());
                add!("error", q, format!("{what}: the representative must be a character id"));
            }
        }
        if let Some(v) = g.get("vegetation") {
            if !matches!(v, Json::String(_)) {
                let mut q = path.clone();
                q.push("vegetation".into());
                add!("error", q, format!("{what}: the vegetation must be a text"));
            }
        }
    }
    out
}
