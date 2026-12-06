//! Per-locale documents → one language-neutral document (agents/NEUTRAL.md "Migration"), ported from
//! @scutoons/content `neutralize.ts`: the conversion of the stored `chapter:<toon>:<n>:<l>`, `season:<toon>:<n>:<l>`
//! documents into `chapter:<toon>:<n>` … (neutral.rs). Pure; used by the creator's Convert page and
//! scripts/dev/neutralize.mjs.
//!
//! - The source locale's document is the structure. Every text leaf becomes a locale map with the value of each
//!   locale (blank ones too); `release` and season `sequence[].status` likewise. `language` and the chapter's
//!   deprecated `status` are dropped; `accepted_warnings` of every locale are kept (union).
//! - Items of arrays are matched by index. A locale whose array has another length, or whose VN event at an index
//!   has another type, does not match: its texts below that point are not taken (never guessed) and are listed
//!   (`text-lost`), the mismatch too (`structure`).
//! - Every other field must be the same in every locale; where a locale differs the source wins (`differs`).
//! - A locale without a text the source has (or with a blank one) resolves to the source's text (`text-missing`).
//!
//! The toon settings are folded into the toon entry `toon:<toon>` instead (`neutralize_toon`).
use crate::json::{self, deep_equal, Json};
use crate::neutral::is_locale_value;

/// the toon entry's per-language fields (@scutoons/content content.ts TOON_TEXT_FIELDS)
pub const TOON_TEXT_FIELDS: [&str; 4] = ["title", "description", "release", "languageStatus"];

/// the language-neutral toon settings, stored once in the index entry (content.ts TOON_NEUTRAL_FIELDS)
pub const TOON_NEUTRAL_FIELDS: [&str; 6] = ["authors", "chapters", "thumbnail", "map", "announce", "tile"];

/// the pseudo-locale of the toon entry's own value in a report (`values.entry`)
pub const TOON_ENTRY: &str = "entry";

const ACCEPTED: &str = "accepted_warnings";

/// a context name in the document tree, `None` = a neutral object compared field by field (neutralize.ts `Ctx`)
type Ctx = Option<&'static str>;

fn text_fields(ctx: Ctx) -> &'static [&'static str] {
    match ctx {
        Some("chapter") | Some("season") => &["title", "description", "release"],
        Some("story") => &["title"],
        Some("toon") => &["title", "description", "release", "status"],
        Some("toon-entry") => &TOON_TEXT_FIELDS,
        Some("dialog") => &["text"],
        Some("sequence") => &["status"],
        Some("params-showMessage") => &["text"],
        Some("params-addChoice") => &["label"],
        Some("params-askText") => &["text", "placeholder", "answer", "default"],
        _ => &[],
    }
}

/// the context of a node from its kind (`kind` of forEachText / neutralize); an unknown one walks nothing
fn ctx_of(kind: &str) -> Ctx {
    match kind {
        "chapter" => Some("chapter"),
        "season" => Some("season"),
        "story" => Some("story"),
        "group" => Some("group"),
        "slice" => Some("slice"),
        "dialog" => Some("dialog"),
        "item" => Some("item"),
        "event" => Some("event"),
        "sequence" => Some("sequence"),
        "toon" => Some("toon"),
        "toon-entry" => Some("toon-entry"),
        "params-showMessage" => Some("params-showMessage"),
        "params-addChoice" => Some("params-addChoice"),
        "params-askText" => Some("params-askText"),
        _ => None,
    }
}

fn drop_fields(ctx: Ctx) -> &'static [&'static str] {
    match ctx {
        Some("chapter") => &["language", "status"],
        Some("season") | Some("toon") => &["language"],
        _ => &[],
    }
}

fn child_ctx(ctx: Ctx, node: &Json, key: &str) -> Ctx {
    if ctx == Some("event") && key == "params" {
        return match node.get("type").and_then(Json::as_str) {
            Some("showMessage") => Some("params-showMessage"),
            Some("addChoice") => Some("params-addChoice"),
            Some("askText") => Some("params-askText"),
            _ => None,
        };
    }
    match (ctx, key) {
        (Some("chapter"), "scenes") => Some("story"),
        // a story scene's representations: only a webtoon scene holds texts (its slices and events)
        (Some("story"), "representations") => Some("group"),
        (Some("group"), "slices") => Some("slice"),
        (Some("group"), "events") => Some("event"),
        (Some("slice"), "dialog") => Some("dialog"),
        (Some("slice"), "events") => Some("event"),
        (Some("slice"), "items") => Some("item"),
        (Some("item"), "events") => Some("event"),
        (Some("season"), "sequence") => Some("sequence"),
        _ => None,
    }
}

