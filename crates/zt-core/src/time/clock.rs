//! UTC calendar labels without a date dependency.
use crate::market::UtcSeconds;

/// A date and time of the wall clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CivilTime {
    /// Year.
    pub year: i64,
    /// Month, 1 to 12.
    pub month: i64,
    /// Day of the month, 1 to 31.
    pub day: i64,
    /// Hour, 0 to 23.
    pub hour: i64,
    /// Minute, 0 to 59.
    pub minute: i64,
    /// Second, 0 to 59.
    pub second: i64,
}

impl CivilTime {
    /// Gregorian date from days since 1970 (Howard Hinnant's `civil_from_days`).
    pub fn from_utc(time: UtcSeconds) -> Self {
        let (days, rest) = (time.value() / 86_400, time.value() % 86_400);
        let shifted = days + 719_468;
        let era = shifted / 146_097;
        let day_of_era = shifted % 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let month = if shifted_month < 10 {
            shifted_month + 3
        } else {
            shifted_month - 9
        };
        Self {
            year: year_of_era + era * 400 + i64::from(month <= 2),
            month,
            day: day_of_year - (153 * shifted_month + 2) / 5 + 1,
            hour: rest / 3_600,
            minute: rest % 3_600 / 60,
            second: rest % 60,
        }
    }

    /// `25/12 14:30`, `14:30:15` for bars under a minute, `25/12/26` from a day up.
    pub fn label(self, bar_seconds: i64) -> String {
        let (day, month) = (self.day, self.month);
        if bar_seconds >= 86_400 {
            format!("{day:02}/{month:02}/{:02}", self.year % 100)
        } else if bar_seconds < 60 {
            format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
        } else {
            format!("{day:02}/{month:02} {:02}:{:02}", self.hour, self.minute)
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    #[test]
    fn labels_match_known_utc_dates() {
        let label = |time, bar| CivilTime::from_utc(UtcSeconds::new(time).unwrap()).label(bar);
        assert_eq!(label(1_796_083_200, 86_400), "01/12/26");
        assert_eq!(label(951_782_400 + 3_660, 300), "29/02 01:01");
        assert_eq!(label(1_709_164_800, 300), "29/02 00:00");
        assert_eq!(label(1_709_251_199, 1), "23:59:59");
    }
}
