//! Chart time zones: the cities of the current app with today's daylight saving rules, and fixed
//! offsets. Rules of past years that differ from today's are not kept.
use super::clock::CivilTime;
use crate::market::UtcSeconds;

const DAY: i64 = 86_400;

/// The first `weekday` (0 is Sunday) from `day` of `month` on, at a minute counted from midnight.
struct Change {
    month: i64,
    day: i64,
    weekday: i64,
    /// Local standard time, or UTC.
    minute: i64,
}

/// When clocks go forward and back. South of the equator the end comes first in a year.
struct Saving {
    start: Change,
    end: Change,
    utc: bool,
}

const fn on(month: i64, day: i64, weekday: i64, minute: i64) -> Change {
    Change {
        month,
        day,
        weekday,
        minute,
    }
}

const fn local(start: Change, end: Change) -> Saving {
    Saving {
        start,
        end,
        utc: false,
    }
}

const fn utc(start: Change, end: Change) -> Saving {
    Saving {
        start,
        end,
        utc: true,
    }
}

const US: Saving = local(on(3, 8, 0, 120), on(11, 1, 0, 60));
const EU: Saving = utc(on(3, 25, 0, 60), on(10, 25, 0, 60));
const CHILE: Saving = utc(on(9, 2, 0, 240), on(4, 2, 0, 180));
const LEBANON: Saving = local(on(3, 25, 0, 0), on(10, 25, 0, -60));
const EGYPT: Saving = local(on(4, 24, 5, 0), on(10, 25, 4, 1_380));
const ISRAEL: Saving = local(on(3, 23, 5, 120), on(10, 25, 0, 60));
const AUSTRALIA: Saving = local(on(10, 1, 0, 120), on(4, 1, 0, 120));
const ZEALAND: Saving = utc(on(9, 24, 0, -600), on(4, 1, 0, -600));

