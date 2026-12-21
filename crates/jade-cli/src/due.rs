//! Parse CLI due-date strings into absolute UTC datetimes or reschedule presets.

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone, Utc};
use jade_core::{
    end_of_day_today, first_monday_next_month, next_hour_rounded, next_monday, push_to_tomorrow,
    DueUpdate, EndOfDay,
};

/// Parse a due value for `tasks add`, using `eod` for `"today"`.
pub fn parse_due_for_create_with_eod(value: &str, eod: EndOfDay) -> anyhow::Result<DateTime<Utc>> {
    let trimmed = value.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "today" => Ok(end_of_day_today(eod)),
        "tomorrow" => Ok(push_to_tomorrow(next_hour_rounded(Utc::now()))),
        "next-monday" | "next_monday" => Ok(next_monday(next_hour_rounded(Utc::now()))),
        "first-monday-next-month" | "first_monday_next_month" => {
            Ok(first_monday_next_month(next_hour_rounded(Utc::now())))
        }
        _ => parse_absolute_datetime(trimmed),
    }
}

/// Parse a due value for `tasks update` (presets relative to the current due).
pub fn parse_due_for_update(value: &str) -> anyhow::Result<DueUpdate> {
    let trimmed = value.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "today" => Ok(DueUpdate::Today),
        "tomorrow" => Ok(DueUpdate::Tomorrow),
        "next-monday" | "next_monday" => Ok(DueUpdate::NextMonday),
        "first-monday-next-month" | "first_monday_next_month" => {
            Ok(DueUpdate::FirstMondayNextMonth)
        }
        _ => Ok(DueUpdate::At(parse_absolute_datetime(trimmed)?)),
    }
}

fn parse_absolute_datetime(value: &str) -> anyhow::Result<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(value) {
        return Ok(dt.with_timezone(&Utc));
    }

    // Local naive forms: YYYY-MM-DDTHH:MM[:SS] or YYYY-MM-DD HH:MM[:SS]
    let normalized = value.replace(' ', "T");
    if let Ok(naive) = NaiveDateTime::parse_from_str(&normalized, "%Y-%m-%dT%H:%M:%S") {
        return local_naive_to_utc(naive);
    }
    if let Ok(naive) = NaiveDateTime::parse_from_str(&normalized, "%Y-%m-%dT%H:%M") {
        return local_naive_to_utc(naive);
    }

    // Date only → local noon
    if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        let naive = date
            .and_hms_opt(12, 0, 0)
            .ok_or_else(|| anyhow::anyhow!("invalid date: {value}"))?;
        return local_naive_to_utc(naive);
    }

    Err(anyhow::anyhow!(
        "invalid due date '{value}'. Use today, tomorrow, next-monday, \
         first-monday-next-month, RFC3339, YYYY-MM-DDTHH:MM, or YYYY-MM-DD"
    ))
}

fn local_naive_to_utc(naive: NaiveDateTime) -> anyhow::Result<DateTime<Utc>> {
    Local
        .from_local_datetime(&naive)
        .single()
        .map(|dt| dt.with_timezone(&Utc))
        .ok_or_else(|| anyhow::anyhow!("ambiguous or invalid local datetime: {naive}"))
}
