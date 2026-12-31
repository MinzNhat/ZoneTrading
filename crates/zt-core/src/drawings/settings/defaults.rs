//! Fallback default values for drawing options (general, position plan, and fib ratios).

use crate::drawings::{build, position_levels, Drawing, Kind};
use serde_json::{json, Value};

/// What a drawing reads where nothing is stored, outside the options of its tool.
pub(super) fn fallback(drawing: &Drawing, path: &str) -> Option<Value> {
    let key = path.rsplit('/').next().unwrap_or(path);
    let group = path.split('/').next().unwrap_or(path);
    let kind = drawing.kind();
    let ink = drawing.word("color").unwrap_or("#f0b90b");
    let own = drawing.word("type").and_then(build::strength);
    // Every line starts hairline thin, whatever the tool.
    let wide = 0.5;
    let field = match kind {
        _ if own.is_some() => own.unwrap_or_default(),
        Kind::Channel | Kind::FlatChannel | Kind::DisjointChannel | Kind::Projection => 0.12,
        Kind::DateRange | Kind::PriceRange | Kind::DatePriceRange => 0.16,
        _ => 0.14,
    };
    Some(match (group, key) {
        ("measureSettings", "backgroundOpacity") => 0.12.into(),
        ("measureSettings", "backgroundColor") => ink.into(),
        ("rectangleSettings", "showCenterLine") => false.into(),
        ("rectangleSettings", "fillStyle") => "solid".into(),
        ("rectangleSettings", "fillColor2") => "#ffffff".into(),
        ("rectangleSettings", "centerLineColor") => ink.into(),
        ("rectangleSettings", "centerLineWidth") => json!(0.5),
        ("rectangleSettings", "centerLineStyle") => "dashed".into(),
        ("rectangleSettings", "textPlacement") => "inside".into(),
        ("rectangleSettings", "textVertical") => "middle".into(),
        ("measureSettings" | "rectangleSettings", _) => true.into(),
        ("noteSettings", "textColor") => "#ffffff".into(),
        ("noteSettings", "textAlign") => "center".into(),
        ("noteSettings", "showBorder") => false.into(),
        ("noteSettings", "showLine") => true.into(),
        ("noteSettings", "borderWidth" | "lineWidth") => json!(0.5),
        ("noteSettings", "backgroundOpacity") => json!(1),
        ("noteSettings", "padding") => json!(8),
        ("noteSettings", "decimalPlaces") => json!(3),
        ("noteSettings", _) => ink.into(),
        ("positionSettings", _) => return plan(drawing, path),
        ("fibSettings", _) => return ratios(drawing, key),
        ("color" | "fillColor" | "textColor" | "textBgColor" | "textBorderColor", _) => ink.into(),
        ("width", _) => wide.into(),
        ("lineStyle", _) => "solid".into(),
        ("opacity" | "riskPct", _) => json!(1),
        ("fillOpacity", _) => field.into(),
        ("fontSize", _) => json!(8),
        ("text", _) => "".into(),
        ("textAlign", _) if kind == Kind::Text => "left".into(),
        ("textAlign", _) => "center".into(),
        ("textPosition", _) => "above".into(),
        ("textOffsetX" | "textOffsetY", _) => json!(0),
        ("extendBars", _) => json!(15),
        ("profitColor", _) => "#089981".into(),
        ("lossColor", _) => "#f23645".into(),
        ("positionPriceLineColor", _) => "#d1d4dc".into(),
        ("positionPriceLineStyle", _) => "dashed".into(),
        _ => key.starts_with("show").into(),
    })
}

