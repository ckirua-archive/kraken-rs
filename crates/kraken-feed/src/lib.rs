#![forbid(unsafe_code)]

pub mod config;
pub mod metadata;
pub mod normalize;
pub mod core;
pub mod tcp;
pub mod server;
pub mod health;

pub use config::{FeedConfig, ConfigError, DEFAULT_FEED_PORT, DEFAULT_HEALTH_PORT};
pub type FeedError = ConfigError;
pub use metadata::{DiscoveryError, DiscoveryFixtures, DiscoverySnapshot, FixtureTransport, KrakenRestClient, MetadataDiscovery, RestRequest, RestTransport, parse_futures_instruments, parse_spot_asset_pairs};
pub use normalize::{normalize_futures, normalize_json, normalize_spot, NormalizeError};
pub use core::{FeedCore, FeedCoreError, FeedHealth, Readiness};
pub use tcp::*;
pub use server::FeedServer;
pub use health::HealthServer;

use std::sync::Arc;
use tokio::sync::RwLock;

/// Compose both loopback servers. Live mode is deliberately explicit; callers
/// must pass `KRAKEN_FEED_LIVE=true` before any network transport is used.
pub async fn run_live(config: FeedConfig, registry: kraken_types::SymbolRegistry) -> Result<(), std::io::Error> {
    let core = Arc::new(RwLock::new(FeedCore::from_registry(registry).map_err(|e|std::io::Error::other(e.to_string()))?));
    let feed_listener = tokio::net::TcpListener::bind((config.feed_host.as_str(), config.feed_port)).await?;
    let health_listener = tokio::net::TcpListener::bind((config.health_host.as_str(), config.health_port)).await?;
    let feed = FeedServer::new(core.clone()).with_max_frame(config.tcp_max_frame_bytes);
    let health = HealthServer::new(core);
    tokio::try_join!(feed.serve(feed_listener), health.serve(health_listener)).map(|_|())
}