/// a report row (`NeutralDifference`): `{ kind, path, values, missing?, invisible? }` – `invisible` only when true
fn difference(kind: &str, path: &str, values: Vec<(String, Json)>, missing: Option<Vec<String>>, invisible: bool) -> Json {
    let mut out = vec![("kind".to_string(), Json::String(kind.to_string())), ("path".to_string(), Json::String(path.to_string())), ("values".to_string(), Json::Object(values))];
    if let Some(missing) = missing {
        out.push(("missing".to_string(), Json::Array(missing.into_iter().map(Json::String).collect())));
    }
    if invisible {
        out.push(("invisible".to_string(), Json::Bool(true)));
    }
    Json::Object(out)
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_string()
    } else {
        format!("{path}.{key}")
    }
}

fn join_index(path: &str, index: usize) -> String {
    if path.is_empty() {
        index.to_string()
    } else {
        format!("{path}.{index}")
    }
}

/// Every text leaf below a node (path → value), by the same rules as the conversion
fn collect_texts(node: &Json, ctx: Ctx, path: &str, out: &mut Vec<(String, Json)>) {
    let Some(ctx) = ctx else { return };
    if let Some(items) = node.as_array() {
        for (i, item) in items.iter().enumerate() {
            collect_texts(item, Some(ctx), &join_index(path, i), out);
        }
        return;
    }
    let Some(entries) = node.entries() else { return };
    for (key, value) in entries {
        if text_fields(Some(ctx)).contains(&key.as_str()) {
            if is_locale_value(value) {
                out.push((join(path, key), value.clone()));
            }
        } else {
            collect_texts(value, child_ctx(Some(ctx), node, key), &join(path, key), out);
        }
    }
}

/// one `forEachText` visit: the path (array segments like the TS `Path`), the stored value, the leaf kind
pub struct TextLeaf {
    pub path: Vec<Json>,
    pub value: Json,
    pub leaf: String,
}

/**
 * Every locale-map leaf of a neutral document (texts, `release`, season `sequence[].status`), by the same rules as
 * the conversion: the path into the document (array indices as numbers) and the stored value (a locale map – or an
 * older plain value). Leaves that are missing are not visited.
 */
pub fn for_each_text(kind: &str, doc: &Json) -> Vec<TextLeaf> {
    let mut out = Vec::new();
    fn walk(node: &Json, ctx: Ctx, path: &[Json], out: &mut Vec<TextLeaf>) {
        let Some(ctx) = ctx else { return };
        if let Some(items) = node.as_array() {
            for (i, item) in items.iter().enumerate() {
                let mut at = path.to_vec();
                at.push(Json::Number(i.into()));
                walk(item, Some(ctx), &at, out);
            }
            return;
        }
        let Some(entries) = node.entries() else { return };
        for (key, value) in entries {
            let mut at = path.to_vec();
            at.push(Json::String(key.clone()));
            if text_fields(Some(ctx)).contains(&key.as_str()) {
                let leaf = if ctx == "dialog" {
                    "dialog"
                } else if ctx == "params-showMessage" || (ctx == "params-askText" && key == "text") {
                    "message"
                } else if ctx == "params-askText" {
                    "hint"
                } else if ctx == "params-addChoice" {
                    "choice"
                } else if key == "languageStatus" {
                    "status"
                } else {
                    key.as_str()
                };
                out.push(TextLeaf { path: at, value: value.clone(), leaf: leaf.to_string() });
            } else {
                walk(value, child_ctx(Some(ctx), node, key), &at, out);
            }
        }
    }
    walk(doc, if kind == "toon" { Some("toon-entry") } else { ctx_of(kind) }, &[], &mut out);
    out
}

struct Merger<'a> {
    report: Vec<Json>,
    base: &'a str,
}

impl<'a> Merger<'a> {
    fn lost(&mut self, locale: &str, node: &Json, ctx: Ctx, path: &str) {
        let mut texts = Vec::new();
        collect_texts(node, ctx, path, &mut texts);
        for (p, text) in texts {
            self.report.push(difference("text-lost", &p, vec![(locale.to_string(), text)], None, false));
        }
    }

    /// a neutral (non-text) value: the base's; differing locales are reported
    fn plain(&mut self, value: &Json, others: &[(String, Json)], path: &str) -> Json {
        let differ: Vec<(String, Json)> = others.iter().filter(|(_, v)| !deep_equal(v, value)).cloned().collect();
        if !differ.is_empty() {
            let mut values = vec![(self.base.to_string(), value.clone())];
            values.extend(differ);
            self.report.push(difference("differs", path, values, None, false));
        }
        value.clone()
    }

