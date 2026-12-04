//! Browser surface for deck-kit's draw lists.
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::fonts::{Faces, Widths};
use deck_kit::base::screen::{Face, Layer, Pictures, Screen};
use deck_kit::base::tokens::Rgba;
use deck_kit::egui::epaint::{ClippedPrimitive, Mesh, Primitive, TextureId};
use deck_kit::egui::{pos2, vec2, Color32};
use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};
use std::collections::HashMap;
use std::sync::Arc;
use wasm_bindgen::JsValue;

/// an icon's side in the pictures, px; the pictures' width
const ICON: u32 = 48;
pub(super) const PICTURES_W: u32 = 512;
/// the deck's mono face
const MONO: &[u8] = include_bytes!("../../outlet/assets/IBMPlexMono-Bold-latin.ttf");

pub(super) fn err(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&format!("{e:#}"))
}

/// Feather's icons, the widget's only pictures
pub(super) fn pictures() -> Pictures {
    let h = deck_kit::editor::icons::raster_height(PICTURES_W, ICON);
    let mut rgba = vec![255u8; (PICTURES_W * h * 4) as usize];
    rgba.chunks_exact_mut(4).for_each(|p| p[3] = 0);
    let icons = deck_kit::editor::icons::raster(&mut rgba, (PICTURES_W, h), ICON);
    Pictures {
        size: [PICTURES_W as usize, h as usize],
        rgba,
        icons,
        frames: Vec::new(),
        thumbs: HashMap::new(),
    }
}

pub(super) struct CanvasSurface {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    canvas: web_sys::HtmlCanvasElement,
    transparent: bool,
    screen: Screen,
    renderer: Renderer,
    widths: Arc<Widths>,
    jobs: Vec<ClippedPrimitive>,
    free: Vec<TextureId>,
    under: Vec<TextureId>,
    scale: f32,
    pub(super) backend: &'static str,
}

impl CanvasSurface {
    pub(super) async fn create(
        canvas: web_sys::HtmlCanvasElement,
        prefer: &str,
    ) -> Result<Self, JsValue> {
        let backends = if prefer == "webgl2" {
            wgpu::Backends::GL
        } else {
            wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL
        };
        let instance = wgpu::util::new_instance_with_webgpu_detection(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        })
        .await;
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(err)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
                apply_limit_buckets: false,
            })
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
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                trace: wgpu::Trace::Off,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
            })
            .await
            .map_err(err)?;
        let caps = surface.get_capabilities(&adapter);
        let first = *caps
            .formats
            .first()
            .ok_or_else(|| err("the canvas offers no format"))?;
        // egui-wgpu writes display values: a non-sRGB surface
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(first);
        // see-through where the browser lets it (the panel's ground shows), else the surface's colour
        let see_through = caps
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::PreMultiplied);
        let alpha_mode = if see_through {
            wgpu::CompositeAlphaMode::PreMultiplied
        } else {
            caps.alpha_modes[0]
        };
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
        let renderer = Renderer::new(
            &device,
            format,
            RendererOptions {
                msaa_samples: 1,
                depth_stencil_format: None,
                dithering: false,
                predictable_texture_filtering: false,
            },
        );
        Ok(Self {
            surface,
            device,
            queue,
            config,
            canvas,
            screen,
            renderer,
            widths,
            backend,
            transparent: see_through,
            scale: 1.0,
            jobs: Vec::new(),
            free: Vec::new(),
            under: Vec::new(),
        })
    }

    pub(super) fn repaint(&mut self) {
        self.screen.again();
    }

    pub(super) fn set_pictures(&mut self, pictures: Pictures) {
        self.screen.set_pictures(pictures);
    }

    /// the canvas's size in device pixels, `scale` device pixels per CSS pixel
    pub(super) fn resize(&mut self, w: u32, h: u32, scale: f32) {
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

    pub(super) fn area(&self) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            w: self.config.width as f32 / self.scale,
            h: self.config.height as f32 / self.scale,
        }
    }

    pub(super) fn draw_list(&self) -> DrawList {
        DrawList::with_widths(self.widths.clone())
    }

    pub(super) fn paint(&mut self, d: DrawList, ground: Rgba) -> Result<bool, JsValue> {
        self.paint_with(d, ground, &[])
    }

    pub(super) fn graphics(&self) -> (&wgpu::Device, &wgpu::Queue, f32) {
        (&self.device, &self.queue, self.scale)
    }

    pub(super) fn paint_with(&mut self, d: DrawList, ground: Rgba, images: &[(Rect, &wgpu::TextureView, bool)]) -> Result<bool, JsValue> {
        let (w, h) = (self.config.width, self.config.height);
        let clear = if self.transparent {
            wgpu::Color::TRANSPARENT
        } else {
            wgpu::Color {
                r: ground[0].into(),
                g: ground[1].into(),
                b: ground[2].into(),
                a: 1.0,
            }
        };
        self.screen.set(
            0,
            Some(Layer {
                list: d,
                scale: self.scale,
                grid: self.scale,
                face: Face::Mono,
            }),
        );
        let painted = self.screen.frame((w, h));
        self.screen.take(0);
        if let Some(p) = painted {
            for id in self.free.drain(..) {
                self.renderer.free_texture(&id);
            }
            for (id, delta) in &p.set {
                self.renderer
                    .update_texture(&self.device, &self.queue, *id, delta);
            }
            self.free = p.free;
            self.jobs = p.primitives;
        }
        let clip_rect = deck_kit::egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(w as f32, h as f32));
        let keep = images.len().min(self.under.len());
        for id in self.under.drain(keep..) {
            self.renderer.free_texture(&id);
        }
        let mut jobs = Vec::new();
        for (i, (rect, view, fresh)) in images.iter().enumerate() {
            let id = match self.under.get(i) {
                Some(&id) => {
                    if *fresh {
                        self.renderer.update_egui_texture_from_wgpu_texture(&self.device, view, wgpu::FilterMode::Linear, id);
                    }
                    id
                }
                None => {
                    let id = self.renderer.register_native_texture(&self.device, view, wgpu::FilterMode::Linear);
                    self.under.push(id);
                    id
                }
            };
            let mut mesh = Mesh::with_texture(id);
            let r = deck_kit::egui::Rect::from_min_size(
                pos2(rect.x * self.scale, rect.y * self.scale), vec2(rect.w * self.scale, rect.h * self.scale),
            );
            mesh.add_rect_with_uv(r, deck_kit::egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            jobs.push(ClippedPrimitive { clip_rect, primitive: Primitive::Mesh(mesh) });
        }
        let jobs = if jobs.is_empty() {
            &self.jobs
        } else {
            jobs.extend(self.jobs.iter().cloned());
            &jobs
        };
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                self.screen.again();
                return Ok(false);
            }
            other => return Err(err(format!("the canvas's surface: {other:?}"))),
        };
        let view = frame.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        let desc = ScreenDescriptor {
            size_in_pixels: [w, h],
            pixels_per_point: 1.0,
        };
        let _ =
            self.renderer
                .update_buffers(&self.device, &self.queue, &mut enc, jobs, &desc);
        {
            let mut rp = enc
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    multiview_mask: None,
                    label: Some("editor widget"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(clear),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.renderer.render(&mut rp, jobs, &desc);
        }
        self.queue.submit([enc.finish()]);
        self.queue.present(frame);
        Ok(true)
    }
}
