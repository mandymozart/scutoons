use super::*;
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::{Theme, Tokens, BASE};
use deck_kit::editor::timeline::Event;
use serde_json::json;

const CHAPTER: &str = "chapter:catpope:3";
const FIELD: &str = "camera.shot.sb-25-1.distance";

fn chapter() -> ChapterKey {
    ChapterKey::parse(CHAPTER).unwrap()
}

#[test]
fn timeline_save_uses_independent_versions_and_preserves_a_failed_proposal() {
    let mut story = Story::default();
    story
        .load_native_fixture(include_str!("fixtures/cameras.json"))
        .unwrap();
    let chapter = DraftTarget::Chapter(chapter());
    let scene = DraftTarget::Scene("fixture-main".into());
    let raw = story.timeline_document(&chapter).unwrap().clone();
    story
        .receive_versioned(&chapter.read(), raw.clone(), Some(41))
        .unwrap();
    let raw_scene = story.timeline_document(&scene).unwrap().clone();
    story
        .receive_versioned(&scene.read(), raw_scene.clone(), Some(72))
        .unwrap();
    assert!(story.edit_timeline(chapter.clone(), "Set tempo", |doc| {
        doc["timing"]["tempo"] = json!(96);
        Some(())
    }));
    assert!(story.edit_timeline(scene.clone(), "Set key", |doc| {
        doc["curve"]["camera.shot.wide.distance"] =
            json!({"time":"seconds","next":1,"key":[{"id":0,"time":1,"value":6}]});
        Some(())
    }));
    let mut saves = story.take_timeline_saves().into_iter();
    let first = saves.next().unwrap();
    let second = saves.next().unwrap();
    assert_eq!((first.base, second.base), (41, 72));
    assert!(story.edit_timeline(chapter.clone(), "Set tempo", |doc| {
        doc["timing"]["tempo"] = json!(80);
        Some(())
    }));
    assert!(story.take_timeline_saves().is_empty());
    story.finish_timeline_save(first, Ok(75));
    story.finish_timeline_save(
        second,
        Err(TimelineSaveError::Conflict { latest: Some(76) }),
    );
    let next = story.take_timeline_saves().pop().unwrap();
    assert_eq!(next.base, 75);
    assert_eq!(next.content["timing"]["tempo"], 80);
    assert!(story
        .timeline_document(&scene)
        .unwrap()
        .get("curve")
        .is_some());
    assert!(story.timeline_needs_reload(&scene.read()));
    assert!(!story.receive_scene_draft("fixture-main", raw_scene.clone(), 72).unwrap());
    assert!(story.timeline_needs_reload(&scene.read()));
    assert!(story.receive_scene_draft("fixture-main", raw_scene.clone(), 76).unwrap());
    assert!(!story.timeline_needs_reload(&scene.read()));
    assert!(!story.receive_scene_draft("fixture-main", raw_scene, 72).unwrap());
    story.finish_timeline_save(next, Err(TimelineSaveError::Failed("offline".into())));
    assert_eq!(
        story.timeline_document(&chapter).unwrap()["timing"]["tempo"],
        80
    );
    story.retry_timeline_save(&chapter);
    let retry = story.take_timeline_saves().pop().unwrap();
    assert_eq!(retry.base, 75);
    assert_eq!(retry.content["timing"]["tempo"], 80);
}

struct Replay {
    story: Story,
    controls: Controls,
    size: Rect,
}

impl Replay {
    fn new(text: &str) -> Self {
        let mut story = Story::default();
        story.load_native_fixture(text).unwrap();
        story.open_chapter(chapter());
        let mut replay = Self {
            story,
            controls: Controls::default(),
            size: Rect {
                x: 0.0,
                y: 0.0,
                w: 1600.0,
                h: 960.0,
            },
        };
        replay.draw();
        let scene = replay
            .controls
            .timeline_hits()
            .iter()
            .find(|(_, pick)| *pick == Pick::Scene("story-25".into()))
            .unwrap()
            .0;
        replay.click(center(scene));
        assert_eq!(
            replay.controls.key(&mut replay.story, Key::Enter, false),
            Some(None)
        );
        replay.draw();
        replay
    }

    fn draw(&mut self) -> Value {
        self.story.finish_fixture_timeline_saves();
        let mut draw = DrawList::new(0.5);
        self.controls.draw_native_timeline(
            &self.story,
            &mut draw,
            &Tokens::new(Theme::Night, BASE),
            self.size,
            (-1.0, -1.0),
            0.0,
        );
        self.controls.timeline_probe().unwrap()
    }

    fn input(&mut self, event: Event<'_>) -> bool {
        self.controls.timeline_input(&mut self.story, event)
    }

    fn press(&mut self, at: (f32, f32), ns: u64) {
        assert_eq!(
            self.controls.press_at(&mut self.story, at, false, ns),
            Some(None)
        );
    }

    fn click(&mut self, at: (f32, f32)) {
        self.press(at, 0);
        self.input(Event::Release);
    }

    fn control(&mut self, name: &str, ns: u64) -> Value {
        let probe = self.draw();
        self.press(center(rect(&probe["controls"][name])), ns);
        self.input(Event::Release);
        self.draw()
    }

    fn typing(&mut self, text: &str, exit: &str) -> Value {
        assert!(self
            .controls
            .timeline_key(&mut self.story, "a", false, true));
        for ch in text.chars() {
            assert!(self.controls.timeline_key(
                &mut self.story,
                ch.encode_utf8(&mut [0; 4]),
                false,
                false
            ));
        }
        assert!(self
            .controls
            .timeline_key(&mut self.story, exit, false, false));
        assert_eq!(self.story.level(), &Level::Shots("story-25".into()));
        self.draw()
    }
}

