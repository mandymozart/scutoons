//! A new slot's start and the Library's bundles, replayed (#1179 units 4 and 5, U19): `--gesture story,bundles --frames 34`
//! on `deck/ui/src/story_editor/fixtures/bundles.json` (`--story-fixture`), night or day (`--theme`). Cat Pope uses the
//! bundle "Cat Pope noir", whose new shot pictures start with "Shot picture": shot 25-1's empty picture slot opens as its
//! instance, pinned to v1. The empty video slot starts on the factory's shipped Render master, versionless. Then the
//! video slot's Library pick shows the canvases by bundle; New bundle makes "Cat Pope day",
//! "Scene to video" moves there and becomes where new video slots start, the bundle is renamed, this chapter and the
//! universe use it and the toon leaves it out.
//! Shots: `native-bundles-start.png` and `native-bundles-shelf.png`.
use super::{mid, App, ChapterKey, MouseButton, Pick, ShotKey, CHAPTER};
use crate::library::shelf::Ask;
use crate::show;
use deck_kit::editor::library::Hit;
use deck_spores::results::story as result_story;
use deck_ui::story_editor::{InspectorPress, Piece};
use winit::keyboard::{Key, NamedKey};

const SCENE: &str = "story-25";
const SHOT: &str = "shots/25-1/asset";
const VIDEO: &str = "generator:scene-to-video";
const B_LAST: u64 = 33;
pub(super) const B_START_SHOT: u64 = 9;
pub(super) const B_SHELF_SHOT: u64 = 31;

