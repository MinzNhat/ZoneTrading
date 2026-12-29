//! ICT engine state projection into `IctScene` lines and boxes.

use super::{time::volume_label, Engine, IctBox, IctLine, IctScene, State};

impl<'a> Engine<'a> {
    pub(super) fn scene(&self, state: &mut State, last: usize) -> IctScene {
        let mut lines: Vec<IctLine> = Vec::new();
        lines.extend(state.swing.iter().flatten().map(|one| one.line.clone()));
        lines.extend(state.equal.iter().cloned());
        lines.extend(state.htf.iter().map(|one| one.1.line.clone()));
        lines.extend(state.midnight.iter().cloned());
        lines.extend(state.nwog.iter().map(|one| one.0.clone()));
        lines.extend(state.smt.iter().cloned());
        let mut boxes = Vec::new();
        for session in &state.sessions {
            let ends = [&session.high, &session.low];
            lines.extend(ends.into_iter().flatten().map(|one| one.line.clone()));
            boxes.extend(session.boxes.iter().cloned());
        }
        let mut counts = [0.0, 0.0];
        let right = last as f64 + self.n("imbExtendBars");
        for zone in state.zones.iter().rev() {
            let bull = zone.dir == 1;
            let shown = if zone.kind == 0 {
                self.b("showFvg")
            } else {
                self.b("showIfvg")
            };
            let most = self.n(if bull {
                "maxBullFvgCount"
            } else {
                "maxBearFvgCount"
            });
            let count = &mut counts[usize::from(!bull)];
            if !shown || *count >= most {
                continue;
            }
            *count += 1.0;
            let colour = self.s(match (zone.kind, bull) {
                (0, true) => "bullFvgColor",
                (0, false) => "bearFvgColor",
                (_, true) => "bullIfvgColor",
                (_, false) => "bearIfvgColor",
            });
            let mut text = self.s(if zone.kind == 0 {
                "fvgText"
            } else {
                "ifvgText"
            });
            let volume = if self.s("fvgVolTextMode") == "Total Volume" {
                zone.total
            } else {
                zone.poc
            };
            if self.b("fvgShowVolAsText") {
                text = if volume > 0.0 {
                    volume_label(volume)
                } else if text.is_empty() {
                    (if zone.kind == 0 { "FVG" } else { "IFVG" }).into()
                } else {
                    text
                };
            }
            if !text.is_empty() {
                text += &" ".repeat(self.n("fvgTextRightSpaces").max(0.0) as usize);
            }
            let id = format!("zone:{}", zone.created);
            let kind = if zone.kind == 0 { "fvg" } else { "ifvg" };
            let style_key = format!("{kind}{}", if bull { "Bull" } else { "Bear" });
            if let Some(invert) = zone.invert {
                boxes.push(IctBox {
                    id: format!("{id}:old"),
                    style_key: Some(format!("fvg{}", if bull { "Bear" } else { "Bull" })),
                    x1: zone.left as f64,
                    x2: invert as f64,
                    top: zone.top,
                    bottom: zone.bottom,
                    color: zone.prior_color.clone().unwrap_or(colour.clone()),
                    text: String::new(),
                    text_color: String::new(),
                    text_size: String::new(),
                });
            }
            let left = zone.left as f64;
            boxes.push(IctBox {
                id: id.clone(),
                style_key: Some(style_key.clone()),
                x1: zone.invert.unwrap_or(zone.left) as f64,
                x2: right,
                top: zone.top,
                bottom: zone.bottom,
                color: colour.clone(),
                text,
                text_color: self.s("imbTextColor"),
                text_size: self.s("imbTextSizeOpt"),
            });
            let plain = |id: String, y: f64, color: String, style: &str| IctLine {
                id,
                style_key: Some(style_key.clone()),
                x1: left,
                x2: right,
                y1: y,
                y2: y,
                color,
                width: 1.0,
                style: style.into(),
                text: String::new(),
                text_color: String::new(),
                text_size: String::new(),
                offset: 0.0,
                text_x: None,
                text_y: None,
                text_back: None,
            };
            if self.b("showMidline") {
                let middle = (zone.top + zone.bottom) / 2.0;
                lines.push(plain(
                    format!("{id}:mid"),
                    middle,
                    self.s("midlineColor"),
                    "dashed",
                ));
            }
            let most = zone.poc;
            let tall = (zone.top - zone.bottom) / zone.profile.len() as f64;
            let profiled = self.b("enableFvgVp");
            if profiled {
                let opacity = (self.n("vpOpacity").clamp(0.0, 100.0) / 100.0 * 255.0).round();
                let faint = format!("{}{:02x}", &colour[..colour.len().min(7)], opacity as u8);
                for (k, volume) in zone.profile.iter().enumerate() {
                    if most <= 0.0 || *volume <= 0.0 {
                        continue;
                    }
                    let wide = ((right - left) * 0.4).max(1.0);
                    boxes.push(IctBox {
                        id: format!("{id}:vp:{k}"),
                        style_key: None,
                        x1: left,
                        x2: left + (volume / most * wide).round(),
                        top: zone.bottom + tall * (k + 1) as f64,
                        bottom: zone.bottom + tall * k as f64,
                        color: faint.clone(),
                        text: String::new(),
                        text_color: String::new(),
                        text_size: String::new(),
                    });
                }
            }
            if self.b("showPocLine") && profiled && most > 0.0 {
                let row = zone
                    .profile
                    .iter()
                    .position(|one| *one == most)
                    .unwrap_or(0);
                let y = zone.bottom + (row as f64 + 0.5) * tall;
                let solid = colour[..colour.len().min(7)].to_string();
                let mut line = plain(format!("{id}:poc"), y, solid.clone(), "dotted");
                line.text = format!(" {} ", volume_label(most));
                line.text_color = "#ffffff".into();
                line.text_back = Some(solid);
                line.text_size = "tiny".into();
                line.text_x = Some(right + self.n("vpLblExtendBars"));
                lines.push(line);
            }
        }
        let skip = lines.len().saturating_sub(500);
        let emas = (0..4)
            .map(|k| {
                let colour = self.s(&format!("colEMA{}", k + 1));
                (colour, std::mem::take(&mut state.ema_points[k]))
            })
            .collect();
        IctScene {
            lines: lines.split_off(skip),
            boxes,
            emas,
        }
    }
}
