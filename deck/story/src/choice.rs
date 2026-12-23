use crate::{json::Json, lettering, vn};
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Clone, Debug, Default)]
pub struct Answer {
    pub label: String,
    pub destination: String,
}

fn rows<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn item<'a>(group: &'a Value, placement: &str) -> Option<&'a Value> {
    let mut matches = rows(group, "slices")
        .iter()
        .flat_map(|slice| rows(slice, "items"))
        .filter(|item| item["id"] == placement);
    let found = matches.next()?;
    matches.next().is_none().then_some(found)
}

fn event_id(event: &Value) -> Option<&str> {
    event["id"].as_str().filter(|id| !id.is_empty())
}

fn question_start(group: &Value, placement: &str) -> Option<usize> {
    let item = item(group, placement)?;
    let [divert] = rows(item, "events") else {
        return None;
    };
    if item["action"] != "events" || divert["type"] != "divert" || !divert["if"].is_null() {
        return None;
    }
    let name = divert["params"]["to"].as_str()?;
    let events = rows(group, "events");
    if events
        .iter()
        .filter(|event| event["type"] == "label" && event["params"]["name"] == name)
        .count()
        != 1
    {
        return None;
    }
    let parsed = Json::parse(&group["events"].to_string()).ok()?;
    let point = vn::label_index(Some(&parsed), name);
    if point < 0.0 {
        return None;
    }
    let index = point as usize + 1;
    let question = events.get(index..index + 3)?;
    if question[0]["type"] != "addChoice"
        || question[1]["type"] != "addChoice"
        || question[2]["type"] != "showChoices"
    {
        return None;
    }
    let ids = [
        event_id(&question[0])?,
        event_id(&question[1])?,
        event_id(&question[2])?,
    ];
    if ids[0] == ids[1] || ids[0] == ids[2] || ids[1] == ids[2] {
        return None;
    }
    Some(index)
}

pub fn destinations(group: &Value, placement: &str) -> Vec<String> {
    let parsed = Json::parse(&group["events"].to_string()).ok();
    let mut labels = vn::script_labels(parsed.as_ref());
    if let Some(index) = question_start(group, placement) {
        let events = rows(group, "events");
        let entry = events[index - 1]["params"]["name"].as_str();
        labels.retain(|name| Some(name.as_str()) != entry);
    }
    labels.retain(|name| {
        let mut points = rows(group, "events")
            .iter()
            .filter(|event| event["type"] == "label" && event["params"]["name"] == *name);
        let Some(point) = points.next() else {
            return false;
        };
        let internal = [("question-entry-", "entry"), ("question-end-", "end")]
            .iter()
            .any(|(prefix, suffix)| {
                name.strip_prefix(*prefix).is_some_and(|stem| {
                    event_id(point) == Some(format!("{stem}-question-{suffix}").as_str())
                })
            });
        points.next().is_none() && !internal
    });
    labels
}

pub fn answers(group: &Value, placement: &str, locale: &str) -> Option<[Answer; 2]> {
    let item = item(group, placement)?;
    if (item["events"].is_null() || item["events"].as_array().is_some_and(Vec::is_empty))
        && (item["action"].is_null() || item["action"] == "events")
    {
        return Some([Answer::default(), Answer::default()]);
    }
    let start = question_start(group, placement)?;
    let read = |event: &Value| {
        Some(Answer {
            label: lettering::editable_text(&event["params"]["label"], locale),
            destination: event["params"]["onSelect"]["divert"]["to"].as_str()?.into(),
        })
    };
    let events = rows(group, "events");
    Some([read(&events[start])?, read(&events[start + 1])?])
}

