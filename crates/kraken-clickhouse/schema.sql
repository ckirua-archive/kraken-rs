CREATE DATABASE IF NOT EXISTS `kraken_eu`;

CREATE TABLE IF NOT EXISTS `kraken_eu`.`feed_events`
(
    sequence UInt64,
    timestamp_ms UInt64,
    timestamp DateTime64(3, 'UTC'),
    symbol LowCardinality(String),
    event LowCardinality(String),
    payload String
)
ENGINE = MergeTree
PARTITION BY toDate(timestamp)
ORDER BY (symbol, timestamp, sequence)
TTL timestamp + INTERVAL 365 DAY;
CREATE TABLE IF NOT EXISTS `kraken_eu`.`instruments`
(
    symbol_id UInt64,
    market_kind LowCardinality(String),
    symbol String,
    instrument_type String,
    category String,
    base String,
    quote String,
    wsname String,
    tradeable UInt8,
    is_expired UInt8,
    online UInt8,
    observed_at_ms UInt64,
    metadata_json String
)
ENGINE = ReplacingMergeTree(observed_at_ms)
ORDER BY (symbol_id, symbol);
