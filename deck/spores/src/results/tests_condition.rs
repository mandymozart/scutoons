// #1199 unit 3: a condition spore on a master between the event and Render's start, its expression read through the
// CONDITION dialect with the names a prompt reads, and the run gate it sets: it passes, it stops, it says what is wrong.
use protocol::spore_checks::Relevance;
use protocol::spore_network::{self as sp, End, Point};

use super::story;
use crate::authoring::{self, LIBRARY};
use crate::builtin;

const CHAPTER: &str = "chapter:catpope:3";
const MASTER: &str = "generator:gated";

fn end(spore: &str, port: &str) -> End {
    End { spore: spore.into(), port: port.into() }
}

fn by_hand() -> End {
    end("by-hand", "events")
}

fn start() -> End {
    end("render", "start")
}

/// story-25's video slot keeps the shipped Render; story-26's film is an instance of a Library master whose events –
/// its by-hand and a listener of story-25's failed runs – reach Render's start only through a condition `text`. The
/// master declares `go` its own.
fn gated(text: &str) -> serde_json::Value {
    let mut doc = serde_json::json!({
        "scenes": [
            { "id": "story-25", "canon": "blocking",
              "representations": [
                  { "kind": "scene", "id": "blocking", "ref": "scene:blocking-25" },
                  { "kind": "video", "id": "render", "ref": "generator:render", "based": { "on": "blocking", "seen": 1 } }
              ],
              "shots": [ { "id": "25-1", "action": { "en": "PLF walks in" } } ] },
            { "id": "story-26", "canon": "blocking",
              "representations": [
                  { "kind": "scene", "id": "blocking", "ref": "scene:blocking-26" },
                  { "kind": "video", "id": "film", "ref": "generator:render", "based": { "on": "blocking", "seen": 1 } }
              ],
              "shots": [ { "id": "26-1", "action": { "en": "Rain starts" } } ] }
        ]
    });
    let base = builtin::Base { label: "blocking".into(), address: "scene:blocking".into(), kind: "scene".into() };
    let mut master = authoring::resolve(&doc, builtin::RENDER, Some(&base), "output").unwrap();
    master.id = MASTER.into();
    master.name = "Gated".into();
    master.home = LIBRARY.into();
    master.variables.insert("go".into());
    master.spores.push(builtin::condition("when", MASTER, text));
    let heard = builtin::address_candidate(&story::listen_address(CHAPTER, "story-25", "render", "canvas.failed"), "Failed");
    master.spores.push(builtin::candidate_spore(&heard, "outside", MASTER));
    let thread = |id: &str, from: End, to: End| sp::Thread {
        id: id.into(),
        from,
        to,
        signal: sp::Signal::Event,
        label: None,
        home: None,
        crosses: None,
        count: None,
    };
    let start_at = master.threads.iter().position(|t| t.to == start()).unwrap();
    master.threads[start_at].to = end("when", builtin::CONDITION_IN);
    master.threads.push(thread("passed", end("when", builtin::CONDITION_ITEM), start()));
    master.threads.push(thread("heard", end("outside", "events"), end("when", builtin::CONDITION_IN)));
    authoring::store(&mut doc, &master).unwrap();
    assert!(story::use_as_instance(&mut doc, "story-26", "film", MASTER).unwrap());
    story::switch_listener(&mut doc, CHAPTER, "story-26", "film", "outside").unwrap();
    doc
}

fn versions(doc: &serde_json::Value) -> usize {
    story::results(doc, CHAPTER, "story-26", "film").unwrap().map_or(0, |r| r.items().len())
}

fn stops(doc: &serde_json::Value) -> Vec<(String, String, String)> {
    story::results(doc, CHAPTER, "story-26", "film")
        .unwrap()
        .map(|r| r.event_stops().iter().map(|s| (s.spore.clone(), s.port.clone(), s.text.clone())).collect())
        .unwrap_or_default()
}

fn run(doc: &mut serde_json::Value) -> Result<bool, String> {
    story::run(doc, CHAPTER, "story-26", "film", &by_hand(), Point { x: 0.0, y: 0.0 })
}

