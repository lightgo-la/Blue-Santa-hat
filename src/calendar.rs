use crate::models::{Holiday, RepeatFrequency};
use chrono::{Datelike, Duration, NaiveDate};

pub const TARGET_YEAR: i32 = 2027;
pub const HACKMAS_YEAR: i32 = 2026;

pub fn min_planner_date() -> NaiveDate {
    NaiveDate::from_ymd_opt(HACKMAS_YEAR, 12, 1).unwrap()
}

pub fn max_planner_date() -> NaiveDate {
    NaiveDate::from_ymd_opt(TARGET_YEAR, 12, 31).unwrap()
}

pub fn is_valid_planner_date(d: NaiveDate) -> bool {
    d >= min_planner_date() && d <= max_planner_date()
}

pub fn clamp_planner_date(d: NaiveDate) -> NaiveDate {
    d.clamp(min_planner_date(), max_planner_date())
}

pub struct MonthMeta {
    pub year: i32,
    pub month: u32,
    pub first_weekday: u32,
    pub days_in_month: u32,
}

pub fn get_month_meta(year: i32, month: u32) -> Option<MonthMeta> {
    if !(1..=12).contains(&month) {
        return None;
    }

    let first_day = NaiveDate::from_ymd_opt(year, month, 1)?;
    let first_weekday = first_day.weekday().num_days_from_sunday();

    let next_month_first = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)?
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)?
    };
    let days_in_month = (next_month_first - first_day).num_days() as u32;

    Some(MonthMeta {
        year,
        month,
        first_weekday,
        days_in_month,
    })
}

/// Generate date list for recurring plans (weekly/biweekly/monthly, up to 24 occurrences through Dec 2027)
pub fn expand_recurrence_dates(
    start: NaiveDate,
    repeat: &RepeatFrequency,
    count: Option<u32>,
) -> Vec<NaiveDate> {
    if *repeat == RepeatFrequency::None {
        return vec![start];
    }

    let limit = count.unwrap_or(match repeat {
        RepeatFrequency::Weekly => 4,
        RepeatFrequency::Biweekly => 4,
        RepeatFrequency::Monthly => 12,
        RepeatFrequency::None => 1,
    })
    .clamp(1, 24);

    let max_date = max_planner_date();
    let mut dates = Vec::with_capacity(limit as usize);

    for i in 0..limit {
        let next = match repeat {
            RepeatFrequency::None => Some(start),
            RepeatFrequency::Weekly => Some(start + Duration::days(7 * i as i64)),
            RepeatFrequency::Biweekly => Some(start + Duration::days(14 * i as i64)),
            RepeatFrequency::Monthly => {
                let total_months = (start.year() * 12 + (start.month() as i32 - 1)) + i as i32;
                let y = total_months.div_euclid(12);
                let m = (total_months.rem_euclid(12) + 1) as u32;
                get_month_meta(y, m).and_then(|meta| {
                    let day = start.day().min(meta.days_in_month);
                    NaiveDate::from_ymd_opt(y, m, day)
                })
            }
        };

        if let Some(d) = next {
            if d <= max_date {
                dates.push(d);
            }
        }
    }

    if dates.is_empty() {
        dates.push(start);
    }
    dates
}

/// List of 2027 South Korean public holidays and substitute holidays
pub fn korean_holidays_2027() -> Vec<Holiday> {
    let raw: &[(u32, u32, &str, bool)] = &[
        (1, 1, "New Year's Day", false),
        (2, 6, "Lunar New Year Holiday", false),
        (2, 7, "Lunar New Year", false),
        (2, 8, "Lunar New Year Holiday", false),
        (2, 9, "Lunar New Year (Substitute)", true),
        (3, 1, "Independence Movement Day", false),
        (5, 5, "Children's Day", false),
        (5, 13, "Buddha's Birthday", false),
        (6, 6, "Memorial Day", false),
        (8, 15, "Liberation Day", false),
        (8, 16, "Liberation Day (Substitute)", true),
        (9, 14, "Chuseok Holiday", false),
        (9, 15, "Chuseok", false),
        (9, 16, "Chuseok Holiday", false),
        (10, 3, "National Foundation Day", false),
        (10, 4, "National Foundation Day (Substitute)", true),
        (10, 9, "Hangul Day", false),
        (10, 11, "Hangul Day (Substitute)", true),
        (12, 25, "Christmas Day", false),
        (12, 27, "Christmas Day (Substitute)", true),
    ];

    raw.iter()
        .filter_map(|&(m, d, name, is_substitute)| {
            NaiveDate::from_ymd_opt(TARGET_YEAR, m, d).map(|date| Holiday {
                date,
                name: name.to_string(),
                is_substitute,
            })
        })
        .collect()
}

pub fn holidays_for_month(month: u32) -> Vec<Holiday> {
    korean_holidays_2027()
        .into_iter()
        .filter(|h| h.date.month() == month)
        .collect()
}

pub fn holidays_for_year_month(year: i32, month: u32) -> Vec<Holiday> {
    if year == HACKMAS_YEAR && month == 12 {
        return vec![Holiday {
            date: NaiveDate::from_ymd_opt(HACKMAS_YEAR, 12, 25).unwrap(),
            name: "Christmas Day".to_string(),
            is_substitute: false,
        }];
    }
    if year == TARGET_YEAR {
        return holidays_for_month(month);
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_2027_january_and_february_meta() {
        let jan = get_month_meta(2027, 1).unwrap();
        assert_eq!(jan.first_weekday, 5); // 2027-01-01 is Friday
        assert_eq!(jan.days_in_month, 31);

        let feb = get_month_meta(2027, 2).unwrap();
        assert_eq!(feb.days_in_month, 28); // 2027 is not a leap year
    }

    #[test]
    fn test_2027_holidays_exist() {
        let feb_holidays = holidays_for_month(2);
        assert_eq!(feb_holidays.len(), 4);
        assert_eq!(feb_holidays[1].name, "Lunar New Year");
        let dec26 = holidays_for_year_month(2026, 12);
        assert_eq!(dec26.len(), 1);
    }

    #[test]
    fn test_expand_recurrence_clamps_month_end() {
        let jan31 = NaiveDate::from_ymd_opt(2027, 1, 31).unwrap();
        let monthly = expand_recurrence_dates(jan31, &RepeatFrequency::Monthly, Some(3));
        assert_eq!(
            monthly,
            vec![
                NaiveDate::from_ymd_opt(2027, 1, 31).unwrap(),
                NaiveDate::from_ymd_opt(2027, 2, 28).unwrap(),
                NaiveDate::from_ymd_opt(2027, 3, 31).unwrap(),
            ]
        );
    }
}
