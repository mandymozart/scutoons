//! Reachability of a chapter's content (@scutoons/content reach.ts, owner 2026-06, agents/DATA.md "Linked groups"): a
//! graph over the chapter – groups, slices, script events, slice-event runs, their named points, diverts, jumps,
//! choices and conditions – walked with visited sets (never runs a script, cycles are harmless). The validator's
//! `checkReach` / `checkVariableNames` / `checkCondition` and the flow index read this; the canonical cases live in
//! server/schema/tables/reach.vectors.json (scripts/gen-reach-vectors.ts), run by the test at the bottom and by
//! shared/content's reach-vectors test.
//!
//! Dependency cuts (reach.ts imports): `repeatOf` / `Repeat` are `validate::recurrence`'s, `stuckPoints` is
//! `validate::stuck`'s. The minimal subsets of variables.ts (`variableRef`/`variableKey`/`writtenVariable`), chains.ts
//! (`linksToNext`, `groupEnd`) and vn-script.ts (`actionsOf`) live here, private. From expr/ only `editDistance`
//! (analyse.ts's Levenshtein) is needed – no expression parse/evaluate is started, the `expr` conditions are never
//! evaluated (a reach only needs "has an expr", never its value).

use crate::json::{Json, Seg};
use crate::validate::recurrence::{repeat_of, repeat_problem, Repeat, RepeatMode};
use crate::validate::stuck::stuck_points;
use crate::validate::{js_text, truthy};
use std::collections::HashSet;

/// `Reach` (reach.ts): every item is reachable, reachable only through a condition, or unreachable
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Reachable,
    Conditional,
    Unreachable,
}

impl Reach {
    pub fn as_str(self) -> &'static str {
        match self {
            Reach::Reachable => "reachable",
            Reach::Conditional => "conditional",
            Reach::Unreachable => "unreachable",
        }
    }
}

// ── variables.ts subset: written name ↔ storage key ────────────────────────────────────────────────────────────

/// the domain prefix of a global variable (variables.ts GLOBAL_VARIABLES)
const GLOBAL_VARIABLES: &str = "global";

/// `[a-z_][a-z0-9_]*` (the written domain / toon id), ASCII per the JS class
fn is_domain(text: &str) -> bool {
    let b = text.as_bytes();
    !b.is_empty()
        && (b[0].is_ascii_lowercase() || b[0] == b'_')
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_')
}

