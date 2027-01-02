use super::*;

impl App {
    pub(in crate::app) fn save_device(&mut self, cx: &mut Cx) {
        let theme = if self.theme == Theme::Light {
            "light"
        } else {
            "dark"
        };
        let locale = if self.locale == Locale::En {
            "en"
        } else {
            "vi"
        };
        let (zone, bar, hand) = (
            &self.prefs.zone,
            self.prefs.bar.text(),
            self.chart.hand.text(),
        );
        let accent = match self.prefs.accent {
            Some(hex) => format!("#{:06x}", hex & 0xff_ffff),
            None => "0".to_string(),
        };
        let scale = self.prefs.scale.text();
        let link = if self.prefs.link_time {
            "linked"
        } else {
            "free"
        };
        let quick = if self.prefs.zoni_quick {
            "quick"
        } else {
            "shown"
        };
        let text = format!("{theme} {locale} {zone} {bar} {hand} {accent} {scale} {link} {quick}");
        self.device.save(cx, text.as_bytes());
        let look = self.look();
        self.prefs.appearance.put(cx, look);
    }

    /// The look of the app an account keeps on the host.
    pub(in crate::app) fn look(&self) -> serde_json::Value {
        let theme = if self.theme == Theme::Light {
            "light"
        } else {
            "dark"
        };
        let locale = if self.locale == Locale::En {
            "en"
        } else {
            "vi"
        };
        let accent = self
            .prefs
            .accent
            .map_or(String::new(), |hex| format!("#{:06x}", hex & 0xff_ffff));
        serde_json::json!({
            "theme": theme,
            "locale": locale,
            "accent": accent,
            "zone": self.prefs.zone,
            "bar": self.prefs.bar.text(),
        })
    }

    /// Takes a look from the host, or gives the guest's back.
    pub(in crate::app) fn take_look(&mut self, cx: &mut Cx, look: &serde_json::Value) {
        match look["theme"].as_str() {
            Some("light") => self.theme = Theme::Light,
            Some("dark") => self.theme = Theme::Dark,
            _ => {}
        }
        match look["locale"].as_str() {
            Some("en") => self.locale = Locale::En,
            Some("vi") => self.locale = Locale::Vi,
            _ => {}
        }
        if let Some(accent) = look["accent"].as_str() {
            let hex = accent.strip_prefix('#').filter(|hex| hex.len() == 6);
            self.prefs.accent = hex.and_then(|hex| u32::from_str_radix(hex, 16).ok());
            zt_ui::tokens::set_accent_colour(cx, self.prefs.accent);
        }
        let zone = look["zone"]
            .as_str()
            .filter(|zone| time_zone::offset(zone, 0).is_some());
        if let Some(zone) = zone {
            self.prefs.zone = zone.to_string();
        }
        if let Some(bar) = look["bar"].as_str().and_then(BarTimeframes::parse) {
            self.prefs.bar = bar;
        }
        self.save_device(cx);
        self.refresh_bar(cx);
        self.refresh_settings(cx);
        self.refresh(cx);
    }

    pub(in crate::app) fn restore_device(&mut self, stored: &[u8]) {
        let mut words = stored.split(|byte| *byte == b' ');
        self.theme = match words.next() {
            Some(b"light") => Theme::Light,
            _ => Theme::Dark,
        };
        self.locale = match words.next() {
            Some(b"en") => Locale::En,
            _ => Locale::Vi,
        };
        let zone = words.next().and_then(|word| std::str::from_utf8(word).ok());
        if let Some(zone) = zone.filter(|zone| time_zone::offset(zone, 0).is_some()) {
            self.prefs.zone = zone.to_string();
        }
        let bar = words.next().and_then(|word| std::str::from_utf8(word).ok());
        self.prefs.bar = bar.and_then(BarTimeframes::parse).unwrap_or_default();
        let hand = words.next().and_then(|word| std::str::from_utf8(word).ok());
        self.chart.hand = Hand::parse(hand.unwrap_or_default());
        let accent = words.next().and_then(|word| std::str::from_utf8(word).ok());
        self.prefs.accent = accent.and_then(|word| {
            if let Some(hex) = word.strip_prefix('#') {
                (hex.len() == 6)
                    .then(|| u32::from_str_radix(hex, 16).ok())
                    .flatten()
            } else {
                let index = word.parse::<usize>().ok()?;
                (index > 0)
                    .then(|| zt_ui::tokens::ACCENTS.get(index).map(|one| one.1))
                    .flatten()
            }
        });
        zt_ui::tokens::set_accent_colour_quiet(self.prefs.accent);
        let scale = words.next().and_then(|word| std::str::from_utf8(word).ok());
        self.prefs.scale =
            zt_application::preferences::ui_scale::UiScale::parse(scale.unwrap_or_default());
        self.prefs.link_time = words.next() == Some(b"linked".as_slice());
        self.prefs.zoni_quick = words.next() == Some(b"quick".as_slice());
    }

    /// Draws the interface at the size chosen on this device, for the screen the window is on.
    pub(in crate::app) fn apply_ui_scale(&mut self, cx: &mut Cx) {
        // Phones and tablets are drawn at their own size: the choice is for desktops.
        if matches!(cx.os_type(), OsType::Android(_) | OsType::Ios(_)) {
            return;
        }
        let Some(id) = self.ui.window(cx, ids!(main_window)).window_id() else {
            return;
        };
        if !cx.windows.is_valid(id) {
            return;
        }
        let window = &cx.windows[id];
        let wanted = self.prefs.scale.factor(window.native_dpi_factor());
        let same = match (wanted, window.dpi_override) {
            (Some(a), Some(b)) => (a - b).abs() < 0.001,
            (None, None) => true,
            _ => false,
        };
        if !same {
            cx.set_window_dpi_override(id, wanted);
            cx.redraw_all();
        }
    }
}
