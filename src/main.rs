#![windows_subsystem = "windows"]

use eframe::egui;
use rl_presets::app::App;

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default().with_title("RL Presets").with_inner_size([1120.0, 740.0]).with_min_inner_size([900.0, 600.0]);
    // dev-only: `RLP_WINDOW_POS=x,y` places the window (screenshots use an off-screen position)
    if let Some((x, y)) = std::env::var("RLP_WINDOW_POS").ok().and_then(|v| v.split_once(',').and_then(|(a, b)| Some((a.trim().parse::<f32>().ok()?, b.trim().parse::<f32>().ok()?)))) {
        viewport = viewport.with_position([x, y]);
    }
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    if std::env::var_os("RLP_NOVSYNC").is_some() {
        options.glow_options.vsync = false;
    }
    eframe::run_native("RL Presets", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
