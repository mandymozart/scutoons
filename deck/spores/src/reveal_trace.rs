use protocol::spore_network::{
    Direction, Driver, End, Family, Home, Level, Port, Scope, Signal, Spore, Thread, Weave,
};
use serde_json::Value;

fn card(
    context: &str,
    id: String,
    kind: &str,
    family: Family,
    label: String,
    detail: String,
    input: bool,
    output: bool,
) -> Spore {
    let ports = [
        (input, "in", Direction::In),
        (output, "out", Direction::Out),
    ]
    .into_iter()
    .filter(|(present, _, _)| *present)
    .map(|(_, id, dir)| Port {
        id: id.into(),
        label: id.into(),
        dir,
        signal: Signal::Event,
        many: Some(true),
        hidden: None,
        matter: None,
    })
    .collect();
    Spore {
        address: format!("{context}/{id}"),
        id,
        kind: kind.into(),
        family,
        label,
        detail: Some(detail),
        driver: Driver::Reader,
        ports,
        clearance: None,
        interface: None,
        faces: None,
        enter: None,
        can_open_editor: None,
        picture: None,
        home: None,
    }
}

fn thread(from: &str, to: &str, label: &str, home: Option<Home>) -> Thread {
    Thread {
        id: format!("{from}>{to}"),
        from: End {
            spore: from.into(),
            port: "out".into(),
        },
        to: End {
            spore: to.into(),
            port: "in".into(),
        },
        signal: Signal::Event,
        label: Some(label.into()),
        home,
        crosses: None,
        count: None,
    }
}

pub fn project(doc: &Value, chapter: &str, scene: &str, representation: &str) -> Option<Weave> {
    let traces = deck_space::flow::saved_reveals(doc, scene, representation)?;
    if !traces.iter().any(|trace| !trace.events.is_empty()) {
        return None;
    }
    let context = format!("story:{chapter}/{scene}/{representation}/reveals");
    let mut weave = Weave {
        scope: Scope::Story,
        context: context.clone(),
        toons: None,
        levels: vec![Level {
            address: context.clone(),
            label: "Item reveals".into(),
        }],
        spores: Vec::new(),
        threads: Vec::new(),
        stubs: Vec::new(),
        problems: Vec::new(),
        canvas: None,
        home: None,
    };
    for trace in traces {
        weave.spores.push(card(
            &context,
            trace.key.clone(),
            "item",
            Family::Entity,
            trace.placement,
            trace.asset,
            false,
            !trace.events.is_empty(),
        ));
        for event in trace.events {
            let box_key = format!("dialog:{}", event.box_id);
            let source = event.source.map(|path| Home {
                doc: chapter.into(),
                path,
            });
            let detail = if source.is_some() {
                "showTextBox"
            } else {
                "Read-only"
            };
            weave.spores.push(card(
                &context,
                event.key.clone(),
                "showTextBox",
                Family::Action,
                event.event,
                detail.into(),
                true,
                true,
            ));
            if !weave.spores.iter().any(|spore| spore.id == box_key) {
                weave.spores.push(card(
                    &context,
                    box_key.clone(),
                    "dialog",
                    Family::Entity,
                    event.text,
                    event.box_id,
                    true,
                    false,
                ));
            }
            weave
                .threads
                .push(thread(&trace.key, &event.key, "tap", None));
            weave
                .threads
                .push(thread(&event.key, &box_key, "reveal", source));
        }
    }
    Some(weave)
}

pub fn is_projection(weave: &Weave) -> bool {
    weave.scope == Scope::Story && weave.home.is_none() && weave.context.ends_with("/reveals")
}

pub fn selected_threads(weave: &Weave, selected: &[String]) -> Vec<String> {
    let first: Vec<_> = weave
        .threads
        .iter()
        .filter(|thread| selected.contains(&thread.from.spore))
        .collect();
    weave
        .threads
        .iter()
        .filter(|thread| {
            first.contains(thread)
                || first
                    .iter()
                    .any(|prior| prior.to.spore == thread.from.spore)
        })
        .map(|thread| thread.id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn saved_reveal_projection() {
        let mut doc = json!({"scenes":[{"id":"encounter","representations":[{"id":"page","kind":"webtoon","slices":[{"items":[{"item":"asset","id":"first"},{"item":"asset","id":"second","action":"events","events":[{"id":"second-reveal","type":"showTextBox","params":{"dialog":"words"}}]}]},{"dialog":[{"id":"words","text":{"en":"One step."}}]}]}]}]});
        let before = doc.clone();
        let project = |doc: &Value| project(doc, "chapter:test:2", "encounter", "page").unwrap();
        let view = project(&doc);
        assert_eq!(doc, before);
        assert_eq!(
            selected_threads(&view, &["item:first".into()]),
            Vec::<String>::new()
        );
        let links = selected_threads(&view, &["item:second".into()]);
        assert_eq!(links.len(), 2);
        let reveal = &view.threads[1];
        assert_eq!(reveal.to.spore, "dialog:words");
        assert_eq!(
            doc.pointer(&reveal.home.as_ref().unwrap().path),
            Some(&json!("words"))
        );
        assert_eq!(view.threads[0].home, None);
        doc["scenes"][0]["representations"][0]["slices"]
            .as_array_mut()
            .unwrap()
            .swap(0, 1);
        let moved = project(&doc);
        assert_eq!(moved.threads[1].id, reveal.id);
        assert_ne!(moved.threads[1].home, reveal.home);
        assert_eq!(
            doc.pointer(&moved.threads[1].home.as_ref().unwrap().path),
            Some(&json!("words"))
        );
        let mut derived = doc.clone();
        derived["scenes"][0]["representations"][0]["slices"][1]["items"][1]["events"][0]
            .as_object_mut()
            .unwrap()
            .remove("id");
        assert!(project(&derived).threads[1].home.is_none());
        let mut ambiguous = doc.clone();
        ambiguous["scenes"][0]["representations"][0]["slices"][0]["dialog"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"words"}));
        assert!(project(&ambiguous).threads[1].home.is_none());
    }
}
