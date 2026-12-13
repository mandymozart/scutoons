use deck_kit::base::graph::{self, Direction, Metrics};
use deck_space::story::{Based, Follow};
use protocol::library::{FileKind, FileOrigin, LibraryEntry};
use protocol::spore_checks::{check_pair, socket, WireKind};
use protocol::spore_network as sp;

use super::canvas::{self, Target};
use super::pick::{self, PickSpore, Rule, Trigger};
use super::*;

fn spec(canvas: &str, version: u32) -> RunSpec {
    RunSpec {
        canvas: canvas.into(),
        version,
        from: 6,
        producer: "render".into(),
        near: Point { x: 8.0, y: 12.0 },
    }
}

fn artifact(name: &str) -> Artifact {
    Artifact {
        work: format!("private/{name}.mp4"),
        preview: None,
    }
}

fn start(results: &mut Results) -> RunTicket {
    results
        .restart(Some(spec("generator:walk", 5)))
        .started
        .unwrap()
}

fn run(results: &mut Results, takes: Vec<Take>, picker: &PickSpore<'_>) -> Finish {
    let ticket = start(results);
    results.finish(&ticket, takes, picker)
}

fn weave() -> sp::Weave {
    sp::Weave {
        scope: sp::Scope::Creator,
        toons: None,
        context: "generator:walk".into(),
        levels: Vec::new(),
        spores: Vec::new(),
        threads: Vec::new(),
        stubs: Vec::new(),
        problems: Vec::new(),
        canvas: None,
        home: None,
    }
}

fn video_picker() -> sp::Spore {
    pick::spore(
        "picker".into(),
        "generator:walk/picker".into(),
        sp::Signal::Picture,
        WireKind::Carried(sp::CarriedKind::Video),
    )
    .unwrap()
}

fn file(name: &str) -> LibraryEntry {
    LibraryEntry {
        address: format!("video:catpope/s1/c1/{name}.mp4"),
        r#type: None,
        subtype: None,
        kind: Some(FileKind::Video),
        name: name.into(),
        picture: None,
        parent: None,
        toons: vec!["catpope".into()],
        used_in: 0,
        updated: None,
        origin: Some(FileOrigin::Generated),
    }
}

#[test]
fn superseded_runs_cannot_finish_in_this_use_or_another() {
    let mut left = Results::new("slot-1/walk");
    let mut right = Results::new("slot-2/walk");
    let pick = PickSpore::default();
    let a = start(&mut left);
    let b = start(&mut right);
    assert_eq!(a.number(), b.number());
    assert_eq!(
        right.finish(&a, vec![Take::Passed(artifact("foreign"))], &pick),
        Finish::Stale
    );
    assert_eq!(right.running(), Some(&b));

    let replaced = left.restart(Some(spec("generator:walk", 7)));
    assert_eq!(replaced.cancelled.as_ref(), Some(&a));
    let c = replaced.started.unwrap();
    assert_eq!(
        left.finish(&a, vec![Take::Passed(artifact("obsolete"))], &pick),
        Finish::Stale
    );
    assert_eq!(left.fail(&a), Finish::Stale);
    assert!(matches!(
        left.finish(&c, vec![Take::Passed(artifact("left"))], &pick),
        Finish::Finished {
            picked: Some(_),
            ..
        }
    ));
    assert_eq!(
        left.finish(&c, vec![Take::Passed(artifact("duplicate"))], &pick),
        Finish::Stale
    );
    assert_eq!(left.items().len(), 1);
    assert_eq!(left.items()[0].made_by.version, 7);
    assert!(right.items().is_empty());

    assert_eq!(
        right.restart(None),
        Restart {
            started: None,
            cancelled: Some(b.clone())
        }
    );
    assert_eq!(right.fail(&b), Finish::Stale);
    assert!(right.items().is_empty());
}

#[test]
fn a_run_stores_its_event_trail_until_it_finishes() {
    let mut results = Results::new("story:chapter:catpope:3/story-25/render");
    let mut trail = protocol::event_rules::Trail::new();
    trail.push(TrailEntry {
        slot: "story:chapter:catpope:3/story-25/render".into(),
        end: sp::End { spore: "render".into(), port: "start".into() },
    });
    let ticket = results
        .restart_for_trail(Some(spec("generator:render", 2)), None, Some(trail.clone()))
        .started
        .unwrap();
    assert_eq!(results.running_trail(), Some(&trail));

    let restored: Results = serde_json::from_str(&serde_json::to_string(&results).unwrap()).unwrap();
    assert_eq!(restored.running_trail(), Some(&trail), "the stored run keeps its trail over a reload");

    results.finish(&ticket, vec![Take::Passed(artifact("done"))], &PickSpore::default());
    assert_eq!(results.running_trail(), None);
}

#[test]
fn restart_after_reload_rejects_an_old_job_and_retains_slot_history() {
    let mut original = Results::new("slot-1/walk");
    let pick = PickSpore::default();
    run(&mut original, vec![Take::Passed(artifact("first"))], &pick);
    let stale = start(&mut original);
    let mut restored: Results =
        serde_json::from_str(&serde_json::to_string(&original).unwrap()).unwrap();
    let restored_start = restored.restart(Some(spec("generator:walk-clone", 1)));
    assert_eq!(restored_start.cancelled.as_ref(), Some(&stale));
    let clone_in_place = restored_start.started.unwrap();
    assert_eq!(
        restored.finish(&stale, vec![Take::Passed(artifact("stale"))], &pick),
        Finish::Stale
    );
    restored.finish(
        &clone_in_place,
        vec![Take::Passed(artifact("clone"))],
        &pick,
    );
    assert_eq!(restored.items()[0].made_by.canvas, "generator:walk");
    assert_eq!(restored.items()[1].made_by.canvas, "generator:walk-clone");
    assert!(Results::new("slot-1/new-clone").items().is_empty());
}

#[test]
fn latest_judge_condition_and_manual_pick_use_owned_artifacts() {
    let mut results = Results::new("slot-1/walk");
    let takes = || {
        vec![
            Take::Passed(artifact("first")),
            Take::Passed(artifact("second")),
            Take::Rejected(artifact("third")),
        ]
    };
    run(&mut results, takes(), &PickSpore::default());
    assert_eq!(results.picked().unwrap().id.take, Some(3));

    let choose_first = |items: &[&Item]| items.first().map(|item| item.id);
    let judge = PickSpore {
        trigger: Trigger::Completion,
        rule: Rule::Judge(&choose_first),
    };
    run(&mut results, takes(), &judge);
    assert_eq!(
        results.picked().unwrap().id,
        ItemId {
            run: 2,
            take: Some(1)
        }
    );

    let condition = |item: &Item| item.id.take == Some(2);
    let conditional = PickSpore {
        trigger: Trigger::Completion,
        rule: Rule::Condition(&condition),
    };
    run(&mut results, takes(), &conditional);
    assert_eq!(
        results.picked().unwrap().id,
        ItemId {
            run: 3,
            take: Some(2)
        }
    );

    let manual = PickSpore {
        trigger: Trigger::Completion,
        rule: Rule::Manual,
    };
    run(&mut results, takes(), &manual);
    assert_eq!(results.picked().unwrap().id.run, 3);
    let rejected = ItemId {
        run: 4,
        take: Some(3),
    };
    assert!(results.pick_by_hand(rejected).is_some());
    assert_eq!(
        results.picked().unwrap().take.artifact().unwrap(),
        &artifact("third")
    );
    assert!(results.pick_by_hand(rejected).is_none());
    assert!(results
        .pick_by_hand(ItemId {
            run: 99,
            take: None
        })
        .is_none());
    assert_eq!(
        run(
            &mut results,
            vec![Take::Failed("no file".into())],
            &PickSpore::default()
        ),
        Finish::Failed
    );
    assert!(results
        .pick_by_hand(ItemId { run: 5, take: None })
        .is_none());
    assert_eq!(results.picked().unwrap().id, rejected);
}

#[test]
fn a_typed_pick_waits_for_its_wired_event() {
    let mut weave = weave();
    let mut source = video_picker();
    source.id = "hand".into();
    source.family = sp::Family::Event;
    source.interface = None;
    source.ports = vec![sp::Port {
        id: "fire".into(),
        label: "Fire".into(),
        signal: sp::Signal::Event,
        dir: sp::Direction::Out,
        many: None,
        hidden: None,
        matter: None,
    }];
    weave.spores = vec![source, video_picker()];
    let pick = &weave.spores[1];
    let input = socket(pick, pick::TAKES, sp::Direction::In).unwrap();
    let output = socket(pick, pick::OUTPUT, sp::Direction::Out).unwrap();
    assert!(check_pair(output, input).is_ok());
    assert!(check_pair(
        output,
        socket(pick, pick::EVENT, sp::Direction::In).unwrap()
    )
    .is_err());
    assert_eq!(
        PickSpore::in_weave(&weave, "picker", Rule::Latest)
            .unwrap()
            .trigger,
        Trigger::Completion
    );
    weave.threads.push(sp::Thread {
        id: "fire-pick".into(),
        from: sp::End {
            spore: "hand".into(),
            port: "fire".into(),
        },
        to: sp::End {
            spore: "picker".into(),
            port: pick::EVENT.into(),
        },
        signal: sp::Signal::Event,
        label: None,
        home: None,
        crosses: None,
        count: None,
    });
    let event = PickSpore::in_weave(&weave, "picker", Rule::Latest).unwrap();
    assert_eq!(event.trigger, Trigger::Event);
    let mut results = Results::new("slot-1/walk");
    run(&mut results, vec![Take::Passed(artifact("take"))], &event);
    assert!(results.picked().is_none());
    assert!(results.event_pick(&event).is_some());
    assert!(results.event_pick(&event).is_none());
    weave.spores.remove(0);
    let wired_without_source = PickSpore::in_weave(&weave, "picker", Rule::Latest).unwrap();
    assert_eq!(wired_without_source.trigger, Trigger::Event);
    run(
        &mut results,
        vec![Take::Passed(artifact("new"))],
        &wired_without_source,
    );
    assert_eq!(results.picked().unwrap().id.run, 1);
}

#[test]
fn moving_and_folding_groups_only_changes_the_owning_canvas() {
    let base = {
        let mut weave = weave();
        weave.spores.push(video_picker());
        weave
    };
    let mut own = Results::new("slot-1/walk");
    let other = Results::new("slot-2/walk");
    run(
        &mut own,
        vec![Take::Passed(artifact("a")), Take::Rejected(artifact("b"))],
        &PickSpore::default(),
    );
    let a = own.items()[0].id;
    let b = own.items()[1].id;
    assert_eq!(own.position(a), Some(&Point { x: 8.0, y: 14.0 }));
    let group = own.group("Our takes", &[a, b, a]).unwrap();
    assert_eq!(own.group_of(group).unwrap().spores.len(), 2);
    assert!(own.translate(&[Target::Group(group), Target::Item(a)], -20.0, 7.0));
    assert_eq!(own.position(a), Some(&Point { x: -12.0, y: 21.0 }));
    assert!(!own.translate(&[Target::Item(a), Target::Group(99)], 1.0, 1.0));
    assert!(!own.move_item(
        a,
        Point {
            x: f64::NAN,
            y: 0.0
        }
    ));

    let mut project = base.clone();
    own.project(&mut project).unwrap();
    let drawn = crate::weave::graph(&project);
    let plain = crate::weave::graph(&base);
    let metrics = Metrics::of(12.0);
    for dir in [Direction::Lr, Direction::Tb] {
        let laid = projection::layout(
            &drawn.graph,
            dir,
            &metrics,
            &[],
            project.canvas.as_ref().unwrap(),
        );
        assert_eq!(laid[0], graph::layout(&plain.graph, dir, &metrics)[0]);
        assert_eq!(laid[1].rect.x, -144.0);
        assert_eq!(laid[1].rect.y, 252.0);
    }
    assert!(own.project(&mut project).is_err());
    let mut untouched = base.clone();
    other.project(&mut untouched).unwrap();
    assert_eq!(untouched, base);

    assert!(own.fold_group(group, true));
    let mut folded = base.clone();
    own.project(&mut folded).unwrap();
    assert_eq!(folded.spores.len(), 2);
    assert_eq!(own.target(&folded.spores[1].id), Some(Target::Group(group)));
    let mut loaded: Results = serde_json::from_str(&serde_json::to_string(&own).unwrap()).unwrap();
    assert!(loaded.fold_group(group, false));
    assert!(loaded.rename_group(group, "Retained takes"));
    assert_eq!(loaded.position(a), own.position(a));
    assert_eq!(loaded.delete(a).unwrap().id, a);
    assert_eq!(loaded.group_of(group).unwrap().spores, vec![canvas::key(b)]);
    assert!(loaded.ungroup(group));
}

#[test]
fn library_resolution_follows_only_the_current_pick_and_preserves_provenance() {
    let mut results = Results::new("slot-1/walk");
    assert!(results
        .library_file(|_| panic!("No selection to resolve"))
        .is_none());
    run(
        &mut results,
        vec![Take::Passed(artifact("a")), Take::Passed(artifact("b"))],
        &PickSpore::default(),
    );
    let first = results.items()[0].id;
    let second = results.items()[1].id;
    let stale = results.selection().unwrap().0;
    assert_eq!(
        results.library_file(|a| {
            assert_eq!(*a, artifact("b"));
            Some(file("b"))
        }),
        Some(file("b"))
    );
    assert!(results.library_file(|_| None).is_none());
    assert!(results
        .library_file(|_| Some(LibraryEntry {
            origin: Some(FileOrigin::Imported),
            ..file("elsewhere")
        }))
        .is_none());

    results.pick_by_hand(first);
    assert!(results.selected_artifact(&stale).is_none());
    results.pick_by_hand(second);
    assert!(results.selected_artifact(&stale).is_none());
    let mut based = Based {
        on: "scene:walk".into(),
        seen: None,
        made_by: None,
        follow: Follow::default(),
    };
    assert!(results.update_based(&mut based));
    assert_eq!(based.seen, Some(6));
    based.keep_made(10);
    assert!(!results.update_based(&mut based));
    assert_eq!(based.seen, Some(10));
    assert_eq!(based.made_by.as_ref().unwrap().from, 6);
    results.delete(second);
    assert!(results.picked().is_none());
    assert!(results
        .library_file(|_| panic!("The deleted pick is gone"))
        .is_none());
}

