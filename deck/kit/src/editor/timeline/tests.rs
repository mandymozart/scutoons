use super::*;
use crate::base::draw::DrawList;
use crate::base::tokens::{Theme, BASE};

#[test]
fn a_source_clip_scrubs_in_its_body_and_trims_continuously_at_its_edges() {
    let t = Tokens::new(Theme::Night, BASE);
    let mut line = Timeline::for_trim(
        60.0,
        "Asset".into(),
        Clip {
            lane: 0,
            label: "Video".into(),
            start: 17.0,
            end: 23.0,
        },
        (8.0, 32.0),
    );
    let l = line.layout(&t, AREA);
    let y = l.lane_y(0) + l.row * 0.5;

    assert!(line.input(&t, AREA, Event::Press(l.x(20.0), y)));
    assert!(line.input(&t, AREA, Event::Move(l.x(21.0), y)));
    assert!(line.trim_drag().is_none());
    assert!((line.playhead() - 21.0).abs() < 1e-5);
    assert_eq!(line.clips()[0].start, 17.0);
    assert!(line.input(&t, AREA, Event::Release));

    let offset = 1.0;
    assert!(line.input(&t, AREA, Event::Press(l.x(17.0) + offset, y)));
    assert_eq!(line.trim_drag(), Some((TrimEdge::Start, 17.0)));
    assert!(line.input(&t, AREA, Event::Move(l.x(18.17) + offset, y)));
    assert!((line.clips()[0].start - 18.17).abs() < 1e-5);
    assert_eq!(line.clips()[0].end, 23.0);
    assert!(line.input(&t, AREA, Event::Release));
    assert!(!line.dragging());

    assert!(line.input(&t, AREA, Event::Press(l.x(23.0) - offset, y)));
    assert_eq!(line.trim_drag(), Some((TrimEdge::End, 23.0)));
    assert!(line.input(&t, AREA, Event::Move(l.x(22.13) - offset, y)));
    assert!((line.clips()[0].end - 22.13).abs() < 1e-5);
    assert!(line.input(&t, AREA, Event::Release));
}

#[test]
fn trim_draws_the_asset_extent_in_the_lane_and_the_view_in_the_whole_file() {
    use crate::base::draw::Prim;

    let t = Tokens::new(Theme::Night, BASE);
    let mut line = Timeline::for_trim(
        60.0,
        "Use".into(),
        Clip {
            lane: 0,
            label: "Video".into(),
            start: 17.0,
            end: 23.0,
        },
        (8.0, 32.0),
    );
    let area = Rect {
        h: line.height(&t),
        ..AREA
    };
    let l = line.layout(&t, area);
    line.set_trim_asset_span(Some((4.0, 27.0)));
    let mut d = DrawList::new(0.5);
    line.draw(&mut d, &t, area);
    let strip_y = l.track.y + l.track.h;
    let has_rect = |d: &DrawList, x0: f32, width: f32, color0, in_overview| {
        d.prims().iter().any(|prim| match *prim {
            Prim::Rect { x, y, w, color, .. } => {
                let on_row = if in_overview {
                    y > strip_y
                } else {
                    y >= l.lane_y(0) + l.row - l.pad && y < strip_y
                };
                on_row && color == color0 && (x - x0).abs() < 0.001 && (w - width).abs() < 0.001
            }
            _ => false,
        })
    };
    let asset_width = l.x(27.0) - l.track.x;
    assert!(has_rect(&d, l.track.x, asset_width, t.color.muted, false));
    assert!(has_rect(&d, l.track.x, l.track.w, t.color.line, true));
    let mark_x = l.track.x + l.track.w * (8.0 / 60.0);
    let mark_width = l.track.w * (24.0 / 60.0);
    assert!(has_rect(&d, mark_x, mark_width, t.color.muted, true));
    assert!(!line.input(
        &t,
        area,
        Event::Press(mark_x, (strip_y + area.y + area.h) * 0.5)
    ));
    assert_eq!(line.clips()[0].start, 17.0);
    assert_eq!(line.clips()[0].end, 23.0);

    line.set_trim_asset_span(None);
    let mut d = DrawList::new(0.5);
    line.draw(&mut d, &t, area);
    assert!(!has_rect(&d, l.track.x, asset_width, t.color.muted, false));
    assert!(has_rect(&d, mark_x, mark_width, t.color.muted, true));
}

