//! The Spores widget in the browser (#763): one weave (the spore contract's JSON) drawn by deck-spores into a canvas –
//! the head, the canvas laid out and painted, the press, wheel, drag and keys handled by the widget's own input – and
//! the gestures the creator carries out handed back as JSON from each frame. The page drives it: `create` on a canvas,
//! `resize` in device pixels, the pointer in CSS pixels, `frame` on every animation frame.
#![cfg(target_arch = "wasm32")]

use deck_kit::base::draw::DrawList;
use deck_spores::results::edit as result_edit;
use deck_kit::base::fonts::{Faces, Widths};
use deck_kit::base::graph::Graph;
use deck_kit::base::screen::{Face, Layer, Pictures, Screen};
use deck_kit::base::tokens::{Theme, Tokens};
use deck_kit::editor::controls::Rect;
use deck_kit::egui::epaint::{ClippedPrimitive, TextureId};
use deck_spores::input::{Event, Gesture, Key};
use deck_spores::{menu, view, Hit, State};
use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};
use deck_spores::weave::Drawn;
use protocol::spore_checks::{Candidate, SporeAddition, WireRefusal};
use protocol::spore_network::{Canvas, End, Weave};
use protocol::spore_text::Language;
use deck_spores::hand::{DropTarget, Hand, WireDrag, WireDrop, WireIntent, WirePreview};
use std::collections::HashMap;
use std::sync::Arc;
use wasm_bindgen::prelude::*;
use web_sys::js_sys::Function;

/// the creator's base: 1rem of an editor page, CSS px (shared/tokens/editor.css)
const BASE: f32 = 14.0;
/// an icon's side in the pictures, px; the pictures' width
const ICON: u32 = 48;
const PICTURES_W: u32 = 512;
/// the deck's mono face
const MONO: &[u8] = include_bytes!("../../outlet/assets/IBMPlexMono-Bold-latin.ttf");

fn err(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&format!("{e:#}"))
}

/// Feather's icons, the widget's only pictures
fn pictures() -> Pictures {
    let h = deck_kit::editor::icons::raster_height(PICTURES_W, ICON);
    let mut rgba = vec![255u8; (PICTURES_W * h * 4) as usize];
    rgba.chunks_exact_mut(4).for_each(|p| p[3] = 0);
    let icons = deck_kit::editor::icons::raster(&mut rgba, (PICTURES_W, h), ICON);
    Pictures { size: [PICTURES_W as usize, h as usize], rgba, icons, frames: Vec::new(), thumbs: HashMap::new() }
}

type ResultMenu = (String, Vec<(result_edit::Row, result_edit::Command)>);

#[wasm_bindgen]
pub struct Spores {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    canvas: web_sys::HtmlCanvasElement,
    clear: wgpu::Color,
    screen: Screen,
    renderer: Renderer,
    widths: Arc<Widths>,
    jobs: Vec<ClippedPrimitive>,
    free: Vec<TextureId>,
    tokens: Tokens,
    /// device pixels per CSS pixel
    scale: f32,
    state: State,
    weave: Option<Drawn>,
    /// the level's weave as the page set it (`weave` is it with the unfolded spores drawn in place)
    level: Option<Weave>,
    /// counts every change of what is drawn (a weave set, an inside unfolded or folded): the page re-reads its lists
    revision: u32,
    hand: WireDrag,
    wire_provider: Option<Function>,
    wire_preview: Option<WirePreview>,
    add_menu: Option<(u32, Vec<Option<SporeAddition>>)>,
    add_menu_id: u32,
    control_edit: Option<Gesture>,
    rig_owner: Option<String>,
    result_menu: Option<ResultMenu>,
    result_pointer: result_edit::Pointer,
    result_command: Option<result_edit::Command>,
    hits: Vec<(Rect, Hit)>,
    cursor: (f32, f32),
    gestures: Vec<serde_json::Value>,
    language: Language,
    backend: &'static str,
}