impl App {
    pub(in crate::story) fn replay_story_bundles(&mut self, frames: u64) -> Result<(), String> {
        if frames != B_LAST + 1 {
            return Err(format!("--gesture story,bundles requires --frames {}", B_LAST + 1));
        }
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(&Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()), true, MouseButton::Left)?,
            5 => self.story_click(&Pick::Scene(SCENE.into()), true, MouseButton::Left)?,
            6 => {
                if !self.story_editor.story.open_shot_canvas(&ShotKey { scene: SCENE.into(), shot: "25-1".into() }) {
                    return Err("Shot 25-1's picture slot did not open".into());
                }
            }
            8 => {
                let doc = self.story_editor.story.canvas_doc().ok_or("No chapter draft")?;
                let pin = result_story::pinned::pin(doc, SCENE, SHOT)?.ok_or_else(|| format!("The slot did not start: {:?}", self.story_editor.story.status))?;
                if result_story::canvas(doc, SCENE, SHOT) != Some("generator:shot-picture") || pin.version != "00000000000000c1" {
                    return Err(format!("The slot started on something else: {pin:?}"));
                }
                self.expect_canvas_label("Instance of Shot picture")?;
            }
            10 => self.story_click(&Pick::Representation("render".into()), true, MouseButton::Left)?,
            11 => self.inspector_click(&InspectorPress::Canvas)?,
            12 => {
                let doc = self.story_editor.story.canvas_doc().ok_or("No chapter draft")?;
                if result_story::canvas(doc, SCENE, "render") != Some("generator:render") || result_story::pinned::pin(doc, SCENE, "render")?.is_some() {
                    return Err(format!("The empty video slot did not start versionless on the shipped Render master: {:?}", self.story_editor.story.status));
                }
                self.story_editor.story.close_canvas();
                self.pick_story_piece(Piece::Video);
            }
            14 => self.press_library(|hit| *hit == Hit::Aux(6))?,
            16 => {
                let shelf = &self.library.shelf.shelf;
                let names: Vec<&str> = shelf.groups.iter().map(|group| group.name.as_str()).collect();
                let noir = &shelf.groups[0];
                let start = noir.masters.iter().find(|m| m.address == "generator:shot-picture").ok_or("Shot picture is not on the shelf")?;
                if names != ["Cat Pope noir", "Animatic, rough", "Shipped"] || start.starts.as_deref() != Some("still") || start.uses != 1 || noir.used_by != ["catpope"] {
                    return Err(format!("The shelf reads {shelf:?}"));
                }
                let shipped = &shelf.groups[2];
                let shipped_rows = shipped.masters.iter().map(|m| (m.address.as_str(), m.name.as_str(), m.starts.as_deref(), m.makes.as_deref())).collect::<Vec<_>>();
                if !shipped.factory || !shipped.here || shipped_rows != [("generator:render", "Scene to video", Some("video"), Some("video")), ("generator:ink", "Ink", None, Some("still"))] {
                    return Err(format!("The shipped factory bundle reads {shipped:?}"));
                }
                self.press_shelf(&Ask::NewBundle)?;
            }
            17 => {
                let prompt = self.scene_prompt.as_mut().ok_or("New bundle did not ask for its name")?;
                for c in "Cat Pope day".chars() {
                    let text = c.to_string();
                    prompt.key(Key::Character(text.as_str()), Some(&text), false, false);
                }
                let outcome = prompt.key(Key::Named(NamedKey::Enter), None, false, false);
                self.scene_prompt_done(outcome);
            }
            19 => self.press_shelf(&Ask::Choose(VIDEO.into()))?,
            21 => self.press_shelf(&Ask::MoveHere { bundle: "cat-pope-day".into(), master: VIDEO.into() })?,
            23 => self.press_shelf(&Ask::StartHere { bundle: "cat-pope-day".into(), master: VIDEO.into(), on: true })?,
            25 => self.press_shelf(&Ask::Rename("cat-pope-day".into()))?,
            26 => {
                let prompt = self.scene_prompt.as_mut().ok_or("Rename did not ask for the name")?;
                for c in " II".chars() {
                    let text = c.to_string();
                    prompt.key(Key::Character(text.as_str()), Some(&text), false, false);
                }
                let outcome = prompt.key(Key::Named(NamedKey::Enter), None, false, false);
                self.scene_prompt_done(outcome);
            }
            28 => self.press_shelf(&Ask::UseHere { bundle: "cat-pope-day".into(), on: true })?,
            29 => self.press_shelf(&Ask::UseUniverse { bundle: "cat-pope-day".into(), on: true })?,
            30 => self.press_shelf(&Ask::UseToon { bundle: "cat-pope-day".into(), on: false })?,
            B_LAST => {
                let shelf = &self.library.shelf.shelf;
                let day = shelf.groups.iter().find(|group| group.id == "cat-pope-day").ok_or_else(|| format!("No new bundle: {:?}", self.story_editor.story.status))?;
                let moved = day.masters.iter().map(|m| (m.address.as_str(), m.starts.as_deref())).collect::<Vec<_>>();
                if day.name != "Cat Pope day II" || moved != [(VIDEO, Some("video"))] || !day.here || !day.universe || !day.used_by.is_empty() {
                    return Err(format!("The new bundle reads {day:?}, {:?}", self.story_editor.story.status));
                }
                if shelf.groups[0].masters.iter().any(|m| m.address == VIDEO) {
                    return Err("Scene to video stayed in Cat Pope noir".into());
                }
                println!("Story bundles accepted {CHAPTER} {SCENE}: shot 25-1's empty picture started as an instance of Shot picture v1 from Cat Pope noir and the video slot started versionless on the shipped Render master; the Library's bundles made Cat Pope day, moved Scene to video there as where new video slots start, renamed it Cat Pope day II, this chapter and the universe use it and the toon leaves it out");
            }
            _ => {}
        }
        Ok(())
    }

    /// a press on the Library where its hit says, as the pointer would
    fn press_library(&mut self, want: impl Fn(&Hit) -> bool) -> Result<(), String> {
        let rect = self.library.browser.hits.iter().rev().find(|(_, hit)| want(hit)).map(|(r, _)| *r).ok_or("The Library shows no such thing")?;
        let (x, y) = mid(rect);
        let did = self.library.browser.press(x, y, 0.0).ok_or("The Library did not take the press")?;
        self.library_did(did);
        Ok(())
    }

    fn press_shelf(&mut self, ask: &Ask) -> Result<(), String> {
        let rect = self.library.shelf.find(ask).ok_or_else(|| format!("The shelf shows no {ask:?}"))?;
        let (x, y) = mid(rect);
        let hits: Vec<String> = self.library.browser.hits.iter().map(|(r, h)| format!("{h:?}@{:.0},{:.0},{:.0},{:.0}", r.x, r.y, r.w, r.h)).collect();
        let did = self.library.browser.press(x, y, 0.0).ok_or_else(|| format!("The Library did not take the press at {x:.0},{y:.0}: {hits:?}"))?;
        self.library_did(did);
        Ok(())
    }
}
