//! What lies behind the candles: the large sessions, the name of the symbol and the lines
//! between two trading days.
use super::{paint::Style, theme_colour, CandleChart};
use makepad_widgets::*;
use std::ops::Range;
use zt_application::chart_settings::Key;
use zt_core::time::session::sessions_at;
use zt_core::time::session::Sessions;
use zt_ui::{
    components::{rect, Weight},
    tokens::{alpha, rgb, Rgba},
};

const DAY: i64 = 86_400;
const NAME_SIZE: f64 = 56.0;

fn tint(sessions: Sessions) -> Rgba {
    match sessions {
        Sessions::Asia => alpha(rgb(0xffc107), 0.07),
        Sessions::London => alpha(rgb(0x2196f3), 0.07),
        Sessions::NewYork => alpha(rgb(0xef5350), 0.07),
        Sessions::AsiaLondon => alpha(rgb(0x00bca0), 0.10),
        Sessions::LondonNewYork => alpha(rgb(0x9c27b0), 0.10),
    }
}

impl CandleChart {
    pub(super) fn paint_backdrop(&mut self, cx: &mut Cx2d, style: &Style, visible: Range<usize>) {
        let within_days = self.bar_seconds() < DAY;
        if style.look.sessions && within_days {
            self.paint_sessions(cx, visible.clone());
        }
        if style.look.watermark && !self.name.is_empty() {
            self.paint.layer(cx);
            let ink = alpha(self.palette.foreground, 0.04);
            let (name, plot) = (self.name.clone(), self.plot);
            let ink = (NAME_SIZE, Weight::Semibold, ink);
            self.paint.text(cx, &name, plot, 0.5, ink);
            self.draw_mark.new_draw_call(cx);
        }
        if style.look.breaks.shown && within_days {
            self.paint_breaks(cx, style, visible);
        }
    }

    fn paint_sessions(&mut self, cx: &mut Cx2d, visible: Range<usize>) {
        let plot = self.plot;
        let edge = |index: usize| self.view.x_of(index as f64 - 0.5);
        let mut runs: Vec<(Sessions, f64, f64)> = Vec::new();
        // Every session begins and ends with an hour.
        let mut hour = (i64::MIN, None);
        let mut last = None;
        for index in visible {
            let time = self.candles[index].time.value();
            if hour.0 != time.div_euclid(3_600) {
                hour = (time.div_euclid(3_600), sessions_at(time));
            }
            match (hour.1, runs.last_mut()) {
                (Some(open), Some(run)) if last == Some(open) => run.2 = edge(index + 1),
                (Some(open), _) => runs.push((open, edge(index), edge(index + 1))),
                (None, _) => {}
            }
            last = hour.1;
        }
        for (sessions, from, to) in runs {
            let at = rect(plot.pos.x + from, plot.pos.y, to - from, plot.size.y);
            self.mark(cx, at, tint(sessions));
        }
    }

    fn paint_breaks(&mut self, cx: &mut Cx2d, style: &Style, visible: Range<usize>) {
        let line = &style.look.breaks;
        let own = line.colour.map(rgb);
        let ink = own.unwrap_or(theme_colour(Key::BreakLine, &self.palette, None));
        let day = |index: usize| self.market.trading_day(self.candles[index].time.value());
        let from = visible.start.max(1);
        let begins = (from..visible.end).filter(|index| day(*index) != day(index - 1));
        for index in begins.collect::<Vec<usize>>() {
            let x = self.plot.pos.x + self.view.x_of(index as f64);
            self.rule(cx, line, true, x, ink);
        }
    }
}
