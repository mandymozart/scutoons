use crate::{show, App, Args};
use deck_kit::base::draw::Rect;
use deck_ui::story_editor::{ChapterKey, InspectorPress, Level, Pick, Piece, ShotKey};
use std::path::PathBuf;
use winit::{
    event::MouseButton,
    keyboard::{Key, NamedKey},
};
mod cameras;
mod compare;
mod timeline;
mod animatic;
mod bundles;
mod proof;
mod render_live;
mod blocking;
mod by_hand;
mod condition;
mod far;
mod canvas;
mod copy;
mod keys;
mod looks;
mod loop_marker;
mod loops;
mod masters;
mod shot;
mod picture;
pub(super) mod wildcards;
mod way_in;

const CHAPTER: &str = "chapter:catpope:3";
const SCENE: &str = "story-25";
const SHOT: &str = "sb-25-1";
const INSIDE: &str = "Go inside (Enter)";
const OUTSIDE: &str = "Go outside (Exit)";
const LAST: u64 = 17;

pub(crate) fn navigation_shot(args: &Args, frame: u64) -> Option<PathBuf> {
    let (from, to) = args.gesture.as_ref()?;
    if from != "story" || args.story_fixture.is_none() {
        return None;
    }
    let name = match (to.as_str(), frame) {
        ("composition", 59) => "compose-pick.png",
        ("reveal-retarget", 19) => "retarget-spores.png",
        ("composition", 46) => "compose-ime.png",
        ("navigation", 6) => "native-context-menu.png",
        ("navigation", 7) => "native-shots.png",
        ("navigation", 9) => "native-slices.png",
        ("looks", 29) => "native-blocking.png",
        ("looks", 39) => "native-previs.png",
        ("looks", 49) => "native-detail.png",
        ("looks", 69) => "native-ink.png",
        ("compare", 9) => "native-before-compare.png",
        ("compare", 39) => "native-compare.png",
        ("compare", 45) => "native-compare-picked.png",
        ("keys", 10) => "native-overwritten.png",
        ("keys", 21) => "native-marked.png",
        ("keys", 23) => "native-taken.png",
        ("keys", 39) => "native-base-keys.png",
        ("keys", 42) => "native-review.png",
        ("keys", 46) => "native-follow.png",
        ("keys", 52) => "native-added.png",
        ("cameras", 8) => "native-before-assignment.png",
        ("animatic", 4) => "native-scene-25.png",
        ("animatic", 5) => "native-scene-26.png",
        ("animatic", 8) => "native-return-to-25.png",
        ("shot", 11) => "native-shot-inspector.png",
        ("shot", 17) => "native-shot-picture.png",
        ("canvas", 13) => "native-canvas-values.png",
        ("canvas", 19) => "native-canvas-version.png",
        ("canvas", 33) => "native-canvas-held.png",
        ("copy", copy::K_INSTANCE_SHOT) => "native-copy-instance.png",
        ("copy", copy::K_COPY_SHOT) => "native-copy-made.png",
        ("masters", masters::M_TAB_SHOT) => "native-masters-tab.png",
        ("bundles", bundles::B_START_SHOT) => "native-bundles-start.png",
        ("bundles", bundles::B_SHELF_SHOT) => "native-bundles-shelf.png",
        ("proof", proof::P_SHOT) => "native-proof-canvas.png",
        ("masters", masters::M_REVIEW_SHOT) => "native-masters-review.png",
        ("masters", masters::M_PROMPT_SHOT) => "native-masters-new.png",
        ("wildcards", wildcards::W_SLOT_SHOT) => "native-wildcards-slot.png",
        ("wildcards", wildcards::W_MASTER_SHOT) => "native-wildcards-master.png",
        ("by-hand", 13) => "native-by-hand-shot.png",
        ("by-hand", 19) => "native-by-hand-all.png",
        ("condition", condition::K_STOP_SHOT) => "native-condition-stops.png",
        ("condition", condition::K_PASS_SHOT) => "native-condition-passes.png",
        ("condition", condition::K_WRONG_SHOT) => "native-condition-wrong.png",
        ("far", far::F_DOWN_SHOT) => "native-far-down.png",
        ("far", far::F_UP_SHOT) => "native-far-up.png",
        ("far", far::F_HEARD_SHOT) => "native-far-heard.png",
        ("loop-marker", loop_marker::L_BEFORE_SHOT) => "native-loop-marker-before.png",
        ("loop", loops::K_SHOT) => match args.theme {
            Some(deck_kit::base::tokens::Theme::Night) => "1198-u3-loop-night.png",
            _ => "1198-u3-loop-day.png",
        },
        ("way-in", way_in::WAY_INSPECTOR_SHOT) => "native-way-in-inspector.png",
        ("way-in", way_in::WAY_HALF_SHOT) => "native-way-in-half.png",
        ("way-in", way_in::WAY_ARRIVED_SHOT) => "native-way-in-arrived.png",
        ("shot-picture", picture::L_SHOT) => "native-shot-picture-instance.png",
        ("shot-frame", picture::L_SHOT) => "native-shot-picture-frame.png",
        ("shot-unblocked", picture::L_SHOT) => "native-shot-picture-unblocked.png",
        _ => return None,
    };
    Some(args.screenshot.as_ref()?.with_file_name(name))
}