/// `[A-Za-z_][A-Za-z0-9_]*` (the plain name), ASCII per the JS class
fn is_name(text: &str) -> bool {
    let b = text.as_bytes();
    !b.is_empty()
        && (b[0].is_ascii_alphabetic() || b[0] == b'_')
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

/// `WRITTEN_VARIABLE.exec` (variables.ts): `name`, `global.name` or `<toon>.name` → (domain, name); no match → None
/// (a name with a bad domain or more dots fails the whole pattern and stays `written` in the key, like TS)
fn parse_written(written: &str) -> Option<(Option<&str>, &str)> {
    if let Some(dot) = written.find('.') {
        let (domain, name) = (&written[..dot], &written[dot + 1..]);
        if is_domain(domain) && is_name(name) {
            return Some((Some(domain), name));
        }
        None
    } else if is_name(written) {
        Some((None, written))
    } else {
        None
    }
}

/// `variableKey` (variables.ts): the storage key of a written name, seen from `toon` (`x` → `toon/x`,
/// `global.x` → `x`, `toptoy.x` → `toptoy/x`, anything the pattern rejects → `toon/<written>`)
pub fn variable_key(written: &str, toon: &str) -> String {
    match parse_written(written) {
        Some((Some(GLOBAL_VARIABLES), name)) => name.to_string(),
        Some((Some(domain), name)) if domain != toon => format!("{domain}/{name}"),
        m => format!("{toon}/{}", m.map(|(_, name)| name).unwrap_or(written)),
    }
}

/// `variableRef` (variables.ts): a written name's domain, toon, plain name and storage key, seen from `toon` –
/// `{ domain: 'global' | 'other' | 'toon', toon?, name, key }` (anything the pattern rejects reads as the toon's)
pub fn variable_ref(written: &str, toon: &str) -> Json {
    let object = |entries: Vec<(&str, Json)>| Json::Object(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
    match parse_written(written) {
        Some((Some(GLOBAL_VARIABLES), name)) => object(vec![("domain", Json::String("global".into())), ("name", Json::String(name.into())), ("key", Json::String(name.into()))]),
        Some((Some(domain), name)) if domain != toon => object(vec![
            ("domain", Json::String("other".into())),
            ("toon", Json::String(domain.into())),
            ("name", Json::String(name.into())),
            ("key", Json::String(format!("{domain}/{name}"))),
        ]),
        m => {
            let name = m.map(|(_, name)| name).unwrap_or(written);
            object(vec![
                ("domain", Json::String("toon".into())),
                ("toon", Json::String(toon.into())),
                ("name", Json::String(name.into())),
                ("key", Json::String(format!("{toon}/{name}"))),
            ])
        }
    }
}

/// `WRITTEN_VARIABLE.exec(written)?.[2]` (variables.ts): the plain name part of a written variable
pub(crate) fn written_name(written: &str) -> Option<&str> {
    parse_written(written).map(|(_, name)| name)
}

/// `isWrittenVariable` (variables.ts): `x`, `global.x` or `<toon>.x` – never an expression namespace as its domain
/// (`inventory.cucumber` is the reader's item, not "toon inventory's" variable; expr/registry.ts EXPR_NAMESPACES)
pub fn is_written_variable(written: &str) -> bool {
    match parse_written(written) {
        Some((Some(domain), _)) => !crate::expr::registry::EXPR_NAMESPACES.iter().any(|ns| ns.name == domain),
        Some((None, _)) => true,
        None => false,
    }
}

/// `writtenVariable` (variables.ts): a storage key as written in `toon`'s content (`catpope/x` → `x` in catpope,
/// `catpope.x` elsewhere; `x` → `global.x`)
pub fn written_variable(key: &str, toon: &str) -> String {
    match key.find('/') {
        None => format!("{GLOBAL_VARIABLES}.{key}"),
        Some(slash) => {
            let (owner, name) = (&key[..slash], &key[slash + 1..]);
            if owner == toon { name.to_string() } else { format!("{owner}.{name}") }
        }
    }
}

/// the storage key of a name as written in the facts' toon (reach.ts `factKey`; no toon: the name)
pub fn fact_key(toon: Option<&str>, written: &str) -> String {
    match toon {
        Some(toon) => variable_key(written, toon),
        None => written.to_string(),
    }
}

/// `isStoryPath` (variables.ts): a name an expression reads is a story variable when its head isn't an
/// expression namespace (`coins`, `global.coins`, `toptoy.coins` – not `reader.name`, `map.total`); the
/// namespaces come from the registry, not a second list
pub fn is_story_path(path: &[String]) -> bool {
    let is_namespace = |s: &str| crate::expr::registry::EXPR_NAMESPACES.iter().any(|ns| ns.name == s);
    match path.len() {
        1 => !is_namespace(&path[0]),
        2 => !is_namespace(&path[0]),
        _ => false,
    }
}

// ── the toon's facts ───────────────────────────────────────────────────────────────────────────────────────────

/// what the whole toon tells about a chapter (reach.ts `ToonFacts`): variable and label sets keep their JS insertion
/// order (`factNames` maps over them, vectors compare in order)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToonFacts {
    /// the toon the facts are about: names as written there resolve to storage keys (variables.ts); none: keys = names
    pub toon: Option<String>,
    /// variables something sets (setVariable, a choice's set / add, a picked-up item's id, an askText's answer) or
    /// other toons set (`elsewhere.sets`) – storage keys (`catpope/x`, `x`), each once, in first-seen order
    pub variables: Vec<String>,
    /// variables OTHER toons read (`elsewhere.reads`), as storage keys; None when no `elsewhere.reads` was given
    pub reads: Option<Vec<String>>,
    /// group labels a jump target, an end, a random list or a map place refers to (entry points `?label=`), plus
    /// `incoming` (other toons' jumps) – each once, in first-seen order
    pub labels: Vec<String>,
}

impl ToonFacts {
    fn has_variable(&self, key: &str) -> bool {
        self.variables.iter().any(|v| v == key)
    }

    fn has_label(&self, label: &str) -> bool {
        self.labels.iter().any(|l| l == label)
    }
}

/// what `toonFacts` needs besides the documents (reach.ts `ToonFactsOptions`)
#[derive(Clone, Debug, Default)]
pub struct ToonFactsOptions<'a> {
    /// the toon the documents belong to; None: every target that names a toon counts as another toon's
    pub toon: Option<&'a str>,
    /// labels of this toon that OTHER toons' jumps lead to (`incomingJumps` over the server's flow index)
    pub incoming: Option<&'a [String]>,
    /// story variables other toons set (`variablesElsewhere`)
    pub elsewhere_sets: Option<&'a [String]>,
    /// story variables other toons read (`variablesElsewhere`); when given, the facts carry `reads`
    pub elsewhere_reads: Option<&'a [String]>,
}

/// a Set with JS insertion order (variables / labels keep first-seen order, membership stays a lookup)
fn push_unique(list: &mut Vec<String>, seen: &mut HashSet<String>, value: String) {
    if seen.insert(value.clone()) {
        list.push(value);
    }
}

