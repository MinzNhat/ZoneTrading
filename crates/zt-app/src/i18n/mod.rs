mod drawings_en;
mod drawings_vi;
mod en;
mod hub_en;
mod hub_vi;
mod ict_vi;
mod indicators_en;
mod indicators_vi;
mod studies_en;
mod studies_vi;
mod vi;

use zt_studies as indicators;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    Indicators,
    FindIndicator,
    OnThisChart,
    RemoveIndicator,
    IndicatorUnavailable,
    PageInputs,
    PageLook,
    DrawingTools,
    On,
    MagnetOff,
    MagnetWeak,
    MagnetStrong,
    StayDrawing,
    FloatAsk,
    FloatAskHint,
    MakeFloat,
    KeepDocked,
    PointerTool,
    DrawingSettings,
    ResetDrawing,
    KeepLook,
    DrawingTree,
    NoDrawings,
    NoDrawingsHint,
    NoIntervals,
    AddAlert,
    RemoveAlert,
    AlertAt,
    AlertSet,
    Crossed,
    Looks,
    SaveLookAs,
    SaveLook,
    DefaultLook,
    NoLooks,
    LookName,
    LookKept,
    PageStyle,
    PageLevels,
    AddLevel,
    RemoveDrawings,
    RemoveZoniDrawings,
    DropLevel,
    BuiltinLooks,
    MyLooks,
    PageText,
    PageCoordinates,
    PageVisibility,
    PageTemplates,
    ClearDrawings,
    UndoDrawing,
    RedoDrawing,
    Duplicate,
    BringToFront,
    SendToBack,
    Lock,
    Unlock,
    DeleteDrawing,
    DrawingColour,
    LineWidth,
    TextColour,
    FontSize,
    TextAlign,
    TextPosition,
    AlignLeft,
    AlignCenter,
    AlignRight,
    PosAbove,
    PosMiddle,
    PosBelow,
    PlaceLimit,
    PlaceLimitTip,
    ObjectTree,
    ExtendFromCurrent,
    ProjectionBars,
    EditText,
    TypeText,
    ShownOn,
    AllIntervals,
    AllIntervalsLong,
    SomeIntervals,
    AndBelow,
    DrawingChanged,
    DrawingChangedHint,
    KeepAsCopies,
    UseSavedDrawings,
    TabSaved,
    TabOnDevice,
    TabOffline,
    TabConflict,
    SyncOffline,
    SyncConflict,
    SaveCopyAndSync,
    SavedLayouts,
    NoTemplates,
    NothingFound,
    OpenAsWorkspace,
    ApplyHere,
    Delete,
    ConfirmDelete,
    Cancel,
    Saving,
    TemplateName,
    KeepTemplate,
    TemplateHint,
    TemplateSaved,
    TemplateNotSaved,
    TemplatesNotLoaded,
    TemplateChanged,
    TemplateNotDeleted,
    WorkspaceNotDeleted,
    FileTooLarge,
    FileInvalid,
    FileSaved,
    FileNotSaved,
    ChartSettings,
    GeneralSettings,
    TabCandles,
    TabBubble,
    TabFootprint,
    TabHeatmap,
    TabTimeframes,
    TabCanvas,
    TabCrosshair,
    ExplainGeneral,
    ExplainBar,
    ExplainZone,
    ExplainCrosshair,
    DrawCharts,
    DrawClear,
    DrawApply,
    TabQuotes,
    TabSessions,
    TabZone,
    TabDrawings,
    GroupDrawingToolbar,
    SetShowTools,
    NoteShowTools,
    SetDockTools,
    NoteDockTools,
    SetDockEdge,
    NoteDockEdge,
    SetDirection,
    NoteDirection,
    SetGroupTools,
    NoteGroupTools,
    Horizontal,
    Vertical,
    AllDrawingTools,
    Favourites,
    MeasureTool,
    HideToolbar,
    ShowToolbar,
    GroupInfo,
    GroupCountdown,
    GroupPriceLabel,
    GroupTimeLabel,
    QuoteBid,
    QuoteAsk,
    SetLine,
    SetStyle,
    SetWidth,
    SetColours,
    SetWatermark,
    SetIndicatorLabelsOnHover,
    SetShowName,
    SetShowOhlc,
    SetShowQuote,
    SetTextSize,
    SetLabel,
    SetLabelText,
    SetLabelWidth,
    SetLabelMargin,
    SetLabelLeft,
    SetLabelRight,
    SetLabelHeight,
    SetCountdown,
    SetPlace,
    SetCountdownTop,
    SetCountdownGap,
    SetPointer,
    SetPointerSize,
    SetTimeBottom,
    SetBreaks,
    SetSessions,
    NoteSessions,
    SetExtendTime,
    StyleSolid,
    StyleDashed,
    StyleDotted,
    StyleDashDot,
    SideLeft,
    SideRight,
    SideTop,
    SideBottom,
    GroupSeconds,
    GroupMinutes,
    GroupHours,
    GroupDays,
    SetCrosshairLine,
    SetCrosshairVertical,
    SetCrosshairHorizontal,
    ChartType,
    KindCandles,
    KindHeikinAshi,
    KindLine,
    KindArea,
    KindBars,
    KindBubble,
    KindFootprint,
    KindHeatmap,
    HeatmapNoData,
    FootprintNoOrderFlow,
    ReplayPickHint,
    TradeOpen,
    TradeBuy,
    TradeSell,
    TradeMarket,
    TradeLimit,
    TradeStop,
    TradePrice,
    TradeStopLoss,
    TradeTakeProfit,
    TradeOptional,
    TradeBalance,
    TradeEquity,
    TradeFreeMargin,
    TradePaper,
    TradeUnavailable,
    TradeSending,
    TradeSent,
    TradeNoVolume,
    TradeNoPrice,
    TradeStopSide,
    TradeTargetSide,
    TradePositions,
    TradeOrders,
    TradeHistory,
    TradeSymbol,
    TradeSide,
    TradeLots,
    TradeEntry,
    TradeCurrent,
    TradeExit,
    TradeProfit,
    TradeType,
    TradeTime,
    TradeClose,
    TradeCancel,
    TradeNoPositions,
    TradeNoOrders,
    TradeNoHistory,
    TradeReadOnly,
    TradePriceGap,
    TradePriceGapShort,
    CsGuideHelloTitle,
    CsGuideHelloText,
    CsGuideSectionsTitle,
    CsGuideSectionsText,
    CsGuideRowsTitle,
    CsGuideRowsText,
    CsGuideResetTitle,
    CsGuideResetText,
    CsGuideHelpTitle,
    CsGuideHelpText,
    CsGuideChart,
    CsGuideSymbol,
    CsGuideBar,
    CsGuideCanvas,
    CsGuidePrice,
    CsGuideQuotes,
    CsGuideCrosshair,
    CsGuideSessions,
    CsGuideNews,
    CsGuideZone,
    CsGuideDrawings,
    CsGuideLayersTitle,
    CsGuideLayersIn,
    CsGuideLayerGeneral,
    CsGuideLayerSymbol,
    CsGuideLayerPair,
    WatchAllMarkets,
    ReplayNoHistory,
    Notifications,
    ReplayLoadFailed,
    ReplayLoadFailedHint,
    ReplayNoHistoryHint,
    TradeRefusedTitle,
    ModeSwitched,
    ModeSwitchFailed,
    ModeSwitchFailedHint,
    PriceAlertTitle,
    FileOpenFailed,
    SessionEndedHint,
    ChartProblemTitle,
    ReplayStepCaption,
    ReplaySpeedCaption,
    ReplayStartCaption,
    ReplayStartHint,
    ReplayStartWrong,
    ReplaySyncTip,
    SymbolPerformance,
    StickersFlags,
    StickersSymbols,
    StickersObjects,
    StickersTravel,
    StickersActivity,
    StickersFood,
    StickersNature,
    StickersSmileys,
    LinkTime,
    GoToDate,
    FitPrices,
    ChartShrinkTip,
    ChartExpandTip,
    ReplayLeaveTip,
    ReplayLeadTip,
    ReplayStartTip,
    ReplayYears,
    ReplayLoading,
    ReplayStepChart,
    ReplayStepTick,
    TradeOrderTab,
    SweepMenu,
    SweepAll,
    SweepProfitable,
    SweepLosing,
    SweepOrders,
    SweepLimits,
    SweepStops,
    SweepConfirm,
    TradeTotalPnl,
    TradeSellBid,
    TradeBuyAsk,
    TradeSpread,
    TradeVolumeTitle,
    TradeRiskSizing,
    TradeRiskOn,
    TradeRiskOff,
    TradeRiskMoney,
    TradeRiskLots,
    TradeRiskStop,
    TradeRiskWord,
    TradePartials,
    TradeAddTarget,
    TradeAtStop,
    TradeAtTarget,
    TradeGrid,
    TradeGridStart,
    TradeGridCount,
    TradeGridStep,
    TradeGridFactor,
    TradeGridStop,
    TradeGridTarget,
    TradeGridPlace,
    TradeGridTotal,
    TradeAverage,
    TradeReviewPaper,
    TradeReviewLive,
    TradeReviewPlacePaper,
    TradeReviewClose,
    TradeReviewCancel,
    TradeReviewSendLive,
    TradeReviewTarget,
    TradeCurrentMarket,
    TradeNoSpec,
    TradeNeedQuote,
    TradeTargetVolume,
    TradeLiveMt5,
    TradeDemoMt5,
    PlanNoRisk,
    PlanNoPrices,
    PlanStopAtEntry,
    PlanRiskTooSmall,
    PlanGridCount,
    PlanGridStart,
    PlanGridStep,
    PlanGridFactor,
    PlanGridBracket,
    PlanGridVolume,
    PlanGridBelowZero,
    PlanGridSide,
    TradeConnected,
    TradeDisconnected,
    TradeRefresh,
    WatchSearch,
    Price,
    ModeSwitching,
    PaperReset,
    TelegramHint,
    TelegramHintGuest,
    TelegramRemove,
    TelegramRemoved,
    TelegramToken,
    TelegramChat,
    TelegramTest,
    TelegramTestText,
    TelegramSent,
    TelegramFailed,
    TelegramOn,
    TelegramOff,
    Bid,
    Ask,
    Spread,
    Indicator,
    Value,
    Action,
    Notes,
    Journal,
    Statistics,
    Currency,
    Event,
    Impact,
    Actual,
    Forecast,
    Previous,
    Neutral,
    StrongBuy,
    StrongSell,
    NoData,
    NoDepth,
    NoNews,
    NewsWeek,
    JournalAdded,
    TradeToJournal,
    JournalEmpty,
    TradeModify,
    TradeBreakEven,
    TradeCloseHalf,
    Save,
    KeyboardShortcuts,
    KeysHint,
    KeysResetAll,
    KeysReset,
    KeysDone,
    QuickRing,
    QuickRingHint,
    QuickRingEmpty,
    QuickRingInterval,
    QuickRingSymbol,
    QuickRingSymbolHint,
    QuickRingTfTools,
    QuickRingChartSettings,
    QuickRingBack,
    QuickRingReset,
    QuickRingTop,
    QuickRingTopRight,
    QuickRingRight,
    QuickRingBottomRight,
    QuickRingBottomLeft,
    QuickRingLeft,
    QuickRingTopLeft,
    KeysChanged,
    KeysPress,
    KeysReserved,
    KeysTyping,
    KeysMoved,
    KeysNavigation,
    KeysChart,
    KeysDrawing,
    KeysTools,
    KeysReplay,
    TourOpen,
    StatTrades,
    StatWinRate,
    StatNet,
    StatFactor,
    StatAverageWin,
    StatAverageLoss,
    StatLargestWin,
    StatLargestLoss,
    StatDrawdown,
    Off,
    Watchlist,
    WatchTab,
    News,
    Depth,
    Analysis,
    TradeOneClickTip,
    ReplayPlaying,
    ReplayPaused,
    ReplaySelecting,
    ReplayReset,
    ReplayRandomShort,
    PineCheck,
    PineApply,
    PineNotChecked,
    PineUntitled,
    PineColumn,
    PineSpaces,
    PineFind,
    BottomShow,
    BottomHide,
    PineEditor,
    PineCompiled,
    PineRepaired,
    /// A problem that did not stop the script.
    PineWarning,
    /// The end of a warning: the name is not supported, so it returns na.
    PineWarnUnsupported,
    /// The end of a warning: the data is not available, so it returns na.
    PineWarnNoData,
    PineNoteEscaped,
    PineNoteFences,
    PineNoteQuotes,
    PineNoteSpaces,
    PineNoteUpgraded,
    PineNoteRenamed,
    PineNoteArguments,
    PineNoteOperators,
    PineNoteComments,
    PineNoteSemicolons,
    PineNoteWords,
    PineNoteIndent,
    PineLine,
    ReplayOpen,
    ReplayExitTip,
    Replay,
    ReplayPick,
    ReplayRandom,
    ReplayBack,
    ReplayNext,
    ReplayPlay,
    ReplayPause,
    ReplayExit,
    GroupBubble,
    SetBubbleShow,
    SetBubblePivot,
    SetBubbleSources,
    SetBubbleKeep,
    SetBubbleDedupe,
    SetBubbleHistory,
    SetBubbleConfirmed,
    SetBubbleSensitivity,
    SetBubbleScale,
    SetBubbleOpacity,
    SetBubbleMost,
    SetBubbleVolume,
    SetBubbleColours,
    SetBubbleVolumeText,
    SetFootprintShow,
    SetFootprintColours,
    SetFootprintPoc,
    SetFootprintHeatmap,
    SetHeatmapShow,
    SetHeatmapPalette,
    SetHeatmapContrast,
    SetHeatmapThreshold,
    SetHeatmapExtend,
    SetHeatmapDom,
    SetHeatmapOpacity,
    PaletteBookmap,
    PaletteThermal,
    PaletteIce,
    ChartArrangement,
    ChartsOne,
    ChartsTwoColumns,
    ChartsTwoRows,
    ChartsThreeColumns,
    ChartsThreeRows,
    ChartsThreeLeft,
    ChartsThreeRight,
    ChartsThreeTop,
    ChartsThreeBottom,
    ChartsFour,
    ResetView,
    CopyPrice,
    PriceCopied,
    ChangeInterval,
    IntervalHint,
    IntervalUnknown,
    Apply,
    ResetTab,
    RecentAndMarkets,
    Instruments,
    WorkspacesGroup,
    WorkspaceActive,
    WorkspaceOpen,
    KeyMove,
    KeyOpen,
    ClearSearch,
    TimeZone,
    ZoneCities,
    ZoneFixed,
    SourceVietnam,
    AllSources,
    AllKinds,
    TagMetals,
    TagForex,
    TagCrypto,
    TagIndices,
    TagEnergy,
    TagStocks,
    TagCommodities,
    TagSpot,
    TagPerpetual,
    SearchPlaceholder,
    SymbolsLoading,
    SymbolsFailed,
    SymbolsNone,
    Retry,
    PickSymbol,
    ProblemOffline,
    ServerAddress,
    ProblemNotAllowed,
    ProblemNotFound,
    ProblemSourceOff,
    ProblemNoHistory,
    ProblemUnexpected,
    ResourceError,
    Reset,
    RunChecks,
    InputHint,
    Received,
    Bench,
    PageChart,
    PageMarketMap,
    MarketMapFutures,
    MarketMapSpot,
    MarketMapVnStocks,
    MarketMapUsStocks,
    MarketMapSearch,
    MarketMapLoading,
    MarketMapFailed,
    MarketMapEmpty,
    MarketMapHint,
    MarketMapVol24h,
    MarketMapClickOpen,
    MarketMapColors,
    MarketMapClassic,
    MarketMapUp,
    MarketMapDown,
    MarketMapNeutral,
    PagePortfolio,
    PageStrategies,
    GateTitle,
    GateText,
    PageAgent,
    Pages,
    WorkspaceMenu,
    SearchLayouts,
    OpenTabs,
    NoTabFound,
    NewLayout,
    OpenLayout,
    SaveTemplate,
    SavedTemplates,
    ImportTemplate,
    ExportTemplate,
    Rename,
    SaveCopy,
    SearchSymbols,
    Accounts,
    Settings,
    SignIn,
    SignOut,
    CreateAccount,
    NeedAccount,
    HaveAccount,
    AcceptTerms,
    TermsOfUse,
    Email,
    Password,
    PasswordHint,
    SigningIn,
    ShowPassword,
    HidePassword,
    CloseDialog,
    AuthWrong,
    AuthTaken,
    AuthBadRegister,
    AuthLocked,
    AuthClosed,
    AuthUnreachable,
    AuthUnexpected,
    PaperFromOtherDevice,
    RiskTitle,
    RiskBody,
    RiskAgree,
    RiskAccept,
    RiskDecline,
    RiskRealAccount,
    RiskDemoAccount,
    RiskDeclined,
    AuthTooMany,
    AuthTermsRequired,
    SessionEnded,
    ReloadApp,
    UpdateApp,
    UpdateInstalling,
    UpdateDownloading,
    UpdateRunning,
    UpdateFailed,
    UpdateFailedBody,
    SharedSources,
    SharedSourcesText,
    NoSources,
    Loading,
    SourceReady,
    SourceOff,
    OwnTerminal,
    OwnTerminalSignIn,
    OwnTerminalPhone,
    PromoTitle,
    PromoText,
    PromoMany,
    PromoRoles,
    PromoSafe,
    StepGetTitle,
    StepGetText,
    StepAddTitle,
    StepAddText,
    StepLinkTitle,
    StepLinkText,
    Guide,
    GuideCount,
    GuideNext,
    GuideBack,
    GuideSkip,
    GuideDone,
    GuideAct,
    ManageTerminals,
    JournalHello,
    JournalHelloHere,
    JournalHelloWeb,
    JournalHelloPhone,
    JournalSignIn,
    JournalSignInText,
    JournalManage,
    JournalManageText,
    JournalGet,
    JournalGetText,
    JournalAdd,
    JournalAddText,
    JournalLink,
    JournalLinkText,
    JournalRoles,
    JournalRolesText,
    JournalMany,
    JournalManyText,
    JournalPython,
    JournalPythonText,
    JournalShared,
    JournalSharedText,
    JournalKeep,
    JournalKeepText,
    RoleData,
    RoleTrade,
    RoleBoth,
    GetApps,
    AppWindows,
    AppAndroid,
    StepProgramMissing,
    Download,
    GetCode,
    CopyCode,
    Copied,
    CodeNote,
    TerminalReady,
    TerminalReadOnly,
    TerminalMissing,
    TerminalOffline,
    AccountDemo,
    AccountContest,
    AccountReal,
    Remove,
    RemoveSure,
    ConnectionsFailed,
    ConnectorUnsupported,
    LayerGeneral,
    LayerDefault,
    ExplainSymbol,
    ExplainTimeframe,
    NoteOverridden,
    NoteOffset,
    ResetRow,
    SaveWaiting,
    SaveUnsupported,
    FromTheme,
    Automatic,
    Colour,
    ColourUp,
    ColourDown,
    ColourGround,
    ColourText,
    GroupSymbol,
    GroupCandles,
    GroupPrice,
    SetDecimals,
    SetOffset,
    SetBody,
    SetBorder,
    SetWick,
    SetBackground,
    SetGrid,
    SetScaleText,
    SetVolume,
    SetPriceLine,
    SetPriceLabel,
    TabNews,
    SetShowNews,
    SetNewsShowLines,
    SetNewsHigh,
    SetShowTradeLevels,
    SetHistoryColours,
    GroupTradeLevels,
    SetNewsMedium,
    SetNewsLow,
    SetNewsMarkers,
    SetNewsPast,
    SetNewsFuture,
    SetNewsOpacity,
    GroupNewsImpact,
    GroupNewsLines,
    MarketClosed,
    MarketClosedReopens,
    MarketClosedDismiss,
    TradingAccount,
    ResetPaper,
    ColourMode,
    LanguageLabel,
    InterfaceSize,
    SizeAuto,
    Light,
    Dark,
    Appearance,
    AccentPresets,
    AccentCustom,
    AccentReset,
    TelegramAlerts,
    ZoniAi,
    AppNotifications,
    PortfolioLink,
    AgentLink,
    CheckPassed,
    CheckFailed,
    CheckRunning,
    CheckCandlePage,
    CheckHeader,
    CheckVietnamese,
    CheckConflict,
    CheckBodyLimit,
    CheckStream,
    CheckCancel,
    CheckSlow,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locale {
    En,
    #[default]
    Vi,
}
impl Locale {
    pub fn connection_problem(self, message: Message, server: &str) -> String {
        let text = self.text(message);
        if matches!(message, Message::AuthUnreachable | Message::ProblemOffline) {
            format!(
                "{text}\n{}",
                self.text(Message::ServerAddress)
                    .replace("{address}", server)
            )
        } else {
            text.to_string()
        }
    }

