//! The deck editor's publish checklist and review calls for the open rigging documents — the same API and review
//! rules the browser's creator dialog uses (#1145: the deck editor publishes too, the browser's publishing stays).
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};

pub type Request = Arc<dyn Fn(&str, Option<Value>) -> Result<Value, String> + Send + Sync>;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Version {
    pub key: String,
    pub version: u64,
}

#[derive(Deserialize)]
struct Entity {
    key: String,
    latest: u64,
    published: Option<u64>,
    toon: Option<String>,
    #[serde(default)]
    same_as_published: bool,
    #[serde(default)]
    read_only: bool,
    needed_by: Option<String>,
}

impl Entity {
    fn pending(&self) -> bool {
        self.published.is_none_or(|v| v < self.latest) && !self.same_as_published && !self.read_only
    }
}

#[derive(Deserialize)]
struct Index {
    entities: Vec<Entity>,
}

#[derive(Deserialize)]
struct Plan {
    entities: Vec<Entity>,
    refused: Vec<Refusal>,
}

#[derive(Deserialize)]
struct Review {
    id: u64,
    key: String,
    version: u64,
}

#[derive(Default, Deserialize)]
struct Reviews {
    needs_review: Vec<String>,
    to_review: Vec<Review>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Publish,
    Submit,
    Approve(u64),
}

pub struct Line {
    pub item: Version,
    pub action: Action,
    pub detail: String,
    pub needed_by: Option<String>,
    pub refusal: Option<String>,
    pub chosen: bool,
}

impl Line {
    pub fn choose(&mut self, chosen: bool) {
        self.chosen = chosen && self.refusal.is_none();
    }
}

fn decode<T: serde::de::DeserializeOwned>(answer: Value) -> Result<T, String> {
    serde_json::from_value(answer).map_err(|e| format!("Unexpected API answer: {e}"))
}

fn rank(key: &str) -> Option<usize> {
    let (kind, _) = key.split_once(':')?;
    // an experience goes out after its scenes, a scene after what it plays
    ["module", "instrument", "preset", "rig", "rig-preset", "scene", "experience"].iter().position(|k| *k == kind)
}

pub fn load(request: &Request, roots: &[Version]) -> Result<Vec<Line>, String> {
    let index: Index = decode(request("entities?toon=", None)?)?;
    let reviews: Reviews = request("reviews", None).and_then(decode).unwrap_or_default();
    let scope: BTreeSet<_> = roots.iter().map(|root| root.key.as_str()).collect();
    let mut blocked = Vec::new();
    let mut files = Vec::new();
    for row in index.entities.into_iter().filter(|row| scope.contains(row.key.as_str()) && rank(&row.key).is_some()) {
        let held = roots.iter().find(|root| root.key == row.key).unwrap();
        if row.read_only {
            continue;
        }
        if row.latest != held.version {
            blocked.push(Line {
                item: held.clone(), action: Action::Publish, needed_by: None, detail: String::new(),
                refusal: Some(format!("Version {} is available. Reload before publishing.", row.latest)), chosen: false,
            });
        } else if row.pending() {
            files.push(row);
        }
    }
    let mut plan = Plan { entities: Vec::new(), refused: Vec::new() };
    if !files.is_empty() {
        let versions: Vec<_> = files.iter().map(|row| Version { key: row.key.clone(), version: row.latest }).collect();
        plan = decode(request("entities/publish/plan", Some(json!({ "versions": versions })))?)?;
    }
    let mut seen: BTreeSet<_> = scope.iter().map(|key| key.to_string()).collect();
    files.extend(plan.entities.into_iter().filter(|row| rank(&row.key).is_some() && row.pending() && seen.insert(row.key.clone())));
    let review_keys: BTreeSet<_> = reviews.to_review.iter().filter(|row| seen.contains(&row.key)).map(|row| row.key.as_str()).collect();
    let mut lines: Vec<_> = reviews.to_review.iter().filter(|row| review_keys.contains(row.key.as_str())).map(|row| Line {
        item: Version { key: row.key.clone(), version: row.version },
        action: Action::Approve(row.id), detail: "In review".into(), needed_by: None, refusal: None, chosen: true,
    }).collect();
    files.sort_by(|a, b| rank(&a.key).cmp(&rank(&b.key)).then_with(|| a.key.cmp(&b.key)));
    lines.extend(files.into_iter().filter(|row| !review_keys.contains(row.key.as_str())).map(|row| {
        let refusal = plan.refused.iter().find(|r| r.key == row.key).map(|r| r.reason.clone());
        let review = row.toon.as_ref().is_some_and(|toon| reviews.needs_review.iter().any(|r| r == "*" || r == toon));
        Line {
            item: Version { key: row.key, version: row.latest },
            action: if review { Action::Submit } else { Action::Publish },
            detail: if review { "Submit for review" } else if row.published.is_none() { "New" } else { "Changed" }.into(),
            needed_by: row.needed_by,
            chosen: refusal.is_none(),
            refusal,
        }
    }));
    blocked.retain(|row| !review_keys.contains(row.item.key.as_str()));
    lines.extend(blocked);
    Ok(lines)
}

