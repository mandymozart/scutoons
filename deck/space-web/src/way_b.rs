//! The way-B measurement in the browser (deck-space way_b.rs): the canvas, its GPU and the copy of the camera's `<video>`
//! into a texture. The page forwards the tracker's and the camera's numbers; what they mean, which picture a pose is
//! drawn with and what is measured is deck-space's.
use crate::{err, mirror_of, open_canvas, CanvasGpu, Page};
use deck_space::graph::{Graph, Kind};
use deck_space::quality::Rung;
use deck_space::scene::Scene;
use deck_space::space::being::Look;
use deck_space::space::portrait::Portraits;
use deck_space::space::Space;
use deck_space::stage::{Over, Stage, Tick};
use deck_space::tempo;
use deck_space::way_b::report::Mode;
use deck_space::way_b::{canvas_size, Show, STAGE};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use wasm_bindgen::prelude::*;

/// the deck's side: a stage of its own renderer
struct View {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    canvas: web_sys::HtmlCanvasElement,
    graph: Graph,
    values: Page,
    stage: Stage,
    space: Space,
    camera: (u32, u32),
    lost: Arc<AtomicBool>,
}

#[wasm_bindgen]
pub struct WayB {
    show: Show,
    view: Option<View>,
    /// the last frame's time (ms)
    last: f64,
}

#[wasm_bindgen]
impl WayB {
    /// `mode`: "deck", "tracking" or "combined". Without a canvas nothing is drawn here (tracking alone). `prefer` as
    /// `SpaceView::create`.
    pub async fn create(mode: String, minutes: f64, canvas: Option<web_sys::HtmlCanvasElement>, prefer: String) -> Result<WayB, JsValue> {
        let mode = Mode::parse(&mode).ok_or_else(|| err(format!("no mode '{mode}'")))?;
        let mut show = Show::new(mode, minutes);
        show.run.fact("build", deck_space::BUILD.into());
        let view = match canvas {
            Some(c) => Some(View::open(c, &prefer, &mut show).await?),
            None => None,
        };
        Ok(WayB { show, view, last: 0.0 })
    }

    /// the page's size in CSS pixels and its device pixels each; the size drawn: width, height
    pub fn resize(&mut self, width: f64, height: f64, ratio: f64) -> Vec<u32> {
        let (w, h) = canvas_size((width, height), ratio);
        self.show.run.fact("canvas", serde_json::json!([w, h]));
        if let Some(v) = self.view.as_mut() {
            v.resize(w, h);
        }
        vec![w, h]
    }

    /// The camera's picture now, if it is a new one. `count`: the browser's count of pictures shown; `taken`: when the
    /// camera took it, on the page's clock (NaN: not said); `now` (ms).
    pub fn picture(&mut self, video: &web_sys::HtmlVideoElement, count: f64, taken: f64, now: f64) {
        let size = (video.video_width(), video.video_height());
        if size.0 == 0 || size.1 == 0 {
            return;
        }
        // tracking alone: the tracker draws it
        let Some(view) = self.view.as_mut() else { return self.show.drawn_elsewhere(size, count, now) };
        if view.camera != size {
            view.camera = size;
            self.show.forget_pictures();
            self.show.run.fact("camera", serde_json::json!([size.0, size.1]));
        }
        let Some(gpu) = view.stage.space_gpu() else { return };
        let Some(slot) = self.show.picture(video.current_time() * 1000.0, Some(taken).filter(|t| t.is_finite()), count, now) else { return };
        let texture = gpu.camera_picture(&view.device, size).texture(slot);
        view.queue.copy_external_image_to_texture(
            &wgpu::CopyExternalImageSourceInfo { source: wgpu::ExternalImageSource::HTMLVideoElement(video.clone()), origin: wgpu::Origin2d::ZERO, flip_y: false },
            wgpu::CopyExternalImageDestInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
                color_space: wgpu::PredefinedColorSpace::Srgb,
                premultiplied_alpha: false,
            },
            texture.size(),
        );
    }

    /// the tracker read the picture of `seconds` (the camera's clock) into its texture number `texture`
    pub fn filled(&mut self, texture: u32, seconds: f64) {
        self.show.filled(texture, seconds * 1000.0);
    }

    /// the tracker sees the target: position (3), rotation (4), scale, scaled width, the picture's share of the frame
    pub fn seen(&mut self, numbers: &[f64], now: f64) {
        self.show.target(Some(numbers), now);
    }

    pub fn unseen(&mut self, now: f64) {
        self.show.target(None, now);
    }

    /// the tracker's camera, from the picture in `texture`: position (3), rotation (4), projection (16)
    pub fn pose(&mut self, texture: u32, numbers: &[f64], now: f64) {
        self.show.pose(texture, numbers, now);
    }

    /// one animation frame: drawn when there is a canvas
    pub fn frame(&mut self, now: f64) -> Result<(), JsValue> {
        let dt = ((now - self.last) * 1e-3).clamp(0.0, 0.1) as f32;
        self.last = now;
        if let Some(v) = self.view.as_mut() {
            if v.lost.swap(false, Ordering::Relaxed) {
                self.show.run.event("lost: the deck's device", now);
            }
            if self.show.run.mode == Mode::Deck {
                self.show.stand_in(now, v.config.width as f32 / v.config.height as f32);
            }
            v.draw(&mut self.show, dt, (now * 1e-3) as f32)?;
        }
        self.show.frame(now);
        Ok(())
    }

    /// something of the start is there
    pub fn mark(&mut self, name: &str, now: f64) {
        self.show.run.mark(name, now);
    }

    /// a lost context (`lost: …`), the page `hidden` or `shown`, an error
    pub fn event(&mut self, name: &str, now: f64) {
        self.show.run.event(name, now);
    }

    /// what the browser says of itself, for the report
    pub fn fact(&mut self, name: &str, value: &str) {
        self.show.run.fact(name, value.into());
    }

    pub fn done(&self) -> bool {
        self.show.run.done()
    }

    /// the run in a few words, cheap enough to ask while it measures
    pub fn line(&self) -> String {
        self.show.line()
    }

    /// the run so far (JSON)
    pub fn report(&self) -> String {
        self.show.run.report().to_string()
    }
}

