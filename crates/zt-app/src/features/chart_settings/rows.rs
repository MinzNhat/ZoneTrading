//! What the settings dialog lists: the sections of every layer and the rows of every section.
use crate::i18n::Message;
use zt_application::chart_settings::Key;
use zt_ui::components::Icon;

/// The three layers a person can edit, side by side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    General,
    Symbol,
    Timeframe,
}

impl Level {
    pub const ALL: [Self; 3] = [Self::General, Self::Symbol, Self::Timeframe];

    /// The first section of this layer with a row for the key, and that row's place.
    pub fn find(self, key: Key) -> Option<(Section, usize)> {
        self.sections().iter().find_map(|section| {
            let mut rows = section.rows().iter();
            let at = rows.position(|row| row.keys().any(|one| one == key))?;
            Some((*section, at))
        })
    }

    pub fn sections(self) -> &'static [Section] {
        match self {
            Self::General => &[
                Section::Chart,
                Section::Bubble,
                Section::Footprint,
                Section::Heatmap,
                Section::Bar,
                Section::Canvas,
                Section::Price,
                Section::Quotes,
                Section::Crosshair,
                Section::Sessions,
                Section::News,
                Section::Zone,
                Section::Drawings,
            ],
            Self::Symbol => &[
                Section::Symbol,
                Section::Chart,
                Section::Bubble,
                Section::Footprint,
                Section::Heatmap,
                Section::Canvas,
                Section::Price,
                Section::Quotes,
                Section::Sessions,
                Section::News,
            ],
            Self::Timeframe => &[
                Section::Chart,
                Section::Bubble,
                Section::Footprint,
                Section::Heatmap,
                Section::Canvas,
                Section::Price,
                Section::Quotes,
                Section::Sessions,
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Chart,
    Bubble,
    Footprint,
    Heatmap,
    Symbol,
    /// The intervals on the bar.
    Bar,
    Canvas,
    Price,
    Quotes,
    Crosshair,
    Sessions,
    News,
    Zone,
    Drawings,
}

impl Section {
    pub fn icon(self) -> Icon {
        match self {
            Self::Chart => Icon::Candles,
            Self::Bubble => Icon::ToolCircle,
            Self::Footprint => Icon::Footprint,
            Self::Heatmap => Icon::BarChart,
            Self::Symbol => Icon::Sliders,
            Self::Bar => Icon::List,
            Self::Canvas => Icon::Palette,
            Self::Price => Icon::PanelRight,
            Self::Quotes => Icon::Layers,
            Self::Crosshair => Icon::Crosshair,
            Self::Sessions => Icon::Activity,
            Self::News => Icon::Newspaper,
            Self::Zone => Icon::Clock,
            Self::Drawings => Icon::PenTool,
        }
    }

    pub fn name(self) -> Message {
        match self {
            Self::Chart => Message::TabCandles,
            Self::Bubble => Message::TabBubble,
            Self::Footprint => Message::TabFootprint,
            Self::Heatmap => Message::TabHeatmap,
            Self::Symbol => Message::GroupSymbol,
            Self::Bar => Message::TabTimeframes,
            Self::Canvas => Message::TabCanvas,
            Self::Price => Message::GroupPrice,
            Self::Quotes => Message::TabQuotes,
            Self::Crosshair => Message::TabCrosshair,
            Self::Sessions => Message::TabSessions,
            Self::News => Message::TabNews,
            Self::Zone => Message::TabZone,
            Self::Drawings => Message::TabDrawings,
        }
    }

    pub fn rows(self) -> &'static [Row] {
        match self {
            Self::Chart => CHART,
            Self::Bubble => BUBBLE,
            Self::Footprint => FOOTPRINT,
            Self::Heatmap => HEATMAP,
            Self::Symbol => SYMBOL,
            Self::Bar => &[],
            Self::Canvas => CANVAS,
            Self::Price => PRICE,
            Self::Quotes => QUOTES,
            Self::Crosshair => CROSSHAIR,
            Self::Sessions => SESSIONS,
            Self::News => NEWS,
            Self::Zone => ZONE,
            Self::Drawings => DRAWINGS,
        }
    }
}

/// One line of the list, with the controls it needs.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// Written above the row when a group begins with it.
    pub heading: Option<Message>,
    pub label: Message,
    pub note: Option<Message>,
    pub switch: Option<Key>,
    /// At most two lists to choose from.
    pub picks: &'static [Key],
    /// A typed number.
    pub number: Option<Key>,
    /// Typed words.
    pub words: Option<Key>,
    /// At most two.
    pub colours: &'static [Key],
    /// The time zone, which is no setting of the chart but of this device.
    pub zone: bool,
}

