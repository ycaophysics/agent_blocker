use chrono::{DateTime, Datelike, Local, NaiveDate};

use crate::model::Recurrence;

pub fn period_key(recurrence: Recurrence, now: DateTime<Local>) -> Option<String> {
    let date = now.date_naive();
    match recurrence {
        Recurrence::None => None,
        Recurrence::Weekday => {
            if is_weekday(date) {
                Some(format!("weekday:{date}"))
            } else {
                None
            }
        }
        Recurrence::Morning => Some(format!("morning:{date}")),
    }
}

pub fn is_weekday(date: NaiveDate) -> bool {
    !matches!(date.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn weekday_skips_sunday() {
        let sunday = Local.with_ymd_and_hms(2026, 8, 16, 9, 0, 0).unwrap();
        assert!(period_key(Recurrence::Weekday, sunday).is_none());
        let monday = Local.with_ymd_and_hms(2026, 8, 17, 9, 0, 0).unwrap();
        assert_eq!(
            period_key(Recurrence::Weekday, monday).as_deref(),
            Some("weekday:2026-08-17")
        );
    }
}