#[test]
fn widget_gestures_change_only_the_hit_owned_result() {
    use crate::{Hit, State};
    use gesture::{Action, Drag, Edit};

    let mut own = Results::new("slot-1/walk");
    let mut other = Results::new("slot-2/walk");
    let pass = |_: &Item| true;
    let picker = PickSpore {
        trigger: Trigger::Completion,
        rule: Rule::Condition(&pass),
    };
    run(
        &mut own,
        vec![Take::Passed(artifact("a")), Take::Rejected(artifact("b"))],
        &picker,
    );
    run(
        &mut other,
        vec![Take::Passed(artifact("c")), Take::Rejected(artifact("d"))],
        &picker,
    );
    let b = own.items()[1].id;
    let mut weave = weave();
    own.project(&mut weave).unwrap();
    let drawn = crate::weave::graph(&weave);
    let index = drawn.graph.node(&canvas::key(b)).unwrap();
    let hit = own
        .hit_target(
            Hit::Node(index),
            &drawn.graph,
            weave.canvas.as_ref().unwrap(),
        )
        .unwrap();
    assert_eq!(hit, Target::Item(b));
    let state = State::default();
    assert!(!Drag::begin(&own, &state, hit, (10.0, 0.0), 10.0).release(&mut own, (12.0, 0.0)));
    assert!(!Drag::begin(&own, &state, hit, (10.0, 0.0), 10.0).release(&mut other, (50.0, 0.0)));
    assert!(Drag::begin(&own, &state, hit, (10.0, 0.0), 10.0).release(&mut own, (50.0, 0.0)));
    assert_eq!(
        own.position(b).unwrap().x,
        other.position(b).unwrap().x + 4.0
    );
    assert_eq!(own.actions(hit), vec![Action::Pick(b), Action::Delete(b)]);
    assert!(matches!(own.apply(Action::Pick(b)), Edit::Picked(_)));
    assert_ne!(own.picked().unwrap().id, other.picked().unwrap().id);
    assert_eq!(
        own.apply(Action::Delete(b)),
        Edit::Deleted { cleared_pick: true }
    );
    assert!(own.picked().is_none());
}

#[test]
fn round_two_pointer_menu_and_persisted_policy_use_shared_commands() {
    use crate::{Hit, State};
    use edit::{Command, Pointer, PICKER};
    use pick::Policy;

    let mut results = Results::new("one-use");
    run(
        &mut results,
        vec![Take::Passed(artifact("a")), Take::Rejected(artifact("b"))],
        &PickSpore::default(),
    );
    let first = results.items()[0].id;
    let rejected = results.items()[1].id;
    results.pick_by_hand(first);
    let id = canvas::key(first);
    let mut weave = weave();
    results.project_picker(&mut weave).unwrap();
    results.project(&mut weave).unwrap();

    let mut pointer = Pointer::default();
    let state = State {
        graph: crate::weave::graph(&weave).graph,
        ..State::default()
    };
    let index = state.graph.node(&id).unwrap();
    pointer.press(&state, &weave, Hit::Node(index), (100.0, 100.0), 16.0);
    let before = results.position(first).unwrap().clone();
    assert!(pointer.preview((148.0, 116.0)).is_some());
    assert_eq!(results.position(first), Some(&before));
    let moved = pointer.release((148.0, 116.0)).unwrap();
    assert_eq!(
        moved,
        Command::Move {
            ids: vec![id.clone()],
            dx: 3.0,
            dy: 1.0
        }
    );
    assert!(results.apply_command(moved));
    assert_eq!(
        results.position(first),
        Some(&Point {
            x: before.x + 3.0,
            y: before.y + 1.0
        })
    );
    assert!(pointer.release((148.0, 116.0)).is_none());

    let group = edit::command(&weave, &id, &[], "result_group").unwrap();
    assert!(results.apply_command(group));
    assert_eq!(results.group_of(1).unwrap().spores, vec![id]);
    assert!(edit::command(&weave, "not-a-result", &[], "result_pick").is_none());
    assert!(results.apply_command(edit::command(&weave, PICKER, &[], "result_manual").unwrap()));
    assert!(results
        .apply_command(edit::command(&weave, &canvas::key(rejected), &[], "result_pick").unwrap()));
    let restored: Results = serde_json::from_slice(&serde_json::to_vec(&results).unwrap()).unwrap();
    assert_eq!(restored, results);
    assert_eq!(restored.policy(), Policy::Manual);
    assert_eq!(restored.picked().unwrap().id, rejected);
    assert!(!restored.picked().unwrap().take.passed());
}

#[test]
fn result_commands_cannot_supply_a_publication_target() {
    use edit::Command;
    assert!(
        serde_json::from_str::<Command>(r#"{"op":"promote","work":"some/asset.mp4"}"#).is_err()
    );
    assert!(serde_json::from_str::<Command>(
        r#"{"op":"pick","id":"result.1","work":"some/asset.mp4"}"#
    )
    .is_err());

    let mut results = Results::new("one-use");
    run(
        &mut results,
        vec![Take::Passed(artifact("a")), Take::Passed(artifact("b"))],
        &PickSpore::default(),
    );
    let selected = results.selection().unwrap().0;
    let first = results.items()[0].id;
    let last = results.items()[1].id;
    assert!(results.set_pick(first).is_some());
    assert!(results.selected_artifact(&selected).is_none());
    assert!(results.library_file(|_| None).is_none());

    let mut foreign = Results::new("other-use");
    run(
        &mut foreign,
        vec![Take::Passed(artifact("a")), Take::Passed(artifact("b"))],
        &PickSpore::default(),
    );
    assert_eq!(foreign.picked().unwrap().id, last);
    assert!(foreign.selected_artifact(&selected).is_none());
}

#[test]
fn results_in_an_unfolded_inside_do_not_hide_the_group_menu() {
    use crate::{menu::Action, Hit, State};

    let mut inside = weave();
    inside.home = Some(sp::Home { doc: "rig:test".into(), path: "/spore_groups/0".into() });
    inside.context = "rig/group:group-1".into();
    let mut results = Results::new("one-use");
    run(
        &mut results,
        vec![Take::Passed(artifact("a"))],
        &PickSpore::default(),
    );
    results.project_picker(&mut inside).unwrap();
    results.project(&mut inside).unwrap();

    let mut parent = weave();
    parent.home = Some(sp::Home { doc: "rig:test".into(), path: String::new() });
    let mut outer = video_picker();
    outer.id = "group-1".into();
    outer.kind = "group".into();
    outer.enter = Some(inside.context.clone());
    parent.spores.push(outer);
    let mut state = State::with_menus();
    state.unfold("group-1", inside);
    let merged = crate::weave::with_unfolded(&parent, &state.unfolded);
    state.graph = crate::weave::graph(&merged).graph;
    for id in ["group-1/result.1", "group-1/result-picker"] {
        let index = state.graph.node(id).unwrap();
        assert_eq!(edit::target(&state, &merged, Hit::Node(index)), None);
        assert!(edit::menu(&merged, id, &[]).is_empty());
        assert!(crate::menu::lines(&state, &merged, id, false)
            .iter()
            .any(|line| line.enabled && line.action == Action::Fold));
    }
    assert!(edit::group_command(&merged, &["group-1/result.1".into()]).is_none());
    state.run(&merged, "group-1/result.1", Action::Fold);
    assert!(state.unfolded.is_empty());
}

#[test]
fn the_picker_menu_swaps_the_policy_for_a_judge() {
    use edit::{Command, PICKER};
    use pick::Policy;

    let mut results = Results::new("one-use");
    run(
        &mut results,
        vec![Take::Passed(artifact("a"))],
        &PickSpore::default(),
    );
    let mut weave = weave();
    results.project_picker(&mut weave).unwrap();
    results.project(&mut weave).unwrap();

    let rows = edit::menu(&weave, PICKER, &[]);
    assert_eq!(rows.len(), 4);
    let judge = edit::command(&weave, PICKER, &[], "result_judge").unwrap();
    assert_eq!(
        judge,
        Command::Policy {
            policy: Policy::Judge
        }
    );
    assert!(results.apply_command(judge));
    assert_eq!(results.policy(), Policy::Judge);
    // A judge's choice arrives as an event; a completion pass picks nothing by itself.
    assert!(matches!(results.policy().rule(), Rule::Manual));

    let mut restored: Results =
        serde_json::from_slice(&serde_json::to_vec(&results).unwrap()).unwrap();
    assert_eq!(restored, results);
    assert_eq!(restored.policy(), Policy::Judge);
    assert!(!restored.apply_command(Command::Policy {
        policy: Policy::Judge
    }));

    let mut relabeled = super::tests::weave();
    restored.project_picker(&mut relabeled).unwrap();
    let picker = relabeled
        .spores
        .iter()
        .find(|spore| spore.id == PICKER)
        .unwrap();
    assert_eq!(picker.label, "Pick by judge");
}

#[test]
fn a_result_item_can_be_deleted_through_the_shared_command() {
    use edit::Command;

    let mut results = Results::new("one-use");
    run(
        &mut results,
        vec![Take::Passed(artifact("a")), Take::Rejected(artifact("b"))],
        &PickSpore::default(),
    );
    let picked = results.picked().unwrap().id;
    let other = results
        .items()
        .iter()
        .find(|item| item.id != picked)
        .unwrap()
        .id;
    results.group("held", &[picked, other]);

    let mut weave = weave();
    results.project_picker(&mut weave).unwrap();
    results.project(&mut weave).unwrap();
    let menu = edit::menu(&weave, &canvas::key(other), &[]);
    assert!(menu.iter().any(|(row, _)| row.id == "result_delete"));
    assert!(edit::command(&weave, edit::PICKER, &[], "result_delete").is_none());

    let unpicked = edit::command(&weave, &canvas::key(other), &[], "result_delete").unwrap();
    assert_eq!(
        unpicked,
        Command::Delete {
            id: canvas::key(other)
        }
    );
    assert!(results.apply_command(unpicked));
    assert!(results.item(other).is_none());
    assert_eq!(results.group_of(1).unwrap().spores, vec![canvas::key(picked)]);

    // Deleting the picked item clears the pick and bumps the selection's revision.
    let before = serde_json::to_value(&results).unwrap()["pick_revision"].clone();
    assert!(results.apply_command(Command::Delete {
        id: canvas::key(picked)
    }));
    assert!(results.picked().is_none());
    assert!(results.selection().is_none());
    assert_ne!(serde_json::to_value(&results).unwrap()["pick_revision"], before);
    assert!(results.items().is_empty());
    assert!(results.layout.groups.as_deref().unwrap_or_default().is_empty());

    // The document round-trips; a repeated delete changes nothing.
    let mut restored: Results =
        serde_json::from_slice(&serde_json::to_vec(&results).unwrap()).unwrap();
    assert_eq!(restored, results);
    assert!(!restored.apply_command(Command::Delete {
        id: canvas::key(picked)
    }));
}

#[test]
fn story_slot_projects_and_edits_results_in_the_chapter_document() {
    let chapter = "chapter:catpope:1";
    let level = story::level("intro", "still-1");
    let mut doc = serde_json::json!({"scenes": []});

    // Nothing ran yet: the slot's canvas is the empty story level, an edit has nothing to take.
    let weave = story::project(&doc, chapter, "intro", "still-1", "still-1").unwrap();
    assert_eq!(weave.scope, sp::Scope::Story);
    assert_eq!(weave.context, level);
    assert_eq!(weave.levels[0].label, "still-1");
    assert!(weave.spores.is_empty());
    assert!(story::edit(&mut doc, chapter, "intro", "still-1", edit::Command::Policy {
        policy: pick::Policy::Manual
    })
    .is_err());

    // A run's results stored under the slot's level project the pick card and the items.
    let mut own = Results::new(format!("story:{chapter}/{level}"));
    run(
        &mut own,
        vec![Take::Passed(artifact("a")), Take::Rejected(artifact("b"))],
        &PickSpore::default(),
    );
    doc["spore_results"][&level] = serde_json::json!(serde_json::to_string(&own).unwrap());
    let weave = story::project(&doc, chapter, "intro", "still-1", "still-1").unwrap();
    assert!(weave.spores.iter().any(|spore| spore.id == edit::PICKER));
    let other = own
        .items()
        .iter()
        .find(|item| Some(item.id) != own.picked().map(|item| item.id))
        .unwrap()
        .id;
    assert!(weave.spores.iter().any(|spore| spore.id == canvas::key(other)));

    // A pick by hand lands in the chapter document under the slot's level.
    let command = edit::command(&weave, &canvas::key(other), &[], "result_pick").unwrap();
    assert!(story::edit(&mut doc, chapter, "intro", "still-1", command).unwrap());
    let stored: Results =
        serde_json::from_str(doc["spore_results"][&level].as_str().unwrap()).unwrap();
    assert_eq!(stored.picked().unwrap().id, other);

    // A repeated command changes nothing; another slot and another chapter stay empty.
    let command = edit::command(&weave, &canvas::key(other), &[], "result_pick").unwrap();
    assert!(!story::edit(&mut doc, chapter, "intro", "still-1", command).unwrap());
    assert!(story::results(&doc, chapter, "intro", "still-2").unwrap().is_none());
    assert!(story::results(&doc, "chapter:catpope:2", "intro", "still-1").is_err());

    // A results document of another canvas use (a rig's level) is refused, never shown or edited.
    let rig = Results::new(format!("rig:group:g-1/{level}"));
    doc["spore_results"][&level] = serde_json::json!(serde_json::to_string(&rig).unwrap());
    assert!(story::results(&doc, chapter, "intro", "still-1").is_err());
    assert!(story::project(&doc, chapter, "intro", "still-1", "still-1").is_err());
}

#[test]
fn webtoon_picture_slots_project_run_and_reload_independently() {
    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({"scenes": [{
        "id": "intro", "representations": [
            {"id": "blocking", "kind": "scene", "ref": "scene:blocking"},
            {"id": "web", "kind": "webtoon", "based": {"on": "blocking", "seen": 4},
             "slices": [{"image": "generator:render"}, {"image": "plain.webp"}]}
        ]
    }]});
    let picture = "web/slices/0/image";
    assert_eq!(story::canvas(&doc, "intro", picture), Some("generator:render"));
    assert_eq!(story::canvas(&doc, "intro", "web/slices/1/image"), None);
    assert_eq!(story::canvas(&doc, "intro", "web/slices/2/image"), None);
    assert_eq!(story::canvas(&doc, "intro", "web/slices/0/video"), None);
    assert!(story::project(&doc, chapter, "intro", "web/slices/1/image", "Slice 2").unwrap().spores.is_empty());
    let weave = story::project(&doc, chapter, "intro", picture, "Slice 1").unwrap();
    assert_eq!(weave.context, "intro/web/slices/0/image");
    assert!(weave.spores.iter().any(|s| s.id == "source" && s.address == "scene:blocking"));
    let fire = sp::End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "intro", picture, &fire, Point {x: 0.0, y: 0.0}).unwrap());
    assert!(story::edit(&mut doc, chapter, "intro", picture, edit::Command::Policy {
        policy: pick::Policy::Manual,
    }).unwrap());
    let reloaded = serde_json::from_str::<serde_json::Value>(&doc.to_string()).unwrap();
    let results = story::results(&reloaded, chapter, "intro", picture).unwrap().unwrap();
    assert_eq!(results.items()[0].made_by.from, 4);
    assert!(matches!(&results.items()[0].take, Take::Failed(_)));
    assert!(story::results(&reloaded, chapter, "intro", "web").unwrap().is_none());
    assert!(story::results(&reloaded, chapter, "intro", "web/slices/1/image").unwrap().is_none());
    assert!(story::results(&reloaded, "chapter:other:3", "intro", picture).is_err());
    assert_eq!(doc["scenes"][0]["representations"][1]["slices"][0]["image"], "generator:render");
}

