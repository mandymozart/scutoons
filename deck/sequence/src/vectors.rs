//! The one reader of the sequence vectors (tests/vectors.json, tests/containers.json), for this crate's tests and the
//! containers' (deck-show reads a show's case with it). A case names steps by id: `next` (what GO answers; `from: null`
//! is a cursor on no step yet), `fire` (a story event's jump), `fired` (every step it fires), `seek` (random access), `window`; `steps`, when given, is the sequence a container made. Panics on the
//! first answer that differs.
use crate::{Budget, Cursor, Driver, Next, Sequence, To, Why};
use serde_json::Value;

fn at(seq: &Sequence, id: &Value) -> usize {
    let id = id.as_str().expect("a step id");
    seq.index(id).unwrap_or_else(|| panic!("{}: no step {id}", seq.address))
}

fn ids(seq: &Sequence, list: &[usize]) -> Vec<String> {
    list.iter().map(|&i| seq.steps[i].id.clone()).collect()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|s| s.as_str().expect("a string").to_string()).collect()).unwrap_or_default()
}

fn why(word: &str) -> Why {
    match word {
        "authored" => Why::Authored,
        "order" => Why::Order,
        "sequence-end" | "end" => Why::SequenceEnd,
        other => panic!("no rule {other}"),
    }
}

fn expected_next(seq: &Sequence, case: &Value) -> Next {
    let to = match (case.get("to"), case.get("away")) {
        (Some(step), _) => To::Step(at(seq, step)),
        (None, Some(away)) => To::Away(away.as_str().expect("an address").to_string()),
        (None, None) => To::End,
    };
    Next { to, why: why(case["why"].as_str().expect("a rule")), auto: case["auto"].as_bool().unwrap_or(false) }
}

/// Checks `seq` against one case.
pub fn check(seq: &Sequence, case: &Value) {
    let name = case["name"].as_str().unwrap_or("a case");
    if let Some(steps) = case.get("steps") {
        assert_eq!(&serde_json::to_value(&seq.steps).expect("steps"), steps, "{name}: the steps");
    }

    for n in case["next"].as_array().into_iter().flatten() {
        if n["from"].is_null() {
            assert_eq!(seq.next_from(None), expected_next(seq, n), "{name}: next from no step yet");
            continue;
        }
        let from = at(seq, &n["from"]);
        assert_eq!(seq.next_from(Some(from)), seq.next(from), "{name}: next_from {}", n["from"]);
        assert_eq!(seq.next(from), expected_next(seq, n), "{name}: next from {}", n["from"]);
        let mut cursor = Cursor::new(Driver::Conductor, from);
        let went = seq.go(&mut cursor);
        assert_eq!(cursor.step, if let To::Step(i) = went.to { i } else { from }, "{name}: GO from {}", n["from"]);
    }

    for (key, driver) in [("fire", Driver::Reader), ("seek", Driver::Tracker)] {
        for j in case[key].as_array().into_iter().flatten() {
            let mut cursor = Cursor::new(driver, at(seq, &j["from"]));
            cursor.at = 3.5;
            let moved = match key {
                "fire" => seq.fire(&mut cursor, j["event"].as_str().expect("an event")),
                _ => seq.seek(&mut cursor, j["id"].as_str().expect("a step id")),
            };
            assert_eq!(moved, j["moved"].as_bool().unwrap_or(true), "{name}: {key} {j}");
            assert_eq!(cursor.step, at(seq, &j["to"]), "{name}: {key} {j}");
            assert_eq!(cursor.at, if moved { 0.0 } else { 3.5 }, "{name}: {key} {j}");
        }
    }

    for f in case["fired"].as_array().into_iter().flatten() {
        assert_eq!(ids(seq, &seq.fired(f["event"].as_str().expect("an event"))), strings(&f["steps"]), "{name}: fired {f}");
    }

    for w in case["window"].as_array().into_iter().flatten() {
        let cursor = Cursor::new(Driver::Reader, at(seq, &w["at"]));
        let count = |k: &str| w[k].as_u64().expect("a count") as usize;
        let budget = Budget { ahead: count("ahead"), behind: count("behind") };
        let held: Vec<usize> = strings(&w["held"]).iter().map(|id| at(seq, &Value::from(id.as_str()))).collect();
        let got = seq.window(&cursor, budget, &held);
        assert_eq!(ids(seq, &got.prepare), strings(&w["prepare"]), "{name}: prepare at {}", w["at"]);
        assert_eq!(ids(seq, &got.keep), strings(&w["keep"]), "{name}: keep at {}", w["at"]);
        assert_eq!(ids(seq, &got.release), strings(&w["release"]), "{name}: release at {}", w["at"]);
        assert_eq!(got.away.as_deref(), w["away"].as_str(), "{name}: away at {}", w["at"]);
    }
}

/// The cases of a vectors file.
pub fn cases(text: &str) -> Vec<Value> {
    let doc: Value = serde_json::from_str(text).expect("a vectors file");
    doc["cases"].as_array().expect("cases").clone()
}