impl App {
    pub(super) fn replay_story_navigation(&mut self, frames: u64) -> Result<(), String> {
        if frames != LAST + 1 {
            return Err(format!(
                "--gesture story,navigation requires --frames {}",
                LAST + 1
            ));
        }
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        let scene = Pick::Scene(SCENE.into());
        let key = ShotKey {
            scene: SCENE.into(),
            shot: SHOT.into(),
        };
        let shot = Pick::Shot(key.clone());
        let shots = Level::Shots(SCENE.into());
        let slices = Level::Slices(key);
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(
                &Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()),
                true,
                MouseButton::Left,
            )?,
            5 => {
                self.expect_story_level(&Level::Scenes)?;
                self.story_click(&scene, true, MouseButton::Right)?;
            }
            6 => self.choose_story_menu(INSIDE)?,
            7 => {
                self.expect_story_level(&shots)?;
                self.story_click(&shot, false, MouseButton::Right)?;
            }
            8 => self.choose_story_menu(INSIDE)?,
            9 => {
                self.expect_story_level(&slices)?;
                self.story_outside()?;
            }
            10 => self.choose_story_menu(OUTSIDE)?,
            11 => {
                self.expect_story_level(&shots)?;
                self.story_outside()?;
            }
            12 => self.choose_story_menu(OUTSIDE)?,
            13 => {
                self.expect_story_level(&Level::Scenes)?;
                self.story_click(&scene, false, MouseButton::Left)?;
                self.replay_story_key(NamedKey::Enter)?;
            }
            14 => {
                self.expect_story_level(&shots)?;
                self.story_click(&shot, false, MouseButton::Left)?;
                self.replay_story_key(NamedKey::Enter)?;
            }
            15 => {
                self.expect_story_level(&slices)?;
                self.replay_story_key(NamedKey::Escape)?;
            }
            16 => {
                self.expect_story_level(&shots)?;
                self.replay_story_key(NamedKey::Escape)?;
            }
            LAST => {
                self.expect_story_level(&Level::Scenes)?;
                println!("Story navigation accepted {CHAPTER} {SCENE} {SHOT} menu and keyboard round trips");
            }
            _ => {}
        }
        Ok(())
    }

    fn expect_story_level(&self, expected: &Level) -> Result<(), String> {
        let chapter = self.tabs.front().map(|tab| tab.key.as_str());
        let actual = self.story_editor.story.level();
        if chapter != Some(CHAPTER) || actual != expected {
            return Err(format!(
                "Expected {CHAPTER} {expected:?}; found {chapter:?} {actual:?}"
            ));
        }
        println!("Story navigation reached {expected:?}");
        Ok(())
    }

    fn story_click(&mut self, pick: &Pick, tree: bool, button: MouseButton) -> Result<(), String> {
        let controls = &self.story_editor.controls;
        let hits = if tree {
            &controls.tree
        } else {
            controls.timeline_hits()
        };
        let rect = hits
            .iter()
            .find(|(_, p)| p == pick)
            .map(|(r, _)| *r)
            .ok_or_else(|| format!("No drawn Story hit for {pick:?}"))?;
        let at = if tree { mid(rect) } else { self.uncovered(rect).ok_or_else(|| format!("Every point of the drawn hit for {pick:?} lies under a panel"))? };
        self.replay_story_click(at, button);
        Ok(())
    }

    fn uncovered(&self, rect: Rect) -> Option<(f32, f32)> {
        let floats = &self.story_editor.panels.floats;
        let (mx, my) = mid(rect);
        let steps = (0..=40).map(|i| i as f32 / 40.0 * rect.w);
        steps.map(|dx| (rect.x + dx, my)).filter(|&(x, y)| !floats.covers(x, y)).min_by(|a, b| (a.0 - mx).abs().total_cmp(&(b.0 - mx).abs()))
    }

    fn choose_story_menu(&mut self, label: &str) -> Result<(), String> {
        let (actual, rect) = self
            .story_editor
            .controls
            .context_hit()
            .ok_or_else(|| format!("No drawn Story context row for {label}"))?;
        if actual != label {
            return Err(format!("Expected context row {label}, found {actual}"));
        }
        self.replay_story_click(mid(rect), MouseButton::Left);
        Ok(())
    }

    fn story_outside(&mut self) -> Result<(), String> {
        let controls = &self.story_editor.controls;
        let area = controls.timeline_area().ok_or("No Story timeline")?;
        let at = (area.x + area.w * 0.6, area.y + area.h * 0.88);
        if controls
            .timeline_hits()
            .iter()
            .any(|(r, _)| r.has(at.0, at.1))
        {
            return Err("The replay needs empty timeline space".into());
        }
        self.replay_story_click(at, MouseButton::Right);
        Ok(())
    }

    fn replay_story_click(&mut self, (x, y): (f32, f32), button: MouseButton) {
        self.pointer(x, y);
        if button == MouseButton::Right {
            self.press_view(button);
        } else {
            self.press();
            self.story_timeline_input(deck_kit::editor::timeline::Event::Release);
        }
        self.release();
    }

    fn replay_story_key(&mut self, key: NamedKey) -> Result<(), String> {
        if self.story_key(&Key::Named(key), false) {
            Ok(())
        } else {
            Err(format!("Story did not handle {key:?}"))
        }
    }
}

