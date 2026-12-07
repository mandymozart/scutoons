//! The story tree's level addresses – the breadcrumb's steps and a weave's contexts, enters and far ends
//! (spore-network `Level.address`, #763, research/redesign/NETWORK.md). One grammar with deck-space
//! `rig/address.rs` (RULES A14): a kind word, a colon, what it names, `/` down the levels:
//!
//! ```text
//! level   := "network" · "toon:" <toon> · "season:" <toon> "/" <n> · chapter
//! chapter := "chapter:" <toon> "/" [ <season> "/" ] <n> [ "/g" <g> [ "/s" <s> ] ]
//! ```
//!
//! `chapter:catpope/2/8/g0/s1` is chapter 8 of Cat Pope's season 2, its first webtoon scene's second slice. A
//! level names a place in the story tree, not a document – the stored chapter's key stays `chapter:<toon>:<n>`
//! (story.rs). `network` is the root above every scope (the universe of toons).
use std::fmt;

/// One step of the story tree, or the root above it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Level {
    /// `network` – the root: every toon (the Spores tab's universe)
    Network,
    /// `toon:<toon>` – one toon: its seasons and unseasoned chapters
    Toon { toon: String },
    /// `season:<toon>/<n>` – one season of a toon
    Season { toon: String, season: u32 },
    /// `chapter:<toon>/<n>` or `chapter:<toon>/<season>/<n>`, down to a group `/g<g>` and its slice `/s<s>`
    Chapter { toon: String, season: Option<u32>, chapter: u32, group: Option<u32>, slice: Option<u32> },
}

impl Level {
    /// A chapter's level address (`chapter:<toon>/<n>`, with the season `chapter:<toon>/<s>/<n>`); the group and
    /// slice are set on the result, they write as `/g<g>` `/s<s>`.
    pub fn chapter(toon: &str, chapter: u32, season: Option<u32>) -> Level {
        Level::Chapter { toon: toon.to_string(), season, chapter, group: None, slice: None }
    }

    /// `text` is a level of the story tree, or says why it is none.
    pub fn parse(text: &str) -> Result<Level, String> {
        if text == "network" {
            return Ok(Level::Network);
        }
        let bad = |what: &str| format!("'{text}' is no story level ({what})");
        let Some((kind, rest)) = text.split_once(':') else { return Err(bad("<kind>:<id>[/…]")) };
        match kind {
            "toon" if !rest.is_empty() && !rest.contains('/') => Ok(Level::Toon { toon: rest.to_string() }),
            "season" => {
                let Some((toon, n)) = rest.split_once('/') else { return Err(bad("a season is season:<toon>/<n>")) };
                let season = number(n).ok_or_else(|| bad("the season's number is digits"))?;
                Ok(Level::Season { toon: toon.to_string(), season })
            }
            "chapter" => {
                let mut parts = rest.split('/');
                let toon = parts.next().unwrap_or_default();
                if toon.is_empty() {
                    return Err(bad("the toon is missing"));
                }
                let mut numbers = Vec::new();
                let (mut group, mut slice) = (None, None);
                for part in parts.by_ref() {
                    if let Some(g) = part.strip_prefix('g') {
                        group = Some(number(g).ok_or_else(|| bad("the group's number is digits"))?);
                        slice = match parts.next() {
                            Some(s) => Some(s.strip_prefix('s').and_then(number).ok_or_else(|| bad("the slice's number is /s<n>"))?),
                            None => None,
                        };
                        if parts.next().is_some() {
                            return Err(bad("nothing follows a slice"));
                        }
                        break;
                    }
                    match number(part) {
                        Some(n) => numbers.push(n),
                        None => return Err(bad("a chapter's levels are numbers, /g<group> and /s<slice>")),
                    }
                    if numbers.len() > 2 {
                        return Err(bad("at most <season>/<chapter>"));
                    }
                }
                match (numbers.as_slice(), group, slice) {
                    ([chapter], g, s) => Ok(Level::Chapter { toon: toon.to_string(), season: None, chapter: *chapter, group: g, slice: s }),
                    ([season, chapter], g, s) => Ok(Level::Chapter { toon: toon.to_string(), season: Some(*season), chapter: *chapter, group: g, slice: s }),
                    _ => Err(bad("the chapter's number is missing")),
                }
            }
            _ => Err(bad("the kinds are network, toon, season and chapter")),
        }
    }