#[wasm_bindgen]
impl Spores {
    /// The widget on `canvas`; `prefer`: "auto" (WebGPU if the browser has an adapter, else WebGL2) or "webgl2".
    pub async fn create(canvas: web_sys::HtmlCanvasElement, prefer: String) -> Result<Spores, JsValue> {
        let backends = if prefer == "webgl2" { wgpu::Backends::GL } else { wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL };
        let instance = wgpu::util::new_instance_with_webgpu_detection(wgpu::InstanceDescriptor { backends, ..wgpu::InstanceDescriptor::new_without_display_handle() }).await;
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone())).map_err(err)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::LowPower, force_fallback_adapter: false, compatible_surface: Some(&surface), apply_limit_buckets: false })
            .await
            .map_err(err)?;
        let backend = match adapter.get_info().backend {
            wgpu::Backend::BrowserWebGpu => "webgpu",
            wgpu::Backend::Gl => "webgl2",
            _ => "other",
        };
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("spores-web"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                trace: wgpu::Trace::Off,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
            })
            .await
            .map_err(err)?;
        let caps = surface.get_capabilities(&adapter);
        let first = *caps.formats.first().ok_or_else(|| err("the canvas offers no format"))?;
        // egui-wgpu writes display values: a non-sRGB surface
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(first);
        // see-through where the browser lets it (the panel's ground shows), else the surface's colour
        let see_through = caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::PreMultiplied);
        let alpha_mode = if see_through { wgpu::CompositeAlphaMode::PreMultiplied } else { caps.alpha_modes[0] };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: canvas.width().max(1),
            height: canvas.height().max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        let faces = Faces::shipped(MONO);
        let widths = Arc::new(faces.widths());
        let mut screen = Screen::with_egui_text(faces, 1);
        screen.set_pictures(pictures());
        let renderer = Renderer::new(&device, format, RendererOptions { msaa_samples: 1, depth_stencil_format: None, dithering: false, predictable_texture_filtering: false });
        let tokens = Tokens::new(Theme::Night, BASE);
        let mut out = Spores {
            surface,
            device,
            queue,
            config,
            canvas,
            clear: wgpu::Color::TRANSPARENT,
            screen,
            renderer,
            widths,
            jobs: Vec::new(),
            free: Vec::new(),
            tokens,
            scale: 1.0,
            state: State::with_menus(),
            weave: None,
            level: None,
            revision: 0,
            hand: WireDrag::default(),
            wire_provider: None,
            wire_preview: None,
            add_menu: None,
            add_menu_id: 0,
            control_edit: None,
            rig_owner: None,
            result_menu: None,
            result_pointer: result_edit::Pointer::default(),
            result_command: None,
            hits: Vec::new(),
            cursor: (0.0, 0.0),
            gestures: Vec::new(),
            language: Language::English,
            backend,
        };
        out.set_clear(see_through);
        Ok(out)
    }

    /// "webgpu" or "webgl2"
    pub fn backend(&self) -> String {
        self.backend.to_string()
    }

    fn set_clear(&mut self, see_through: bool) {
        let c = self.tokens.color.surface;
        self.clear = if see_through { wgpu::Color::TRANSPARENT } else { wgpu::Color { r: c[0].into(), g: c[1].into(), b: c[2].into(), a: 1.0 } };
    }

    /// Blit the browser's small decoded story pictures into the kit atlas.
    pub fn set_story_pictures(&mut self, keys: Vec<String>, rgba: &[u8]) {
        const W: usize = 128;
        const H: usize = 72;
        let count = keys.len().min(64);
        if rgba.len() != count * W * H * 4 { return; }
        self.state.pictures = keys.into_iter().take(count).enumerate().map(|(i, key)| (key, i as u64)).collect();
        let thumbs = rgba.chunks_exact(W * H * 4).enumerate().map(|(i, pixels)| (i as u64, pixels));
        self.screen.set_pictures(pictures().with_thumbs(PICTURES_W as usize, [W, H], thumbs));
    }

    pub fn set_language(&mut self, language: &str) {
        self.language = Language::from_tag(language);
    }

    /// night (the default) or day
    pub fn set_theme(&mut self, night: bool) {
        self.tokens = Tokens::new(if night { Theme::Night } else { Theme::Day }, BASE);
        let see_through = self.clear.a == 0.0;
        self.set_clear(see_through);
        self.screen.again();
    }

    /// the canvas's size in device pixels, `scale` device pixels per CSS pixel
    pub fn resize(&mut self, w: u32, h: u32, scale: f32) {
        let (w, h) = (w.max(1), h.max(1));
        self.scale = scale.max(0.5);
        if (w, h) == (self.config.width, self.config.height) {
            return;
        }
        self.canvas.set_width(w);
        self.canvas.set_height(h);
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.screen.again();
    }

    /// The weave to show. A rig host may supply the owning rig key for result edits.
    pub fn set_weave(&mut self, json: &str, rig_owner: Option<String>) -> Result<(), JsValue> {
        let w: Weave = serde_json::from_str(json).map_err(err)?;
        let rig_owner = rig_owner.filter(|owner| w.scope == protocol::spore_network::Scope::Rig
            && owner.strip_prefix("rig:").is_some_and(|subject| !subject.is_empty()));
        let owner_changed = self.rig_owner != rig_owner;
        let level_changed = self.level.as_ref().is_some_and(|old| old.scope != w.scope || old.context != w.context);
        match &self.level {
            Some(level) if owner_changed || level.scope != w.scope => self.state.rescope(),
            Some(level) => {
                let from = level.context.clone();
                self.state.arrived(&from, &w.context);
            }
            None => {}
        }
        if owner_changed || level_changed {
            self.state.opened_ports.clear();
            self.state.unfolded.clear();
        }
        self.revision = self.revision.wrapping_add(1);
        self.rig_owner = rig_owner;
        self.state.motion.previews = w.scope == protocol::spore_network::Scope::Story;
        let drawn = deck_spores::weave::graph_with_language(&deck_spores::weave::with_unfolded(&w, &self.state.unfolded), &self.state.opened_ports, self.language);
        self.level = Some(w);
        if owner_changed || level_changed || self.weave.as_ref()
            .is_none_or(|old| old.graph.nodes.iter().map(|n| &n.id).ne(drawn.graph.nodes.iter().map(|n| &n.id)))
        {
            self.state.selected.clear();
            self.state.focus = None;
        }
        self.reset_wiring();
        self.weave = Some(drawn);
        Ok(())
    }

    pub fn set_rig_wire_provider(&mut self, provider: Option<Function>) {
        self.reset_wiring();
        self.wire_provider = provider;
    }

    /// The pointer moved to (x, y), CSS pixels in the canvas.
    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.cursor = (x, y);
        self.handle(Event::Drag { at: (x, y) });
    }

    /// A button pressed: 0 the left, 1 the middle (pans; the left pans while space is held).
    pub fn pointer_down(&mut self, x: f32, y: f32, button: u8, shift: bool) {
        self.cursor = (x, y);
        if button > 1 { return; } // The host sends right clicks through context().
        self.result_pointer.cancel();
        self.result_command = None;
        self.result_menu = None;
        self.handle(Event::Shift(shift));
        if button == 1 || self.state.space {
            self.handle(Event::Grab { at: (x, y) });
            return;
        }
        let hit = self.hits.iter().rev().find(|(r, _)| r.has(x, y)).map(|(_, h)| *h);
        // Shift-drag an individual wire to choose among multiple cables feeding one inlet.
        if self.has_rig_provider() && self.hand.press_wire(&self.state.graph, &self.state.wires, hit, shift, self.cursor) {
            self.wire_preview = self.preview_wire();
            return;
        }
        if let Some(hit) = hit {
            let hit = match hit {
                Hit::Node(i) if shift => Hit::NodeAlso(i),
                other => other,
            };
            if self.can_edit_results() {
                if let Some(drawn) = &self.weave {
                    let rem = self.tokens.size.rem(1.0) * self.state.view.zoom;
                    self.result_command = self.result_pointer.press(&self.state, &drawn.weave, hit, self.cursor, rem);
                    if self.result_command.is_some() { return; }
                }
            }
            self.handle(Event::Press { hit, at: (x, y) });
        }
    }

    pub fn pointer_double(&mut self, x: f32, y: f32) -> bool {
        let hit = self.hits.iter().rev().find(|(r, _)| r.has(x, y)).map(|(_, h)| *h);
        hit.is_some_and(|hit| self.handle(Event::DoublePress { hit }))
    }

    /// The right click at (x, y): a spore's menu asked for (a `menu` gesture with the core's lines). True = the widget took it.
    pub fn context(&mut self, x: f32, y: f32) -> bool {
        self.cursor = (x, y);
        self.result_menu = None;
        if self.has_rig_provider() && self.hand.hand().is_none()
            && DropTarget::at(&self.hits, &self.state.wires, self.cursor, None) == DropTarget::Blank
        {
            self.offer_add(None, self.cursor);
            return true;
        }
        let hit = self.hits.iter().rev().find(|(r, _)| r.has(x, y)).map(|(_, h)| *h);
        let result = self.weave.as_ref()
            .and_then(|drawn| result_edit::target(&self.state, &drawn.weave, hit?));
        if result.is_some_and(|id| self.offer_result_menu(&id, (x, y))) { return true; }
        hit.is_some_and(|hit| self.handle(Event::Context { hit, at: (x, y) }))
    }

    /// A line of a spore's menu chosen (its id, menu.rs): its gesture handed out with the next frame. True = it did something.
    pub fn run_action(&mut self, spore: &str, action: &str) -> bool {
        if action.starts_with("result_") {
            let Some((id, choices)) = self.result_menu.take() else { return false };
            if id != spore { return false; }
            return choices.into_iter().find(|(row, _)| row.id == action)
                .is_some_and(|(_, command)| self.result_gesture(command));
        }
        self.result_menu = None;
        let (Some(drawn), Some(action)) = (&self.weave, deck_spores::menu::Action::parse(action)) else { return false };
        let weave = drawn.weave.clone();
        let before = self.state.unfolded.len();
        let g = self.state.run(&weave, spore, action);
        if self.state.unfolded.len() != before {
            self.relay();
        }
        let Some(g) = g else { return self.state.unfolded.len() != before };
        self.gestures.push(gesture_json(&g, &self.state, Some(&weave), self.language));
        true
    }

    /// Spore `spore`'s inside (the weave of the level it enters, JSON) drawn in place.
    pub fn unfold(&mut self, spore: &str, json: &str) -> Result<(), JsValue> {
        let inside: Weave = serde_json::from_str(json).map_err(err)?;
        self.state.unfold(spore, inside);
        self.relay();
        Ok(())
    }

    /// Spore `spore`'s connections (JSON: `[{ dir, port, far, spore? | address? }]`), the weave's reading.
    pub fn connections(&self, spore: &str) -> String {
        use deck_spores::weave::Go;
        let Some(drawn) = &self.weave else { return "[]".into() };
        let list: Vec<_> = deck_spores::weave::connections(&drawn.weave, spore).into_iter().map(|c| {
            let mut row = serde_json::json!({ "dir": if c.dir == protocol::spore_network::Direction::In { "in" } else { "out" }, "port": c.port, "far": c.far });
            match c.go {
                Go::Spore(id) => row["spore"] = id.into(),
                Go::Address(address) => row["address"] = address.into(),
                Go::Nowhere => {}
            }
            row
        }).collect();
        serde_json::Value::Array(list).to_string()
    }

    /// A connection's far address followed (handed out with the next frame); Alt ← comes back.
    pub fn follow(&mut self, address: &str) {
        let json = self.json(&Gesture::Follow(address.to_string()));
        self.gestures.push(json);
    }

    /// A spore of this level picked and focused (a connection's near end).
    pub fn pick(&mut self, spore: &str) {
        if self.state.drawn.iter().any(|(id, _)| id == spore) {
            self.state.focus_on(spore.to_string());
        }
    }

    /// Whether the page can fetch a spore's inside (its scope offers one): Unfold in place is offered only then.
    pub fn set_can_unfold(&mut self, can: bool) {
        self.state.can_unfold = can;
    }

    /// what is drawn changed this many times (the page re-reads connections when it moves)
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// the drawn weave again from the level's, with what is unfolded now
    fn relay(&mut self) {
        let Some(level) = self.level.clone() else { return };
        self.revision = self.revision.wrapping_add(1);
        self.reset_wiring();
        self.weave = Some(deck_spores::weave::graph_with_language(&deck_spores::weave::with_unfolded(&level, &self.state.unfolded), &self.state.opened_ports, self.language));
    }

    fn reset_wiring(&mut self) {
        self.hand.cancel();
        self.control_edit = None;
        self.state.cancel_control_drag();
        self.wire_preview = None;
        self.add_menu = None;
        self.state.grab = None;
        self.state.boxing = None;
        self.result_pointer.cancel();
        self.result_command = None;
        self.result_menu = None;
        self.hits.clear();
        self.gestures.retain(|gesture| match gesture["kind"].as_str() {
            Some("result_edit" | "weave" | "cut" | "reconnect" | "addMenu" | "add_spore" | "fire" | "set") => false,
            Some("menu") => !gesture["actions"][0]["id"].as_str().is_some_and(|id| id.starts_with("result_")),
            _ => true,
        });
    }

    fn has_rig_provider(&self) -> bool {
        self.wire_provider.is_some() && self.weave.as_ref().is_some_and(|drawn| drawn.weave.scope == protocol::spore_network::Scope::Rig)
    }

    fn wire_query(&self, request: serde_json::Value) -> Result<String, String> {
        let provider = self.wire_provider.as_ref().ok_or("This canvas has no rig editor.")?;
        provider.call1(&JsValue::UNDEFINED, &JsValue::from_str(&request.to_string()))
            .map_err(|why| why.as_string().unwrap_or_else(|| "The rig wiring could not be read.".into()))?
            .as_string().ok_or_else(|| "The rig wiring could not be read.".into())
    }

    fn preview_wire(&self) -> Option<WirePreview> {
        let targets = self.hand.hand()?.targets(self.weave.as_ref()?, &self.state.opened_ports)?;
        let ends: Vec<_> = targets.ends().collect();
        let request = serde_json::json!({
            "kind": "preview", "from": targets.from, "targets": ends, "lifted": targets.lifted,
        });
        let reply = self.wire_query(request).and_then(|json| serde_json::from_str::<Vec<Option<String>>>(&json).map_err(|why| why.to_string()));
        let mut reasons = match reply {
            Ok(reasons) if reasons.len() == ends.len() => reasons,
            Ok(_) => vec![Some(WireRefusal::MissingPort.sentence(self.language)); ends.len()],
            Err(why) => vec![Some(why); ends.len()],
        };
        let unfolded = |id: &str| self.state.unfolded_around(id).is_some();
        let inside = unfolded(&targets.from.spore) || targets.lifted.as_deref().is_some_and(unfolded);
        for (end, reason) in ends.into_iter().zip(&mut reasons) {
            if inside || unfolded(&end.spore) {
                *reason = Some(menu::refused_text(matches!(self.language, Language::German)).into());
            }
        }
        targets.preview(reasons)
    }

    fn offer_add(&mut self, from: Option<&End>, at: (f32, f32)) {
        self.offer_page(from, at, menu::AddPage::Palette);
    }

    fn offer_page(&mut self, from: Option<&End>, at: (f32, f32), page: menu::AddPage) {
        self.add_menu = None;
        let rows = (|| {
            if from.is_some_and(|from| self.state.unfolded_around(&from.spore).is_some()) {
                return Err(menu::refused_text(matches!(self.language, Language::German)).into());
            }
            let Some(drawn) = &self.weave else { return Ok(Vec::new()) };
            let candidates: Vec<Candidate> = serde_json::from_str(&self.wire_query(serde_json::json!({ "kind": "candidates", "from": from }))?)
                .map_err(|why| why.to_string())?;
            menu::add_rows(&drawn.weave, from, &candidates, self.language, page).map_err(|why| why.sentence(self.language))
        })();
        let rows = match rows {
            Err(why) => return self.wire_refused(why),
            Ok(rows) if rows.is_empty() => {
                if from.is_some() {
                    self.wire_refused(menu::no_fit(matches!(self.language, Language::German)).into());
                }
                return;
            }
            Ok(rows) => rows,
        };
        self.add_menu_id = self.add_menu_id.wrapping_add(1);
        let actions: Vec<_> = rows.iter().enumerate().map(|(id, row)| serde_json::json!({
            "id": id, "label": row.label, "detail": row.detail, "family": row.family, "reason": row.reason,
        })).collect();
        self.add_menu = Some((self.add_menu_id, rows.into_iter().map(|row| row.reason.is_none().then_some(row.addition)).collect()));
        self.gestures.push(serde_json::json!({ "kind": "addMenu", "menu": self.add_menu_id, "at": [at.0, at.1], "actions": actions }));
    }

    fn wire_refused(&mut self, why: String) {
        self.gestures.push(serde_json::json!({ "kind": "refused", "text": why }));
    }

    pub fn cancel_add(&mut self, menu: u32) {
        if self.add_menu.as_ref().is_some_and(|(current, _)| *current == menu) {
            self.add_menu = None;
        }
    }

    pub fn run_add(&mut self, menu: u32, action: usize) -> bool {
        let Some((current, rows)) = &self.add_menu else { return false };
        if *current != menu { return false; }
        let Some(Some(row)) = rows.get(action) else { return false };
        if let Some(page) = menu::AddPage::from_action(&row.spore_kind) {
            self.offer_page(None, self.cursor, page);
            return true;
        }
        self.gestures.push(serde_json::json!({ "kind": "add_spore", "spore_kind": row.spore_kind, "wire": row.wire }));
        self.add_menu = None;
        true
    }

    pub fn pointer_up(&mut self, x: f32, y: f32) {
        self.cursor = (x, y);
        self.handle(Event::Release);
        let move_result = self.result_pointer.release(self.cursor);
        if let Some(command) = self.result_command.take().or(move_result) {
            if self.can_edit_results() && self.state.over(x, y) {
                self.result_gesture(command);
            }
            return;
        }
        if let Some(edit) = self.control_edit.take() {
            let json = self.json(&edit);
            self.gestures.push(json);
        }
        let Some(drawn) = &self.weave else { return };
        let target = DropTarget::at(&self.hits, &self.state.wires, self.cursor, self.hand.hand().and_then(|hand| hand.lifted));
        let preview = self.wire_preview.take();
        let language = self.language;
        let drop = self.hand.finish_checked(drawn, &self.state.opened_ports, target, self.cursor, language, |from, to, lifted| {
            preview.as_ref().ok_or_else(|| WireRefusal::MissingPort.sentence(language))?.check(from, to, lifted, language)
        });
        let intent = match drop {
            Some(WireDrop::Edit(intent)) => intent,
            Some(WireDrop::Add { from, at }) => return self.offer_add(Some(&from), at),
            Some(WireDrop::Refused(why)) => return self.wire_refused(why),
            None => return,
        };
        if let Some(refused) = self.state.refuses(&intent) {
            let json = self.json(&refused);
            self.gestures.push(json);
            return;
        }
        let gesture = match intent {
            WireIntent::Connect { from, to } => serde_json::json!({ "kind": "weave", "from": from, "to": to }),
            WireIntent::Cut { thread } => serde_json::json!({ "kind": "cut", "thread": thread }),
            WireIntent::Reconnect { thread, to } => serde_json::json!({ "kind": "reconnect", "thread": thread, "to": to }),
        };
        self.gestures.push(gesture);
    }

    pub fn pointer_cancel(&mut self) {
        self.result_menu = None;
        self.result_pointer.cancel();
        self.result_command = None;
        self.hand.cancel();
        self.wire_preview = None;
        self.control_edit = None;
        self.handle(Event::Release);
    }


    /// the wheel at (x, y): `pinch` a trackpad's pinch (zooms), a trackpad's scroll pans (`fingers`), a mouse's notch zooms
    pub fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32, fingers: bool, pinch: bool) -> bool {
        self.handle(Event::Wheel { at: (x, y), delta: (dx, dy), fingers, pinch })
    }

    /// A key ("Tab", "Escape", "f", "g" with ctrl, " " for space down / up). True = the widget took it.
    pub fn key(&mut self, key: &str, down: bool, shift: bool, ctrl: bool) -> bool {
        self.handle(Event::Shift(shift));
        if key == " " {
            return self.handle(Event::Space(down && self.state.over(self.cursor.0, self.cursor.1)));
        }
        if !down {
            return false;
        }
        let key = match key {
            "Tab" => Key::Tab,
            "Enter" => Key::Enter,
            "Escape" => Key::Escape,
            "f" | "F" => Key::Frame,
            "g" | "G" if ctrl => Key::Group,
            "ContextMenu" => Key::Menu,
            "Back" => Key::Back,
            "F10" if shift => Key::Menu,
            _ => return false,
        };
        if matches!(key, Key::Escape) { self.result_menu = None; }
        if matches!(key, Key::Escape) && (self.hand.key(Key::Escape) | self.control_edit.take().is_some() | self.state.cancel_control_drag() | self.result_pointer.cancel() | self.result_command.take().is_some()) {
            self.wire_preview = None;
            self.handle(Event::Release);
            return true;
        }
        self.handle(Event::Key { key, at: self.cursor })
    }

    /// Centre of a visible event button in CSS pixels, in the same frame used by pointer_down.
    pub fn event_button_point(&self, spore: &str) -> Vec<f32> {
        let Some(n) = self.state.graph.nodes.iter().position(|node| node.id == spore) else { return Vec::new() };
        self.hits.iter().find(|(_, hit)| *hit == Hit::Play(n)).map_or_else(Vec::new, |(r, _)|
            vec![r.x + r.w * 0.5, r.y + r.h * 0.5])
    }

    /// what is selected, the focused spore first when there is one (JSON: ids)
    pub fn selection(&self) -> String {
        let mut ids: Vec<&String> = self.state.focus.iter().collect();
        ids.extend(self.state.selected.iter().filter(|s| Some(*s) != self.state.focus.as_ref()));
        serde_json::to_string(&ids).unwrap_or_default()
    }

    /// Centre of a visibly drawn result or its policy spore, in CSS pixels.
    pub fn result_point(&self, id: &str) -> Vec<f32> {
        let Some(drawn) = &self.weave else { return Vec::new() };
        self.hits.iter().find_map(|(r, hit)| {
            if !matches!(hit, Hit::Node(_) | Hit::GroupName(_)) { return None; }
            (result_edit::target(&self.state, &drawn.weave, *hit).as_deref() == Some(id))
                .then(|| vec![r.x + r.w * 0.5, r.y + r.h * 0.5])
        }).unwrap_or_default()
    }

    /// A visible card body in the last painted frame, in CSS pixels.
    pub fn spore_point(&self, id: &str) -> Vec<f32> {
        let Some(index) = self.state.graph.node(id) else { return Vec::new() };
        self.hits.iter().find(|(_, hit)| *hit == Hit::Node(index))
            .map_or_else(Vec::new, |(rect, _)| vec![rect.x + rect.w * 0.5, rect.y + rect.h * 0.5])
    }

    pub fn result_pixels_per_rem(&self) -> f32 {
        self.tokens.size.rem(1.0) * self.state.view.zoom
    }

    fn can_edit_results(&self) -> bool {
        self.rig_owner.is_some() && self.has_rig_provider()
    }

    fn offer_result_menu(&mut self, spore: &str, (x, y): (f32, f32)) -> bool {
        if !self.can_edit_results() { return false; }
        let Some(drawn) = &self.weave else { return false };
        let choices = result_edit::menu(&drawn.weave, spore, &self.state.selected);
        if choices.is_empty() { return false; }
        let actions: Vec<_> = choices.iter().map(|(row, _)| row).collect();
        self.gestures.push(serde_json::json!({ "kind": "menu", "at": [x, y], "spore": spore, "actions": actions }));
        self.result_menu = Some((spore.to_owned(), choices));
        true
    }

    fn result_gesture(&mut self, command: result_edit::Command) -> bool {
        if self.wire_provider.is_none() { return false; }
        let (Some(rig), Some(level)) = (&self.rig_owner, &self.level) else { return false };
        self.gestures.push(serde_json::json!({ "kind": "result_edit", "rig": rig, "level": level.context, "command": command }));
        true
    }

    fn json(&self, g: &Gesture) -> serde_json::Value {
        gesture_json(g, &self.state, self.weave.as_ref().map(|drawn| &drawn.weave), self.language)
    }

    fn handle(&mut self, e: Event) -> bool {
        let toggle_ports = matches!(e, Event::Press { hit: Hit::HiddenPorts(_), .. });
        let unfolded = self.state.unfolded.len();
        let drag = matches!(e, Event::Drag { .. });
        let (took, g) = self.state.handle_weave(e, self.weave.as_ref().map(|drawn| &drawn.weave));
        if toggle_ports {
            if let Some(drawn) = &mut self.weave {
                let next = deck_spores::weave::graph_with_language(&drawn.weave, &self.state.opened_ports, self.language);
                drawn.graph = next.graph;
                drawn.thread_ids = next.thread_ids;
            }
        }
        if self.state.unfolded.len() != unfolded {
            self.relay();
        }
        if let Some(g) = g {
            if let Gesture::Menu { spore, at } = &g {
                self.result_menu = None;
                if self.offer_result_menu(spore, *at) { return took; }
            }
            if let Gesture::Group(ids) = &g {
                if self.can_edit_results() {
                    if let Some(command) = self.weave.as_ref().and_then(|drawn| result_edit::group_command(&drawn.weave, ids)) {
                        self.result_gesture(command);
                        return took;
                    }
                }
            }
            if drag && matches!(g, Gesture::Set { .. }) {
                self.control_edit = Some(g);
                return took;
            }
            if let Gesture::TakePin(pin) = g {
                if self.has_rig_provider() {
                    self.hand.start(Hand::take(&self.state.graph, pin), self.cursor);
                    self.wire_preview = self.preview_wire();
                }
            }
            let json = self.json(&g);
            self.gestures.push(json);
        }
        took
    }

    /// One frame at `secs` (the page's clock): the widget drawn; the gestures since the last frame (JSON array).
    pub fn frame(&mut self, secs: f64) -> Result<String, JsValue> {
        self.state.secs = secs as f32;
        let (w, h) = (self.config.width, self.config.height);
        let (lw, lh) = (w as f32 / self.scale, h as f32 / self.scale);
        let t = &self.tokens;
        let mut d = DrawList::with_widths(self.widths.clone());
        let area = Rect { x: 0.0, y: 0.0, w: lw, h: lh };
        let empty = Graph::default();
        let empty_canvas = Canvas::default();
        let (g, frames, doc) = match &self.weave {
            Some(drawn) => (&drawn.graph, drawn.frames.as_slice(), drawn.weave.canvas.as_ref().unwrap_or(&empty_canvas)),
            None => (&empty, &[][..], &empty_canvas),
        };
        let levels = self.weave.as_ref().map_or(&[][..], |drawn| drawn.weave.levels.as_slice());
        let mut hits = view::head(&mut d, t, &self.state, (g, levels), area, self.cursor);
        let canvas = Rect { x: 0.0, y: t.size.row, w: lw, h: (lh - t.size.row).max(0.0) };
        let weave = self.weave.as_ref().map(|drawn| &drawn.weave);
        let preview = self.result_pointer.preview(self.cursor).and_then(|edit| result_edit::preview_canvas(weave?, edit));
        let doc = preview.as_ref().unwrap_or(doc);
        let laid = view::lay(t, &mut self.state, (g, frames, doc, weave), self.cursor, canvas);
        let none = |_: &str| None;
        let lent = view::Lent { weave, german: matches!(self.language, Language::German), flow: Some(secs as f32), lifted: self.hand.hand().and_then(|hand| hand.lifted), marked: &[], editing: &none };
        hits.extend(view::paint(&mut d, t, &mut self.state, (g, &laid, doc), lent, self.cursor));
        if let Some(hand) = self.hand.hand() {
            view::paint_hand(&mut d, t, &laid.cam, &self.state, hand, self.wire_preview.as_ref(), self.cursor);
        }
        d.clip(None);
        self.hits = hits;
        self.screen.set(0, Some(Layer { list: d, scale: self.scale, grid: self.scale, face: Face::Mono }));
        let painted = self.screen.frame((w, h));
        self.screen.take(0);
        if let Some(p) = painted {
            for id in self.free.drain(..) {
                self.renderer.free_texture(&id);
            }
            for (id, delta) in &p.set {
                self.renderer.update_texture(&self.device, &self.queue, *id, delta);
            }
            self.free = p.free;
            self.jobs = p.primitives;
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                self.screen.again();
                return Ok("[]".into());
            }
            other => return Err(err(format!("the canvas's surface: {other:?}"))),
        };
        let view = frame.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        let desc = ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: 1.0 };
        let _ = self.renderer.update_buffers(&self.device, &self.queue, &mut enc, &self.jobs, &desc);
        {
            let mut rp = enc
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    multiview_mask: None,
                    label: Some("spores"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(self.clear), store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.renderer.render(&mut rp, &self.jobs, &desc);
        }
        self.queue.submit([enc.finish()]);
        self.queue.present(frame);
        let out = serde_json::Value::Array(std::mem::take(&mut self.gestures));
        Ok(out.to_string())
    }
}

