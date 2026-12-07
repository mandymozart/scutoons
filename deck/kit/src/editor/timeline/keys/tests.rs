use super::super::{Clip, Event, Media, MediaLane, RulerMode};
use super::graph::HandleSide;
use super::*;
use crate::base::draw::{DrawList, Prim};
use crate::base::tokens::{Theme, BASE};
use deck_core::curve::{Mode, TimeBase};

const AREA: Rect = Rect {
    x: 16.0,
    y: 8.0,
    w: 600.0,
    h: 440.0,
};

fn sample(base: TimeBase) -> (Tokens, Timeline, [u32; 4]) {
    let tokens = Tokens::new(Theme::Night, BASE);
    let mut line = Timeline::new(
        4.0,
        vec!["Picture".into(), "Sound".into()],
        vec![Clip {
            lane: 0,
            label: "Opening".into(),
            start: 0.05,
            end: 0.8,
        }],
    );
    line.set_ruler_mode(RulerMode::Beats);
    line.set_bpm(120.0);
    let mut curve = Curve::new(base);
    let scale = if base == TimeBase::Beats { 2.0 } else { 1.0 };
    let ids = [(0.5, 0.2), (1.5, 0.8), (2.5, 0.4), (3.5, 0.9)].map(|(time, value)| {
        let id = curve.insert(time * scale, value).unwrap();
        curve.set_mode(id, Mode::Linear);
        id
    });
    let mut row = KeyRow::new(curve);
    row.set_style(
        ids[0],
        KeyStyle {
            hollow: true,
            marked: false,
        },
    );
    row.set_style(
        ids[2],
        KeyStyle {
            hollow: false,
            marked: true,
        },
    );
    assert!(line.set_key_row(0, row));
    let l = line.layout(&tokens, AREA);
    assert!(line.input(
        &tokens,
        AREA,
        Event::Press(AREA.x + 5.0, l.lane_y(0) + l.row * 0.5)
    ));
    (tokens, line, ids)
}

fn close_to(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-8, "{actual} != {expected}");
}

#[test]
fn box_move_add_delete_edit_the_core_curve_and_keep_ids() {
    let (t, mut line, ids) = sample(TimeBase::Seconds);
    let l = line.layout(&t, AREA);
    let y = l.lane_y(0) + 1.5 * l.row;
    let send = |line: &mut Timeline, event| assert!(line.input(&t, AREA, event));

    line.set_playhead(1.5);
    close_to(line.key_value(0).unwrap(), 0.8);
    send(&mut line, Event::Press(l.x(2.8), y - 9.0));
    send(&mut line, Event::Move(l.x(1.2), y + 9.0));
    send(&mut line, Event::Release);
    assert_eq!(line.key_row(0).unwrap().picked(), &ids[1..3]);

    send(&mut line, Event::Press(l.x(1.5), y));
    send(&mut line, Event::Move(l.x(2.6), y));
    let stopped = line.key_row(0).unwrap().curve().keys();
    assert!(stopped[2].time < stopped[3].time);
    close_to(stopped[1].time, 2.5);
    close_to(stopped[2].time, 3.5);
    send(&mut line, Event::Move(l.x(2.0), y));
    send(&mut line, Event::Release);
    let row = line.key_row(0).unwrap();
    assert_eq!(row.picked(), &ids[1..3]);
    assert_eq!(
        row.curve().keys().iter().map(|k| k.id).collect::<Vec<_>>(),
        ids
    );
    assert_eq!(row.curve().key(ids[1]).unwrap().time, 2.0);
    assert_eq!(row.curve().key(ids[2]).unwrap().time, 3.0);
    assert!(row.style(ids[2]).marked);
    close_to(line.key_value(0).unwrap(), 0.6);

    send(&mut line, Event::DeleteKeys);
    assert!(line.key_row(0).unwrap().curve().key(ids[1]).is_none());
    close_to(line.key_value(0).unwrap(), 0.2 + 0.7 / 3.0);
    send(&mut line, Event::AddKeyAt(l.x(2.0), y));
    let row = line.key_row(0).unwrap();
    let new_id = row.picked()[0];
    assert!(new_id > ids[3]);
    let added = row.curve().key(new_id).unwrap();
    assert_eq!(added.time, 2.0);
    close_to(added.value, 0.55);
    assert!(!line.input(&t, AREA, Event::AddKeyAt(l.x(2.0), y)));
    line.set_playhead(2.0);
    send(&mut line, Event::AddKey);
    assert_eq!(line.key_row(0).unwrap().picked(), &[new_id]);
}

