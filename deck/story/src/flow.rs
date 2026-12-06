//! The story flow as a graph (@scutoons/content flow.ts, owner 2026-10-06 the creator's read-only "Flow" panel):
//! `chapter_flow` – the chapter level: groups in reading order (linked groups, the follow-up bar, an authored end),
//! the key points of each group's script (named points, questions with their choices, diverts, jumps), slice
//! triggers / item taps that branch, and the exits outside the chapter. Statuses come from `chapter_reach`
//! (reach.rs) – the single source of truth, so the graph agrees with the chips. Pure: no layout, no UI texts.
//!
//! Only the chapter level is ported (vn-safety-check.mjs reads it; #1169 C10). The other levels of flow.ts stay
//! deferred: `groupFlow` / `sliceFlow` (their `detail` mode IS implemented in `Builder::script` / `triggers` /
//! `slice` – the entry points just aren't), `toonFlow` / `toonReach` / `chapterExits`, `universeFlow`,
//! `incomingJumps`, `deadThings` (needs the expr/ analyser).
//!
//! `FlowOptions.name` / `text` (JS callbacks) cannot cross the wasm boundary: the core getter always uses the
//! defaults – a group's `id` else "#n", and `firstText` (the string, or the locale map's first non-blank text).
//! A caller that needs another text resolves the labels itself.

use crate::json::{set as obj_set, Json, Seg};
use crate::reach::{ask_variable, chapter_reach, is_conditional, run_repeat, trigger_key, ChapterReach, Reach, ToonFacts};
use crate::validate::characters::{resolve_character_id, REGULAR_PERSONA};
use crate::validate::recurrence::RepeatMode;
use crate::validate::{js_display, js_text, to_number, truthy};
use serde_json::Number;
use std::collections::HashMap;

// ── small leaf helpers ──────────────────────────────────────────────────────────────────────────────────────

/// a condition as one line (flow.ts `conditionText`): "coins >= 3", "met set"; an expression as written
pub fn condition_text(c: Option<&Json>) -> String {
    let Some(x) = c else { return String::new() };
    if let Some(expr) = x.get("expr").and_then(Json::as_str) {
        return expr.trim().to_string();
    }
    let Some(variable) = x.get("variable").and_then(Json::as_str).filter(|v| !v.is_empty()) else { return String::new() };
    match x.get("op").and_then(Json::as_str) {
        Some(op @ ("set" | "unset")) => format!("{variable} {op}"),
        op => format!("{variable} {} {}", op.unwrap_or("=="), js_display(x.get("value"))).trim().to_string(),
    }
}

/// `firstText` (flow.ts): the string, or the object's first non-blank text (the default `FlowOptions.text`)
fn first_text(v: Option<&Json>) -> String {
    match v {
        Some(Json::String(s)) => s.clone(),
        Some(Json::Object(entries)) => entries
            .iter()
            .filter_map(|(_, t)| t.as_str())
            .find(|t| !t.trim().is_empty())
            .unwrap_or_default()
            .to_string(),
        _ => String::new(),
    }
}

/// `String(v ?? '')`: the first value that `??` keeps (null / absent fall through), as text
fn js_str(v: Option<&Json>) -> String {
    match v {
        None | Some(Json::Null) => String::new(),
        Some(v) => js_text(v),
    }
}

fn num_json(n: f64) -> Json {
    Number::from_f64(n).map(Json::Number).unwrap_or(Json::Null)
}

/// a path (`['webtoon', gi, …]`) as JSON
fn path_json(path: &[Seg]) -> Json {
    Json::Array(
        path.iter()
            .map(|s| match s {
                Seg::Key(k) => Json::String(k.clone()),
                Seg::Index(i) => Json::Number(Number::from(*i)),
            })
            .collect(),
    )
}

