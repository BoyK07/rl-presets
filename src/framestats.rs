//! Dev-only frame timing: `RLP_FRAME_STATS=1` prints one line per second to stderr with the
//! frame count and avg/p95/max of the UI pass and of the whole previous frame (layout,
//! tessellation, paint submission), in milliseconds. A value other than `1` is a file to append to
//! (the release exe has no console).

use std::time::Instant;

#[derive(Default)]
pub struct FrameStats {
    on: bool,
    file: Option<String>,
    origin: Option<Instant>,
    window_start: Option<Instant>,
    ui_ms: Vec<f32>,
    total_ms: Vec<f32>,
    gap_ms: Vec<f32>,
    last_start: Option<Instant>,
    announced: bool,
}

impl FrameStats {
    pub fn from_env() -> FrameStats {
        let v = std::env::var("RLP_FRAME_STATS").unwrap_or_default();
        FrameStats { on: !v.is_empty() && v != "0", file: (v != "1" && v != "0" && !v.is_empty()).then_some(v), ..Default::default() }
    }

    /// Call at the start of a frame; returns the start time when stats are on.
    pub fn begin(&mut self, renderer: impl FnOnce() -> String) -> Option<Instant> {
        if !self.on {
            return None;
        }
        if !self.announced {
            self.announced = true;
            self.emit(format!("framestats renderer={}", renderer()));
        }
        let now = Instant::now();
        if let Some(last) = self.last_start.replace(now) {
            self.gap_ms.push(now.duration_since(last).as_secs_f32() * 1000.0);
        }
        Some(now)
    }

    fn emit(&self, line: String) {
        match &self.file {
            Some(path) => {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                    let _ = writeln!(f, "{line}");
                }
            }
            None => eprintln!("{line}"),
        }
    }

    /// Call at the end of a frame. `prev_total`: CPU seconds eframe measured for the previous frame.
    pub fn end(&mut self, start: Option<Instant>, prev_total: Option<f32>) {
        let Some(start) = start else { return };
        self.ui_ms.push(start.elapsed().as_secs_f32() * 1000.0);
        if let Some(t) = prev_total {
            self.total_ms.push(t * 1000.0);
        }
        let origin = *self.origin.get_or_insert(start);
        let window = *self.window_start.get_or_insert(start);
        if window.elapsed().as_secs_f32() >= 1.0 {
            let line = format!("framestats t={:.0} frames={} ui[{}] total[{}] gap[{}]", origin.elapsed().as_secs_f32(), self.ui_ms.len(), summary(&mut self.ui_ms), summary(&mut self.total_ms), summary(&mut self.gap_ms));
            self.emit(line);
            self.ui_ms.clear();
            self.total_ms.clear();
            self.gap_ms.clear();
            self.window_start = Some(Instant::now());
        }
    }
}

fn summary(v: &mut [f32]) -> String {
    if v.is_empty() {
        return "-".into();
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let avg = v.iter().sum::<f32>() / v.len() as f32;
    let p95 = v[((v.len() as f32 * 0.95) as usize).min(v.len() - 1)];
    format!("avg={avg:.2} p95={p95:.2} max={:.2}", v[v.len() - 1])
}