    /// the level's fields as they travel the wasm boundary (`{ kind, toon?, season?, chapter?, group?, slice? }`)
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            Level::Network => serde_json::json!({ "kind": "network" }),
            Level::Toon { toon } => serde_json::json!({ "kind": "toon", "toon": toon }),
            Level::Season { toon, season } => serde_json::json!({ "kind": "season", "toon": toon, "season": season }),
            Level::Chapter { toon, season, chapter, group, slice } => {
                let mut v = serde_json::json!({ "kind": "chapter", "toon": toon, "chapter": chapter });
                let map = v.as_object_mut().unwrap();
                if let Some(season) = season {
                    map.insert("season".into(), (*season).into());
                }
                if let Some(group) = group {
                    map.insert("group".into(), (*group).into());
                }
                if let Some(slice) = slice {
                    map.insert("slice".into(), (*slice).into());
                }
                v
            }
        }
    }

    /// the level the JSON names (`to_json`'s inverse); refused when it names no level
    pub fn of_json(v: &serde_json::Value) -> Result<Level, String> {
        let toon = |v: &serde_json::Value| -> Result<String, String> {
            v.get("toon").and_then(serde_json::Value::as_str).filter(|s| !s.is_empty() && !s.contains('/')).map(String::from).ok_or_else(|| "a level's toon is a word".to_string())
        };
        let number = |v: &serde_json::Value, field: &str| -> Result<Option<u32>, String> {
            match v.get(field) {
                None | Some(serde_json::Value::Null) => Ok(None),
                Some(n) => n.as_u64().and_then(|n| u32::try_from(n).ok()).map(Some).ok_or_else(|| format!("a level's {field} is a number")),
            }
        };
        let number_req = |v: &serde_json::Value, field: &str| number(v, field)?.ok_or_else(|| format!("a level's {field} is missing"));
        match v.get("kind").and_then(serde_json::Value::as_str) {
            Some("network") => Ok(Level::Network),
            Some("toon") => Ok(Level::Toon { toon: toon(v)? }),
            Some("season") => Ok(Level::Season { toon: toon(v)?, season: number_req(v, "season")? }),
            Some("chapter") => {
                let (group, slice) = (number(v, "group")?, number(v, "slice")?);
                if slice.is_some() && group.is_none() {
                    return Err("a slice sits under its group".to_string());
                }
                Ok(Level::Chapter { toon: toon(v)?, season: number(v, "season")?, chapter: number_req(v, "chapter")?, group, slice })
            }
            _ => Err("a story level's kind is network, toon, season or chapter".to_string()),
        }
    }
}

/// digits and nothing else, a level's number
fn number(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Level::Network => write!(f, "network"),
            Level::Toon { toon } => write!(f, "toon:{toon}"),
            Level::Season { toon, season } => write!(f, "season:{toon}/{season}"),
            Level::Chapter { toon, season, chapter, group, slice } => {
                match season {
                    Some(season) => write!(f, "chapter:{toon}/{season}/{chapter}")?,
                    None => write!(f, "chapter:{toon}/{chapter}")?,
                }
                if let Some(group) = group {
                    write!(f, "/g{group}")?;
                }
                if let Some(slice) = slice {
                    write!(f, "/s{slice}")?;
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_story_tree_is_one_grammar() {
        let cases = [
            ("network", Level::Network),
            ("toon:catpope", Level::Toon { toon: "catpope".into() }),
            ("season:catpope/2", Level::Season { toon: "catpope".into(), season: 2 }),
            ("chapter:catpope/8", Level::chapter("catpope", 8, None)),
            ("chapter:catpope/2/8", Level::chapter("catpope", 8, Some(2))),
            ("chapter:catpope/8/g3", Level::Chapter { toon: "catpope".into(), season: None, chapter: 8, group: Some(3), slice: None }),
            ("chapter:sandbox/2/8/g0/s1", Level::Chapter { toon: "sandbox".into(), season: Some(2), chapter: 8, group: Some(0), slice: Some(1) }),
        ];
        for (text, level) in cases {
            assert_eq!(Level::parse(text), Ok(level.clone()), "{text}");
            assert_eq!(level.to_string(), text, "{text}");
            assert_eq!(Level::of_json(&level.to_json()), Ok(level), "{text}");
        }
    }

    #[test]
    fn what_is_no_level_and_why() {
        for text in ["", "universe", "toon:", "toon:a/b", "season:catpope", "season:catpope/x", "chapter:catpope",
            "chapter:/8", "chapter:catpope/1/2/3", "chapter:catpope/8/s1", "chapter:catpope/8/g", "chapter:catpope/8/g1/x",
            "season:catpope/1/extra", "scene:nave"] {
            assert!(Level::parse(text).is_err(), "{text}");
        }
        assert_eq!(Level::parse("chapter:catpope/8/g1/s"), Err("'chapter:catpope/8/g1/s' is no story level (the slice's number is /s<n>)".to_string()));
    }

    #[test]
    fn the_fields_write_back_as_the_level() {
        assert_eq!(Level::chapter("catpope", 8, None).to_string(), "chapter:catpope/8");
        assert_eq!(Level::chapter("catpope", 8, Some(2)).to_string(), "chapter:catpope/2/8");
        assert!(Level::of_json(&serde_json::json!({ "kind": "chapter", "toon": "a", "chapter": 3, "slice": 1 })).is_err(), "a slice sits under its group");
        assert_eq!(Level::of_json(&serde_json::json!({ "kind": "chapter", "toon": "a", "chapter": 3, "group": 0, "slice": 1 })).unwrap().to_string(), "chapter:a/3/g0/s1");
    }
}
