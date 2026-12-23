use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevealBinding {
    pub placement: Option<String>,
    pub event: Option<String>,
    pub box_id: String,
}

fn rows<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

pub fn bindings(
    group: &Value,
    selected: Option<&Value>,
    placement: Option<&str>,
) -> Vec<RevealBinding> {
    let slices = rows(group, "slices");
    let boxes = slices.iter().flat_map(|slice| rows(slice, "dialog"));
    let mut result = Vec::new();
    let mut add = |events: &[Value], owner: Option<&str>| {
        if selected.is_some() && owner != placement {
            return;
        }
        for event in events {
            if selected.is_some_and(|candidate| {
                ["type", "id", "params", "if"]
                    .iter()
                    .any(|key| candidate[*key] != event[*key])
            }) || event["type"] != "showTextBox"
            {
                continue;
            }
            let Some(id) = event["params"]["dialog"]
                .as_str()
                .filter(|id| !id.is_empty())
            else {
                continue;
            };
            if boxes.clone().any(|dialog| dialog["id"] == id) {
                result.push(RevealBinding {
                    placement: owner.map(str::to_owned),
                    event: event["id"].as_str().map(str::to_owned),
                    box_id: id.to_owned(),
                });
            }
        }
    };
    add(rows(group, "events"), None);
    for slice in slices {
        add(rows(slice, "events"), None);
        for item in rows(slice, "items") {
            if item["action"] == "events" {
                add(rows(item, "events"), item["id"].as_str());
            }
        }
    }
    result
}

pub fn link(slices: &mut [Value], placement: &str, box_id: &str) -> Option<RevealBinding> {
    if placement.is_empty() || box_id.is_empty() || slices
        .iter()
        .flat_map(|slice| rows(slice, "dialog"))
        .filter(|dialog| dialog["id"] == box_id)
        .count() != 1
    {
        return None;
    }
    let dialogs: Vec<String> = slices.iter().flat_map(|slice| rows(slice, "dialog")).filter_map(|dialog| dialog["id"].as_str().map(str::to_owned)).collect();
    let mut items = slices
        .iter_mut()
        .filter_map(|slice| slice.get_mut("items")?.as_array_mut())
        .flatten()
        .filter(|item| item["id"] == placement);
    let item = items.next()?;
    if items.next().is_some() {
        return None;
    }
    let existing = rows(item, "events");
    if let Some(event) = existing.iter().find(|event| event["type"] == "showTextBox") {
        let id = event["id"].as_str().filter(|id| !id.is_empty())?;
        let old = event["params"]["dialog"].as_str().filter(|id| !id.is_empty())?;
        if item["action"] != "events"
            || existing.iter().filter(|row| row["id"] == id).count() != 1
            || dialogs.iter().filter(|id| id.as_str() == old).count() != 1
        {
            return None;
        }
    }
    let mut changed = item.clone();
    let events = changed
        .as_object_mut()?
        .entry("events")
        .or_insert_with(|| json!([]))
        .as_array_mut()?;
    let mut reveals = events.iter_mut().filter(|event| event["type"] == "showTextBox");
    let event = if let Some(event) = reveals.next() {
        if reveals.next().is_some() {
            return None;
        }
        event.get_mut("params")?.as_object_mut()?.insert("dialog".into(), box_id.into());
        event.clone()
    } else {
        let id = format!("{placement}-reveal");
        if events.iter().any(|event| event["id"] == id) {
            return None;
        }
        let event = json!({"type":"showTextBox","id":id,"params":{"dialog":box_id}});
        events.push(event.clone());
        event
    };
    changed["action"] = "events".into();
    *item = changed;
    Some(RevealBinding {
        placement: Some(placement.to_owned()),
        event: event["id"].as_str().map(str::to_owned),
        box_id: box_id.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_and_reveal_across_slices() {
        let mut slices = [
            json!({"width":390,"height":500,"items":[{"id":"other"},{"id":"linked"}]}),
            json!({"width":390,"height":625,"dialog":[{"id":"seam","text":{"en":"One step.","de":"Ein Schritt."}}]}),
        ];
        let linked = link(&mut slices, "linked", "seam").unwrap();
        let event = &slices[0]["items"][1]["events"][0];
        let group = json!({"slices":slices});
        assert_eq!(bindings(&group, Some(event), Some("other")), vec![]);
        assert_eq!(bindings(&group, Some(event), Some("linked")), vec![linked]);
        assert_eq!(bindings(&group, None, None).len(), 1);
    }

    #[test]
    fn link_preserves_event_order_and_refuses_ambiguous_targets() {
        let mut slices = [json!({"items":[{"id":"other","item":"asset"},{"id":"linked","item":"asset","action":"events","events":[{"id":"before","type":"label"},{"id":"old","type":"showTextBox","params":{"dialog":"a"}},{"id":"after","type":"label"}]}],"dialog":[{"id":"a"},{"id":"b"}]})];
        let mut expected = slices.clone();
        expected[0]["items"][1]["events"][1]["params"]["dialog"] = json!("b");
        for _ in 0..2 {
            assert_eq!(link(&mut slices, "linked", "b").unwrap().event.as_deref(), Some("old"));
            assert_eq!(slices, expected);
        }
        assert!(link(&mut slices, "linked", "missing").is_none());
        assert_eq!(slices, expected);
        for path in ["items", "dialog"] {
            let mut ambiguous = expected.clone();
            let rows = ambiguous[0][path].as_array_mut().unwrap();
            rows.push(rows[1].clone());
            let before = ambiguous.clone();
            assert!(link(&mut ambiguous, "linked", "b").is_none());
            assert_eq!(ambiguous, before);
        }
        let events = slices[0]["items"][1]["events"].as_array_mut().unwrap();
        events.push(events[1].clone());
        let before = slices.clone();
        assert!(link(&mut slices, "linked", "b").is_none());
        assert_eq!(slices, before);
    }

}