type City = (&'static str, &'static str, i64, Option<&'static Saving>);

#[rustfmt::skip]
const CITIES: &[City] = &[
    ("Pacific/Honolulu", "Honolulu", -600, None),
    ("America/Anchorage", "Anchorage", -540, Some(&US)),
    ("America/Juneau", "Juneau", -540, Some(&US)),
    ("America/Los_Angeles", "Los Angeles", -480, Some(&US)),
    ("America/Phoenix", "Phoenix", -420, None),
    ("America/Vancouver", "Vancouver", -480, Some(&US)),
    ("America/Denver", "Denver", -420, Some(&US)),
    ("America/El_Salvador", "San Salvador", -360, None),
    ("America/Mexico_City", "Mexico City", -360, None),
    ("America/Bogota", "Bogota", -300, None),
    ("America/Chicago", "Chicago", -360, Some(&US)),
    ("America/Lima", "Lima", -300, None),
    ("America/Caracas", "Caracas", -240, None),
    ("America/New_York", "New York", -300, Some(&US)),
    ("America/Toronto", "Toronto", -300, Some(&US)),
    ("America/Argentina/Buenos_Aires", "Buenos Aires", -180, None),
    ("America/Halifax", "Halifax", -240, Some(&US)),
    ("America/Santiago", "Santiago", -240, Some(&CHILE)),
    ("America/Sao_Paulo", "Sao Paulo", -180, None),
    ("America/St_Johns", "St. John's", -210, Some(&US)),
    ("Atlantic/Azores", "Azores", -60, Some(&EU)),
    ("Europe/Dublin", "Dublin", 0, Some(&EU)),
    ("Europe/Lisbon", "Lisbon", 0, Some(&EU)),
    ("Europe/London", "London", 0, Some(&EU)),
    ("Atlantic/Reykjavik", "Reykjavik", 0, None),
    ("Europe/Amsterdam", "Amsterdam", 60, Some(&EU)),
    ("Europe/Belgrade", "Belgrade", 60, Some(&EU)),
    ("Europe/Berlin", "Berlin", 60, Some(&EU)),
    ("Europe/Bratislava", "Bratislava", 60, Some(&EU)),
    ("Europe/Brussels", "Brussels", 60, Some(&EU)),
    ("Europe/Budapest", "Budapest", 60, Some(&EU)),
    ("Europe/Copenhagen", "Copenhagen", 60, Some(&EU)),
    ("Africa/Lagos", "Lagos", 60, None),
    ("Europe/Luxembourg", "Luxembourg", 60, Some(&EU)),
    ("Europe/Madrid", "Madrid", 60, Some(&EU)),
    ("Europe/Malta", "Malta", 60, Some(&EU)),
    ("Europe/Oslo", "Oslo", 60, Some(&EU)),
    ("Europe/Paris", "Paris", 60, Some(&EU)),
    ("Europe/Prague", "Prague", 60, Some(&EU)),
    ("Europe/Rome", "Rome", 60, Some(&EU)),
    ("Europe/Stockholm", "Stockholm", 60, Some(&EU)),
    ("Europe/Vienna", "Vienna", 60, Some(&EU)),
    ("Europe/Warsaw", "Warsaw", 60, Some(&EU)),
    ("Europe/Zurich", "Zurich", 60, Some(&EU)),
    ("Europe/Athens", "Athens", 120, Some(&EU)),
    ("Asia/Bahrain", "Bahrain", 180, None),
    ("Asia/Beirut", "Beirut", 120, Some(&LEBANON)),
    ("Europe/Bucharest", "Bucharest", 120, Some(&EU)),
    ("Africa/Cairo", "Cairo", 120, Some(&EGYPT)),
    ("Europe/Helsinki", "Helsinki", 120, Some(&EU)),
    ("Europe/Istanbul", "Istanbul", 180, None),
    ("Asia/Jerusalem", "Jerusalem", 120, Some(&ISRAEL)),
    ("Africa/Johannesburg", "Johannesburg", 120, None),
    ("Asia/Kuwait", "Kuwait", 180, None),
    ("Europe/Moscow", "Moscow", 180, None),
    ("Asia/Qatar", "Qatar", 180, None),
    ("Europe/Riga", "Riga", 120, Some(&EU)),
    ("Asia/Riyadh", "Riyadh", 180, None),
    ("Europe/Sofia", "Sofia", 120, Some(&EU)),
    ("Europe/Tallinn", "Tallinn", 120, Some(&EU)),
    ("Europe/Vilnius", "Vilnius", 120, Some(&EU)),
    ("Asia/Tehran", "Tehran", 210, None),
    ("Asia/Dubai", "Dubai", 240, None),
    ("Asia/Muscat", "Muscat", 240, None),
    ("Asia/Tbilisi", "Tbilisi", 240, None),
    ("Asia/Kabul", "Kabul", 270, None),
    ("Asia/Ashgabat", "Ashgabat", 300, None),
    ("Asia/Karachi", "Karachi", 300, None),
    ("Asia/Tashkent", "Tashkent", 300, None),
    ("Asia/Almaty", "Almaty", 300, None),
    ("Asia/Kolkata", "Kolkata", 330, None),
    ("Asia/Colombo", "Colombo", 330, None),
    ("Asia/Kathmandu", "Kathmandu", 345, None),
    ("Asia/Dhaka", "Dhaka", 360, None),
    ("Asia/Yangon", "Yangon", 390, None),
    ("Asia/Bangkok", "Bangkok", 420, None),
    ("Asia/Ho_Chi_Minh", "Ho Chi Minh City", 420, None),
    ("Asia/Jakarta", "Jakarta", 420, None),
    ("Asia/Chongqing", "Chongqing", 480, None),
    ("Asia/Hong_Kong", "Hong Kong", 480, None),
    ("Asia/Shanghai", "Shanghai", 480, None),
    ("Asia/Singapore", "Singapore", 480, None),
    ("Asia/Taipei", "Taipei", 480, None),
    ("Australia/Perth", "Perth", 480, None),
    ("Asia/Seoul", "Seoul", 540, None),
    ("Asia/Tokyo", "Tokyo", 540, None),
    ("Australia/Adelaide", "Adelaide", 570, Some(&AUSTRALIA)),
    ("Australia/Darwin", "Darwin", 570, None),
    ("Australia/Brisbane", "Brisbane", 600, None),
    ("Australia/Hobart", "Hobart", 600, Some(&AUSTRALIA)),
    ("Australia/Sydney", "Sydney", 600, Some(&AUSTRALIA)),
    ("Pacific/Guadalcanal", "Solomon Islands", 660, None),
    ("Pacific/Norfolk", "Norfolk Island", 660, Some(&AUSTRALIA)),
    ("Pacific/Auckland", "Auckland", 720, Some(&ZEALAND)),
    ("Pacific/Fiji", "Fiji", 720, None),
    ("Pacific/Chatham", "Chatham Islands", 765, Some(&ZEALAND)),
    ("Pacific/Tongatapu", "Tongatapu", 780, None),
    ("Pacific/Apia", "Samoa", 780, None),
    ("Pacific/Kiritimati", "Kiritimati", 840, None),
];

/// Offsets in minutes that are not whole hours.
const PARTS: [i64; 11] = [-570, -210, 210, 270, 330, 345, 390, 525, 570, 630, 765];

/// A time zone the chart can show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneChoice {
    /// What is stored: `UTC`, `UTC+7` or a city such as `Asia/Ho_Chi_Minh`.
    pub id: String,
    /// Name shown for it.
    pub label: String,
}

