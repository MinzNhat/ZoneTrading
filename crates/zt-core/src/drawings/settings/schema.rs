//! Per-tool settings page layouts (style, levels, and text descriptors).

use crate::drawings::{Drawing, Kind};

const STATS: &str = "#stats @showPriceRange @showPercentChange @showTicks @showBars \
    @showDateRange @showDistance @showAngle @statsPosition @alwaysShowStats";
const STATS_CARD: &str = "#statsLabel @statsBackground @statsTextColor";
const LINE: &str = "line:color+width+lineStyle";
const FILL: &str = "fill:fillColor+fillOpacity";
const BACKED: &str = "fill:@background+fillColor+fillOpacity";
const SHOWN_FILL: &str = "fill:@showBackground+fillColor+fillOpacity";
const REACH: &str = "extendLeft extendRight extendFromCurrent+extendBars";
const OWN_WORDS: &str = "text fontSize bold textColor";
const INNER_WORDS: &str = "text fontSize bold textColor @textVAlign @textHAlign @wrap";
const LABEL: &str = "fill:fillColor+fillOpacity \
    border:@border/enabled+@border/color+@borderWidth";
const LABEL_WORDS: &str = "text fontSize bold textColor @wrap @wrapWidth";
const CHANNEL: &str = "@middleLine @extendLeft @extendRight @priceLabels";
const RANGE_LABEL: &str = "#label @labelBackground @labelTextColor #stats";
const NOTE: &str = "#noteCard \
    fill:noteSettings/backgroundColor+noteSettings/backgroundOpacity \
    border:noteSettings/showBorder+noteSettings/borderColor+noteSettings/borderWidth \
    noteSettings/padding \
    connector:noteSettings/showLine+noteSettings/lineColor+noteSettings/lineWidth";
const PROFILE: &str = "#inputs @rowsLayout @rowSize @volume @valueAreaVolume #histogram \
    @showHistogram @upColor @downColor @valueAreaUpColor @valueAreaDownColor @placement \
    @widthPercent @showValues #lines @poc @pocLabel @extendPocRight @showValueArea @vah @val \
    @extendValueAreaRight @developingPoc @developingValueArea";
const PLAN: &str = "positionSettings/showFills positionSettings/fillStyle \
    profit:profitColor+positionSettings/profitOpacity \
    loss:lossColor+positionSettings/lossOpacity \
    border:positionSettings/showBorders+positionSettings/borderOpacity positionSettings/showProgressFill \
    targetLine:positionSettings/targetLine/visible+positionSettings/targetLine/color+positionSettings/targetLine/width+positionSettings/targetLine/style \
    stopLine:positionSettings/stopLine/visible+positionSettings/stopLine/color+positionSettings/stopLine/width+positionSettings/stopLine/style \
    extendFromCurrent \
    #priceLine priceLine:showPositionPriceLine+positionPriceLineColor+positionPriceLineStyle \
    #stats positionSettings/statsVisibility positionSettings/statsFormat \
    positionSettings/showPrice positionSettings/showPercent positionSettings/showTicks \
    positionSettings/showCash positionSettings/showQuantity positionSettings/showRiskReward \
    positionSettings/showPnl positionSettings/showStatus positionSettings/axisLabels";
const RATIOS: &str = "fibSettings/showLines \
    trendLine:fibSettings/showTrendLine+fibSettings/trendColor+fibSettings/trendWidth+\
fibSettings/trendStyle fibSettings/singleColor fibSettings/reverse fibSettings/scale \
    fibSettings/extendLeft fibSettings/extendRight \
    fibSettings/extendFromCurrent+fibSettings/extendBars \
    #fill fill:fibSettings/showFills+fibSettings/fillOpacity fibSettings/fillStyle \
    #labels fibSettings/showLabels fibSettings/showValues fibSettings/showPrices \
    fibSettings/showText fibSettings/valueFormat fibSettings/labelLayout \
    fibSettings/labelHorizontal fibSettings/labelVertical fibSettings/fontSize \
    fibSettings/bold fibSettings/avoidLabelOverlap \
    fibSettings/labelBackground+fibSettings/labelBackgroundColor fibSettings/axisLabels";

