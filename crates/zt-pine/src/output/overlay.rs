//! `force_overlay = true`: a script in a pane of its own still draws some things on the price
//! chart. The output splits in two: what stays in the pane and what goes over the candles.
use crate::{Edge, Output};

impl Output {
    /// Whether anything asks to be drawn over the candles while the script has a pane.
    pub fn has_forced(&self) -> bool {
        !self.declaration.overlay
            && (self.plots.iter().any(|one| one.forced)
                || self.shapes.iter().any(|one| one.forced)
                || self.labels.iter().flatten().any(|one| one.forced)
                || self.lines.iter().flatten().any(|one| one.forced)
                || self.boxes.iter().flatten().any(|one| one.forced)
                || self.polylines.iter().flatten().any(|one| one.forced)
                || self.tables.iter().flatten().any(|one| one.forced)
                || self.positions.iter().flatten().any(|one| one.forced)
                || self.candle_plots.iter().any(|one| one.forced)
                || self.forced_backgrounds.iter().any(Option::is_some))
    }

    /// The part that is drawn over the candles (`forced`) or the part kept in the pane.
    /// Lists keep their length, so plots, lines and fills still find each other.
    pub fn part(&self, forced: bool) -> Output {
        let mut out = self.clone();
        let keep = |one: bool| one == forced;
        for plot in &mut out.plots {
            plot.shown &= keep(plot.forced);
        }
        out.shapes.retain(|one| keep(one.forced));
        out.candle_plots.retain(|one| keep(one.forced));
        for slot in &mut out.labels {
            if slot.as_ref().is_some_and(|one| !keep(one.forced)) {
                *slot = None;
            }
        }
        for slot in &mut out.lines {
            if slot.as_ref().is_some_and(|one| !keep(one.forced)) {
                *slot = None;
            }
        }
        for slot in &mut out.boxes {
            if slot.as_ref().is_some_and(|one| !keep(one.forced)) {
                *slot = None;
            }
        }
        for slot in &mut out.polylines {
            if slot.as_ref().is_some_and(|one| !keep(one.forced)) {
                *slot = None;
            }
        }
        for slot in &mut out.tables {
            if slot.as_ref().is_some_and(|one| !keep(one.forced)) {
                *slot = None;
            }
        }
        for slot in &mut out.positions {
            if slot.as_ref().is_some_and(|one| !keep(one.forced)) {
                *slot = None;
            }
        }
        // A fill follows its plots; a linefill its lines.
        let plot_kept = |edge: Edge| match edge {
            Edge::Plot(at) => out.plots.get(at).is_some_and(|one| one.shown),
            Edge::Hline(_) => !forced,
        };
        let fills: Vec<bool> = out
            .fills
            .iter()
            .map(|one| plot_kept(one.a) && plot_kept(one.b))
            .collect();
        let mut kept = fills.into_iter();
        out.fills.retain(|_| kept.next().unwrap_or(false));
        let lines = out.lines.clone();
        for slot in &mut out.linefills {
            let gone = slot.as_ref().is_some_and(|one| {
                [one.line1, one.line2]
                    .iter()
                    .any(|at| lines.get(*at).is_none_or(Option::is_none))
            });
            if gone {
                *slot = None;
            }
        }
        if forced {
            out.backgrounds = std::mem::take(&mut out.forced_backgrounds);
            out.hlines.clear();
            out.orders.clear();
            out.declaration.overlay = true;
        } else {
            out.forced_backgrounds
                .iter_mut()
                .for_each(|one| *one = None);
        }
        out
    }
}