/// `path.join('.')`
fn dots(path: &[Seg]) -> String {
    path.iter()
        .map(|s| match s {
            Seg::Key(k) => k.clone(),
            Seg::Index(i) => i.to_string(),
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// the status rank (flow.ts RANK): reachable 3, conditional 2, loop / never / stuck 1, unreachable 0
fn rank(status: &str) -> u8 {
    match status {
        "reachable" => 3,
        "conditional" => 2,
        "unreachable" => 0,
        _ => 1,
    }
}

/// `Reach` as the flow status the graph shows (same words; the extended statuses stay strings)
fn reach_str(r: Reach) -> &'static str {
    r.as_str()
}

const KEY_EVENTS: [&str; 5] = ["label", "addChoice", "showChoices", "divert", "jumpTo"];

/// `asksInto` (flow.ts): the story variable an askText's answer goes to, or the reader's name
fn asks_into(e: &Json) -> String {
    if let Some(v) = ask_variable(e) {
        return v.to_string();
    }
    if e.get("type").and_then(Json::as_str) == Some("askText")
        && e.get("params").and_then(|p| p.get("scope")).and_then(Json::as_str) == Some("reader")
    {
        return "reader.name".to_string();
    }
    String::new()
}

/// `who` (flow.ts): a character ref as one key – `boy`, `catpope·cat` for a persona other than regular
fn who(c: &Json) -> String {
    let id = match c.get("character").filter(|v| **v != Json::Null) {
        Some(v) => js_text(v),
        None => js_str(c.get("name")),
    };
    match c.get("persona").and_then(Json::as_str) {
        Some(p) if !p.is_empty() && p != "regular" => format!("{id}·{p}"),
        _ => id,
    }
}

/// `faceOf` (flow.ts): a character ref as a face – legacy ids resolved, persona / look / mood when given
fn face_of(c: &Json) -> Option<Json> {
    let id = [c.get("character"), c.get("name")].into_iter().flatten().find_map(|v| v.as_str().filter(|s| !s.is_empty()))?;
    let persona = c.get("persona").and_then(Json::as_str);
    let r = resolve_character_id(id, persona);
    let mut node: Vec<(String, Json)> = vec![("character".into(), Json::String(r.character))];
    if r.persona != REGULAR_PERSONA {
        node.push(("persona".into(), Json::String(r.persona)));
    }
    for key in ["look", "mood"] {
        if let Some(v) = c.get(key).and_then(Json::as_str).filter(|s| !s.is_empty()) {
            node.push((key.into(), Json::String(v.to_string())));
        }
    }
    Some(Json::Object(node))
}

/// `addFace` (flow.ts): a face once per character + persona (the first appearance keeps its look / mood)
fn add_face(node: &mut Json, face: Option<Json>) {
    let Some(face) = face else { return };
    let fc = face.get("character").and_then(Json::as_str);
    let fp = face.get("persona").and_then(Json::as_str);
    let dup = node
        .get("faces")
        .and_then(Json::as_array)
        .is_some_and(|list| list.iter().any(|f| f.get("character").and_then(Json::as_str) == fc && f.get("persona").and_then(Json::as_str) == fp));
    if !dup {
        let mut list = node.get("faces").cloned().unwrap_or(Json::Array(Vec::new()));
        if let Json::Array(items) = &mut list {
            items.push(face);
        }
        node.set("faces", list);
    }
}

/// `scriptFaces` (flow.ts): everyone acting in a script, in order of appearance – joins, speakers, asks
fn script_faces(events: &[Json]) -> Json {
    let mut holder = Json::Object(Vec::new());
    for e in events {
        match e.get("type").and_then(Json::as_str) {
            Some("joinScene") => {
                for c in e.get("params").and_then(|p| p.get("characters")).and_then(Json::as_array).unwrap_or(&[]) {
                    add_face(&mut holder, face_of(c));
                }
            }
            Some("showMessage" | "askText") => {
                if e.get("params").and_then(|p| p.get("character")).is_some() {
                    add_face(&mut holder, face_of(e.get("params").unwrap()));
                }
            }
            _ => {}
        }
    }
    holder.get("faces").cloned().unwrap_or(Json::Array(Vec::new()))
}

/// `groupLayout` (flow.ts): vertical (default), the pinned strip (horizontal) or the endless band (+ `endless`)
fn group_layout(g: &Json) -> &'static str {
    if g.get("renderer").and_then(|r| r.get("type")).and_then(Json::as_str) != Some("horizontal") {
        return "vertical";
    }
    if g.get("renderer").and_then(|r| r.get("params")).and_then(|p| p.get("endless")) == Some(&Json::Bool(true)) {
        "endless"
    } else {
        "strip"
    }
}

/// `sliceImage` (flow.ts): a slice's picture – its low variant (1x); none without an image
fn slice_image(slice: &Json, k: usize, toon: Option<&str>, group: Option<usize>) -> Option<Json> {
    let src = slice.get("image").and_then(Json::as_str).map(str::trim).filter(|s| !s.is_empty())?;
    // pickQualityVariant(…, 'low'): 'low' is the first level – its variant, else the src
    let low = slice
        .get("imageVariants")
        .and_then(|v| v.get("low"))
        .and_then(Json::as_str)
        .filter(|s| !s.is_empty());
    let mut image: Vec<(String, Json)> = vec![
        ("kind".into(), Json::String("slice".into())),
        ("path".into(), Json::String(low.unwrap_or(src).to_string())),
        ("slice".into(), Json::Number(Number::from(k))),
    ];
    if let Some(toon) = toon {
        image.push(("toon".into(), Json::String(toon.to_string())));
    }
    if let Some(group) = group {
        image.push(("group".into(), Json::Number(Number::from(group))));
    }
    Some(Json::Object(image))
}

/// `intoOtherToon` (vn-script.ts): a chapter target into another toon than `here` (an unknown `here`: any named toon)
fn into_other_toon(t: &Json, here: Option<&str>) -> bool {
    t.get("type").and_then(Json::as_str) == Some("chapter")
        && t.get("toon").and_then(Json::as_str).is_some_and(|toon| !toon.is_empty() && Some(toon) != here)
}

/// `targetPictures` (flow.ts): where a jump / an end outside the chapter lands, as pictures
fn target_pictures(t: &Json, own: Option<&str>) -> Vec<(&'static str, Json)> {
    if !t.is_object() {
        return Vec::new();
    }
    if t.get("type").and_then(Json::as_str) == Some("toon") {
        return match t.get("value").and_then(Json::as_str).filter(|v| !v.is_empty()) {
            Some(toon) => vec![("image".into(), Json::Object(vec![("kind".into(), Json::String("toon".into())), ("toon".into(), Json::String(toon.to_string()))]))],
            None => Vec::new(),
        };
    }
    if t.get("type").and_then(Json::as_str) != Some("chapter") {
        return Vec::new();
    }
    // `t.value === undefined || String(t.value) === '' || !Number.isFinite(Number(t.value))` → no picture
    let value = t.get("value");
    if !value.is_some_and(|v| !js_display(Some(v)).is_empty() && to_number(v).is_finite()) {
        return Vec::new();
    }
    let chapter = to_number(value.unwrap());
    let other = if into_other_toon(t, own) { t.get("toon").and_then(Json::as_str) } else { None };
    let label = t.get("label").and_then(Json::as_str).filter(|l| !l.is_empty());
    let mut image: Vec<(String, Json)> = vec![("kind".into(), Json::String("chapter".into())), ("chapter".into(), num_json(chapter))];
    if let Some(other) = other {
        image.push(("toon".into(), Json::String(other.to_string())));
    }
    if let Some(label) = label {
        image.push(("label".into(), Json::String(label.to_string())));
    }
    let mut out = vec![("image".into(), Json::Object(image))];
    if let Some(other) = other {
        out.push((
            "badge".into(),
            Json::Object(vec![("kind".into(), Json::String("toon".into())), ("toon".into(), Json::String(other.to_string()))]),
        ));
    }
    out
}

/// `actionsOf` (vn-script.ts): a choice's actions as a list – an array keeps its truthy members, a single truthy
/// action is a one-item list
fn actions_of(on_select: Option<&Json>) -> Vec<&Json> {
    match on_select {
        Some(Json::Array(items)) => items.iter().filter(|a| truthy(a)).collect(),
        Some(v) if truthy(v) => vec![v],
        _ => Vec::new(),
    }
}

/// `linksToNext` (chains.ts): the group flows into the next one (it continues and a next group exists)
fn links_to_next(groups: &[Json], index: usize) -> bool {
    groups.get(index).is_some_and(|g| g.get("continues") == Some(&Json::Bool(true))) && index + 1 < groups.len()
}

/// `groupEnd` (chains.ts): the group's authored end when usable (a known target type with a value) – the target and
/// its `auto` flag
fn group_end(group: &Json) -> Option<(&Json, bool)> {
    let end = group.get("end")?;
    let target = end.get("target").filter(|t| t.is_object())?;
    let kind = target.get("type").and_then(Json::as_str)?;
    if !matches!(kind, "chapter" | "season" | "toon" | "product" | "xr") {
        return None;
    }
    if js_str(target.get("value")).is_empty() {
        return None;
    }
    Some((target, end.get("auto") == Some(&Json::Bool(true))))
}

// ── options / the reach's JSON form ─────────────────────────────────────────────────────────────────────────

/// `FlowOptions` (flow.ts) as data: the `name` / `text` callbacks are dropped (see the module note)
#[derive(Clone, Debug, Default)]
pub struct FlowOptions {
    /// the chapter's number: a jump to this chapter leads to its groups instead of an exit
    pub chapter: Option<f64>,
    /// the chapter's toon: a chapter target naming another toon is an exit; none = any toon-named one is
    pub toon: Option<String>,
    /// the toon's facts (`toonFacts`), passed to `chapter_reach`
    pub facts: Option<ToonFacts>,
    /// the reach the caller computed already (same groups and facts) – else computed here
    pub reach: Option<ChapterReach>,
    /// the chapter the follow-up bar leads to after the last group (the next-chapter exit's picture)
    pub next_chapter: Option<f64>,
}

/// a ToonFacts from its plain-data JSON form (`{toon?, variables?, reads?, labels?}` – the Sets as lists)
pub fn facts_from_json(value: &Json) -> ToonFacts {
    ToonFacts {
        toon: value.get("toon").and_then(Json::as_str).map(String::from),
        variables: value.get("variables").map(Json::strings).unwrap_or_default(),
        reads: value.get("reads").map(Json::strings),
        labels: value.get("labels").map(Json::strings).unwrap_or_default(),
    }
}

fn reach_of(v: &Json) -> Reach {
    match v.as_str() {
        Some("reachable") => Reach::Reachable,
        Some("conditional") => Reach::Conditional,
        _ => Reach::Unreachable,
    }
}

fn seg_of(v: &Json) -> Option<Seg> {
    match v {
        Json::String(k) => Some(Seg::Key(k.clone())),
        Json::Number(n) => n.as_u64().map(|i| Seg::Index(i as usize)),
        _ => None,
    }
}

fn paths_of(v: Option<&Json>) -> Vec<Vec<Seg>> {
    v.and_then(Json::as_array)
        .map(|list| {
            list.iter()
                .map(|p| p.as_array().map(|a| a.iter().filter_map(seg_of).collect()).unwrap_or_default())
                .collect()
        })
        .unwrap_or_default()
}

/// a ChapterReach from its JSON form (`{groups, slices, events, neverTrue, loops, once, stuck}`)
pub fn reach_from_json(value: &Json) -> ChapterReach {
    let reaches = |v: Option<&Json>| v.and_then(Json::as_array).map(|a| a.iter().map(reach_of).collect()).unwrap_or_default();
    ChapterReach {
        groups: reaches(value.get("groups")),
        slices: value
            .get("slices")
            .and_then(Json::as_array)
            .map(|a| a.iter().map(|v| reaches(Some(v))).collect())
            .unwrap_or_default(),
        events: value
            .get("events")
            .and_then(Json::as_array)
            .map(|a| a.iter().map(|v| reaches(Some(v))).collect())
            .unwrap_or_default(),
        never_true: paths_of(value.get("neverTrue")),
        loops: paths_of(value.get("loops")),
        once: paths_of(value.get("once")),
        stuck: paths_of(value.get("stuck")),
    }
}

/// the ChapterReach as the TS `JSON.stringify` writes it (a `chapterFlow`'s `reach` field)
pub fn reach_to_json(reach: &ChapterReach) -> Json {
    let reaches = |list: &[Reach]| Json::Array(list.iter().map(|r| Json::String(reach_str(*r).into())).collect());
    let matrix = |m: &[Vec<Reach>]| Json::Array(m.iter().map(|v| reaches(v)).collect());
    let paths = |list: &[Vec<Seg>]| Json::Array(list.iter().map(|p| path_json(p)).collect());
    Json::Object(vec![
        ("groups".into(), reaches(&reach.groups)),
        ("slices".into(), matrix(&reach.slices)),
        ("events".into(), matrix(&reach.events)),
        ("neverTrue".into(), paths(&reach.never_true)),
        ("loops".into(), paths(&reach.loops)),
        ("once".into(), paths(&reach.once)),
        ("stuck".into(), paths(&reach.stuck)),
    ])
}

impl FlowOptions {
    /// the options' JSON form: `{chapter?, toon?, facts?, reach?, nextChapter?}`
    pub fn from_json(value: &Json) -> FlowOptions {
        FlowOptions {
            chapter: value.get("chapter").and_then(Json::as_f64),
            toon: value.get("toon").and_then(Json::as_str).map(String::from),
            facts: value.get("facts").filter(|f| f.is_object()).map(facts_from_json),
            reach: value.get("reach").filter(|r| r.is_object()).map(reach_from_json),
            next_chapter: value.get("nextChapter").and_then(Json::as_f64),
        }
    }
}

// ── the builder ─────────────────────────────────────────────────────────────────────────────────────────────

/// `Pending` (flow.ts): what leads into the next node (an edge not drawn yet)
#[derive(Clone)]
struct Pending {
    from: String,
    kind: &'static str,
    label: Option<String>,
    branch: Option<&'static str>,
    condition: Option<String>,
    never: bool,
}

/// `TriggerRun` (flow.ts): one of a slice's trigger runs (one per trigger) or a placed item's taps
struct TriggerRun<'a> {
    trigger: String,
    item: Option<String>,
    repeat: RepeatMode,
    events: Vec<&'a Json>,
    idx: Vec<usize>,
    base: Vec<Seg>,
}

