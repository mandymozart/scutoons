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
        toons: None,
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
fn a_loop_without_an_end_runs_past_the_hop_cap_and_stops_by_hand() {
    let mut doc = looped(Some(""), None);
    run(&mut doc);
    assert_eq!(versions(&doc), 1, "the first repeat yields to the host");
    for round in 2..=protocol::event_rules::MAX_HOPS + 4 {
        assert!(story::loops_due(&doc));
        assert_eq!(story::advance_loops(&mut doc, CHAPTER), Ok(true));
        assert_eq!(phase(&doc), Some((round, super::LoopPhase::Running)));
        assert_eq!(versions(&doc), round as usize, "one run per round");
    }
    let (round, running) = phase(&doc).unwrap();
    assert_eq!(running, super::LoopPhase::Running);
    let before = versions(&doc);
    assert_eq!(story::stop_loop(&mut doc, CHAPTER, "story-26", "film", "around"), Ok(true));
    assert_eq!(story::stop_loop(&mut doc, CHAPTER, "story-26", "film", "around"), Ok(false), "already stopped");
    assert_eq!(phase(&doc), Some((round, super::LoopPhase::Stopped)));
    assert_eq!(story::advance_loops(&mut doc, CHAPTER), Ok(true));
    assert_eq!(versions(&doc), before, "the deferred arrival is kept out");
    assert_eq!(story::advance_loops(&mut doc, CHAPTER), Ok(false));
    assert!(!story::loops_due(&doc));
    assert_eq!(stops(&doc), vec!["stopped, around was stopped by hand".to_string()]);
    run(&mut doc);
    assert_eq!(phase(&doc).unwrap().1, super::LoopPhase::Running, "a play by hand starts it again");
}

#[test]
fn a_condition_ends_a_running_loop() {
    let mut doc = looped(Some(""), Some("go == \"yes\""));
    story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap();
    run(&mut doc);
    assert_eq!(story::advance_loops(&mut doc, CHAPTER), Ok(true));
    assert_eq!(versions(&doc), 2);
    assert_eq!(phase(&doc).unwrap().1, super::LoopPhase::Running);
    story::set_own(&mut doc, "story-26", "film", "go", None, "no").unwrap();
    assert_eq!(story::advance_loops(&mut doc, CHAPTER), Ok(true));
    assert_eq!(phase(&doc), Some((2, super::LoopPhase::Done)));
    assert_eq!(versions(&doc), 2);
    assert!(!story::loops_due(&doc));
}

#[test]
fn a_condition_before_the_loop_ends_the_waiting_round() {
    let mut doc = looped(Some(""), Some("go == \"yes\""));
    let mut master = authoring::read(&doc, MASTER).unwrap().unwrap();
    let loop_in = end("around", builtin::LOOP_IN);
    for thread in &mut master.threads {
        thread.to = match thread.id.as_str() {
            "round" => start(),
            "passed" => loop_in.clone(),
            _ if thread.to == loop_in => end("when", builtin::CONDITION_IN),
            _ => continue,
        };
    }
    authoring::store(&mut doc, &master).unwrap();
    story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap();
    run(&mut doc);
    assert_eq!(phase(&doc), Some((1, super::LoopPhase::Running)));
    assert!(story::loops_due(&doc));
    story::set_own(&mut doc, "story-26", "film", "go", None, "no").unwrap();
    assert_eq!(story::advance_loops(&mut doc, CHAPTER), Ok(true));
    assert_eq!(phase(&doc), Some((1, super::LoopPhase::Done)));
    assert_eq!(versions(&doc), 1);
    assert!(!story::loops_due(&doc));
}

// ---- unit 4: the exact path a condition ends, and the paid spore a loop refuses ----