    fn value(&mut self, value: &Json, others: Vec<(String, Json)>, path: &str, ctx: Ctx) -> Json {
        if ctx.is_none() {
            // a neutral object is compared field by field (finer paths in the report); anything else as a whole
            return if value.is_object() && others.iter().all(|(_, o)| o.is_object()) {
                self.object(value.entries().unwrap(), others, path, None)
            } else {
                self.plain(value, &others, path)
            };
        }
        if !matches!(value, Json::Array(_) | Json::Object(_)) {
            return self.plain(value, &others, path);
        }
        if let Some(items) = value.as_array() {
            let mut aligned: Vec<(String, Json)> = Vec::new();
            let mut counts: Vec<(String, Json)> = Vec::new();
            for (locale, other) in others {
                match other.as_array() {
                    Some(list) if list.len() == items.len() => aligned.push((locale, other)),
                    _ => {
                        counts.push((locale.clone(), other.as_array().map(|l| Json::Number(l.len().into())).unwrap_or_else(|| other.clone())));
                        self.lost(&locale, &other, ctx, path);
                    }
                }
            }
            if !counts.is_empty() {
                let mut values = vec![(self.base.to_string(), Json::Number(items.len().into()))];
                values.extend(counts);
                self.report.push(difference("structure", path, values, None, false));
            }
            let merged: Vec<Json> = items
                .iter()
                .enumerate()
                .map(|(i, item)| self.value(item, aligned.iter().map(|(l, o)| (l.clone(), o.as_array().unwrap()[i].clone())).collect(), &join_index(path, i), ctx))
                .collect();
            return Json::Array(merged);
        }
        // an object: the other's `type` must match an event's
        let mut aligned: Vec<(String, Json)> = Vec::new();
        for (locale, other) in others {
            if other.is_object() && (ctx != Some("event") || other.get("type") == value.get("type")) {
                aligned.push((locale, other));
            } else {
                let type_of = |v: &Json| v.get("type").cloned().unwrap_or_else(|| Json::String("object".to_string()));
                self.report.push(difference(
                    "structure",
                    path,
                    vec![(self.base.to_string(), type_of(value)), (locale.clone(), if other.is_object() { type_of(&other) } else { other.clone() })],
                    None,
                    false,
                ));
                self.lost(&locale, &other, ctx, path);
            }
        }
        self.object(value.entries().unwrap(), aligned, path, ctx)
    }

    fn object(&mut self, node: &[(String, Json)], others: Vec<(String, Json)>, path: &str, ctx: Ctx) -> Json {
        let mut out: Vec<(String, Json)> = Vec::new();
        let mut keys: Vec<String> = node.iter().map(|(k, _)| k.clone()).collect();
        for (_, other) in &others {
            for (key, _) in other.entries().unwrap() {
                if !keys.contains(key) {
                    keys.push(key.clone());
                }
            }
        }
        for key in keys {
            if ctx.is_some() && drop_fields(ctx).contains(&key.as_str()) {
                continue;
            }
            let at = join(path, &key);
            if key == ACCEPTED {
                // the union of every locale's accepted warnings (strings only, first-seen order)
                let mut lists: Vec<&Json> = Vec::new();
                if let Some(v) = node.iter().find(|(k, _)| *k == key).map(|(_, v)| v) {
                    lists.push(v);
                }
                for (_, o) in &others {
                    if let Some(v) = o.get(&key) {
                        lists.push(v);
                    }
                }
                let mut union: Vec<Json> = Vec::new();
                for list in lists.into_iter().filter_map(Json::as_array) {
                    for item in list {
                        if matches!(item, Json::String(_)) && !union.iter().any(|u| u == item) {
                            union.push(item.clone());
                        }
                    }
                }
                if !union.is_empty() {
                    out.push((key, Json::Array(union)));
                }
                continue;
            }
            let here = node.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone());
            let with_: Vec<(String, Json)> = others.iter().filter(|(_, o)| o.has(&key)).map(|(l, o)| (l.clone(), o.get(&key).unwrap().clone())).collect();
            if ctx.is_some() && text_fields(ctx).contains(&key.as_str()) {
                let mut map: Vec<(String, Json)> = Vec::new();
                if let Some(value) = &here {
                    map.push((self.base.to_string(), value.clone()));
                }
                for (locale, other) in &with_ {
                    map.push((locale.clone(), other.clone()));
                }
                let source = here.as_ref().filter(|v| is_locale_value(v));
                let blank: Vec<(String, Json)> = others
                    .iter()
                    .filter(|(_, o)| !o.get(&key).is_some_and(is_locale_value))
                    .map(|(l, o)| (l.clone(), o.get(&key).cloned().unwrap_or(Json::Null)))
                    .collect();
                if source.is_some() && !blank.is_empty() {
                    self.report.push(difference("text-missing", &at, blank, None, false));
                }
                out.push((key, Json::Object(map)));
                continue;
            }
            let sub = ctx.and_then(|c| child_ctx(Some(c), &Json::Object(node.to_vec()), &key));
            let Some(value) = here else {
                // only other locales have it: the base's structure wins
                self.report.push(difference("differs", &at, with_.clone(), Some(vec![self.base.to_string()]), false));
                for (locale, other) in with_ {
                    self.lost(&locale, &other, sub, &at);
                }
                continue;
            };
            let without: Vec<String> = others.iter().filter(|(_, o)| !o.has(&key)).map(|(l, _)| l.clone()).collect();
            if !without.is_empty() {
                self.report.push(difference("differs", &at, vec![(self.base.to_string(), value.clone())], Some(without), false));
            }
            let merged = self.value(&value, with_, &at, sub);
            out.push((key, merged));
        }
        Json::Object(out)
    }
}

