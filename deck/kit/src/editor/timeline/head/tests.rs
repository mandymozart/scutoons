use super::*;
use crate::base::tokens::{Theme, BASE};
use crate::editor::timeline::{Event, KeyRow};
use deck_core::curve::{Curve, TimeBase};

const AREA: Rect = Rect {
    x: 10.0,
    y: 10.0,
    w: 600.0,
    h: 500.0,
};

fn draw(line: &Timeline, t: &Tokens) -> DrawList {
    let mut list = DrawList::new(0.5);
    line.draw(&mut list, t, AREA);
    list
}

fn press(line: &mut Timeline, t: &Tokens, action: Action, now_ns: u64) {
    draw(line, t);
    let r = line
        .head
        .hits
        .borrow()
        .iter()
        .find(|(_, hit)| *hit == action)
        .unwrap()
        .0;
    let at = (r.x + r.w * 0.5, r.y + r.h * 0.5);
    assert!(line.input(t, AREA, Event::PressAt { at, now_ns }));
    assert!(!line.dragging());
}

fn key(line: &mut Timeline, t: &Tokens, key: &str) {
    assert!(line.input(
        t,
        AREA,
        Event::Key {
            key,
            shift: false,
            command: false
        }
    ));
}

#[test]
fn the_head_edits_tempo_and_retained_clock_rulers_keep_their_authority() {
    let t = Tokens::new(Theme::Night, BASE);
    let mut line = Timeline::new(12.0, vec![], vec![]);
    press(&mut line, &t, Action::Number(Number::Bpm), 0);
    for key_name in ["9", "0", "Enter"] {
        key(&mut line, &t, key_name);
    }
    assert_eq!(line.bpm(), 90.0);
    press(&mut line, &t, Action::Tap, 1_000_000_000);
    press(&mut line, &t, Action::Tap, 1_750_000_000);
    assert_eq!(line.bpm(), 80.0);

    line.set_clock_tempo(Some((90.0, 3)));
    press(&mut line, &t, Action::Ruler(RulerMode::Beats), 0);
    line.set_clock_tempo(Some((100.0, 5)));
    assert_eq!(line.ruler_mode(), RulerMode::Beats);
    assert_eq!(line.ruler.units().per_bar, Some(5));
    press(&mut line, &t, Action::Number(Number::Bpm), 0);
    for key_name in ["7", "5", "Enter"] {
        key(&mut line, &t, key_name);
    }
    assert_eq!(line.take_tempo_change(), Some(75.0));
    assert_eq!(line.bpm(), 100.0);
    line.set_clock_tempo(Some((75.0, 5)));
    press(&mut line, &t, Action::Tap, 2_500_000_000);
    line.set_clock_tempo(Some((75.0, 5)));
    press(&mut line, &t, Action::Tap, 3_100_000_000);
    assert!((line.take_tempo_change().unwrap() - 100.0).abs() < 1e-8);
    assert_eq!(line.bpm(), 75.0);

    line.set_clock_tempo(None);
    assert_eq!(line.ruler_mode(), RulerMode::Time);
    draw(&line, &t);
    assert_eq!(line.head.hits.borrow().len(), 1);
    line.set_clock_tempo(Some((60.0, 5)));
    assert_eq!(line.ruler_mode(), RulerMode::Beats);
    line.set_tempo_editable(false);
    draw(&line, &t);
    assert_eq!(line.head.hits.borrow().len(), 3);
    assert_eq!(line.playhead(), 0.0);
}

#[test]
fn curve_head_uses_the_curve_unit_and_applies_to_the_picked_keys() {
    let t = Tokens::new(Theme::Night, BASE);
    let mut line = Timeline::new(12.0, vec!["Picture".into()], vec![]);
    let mut curve = Curve::new(TimeBase::Beats);
    let picked = curve.insert(2.0, 0.2).unwrap();
    let other = curve.insert(6.0, 0.8).unwrap();
    line.set_key_row(0, KeyRow::new(curve));
    let l = line.layout(&t, AREA);
    let y = l.lane_y(0) + l.row * 0.5;
    assert!(line.input(&t, AREA, Event::Press(AREA.x + t.size.pad, y)));
    draw(&line, &t);
    let toggle = line.head.graph_button.get().unwrap();
    assert!(!line.input(
        &t,
        AREA,
        Event::Press(l.track.x - t.size.pad, toggle.y + 1.0)
    ));
    assert!(line.input(&t, AREA, Event::Press(toggle.x + 1.0, toggle.y + 1.0)));
    assert!(line.curve_open());
    line.set_playhead(1.0);
    key(&mut line, &t, "Insert");
    assert_eq!(line.curve_selection().unwrap().picked(), &[picked]);

    press(&mut line, &t, Action::Mode(Mode::Ease), 0);
    press(&mut line, &t, Action::Tool(Tool::Smooth), 0);
    for theme in [Theme::Night, Theme::Day] {
        let list = draw(&line, &Tokens::new(theme, BASE));
        assert!(list.texts().contains(&"Width 1.5 beats"));
    }
    press(&mut line, &t, Action::Tool(Tool::Retime), 0);
    press(&mut line, &t, Action::Number(Number::Scale), 0);
    key(&mut line, &t, "1");
    key(&mut line, &t, "Enter");
    press(&mut line, &t, Action::Number(Number::Offset), 0);
    key(&mut line, &t, "1");
    key(&mut line, &t, "Enter");
    let list = draw(&line, &t);
    assert!(list.texts().contains(&"Offset 1 beats"));
    press(&mut line, &t, Action::Apply, 0);
    let curve = line.key_row(0).unwrap().curve();
    assert_eq!(curve.key(picked).unwrap().time, 3.0);
    assert_eq!(curve.key(picked).unwrap().mode, Mode::Ease);
    assert_eq!(curve.key(other).unwrap().time, 6.0);
}