#[test]
fn cancel_restores_curve_and_pick_and_moves_use_the_rulers_tempo() {
    let (t, mut line, ids) = sample(TimeBase::Beats);
    let l = line.layout(&t, AREA);
    let y = l.lane_y(0) + 1.5 * l.row;
    let send = |line: &mut Timeline, event| assert!(line.input(&t, AREA, event));
    let original = line.key_row(0).unwrap().curve().clone();
    send(&mut line, Event::Press(l.x(0.5), y));
    send(&mut line, Event::Move(l.x(1.0), y));
    assert_eq!(
        line.key_row(0).unwrap().curve().key(ids[0]).unwrap().time,
        2.0
    );
    send(&mut line, Event::Cancel);
    assert_eq!(line.key_row(0).unwrap().curve(), &original);
    assert!(line.key_row(0).unwrap().picked().is_empty());
    assert!(line.key_row(0).unwrap().style(ids[0]).hollow);

    line.set_bpm(240.0);
    line.set_playhead(0.75);
    close_to(line.key_value(0).unwrap(), 0.8);
    send(&mut line, Event::Press(l.x(0.25), y));
    send(&mut line, Event::Move(l.x(0.5), y));
    send(&mut line, Event::Release);
    let row = line.key_row(0).unwrap();
    assert_eq!(row.picked(), &[ids[0]]);
    assert_eq!(row.curve().key(ids[0]).unwrap().time, 2.0);
    assert!(!row.style(ids[0]).hollow);
}

#[test]
fn key_row_uses_the_shared_layout_without_becoming_a_clip_destination() {
    let (t, mut line, ids) = sample(TimeBase::Seconds);
    line.add_media_lane(MediaLane::new("Wave".into(), 0.0, 4.0, Media::Audio(vec![0.4])).unwrap());
    let l = line.layout(&t, AREA);
    let y = |row| l.lane_y(0) + row * l.row;
    let send = |line: &mut Timeline, event| assert!(line.input(&t, AREA, event));
    send(&mut line, Event::Press(l.x(0.4), y(0.5)));
    send(&mut line, Event::Move(l.x(0.4), y(1.5)));
    assert_eq!(line.clips()[0].lane, 0);
    send(&mut line, Event::Move(l.x(0.4), y(2.5)));
    assert_eq!(line.clips()[0].lane, 1);
    send(&mut line, Event::Release);

    send(&mut line, Event::Press(l.x(3.0), y(3.5)));
    send(&mut line, Event::Release);
    close_to(line.playhead(), 3.0);
    send(&mut line, Event::Press(l.x(1.5), y(1.5)));
    send(&mut line, Event::Release);
    assert_eq!(line.key_row(0).unwrap().picked(), &[ids[1]]);

    let mono = include_bytes!("../../../../../outlet/assets/IBMPlexMono-Bold-latin.ttf");
    let faces = crate::base::fonts::Faces::shipped(mono);
    let shipped = DrawList::with_widths(std::sync::Arc::new(faces.widths()));
    for mut d in [DrawList::new(0.5), shipped] {
        for (area, unit, expected) in [
            (AREA, None, "Value 0.65"),
            (AREA, Some(Unit::Metres), "Value 0.65 m"),
            (Rect { w: 340.0, ..AREA }, Some(Unit::Metres), "0.65 m"),
        ] {
            line.key_rows.get_mut(&0).unwrap().value_unit = unit;
            d.clear();
            line.draw(&mut d, &t, area);
            let track_left = line.layout(&t, area).track.x;
            let position = d.prims().iter().find_map(|p| match *p {
                Prim::Text {
                    x, px, start, end, ..
                } if d.text_of(start, end) == expected => Some(x + d.sans_width(px, expected)),
                _ => None,
            });
            assert!(
                position.is_some_and(|right| right <= track_left),
                "{expected}: {:?}",
                d.texts()
            );
            assert_eq!(
                d.prims()
                    .iter()
                    .filter(|p| matches!(p, Prim::Poly { n: 4, .. }))
                    .count(),
                4
            );
        }
    }

    send(&mut line, Event::Press(AREA.x + 5.0, y(0.5)));
    assert_eq!(line.layout(&t, AREA).lane_y(1), y(1.0));
    assert!(!line.input(&t, AREA, Event::DeleteKeys));
    assert_eq!(line.key_row(0).unwrap().curve().keys().len(), ids.len());
}

