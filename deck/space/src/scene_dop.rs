//! A scene's camera in an editor (the DOP panel): shots set from the view, the lens, the trolley track and its points,
//! the named moves, a phone's take kept as a move (with its end as a shot), how long a phone may go without a pose. Every change goes through `SceneEdit::change`: the core's checks refuse it in their words.
use crate::scene_camera::{Ease, EyeAxis, Length, Lens, MoveDef, MoveKind, MoveSpec, Phones, SceneCamera, ShotDef, Source, Take, Track, TrackPoint};
use deck_ui::filter::{open_admits, Fact};
use crate::scene_edit::SceneEdit;
use deck_core::{curve::Curve, units::Unit};

/// a typed target address as stored: written back as the one parser reads it (`scene:nave>x` → `scene:nave > x`), what it
/// refuses kept as typed for the checks to name; empty is none
fn target(typed: &str) -> Option<String> {
    let typed = typed.trim();
    (!typed.is_empty()).then(|| crate::rig::address::Aim::parse(typed).map_or_else(|_| typed.to_string(), |a| a.to_string()))
}

impl SceneEdit {
    /// the scene's camera as edited (none yet: the default)
    pub fn camera(&self) -> SceneCamera {
        self.doc.camera.clone().unwrap_or_default()
    }

    fn camera_change(&mut self, f: impl FnOnce(&mut SceneCamera) -> Result<(), String>) -> Result<(), String> {
        self.change(|d| {
            let mut c = d.camera.take().unwrap_or_default();
            let r = f(&mut c);
            d.camera = (c != SceneCamera::default()).then_some(c);
            r
        })
    }

    pub fn set_source(&mut self, source: Source) -> Result<(), String> {
        self.camera_change(|c| {
            c.source = source;
            Ok(())
        })
    }

    /// a shot taken from the view (its id is made here): its place among the shots
    pub fn add_shot(&mut self, shot: ShotDef) -> Result<usize, String> {
        let mut at = 0;
        self.camera_change(|c| {
            let id = c.free_id("shot");
            c.shots.push(ShotDef { id, ..shot });
            at = c.shots.len() - 1;
            Ok(())
        })?;
        Ok(at)
    }

    /// shot `i` set to `view` – its id, label, aim, focus and phones stay
    pub fn set_shot(&mut self, i: usize, view: ShotDef) -> Result<(), String> {
        self.camera_change(|c| {
            let s = c.shots.get_mut(i).ok_or("no such shot")?;
            let lens = Lens { focus: s.lens.focus, ..view.lens };
            *s = ShotDef { id: s.id.clone(), label: s.label.clone(), aim: s.aim.clone(), focus_on: s.focus_on.clone(), phones: s.phones.clone(), lens, ..view };
            Ok(())
        })
    }

    /// what shot `i` aims at by target address (none: its own `target`), checked by the core
    pub fn set_aim(&mut self, i: usize, aim: Option<&str>) -> Result<(), String> {
        self.camera_change(|c| {
            let s = c.shots.get_mut(i).ok_or("no such shot")?;
            s.aim = aim.and_then(target);
            Ok(())
        })
    }

    /// what shot `i` keeps in focus by address (none: its lens's focus distance), checked by the core
    pub fn set_focus_on(&mut self, i: usize, on: Option<&str>) -> Result<(), String> {
        self.camera_change(|c| {
            let s = c.shots.get_mut(i).ok_or("no such shot")?;
            s.focus_on = on.and_then(target);
            Ok(())
        })
    }

    /// phones may take shot `i`, or the primary camera (none), or no longer: opened to anyone with the code, or closed
    pub fn set_phones(&mut self, shot: Option<usize>, open: bool) -> Result<(), String> {
        self.camera_change(|c| {
            *phones_of(c, shot)? = open.then(Phones::default);
            Ok(())
        })
    }

    /// one fact of who may take shot `i`'s camera (none: the primary camera) on or off – the one condition control, any one
    /// fact; only the guest left is no filter, anyone with the code
    pub fn phones_fact(&mut self, shot: Option<usize>, fact: &Fact) -> Result<(), String> {
        self.camera_change(|c| {
            let p = phones_of(c, shot)?.as_mut().ok_or("no phone takes this camera")?;
            let mut a = p.admits.clone().unwrap_or_else(open_admits);
            fact.flip_admits(&mut a);
            p.admits = (a != open_admits()).then_some(a);
            Ok(())
        })
    }

