//! A show as a sequence (#1090, #1091): the containers' vectors' show case (deck/sequence/tests/containers.json), the
//! conductor's GO landing where the sequence's next() says, and a show on two decks that fetch their pieces in the
//! window's order.
use deck_sequence::{vectors, Budget, Cursor, Driver, To};
use deck_show::ready::{flash_needs, Deck};
use deck_show::sequence::{fetch_order, sequence};
use deck_show::{parse, Conductor, Logged, Now, Origin};
use deck_space::story::StoryChapter;
use protocol::{Flash, LayerSrc, Message, Pinned};
use serde_json::Value;
use std::cell::RefCell;

const VECTORS: &str = include_str!("../../sequence/tests/containers.json");
const TOP_TOY: &str = include_str!("../fixtures/top-toy.show.json");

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

#[test]
fn the_first_go_fires_what_the_core_names_before_the_first_row() {
    let (case, chapters) = the_case();
    let show = parse(&case["show"].to_string()).unwrap();
    let seq = sequence(&show, &chapters);
    let mut conductor = Conductor::new(show);
    assert_eq!(conductor.next_row(), Some("opening"));
    conductor.go(Now::at(0));
    let To::Step(first) = seq.next_from(None).to else { panic!("a show with rows starts at a row") };
    assert_eq!(conductor.current(), Some(seq.steps[first].id.as_str()));
}

/// Two decks play the show's `left` and `right` (a mirror of left): each takes the flash and fetches every piece its
/// outlet plays in the window's order before the first GO; then GO walks the rows the core's next() names, and each
/// deck is sent only pieces it fetched.
#[test]
fn a_show_runs_on_two_decks_with_its_pieces_fetched_in_the_windows_order() {
    let show = parse(TOP_TOY).unwrap();
    let seq = sequence(&show, &[]);
    let window = seq.window(&Cursor::new(Driver::Conductor, 0), Budget { ahead: seq.steps.len(), behind: 0 }, &[]);
    assert_eq!(fetch_order(&seq), window.prepare, "a show without authored ends: the window reaches every row");

    let pinned = Pinned { id: show.id.clone(), version: u64::from(show.version) };
    let flash = Flash { root: pinned.clone(), shows: vec![pinned], lock: None, hops: 1, here: None, id: None, by: None, skip: None, force: None, needs: Some(flash_needs(&show)) };
    let decks = ["left", "right"];
    let fetched: Vec<Vec<String>> = decks
        .iter()
        .map(|outlet| {
            let mut deck = Deck::new(outlet);
            let running = deck.take(&flash).unwrap();
            let asked = RefCell::new(Vec::new());
            let report = deck.check_told(&running, |piece| {
                asked.borrow_mut().push(piece.to_string());
                Ok(())
            });
            assert_eq!(report.and_then(|r| r.ready), Some(true), "{outlet}: ready");
            asked.into_inner()
        })
        .collect();
    assert_eq!(fetched[0], ["scene:nave", "character:yellowmouse"], "left, in the window's order");
    assert_eq!(fetched[1], ["scene:nave", "character:yellowmouse"], "right mirrors left until a row stops it");

    let mut conductor = Conductor::new(show);
    let mut played: Vec<Vec<String>> = vec![Vec::new(); decks.len()];
    let mut at = None;
    for ms in (0..).step_by(10) {
        let expected = seq.next_from(at);
        let out = conductor.go(Now::at(ms));
        let To::Step(i) = expected.to else {
            assert!(conductor.log().any(|e| e.ms == ms && e.what == Logged::NoNextRow), "GO at the end: no next row");
            break;
        };
        assert_eq!(conductor.current(), Some(seq.steps[i].id.as_str()), "GO fires the row next() names");
        for e in out.iter().filter_map(|o| o.envelope()) {
            let Message::Cell(c) = &e.message else { continue };
            let Some(d) = decks.iter().position(|o| *o == c.outlet) else { continue };
            if let Some(LayerSrc::Piece(p)) = c.cell.layers.as_deref().and_then(|l| l.first()).map(|l| &l.src) {
                played[d].push(p.piece.clone());
            }
        }
        at = Some(i);
    }
    assert_eq!(at, Some(seq.steps.len() - 1), "every row in order");
    for (d, outlet) in decks.iter().enumerate() {
        assert!(!played[d].is_empty(), "{outlet} was played");
        assert!(played[d].iter().all(|p| fetched[d].contains(p)), "{outlet} plays only what it fetched: {:?}", played[d]);
    }
}