#[test]
fn a_slot_with_a_shipped_canvas_projects_its_authored_spores_and_runs_the_stub() {
    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "canon": "blocking",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    assert_eq!(story::canvas(&doc, "story-25", "render"), Some("generator:render"));
    assert_eq!(story::canvas(&doc, "story-25", "blocking"), None);

    // The shipped Render canvas's authored spores and wires are on the slot's canvas.
    let weave = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    let spore = |id: &str| weave.spores.iter().find(|spore| spore.id == id).unwrap();
    assert_eq!(spore("source").address, "scene:blocking");
    assert!(spore("by-hand").family == sp::Family::Event && spore("render").kind == "render");
    assert_eq!(spore("pick").kind, "pick");
    assert_eq!(spore("output").label, "render");
    assert!(spore("render").detail.as_deref() == Some(crate::builtin::RENDER_DETAIL));
    assert_eq!(crate::weave::event_outlet(spore("by-hand")).unwrap().id, "events");
    let ends = |from: &str, to: &str| {
        weave.threads.iter().any(|t| t.from.spore == from && t.to.spore == to)
    };
    assert!(ends("by-hand", "render") && ends("source", "render") && ends("render", "pick") && ends("pick", "output"));
    for t in &weave.threads {
        protocol::spore_checks::check_thread(&weave, t).unwrap_or_else(|why| panic!("{}: {why:?}", t.id));
    }

    // Without a native host the run fails by name rather than waiting for a stage that is not there.
    assert!(matches!(story::render::made(&weave, "render"), Some(Err(why)) if why == story::render::NOT_HOSTED));
    story::render::TEST_HOSTED.with(|hosted| hosted.set(true));

    // A look this build does not carry refuses the run by name, as a failed version rather than a wait.
    let mut odd = weave.clone();
    let render = odd.spores.iter_mut().find(|spore| spore.id == "render").unwrap();
    render.interface.as_mut().unwrap().items.iter_mut().find(|item| item.id == crate::builtin::FRAME_LOOK).unwrap().text = Some("no-such-look".into());
    assert!(matches!(story::render::made(&odd, "render"), Some(Err(why)) if why.contains("Render") || why.contains("look")));
    assert!(matches!(story::render::made(&weave, "render"), Some(Ok(scene)) if scene == "scene:blocking"));

    // The event spore's play starts Render's run, which waits for the host's video (#1225 unit 5).
    let fire = sp::End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    assert_eq!(story::render::waiting(&doc, chapter, "story-25", "render").unwrap(), Some(1));
    assert_eq!(story::frame::waiting(&doc, chapter, "story-25", "render").unwrap(), None, "no Frame waits here");
    let wanted = story::render::wanted(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!((wanted.run, wanted.scene.as_str(), wanted.shot.as_deref()), (1, "scene:blocking", None));
    assert_eq!(wanted.preset, "share", "the shipped canvas names the default, so the run shares");
    let preset = spore("render").interface.as_ref().unwrap().items.iter().find(|item| item.id == crate::builtin::RENDER_PRESET).unwrap();
    assert_eq!((preset.text.as_deref(), preset.optional), (Some("share"), Some(true)), "the Interface names the default and takes no wire");
    let mut old = spore("render").clone();
    for interface in old.interface.iter_mut() {
        interface.items.retain(|item| item.id != crate::builtin::RENDER_PRESET);
    }
    assert_eq!(crate::builtin::render_preset(&old), "share", "a Render stored before the preset item makes the default");
    assert_eq!(story::render::file_name("render", 1, "mp4"), "render-render-1.mp4");
    assert_eq!(story::render::file_name("render", 1, "mov"), "render-render-1.mov", "the preset's container names the file");
    assert_eq!(story::render::master_name("render", 1), "render-render-1-master.zip", "a sequence's pictures land as one master zip");
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert!(stored.items().is_empty() && stored.picked().is_none(), "nothing lands before the host's video");

    // A Frame's landing does not take a Render's run; a picture is no video; the video lands as a passed version.
    assert!(story::render::land(&mut doc, chapter, "story-25", "render", 1, Ok("image:a.png".into()), Vec::new()).is_err());
    assert!(!story::render::land(&mut doc, chapter, "story-25", "render", 2, Ok("video:a.mp4".into()), Vec::new()).unwrap());
    assert!(story::render::land(&mut doc, chapter, "story-25", "render", 1, Ok("video:catpope/3/render-render-1.mp4".into()), Vec::new()).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(stored.items().len(), 1);
    assert!(matches!(&stored.items()[0].take, Take::Passed(artifact) if artifact.work == "video:catpope/3/render-render-1.mp4"));
    assert_eq!(stored.items()[0].made_by.canvas, "generator:render");
    assert_eq!(stored.items()[0].made_by.from, 6);
    assert!(stored.picked().is_some());
    assert_eq!(story::render::waiting(&doc, chapter, "story-25", "render").unwrap(), None);

    // A second run that cannot be made fails honestly, with the host's sentence.
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    assert!(story::render::land(&mut doc, chapter, "story-25", "render", 2, Err("Render needs ffmpeg; none was found.".into()), Vec::new()).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert!(matches!(&stored.items()[1].take, Take::Failed(why) if why.contains("ffmpeg")));
    let weave = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    assert!(weave.spores.iter().any(|spore| spore.kind == "failed-result"));
    assert!(weave.spores.iter().any(|spore| spore.id == edit::PICKER));

    // A fire on an end that starts nothing is refused; a slot without a canvas has nothing to run.
    let loose = sp::End { spore: "output".into(), port: "in".into() };
    assert_eq!(
        story::run(&mut doc, chapter, "story-25", "render", &loose, Point { x: 0.0, y: 0.0 }),
        Err("The event starts nothing on this canvas.".into())
    );
    assert_eq!(
        story::run(&mut doc, chapter, "story-25", "blocking", &fire, Point { x: 0.0, y: 0.0 }),
        Err("The slot has no canvas to run.".into())
    );
}

#[test]
fn a_render_makes_its_file_with_the_preset_its_spore_names() {
    // #1225 unit 7: the preset is a setting on the Render spore, so the canvas version pins it; the run reads it there.
    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "canon": "blocking",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    let mut canvas = story::canvas_doc(&doc, &id).unwrap().unwrap();
    let render = canvas.spores.iter_mut().find(|spore| spore.id == "render").unwrap();
    let preset = render
        .interface
        .as_mut()
        .unwrap()
        .items
        .iter_mut()
        .find(|item| item.id == crate::builtin::RENDER_PRESET)
        .expect("a Render's Interface names its preset");
    assert_eq!(preset.text.as_deref(), Some("share"), "a new canvas starts at the default");
    preset.text = Some("edit-prores".into());
    crate::authoring::store(&mut doc, &canvas).unwrap();

    story::render::TEST_HOSTED.with(|hosted| hosted.set(true));
    let fire = sp::End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    let wanted = story::render::wanted(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(wanted.preset, "edit-prores", "the run reads the preset from the canvas's spore, not a fixed share");
}

#[test]
fn an_item_with_tools_round_trips_through_the_stored_document() {
    // #1225 unit 8: the tools are a fact of the run, stored with the item and read back as they were written.
    let tools = vec![
        Tool { name: "ffmpeg".into(), version: "2020-04-17".into() },
        Tool { name: "libx264".into(), version: String::new() },
    ];
    let mut results = Results::new("story:chapter:catpope:3/story-25/render");
    let ticket = results.restart(Some(spec("generator:walk", 5))).started.unwrap();
    let done = results.finish_with(&ticket, vec![Take::Passed(artifact("clip"))], tools.clone(), &PickSpore::default());
    assert!(matches!(done, Finish::Finished { .. }));
    let text = serde_json::to_string(&results).unwrap();
    let restored: Results = serde_json::from_str(&text).unwrap();
    assert_eq!(restored.items()[0].tools, tools);
    assert_eq!(serde_json::to_string(&restored).unwrap(), text, "the item keeps its shape");
}

#[test]
fn an_item_from_before_the_tools_field_loads_with_none_and_writes_no_empty_key() {
    // A stored document from before the field still loads: no tools, and nothing is written for that absence.
    let mut results = Results::new("story:chapter:catpope:3/story-25/render");
    let ticket = results.restart(Some(spec("generator:walk", 5))).started.unwrap();
    results.finish(&ticket, vec![Take::Passed(artifact("clip"))], &PickSpore::default());
    let old = serde_json::to_string(&results).unwrap();
    assert!(!old.contains("tools"), "no empty list is written: {old}");
    let before: Results = serde_json::from_str(&old).unwrap();
    assert!(before.items().iter().all(|item| item.tools.is_empty()));
    assert_eq!(serde_json::to_string(&before).unwrap(), old, "the old document keeps its shape");
}

#[test]
fn a_landing_stores_the_tools_it_was_given() {
    // The Render's landing writes the tools the host ran with on the version, and the picker still takes the newest.
    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "canon": "blocking",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    story::render::TEST_HOSTED.with(|hosted| hosted.set(true));
    let fire = sp::End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    let tools = vec![
        Tool { name: "ffmpeg".into(), version: "2020-04-17".into() },
        Tool { name: "libx264".into(), version: String::new() },
    ];
    assert!(story::render::land(&mut doc, chapter, "story-25", "render", 1, Ok("video:catpope/3/render-render-1.mp4".into()), tools.clone()).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(stored.items()[0].tools, tools);
    assert_eq!(stored.picked().map(|item| item.id), Some(ItemId { run: 1, take: None }), "the picker's rule is untouched");
    let level = story::level("story-25", "render");
    let json: serde_json::Value = serde_json::from_str(doc["spore_results"][&level].as_str().unwrap()).unwrap();
    assert_eq!(json["items"][0]["tools"][0]["name"], "ffmpeg");
    assert_eq!(json["items"][0]["tools"][1]["version"], "");
}

#[test]
fn the_pickers_rule_is_untouched_by_tools() {
    // Tools sit on the item only: the latest rule still picks the newest version, and an earlier item keeps its list.
    let mut results = Results::new("story:chapter:catpope:3/story-25/render");
    let first = results.restart(Some(spec("generator:walk", 5))).started.unwrap();
    let tools = vec![Tool { name: "ffmpeg".into(), version: "7.0".into() }];
    results.finish_with(&first, vec![Take::Passed(artifact("first"))], tools.clone(), &PickSpore::default());
    assert_eq!(results.picked().map(|item| item.id), Some(ItemId { run: 1, take: None }));
    let second = results.restart(Some(spec("generator:walk", 5))).started.unwrap();
    results.finish(&second, vec![Take::Passed(artifact("second"))], &PickSpore::default());
    assert_eq!(results.picked().map(|item| item.id), Some(ItemId { run: 2, take: None }), "the latest still wins");
    assert_eq!(results.items()[0].tools, tools, "an earlier version is not marked stale for its tools");
}

#[test]
fn a_stored_canvas_document_round_trips_and_refuses_broken_and_foreign() {
    use crate::authoring::{self, CanvasDoc, CANVASES, FORMAT, LIBRARY};

    let mut holder = serde_json::json!({});
    let doc = CanvasDoc {
        canvas: FORMAT,
        id: "generator:walk".into(),
        name: "Cat Pope walk".into(),
        home: LIBRARY.into(),
        version: 3,
        clone_of: None,
        archived: false,
        listeners_off: Default::default(),
        variables: Default::default(),
        spores: vec![video_picker()],
        threads: Vec::new(),
        stubs: Vec::new(),
        layout: None,
    };
    authoring::store(&mut holder, &doc).unwrap();
    assert_eq!(authoring::read(&holder, "generator:walk").unwrap(), Some(doc.clone()));
    assert!(authoring::read(&holder, "video:elsewhere").unwrap().is_none());
    assert!(authoring::read(&holder, "generator:missing").unwrap().is_none());
    assert!(authoring::read(&serde_json::json!("text"), "generator:walk").unwrap().is_none());

    holder[CANVASES]["generator:walk"] = serde_json::json!("not json");
    assert_eq!(
        authoring::read(&holder, "generator:walk"),
        Err("The canvas document is broken: expected ident at line 1 column 2".into())
    );
    let mut wrong_format = authoring::resolve(&serde_json::json!({}), "generator:render", None, "out").unwrap();
    wrong_format.canvas = 99;
    holder[CANVASES]["generator:render"] =
        serde_json::json!(serde_json::to_string(&wrong_format).unwrap());
    assert_eq!(
        authoring::read(&holder, "generator:render"),
        Err("The canvas document is a different format.".into())
    );
    let mut foreign = wrong_format.clone();
    foreign.canvas = FORMAT;
    holder[CANVASES]["generator:render"] =
        serde_json::json!(serde_json::to_string(&foreign).unwrap());
    holder[CANVASES]["generator:other"] = holder[CANVASES]["generator:render"].clone();
    assert_eq!(
        authoring::read(&holder, "generator:other"),
        Err("The canvas document names a different canvas.".into())
    );
    foreign.spores.push(foreign.spores[0].clone());
    foreign.spores.push(foreign.spores[0].clone());
    holder[CANVASES]["generator:render"] =
        serde_json::json!(serde_json::to_string(&foreign).unwrap());
    assert_eq!(
        authoring::read(&holder, "generator:render"),
        Err("The canvas document reuses a spore id.".into())
    );
    assert!(authoring::store(&mut serde_json::json!("text"), &doc).is_err());
}

#[test]
fn a_stored_canvas_authors_its_weave_into_the_slots_canvas() {
    use crate::authoring::Use;

    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "canon": "blocking",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });

    // Cloning the shipped canvas stores its authored weave, named after the slot, marked "clone of".
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render")
        .unwrap()
        .unwrap();
    assert_eq!(id, "generator:render-2");
    let stored = story::canvas_doc(&doc, &id).unwrap().unwrap();
    assert_eq!(stored.name, "render");
    assert_eq!(stored.home, "story:chapter:catpope:3/story-25/render");
    assert_eq!(
        stored.clone_of.unwrap().canvas,
        crate::builtin::RENDER
    );
    assert!(stored.spores.iter().all(|spore| spore.id != "source"));

    // The clone's canvas projects the same authored spores and wires, the slot's own source injected.
    let weave = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    let spore = |id: &str| weave.spores.iter().find(|spore| spore.id == id).unwrap();
    assert_eq!(spore("source").address, "scene:blocking");
    assert_eq!(spore("output").label, "render");
    assert!(weave
        .spores
        .iter()
        .any(|spore| spore.address == "generator:render-2/by-hand"));
    let ends = |from: &str, to: &str| {
        weave.threads.iter().any(|t| t.from.spore == from && t.to.spore == to)
    };
    assert!(ends("by-hand", "render") && ends("source", "render") && ends("render", "pick") && ends("pick", "output"));

    // The clone's home is this slot: it holds the canvas at home; the shipped canvas stays an instance.
    assert_eq!(
        story::canvas_use(&doc, chapter, "story-25", "render").unwrap(),
        Some(Use::Home)
    );
    let mut other = doc.clone();
    assert!(story::use_as_instance(&mut other, "story-25", "blocking", "generator:render").unwrap());
    assert_eq!(
        story::canvas_use(&other, chapter, "story-25", "blocking").unwrap(),
        Some(Use::Instance)
    );

    // A second clone of the same slot's canvas gets the numbered name and id.
    let second = story::clone_for_slot(&mut doc, chapter, "story-25", "render")
        .unwrap()
        .unwrap();
    assert_eq!(second, "generator:render-3");
    assert_eq!(story::canvas_doc(&doc, &second).unwrap().unwrap().name, "render 2");
}

#[test]
fn clone_for_slot_keeps_the_slots_results_and_the_former_canvas_restores() {
    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "canon": "blocking",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    let fire = sp::End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());

    // The in-place clone keeps the runs the slot made (§6a.1); its document is what projects now.
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render")
        .unwrap()
        .unwrap();
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(stored.items().len(), 1);
    assert_eq!(stored.items()[0].made_by.canvas, "generator:render");
    let weave = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    assert!(weave.spores.iter().any(|spore| spore.kind == "failed-result"));
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(stored.items()[1].made_by.canvas, id);

    // Picking the former canvas again takes the same canvas back – no second copy (§6a.3).
    assert!(story::use_as_instance(&mut doc, "story-25", "render", "generator:render").unwrap());
    assert!(story::canvas_doc(&doc, &id).unwrap().is_some());
    assert!(!story::use_as_instance(&mut doc, "story-25", "render", "generator:render").unwrap());

    // Refusals: a slot without a canvas, a canvas that is none, a slot that is none.
    assert!(story::clone_for_slot(&mut doc, chapter, "story-25", "blocking").unwrap().is_none());
    assert_eq!(
        story::use_as_instance(&mut doc, "story-25", "render", "generator:nothing"),
        Err("generator:nothing is no canvas.".into())
    );
    assert!(story::use_as_instance(&mut doc, "story-25", "missing", "generator:render").is_err());
    assert_eq!(
        story::canvas_use(&doc, chapter, "story-25", "blocking").unwrap(),
        None
    );
}

#[test]
fn a_canvas_edit_changes_the_stored_weave_at_its_home_and_bumps_its_version() {
    use crate::authoring::edit::{self as canvas_edit, Command};

    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "canon": "blocking",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });

    // On an instance a place is an overwrite the use holds (MASTERS.md rule 7): the shipped canvas stays as it ships,
    // the slot stays an instance; a change of the master's own weave makes it a copy, the overwrite folded in.
    let hand = |spore: &str| Command::Move {
        at: vec![(spore.into(), Point { x: 3.0, y: 4.0 })],
    };
    assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &hand("render")).unwrap());
    assert_eq!(
        story::canvas_label(&doc, chapter, "story-25", "render").unwrap(),
        Some("Instance of Scene to video".into())
    );
    let placed = |doc: &serde_json::Value| {
        story::project(doc, chapter, "story-25", "render", "render").unwrap().canvas.and_then(|c| c.placed).and_then(|p| p.get("render").cloned())
    };
    assert_eq!(placed(&doc), Some(Point { x: 3.0, y: 4.0 }));
    let mut copied = doc.clone();
    assert!(story::canvas_edit(&mut copied, chapter, "story-25", "render", &Command::Remove { ids: vec!["pick".into()] }).unwrap());
    assert_eq!(
        story::canvas_label(&copied, chapter, "story-25", "render").unwrap(),
        Some("copy of Scene to video v1".into())
    );
    assert_eq!(placed(&copied), Some(Point { x: 3.0, y: 4.0 }));

    // The clone's home is this slot and it takes the use's overwrite as its own weave; the same command lands and
    // bumps the version.
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    assert!(story::overwrites(&doc, chapter, "story-25", "render").unwrap().is_empty());
    assert_eq!(placed(&doc), Some(Point { x: 3.0, y: 4.0 }));
    assert_eq!(
        story::canvas_label(&doc, chapter, "story-25", "render").unwrap(),
        Some("copy of Scene to video v1".into())
    );
    assert_eq!(story::canvas_doc(&doc, &id).unwrap().unwrap().version, 1);
    assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &hand("render")).unwrap());
    let stored = story::canvas_doc(&doc, &id).unwrap().unwrap();
    assert_eq!(stored.version, 2);
    assert_eq!(
        stored.layout.as_ref().unwrap().placed.as_ref().unwrap()["render"],
        Point { x: 3.0, y: 4.0 }
    );

    // A spore added and wired in one step; a wire drawn, moved and cut; a spore removed.
    let by_hand = canvas_edit::Command::Add {
        spore: Box::new(crate::builtin::candidate_spore(
            &crate::registry::shipped().into_iter().find(|c| c.id == "event:hand").unwrap(),
            "by-hand-2",
            &id,
        )),
        at: Point { x: 0.0, y: 0.0 },
        join: None,
    };
    assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &by_hand).unwrap());
    assert!(
        story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Connect {
            from: sp::End { spore: "by-hand-2".into(), port: "events".into() },
            to: sp::End { spore: "render".into(), port: "start".into() },
        }).unwrap()
    );
    let stored = story::canvas_doc(&doc, &id).unwrap().unwrap();
    assert_eq!(stored.version, 4);
    let wire = stored.threads.iter().find(|t| t.from.spore == "by-hand-2").unwrap().id.clone();
    assert_eq!(
        story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Reconnect {
            thread: wire.clone(),
            to: sp::End { spore: "render".into(), port: "scene".into() },
        }),
        Err("This outlet carries event. The inlet takes scene.".into())
    );
    // Removing a spore leaves its wires as broken wires, warned on the projected canvas (§types).
    assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Remove {
        ids: vec!["render".into()],
    }).unwrap());
    let weave = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    assert!(weave.problems.iter().any(|p| p.at == "source" && p.severity == sp::Severity::Warning));
    assert!(weave.threads.iter().any(|t| t.to.spore == "render"));

    // The slot's required output is not removable; a cut of a wire that is none changes nothing.
    assert_eq!(
        story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Remove {
            ids: vec!["output".into()],
        }),
        Err("The slot's output stays on the canvas.".into())
    );
    assert!(
        !story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Cut {
            thread: "wire-nothing".into(),
        }).unwrap()
    );

    // Another slot holding the clone as an instance keeps a place as its overwrite, the clone untouched; its own
    // weave change lands on a copy of its own.
    let mut other = doc.clone();
    other["scenes"][0]["representations"].as_array_mut().unwrap().push(serde_json::json!(
        { "kind": "video", "id": "second", "ref": id }
    ));
    let version = story::canvas_doc(&other, &id).unwrap().unwrap().version;
    assert!(story::canvas_edit(&mut other, chapter, "story-25", "second", &Command::Move {
        at: vec![("output".into(), Point { x: 9.0, y: 1.0 })],
    }).unwrap());
    assert_eq!(story::canvas_doc(&other, &id).unwrap().unwrap().version, version);
    let shared = story::canvas_doc(&other, &id).unwrap().unwrap();
    let cut = Command::Cut { thread: shared.threads[0].id.clone() };
    assert!(story::canvas_edit(&mut other, chapter, "story-25", "second", &cut).unwrap());
    assert_eq!(story::canvas_doc(&other, &id).unwrap().unwrap(), shared);
    let own = story::canvas(&other, "story-25", "second").unwrap().to_string();
    assert_ne!(own, id);
    assert_eq!(story::canvas_doc(&other, &own).unwrap().unwrap().threads.len(), shared.threads.len() - 1);
}

