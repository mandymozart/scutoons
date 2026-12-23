//! The sequence core in the reader: the served chapter in, the core's answers out as JSON. It moves bytes only; what
//! comes next and what to prepare are deck-sequence's.
use deck_sequence::containers::of_served_chapter;
use deck_sequence::{Budget, Cursor, Driver, End, Sequence};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

/// One chapter's sequence, as the reader walks it.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct ChapterSequence {
    seq: Sequence,
}

impl ChapterSequence {
    /// The reader's chapter (its JSON as served); refused when it does not read as a chapter.
    pub fn read(chapter: &str) -> Result<Self, String> {
        let value: serde_json::Value = serde_json::from_str(chapter).map_err(|e| e.to_string())?;
        let mut seq = of_served_chapter(&value).map_err(|e| e.to_string())?;
        if let Some(number) = value.get("nextChapter").and_then(serde_json::Value::as_u64) {
            seq.end = Some(End { to: format!("chapter:{number}"), auto: false });
        }
        Ok(Self { seq })
    }

    /// The sequence: its address and steps.
    pub fn sequence_json(&self) -> String {
        serde_json::to_string(&self.seq).unwrap_or_default()
    }

    /// The step a webtoon scene is, by its id.
    pub fn step_of(&self, id: &str) -> Option<u32> {
        self.seq.index(id).map(|i| i as u32)
    }

    /// What follows step `at` (none: the reader stands on no step yet): `{ to, why, auto }`.
    pub fn next_json(&self, at: Option<u32>) -> String {
        serde_json::to_string(&self.seq.next_from(at.map(|i| i as usize))).unwrap_or_default()
    }

    /// What to prepare, keep and release around step `at`, given the steps the reader `held`.
    pub fn window_json(&self, at: u32, ahead: u32, behind: u32, held: &[u32]) -> String {
        let cursor = Cursor::new(Driver::Reader, at as usize);
        let held: Vec<usize> = held.iter().map(|&i| i as usize).collect();
        let budget = Budget { ahead: ahead as usize, behind: behind as usize };
        serde_json::to_string(&self.seq.window(&cursor, budget, &held)).unwrap_or_default()
    }
}

/// The lettering core in the reader (#1112): one slice `dialog` entry in, the laid-out set out as
/// JSON – the same deck-story Parley engine the Story cells raster. The reader draws the lines it
/// gets back as DOM text (screen readers, search); where a line wraps and how far a fixed box
/// shrinks is the core's say, not CSS's.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct Lettering {
    inner: deck_story::lettering::Lettering,
}

impl Lettering {
    /// `dialog` as JSON (its text the reader's evaluated string or `text[]`), laid out for a slice
    /// of `w` × `h` px: `{ fit, px, lineHeight, pad, content, lines }`; "" when it reads as no box.
    pub fn set_json(&mut self, dialog: &str, w: f32, h: f32) -> String {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(dialog) else { return String::new() };
        let Some(spec) = deck_story::lettering::spec(&value, None) else { return String::new() };
        self.inner.set_json(&spec, (w, h))
    }
}

