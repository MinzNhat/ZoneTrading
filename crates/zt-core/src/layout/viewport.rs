//! Pure chart viewport: logical bar indexes on X, and on Y a price range that fits the candles
//! until someone drags it.
use crate::market::Candle;
use std::ops::Range;

/// Pixels between two candles on a fresh chart.
pub const DEFAULT_BAR_SPACING: f64 = 6.0;
const MIN_BAR_SPACING: f64 = 0.5;
const MAX_BAR_SPACING: f64 = 120.0;
/// Room after the newest bar in a fresh view: at least this many pixels and bars.
const RIGHT_ROOM: f64 = 72.0;
const RIGHT_BARS: f64 = 8.0;
/// On a wide chart, this share of its width.
const RIGHT_SHARE: f64 = 0.09;
/// Bars that always stay on screen, so the chart cannot be dragged away completely.
const MIN_VISIBLE_BARS: f64 = 2.0;

/// `right` is the logical index at the right edge of the plot; bar `i` is centred at `i`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    /// Width of the plot in pixels.
    pub width: f64,
    /// Pixels between two candles.
    pub spacing: f64,
    /// Bar place at the right edge.
    pub right: f64,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            width: 0.0,
            spacing: DEFAULT_BAR_SPACING,
            right: 0.0,
        }
    }
}

impl Viewport {
    /// Default view: default spacing with the latest bar near the right edge, with room
    /// beside it for the price tag and its countdown, as TradingView leaves.
    pub fn reset(&mut self, bars: usize) {
        self.spacing = DEFAULT_BAR_SPACING;
        // Wider charts (tablets, desktops) leave more, phones the least.
        let pixels = RIGHT_ROOM.max(self.width * RIGHT_SHARE);
        let room = (pixels / self.spacing).max(RIGHT_BARS);
        self.right = bars as f64 - 1.0 + room;
        self.clamp(bars);
    }

    /// Pixels across of a bar place.
    pub fn x_of(&self, index: f64) -> f64 {
        self.width - (self.right - index) * self.spacing
    }

    /// Bar place at pixels across.
    pub fn index_at(&self, x: f64) -> f64 {
        self.right - (self.width - x) / self.spacing
    }

    /// Moves the content by `dx` pixels, like a finger dragging it.
    pub fn pan(&mut self, dx: f64, bars: usize) {
        if dx.is_finite() {
            self.right -= dx / self.spacing;
            self.clamp(bars);
        }
    }

    /// Scales around `x`; the bar under that pixel stays there.
    pub fn zoom(&mut self, factor: f64, x: f64, bars: usize) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let anchor = self.index_at(x);
        self.spacing = (self.spacing * factor).clamp(MIN_BAR_SPACING, MAX_BAR_SPACING);
        self.right = anchor + (self.width - x) / self.spacing;
        self.clamp(bars);
    }

    /// Another bar width; the right edge stays.
    pub fn stretch(&mut self, spacing: f64, bars: usize) {
        if spacing.is_finite() {
            self.spacing = spacing.clamp(MIN_BAR_SPACING, MAX_BAR_SPACING);
            self.clamp(bars);
        }
    }

    /// Keeps the right edge and spacing: only more or fewer old bars become visible.
    pub fn resize(&mut self, width: f64, bars: usize) {
        self.width = width.max(0.0);
        self.clamp(bars);
    }

    /// Moves the view by whole bars; positive moves it right.
    pub fn shift(&mut self, bars: i64) {
        self.right += bars as f64;
    }

    /// Bars that touch the plot, clipped to the data.
    pub fn visible(&self, bars: usize) -> Range<usize> {
        let limit = |value: f64| value.clamp(0.0, bars as f64) as usize;
        let from = limit((self.index_at(0.0) - 0.5).floor());
        from..limit((self.right + 0.5).ceil() + 1.0).max(from)
    }

    fn clamp(&mut self, bars: usize) {
        let shown = self.width / self.spacing;
        let keep = MIN_VISIBLE_BARS.min(bars as f64);
        self.right = self
            .right
            .clamp(keep, (bars as f64 + shown - keep).max(keep));
    }
}

/// Price range of the plot. `top` is the higher price.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceScale {
    /// Price at the top edge.
    pub top: f64,
    /// Price at the bottom edge.
    pub bottom: f64,
    /// Height of the plot in pixels.
    pub height: f64,
}

impl PriceScale {
    /// Same margins as the current chart: 6% above, 18% below (room for volume).
    /// Leaves at least `covered` pixels free above the highest candle.
    pub fn fit(candles: &[Candle], height: f64, covered: f64) -> Option<Self> {
        Self::fit_with(candles, None, height, covered)
    }

    /// Makes room for the lines over the candles too, whose lowest and highest value this is.
    pub fn fit_with(
        candles: &[Candle],
        lines: Option<(f64, f64)>,
        height: f64,
        covered: f64,
    ) -> Option<Self> {
        let low = candles.iter().map(|c| c.low).fold(f64::INFINITY, f64::min);
        let high = candles
            .iter()
            .map(|c| c.high)
            .fold(f64::NEG_INFINITY, f64::max);
        let (low, high) = lines.map_or((low, high), |(least, most)| {
            (low.min(least), high.max(most))
        });
        if !low.is_finite() || !high.is_finite() || height <= 0.0 {
            return None;
        }
        let span = (high - low).max(high.abs() * 1e-5).max(1e-9);
        let above = (covered / height).clamp(0.06, 0.3);
        let full = span / (1.0 - above - 0.18);
        let top = high + full * above;
        Some(Self {
            top,
            bottom: top - full,
            height,
        })
    }

