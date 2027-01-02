//! The desktop window opens where and as large as it was left.
use super::*;

/// Smallest size kept: anything smaller is a window being dragged off a screen edge.
const MIN_SIDE: f64 = 480.0;
/// Larger than any screen: a size like this came from a bad read.
const MAX_SIDE: f64 = 16_000.0;

/// Where the window was left: its corner, inner size (in the screen's own points, so the
/// interface size chosen does not change it) and whether it filled the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct Placement {
    pub(in crate::app) x: f64,
    pub(in crate::app) y: f64,
    pub(in crate::app) width: f64,
    pub(in crate::app) height: f64,
    pub(in crate::app) maximized: bool,
}

impl Placement {
    fn parse(body: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(body).ok()?;
        let mut words = text.split_whitespace();
        let mut number = || {
            words
                .next()?
                .parse::<f64>()
                .ok()
                .filter(|one| one.is_finite())
        };
        let (x, y, width, height) = (number()?, number()?, number()?, number()?);
        let maximized = number()? > 0.5;
        let sane = |side: f64| (MIN_SIDE..=MAX_SIDE).contains(&side);
        let near = |at: f64| (-MAX_SIDE..=MAX_SIDE).contains(&at);
        (sane(width) && sane(height) && near(x) && near(y)).then_some(Self {
            x,
            y,
            width,
            height,
            maximized,
        })
    }

    fn text(self) -> String {
        format!(
            "{:.0} {:.0} {:.0} {:.0} {}",
            self.x,
            self.y,
            self.width,
            self.height,
            u8::from(self.maximized)
        )
    }
}

/// Only desktop windows have a place of their own.
fn placed_window(cx: &Cx) -> bool {
    matches!(
        cx.os_type(),
        OsType::Windows | OsType::Macos | OsType::LinuxWindow(_)
    )
}

impl App {
    /// Puts the window back where it was left, once the device has answered.
    pub(in crate::app) fn restore_window_place(&mut self, cx: &mut Cx, body: &[u8]) {
        if !placed_window(cx) {
            return;
        }
        let Some(place) = Placement::parse(body) else {
            return;
        };
        self.prefs.window_place = Some(place);
        let window = self.ui.window(cx, ids!(main_window));
        if place.maximized {
            window.maximize(cx);
        } else {
            let Some(id) = window.window_id().filter(|id| cx.windows.is_valid(*id)) else {
                return;
            };
            let size = cx.windows[id].native_vec2d_to_layout(dvec2(place.width, place.height));
            window.reposition(cx, dvec2(place.x, place.y));
            window.resize(cx, size);
        }
    }

    /// Keeps the window's place after it moved, changed size or filled the screen.
    pub(in crate::app) fn keep_window_place(&mut self, cx: &mut Cx, event: &Event) {
        let Event::WindowGeomChange(change) = event else {
            return;
        };
        if !placed_window(cx) || !self.prefs.window_store.is_loaded() {
            return;
        }
        let window = self.ui.window(cx, ids!(main_window));
        if window.window_id() != Some(change.window_id) || !cx.windows.is_valid(change.window_id) {
            return;
        }
        let geom = &change.new_geom;
        if geom.is_fullscreen {
            return;
        }
        // A filled screen keeps the size to go back to from before.
        let before = self.prefs.window_place;
        let place = if geom.is_maximized {
            match before {
                Some(one) => Placement {
                    maximized: true,
                    ..one
                },
                None => return,
            }
        } else {
            let native = cx.windows[change.window_id].native_dpi_factor();
            let size = geom.inner_size * (geom.dpi_factor.max(0.1) / native);
            Placement {
                x: geom.position.x,
                y: geom.position.y,
                width: size.x,
                height: size.y,
                maximized: false,
            }
        };
        if place.width < MIN_SIDE || place.height < MIN_SIDE || before == Some(place) {
            return;
        }
        self.prefs.window_place = Some(place);
        self.prefs.window_store.save(cx, place.text().as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_reads_back_what_it_wrote() {
        let place = Placement {
            x: -1200.0,
            y: 40.0,
            width: 1400.0,
            height: 900.0,
            maximized: true,
        };
        assert_eq!(Placement::parse(place.text().as_bytes()), Some(place));
    }

    #[test]
    fn a_tiny_or_broken_place_is_ignored() {
        assert_eq!(Placement::parse(b"0 0 100 100 0"), None);
        assert_eq!(Placement::parse(b"0 0 1400"), None);
        assert_eq!(Placement::parse(b"x y 1400 900 0"), None);
        assert_eq!(Placement::parse(b"0 0 90000 900 0"), None);
    }
}