#[test]
fn a_library_source_spore_stores_on_a_slot_canvas_and_validates() {
    use crate::authoring::edit::Command;
    use crate::registry::{candidates, LibraryItem, Place, Sources};

    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    let canvas = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    let items = [LibraryItem { toon: "catpope".into(), item: "scene:nave".into(), label: "Nave".into() }];
    let sources = Sources { library: &items, ..Sources::default() };
    let place = Place::Slot { chapter, scene: "story-25", representation: "render" };
    let list = candidates(&sources, &place);
    let candidate = list.iter().find(|candidate| candidate.id == "library:catpope/scene:nave").unwrap();
    let source = crate::builtin::candidate_spore(candidate, "nave-listener", &canvas);
    let add = Command::Add { spore: Box::new(source), at: Point { x: 12.0, y: 4.0 }, join: None };
    assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &add).unwrap());

    let stored = story::canvas_doc(&doc, &canvas).unwrap().unwrap();
    let spore = stored.spores.iter().find(|spore| spore.id == "nave-listener").expect("the add stored the source");
    assert_eq!(spore.kind, protocol::spore_checks::LIBRARY_SOURCE);
    assert_eq!(spore.address, "library:catpope/scene:nave");
    assert_eq!((spore.family, spore.driver), (sp::Family::Event, sp::Driver::Server));
    assert!(protocol::spore_checks::interface_problems(spore).is_empty());
    let projected = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    assert!(projected.spores.iter().any(|spore| spore.id == "nave-listener"));
    assert!(!projected.problems.iter().any(|problem| problem.at == "nave-listener" && problem.severity == sp::Severity::Error),
        "the stored source validates: {:?}", projected.problems);
}

#[test]
fn an_event_spore_added_from_the_menu_plays_the_run_it_is_wired_to() {
    use crate::authoring::edit::Command;
    use protocol::spore_network::End;

    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();

    // Every event-spore kind the add menu offers lands on the canvas with its play outlet (#1151).
    let added = |kind: &str, at_x: f64| Command::Add {
        spore: Box::new(crate::builtin::candidate_spore(
            &crate::registry::shipped().into_iter().find(|c| c.id == kind).unwrap(),
            &kind.replace(':', "-"),
            &id,
        )),
        at: Point { x: at_x, y: 0.0 },
        join: None,
    };
    for (kind, x) in [("event:changed", 10.0), ("event:canvas:succeeded", 20.0)] {
        assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &added(kind, x)).unwrap());
        let weave = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
        let spore = weave.spores.iter().find(|s| s.id == kind.replace(':', "-")).unwrap();
        assert_eq!(crate::weave::event_outlet(spore).unwrap().id, "events", "{kind} carries its play");
        if kind == "event:changed" {
            assert!(spore.detail.as_deref().unwrap().contains("base's version"), "{kind} says what it listens to");
        }
        assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Connect {
            from: End { spore: kind.replace(':', "-"), port: "events".into() },
            to: End { spore: "render".into(), port: "start".into() },
        }).unwrap());
    }

    // The play on the wired event spores runs the canvas like the by-hand one does (the render
    // backend is still stubbed: the run finishes a failed, honestly marked version).
    for kind in ["event:changed", "event:canvas:succeeded"] {
        let fire = End { spore: kind.replace(':', "-"), port: "events".into() };
        assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    }
    let weave = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    let results = weave.spores.iter().filter(|s| s.id.starts_with("result.")).count();
    assert_eq!(results, 2, "each pressed event left its marked version on the canvas");
}

