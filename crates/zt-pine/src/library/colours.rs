//! `color.*` and the colours scripts write as text.
use crate::run::eval::{Args, Value};

pub(super) fn named_colour(name: &str) -> Option<u32> {
    let rgb = match name {
        "red" => 0xF23645,
        "green" => 0x089981,
        "blue" => 0x2962FF,
        "orange" => 0xFF9800,
        "purple" => 0x9C27B0,
        "yellow" => 0xFFEB3B,
        "white" => 0xFFFFFF,
        "black" => 0x363A45,
        "gray" => 0x787B86,
        "silver" => 0xB2B5BE,
        "lime" => 0x00E676,
        "teal" => 0x00897B,
        "aqua" => 0x00BCD4,
        "navy" => 0x311B92,
        "maroon" => 0x880E4F,
        "olive" => 0x808000,
        "fuchsia" => 0xE040FB,
        _ => return None,
    };
    Some((rgb << 8) | 0xff)
}

pub fn colour_text(c: u32) -> String {
    if c & 0xff == 0xff {
        format!("#{:06x}", c >> 8)
    } else {
        format!("#{c:08x}")
    }
}

pub fn read_colour_text(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    match hex.len() {
        6 => u32::from_str_radix(hex, 16).ok().map(|v| (v << 8) | 0xff),
        8 => u32::from_str_radix(hex, 16).ok(),
        _ => None,
    }
}

pub(super) fn colour_call(name: &str, args: &Args) -> Option<Value> {
    let alpha = |transp: f64| -> u32 {
        let t = if transp.is_nan() {
            0.0
        } else {
            transp.clamp(0.0, 100.0)
        };
        (255.0 * (1.0 - t / 100.0)).round() as u32
    };
    Some(match name {
        "new" => match args.colour(0, "color") {
            Some(c) => Value::Colour((c & 0xffff_ff00) | alpha(args.num(1, "transp"))),
            None => Value::Na,
        },
        "rgb" => {
            let part = |at, key| args.num(at, key).clamp(0.0, 255.0) as u32;
            let (r, g, b) = (part(0, "red"), part(1, "green"), part(2, "blue"));
            Value::Colour((r << 24) | (g << 16) | (b << 8) | alpha(args.num_or(3, "transp", 0.0)))
        }
        "r" | "g" | "b" | "t" => {
            let c = args.colour(0, "color")?;
            Value::Num(match name {
                "r" => (c >> 24) as f64,
                "g" => ((c >> 16) & 0xff) as f64,
                "b" => ((c >> 8) & 0xff) as f64,
                _ => 100.0 * (1.0 - (c & 0xff) as f64 / 255.0),
            })
        }
        "from_gradient" => {
            let value = args.num(0, "value");
            let (low, high) = (args.num(1, "bottom_value"), args.num(2, "top_value"));
            let (a, b) = (
                args.colour(3, "bottom_color")?,
                args.colour(4, "top_color")?,
            );
            let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
            let t = if t.is_nan() { 0.0 } else { t };
            let part = |shift: u32| {
                let (x, y) = (((a >> shift) & 0xff) as f64, ((b >> shift) & 0xff) as f64);
                ((x + (y - x) * t).round() as u32) << shift
            };
            Value::Colour(part(24) | part(16) | part(8) | part(0))
        }
        _ => return None,
    })
}
