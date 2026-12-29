//! What the dialog sets: a drawing or an indicator.
use crate::i18n::{Locale, Message};
use serde_json::json;
use zt_core::drawings::settings as of_drawing;
use zt_core::drawings::settings::Page as DrawingPage;
use zt_core::drawings::settings::EVERYWHERE;
use zt_core::drawings::Drawing;
use zt_core::drawings::Kind;
use zt_core::drawings::Tool;
use zt_core::setting_rows::Held;
use zt_core::setting_rows::Row;
use zt_studies::settings as of_indicator;
use zt_studies::settings::Page;
use zt_studies::Indicator;
use zt_studies::PARAMETERS;

#[derive(Clone, Debug, PartialEq)]
pub enum Subject {
    Drawing(Drawing),
    Indicator(Indicator),
}

fn drawing_page(page: DrawingPage) -> Message {
    match page {
        DrawingPage::Style => Message::PageStyle,
        DrawingPage::Levels => Message::PageLevels,
        DrawingPage::Text => Message::PageText,
        DrawingPage::Coordinates => Message::PageCoordinates,
        DrawingPage::Visibility => Message::PageVisibility,
        DrawingPage::Templates => Message::PageTemplates,
    }
}

fn indicator_page(page: Page, locale: Locale) -> String {
    let text = |message| locale.text(message).to_string();
    match page {
        Page::Inputs(PARAMETERS) => text(Message::PageInputs),
        Page::Inputs(group) => locale.drawing_setting(group).to_string(),
        Page::Look => text(Message::PageLook),
        Page::Visibility => text(Message::PageVisibility),
    }
}

impl Subject {
    pub fn drawing(&self) -> Option<&Drawing> {
        match self {
            Self::Drawing(one) => Some(one),
            Self::Indicator(_) => None,
        }
    }

    pub fn title(&self, locale: Locale) -> &str {
        match self {
            Self::Drawing(one) => Tool::made(one).map_or("", |tool| locale.drawing_tool(tool.id)),
            Self::Indicator(one) => locale.indicator(one.definition_id()),
        }
    }

    pub fn delete_tip(&self) -> Message {
        match self {
            Self::Drawing(_) => Message::DeleteDrawing,
            Self::Indicator(_) => Message::RemoveIndicator,
        }
    }

    pub fn pages(&self, locale: Locale) -> Vec<String> {
        match self {
            Self::Drawing(one) => {
                let pages = of_drawing::pages(one).into_iter();
                let name = |page| locale.text(drawing_page(page)).to_string();
                pages.map(name).collect()
            }
            Self::Indicator(one) => {
                let pages = of_indicator::pages(one).into_iter();
                pages.map(|page| indicator_page(page, locale)).collect()
            }
        }
    }

    /// Where a page of a drawing is among its pages.
    pub fn place_of(&self, page: DrawingPage) -> usize {
        let Self::Drawing(one) = self else {
            return 0;
        };
        let pages = of_drawing::pages(one);
        pages
            .iter()
            .position(|one| *one == page)
            .unwrap_or_default()
    }

    /// Whether the page at this place lists the looks that come with the app.
    pub fn is_templates(&self, page: usize) -> bool {
        match self {
            Self::Drawing(one) => of_drawing::pages(one).get(page) == Some(&DrawingPage::Templates),
            Self::Indicator(_) => false,
        }
    }

    /// Whether the page at this place is that of the intervals.
    pub fn is_visibility(&self, page: usize) -> bool {
        match self {
            Self::Drawing(one) => {
                of_drawing::pages(one).get(page) == Some(&DrawingPage::Visibility)
            }
            Self::Indicator(one) => of_indicator::pages(one).get(page) == Some(&Page::Visibility),
        }
    }

    pub fn rows(&self, page: usize) -> Vec<Row> {
        match self {
            Self::Drawing(one) => {
                let page = of_drawing::pages(one).get(page).copied();
                of_drawing::rows(one, page.unwrap_or_default())
            }
            Self::Indicator(one) => {
                let page = of_indicator::pages(one).get(page).copied();
                of_indicator::rows(one, page.unwrap_or_default())
            }
        }
    }

    /// Puts a value where its row says. Shown on the open interval is what stays of every one.
    pub fn put(&mut self, path: &str, held: &Held, interval: &str) {
        let one = match self {
            Self::Indicator(one) => return of_indicator::put(one, path, held, interval),
            Self::Drawing(one) => one,
        };
        // A text without words would be gone.
        let empty = matches!(held, Held::Words(text) if text.trim().is_empty());
        if empty && path == "text" && one.kind() == Kind::Text {
            return;
        }
        if (path, held) == (EVERYWHERE, &Held::Switch(false)) {
            return one.set("visibleTimeframes", json!([interval]));
        }
        of_drawing::put(one, path, of_drawing::stored(path, held));
    }

    pub fn timeframes(&self) -> Option<Vec<&str>> {
        match self {
            Self::Drawing(one) => one.timeframes(),
            Self::Indicator(one) => one.timeframes(),
        }
    }

    pub fn show_on(&mut self, all: Vec<&str>) {
        match self {
            Self::Drawing(one) => one.set("visibleTimeframes", json!(all)),
            Self::Indicator(one) => one.show_on(Some(all)),
        }
    }

    pub fn reset(&mut self, page: usize) {
        match self {
            Self::Drawing(one) => of_drawing::reset(one),
            Self::Indicator(one) => {
                let page = of_indicator::pages(one).get(page).copied();
                of_indicator::reset(one, page.unwrap_or_default());
            }
        }
    }

    /// The lists of levels on this page that can take one more.
    pub fn level_lists(&self, page: usize) -> Vec<&'static str> {
        match self {
            Self::Drawing(one)
                if of_drawing::pages(one).get(page) == Some(&DrawingPage::Levels) =>
            {
                of_drawing::level_lists(one)
            }
            _ => Vec::new(),
        }
    }

    pub fn add_level(&mut self, list: &str) {
        if let Self::Drawing(one) = self {
            of_drawing::add_level(one, list);
        }
    }

    pub fn drop_level(&mut self, list: &str, at: usize) {
        if let Self::Drawing(one) = self {
            of_drawing::drop_level(one, list, at);
        }
    }
}