    /// how long a phone holding shot `i`'s camera (none: the primary camera's) may go without a pose before it returns
    /// (ms); none = only Leave, a take-over or the conductor frees it
    pub fn set_release(&mut self, shot: Option<usize>, ms: Option<u64>) -> Result<(), String> {
        self.camera_change(|c| {
            phones_of(c, shot)?.as_mut().ok_or("no phone takes this camera")?.release_ms = ms;
            Ok(())
        })
    }

    pub fn remove_shot(&mut self, i: usize) -> Result<(), String> {
        self.camera_change(|c| {
            if i >= c.shots.len() {
                return Err("no such shot".into());
            }
            c.shots.remove(i);
            Ok(())
        })
    }

    /// the lens of shot `i`, or of the camera itself (none)
    pub fn set_lens(&mut self, shot: Option<usize>, lens: Lens) -> Result<(), String> {
        self.camera_change(|c| {
            match shot {
                Some(i) => c.shots.get_mut(i).ok_or("no such shot")?.lens = lens,
                None => c.lens = lens,
            }
            Ok(())
        })
    }

    /// the eye height of shot `i` (level at its aim, the bird looking down), or of the primary camera (none), `height` m
    /// above a floor at `floor`
    pub fn set_height(&mut self, shot: Option<usize>, height: f32, floor: f32) -> Result<(), String> {
        self.camera_change(|c| {
            match shot {
                Some(i) => {
                    let s = c.shots.get_mut(i).ok_or("no such shot")?;
                    *s = s.at_height(height, floor);
                }
                None => c.height = height,
            }
            Ok(())
        })
    }

    /// a straight track between two points
    pub fn add_track(&mut self, start: [f32; 3], end: [f32; 3]) -> Result<(), String> {
        self.camera_change(|c| {
            c.track = Some(Track::between(start, end));
            Ok(())
        })
    }

    pub fn remove_track(&mut self) -> Result<(), String> {
        self.camera_change(|c| {
            c.track = None;
            Ok(())
        })
    }

