//! The native host: eframe (winit, wgpu) shows the widget; winit hands the IME's preedit and commit to egui, egui to
//! the widget, and the widget's `IMEOutput` puts the candidate window at the caret. `--day` starts by day; F2 switches.
#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    use text_proto::widget::{fonts, Proto};
    let kr = [r"C:\Windows\Fonts\NotoSansKR-VF.ttf", r"C:\Windows\Fonts\malgun.ttf", "/System/Library/Fonts/AppleSDGothicNeo.ttc"]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
        .expect("a Korean face (Noto Sans KR or Malgun Gothic)");
    let night = !std::env::args().any(|a| a == "--day");
    struct App(Proto);
    impl eframe::App for App {
        fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
            if ui.ctx().input(|i| i.key_pressed(eframe::egui::Key::F2)) {
                self.0.night = !self.0.night;
            }
            let area = ui.max_rect();
            let painter = ui.painter().clone();
            self.0.ui(ui.ctx(), &painter, area, true);
        }
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([700.0, 380.0]).with_title("text-proto (#775)"),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "text-proto",
        options,
        Box::new(move |cc| {
            fonts(&cc.egui_ctx, kr);
            Ok(Box::new(App(Proto::new(night))))
        }),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}
