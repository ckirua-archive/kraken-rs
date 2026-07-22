#![forbid(unsafe_code)]

use kraken_journal::JournalRecord;
use kraken_types::FeedEvent;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DEFAULT_DATABASE: &str = "kraken_eu";
pub const DEFAULT_TABLE: &str = "feed_events";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClickHouseConfig {
    pub endpoint: String,
    pub database: String,
    pub table: String,
}

impl ClickHouseConfig {
    pub fn new(
        endpoint: impl Into<String>,
        database: impl Into<String>,
        table: impl Into<String>,
    ) -> Self {
        Self {
            endpoint: endpoint.into().trim_end_matches('/').to_owned(),
            database: database.into(),
            table: table.into(),
        }
    }

    pub fn kraken_eu(endpoint: impl Into<String>) -> Self {
        Self::new(endpoint, DEFAULT_DATABASE, DEFAULT_TABLE)
    }

    /// Build a URL with all query components percent-encoded.  This keeps a
    /// table/database name from changing the INSERT query.
    pub fn insert_url(&self) -> String {
        let query = format!("INSERT INTO {} FORMAT JSONEachRow", quote_identifier(&self.table));
        format!(
            "{}/?database={}&query={}",
            self.endpoint,
            percent_encode(&self.database),
            percent_encode(&query)
        )
    }
}

#[derive(Debug, Error)]
pub enum ClickHouseError {
    #[error("ClickHouse JSONEachRow encoding failed: {0}")]
    Encode(#[from] serde_json::Error),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectionRow {
    pub table: &'static str,
    pub row: String,
}

#[derive(Debug, Serialize)]
struct FeedEventRow<'a> {
    sequence: u64,
    timestamp_ms: u64,
    /// ISO-8601 UTC is accepted by ClickHouse DateTime64 JSONEachRow input.
    timestamp: String,
    symbol: &'a str,
    event: &'static str,
    /// Keep the normalized event as JSON text so new event fields remain
    /// forwards-compatible without changing the table schema.
    payload: String,
}

/// Project one journal record into the stable `feed_events` JSONEachRow shape.
pub fn project_event(record: &JournalRecord) -> Result<ProjectionRow, ClickHouseError> {
    let event = &record.event;
    let event_name = match event {
        FeedEvent::Trade { .. } => "trade",
        FeedEvent::Book { .. } => "book",
        FeedEvent::SymbolsSnapshot { .. } => "symbols_snapshot",
        FeedEvent::SymbolsDiff { .. } => "symbols_diff",
        FeedEvent::Trades(_) => "trades",
        FeedEvent::BookUpdate(_) => "book_update",
        FeedEvent::WsStatus(_) => "ws_status",
        FeedEvent::Heartbeat(_) => "heartbeat",
    };
    let payload = serde_json::to_string(event)?;
    let row = FeedEventRow {
        sequence: record.sequence,
        timestamp_ms: event.timestamp_ms(),
        timestamp: timestamp_rfc3339(event.timestamp_ms()),
        symbol: event.symbol(),
        event: event_name,
        payload,
    };
    Ok(ProjectionRow {
        table: DEFAULT_TABLE,
        row: serde_json::to_string(&row)?,
    })
}

/// Encodes one journal record as one newline-terminated JSONEachRow line.
pub fn encode_json_each_row(record: &JournalRecord) -> Result<String, ClickHouseError> {
    Ok(project_event(record)?.row + "\n")
}

/// Encodes multiple records without adding an extra blank line.
pub fn encode_json_each_rows(records: &[JournalRecord]) -> Result<String, ClickHouseError> {
    let mut output = String::new();
    for record in records {
        output.push_str(&encode_json_each_row(record)?);
    }
    Ok(output)
}

fn quote_identifier(value: &str) -> String {
    format!("`{}`", value.replace('`', "``"))
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push('%');
            encoded.push(char::from(b"0123456789ABCDEF"[(byte >> 4) as usize]));
            encoded.push(char::from(b"0123456789ABCDEF"[(byte & 0x0f) as usize]));
        }
    }
    encoded
}

/// Format Unix milliseconds as a deterministic RFC-3339 UTC timestamp.
fn timestamp_rfc3339(timestamp_ms: u64) -> String {
    let seconds = timestamp_ms / 1_000;
    let millis = timestamp_ms % 1_000;
    let days = seconds / 86_400;
    let day_seconds = seconds % 86_400;
    let (year, month, day) = civil_from_days(days as i64);
    let hour = day_seconds / 3_600;
    let minute = (day_seconds % 3_600) / 60;
    let second = day_seconds % 60;
    format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z"
    )
}

// Howard Hinnant's proleptic-Gregorian conversion, with Unix epoch day 0.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kraken_types::FeedEvent;

    fn trade() -> JournalRecord {
        JournalRecord::new(
            42,
            FeedEvent::Trade {
                symbol: "PF_XBTUSD\"\\\n".to_owned(),
                price: 100.25,
                quantity: 2.0,
                timestamp_ms: 1_700_000_000_123,
            },
        )
    }

    #[test]
    fn projection_is_one_safe_json_line() {
        let line = encode_json_each_row(&trade()).unwrap();
        assert!(line.ends_with('\n'));
        let value: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["sequence"], 42);
        assert_eq!(value["event"], "trade");
        assert_eq!(value["symbol"], "PF_XBTUSD\"\\\n");
        assert_eq!(value["timestamp"], "2023-11-14T22:13:20.123Z");
        assert!(value["payload"].as_str().unwrap().contains("\\\""));
    }

    #[test]
    fn config_uses_explicit_database_and_escapes_query() {
        let config = ClickHouseConfig::kraken_eu("http://127.0.0.1:8123/");
        assert_eq!(config.database, DEFAULT_DATABASE);
        let url = config.insert_url();
        assert!(url.starts_with("http://127.0.0.1:8123/?database=kraken_eu&query="));
        assert!(url.contains("INSERT%20INTO%20%60feed_events%60%20FORMAT%20JSONEachRow"));
    }

    #[test]
    fn schema_has_kraken_database_and_stable_order() {
        let schema = include_str!("../schema.sql");
        assert!(schema.contains("CREATE DATABASE IF NOT EXISTS `kraken_eu`"));
        assert!(schema.contains("timestamp DateTime64(3, 'UTC')"));
        assert!(schema.contains("symbol LowCardinality(String)"));
        assert!(schema.contains("event LowCardinality(String)"));
        assert!(schema.contains("ORDER BY (symbol, timestamp, sequence)"));
    }
}