fn mid(rect: Rect) -> (f32, f32) {
    (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
}

const I_LAST: u64 = 21;

impl App {
    pub(super) fn replay_story_inspector(&mut self, frames: u64) -> Result<(), String> {
        if frames != I_LAST + 1 {
            return Err(format!("--gesture story,inspector requires --frames {}", I_LAST + 1));
        }
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        const SCENE: &str = "story-fixture";
        let pick = |rep: &str| Pick::Representation(rep.into());
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(&Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()), true, MouseButton::Left)?,
            5 => self.story_click(&Pick::Scene(SCENE.into()), true, MouseButton::Left)?,
            6 => self.story_click(&pick("blocking"), true, MouseButton::Left)?,
            7..=11 => {
                let piece = [Piece::Script, Piece::Song, Piece::Sketch, Piece::Still, Piece::Video][(self.frames - 7) as usize];
                self.inspector_click(&InspectorPress::Attach(piece))?;
            }
            12 => self.story_click(&pick("alternate"), true, MouseButton::Left)?,
            13 => self.inspector_click(&InspectorPress::MakeOrigin)?,
            14 => self.story_click(&pick("blocking"), true, MouseButton::Left)?,
            15 => self.inspector_click(&InspectorPress::MakeOrigin)?,
            19 => self.story_click(&pick("blocking"), true, MouseButton::Left)?,
            20 => self.inspector_click(&InspectorPress::Open)?,
            I_LAST => {
                if self.tabs.front().map(|tab| tab.key.as_str()) != Some("scene:fixture-main") {
                    return Err(format!("the scene's piece did not open: {:?}", self.tabs.front().map(|t| &t.key)));
                }
                let saved = self.story_editor.story.saved_fixture().ok_or("no saved fixture")?;
                let doc: serde_json::Value = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
                let scene = &doc["chapters"][CHAPTER]["scenes"][0];
                if scene["canon"] != "blocking" {
                    return Err(format!("the origin did not move back: {}", scene["canon"]));
                }
                let reps = scene["representations"].as_array().map(Vec::len).unwrap_or(0);
                if reps != 2 {
                    return Err(format!("unavailable attachments must not change representations, found {reps}"));
                }
                println!("Story inspector partial replay {CHAPTER} {SCENE}: origin to alternate and back; attachment and script/content opening NOT accepted");
            }
            _ => {}
        }
        Ok(())
    }

    fn inspector_click(&mut self, press: &InspectorPress) -> Result<(), String> {
        let rect = self
            .story_editor
            .controls
            .inspector
            .iter()
            .find(|(_, p)| p == press)
            .map(|(r, _)| *r)
            .ok_or_else(|| format!("No drawn Inspector control for {press:?}"))?;
        self.replay_story_click(mid(rect), MouseButton::Left);
        Ok(())
    }
}

