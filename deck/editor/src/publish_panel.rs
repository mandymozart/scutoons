use crate::publish_flow::{self as flow, Action, Line, Report, Request, Version};
use crate::show::{Workspace, api::Api, dialog};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::text::Field;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use deck_ui::messages::Level;
use std::sync::{Arc, mpsc};
use winit::keyboard::{Key, NamedKey};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Saving,
    Loading,
    List,
    Confirm,
    Sending,
    Note,
    Report,
}

#[derive(Clone, Copy)]
enum Hit {
    Close,
    All,
    None,
    Line(usize),
    Back,
    Primary,
}

enum Answer {
    Loaded(Result<Vec<Line>, String>),
    Sent(Report),
    Submitted(Result<String, String>),
}

/// what a check run sees of the dialog (`Publish::probe`)
pub(crate) struct Probe {
    pub step: String,
    pub primary: Option<(f32, f32)>,
    pub lines: Vec<(String, Option<String>)>,
    pub out: Vec<String>,
}

pub struct Publish {
    request: Request,
    step: Step,
    lines: Vec<Line>,
    report: Report,
    note: Field,
    hits: Vec<(Rect, Hit)>,
    offset: usize,
    job: Option<mpsc::Receiver<Answer>>,
}

impl Publish {
    fn new(request: Request) -> Self {
        Self {
            request, step: Step::Saving, lines: Vec::new(), report: Report::default(),
            note: Field::with(""), hits: Vec::new(), offset: 0, job: None,
        }
    }

    fn run(&mut self, step: Step, work: impl FnOnce(&Request) -> Answer + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        let request = Arc::clone(&self.request);
        std::thread::spawn(move || {
            let _ = tx.send(work(&request));
        });
        self.job = Some(rx);
        self.step = step;
    }

    fn load(&mut self, roots: Vec<Version>) {
        if roots.is_empty() {
            self.fail("Save the open item before publishing.".into());
            return;
        }
        self.run(Step::Loading, move |request| Answer::Loaded(flow::load(request, &roots)));
    }

    fn fail(&mut self, why: String) {
        crate::log::post(Level::Warn, "publish", &why);
        self.report.error(why);
        self.step = Step::Report;
    }