    /// a point halfway between point `i` and the next: its place
    pub fn add_track_point(&mut self, i: usize) -> Result<usize, String> {
        self.camera_change(|c| {
            let t = c.track.as_mut().ok_or("the scene has no track")?;
            let (a, b) = (t.points.get(i).ok_or("no such point")?.at, t.points.get(i + 1).ok_or("no point after it")?.at);
            t.points.insert(i + 1, TrackPoint::at([(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5]));
            Ok(())
        })?;
        Ok(i + 1)
    }

    pub fn move_track_point(&mut self, i: usize, at: [f32; 3]) -> Result<(), String> {
        self.camera_change(|c| {
            c.track.as_mut().and_then(|t| t.points.get_mut(i)).ok_or("no such point")?.at = at;
            Ok(())
        })
    }

    /// point `i`'s Bézier handle (none = smooth through its neighbours)
    pub fn set_handle(&mut self, i: usize, handle: Option<[f32; 3]>) -> Result<(), String> {
        self.camera_change(|c| {
            c.track.as_mut().and_then(|t| t.points.get_mut(i)).ok_or("no such point")?.handle = handle;
            Ok(())
        })
    }

    /// when the fly-through reaches point `i` (none: by the track's length), checked by the core
    pub fn set_point_time(&mut self, i: usize, time: Option<Length>) -> Result<(), String> {
        self.camera_change(|c| {
            c.track.as_mut().and_then(|t| t.points.get_mut(i)).ok_or("no such point")?.time = time;
            Ok(())
        })
    }

    /// every point's time counted in `unit` at `bpm` and `per_bar` (a track's times share one unit), in one change
    pub fn set_track_unit(&mut self, unit: Unit, per_bar: u32, bpm: f64) -> Result<(), String> {
        self.camera_change(|c| {
            let t = c.track.as_mut().ok_or("the scene has no track")?;
            for p in &mut t.points {
                if let Some(l) = p.time {
                    p.time = Some(l.to_unit(unit, per_bar, bpm).ok_or("a time that cannot be counted in that unit")?);
                }
            }
            Ok(())
        })
    }

    /// the ease of the way to point `i` (none: an even speed)
    pub fn set_point_ease(&mut self, i: usize, ease: Option<Ease>) -> Result<(), String> {
        self.camera_change(|c| {
            c.track.as_mut().and_then(|t| t.points.get_mut(i)).ok_or("no such point")?.ease = ease;
            Ok(())
        })
    }

    /// a point between start and end taken out (the track keeps its two ends)
    pub fn remove_track_point(&mut self, i: usize) -> Result<(), String> {
        self.camera_change(|c| {
            let t = c.track.as_mut().ok_or("the scene has no track")?;
            if i == 0 || i + 1 >= t.points.len() {
                return Err("the track's start and end stay – remove the track instead".into());
            }
            t.points.remove(i);
            Ok(())
        })
    }

    /// a named move to shot `to`: its place among the moves
    pub fn add_move(&mut self, spec: MoveSpec, to: &str) -> Result<usize, String> {
        let mut at = 0;
        let stem = match spec.kind {
            MoveKind::CraneDown | MoveKind::CraneUp => "crane",
            MoveKind::DollyZoom => "vertigo",
            MoveKind::Rack => "rack",
            MoveKind::Fly => "fly",
            k => k.word(),
        }
        .replace(' ', "_");
        self.camera_change(|c| {
            let id = c.free_id(&stem);
            c.moves.push(MoveDef { id, to: to.to_string(), spec, then: None });
            at = c.moves.len() - 1;
            Ok(())
        })?;
        Ok(at)
    }

    /// A phone's take kept as a move (LIVE-CAMERAS.md §7): `take<n>`, ending on its own shot `take<n>_end` – `end`, where
    /// the take stopped (its id is made here). Its place among the moves.
    pub fn add_take(&mut self, take: Take, end: ShotDef) -> Result<usize, String> {
        let mut at = 0;
        let length = take.length().ok_or("a take has two keys at least")?;
        self.camera_change(|c| {
            let id = (1..).map(|i| format!("take{i}")).find(|id| [id.clone(), format!("{id}_end")].iter().all(|x| c.shot(x).is_none() && c.find_move(x).is_none())).unwrap_or_default();
            let to = format!("{id}_end");
            c.shots.push(ShotDef { id: to.clone(), ..end });
            let spec = MoveSpec { length, take: Some(take), ..MoveSpec::of(MoveKind::Take) };
            c.moves.push(MoveDef { id, to, spec, then: None });
            at = c.moves.len() - 1;
            Ok(())
        })?;
        Ok(at)
    }

    /// A take's Reduce: move `i`'s take to fewer keys, the eye within `tolerance` metres of it as it was (scene_camera.rs
    /// `Take::reduced`); its length and its ends stay.
    pub fn reduce_take(&mut self, i: usize, tolerance: f32) -> Result<(), String> {
        self.camera_change(|c| {
            let m = c.moves.get_mut(i).ok_or("no such move")?;
            let take = m.spec.take.as_mut().filter(|_| m.spec.kind == MoveKind::Take).ok_or("this move is no take")?;
            *take = take.reduced(tolerance)?;
            Ok(())
        })
    }

    pub fn set_take_eye_curve(&mut self, id: &str, axis: EyeAxis, curve: Curve) -> Result<(), String> {
        self.camera_change(|camera| {
            let take = camera.moves.iter_mut().find(|m| m.id == id && m.spec.kind == MoveKind::Take)
                .and_then(|m| m.spec.take.as_mut()).ok_or("no such take")?;
            take.eye_curves.insert(axis.id().into(), curve);
            Ok(())
        })
    }

    pub fn set_move(&mut self, i: usize, m: MoveDef) -> Result<(), String> {
        self.camera_change(|c| {
            *c.moves.get_mut(i).ok_or("no such move")? = m;
            Ok(())
        })
    }

    pub fn remove_move(&mut self, i: usize) -> Result<(), String> {
        self.camera_change(|c| {
            if i >= c.moves.len() {
                return Err("no such move".into());
            }
            let id = c.moves.remove(i).id;
            for m in &mut c.moves {
                if m.then.as_deref() == Some(id.as_str()) {
                    m.then = None;
                }
            }
            Ok(())
        })
    }
}

/// who may take shot `i`'s camera, or the primary camera's (none)
fn phones_of(c: &mut SceneCamera, shot: Option<usize>) -> Result<&mut Option<Phones>, String> {
    match shot {
        Some(i) => Ok(&mut c.shots.get_mut(i).ok_or("no such shot")?.phones),
        None => Ok(&mut c.phones),
    }
}

#[cfg(test)]
mod tests {
    use crate::scene_camera::*;
    use crate::scene::NodeDef;
    use crate::scene_document::SceneDocument;
    use crate::scene_edit::SceneEdit;
    use deck_core::units::Unit;
    use crate::scene_resolve::{core_rigs, no_sets};