/// story-26's film is an instance of a Library master with two chains of its own failed runs, each through a loop
/// without an end to Render's start: "around-a" first through the condition `go`, "around-b" straight there. The
/// "by hand" play goes through "around-a".
fn two_chains(go: &str) -> serde_json::Value {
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
    master.name = "Twin loops".into();
    master.home = LIBRARY.into();
    master.variables.insert("go".into());
    for (id, label) in [("again-a", "Failed A"), ("again-b", "Failed B")] {
        let own = builtin::address_candidate(&story::listen_address(CHAPTER, "story-26", "film", "canvas.failed"), label);
        master.spores.push(builtin::candidate_spore(&own, id, MASTER));
    }
    master.spores.push(builtin::condition("when-a", MASTER, go));
    master.spores.push(builtin::loop_spore("around-a", MASTER, ""));
    master.spores.push(builtin::loop_spore("around-b", MASTER, ""));
    let at = master.threads.iter().position(|t| t.to == start()).unwrap();
    master.threads[at].to = end("around-a", builtin::LOOP_IN);
    master.threads.push(thread("a-round", end("around-a", builtin::LOOP_ITEM), end("when-a", builtin::CONDITION_IN)));
    master.threads.push(thread("a-passed", end("when-a", builtin::CONDITION_ITEM), start()));
    master.threads.push(thread("a-heard", end("again-a", "events"), end("around-a", builtin::LOOP_IN)));
    master.threads.push(thread("b-round", end("around-b", builtin::LOOP_ITEM), start()));
    master.threads.push(thread("b-heard", end("again-b", "events"), end("around-b", builtin::LOOP_IN)));
    authoring::store(&mut doc, &master).unwrap();
    assert!(story::use_as_instance(&mut doc, "story-26", "film", MASTER).unwrap());
    for id in ["again-a", "again-b"] {
        story::switch_listener(&mut doc, CHAPTER, "story-26", "film", id).unwrap();
    }
    doc
}

fn run_of(doc: &serde_json::Value, id: &str) -> Option<(u32, super::LoopPhase)> {
    story::results(doc, CHAPTER, "story-26", "film").unwrap().and_then(|r| r.loop_run(id).map(|run| (run.round, run.phase)))
}

/// Unit 4: a condition that keeps an event out ends the running loops on the event's exact path, not every loop its
/// canvas holds. "around-a" is on the path to the refusing condition and "around-b" keeps running.
#[test]
fn a_condition_ends_only_the_running_loop_on_its_exact_path() {
    let mut doc = two_chains("go == \"yes\"");
    story::set_own(&mut doc, "story-26", "film", "go", None, "yes").unwrap();
    story::hear_failed(&mut doc, CHAPTER, "story-26", "film").unwrap();
    assert_eq!(story::advance_loops(&mut doc, CHAPTER), Ok(true));
    let (a_round, a_phase) = run_of(&doc, "around-a").unwrap();
    let (b_round, b_phase) = run_of(&doc, "around-b").unwrap();
    assert_eq!(a_phase, super::LoopPhase::Running, "the first arrival runs both loops");
    assert_eq!(b_phase, super::LoopPhase::Running);
    assert_eq!((a_round, b_round), (2, 2), "each route keeps its own round");
    story::set_own(&mut doc, "story-26", "film", "go", None, "no").unwrap();
    assert_eq!(story::advance_loops(&mut doc, CHAPTER), Ok(true));
    assert_eq!(
        run_of(&doc, "around-a"),
        Some((a_round, super::LoopPhase::Done)),
        "the condition on its own path ended it where it stood"
    );
    assert_eq!(
        run_of(&doc, "around-b"),
        Some((b_round + 1, super::LoopPhase::Running)),
        "the canvas's other loop keeps running (unit 2 ended every loop the canvas held): it was round {b_round} before"
    );
}

/// The master's Render carries the paid spore's clearance (#1147), as an add row's spore keeps it.
fn paid(mut doc: serde_json::Value) -> serde_json::Value {
    let mut master = authoring::read(&doc, MASTER).unwrap().unwrap();
    let render = master.spores.iter_mut().find(|spore| spore.id == "render").unwrap();
    render.clearance = Some("paid".into());
    authoring::store(&mut doc, &master).unwrap();
    doc
}

/// Unit 4: a paid spore a loop's rounds would run is refused, not cleared per round: nothing runs, the stop sentence
/// says which, and the loop never starts.
#[test]
fn a_paid_spore_inside_a_loop_is_refused() {
    let mut doc = paid(looped(Some("3"), None));
    run(&mut doc);
    assert_eq!(versions(&doc), 0, "no round runs: the loop holds a paid spore");
    assert_eq!(
        stops(&doc),
        vec!["stopped, around holds the paid spore Render: refused, not cleared per round".to_string()]
    );
    assert_eq!(phase(&doc), None, "the loop never started");
}