/// `toonFacts` (reach.ts): the facts of a toon from its documents, walked iteratively, every object once (identity –
/// a document appearing twice is read once; stored JSON is a tree, so the `seen` set only guards repeated shares)
pub fn toon_facts<'a, I: IntoIterator<Item = &'a Json>>(docs: I, options: &ToonFactsOptions) -> ToonFacts {
    let mut variables = Vec::new();
    let mut variable_set = HashSet::new();
    for s in options.elsewhere_sets.unwrap_or(&[]) {
        push_unique(&mut variables, &mut variable_set, s.clone());
    }
    let toon = options.toon;
    let add = |written: &str, variables: &mut Vec<String>, seen: &mut HashSet<String>| {
        push_unique(variables, seen, fact_key(toon, written));
    };
    let mut labels = Vec::new();
    let mut label_set = HashSet::new();
    for l in options.incoming.unwrap_or(&[]) {
        push_unique(&mut labels, &mut label_set, l.clone());
    }
    let mut stack: Vec<&Json> = docs.into_iter().collect();
    // `seen` is object identity in TS (a `Set<object>`); on our owned tree the node address is the identity
    let mut seen: HashSet<*const Json> = HashSet::new();
    while let Some(v) = stack.pop() {
        match v {
            Json::Array(items) => {
                if !seen.insert(v as *const Json) {
                    continue;
                }
                for x in items {
                    stack.push(x);
                }
            }
            Json::Object(entries) => {
                if !seen.insert(v as *const Json) {
                    continue;
                }
                let get = |key: &str| v.get(key);
                if v.get("type").and_then(Json::as_str) == Some("setVariable") {
                    if let Some(written) = get("params").and_then(|p| p.get("variable")).and_then(Json::as_str) {
                        add(written, &mut variables, &mut variable_set);
                    }
                }
                if let Some(written) = ask_variable(v) {
                    add(written, &mut variables, &mut variable_set);
                }
                if let Some(written) = get("set").and_then(|s| s.get("variable")).and_then(Json::as_str) {
                    add(written, &mut variables, &mut variable_set);
                }
                if let Some(written) = get("add").and_then(|s| s.get("variable")).and_then(Json::as_str) {
                    add(written, &mut variables, &mut variable_set);
                }
                // a jump target `{ type, value, toon?, label?, anyOf? }` – into another toon it refers to THAT toon's
                // labels, not to these (`o.toon !== options.toon` in TS; options.toon None: any named toon is other)
                let into_other = matches!(get("toon").and_then(Json::as_str), Some(t) if !t.is_empty() && Some(t) != toon);
                if get("type").and_then(Json::as_str).is_some() && v.has("value") && !into_other {
                    if let Some(label) = get("label").and_then(Json::as_str).filter(|l| !l.is_empty()) {
                        push_unique(&mut labels, &mut label_set, label.to_string());
                    }
                    if let Json::Array(any_of) = get("anyOf").unwrap_or(&Json::Null) {
                        for l in any_of {
                            if let Some(l) = l.as_str().filter(|l| !l.is_empty()) {
                                push_unique(&mut labels, &mut label_set, l.to_string());
                            }
                        }
                    }
                }
                for (_, value) in entries {
                    stack.push(value);
                }
            }
            _ => {}
        }
    }
    ToonFacts {
        toon: toon.map(String::from),
        variables,
        labels,
        reads: options.elsewhere_reads.map(|reads| {
            let mut list = Vec::new();
            let mut set = HashSet::new();
            for r in reads {
                push_unique(&mut list, &mut set, r.clone());
            }
            list
        }),
    }
}

/// `factNames` (reach.ts): the variables of the facts as written in their toon (`x`, `global.x`, `toptoy.x`) – the
/// expression analyser's known names
pub fn fact_names<'a, I: IntoIterator<Item = &'a str>>(toon: Option<&str>, keys: I) -> Vec<String> {
    keys.into_iter().map(|k| fact_written(k, toon)).collect()
}

fn fact_written(key: &str, toon: Option<&str>) -> String {
    match toon {
        Some(toon) => written_variable(key, toon),
        None => key.to_string(),
    }
}

use crate::expr::analyse::edit_distance;