impl App {
    pub(in crate::story) fn replay_reveal_trace(&mut self, frames: u64) -> Result<(), String> {
        if frames != 14 { return Err("The reveal trace needs 14 frames".into()); }
        let key = ChapterKey { toon: "catpope".into(), number: 2 };
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(&Pick::Chapter(key.clone()), true, MouseButton::Left)?,
            5 => self.story_click(&Pick::Scene("cathedral".into()), true, MouseButton::Left)?,
            6 => self.story_click(&Pick::Representation("cathedral-page".into()), true, MouseButton::Left)?,
            7 => {
                let area = self.story_editor.panels.floats.view(deck_ui::story_editor::INSPECTOR_PANEL.id).ok_or("No Inspector")?.content;
                self.story_editor.panels.floats.wheel(area.x + area.w * 0.5, area.y + area.h * 0.5, -2.0);
            }
            8 => self.inspector_click(&InspectorPress::Canvas)?,
            10 => self.canvas_click(Some("item:catpope-2"))?,
            12 => {
                let selected = self.story_editor.canvas.selected();
                let weave = &self.story_editor.canvas.host.drawn.as_ref().ok_or("No reveal weave")?.weave;
                if selected != ["item:catpope-2"] || deck_spores::reveal_trace::selected_threads(weave, selected).len() != 2 {
                    return Err("Expected the two connections from the selected placement".into());
                }
                let doc = self.story_editor.story.canvas_doc().ok_or("No chapter draft")?;
                let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../ui/src/story_editor/fixtures/reveal-trace.json")).map_err(|why| why.to_string())?;
                if doc != &fixture["chapters"][key.address()] {
                    return Err("Viewing the trace changed the saved encounter".into());
                }
                println!("Selected catpope-2, traced its reveal to line-1 without changing the saved chapter");
            }
            _ => {}
        }
        Ok(())
    }
}