#[test]
fn the_condition_is_offered_with_the_events_and_holds_its_expression() {
    let candidate = crate::registry::shipped().into_iter().find(|c| c.id == builtin::CONDITION).unwrap();
    assert_eq!(candidate.family, sp::Family::Rule);
    let spore = builtin::candidate_spore(&candidate, "when", MASTER);
    assert!(protocol::spore_checks::interface_problems(&spore).is_empty());
    assert_eq!(builtin::condition_text(&spore), Some(""));
    assert_eq!(builtin::condition_text(&builtin::condition("when", MASTER, "go == 1")), Some("go == 1"));
    assert_eq!(builtin::prompt_text(&spore), None, "a condition is no prompt");
    let events: Vec<_> = spore.ports.iter().map(|p| (p.id.as_str(), p.signal, p.dir)).collect();
    assert_eq!(
        events,
        [(builtin::CONDITION_IN, sp::Signal::Event, sp::Direction::In), (builtin::CONDITION_ITEM, sp::Signal::Event, sp::Direction::Out)]
    );
    // offered on every canvas; relevant where a story run reads it
    let place = |place| {
        crate::registry::candidates(&Default::default(), &place).into_iter().find(|c| c.id == builtin::CONDITION).unwrap().relevance
    };
    assert_eq!(place(crate::registry::Place::Master), Relevance::Here);
    assert_eq!(place(crate::registry::Place::Row), Relevance::Elsewhere);
    assert_eq!(place(crate::registry::Place::Rig { track: true }), Relevance::Elsewhere);
}

#[test]
fn an_event_passes_by_its_condition() {
    let mut doc = gated("go == \"yes\"");
    assert!(story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap());
    assert!(run(&mut doc).unwrap());
    assert_eq!(versions(&doc), 1);
    assert!(stops(&doc).is_empty());
    let inputs = story::driver::inputs(&doc, CHAPTER, "story-26", "film", None, None).unwrap();
    assert_eq!(inputs.producer.as_deref(), Some("render"));
    assert!(inputs.refusals.is_empty(), "{:?}", inputs.refusals);
}

#[test]
fn an_event_stops_by_its_condition_and_passes_once_it_holds() {
    let mut doc = gated("go == \"yes\"");
    assert!(story::set_own(&mut doc, "story-26", "film", "go", None, "no").unwrap());
    assert!(!run(&mut doc).unwrap(), "the end is not reached: nothing runs");
    assert_eq!(versions(&doc), 0, "no run, so no trail of one");
    let sentence = "stopped, Condition does not hold: go == \"yes\"";
    assert_eq!(stops(&doc), [("render".to_string(), "start".to_string(), sentence.to_string())]);
    let inputs = story::driver::inputs(&doc, CHAPTER, "story-26", "film", None, None).unwrap();
    assert_eq!(inputs.refusals, [sentence]);
    // a stopped end left nothing on a trail: the same event passes once the condition holds, and the stop clears
    assert!(story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap());
    assert!(run(&mut doc).unwrap());
    assert_eq!(versions(&doc), 1);
    assert!(stops(&doc).is_empty());
}

#[test]
fn a_delivered_event_stops_at_a_condition_on_the_listening_canvas() {
    let mut doc = gated("go == \"yes\"");
    assert!(story::set_own(&mut doc, "story-26", "film", "go", None, "no").unwrap());
    // story-25's run fails (the stub) and publishes canvas.failed; story-26 hears it, its condition keeps it out
    story::run(&mut doc, CHAPTER, "story-25", "render", &by_hand(), Point { x: 0.0, y: 0.0 }).unwrap();
    assert_eq!(story::results(&doc, CHAPTER, "story-25", "render").unwrap().unwrap().items().len(), 1);
    assert_eq!(versions(&doc), 0);
    assert_eq!(stops(&doc).len(), 1);
    assert!(story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap());
    story::run(&mut doc, CHAPTER, "story-25", "render", &by_hand(), Point { x: 0.0, y: 0.0 }).unwrap();
    assert_eq!(versions(&doc), 1, "the same delivery passes once it holds");
    assert!(stops(&doc).is_empty());
}

#[test]
fn a_wrong_expression_refuses_the_run_and_says_what_is_wrong() {
    for (text, says) in [("go = \"yes\"", "=="), ("og == \"yes\"", "{og} is no variable")] {
        let mut doc = gated(text);
        assert!(story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap());
        let before = doc.clone();
        let why = run(&mut doc).unwrap_err();
        assert!(why.starts_with("when: ") && why.contains(says), "{text}: {why}");
        assert_eq!(doc, before, "a refused run changes nothing");
        let inputs = story::driver::inputs(&doc, CHAPTER, "story-26", "film", None, None).unwrap();
        assert_eq!(inputs.refusals, [why]);
    }
    // a name nobody gives says so too
    let mut doc = gated("go == \"yes\"");
    let why = run(&mut doc).unwrap_err();
    assert!(why.starts_with("when: ") && why.contains("go"), "{why}");
}

