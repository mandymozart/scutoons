// #1198 unit 1: a loop spore on a master between the events and Render's start. A film that hears its own failed run
// and starts again: through a loop spore it runs its rounds and stops; with the same wiring and no spore the trail
// stops it at once.
use protocol::spore_network::{self as sp, End, Point};

use super::story;
use crate::authoring::{self, LIBRARY};
use crate::builtin;

const CHAPTER: &str = "chapter:catpope:3";
const MASTER: &str = "generator:looped";

fn end(spore: &str, port: &str) -> End {
    End { spore: spore.into(), port: port.into() }
}

fn start() -> End {
    end("render", "start")
}

fn thread(id: &str, from: End, to: End) -> sp::Thread {
    sp::Thread {
        id: id.into(),
        from,
        to,
        signal: sp::Signal::Event,
        label: None,
        home: None,
        crosses: None,
        count: None,
    }
}

/// story-26's film is an instance of a Library master whose by-hand and whose listener of its own failed runs reach
/// Render's start: through a loop spore of `rounds` when given, and through a condition `text` first when given; with
/// neither, straight.
fn looped(rounds: Option<&str>, condition: Option<&str>) -> serde_json::Value {
    let mut doc = serde_json::json!({
        "scenes": [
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
    master.name = "Looped".into();
    master.home = LIBRARY.into();
    master.variables.insert("go".into());
    let own = builtin::address_candidate(&story::listen_address(CHAPTER, "story-26", "film", "canvas.failed"), "Failed");
    master.spores.push(builtin::candidate_spore(&own, "again", MASTER));
    let at = master.threads.iter().position(|t| t.to == start()).unwrap();
    let mut into = start();
    if let Some(text) = condition {
        master.spores.push(builtin::condition("when", MASTER, text));
        master.threads.push(thread("passed", end("when", builtin::CONDITION_ITEM), into));
        into = end("when", builtin::CONDITION_IN);
    }
    if let Some(rounds) = rounds {
        master.spores.push(builtin::loop_spore("around", MASTER, rounds));
        master.threads.push(thread("round", end("around", builtin::LOOP_ITEM), into));
        into = end("around", builtin::LOOP_IN);
    }
    master.threads[at].to = into.clone();
    master.threads.push(thread("heard", end("again", "events"), into));
    authoring::store(&mut doc, &master).unwrap();
    assert!(story::use_as_instance(&mut doc, "story-26", "film", MASTER).unwrap());
    story::switch_listener(&mut doc, CHAPTER, "story-26", "film", "again").unwrap();
    doc
}

fn versions(doc: &serde_json::Value) -> usize {
    story::results(doc, CHAPTER, "story-26", "film").unwrap().map_or(0, |r| r.items().len())
}

fn stops(doc: &serde_json::Value) -> Vec<String> {
    story::results(doc, CHAPTER, "story-26", "film")
        .unwrap()
        .map(|r| r.event_stops().iter().map(|s| s.text.clone()).collect())
        .unwrap_or_default()
}

fn run(doc: &mut serde_json::Value) {
    story::run(doc, CHAPTER, "story-26", "film", &end("by-hand", "events"), Point { x: 0.0, y: 0.0 }).unwrap();
}

#[test]
fn the_loop_holds_its_rounds() {
    let spore = builtin::loop_spore("around", MASTER, "3");
    assert_eq!(spore.kind, builtin::LOOP);
    assert_eq!(builtin::loop_text(&spore), Some("3"));
    assert_eq!(protocol::event_rules::loop_rounds("3"), Some(3));
    assert_eq!(protocol::event_rules::loop_rounds(""), None);
}

#[test]
fn the_same_wiring_without_the_spore_is_stopped_by_the_trail() {
    let mut doc = looped(None, None);
    run(&mut doc);
    assert_eq!(versions(&doc), 1);
    assert_eq!(stops(&doc).len(), 1);
    assert!(stops(&doc)[0].starts_with("stopped, this would run render again"), "{:?}", stops(&doc));
}

#[test]
fn a_loop_of_three_rounds_runs_three_times_and_stops() {
    let mut doc = looped(Some("3"), None);
    run(&mut doc);
    assert_eq!(versions(&doc), 3);
    assert_eq!(stops(&doc), vec!["stopped, around ran its 3 rounds".to_string()]);
}

#[test]
fn a_condition_in_the_loop_decides_each_round() {
    let mut doc = looped(Some("5"), Some("go == \"yes\""));
    story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap();
    run(&mut doc);
    assert_eq!(versions(&doc), 5, "holds every round, so all five rounds run");
    let mut doc = looped(Some("5"), Some("go == \"no\""));
    story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap();
    run(&mut doc);
    assert_eq!(versions(&doc), 0, "the condition stops the first round");
}

fn phase(doc: &serde_json::Value) -> Option<(u32, super::LoopPhase)> {
    story::results(doc, CHAPTER, "story-26", "film").unwrap().and_then(|r| r.loop_run("around").map(|run| (run.round, run.phase)))
}

#[test]
fn a_loop_of_no_rounds_lets_nothing_through_by_hand() {
    let mut doc = looped(Some("0"), None);
    run(&mut doc);
    assert_eq!(versions(&doc), 0);
    assert_eq!(stops(&doc), vec!["stopped, around ran its 0 rounds".to_string()]);
}

#[test]
fn a_loop_shows_its_round_and_ends_done_at_its_rounds() {
    let mut doc = looped(Some("3"), None);
    run(&mut doc);
    assert_eq!(phase(&doc), Some((3, super::LoopPhase::Done)));
    let weave = projected(&doc, "3");
    assert_eq!(weave.spores[0].detail.as_deref(), Some("ran 3 rounds"));
    assert!(!builtin::stop_offered(&weave.spores[0]), "a loop that ran its rounds offers no Stop");
}

/// The loop spore "around" projected with `rounds`, over the doc's results (the unit 3 tests).
fn projected(doc: &serde_json::Value, rounds: &str) -> sp::Weave {
    let mut weave = sp::Weave {
        scope: sp::Scope::Creator,
        context: MASTER.into(),
        levels: Vec::new(),
        spores: vec![builtin::loop_spore("around", MASTER, rounds)],
        threads: Vec::new(),
        stubs: Vec::new(),
        problems: Vec::new(),
        canvas: None,
        home: None,
    };
    story::results(doc, CHAPTER, "story-26", "film").unwrap().unwrap().project(&mut weave).unwrap();
    weave
}

/// #1198 unit 3: a running loop's card carries its round and, with it, the Stop the host draws; stopped by hand, the
/// row is gone from the next projection and the card says how far it got.
#[test]
fn a_running_loop_offers_its_stop_on_the_card_until_it_is_stopped() {
    let mut doc = looped(Some(""), None);
    run(&mut doc);
    let (round, phase) = phase(&doc).unwrap();
    assert_eq!(phase, super::LoopPhase::Running);
    let weave = projected(&doc, "");
    assert_eq!(weave.spores[0].detail.as_deref(), Some(format!("round {round}, running").as_str()));
    assert!(builtin::stop_offered(&weave.spores[0]), "a running loop offers its Stop");
    // the core stops it: the next projection has no Stop and says where it stopped
    assert_eq!(story::stop_loop(&mut doc, CHAPTER, "story-26", "film", "around"), Ok(true));
    let weave = projected(&doc, "");
    assert_eq!(weave.spores[0].detail.as_deref(), Some(format!("stopped by hand after {round} rounds").as_str()));
    assert!(!builtin::stop_offered(&weave.spores[0]), "a stopped loop offers no Stop");
}

#[test]
fn a_loop_without_an_end_runs_until_the_cap_and_is_stopped_by_hand() {
    let mut doc = looped(Some(""), None);
    run(&mut doc);
    let (round, running) = phase(&doc).unwrap();
    assert_eq!(running, super::LoopPhase::Running);
    assert!(round > 3, "it ran past what a finite loop would: {round}");
    let before = versions(&doc);
    assert_eq!(story::stop_loop(&mut doc, CHAPTER, "story-26", "film", "around"), Ok(true));
    assert_eq!(story::stop_loop(&mut doc, CHAPTER, "story-26", "film", "around"), Ok(false), "already stopped");
    assert_eq!(phase(&doc), Some((round, super::LoopPhase::Stopped)));
    story::hear_failed(&mut doc, CHAPTER, "story-26", "film").unwrap();
    assert_eq!(versions(&doc), before, "the next arrival is kept out");
    assert_eq!(stops(&doc), vec!["stopped, around was stopped by hand".to_string()]);
    run(&mut doc);
    assert_eq!(phase(&doc).unwrap().1, super::LoopPhase::Running, "a play by hand starts it again");
}

#[test]
fn a_condition_ends_a_running_loop() {
    let mut doc = looped(Some(""), Some("go == \"yes\""));
    story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap();
    run(&mut doc);
    assert_eq!(phase(&doc).unwrap().1, super::LoopPhase::Running);
    story::set_own(&mut doc, "story-26", "film", "go", None, "no").unwrap();
    story::hear_failed(&mut doc, CHAPTER, "story-26", "film").unwrap();
    assert_eq!(phase(&doc).unwrap().1, super::LoopPhase::Done);
}