const fn row(label: Message) -> Row {
    Row {
        heading: None,
        label,
        note: None,
        switch: None,
        picks: &[],
        number: None,
        words: None,
        colours: &[],
        zone: false,
    }
}

impl Row {
    const fn under(self, heading: Message) -> Self {
        Self {
            heading: Some(heading),
            ..self
        }
    }

    const fn note(self, note: Message) -> Self {
        Self {
            note: Some(note),
            ..self
        }
    }

    const fn switch(self, key: Key) -> Self {
        Self {
            switch: Some(key),
            ..self
        }
    }

    const fn picks(self, picks: &'static [Key]) -> Self {
        Self { picks, ..self }
    }

    const fn number(self, key: Key) -> Self {
        Self {
            number: Some(key),
            ..self
        }
    }

    const fn words(self, key: Key) -> Self {
        Self {
            words: Some(key),
            ..self
        }
    }

    const fn colours(self, colours: &'static [Key]) -> Self {
        Self { colours, ..self }
    }

    const fn zone(self) -> Self {
        Self { zone: true, ..self }
    }

    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        let single = [self.switch, self.number, self.words];
        let several = self.picks.iter().chain(self.colours).copied();
        single.into_iter().flatten().chain(several)
    }
}

#[rustfmt::skip]
const CHART: &[Row] = &[
    row(Message::SetBody).under(Message::GroupCandles).switch(Key::ShowBody).colours(&[Key::UpBody, Key::DownBody]),
    row(Message::SetBorder).switch(Key::ShowBorder).colours(&[Key::UpBorder, Key::DownBorder]),
    row(Message::SetWick).switch(Key::ShowWick).colours(&[Key::UpWick, Key::DownWick]),
    row(Message::SetStyle).under(Message::KindLine).picks(&[Key::ChartLineWidth]).colours(&[Key::ChartLine]),
];

#[rustfmt::skip]
const BUBBLE: &[Row] = &[
    row(Message::SetBubbleShow).switch(Key::BubbleShow),
    row(Message::SetBubblePivot).number(Key::BubblePivot),
    row(Message::SetBubbleSources).number(Key::BubbleSources),
    row(Message::SetBubbleKeep).switch(Key::BubbleKeep),
    row(Message::SetBubbleDedupe).switch(Key::BubbleDedupe),
    row(Message::SetBubbleHistory).number(Key::BubbleHistory),
    row(Message::SetBubbleConfirmed).switch(Key::BubbleConfirmed),
    row(Message::SetBubbleSensitivity).number(Key::BubbleSensitivity),
    row(Message::SetBubbleScale).number(Key::BubbleScale),
    row(Message::SetBubbleOpacity).number(Key::BubbleOpacity),
    row(Message::SetBubbleMost).number(Key::BubbleMost),
    row(Message::SetBubbleColours).colours(&[Key::BubbleUp, Key::BubbleDown]),
    row(Message::SetBubbleVolume).switch(Key::BubbleVolume),
    row(Message::SetBubbleVolumeText)
        .number(Key::BubbleTextSize)
        .colours(&[Key::BubbleTextColor, Key::BubbleDownTextColor]),
];

#[rustfmt::skip]
const FOOTPRINT: &[Row] = &[
    row(Message::SetFootprintShow).switch(Key::FootprintShow),
    row(Message::SetFootprintColours).colours(&[Key::FootprintBuy, Key::FootprintSell]),
    row(Message::SetFootprintPoc).colours(&[Key::FootprintPoc]),
];