fn open_graph(t: &Tokens, line: &mut Timeline) {
    line.draw(&mut DrawList::new(0.5), t, AREA);
    let button = line.head.graph_button.get().unwrap();
    assert!(line.input(
        t,
        AREA,
        Event::Press(button.x + button.w * 0.5, button.y + button.h * 0.5)
    ));
    assert!(line.curve_open());
}

#[test]
fn graph_moves_keys_and_each_bezier_handle_on_the_shared_curve() {
    let (t, mut line, ids) = sample(TimeBase::Seconds);
    open_graph(&t, &mut line);
    let send = |line: &mut Timeline, event| assert!(line.input(&t, AREA, event));
    let l = line.layout(&t, AREA);
    let (_, graph) = line.key_geometry(l).unwrap();
    let row = line.key_row(0).unwrap();
    let (x, y) = graph.point(row.curve().key(ids[0]).unwrap());
    send(&mut line, Event::Press(x, y));
    send(&mut line, Event::Move(l.x(1.0), y - 18.0));
    send(&mut line, Event::Release);
    let row = line.key_row(0).unwrap();
    let key = row.curve().key(ids[0]).unwrap();
    close_to(key.time, 1.0);
    assert!(key.value > 0.2 && !row.style(ids[0]).hollow);

    for mode in Mode::ALL {
        line.edit_curve(CurveEdit::Mode(mode)).unwrap();
        assert_eq!(
            line.key_row(0).unwrap().curve().key(ids[0]).unwrap().mode,
            mode
        );
    }
    line.edit_curve(CurveEdit::Mode(Mode::Bezier)).unwrap();
    for (id, time, side) in [
        (ids[0], 1.0, HandleSide::Out),
        (ids[1], 1.5, HandleSide::In),
    ] {
        let (_, graph) = line.key_geometry(l).unwrap();
        let key = line.key_row(0).unwrap().curve().key(id).unwrap();
        let (_, y) = graph.point(key);
        send(&mut line, Event::Press(l.x(time), y));
        send(&mut line, Event::Release);
        let before = line.key_row(0).unwrap().curve().clone();
        let (_, graph) = line.key_geometry(l).unwrap();
        let (x, y) = graph.handle_grip(
            &t,
            graph.graph.unwrap(),
            before.key(id).unwrap(),
            side,
            Handle::FLAT,
        );
        let handle_at = |line: &Timeline| {
            let key = line.key_row(0).unwrap().curve().key(id).unwrap();
            match side {
                HandleSide::In => key.in_handle,
                HandleSide::Out => key.out_handle,
            }
        };
        assert_eq!(handle_at(&line), Handle::FLAT);
        send(&mut line, Event::Press(x, y));
        send(&mut line, Event::Move(x, y - 1.0));
        assert_eq!(handle_at(&line).time, 0.0);
        assert!(handle_at(&line).value > 0.0);
        send(&mut line, Event::Move(x, y - 16.0));
        assert_ne!(
            line.key_row(0).unwrap().curve().value_at(1.25),
            before.value_at(1.25)
        );
        send(&mut line, Event::Cancel);
        assert_eq!(line.key_row(0).unwrap().curve(), &before);

        send(&mut line, Event::Press(x, y));
        let next = match side {
            HandleSide::In => x - 1.0,
            HandleSide::Out => x + 1.0,
        };
        send(&mut line, Event::Move(next, y - 16.0));
        close_to(handle_at(&line).time, l.time(next) - l.time(x));
        send(&mut line, Event::Release);
        let row = line.key_row(0).unwrap();
        let key = row.curve().key(id).unwrap();
        assert_eq!(key.time, time);
        assert_eq!(row.picked(), &[id]);
        assert!(if id == ids[0] {
            key.out_handle.value > 0.0
        } else {
            key.in_handle.value > 0.0
        });
    }
    assert_eq!(l.lane_at(l.lane_y(0) + 2.0 * l.row, 2), None);
    assert_eq!(l.lane_at(l.lane_y(1) + 0.25 * l.row, 2), Some(1));
    send(&mut line, Event::Press(l.x(1.25), l.track.y + 1.0));
    send(&mut line, Event::Release);
    close_to(line.playhead(), 1.25);
}