#[derive(Deserialize)]
struct Refusal {
    key: String,
    reason: String,
}

#[derive(Deserialize)]
struct Published {
    key: String,
    version: PublishedVersion,
}

#[derive(Deserialize)]
struct PublishedVersion {
    id: u64,
}

#[derive(Deserialize)]
struct Partial {
    published: Vec<Published>,
    refused: Vec<Refusal>,
    review: Vec<String>,
}

#[derive(Deserialize)]
struct Approved {
    keys: Vec<String>,
}

#[derive(Deserialize)]
struct Submitted {
    reviewers: Vec<String>,
}

pub struct Build {
    pub item: Version,
    pub base: u64,
    pub descriptor: Value,
    pub wasm: Value,
}

#[derive(Default)]
pub struct Report {
    pub published: Vec<Version>,
    pub for_review: Vec<Version>,
    pub builds: Vec<Build>,
    pub messages: Vec<(bool, String)>,
}

impl Report {
    pub fn error(&mut self, why: String) {
        self.messages.push((true, why));
    }
}

pub fn send(request: &Request, lines: Vec<Line>, note: &str) -> Report {
    let mut report = Report::default();
    if let Err(why) = send_chosen(request, lines, note, &mut report) {
        report.error(why);
    }
    report
}

fn send_chosen(request: &Request, lines: Vec<Line>, note: &str, report: &mut Report) -> Result<(), String> {
    let mut approvals = Vec::new();
    let mut live = Vec::new();
    let mut review = Vec::new();
    for line in lines.into_iter().filter(|l| l.chosen && l.refusal.is_none()) {
        match line.action {
            Action::Approve(id) => approvals.push((id, line.item)),
            Action::Publish => live.push(line.item),
            Action::Submit => review.push(line.item),
        }
    }
    if !approvals.is_empty() {
        approvals.sort_by_key(|(id, _)| *id);
        let ids: Vec<_> = approvals.iter().map(|(id, _)| *id).collect();
        let done: Approved = decode(request("reviews/publish", Some(json!({ "ids": ids, "note": note.trim() })))?)?;
        report.published.extend(approvals.into_iter().map(|(_, item)| item).filter(|item| done.keys.contains(&item.key)));
    }
    for item in live.iter_mut().chain(review.iter_mut()) {
        let Some(id) = item.key.strip_prefix("module:") else { continue };
        let built = request("modules/compile", Some(json!({ "factory": id, "base": item.version })))
            .map_err(|e| format!("{}: {e}", item.key))?;
        let version = built.pointer("/version/id").and_then(Value::as_u64).filter(|v| *v >= item.version)
            .ok_or_else(|| format!("{}: build response has no draft version", item.key))?;
        if built["module"].as_str() != Some(item.key.as_str()) {
            return Err(format!("{}: build response names a different module", item.key));
        }
        let base = std::mem::replace(&mut item.version, version);
        let mut wasm = built["wasm"].clone();
        if let Some(fields) = wasm.as_object_mut() {
            fields.remove("url");
        }
        report.builds.push(Build { item: item.clone(), base, descriptor: built["descriptor"].clone(), wasm });
    }
    if !live.is_empty() {
        let result: Partial = decode(request("entities/publish", Some(json!({ "versions": live, "partial": true })))?)?;
        report.published.extend(result.published.into_iter().map(|row| Version { key: row.key, version: row.version.id }));
        for r in result.refused {
            report.error(format!("{}: {}", r.key, r.reason));
        }
        review.extend(live.into_iter().filter(|item| result.review.contains(&item.key)));
    }
    report.for_review = review;
    Ok(())
}

pub fn submit(request: &Request, items: &[Version], note: &str) -> Result<String, String> {
    let result: Submitted = decode(request("reviews", Some(json!({ "items": items, "note": note.trim() })))?)?;
    Ok(format!("Submitted {} for review to {}", items.len(), result.reviewers.join(", ")))
}

#[derive(Deserialize)]
pub struct Fixture {
    pub roots: Vec<Version>,
    requests: VecDeque<Exchange>,
}

#[derive(Deserialize)]
struct Exchange {
    path: String,
    body: Option<Value>,
    answer: Option<Value>,
    error: Option<String>,
}

