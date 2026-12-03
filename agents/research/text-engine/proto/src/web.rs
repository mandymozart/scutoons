//! The browser host, shaped like deck/spores-web: wgpu on the page's canvas, egui-wgpu draws, the page drives the
//! pointer and keys. Text input comes from the page's textarea (the browser's IME lives there): `preedit` while the IME
//! composes, `commit` when it ends, `text` for plain typing. Each frame tells the page where the caret is (it moves its
//! textarea there, so the candidate window opens at the caret) or, in the hybrid mode, where to lay the visible textarea.
use crate::widget::{fonts, Proto};
use deck_kit::egui::{self, epaint::ClippedPrimitive, Event, ImeEvent, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};
use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};
use wasm_bindgen::prelude::*;

fn err(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

#[wasm_bindgen]
pub struct TextProto {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    canvas: web_sys::HtmlCanvasElement,
    renderer: Renderer,
    ctx: egui::Context,
    proto: Proto,
    events: Vec<Event>,
    scale: f32,
    mods: Modifiers,
    backend: &'static str,
}

#[wasm_bindgen]
impl TextProto {
    /// The widget on `canvas`, its Korean face `kr` (font bytes the page fetched).
    pub async fn create(canvas: web_sys::HtmlCanvasElement, kr: Vec<u8>) -> Result<TextProto, JsValue> {
        let backends = wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL;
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
                label: Some("text-proto"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                trace: wgpu::Trace::Off,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
            })
            .await
            .map_err(err)?;
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(caps.formats[0]);
        let alpha_mode = if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::PreMultiplied) { wgpu::CompositeAlphaMode::PreMultiplied } else { caps.alpha_modes[0] };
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
        let renderer = Renderer::new(&device, format, RendererOptions { msaa_samples: 1, depth_stencil_format: None, dithering: false, predictable_texture_filtering: false });
        let ctx = egui::Context::default();
        fonts(&ctx, kr);
        Ok(TextProto { surface, device, queue, config, canvas, renderer, ctx, proto: Proto::new(true), events: Vec::new(), scale: 1.0, mods: Modifiers::NONE, backend })
    }

    pub fn backend(&self) -> String {
        self.backend.into()
    }

    pub fn set_theme(&mut self, night: bool) {
        self.proto.night = night;
    }

    /// the hybrid: the page's visible textarea edits a focused field
    pub fn set_overlay(&mut self, on: bool) {
        self.proto.overlay = on;
    }

    pub fn resize(&mut self, w: u32, h: u32, scale: f32) {
        self.scale = scale.max(0.5);
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) != (self.config.width, self.config.height) {
            self.canvas.set_width(w);
            self.canvas.set_height(h);
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// the pointer in CSS px: 0 down, 1 move, 2 up
    pub fn pointer(&mut self, x: f32, y: f32, phase: u8, shift: bool) {
        let pos = Pos2::new(x, y);
        self.mods.shift = shift;
        self.events.push(match phase {
            1 => Event::PointerMoved(pos),
            p => Event::PointerButton { pos, button: PointerButton::Primary, pressed: p == 0, modifiers: self.mods },
        });
    }

    /// A key by its DOM name ("Backspace", "ArrowLeft", "a" …). True when a field has the focus (the page then keeps
    /// the key from the browser).
    pub fn key(&mut self, name: &str, shift: bool, ctrl: bool) -> bool {
        let mods = Modifiers { shift, ctrl, command: ctrl, ..Modifiers::NONE };
        let name = if name.len() == 1 { name.to_uppercase() } else { name.to_string() };
        if let Some(key) = Key::from_name(&name) {
            self.events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods });
        }
        self.proto.focus.is_some()
    }

    pub fn text(&mut self, s: String) {
        self.events.push(Event::Text(s));
    }

    pub fn preedit(&mut self, s: String) {
        self.events.push(Event::Ime(ImeEvent::Preedit { text: s, active_range_chars: None }));
    }

    pub fn commit(&mut self, s: String) {
        self.events.push(Event::Ime(ImeEvent::Commit(s)));
    }

    pub fn paste(&mut self, s: String) {
        self.events.push(Event::Paste(s));
    }

    pub fn copy(&mut self, cut: bool) {
        self.events.push(if cut { Event::Cut } else { Event::Copy });
    }

    /// the hybrid's textarea wrote `s` into field `which` (0 the label, 1 the balloon)
    pub fn set_text(&mut self, which: u8, s: String) {
        self.proto.fields[usize::from(which.min(1))].set(&s);
    }

    pub fn field(&self, which: u8) -> String {
        self.proto.fields[usize::from(which.min(1))].text.clone()
    }

    /// a field's box in CSS px [x, y, w, h] (for the test driver)
    pub fn rect(&self, which: u8) -> Vec<f32> {
        let r = self.proto.rect(if which == 0 { crate::widget::Which::Label } else { crate::widget::Which::Balloon });
        vec![r.min.x, r.min.y, r.width(), r.height()]
    }

    pub fn blur(&mut self) {
        self.proto.focus = None;
    }

    /// One frame. JSON: `focus` (0, 1 or null), `ime` [x, y, w, h] of the caret in CSS px, `copy` (text for the
    /// clipboard), `overlay` { which, rect, size, center, text, ink } in the hybrid mode.
    pub fn frame(&mut self) -> Result<String, JsValue> {
        let (w, h) = (self.config.width, self.config.height);
        let area = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32 / self.scale, h as f32 / self.scale));
        let mut raw = RawInput { screen_rect: Some(area), events: std::mem::take(&mut self.events), ..Default::default() };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(self.scale);
        let mut result = Default::default();
        let proto = &mut self.proto;
        let out = self.ctx.run_pass(raw, |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            result = proto.ui(ctx, &painter, area, false);
        });
        let copy = out.platform_output.commands.iter().find_map(|c| match c {
            egui::OutputCommand::CopyText(s) => Some(s.clone()),
            _ => None,
        });
        for (id, deltas) in &out.textures_delta.set {
            for delta in deltas {
                self.renderer.update_texture(&self.device, &self.queue, *id, delta);
            }
        }
        let jobs: Vec<ClippedPrimitive> = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return Ok("{}".into());
            }
            other => return Err(err(format!("the canvas's surface: {other:?}"))),
        };
        let view = frame.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        let desc = ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: out.pixels_per_point };
        let _ = self.renderer.update_buffers(&self.device, &self.queue, &mut enc, &jobs, &desc);
        {
            let mut rp = enc
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    multiview_mask: None,
                    label: Some("text-proto"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.renderer.render(&mut rp, &jobs, &desc);
        }
        self.queue.submit([enc.finish()]);
        self.queue.present(frame);
        for id in &out.textures_delta.free {
            self.renderer.free_texture(id);
        }
        let r = |r: Rect| serde_json::json!([r.min.x, r.min.y, r.width(), r.height()]);
        let json = serde_json::json!({
            "focus": self.proto.focus.map(|w| w as u8),
            "ime": result.ime.map(|(_, caret)| r(caret)),
            "copy": copy,
            "overlay": result.overlay.map(|o| serde_json::json!({
                "which": o.which as u8, "rect": r(o.rect), "size": o.size, "center": o.center, "text": o.text,
                "ink": format!("#{:02x}{:02x}{:02x}", o.ink.r(), o.ink.g(), o.ink.b()),
            })),
        });
        Ok(json.to_string())
    }
}