fn sample() -> Timeline {
    Timeline::new(
        30.0,
        vec!["Picture".into(), "Sound".into()],
        vec![
            Clip {
                lane: 0,
                label: "Opening".into(),
                start: 5.0,
                end: 15.0,
            },
            Clip {
                lane: 1,
                label: "Room tone".into(),
                start: 24.0,
                end: 29.0,
            },
        ],
    )
}

const AREA: Rect = Rect {
    x: 16.0,
    y: 8.0,
    w: 600.0,
    h: 170.0,
};

#[test]
fn media_draws_on_the_time_axis_and_scrubs_without_becoming_a_clip() {
    use crate::base::draw::Prim;

    let t = Tokens::new(Theme::Night, BASE);
    let mut timeline = sample();
    timeline.add_media_lane(
        MediaLane::new("Sound file".into(), 0.0, 10.0, Media::Audio(vec![0.4, 0.9])).unwrap(),
    );
    let frames = vec![
        VideoFrame {
            time: 4.0,
            picture: 42,
        },
        VideoFrame {
            time: 0.0,
            picture: 41,
        },
    ];
    timeline.add_media_lane(
        MediaLane::new(
            "Video file".into(),
            2.0,
            10.0,
            Media::Video {
                aspect: 1.5,
                frames,
            },
        )
        .unwrap(),
    );
    let area = Rect { h: 300.0, ..AREA };
    let l = timeline.layout(&t, area);
    let media_y = l.lane_y(2) + 3.0 * l.row;
    for (time, key) in [(7.0, Some(42)), (4.0, Some(41)), (13.0, None)] {
        assert!(timeline.input(&t, area, Event::Press(l.x(time), media_y)));
        timeline.input(&t, area, Event::Release);
        assert!(timeline.selected.is_none());
        assert!((timeline.playhead() - time).abs() < 1e-5);
        let media = timeline.media_lanes();
        assert_eq!(
            media[1].frame_at(timeline.playhead()).map(|f| f.picture),
            key
        );
        if time < 10.0 {
            assert!((media[0].source_time(timeline.playhead()).unwrap() - time).abs() < 1e-5);
        } else {
            assert_eq!(media[0].source_time(timeline.playhead()), None);
        }
    }
    assert_eq!(
        timeline.media_lanes()[1].frame_at(12.0).map(|f| f.picture),
        None
    );

    let mut list = DrawList::new(0.5);
    timeline.draw(&mut list, &t, area);
    let labels = list.texts();
    for text in ["Sound file", "Video file", "10.00 s", NOT_RENDERED] {
        assert!(labels.contains(&text), "{labels:?}");
    }
    assert!(list
        .prims()
        .iter()
        .any(|prim| matches!(prim, Prim::Rect { color, .. } if *color == t.color.signals.audio)));
    assert!(list
        .prims()
        .iter()
        .any(|prim| matches!(prim, Prim::Picture { key: 41, .. })));
    assert!(list
        .prims()
        .iter()
        .any(|prim| matches!(prim, Prim::Picture { key: 42, .. })));
}

