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