#[rustfmt::skip]
const HEATMAP: &[Row] = &[
    row(Message::SetHeatmapShow).switch(Key::HeatmapShow),
    row(Message::SetHeatmapPalette).picks(&[Key::HeatmapPalette]),
    row(Message::SetHeatmapContrast).number(Key::HeatmapContrast),
    row(Message::SetHeatmapThreshold).number(Key::HeatmapThreshold),
    row(Message::SetHeatmapOpacity).number(Key::HeatmapOpacity),
    row(Message::SetHeatmapExtend).switch(Key::HeatmapExtend),
    row(Message::SetHeatmapDom).switch(Key::HeatmapDom),
];

#[rustfmt::skip]
const SYMBOL: &[Row] = &[
    row(Message::SetDecimals).picks(&[Key::Decimals]),
    row(Message::SetOffset).note(Message::NoteOffset).number(Key::PriceOffset),
];

#[rustfmt::skip]
const CANVAS: &[Row] = &[
    row(Message::SetBackground).colours(&[Key::Background]),
    row(Message::SetScaleText).colours(&[Key::ScaleText]),
    row(Message::SetGrid).switch(Key::ShowGrid).colours(&[Key::Grid]),
    row(Message::SetVolume).switch(Key::ShowVolume),
    row(Message::SetWatermark).switch(Key::ShowWatermark),
    row(Message::SetIndicatorLabelsOnHover).switch(Key::IndicatorLabelsOnHover),
    row(Message::SetShowName).under(Message::GroupInfo).switch(Key::ShowName),
    row(Message::SetShowOhlc).switch(Key::ShowOhlc),
    row(Message::SetShowQuote).switch(Key::ShowQuote),
    row(Message::SetShowTradeLevels).switch(Key::ShowTradeLevels),
    row(Message::SetHistoryColours).colours(&[Key::HistoryBuy, Key::HistorySell]),
];

#[rustfmt::skip]
const PRICE: &[Row] = &[
    row(Message::SetPriceLine).switch(Key::ShowPriceLine).colours(&[Key::PriceLine]),
    row(Message::SetStyle).picks(&[Key::PriceLineStyle, Key::PriceLineWidth]),
    row(Message::SetColours).under(Message::SetPriceLabel).colours(&[Key::PriceLabelGround, Key::PriceLabelText]),
    row(Message::SetTextSize).number(Key::PriceTextSize),
    row(Message::SetLabelWidth).number(Key::PriceLabelWidth),
    row(Message::SetLabelMargin).number(Key::PriceLabelMargin),
    row(Message::SetLabelLeft).number(Key::PriceLabelLeft),
    row(Message::SetLabelRight).number(Key::PriceLabelRight),
    row(Message::SetLabelHeight).number(Key::PriceLabelHeight),
    row(Message::SetCountdown).under(Message::GroupCountdown).switch(Key::ShowCountdown).colours(&[Key::CountdownText]),
    row(Message::SetPlace).picks(&[Key::CountdownPlace]),
    row(Message::SetTextSize).number(Key::CountdownTextSize),
    row(Message::SetCountdownTop).number(Key::CountdownTop),
    row(Message::SetCountdownGap).number(Key::PriceLabelGap),
];

#[rustfmt::skip]
const QUOTES: &[Row] = &[
    row(Message::SetLine).under(Message::QuoteBid).switch(Key::ShowBid).colours(&[Key::BidLine]),
    row(Message::SetStyle).picks(&[Key::BidStyle, Key::BidWidth]),
    row(Message::SetLabel).switch(Key::ShowBidLabel).colours(&[Key::BidGround, Key::BidText]),
    row(Message::SetLabelText).words(Key::BidTitle),
    row(Message::SetLine).under(Message::QuoteAsk).switch(Key::ShowAsk).colours(&[Key::AskLine]),
    row(Message::SetStyle).picks(&[Key::AskStyle, Key::AskWidth]),
    row(Message::SetLabel).switch(Key::ShowAskLabel).colours(&[Key::AskGround, Key::AskText]),
    row(Message::SetLabelText).words(Key::AskTitle),
];