#[test]
fn an_event_fires_every_wire_leaving_it_by_hand() {
    use crate::authoring::edit::Command;
    use protocol::spore_network::End;

    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    let add_render = |doc: &mut serde_json::Value, name: &str, at: f64| {
        assert!(story::canvas_edit(doc, chapter, "story-25", "render", &Command::Add {
            spore: Box::new(crate::builtin::candidate_spore(
                &crate::registry::shipped().into_iter().find(|c| c.id == "render").unwrap(),
                name,
                &id,
            )),
            at: Point { x: at, y: 0.0 },
            join: None,
        }).unwrap());
    };
    let connect = |doc: &mut serde_json::Value, from: End, to: End| {
        assert!(story::canvas_edit(doc, chapter, "story-25", "render", &Command::Connect { from, to }).unwrap());
    };
    add_render(&mut doc, "render-two", 20.0);
    add_render(&mut doc, "unconnected", 30.0);
    connect(&mut doc,
        End { spore: crate::builtin::SOURCE.into(), port: "out".into() },
        End { spore: "render-two".into(), port: "scene".into() });
    connect(&mut doc,
        End { spore: crate::builtin::SOURCE.into(), port: "out".into() },
        End { spore: "unconnected".into(), port: "scene".into() });
    connect(&mut doc,
        End { spore: "by-hand".into(), port: "events".into() },
        End { spore: "render-two".into(), port: "start".into() });

    let fire = End { spore: "by-hand".into(), port: "events".into() };
    let refusals = story::by_hand::press(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }, None).unwrap();
    assert!(refusals.is_empty(), "fan-out is the event's rule, not a refusal: {refusals:?}");
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    let producers: Vec<&str> = stored.items().iter().map(|item| item.producer.as_str()).collect();
    assert_eq!(producers, ["render", "render-two"], "both wires leaving the event start, in weave order");
    assert!(!producers.contains(&"unconnected"), "a spore the event does not reach stays silent");
}

#[test]
fn a_chain_of_three_producers_runs_in_weave_order() {
    use protocol::spore_network::End;

    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    let mut canvas = story::canvas_doc(&doc, &id).unwrap().unwrap();
    let render = canvas.spores.iter().find(|spore| spore.id == "render").unwrap().clone();
    for name in ["render-two", "render-three"] {
        let mut spore = render.clone();
        spore.id = name.into();
        spore.kind = "chain".into();
        spore.label = name.into();
        spore.address = format!("{id}/{name}");
        // a chain test spore takes the picture the one before it makes (Render itself takes a scene)
        for item in spore.interface.iter_mut().flat_map(|interface| interface.items.iter_mut()).filter(|item| item.id == "scene") {
            item.signal = sp::Signal::Picture;
            item.kinds = Some(vec![sp::CarriedKind::Video]);
        }
        for port in spore.ports.iter_mut().filter(|port| port.id == "scene") {
            port.signal = sp::Signal::Picture;
        }
        canvas.spores.push(spore);
    }
    for (wire, from, to) in [
        ("chain-two", "render", "render-two"),
        ("chain-three", "render-two", "render-three"),
    ] {
        canvas.threads.push(sp::Thread {
            id: wire.into(),
            from: End { spore: from.into(), port: "out".into() },
            to: End { spore: to.into(), port: "scene".into() },
            signal: sp::Signal::Picture,
            label: None,
            home: None,
            crosses: None,
            count: None,
        });
    }
    // a direct wire to the last producer, ahead of the first one's wire, still runs after what feeds it
    canvas.threads.insert(0, sp::Thread {
        id: "start-three".into(),
        from: End { spore: "by-hand".into(), port: "events".into() },
        to: End { spore: "render-three".into(), port: "start".into() },
        signal: sp::Signal::Event,
        label: None,
        home: None,
        crosses: None,
        count: None,
    });
    crate::authoring::store(&mut doc, &canvas).unwrap();

    let fire = End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    let producers: Vec<&str> = stored.items().iter().map(|item| item.producer.as_str()).collect();
    assert_eq!(producers, ["render", "render-two", "render-three"], "the fired spore and the spores after it run as the weave goes");
}

#[test]
fn two_branches_of_one_event_meeting_at_one_spore_are_not_a_loop() {
    use protocol::spore_network::End;

    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    let mut canvas = story::canvas_doc(&doc, &id).unwrap().unwrap();
    let render = canvas.spores.iter().find(|spore| spore.id == "render").unwrap().clone();
    for name in ["left", "right", "meeting"] {
        let mut spore = render.clone();
        spore.id = name.into();
        spore.kind = "chain".into();
        spore.label = name.into();
        spore.address = format!("{id}/{name}");
        for item in spore.interface.iter_mut().flat_map(|interface| interface.items.iter_mut()).filter(|item| item.id == "scene") {
            item.signal = sp::Signal::Picture;
            item.kinds = Some(vec![sp::CarriedKind::Video]);
        }
        for port in spore.ports.iter_mut().filter(|port| port.id == "scene") {
            port.signal = sp::Signal::Picture;
        }
        canvas.spores.push(spore);
    }
    canvas.threads.retain(|thread| !(thread.from.spore == "by-hand" && thread.to.spore == "render"));
    let mut wire = |id: &str, from: &str, from_port: &str, to: &str, to_port: &str, signal: sp::Signal| {
        canvas.threads.push(sp::Thread {
            id: id.into(),
            from: End { spore: from.into(), port: from_port.into() },
            to: End { spore: to.into(), port: to_port.into() },
            signal,
            label: None,
            home: None,
            crosses: None,
            count: None,
        });
    };
    wire("feed-left", "render", "out", "left", "scene", sp::Signal::Picture);
    wire("feed-right", "render", "out", "right", "scene", sp::Signal::Picture);
    wire("meet-left", "left", "out", "meeting", "scene", sp::Signal::Picture);
    wire("meet-right", "right", "out", "meeting", "scene", sp::Signal::Picture);
    wire("start-left", "by-hand", "events", "left", "start", sp::Signal::Event);
    wire("start-right", "by-hand", "events", "right", "start", sp::Signal::Event);
    crate::authoring::store(&mut doc, &canvas).unwrap();

    let fire = End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    let producers: Vec<&str> = stored.items().iter().map(|item| item.producer.as_str()).collect();
    assert_eq!(producers, ["left", "right", "meeting"], "the branches meet once, not as a loop");
    assert!(stored.event_stops().is_empty(), "no end is stopped: {:?}", stored.event_stops());
}

#[test]
fn a_delivered_event_fires_every_wire_leaving_its_listener() {
    use crate::authoring::edit::Command;
    use protocol::spore_network::End;

    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Add {
        spore: Box::new(crate::builtin::candidate_spore(
            &crate::registry::shipped().into_iter().find(|c| c.id == "event:canvas:refused").unwrap(),
            "on-refused",
            &id,
        )),
        at: Point { x: 10.0, y: 0.0 },
        join: None,
    }).unwrap());
    for (name, at) in [("render-two", 20.0), ("render-three", 30.0)] {
        assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Add {
            spore: Box::new(crate::builtin::candidate_spore(
                &crate::registry::shipped().into_iter().find(|c| c.id == "render").unwrap(),
                name,
                &id,
            )),
            at: Point { x: at, y: 0.0 },
            join: None,
        }).unwrap());
    }
    let mut connect = |from: End, to: End| {
        story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Connect { from, to }).unwrap()
    };
    for target in ["render-two", "render-three"] {
        assert!(connect(
            End { spore: crate::builtin::SOURCE.into(), port: "out".into() },
            End { spore: target.into(), port: "scene".into() }));
    }
    // the first play's own render is on the trail now; the fan-out uses two ends it has not fired
    for target in ["render-two", "render-three"] {
        assert!(connect(
            End { spore: "on-refused".into(), port: "events".into() },
            End { spore: target.into(), port: "start".into() }));
    }

    let fire = End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: f64::NAN, y: 0.0 }).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    let producers: Vec<&str> = stored.items().iter().map(|item| item.producer.as_str()).collect();
    assert_eq!(producers, ["render-two", "render-three"], "the delivered refusal starts both wired producers");
}

#[test]
fn a_slot_with_an_unshipped_canvas_shows_its_warning_and_its_results() {
    let chapter = "chapter:catpope:3";
    let doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "canon": "video-slot",
            "representations": [
                { "kind": "video", "id": "video-slot", "ref": "generator:luma-image" }
            ]
        }]
    });
    let weave = story::project(&doc, chapter, "story-25", "video-slot", "video-slot").unwrap();
    assert!(weave.spores.is_empty());
    assert_eq!(weave.problems.len(), 1);
    assert!(weave.problems[0].text.contains("generator:luma-image"));
    assert!(weave.problems[0].severity == sp::Severity::Warning);
}

#[test]
fn a_pick_writes_made_by_and_seen_into_the_slots_based() {
    let chapter = "chapter:catpope:3";
    let level = story::level("story-25", "render");
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });

    // Two passed takes of one run; the pick spore's default takes the latest.
    let mut own = Results::new(format!("story:{chapter}/{level}"));
    run(
        &mut own,
        vec![Take::Passed(artifact("first")), Take::Passed(artifact("second"))],
        &PickSpore::default(),
    );
    let (first, second) = (own.items()[0].id, own.items()[1].id);
    doc["spore_results"][&level] = serde_json::json!(serde_json::to_string(&own).unwrap());

    // A pick by hand lands in the slot's `based`: made by the canvas at its version, the run, the
    // take; `seen` restarts the review at the base's version the run used.
    let mut weave = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    let pick_first = edit::command(&weave, &canvas::key(first), &[], "result_pick").unwrap();
    assert!(story::edit(&mut doc, chapter, "story-25", "render", pick_first).unwrap());
    let based = &doc["scenes"][0]["representations"][1]["based"];
    assert_eq!(based["made_by"]["canvas"], "generator:walk");
    assert_eq!(based["made_by"]["version"], 5);
    assert_eq!(based["made_by"]["run"], 1);
    assert_eq!(based["made_by"]["take"], 1);
    assert_eq!(based["made_by"]["from"], 6);
    assert_eq!(based["seen"], 6, "the pick restarts the review at the run's base version");

    // A newer unpicked version waits for review; a slot without `based` or results shows no mark.
    let review = story::review(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(review, story::Review {
        base: Some("blocking".into()),
        seen: Some(6),
        made_from: Some(6),
        waiting: true,
        orphaned: false,
    });

    // Picking the newest take moves the record again and leaves nothing waiting.
    weave = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    let pick_back = edit::command(&weave, &canvas::key(second), &[], "result_pick").unwrap();
    assert!(story::edit(&mut doc, chapter, "story-25", "render", pick_back).unwrap());
    let based = &doc["scenes"][0]["representations"][1]["based"];
    assert_eq!(based["made_by"]["take"], 2);
    assert!(!story::review(&doc, chapter, "story-25", "render").unwrap().unwrap().waiting);
    assert!(story::review(&doc, chapter, "story-25", "blocking").unwrap().is_none());
}

#[test]
fn keep_advances_the_review_and_a_deleted_take_orphans_the_based() {
    let chapter = "chapter:catpope:3";
    let level = story::level("story-25", "render");
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    let mut own = Results::new(format!("story:{chapter}/{level}"));
    run(
        &mut own,
        vec![Take::Passed(artifact("first")), Take::Passed(artifact("second"))],
        &PickSpore::default(),
    );
    let held = own.items()[0].id;
    doc["spore_results"][&level] = serde_json::json!(serde_json::to_string(&own).unwrap());
    let weave = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    let pick = edit::command(&weave, &canvas::key(held), &[], "result_pick").unwrap();
    assert!(story::edit(&mut doc, chapter, "story-25", "render", pick).unwrap());
    assert_eq!(doc["scenes"][0]["representations"][1]["based"]["seen"], 6);

    // Keep moves `seen` up to the base's current version; `made_by.from` stays the run's fact.
    assert!(story::keep(&mut doc, "story-25", "render", 9).unwrap());
    let based = &doc["scenes"][0]["representations"][1]["based"];
    assert_eq!(based["seen"], 9);
    assert_eq!(based["made_by"]["from"], 6);
    // A Keep at or below the review changes nothing; a slot without `based` has nothing to keep.
    assert!(!story::keep(&mut doc, "story-25", "render", 9).unwrap());
    assert!(!story::keep(&mut doc, "story-25", "render", 4).unwrap());
    assert!(!story::keep(&mut doc, "story-25", "blocking", 9).unwrap());
    assert!(story::keep(&mut doc, "story-25", "missing", 9).is_err());

    // Deleting the held take clears the pick and leaves `made_by` stale: the slot's review is
    // orphaned – the made version is gone – and the record stays visible.
    let weave = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    let delete = edit::command(&weave, &canvas::key(held), &[], "result_delete").unwrap();
    assert!(story::edit(&mut doc, chapter, "story-25", "render", delete).unwrap());
    let review = story::review(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert!(review.orphaned);
    assert_eq!(review.seen, Some(9));
    assert_eq!(review.made_from, Some(6));
    let based = &doc["scenes"][0]["representations"][1]["based"];
    assert_eq!(based["made_by"]["run"], 1);
    assert_eq!(based["made_by"]["take"], 1);

    // Run again is the event spore's play once more: another run lands a fresh failed version.
    let fire = sp::End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(stored.items().len(), 2);
    assert_eq!(stored.items()[1].id.run, 2);
    assert_eq!(stored.items()[1].made_by.from, 9);
    // The new take is still unpicked, so `made_by` keeps naming the gone one – still orphaned,
    // with a new version waiting for review.
    let review = story::review(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert!(review.orphaned);
    assert!(review.waiting);
}

#[test]
fn weave_for_slot_stores_a_new_canvas_and_points_the_slot_at_it() {
    use crate::authoring::Use;

    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "canon": "blocking",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "video:cat/clip.mp4",
                  "based": { "on": "blocking", "seen": 6 } },
                { "kind": "still", "id": "frame", "ref": "image:cat/frame.png" },
                { "kind": "script", "id": "script" }
            ]
        }]
    });

    // A video slot based on a scene starts as the default (U11b): the built-in Render placed and
    // wired, the source woven in for the projection to inject, the output locked to the slot.
    let id = story::weave_for_slot(&mut doc, chapter, "story-25", "render")
        .unwrap()
        .unwrap();
    assert_eq!(id, "generator:render-2", "the shipped generator:render is taken");
    assert_eq!(doc["scenes"][0]["representations"][1]["ref"], serde_json::json!(id));
    let stored = story::canvas_doc(&doc, &id).unwrap().unwrap();
    assert_eq!(stored.name, "render");
    assert_eq!(stored.home, "story:chapter:catpope:3/story-25/render");
    assert_eq!(stored.version, 1);
    assert!(stored.clone_of.is_none());
    assert!(stored.spores.iter().all(|spore| spore.id != "source"));
    let weave = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    let ends = |from: &str, to: &str| {
        weave.threads.iter().any(|t| t.from.spore == from && t.to.spore == to)
    };
    assert!(ends("by-hand", "render") && ends("source", "render") && ends("render", "pick") && ends("pick", "output"));
    assert_eq!(
        story::canvas_use(&doc, chapter, "story-25", "render").unwrap(),
        Some(Use::Home),
        "a woven canvas's home is its slot: it may change the weave"
    );

    // A still slot weaves the minimal canvas: the event, the pick, the output – no Render.
    let still = story::weave_for_slot(&mut doc, chapter, "story-25", "frame")
        .unwrap()
        .unwrap();
    let stored = story::canvas_doc(&doc, &still).unwrap().unwrap();
    assert!(stored.spores.iter().any(|s| s.id == "by-hand" && s.id == "pick" || s.id == "output"));
    assert!(!stored.spores.iter().any(|s| s.id == "render"));
    assert_eq!(
        story::canvas_output(&doc, &still).unwrap().as_deref(),
        Some("still")
    );
    assert_eq!(story::canvas_output(&doc, "generator:render").unwrap().as_deref(), Some("video"));

    // Refusals: a slot that takes no canvas, a slot that is none, a slice of a slot that is no webtoon.
    assert!(story::weave_for_slot(&mut doc, chapter, "story-25", "script").is_err());
    assert!(story::weave_for_slot(&mut doc, chapter, "story-25", "missing").is_err());
    assert!(story::weave_for_slot(&mut doc, chapter, "story-25", "frame/slices/0/image").is_err());
    assert_eq!(story::canvas_output(&doc, "generator:nothing"), Err("generator:nothing is no canvas.".into()));
}