#[test]
fn a_key_stops_at_its_neighbour_and_keeps_following_the_pointer_vertically() {
    let (t, mut line, ids) = sample(TimeBase::Seconds);
    open_graph(&t, &mut line);
    let l = line.layout(&t, AREA);
    let (_, graph) = line.key_geometry(l).unwrap();
    let (x, y) = graph.point(line.key_row(0).unwrap().curve().key(ids[1]).unwrap());
    let send = |line: &mut Timeline, event| assert!(line.input(&t, AREA, event));
    let key = |line: &Timeline, id| *line.key_row(0).unwrap().curve().key(id).unwrap();

    send(&mut line, Event::Press(x, y));
    send(&mut line, Event::Move(l.x(3.0), y));
    let stopped = key(&line, ids[1]);
    close_to(stopped.time, 2.5);
    assert!(stopped.time < key(&line, ids[2]).time);
    send(&mut line, Event::Move(l.x(3.5), y - 15.0));
    assert_eq!(key(&line, ids[1]).time, stopped.time);
    assert!(key(&line, ids[1]).value > stopped.value);
    close_to(key(&line, ids[2]).value, 0.4);

    send(&mut line, Event::Move(l.x(2.0), y));
    close_to(key(&line, ids[1]).time, 2.0);
    send(&mut line, Event::Move(l.x(0.0), y));
    assert!(key(&line, ids[1]).time > key(&line, ids[0]).time);
    close_to(key(&line, ids[1]).time, 0.5);
    send(&mut line, Event::Release);
}

#[test]
fn a_picked_group_stops_at_an_unpicked_key_inside_the_selection() {
    let (t, mut line, ids) = sample(TimeBase::Seconds);
    line.key_rows.get_mut(&0).unwrap().picked = vec![ids[0], ids[2]];
    let l = line.layout(&t, AREA);
    let (_, geometry) = line.key_geometry(l).unwrap();
    let (_, y) = geometry.point(line.key_row(0).unwrap().curve().key(ids[0]).unwrap());
    assert!(line.input(&t, AREA, Event::Press(l.x(0.5), y)));
    assert!(line.input(&t, AREA, Event::Move(l.x(2.0), y)));
    assert!(line.input(&t, AREA, Event::Release));
    let row = line.key_row(0).unwrap();
    let keys = row.curve().keys();
    assert_eq!(row.picked(), &[ids[0], ids[2]]);
    assert!(keys.iter().map(|key| key.id).eq(ids));
    assert!(keys[0].time < keys[1].time && keys[2].time < keys[3].time);
    close_to(keys[0].time, 1.5);
    close_to(keys[2].time - keys[0].time, 2.0);
    assert_eq!((keys[1].time, keys[3].time), (1.5, 3.5));
}

#[test]
fn graph_tools_edit_only_picked_ids_and_reject_invalid_retime_atomically() {
    let (t, mut line, ids) = sample(TimeBase::Seconds);
    open_graph(&t, &mut line);
    assert!(line.edit_curve(CurveEdit::Smooth { width: 2.0 }).is_err());
    let l = line.layout(&t, AREA);
    let (_, graph) = line.key_geometry(l).unwrap();
    let send = |line: &mut Timeline, event| assert!(line.input(&t, AREA, event));
    send(&mut line, Event::Press(l.x(0.25), graph.visible.y + 1.0));
    send(
        &mut line,
        Event::Move(l.x(3.0), graph.visible.y + graph.visible.h - 1.0),
    );
    send(&mut line, Event::Release);
    let before = line.key_row(0).unwrap().curve().clone();
    assert_eq!(line.curve_selection().unwrap().picked(), &ids[..3]);

    line.edit_curve(CurveEdit::Normalise {
        low: 0.0,
        high: 1.0,
    })
    .unwrap();
    close_to(
        line.key_row(0).unwrap().curve().key(ids[0]).unwrap().value,
        0.0,
    );
    close_to(
        line.key_row(0).unwrap().curve().key(ids[1]).unwrap().value,
        1.0,
    );
    line.edit_curve(CurveEdit::Smooth { width: 2.0 }).unwrap();
    assert!(line.key_row(0).unwrap().curve().key(ids[1]).unwrap().value < 1.0);
    line.edit_curve(CurveEdit::Reduce { tolerance: 1.0 })
        .unwrap();
    assert_eq!(line.curve_selection().unwrap().picked(), &[ids[0], ids[2]]);
    assert!(line.key_row(0).unwrap().curve().key(ids[1]).is_none());
    let reduced = line.key_row(0).unwrap().curve().clone();
    assert!(line
        .edit_curve(CurveEdit::Retime {
            scale: 1.0,
            offset: -1.0
        })
        .is_err());
    assert_eq!(line.key_row(0).unwrap().curve(), &reduced);
    line.edit_curve(CurveEdit::Retime {
        scale: 0.5,
        offset: 0.25,
    })
    .unwrap();
    let row = line.key_row(0).unwrap();
    close_to(row.curve().key(ids[2]).unwrap().time, 1.75);
    assert_eq!(row.curve().key(ids[3]), before.key(ids[3]));
    assert!(row.style(ids[2]).marked);
}