/// `runsOf` (flow.ts): the slice's trigger runs and its placed items' taps, in order
fn runs_of<'a>(slice: &'a Json, gi: usize, k: usize) -> Vec<TriggerRun<'a>> {
    let mut runs: Vec<(String, TriggerRun<'a>)> = Vec::new();
    for (j, e) in slice.get("events").and_then(Json::as_array).unwrap_or(&[]).iter().enumerate() {
        let Some(trigger) = e.get("trigger").filter(|t| truthy(t)) else { continue };
        let key = trigger_key(trigger);
        match runs.iter_mut().find(|(k2, _)| *k2 == key) {
            Some((_, run)) => {
                run.events.push(e);
                run.idx.push(j);
            }
            None => runs.push((
                key,
                TriggerRun {
                    trigger: js_str(trigger.get("type")),
                    item: None,
                    repeat: run_repeat(trigger).mode,
                    events: vec![e],
                    idx: vec![j],
                    base: vec![Seg::from("webtoon"), Seg::Index(gi), Seg::from("slices"), Seg::Index(k), Seg::from("events")],
                },
            )),
        }
    }
    for (x, item) in slice.get("items").and_then(Json::as_array).unwrap_or(&[]).iter().enumerate() {
        let Some(events) = item.get("events").and_then(Json::as_array).filter(|a| !a.is_empty()) else { continue };
        runs.push((
            format!("item{x}"),
            TriggerRun {
                trigger: "item".into(),
                item: item.get("item").and_then(Json::as_str).filter(|s| !s.is_empty()).map(String::from),
                repeat: run_repeat(item).mode,
                events: events.iter().collect(),
                idx: (0..events.len()).collect(),
                base: vec![
                    Seg::from("webtoon"),
                    Seg::Index(gi),
                    Seg::from("slices"),
                    Seg::Index(k),
                    Seg::from("items"),
                    Seg::Index(x),
                    Seg::from("events"),
                ],
            },
        ));
    }
    runs.into_iter().map(|(_, r)| r).collect()
}