fn rect(value: &Value) -> Rect {
    let [x, y, w, h]: [f32; 4] = serde_json::from_value(value.clone()).unwrap();
    Rect { x, y, w, h }
}

fn center(r: Rect) -> (f32, f32) {
    (r.x + r.w * 0.5, r.y + r.h * 0.5)
}

fn axis(probe: &Value, time: f64) -> f32 {
    let ruler = rect(&probe["ruler"]);
    let [first, span]: [f64; 2] = serde_json::from_value(probe["view"].clone()).unwrap();
    ruler.x + ((time - first) / span) as f32 * ruler.w
}

fn field(probe: &Value) -> &Value {
    probe["keys"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["field"] == FIELD)
        .unwrap()
}

#[test]
#[ignore = "requires the local Cat Pope replay with genuine chapter, blocking and decoded B6 assets"]
fn cat_pope_timeline() {
    let fixture = std::fs::read_to_string(std::env::var("SCUTOONS_D5_REPLAY").unwrap()).unwrap();
    let mut r = Replay::new(&fixture);
    assert_eq!(r.draw()["bpm"], 100.0);
    assert_eq!(r.control("Beats", 0)["mode"], "Beats");
    r.control("Bpm", 0);
    assert_eq!(r.typing("79", "Escape")["bpm"], 100.0);
    r.control("Bpm", 0);
    assert_eq!(r.typing("96", "Enter")["bpm"], 96.0);
    assert_eq!(r.control("Time", 0)["mode"], "Time");
    assert_eq!(r.control("Both", 0)["mode"], "Both");
    assert_eq!(r.control("Tap", 1_000_000_000)["bpm"], 96.0);
    let p = r.control("Tap", 1_750_000_000);
    assert_eq!(p["bpm"], 80.0);
    let at = center(rect(&p["clips"][1]["rect"]));
    r.press(at, 0);
    r.input(Event::Move(axis(&p, 0.5), at.1));
    let before_cancel = r.story.saved_fixture();
    r.input(Event::Cancel);
    let p = r.draw();
    assert_eq!(p["clips"][0]["id"], "sb-25-1");
    assert_eq!(r.story.saved_fixture(), before_cancel);
    let at = center(rect(&p["clips"][1]["rect"]));
    r.press(at, 0);
    r.input(Event::Move(axis(&p, 0.5), at.1));
    r.input(Event::Release);
    let p = r.draw();
    assert_eq!(p["clips"][0]["id"], "sb-25-2");
    assert_eq!(p["clips"][0]["end"], 3.0);
    let r0 = rect(&p["clips"][0]["rect"]);
    let at = (r0.x + r0.w - 2.0, center(r0).1);
    r.press(at, 0);
    r.input(Event::Move(at.0 + axis(&p, 2.27) - axis(&p, 3.0), at.1));
    r.input(Event::Release);
    let p = r.draw();
    assert_eq!(p["clips"][0]["end"], 2.25);
    assert_eq!(p["clips"][1]["end"], 6.25);
    r.click(center(rect(&p["clips"][1]["rect"])));
    let p = r.draw();
    r.click(center(rect(&field(&p)["header"])));
    let p = r.draw();
    assert!(r.input(Event::AddKeyAt(
        axis(&p, 3.03),
        center(rect(&p["keyInput"])).1
    )));
    assert_eq!(field(&r.draw())["curve"]["key"][1]["time"], 3.0);
    r.control("Curve", 0);
    assert_eq!(
        field(&r.control("Step", 0))["curve"]["key"][1]["mode"],
        "step"
    );
    r.control("Retime", 0);
    r.control("Scale", 0);
    r.typing("1", "Enter");
    r.control("Offset", 0);
    r.typing("0.75", "Enter");
    let p = r.control("Apply", 0);
    assert_eq!(field(&p)["curve"]["key"][1]["time"], 3.75);
    let at = center(rect(&p["media"][0]["grip"]));
    r.press(at, 0);
    r.input(Event::Move(at.0 + axis(&p, 1.5) - axis(&p, 0.75), at.1));
    r.input(Event::Release);
    let p = r.draw();
    assert_eq!(p["media"][0]["start"], 1.5);
    assert_eq!(p["media"][1]["start"], 2.25);
    let shot_y = center(rect(&p["clips"][0]["rect"])).1;
    let song_y = center(rect(&p["media"][0]["grip"])).1;
    let video_y = center(rect(&p["media"][1]["grip"])).1;
    assert!(shot_y < song_y && song_y < video_y);
    let y = center(rect(&p["ruler"])).1;
    r.click((axis(&p, 2.375), y));
    let p = r.draw();
    assert_eq!(p["media"][0]["waveform"], true);
    assert!(p["media"][1]["frame"].is_number());
    assert!((p["media"][0]["source"].as_f64().unwrap() - 0.875).abs() < 0.0001);
    assert!((p["media"][1]["source"].as_f64().unwrap() - 0.125).abs() < 0.0001);
    r.click((axis(&p, 4.5), y));
    assert!(r.draw()["media"]
        .as_array()
        .unwrap()
        .iter()
        .all(|lane| lane["source"].is_null()));
    let saved = r.story.saved_fixture().unwrap();
    let mut reopened = Replay::new(&saved);
    let p = reopened.draw();
    assert_eq!(p["bpm"], 80.0);
    assert_eq!(p["media"][0]["start"], 1.5);
    assert_eq!(field(&p)["curve"]["key"][1]["time"], 3.75);
    if let Some(output) = std::env::var_os("SCUTOONS_D5_CAPTURE") {
        std::fs::write(std::path::Path::new(&output).join("rust-saved.json"), saved).unwrap();
    }
}
