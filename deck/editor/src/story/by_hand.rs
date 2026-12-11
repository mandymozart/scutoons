//! "By hand" on the Canvas float (U18): the shot picked on the timeline goes to the core, which says what the press runs
//! (deck-spores `results::story::by_hand`); the event spore's card shows both choices and a press on one chooses it. A
//! play the core refused says why over the canvas's foot.
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use deck_spores::results::story::by_hand::{self, ByHand, RunFor};
use deck_ui::story_editor::{words, CanvasSlot, ShotKey, Story};
use protocol::spore_network::{End, Weave};

/// The member's choice of all shots though one is picked: it holds for this slot while that shot stays picked – picking
/// another shot is choosing that one.
#[derive(Default)]
pub(super) struct Choice {
    all: Option<(CanvasSlot, ShotKey)>,
    /// the play pressed last and what it was pressed for (`signature`), until the next press on the canvas
    pressed: Option<(End, String)>,
}

impl Choice {
    fn wanted(&self, story: &Story) -> RunFor {
        match (&self.all, story.canvas_slot(), story.shot_key()) {
            (Some((slot, shot)), Some(open), Some(picked)) if slot == open && shot == picked => RunFor::All,
            _ => RunFor::Picked,
        }
    }

    /// what the canvas is drawn for, beside its documents: the picked shot and the choice
    pub(super) fn signature(&self, story: &Story) -> String {
        format!("{:?}|{:?}|{:?}", story.canvas_slot(), story.shot_key(), self.wanted(story))
    }

    /// a play pressed: while it stays the last press, its refusal shows
    pub(super) fn played(&mut self, story: &Story, fire: &End) {
        self.pressed = Some((fire.clone(), self.signature(story)));
    }

    /// a press on the canvas: what the last play was refused for goes
    pub(super) fn dismiss(&mut self) {
        self.pressed = None;
    }

    /// Why the last play does not run, read from the draft as it is now: a value filled in takes its line away.
    fn refused(&self, story: &Story) -> Vec<String> {
        let Some((fire, _)) = self.pressed.as_ref().filter(|(_, at)| *at == self.signature(story)) else { return Vec::new() };
        let (Some(slot), Some(doc), Some(chapter)) = (story.canvas_slot(), story.canvas_doc(), story.chapter_key()) else { return Vec::new() };
        let shot = self.offer(story).and_then(|offer| offer.shot);
        by_hand::refusals(doc, &chapter.address(), &slot.scene, &slot.representation, fire, shot.as_deref()).unwrap_or_else(|why| vec![why])
    }

    /// the refusal's lines at the foot of the canvas
    pub(super) fn draw(&self, story: &Story, d: &mut DrawList, t: &Tokens, canvas: Rect) {
        let refused = self.refused(story);
        if refused.is_empty() {
            return;
        }
        let (pad, px) = (t.size.pad, t.size.small);
        let room = canvas.w - 4.0 * pad;
        let lines: Vec<String> = refused.iter().flat_map(|why| words(d, px, why, room)).collect();
        let row = px * 1.5;
        let h = (lines.len() as f32 * row + 2.0 * pad).min(canvas.h);
        let r = Rect { x: canvas.x + pad, y: canvas.y + canvas.h - h - pad, w: canvas.w - 2.0 * pad, h };
        d.clip(Some(canvas));
        let halo = controls::popover(d, t, r, t.size.radius);
        for (i, line) in lines.iter().enumerate() {
            d.sans(r.x + pad, r.y + pad + i as f32 * row, px, line, t.color.stop);
        }
        d.restore_halo(halo);
        d.clip(None);
    }

    /// What "By hand" offers on the open slot; `None` = it runs whole, with no choice.
    pub(super) fn offer(&self, story: &Story) -> Option<ByHand> {
        let (slot, doc) = (story.canvas_slot()?, story.canvas_doc()?);
        let picked = story.shot_key().map(|key| (key.scene.as_str(), key.shot.as_str()));
        by_hand::offer(doc, &slot.scene, &slot.representation, picked, self.wanted(story)).ok()?
    }

    /// the choice laid on the projected weave's "by hand" cards
    pub(super) fn show(&self, story: &Story, weave: &mut Weave) {
        if let Some(offer) = self.offer(story) {
            offer.show(weave);
        }
    }

