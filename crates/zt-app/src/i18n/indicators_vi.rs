//! The Vietnamese names of the indicators and of what can be set for them.

pub fn name(id: &str) -> Option<&'static str> {
    Some(match id {
        "builtin.bollinger" => "Dải Bollinger",
        "builtin.keltner" => "Kênh Keltner",
        "builtin.donchian" => "Kênh Donchian",
        "builtin.ichimoku" => "Mây Ichimoku",
        "builtin.mfi" => "Chỉ số dòng tiền (MFI)",
        "builtin.obv" => "Khối lượng cân bằng (OBV)",
        "builtin.roc" => "Tốc độ thay đổi (ROC)",
        "builtin.momentum" => "Động lượng",
        _ => return None,
    })
}

pub fn setting(name: &str) -> Option<&'static str> {
    Some(match name {
        "multiplier" => "Hệ số",
        "conversion" => "Đường chuyển đổi",
        "base" => "Đường cơ sở",
        "span" => "Dải dẫn B",
        "step" => "Bước",
        "maximum" => "Tối đa",
        "deviations" => "Độ lệch chuẩn",
        "fast" => "Chu kỳ nhanh",
        "lineWidth" => "Độ dày nét",
        "period" => "Chu kỳ",
        "inputs" => "Đầu vào",
        "pineInput" => "Đầu vào",
        "showIndicator" => "Hiển thị chỉ báo",
        "signal" => "Chu kỳ tín hiệu",
        "slow" => "Chu kỳ chậm",
        "smoothing" => "Làm mượt",
        _ => return None,
    })
}
