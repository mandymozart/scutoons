use super::*;
use crate::autosave::tests::waiting;
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::{Theme, Tokens, BASE};
use deck_ui::story_editor::{hit, ChapterKey, Pick, Read};
use serde_json::json;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read as _, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const CHAPTER: &str = "entities/chapter:catpope:3";
const BASE_ROW: &str = "scenes/blocking";
const NEW_ROW: &str = "scenes/catpope-3-25-scene-1";

/// what a PUT meets beside the server's own rule
#[derive(Clone, Copy, PartialEq)]
enum Trouble {
    /// refused, nothing stored
    Refused,
    /// stored, but the answer is lost
    Unanswered,
}

#[derive(Default)]
struct Store {
    /// the newest version of each document: its save id and content
    docs: BTreeMap<String, (u64, Value)>,
    saves: u64,
    trouble: Vec<(&'static str, Trouble)>,
    /// the PUTs in their order: path, base, whether it was stored
    puts: Vec<(String, Value, bool)>,
}

impl Store {
    fn keep(&mut self, path: &str, mut content: Value) -> u64 {
        self.saves += 1;
        if path.starts_with("scenes/") {
            content["version"] = json!(self.docs.get(path).map_or(0, |(_, d)| d["version"].as_u64().unwrap_or(0)) + 1);
        }
        self.docs.insert(path.into(), (self.saves, content));
        self.saves
    }

    /// EntityStore::save: a save whose base is not the newest version is a 409, a first one has none
    fn put(&mut self, path: &str, body: &Value) -> Option<(u16, Value)> {
        let latest = self.docs.get(path).map(|(id, _)| *id);
        let trouble = self.trouble.iter().position(|(p, _)| *p == path).map(|i| self.trouble.remove(i).1);
        let stored = trouble != Some(Trouble::Refused) && body["base"].as_u64() == latest;
        self.puts.push((path.into(), body["base"].clone(), stored));
        if trouble == Some(Trouble::Refused) {
            return Some((500, json!({ "error": "down" })));
        }
        if !stored {
            return Some((409, json!({ "error": "conflict", "latest": { "id": latest } })));
        }
        if path == CHAPTER {
            for rep in body["content"]["scenes"][0]["representations"].as_array().unwrap() {
                let row = rep["ref"].as_str().unwrap().replacen("scene:", "scenes/", 1);
                assert!(self.docs.contains_key(&row), "the chapter names {row} before it exists");
            }
        }
        let id = self.keep(path, body["content"].clone());
        (trouble != Some(Trouble::Unanswered)).then(|| (200, json!({ "version": { "id": id } })))
    }
}

fn serve(store: Arc<Mutex<Store>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/api", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut r = BufReader::new(stream);
            let (mut first, mut length) = (String::new(), 0usize);
            r.read_line(&mut first).unwrap();
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = v.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            r.read_exact(&mut body).unwrap();
            let mut words = first.split_whitespace();
            let (method, path) = (words.next().unwrap(), words.next().unwrap());
            let path = path.trim_start_matches("/api/").split('?').next().unwrap();
            let answer = match method {
                "PUT" => store.lock().unwrap().put(path, &serde_json::from_slice(&body).unwrap()),
                _ => Some(match store.lock().unwrap().docs.get(path) {
                    Some((id, doc)) => (200, json!({ "content": doc, "version": { "id": id } })),
                    None => (404, json!({})),
                }),
            };
            let Some((code, answer)) = answer else { continue };
            let answer = answer.to_string();
            let _ = write!(r.into_inner(), "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len());
        }
    });
    base
}

fn key() -> ChapterKey {
    ChapterKey::parse("chapter:catpope:3").unwrap()
}

fn blocking() -> Value {
    json!({ "format": 2, "id": "blocking", "toons": ["catpope"], "node": [{ "id": "space", "kind": "space" }],
        "camera": { "shot": [{ "id": "wide", "target": [0, 1, 0], "yaw": 0, "pitch": 5, "distance": 6 }] } })
}