/// the JS string length (UTF-16 code units)
fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `[0-9]+` → `#` (similarVariable's digits fold: `step1` / `step2` are meant to differ)
fn fold_digits(s: &str) -> String {
    let mut out = String::new();
    let mut in_digits = false;
    for c in s.chars() {
        if c.is_ascii_digit() {
            if !in_digits {
                out.push('#');
                in_digits = true;
            }
        } else {
            in_digits = false;
            out.push(c);
        }
    }
    out
}

/// `similarVariable` (reach.ts): another story variable whose name looks like `name` (a typo?): at most 1 edit for
/// names of 5–7 letters, 2 from 8 on (none under 5; digits-only differences never count, case-only counts half).
/// Internal `picked:` keys are never judged. `known` iterates in the facts' (insertion) order.
pub fn similar_variable<'a, I: IntoIterator<Item = &'a str>>(name: &str, known: I) -> Option<String> {
    if name.starts_with("picked:") {
        return None;
    }
    let limit = if js_len(name) >= 8 { 2.0 } else if js_len(name) >= 5 { 1.0 } else { 0.0 };
    if limit == 0.0 {
        return None;
    }
    let digits_name = fold_digits(name);
    let lower_name = name.to_lowercase();
    let mut best: Option<&str> = None;
    let mut best_d = f64::INFINITY;
    for other in known {
        if other == name || other.starts_with("picked:") || js_len(other).abs_diff(js_len(name)) as f64 > limit {
            continue;
        }
        if fold_digits(other) == digits_name && other.to_lowercase() != lower_name {
            continue;
        }
        let d = edit_distance(&lower_name, &other.to_lowercase());
        let score = if d == 0 { 0.5 } else { d as f64 }; // only the case differs
        if score <= limit && score < best_d {
            best = Some(other);
            best_d = score;
        }
    }
    best.map(String::from)
}

/// `askVariable` (reach.ts): the story variable an askText event sets (scope toon – the default; scope reader sets
/// `reader.name`, no variable)
pub fn ask_variable(e: &Json) -> Option<&str> {
    if e.get("type").and_then(Json::as_str) != Some("askText") {
        return None;
    }
    let params = e.get("params");
    if params.and_then(|p| p.get("scope")).and_then(Json::as_str) == Some("reader") {
        return None;
    }
    params.and_then(|p| p.get("variable")).and_then(Json::as_str).filter(|v| !v.is_empty())
}

/// `isConditional` (reach.ts): an event that runs only if its test holds – a simple test (`{ variable, op, value }`)
/// or an expression (`{ expr }`); the expr's text is never parsed here
pub fn is_conditional(e: &Json) -> bool {
    let Some(c) = e.get("if") else { return false };
    let has = |key: &str, blank_ok: bool| {
        c.get(key).and_then(Json::as_str).is_some_and(|s| if blank_ok { !s.trim().is_empty() } else { !s.is_empty() })
    };
    has("variable", false) || has("expr", true)
}

/// `triggerKey` (reach.ts): the key of a slice trigger – events with the same trigger run as one. The repeat rule is
/// part of it in its meaning (`repeatOf`: none = every time), not in its spelling: a valid stored `repeat` serializes
/// verbatim (its stored key order is part of the spelling-free value), anything else is `{"mode":"every"}`.
pub fn trigger_key(trigger: &Json) -> String {
    let Some(entries) = trigger.entries() else { return String::new() };
    let rest = Json::Object(entries.iter().filter(|(k, _)| k != "repeat").cloned().collect());
    let repeat = match trigger.get("repeat") {
        Some(v) if repeat_problem(Some(v)).is_none() => v.to_string(),
        _ => "{\"mode\":\"every\"}".to_string(),
    };
    format!("{rest}|{repeat}")
}

/// `runRepeat` (reach.ts): how often a slice event's run / an item's taps run (`trigger.repeat`, `item.repeat`)
pub fn run_repeat(holder: &Json) -> Repeat {
    repeat_of(holder.get("repeat"))
}

/// `neverTrue` (reach.ts): a condition that can never be true – its variable is set nowhere in any toon (so it is
/// always unset) and the test needs a value. Internal `picked:` variables are never judged.
pub fn never_true(condition: Option<&Json>, facts: Option<&ToonFacts>) -> bool {
    let (Some(facts), Some(c)) = (facts, condition) else { return false };
    let Some(variable) = c.get("variable").and_then(Json::as_str).filter(|v| !v.is_empty()) else { return false };
    if variable.starts_with("picked:") {
        return false;
    }
    if facts.has_variable(&fact_key(facts.toon.as_deref(), variable)) {
        return false;
    }
    match c.get("op").and_then(Json::as_str) {
        Some("set") | Some("<") | Some("<=") | Some(">") | Some(">=") => true,
        Some("==") => match c.get("value") {
            // `c.value !== undefined && c.value !== null && String(c.value) !== ''`
            None | Some(Json::Null) => false,
            Some(v) => !js_text(v).is_empty(),
        },
        _ => false,
    }
}

/// the chapter's reachability (reach.ts `ChapterReach`)
#[derive(Clone, Debug, PartialEq)]
pub struct ChapterReach {
    /// per group
    pub groups: Vec<Reach>,
    /// per group, per slice
    pub slices: Vec<Vec<Reach>>,
    /// per group, per event of its script
    pub events: Vec<Vec<Reach>>,
    /// events whose `if` can never be true (paths from the chapter: webtoon.g.events.i, …slices.s.events.j, …items.x.events.j)
    pub never_true: Vec<Vec<Seg>>,
    /// diverts / questions caught in a loop with no way out (no end, no jump)
    pub loops: Vec<Vec<Seg>>,
    /// slice trigger runs and item taps that run once for good (`repeat.mode` once): the path of the run's first event
    pub once: Vec<Vec<Seg>>,
    /// questions where the reader may get stuck (stuck.ts `stuckPoints`) – the showChoices' path
    pub stuck: Vec<Vec<Seg>>,
}

#[derive(Clone, Copy)]
struct Edge {
    to: usize,
    cond: bool,
    /// inside a script (the loop check walks these)
    script: bool,
}

/// `linksToNext` (chains.ts): the group flows into the next one (it continues and a next group exists)
fn links_to_next(groups: &[Json], index: usize) -> bool {
    groups.get(index).is_some_and(|g| g.get("continues") == Some(&Json::Bool(true))) && index + 1 < groups.len()
}

/// the authored `Group.end` is usable (chains.ts `groupEnd` kept as a bool – the value itself is never read here):
/// a known target type (`chapter` | `season` | `toon` | `product` | `xr`, enums.ts JumpToTargetType) with a value
fn group_end(group: &Json) -> bool {
    let Some(target) = group.get("end").and_then(|e| e.get("target")) else { return false };
    if !target.is_object() {
        return false;
    }
    let Some(kind) = target.get("type").and_then(Json::as_str) else { return false };
    if !matches!(kind, "chapter" | "season" | "toon" | "product" | "xr") {
        return false;
    }
    // `value === undefined || value === null || String(value) === ''` fails the target
    match target.get("value") {
        None | Some(Json::Null) => false,
        Some(v) => !js_text(v).is_empty(),
    }
}

/// `actionsOf` (vn-script.ts): a choice's actions as a list – an array keeps its truthy members (`.filter(Boolean)`),
/// a single truthy action is a one-item list, anything falsy is none. Divergence from JS: `'jumpTo' in x` on a truthy
/// non-object throws in TS; here it just isn't an action key (stored actions are objects).
fn actions_of(on_select: Option<&Json>) -> Vec<&Json> {
    match on_select {
        Some(Json::Array(items)) => items.iter().filter(|a| truthy(a)).collect(),
        Some(v) if truthy(v) => vec![v],
        _ => Vec::new(),
    }
}

/// the graph under construction (reach.ts's `out` / `need` / `exit` / `where` / `loopKind` and the collectors)
struct Graph<'a> {
    out: Vec<Vec<Edge>>,
    /// inputs an AND node needs (0 = any input)
    need: Vec<usize>,
    /// a script node that leaves (a jump) or finishes – the loop check walks back from these
    exit: Vec<bool>,
    /// the event behind a node, for the loop report
    at: Vec<Option<Vec<Seg>>>,
    loop_kind: Vec<bool>,
    never: Vec<Vec<Seg>>,
    once: Vec<Vec<Seg>>,
    entries: Vec<usize>,
    facts: Option<&'a ToonFacts>,
}

