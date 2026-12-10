#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use rl_presets::app::App;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("RL Presets").with_inner_size([1150.0, 720.0]).with_min_inner_size([800.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("RL Presets", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
