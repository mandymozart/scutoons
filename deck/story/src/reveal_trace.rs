use serde_json::Value;

#[derive(Debug, PartialEq)]
pub struct PlacementTrace {
    pub key: String,
    pub placement: String,
    pub asset: String,
    pub events: Vec<EventTrace>,
}

#[derive(Debug, PartialEq)]
pub struct EventTrace {
    pub key: String,
    pub event: String,
    pub box_id: String,
    pub text: String,
    pub source: Option<String>,
}

fn rows<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn identity(value: &Value) -> Option<&str> {
    value["id"].as_str().filter(|id| !id.is_empty())
}

fn key_piece(id: &str) -> String {
    id.replace('%', "%25")
        .replace('/', "%2F")
        .replace('>', "%3E")
}

pub fn saved_reveals(
    doc: &Value,
    scene: &str,
    representation: &str,
) -> Option<Vec<PlacementTrace>> {
    let scenes = rows(doc, "scenes");
    let mut matching = scenes
        .iter()
        .enumerate()
        .filter(|(_, row)| row["id"] == scene);
    let (scene_index, selected_scene) = matching.next()?;
    if matching.next().is_some() {
        return None;
    }
    let reps = rows(selected_scene, "representations");
    let mut matching = reps
        .iter()
        .enumerate()
        .filter(|(_, row)| row["id"] == representation);
    let (rep_index, rep) = matching.next()?;
    if matching.next().is_some() || rep["kind"] != "webtoon" {
        return None;
    }
    let slices = rows(rep, "slices");
    let all_placements = scenes
        .iter()
        .flat_map(|scene| rows(scene, "representations"))
        .flat_map(|rep| rows(rep, "slices"))
        .flat_map(|slice| rows(slice, "items"));
    let mut traces = Vec::new();
    for (slice_index, slice) in slices.iter().enumerate() {
        for (item_index, item) in rows(slice, "items").iter().enumerate() {
            let placement = identity(item);
            let unique = placement.is_some_and(|id| {
                all_placements
                    .clone()
                    .filter(|row| identity(row) == Some(id))
                    .count()
                    == 1
            });
            let key = if unique {
                format!("item:{}", key_piece(placement.unwrap()))
            } else {
                format!("item@{slice_index}/{item_index}")
            };
            let mut trace = PlacementTrace {
                key: key.clone(),
                placement: placement.unwrap_or("Unidentified placement").into(),
                asset: item["item"].as_str().unwrap_or("Item").into(),
                events: Vec::new(),
            };
            if item["action"] == "events" {
                let events = rows(item, "events");
                for (event_index, event) in events.iter().enumerate() {
                    let bindings = crate::reveal::bindings(rep, Some(event), placement);
                    let Some(binding) = bindings.first() else {
                        continue;
                    };
                    let boxes: Vec<_> = slices
                        .iter()
                        .flat_map(|slice| rows(slice, "dialog"))
                        .filter(|dialog| dialog["id"] == binding.box_id)
                        .collect();
                    let event_id = identity(event);
                    let event_unique = event_id.is_some_and(|id| {
                        events
                            .iter()
                            .filter(|row| identity(row) == Some(id))
                            .count()
                            == 1
                    });
                    let source = (unique && event_unique && boxes.len() == 1 && bindings.len() == 1).then(|| {
                        format!("/scenes/{scene_index}/representations/{rep_index}/slices/{slice_index}/items/{item_index}/events/{event_index}/params/dialog")
                    });
                    let event_key = if event_unique {
                        format!("{key}/event:{}", key_piece(event_id.unwrap()))
                    } else {
                        format!("{key}/event@{event_index}")
                    };
                    let text = if boxes.len() == 1 {
                        let value = &boxes[0]["text"];
                        value
                            .as_str()
                            .or_else(|| value.as_object()?.values().find_map(Value::as_str))
                            .unwrap_or(&binding.box_id)
                            .to_owned()
                    } else {
                        "Ambiguous lettering".into()
                    };
                    trace.events.push(EventTrace {
                        key: event_key,
                        event: event_id.unwrap_or("Unidentified event").into(),
                        box_id: binding.box_id.clone(),
                        text,
                        source,
                    });
                }
            }
            traces.push(trace);
        }
    }
    Some(traces)
}