impl<'a> Graph<'a> {
    fn node(&mut self, inputs: usize, path: Option<Vec<Seg>>) -> usize {
        self.out.push(Vec::new());
        self.need.push(inputs);
        self.exit.push(false);
        self.at.push(path);
        self.loop_kind.push(false);
        self.out.len() - 1
    }

    fn edge(&mut self, from: usize, to: usize, cond: bool, script: bool) {
        self.out[from].push(Edge { to, cond, script });
    }

    /// `script` (reach.ts): a list of events run in order from `entry`; `end` = its end node. Diverts look up named
    /// points in the same list. `idx`: the events' indices in their stored list (a slice's runs are parts of its
    /// events). Returns one node id per event.
    fn script(&mut self, events: &[Json], entry: usize, end: usize, base: &[Seg], idx: Option<&[usize]>) -> Vec<usize> {
        let at = |j: usize| idx.map_or(j, |i| i[j]);
        let ids: Vec<usize> = (0..events.len())
            .map(|j| {
                let mut path = base.to_vec();
                path.push(Seg::Index(at(j)));
                self.node(0, Some(path))
            })
            .collect();
        if events.is_empty() {
            self.edge(entry, end, false, true);
            return ids;
        }
        self.edge(entry, ids[0], false, true);
        let point = |to: Option<&Json>| -> Option<usize> {
            let to = to.and_then(Json::as_str).filter(|t| !t.is_empty())?;
            events
                .iter()
                .position(|e| e.get("type").and_then(Json::as_str) == Some("label") && e.get("params").and_then(|p| p.get("name")).and_then(Json::as_str) == Some(to))
                .map(|i| ids[i])
        };
        let mut block: Vec<usize> = Vec::new();
        for (j, e) in events.iter().enumerate() {
            let a = ids[j];
            let next = if j + 1 < events.len() { ids[j + 1] } else { end };
            let cond = is_conditional(e);
            let dead = cond && never_true(e.get("if"), self.facts);
            if dead {
                let mut path = base.to_vec();
                path.extend([Seg::Index(at(j)), Seg::from("if")]);
                self.never.push(path);
            }
            let mut targets: Vec<(usize, bool)> = Vec::new();
            let mut flow = true;
            let mut leaves = false;
            match e.get("type").and_then(Json::as_str) {
                Some("divert") => {
                    targets.push((point(e.get("params").and_then(|p| p.get("to"))).unwrap_or(next), false));
                    self.loop_kind[a] = true;
                }
                Some("jumpTo") => leaves = true,
                Some("addChoice") => {
                    block.push(j);
                    flow = false;
                }
                Some("showChoices") => {
                    self.loop_kind[a] = true;
                    let choices = std::mem::take(&mut block);
                    if choices.is_empty() {
                        targets.push((next, false));
                    }
                    let mut sure = false;
                    for c in &choices {
                        let choice = &events[*c];
                        let conditional = is_conditional(choice);
                        if conditional && never_true(choice.get("if"), self.facts) {
                            continue; // reported at the choice itself
                        }
                        if !conditional {
                            sure = true;
                        }
                        let actions = actions_of(choice.get("params").and_then(|p| p.get("onSelect")));
                        if actions.iter().any(|x| x.is_object() && x.has("jumpTo")) {
                            leaves = true;
                            continue;
                        }
                        let divert = actions.iter().find(|x| x.is_object() && x.has("divert"));
                        let to = divert.and_then(|d| point(d.get("divert").and_then(|v| v.get("to"))));
                        targets.push((to.unwrap_or(next), conditional));
                    }
                    // only conditional choices: none may be shown – the question is skipped
                    if !choices.is_empty() && !sure {
                        targets.push((next, true));
                    }
                }
                _ => flow = false,
            }
            if !flow {
                // not a branch: on to the next event whether it ran or was skipped
                self.edge(a, next, false, true);
                continue;
            }
            if !dead {
                if leaves {
                    self.exit[a] = true;
                }
                for (to, t_cond) in targets {
                    self.edge(a, to, cond || t_cond, true);
                }
            }
            // the test fails: on to the next event (a test that can never pass: always)
            if cond {
                self.edge(a, next, !dead, true);
            }
        }
        ids
    }
}

/// a slice's run of events for one trigger: the events and their indices in the slice's list
type Run<'a> = (Vec<&'a Json>, Vec<usize>);

