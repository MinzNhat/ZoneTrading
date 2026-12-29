//! Scripted pan that measures frame intervals and the CPU time spent drawing.
use super::{CandleChart, ChartAction};
use makepad_widgets::*;

const FRAMES: usize = 180;

#[derive(Clone, Debug, Default)]
pub struct BenchReport {
    pub bars: usize,
    pub visible: usize,
    pub average_frame_ms: f64,
    pub worst_frame_ms: f64,
    pub average_draw_ms: f64,
    pub worst_draw_ms: f64,
}

pub struct Bench {
    next: NextFrame,
    last: Option<f64>,
    frames: Vec<f64>,
    draws: Vec<f64>,
}

impl Bench {
    pub fn new(next: NextFrame) -> Self {
        Self {
            next,
            last: None,
            frames: Vec::with_capacity(FRAMES),
            draws: Vec::with_capacity(FRAMES),
        }
    }
    pub fn record_draw(&mut self, seconds: f64) {
        self.draws.push(seconds * 1_000.0);
    }
}

fn summary(values: &[f64]) -> (f64, f64) {
    let average = values.iter().sum::<f64>() / values.len().max(1) as f64;
    (average, values.iter().copied().fold(0.0, f64::max))
}

impl CandleChart {
    pub(super) fn handle_bench(&mut self, cx: &mut Cx, event: &Event) {
        let Some(bench) = &mut self.bench else {
            return;
        };
        if bench.next.is_event(event).is_none() {
            return;
        }
        let now = Cx::monotonic_now();
        let first = bench.last.is_none();
        if let Some(last) = bench.last.replace(now) {
            bench.frames.push((now - last) * 1_000.0);
        }
        let count = self.candles.len();
        if bench.frames.len() >= FRAMES {
            let (average_frame_ms, worst_frame_ms) = summary(&bench.frames);
            let (average_draw_ms, worst_draw_ms) = summary(&bench.draws);
            let report = BenchReport {
                bars: count,
                visible: self.view.visible(count).len(),
                average_frame_ms,
                worst_frame_ms,
                average_draw_ms,
                worst_draw_ms,
            };
            self.bench = None;
            self.needs_reset = true;
            cx.widget_action(self.uid, ChartAction::BenchDone(report));
        } else {
            if first {
                // The most bars the chart can show at once: the expensive case.
                self.view.zoom(0.01, self.view.width, count);
            }
            self.view.pan(3.0, count);
            bench.next = cx.new_next_frame();
        }
        self.redraw(cx);
    }
}
