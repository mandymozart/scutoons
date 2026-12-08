//! What a run hands its producer on each input (#1178, MASTERS rule 9): an input the producer's Interface
//! declares as `optional` (a hand-drawn sketch for a shot) may stay unwired – the spore then gets an empty input,
//! as the sketches wildcard gives an empty set when a shot has none, and the canvas runs. A required input with
//! nothing wired into it refuses the run before it starts. A wire into an optional input is a wire like any other:
//! the same kinds land on it and what it carries reaches the spore.
use protocol::spore_network as sp;

/// One input of a producer for one run: its Interface item and the ends wired into it, threads and stubs
/// (none: the input is empty).
#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    pub item: String,
    pub optional: bool,
    pub from: Vec<sp::End>,
}

impl Input {
    /// nothing wired in: an optional input's empty payload, a required one's refusal
    pub fn is_empty(&self) -> bool {
        self.from.is_empty()
    }
}

/// whether an Interface item is an input a run reads: an inlet that carries matter. An event inlet is what starts
/// the run and a control inlet holds its own value, so neither needs a wire.
pub fn is_input(item: &sp::InterfaceItem) -> bool {
    item.dir == sp::Direction::In && !matches!(item.signal, sp::Signal::Event | sp::Signal::Control)
}

/// whether an Interface item may stay unwired: declared `optional`, on an inlet
pub fn is_optional(item: &sp::InterfaceItem) -> bool {
    item.dir == sp::Direction::In && item.optional == Some(true)
}

/// The inputs `producer` reads in `weave`, in its Interface's order, with what is wired into each.
pub fn inputs(weave: &sp::Weave, producer: &str) -> Vec<Input> {
    let Some(spore) = weave.spores.iter().find(|spore| spore.id == producer) else { return Vec::new() };
    let items = spore.interface.as_ref().map_or(&[][..], |interface| interface.items.as_slice());
    items
        .iter()
        .filter(|item| is_input(item))
        .map(|item| {
            let here = |end: &sp::End| end.spore == producer && end.port == item.id;
            let threads = weave.threads.iter().filter(|thread| here(&thread.to)).map(|thread| thread.from.clone());
            let stubs = weave
                .stubs
                .iter()
                .filter(|stub| stub.side == sp::Direction::In && stub.local.as_ref().is_some_and(here))
                .filter(|stub| !weave.threads.iter().any(|thread| thread.id == stub.thread))
                .map(|stub| sp::End { spore: stub.far.clone().unwrap_or_else(|| stub.thread.clone()), port: stub.thread.clone() });
            Input { item: item.id.clone(), optional: is_optional(item), from: threads.chain(stubs).collect() }
        })
        .collect()
}

/// The required inputs of `producer` with nothing wired in: any of these refuses the run.
pub fn missing(weave: &sp::Weave, producer: &str) -> Vec<String> {
    inputs(weave, producer).into_iter().filter(|input| !input.optional && input.is_empty()).map(|input| input.item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn weave(optional: Option<bool>, wired: bool) -> sp::Weave {
        let mut sketch = json!({"id": "sketch", "label": "Sketch", "signal": "picture", "dir": "in", "kinds": ["still"], "accepts": "many"});
        if let Some(optional) = optional {
            sketch["optional"] = json!(optional);
        }
        let threads = if wired {
            json!([{"id": "s", "from": {"spore": "sketches", "port": "out"}, "to": {"spore": "draw", "port": "sketch"}, "signal": "picture"}])
        } else {
            json!([])
        };
        serde_json::from_value(json!({
            "scope": "creator", "context": "test", "levels": [], "problems": [], "stubs": [], "threads": threads,
            "spores": [{
                "id": "draw", "kind": "draw", "family": "action", "label": "Draw", "address": "draw", "driver": "deck",
                "ports": [],
                "interface": {"items": [
                    {"id": "start", "label": "Start", "signal": "event", "dir": "in", "accepts": "many"},
                    {"id": "amount", "label": "Amount", "signal": "control", "dir": "in", "accepts": "one"},
                    sketch,
                    {"id": "out", "label": "Video", "signal": "picture", "dir": "out", "kinds": ["video"], "accepts": "one"}
                ]}
            }]
        }))
        .unwrap()
    }

    #[test]
    fn an_empty_optional_input_is_an_empty_payload_and_a_required_one_is_missing() {
        // optional, unwired: the spore sees an empty input, nothing is missing
        let w = weave(Some(true), false);
        assert_eq!(inputs(&w, "draw"), [Input { item: "sketch".into(), optional: true, from: vec![] }]);
        assert!(missing(&w, "draw").is_empty());
        // required (absent or false), unwired: missing
        assert_eq!(missing(&weave(None, false), "draw"), ["sketch"]);
        assert_eq!(missing(&weave(Some(false), false), "draw"), ["sketch"]);
        // wired, the optional input carries its wire exactly as the required one does
        let end = sp::End { spore: "sketches".into(), port: "out".into() };
        for optional in [Some(true), None] {
            let w = weave(optional, true);
            assert_eq!(inputs(&w, "draw")[0].from, std::slice::from_ref(&end));
            assert!(missing(&w, "draw").is_empty());
        }
        // event and control inlets are no inputs; an unknown producer reads none
        assert!(inputs(&weave(None, false), "draw").iter().all(|input| input.item == "sketch"));
        assert!(inputs(&weave(None, false), "nobody").is_empty());
    }
}