fn plan(drawing: &Drawing, path: &str) -> Option<Value> {
    let key = path.rsplit('/').next().unwrap_or(path);
    if path == "positionSettings/beTarget" {
        return Some(position_levels::default_be_json(drawing));
    }
    if path == "positionSettings/targets" {
        return Some(Value::Array(Vec::new()));
    }
    if path.starts_with("positionSettings/targetLine/") {
        return Some(match key {
            "visible" => true.into(),
            "color" => drawing.word("profitColor").unwrap_or("#089981").into(),
            "width" => json!(0.5),
            "style" => "solid".into(),
            "opacity" => 0.92.into(),
            _ => return None,
        });
    }
    if path.starts_with("positionSettings/stopLine/") {
        return Some(match key {
            "visible" => true.into(),
            "color" => drawing.word("lossColor").unwrap_or("#f23645").into(),
            "width" => json!(0.5),
            "style" => "solid".into(),
            "opacity" => 0.92.into(),
            _ => return None,
        });
    }
    let shown = |flag: &str| match drawing.flag(flag, true) {
        true => "selected",
        false => "off",
    };
    Some(match key {
        "profitOpacity" | "lossOpacity" => {
            let strength = drawing.within("positionFillOpacity", 0.16, 0.0, 1.0);
            strength.into()
        }
        "borderOpacity" => 0.35.into(),
        "fontSize" => json!(8),
        "fillStyle" => "solid".into(),
        "statsVisibility" => shown("showPositionStats").into(),
        "axisLabels" => shown("showPositionPrices").into(),
        "statsFormat" => "full".into(),
        "targetLabel" => "Target".into(),
        "stopLabel" => "Stop".into(),
        "entryLabel" if drawing.word("side") == Some("short") => "Short".into(),
        "entryLabel" => "Long".into(),
        "textColor" => "#ffffff".into(),
        "textPosition" => "center".into(),
        "showTicks" | "showProgressFill" => false.into(),
        "showLevelPrices" | "showLevelPercent" | "showLevelRr" | "showLevelHit" => true.into(),
        _ => true.into(),
    })
}

fn ratios(drawing: &Drawing, key: &str) -> Option<Value> {
    Some(match key {
        "trendColor" => drawing.word("color").unwrap_or("#f0b90b").into(),
        "trendWidth" => json!(0.5),
        "trendStyle" => "dashed".into(),
        "fillOpacity" => 0.08.into(),
        "fillStyle" => "solid".into(),
        "scale" => "linear".into(),
        "valueFormat" => "ratio".into(),
        "labelLayout" => "inline".into(),
        "labelHorizontal" => "outside-left".into(),
        "labelVertical" => "middle".into(),
        "axisLabels" => "off".into(),
        "labelBackgroundColor" => "#131722".into(),
        "fontSize" => json!(8),
        "extendBars" => json!(15),
        "avoidLabelOverlap" => true.into(),
        _ => key.starts_with("show").into(),
    })
}

/// The options of the first tools.
pub(super) fn builtin(drawing: &Drawing, key: &str) -> Option<Value> {
    let kind = drawing.kind();
    let ink = drawing.word("color").unwrap_or("#2962ff");
    let line = |colour: &str, style: &str| json!({ "enabled": false, "color": colour, "width": 0.5, "style": style });
    let paint = |colour: &str, opacity: f64| json!({ "color": colour, "opacity": opacity });
    let newer = matches!(kind, Kind::InfoLine | Kind::TrendAngle);
    let range = matches!(
        kind,
        Kind::DateRange | Kind::PriceRange | Kind::DatePriceRange
    );
    Some(match key {
        "showPriceRange" | "showPercentChange" => (kind != Kind::TrendAngle).into(),
        "showBars" => (kind != Kind::TrendAngle).into(),
        "showDateRange" => (kind == Kind::InfoLine).into(),
        "alwaysShowStats" => newer.into(),
        "showPriceLabel" => (kind == Kind::Horizontal).into(),
        "closePath" | "fill" => (drawing.word("pathKind") == Some("polyline")).into(),
        "showBackground" => (kind != Kind::Forecast).into(),
        "border" if range => line("#2962ff", "solid"),
        "middleLine" => line(ink, "dashed"),
        "labelBackground" => line(ink, "solid"),
        "statsPosition" => "right".into(),
        "statsBackground" => paint("#141823", 0.92),
        "statsTextColor" => paint("#e0e3ea", 1.0),
        "textColor" => paint(ink, 1.0),
        "labelTextColor" => paint("#ffffff", 1.0),
        "targetColor" => paint("#787b86", 1.0),
        "successColor" => paint("#089981", 1.0),
        "failureColor" => paint("#f23645", 1.0),
        "background" => paint("#2962ff", 0.1),
        "upColor" => paint("#089981", 0.2),
        "downColor" => paint("#f23645", 0.2),
        "text" => "".into(),
        "fontSize" => json!(8),
        "textAlign" | "horizontalAnchor" => "center".into(),
        "textPosition" => "top".into(),
        "verticalAlign" => "middle".into(),
        "leftEnd" | "rightEnd" => "normal".into(),
        "extend" => "both".into(),
        "colorBy" => "direction".into(),
        "priceDisplay" => "auto".into(),
        "maxWidth" => json!(200),
        "border" | "showAngle" | "showTimeSpan" | "showPriceChange" | "showPercent"
        | "showLabel" | "showLabels" | "showBorder" => true.into(),
        _ => false.into(),
    })
}