#[test]
fn a_base_curve_runs_dashed_under_the_keys_and_a_marked_key_offers_its_two_answers() {
    let (t, mut line, ids) = sample(TimeBase::Seconds);
    let curve = line.key_row(0).unwrap().curve().clone();
    let mut base = curve.clone();
    base.set_value(ids[2], 3.0);
    let pieces = |line: &Timeline| {
        let mut d = DrawList::new(0.5);
        line.draw(&mut d, &t, AREA);
        d.prims().iter().filter(|p| matches!(p, Prim::Segment { color, .. } if *color == t.color.muted)).count()
    };
    let l = line.layout(&t, AREA);
    pieces(&line);
    let toggle = line.control_rects().into_iter().find(|(name, _)| name == "Curve").unwrap().1;
    assert!(line.input(&t, AREA, Event::Press(toggle.x + 2.0, toggle.y + 2.0)));
    assert!(line.curve_open() && l.span > 0.0);
    line.sync_key_base(0, Some(curve), BTreeMap::new());
    let alone = pieces(&line);
    let style = |hollow, marked| KeyStyle { hollow, marked };
    let styles = BTreeMap::from([(ids[0], style(true, false)), (ids[2], style(false, true))]);
    line.sync_key_base(0, Some(base), styles.clone());
    assert!(pieces(&line) > alone + 20, "the base's curve is drawn in dashes where it differs");
    for (name, take) in [("Take the base's", true), ("Keep mine", false)] {
        pieces(&line);
        let r = line.control_rects().into_iter().find(|(n, _)| n == name).unwrap().1;
        assert!(line.input(&t, AREA, Event::Press(r.x + r.w * 0.5, r.y + r.h * 0.5)));
        assert_eq!(line.take_mark_choice(), Some(MarkChoice { lane: 0, key: ids[2], take }));
        assert!(!line.dragging() && line.take_mark_choice().is_none());
    }
    for (id, says) in [(ids[0], "from the base"), (ids[2], "overwritten, the base's 3.00")] {
        let (x, y) = line.key_points(&t, AREA)[&id];
        assert!(line.input(&t, AREA, Event::Press(x, y)) && line.input(&t, AREA, Event::Release));
        assert_eq!(line.key_row(0).unwrap().standing().as_deref(), Some(says));
    }
    // read only: the mark stays, its answers go
    let curve = line.key_row(0).unwrap().curve().clone();
    line.sync_key_row(0, curve, None, None, false);
    pieces(&line);
    assert!(line.control_rects().iter().all(|(name, _)| name != "Keep mine"));
}

#[test]
fn layer_pills_say_whose_keys_and_a_lane_opens_without_its_header() {
    let (tokens, mut line, _) = sample(TimeBase::Seconds);
    let mut d = DrawList::new(0.5);
    line.draw(&mut d, &tokens, AREA);
    assert!(!line.control_rects().iter().any(|(name, _)| name.starts_with("Layer")));
    line.set_layers(vec!["base".into(), "mine".into()], 1);
    let area = Rect { w: 1200.0, ..AREA };
    line.draw(&mut d, &tokens, area);
    let (_, base) = line.control_rects().into_iter().find(|(name, _)| name == "Layer 0").unwrap();
    assert!(line.input(&tokens, area, Event::Press(base.x + 4.0, base.y + 4.0)));
    assert_eq!((line.take_layer_choice(), line.take_layer_choice()), (Some(0), None));

    line.open_key_row(1);
    assert_eq!(line.open_keys, Some(0), "a lane without keys to show stays shut");
    assert!(line.set_key_row(1, KeyRow::new(Curve::default())));
    line.open_key_row(1);
    assert_eq!(line.open_keys, Some(1));
}