#[rustfmt::skip]
const CROSSHAIR: &[Row] = &[
    row(Message::SetPointer).colours(&[Key::Pointer]),
    row(Message::SetPointerSize).number(Key::PointerSize),
    row(Message::SetCrosshairLine).colours(&[Key::CrosshairLine]),
    row(Message::SetStyle).picks(&[Key::CrosshairStyle, Key::CrosshairWidth]),
    row(Message::SetCrosshairVertical).switch(Key::CrosshairVertical).colours(&[Key::CrosshairVerticalLine]),
    row(Message::SetCrosshairHorizontal).switch(Key::CrosshairHorizontal).colours(&[Key::CrosshairHorizontalLine]),
    row(Message::SetTextSize).under(Message::GroupPriceLabel).number(Key::PriceTagSize),
    row(Message::SetColours).under(Message::GroupTimeLabel).colours(&[Key::TimeLabelGround, Key::TimeLabelText]),
    row(Message::SetTextSize).number(Key::TimeLabelSize),
    row(Message::SetTimeBottom).number(Key::TimeLabelBottom),
];

#[rustfmt::skip]
const SESSIONS: &[Row] = &[
    row(Message::SetBreaks).switch(Key::ShowBreaks).colours(&[Key::BreakLine]),
    row(Message::SetStyle).picks(&[Key::BreakStyle]),
    row(Message::SetWidth).number(Key::BreakWidth),
    row(Message::SetSessions).note(Message::NoteSessions).switch(Key::ShowSessions),
];

#[rustfmt::skip]
const NEWS: &[Row] = &[
    row(Message::SetShowNews).under(Message::TabNews).switch(Key::ShowNews),
    row(Message::SetNewsMarkers).switch(Key::NewsMarkers),
    row(Message::SetNewsPast).switch(Key::NewsPast),
    row(Message::SetNewsFuture).switch(Key::NewsFuture),
    row(Message::SetNewsHigh).under(Message::GroupNewsImpact).switch(Key::NewsHigh).colours(&[Key::NewsHighColor]),
    row(Message::SetNewsMedium).switch(Key::NewsMedium).colours(&[Key::NewsMediumColor]),
    row(Message::SetNewsLow).switch(Key::NewsLow).colours(&[Key::NewsLowColor]),
    row(Message::SetNewsShowLines).under(Message::GroupNewsLines).switch(Key::NewsShowLines),
    row(Message::SetStyle).picks(&[Key::NewsLineStyle]),
    row(Message::SetWidth).number(Key::NewsLineWidth),
    row(Message::SetNewsOpacity).number(Key::NewsLineOpacity),
];

#[rustfmt::skip]
const ZONE: &[Row] = &[
    row(Message::TimeZone).zone(),
    row(Message::SetExtendTime).switch(Key::ExtendTime),
];

#[rustfmt::skip]
const DRAWINGS: &[Row] = &[
    row(Message::SetShowTools).under(Message::GroupDrawingToolbar).note(Message::NoteShowTools).switch(Key::ToolbarShown),
    row(Message::SetDockTools).note(Message::NoteDockTools).switch(Key::ToolbarDocked),
    row(Message::SetDockEdge).note(Message::NoteDockEdge).picks(&[Key::ToolbarEdge]),
    row(Message::SetDirection).note(Message::NoteDirection).picks(&[Key::ToolbarDirection]),
    row(Message::SetGroupTools).note(Message::NoteGroupTools).switch(Key::ToolbarGrouped),
    row(Message::SetStyle).under(Message::GroupTradeLevels).picks(&[Key::TradeLevelStyle]),
    row(Message::SetWidth).number(Key::TradeLevelWidth),
];

#[cfg(test)]
mod tests {
    use super::{Level, Section};
    use std::collections::BTreeSet;
    use zt_application::chart_settings::Scope;
    use zt_application::chart_settings::KEYS;
    use zt_core::market::Timeframe;

    #[test]
    fn every_setting_is_listed_where_it_works() {
        let [pair, symbol, general] = Scope::chain("XAUUSD", Timeframe::parse("5m").unwrap());
        let mut listed = BTreeSet::new();
        for level in Level::ALL {
            let scope = match level {
                Level::General => &general,
                Level::Symbol => &symbol,
                Level::Timeframe => &pair,
            };
            let rows = level.sections().iter().flat_map(|one| one.rows());
            for key in rows.flat_map(|row| row.keys()) {
                assert!(key.reach().allows(scope), "{key:?} {level:?}");
                listed.insert(key);
            }
        }
        assert_eq!(listed, KEYS.iter().copied().collect());
        assert!(Section::Bar.rows().is_empty());
    }
}