fn chapter() -> Value {
    json!({ "number": 3, "title": { "en": "Three" }, "scenes": [{ "id": "story-25", "canon": "blocking", "representations": [{ "id": "blocking", "kind": "scene", "ref": "scene:blocking" }] }] })
}

/// the editor's Story on a server that keeps the API's rule, the blocking picked
struct Bench {
    store: Arc<Mutex<Store>>,
    api: String,
    native: Native,
}

impl Bench {
    fn new(trouble: &[(&'static str, Trouble)]) -> Bench {
        let mut store = Store { trouble: trouble.to_vec(), ..Store::default() };
        store.keep(BASE_ROW, blocking());
        store.keep(CHAPTER, chapter());
        let store = Arc::new(Mutex::new(store));
        let mut bench = Bench { api: serve(store.clone()), store, native: Native::new(None) };
        bench.load();
        bench.native.story.open_chapter(key());
        bench.native.story.pick(Pick::Scene("story-25".into()));
        bench.native.story.pick(Pick::Representation("blocking".into()));
        bench
    }

    /// the chapter as the server has it
    fn load(&mut self) {
        let (id, doc) = self.store.lock().unwrap().docs[CHAPTER].clone();
        self.native.story.receive_versioned(&Read::Chapter(key()), doc, Some(id)).unwrap();
    }

    /// the drawn plus, pressed
    fn plus(&mut self) {
        let mut hits = Vec::new();
        let area = Rect { x: 0.0, y: 0.0, w: 400.0, h: 600.0 };
        self.native.story.draw_tree(&mut DrawList::new(0.5), &Tokens::new(Theme::Night, BASE), (area, area), (-1.0, -1.0), &mut hits);
        let (r, _) = hits.iter().find(|(_, pick)| *pick == Pick::Add).expect("the footer's plus is live");
        let pick = hit(&hits, r.x + r.w * 0.5, r.y + r.h * 0.5).unwrap();
        assert_eq!(self.native.story.pick(pick), None);
    }

    fn until(&mut self, done: impl Fn(&Bench) -> bool) {
        let mut more = waiting();
        while !done(self) {
            assert!(more(), "nothing came of it: {:?}", self.native.story.status);
            let api = self.api.clone();
            self.native.poll_make(&api);
            self.native.poll_timeline(&api);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn puts(&self) -> Vec<(String, Value, bool)> {
        self.store.lock().unwrap().puts.clone()
    }

    fn refs(&self) -> Vec<String> {
        let store = self.store.lock().unwrap();
        store.docs[CHAPTER].1["scenes"][0]["representations"].as_array().unwrap().iter().map(|r| r["ref"].as_str().unwrap().to_string()).collect()
    }

    fn picked(&self) -> &str {
        self.native.story.selection().unwrap().1.id()
    }
}

#[test]
fn the_plus_saves_the_scene_then_the_chapter_that_names_it() {
    let mut b = Bench::new(&[]);
    // the blocking moved on since this editor read it: the new row has seen the newest
    b.store.lock().unwrap().keep(BASE_ROW, blocking());
    b.plus();
    assert!(!b.native.story.can_add(), "one press makes one scene");
    b.until(|b| b.refs().len() == 2 && b.native.story.can_add());
    assert_eq!(b.puts(), [(NEW_ROW.to_string(), Value::Null, true), (CHAPTER.to_string(), json!(2), true)]);
    assert_eq!(b.refs(), ["scene:blocking", "scene:catpope-3-25-scene-1"]);
    assert_eq!(b.picked(), "story-25-scene-1");
    let row = b.store.lock().unwrap().docs[NEW_ROW].1.clone();
    assert_eq!((&row["based"]["on"], &row["based"]["seen"]), (&json!("blocking"), &json!(2)));
    assert_eq!(b.store.lock().unwrap().docs[BASE_ROW].0, 3, "nothing was written to the blocking");
}

#[test]
fn a_refused_scene_leaves_the_chapter_alone_and_an_unanswered_one_is_taken_up_again() {
    for (trouble, second) in [(Trouble::Refused, Value::Null), (Trouble::Unanswered, json!(3))] {
        let mut b = Bench::new(&[(NEW_ROW, trouble)]);
        b.plus();
        b.until(|b| b.native.making.is_none() && b.native.story.can_add());
        assert!(b.native.story.status.is_some(), "why it was not made");
        assert_eq!(b.puts().len(), 1, "no chapter was sent");
        assert_eq!((b.refs().len(), b.picked()), (1, "blocking"));
        b.plus();
        b.until(|b| b.refs().len() == 2);
        assert_eq!(b.puts()[1], (NEW_ROW.to_string(), second, true), "the same row, on the version the server has");
        assert_eq!(b.store.lock().unwrap().docs.len(), 3, "no second row");
    }
}

#[test]
fn a_taken_id_is_never_written_over() {
    let mut b = Bench::new(&[]);
    let theirs = json!({ "format": 2, "id": "catpope-3-25-scene-1", "toons": ["catpope"], "based": { "on": "blocking", "seen": 1 } });
    b.store.lock().unwrap().keep(NEW_ROW, theirs);
    b.plus();
    b.until(|b| b.refs().len() == 2);
    assert_eq!(b.refs()[1], "scene:catpope-3-25-scene-2");
    assert_eq!(b.store.lock().unwrap().docs[NEW_ROW].0, 3, "their scene stays at their save");
}

#[test]
fn a_chapter_conflict_keeps_the_made_scene_for_the_reloaded_chapter() {
    let mut b = Bench::new(&[]);
    let mut theirs = chapter();
    theirs["title"]["en"] = json!("Theirs");
    b.store.lock().unwrap().keep(CHAPTER, theirs);
    b.plus();
    b.until(|b| b.native.story.timeline_needs_reload(&Read::Chapter(key())));
    assert_eq!(b.refs().len(), 1);
    b.load();
    b.until(|b| b.refs().len() == 2);
    let store = b.store.lock().unwrap();
    assert_eq!(store.docs[CHAPTER].1["title"]["en"], "Theirs");
    assert_eq!(store.puts.iter().filter(|(path, ..)| path == NEW_ROW).count(), 1, "the scene is made once");
}

#[test]
fn the_scene_lands_in_the_chapter_it_was_asked_for() {
    let mut b = Bench::new(&[]);
    b.plus();
    let other = ChapterKey::parse("chapter:catpope:4").unwrap();
    b.native.story.receive_versioned(&Read::Chapter(other.clone()), json!({ "number": 4, "scenes": [] }), Some(90)).unwrap();
    b.native.story.open_chapter(other);
    b.until(|b| b.refs().len() == 2);
    assert!(b.puts().iter().all(|(path, ..)| path == NEW_ROW || path == CHAPTER));
    assert!(b.native.story.selection().is_none(), "what is open now is not touched");
}

#[test]
fn the_plus_rests_on_anything_but_a_scene_and_a_fixture_session_makes_one_too() {
    let mut b = Bench::new(&[]);
    b.native.story.pick(Pick::Scene("story-25".into()));
    assert!(!b.native.story.can_add());

    let mut native = Native::new(None);
    let text = json!({ "toons": [], "details": {}, "chapters": { "chapter:catpope:3": chapter() }, "scenes": { "scene:blocking": blocking() } }).to_string();
    native.stage.scene.load_fixture(&text).unwrap();
    native.story.load_native_fixture(&text).unwrap();
    native.fixture = true;
    native.story.open_chapter(key());
    native.story.pick(Pick::Scene("story-25".into()));
    native.story.pick(Pick::Representation("blocking".into()));
    native.story.pick(Pick::Add);
    native.poll_make("");
    native.poll_timeline("");
    assert_eq!(native.story.stage_scene(), Some("scene:catpope-3-25-scene-1"));
    native.stage.scene.prepare(Some("scene:catpope-3-25-scene-1"));
    assert_eq!((native.stage.scene.cameras(), native.stage.scene.status()), (&["wide".to_string()][..], None), "the stage shows it on the blocking");
    let saved: Value = serde_json::from_str(&native.story.saved_fixture().unwrap()).unwrap();
    assert_eq!(saved["scenes"]["scene:catpope-3-25-scene-1"]["based"]["on"], "blocking");
}