fn js_string(value: &Json) -> String {
    match value {
        Json::String(s) => s.clone(),
        Json::Number(n) => {
            if n.as_f64().is_some_and(|f| f.fract() == 0.0 && f.abs() < 9_007_199_254_740_992.0) {
                (n.as_f64().unwrap() as i64).to_string()
            } else {
                n.to_string()
            }
        }
        Json::Bool(b) => b.to_string(),
        Json::Null => "null".to_string(),
        other => other.to_string(),
    }
}

fn present<'a>(docs: &'a [(String, Json)]) -> Vec<(&'a str, &'a Json)> {
    docs.iter().filter(|(_, d)| !matches!(d, Json::Null)).map(|(l, d)| (l.as_str(), d)).collect()
}

fn neutralize(kind: &str, docs: &[(String, Json)], source: &str) -> Result<Json, String> {
    let present = present(docs);
    if present.is_empty() {
        return Err(format!("neutralize {kind}: no document"));
    }
    let base = if present.iter().any(|(l, _)| *l == source) { source } else { present[0].0 };
    let mut merger = Merger { report: Vec::new(), base };
    if base != source {
        let mut values = vec![(source.to_string(), Json::Null)];
        values.extend(present.iter().map(|(l, _)| (l.to_string(), Json::Bool(true))));
        merger.report.push(difference("source-missing", "", values, None, false));
    }
    let base_doc = present.iter().find(|(l, _)| *l == base).unwrap().1;
    let others: Vec<(String, Json)> = present.iter().filter(|(l, _)| *l != base).map(|(l, d)| (l.to_string(), (*d).clone())).collect();
    let doc = merger.value(base_doc, others.clone(), "", ctx_of(kind));
    let mut locales = vec![Json::String(base.to_string())];
    locales.extend(others.iter().map(|(l, _)| Json::String(l.clone())));
    Ok(Json::Object(vec![
        ("doc".to_string(), doc),
        ("report".to_string(), Json::Array(merger.report)),
        ("locales".to_string(), Json::Array(locales)),
        ("base".to_string(), Json::String(base.to_string())),
    ]))
}

/// Per-locale chapter documents (`{ de: Chapter, en: Chapter }`, any order; the source first is best) → one neutral chapter
pub fn neutralize_chapter(docs: &[(String, Json)], source: &str) -> Result<Json, String> {
    neutralize("chapter", docs, source)
}

/// Per-locale season documents → one neutral season
pub fn neutralize_season(docs: &[(String, Json)], source: &str) -> Result<Json, String> {
    neutralize("season", docs, source)
}

/// neutralizeChapter / neutralizeSeason by kind
pub fn neutralize_docs(kind: &str, docs: &[(String, Json)], source: &str) -> Result<Json, String> {
    neutralize(kind, docs, source)
}

// ── Conversion plan (the creator's Convert page and scripts/dev/neutralize.mjs) ──────────────────────────────────

fn version_id(version: &Json) -> Option<&Json> {
    version.get("id")
}

/// the versions in the toon's language order (source first, then the rest, then locales the toon doesn't list, sorted)
fn ordered<'a>(by_locale: &'a [(String, Json)], languages: &[String]) -> Vec<(String, &'a Json)> {
    let mut out: Vec<(String, &Json)> = Vec::new();
    for language in languages {
        if let Some((_, v)) = by_locale.iter().find(|(l, _)| l == language) {
            out.push((language.clone(), v));
        }
    }
    let mut rest: Vec<&str> = by_locale.iter().map(|(l, _)| l.as_str()).filter(|l| !languages.iter().any(|k| k == l)).collect();
    rest.sort();
    for locale in rest {
        out.push((locale.to_string(), &by_locale.iter().find(|(l, _)| l == locale).unwrap().1));
    }
    out
}

