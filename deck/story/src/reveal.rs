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
    if !slices
        .iter()
        .flat_map(|slice| rows(slice, "dialog"))
        .any(|dialog| dialog["id"] == box_id)
    {
        return None;
    }
    let item = slices
        .iter_mut()
        .filter_map(|slice| slice.get_mut("items")?.as_array_mut())
        .flatten()
        .find(|item| item["id"] == placement)?;
    let events = item
        .as_object_mut()?
        .entry("events")
        .or_insert_with(|| json!([]))
        .as_array_mut()?;
    let event = if let Some(event) = events
        .iter_mut()
        .find(|event| event["type"] == "showTextBox")
    {
        event["params"]["dialog"] = box_id.into();
        event.clone()
    } else {
        let event = json!({"type":"showTextBox","id":format!("{placement}-reveal"),"params":{"dialog":box_id}});
        events.push(event.clone());
        event
    };
    item["action"] = "events".into();
    bindings(&json!({"slices":slices}), Some(&event), Some(placement))
        .into_iter()
        .next()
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
}
