//! A show as a sequence (#1090): the containers' vectors' show case (deck/sequence/tests/containers.json), and the
//! conductor's GO landing where the sequence's next() says.
use deck_sequence::{vectors, To};
use deck_show::{parse, sequence::sequence, Conductor, Logged, Now, Origin};
use deck_space::story::StoryChapter;
use serde_json::Value;

const VECTORS: &str = include_str!("../../sequence/tests/containers.json");

fn the_case() -> (Value, Vec<StoryChapter>) {
    let doc: Value = serde_json::from_str(VECTORS).unwrap();
    let chapters = serde_json::from_value(doc["chapters"].clone()).unwrap();
    (vectors::cases(VECTORS).into_iter().find(|c| c["container"] == "show").unwrap(), chapters)
}

#[test]
fn a_shows_rows_are_its_steps_go_and_a_fired_row() {
    let (case, chapters) = the_case();
    let show = parse(&case["show"].to_string()).unwrap();
    let seq = sequence(&show, &chapters);
    assert_eq!(seq.address, "show:feilchen-live");
    vectors::check(&seq, &case);
}

#[test]
fn the_conductors_go_fires_the_row_next_names() {
    let (case, chapters) = the_case();
    let show = parse(&case["show"].to_string()).unwrap();
    let seq = sequence(&show, &chapters);
    for row in &show.rows {
        let mut conductor = Conductor::new(show.clone());
        conductor.fire(&row.id, Now::at(0));
        // a row's own fire may wake another in the same pass (the conductor's rule): GO goes on from where it ends
        let at = seq.index(conductor.current().unwrap()).unwrap();
        conductor.go(Now::at(10));
        let went = conductor.log().filter(|e| e.ms == 10).find_map(|e| match &e.what {
            Logged::Fired { row, origin: Origin::Go } => Some(Some(row.clone())),
            Logged::NoNextRow => Some(None),
            _ => None,
        });
        let expected = match seq.next(at).to {
            To::Step(j) => Some(seq.steps[j].id.clone()),
            _ => None,
        };
        assert_eq!(went, Some(expected), "GO after {} (fired by hand: {})", seq.steps[at].id, row.id);
    }
}