    fn poll(&mut self) {
        let Some(job) = &self.job else { return };
        let answer = match job.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.job = None;
                self.fail("The publish request ended without a response. Reopen Publish to check its status.".into());
                return;
            }
        };
        self.job = None;
        self.offset = 0;
        match answer {
            Answer::Loaded(Ok(lines)) => {
                self.lines = lines;
                self.step = Step::List;
            }
            Answer::Loaded(Err(why)) => self.fail(why),
            Answer::Sent(report) => {
                for item in &report.published {
                    crate::log::post(Level::Info, "publish", format!("Published {}", item.key));
                }
                for (_, text) in &report.messages {
                    crate::log::post(Level::Warn, "publish", text);
                }
                self.report = report;
                self.note = Field::with("");
                self.step = if self.report.for_review.is_empty() { Step::Report } else { Step::Note };
            }
            Answer::Submitted(Ok(message)) => {
                crate::log::post(Level::Info, "publish", &message);
                self.report.messages.push((false, message));
                self.report.for_review.clear();
                self.step = Step::Report;
            }
            Answer::Submitted(Err(why)) => {
                crate::log::post(Level::Warn, "publish", &why);
                self.report.error(why);
                self.step = Step::Note;
            }
        }
    }

    /// a check run's look: the step, where the primary button was painted, the lines (key, refusal), what went out
    pub(crate) fn probe(&self) -> Probe {
        let step = match self.step {
            Step::Saving => "saving",
            Step::Loading => "loading",
            Step::List => "list",
            Step::Confirm => "confirm",
            Step::Sending => "sending",
            Step::Note => "note",
            Step::Report => "report",
        };
        let primary = self.hits.iter().find(|(_, h)| matches!(h, Hit::Primary)).map(|(r, _)| (r.x + r.w * 0.5, r.y + r.h * 0.5));
        let lines = self.lines.iter().map(|l| (l.item.key.clone(), l.refusal.clone())).collect();
        let out = self.report.published.iter().map(|v| v.key.clone()).chain(self.report.messages.iter().map(|(_, m)| m.clone())).collect();
        Probe { step: step.into(), primary, lines, out }
    }

    fn count(&self) -> usize {
        self.lines.iter().filter(|l| l.chosen).count()
    }

    fn approvals(&self) -> bool {
        self.lines.iter().any(|l| l.chosen && matches!(l.action, Action::Approve(_)))
    }

    fn primary(&mut self) {
        match self.step {
            Step::List if self.count() > 0 => self.step = Step::Confirm,
            Step::Confirm => {
                let lines = std::mem::take(&mut self.lines);
                let note = self.note.text.clone();
                self.run(Step::Sending, move |request| Answer::Sent(flow::send(request, lines, &note)));
            }
            Step::Note => {
                let items = self.report.for_review.clone();
                let note = self.note.text.clone();
                self.run(Step::Sending, move |request| Answer::Submitted(flow::submit(request, &items, &note)));
            }
            _ => {}
        }
    }

    fn escape(&mut self) -> bool {
        match self.step {
            Step::Sending => false,
            Step::Confirm => {
                self.step = Step::List;
                false
            }
            Step::Note => {
                self.report.messages.push((false, "Review request canceled".into()));
                self.report.for_review.clear();
                self.step = Step::Report;
                false
            }
            _ => true,
        }
    }

    fn press(&mut self, pointer: (f32, f32)) -> bool {
        match self.hits.iter().find(|(r, _)| r.has(pointer.0, pointer.1)).map(|(_, hit)| *hit) {
            Some(Hit::Close | Hit::Back) => return self.escape(),
            Some(Hit::Line(i)) => {
                let row = &mut self.lines[i];
                row.choose(!row.chosen);
            }
            Some(hit @ (Hit::All | Hit::None)) => {
                for row in &mut self.lines {
                    row.choose(matches!(hit, Hit::All));
                }
            }
            Some(Hit::Primary) => self.primary(),
            None => {}
        }
        false
    }

    fn key(&mut self, key: Key<&str>, text: Option<&str>, ctrl: bool, shift: bool) -> bool {
        if key == Key::Named(NamedKey::Escape) {
            return self.escape();
        }
        if self.step != Step::Note && !(self.step == Step::Confirm && self.approvals()) {
            return false;
        }
        let field = &mut self.note;
        match key {
            Key::Named(NamedKey::Backspace) => field.backspace(),
            Key::Named(NamedKey::Delete) => field.delete(),
            Key::Named(NamedKey::ArrowLeft) => field.left(ctrl, shift),
            Key::Named(NamedKey::ArrowRight) => field.right(ctrl, shift),
            Key::Named(NamedKey::Home) => field.home(shift),
            Key::Named(NamedKey::End) => field.end(shift),
            Key::Character(c) if ctrl && c.eq_ignore_ascii_case("a") => field.select_all(),
            _ => {
                if let Some(text) = text.filter(|s| !ctrl && !s.chars().any(char::is_control)) {
                    field.insert(text);
                }
            }
        }
        false
    }

    pub fn draw(&mut self, d: &mut DrawList, t: &Tokens, (width, height): (f32, f32), pointer: (f32, f32)) {
        self.hits.clear();
        let (pad, row, font) = (t.size.pad, t.size.row, t.size.font);
        let w = t.size.rem(40.0).min(width - 4.0 * pad);
        let h = t.size.rem(26.0).min(height - 4.0 * pad);
        let (x, y) = ((width - w) * 0.5, (height - h) * 0.4);
        let radius = t.size.radius * 2.0;
        let style = t.kit("overlay", "box");
        d.round_rect(x, y, w, h, radius, style.ground.unwrap_or(t.color.popover()));
        if let Some(border) = style.border {
            d.outline(x, y, w, h, (radius, t.size.edge), border);
        }
        let halo = d.halo_state();
        d.halo(t.color.ring());
        d.sans(x + pad, y + pad, font, "Publish", t.color.text);
        if self.step != Step::Sending {
            let close = Rect { x: x + w - row - pad, y: y + pad * 0.5, w: row, h: row };
            controls::icon_button(d, t, close, "close", t.color.muted, pointer);
            self.hits.push((close, Hit::Close));
        }
        let body = Rect { x: x + pad, y: y + pad + row, w: w - 2.0 * pad, h: h - 2.0 * row - 2.0 * pad };
        let mut footer = Vec::new();
        match self.step {
            Step::Saving | Step::Loading | Step::Sending => {
                let text = if self.step == Step::Saving { "Saving draft…" } else if self.step == Step::Loading { "Checking drafts…" } else { "Sending…" };
                d.sans(body.x, body.y, font, text, t.color.muted);
            }
            Step::List if self.lines.is_empty() => {
                d.sans(body.x, body.y, font, "Nothing to publish", t.color.muted);
            }
            Step::List => {
                let count = self.count();
                let (all, none) = dialog::count_head(d, t, (body.x, body.y, body.w), &format!("{count} of {} selected", self.lines.len()), pointer);
                self.hits.extend([(all, Hit::All), (none, Hit::None)]);
                let rows = Rect { y: body.y + row, h: body.h - row, ..body };
                let max = (rows.h / t.size.tree_row).max(1.0) as usize;
                self.offset = self.offset.min(self.lines.len().saturating_sub(max));
                let ticks: Vec<_> = self.lines.iter().skip(self.offset).map(|l| dialog::Tick {
                    label: format!("{}  v{}", l.item.key, l.item.version),
                    detail: l.refusal.clone().or_else(|| l.needed_by.as_ref().map(|k| format!("Needed by {k}"))).unwrap_or_else(|| l.detail.clone()),
                    on: l.chosen, warns: l.refusal.is_some(), indent: false, tick: l.refusal.is_none(),
                }).collect();
                for (i, rect) in dialog::ticks(d, t, rows, &ticks, pointer).into_iter().enumerate() {
                    self.hits.push((rect, Hit::Line(i + self.offset)));
                }
                if count > 0 {
                    let verb = if self.lines.iter().filter(|l| l.chosen).all(|l| l.action == Action::Submit) { "Review" } else { "Publish" };
                    footer.push((format!("{verb} {count}"), Hit::Primary, true));
                }
            }
            Step::Confirm => {
                let count = self.count();
                d.sans(body.x, body.y, font, &format!("Send {count} selected versions?"), t.color.text);
                if self.approvals() {
                    self.draw_note(d, t, body, pointer);
                }
                footer.extend([("Back".into(), Hit::Back, false), ("Confirm".into(), Hit::Primary, true)]);
            }
            Step::Note => {
                d.sans(body.x, body.y, font, &format!("{} selected versions need review", self.report.for_review.len()), t.color.text);
                self.draw_note(d, t, body, pointer);
                self.draw_report(d, t, Rect { y: body.y + 3.0 * row, h: body.h - 3.0 * row, ..body });
                footer.extend([("Skip review".into(), Hit::Back, false), ("Submit for review".into(), Hit::Primary, true)]);
            }
            Step::Report => {
                self.draw_report(d, t, body);
                footer.push(("Done".into(), Hit::Close, true));
            }
        }
        let mut right = body.x + body.w;
        for (text, hit, primary) in footer.into_iter().rev() {
            let w = d.sans_width(font, &text) + 3.0 * pad;
            let at = Rect { x: right - w, y: body.y + body.h, w, h: row - 4.0 };
            let at = if primary {
                controls::primary(d, t, at, &text, false)
            } else {
                controls::button(d, t, (at.x, at.y, at.h), &text, "button_plain", "rest")
            };
            self.hits.push((at, hit));
            right = at.x - pad;
        }
        d.restore_halo(halo);
    }

    fn draw_note(&self, d: &mut DrawList, t: &Tokens, body: Rect, pointer: (f32, f32)) {
        let label = "Note (optional)";
        let col = controls::label_width(d, t, label) + t.size.pad;
        dialog::labelled(d, t, (body.x, body.y + t.size.row, body.w, col), (label, ""), ("", Some(&self.note.text)), pointer);
    }

    fn draw_report(&mut self, d: &mut DrawList, t: &Tokens, body: Rect) {
        let font = t.size.font;
        let lines: Vec<_> = self.report.published.iter().map(|item| (false, format!("Published {} v{}", item.key, item.version)))
            .chain(self.report.messages.iter().cloned())
            .flat_map(|(bad, text)| {
                deck_kit::editor::info::wrap(&text, (body.w / d.advance(font)).max(8.0) as usize).into_iter().map(move |line| (bad, line))
            }).collect();
        let capacity = (body.h / (font * 1.5)).max(1.0) as usize;
        if lines.is_empty() && self.step == Step::Report {
            d.sans(body.x, body.y, font, "Nothing was published", t.color.muted);
        }
        self.offset = self.offset.min(lines.len().saturating_sub(capacity));
        for (i, (bad, line)) in lines.iter().skip(self.offset).take(capacity).enumerate() {
            d.sans(body.x, body.y + i as f32 * font * 1.5, font, line, if *bad { t.color.warn } else { t.color.text });
        }
    }

    pub fn sending(&self) -> bool {
        self.step == Step::Sending
    }
}