fn node(entries: Vec<(&str, Json)>) -> Json {
    Json::Object(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// `Builder` (flow.ts): the graph under construction – nodes, edges, the lookups every level shares
struct Builder<'a> {
    groups: &'a [Json],
    options: &'a FlowOptions,
    reach: &'a ChapterReach,
    nodes: Vec<Json>,
    edges: Vec<Json>,
    by_id: HashMap<String, usize>,
    /// dot-joined paths: diverts / questions in a loop, never-true conditions' event paths, stuck questions
    loops: std::collections::HashSet<String>,
    never: std::collections::HashSet<String>,
    stuck: std::collections::HashSet<String>,
    /// group label (id) → the first group's index with it
    labelled: HashMap<String, usize>,
}

impl<'a> Builder<'a> {
    fn new(groups: &'a [Json], options: &'a FlowOptions, reach: &'a ChapterReach) -> Builder<'a> {
        let mut labelled = HashMap::new();
        for (gi, g) in groups.iter().enumerate() {
            if let Some(id) = g.get("id").and_then(Json::as_str).filter(|s| !s.is_empty()) {
                labelled.entry(id.to_string()).or_insert(gi);
            }
        }
        Builder {
            groups,
            options,
            reach,
            nodes: Vec::new(),
            edges: Vec::new(),
            by_id: HashMap::new(),
            loops: reach.loops.iter().map(|p| dots(p)).collect(),
            // neverTrue paths end at the `if`: the event's path is one segment up
            never: reach.never_true.iter().map(|p| dots(&p[..p.len().saturating_sub(1)])).collect(),
            stuck: reach.stuck.iter().map(|p| dots(p)).collect(),
            labelled,
        }
    }

    fn by_id(&self, id: &str) -> Option<&Json> {
        self.by_id.get(id).map(|&i| &self.nodes[i])
    }

    /// `add` (flow.ts): a node once (its first form wins)
    fn add(&mut self, n: Json) -> String {
        let id = n.get("id").and_then(Json::as_str).unwrap_or_default().to_string();
        if !self.by_id.contains_key(&id) {
            self.by_id.insert(id.clone(), self.nodes.len());
            self.nodes.push(n);
        }
        id
    }

    /// `edge` (flow.ts): the status of the node it leaves from travels with it
    fn edge(&mut self, from: &str, to: &str, kind: &'static str, extra: Vec<(&str, Json)>) {
        let status = self.by_id(from).and_then(|n| n.get("status")).cloned().unwrap_or(Json::String("reachable".into()));
        let mut e: Vec<(String, Json)> = vec![
            ("id".into(), Json::String(format!("{from}>{to}#{}", self.edges.len()))),
            ("from".into(), Json::String(from.into())),
            ("to".into(), Json::String(to.into())),
            ("kind".into(), Json::String(kind.into())),
            ("status".into(), status),
        ];
        // extras apply like the TS `{...carry, ...extra}` spreads: an override keeps the key's first place
        for (k, v) in extra {
            crate::json::set(&mut e, k, v);
        }
        self.edges.push(Json::Object(e));
    }

    /// `statusAt` (flow.ts): the reach of the item, or its special state at that path
    fn status_at(&self, path: &[Seg], base: Reach) -> &'static str {
        let key = dots(path);
        if self.stuck.contains(&key) {
            "stuck"
        } else if self.loops.contains(&key) {
            "loop"
        } else if self.never.contains(&key) {
            "never"
        } else {
            reach_str(base)
        }
    }

    fn never_at(&self, path: &[Seg]) -> bool {
        self.never.contains(&dots(path))
    }

    /// a group's name: its id, else "#n" (the default `FlowOptions.name`)
    fn group_name(&self, g: &Json, gi: usize) -> String {
        g.get("id").and_then(Json::as_str).filter(|s| !s.is_empty()).map(String::from).unwrap_or(format!("#{}", gi + 1))
    }

    /// `group` (flow.ts): a group's box (`stub` = drawn for context on the group / slice level)
    fn group(&mut self, gi: usize, stub: bool) -> String {
        let id = format!("g{gi}");
        if self.by_id.contains_key(&id) {
            return id;
        }
        let g = &self.groups[gi];
        let slices = g.get("slices").and_then(Json::as_array).unwrap_or(&[]);
        let status = reach_str(self.reach.groups.get(gi).copied().unwrap_or(Reach::Unreachable));
        let dead: Vec<Json> = if status == "unreachable" {
            Vec::new()
        } else {
            self.reach
                .slices
                .get(gi)
                .map(|l| l.as_slice())
                .unwrap_or(&[])
                .iter()
                .enumerate()
                .filter(|(_, r)| **r == Reach::Unreachable)
                .map(|(k, _)| Json::Number(Number::from(k)))
                .collect()
        };
        let mut entries: Vec<(&str, Json)> = vec![
            ("id", Json::String(id.clone())),
            ("kind", Json::String("group".into())),
            ("status", Json::String(status.into())),
            ("group", Json::Number(Number::from(gi))),
            ("path", path_json(&[Seg::from("webtoon"), Seg::Index(gi)])),
            ("name", Json::String(self.group_name(g, gi))),
            ("count", Json::Number(Number::from(slices.len()))),
        ];
        if !dead.is_empty() {
            entries.push(("deadSlices", Json::Array(dead)));
        }
        if g.get("events").and_then(Json::as_array).is_some_and(|e| !e.is_empty()) {
            entries.push(("script", Json::Bool(true)));
        }
        if stub {
            entries.push(("stub", Json::Bool(true)));
        }
        entries.push(("layout", Json::String(group_layout(g).into())));
        if let Some(image) = self.first_slice(gi) {
            entries.push(("image", image));
        }
        let faces = script_faces(g.get("events").and_then(Json::as_array).unwrap_or(&[]));
        if faces.as_array().is_some_and(|f| !f.is_empty()) {
            entries.push(("faces", faces));
        }
        if gi > 0
            && self.options.facts.is_some()
            && g.get("id").and_then(Json::as_str).is_some_and(|id| !id.is_empty() && self.options.facts.as_ref().unwrap().labels.iter().any(|l| l == id))
        {
            entries.push(("entry", Json::Bool(true)));
        }
        self.add(node(entries))
    }

    /// `firstSlice` (flow.ts): a group's first slice as its picture (where a jump to its label lands)
    fn first_slice(&self, gi: usize) -> Option<Json> {
        let slices = self.groups.get(gi)?.get("slices").and_then(Json::as_array)?;
        let first = slices.first()?;
        slice_image(first, 0, self.options.toon.as_deref(), Some(gi))
    }

    /// `jumpPictures` (flow.ts): a jump's picture – where it lands (a group of this chapter, else outside)
    fn jump_pictures(&self, t: &Json) -> Vec<(&'static str, Json)> {
        if !t.is_object() {
            return Vec::new();
        }
        let here = self.here(t);
        if !here {
            return target_pictures(t, self.options.toon.as_deref());
        }
        if t.get("anyOf").and_then(Json::as_array).is_some_and(|a| !a.is_empty()) {
            return Vec::new();
        }
        let gi = match t.get("label").and_then(Json::as_str).filter(|l| !l.is_empty()) {
            Some(l) => self.labelled.get(l).copied(),
            None => Some(0),
        };
        match gi.and_then(|gi| self.first_slice(gi)) {
            Some(image) => vec![("image".into(), image)],
            None => Vec::new(),
        }
    }

    /// the jump target is THIS chapter (flow.ts's `here` in `jumpPictures` / `targets`)
    fn here(&self, t: &Json) -> bool {
        t.get("type").and_then(Json::as_str) == Some("chapter")
            && !into_other_toon(t, self.options.toon.as_deref())
            && self.options.chapter.is_some_and(|c| t.get("value").is_some_and(|v| to_number(v) == c))
    }

    /// `targets` (flow.ts): where a jump leads – groups of this chapter, else an exit node
    fn targets(&mut self, t: &Json) -> Vec<(String, bool)> {
        if !t.is_object() || t.get("type").and_then(Json::as_str).is_none() {
            return Vec::new();
        }
        let any_of: Vec<String> = t
            .get("anyOf")
            .and_then(Json::as_array)
            .map(|a| a.iter().filter_map(|l| l.as_str().filter(|s| !s.is_empty()).map(String::from)).collect())
            .unwrap_or_default();
        if self.here(t) {
            let random = !any_of.is_empty();
            let labels: Vec<String> = if !any_of.is_empty() {
                any_of
            } else {
                t.get("label").and_then(Json::as_str).filter(|l| !l.is_empty()).map(String::from).into_iter().collect()
            };
            if labels.is_empty() {
                return if self.groups.is_empty() { Vec::new() } else { vec![(self.group(0, true), false)] };
            }
            return labels
                .iter()
                .map(|l| {
                    if let Some(&gi) = self.labelled.get(l) {
                        (self.group(gi, true), random)
                    } else {
                        let target = node(vec![
                            ("type", t.get("type").unwrap().clone()),
                            ("value", Json::String(js_display(t.get("value")))),
                            ("label", Json::String(l.clone())),
                        ]);
                        let id = format!("x:{}:{}:{l}", js_str(t.get("type")), js_display(t.get("value")));
                        (self.add(node(vec![("id", Json::String(id)), ("kind", Json::String("exit".into())), ("status", Json::String("unreachable".into())), ("target", target)])), random)
                    }
                })
                .collect();
        }
        let mut target: Vec<(String, Json)> = vec![("type".into(), t.get("type").unwrap().clone()), ("value".into(), Json::String(js_str(t.get("value"))))];
        let other = into_other_toon(t, self.options.toon.as_deref());
        if other {
            obj_set(&mut target, "toon", t.get("toon").cloned().unwrap_or(Json::Null));
        }
        if let Some(label) = t.get("label").and_then(Json::as_str).filter(|l| !l.is_empty()) {
            obj_set(&mut target, "label", Json::String(label.to_string()));
        }
        if !any_of.is_empty() {
            obj_set(&mut target, "anyOf", Json::Array(any_of.iter().map(|l| Json::String(l.clone())).collect()));
        }
        let target = Json::Object(target);
        let id = format!(
            "x:{}:{}{}:{}:{}",
            js_str(t.get("type")),
            if other { format!("{}/", js_str(t.get("toon"))) } else { String::new() },
            js_str(t.get("value")),
            t.get("label").and_then(Json::as_str).unwrap_or(""),
            any_of.join("|")
        );
        let mut entries: Vec<(&str, Json)> = vec![
            ("id", Json::String(id.clone())),
            ("kind", Json::String("exit".into())),
            ("status", Json::String("unreachable".into())),
            ("target", target.clone()),
        ];
        entries.extend(target_pictures(&target, self.options.toon.as_deref()));
        vec![(self.add(node(entries)), false)]
    }

    /// `jumpEdges` (flow.ts)
    fn jump_edges(&mut self, from: &str, t: &Json, extra: Vec<(&str, Json)>) {
        for (to, random) in self.targets(t) {
            self.edge(from, &to, if random { "random" } else { "jump" }, extra.clone());
        }
    }

    /// `cond` (flow.ts): the test on the way, as an edge extra
    fn cond(&self, e: &Json) -> Vec<(&'static str, Json)> {
        if is_conditional(e) {
            vec![("condition", Json::String(condition_text(e.get("if"))))]
        } else {
            Vec::new()
        }
    }

    /// `carry` (flow.ts): a pending edge's extras
    fn carry(p: &Pending) -> Vec<(&'static str, Json)> {
        let mut out: Vec<(&'static str, Json)> = Vec::new();
        if let Some(label) = &p.label {
            out.push(("label", Json::String(label.clone())));
        }
        if let Some(branch) = p.branch {
            out.push(("branch", Json::String(branch.into())));
        }
        if let Some(condition) = &p.condition {
            out.push(("condition", Json::String(condition.clone())));
        }
        if p.never {
            out.push(("never", Json::Bool(true)));
        }
        out
    }

    /// `script` (flow.ts): a script's nodes in order; returns what falls through its end. `detail`: plain events too
    /// (runs / steps, the group and slice level), else only the key points. `pending` = what leads into the start.
    /// `slice_status`: a trigger run's events share their slice's status (a group script's look it up per event).
    #[allow(clippy::too_many_arguments)]
    fn script(&mut self, events: &[Json], gi: usize, base: &[Seg], idx: Option<&[usize]>, node_id: &str, pending: Vec<Pending>, detail: bool, slice_status: Option<Reach>) -> Vec<Pending> {
        let at = |j: usize| idx.map_or(j, |i| i[j]);
        let path_of = |j: usize| {
            let mut p = base.to_vec();
            p.push(Seg::Index(at(j)));
            p
        };
        let status_of = |b: &Self, j: usize| -> &'static str {
            let base = match slice_status {
                Some(s) => s,
                None => b.reach.events.get(gi).and_then(|l| l.get(at(j))).copied().unwrap_or(Reach::Unreachable),
            };
            b.status_at(&path_of(j), base)
        };
        let id_of = |j: usize| format!("{node_id}e{j}");
        let mut pending = pending;
        // the named points of the script (first occurrence wins)
        let mut points: HashMap<String, String> = HashMap::new();
        for (j, e) in events.iter().enumerate() {
            if e.get("type").and_then(Json::as_str) == Some("label") {
                if let Some(name) = e.get("params").and_then(|p| p.get("name")).and_then(Json::as_str).filter(|s| !s.is_empty()) {
                    if !points.contains_key(name) {
                        let id = id_of(j);
                        self.add(node(vec![
                            ("id", Json::String(id.clone())),
                            ("kind", Json::String("label".into())),
                            ("status", Json::String(status_of(self, j).into())),
                            ("group", Json::Number(Number::from(gi))),
                            ("path", path_json(&path_of(j))),
                            ("name", Json::String(name.to_string())),
                        ]));
                        points.insert(name.to_string(), id);
                    }
                }
            }
        }
        let mut block: Vec<usize> = Vec::new();
        // who asks the next question: the last speaker so far
        let mut asker: Option<Json> = None;
        let mut run: Option<String> = None;
        macro_rules! enter {
            ($to:expr, $extra:expr) => {{
                for p in pending.drain(..) {
                    let mut xs = Self::carry(&p);
                    xs.extend($extra.iter().cloned());
                    self.edge(&p.from, &$to, p.kind, xs);
                }
            }};
        }
        for (j, e) in events.iter().enumerate() {
            let dead = self.never_at(&path_of(j));
            let ty = e.get("type").and_then(Json::as_str).unwrap_or("");
            if (ty == "showMessage" || ty == "askText") && e.get("params").and_then(|p| p.get("character")).is_some() {
                asker = face_of(e.get("params").unwrap());
            }
            if KEY_EVENTS.contains(&ty) {
                run = None;
            }
            match ty {
                "label" => {
                    let at_id = points.get(e.get("params").and_then(|p| p.get("name")).and_then(Json::as_str).unwrap_or(""));
                    if at_id.map(String::as_str) != Some(id_of(j).as_str()) {
                        continue; // a duplicate name: the first one counts
                    }
                    enter!(at_id.unwrap().clone(), Vec::<(&str, Json)>::new());
                    pending = vec![Pending { from: at_id.unwrap().clone(), kind: "then", label: None, branch: None, condition: None, never: false }];
                    continue;
                }
                "addChoice" => {
                    block.push(j);
                    continue;
                }
                "divert" | "jumpTo" => {
                    let mut entries: Vec<(&str, Json)> = vec![
                        ("id", Json::String(id_of(j))),
                        ("kind", Json::String(if ty == "divert" { "divert".into() } else { "jump".into() })),
                        ("status", Json::String(status_of(self, j).into())),
                        ("group", Json::Number(Number::from(gi))),
                        ("path", path_json(&path_of(j))),
                    ];
                    if ty == "divert" {
                        entries.push(("name", Json::String(js_str(e.get("params").and_then(|p| p.get("to"))))));
                    } else {
                        if let Some(target) = e.get("params").and_then(|p| p.get("target")) {
                            entries.push(("target", target.clone()));
                        }
                        entries.extend(self.jump_pictures(e.get("params").and_then(|p| p.get("target")).unwrap_or(&Json::Null)));
                    }
                    let at = self.add(node(entries));
                    enter!(at.clone(), Vec::<(&str, Json)>::new());
                    let mut extra = self.cond(e);
                    if dead {
                        extra.push(("never", Json::Bool(true)));
                    }
                    if ty == "divert" {
                        let to = points.get(js_str(e.get("params").and_then(|p| p.get("to"))).as_str()).cloned();
                        if let Some(to) = &to {
                            self.edge(&at, to, "divert", extra);
                        }
                        // a divert to a point that isn't there goes on (as the reader does)
                        if to.is_none() || is_conditional(e) {
                            pending = vec![Pending {
                                from: at,
                                kind: "then",
                                label: None,
                                branch: if to.is_some() { Some("else") } else { None },
                                condition: None,
                                never: false,
                            }];
                        }
                    } else {
                        self.jump_edges(&at, e.get("params").and_then(|p| p.get("target")).unwrap_or(&Json::Null), extra);
                        if is_conditional(e) {
                            pending = vec![Pending { from: at, kind: "then", label: None, branch: Some("else"), condition: None, never: false }];
                        }
                    }
                    continue;
                }
                "showChoices" => {
                    let choices = std::mem::take(&mut block);
                    let mut entries: Vec<(&str, Json)> = vec![
                        ("id", Json::String(id_of(j))),
                        ("kind", Json::String("choices".into())),
                        ("status", Json::String(status_of(self, j).into())),
                        ("group", Json::Number(Number::from(gi))),
                        ("path", path_json(&path_of(j))),
                        ("count", Json::Number(Number::from(choices.len()))),
                    ];
                    if let Some(asker) = &asker {
                        entries.push(("faces", Json::Array(vec![asker.clone()])));
                    }
                    let at = self.add(node(entries));
                    enter!(at.clone(), Vec::<(&str, Json)>::new());
                    let mut extra = self.cond(e);
                    if dead {
                        extra.push(("never", Json::Bool(true)));
                    }
                    let extra_condition = extra.iter().find(|(k, _)| *k == "condition").map(|(_, v)| v.clone());
                    let mut sure = false;
                    for (n, c) in choices.iter().enumerate() {
                        let choice = &events[*c];
                        let label = {
                            let t = first_text(choice.get("params").and_then(|p| p.get("label")));
                            if t.is_empty() { format!("#{}", n + 1) } else { t }
                        };
                        let dead_choice = self.never_at(&path_of(*c));
                        if !is_conditional(choice) {
                            sure = true;
                        }
                        let mut own: Vec<(&str, Json)> = vec![("label", Json::String(label))];
                        if is_conditional(choice) {
                            own.push(("condition", Json::String(condition_text(choice.get("if")))));
                        } else if let Some(c) = &extra_condition {
                            own.push(("condition", c.clone()));
                        }
                        if dead_choice || dead {
                            own.push(("never", Json::Bool(true)));
                        }
                        let actions = actions_of(choice.get("params").and_then(|p| p.get("onSelect")));
                        let jump = actions.iter().find(|x| x.is_object() && x.has("jumpTo"));
                        if let Some(jump) = jump {
                            self.jump_edges(&at, jump.get("jumpTo").and_then(|j2| j2.get("target")).unwrap_or(&Json::Null), own);
                            continue;
                        }
                        let divert = actions.iter().find(|x| x.is_object() && x.has("divert"));
                        let to = divert.and_then(|d| points.get(js_str(d.get("divert").and_then(|v| v.get("to"))).as_str()).cloned());
                        match to {
                            Some(to) => self.edge(&at, &to, "choice", own),
                            None => {
                                let never = own.iter().any(|(k, v)| *k == "never" && *v == Json::Bool(true));
                                pending.push(Pending {
                                    from: at.clone(),
                                    kind: "choice",
                                    label: own.iter().find(|(k, _)| *k == "label").and_then(|(_, v)| v.as_str()).map(String::from),
                                    branch: None,
                                    condition: own.iter().find(|(k, _)| *k == "condition").and_then(|(_, v)| v.as_str()).map(String::from),
                                    never,
                                });
                            }
                        }
                    }
                    // no choice, or only conditional ones: the question may be skipped
                    if choices.is_empty() || !sure {
                        pending.push(Pending {
                            from: at.clone(),
                            kind: "then",
                            label: None,
                            branch: if choices.is_empty() { None } else { Some("none") },
                            condition: None,
                            never: false,
                        });
                    }
                    if is_conditional(e) {
                        pending.push(Pending { from: at, kind: "then", label: None, branch: Some("else"), condition: None, never: false });
                    }
                    continue;
                }
                _ => {}
            }
            if !detail {
                continue;
            }
            // a plain event (message, join / leave, variable, text box …); a question with an input line is a step of its own
            if is_conditional(e) || ty == "askText" {
                run = None;
                let condition = if is_conditional(e) { condition_text(e.get("if")) } else { String::new() };
                let mut entries: Vec<(&str, Json)> = vec![
                    ("id", Json::String(id_of(j))),
                    ("kind", Json::String("step".into())),
                    ("status", Json::String(status_of(self, j).into())),
                    ("group", Json::Number(Number::from(gi))),
                    ("path", path_json(&path_of(j))),
                    ("events", Json::Array(vec![Json::Number(Number::from(at(j))), Json::Number(Number::from(at(j)))])),
                    ("event", Json::String(ty.into())),
                ];
                if !condition.is_empty() {
                    entries.push(("condition", Json::String(condition.clone())));
                }
                let at = self.add(node(entries));
                self.summarize(at.clone(), e);
                // in line (the test only skips this one event): the edge into it carries the test
                let mut ex: Vec<(&str, Json)> = Vec::new();
                if !condition.is_empty() {
                    ex.push(("condition", Json::String(condition)));
                    if dead {
                        ex.push(("never", Json::Bool(true)));
                    }
                }
                enter!(at.clone(), ex);
                pending = vec![Pending { from: at, kind: "then", label: None, branch: None, condition: None, never: false }];
                continue;
            }
            if let Some(run_id) = &run {
                // the run grows: its last event, the better status, the summary
                let here_status = status_of(self, j);
                let i = self.by_id[run_id];
                let n = &mut self.nodes[i];
                if let Some(Json::Array(items)) = n.get("events") {
                    let mut items = items.clone();
                    if items.len() > 1 {
                        items[1] = Json::Number(Number::from(at(j)));
                    }
                    n.set("events", Json::Array(items));
                }
                let old = n.get("status").and_then(Json::as_str).unwrap_or("unreachable").to_string();
                if rank(here_status) > rank(&old) {
                    n.set("status", Json::String(here_status.into()));
                }
                self.summarize(run_id.clone(), e);
                continue;
            }
            let at_id = self.add(node(vec![
                ("id", Json::String(id_of(j))),
                ("kind", Json::String("run".into())),
                ("status", Json::String(status_of(self, j).into())),
                ("group", Json::Number(Number::from(gi))),
                ("path", path_json(&path_of(j))),
                ("events", Json::Array(vec![Json::Number(Number::from(at(j))), Json::Number(Number::from(at(j)))])),
            ]));
            run = Some(at_id.clone());
            self.summarize(at_id.clone(), e);
            enter!(at_id.clone(), Vec::<(&str, Json)>::new());
            pending = vec![Pending { from: at_id, kind: "then", label: None, branch: None, condition: None, never: false }];
        }
        pending
    }

    /// `summarize` (flow.ts): what a plain event adds to its run / step
    fn summarize(&mut self, at: String, e: &Json) {
        fn push(node: &mut Json, key: &str, v: String) {
            if v.is_empty() {
                return;
            }
            let mut list = node.get(key).cloned().unwrap_or(Json::Array(Vec::new()));
            if let Json::Array(items) = &mut list {
                if !items.iter().any(|i| i.as_str() == Some(v.as_str())) {
                    items.push(Json::String(v));
                }
            }
            node.set(key, list);
        }
        let i = match self.by_id.get(&at) {
            Some(&i) => i,
            None => return,
        };
        let n = &mut self.nodes[i];
        let params = e.get("params");
        match e.get("type").and_then(Json::as_str) {
            Some("showMessage") => {
                let messages = n.get("messages").and_then(Json::as_f64).unwrap_or(0.0) + 1.0;
                n.set("messages", num_json(messages));
                if params.and_then(|p| p.get("character")).is_some() {
                    push(n, "speakers", who(params.unwrap()));
                    let f = face_of(params.unwrap());
                    add_face(n, f);
                }
                if !n.has("first") {
                    let t = first_text(params.and_then(|p| p.get("text")));
                    if !t.is_empty() {
                        n.set("first", Json::String(t));
                    }
                }
            }
            Some("joinScene") => {
                for c in params.and_then(|p| p.get("characters")).and_then(Json::as_array).unwrap_or(&[]) {
                    push(n, "joins", who(c));
                }
            }
            Some("leaveScene") => {
                for c in params.and_then(|p| p.get("characters")).and_then(Json::as_array).unwrap_or(&[]) {
                    push(n, "leaves", who(c));
                }
            }
            Some("setVariable") => push(n, "sets", js_str(params.and_then(|p| p.get("variable")))),
            Some("takeItem") => {
                let (item, qty) = (js_str(params.and_then(|p| p.get("item"))), params.and_then(|p| p.get("qty")));
                push(n, "takes", format!("{item}{}", if qty.is_some_and(|q| to_number(q) > 1.0) { format!(" ×{}", js_display(qty)) } else { String::new() }));
            }
            Some("giveItem") => {
                let (item, qty) = (js_str(params.and_then(|p| p.get("item"))), params.and_then(|p| p.get("qty")));
                push(n, "gives", format!("{item}{}", if qty.is_some_and(|q| to_number(q) > 1.0) { format!(" ×{}", js_display(qty)) } else { String::new() }));
            }
            Some("unlockLocation") => push(n, "unlocks", js_str(params.and_then(|p| p.get("location")))),
            Some("showTextBox") => push(n, "boxes", js_str(params.and_then(|p| p.get("dialog")))),
            Some("askText") => {
                let t = first_text(params.and_then(|p| p.get("text")));
                if !t.is_empty() && !n.has("first") {
                    n.set("first", Json::String(t));
                }
                let into = asks_into(e);
                if !into.is_empty() {
                    n.set("asks", Json::String(into));
                }
                if params.and_then(|p| p.get("character")).is_some() {
                    push(n, "speakers", who(params.unwrap()));
                    let f = face_of(params.unwrap());
                    add_face(n, f);
                }
            }
            _ => {}
        }
    }

    /// `groupScript` (flow.ts): a group's script from its box; returns what falls through its end
    fn group_script(&mut self, gi: usize, detail: bool) -> Vec<Pending> {
        let events = self.groups[gi].get("events").and_then(Json::as_array).unwrap_or(&[]);
        let base = vec![Seg::from("webtoon"), Seg::Index(gi), Seg::from("events")];
        let start = vec![Pending { from: format!("g{gi}"), kind: "then", label: None, branch: None, condition: None, never: false }];
        if events.is_empty() {
            return start;
        }
        self.script(events, gi, &base, None, &format!("g{gi}"), start, detail, None)
    }

    /// `slice` (flow.ts): a slice's box (the group / slice level – the chapter level never draws it)
    #[allow(dead_code)]
    fn slice(&mut self, gi: usize, k: usize) -> String {
        let image = self
            .groups
            .get(gi)
            .and_then(|g| g.get("slices"))
            .and_then(Json::as_array)
            .and_then(|s| s.get(k))
            .and_then(|slice| slice_image(slice, k, self.options.toon.as_deref(), Some(gi)));
        let mut entries: Vec<(&str, Json)> = vec![
            ("id", Json::String(format!("g{gi}s{k}"))),
            ("kind", Json::String("slice".into())),
            ("status", Json::String(reach_str(self.reach.slices.get(gi).and_then(|l| l.get(k)).copied().unwrap_or(Reach::Unreachable)).into())),
            ("group", Json::Number(Number::from(gi))),
            ("slice", Json::Number(Number::from(k))),
            ("path", path_json(&[Seg::from("webtoon"), Seg::Index(gi), Seg::from("slices"), Seg::Index(k)])),
            ("name", Json::String((k + 1).to_string())),
        ];
        if let Some(image) = image {
            entries.push(("image", image));
        }
        self.add(node(entries))
    }

    /// `triggers` (flow.ts, chapter level: `detail: false`, no `only` / stub points): a node per branching run,
    /// its own little script – what branches in it hangs off the trigger node (its end goes nowhere)
    fn triggers(&mut self, gi: usize) {
        let g = &self.groups[gi];
        let script: &[Json] = g.get("events").and_then(Json::as_array).unwrap_or(&[]);
        for (k, s) in g.get("slices").and_then(Json::as_array).unwrap_or(&[]).iter().enumerate() {
            let slice_status = self.reach.slices.get(gi).and_then(|l| l.get(k)).copied().unwrap_or(Reach::Unreachable);
            let mut n = 0usize;
            for run in runs_of(s, gi, k) {
                let branches = run.events.iter().any(|e| matches!(e.get("type").and_then(Json::as_str), Some("divert" | "jumpTo" | "showChoices")));
                if !branches {
                    continue;
                }
                let id = format!("g{gi}s{k}t{n}");
                n += 1;
                let mut entries: Vec<(&str, Json)> = vec![
                    ("id", Json::String(id.clone())),
                    ("kind", Json::String("trigger".into())),
                    ("status", Json::String(reach_str(slice_status).into())),
                    ("group", Json::Number(Number::from(gi))),
                    ("path", {
                        let mut p = run.base.clone();
                        p.push(Seg::Index(run.idx[0]));
                        path_json(&p)
                    }),
                    ("slice", Json::Number(Number::from(k))),
                    ("trigger", Json::String(run.trigger.clone())),
                ];
                if let Some(item) = &run.item {
                    entries.push(("item", Json::String(item.clone())));
                    entries.push(("image", node(vec![("kind", Json::String("item".into())), ("item", Json::String(item.clone()))])));
                }
                if run.repeat != RepeatMode::Every {
                    entries.push(("repeat", Json::String(run.repeat.as_str().into())));
                }
                self.add(node(entries));
                self.edge(&format!("g{gi}"), &id, "trigger", Vec::new());
                // a lone divert goes into the group's script at its point
                let lone = if run.events.len() == 1 && run.events[0].get("type").and_then(Json::as_str) == Some("divert") {
                    Some(run.events[0])
                } else {
                    None
                };
                if let Some(lone) = lone {
                    let at = script.iter().position(|e| {
                        e.get("type").and_then(Json::as_str) == Some("label") && e.get("params").and_then(|p| p.get("name")).and_then(Json::as_str) == lone.get("params").and_then(|p| p.get("to")).and_then(Json::as_str)
                    });
                    if let Some(at) = at {
                        let point = format!("g{gi}e{at}");
                        if self.by_id.contains_key(&point) {
                            let mut extra = self.cond(lone);
                            let mut p = run.base.clone();
                            p.push(Seg::Index(run.idx[0]));
                            if self.never_at(&p) {
                                extra.push(("never", Json::Bool(true)));
                            }
                            self.edge(&id, &point, "divert", extra);
                            continue;
                        }
                    }
                }
                self.script(
                    &run.events.iter().map(|e| (*e).clone()).collect::<Vec<Json>>(),
                    gi,
                    &run.base,
                    Some(&run.idx),
                    &id,
                    vec![Pending { from: id.clone(), kind: "then", label: None, branch: None, condition: None, never: false }],
                    false,
                    Some(slice_status),
                );
            }
        }
    }

    /// `after` (flow.ts): reading order after a group – linked groups, the follow-up bar, an authored end, the next chapter
    fn after(&mut self, gi: usize, out: Vec<Pending>) {
        if out.is_empty() {
            return;
        }
        if links_to_next(self.groups, gi) {
            let to = self.group(gi + 1, true);
            for p in &out {
                self.edge(&p.from, &to, if p.kind == "choice" { "choice" } else { "continues" }, Self::carry(p));
            }
            return;
        }
        let g = &self.groups[gi];
        if let Some((target, auto)) = group_end(g) {
            let target = target.clone();
            for (to, random) in self.targets(&target) {
                for p in &out {
                    let mut extra = Self::carry(p);
                    if auto {
                        extra.push(("branch", Json::String("auto".into())));
                    }
                    self.edge(&p.from, &to, if p.kind == "choice" { "choice" } else if random { "random" } else { "end" }, extra);
                }
            }
            return;
        }
        let next_id = self.groups.get(gi + 1).and_then(|n| n.get("id")).and_then(Json::as_str).filter(|s| !s.is_empty());
        if next_id.is_some() {
            let to = self.group(gi + 1, true);
            for p in &out {
                self.edge(&p.from, &to, if p.kind == "choice" { "choice" } else { "follow" }, Self::carry(p));
            }
            return;
        }
        let mut entries: Vec<(&str, Json)> = vec![
            ("id", Json::String("x:next".into())),
            ("kind", Json::String("exit".into())),
            ("status", Json::String("unreachable".into())),
            ("next", Json::Bool(true)),
        ];
        if let Some(next_chapter) = self.options.next_chapter {
            entries.push(("image", node(vec![("kind", Json::String("chapter".into())), ("chapter", num_json(next_chapter))])));
        }
        let to = self.add(node(entries));
        for p in &out {
            self.edge(&p.from, &to, if p.kind == "choice" { "choice" } else { "follow" }, Self::carry(p));
        }
    }

    /// `exits` (flow.ts): an exit is as reachable as the best way into it
    fn exits(&mut self) {
        let mut best: HashMap<String, u8> = HashMap::new();
        for e in &self.edges {
            let to = e.get("to").and_then(Json::as_str).unwrap_or_default();
            if self.by_id(to).and_then(|n| n.get("kind")).and_then(Json::as_str) != Some("exit") {
                continue;
            }
            let r = if e.get("never") == Some(&Json::Bool(true)) {
                0
            } else {
                std::cmp::min(rank(e.get("status").and_then(Json::as_str).unwrap_or("unreachable")), if e.get("condition").is_some() { 2 } else { 3 })
            };
            let b = best.entry(to.to_string()).or_insert(0);
            *b = (*b).max(r);
        }
        for n in &mut self.nodes {
            if n.get("kind").and_then(Json::as_str) != Some("exit") {
                continue;
            }
            let b = n.get("id").and_then(Json::as_str).and_then(|id| best.get(id)).copied().unwrap_or(0);
            n.set("status", Json::String(if b >= 3 { "reachable" } else if b >= 1 { "conditional" } else { "unreachable" }.into()));
        }
    }

    fn done(mut self) -> Json {
        self.exits();
        Json::Object(vec![
            ("nodes".into(), Json::Array(self.nodes)),
            ("edges".into(), Json::Array(self.edges)),
            ("reach".into(), reach_to_json(self.reach)),
        ])
    }
}

/// `chapterFlow` (flow.ts): the flow of a chapter. `groups` = the chapter's groups with each scene in place of its
/// ref (what `chapterReach` gets). The output is the ChapterFlow JSON (`{nodes, edges, reach}`).
pub fn chapter_flow(groups: &[Json], options: &FlowOptions) -> Json {
    let owned;
    let reach = match &options.reach {
        Some(r) => r,
        None => {
            owned = chapter_reach(groups, options.facts.as_ref());
            &owned
        }
    };
    let mut b = Builder::new(groups, options, reach);
    for gi in 0..groups.len() {
        b.group(gi, false);
    }
    let through: Vec<Vec<Pending>> = (0..groups.len()).map(|gi| b.group_script(gi, false)).collect();
    for gi in 0..groups.len() {
        b.triggers(gi);
    }
    for (gi, out) in through.into_iter().enumerate() {
        b.after(gi, out);
    }
    b.done()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{deep_equal, Json};

    /// the flow vectors every language runs (server/schema/tables/flow.vectors.json, scripts/gen-flow-vectors.ts)
    #[test]
    fn the_flow_vectors() {
        let file = Json::parse(include_str!("../../../server/schema/tables/flow.vectors.json")).unwrap();
        for case in file.get("chapterFlow").unwrap().as_array().unwrap() {
            let groups: &[Json] = case.get("groups").unwrap().as_array().unwrap();
            let options = FlowOptions::from_json(case.get("options").unwrap_or(&Json::Null));
            let got = chapter_flow(groups, &options);
            let expect = case.get("expect").unwrap();
            assert!(deep_equal(&got, expect), "{}", case.get("name").and_then(Json::as_str).unwrap_or("case"));
        }
    }
}
