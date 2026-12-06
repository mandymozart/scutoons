//! A chapter's webtoon scenes as one list (@scutoons/content webtoon.ts): the story scenes in reading order, each with
//! its representations of kind `webtoon`.

use crate::json::{Json, Seg};

/// where a webtoon scene lives in its chapter (webtoon.ts `WebtoonSpot`)
#[derive(Clone, Debug)]
pub struct WebtoonSpot<'a> {
    /// the webtoon scene
    pub scene: &'a Json,
    /// index of its story scene in `scenes`
    pub story: usize,
    /// index in its story scene's `representations`
    pub rep: usize,
    /// `['scenes', story, 'representations', rep]`
    pub path: Vec<Seg>,
}

/// `webtoonSpots` (webtoon.ts): every webtoon scene of the chapter with its place, in story order
pub fn webtoon_spots(chapter: Option<&Json>) -> Vec<WebtoonSpot<'_>> {
    let mut out = Vec::new();
    let Some(chapter) = chapter else { return out };
    let Some(scenes) = chapter.get("scenes").and_then(Json::as_array) else { return out };
    for (story, s) in scenes.iter().enumerate() {
        let Some(reps) = s.get("representations").and_then(Json::as_array) else { continue };
        for (rep, r) in reps.iter().enumerate() {
            if r.is_object() && r.get("kind").and_then(Json::as_str) == Some("webtoon") {
                out.push(WebtoonSpot {
                    scene: r,
                    story,
                    rep,
                    path: vec!["scenes".into(), story.into(), "representations".into(), rep.into()],
                });
            }
        }
    }
    out
}