impl crate::App {
    pub(crate) fn publish_button(&self) -> Option<bool> {
        if self.args.publish_fixture.is_some() || (!self.autosaves && self.publish.is_some()) {
            return Some(true);
        }
        if !self.autosaves {
            return None;
        }
        match self.workspace {
            _ if self.module_tab() => self.module.open.as_ref().filter(|o| !o.factory).map(|o| {
                !self.module.auto.settled() || self.module.list.iter().find(|e| e.id == o.id).is_some_and(|e| e.draft)
            }),
            // an experience: it goes out with the drafts of its scenes (the server's plan names them)
            Workspace::Stage if self.experience.is_some() => Some(true),
            Workspace::Stage if self.scene.is_none() && self.rigs.saves() && !self.rigs.is_opening() && !self.play.playing() => {
                let draft = self.rigs.catalog().and_then(|c| c.rig(&self.rigs.subject)).is_some_and(|r| r.draft || r.latest < self.rigs.auto.version);
                Some(!self.rigs.auto.settled() || draft)
            }
            _ => None,
        }
    }

    pub(crate) fn open_publish(&mut self) {
        if !self.autosaves || self.publish_button().is_none() {
            return;
        }
        if self.auth.token().is_none() {
            let words = self.auth.line(&deck_link::pairing::app_url());
            return self.refuse(words, self.cursor.0, self.cursor.1);
        }
        if self.module_tab() {
            if let Err(why) = self.module.publish_check(std::time::Instant::now()) {
                return self.refuse(why, self.cursor.0, self.cursor.1);
            }
        } else {
            self.save_now();
        }
        let api = Api::new(self.args.api.clone());
        self.publish = Some(Publish::new(Arc::new(move |path, body| api.publish_request(path, body))));
    }

