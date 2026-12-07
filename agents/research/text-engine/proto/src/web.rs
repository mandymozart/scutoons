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

#[cfg(feature = "ui-timing")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum BenchMode {
    Egui,
    ParleyCache,
    ParleyFresh,
}

#[cfg(feature = "ui-timing")]
struct Bench {
    mode: BenchMode,
    texts: Vec<String>,
    editors: Vec<parley::PlainEditor<[u8; 4]>>,
    fcx: parley::FontContext,
    lcx: parley::LayoutContext<[u8; 4]>,
}

#[cfg(feature = "ui-timing")]
fn bench_line(i: usize) -> String {
    format!("장면 {i:02} — 거기 누구야? 대답해! 지금 옥상으로 와야 해")
}

#[cfg(feature = "ui-timing")]
impl Bench {
    fn new(mode: BenchMode, kr: &[u8]) -> Bench {
        let mut fcx = parley::FontContext::new();
        let families = fcx.collection.register_fonts(parley::fontique::Blob::from(kr.to_vec()), None);
        let name = families.first().and_then(|(id, _)| fcx.collection.family_name(*id)).unwrap_or("sans-serif").to_string();
        let texts: Vec<String> = (0..50).map(bench_line).collect();
        let editors = texts
            .iter()
            .map(|text| {
                let mut ed: parley::PlainEditor<[u8; 4]> = parley::PlainEditor::new(16.0);
                ed.set_text(text);
                ed.set_width(Some(204.0));
                ed.edit_styles().insert(parley::StyleProperty::FontFamily(parley::FontFamily::Source(name.clone().into())));
                ed
            })
            .collect();
        Bench { mode, texts, editors, fcx, lcx: parley::LayoutContext::new() }
    }
}

