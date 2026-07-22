#![forbid(unsafe_code)]

pub mod config;
pub mod metadata;
pub mod normalize;
pub mod core;
pub mod tcp;
pub mod server;
pub mod health;

pub use config::{ConfigError, FeedConfig, DEFAULT_FEED_PORT, DEFAULT_HEALTH_PORT};
pub use metadata::{parse_futures_instruments, parse_spot_asset_pairs, DiscoveryError, DiscoveryFixtures, DiscoverySnapshot, FixtureTransport, KrakenRestClient, MetadataDiscovery, RestRequest, RestTransport};
pub use normalize::{normalize_futures, normalize_futures_update, normalize_json, normalize_spot, NormalizeError};
pub use core::{FeedCore, FeedCoreError, FeedHealth, Readiness};
pub use tcp::*;
pub use server::FeedServer;
pub use health::HealthServer;
use kraken_feed_ws::{FuturesUpdate, FuturesWsConfig, FuturesWsSession};
use kraken_types::{FeedChannel, SubscriptionKey, SymbolRegistry};
use std::sync::{Arc, Mutex};
use tokio::{sync::{watch, RwLock}};

/// Compose loopback servers with the futures websocket ingestion task. Live mode
/// is deliberately explicit; callers must pass `KRAKEN_FEED_LIVE=true` before
/// any network transport is used.
pub async fn run_live(config: FeedConfig, registry: SymbolRegistry) -> Result<(), std::io::Error> {
    let registry = futures_runtime_registry(registry, config.futures_max_instruments)?;
    let core = Arc::new(RwLock::new(FeedCore::from_registry(registry.clone()).map_err(|e| std::io::Error::other(e.to_string()))?));
    let feed_listener = tokio::net::TcpListener::bind((config.feed_host.as_str(), config.feed_port)).await?;
    let health_listener = tokio::net::TcpListener::bind((config.health_host.as_str(), config.health_port)).await?;
    let feed = FeedServer::new(core.clone()).with_max_frame(config.tcp_max_frame_bytes);
    let health = HealthServer::new(core.clone());
    let ws_config = FuturesWsConfig::new(config.futures_ws_url.clone()).map_err(|e| std::io::Error::other(e.to_string()))?;
    let mut ws_session = FuturesWsSession::new(ws_config).map_err(|e| std::io::Error::other(e.to_string()))?;
    let desired = core.read().await.desired_subscriptions().clone();
    ws_session.set_desired(desired);

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let mut ws_task = tokio::spawn(run_futures_ingestion(ws_session, core, feed.clone(), shutdown_rx, shutdown_tx.clone()));
    let mut feed_task = tokio::spawn(feed.serve(feed_listener));
    let mut health_task = tokio::spawn(health.serve(health_listener));

    let outcome = tokio::select! {
        result = &mut ws_task => join_result("futures websocket", result),
        result = &mut feed_task => join_result("feed TCP server", result),
        result = &mut health_task => join_result("health server", result),
    };
    let _ = shutdown_tx.send(true);
    ws_task.abort();
    feed_task.abort();
    health_task.abort();
    let _ = ws_task.await;
    let _ = feed_task.await;
    let _ = health_task.await;
    outcome
}
fn futures_runtime_registry(registry: SymbolRegistry, max: Option<usize>) -> Result<SymbolRegistry, std::io::Error> {
    let symbols = registry.snapshot().symbols.into_iter()
        .filter(|symbol| symbol.key.is_future())
        .take(max.unwrap_or(usize::MAX))
        .collect::<Vec<_>>();
    SymbolRegistry::new(symbols).map_err(|error| std::io::Error::other(error.to_string()))
}


fn join_result<T>(name: &str, result: Result<Result<T, std::io::Error>, tokio::task::JoinError>) -> Result<(), std::io::Error> {
    match result {
        Ok(Ok(_)) => Err(std::io::Error::other(format!("{name} stopped unexpectedly"))),
        Ok(Err(error)) => Err(std::io::Error::other(format!("{name} failed: {error}"))),
        Err(error) => Err(std::io::Error::other(format!("{name} task failed: {error}"))),
    }
}

async fn run_futures_ingestion(
    session: FuturesWsSession,
    core: Arc<RwLock<FeedCore>>,
    feed: FeedServer,
    shutdown: watch::Receiver<bool>,
    shutdown_tx: watch::Sender<bool>,
) -> Result<(), std::io::Error> {
    let adapter_error = Arc::new(Mutex::new(None::<String>));
    let callback_error = adapter_error.clone();
    let callback_core = core.clone();
    let callback_feed = feed.clone();
    let callback_shutdown = shutdown_tx.clone();
    let result = session.run(shutdown.clone(), move |update| {
        let callback_error = callback_error.clone();
        let callback_core = callback_core.clone();
        let callback_feed = callback_feed.clone();
        let callback_shutdown = callback_shutdown.clone();
        async move {
            if let FuturesUpdate::Subscription(ack) = &update {
                if ack.event == "error" {
                    let reason = ack.message.clone().unwrap_or_else(|| "futures subscription rejected".into());
                    *callback_error.lock().expect("adapter error mutex poisoned") = Some(reason);
                    let _ = callback_shutdown.send(true);
                    return;
                }
                if ack.event == "subscribed" {
                    let keys = acknowledged_keys(ack.feed.as_deref(), &ack.product_ids);
                    let mut state = callback_core.write().await;
                    state.mark_connected();
                    state.acknowledge(keys);
                    return;
                }
            }
            match normalize_futures_update(&update) {
                Ok(Some(event)) => {
                    let mut state = callback_core.write().await;
                    state.mark_connected();
                    state.apply_event(event.clone());
                    drop(state);
                    callback_feed.publish(event);
                }
                Ok(None) => {
                    if !matches!(update, FuturesUpdate::Unknown { .. }) {
                        callback_core.write().await.mark_connected();
                    }
                }
                Err(error) => {
                    *callback_error.lock().expect("adapter error mutex poisoned") = Some(error.to_string());
                    let _ = callback_shutdown.send(true);
                }
            }
        }
    }).await;
    if let Some(error) = adapter_error.lock().expect("adapter error mutex poisoned").take() {
        return Err(std::io::Error::other(error));
    }
    match result {
        Ok(()) if *shutdown.borrow() => Ok(()),
        Ok(()) => Err(std::io::Error::other("futures websocket stopped unexpectedly")),
        Err(error) => {
            core.write().await.mark_disconnected();
            Err(std::io::Error::other(error.to_string()))
        }
    }
}

fn acknowledged_keys(feed: Option<&str>, products: &[String]) -> Vec<SubscriptionKey> {
    let channel = match feed {
        Some("book" | "book_snapshot") => FeedChannel::Book,
        Some("trade" | "trades") => FeedChannel::Trades,
        Some("ticker" | "ticker_lite") => FeedChannel::Ticker,
        Some("funding" | "funding_rate") => FeedChannel::Funding,
        _ => return Vec::new(),
    };
    products.iter().map(|product| SubscriptionKey::new(kraken_types::MarketKey::future(product.clone()), channel.clone())).collect()
}
