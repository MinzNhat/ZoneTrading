//! How large the whole interface is drawn, chosen on each device.

/// The sizes offered besides Auto, in percent of the system's own scale.
pub const CHOICES: [u16; 4] = [100, 110, 125, 150];

/// Auto draws at this scale on a screen the system leaves at 100%.
const AUTO: f64 = 1.25;

/// The interface size chosen on this device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiScale {
    /// 125% on a screen the system leaves at 100% (most desktop monitors), otherwise the
    /// system's own size: phones and scaled screens already look right.
    #[default]
    Auto,
    /// This percent of the system's scale.
    Percent(u16),
}

impl UiScale {
    /// Reads the word kept on the device; anything unknown is Auto.
    pub fn parse(word: &str) -> Self {
        word.parse::<u16>()
            .ok()
            .filter(|percent| CHOICES.contains(percent))
            .map_or(Self::Auto, Self::Percent)
    }

    /// The word kept on the device.
    pub fn text(self) -> String {
        match self {
            Self::Auto => "auto".to_string(),
            Self::Percent(percent) => percent.to_string(),
        }
    }

    /// The scale to draw at on a screen whose system scale is `native`, or `None` to keep it.
    pub fn factor(self, native: f64) -> Option<f64> {
        let wanted = match self {
            Self::Auto if native < 1.1 => AUTO,
            Self::Auto => return None,
            Self::Percent(percent) => native * f64::from(percent) / 100.0,
        };
        ((wanted - native).abs() > 0.001).then_some(wanted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_enlarges_only_unscaled_screens() {
        assert_eq!(UiScale::Auto.factor(1.0), Some(1.25));
        assert_eq!(UiScale::Auto.factor(1.25), None);
        assert_eq!(UiScale::Auto.factor(3.0), None);
    }

    #[test]
    fn a_percent_follows_the_system() {
        assert_eq!(UiScale::Percent(100).factor(1.0), None);
        assert_eq!(UiScale::Percent(150).factor(1.25), Some(1.875));
        assert_eq!(UiScale::Percent(110).factor(2.0), Some(2.2));
    }

    #[test]
    fn words_round_trip() {
        for scale in [UiScale::Auto, UiScale::Percent(110), UiScale::Percent(150)] {
            assert_eq!(UiScale::parse(&scale.text()), scale);
        }
        assert_eq!(UiScale::parse("137"), UiScale::Auto);
        assert_eq!(UiScale::parse(""), UiScale::Auto);
    }
}