    fn publish_roots(&self) -> Result<Vec<Version>, String> {
        let mut roots = Vec::new();
        let mut add = |key, version: Option<u64>| {
            if let Some(version) = version {
                roots.push(Version { key, version });
            }
        };
        if self.module_tab() {
            if let Some(open) = self.module.open.as_ref().filter(|o| !o.factory) {
                add(open.key(), open.version);
            }
            return Ok(roots);
        }
        if let Some(v) = &self.experience {
            add(v.key(), v.auto.version);
            return Ok(roots);
        }
        add(format!("rig:{}", self.rigs.subject), self.rigs.auto.version);
        if let Some(catalog) = self.rigs.catalog() {
            let mut catalog_doc = |key: String| {
                let version = catalog.versions.get(&key).copied();
                add(key, version);
            };
            let track = match &self.sel {
                crate::inspector::Sel::Track(id) => Some(id),
                _ => self.stage.path.first(),
            };
            if let Some(track) = track.and_then(|id| self.stage.bundle.rig.tracks.iter().find(|t| &t.id == id)) {
                catalog_doc(format!("instrument:{}", track.instrument));
                if let Some(id) = &track.preset {
                    catalog_doc(format!("preset:{id}"));
                }
            }
        }
        roots.extend(self.rigs.preset_publish_version()?);
        Ok(roots)
    }