/**
 * What the conversion of one entity stores (agents/NEUTRAL.md decision 6): the published per-locale versions → a
 * published neutral version; when a locale has a newer draft (or the entity was never published) the newest versions
 * → a draft neutral version after it. Steps whose content the neutral entity already has are `unchanged`.
 */
pub fn plan_conversion(input: &Json) -> Result<Json, String> {
    let kind = input.get("kind").and_then(Json::as_str).unwrap_or("");
    let source = input.get("source").and_then(Json::as_str).unwrap_or("");
    let languages = input.get("languages").map(Json::strings).unwrap_or_default();
    let published: &[(String, Json)] = input.get("published").and_then(Json::entries).unwrap_or(&[]);
    let newest: &[(String, Json)] = input.get("newest").and_then(Json::entries).unwrap_or(&[]);
    let mut variants: Vec<(&str, Vec<(String, &Json)>)> = Vec::new();
    if !published.is_empty() {
        variants.push(("published", ordered(published, &languages)));
    }
    if newest.iter().any(|(l, v)| version_id(v) != published.iter().find(|(pl, _)| pl == l).and_then(|(_, pv)| version_id(pv))) {
        variants.push(("draft", ordered(newest, &languages)));
    }
    let mut published_json = input.get("neutralPublished").filter(|v| !matches!(v, Json::Null)).map(|v| v.to_string());
    let mut newest_json = input.get("neutralNewest").filter(|v| !matches!(v, Json::Null)).map(|v| v.to_string());
    let mut steps = Vec::new();
    for (status, versions) in variants {
        let docs: Vec<(String, Json)> = versions.iter().map(|(l, v)| (l.clone(), v.get("content").cloned().unwrap_or(Json::Null))).collect();
        let result = neutralize_docs(kind, &docs, source)?;
        let doc = result.get("doc").unwrap().clone();
        let json = doc.to_string();
        let unchanged = (if status == "published" { &published_json } else { &newest_json }).as_deref() == Some(json.as_str());
        steps.push(Json::Object(vec![
            ("status".to_string(), Json::String(status.to_string())),
            ("doc".to_string(), doc),
            ("report".to_string(), result.get("report").unwrap().clone()),
            (
                "versions".to_string(),
                Json::String(versions.iter().map(|(l, v)| format!("{l}#{}", js_string(v.get("id").unwrap_or(&Json::Null)))).collect::<Vec<_>>().join(" ")),
            ),
            ("unchanged".to_string(), Json::Bool(unchanged)),
        ]));
        if !unchanged {
            newest_json = Some(json.clone());
            if status == "published" {
                published_json = Some(json);
            }
        }
    }
    Ok(Json::Array(steps))
}

// ── Toon settings → the toon entry (agents/NEUTRAL.md step 4) ─────────────────────────────────────────────────────

/// Whether a toon entry holds the toon's texts (content.ts `hasToonTexts`)
pub fn has_toon_texts(entry: &Json) -> bool {
    entry.get("title").is_some_and(Json::is_object)
}

/**
 * The per-language toon settings (`{ de: ToonSettings, en: … }`) folded into the toon entry: a copy of `entry` with
 * `title` / `description` / `release` as locale maps and `languageStatus` = the settings' `status` per language.
 * Everything else of the settings is reported (see neutralize.ts for the field rules).
 */