impl Fixture {
    pub fn request(self) -> Request {
        let queue = Mutex::new(self.requests);
        Arc::new(move |path, body| {
            let mut queue = queue.lock().unwrap();
            let next = queue.front().ok_or_else(|| format!("Unexpected fixture request: {path}"))?;
            if next.path != path || next.body != body {
                return Err(format!("Unexpected fixture request: {path} {body:?}. Expected {} {:?}.", next.path, next.body));
            }
            let next = queue.pop_front().unwrap();
            next.answer.ok_or_else(|| next.error.unwrap_or_else(|| format!("{path}: fixture has no answer")))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(key: &str, version: u64) -> Version {
        Version { key: key.into(), version }
    }

    fn fixture(text: &str) -> (Vec<Version>, Request) {
        let fixture: Fixture = serde_json::from_str(text).unwrap();
        (fixture.roots.clone(), fixture.request())
    }

    #[test]
    fn fixture_publishes_rigging_documents_and_submits_the_server_review() {
        let (roots, request) = fixture(include_str!("../tests/fixtures/publish/rigging.json"));
        let lines = load(&request, &roots).unwrap();
        assert_eq!(lines.len(), 5);
        assert!(lines.iter().all(|l| l.chosen));
        assert_eq!(lines[0].needed_by.as_deref(), Some("instrument:fixture_bell"));
        let report = send(&request, lines, "");
        assert_eq!(report.published, [
            version("module:fixture_own", 25), version("instrument:fixture_bell", 22), version("preset:fixture_bell_soft", 23),
        ]);
        assert_eq!(report.builds[0].base, 20);
        assert_eq!(report.builds[0].item.version, 25);
        assert!(report.builds[0].wasm.get("url").is_none());
        assert_eq!(report.for_review, [version("rig:character.fixture", 21)]);
        assert!(report.messages[0].1.contains("waits for a review"));
        assert_eq!(submit(&request, &report.for_review, " Fixture note ").unwrap(), "Submitted 1 for review to reviewer@example.invalid");
    }

    #[test]
    fn a_review_uses_the_submitted_version_and_a_stale_row_cannot_be_ticked() {
        let (roots, request) = fixture(r#"{
          "roots": [{"key":"rig:character.fixture","version":11},{"key":"instrument:bell","version":21}],
          "requests": [
            {"path":"entities?toon=","answer":{"entities":[{"key":"rig:character.fixture","latest":12},{"key":"instrument:bell","latest":22}]}},
            {"path":"reviews","answer":{"needs_review":["*"],"to_review":[{"id":42,"key":"rig:character.fixture","version":10},{"id":43,"key":"rig:character.other","version":51}]}},
            {"path":"reviews/publish","body":{"ids":[42],"note":"Ready"},"answer":{"keys":["rig:character.fixture"]}}
          ]
        }"#);
        let mut lines = load(&request, &roots).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].item.version, 10);
        assert!(lines[1].refusal.as_ref().unwrap().contains("Reload"));
        lines[1].choose(true);
        assert!(!lines[1].chosen);
        assert_eq!(send(&request, lines, "Ready").published, [version("rig:character.fixture", 10)]);
    }

    #[test]
    fn a_failed_compile_never_sends_a_publish_request() {
        let (_, request) = fixture(r#"{
          "roots": [],
          "requests": [{"path":"modules/compile","body":{"factory":"own","base":1},"error":"The module does not compile."}]
        }"#);
        let lines = vec![
            Line { item: version("module:own", 1), action: Action::Publish, detail: String::new(), refusal: None, needed_by: None, chosen: true },
            Line { item: version("rig:character.fixture", 2), action: Action::Publish, detail: String::new(), refusal: None, needed_by: None, chosen: true },
        ];
        let report = send(&request, lines, "");
        assert!(report.published.is_empty() && report.for_review.is_empty() && report.builds.is_empty());
        assert_eq!(report.messages, [(true, "module:own: The module does not compile.".into())]);
    }

    #[test]
    fn cleared_choices_do_not_write_and_success_pins_the_rig_version() {
        let (_, request) = fixture(r#"{
          "roots": [],
          "requests": [{"path":"entities/publish","body":{"versions":[{"key":"rig:character.fixture","version":21}],"partial":true},
            "answer":{"published":[{"key":"rig:character.fixture","version":{"id":21}}],"refused":[],"review":[]}}]
        }"#);
        let make = |chosen| Line { item: version("rig:character.fixture", 21), action: Action::Publish, detail: String::new(), refusal: None, needed_by: None, chosen };
        assert!(send(&request, vec![make(false)], "").messages.is_empty());
        let sent = send(&request, vec![make(true)], "");
        assert_eq!(sent.published, [version("rig:character.fixture", 21)]);
        assert!(sent.messages.is_empty());
    }
}