    fn view(yaw: f32) -> ShotDef {
        ShotDef { id: String::new(), label: Default::default(), target: [0.0, 1.0, 0.0], yaw, pitch: 10.0, distance: 3.0, lens: Lens::default(), aim: None, focus_on: None, phones: None }
    }

    /// #680 unit 2: with the toon's book at hand, another scene's target is checked against that scene's entry
    #[test]
    fn another_scene_s_target_is_checked_against_the_book_on_a_change() {
        let mut doc = SceneDocument::new("duet", "Duet", vec!["catpope".into()]);
        doc.recast(&["character:catpope".into()]);
        let (mut e, _) = SceneEdit::open(doc, None, &core_rigs, &no_sets).unwrap();
        e.add_shot(view(10.0)).unwrap();
        e.set_aim(0, Some("scene:nave > ghost")).unwrap();
        assert_eq!(e.camera().shots[0].aim.as_deref(), Some("scene:nave > ghost"), "no book: checked where nave plays");
        e.set_aim(0, None).unwrap();
        let book = crate::rig::book::Book::parse(
            r#"{"address_book":2,"toon":"catpope","version":"v","source":"en","entries":[
                {"ref":"scene:nave","address":"scene:nave","kind":"scene","name":"nave","labels":{},"origin":{"key":"scene:nave","state":"published"},"aims":["left","character:catpope"]}]}"#,
        )
        .unwrap();
        e.book = Some(std::sync::Arc::new(book));
        e.set_aim(0, Some("scene:nave > left")).unwrap();
        e.set_focus_on(0, Some("scene:nave > character:catpope")).unwrap();
        assert!(e.set_aim(0, Some("scene:nave > ghost")).unwrap_err().contains("'ghost', which is not in scene nave"));
        assert!(e.set_focus_on(0, Some("scene:crypt > left")).unwrap_err().contains("no published scene crypt"));
        assert_eq!(e.camera().shots[0].aim.as_deref(), Some("scene:nave > left"), "a refused change leaves the document");
    }

    #[test]
    fn shots_lens_track_and_moves_are_edited_and_refused_in_the_core_s_words() {
        let mut doc = SceneDocument::new("duet", "Duet", vec!["catpope".into()]);
        doc.recast(&["character:catpope".into()]);
        let (mut e, _) = SceneEdit::open(doc, None, &core_rigs, &no_sets).unwrap();
        assert_eq!(e.doc.camera, None);
        assert_eq!(e.add_shot(view(10.0)), Ok(0));
        assert_eq!(e.add_shot(view(-40.0)), Ok(1));
        assert_eq!(e.camera().shots.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["shot1", "shot2"]);
        e.set_shot(0, view(25.0)).unwrap();
        assert_eq!((e.camera().shots[0].id.as_str(), e.camera().shots[0].yaw), ("shot1", 25.0), "set from the view: the id stays");
        e.set_lens(Some(1), Lens::orthographic(6.0)).unwrap();
        assert!(e.set_lens(Some(1), Lens::focal(2.0)).unwrap_err().contains("focal length"), "the core's words");
        e.set_lens(Some(0), Lens { focus: Some(5.0), ..Lens::default() }).unwrap();
        e.set_focus_on(0, Some("character:catpope")).unwrap();
        e.set_shot(0, view(30.0)).unwrap();
        assert_eq!((e.camera().shots[0].lens.focus, e.camera().shots[0].focus_on.as_deref()), (Some(5.0), Some("character:catpope")), "set from the view: the focus stays");
        assert!(e.set_lens(Some(0), Lens { focus: Some(-1.0), ..Lens::default() }).unwrap_err().contains("the focus is"), "the core's words");
        assert!(e.set_focus_on(0, Some("ghost")).unwrap_err().contains("no holder"));
        e.set_aim(0, Some("scene:nave>spot:altar")).unwrap();
        assert_eq!(e.camera().shots[0].aim.as_deref(), Some("scene:nave > spot:altar"), "another scene's spot, in its written form");
        assert!(e.set_aim(0, Some("scene:duet > ghost")).unwrap_err().contains("'ghost', which is no holder"), "its own scene by name");
        e.set_focus_on(0, Some("deck:left>character:catpope")).unwrap();
        assert_eq!(e.camera().shots[0].focus_on.as_deref(), Some("deck:left > character:catpope"), "#1242: another deck's, said where it plays");
        e.set_aim(0, Some(" ")).unwrap();
        assert_eq!(e.camera().shots[0].aim, None);
        let rack = e.add_move(MoveSpec::of(MoveKind::Rack), "shot1").unwrap();
        assert_eq!(e.camera().moves[rack].id, "rack1");
        e.remove_move(rack).unwrap();
        e.add_track([-2.0, 1.5, 3.0], [2.0, 1.5, 3.0]).unwrap();
        assert_eq!(e.add_track_point(0), Ok(1));
        e.move_track_point(1, [0.0, 2.5, 1.0]).unwrap();
        e.set_handle(1, Some([1.0, 0.0, 0.0])).unwrap();
        assert!(e.remove_track_point(0).is_err(), "the start stays");
        e.set_point_time(1, Some(Length::Bars(2.0))).unwrap();
        e.set_point_ease(1, Some(Ease::Out)).unwrap();
        assert!(e.set_point_time(0, Some(Length::Bars(1.0))).unwrap_err().contains("the start has no time"), "the core's words");
        assert!(e.set_point_time(2, Some(Length::Bars(1.0))).unwrap_err().contains("arrives before"));
        assert_eq!(e.camera().track.unwrap().points[1].time, Some(Length::Bars(2.0)));
        e.add_track_point(1).unwrap();
        e.set_point_time(2, Some(Length::Bars(3.0))).unwrap();
        e.set_track_unit(Unit::Seconds, 4, 120.0).unwrap();
        let times: Vec<_> = e.camera().track.unwrap().points.iter().map(|p| p.time).collect();
        assert_eq!(times, [None, Some(Length::Seconds(4.0)), Some(Length::Seconds(6.0)), None], "all the times in one unit, at the tempo");
        e.set_track_unit(Unit::Beats, 4, 120.0).unwrap();
        assert_eq!(e.camera().track.unwrap().points[2].time, Some(Length::Beats(12.0)));
        e.remove_track_point(2).unwrap();
        e.set_track_unit(Unit::Bars, 4, 120.0).unwrap();
        let fly = e.add_move(MoveSpec::of(MoveKind::Fly), "shot2").unwrap();
        assert!(e.set_point_time(1, Some(Length::Bars(4.0))).unwrap_err().contains("arrives at or after the move's end"), "the move's end is not a point's arrival");
        assert_eq!(e.camera().track.unwrap().points[1].time, Some(Length::Bars(2.0)), "a refused change leaves the track");
        let crane = e.add_move(MoveSpec::of(MoveKind::CraneDown), "shot1").unwrap();
        assert_eq!(e.camera().moves[crane].id, "crane1");
        let mut m = e.camera().moves[fly].clone();
        m.then = Some("crane1".into());
        e.set_move(fly, m).unwrap();
        assert!(e.remove_shot(1).unwrap_err().contains("no shot of the camera"), "a move ends on it");
        assert!(e.remove_track().unwrap_err().contains("has none"), "a fly-through runs on it");
        e.remove_move(crane).unwrap();
        assert_eq!(e.camera().moves[0].then, None, "a chain to a removed move ends");
        let played = e.resolved(&core_rigs, &no_sets).unwrap().scene;
        assert_eq!(played.camera, e.doc.camera, "the stage plays it");
        assert!(e.changed());
    }

    #[test]
    fn a_timed_track_point_is_checked_at_the_scene_tempo() {
        let mut doc = SceneDocument::new("duet", "Duet", vec!["catpope".into()]);
        doc.recast(&["character:catpope".into()]);
        let mut tempo = toml::Table::new();
        tempo.insert("bpm".into(), toml::Value::Float(240.0));
        tempo.insert("beats".into(), toml::Value::Integer(4));
        doc.nodes.push(NodeDef { id: "tempo".into(), kind: "tempo".into(), params: tempo });
        let (mut e, _) = SceneEdit::open(doc, None, &core_rigs, &no_sets).unwrap();
        e.add_shot(view(10.0)).unwrap();
        e.add_shot(view(-40.0)).unwrap();
        e.add_track([-2.0, 1.5, 3.0], [2.0, 1.5, 3.0]).unwrap();
        e.add_track_point(0).unwrap();
        e.add_move(MoveSpec::of(MoveKind::Fly), "shot2").unwrap();
        let refusal = e.set_point_time(1, Some(Length::Seconds(5.0))).unwrap_err();
        assert!(refusal.contains("arrives at or after the move's end"), "{refusal}");
    }

    /// the DOP panel's access row: a phone may take the primary camera or a shot, who by the one condition control
    #[test]
    fn phones_are_let_take_a_camera_and_who_is_set_by_its_facts() {
        use deck_ui::filter::Fact;
        let mut doc = SceneDocument::new("duet", "Duet", vec!["catpope".into()]);
        doc.recast(&["character:catpope".into()]);
        let (mut e, _) = SceneEdit::open(doc, None, &core_rigs, &no_sets).unwrap();
        e.add_shot(view(10.0)).unwrap();
        assert!(e.phones_fact(None, &Fact::Account(protocol::Account::Member)).is_err(), "closed: nobody to admit");
        e.set_phones(None, true).unwrap();
        e.set_phones(Some(0), true).unwrap();
        assert_eq!(e.camera().phones, Some(Phones::default()), "open to anyone with the code");
        e.phones_fact(Some(0), &Fact::Account(protocol::Account::Member)).unwrap();
        assert_eq!(e.camera().shots[0].phones.as_ref().and_then(|p| p.admits.as_ref()).and_then(|a| a.account.clone()), Some(vec![protocol::Account::Guest, protocol::Account::Member]));
        e.phones_fact(Some(0), &Fact::Account(protocol::Account::Guest)).unwrap();
        assert_eq!(e.camera().shots[0].phones.as_ref().and_then(|p| p.admits.as_ref()).and_then(|a| a.account.clone()), Some(vec![protocol::Account::Member]), "members only");
        e.set_shot(0, view(30.0)).unwrap();
        assert!(e.camera().shots[0].phones.is_some(), "set from the view: who may take it stays");
        e.set_phones(None, false).unwrap();
        assert_eq!(e.camera().phones, None);
        let played = e.resolved(&core_rigs, &no_sets).unwrap().scene;
        assert_eq!(played.camera, e.doc.camera, "the stage plays it");
    }

    /// the DOP panel's Reduce on a recorded take: a walk with a corner keeps its ends and the corner, and stays a take
    #[test]
    fn a_take_is_reduced_to_a_few_keys() {
        let mut doc = SceneDocument::new("duet", "Duet", vec!["catpope".into()]);
        doc.recast(&["character:catpope".into()]);
        let (mut e, _) = SceneEdit::open(doc, None, &core_rigs, &no_sets).unwrap();
        // 2 m right over 2 s, then 1 m back over 1 s, turning 20 degrees on the way back, a key every 50 ms
        let keys = (0..=60)
            .map(|i| {
                let t = i as f32 / 20.0;
                let (x, yaw) = if t <= 2.0 { (t, 0.0) } else { (2.0 - (t - 2.0), (t - 2.0) * 20.0) };
                TakeKey { at: [x, 1.6, 4.0], yaw, pitch: 0.0, time: Length::Seconds(t) }
            })
            .collect();
        let i = e.add_take(Take { keys, ..Take::default() }, view(0.0)).unwrap();
        e.reduce_take(i, 0.01).unwrap();
        let take = e.camera().moves[i].spec.take.clone().unwrap();
        let times: Vec<f32> = take.keys.iter().map(|k| k.time.value()).collect();
        assert!(times.len() < 61 / 3 && times.contains(&2.0), "the corner stays, the straight ways go: {times:?}");
        assert_eq!((times[0], times[times.len() - 1]), (0.0, 3.0));
        assert_eq!(e.camera().moves[i].spec.length, Length::Seconds(3.0));
        assert!(e.reduce_take(i, -1.0).is_err());
        assert!(e.reduce_take(9, 0.01).unwrap_err().contains("no such move"));
    }

    #[test]
    fn an_edited_take_channel_saves_and_plays_on_its_recorded_time_base() {
        use deck_core::curve::{Mode, TimeBase};
        use crate::scene_camera::TakeCurves;

        let mut doc = SceneDocument::new("duet", "Duet", vec!["catpope".into()]);
        doc.recast(&["character:catpope".into()]);
        let (mut edit, _) = SceneEdit::open(doc, None, &core_rigs, &no_sets).unwrap();
        let key = |x, beats| TakeKey { at: [x, 1.6, 4.0], yaw: 0.0, pitch: 0.0, time: Length::Beats(beats) };
        let raw = Take { keys: vec![key(0.0, 0.0), key(1.0, 2.0), key(2.0, 4.0)], ..Take::default() };
        edit.add_take(raw.clone(), view(0.0)).unwrap();
        let mut x = raw.eye_curve(EyeAxis::X).unwrap();
        assert_eq!(x.time_base(), TimeBase::Beats);
        let id = x.keys()[0].id;
        assert!(x.set_mode(id, Mode::Step));
        edit.set_take_eye_curve("take1", EyeAxis::X, x.clone()).unwrap();
        let json = serde_json::to_string(&edit.doc).unwrap();
        let reloaded = SceneDocument::parse_json(&json).unwrap();
        let camera = reloaded.camera.unwrap();
        let take = camera.find_move("take1").unwrap().spec.take.as_ref().unwrap();
        assert_eq!(take.eye_curve(EyeAxis::X).unwrap(), x);
        assert_eq!(take.keys, raw.keys);
        assert_eq!(TakeCurves::of(take).unwrap().at(0.25).0, [0.0, 1.6, 4.0]);
        assert_eq!(take.reduced(0.01).unwrap().eye_curve(EyeAxis::X).unwrap(), x);

        let mut invalid = x.clone();
        invalid.insert(5.0, 5.0).unwrap();
        assert!(edit.set_take_eye_curve("take1", EyeAxis::X, invalid).is_err());
        assert_eq!(serde_json::to_string(&edit.doc).unwrap(), json);
    }

    /// a phone's release time in the access row; a take kept as a move ending on its own shot, refused when malformed
    #[test]
    fn a_release_time_is_set_and_a_take_is_kept_as_a_move_on_its_own_end_shot() {
        let mut doc = SceneDocument::new("duet", "Duet", vec!["catpope".into()]);
        doc.recast(&["character:catpope".into()]);
        let (mut e, _) = SceneEdit::open(doc, None, &core_rigs, &no_sets).unwrap();
        assert!(e.set_release(None, Some(5000)).is_err(), "no phone takes it: nothing to release");
        e.set_phones(None, true).unwrap();
        e.set_release(None, Some(5000)).unwrap();
        assert_eq!(e.camera().phones.and_then(|p| p.release_ms), Some(5000));
        e.set_release(None, None).unwrap();
        assert_eq!(e.camera().phones, Some(Phones::default()));
        let key = |x: f32, t: f32| TakeKey { at: [x, 1.6, 4.0], yaw: 0.0, pitch: 0.0, time: Length::Beats(t) };
        let take = Take { keys: vec![key(0.0, 0.0), key(1.0, 2.0), key(2.0, 4.0)], ..Take::default() };
        e.add_shot(view(0.0)).unwrap();
        let i = e.add_take(take.clone(), view(0.0)).unwrap();
        let cam = e.camera();
        let m = &cam.moves[i];
        assert_eq!((m.id.as_str(), m.to.as_str(), m.spec.kind, m.spec.length), ("take1", "take1_end", MoveKind::Take, Length::Beats(4.0)));
        assert!(cam.shot("take1_end").is_some(), "it ends on its own shot");
        assert_eq!(e.add_take(take.clone(), view(0.0)).map(|i| e.camera().moves[i].id.clone()), Ok("take2".into()));
        let bad = Take { keys: vec![key(0.0, 0.0), key(1.0, 0.0)], ..Take::default() };
        assert!(e.add_take(bad, view(0.0)).unwrap_err().contains("follow each other in time"));
        let played = e.resolved(&core_rigs, &no_sets).unwrap().scene;
        assert_eq!(played.camera, e.doc.camera, "the stage plays it");
    }
}