pub fn save(
    group: &mut Value,
    placement: &str,
    source: &str,
    locale: &str,
    proposal: &[Answer; 2],
) -> Option<()> {
    let allowed = destinations(group, placement);
    let original = answers(group, placement, locale)?;
    let existing = question_start(group, placement);
    if proposal[0].destination == proposal[1].destination
        || proposal.iter().zip(&original).any(|(answer, before)| {
            (answer.label.trim().is_empty() && (existing.is_none() || answer.label != before.label))
                || !allowed.contains(&answer.destination)
        })
    {
        return None;
    }
    let mut changed = group.clone();
    if let Some(start) = existing {
        let events = changed["events"].as_array_mut()?;
        for (index, answer) in proposal.iter().enumerate() {
            let params = events[start + index]["params"].as_object_mut()?;
            if answer.label != original[index].label {
                lettering::set_localized_text(
                    params.get_mut("label")?,
                    source,
                    locale,
                    &answer.label,
                )?;
            }
            if answer.destination != original[index].destination {
                *params
                    .get_mut("onSelect")?
                    .get_mut("divert")?
                    .get_mut("to")? = json!(answer.destination);
            }
        }
    } else {
        let events = changed["events"].as_array_mut()?;
        let stem = if placement.len() <= 36
            && placement
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        {
            placement.to_owned()
        } else {
            let mut hasher = DefaultHasher::new();
            placement.hash(&mut hasher);
            format!("{:016x}", hasher.finish())
        };
        let prefix = format!("{stem}-question");
        let entry = format!("question-entry-{stem}");
        let end = format!("question-end-{stem}");
        let all_labels = vn::script_labels(Json::parse(&group["events"].to_string()).ok().as_ref());
        if all_labels.contains(&entry) || all_labels.contains(&end) {
            return None;
        }
        let ids = [
            "skip", "entry", "answer-1", "answer-2", "show", "end", "tap",
        ]
        .map(|suffix| format!("{prefix}-{suffix}"));
        let held_ids = rows(group, "events")
            .iter()
            .chain(
                rows(group, "slices")
                    .iter()
                    .flat_map(|slice| rows(slice, "events")),
            )
            .chain(
                rows(group, "slices")
                    .iter()
                    .flat_map(|slice| rows(slice, "items"))
                    .flat_map(|item| rows(item, "events")),
            );
        if held_ids
            .filter_map(event_id)
            .any(|id| ids.iter().any(|candidate| candidate == id))
        {
            return None;
        }
        events.push(json!({"id":ids[0],"type":"divert","params":{"to":end}}));
        events.push(json!({"id":ids[1],"type":"label","params":{"name":entry}}));
        for (index, answer) in proposal.iter().enumerate() {
            events.push(json!({"id":ids[index+2],"type":"addChoice","params":{"label":{locale:answer.label},"onSelect":{"divert":{"to":answer.destination}}}}));
        }
        events.push(json!({"id":ids[4],"type":"showChoices","params":{}}));
        events.push(json!({"id":ids[5],"type":"label","params":{"name":end}}));
        let item = changed["slices"]
            .as_array_mut()?
            .iter_mut()
            .filter_map(|slice| slice.get_mut("items")?.as_array_mut())
            .flatten()
            .find(|item| item["id"] == placement)?;
        item["action"] = json!("events");
        item["events"] = json!([{"id":ids[6],"type":"divert","params":{"to":entry}}]);
    }
    *group = changed;
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        neutral::{NeutralLanguages, resolve_group},
        validate::group::{CheckCtx, check_group},
    };

    #[test]
    fn two_answers_use_existing_routes_and_keep_ids_and_locale_maps() {
        let mut group = json!({"id":"page","slices":[{"image":"top.webp","width":390,"height":624,"items":[{"id":"first","item":"asset","rect":{"x":0,"y":0,"width":10,"height":10}},{"id":"second","item":"asset","rect":{"x":20,"y":20,"width":10,"height":10}}]}],"events":[
            {"id":"skip","type":"divert","params":{"to":"end"}},
            {"id":"stay","type":"label","params":{"name":"stay"}},
            {"id":"stayed","type":"showMessage","params":{"text":{"en":"Stayed"},"wait":false}},
            {"id":"stay-end","type":"divert","params":{"to":"end"}},
            {"id":"go","type":"label","params":{"name":"go"}},
            {"id":"went","type":"showMessage","params":{"text":{"en":"Went"},"wait":false}},
            {"id":"end","type":"label","params":{"name":"end"}}
        ]});
        let before = group.clone();
        let mut proposal = [
            Answer {
                label: "Stay".into(),
                destination: "stay".into(),
            },
            Answer {
                label: "Go".into(),
                destination: "go".into(),
            },
        ];
        save(&mut group, "second", "en", "en", &proposal).unwrap();
        assert_eq!(&rows(&group, "events")[..7], rows(&before, "events"));
        assert_eq!(
            group["slices"][0]["items"][0],
            before["slices"][0]["items"][0]
        );
        let start = question_start(&group, "second").unwrap();
        let question = &rows(&group, "events")[start..start + 3];
        assert_eq!(
            question
                .iter()
                .map(|event| event["type"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["addChoice", "addChoice", "showChoices"]
        );
        assert_ne!(question[0]["id"], question[1]["id"]);
        assert_ne!(question[1]["id"], question[2]["id"]);
        let resolved = resolve_group(
            &Json::parse(&group.to_string()).unwrap(),
            "en",
            &NeutralLanguages {
                source: "en",
                languages: &["en".into(), "de".into()],
            },
        );
        let problems = check_group(&resolved, &[], &CheckCtx::default());
        assert!(
            !problems.iter().any(|problem| problem.level == "error"),
            "{problems:?}"
        );
        let valid = group.clone();
        let mut invalid = group.clone();
        invalid["events"][start]["params"]["onSelect"]["divert"]["to"] = json!("missing");
        let invalid = resolve_group(
            &Json::parse(&invalid.to_string()).unwrap(),
            "en",
            &NeutralLanguages {
                source: "en",
                languages: &["en".into()],
            },
        );
        assert!(
            check_group(&invalid, &[], &CheckCtx::default())
                .iter()
                .any(|problem| problem.level == "error" && problem.message.contains("missing"))
        );
        proposal[0].destination = "missing".into();
        assert!(save(&mut group, "second", "en", "en", &proposal).is_none());
        assert_eq!(group, valid);
        proposal[0] = Answer {
            label: "Bleiben".into(),
            destination: "stay".into(),
        };
        proposal[1].label = "Gehen".into();
        save(&mut group, "second", "en", "de", &proposal).unwrap();
        let mut revision = group.clone();
        proposal[0].label = "Hier bleiben".into();
        save(&mut group, "second", "en", "de", &proposal).unwrap();
        revision["events"][start]["params"]["label"]["de"] = json!("Hier bleiben");
        assert_eq!(group, revision);
    }
}