#[test]
fn moves_between_lanes_and_trims_both_edges() {
    let t = Tokens::new(Theme::Night, BASE);
    let mut timeline = sample();
    let l = timeline.layout(&t, AREA);
    let lane = |i| l.lane_y(i) + l.row * 0.5;
    timeline.input(&t, AREA, Event::Press(l.x(10.0), lane(0)));
    timeline.input(&t, AREA, Event::Move(l.x(13.0), lane(1)));
    timeline.input(&t, AREA, Event::Release);
    let moved = &timeline.clips()[0];
    assert_eq!(moved.lane, 1);
    assert!((moved.start - 8.0).abs() < 1e-5);
    assert!((moved.end - 18.0).abs() < 1e-5);
    timeline.input(&t, AREA, Event::Press(l.x(8.0) + 1.0, lane(1)));
    timeline.input(&t, AREA, Event::Move(l.x(10.0) + 1.0, lane(1)));
    timeline.input(&t, AREA, Event::Release);
    timeline.input(&t, AREA, Event::Press(l.x(18.0) - 1.0, lane(1)));
    timeline.input(&t, AREA, Event::Move(l.x(23.0) - 1.0, lane(1)));
    timeline.input(&t, AREA, Event::Release);
    assert!((timeline.clips()[0].start - 10.0).abs() < 1e-5);
    assert!((timeline.clips()[0].end - 23.0).abs() < 1e-5);
}

#[test]
fn scrubs_and_cancels_with_the_pointer_outside_the_track() {
    let t = Tokens::new(Theme::Night, BASE);
    let mut timeline = sample();
    let l = timeline.layout(&t, AREA);
    timeline.input(&t, AREA, Event::Press(l.x(7.0), l.track.y + 2.0));
    assert!((timeline.playhead() - 7.0).abs() < 1e-5);
    timeline.input(&t, AREA, Event::Move(l.x(50.0), AREA.y - 40.0));
    assert_eq!(timeline.playhead(), 30.0);
    timeline.input(&t, AREA, Event::Cancel);
    assert_eq!(timeline.playhead(), 0.0);
}

#[test]
fn trims_stay_inside_the_timeline_and_a_cancel_restores_the_clip() {
    let t = Tokens::new(Theme::Night, BASE);
    let mut timeline = sample();
    let l = timeline.layout(&t, AREA);
    let y = l.lane_y(0) + l.row * 0.5;
    timeline.input(&t, AREA, Event::Press(l.x(5.0) + 1.0, y));
    timeline.input(&t, AREA, Event::Move(l.x(-5.0), y));
    assert_eq!(timeline.clips()[0].start, 0.0);
    timeline.input(&t, AREA, Event::Cancel);
    assert_eq!(timeline.clips()[0].start, 5.0);
    timeline.input(&t, AREA, Event::Press(l.x(15.0) - 1.0, y));
    timeline.input(&t, AREA, Event::Move(l.x(0.0), y));
    timeline.input(&t, AREA, Event::Release);
    let clip = &timeline.clips()[0];
    assert!(clip.end > clip.start);
    assert!(clip.end < 5.01);
}

#[test]
fn zoom_keeps_the_time_at_the_pointer_and_scroll_moves_the_view() {
    let t = Tokens::new(Theme::Night, BASE);
    let mut timeline = sample();
    let l = timeline.layout(&t, AREA);
    let at = (l.x(10.0), l.track.y + 2.0);
    timeline.input(
        &t,
        AREA,
        Event::Wheel {
            at,
            delta: (0.0, -180.0),
            zoom: true,
        },
    );
    let zoomed = timeline.layout(&t, AREA);
    assert!(zoomed.span < l.span);
    assert!((zoomed.time(at.0) - 10.0).abs() < 1e-5);
    timeline.input(
        &t,
        AREA,
        Event::Wheel {
            at,
            delta: (40.0, 0.0),
            zoom: false,
        },
    );
    assert!(timeline.layout(&t, AREA).first > zoomed.first);
}

#[test]
fn zoom_reaches_frame_scale_on_a_three_minute_timeline_and_fits_short_clips() {
    let t = Tokens::new(Theme::Night, BASE);
    for duration in [180.0_f64, 0.05] {
        let mut line = Timeline::new(duration, vec!["Sound".into()], vec![]);
        let l = line.layout(&t, AREA);
        let at = (l.x(duration * 0.5), l.track.y + 2.0);
        let wheel = |line: &mut Timeline, dy| {
            assert!(line.input(
                &t,
                AREA,
                Event::Wheel {
                    at,
                    delta: (0.0, dy),
                    zoom: true
                }
            ));
        };
        for _ in 0..15 {
            wheel(&mut line, -180.0);
        }
        let zoomed = line.layout(&t, AREA);
        assert!((zoomed.span - duration.min(10.0 / 60.0)).abs() < 1e-9);
        assert!((zoomed.time(at.0) - duration * 0.5).abs() < 1e-5);
        wheel(&mut line, 3000.0);
        let fit = line.layout(&t, AREA);
        assert_eq!((fit.first, fit.span), (0.0, duration));
    }
}

