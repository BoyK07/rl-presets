//! Dev-only screenshot capture (feature `screenshot`): `RLP_SCREENSHOT=<png>` saves the window
//! after a few settled frames and exits. Used by `docker/run.sh` to review the UI without a screen.

use eframe::egui;

const SETTLE_FRAMES: u32 = 12;

pub struct Shot {
    path: Option<String>,
    frames: u32,
    requested: bool,
}

impl Shot {
    pub fn from_env() -> Shot {
        Shot { path: std::env::var("RLP_SCREENSHOT").ok().filter(|p| !p.is_empty()), frames: 0, requested: false }
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        let Some(path) = self.path.clone() else { return };
        self.frames += 1;
        ctx.request_repaint();
        if self.frames < SETTLE_FRAMES || self.requested {
            return;
        }
        self.requested = true;
        ctx.request_screenshot(move |img| {
            let [w, h] = img.resolution();
            let mut rgba = Vec::with_capacity(w * h * 4);
            for c in img.pixels() {
                rgba.extend_from_slice(&c.to_array());
            }
            let file = std::fs::File::create(&path).expect("create screenshot file");
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().and_then(|mut w| w.write_image_data(&rgba)).expect("write png");
            std::process::exit(0);
        });
    }
}
