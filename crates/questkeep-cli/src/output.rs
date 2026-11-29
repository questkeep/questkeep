//! Human-readable output: tables, durations, dates. `--json` bypasses all of it.

use chrono::{DateTime, Local, Utc};
use serde_json::Value;

/// Prints rows under a header, columns padded to their widest cell (the last one is not padded).
pub fn table(header: &[&str], rows: &[Vec<String>]) {
    let columns = header.len();
    let mut widths: Vec<usize> = header.iter().map(|h| h.chars().count()).collect();
    for row in rows {
        for (i, cell) in row.iter().enumerate().take(columns) {
            widths[i] = widths[i].max(cell.chars().count());
        }
    }
    let line = |cells: &[String]| {
        let mut out = String::new();
        for (i, cell) in cells.iter().enumerate().take(columns) {
            if i + 1 == columns {
                out.push_str(cell);
            } else {
                out.push_str(cell);
                out.push_str(&" ".repeat(widths[i] - cell.chars().count() + 2));
            }
        }
        out.trim_end().to_string()
    };
    let header: Vec<String> = header.iter().map(|h| (*h).to_string()).collect();
    println!("{}", line(&header));
    for row in rows {
        println!("{}", line(row));
    }
}

/// `key: value` lines, keys aligned; empty values are left out.
pub fn fields(fields: &[(&str, String)]) {
    let width = fields
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, _)| k.chars().count())
        .max()
        .unwrap_or(0);
    for (key, value) in fields {
        if value.is_empty() {
            continue;
        }
        let pad = " ".repeat(width - key.chars().count());
        let mut lines = value.lines();
        if let Some(first) = lines.next() {
            println!("{key}:{pad} {first}");
        }
        for rest in lines {
            println!("{}  {rest}", " ".repeat(width));
        }
    }
}

/// `5400` → `1h 30m`; under a minute → `0m`.
pub fn duration(seconds: u64) -> String {
    let minutes = seconds / 60;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    match hours {
        0 => format!("{minutes}m"),
        _ => format!("{hours}h {minutes}m"),
    }
}

/// An RFC 3339 time in local time, to the minute; anything else as it is.
pub fn time(value: &Value) -> String {
    let Some(text) = value.as_str() else {
        return String::new();
    };
    DateTime::parse_from_rfc3339(text)
        .map(|t| t.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|_| text.to_string())
}

/// Parses `--start`: RFC 3339, or `YYYY-MM-DD HH:MM` in local time.
pub fn parse_time(text: &str) -> Result<DateTime<Utc>, String> {
    if let Ok(time) = DateTime::parse_from_rfc3339(text) {
        return Ok(time.with_timezone(&Utc));
    }
    for format in ["%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M:%S"] {
        if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(text, format)
            && let Some(local) = naive.and_local_timezone(Local).earliest()
        {
            return Ok(local.with_timezone(&Utc));
        }
    }
    Err(format!(
        "'{text}' is not a time: use 'YYYY-MM-DD HH:MM' (local time) or RFC 3339"
    ))
}

/// Parses `--duration`: `1h30m`, `90m`, `45s`, `2h`, or plain seconds.
pub fn parse_duration(text: &str) -> Result<u64, String> {
    let invalid = || format!("'{text}' is not a duration: use e.g. 1h30m, 90m or 5400");
    let text = text.trim();
    if let Ok(seconds) = text.parse::<u64>() {
        return Ok(seconds);
    }
    let mut total = 0u64;
    let mut number = String::new();
    for c in text.chars().filter(|c| !c.is_whitespace()) {
        if c.is_ascii_digit() {
            number.push(c);
            continue;
        }
        let value: u64 = number.parse().map_err(|_| invalid())?;
        number.clear();
        total += value
            * match c {
                'h' => 3600,
                'm' => 60,
                's' => 1,
                _ => return Err(invalid()),
            };
    }
    if !number.is_empty() {
        return Err(invalid());
    }
    Ok(total)
}

pub fn yes_no(value: &Value) -> String {
    match value.as_bool() {
        Some(true) => "yes".into(),
        Some(false) => "no".into(),
        None => String::new(),
    }
}

pub fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Array(items) => items.iter().map(text).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(duration(5400), "1h 30m");
        assert_eq!(duration(59), "0m");
        assert_eq!(parse_duration("1h30m").unwrap(), 5400);
        assert_eq!(parse_duration("90m").unwrap(), 5400);
        assert_eq!(parse_duration("5400").unwrap(), 5400);
        assert_eq!(parse_duration("1h 5m 3s").unwrap(), 3903);
        assert!(parse_duration("1x").is_err());
        assert!(parse_duration("1h30").is_err());
    }

    #[test]
    fn times() {
        let t = parse_time("2026-11-28T20:00:00Z").unwrap();
        assert_eq!(t.to_rfc3339(), "2026-11-28T20:00:00+00:00");
        assert!(parse_time("2026-11-28 20:00").is_ok());
        assert!(parse_time("yesterday").is_err());
    }
}