/// #1247: a paid spore runs only for a member an admin cleared. Not cleared: nothing runs, the card says why, the run by
/// hand says it too. Cleared: it runs and the line goes. The rule switched off: it is refused again.
#[test]
fn a_paid_spore_runs_only_while_the_member_is_cleared() {
    let _one = crate::clearance::TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let line = "Render is a paid service: it runs only for an account an admin cleared for paid services.".to_string();
    let press = |doc: &mut serde_json::Value| {
        story::by_hand::press(doc, CHAPTER, "story-26", "film", &end("by-hand", "events"), Point { x: 0.0, y: 0.0 }, None).unwrap()
    };

    crate::clearance::hold(Vec::new());
    let mut doc = paid(looped(None, None));
    assert_eq!(press(&mut doc), vec![line.clone()], "not allowed: the run by hand says why");
    assert_eq!(versions(&doc), 0, "not allowed: nothing runs");
    assert_eq!(stops(&doc), vec![line.clone()], "not allowed: the card keeps the line");

    crate::clearance::hold(vec![crate::clearance::PAID.into()]);
    assert_eq!(press(&mut doc), Vec::<String>::new(), "allowed: nothing to say");
    assert_eq!(versions(&doc), 1, "allowed: it runs");
    assert!(!stops(&doc).contains(&line), "allowed: the line goes {:?}", stops(&doc));

    crate::clearance::hold(Vec::new());
    assert_eq!(press(&mut doc), vec![line.clone()], "switched off: refused again");
    assert_eq!(versions(&doc), 1, "switched off: no new run");
    assert!(stops(&doc).contains(&line), "switched off: the card says why {:?}", stops(&doc));

    let mut free = looped(None, None);
    run(&mut free);
    assert_eq!(versions(&free), 1, "a spore with no clearance needs none");
}

#[test]
fn live_and_story_event_delivery_rules() {
    use deck_core::tempo::TempoMap;
    use deck_events::{Event, Generator, Inbox, Outbox, Span, generator::Ports, graph::{EventGraph, GraphError}, names::Names};

    struct Echo;
    impl Generator for Echo {
        fn ports(&self) -> Ports { Ports { ins: &["in"], outs: &["out"], params: &[] } }
        fn query(&mut self, _: &Span, input: &Inbox, output: &mut Outbox) {
            for event in input.port(0) {
                output.push(0, event.clone());
            }
        }
    }

    struct Case {
        name: &'static str,
        repeat: bool,
        allowed: bool,
        live_total: usize,
        story_rounds: Option<&'static str>,
        story_total: usize,
        stopped: bool,
    }

    let cases = [
        Case { name: "one delivery", repeat: false, allowed: true, live_total: 1, story_rounds: None, story_total: 1, stopped: false },
        Case { name: "unmarked return", repeat: true, allowed: false, live_total: 0, story_rounds: None, story_total: 1, stopped: true },
        Case { name: "explicit repeat stays bounded", repeat: true, allowed: true,
            live_total: usize::from(deck_events::graph::MAX_HOPS) / 2, story_rounds: Some("3"), story_total: 3, stopped: true },
    ];

    for case in cases {
        let mut graph = EventGraph::new();
        let receiver = graph.add(Echo);
        let source = graph.add(Echo);
        graph.connect((source, "out"), (receiver, "in"), false).unwrap();
        if case.repeat {
            graph.connect((receiver, "out"), (source, "in"), case.allowed).unwrap();
        }
        let built = graph.build();
        if case.allowed {
            built.unwrap();
            let name = Names::new().event("test.ping").unwrap();
            graph.inject(source, "in", Event::now(name)).unwrap();
            let tempo = TempoMap::new(120.0, 4, 48_000.0);
            let mut total = 0;
            for step in 0..=deck_events::graph::MAX_HOPS {
                let frame = f64::from(step) * 256.0;
                graph.run(&Span::frames(&tempo, frame, frame + 256.0)).unwrap();
                let expected = usize::from(usize::from(step) < case.live_total);
                let actual = graph.outputs(receiver, "out").unwrap().len();
                assert_eq!(actual, expected, "{} window {step}", case.name);
                total += actual;
            }
            assert_eq!(total, case.live_total, "{}", case.name);
            assert_eq!(graph.take_stats().hops, u64::from(case.repeat), "{}", case.name);
        } else {
            assert!(matches!(built, Err(GraphError::Cycle(_))), "{}", case.name);
        }

        let mut doc = looped(case.story_rounds, None);
        if !case.repeat {
            story::switch_listener(&mut doc, CHAPTER, "story-26", "film", "again").unwrap();
        }
        run(&mut doc);
        assert_eq!(versions(&doc), case.story_total, "{}", case.name);
        assert_eq!(!stops(&doc).is_empty(), case.stopped, "{}", case.name);
    }
}