/// The rows of the page for how it looks.
#[rustfmt::skip]
pub(super) fn style(drawing: &Drawing) -> Vec<&'static str> {
    match drawing.kind() {
        Kind::Trendline if drawing.flag("measure", false) => vec![
            LINE,
            "#measure measureSettings/showBackground+measureSettings/backgroundColor+\
measureSettings/backgroundOpacity measureSettings/showHorizontal \
             measureSettings/showVertical measureSettings/showArrows",
            STATS, STATS_CARD,
        ],
        Kind::Trendline => vec![
            LINE, "opacity", REACH, "arrowStart arrowEnd @middlePoint @priceLabels",
            STATS, STATS_CARD,
        ],
        Kind::Arrow | Kind::SineLine => vec![LINE],
        Kind::Horizontal | Kind::HorizontalRay | Kind::CrossLine => vec![LINE, "@showPriceLabel"],
        Kind::Vertical => vec![LINE, "@extend"],
        Kind::Channel | Kind::FlatChannel | Kind::DisjointChannel => vec![LINE, SHOWN_FILL, CHANNEL],
        Kind::InfoLine | Kind::TrendAngle => vec![
            LINE, "@leftEnd @rightEnd @extendLeft @extendRight @middlePoint @priceLabels", STATS,
        ],
        Kind::Ellipse => vec![
            LINE, SHOWN_FILL, "@border @middleLine @extendLeft @extendRight",
        ],
        Kind::Triangle => vec![LINE, SHOWN_FILL, "@border"],
        Kind::Rectangle => vec![
            "border:rectangleSettings/showBorder+color+width+lineStyle",
            "fill:rectangleSettings/showFill+fillColor+fillOpacity",
            "rectangleSettings/fillStyle rectangleSettings/fillColor2",
            REACH,
            "middleLine:rectangleSettings/showCenterLine+rectangleSettings/centerLineColor+\
rectangleSettings/centerLineWidth+rectangleSettings/centerLineStyle",
        ],
        Kind::Path => path_style(drawing),
        Kind::Text => vec![
            "textBg+textBgColor textBorder+textBorderColor",
            "@horizontalAnchor @verticalAlign @wordWrap @maxWidth",
        ],
        Kind::Note => vec![NOTE, "@wordWrap @maxWidth"],
        Kind::PriceNote => vec![
            NOTE, "noteSettings/decimalPlaces @priceDisplay @wordWrap @maxWidth",
        ],
        Kind::Fibonacci | Kind::Extension => vec![LINE, RATIOS],
        Kind::Position => vec![LINE, PLAN],
        Kind::DateRange => vec![
            LINE, SHOWN_FILL, "@border @extendTop @extendBottom",
            RANGE_LABEL, "@showBars @showTimeSpan @showVolume",
        ],
        Kind::PriceRange => vec![
            LINE, SHOWN_FILL, "@border @extendLeft @extendRight",
            RANGE_LABEL, "@showPriceChange @showPercent @showTicks",
        ],
        Kind::DatePriceRange => vec![
            LINE, SHOWN_FILL, "@border @extendLeft @extendRight", RANGE_LABEL,
            "@showPriceChange @showPercent @showTicks @showBars @showTimeSpan @showVolume",
        ],
        Kind::Forecast => vec![
            LINE, "#colours @colorBy @targetColor @successColor @failureColor @labelTextColor",
            "@showLabel @showBackground @background",
        ],
        Kind::Projection => vec![
            LINE, FILL, "#colours @colorByDirection @upColor @downColor @showBorder @showLabels",
        ],
        Kind::Regression => vec![
            "#inputs @source @useUpperDeviation @upperDeviation @useLowerDeviation",
            "@lowerDeviation #lines @baseLine @upLine @downLine @extendLeft @extendRight",
            BACKED, "@pearsonsR",
        ],
        Kind::Pitchfork => vec![
            LINE, "@variant @median @extendLines @extendBackward", BACKED,
        ],
        Kind::GannBox => vec![
            "@angles @reverse @zoneBackground", BACKED,
            "#labels @labelsLeft @labelsRight @labelsTop @labelsBottom",
        ],
        Kind::GannSquare => vec![LINE, "@fans @arcs @reverse", BACKED, "@labels"],
        Kind::GannFan => vec!["@background @backgroundOpacity @labels"],
        Kind::CyclicLines => vec!["@cycleLine"],
        Kind::TimeCycles => vec!["@cycleLine @baseline", BACKED],
        Kind::FibChannel => vec![
            "@levelsLine @extendLeft @extendRight @reverse @backgroundColors", BACKED,
            "#labels @showLabels @showPrices @levelFormat @labelsHorizontal @labelsVertical",
        ],
        Kind::FibTimeZone => vec![
            "@levelsLine @trendLine @backgroundColors", BACKED,
            "#labels @showLabels @labelsHorizontal @labelsVertical",
        ],
        Kind::FibSpeedFan => vec![
            "@levelsLine @grid @reverse @backgroundColors", BACKED,
            "#labels @leftLabels @rightLabels @topLabels @bottomLabels @levelFormat",
        ],
        Kind::FibCircles | Kind::FibArcs | Kind::FibWedge => vec![
            "@levelsLine @trendLine @fullCircles @backgroundColors", BACKED,
            "#labels @showLabels @levelFormat",
        ],
        Kind::FibSpiral => vec![LINE, "@counterClockwise @trendLine"],
        Kind::Circle | Kind::Arc => vec![LINE, BACKED],
        Kind::TurnedRectangle => vec![
            LINE, BACKED, "@middleLine @extendLeft @extendRight",
        ],
        Kind::Curve => vec![LINE, "@leftEnd @rightEnd @controlLines", BACKED],
        Kind::ArrowMarker => vec![FILL],
        Kind::ArrowUp | Kind::ArrowDown => vec![FILL, "@size"],
        Kind::Flag => vec![LINE, FILL, "@size"],
        Kind::Sticker => vec!["@size"],
        Kind::Callout | Kind::Comment => vec![LABEL],
        Kind::PriceLabel => vec!["@showPrice", LABEL],
        Kind::Signpost => vec!["color @plate", LABEL, "@emoji @emojiChar"],
        Kind::BarsPattern => vec![LINE, FILL, "@mode @mirrored @flipped"],
        Kind::AnchoredVwap => vec![
            LINE, "@source #bands @band1 @band1Multiplier @band2 @band2Multiplier @band3",
            "@band3Multiplier @fillBands @bandFillOpacity #labels @priceLabel",
        ],
        Kind::FixedProfile | Kind::AnchoredProfile => vec![PROFILE],
        Kind::Unknown => Vec::new(),
    }
}