#[test]
fn the_same_lanes_and_clips_are_drawn_in_day_and_night() {
    let timeline = sample();
    for theme in [Theme::Night, Theme::Day] {
        let t = Tokens::new(theme, BASE);
        let mut list = DrawList::new(0.5);
        timeline.draw(&mut list, &t, AREA);
        let labels = list.texts();
        assert!(labels.contains(&"Picture"));
        assert!(labels.contains(&"Opening"));
        assert!(labels.contains(&"Room tone"));
    }
}

#[test]
fn a_clip_stops_at_its_neighbour_and_the_grabbed_edge_is_trimmed() {
    let t = Tokens::new(Theme::Night, BASE);
    let mut timeline = sample();
    timeline.clips.push(Clip {
        lane: 0,
        label: "Wide shot".into(),
        start: 18.0,
        end: 22.0,
    });
    let l = timeline.layout(&t, AREA);
    let y = l.lane_y(0) + l.row * 0.5;
    let drag = |timeline: &mut Timeline, from, to| {
        assert!(timeline.input(&t, AREA, Event::Press(from, y)));
        assert!(timeline.input(&t, AREA, Event::Move(to, y)));
        assert!(timeline.input(&t, AREA, Event::Release));
    };

    drag(&mut timeline, l.x(10.0), l.x(28.0));
    assert_eq!(
        (timeline.clips()[0].start, timeline.clips()[0].end),
        (8.0, 18.0)
    );

    drag(&mut timeline, l.x(22.0) - 1.0, l.x(25.0) - 1.0);
    assert!((timeline.clips()[2].end - 25.0).abs() < 1e-5);
    assert_eq!(timeline.clips()[0].end, 18.0);

    drag(&mut timeline, l.x(18.0) - 1.0, l.x(21.0) - 1.0);
    drag(&mut timeline, l.x(18.0) + 1.0, l.x(15.0) + 1.0);
    assert_eq!(timeline.clips()[0].end, 18.0);
    assert_eq!(timeline.clips()[2].start, 18.0);

    drag(&mut timeline, l.x(22.0), l.x(3.0));
    assert_eq!(timeline.clips()[2].start, 18.0);
}

#[test]
fn a_clip_changes_lanes_when_the_destination_has_room() {
    let t = Tokens::new(Theme::Night, BASE);
    let mut timeline = sample();
    let l = timeline.layout(&t, AREA);
    let from = l.lane_y(0) + l.row * 0.5;
    let to = l.lane_y(1) + l.row * 0.5;

    timeline.input(&t, AREA, Event::Press(l.x(10.0), from));
    timeline.input(&t, AREA, Event::Move(l.x(22.0), to));
    assert_eq!(timeline.clips()[0].lane, 0);
    timeline.input(&t, AREA, Event::Move(l.x(13.0), to));
    timeline.input(&t, AREA, Event::Release);
    assert_eq!(timeline.clips()[0].lane, 1);
    assert!((timeline.clips()[0].start - 8.0).abs() < 1e-5);
}