    /// A pane below the candles: a fifth stays free above its lines and a tenth below.
    pub fn around((low, high): (f64, f64), height: f64) -> Self {
        let span = (high - low).max(high.abs() * 1e-5).max(1e-9);
        let full = span / 0.7;
        let top = (low + high) * 0.5 + span * 0.5 + full * 0.2;
        Self {
            top,
            bottom: top - full,
            height,
        }
    }

    /// The range after the axis was dragged from one height to another: up makes candles taller.
    pub fn stretched(self, from: f64, to: f64) -> Self {
        let room = self.height * 0.2;
        let part = |y: f64| (self.height - y).max(0.0) + room;
        let half = (self.top - self.bottom) * 0.5 * (part(from) / part(to)).max(0.1);
        let middle = (self.top + self.bottom) * 0.5;
        Self {
            top: middle + half,
            bottom: middle - half,
            ..self
        }
    }

    /// The prices after the chart was dragged down by `dy` pixels.
    pub fn moved(self, dy: f64) -> Self {
        let moved = dy / self.height * (self.top - self.bottom);
        Self {
            top: self.top + moved,
            bottom: self.bottom + moved,
            ..self
        }
    }

    /// Pixels down of a price.
    pub fn y_of(&self, price: f64) -> f64 {
        (self.top - price) / (self.top - self.bottom) * self.height
    }

    /// Price at pixels down.
    pub fn price_at(&self, y: f64) -> f64 {
        self.top - y / self.height * (self.top - self.bottom)
    }

    /// The smallest round price step with at least `spacing` pixels from line to line, and
    /// nothing finer than the last of so many decimals.
    pub fn step(&self, spacing: f64, decimals: usize) -> f64 {
        let finest = 10f64.powi(-(decimals as i32));
        let raw = ((self.top - self.bottom) * spacing / self.height).max(finest);
        let magnitude = 10f64.powf((raw.log10() + 1e-9).floor());
        let halves = magnitude > finest * 1.5;
        [1.0, 2.0, 2.5, 4.0, 5.0]
            .into_iter()
            .filter(|factor| *factor != 2.5 || halves)
            .map(|factor| factor * magnitude)
            .find(|step| *step >= raw * (1.0 - 1e-9))
            .unwrap_or(10.0 * magnitude)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::market::UtcSeconds;

    fn view() -> Viewport {
        let mut view = Viewport::default();
        view.resize(600.0, 1_000);
        view.reset(1_000);
        view
    }

    #[test]
    fn index_and_pixel_round_trip() {
        let view = view();
        assert!((view.index_at(view.x_of(950.0)) - 950.0).abs() < 1e-9);
    }

    #[test]
    fn zoom_keeps_the_bar_under_the_cursor() {
        let mut view = view();
        view.pan(1_200.0, 1_000);
        let before = view.index_at(200.0);
        view.zoom(2.0, 200.0, 1_000);
        assert!((view.index_at(200.0) - before).abs() < 1e-9);
        view.zoom(f64::NAN, 200.0, 1_000);
        view.zoom(0.0, 200.0, 1_000);
        assert_eq!(view.spacing, 12.0);
    }

    #[test]
    fn prepend_and_resize_do_not_move_the_visible_bars() {
        let mut view = view();
        let x = view.x_of(980.0);
        view.shift(500);
        assert!((view.x_of(1_480.0) - x).abs() < 1e-9);
        let right = view.right;
        view.resize(300.0, 1_500);
        assert_eq!(view.right, right);
    }

    #[test]
    fn extreme_pan_always_leaves_bars_visible_and_in_bounds() {
        let mut view = view();
        for dx in [1e12, -1e12] {
            view.pan(dx, 1_000);
            let visible = view.visible(1_000);
            assert!(!visible.is_empty() && visible.end <= 1_000, "{visible:?}");
        }
        view.resize(600.0, 0);
        assert!(view.visible(0).is_empty());
    }

    #[test]
    fn price_scale_fits_round_trips_and_handles_flat_or_empty_data() {
        let flat = Candle {
            time: UtcSeconds::new(1).unwrap(),
            open: 5.0,
            high: 5.0,
            low: 5.0,
            close: 5.0,
            volume: 0.0,
        };
        let scale = PriceScale::fit(&[flat], 100.0, 0.0).unwrap();
        assert!(scale.top > 5.0 && scale.bottom < 5.0);
        assert!((scale.price_at(scale.y_of(5.0)) - 5.0).abs() < 1e-9);
        assert!(PriceScale::fit(&[], 100.0, 0.0).is_none());
        let scale = PriceScale {
            top: 110.0,
            bottom: 10.0,
            height: 500.0,
        };
        assert_eq!(scale.step(50.0, 2), 10.0);
        assert_eq!(scale.step(60.0, 2), 20.0);
        assert_eq!(scale.step(110.0, 2), 25.0);
        // 2.5 cannot be written without decimals.
        assert_eq!(scale.step(11.0, 0), 4.0);
        assert_eq!(scale.step(1.0, 0), 1.0);
        let taller = scale.stretched(250.0, 150.0);
        assert!(taller.top < 110.0 && taller.bottom > 10.0);
        assert!((taller.top + taller.bottom - 120.0).abs() < 1e-9);
        assert!(scale.stretched(250.0, 400.0).top > 110.0);
        let moved = scale.moved(50.0);
        assert!((moved.y_of(60.0) - scale.y_of(60.0) - 50.0).abs() < 1e-9);
    }
}