#[test]
fn weave_for_slot_covers_a_webtoon_slices_picture() {
    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "canon": "blocking",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "webtoon", "id": "pages", "based": { "on": "blocking", "seen": 6 },
                  "slices": [ { "image": "image:cat/p1.png" }, { "image": "image:cat/p2.png" } ] }
            ]
        }]
    });

    // A slice's "Weave": the stored canvas's output is locked to a still; the slice's `image` names it.
    let id = story::weave_for_slot(&mut doc, chapter, "story-25", "pages/slices/1/image")
        .unwrap()
        .unwrap();
    assert_eq!(doc["scenes"][0]["representations"][1]["slices"][1]["image"], serde_json::json!(id));
    let stored = story::canvas_doc(&doc, &id).unwrap().unwrap();
    assert_eq!(stored.home, "story:chapter:catpope:3/story-25/pages/slices/1/image");
    assert_eq!(story::canvas_output(&doc, &id).unwrap().as_deref(), Some("still"));
    assert_eq!(story::canvas(&doc, "story-25", "pages/slices/1/image"), Some(id.as_str()));

    // The other slice is untouched; an instance and a clone point the slice at the canvas too.
    assert_eq!(doc["scenes"][0]["representations"][1]["slices"][0]["image"], serde_json::json!("image:cat/p1.png"));
    assert!(story::use_as_instance(&mut doc, "story-25", "pages/slices/0/image", &id).unwrap());
    assert!(!story::use_as_instance(&mut doc, "story-25", "pages/slices/0/image", &id).unwrap());
    let clone = story::clone_for_slot(&mut doc, chapter, "story-25", "pages/slices/0/image").unwrap().unwrap();
    assert_eq!(doc["scenes"][0]["representations"][1]["slices"][0]["image"], serde_json::json!(clone));
    assert_eq!(story::canvas_doc(&doc, &clone).unwrap().unwrap().home, "story:chapter:catpope:3/story-25/pages/slices/0/image");

    // Refusals: a slice that is none, a slice of a slot that is no webtoon.
    assert!(story::weave_for_slot(&mut doc, chapter, "story-25", "pages/slices/9/image").is_err());
    doc["scenes"][0]["representations"][1]["kind"] = serde_json::json!("still");
    assert_eq!(
        story::weave_for_slot(&mut doc, chapter, "story-25", "pages/slices/0/image"),
        Err("a slice's picture canvas belongs to a webtoon.".into())
    );
}

#[test]
fn an_orphan_stays_and_archives_or_deletes_on_demand() {
    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "canon": "blocking",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "video:cat/clip.mp4",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });

    // The slot's first canvas is repointed by the second weave: it becomes an orphan (§6: stays).
    let first = story::weave_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    let second = story::weave_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(story::orphans(&doc), vec![first.clone()]);
    assert!(story::canvas_doc(&doc, &first).unwrap().is_some(), "the orphan's document stays");

    // Archive puts it away and back; delete removes the document – each refused while used.
    assert!(story::archive_canvas(&mut doc, &first, true).unwrap());
    assert!(story::canvas_doc(&doc, &first).unwrap().unwrap().archived);
    assert!(!story::archive_canvas(&mut doc, &first, true).unwrap());
    assert!(story::archive_canvas(&mut doc, &first, false).unwrap());
    assert_eq!(
        story::archive_canvas(&mut doc, &second, true),
        Err("Only an orphan can be archived: a slot still uses this canvas.".into())
    );
    assert_eq!(
        story::delete_canvas(&mut doc, &second),
        Err("Only an orphan can be deleted: a slot still uses this canvas.".into())
    );
    assert!(story::delete_canvas(&mut doc, &first).unwrap());
    assert!(story::canvas_doc(&doc, &first).unwrap().is_none());
    assert_eq!(story::orphans(&doc), Vec::<String>::new());
}

#[test]
fn a_canvas_own_event_fires_the_here_start_spore_listening_to_it() {
    use crate::authoring::edit::Command;
    use protocol::spore_network::End;

    let chapter = "chapter:catpope:3";
    let base = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    let listen = |doc: &mut serde_json::Value, id: &str, kind: &str, at: f64| {
        let canvas = story::canvas_doc(doc, id).unwrap().unwrap();
        let listener = canvas.free_spore_id(kind);
        assert!(story::canvas_edit(doc, chapter, "story-25", "render", &Command::Add {
            spore: Box::new(crate::builtin::candidate_spore(
                &crate::registry::shipped().into_iter().find(|c| c.id == kind).unwrap(),
                &listener,
                id,
            )),
            at: Point { x: at, y: 0.0 },
            join: None,
        }).unwrap());
        listener
    };
    let wire = |doc: &mut serde_json::Value, from: &str, to: &str, port: &str| {
        story::canvas_edit(doc, chapter, "story-25", "render", &Command::Connect {
            from: End { spore: from.into(), port: "events".into() },
            to: End { spore: to.into(), port: port.into() },
        }).unwrap()
    };
    let fire = End { spore: "by-hand".into(), port: "events".into() };

    // A listener for an event the stub never produces stays silent: only the played run lands.
    let mut doc = base.clone();
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    let quiet = listen(&mut doc, &id, "event:canvas:succeeded", 10.0);
    assert!(wire(&mut doc, &quiet, "render", "start"));
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(stored.items().len(), 1, "canvas.succeeded was never produced: nothing delivered");

    // A wired pick inlet takes the event instead of a run: a failed run picks nothing, starts none.
    let mut doc = base.clone();
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    let picks = listen(&mut doc, &id, "event:canvas:failed", 10.0);
    assert!(wire(&mut doc, &picks, "pick", pick::EVENT));
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(stored.items().len(), 1, "the event reached the pick, not a producer");
    assert_eq!(stored.items()[0].producer, "render");

    // A run refused before it starts fires "refused", not "failed" (§7): its listener runs.
    let mut doc = base.clone();
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    let refused = listen(&mut doc, &id, "event:canvas:refused", 10.0);
    let canvas = story::canvas_doc(&doc, &id).unwrap().unwrap();
    let second = canvas.free_spore_id("Render");
    assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Add {
        spore: Box::new(crate::builtin::candidate_spore(
            &crate::registry::shipped().into_iter().find(|c| c.id == "render").unwrap(),
            &second,
            &id,
        )),
        at: Point { x: 20.0, y: 0.0 },
        join: None,
    }).unwrap());
    assert!(wire(&mut doc, &refused, &second, "start"));
    // the second Render's scene inlet is required (#1178): the slot's source feeds it, as it feeds the first
    assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Connect {
        from: End { spore: crate::builtin::SOURCE.into(), port: "out".into() },
        to: End { spore: second.clone(), port: "scene".into() },
    }).unwrap());
    // an invalid anchor refuses the start; the delivered "refused" runs the second producer
    let bad = Point { x: f64::NAN, y: 0.0 };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, bad).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(stored.items().len(), 1, "the refused run left no take; the listener's run did");
    assert_eq!(stored.items()[0].producer, second);
    assert!(matches!(&stored.items()[0].take, Take::Failed(_)), "the delivered run fails honestly too");
}

#[test]
fn a_canvas_event_loop_stops_at_the_trail() {
    use crate::authoring::edit::Command;
    use protocol::spore_network::End;

    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ]
        }]
    });
    let id = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Add {
        spore: Box::new(crate::builtin::candidate_spore(
            &crate::registry::shipped().into_iter().find(|c| c.id == "event:canvas:failed").unwrap(),
            "on-failed",
            &id,
        )),
        at: Point { x: 10.0, y: 0.0 },
        join: None,
    }).unwrap());
    // the stub always fails: a listener on canvas.failed would rerun it – the trail stops the loop
    assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Connect {
        from: End { spore: "on-failed".into(), port: "events".into() },
        to: End { spore: "render".into(), port: "start".into() },
    }).unwrap());
    let fire = End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(stored.items().len(), 1, "the play's run fires once; the rerun is the loop the trail stops");
    assert_eq!(
        stored.event_stops().iter().map(|stop| stop.text.as_str()).collect::<Vec<_>>(),
        ["stopped, this would run render again: render > render"]
    );
    let projected = story::project(&doc, chapter, "story-25", "render", "render").unwrap();
    assert!(projected.problems.iter().any(|problem| {
        problem.at == "render" && problem.text == "stopped, this would run render again: render > render"
    }), "the canvas shows the stopped sentence");
}

/// A chapter of two canvas uses (#1151 u3): `story-25/render` publishes, `story-26/render` listens –
/// each on a clone of its own, so both weaves may change.
pub(super) fn two_uses(chapter: &str) -> (serde_json::Value, String, String) {
    let mut doc = serde_json::json!({
        "scenes": [
            { "id": "story-25", "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking", "seen": 6 } }
            ] },
            { "id": "story-26", "representations": [
                { "kind": "scene", "id": "blocking-26", "ref": "scene:blocking-26" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking-26", "seen": 2 } }
            ] }
        ]
    });
    let first = story::clone_for_slot(&mut doc, chapter, "story-25", "render").unwrap().unwrap();
    let second = story::clone_for_slot(&mut doc, chapter, "story-26", "render").unwrap().unwrap();
    (doc, first, second)
}

#[test]
fn the_chapter_scope_browses_the_other_canvases_events_with_their_addresses() {
    use crate::menu::{add_rows, Access};
    use protocol::spore_text::Language;

    let chapter = "chapter:catpope:3";
    let (doc, _, second) = two_uses(chapter);
    let candidates = on_story_26(&doc, chapter, &|_| Vec::new());
    let offered = addressed(&candidates);
    assert_eq!(offered.len(), protocol::canvas_events::ALL.len(), "the other use's own events, not this one's");
    assert!(offered.iter().all(|c| c.id.starts_with("event:address:story:chapter:catpope:3/story-25/render#canvas.")));
    let weave = story::project(&doc, chapter, "story-26", "render", "render").unwrap();
    let list = add_rows(&weave, None, &candidates, Language::English, &Access::default()).unwrap();
    let rows: Vec<_> = list.rows.iter().filter(|row| row.group == crate::menu::Group::Fits && row.addition.spore_kind.starts_with(crate::builtin::ADDRESSED)).collect();
    assert_eq!(rows.len(), 5);
    assert!(rows.iter().all(|row| row.reason.is_none()), "the other canvases' events are plain rows, listed and added like any other");
    assert!(rows.iter().any(|row| row.label == "story-25/render \u{2014} canvas.failed"));
    // the instantiated spore keeps the stored address and is an addressed event spore
    let failed = offered.iter().find(|c| c.id.ends_with("#canvas.failed")).unwrap();
    let spore = crate::builtin::candidate_spore(failed, "on-25-failed", &second);
    assert_eq!(spore.kind, "event:address");
    assert_eq!(spore.address, story::listen_address(chapter, "story-25", "render", "canvas.failed"));
    assert!(crate::weave::event_outlet(&spore).is_some(), "it carries its play");
}

