use crate::rig::content::Pin;
use crate::scene_document::{FillerRef, RigPin, SceneDocument};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub type Entries = BTreeMap<String, Value>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    Holder(usize),
    Node(usize),
}

struct Target {
    at: At,
    label: String,
    kind: &'static str,
    id: String,
    before: Option<Pin>,
}

fn targets(doc: &SceneDocument) -> impl Iterator<Item = Target> + '_ {
    let holders = doc.holders.iter().enumerate().filter_map(|(i, h)| {
        let subject = match &h.rig {
            Some(rig) => rig.subject()?.to_string(),
            None => FillerRef::parse(h.filler.as_deref()?).ok()?.rig_subject()?,
        };
        let before = h.rig.as_ref().and_then(|r| Some(Pin {
            id: subject.clone(),
            version: r.version.clone()?,
            bundle_version: r.bundle_version.clone(),
        }));
        Some(Target { at: At::Holder(i), label: h.id.clone(), kind: "rig", id: subject, before })
    });
    let nodes = doc.nodes.iter().enumerate().filter_map(|(i, n)| {
        let id = n.kind.strip_prefix(crate::modreg::PREFIX)?.to_string();
        Some(Target { at: At::Node(i), label: n.id.clone(), kind: "module", id, before: n.module_pin().ok().flatten() })
    });
    holders.chain(nodes)
}

impl Target {
    fn key(&self) -> String {
        format!("{}:{}", self.kind, self.id)
    }
}

/// The exact placements requested by the shared loader.
pub fn selectors(doc: &SceneDocument) -> Vec<String> {
    targets(doc).filter_map(|t| {
        let pin = t.before?;
        let valid = crate::rig::content::safe_id(&pin.id) && pin.exact();
        valid.then(|| pin.selector(t.kind))
    }).collect::<BTreeSet<_>>().into_iter().collect()
}

/// Request the currently selected versions along with the newest published candidates.
pub fn update_selectors(doc: &SceneDocument) -> Vec<String> {
    targets(doc).filter(|t| crate::rig::content::safe_id(&t.id)).map(|t| t.key()).chain(selectors(doc)).collect::<BTreeSet<_>>().into_iter().collect()
}

/// The displayed change and the exact candidate that was previewed.
#[derive(Debug, Clone)]
pub struct Update {
    at: At,
    pub label: String,
    key: String,
    before: Option<Pin>,
    after: Pin,
    pub differences: Vec<(String, String)>,
    entry: Value,
}

impl Update {
    pub fn selector(&self) -> String {
        format!("{}@{}", self.key, self.after.version)
    }

    pub fn apply(&self, doc: &mut SceneDocument) -> anyhow::Result<Entries> {
        use anyhow::Context;
        let target = targets(doc).find(|t| t.at == self.at).context("the placement was removed")?;
        anyhow::ensure!(target.key() == self.key && target.before == self.before && target.label == self.label, "the placement changed after this preview");
        match self.at {
            At::Holder(i) => {
                doc.holders[i].rig = Some(RigPin {
                    rig: self.key.clone(),
                    id: Some(self.after.id.clone()),
                    version: Some(self.after.version.clone()),
                    bundle_version: self.after.bundle_version.clone(),
                });
            }
            At::Node(i) => {
                doc.nodes[i].params.insert("module_pin".into(), toml::Value::try_from(&self.after)?);
            }
        }
        Ok(BTreeMap::from([(self.after.selector(target.kind), self.entry.clone())]))
    }
}

/// The exact version an entry of scene-content's `placements` is.
pub fn pin_of(entry: &Value) -> Option<Pin> {
    Some(Pin {
        id: entry.get("id")?.as_str()?.into(),
        version: entry.get("version")?.as_str()?.into(),
        bundle_version: entry.get("bundle_version").and_then(Value::as_str).map(str::to_owned),
    })
}

/// The newest published version of one placed thing, against the version its use is pinned to.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub pin: Pin,
    pub differences: Vec<(String, String)>,
    pub entry: Value,
}

/// The update `entries` offer a use of `<kind>:<id>` pinned to `before`; `None` = it is on the newest, or an entry the
/// comparison needs was not given.
pub fn candidate(kind: &str, id: &str, before: Option<&Pin>, entries: &Entries) -> Option<Candidate> {
    let entry = entries.get(&format!("{kind}:{id}"))?;
    let pin = pin_of(entry)?;
    if pin.id != id || before == Some(&pin) { return None }
    let mut differences = Vec::new();
    if let Some(before) = before {
        let from = entries.get(&before.selector(kind))?;
        diff("", Some(from), Some(entry), &mut differences);
    } else {
        differences.push(("Version".into(), format!("Follows catalog → {}", pin.version)));
        // Review the dependencies that will become exact even on the first pin.
        diff("", None, Some(entry), &mut differences);
    }
    Some(Candidate { pin, differences, entry: entry.clone() })
}

pub fn updates(doc: &SceneDocument, entries: &Entries) -> Vec<Update> {
    targets(doc).filter_map(|t| {
        let Candidate { pin: after, differences, entry } = candidate(t.kind, &t.id, t.before.as_ref(), entries)?;
        let key = t.key();
        Some(Update { at: t.at, label: t.label, key, before: t.before, after, differences, entry })
    }).collect()
}

fn diff(path: &str, before: Option<&Value>, after: Option<&Value>, out: &mut Vec<(String, String)>) {
    if before == after { return; }
    match (before, after) {
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            for key in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
                if key != "url" { diff(&format!("{path}/{key}"), a.get(key), b.get(key), out); }
            }
        }
        (None, Some(Value::Object(fields))) | (Some(Value::Object(fields)), None) if !fields.is_empty() => {
            for (key, value) in fields {
                if key != "url" {
                    diff(&format!("{path}/{key}"), before.map(|_| value), after.map(|_| value), out);
                }
            }
        }
        (Some(Value::Array(a)), Some(Value::Array(b))) => {
            for i in 0..a.len().max(b.len()) {
                diff(&format!("{path}/{i}"), a.get(i), b.get(i), out);
            }
        }
        (None, Some(Value::Array(items))) | (Some(Value::Array(items)), None) if !items.is_empty() => {
            for (i, value) in items.iter().enumerate() {
                diff(&format!("{path}/{i}"), before.map(|_| value), after.map(|_| value), out);
            }
        }
        _ => {
            let a = before.map(Value::to_string).unwrap_or_else(|| "absent".into());
            let b = after.map(Value::to_string).unwrap_or_else(|| "absent".into());
            out.push((path.trim_start_matches('/').into(), format!("{a} → {b}")));
        }
    }
}
