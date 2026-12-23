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
                    let source = (unique && event_unique && boxes.len() == 1 && bindings.len() == 1
                        && events.iter().filter(|row| row["type"] == "showTextBox").count() == 1).then(|| {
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

pub fn reveal_targets(doc: &Value, scene: &str, representation: &str) -> Option<Vec<(String, String)>> {
    let mut scenes = rows(doc, "scenes").iter().filter(|row| row["id"] == scene);
    let selected = scenes.next()?;
    if scenes.next().is_some() { return None; }
    let mut reps = rows(selected, "representations").iter().filter(|row| row["id"] == representation);
    let rep = reps.next()?;
    if reps.next().is_some() || rep["kind"] != "webtoon" { return None; }
    let boxes = rows(rep, "slices").iter().flat_map(|slice| rows(slice, "dialog"));
    Some(boxes.clone().filter_map(|dialog| {
        let id = identity(dialog)?;
        if boxes.clone().filter(|row| identity(row) == Some(id)).count() != 1 { return None; }
        let text = &dialog["text"];
        let label = text.as_str().or_else(|| text.as_object()?.values().find_map(Value::as_str)).unwrap_or(id);
        Some((id.to_owned(), label.to_owned()))
    }).collect())
}

pub fn retarget_saved_reveal(
    doc: &mut Value, scene: &str, representation: &str, event_key: &str, from: &str, to: &str,
) -> Option<()> {
    let traces = saved_reveals(doc, scene, representation)?;
    let (placement, event) = traces.iter().find_map(|trace| {
        trace.events.iter().find(|event| event.key == event_key).map(|event| (&trace.placement, event))
    })?;
    if event.source.is_none() || event.box_id != from || from == to { return None; }
    let selected = doc["scenes"].as_array_mut()?.iter_mut().find(|row| row["id"] == scene)?;
    let rep = selected["representations"].as_array_mut()?.iter_mut().find(|row| row["id"] == representation)?;
    crate::reveal::link(rep["slices"].as_array_mut()?, placement, to)?;
    Some(())
}