    /// A press on a card's row: `true` when the row is one of the choice (taken), `false` for the spore's own play.
    pub(super) fn press(&mut self, story: &Story, item: &str) -> bool {
        let Some(wanted) = RunFor::of(item) else { return false };
        self.all = story.canvas_slot().cloned().zip(story.shot_key().cloned()).filter(|_| wanted == RunFor::All);
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::story::canvas::StoryCanvas;
    use deck_kit::base::draw::{DrawList, Rect};
    use deck_kit::base::tokens::{Theme, Tokens, BASE};
    use deck_spores::Hit;
    use deck_ui::story_editor::{ChapterKey, Pick, ShotKey, Story};
    use protocol::spore_network::Control;
    use serde_json::Value;

    const CHAPTER: &str = "chapter:catpope:3";
    const SCENE: &str = "story-25";

    struct Bench {
        story: Story,
        canvas: StoryCanvas,
    }

    impl Bench {
        /// the fixture's chapter with the canvas of `rep` open
        fn open(rep: &str) -> Self {
            let mut story = Story::default();
            story.load_native_fixture(include_str!("../../../ui/src/story_editor/fixtures/by-hand.json")).unwrap();
            story.open_chapter(ChapterKey::parse(CHAPTER).unwrap());
            story.pick(Pick::Scene(SCENE.into()));
            story.pick(Pick::Representation(rep.into()));
            assert!(story.open_canvas());
            Bench { story, canvas: StoryCanvas::default() }
        }

        fn shot(&mut self, shot: &str) {
            self.story.pick(Pick::Shot(ShotKey { scene: SCENE.into(), shot: shot.into() }));
        }

        /// draws the canvas; what "By hand" shows: the play, then the choice's rows
        fn draw(&mut self) -> (Rect, Vec<Rect>) {
            let t = Tokens::new(Theme::Night, BASE);
            let mut d = DrawList::new(0.6);
            self.canvas.draw(&self.story, &mut d, &t, Rect { x: 0.0, y: 0.0, w: 1600.0, h: 900.0 }, (-1.0, -1.0));
            let of = |want: fn(&Hit) -> bool| self.canvas.host.hits.iter().filter(|(_, hit)| want(hit)).map(|(r, _)| *r).collect::<Vec<_>>();
            (of(|hit| matches!(hit, Hit::Play(_)))[0], of(|hit| matches!(hit, Hit::Control(_, _, Control::Button))))
        }

        fn press(&mut self, r: Rect) {
            assert!(self.canvas.press(&mut self.story, (r.x + r.w * 0.5, r.y + r.h * 0.5), false));
            self.canvas.release_with_library(&mut self.story, &[]);
        }

        /// the shot each version of `rep` was run for
        fn parts(&self, rep: &str) -> Vec<Option<String>> {
            let doc: &Value = self.story.canvas_doc().unwrap();
            let results = deck_spores::results::story::results(doc, CHAPTER, SCENE, rep).unwrap();
            results.iter().flat_map(|r| r.items()).map(|item| item.part.as_ref().map(|part| part.shot.clone())).collect()
        }
    }

    #[test]
    fn by_hand_runs_the_picked_shot_or_all_as_the_card_says() {
        let mut bench = Bench::open("blocking");
        assert_eq!(bench.draw().1.len(), 1, "no shot picked: all shots, nothing else");
        bench.shot("25-2");
        let (play, rows) = bench.draw();
        assert_eq!(rows.len(), 2);
        bench.press(play);
        assert_eq!(bench.parts("blocking"), [None, Some("25-2".into())]);

        // all shots, though 25-2 is picked: three shots lack their value, said in the core's words, and no version
        let (_, rows) = bench.draw();
        bench.press(rows[1]);
        assert_eq!(bench.parts("blocking").len(), 2, "choosing runs nothing");
        let (play, _) = bench.draw();
        bench.press(play);
        let said = bench.story.status.clone().unwrap_or_default();
        assert!(["25-1", "25-3", "25-5"].iter().all(|shot| said.contains(shot)) && !said.contains("25-4"), "{said}");
        assert_eq!(bench.parts("blocking").len(), 2);
        assert_eq!(bench.canvas.by_hand.refused(&bench.story).len(), 3, "and over the canvas");

        // picking another shot is choosing it
        bench.shot("25-4");
        assert!(bench.canvas.by_hand.refused(&bench.story).is_empty(), "the words were for all shots");
        let (play, _) = bench.draw();
        bench.press(play);
        assert_eq!(bench.parts("blocking")[2].as_deref(), Some("25-4"));
        // and back from all to the shot by its row
        let (_, rows) = bench.draw();
        bench.press(rows[1]);
        let (_, rows) = bench.draw();
        bench.press(rows[0]);
        let (play, _) = bench.draw();
        bench.press(play);
        assert_eq!(bench.parts("blocking")[3].as_deref(), Some("25-4"));
    }

    #[test]
    fn a_video_has_no_choice_and_runs_whole_with_a_shot_picked() {
        let mut bench = Bench::open("render");
        bench.shot("25-2");
        let (play, rows) = bench.draw();
        assert!(rows.is_empty());
        bench.press(play);
        assert_eq!(bench.parts("render"), [None]);
    }
}
