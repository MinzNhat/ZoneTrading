//! The English names of the indicators and of what can be set for them.

pub fn name(id: &str) -> Option<&'static str> {
    Some(match id {
        "builtin.bollinger" => "Bollinger Bands",
        _ => return None,
    })
}

pub fn setting(name: &str) -> Option<&'static str> {
    Some(match name {
        "multiplier" => "Multiplier",
        "conversion" => "Conversion line",
        "base" => "Base line",
        "span" => "Leading span B",
        "step" => "Step",
        "maximum" => "Maximum",
        "deviations" => "Deviations",
        "fast" => "Fast period",
        "lineWidth" => "Line width",
        "period" => "Period",
        "inputs" => "Inputs",
        "pineInput" => "Input",
        "showIndicator" => "Show indicator",
        "signal" => "Signal period",
        "slow" => "Slow period",
        "smoothing" => "Smoothing",
        _ => return None,
    })
}