/// the canvas of the slot as the editor draws it: the slot's canvas with what the use's results say on it, and the
/// problems the weave finds on its own
fn drawn(doc: &serde_json::Value) -> sp::Weave {
    crate::weave::graph(&story::project(doc, CHAPTER, "story-26", "film", "film").unwrap()).weave
}

#[test]
fn the_canvas_says_what_the_condition_decided() {
    let mut doc = gated("go == \"yes\"");
    let detail = |doc: &serde_json::Value| drawn(doc).spores.iter().find(|s| s.id == "when").and_then(|s| s.detail.clone());
    assert_eq!(detail(&doc), None, "before any run it says nothing");
    assert!(story::set_own(&mut doc, "story-26", "film", "go", None, "no").unwrap());
    assert!(!run(&mut doc).unwrap());
    assert_eq!(detail(&doc).as_deref(), Some("does not hold"));
    let stopped = drawn(&doc).problems.into_iter().find(|p| p.at == "render").map(|p| p.text);
    assert_eq!(stopped.as_deref(), Some("stopped, Condition does not hold: go == \"yes\""), "the end it kept the event from says it");
    assert!(story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap());
    assert!(run(&mut doc).unwrap());
    assert_eq!(detail(&doc).as_deref(), Some("holds"));
    assert!(drawn(&doc).problems.iter().all(|p| p.at != "render"), "the stop cleared when the end ran");
}

#[test]
fn a_wrong_expression_says_what_is_wrong_on_its_card_and_is_kept() {
    let mut doc = gated("go == \"yes\"");
    let on_card = |doc: &serde_json::Value| drawn(doc).problems.into_iter().filter(|p| p.at == "when").map(|p| p.text).collect::<Vec<_>>();
    assert!(on_card(&doc).is_empty());
    // typed through the canvas's own edit: a wrong expression is stored, the card says what is wrong
    let set = |text: &str| authoring::edit::Command::SetText { spore: "when".into(), text: text.into() };
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-26", "film", &set("go = \"yes\"")).unwrap());
    let said = on_card(&doc);
    let weave = drawn(&doc);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("=="), "{}", said[0]);
    assert_eq!(builtin::condition_text(weave.spores.iter().find(|s| s.id == "when").unwrap()), Some("go = \"yes\""));
    assert_eq!(builtin::condition_wrong_span("go = \"yes\""), Some((3, 4)));
    // the same press on By hand is refused with the card's sentence
    assert!(story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap());
    let why = run(&mut doc).unwrap_err();
    assert!(why.contains(&said[0]), "{why}");
    // mended, it is clean again; a prompt's text and a spore without text are not this edit's
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-26", "film", &set("go == \"yes\"")).unwrap());
    assert!(on_card(&doc).is_empty());
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-26", "film", &authoring::edit::Command::SetText { spore: "render".into(), text: "x".into() }).is_err());
}

#[test]
fn the_inspector_reads_the_names_a_condition_reads_with_their_values_and_its_verdict() {
    let mut doc = gated("go == \"yes\" && view != \"real\"");
    doc["scenes"][1]["shots"][0]["view"] = serde_json::json!("belief");
    assert!(story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap());
    let read = story::spore_values(&doc, CHAPTER, "story-26", "film", "when").unwrap().unwrap();
    assert_eq!(read.label, "Condition");
    assert_eq!(read.names, ["go"], "the master's own name, typed in the Inspector");
    assert_eq!(read.given.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["view"], "the slot's, read only");
    assert_eq!(read.own.value("go", None), Some("yes"));
    assert_eq!(read.holds.len(), read.parts.len());
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    let slot = story::spore_values(&doc, CHAPTER, "story-26", "film", "render").unwrap();
    assert!(slot.is_none(), "a spore without values shows nothing");
    // a wrong expression: no verdict, its sentence
    let set = authoring::edit::Command::SetText { spore: "when".into(), text: "go = \"yes\"".into() };
    story::canvas_edit(&mut doc, CHAPTER, "story-26", "film", &set).unwrap();
    let read = story::spore_values(&doc, CHAPTER, "story-26", "film", "when").unwrap().unwrap();
    assert!(read.holds.iter().all(|(_, held)| held.is_none()));
    assert!(read.problems.iter().any(|p| p.problem.text.contains("==")), "{:?}", read.problems);
}