#[test]
fn an_addressed_listener_on_another_canvas_runs_when_the_publisher_runs() {
    use crate::authoring::edit::Command;
    use protocol::spore_network::End;

    let chapter = "chapter:catpope:3";
    let (mut doc, _, second) = two_uses(chapter);
    let candidates = on_story_26(&doc, chapter, &|_| Vec::new());
    let failed = addressed(&candidates)
        .into_iter()
        .find(|c| c.id.ends_with("#canvas.failed"))
        .unwrap();
    assert!(story::canvas_edit(&mut doc, chapter, "story-26", "render", &Command::Add {
        spore: Box::new(crate::builtin::candidate_spore(failed, "on-25-failed", &second)),
        at: Point { x: 10.0, y: 0.0 },
        join: None,
    }).unwrap());
    assert!(story::canvas_edit(&mut doc, chapter, "story-26", "render", &Command::Connect {
        from: End { spore: "on-25-failed".into(), port: "events".into() },
        to: End { spore: "render".into(), port: "start".into() },
    }).unwrap());
    let fire = End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    let publisher = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(publisher.items().len(), 1);
    let listener = story::results(&doc, chapter, "story-26", "render").unwrap().unwrap();
    assert_eq!(listener.items().len(), 1, "story-25's canvas.failed ran story-26's render");
    assert_eq!(listener.owner(), "story:chapter:catpope:3/story-26/render");
    assert_eq!(listener.items()[0].made_by.from, 2, "made from the listener's own base");

    // the listener's own run publishes on story-26: nothing listens to that, the publisher stays put
    assert!(story::run(&mut doc, chapter, "story-26", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    assert_eq!(story::results(&doc, chapter, "story-25", "render").unwrap().unwrap().items().len(), 1);
}

#[test]
fn a_cross_canvas_loop_stops_at_the_trail() {
    use crate::authoring::edit::Command;
    use protocol::spore_network::End;

    let chapter = "chapter:catpope:3";
    let (mut doc, first, second) = two_uses(chapter);
    // each use would rerun on the other's failure: the trail ends the ping-pong where it closes
    for (scene, other, canvas) in [("story-25", "story-26", &first), ("story-26", "story-25", &second)] {
        let candidate = crate::builtin::address_candidate(
            &story::listen_address(chapter, other, "render", "canvas.failed"),
            "other failed",
        );
        assert!(story::canvas_edit(&mut doc, chapter, scene, "render", &Command::Add {
            spore: Box::new(crate::builtin::candidate_spore(&candidate, "on-other", canvas)),
            at: Point { x: 10.0, y: 0.0 },
            join: None,
        }).unwrap());
        assert!(story::canvas_edit(&mut doc, chapter, scene, "render", &Command::Connect {
            from: End { spore: "on-other".into(), port: "events".into() },
            to: End { spore: "render".into(), port: "start".into() },
        }).unwrap());
    }
    let fire = End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    let count = |scene| story::results(&doc, chapter, scene, "render").unwrap().unwrap().items().len();
    assert_eq!(count("story-25") + count("story-26"), 2, "the play's run and the other canvas's first answer");
    assert_eq!((count("story-25"), count("story-26")), (1, 1));
    let first = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert!(first.event_stops().iter().any(|stop| stop.text == "stopped, this would run render again: render > render > render"));
}

#[test]
fn a_base_draft_version_bump_fires_the_changed_listener_once() {
    use crate::authoring::edit::Command;
    use protocol::spore_network::End;

    let chapter = "chapter:catpope:3";
    let (mut doc, first, _) = two_uses(chapter);
    let changed = crate::registry::shipped().into_iter().find(|c| c.id == "event:changed").unwrap();
    let version = |at: u32| move |address: &str| (address == "scene:blocking").then_some(at);

    // no listener wired: a bump is nobody's business, the document stays
    assert!(story::changes_due(&doc, chapter, version(9)).unwrap().is_empty());
    assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Add {
        spore: Box::new(crate::builtin::candidate_spore(&changed, "on-change", &first)),
        at: Point { x: 10.0, y: 0.0 },
        join: None,
    }).unwrap());
    assert!(!story::changed(&mut doc, chapter, version(9)).unwrap(), "an unwired listener hears nothing");
    assert!(story::canvas_edit(&mut doc, chapter, "story-25", "render", &Command::Connect {
        from: End { spore: "on-change".into(), port: "events".into() },
        to: End { spore: "render".into(), port: "start".into() },
    }).unwrap());

    // the base at its reviewed version (seen 6): nothing to hear
    assert!(!story::changed(&mut doc, chapter, version(6)).unwrap());
    // the base's draft moves to v9: the listener reruns from v9, once
    assert_eq!(
        story::changes_due(&doc, chapter, version(9)).unwrap(),
        vec![("story-25".to_string(), "render".to_string(), 9)]
    );
    assert!(story::changed(&mut doc, chapter, version(9)).unwrap());
    let stored = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(stored.items().len(), 1);
    assert_eq!(stored.items()[0].made_by.from, 9, "the rerun is made from the bumped version");
    assert_eq!(stored.heard(), Some(9));
    assert!(!story::changed(&mut doc, chapter, version(9)).unwrap(), "heard once");
    // the other use's base did not move
    assert!(story::results(&doc, chapter, "story-26", "render").unwrap().is_none());
    // the next bump fires again
    assert!(story::changed(&mut doc, chapter, version(10)).unwrap());
    assert_eq!(story::results(&doc, chapter, "story-25", "render").unwrap().unwrap().items().len(), 2);
}

#[test]
fn outside_switches_are_per_instance_reset_on_pick_and_off_on_a_clone() {
    use crate::authoring::{self, edit::Command};
    use protocol::spore_network::End;
    let chapter = "chapter:catpope:3";
    let (mut doc, first, second) = two_uses(chapter);
    let candidate = crate::builtin::address_candidate(
        &story::listen_address(chapter, "story-25", "render", "canvas.failed"), "Other canvas failed");
    story::canvas_edit(&mut doc, chapter, "story-26", "render", &Command::Add {
        spore: Box::new(crate::builtin::candidate_spore(&candidate, "outside", &second)),
        at: Point { x: 10.0, y: 0.0 }, join: None,
    }).unwrap();
    story::canvas_edit(&mut doc, chapter, "story-26", "render", &Command::Connect {
        from: End { spore: "outside".into(), port: "events".into() },
        to: End { spore: "render".into(), port: "start".into() },
    }).unwrap();
    // A Library canvas is shared by both slots, neither owns its weave.
    let mut shared = authoring::read(&doc, &second).unwrap().unwrap();
    shared.home = authoring::LIBRARY.into();
    authoring::store(&mut doc, &shared).unwrap();
    story::use_as_instance(&mut doc, "story-25", "render", &second).unwrap();
    let outside = shared.spores.iter().find(|s| s.id == "outside").unwrap();
    assert!(!story::listener_on(&doc, chapter, "story-25", "render", outside).unwrap());
    assert!(!story::listener_on(&doc, chapter, "story-26", "render", outside).unwrap());
    story::switch_listener(&mut doc, chapter, "story-26", "render", "outside").unwrap();
    assert!(story::listener_on(&doc, chapter, "story-26", "render", outside).unwrap());
    assert!(!story::listener_on(&doc, chapter, "story-25", "render", outside).unwrap());
    assert_eq!(authoring::read(&doc, &second).unwrap().unwrap(), shared);
    let fire = End { spore: "by-hand".into(), port: "events".into() };
    story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap();
    assert_eq!(story::results(&doc, chapter, "story-26", "render").unwrap().unwrap().items().len(), 1);
    story::switch_listener(&mut doc, chapter, "story-26", "render", "outside").unwrap();
    story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap();
    assert_eq!(story::results(&doc, chapter, "story-26", "render").unwrap().unwrap().items().len(), 1, "off means no delivery");
    story::switch_listener(&mut doc, chapter, "story-26", "render", "outside").unwrap();
    // A fresh pick discards outside consent but preserves the slot's takes.
    story::use_as_instance(&mut doc, "story-26", "render", &first).unwrap();
    story::use_as_instance(&mut doc, "story-26", "render", &second).unwrap();
    assert!(!story::listener_on(&doc, chapter, "story-26", "render", outside).unwrap());
    assert_eq!(story::results(&doc, chapter, "story-26", "render").unwrap().unwrap().items().len(), 1);
    story::switch_listener(&mut doc, chapter, "story-26", "render", "outside").unwrap();
    let clone = story::clone_for_slot(&mut doc, chapter, "story-26", "render").unwrap().unwrap();
    let cloned = authoring::read(&doc, &clone).unwrap().unwrap();
    let outside = cloned.spores.iter().find(|s| s.id == "outside").unwrap();
    assert!(!story::listener_on(&doc, chapter, "story-26", "render", outside).unwrap());
    story::switch_listener(&mut doc, chapter, "story-26", "render", "outside").unwrap();
    assert!(story::listener_on(&doc, chapter, "story-26", "render", outside).unwrap());
    let stored = authoring::read(&doc, &clone).unwrap().unwrap();
    assert!(stored.listeners_off.is_empty(), "the clone's own spore stores its switch");
    let restored: serde_json::Value = serde_json::from_str(&doc.to_string()).unwrap();
    assert!(story::listener_on(&restored, chapter, "story-26", "render", outside).unwrap());
    assert!(story::switch_listener(&mut doc, chapter, "story-26", "render", "by-hand").is_err());
}

#[test]
fn a_far_listener_is_unreachable_even_when_switched_on() {
    use crate::authoring::edit::Command;
    let chapter = "chapter:catpope:3";
    let (mut doc, _, canvas) = two_uses(chapter);
    let candidate = crate::builtin::address_candidate(
        &story::listen_address("chapter:another-toon:1", "story-25", "render", "canvas.failed"), "Far failed");
    story::canvas_edit(&mut doc, chapter, "story-26", "render", &Command::Add {
        spore: Box::new(crate::builtin::candidate_spore(&candidate, "far", &canvas)),
        at: Point { x: 10.0, y: 0.0 }, join: None,
    }).unwrap();
    for _ in 0..2 {
        let weave = story::project(&doc, chapter, "story-26", "render", "Render").unwrap();
        let far = weave.spores.iter().find(|spore| spore.id == "far").unwrap();
        assert!(far.detail.as_deref().unwrap().contains("source unreachable"));
        story::switch_listener(&mut doc, chapter, "story-26", "render", "far").unwrap();
    }
}

/// the add list on story-26's render, with the chapter open
fn on_story_26(doc: &serde_json::Value, chapter: &str, targets: &dyn Fn(&str) -> Vec<String>) -> Vec<protocol::spore_checks::Candidate> {
    use crate::registry::{candidates, Chapter, Place, Sources};
    let sources = Sources { chapter: Some(Chapter { doc, address: chapter, targets }), rig: None, library: &[], far: &[], scenes: &[] };
    candidates(&sources, &Place::Slot { chapter, scene: "story-26", representation: "render" })
}

/// the addressed events relevant there
fn addressed(candidates: &[protocol::spore_checks::Candidate]) -> Vec<&protocol::spore_checks::Candidate> {
    use protocol::spore_checks::Relevance;
    candidates.iter().filter(|c| c.relevance == Relevance::Here && c.id.starts_with(crate::builtin::ADDRESSED)).collect()
}

#[test]
fn chapter_scope_includes_webtoon_slice_picture_canvases() {
    let chapter = "chapter:catpope:3";
    let (mut doc, _, _) = two_uses(chapter);
    doc["scenes"][0]["representations"].as_array_mut().unwrap().push(serde_json::json!({
        "id": "comic", "kind": "webtoon", "slices": [
            { "image": "generator:render" }, { "image": "asset:plain.webp" }
        ]
    }));
    let candidates = on_story_26(&doc, chapter, &|_| Vec::new());
    let events = addressed(&candidates);
    assert_eq!(events.len(), 10);
    assert_eq!(events.iter().filter(|event| event.id.contains("/comic/slices/0/image#")).count(), 5);
    assert!(!events.iter().any(|event| event.id.contains("/slices/1/")));
}

/// The printed poster of the XR fixture (#1136): `catpope` and `other` are enabled targets,
/// `disabled` is not.
fn poster_scene() -> deck_space::scene_document::SceneDocument {
    deck_space::scene_document::SceneDocument::parse_json(include_str!("../../../headless/documents/poster-targets.json")).unwrap()
}

/// A chapter showing the poster (#1140): `poster/wall` is the deck scene `poster-wall`, `poster/overlay`
/// a canvas use on a clone of its own (so its weave may change); `story-26` shows another scene.
fn poster_chapter(chapter: &str) -> (serde_json::Value, String) {
    let mut doc = serde_json::json!({
        "scenes": [
            { "id": "poster", "representations": [
                { "kind": "scene", "id": "wall", "ref": "scene:poster-wall" },
                { "kind": "video", "id": "overlay", "ref": "generator:render",
                  "based": { "on": "wall", "seen": 1 } }
            ] },
            { "id": "story-26", "representations": [
                { "kind": "scene", "id": "blocking-26", "ref": "scene:blocking-26" },
                { "kind": "video", "id": "render", "ref": "generator:render",
                  "based": { "on": "blocking-26", "seen": 2 } }
            ] }
        ]
    });
    let overlay = story::clone_for_slot(&mut doc, chapter, "poster", "overlay").unwrap().unwrap();
    (doc, overlay)
}

/// One addressed listener added to the use's own canvas and wired to its producer's start.
fn wire_listener(doc: &mut serde_json::Value, chapter: &str, (scene, rep, canvas): (&str, &str, &str), address: &str, id: &str, connect: bool) {
    use crate::authoring::edit::Command;
    use protocol::spore_network::End;
    let candidate = crate::builtin::address_candidate(address, id);
    assert!(story::canvas_edit(doc, chapter, scene, rep, &Command::Add {
        spore: Box::new(crate::builtin::candidate_spore(&candidate, id, canvas)),
        at: Point { x: 10.0, y: 0.0 },
        join: None,
    }).unwrap());
    if connect {
        assert!(story::canvas_edit(doc, chapter, scene, rep, &Command::Connect {
            from: End { spore: id.into(), port: "events".into() },
            to: End { spore: "render".into(), port: "start".into() },
        }).unwrap());
    }
}

#[test]
fn the_chapter_scope_offers_a_scenes_targets_found_lost_and_tap() {
    use crate::menu::{add_rows, Access};
    use protocol::spore_text::Language;

    let chapter = "chapter:catpope:3";
    let (doc, overlay) = poster_chapter(chapter);
    let scene = poster_scene();
    let targets_of = |id: &str| if id == "poster-wall" { story::scene_targets(&scene) } else { Vec::new() };
    let offered = story::target_events(&doc, chapter, targets_of);
    assert_eq!(offered.len(), 6, "found, lost and tap of the two enabled targets; the disabled one is not offered");
    assert!(offered.iter().any(|c| c.id == "event:address:story:chapter:catpope:3/poster/wall/targets/catpope#target.found"));
    assert!(!offered.iter().any(|c| c.id.contains("/disabled#")));
    assert!(offered.iter().any(|c| c.label == "poster/wall \u{2014} catpope \u{2014} target.tap"));

    // the targets are rows beside the canvases' own events
    let mut candidates = crate::registry::shipped();
    candidates.extend(offered);
    let weave = story::project(&doc, chapter, "story-26", "render", "render").unwrap();
    let list = add_rows(&weave, None, &candidates, Language::English, &Access::default()).unwrap();
    let rows = list.rows.iter().filter(|row| row.group == crate::menu::Group::Fits && row.addition.spore_kind.starts_with(crate::builtin::ADDRESSED)).count();
    assert_eq!(rows, 6);

    // the made spore is an addressed event listener with its play, local to the chapter
    let found = candidates.iter().find(|c| c.id.ends_with("/catpope#target.found")).unwrap();
    let spore = crate::builtin::candidate_spore(found, "on-found", &overlay);
    assert_eq!(spore.kind, "event:address");
    assert_eq!(spore.address, story::target_address(chapter, "poster", "wall", "catpope", "target.found"));
    assert!(crate::weave::event_outlet(&spore).is_some());
    assert!(crate::menu::is_outside_event(&spore));
}