pub fn neutralize_toon(entry: &Json, docs: &[(String, Json)], source: &str) -> Result<Json, String> {
    let present = present(docs);
    if present.is_empty() {
        return Err("neutralizeToon: no toon settings".to_string());
    }
    let base = if present.iter().any(|(l, _)| *l == source) { source } else { present[0].0 };
    let mut merger = Merger { report: Vec::new(), base };
    if base != source {
        let mut values = vec![(source.to_string(), Json::Null)];
        values.extend(present.iter().map(|(l, _)| (l.to_string(), Json::Bool(true))));
        merger.report.push(difference("source-missing", "", values, None, false));
    }
    let base_doc = present.iter().find(|(l, _)| *l == base).unwrap().1;
    let others: Vec<(String, Json)> = present.iter().filter(|(l, _)| *l != base).map(|(l, d)| (l.to_string(), (*d).clone())).collect();
    let merged = merger.value(base_doc, others.clone(), "", ctx_of("toon"));
    let mut report = merger.report;
    let mut out = entry.entries().map(|e| e.to_vec()).unwrap_or_default();
    let entry_has = |out: &[(String, Json)], key: &str| out.iter().any(|(k, _)| k == key);
    // languages differing in a field no reader saw (the entry's neutral setting won; `download` was ignored)
    for row in report.iter_mut() {
        let top = row.get("path").and_then(Json::as_str).unwrap_or("").split('.').next().unwrap_or("").to_string();
        if top == "download" || (TOON_NEUTRAL_FIELDS.contains(&top.as_str()) && entry_has(&out, &top)) {
            if let Some(entries) = json::entries_mut(row) {
                json::set(entries, "invisible", Json::Bool(true));
            }
        }
    }
    for field in TOON_TEXT_FIELDS {
        out.retain(|(k, _)| k != field);
    }
    // the texts in the order of TOON_TEXT_FIELDS (title, description, release, languageStatus)
    for (field, from) in [("title", "title"), ("description", "description"), ("release", "release"), ("languageStatus", "status")] {
        if let Some(value) = merged.get(from) {
            json::set(&mut out, field, value.clone());
        }
    }
    for (key, value) in merged.entries().map(|e| e.to_vec()).unwrap_or_default() {
        if key == "title" || key == "description" || key == "release" || key == "status" {
            continue;
        }
        if key == ACCEPTED {
            let mut union: Vec<Json> = out.iter().find(|(k, _)| *k == ACCEPTED).and_then(|(_, v)| v.as_array()).map(|a| a.to_vec()).unwrap_or_default();
            if let Some(list) = value.as_array() {
                for item in list {
                    if !union.iter().any(|u| u == item) {
                        union.push(item.clone());
                    }
                }
            }
            json::set(&mut out, ACCEPTED, Json::Array(union));
        } else if key == "id" {
            let entry_id = out.iter().find(|(k, _)| *k == "id").map(|(_, v)| v.clone()).unwrap_or(Json::Null);
            if !deep_equal(&value, &entry_id) {
                report.push(difference("differs", "id", vec![(TOON_ENTRY.to_string(), entry_id), (base.to_string(), value)], None, false));
            }
        } else if TOON_NEUTRAL_FIELDS.contains(&key.as_str()) {
            if !entry_has(&out, &key) {
                json::set(&mut out, &key, value.clone());
                report.push(difference("differs", &key, vec![(base.to_string(), value)], Some(vec![TOON_ENTRY.to_string()]), true));
            } else {
                let existing = out.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()).unwrap_or(Json::Null);
                if !deep_equal(&existing, &value) {
                    report.push(difference("differs", &key, vec![(TOON_ENTRY.to_string(), existing), (base.to_string(), value)], None, true));
                }
            }
        } else {
            report.push(difference("differs", &key, vec![(base.to_string(), value)], Some(vec![TOON_ENTRY.to_string()]), key == "download"));
        }
    }
    // the old name (`i18n.<l>.name`) folded into `title` (decision 4: one name)
    let (doc, mut fold_report) = fold_toon_name(&Json::Object(out));
    report.append(&mut fold_report);
    let mut locales = vec![Json::String(base.to_string())];
    locales.extend(others.iter().map(|(l, _)| Json::String(l.clone())));
    Ok(Json::Object(vec![
        ("doc".to_string(), doc),
        ("report".to_string(), Json::Array(report)),
        ("locales".to_string(), Json::Array(locales)),
        ("base".to_string(), Json::String(base.to_string())),
    ]))
}

/// Whether a toon entry still stores the deprecated `i18n` (the old per-language name; decision 4: the name is `title`)
pub fn has_legacy_toon_name(entry: &Json) -> bool {
    entry.is_object() && entry.has("i18n")
}

/**
 * The deprecated `i18n.<l>.name` folded into the entry's `title` (owner decision 4, 2026-10-06: one name): a language
 * without a title (missing / blank) gets its `i18n` name; where both differ the title wins (reported: `differs` at
 * `i18n.<l>.name`, `entry` = the old name, `<l>` = the title kept). `i18n` is dropped (an old `description` in it no
 * reader showed: reported `invisible`). An entry without `i18n` comes back unchanged (a copy), report empty.
 */
pub fn fold_toon_name(entry: &Json) -> (Json, Vec<Json>) {
    let mut out = entry.entries().map(|e| e.to_vec()).unwrap_or_default();
    let mut report = Vec::new();
    if !entry.has("i18n") {
        return (Json::Object(out), report);
    }
    let i18n: Vec<(String, Json)> = entry.get("i18n").and_then(Json::entries).map(|e| e.to_vec()).unwrap_or_default();
    out.retain(|(k, _)| k != "i18n");
    let mut title: Vec<(String, Json)> = entry.get("title").and_then(Json::entries).map(|e| e.to_vec()).unwrap_or_default();
    let mut changed = false;
    for (locale, value) in i18n {
        let Some(fields) = value.entries() else { continue };
        let name = fields.iter().find(|(k, _)| k == "name").map(|(_, v)| v.clone());
        if name.as_ref().is_some_and(is_locale_value) {
            let name = name.unwrap();
            let existing = title.iter().find(|(k, _)| *k == locale).map(|(_, v)| v.clone());
            if !existing.as_ref().is_some_and(is_locale_value) {
                json::set(&mut title, &locale, name);
                changed = true;
            } else if !deep_equal(existing.as_ref().unwrap(), &name) {
                report.push(difference("differs", &format!("i18n.{locale}.name"), vec![(TOON_ENTRY.to_string(), name), (locale.clone(), existing.unwrap())], None, false));
            }
        }
        if let Some(description) = fields.iter().find(|(k, _)| k == "description").map(|(_, v)| v.clone()) {
            if is_locale_value(&description) {
                report.push(difference("differs", &format!("i18n.{locale}.description"), vec![(TOON_ENTRY.to_string(), description)], None, true));
            }
        }
    }
    if changed || entry.get("title").is_some_and(Json::is_object) {
        json::set(&mut out, "title", Json::Object(title));
    }
    (Json::Object(out), report)
}

