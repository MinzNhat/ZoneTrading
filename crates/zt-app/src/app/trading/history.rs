//! Deal history filtering and date range controls.
use crate::app::{App, BottomTab};
use crate::features::trading::calendar::ProfitCalendarWidgetRefExt;
use crate::i18n::Locale;
use makepad_widgets::{modal::ModalWidgetRefExt, popover::PopoverWidgetRefExt};
use zt_ui::components::{
    ZtButtonWidgetRefExt, ZtDateTimeAction, ZtDateTimeWidgetRefExt, ZtLabelWidgetRefExt,
};

use super::*;
use zt_application::format::*;

impl App {
    /// The deals of the history between the times of its filter, newest first as they came.
    pub(super) fn shown_history(&self) -> Vec<&zt_core::trading::Deal> {
        let bound = |text: &str| {
            let text = text.trim();
            match text.len() {
                10 => parse_iso_secs(&format!("{text} 00:00:00")),
                16 => parse_iso_secs(&format!("{text}:00")),
                _ => parse_iso_secs(text),
            }
        };
        let from = bound(&self.desk.history_from);
        let to = bound(&self.desk.history_to);
        self.trading
            .history
            .iter()
            .filter(|one| {
                let Some(at) = parse_iso_secs(&one.closed).or(parse_iso_secs(&one.opened)) else {
                    return from.is_none() && to.is_none();
                };
                // "Until 10:15" keeps everything of that minute.
                from.is_none_or(|from| at >= from) && to.is_none_or(|to| at < to + 60)
            })
            .collect()
    }

    /// The row over the history: quick ranges, and from/until to the minute.
    pub(super) fn fill_history_filter(&mut self, cx: &mut Cx) {
        let shown = self.panels.bottom_tab == BottomTab::History;
        self.ui
            .widget(cx, ids!(history_filter))
            .set_visible(cx, shown);
        if !shown {
            return;
        }
        let vi = self.locale == Locale::Vi;
        let words = |en: &'static str, vi_text: &'static str| if vi { vi_text } else { en };
        for (id, en, vi_text) in [
            (ids!(hf_today), "Today", "Hôm nay"),
            (ids!(hf_week), "7 days", "7 ngày"),
            (ids!(hf_month), "30 days", "30 ngày"),
            (ids!(hf_all), "All", "Tất cả"),
        ] {
            self.ui.zt_button(cx, id).set_text(cx, words(en, vi_text));
        }
        self.ui
            .zt_label(cx, ids!(hf_from_label))
            .set_text(cx, words("From", "Từ"));
        self.ui
            .zt_label(cx, ids!(hf_to_label))
            .set_text(cx, words("To", "Đến"));
        let any = words("Any time", "Bất kỳ");
        for (button, value) in [
            (ids!(hf_from_button), self.desk.history_from.clone()),
            (ids!(hf_to_button), self.desk.history_to.clone()),
        ] {
            let shown = if value.is_empty() {
                any
            } else {
                value.as_str()
            };
            self.ui.zt_button(cx, button).set_text(cx, shown);
        }
        let count = format!(
            "{} / {}",
            self.shown_history().len(),
            self.trading.history.len()
        );
        self.ui.zt_label(cx, ids!(hf_count)).set_text(cx, &count);
        self.ui
            .zt_button(cx, ids!(hf_calendar))
            .set_text(cx, words("Statistics", "Thống kê"));
        self.ui
            .zt_label(cx, ids!(profit_title))
            .set_text(cx, words("Profit statistics", "Thống kê lợi nhuận"));
        let trades: Vec<(i64, f64)> = self
            .trading
            .history
            .iter()
            .filter_map(|one| {
                let at = parse_iso_secs(&one.closed).or(parse_iso_secs(&one.opened))?;
                Some((at, one.profit))
            })
            .collect();
        // The filter's period, when it has a start; until now when it has no end.
        let range = history_secs(&self.desk.history_from).map(|from| {
            let to =
                history_secs(&self.desk.history_to).map_or(Cx::time_now() as i64 + 1, |to| to + 60);
            (from, to.max(from + 60))
        });
        self.ui
            .profit_calendar(cx, ids!(profit_calendar))
            .set(cx, trades, range, vi);
    }

    /// Presses and typing in the filter of the history; true when it changed.
    pub(super) fn handle_history_filter(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        let mut changed = false;
        if self.ui.zt_button(cx, ids!(hf_calendar)).clicked(actions) {
            self.fill_history_filter(cx);
            self.ui
                .profit_calendar(cx, ids!(profit_calendar))
                .start_with_range(cx);
            self.ui.modal(cx, ids!(profit_dialog)).open(cx);
        }
        if self.ui.zt_button(cx, ids!(profit_close)).clicked(actions) {
            self.ui.modal(cx, ids!(profit_dialog)).close(cx);
        }
        // A day or a month of the calendar: its trades in the list.
        if let Some((from, to)) = self
            .ui
            .profit_calendar(cx, ids!(profit_calendar))
            .range(actions)
        {
            self.desk.history_from = minute_text(from);
            self.desk.history_to = minute_text(to - 60);
            self.ui.modal(cx, ids!(profit_dialog)).close(cx);
            changed = true;
        }
        let now = Cx::time_now() as i64;
        let day_start = now - now.rem_euclid(86_400);
        let ranges = [
            (ids!(hf_today), Some(day_start)),
            (ids!(hf_week), Some(now - 7 * 86_400)),
            (ids!(hf_month), Some(now - 30 * 86_400)),
            (ids!(hf_all), None),
        ];
        for (id, from) in ranges {
            if self.ui.zt_button(cx, id).clicked(actions) {
                self.desk.history_from = from.map(minute_text).unwrap_or_default();
                self.desk.history_to.clear();
                changed = true;
            }
        }
        let today = now.div_euclid(86_400);
        for (popup, picker, from) in [
            (ids!(hf_from), ids!(hf_from_picker), true),
            (ids!(hf_to), ids!(hf_to_picker), false),
        ] {
            let pop = self.ui.popover(cx, popup);
            let picker = pop.content().zt_date_time(cx, picker);
            let current = if from {
                &self.desk.history_from
            } else {
                &self.desk.history_to
            };
            // Opening the popup shows the value it has now.
            if pop.opened(actions) {
                let days = if self.locale == Locale::Vi {
                    ["T2", "T3", "T4", "T5", "T6", "T7", "CN"]
                } else {
                    ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
                };
                let buttons = if self.locale == Locale::Vi {
                    ["Bây giờ", "Xoá", "Áp dụng"]
                } else {
                    ["Now", "Clear", "Apply"]
                };
                picker.set_words(days.map(String::from), buttons.map(String::from));
                picker.show(cx, history_secs(current), today);
            }
            let Some(picked) = picker.picked(actions) else {
                continue;
            };
            let value = match picked {
                ZtDateTimeAction::Picked(at) => minute_text(at),
                _ => String::new(),
            };
            pop.close(cx);
            if from {
                self.desk.history_from = value;
            } else {
                self.desk.history_to = value;
            }
            changed = true;
        }
        changed
    }
}