#[test]
fn moving_and_trimming_snap_to_the_selected_ruler() {
    let t = Tokens::new(Theme::Night, BASE);
    let area = Rect { w: 1240.0, ..AREA };
    assert_eq!(sample().ruler_mode(), RulerMode::Both);
    for (mode, bpm, delta, expected) in [
        (RulerMode::Time, 120.0, 1.28, 6.0),
        (RulerMode::Beats, 120.0, 1.28, 6.5),
        (RulerMode::Both, 120.0, 1.28, 6.5),
        (RulerMode::Both, 100.0, 1.92, 7.0),
    ] {
        let mut timeline = sample();
        timeline.set_ruler_mode(mode);
        timeline.set_bpm(bpm);
        let l = timeline.layout(&t, area);
        let y = l.lane_y(0) + l.row * 0.5;
        let drag = |timeline: &mut Timeline, from, to| {
            assert!(timeline.input(&t, area, Event::Press(from, y)));
            assert!(timeline.input(&t, area, Event::Move(to, y)));
            assert!(timeline.input(&t, area, Event::Release));
        };

        drag(&mut timeline, l.x(10.0), l.x(10.0 + delta));
        assert_eq!(timeline.clips()[0].start, expected, "{mode:?}");
        assert_eq!(timeline.clips()[0].end, expected + 10.0, "{mode:?}");

        let mut timeline = sample();
        timeline.set_ruler_mode(mode);
        timeline.set_bpm(bpm);
        drag(&mut timeline, l.x(5.0) + 1.0, l.x(5.0 + delta) + 1.0);
        assert_eq!(timeline.clips()[0].start, expected, "{mode:?}");
        assert_eq!(timeline.clips()[0].end, 15.0, "{mode:?}");
    }
}

#[test]
fn selecting_a_clip_keeps_an_existing_off_grid_edge() {
    let t = Tokens::new(Theme::Night, BASE);
    let mut timeline = sample();
    timeline.clips[0].start = 5.2;
    let l = timeline.layout(&t, AREA);
    let (x, y) = (l.x(10.0), l.lane_y(0) + l.row * 0.5);
    assert!(timeline.input(&t, AREA, Event::Press(x, y)));
    assert!(timeline.input(&t, AREA, Event::Move(x, y)));
    assert!(timeline.input(&t, AREA, Event::Release));
    assert_eq!(timeline.clips()[0].start, 5.2);
}

#[test]
fn lane_texts_read_along_their_lane_and_are_never_picked() {
    let mut timeline = Timeline::new(
        30.0,
        vec!["Shots".into(), "Action".into()],
        vec![
            Clip { lane: 0, label: "one".into(), start: 0.0, end: 10.0 },
            Clip { lane: 0, label: "two".into(), start: 10.0, end: 30.0 },
        ],
    );
    timeline.set_lane_texts(vec![
        LaneText { lane: 1, label: "Walks in.".into(), start: 0.0, end: 10.0, bright: false },
        LaneText { lane: 1, label: "Looks up.".into(), start: 10.0, end: 30.0, bright: true },
        LaneText { lane: 4, label: "no lane".into(), start: 0.0, end: 1.0, bright: false },
    ]);
    assert_eq!(timeline.lane_texts().len(), 2, "a text on a lane the timeline lacks is left out");
    for theme in [Theme::Night, Theme::Day] {
        let t = Tokens::new(theme, BASE);
        let mut list = DrawList::new(0.5);
        timeline.draw(&mut list, &t, AREA);
        let labels = list.texts();
        assert!(labels.contains(&"Action") && labels.contains(&"Walks in.") && labels.contains(&"Looks up."));
    }
    let t = Tokens::new(Theme::Night, BASE);
    let rects = timeline.lane_text_rects(&t, AREA);
    let clip = timeline.clip_rects(&t, AREA)[0].unwrap();
    let text = rects[0].unwrap();
    assert!(text.y > clip.y && (text.x - clip.x).abs() < 0.5, "under its clip, on the next lane");
    // a press on a text picks nothing and starts no drag of a clip
    timeline.input(&t, AREA, Event::Press(text.x + text.w * 0.5, text.y + text.h * 0.5));
    timeline.input(&t, AREA, Event::Move(text.x + text.w * 0.5 + 40.0, text.y + text.h * 0.5));
    timeline.input(&t, AREA, Event::Release);
    assert_eq!(timeline.clips()[0].start, 0.0);
    assert_eq!(timeline.clips()[1].start, 10.0);
    assert_eq!(timeline.take_cut_edit(), None);
}