/// What folding a toon's settings into its entry stores (neutralize.ts `planToonConversion`, decision 6 like
/// `planConversion`; an entry with texts that still stores `i18n` gets only the name fold).
pub fn plan_toon_conversion(input: &Json) -> Result<Json, String> {
    let entry_published = input.get("entryPublished").filter(|v| !matches!(v, Json::Null));
    let entry_newest = input.get("entryNewest").filter(|v| !matches!(v, Json::Null)).or(entry_published);
    let Some(newest_entry) = entry_newest else { return Ok(Json::Array(vec![])) };
    let source = input.get("source").and_then(Json::as_str).unwrap_or("");
    let languages = input.get("languages").map(Json::strings).unwrap_or_default();
    if has_toon_texts(newest_entry.get("content").unwrap_or(&Json::Null)) {
        return plan_toon_name_fold(entry_published, newest_entry);
    }
    let published: &[(String, Json)] = input.get("published").and_then(Json::entries).unwrap_or(&[]);
    let newest: &[(String, Json)] = input.get("newest").and_then(Json::entries).unwrap_or(&[]);
    if newest.is_empty() {
        return Ok(Json::Array(vec![]));
    }
    let mut steps = Vec::new();
    let mut step = |status: &str, entry: &Json, settings: &[(String, Json)]| -> Result<(), String> {
        let versions = ordered(settings, &languages);
        let docs: Vec<(String, Json)> = versions.iter().map(|(l, v)| (l.clone(), v.get("content").cloned().unwrap_or(Json::Null))).collect();
        let result = neutralize_toon(entry.get("content").unwrap_or(&Json::Null), &docs, source)?;
        let mut version_parts = vec![format!("toon#{}", js_string(version_id(entry).unwrap_or(&Json::Null)))];
        version_parts.extend(versions.iter().map(|(l, v)| format!("{l}#{}", js_string(v.get("id").unwrap_or(&Json::Null)))));
        steps.push(Json::Object(vec![
            ("status".to_string(), Json::String(status.to_string())),
            ("doc".to_string(), result.get("doc").unwrap().clone()),
            ("report".to_string(), result.get("report").unwrap().clone()),
            ("versions".to_string(), Json::String(version_parts.join(" "))),
        ]));
        Ok(())
    };
    let published_step = entry_published.is_some() && !published.is_empty();
    if published_step {
        step("published", entry_published.unwrap(), published)?;
    }
    let published_id = entry_published.and_then(|e| version_id(e));
    let newer = version_id(newest_entry) != published_id
        || newest.iter().any(|(l, v)| version_id(v) != published.iter().find(|(pl, _)| pl == l).and_then(|(_, pv)| version_id(pv)));
    if !published_step || newer {
        step("draft", newest_entry, newest)?;
    }
    Ok(Json::Array(steps))
}

/**
 * An entry that has its texts but still stores the deprecated `i18n` (converted before decision 4): the name folded
 * into `title` – a published version after the published entry when that one has `i18n`, a draft after the newest
 * when it is newer and has `i18n`. Nothing once no version stores `i18n` (idempotent).
 */
fn plan_toon_name_fold(published: Option<&Json>, newest: &Json) -> Result<Json, String> {
    let mut steps = Vec::new();
    let mut step = |status: &str, entry: &Json| {
        let (doc, report) = fold_toon_name(entry.get("content").unwrap_or(&Json::Null));
        steps.push(Json::Object(vec![
            ("status".to_string(), Json::String(status.to_string())),
            ("doc".to_string(), doc),
            ("report".to_string(), Json::Array(report)),
            ("versions".to_string(), Json::String(format!("toon#{}", js_string(version_id(entry).unwrap_or(&Json::Null))))),
            ("nameOnly".to_string(), Json::Bool(true)),
        ]));
    };
    // a published version without texts is never folded here (its name alone would open the toon's pages – no settings)
    let published_step = published.is_some_and(|p| has_toon_texts(p.get("content").unwrap_or(&Json::Null)) && has_legacy_toon_name(p.get("content").unwrap()));
    if published_step {
        step("published", published.unwrap());
    }
    if version_id(newest) != published.and_then(version_id) && has_legacy_toon_name(newest.get("content").unwrap_or(&Json::Null)) {
        step("draft", newest);
    }
    Ok(Json::Array(steps))
}