impl View {
    async fn open(canvas: web_sys::HtmlCanvasElement, prefer: &str, show: &mut Show) -> Result<View, JsValue> {
        let element = canvas.clone();
        let (w, h) = (canvas.width().max(1), canvas.height().max(1));
        let CanvasGpu { surface, device, queue, format, alpha, backend, name } = open_canvas(canvas, prefer).await?;
        show.run.fact("backend", backend.into());
        show.run.fact("gpu", name.into());
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        device.set_device_lost_callback(move |_, _| flag.store(true, Ordering::Relaxed));
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: w,
            height: h,
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: alpha,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        let graph = Graph::build(&Scene::parse(STAGE).map_err(err)?).map_err(err)?;
        let node = graph.first(Kind::Space).ok_or_else(|| err("the measurement's stage has no space"))?;
        let mut stage = Stage::new(&device, &queue, format, (w, h), 1.0, 1.0, false).await.map_err(err)?;
        stage.set_host_quality(Rung { bloom: false, fxaa: false, lights: 0, ..Rung::default() });
        stage.load(&device, format, &graph, Vec::new()).await.map_err(err)?;
        let mut space = Space::new(&graph, node, &Look::default(), std::path::Path::new(""), Portraits::manual());
        space.fit_screen(w as f32, h as f32);
        let values = Page { mirror: mirror_of(&graph), turned: Vec::new() };
        Ok(View { surface, device, queue, config, canvas: element, graph, values, stage, space, camera: (0, 0), lost })
    }

    fn resize(&mut self, w: u32, h: u32) {
        if (w, h) == (self.config.width, self.config.height) {
            return;
        }
        self.canvas.set_width(w);
        self.canvas.set_height(h);
        (self.config.width, self.config.height) = (w, h);
        self.surface.configure(&self.device, &self.config);
        self.space.fit_screen(w as f32, h as f32);
        self.stage.resize(&self.device, (w, h));
    }

    fn draw(&mut self, show: &mut Show, dt: f32, time: f32) -> Result<(), JsValue> {
        let slot = show.apply(&mut self.space);
        if let (Some(slot), Some(gpu)) = (slot, self.stage.space_gpu()) {
            gpu.camera_picture(&self.device, self.camera).show(slot);
        }
        let beat = tempo::Now::default();
        self.space.update(dt, time, &mut self.values, &beat, &|_, _| 0.0);
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            other => return Err(err(format!("the canvas's surface: {other:?}"))),
        };
        let view = frame.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        let tick = Tick { graph: &self.graph, input: &|_, _, d| d, tempo: &beat, time, dt };
        let over = Over { hud: None, splash: (0.0, false), label_centred: true, label_hidden: true, hud_at: None };
        self.stage.frame(&self.device, &self.queue, &mut enc, &view, &tick, &over, Some(&mut self.space));
        self.queue.submit([enc.finish()]);
        self.queue.present(frame);
        Ok(())
    }
}