fn path_style(drawing: &Drawing) -> Vec<&'static str> {
    if drawing.word("elliottPattern").is_some() {
        return vec![LINE, "showWaveLabels"];
    }
    match (drawing.word("pathPattern"), drawing.word("pathKind")) {
        (Some("head-and-shoulders"), _) => vec![LINE, "showPatternLabels showNeckline"],
        (Some("xabcd" | "cypher" | "triangle-pattern"), _) => {
            vec![LINE, "showPatternLabels", FILL]
        }
        (Some(_), _) => vec![LINE, "showPatternLabels"],
        (_, Some("brush" | "highlighter")) => vec![LINE, "opacity"],
        (_, Some("polyline")) => vec![LINE, "@closePath @fill", FILL],
        _ => vec![LINE, "arrowStart arrowEnd @closePath @fill", FILL],
    }
}

pub(super) fn levels(drawing: &Drawing) -> &'static str {
    match drawing.kind() {
        Kind::Fibonacci | Kind::Extension => "fibSettings/levels",
        Kind::Pitchfork
        | Kind::GannSquare
        | Kind::FibChannel
        | Kind::FibTimeZone
        | Kind::FibCircles
        | Kind::FibArcs
        | Kind::FibWedge => "@levels",
        Kind::GannBox | Kind::FibSpeedFan => "#priceLevels @priceLevels #timeLevels @timeLevels",
        Kind::GannFan => "@angles",
        Kind::Position => {
            "#beTarget positionSettings/beTarget #partialTargets positionSettings/targets"
        }
        _ => "",
    }
}

pub(super) fn words(drawing: &Drawing) -> Vec<&'static str> {
    match drawing.kind() {
        Kind::Trendline if !drawing.flag("measure", false) => {
            vec![OWN_WORDS, "textAlign textPosition textOffsetX textOffsetY"]
        }
        Kind::Horizontal | Kind::Vertical | Kind::Arrow => {
            vec![OWN_WORDS, "textAlign textPosition textOffsetX textOffsetY"]
        }
        Kind::InfoLine | Kind::TrendAngle | Kind::HorizontalRay | Kind::CrossLine => {
            vec!["@text @fontSize @bold @textColor @textAlign @textPosition"]
        }
        Kind::Rectangle => vec![
            OWN_WORDS,
            "textAlign rectangleSettings/textPlacement rectangleSettings/textVertical",
        ],
        Kind::Ellipse | Kind::Triangle => vec![OWN_WORDS, "textAlign textPosition"],
        Kind::Path => {
            if drawing.word("elliottPattern").is_some() || drawing.word("pathPattern").is_some() {
                vec!["fontSize bold textColor textPosition"]
            } else if matches!(drawing.word("pathKind"), Some("brush" | "highlighter")) {
                Vec::new()
            } else {
                vec![OWN_WORDS, "textAlign textPosition"]
            }
        }
        Kind::Text => vec![OWN_WORDS, "textAlign"],
        Kind::Note | Kind::PriceNote => {
            vec!["text fontSize bold noteSettings/textColor noteSettings/textAlign"]
        }
        Kind::Circle | Kind::Arc | Kind::Curve | Kind::TurnedRectangle => vec![INNER_WORDS],
        Kind::ArrowMarker | Kind::ArrowUp | Kind::ArrowDown => vec![OWN_WORDS, "@textPosition"],
        Kind::Callout | Kind::Comment | Kind::Signpost => vec![LABEL_WORDS],
        Kind::PriceLabel => vec![OWN_WORDS],
        Kind::Position => vec![
            "positionSettings/targetLabel positionSettings/stopLabel",
            "positionSettings/entryLabel positionSettings/fontSize",
            "positionSettings/textColor positionSettings/textPosition",
            "#levelLabels positionSettings/showLevelPrices positionSettings/showLevelPercent \
             positionSettings/showLevelRr positionSettings/showLevelHit",
        ],
        _ => Vec::new(),
    }
}