/**
 * The differences a reader would see (the creator's conversion notice): texts that are not taken (`text-lost`), and
 * neutral fields that differ where the reader shows them (not the deprecated / invisible ones: `interaction`,
 * season `credits`, `accepted_warnings`).
 */
pub fn visible_differences(report: &Json) -> Json {
    let hidden = |path: &str| path.split('.').any(|part| part == "interaction" || part == "credits");
    let rows = report
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter(|r| {
                    if r.get("invisible") == Some(&Json::Bool(true)) {
                        return false;
                    }
                    match r.get("kind").and_then(Json::as_str) {
                        Some("text-lost") | Some("text-missing") | Some("structure") => true,
                        Some("differs") => !hidden(r.get("path").and_then(Json::as_str).unwrap_or("")),
                        _ => false,
                    }
                })
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Json::Array(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docs_of(case: &Json) -> Vec<(String, Json)> {
        case.get("docs").and_then(Json::entries).map(|e| e.to_vec()).unwrap_or_default()
    }

    /// the cases every language runs (server/schema/tables/neutralize.vectors.json)
    #[test]
    fn the_neutralize_vectors() {
        let file = Json::parse(include_str!("../../../server/schema/tables/neutralize.vectors.json")).unwrap();
        for case in file.get("forEachText").unwrap().as_array().unwrap() {
            let got: Vec<Json> = for_each_text(case.get("kind").unwrap().as_str().unwrap(), case.get("doc").unwrap())
                .into_iter()
                .map(|l| Json::Object(vec![("path".to_string(), Json::Array(l.path)), ("value".to_string(), l.value), ("leaf".to_string(), Json::String(l.leaf))]))
                .collect();
            assert!(deep_equal(&Json::Array(got), case.get("expect").unwrap()), "{case:?}");
        }
        for case in file.get("neutralizeDocs").unwrap().as_array().unwrap() {
            let docs = docs_of(case);
            match neutralize_docs(case.get("kind").unwrap().as_str().unwrap(), &docs, case.get("source").unwrap().as_str().unwrap()) {
                Ok(result) => assert!(deep_equal(&result, case.get("expect").unwrap()), "{case:?}"),
                Err(_) => assert_eq!(case.get("expect").unwrap(), &Json::String("throws".to_string()), "{case:?}"),
            }
        }
        for case in file.get("neutralizeToon").unwrap().as_array().unwrap() {
            let docs = docs_of(case);
            match neutralize_toon(case.get("entry").unwrap(), &docs, case.get("source").unwrap().as_str().unwrap()) {
                Ok(result) => {
                    if !deep_equal(&result, case.get("expect").unwrap()) {
                        panic!("GOT {}\nWANT {}\nCASE {case:?}", result.to_string(), case.get("expect").unwrap().to_string());
                    }
                }
                Err(_) => assert_eq!(case.get("expect").unwrap(), &Json::String("throws".to_string()), "{case:?}"),
            }
        }
        for case in file.get("planConversion").unwrap().as_array().unwrap() {
            let got = plan_conversion(case.get("input").unwrap()).unwrap();
            assert!(deep_equal(&got, case.get("expect").unwrap()), "{case:?}");
        }
        for case in file.get("planToonConversion").unwrap().as_array().unwrap() {
            let got = plan_toon_conversion(case.get("input").unwrap()).unwrap();
            assert!(deep_equal(&got, case.get("expect").unwrap()), "{case:?}");
        }
        for case in file.get("foldToonName").unwrap().as_array().unwrap() {
            let (doc, report) = fold_toon_name(case.get("entry").unwrap());
            let got = Json::Object(vec![("doc".to_string(), doc), ("report".to_string(), Json::Array(report))]);
            assert!(deep_equal(&got, case.get("expect").unwrap()), "{case:?}");
        }
        for case in file.get("hasLegacyToonName").unwrap().as_array().unwrap() {
            assert_eq!(has_legacy_toon_name(case.get("entry").unwrap()), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("hasToonTexts").unwrap().as_array().unwrap() {
            assert_eq!(has_toon_texts(case.get("entry").unwrap()), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("visibleDifferences").unwrap().as_array().unwrap() {
            assert!(deep_equal(&visible_differences(case.get("report").unwrap()), case.get("expect").unwrap()), "{case:?}");
        }
    }
}