#[cfg(feature = "ui-timing")]
fn bench_ui(ctx: &egui::Context, painter: &egui::Painter, area: Rect, bench: &mut Bench) {
    use deck_kit::egui::epaint::text::{LayoutJob, TextFormat, TextWrapping};
    use deck_kit::egui::{pos2, vec2, Color32, CornerRadius, FontFamily, FontId, Stroke, StrokeKind};
    let ink = Color32::from_rgb(0x17, 0x19, 0x16);
    let paper = Color32::from_rgba_unmultiplied(255, 255, 255, 224);
    let font = FontId::new(16.0, FontFamily::Proportional);
    let Bench { mode, texts, editors, fcx, lcx } = bench;
    for (i, text) in texts.iter().enumerate() {
        let x = area.min.x + 18.0 + (i % 5) as f32 * 246.0;
        let y = area.min.y + 18.0 + (i / 5) as f32 * 84.0;
        let r = Rect::from_min_size(pos2(x, y), vec2(224.0, 72.0));
        painter.rect_filled(r, CornerRadius::same(8), paper);
        painter.rect_stroke(r, CornerRadius::same(8), Stroke::new(1.0, ink), StrokeKind::Inside);
        if matches!(mode, BenchMode::ParleyCache | BenchMode::ParleyFresh) {
            let ed = &mut editors[i];
            if *mode == BenchMode::ParleyFresh {
                ed.set_width(Some(204.0));
            }
            let mut glyphs = 0usize;
            for line in ed.layout(fcx, lcx).lines() {
                for item in line.items() {
                    if let parley::PositionedLayoutItem::GlyphRun(run) = item {
                        glyphs += run.positioned_glyphs().count();
                    }
                }
            }
            std::hint::black_box(glyphs);
        }
        let mut job = LayoutJob::single_section(text.clone(), TextFormat { font_id: font.clone(), color: ink, ..Default::default() });
        job.wrap = TextWrapping::wrap_at_width(204.0);
        let galley = ctx.fonts_mut(|f| f.layout_job(job));
        painter.galley(pos2(x + 10.0, y + 8.0), galley, ink);
    }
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
    #[cfg(feature = "ui-timing")]
    kr: Vec<u8>,
    #[cfg(feature = "ui-timing")]
    bench: Option<Bench>,
    #[cfg(feature = "ui-timing")]
    frames: u64,
    #[cfg(feature = "ui-timing")]
    painted: u64,
    #[cfg(feature = "ui-timing")]
    pass_ms: Vec<f32>,
    #[cfg(feature = "ui-timing")]
    tessellate_ms: Vec<f32>,
    #[cfg(feature = "ui-timing")]
    render_ms: Vec<f32>,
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
        #[cfg(feature = "ui-timing")]
        let bench_kr = kr.clone();
        fonts(&ctx, kr);
        Ok(TextProto {
            surface,
            device,
            queue,
            config,
            canvas,
            renderer,
            ctx,
            proto: Proto::new(true),
            events: Vec::new(),
            scale: 1.0,
            mods: Modifiers::NONE,
            backend,
            #[cfg(feature = "ui-timing")]
            kr: bench_kr,
            #[cfg(feature = "ui-timing")]
            bench: None,
            #[cfg(feature = "ui-timing")]
            frames: 0,
            #[cfg(feature = "ui-timing")]
            painted: 0,
            #[cfg(feature = "ui-timing")]
            pass_ms: Vec::new(),
            #[cfg(feature = "ui-timing")]
            tessellate_ms: Vec::new(),
            #[cfg(feature = "ui-timing")]
            render_ms: Vec::new(),
        })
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

    /// the measuring load: `egui`, `parley-cache` or `parley-fresh` (`ui-timing`)
    #[cfg(feature = "ui-timing")]
    pub fn bench_text(&mut self, mode: &str) -> bool {
        let mode = match mode {
            "egui" => BenchMode::Egui,
            "parley-cache" => BenchMode::ParleyCache,
            "parley-fresh" => BenchMode::ParleyFresh,
            _ => return false,
        };
        self.bench = Some(Bench::new(mode, &self.kr));
        true
    }

    /// frame count and interface pass/tessellation/render milliseconds as JSON (`ui-timing`)
    #[cfg(feature = "ui-timing")]
    pub fn timing(&self) -> String {
        let stat = |v: &[f32]| {
            if v.is_empty() { return (0.0, 0.0) }
            let mut s = v.to_vec();
            s.sort_by(f32::total_cmp);
            (s.iter().sum::<f32>() / s.len() as f32, s[s.len() * 99 / 100])
        };
        let (pa, pp) = stat(&self.pass_ms);
        let (ta, tp) = stat(&self.tessellate_ms);
        let (ra, rp) = stat(&self.render_ms);
        serde_json::json!({
            "frames": self.frames, "painted": self.painted,
            "passAvg": pa, "passP99": pp, "tessAvg": ta, "tessP99": tp,
            "renderAvg": ra, "renderP99": rp,
        })
        .to_string()
    }

    /// restart the measuring window (`ui-timing`)
    #[cfg(feature = "ui-timing")]
    pub fn timing_reset(&mut self) {
        self.frames = 0;
        self.painted = 0;
        self.pass_ms.clear();
        self.tessellate_ms.clear();
        self.render_ms.clear();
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
        #[cfg(feature = "ui-timing")]
        let mut bench = self.bench.as_mut();
        #[cfg(feature = "ui-timing")]
        let pass_at = web_time::Instant::now();
        let out = self.ctx.run_pass(raw, |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            #[cfg(feature = "ui-timing")]
            match bench.as_deref_mut() {
                Some(b) => bench_ui(ctx, &painter, area, b),
                None => result = proto.ui(ctx, &painter, area, false),
            }
            #[cfg(not(feature = "ui-timing"))]
            {
                result = proto.ui(ctx, &painter, area, false);
            }
        });
        #[cfg(feature = "ui-timing")]
        {
            self.frames += 1;
            self.pass_ms.push(pass_at.elapsed().as_secs_f32() * 1000.0);
        }
        let copy = out.platform_output.commands.iter().find_map(|c| match c {
            egui::OutputCommand::CopyText(s) => Some(s.clone()),
            _ => None,
        });
        for (id, deltas) in &out.textures_delta.set {
            for delta in deltas {
                self.renderer.update_texture(&self.device, &self.queue, *id, delta);
            }
        }
        #[cfg(feature = "ui-timing")]
        let tess_at = web_time::Instant::now();
        let jobs: Vec<ClippedPrimitive> = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        #[cfg(feature = "ui-timing")]
        {
            self.tessellate_ms.push(tess_at.elapsed().as_secs_f32() * 1000.0);
        }
        #[cfg(feature = "ui-timing")]
        let render_at = web_time::Instant::now();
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
        #[cfg(feature = "ui-timing")]
        {
            self.painted += 1;
            self.render_ms.push(render_at.elapsed().as_secs_f32() * 1000.0);
        }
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