    pub fn text(self, message: Message) -> &'static str {
        match self {
            Self::En => en::text(message),
            Self::Vi => vi::text(message),
        }
    }

    pub fn drawing_group(self, id: &str) -> &'static str {
        match self {
            Self::En => en::drawing_group(id),
            Self::Vi => vi::drawing_group(id),
        }
    }

    /// One step of Zoni's walk through the main screen.
    /// The words of the Portfolio, Strategies and AI Agent pages; the id itself when unknown.
    pub fn hub(self, id: &str) -> &str {
        let found = match self {
            Self::En => hub_en::hub(id),
            Self::Vi => hub_vi::hub(id),
        };
        found.unwrap_or(id)
    }

    pub fn tour_step(self, id: &str) -> (&'static str, &'static str) {
        match self {
            Self::En => en::tour_step(id),
            Self::Vi => vi::tour_step(id),
        }
    }

    /// What one row of the chart settings changes.
    pub fn setting_help(self, label: &str) -> &'static str {
        match self {
            Self::En => en::setting_help(label),
            Self::Vi => vi::setting_help(label),
        }
    }

    pub fn drawing_tool(self, id: &str) -> &'static str {
        match self {
            Self::En => en::drawing_tool(id),
            Self::Vi => vi::drawing_tool(id),
        }
    }

    /// What an indicator is called; one this app does not know has only its id.
    pub fn indicator(self, id: &str) -> &str {
        let own = match self {
            Self::En => indicators_en::name(id),
            Self::Vi => indicators_vi::name(id),
        };
        let study = match (self, id) {
            (Self::En, "ict.market-structure") => studies_en::text("studyMarketStructureName"),
            (Self::Vi, "ict.market-structure") => studies_vi::text("studyMarketStructureName"),
            (Self::En, "zonetrading.trendline-architect") => {
                studies_en::text("studyTrendlineArchitectName")
            }
            (Self::Vi, "zonetrading.trendline-architect") => {
                studies_vi::text("studyTrendlineArchitectName")
            }
            (Self::En, "zonetrading.volume-watch") => studies_en::text("studyVolumeWatchName"),
            (Self::Vi, "zonetrading.volume-watch") => studies_vi::text("studyVolumeWatchName"),
            _ => None,
        };
        let name = indicators::definition(id).map(|one| one.name);
        let ict = match self {
            Self::Vi => name.and_then(ict_vi::text),
            Self::En => None,
        };
        own.or(study).or(ict).or(name).unwrap_or(id)
    }

    /// The name of something that can be set for a drawing or an indicator.
    pub fn drawing_setting(self, name: &'static str) -> &'static str {
        let found = match self {
            Self::En => drawings_en::setting(name)
                .or(indicators_en::setting(name))
                .or(studies_en::text(name)),
            Self::Vi => drawings_vi::setting(name)
                .or(indicators_vi::setting(name))
                .or(studies_vi::text(name))
                .or(ict_vi::text(name)),
        };
        found.unwrap_or(name)
    }

    /// A word of the market studies, when `key` is one of their dictionary names.
    pub fn study(self, key: &str) -> Option<&'static str> {
        match self {
            Self::En => studies_en::text(key),
            Self::Vi => studies_vi::text(key),
        }
    }

    /// The name of a keyboard shortcut's action.
    pub fn shortcut(self, id: &str) -> &'static str {
        match self {
            Self::En => en::shortcut(id),
            Self::Vi => vi::shortcut(id),
        }
    }

    /// A built-in look's name and one line on what it is for.
    pub fn drawing_preset(self, key: &str) -> (String, String) {
        let found = match self {
            Self::En => drawings_en::preset(key),
            Self::Vi => drawings_vi::preset(key),
        };
        let (name, about) = found.unwrap_or((key, ""));
        (name.to_string(), about.to_string())
    }

    pub fn drawing_choice(self, word: &str) -> String {
        let found = match self {
            Self::En => drawings_en::choice(word),
            Self::Vi => drawings_vi::choice(word).or(ict_vi::text(word)),
        };
        found.unwrap_or(word).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{drawings_en, drawings_vi, Locale};
    use serde_json::json;
    use zt_core::drawings::settings::pages;
    use zt_core::drawings::settings::rows;
    use zt_core::drawings::settings::Held;
    use zt_core::drawings::Drawing;
    use zt_core::drawings::GROUPS;
    use zt_core::layout::Ids;
    use zt_studies::choice_label;
    use zt_studies::settings as of_indicator;
    use zt_studies::settings::Page;
    use zt_studies::Indicator;
    use zt_studies::ALL;
    use zt_studies::PARAMETERS;

    #[test]
    fn every_drawing_setting_has_a_name() {
        let patterns = ["head-and-shoulders", "xabcd"];
        let patterns = patterns.map(|one| json!({ "type": "path", "pathPattern": one }));
        let plain = GROUPS.iter().flat_map(|one| one.tools).map(|one| one.id);
        let plain = plain
            .chain(["position", "path"])
            .map(|id| json!({ "type": id }));
        let others = [
            json!({ "type": "trendline", "measure": true }),
            json!({ "type": "path", "elliottPattern": "impulse" }),
            json!({ "type": "path", "pathKind": "brush" }),
        ];
        let mut missing = std::collections::BTreeSet::new();
        for mut value in plain.chain(patterns).chain(others) {
            (value["id"], value["price"]) = ("a".into(), 1.into());
            let drawing = Drawing::read(&value).unwrap();
            for row in pages(&drawing)
                .into_iter()
                .flat_map(|page| rows(&drawing, page))
            {
                for name in row.heading.into_iter().chain([row.name]) {
                    if drawings_en::setting(name).is_none() || drawings_vi::setting(name).is_none()
                    {
                        missing.insert(name.to_string());
                    }
                }
                for part in row.parts {
                    let Held::Choice { now, all } = part.held else {
                        continue;
                    };
                    for word in all.iter().copied().chain([now.as_str()]) {
                        let same = ["hl2", "hlc3", "ohlc4"].contains(&word);
                        if !same
                            && (drawings_en::choice(word).is_none()
                                || drawings_vi::choice(word).is_none())
                        {
                            missing.insert(format!("{}: {word}", part.path));
                        }
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{missing:#?}");
    }

    #[test]
    fn every_indicator_setting_has_a_name() {
        let mut ids = Ids::new(1);
        // ICT inputs carry the old app's English names, in Vietnamese where its dictionary had one.
        let own = ALL
            .iter()
            .filter(|one| !one.id.starts_with("ict.") || one.id == "ict.market-structure");
        for definition in own {
            let one = Indicator::new(definition, &mut ids);
            let pages = of_indicator::pages(&one).into_iter();
            for (page, row) in pages.flat_map(|page| {
                let rows = of_indicator::rows(&one, page);
                rows.into_iter().map(move |row| (page, row))
            }) {
                // A script names its own inputs.
                if row.title.is_some() {
                    continue;
                }
                for locale in [Locale::En, Locale::Vi] {
                    let named = |name| locale.drawing_setting(name) != name;
                    assert!(named(row.name), "{}", row.name);
                    if let Page::Inputs(group) = page {
                        assert!(group == PARAMETERS || named(group), "{group}");
                    }
                    for part in &row.parts {
                        let Held::Choice { all, .. } = &part.held else {
                            continue;
                        };
                        let key = part.path.trim_start_matches("inputs/");
                        for word in *all {
                            let label = choice_label(key, word).unwrap_or(word);
                            assert!(named(label) || word.len() == 1, "{key}: {word}");
                        }
                    }
                }
            }
        }
    }
}
