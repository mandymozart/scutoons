use crate::{panels, show, App};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_ui::story_editor::{self as view, ChapterKey, Hits, Pick, Read, Story};
use serde_json::Value;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};

const PANELS: [deck_kit::editor::floats::Spec; 4] = [
    view::STORY_PANEL, view::INSPECTOR_PANEL, panels::HOME[0], panels::HOME[1],
];

type Reading = (Read, Receiver<Result<Value, String>>);

pub struct Native {
    story: Story,
    pub panels: panels::Panels,
    hits: Hits,
    reads: Vec<Reading>,
    fixture: bool,
}

impl Native {
    pub fn new(fixture: Option<&Path>) -> Self {
        let mut story = Story::default();
        if let Some(file) = fixture {
            if let Err(why) = std::fs::read_to_string(file).map_err(|why| why.to_string()).and_then(|text| story.load_fixture(&text)) {
                story.status = Some(format!("Story fixture: {why}"));
            }
        }
        Self { story, panels: panels::Panels::new(&PANELS), hits: Vec::new(), reads: Vec::new(), fixture: fixture.is_some() }
    }

    fn read(&mut self, what: Read, api: &show::api::Api) {
        if self.story.has(&what) || self.reads.iter().any(|(pending, _)| pending == &what) || self.fixture {
            return;
        }
        let api = api.clone();
        let request = what.clone();
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(api.read_story(&request));
        });
        self.reads.push((what, receive));
        self.story.status = Some("Loading…".into());
    }

    fn poll(&mut self) {
        self.reads.retain(|(read, receive)| {
            let reply = match receive.try_recv() {
                Ok(reply) => reply,
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => Err("Story read was interrupted".into()),
            };
            self.story.status = reply.and_then(|data| self.story.receive(read, data)).err();
            false
        });
    }

    pub fn draw(&mut self, d: &mut DrawList, t: &Tokens, (w, h): (f32, f32), top: f32, pointer: (f32, f32)) {
        self.poll();
        self.hits.clear();
        let shown = self.story.panels(t).map(|p| (p.id, p.content.0, Some(p.content.1)));
        self.panels.layout(d, t, ((w, h), top), &[], &shown);
        self.story.draw_stage(d, t, Rect { x: 0.0, y: top, w, h: h - top });
        for id in self.panels.floats.paint_order() {
            if !shown.iter().any(|p| p.0 == id) { continue; }
            if let Some(open) = self.panels.open(d, t, id, pointer, self.hits.len()) {
                if id == view::STORY_PANEL.id {
                    self.story.draw_tree(d, t, open.area, pointer, &mut self.hits);
                } else {
                    self.story.draw_inspector(d, t, open.area);
                }
                self.panels.close(d, open, &mut self.hits);
            }
        }
    }
}

impl App {
    pub(crate) fn enter_story(&mut self, chapter: Option<ChapterKey>) {
        self.workspace = show::Workspace::Story;
        self.stage.rest();
        self.scene = None;
        let api = show::api::Api::new(self.args.api.clone());
        self.story_editor.read(Read::Toons, &api);
        if let Some(key) = chapter {
            self.story_editor.story.open_chapter(key.clone());
            self.story_editor.read(Read::Toon(key.toon.clone()), &api);
            self.story_editor.read(Read::Chapter(key), &api);
        } else {
            self.story_editor.story.close_chapter();
        }
    }

    pub(crate) fn story_press(&mut self, x: f32, y: f32) -> bool {
        if self.panels().floats.covered(view::STORY_PANEL.id, x, y) { return false; }
        let Some(pick) = view::hit(&self.story_editor.hits, x, y) else { return false };
        if let Some(request) = self.story_editor.story.pick(pick) {
            let api = show::api::Api::new(self.args.api.clone());
            self.story_editor.read(request.clone(), &api);
            if let Read::Chapter(key) = request {
                let address = key.address();
                self.open_item(&address, &crate::tabs::name_of(&address));
            }
        }
        true
    }

    pub(crate) fn script_story_gesture(&mut self) -> bool {
        let (Some(frames), Some((from, representation))) = (self.args.frames, &self.args.gesture) else { return false };
        if !self.story_editor.fixture || from != "story" { return false; }
        let representation = representation.clone();
        if self.exit == 0 {
            if let Err(why) = self.replay_story_gesture(frames, &representation) {
                eprintln!("Story fixture failed on frame {}. {why}", self.frames);
                self.exit = 1;
            }
        }
        true
    }

    fn replay_story_gesture(&mut self, frames: u64, representation: &str) -> Result<(), String> {
        const FIRST_CLICK: u64 = 2;
        const FINAL_CHECK: u64 = FIRST_CLICK + 5;
        const CHAPTER: &str = "chapter:catpope:3";
        const SCENE: &str = "story-25";
        const CANON: &str = "story-25-blocking";

        if frames <= FINAL_CHECK {
            return Err(format!("--gesture story,{representation} needs at least {} frames", FINAL_CHECK + 1));
        }
        let (kind, reference) = match representation {
            "scene-25" => ("webtoon", None),
            CANON => ("scene", Some("scene:catpope-3-25-blocking")),
            _ => return Err(format!("expected scene-25 or {CANON}, got {representation}")),
        };
        if self.frames == FINAL_CHECK {
            let chapter = self.tabs.front().map(|tab| tab.key.as_str());
            let picked = self.story_editor.story.selection()
                .map(|(scene, rep)| (scene.id.as_str(), scene.canon.as_str(), rep.id(), rep.kind(), rep.reference()));
            let expected = (SCENE, CANON, representation, kind, reference);
            if chapter != Some(CHAPTER) || picked != Some(expected) {
                return Err(format!("Expected {CHAPTER} {expected:?}. Selected {chapter:?} {picked:?}."));
            }
            println!("Story fixture accepted {CHAPTER} {SCENE} {representation} ({kind}), canon {CANON}");
        } else if (FIRST_CLICK..FINAL_CHECK).contains(&self.frames) {
            let path = [
                Pick::Toon("catpope".into()),
                Pick::Season(1),
                Pick::Chapter(ChapterKey { toon: "catpope".into(), number: 3 }),
                Pick::Scene(SCENE.into()),
                Pick::Representation(representation.into()),
            ];
            let target = &path[(self.frames - FIRST_CLICK) as usize];
            if self.workspace != show::Workspace::Story {
                return Err(format!("expected Story to expose {target:?}, found {:?}", self.workspace));
            }
            let Some((rect, _)) = self.story_editor.hits.iter().find(|(_, pick)| pick == target) else {
                let visible: Vec<_> = self.story_editor.hits.iter().map(|(_, pick)| pick).collect();
                return Err(format!("No clickable row for {target:?}. Visible rows {visible:?}. Status {:?}", self.story_editor.story.status));
            };
            let (x, y) = (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
            println!("Story fixture clicking {target:?} at ({x:.1}, {y:.1})");
            self.pointer(x, y);
            self.press();
            self.release();
        }
        Ok(())
    }
}
