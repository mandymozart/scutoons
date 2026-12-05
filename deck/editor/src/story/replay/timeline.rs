use super::{mid, App, ChapterKey, Level, MouseButton, Pick, ShotKey, CHAPTER, INSIDE, SCENE};
use deck_kit::base::draw::Rect;
use deck_kit::editor::timeline::Event;
use serde_json::Value;

const FIELD: &str = "camera.shot.sb-25-1.distance";
const LAST: u64 = 23;

impl App {
    pub(in crate::story) fn replay_story_timeline(
        &mut self,
        frames: u64,
        reopen: bool,
    ) -> Result<(), String> {
        let last = if reopen { 9 } else { LAST };
        if frames != last + 1 {
            return Err(format!(
                "Story timeline replay requires --frames {}",
                last + 1
            ));
        }
        let shot = |id: &str| {
            Pick::Shot(ShotKey {
                scene: SCENE.into(),
                shot: id.into(),
            })
        };
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(
                &Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()),
                true,
                MouseButton::Left,
            )?,
            5 => self.story_click(&Pick::Scene(SCENE.into()), true, MouseButton::Right)?,
            6 => self.choose_story_menu(INSIDE)?,
            7 => self.story_click(
                &Pick::Representation("story-25-blocking".into()),
                true,
                MouseButton::Left,
            )?,
            8 if reopen => self.story_click(&shot("sb-25-1"), false, MouseButton::Left)?,
            9 if reopen => {
                self.check_story_timeline()?;
                println!("Story timeline reopened the stored Cat Pope cut");
            }
            8 => {
                self.expect_story_level(&Level::Shots(SCENE.into()))?;
                self.timeline_control("Beats", 0)?;
            }
            9 => {
                self.timeline_control("Bpm", 0)?;
                self.timeline_type("96")?;
            }
            10 => {
                let p = self.timeline_probe()?;
                if p["mode"] != "Beats" || p["bpm"] != 96.0 {
                    return Err("Kit BPM request was not retained".into());
                }
                self.timeline_control("Time", 0)?;
            }
            11 => self.timeline_control("Both", 0)?,
            12 => self.timeline_control("Tap", 1_000_000_000)?,
            13 => {
                if self.timeline_probe()?["bpm"] != 96.0 {
                    return Err("The first tap changed the tempo".into());
                }
                self.timeline_control("Tap", 1_750_000_000)?;
            }
            14 => self.timeline_move_shot(true)?,
            15 => {
                let p = self.timeline_probe()?;
                if p["bpm"] != 80.0 || p["mode"] != "Both" || p["clips"][0]["id"] != "sb-25-1" {
                    return Err("B7 tap or shot cancellation was lost".into());
                }
                self.timeline_move_shot(false)?;
            }
            16 => {
                let p = self.timeline_probe()?;
                let r = rect(&p["clips"][0]["rect"])?;
                let x = r.x + r.w - 2.0;
                let y = mid(r).1;
                let offset = axis(&p, 2.27)? - axis(&p, 3.0)?;
                self.timeline_press((x, y), 0);
                self.story_timeline_input(Event::Move(x + offset, y));
                self.story_timeline_input(Event::Release);
            }
            17 => self.story_click(&shot("sb-25-1"), false, MouseButton::Left)?,
            18 => {
                let p = self.timeline_probe()?;
                self.timeline_click(mid(rect(&key(&p)?["header"])?), 0);
            }
            19 => {
                let p = self.timeline_probe()?;
                let r = rect(&p["keyInput"])?;
                if !self.story_timeline_input(Event::AddKeyAt(axis(&p, 3.03)?, mid(r).1)) {
                    return Err("The DOP distance key row missed Insert".into());
                }
            }
            20 => self.timeline_control("Curve", 0)?,
            21 => {
                self.timeline_control("Step", 0)?;
                self.timeline_control("Retime", 0)?;
            }
            22 => {
                self.timeline_control("Scale", 0)?;
                self.timeline_type("1")?;
                self.timeline_control("Offset", 0)?;
                self.timeline_type("0.75")?;
                self.timeline_control("Apply", 0)?;
                let p = self.timeline_probe()?;
                let at = mid(rect(&p["media"][0]["grip"])?);
                self.timeline_press(at, 0);
                self.story_timeline_input(Event::Move(
                    at.0 + axis(&p, 1.5)? - axis(&p, 0.75)?,
                    at.1,
                ));
                self.story_timeline_input(Event::Release);
            }
            LAST => {
                self.check_story_timeline()?;
                let saved = self
                    .story_editor
                    .story
                    .saved_fixture()
                    .ok_or("No Story saves")?;
                let path = self
                    .args
                    .screenshot
                    .as_ref()
                    .ok_or("Pass --screenshot in the replay directory")?
                    .with_file_name("native-saved.json");
                std::fs::write(&path, saved).map_err(|why| why.to_string())?;
                println!("Story timeline saved the Cat Pope cut");
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn timeline_probe(&self) -> Result<Value, String> {
        self.story_editor
            .controls
            .timeline_probe()
            .ok_or_else(|| "No drawn Story timeline".into())
    }

    fn timeline_press(&mut self, at: (f32, f32), ns: u64) {
        let native = &mut self.story_editor;
        native.controls.press_at(&mut native.story, at, false, ns);
    }

    fn timeline_click(&mut self, at: (f32, f32), ns: u64) {
        self.timeline_press(at, ns);
        self.story_timeline_input(Event::Release);
    }

    pub(super) fn timeline_control(&mut self, name: &str, ns: u64) -> Result<(), String> {
        let p = self.timeline_probe()?;
        self.timeline_click(
            mid(rect(&p["controls"][name]).map_err(|_| format!("No kit {name} control"))?),
            ns,
        );
        Ok(())
    }

    fn timeline_type(&mut self, text: &str) -> Result<(), String> {
        let host = &mut self.story_editor;
        if host
            .controls
            .timeline_key(&mut host.story, "a", false, true)
            && text.chars().all(|ch| {
                host.controls.timeline_key(
                    &mut host.story,
                    ch.encode_utf8(&mut [0; 4]),
                    false,
                    false,
                )
            })
            && host
                .controls
                .timeline_key(&mut host.story, "Enter", false, false)
        {
            return Ok(());
        }
        Err(format!("The kit refused {text}"))
    }

    fn timeline_move_shot(&mut self, cancel: bool) -> Result<(), String> {
        let p = self.timeline_probe()?;
        let at = mid(rect(&p["clips"][1]["rect"])?);
        self.timeline_press(at, 0);
        self.story_timeline_input(Event::Move(axis(&p, 0.5)?, at.1));
        self.story_timeline_input(if cancel {
            Event::Cancel
        } else {
            Event::Release
        });
        Ok(())
    }

    fn check_story_timeline(&mut self) -> Result<(), String> {
        let p = self.timeline_probe()?;
        let lane = key(&p)?;
        let curve = &lane["curve"]["key"][1];
        let shot_row = rect(&p["clips"][0]["rect"])?;
        let song_row = rect(&p["media"][0]["grip"])?;
        let video_row = rect(&p["media"][1]["grip"])?;
        if p["bpm"] != 80.0
            || p["clips"][0]["id"] != "sb-25-2"
            || p["clips"][0]["start"] != 0.0
            || p["clips"][0]["end"] != 2.25
            || p["clips"][1]["id"] != "sb-25-1"
            || p["clips"][1]["start"] != 2.25
            || p["clips"][1]["end"] != 6.25
            || lane["valueUnit"] != "m"
            || curve["id"] != 1
            || !near(&curve["value"], 9.7957)
            || curve["time"] != 3.75
            || curve["mode"] != "step"
            || p["media"][0]["start"] != 1.5
            || p["media"][1]["start"] != 2.25
            || mid(shot_row).1 >= mid(song_row).1
            || mid(song_row).1 >= mid(video_row).1
        {
            return Err(
                "The drawn Story timeline did not reopen the expected cut, key and media".into(),
            );
        }
        let ruler = rect(&p["ruler"])?;
        self.timeline_click((axis(&p, 2.375)?, mid(ruler).1), 0);
        let media = self.timeline_probe()?;
        if media["media"][0]["waveform"] != true
            || !near(&media["media"][0]["source"], 0.875)
            || !near(&media["media"][1]["source"], 0.125)
            || !media["media"][1]["frame"].is_number()
        {
            return Err("The Story lanes did not scrub the fixture waveform and video".into());
        }
        self.timeline_click((axis(&p, 4.5)?, mid(ruler).1), 0);
        let gap = self.timeline_probe()?;
        if !gap["media"]
            .as_array()
            .is_some_and(|lanes| lanes.iter().all(|lane| lane["source"].is_null()))
        {
            return Err("Expected both media lanes to be outside source coverage".into());
        }
        Ok(())
    }
}

fn near(value: &Value, expected: f64) -> bool {
    value.as_f64().is_some_and(|number| (number - expected).abs() < 0.0001)
}

pub(super) fn rect(value: &Value) -> Result<Rect, String> {
    let [x, y, w, h]: [f32; 4] =
        serde_json::from_value(value.clone()).map_err(|why| why.to_string())?;
    Ok(Rect { x, y, w, h })
}

pub(super) fn axis(probe: &Value, time: f64) -> Result<f32, String> {
    let r = rect(&probe["ruler"])?;
    let [first, span]: [f64; 2] =
        serde_json::from_value(probe["view"].clone()).map_err(|why| why.to_string())?;
    Ok(r.x + ((time - first) / span) as f32 * r.w)
}

fn key(probe: &Value) -> Result<&Value, String> {
    probe["keys"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["field"] == FIELD))
        .ok_or_else(|| format!("No DOP key lane {FIELD}"))
}