/// a gesture as the page reads it: `{ "kind": …, … }`; a menu carries its lines, as the core lists them
fn gesture_json(g: &Gesture, state: &State, weave: Option<&Weave>, language: Language) -> serde_json::Value {
    use serde_json::json;
    match g {
        Gesture::Level(address) => json!({ "kind": "level", "address": address }),
        Gesture::OpenEditor(address) => json!({ "kind": "openEditor", "address": address }),
        Gesture::Enter(address) => json!({ "kind": "enter", "address": address }),
        Gesture::Follow(address) => json!({ "kind": "follow", "address": address }),
        Gesture::Set { spore, item, value } => json!({ "kind": "set", "spore": spore, "item": item, "value": value }),
        Gesture::Fire { spore, item } => json!({ "kind": "fire", "spore": spore, "item": item }),
        Gesture::Fold(id) => json!({ "kind": "fold", "spore": id }),
        Gesture::Group(ids) => json!({ "kind": "group", "spores": ids }),
        Gesture::Note(near) => json!({ "kind": "note", "near": near }),
        Gesture::RenameGroup(k) => json!({ "kind": "renameGroup", "group": k }),
        Gesture::RecolourGroup(k) => json!({ "kind": "recolourGroup", "group": k }),
        Gesture::FoldGroup(k) => json!({ "kind": "foldGroup", "group": k }),
        Gesture::EditNote(k) => json!({ "kind": "editNote", "note": k }),
        Gesture::TakePin((spore, out, port)) => json!({ "kind": "takePort", "spore": spore, "outlet": out, "port": port }),
        Gesture::TakeSpore { id, from } => json!({ "kind": "takeSpore", "spore": id, "at": [from.0, from.1] }),
        Gesture::Unfold { spore, address } => json!({ "kind": "unfold", "spore": spore, "address": address }),
        Gesture::Refused(spore) => json!({ "kind": "refused", "spore": spore, "text": deck_spores::menu::refused_text(matches!(language, Language::German)) }),
        Gesture::Menu { spore, at } => {
            let lines = weave.map(|w| deck_spores::menu::lines(state, w, spore, matches!(language, Language::German))).unwrap_or_default();
            let actions: Vec<_> = lines.iter().map(|line| json!({ "id": line.action.id(), "label": line.label, "enabled": line.enabled })).collect();
            json!({ "kind": "menu", "spore": spore, "at": [at.0, at.1], "actions": actions })
        }
    }
}