impl App {
    pub(in crate::story) fn replay_reveal_retarget(&mut self, frames: u64) -> Result<(), String> {
        use deck_ui::story_editor::{ComposePress, PagePress};
        if frames != 32 { return Err("The reveal retarget needs 32 frames".into()); }
        let key = ChapterKey { toon: "catpope".into(), number: 2 };
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(&Pick::Chapter(key.clone()), true, MouseButton::Left)?,
            5 => self.story_click(&Pick::Scene("cathedral".into()), true, MouseButton::Left)?,
            6 => self.story_click(&Pick::Representation("cathedral-page".into()), true, MouseButton::Left)?,
            7 => {
                let area = self.story_editor.panels.floats.view(deck_ui::story_editor::INSPECTOR_PANEL.id).ok_or("No Inspector")?.content;
                self.story_editor.panels.floats.wheel(area.x + area.w * 0.5, area.y + area.h * 0.5, -2.0);
            }
            8 => self.inspector_click(&InspectorPress::Canvas)?,
            10 => self.canvas_click(Some("item:catpope-2"))?,
            12 => {
                let at = self.story_editor.canvas.pin_on("dialog:line-1", "in", false).ok_or("No old reveal inlet")?;
                self.pointer(at.0, at.1);
                self.press();
                if !self.story_editor.canvas.held() { return Err("The reveal wire is not held".into()); }
            }
            13 => {
                let at = self.story_editor.canvas.pin_on("dialog:line-2", "in", false).ok_or("No new reveal inlet")?;
                self.pointer(at.0, at.1);
            }
            14 => {
                if !self.story_timeline_input(deck_kit::editor::timeline::Event::Release) {
                    return Err("The reveal wire did not release".into());
                }
                self.release();
            }
            18 => {
                let story = &self.story_editor.story;
                let version = story.chapter_draft_version(&key).ok_or("No saved version")?;
                if !story.chapter_history_settled(&key) || version == 0 {
                    return Err(format!("Spores reveal did not save: {:?}", story.status));
                }
            }
            20 => {
                let story = &mut self.story_editor.story;
                story.close_canvas();
                story.close_chapter();
                story.open_chapter(key.clone());
                story.pick(Pick::Scene("cathedral".into()));
                story.pick(Pick::Representation("cathedral-page".into()));
                let version = story.chapter_draft_version(&key).ok_or("No saved version")?;
                let doc = story.canvas_doc().ok_or("No chapter draft")?;
                let output = self.args.screenshot.as_ref().ok_or("Replay needs an output path")?.with_file_name("retarget-b.json");
                let snapshot = serde_json::json!({"revision":version,"chapter":doc,"scene":"cathedral","representation":"cathedral-page","locale":"en"});
                std::fs::write(output, snapshot.to_string()).map_err(|why| why.to_string())?;
                story.page_press(PagePress::Compose(ComposePress::Start));
                story.page_press(PagePress::Compose(ComposePress::Item("catpope-2".into())));
                story.page_press(PagePress::Compose(ComposePress::Reveal));
                story.page_press(PagePress::Compose(ComposePress::Pick));
                story.page_press(PagePress::Compose(ComposePress::Box("line-1".into())));
            }
            26 => {
                let story = &mut self.story_editor.story;
                let version = story.chapter_draft_version(&key).ok_or("No saved version")?;
                if !story.chapter_history_settled(&key) || version < 2 { return Err("Story reveal did not save".into()); }
                story.close_chapter();
                story.open_chapter(key.clone());
                story.pick(Pick::Scene("cathedral".into()));
                story.pick(Pick::Representation("cathedral-page".into()));
                let doc = story.canvas_doc().ok_or("No chapter draft")?;
                let output = self.args.screenshot.as_ref().ok_or("Replay needs an output path")?.with_file_name("retarget-a.json");
                let snapshot = serde_json::json!({"revision":version,"chapter":doc,"scene":"cathedral","representation":"cathedral-page","locale":"en"});
                std::fs::write(output, snapshot.to_string()).map_err(|why| why.to_string())?;
                if !story.open_canvas() { return Err("No reopened reveal canvas".into()); }
            }
            30 => {
                let weave = &self.story_editor.canvas.host.drawn.as_ref().ok_or("No reopened weave")?.weave;
                if !weave.threads.iter().any(|thread| thread.home.is_some() && thread.to.spore == "dialog:line-1") {
                    return Err("The reopened canvas did not trace line-1".into());
                }
            }
            _ => {}
        }
        Ok(())
    }
}