/// Days from 1970 to a date (Howard Hinnant's `days_from_civil`).
fn days_to(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

impl Saving {
    fn moment(&self, change: &Change, year: i64, standard: i64) -> i64 {
        let from = days_to(year, change.month, change.day);
        // 1970-01-01 was a Thursday.
        let weekday = (from + 4).rem_euclid(7);
        let day = from + (change.weekday - weekday).rem_euclid(7);
        let shift = if self.utc { 0 } else { standard };
        day * DAY + (change.minute - shift) * 60
    }

    fn applies(&self, time: i64, standard: i64) -> bool {
        let Some(here) = UtcSeconds::new(time + standard * 60) else {
            return false;
        };
        let year = CivilTime::from_utc(here).year;
        let start = self.moment(&self.start, year, standard);
        let end = self.moment(&self.end, year, standard);
        if start < end {
            (start..end).contains(&time)
        } else {
            time >= start || time < end
        }
    }
}

fn fixed(id: &str) -> Option<i64> {
    let rest = id.strip_prefix("UTC")?;
    if rest.is_empty() {
        return Some(0);
    }
    let (sign, rest) = match rest.split_at_checked(1)? {
        ("+", rest) => (1, rest),
        ("-", rest) => (-1, rest),
        _ => return None,
    };
    let (hours, minutes) = rest.split_once(':').unwrap_or((rest, "0"));
    let minutes = hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?;
    (minutes <= 840).then_some(sign * minutes)
}

/// Minutes ahead of UTC at that moment; `None` for an unknown zone.
pub fn offset(id: &str, time: i64) -> Option<i64> {
    fixed(id).or_else(|| {
        let (_, _, standard, saving) = CITIES.iter().find(|city| city.0 == id)?;
        let summer = saving.is_some_and(|saving| saving.applies(time, *standard));
        Some(standard + if summer { 60 } else { 0 })
    })
}

/// `UTC`, `UTC+7`, `UTC-3:30`.
pub fn offset_label(minutes: i64) -> String {
    if minutes == 0 {
        return "UTC".into();
    }
    let sign = if minutes < 0 { '-' } else { '+' };
    let (hours, rest) = (minutes.abs() / 60, minutes.abs() % 60);
    if rest == 0 {
        format!("UTC{sign}{hours}")
    } else {
        format!("UTC{sign}{hours}:{rest:02}")
    }
}

/// Cities from west to east with their offset now.
pub fn cities(now: i64) -> Vec<ZoneChoice> {
    let mut rows: Vec<(i64, &str, &str)> = CITIES
        .iter()
        .map(|(id, name, ..)| (offset(id, now).unwrap_or_default(), *name, *id))
        .collect();
    rows.sort();
    rows.into_iter()
        .map(|(minutes, name, id)| ZoneChoice {
            id: id.into(),
            label: format!("({}) {name}", offset_label(minutes)),
        })
        .collect()
}

/// The UTC choice.
pub fn utc_choice() -> Option<ZoneChoice> {
    Some(ZoneChoice {
        id: "UTC".into(),
        label: "UTC".into(),
    })
}

/// Every fixed offset from UTC, by the hour and the usual half and quarter hours.
pub fn fixed_offsets() -> Vec<ZoneChoice> {
    let mut all: Vec<i64> = (-12..=14).map(|hour| hour * 60).chain(PARTS).collect();
    all.sort_unstable();
    all.into_iter()
        .filter(|minutes| *minutes != 0)
        .map(|minutes| ZoneChoice {
            id: offset_label(minutes),
            label: offset_label(minutes),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i64, month: i64, day: i64, minute: i64) -> i64 {
        days_to(year, month, day) * DAY + minute * 60
    }

    #[test]
    fn clocks_change_at_the_right_minute() {
        let cases = [
            ("America/New_York", at(2026, 3, 8, 7 * 60), -300, -240),
            ("America/New_York", at(2026, 11, 1, 6 * 60), -240, -300),
            ("Europe/London", at(2026, 3, 29, 60), 0, 60),
            ("Europe/Berlin", at(2026, 10, 25, 60), 120, 60),
            ("Australia/Sydney", at(2026, 4, 4, 16 * 60), 660, 600),
            ("Australia/Sydney", at(2026, 10, 3, 16 * 60), 600, 660),
            ("Pacific/Auckland", at(2026, 9, 26, 14 * 60), 720, 780),
            ("Pacific/Chatham", at(2026, 4, 4, 14 * 60), 825, 765),
        ];
        for (zone, moment, before, after) in cases {
            assert_eq!(offset(zone, moment - 1), Some(before), "{zone} before");
            assert_eq!(offset(zone, moment), Some(after), "{zone} after");
        }
    }

    #[test]
    fn fixed_offsets_and_unknown_zones() {
        assert_eq!(offset("UTC", 0), Some(0));
        assert_eq!(offset("UTC-3:30", 0), Some(-210));
        assert_eq!(offset("Asia/Ho_Chi_Minh", 0), Some(420));
        assert_eq!(offset("Mars/Base", 0), None);
        assert_eq!(offset("UTC+99", 0), None);
        assert_eq!(offset_label(345), "UTC+5:45");
        for choice in fixed_offsets().into_iter().chain(cities(0)) {
            assert!(offset(&choice.id, 0).is_some(), "{}", choice.id);
        }
    }
}