/// `chapterReach` (reach.ts): the chapter's reachability. `groups` = the chapter's groups with each scene in place of
/// its ref. `facts` = the toon's (`toonFacts`); without them every labelled group counts as an entry (a jump may lead
/// there) and no condition is judged.
pub fn chapter_reach(groups: &[Json], facts: Option<&ToonFacts>) -> ChapterReach {
    let mut g = Graph { out: Vec::new(), need: Vec::new(), exit: Vec::new(), at: Vec::new(), loop_kind: Vec::new(), never: Vec::new(), once: Vec::new(), entries: Vec::new(), facts };

    let g_in: Vec<usize> = groups.iter().map(|_| g.node(0, None)).collect();
    let mut gate: Vec<usize> = Vec::new();
    let mut slice_nodes: Vec<Vec<usize>> = Vec::new();
    let mut event_nodes: Vec<Vec<usize>> = Vec::new();
    for (gi, group) in groups.iter().enumerate() {
        let base: Vec<Seg> = vec![Seg::from("webtoon"), Seg::Index(gi)];
        let slices: &[Json] = group.get("slices").and_then(Json::as_array).unwrap_or(&[]);
        let events: &[Json] = group.get("events").and_then(Json::as_array).unwrap_or(&[]);
        let s_nodes: Vec<usize> = (0..slices.len())
            .map(|k| {
                let mut path = base.clone();
                path.extend([Seg::from("slices"), Seg::Index(k)]);
                g.node(0, Some(path))
            })
            .collect();
        slice_nodes.push(s_nodes.clone());
        let script_end = g.node(0, None);
        g.exit[script_end] = true;
        // the script starts when the group's first slice is seen (a group without slices: when it is reached)
        let start = if s_nodes.is_empty() { g_in[gi] } else { s_nodes[0] };
        let mut event_base = base.clone();
        event_base.push(Seg::from("events"));
        event_nodes.push(if events.is_empty() { Vec::new() } else { g.script(events, start, script_end, &event_base, None) });
        if !s_nodes.is_empty() {
            g.edge(g_in[gi], s_nodes[0], false, false);
        }
        let mut last = g_in[gi];
        for (k, s) in slices.iter().enumerate() {
            // slice events run per trigger (one run per click / hover / scroll), placed items' taps run their events;
            // a run group is keyed by triggerKey, in first-seen order like the TS Map
            let mut runs: Vec<(String, Run)> = Vec::new();
            for (j, e) in s.get("events").and_then(Json::as_array).unwrap_or(&[]).iter().enumerate() {
                if !e.get("trigger").is_some_and(truthy) {
                    continue;
                }
                let key = trigger_key(e.get("trigger").unwrap());
                match runs.iter_mut().find(|(k2, _)| *k2 == key) {
                    Some((_, run)) => {
                        run.0.push(e);
                        run.1.push(j);
                    }
                    None => runs.push((key, (vec![e], vec![j]))),
                }
            }
            let mut gates: Vec<usize> = Vec::new();
            for (_, (run_events, run_idx)) in &runs {
                if run_repeat(run_events[0].get("trigger").unwrap_or(&Json::Null)).mode == RepeatMode::Once {
                    let mut path = base.clone();
                    path.extend([Seg::from("slices"), Seg::Index(k), Seg::from("events"), Seg::Index(run_idx[0])]);
                    g.once.push(path);
                }
                let scroll = run_events[0].get("trigger").and_then(|t| t.get("type")).and_then(Json::as_str) == Some("intersect");
                let single = run_events.len() == 1 && run_events[0].get("type").and_then(Json::as_str) == Some("divert") && !is_conditional(run_events[0]);
                let at = if single {
                    // one divert: the group's script from that point – the run ends with the script
                    run_events[0]
                        .get("params")
                        .and_then(|p| p.get("to"))
                        .and_then(Json::as_str)
                        .filter(|t| !t.is_empty())
                        .and_then(|to| events.iter().position(|e| e.get("type").and_then(Json::as_str) == Some("label") && e.get("params").and_then(|p| p.get("name")).and_then(Json::as_str) == Some(to)))
                } else {
                    None
                };
                if let Some(at) = at {
                    let mut path = base.clone();
                    path.extend([Seg::from("slices"), Seg::Index(k), Seg::from("events"), Seg::Index(run_idx[0])]);
                    let ev = g.node(0, Some(path));
                    g.edge(s_nodes[k], ev, false, true);
                    g.edge(ev, event_nodes[gi][at], false, true);
                    if scroll {
                        gates.push(script_end);
                    }
                    continue;
                }
                let end = g.node(0, None);
                g.exit[end] = true;
                let mut run_base = base.clone();
                run_base.extend([Seg::from("slices"), Seg::Index(k), Seg::from("events")]);
                let run_owned: Vec<Json> = run_events.iter().map(|e| (*e).clone()).collect();
                g.script(&run_owned, s_nodes[k], end, &run_base, Some(run_idx));
                if scroll {
                    gates.push(end);
                }
            }
            for (x, item) in s.get("items").and_then(Json::as_array).unwrap_or(&[]).iter().enumerate() {
                let item_events = match item.get("events").and_then(Json::as_array) {
                    Some(list) if !list.is_empty() => list,
                    _ => continue,
                };
                if run_repeat(item).mode == RepeatMode::Once {
                    let mut path = base.clone();
                    path.extend([Seg::from("slices"), Seg::Index(k), Seg::from("items"), Seg::Index(x), Seg::from("events"), Seg::Index(0)]);
                    g.once.push(path);
                }
                let end = g.node(0, None);
                g.exit[end] = true;
                let mut item_base = base.clone();
                item_base.extend([Seg::from("slices"), Seg::Index(k), Seg::from("items"), Seg::Index(x), Seg::from("events")]);
                g.script(item_events, s_nodes[k], end, &item_base, None);
            }
            // scrolling on past the slice: its scroll triggers' runs must have finished (the page waits for them)
            let mut done = s_nodes[k];
            if !gates.is_empty() {
                done = g.node(gates.len() + 1, None);
                g.edge(s_nodes[k], done, false, false);
                for g2 in gates {
                    g.edge(g2, done, false, false);
                }
            }
            if k + 1 < slices.len() {
                g.edge(done, s_nodes[k + 1], false, false);
            }
            last = done;
        }
        // the group is through: its last slice, and its script finished (the page doesn't scroll on before)
        let mut through = last;
        if !events.is_empty() {
            through = g.node(2, None);
            g.edge(last, through, false, false);
            g.edge(script_end, through, false, false);
        }
        gate.push(through);
    }
    for (gi, group) in groups.iter().enumerate() {
        if gi + 1 >= groups.len() {
            break;
        }
        let next_id = groups[gi + 1].get("id").and_then(Json::as_str);
        // linked groups flow on; after a chain the follow-up bar leads to the next group (it needs an id)
        if links_to_next(groups, gi) || (next_id.is_some_and(|id| !id.is_empty()) && !group_end(group)) {
            g.edge(gate[gi], g_in[gi + 1], false, false);
        }
    }
    if !groups.is_empty() {
        g.entries.push(g_in[0]);
    }
    for (gi, group) in groups.iter().enumerate() {
        let id = group.get("id").and_then(Json::as_str);
        if gi > 0 && id.is_some_and(|id| !id.is_empty()) && (facts.is_none() || facts.is_some_and(|f| f.has_label(id.unwrap()))) {
            g.entries.push(g_in[gi]);
        }
    }

    // the walk (`walk(withConditions)`): a cond edge only counts with conditions on; an AND node (`need` > 0) fires
    // when `need` inputs arrived – the count increments on every edge traversal, like the TS
    let walk = |with_conditions: bool| -> Vec<bool> {
        let mut reached = vec![false; g.out.len()];
        let mut count = vec![0usize; g.out.len()];
        let mut queue: Vec<usize> = Vec::new();
        for &e in &g.entries {
            if !reached[e] {
                reached[e] = true;
                queue.push(e);
            }
        }
        while let Some(n) = queue.pop() {
            for e in &g.out[n] {
                if e.cond && !with_conditions {
                    continue;
                }
                if g.need[e.to] > 0 && {
                    count[e.to] += 1;
                    count[e.to] < g.need[e.to]
                } {
                    continue;
                }
                if !reached[e.to] {
                    reached[e.to] = true;
                    queue.push(e.to);
                }
            }
        }
        reached
    };
    let sure = walk(false);
    let maybe = walk(true);
    let reach = |n: usize| if sure[n] { Reach::Reachable } else if maybe[n] { Reach::Conditional } else { Reach::Unreachable };

    // loops: script nodes that are reached but can't get to an end or a jump (walking script edges backwards)
    let mut back: Vec<Vec<usize>> = vec![Vec::new(); g.out.len()];
    for (from, edges) in g.out.iter().enumerate() {
        for e in edges {
            if e.script {
                back[e.to].push(from);
            }
        }
    }
    let mut free = vec![false; g.out.len()];
    let mut queue: Vec<usize> = Vec::new();
    for (n, &x) in g.exit.iter().enumerate() {
        if x {
            free[n] = true;
            queue.push(n);
        }
    }
    while let Some(n) = queue.pop() {
        for &from in &back[n] {
            if !free[from] {
                free[from] = true;
                queue.push(from);
            }
        }
    }
    let loops: Vec<Vec<Seg>> = (0..g.out.len())
        .filter(|&n| g.loop_kind[n] && maybe[n] && !free[n])
        .filter_map(|n| g.at[n].clone())
        .collect();

    ChapterReach {
        groups: g_in.iter().map(|&n| reach(n)).collect(),
        slices: slice_nodes.iter().map(|nodes| nodes.iter().map(|&n| reach(n)).collect()).collect(),
        events: event_nodes.iter().map(|nodes| nodes.iter().map(|&n| reach(n)).collect()).collect(),
        never_true: g.never,
        loops,
        once: g.once,
        stuck: stuck_points(groups).iter().map(|p| p.path.clone()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Json;

    fn segs(value: &Json) -> Vec<Seg> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|s| match s {
                Json::Number(n) => Seg::Index(n.as_u64().unwrap() as usize),
                Json::String(k) => Seg::Key(k.clone()),
                _ => panic!("path segment {s:?}"),
            })
            .collect()
    }

    /// a ToonFacts literal: `{toon?, variables, reads?, labels}`
    fn facts(value: &Json) -> ToonFacts {
        ToonFacts {
            toon: value.get("toon").and_then(Json::as_str).map(String::from),
            variables: value.get("variables").unwrap().strings(),
            reads: value.get("reads").map(|r| r.strings()),
            labels: value.get("labels").unwrap().strings(),
        }
    }

    fn opt_facts(case: &Json) -> Option<ToonFacts> {
        case.get("facts").and_then(|f| if f == &Json::Null { None } else { Some(facts(f)) })
    }

    /// the reach vectors every language runs (server/schema/tables/reach.vectors.json)
    #[test]
    fn the_reach_vectors() {
        let file = Json::parse(include_str!("../../../server/schema/tables/reach.vectors.json")).unwrap();
        let input = |case: &Json| -> Json {
            if case.get("undefined") == Some(&Json::Bool(true)) {
                Json::Null
            } else {
                case.get("value").cloned().unwrap_or(Json::Null)
            }
        };
        for case in file.get("variableKey").unwrap().as_array().unwrap() {
            assert_eq!(
                variable_key(case.get("written").unwrap().as_str().unwrap(), case.get("toon").unwrap().as_str().unwrap()),
                case.get("expect").unwrap().as_str().unwrap(),
                "{case:?}"
            );
        }
        for case in file.get("writtenVariable").unwrap().as_array().unwrap() {
            assert_eq!(
                written_variable(case.get("key").unwrap().as_str().unwrap(), case.get("toon").unwrap().as_str().unwrap()),
                case.get("expect").unwrap().as_str().unwrap(),
                "{case:?}"
            );
        }
        for case in file.get("toonFacts").unwrap().as_array().unwrap() {
            let docs: Vec<Json> = case.get("docs").unwrap().as_array().unwrap().to_vec();
            let options = ToonFactsOptions {
                toon: case.get("toon").and_then(Json::as_str),
                incoming: case.get("incoming").map(|l| Box::leak(l.strings().into_boxed_slice()) as &[String]),
                elsewhere_sets: case.get("elsewhereSets").map(|l| Box::leak(l.strings().into_boxed_slice()) as &[String]),
                elsewhere_reads: case.get("elsewhereReads").map(|l| Box::leak(l.strings().into_boxed_slice()) as &[String]),
            };
            let got = toon_facts(docs.iter(), &options);
            let expect = facts(case.get("expect").unwrap());
            assert_eq!((&got.toon, &got.variables, &got.reads, &got.labels), (&expect.toon, &expect.variables, &expect.reads, &expect.labels), "{case:?}");
        }
        for case in file.get("factKey").unwrap().as_array().unwrap() {
            assert_eq!(
                fact_key(case.get("toon").and_then(Json::as_str), case.get("written").unwrap().as_str().unwrap()),
                case.get("expect").unwrap().as_str().unwrap(),
                "{case:?}"
            );
        }
        for case in file.get("factNames").unwrap().as_array().unwrap() {
            let keys = case.get("keys").unwrap().strings();
            assert_eq!(
                fact_names(case.get("toon").and_then(Json::as_str), keys.iter().map(String::as_str)),
                case.get("expect").unwrap().strings(),
                "{case:?}"
            );
        }
        for case in file.get("similarVariable").unwrap().as_array().unwrap() {
            let known = case.get("known").unwrap().strings();
            let got = similar_variable(case.get("name").unwrap().as_str().unwrap(), known.iter().map(String::as_str));
            // a `undefined` expectation is dropped from the JSON (no `expect` key at all)
            let expect = case.get("expect");
            assert_eq!(got.as_deref(), expect.and_then(|e| e.as_str()), "{case:?}");
        }
        for case in file.get("askVariable").unwrap().as_array().unwrap() {
            let v = input(case);
            let got = ask_variable(&v);
            let expect = case.get("expect").unwrap();
            assert_eq!(got, if expect == &Json::Null { None } else { expect.as_str() }, "{case:?}");
        }
        for case in file.get("isConditional").unwrap().as_array().unwrap() {
            assert_eq!(is_conditional(&input(case)), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("triggerKey").unwrap().as_array().unwrap() {
            assert_eq!(trigger_key(&input(case)), case.get("expect").unwrap().as_str().unwrap(), "{case:?}");
        }
        for case in file.get("runRepeat").unwrap().as_array().unwrap() {
            let repeat = run_repeat(&input(case));
            let expect = case.get("expect").unwrap();
            assert_eq!(repeat.mode.as_str(), expect.get("mode").unwrap().as_str().unwrap(), "mode {case:?}");
            assert_eq!(repeat.every.as_ref().map(Json::to_string), expect.get("every").map(Json::to_string), "every {case:?}");
        }
        for case in file.get("neverTrue").unwrap().as_array().unwrap() {
            let f = opt_facts(case);
            let cond = case.get("condition").filter(|c| *c != &Json::Null);
            assert_eq!(never_true(cond, f.as_ref()), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("chapterReach").unwrap().as_array().unwrap() {
            let groups: &[Json] = case.get("groups").unwrap().as_array().unwrap();
            let f = opt_facts(case);
            let got = chapter_reach(groups, f.as_ref());
            let expect = case.get("expect").unwrap();
            let reaches = |value: &Json| value.as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect::<Vec<_>>();
            assert_eq!(got.groups.iter().map(|r| r.as_str()).collect::<Vec<_>>(), reaches(expect.get("groups").unwrap()), "groups {case:?}");
            assert_eq!(got.slices.len(), expect.get("slices").unwrap().as_array().unwrap().len(), "slices len {case:?}");
            for (g, e) in got.slices.iter().zip(expect.get("slices").unwrap().as_array().unwrap()) {
                assert_eq!(g.iter().map(|r| r.as_str()).collect::<Vec<_>>(), reaches(e), "slices {case:?}");
            }
            assert_eq!(got.events.len(), expect.get("events").unwrap().as_array().unwrap().len(), "events len {case:?}");
            for (g, e) in got.events.iter().zip(expect.get("events").unwrap().as_array().unwrap()) {
                assert_eq!(g.iter().map(|r| r.as_str()).collect::<Vec<_>>(), reaches(e), "events {case:?}");
            }
            for (got_paths, name) in [(&got.never_true, "neverTrue"), (&got.loops, "loops"), (&got.once, "once"), (&got.stuck, "stuck")] {
                let expect_paths = expect.get(name).unwrap().as_array().unwrap();
                assert_eq!(got_paths.len(), expect_paths.len(), "{name} count {case:?}");
                for (g, e) in got_paths.iter().zip(expect_paths.iter()) {
                    assert_eq!(*g, segs(e), "{name} {case:?}");
                }
            }
        }
    }
}