    pub(crate) fn follow_publish(&mut self) {
        if let Some(path) = self.args.publish_fixture.take() {
            let fixture = std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|text| serde_json::from_str::<flow::Fixture>(&text).map_err(|e| e.to_string()));
            let mut dialog = match fixture {
                Ok(fixture) => {
                    let roots = fixture.roots.clone();
                    let mut dialog = Publish::new(fixture.request());
                    dialog.load(roots);
                    dialog
                }
                Err(why) => {
                    let mut dialog = Publish::new(Arc::new(|_, _| Err("No fixture loaded".into())));
                    dialog.fail(why);
                    dialog
                }
            };
            dialog.poll();
            self.publish = Some(dialog);
            return;
        }
        let Some(dialog) = self.publish.as_ref() else { return };
        if dialog.step == Step::Saving {
            let module = self.module_tab();
            let (busy, settled, pill) = if module {
                (self.module.auto.busy(), self.module.auto.settled(), self.module.auto.pill())
            } else if let Some(v) = &self.experience {
                (v.auto.busy(), v.auto.settled(), v.auto.pill())
            } else {
                (self.rigs.publish_waiting(), self.rigs.auto.settled(), self.rigs.auto.pill())
            };
            if busy {
                return;
            }
            if settled {
                let roots = self.publish_roots();
                if let Some(dialog) = self.publish.as_mut() {
                    match roots {
                        Ok(roots) => dialog.load(roots),
                        Err(why) => dialog.fail(why),
                    }
                }
            } else if let Some(dialog) = self.publish.as_mut() {
                dialog.fail(format!("Save the draft before publishing. {pill}"));
            }
        }
        if let Some(dialog) = self.publish.as_mut() {
            let sent = dialog.step == Step::Sending;
            dialog.poll();
            if sent && dialog.step != Step::Sending {
                for build in std::mem::take(&mut dialog.report.builds) {
                    self.module.accept_build(build);
                }
                self.rigs.mark_published(&dialog.report.published);
                self.module.mark_published(&dialog.report.published);
            }
        }
    }

    pub(crate) fn publish_press(&mut self) -> bool {
        let Some(dialog) = self.publish.as_mut() else { return false };
        if dialog.press(self.cursor) {
            self.publish = None;
        }
        true
    }

    pub(crate) fn publish_key(&mut self, event: &winit::event::KeyEvent) {
        if let Some(dialog) = self.publish.as_mut() {
            if dialog.key(event.logical_key.as_ref(), event.text.as_deref(), self.mods.control_key() || self.mods.super_key(), self.mods.shift_key()) {
                self.publish = None;
            }
        }
    }

    pub(crate) fn publish_wheel(&mut self, steps: f32) -> bool {
        let Some(dialog) = self.publish.as_mut() else { return false };
        let by = steps.round().clamp(-20.0, 20.0) as isize;
        dialog.offset = dialog.offset.saturating_add_signed(-by);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel() -> Publish {
        Publish::new(Arc::new(|path, _| panic!("Unexpected write from the dialog: {path}")))
    }

    fn click(panel: &mut Publish, hit: Hit) {
        panel.hits = vec![(Rect { x: 0.0, y: 0.0, w: 10.0, h: 10.0 }, hit)];
        assert!(!panel.press((5.0, 5.0)));
    }

    fn line(refusal: Option<String>) -> Line {
        Line {
            item: Version { key: "rig:character.fixture".into(), version: 15 },
            action: Action::Publish, detail: String::new(), needed_by: None,
            chosen: false, refusal,
        }
    }

    fn caption(d: &DrawList, words: &str) -> Rect {
        use deck_kit::base::draw::Prim;

        d.prims().iter().find_map(|p| {
            let Prim::Text { x, y, px, start, end, font, spacing, .. } = *p else { return None };
            (d.text_of(start, end) == words).then(|| Rect {
                x, y, w: d.measure(font, px, words, spacing), h: px * 1.25,
            })
        }).unwrap_or_else(|| panic!("Missing caption {words:?}"))
    }

    #[test]
    fn publish_captions_fit_their_actions_and_clear_the_note_field() {
        use deck_kit::base::{draw::Prim, fonts::Faces, tokens::{BASE, BASE_RANGE, Theme}};

        let mono = deck_outlet::text::mono_ttf();
        for faces in [Faces::shipped(mono), Faces::installed(mono)] {
            let widths = Arc::new(faces.widths());
            for theme in [Theme::Night, Theme::Day] {
                for (room, base) in [((1440.0, 900.0), BASE), ((1024.0, 640.0), BASE_RANGE.1), ((512.0, 480.0), BASE)] {
                    let t = Tokens::new(theme, base);
                    let mut d = DrawList::with_widths(widths.clone());
                    let mut p = panel();
                    p.lines = vec![Line { chosen: true, ..line(None) }];
                    p.report.for_review.push(p.lines[0].item.clone());
                    p.note = Field::with("Ready for review");
                    for (step, buttons) in [
                        (Step::List, &[(Hit::Primary, "Publish 1")][..]),
                        (Step::Confirm, &[(Hit::Back, "Back"), (Hit::Primary, "Confirm")]),
                        (Step::Note, &[(Hit::Back, "Skip review"), (Hit::Primary, "Submit for review")]),
                    ] {
                        d.clear();
                        p.step = step;
                        if step == Step::Confirm {
                            p.lines[0].action = Action::Approve(1);
                        }
                        p.draw(&mut d, &t, room, (0.0, 0.0));
                        let mut right = 0.0;
                        for &(hit, words) in buttons {
                            let (at, _) = p.hits.iter().find(|(_, actual)| {
                                matches!((hit, actual), (Hit::Back, Hit::Back) | (Hit::Primary, Hit::Primary))
                            }).expect("button hit rectangle");
                            let text = caption(&d, words);
                            let pad = t.size.pad;
                            assert!(at.x >= right && at.x + at.w <= room.0, "{theme:?} {room:?}: {words}");
                            assert!(text.x >= at.x + pad && text.x + text.w <= at.x + at.w - pad
                                && text.y >= at.y && text.y + text.h <= at.y + at.h,
                                "{theme:?} {room:?}: {words} at {text:?} over {at:?}");
                            right = at.x + at.w;
                        }
                        if matches!(step, Step::Confirm | Step::Note) {
                            let label = caption(&d, "NOTE (OPTIONAL)");
                            let value = caption(&d, "Ready for review|");
                            let field = d.prims().iter().find_map(|prim| match *prim {
                                Prim::Outline { x, y, w, h, color, .. }
                                    if Some(color) == t.kit("field", "on").border && (Rect { x, y, w, h }).has(value.x, value.y) =>
                                {
                                    Some(Rect { x, y, w, h })
                                }
                                _ => None,
                            }).expect("active note field");
                            assert!(label.x + label.w + t.size.pad * 0.5 <= field.x,
                                "{theme:?} {room:?}: label at {label:?} over {field:?}");
                            assert!(value.x + value.w <= field.x + field.w, "{theme:?} {room:?}: note at {value:?} over {field:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn all_none_and_confirm_keep_a_refusal_out_of_the_send() {
        let mut p = panel();
        p.step = Step::List;
        p.lines = vec![line(None), line(Some("Reload before publishing".into()))];
        click(&mut p, Hit::All);
        assert_eq!(p.count(), 1);
        click(&mut p, Hit::Line(1));
        assert_eq!(p.count(), 1);
        click(&mut p, Hit::Primary);
        assert!(p.step == Step::Confirm && p.job.is_none());
        assert!(!p.key(Key::Named(NamedKey::Escape), None, false, false));
        assert!(p.step == Step::List);
        click(&mut p, Hit::None);
        click(&mut p, Hit::Primary);
        assert!(p.step == Step::List && p.count() == 0 && p.job.is_none());
    }

    #[test]
    fn review_note_consumes_text_and_escape_skips_without_sending() {
        let mut p = panel();
        p.step = Step::Note;
        p.report.for_review.push(line(None).item);
        assert!(!p.key(Key::Character("x"), Some("x"), false, false));
        assert!(!p.key(Key::Named(NamedKey::Backspace), None, false, false));
        assert!(!p.key(Key::Character("Ready"), Some("Ready"), false, false));
        assert_eq!(p.note.text, "Ready");
        assert!(!p.key(Key::Named(NamedKey::Escape), None, false, false));
        assert!(p.step == Step::Report && p.report.for_review.is_empty() && p.job.is_none());
    }

    #[test]
    fn escape_and_close_cannot_discard_an_in_flight_result() {
        let mut p = panel();
        p.step = Step::Sending;
        click(&mut p, Hit::Close);
        assert!(!p.key(Key::Named(NamedKey::Escape), None, false, false));
        assert!(p.sending());
    }
}