impl Default for Lettering {
    fn default() -> Self {
        Self { inner: deck_story::lettering::Lettering::new() }
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl Lettering {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Lettering {
        Lettering::default()
    }

    pub fn set(&mut self, dialog: &str, w: f32, h: f32) -> String {
        self.set_json(dialog, w, h)
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl ChapterSequence {
    #[wasm_bindgen(constructor)]
    pub fn new(chapter: &str) -> Result<ChapterSequence, JsError> {
        Self::read(chapter).map_err(|e| JsError::new(&e))
    }

    pub fn sequence(&self) -> String {
        self.sequence_json()
    }

    pub fn step(&self, id: &str) -> Option<u32> {
        self.step_of(id)
    }

    pub fn next(&self, at: Option<u32>) -> String {
        self.next_json(at)
    }

    pub fn window(&self, at: u32, ahead: u32, behind: u32, held: &[u32]) -> String {
        self.window_json(at, ahead, behind, held)
    }
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn reveal_bindings(group: &str, event: Option<String>, placement: Option<String>) -> String {
    let Ok(group) = serde_json::from_str(group) else { return "[]".into() };
    let event = match event {
        Some(value) => match serde_json::from_str(&value) { Ok(event) => Some(event), Err(_) => return "[]".into() },
        None => None,
    };
    serde_json::to_string(&deck_story::reveal::bindings(&group, event.as_ref(), placement.as_deref())).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAPTER: &str = r#"{ "number": 3, "title": "Feilchen", "scenes": [
        { "id": "story-1", "representations": [
            { "kind": "webtoon", "id": "a", "continues": true, "slices": [] },
            { "kind": "webtoon", "id": "b", "slices": [], "end": { "target": { "type": "chapter", "value": 4 } } } ],
          "picks": [ { "by": "webtoon", "rep": "a" }, { "by": "webtoon", "rep": "b" } ] },
        { "id": "story-2", "representations": [ { "kind": "webtoon", "id": "c", "slices": [] } ],
          "picks": [ { "by": "webtoon", "rep": "c" } ] } ] }"#;

    #[test]
    fn the_reader_asks_the_core_in_json() {
        let seq = ChapterSequence::read(CHAPTER).unwrap();
        assert_eq!(seq.step_of("c"), Some(2));
        assert_eq!(seq.next_json(None), r#"{"to":{"step":0},"why":"order","auto":false}"#);
        assert_eq!(seq.next_json(Some(0)), r#"{"to":{"away":"chapter:4"},"why":"authored","auto":false}"#);
        assert_eq!(seq.next_json(Some(2)), r#"{"to":"end","why":"sequenceEnd","auto":false}"#);
        assert_eq!(seq.window_json(0, 1, 0, &[2]), r#"{"prepare":[0,1],"keep":[],"release":[2],"away":"chapter:4"}"#);
        assert!(seq.sequence_json().contains(r#""address":"chapter:3""#));
    }

    #[test]
    fn what_does_not_read_as_a_chapter_is_refused() {
        assert!(ChapterSequence::read("{").is_err());
        assert!(ChapterSequence::read(r#"{ "scenes": [ { "id": "story-1" } ] }"#).is_err());
    }

    #[test]
    fn the_reader_s_text_boxes_set_like_the_story_s() {
        // #1112: one dialog in, the same Parley set out that the Story cells raster
        let mut lettering = Lettering::default();
        let out = lettering.set_json(
            r#"{"rect":{"x":5,"y":5,"width":60},"text":["Zeus sends","the rain"],"variant":"narration"}"#,
            390.0,
            624.0,
        );
        let set: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(set["lines"].as_array().unwrap().len(), 2);
        assert_eq!(set["lines"][0]["text"], "Zeus sends");
        assert!(set["px"].as_f64().unwrap() > 0.0);
        // a dialog that reads as no box answers ""
        assert_eq!(lettering.set_json(r#"{"rect":{"x":0,"y":0}}"#, 390.0, 624.0), "");
    }

    #[test]
    fn the_supplied_chapter_end_is_in_next_and_window() {
        let mut chapter: serde_json::Value = serde_json::from_str(CHAPTER).unwrap();
        chapter["nextChapter"] = 5.into();
        let seq = ChapterSequence::read(&chapter.to_string()).unwrap();
        assert_eq!(seq.next_json(Some(0)), r#"{"to":{"away":"chapter:4"},"why":"authored","auto":false}"#);
        assert_eq!(seq.next_json(Some(2)), r#"{"to":{"away":"chapter:5"},"why":"sequenceEnd","auto":false}"#);
        assert_eq!(seq.window_json(2, 1, 0, &[]), r#"{"prepare":[2],"keep":[],"release":[],"away":"chapter:5"}"#);
    }
}