#[test]
fn a_targets_found_plays_the_weave_wired_to_it() {
    use deck_space::scene_targets::{TargetEvent, TargetEventKind, TargetHit, TargetInput, Tracking};

    let chapter = "chapter:catpope:3";
    let (mut doc, overlay) = poster_chapter(chapter);
    let address = story::target_address(chapter, "poster", "wall", "catpope", "target.found");
    wire_listener(&mut doc, chapter, ("poster", "overlay", &overlay), &address, "on-found", false);
    let found = TargetEvent { scene: "poster-wall".into(), target: "catpope".into(), kind: TargetEventKind::Found };
    assert!(!story::hear_target(&mut doc, chapter, &found).unwrap(), "an unwired listener plays nothing");
    let other = story::target_address(chapter, "poster", "wall", "catpope", "target.lost");
    wire_listener(&mut doc, chapter, ("poster", "overlay", &overlay), &other, "on-lost", false);
    {
        use crate::authoring::edit::Command;
        use protocol::spore_network::End;
        assert!(story::canvas_edit(&mut doc, chapter, "poster", "overlay", &Command::Connect {
            from: End { spore: "on-found".into(), port: "events".into() },
            to: End { spore: "render".into(), port: "start".into() },
        }).unwrap());
    }
    let count = |doc: &serde_json::Value| story::results(doc, chapter, "poster", "overlay").unwrap().map_or(0, |r| r.items().len());

    // the tracker's sightings, through the scene's own Tracking: found plays the weave once
    let scene = poster_scene();
    let mut tracking = Tracking::default();
    let mut feed = |doc: &mut serde_json::Value, input: TargetInput| {
        tracking.apply(&scene, input).map(|event| story::hear_target(doc, chapter, &event).unwrap())
    };
    assert_eq!(feed(&mut doc, TargetInput::Found { target: "catpope".into(), pose: None }), Some(true));
    assert_eq!(count(&doc), 1, "found ran the overlay's producer");
    let stored = story::results(&doc, chapter, "poster", "overlay").unwrap().unwrap();
    assert_eq!(stored.owner(), "story:chapter:catpope:3/poster/overlay");
    assert_eq!(stored.items()[0].made_by.from, 1, "made from the overlay's own base");
    // tap is another event, lost's listener is unwired; another target, a disabled one and a repeated
    // find stay silent
    assert_eq!(feed(&mut doc, TargetInput::Tap { hit: Some(TargetHit::Item("figure".into())) }), Some(false));
    assert_eq!(feed(&mut doc, TargetInput::Found { target: "catpope".into(), pose: None }), None);
    assert_eq!(feed(&mut doc, TargetInput::Found { target: "other".into(), pose: None }), Some(false));
    assert_eq!(feed(&mut doc, TargetInput::Found { target: "disabled".into(), pose: None }), None);
    assert_eq!(feed(&mut doc, TargetInput::Lost { target: "catpope".into() }), Some(false));
    assert_eq!(count(&doc), 1);
    // found again plays again
    assert_eq!(feed(&mut doc, TargetInput::Found { target: "catpope".into(), pose: None }), Some(true));
    assert_eq!(count(&doc), 2);

    // the same target id in another deck scene is another target
    let elsewhere = TargetEvent { scene: "another-poster".into(), ..found.clone() };
    assert!(!story::hear_target(&mut doc, chapter, &elsewhere).unwrap());
    // a listener switched off hears nothing
    story::switch_listener(&mut doc, chapter, "poster", "overlay", "on-found").unwrap();
    assert!(!story::hear_target(&mut doc, chapter, &found).unwrap());
    story::switch_listener(&mut doc, chapter, "poster", "overlay", "on-found").unwrap();
    assert!(story::hear_target(&mut doc, chapter, &found).unwrap());
    assert_eq!(count(&doc), 3);
}

#[test]
fn what_a_target_event_plays_is_delivered_on_to_the_chapters_listeners() {
    use deck_space::scene_targets::{TargetEvent, TargetEventKind};

    let chapter = "chapter:catpope:3";
    let (mut doc, overlay) = poster_chapter(chapter);
    let listener = story::clone_for_slot(&mut doc, chapter, "story-26", "render").unwrap().unwrap();
    let tap = story::target_address(chapter, "poster", "wall", "catpope", "target.tap");
    wire_listener(&mut doc, chapter, ("poster", "overlay", &overlay), &tap, "on-tap", true);
    let failed = story::listen_address(chapter, "poster", "overlay", "canvas.failed");
    wire_listener(&mut doc, chapter, ("story-26", "render", &listener), &failed, "on-overlay-failed", true);
    let event = TargetEvent { scene: "poster-wall".into(), target: "catpope".into(), kind: TargetEventKind::Tap };
    assert!(story::hear_target(&mut doc, chapter, &event).unwrap());
    let count = |scene, rep| story::results(&doc, chapter, scene, rep).unwrap().map_or(0, |r| r.items().len());
    assert_eq!(count("poster", "overlay"), 1, "the tap ran the overlay");
    assert_eq!(count("story-26", "render"), 1, "the overlay's canvas.failed ran story-26's render");
}

#[test]
fn a_master_with_wildcards_resolves_them_from_each_slot_and_refuses_to_run_without() {
    use crate::authoring::{self, LIBRARY};
    use crate::wildcard::Wildcard;

    // Two story scenes, each with its own canon and a video slot; both slots use one master.
    let chapter = "chapter:catpope:3";
    let mut doc = serde_json::json!({
        "scenes": [
            { "id": "story-25", "canon": "script",
              "representations": [
                  { "kind": "script", "id": "script", "ref": "season-script:catpope:1", "scene": 25 },
                  { "kind": "scene", "id": "blocking", "ref": "scene:blocking-25" },
                  { "kind": "video", "id": "render", "ref": "generator:render",
                    "based": { "on": "blocking", "seen": 6 } }
              ] },
            { "id": "story-26", "canon": "blocking",
              "representations": [
                  { "kind": "scene", "id": "blocking", "ref": "scene:blocking-26" },
                  { "kind": "video", "id": "film", "ref": "generator:render",
                    "based": { "on": "blocking", "seen": 2 } }
              ] }
        ]
    });

    // The master: the shipped canvas's weave kept in the Library with "this scene's canon" and
    // "this slot" on it, unresolved – one definition for every slot.
    // the master keeps the shipped Render's source wire: its scene inlet is a required input (#1178)
    let base = crate::builtin::Base { label: "blocking".into(), address: "scene:blocking".into(), kind: "scene".into() };
    let mut master = authoring::resolve(&doc, crate::builtin::RENDER, Some(&base), "output").unwrap();
    master.id = "generator:script-to-video".into();
    master.name = "Script to video".into();
    master.home = LIBRARY.into();
    let add = |kind: &str, id: &str| {
        let candidate = crate::registry::shipped().into_iter().find(|c| c.id == kind).unwrap();
        crate::builtin::candidate_spore(&candidate, id, "generator:script-to-video")
    };
    master.spores.push(add("wildcard:canon", "canon"));
    master.spores.push(add("wildcard:slot", "here"));
    assert_eq!(master.spores.iter().find(|s| s.id == "canon").unwrap().address, "this:canon");
    authoring::store(&mut doc, &master).unwrap();
    for (scene, slot) in [("story-25", "render"), ("story-26", "film")] {
        assert!(story::use_as_instance(&mut doc, scene, slot, &master.id).unwrap());
    }

    // Each instance resolves the same wildcards from its own slot.
    let address = |scene: &str, slot: &str, id: &str| {
        let weave = story::project(&doc, chapter, scene, slot, slot).unwrap();
        assert!(weave.problems.iter().all(|p| p.severity != sp::Severity::Error), "{:?}", weave.problems);
        weave.spores.into_iter().find(|s| s.id == id).unwrap().address
    };
    assert_eq!(address("story-25", "render", "canon"), "season-script:catpope:1");
    assert_eq!(address("story-26", "film", "canon"), "scene:blocking-26");
    assert_eq!(address("story-25", "render", "here"), "story:chapter:catpope:3/story-25/render");
    assert_eq!(address("story-26", "film", "here"), "story:chapter:catpope:3/story-26/film");
    // the master itself keeps them unresolved
    let stored = story::canvas_doc(&doc, &master.id).unwrap().unwrap();
    assert!(stored.spores.iter().any(|s| s.address == "this:canon"));

    // Resolved, the canvas runs in its slot (the stub's marked version lands).
    let fire = sp::End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(&mut doc, chapter, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    assert_eq!(story::results(&doc, chapter, "story-25", "render").unwrap().unwrap().items().len(), 1);

    // Opened with no slot, the master reports both wildcards unresolved and cannot run there.
    let open = stored.unresolved_without_slot();
    let mut kinds: Vec<Wildcard> = open.iter().map(|u| u.wildcard).collect();
    kinds.sort_by_key(|w| w.name());
    assert_eq!(kinds, vec![Wildcard::Canon, Wildcard::Slot]);

    // A slot whose context lacks what a wildcard points at refuses to run: "this shot" in a slot
    // that is for no shot stays unresolved, an error on the projected canvas, and the run is refused.
    let mut master = stored;
    master.spores.push(add("wildcard:shot", "shot"));
    authoring::store(&mut doc, &master).unwrap();
    let weave = story::project(&doc, chapter, "story-26", "film", "film").unwrap();
    assert!(weave.problems.iter().any(|p| p.at == "shot" && p.severity == sp::Severity::Error));
    assert!(weave.spores.iter().find(|s| s.id == "shot").unwrap().detail.as_deref().unwrap().starts_with("unresolved"));
    assert!(story::run(&mut doc, chapter, "story-26", "film", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    assert!(
        story::results(&doc, chapter, "story-26", "film").unwrap().is_none_or(|r| r.items().is_empty()),
        "an unresolved wildcard refuses the run: no version"
    );
}

#[test]
fn a_shots_picture_is_a_slot_like_every_other_and_moves_only_its_asset() {
    use crate::authoring::Use;
    use serde_json::Value;
    let chapter = "chapter:catpope:3";
    let shot = serde_json::json!({
        "id": "sb-25-2", "camera": "sb-25-2", "action": { "de": "PLF steigt aus." }, "view": "real",
        "prompt": { "en": "a valley" }, "light": { "azimuth": 10 }, "review": { "status": "ok" }, "note": "keep",
        "figures": [{ "cast": "plf" }], "format": "viewport", "aspect": "9:16", "status": "drawn"
    });
    let mut doc = serde_json::json!({
        "scenes": [{
            "id": "story-25",
            "canon": "blocking",
            "representations": [ { "kind": "scene", "id": "blocking", "ref": "scene:blocking" } ],
            "shots": [ { "id": "sb-25-1", "asset": "image:cat/one.png" }, shot ]
        }]
    });
    let slot = "shots/sb-25-2/asset";
    let others = |doc: &Value| {
        let mut rest = doc["scenes"][0]["shots"][1].as_object().unwrap().clone();
        rest.remove("asset");
        rest
    };
    let before = others(&doc);

    // Upload and Library: a file's address names the picture; only `asset` moves.
    assert!(story::use_file(&mut doc, "story-25", slot, "image:cat/two.png").unwrap());
    assert!(!story::use_file(&mut doc, "story-25", slot, "image:cat/two.png").unwrap());
    assert_eq!(doc["scenes"][0]["shots"][1]["asset"], "image:cat/two.png");
    assert_eq!(others(&doc), before);
    assert_eq!(story::canvas(&doc, "story-25", slot), None, "a plain file shows an empty level");
    assert!(story::use_file(&mut doc, "story-25", slot, "generator:render").is_err());
    assert!(story::use_file(&mut doc, "story-25", "blocking", "image:cat/two.png").is_err());
    assert!(story::use_file(&mut doc, "story-25", "shots/sb-25-9/asset", "image:cat/two.png").is_err());

    // Weave: a canvas whose output is a still, its home this slot, the shot's `asset` naming it.
    let id = story::weave_for_slot(&mut doc, chapter, "story-25", slot).unwrap().unwrap();
    assert_eq!(doc["scenes"][0]["shots"][1]["asset"], serde_json::json!(id));
    assert_eq!(others(&doc), before);
    let stored = story::canvas_doc(&doc, &id).unwrap().unwrap();
    assert_eq!(stored.home, "story:chapter:catpope:3/story-25/shots/sb-25-2/asset");
    assert_eq!(story::canvas_output(&doc, &id).unwrap().as_deref(), Some("still"));
    assert_eq!(story::canvas(&doc, "story-25", slot), Some(id.as_str()));
    assert_eq!(story::canvas_use(&doc, chapter, "story-25", slot).unwrap(), Some(Use::Home));
    assert!(!story::orphans(&doc).contains(&id), "a canvas a shot holds is in use");

    // An instance and a clone point the other shot's picture at a canvas the same way.
    assert!(story::use_as_instance(&mut doc, "story-25", "shots/sb-25-1/asset", &id).unwrap());
    assert_eq!(doc["scenes"][0]["shots"][0], serde_json::json!({ "id": "sb-25-1", "asset": id }));
    let clone = story::clone_for_slot(&mut doc, chapter, "story-25", "shots/sb-25-1/asset").unwrap().unwrap();
    assert_eq!(doc["scenes"][0]["shots"][0]["asset"], serde_json::json!(clone));
    assert_eq!(others(&doc), before, "no other key of the shot moved through any of it");

    // A file back on the slot: the canvas stays, an orphan (§6).
    assert!(story::use_file(&mut doc, "story-25", slot, "video:cat/clip.mp4").unwrap());
    assert!(story::orphans(&doc).contains(&id));
    assert!(story::weave_for_slot(&mut doc, chapter, "story-25", "shots/sb-25-9/asset").is_err());
}
