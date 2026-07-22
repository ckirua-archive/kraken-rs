use kraken_feed_ws::{decode_futures_message, encode_futures_subscribe, encode_futures_unsubscribe, FuturesBookUpdate, FuturesFeed, FuturesSubscription, FuturesTickerUpdate, FuturesTradeUpdate, FuturesUpdate, FuturesWsConfig, MockTransport, SessionEvent, SpotWsV2Config, SubscriptionSession};
use kraken_types::{FeedChannel, MarketKey, MetadataSymbol, SubscriptionKey, SymbolRegistry};
use serde_json::Value;

#[test]
fn futures_subscribe_payloads_are_typed() {
    let subscription = FuturesSubscription::new(FuturesFeed::Book, ["PF_XBTUSD"]).unwrap();
    let subscribe: Value = serde_json::from_str(&encode_futures_subscribe(&subscription).unwrap()).unwrap();
    assert_eq!(subscribe["event"], "subscribe");
    assert_eq!(subscribe["feed"], "book");
    assert_eq!(subscribe["product_ids"][0], "PF_XBTUSD");
    let unsubscribe: Value = serde_json::from_str(&encode_futures_unsubscribe(&subscription).unwrap()).unwrap();
    assert_eq!(unsubscribe["event"], "unsubscribe");
}

#[test]
fn decode_pf_and_pi_common_futures_shapes() {
    let book = decode_futures_message(r#"{"feed":"book_snapshot","product_id":"PF_XBTUSD","seq":7,"bids":[{"price":"100","qty":"2"}],"asks":[["101","3"]]}"#, 10).unwrap();
    assert!(matches!(book, FuturesUpdate::Book(FuturesBookUpdate { ref product_id, snapshot: true, sequence: Some(7), .. }) if product_id == "PF_XBTUSD"));
    let trade = decode_futures_message(r#"{"feed":"trade","product_id":"PI_XBTUSD","price":"100.5","qty":"0.25","side":"buy","time":42}"#, 11).unwrap();
    assert!(matches!(trade, FuturesUpdate::Trade(FuturesTradeUpdate { ref product_id, trades, .. }) if product_id == "PI_XBTUSD" && trades[0].price == 100.5));
    let ticker = decode_futures_message(r#"{"feed":"ticker","product_id":"PF_XBTUSD","bid":"99","ask":101,"last":"100","volume":"4","change_pct":"1.2"}"#, 12).unwrap();
    assert!(matches!(ticker, FuturesUpdate::Ticker(FuturesTickerUpdate { ref product_id, bid: Some(99.0), ask: Some(101.0), .. }) if product_id == "PF_XBTUSD"));
}

#[test]
fn malformed_messages_fail_closed() {
    assert!(decode_futures_message("not-json", 0).is_err());
    assert!(decode_futures_message(r#"{"feed":"book","product_id":"PI_XBTUSD","bids":[{"price":"bad","qty":"1"}]}"#, 0).is_err());
    assert!(decode_futures_message(r#"{"feed":"trade","product_id":"PI_XBTUSD"}"#, 0).is_err());
}

#[test]
fn desired_set_reconciles_and_resubscribes_offline() {
    let first = SymbolRegistry::from_metadata([MetadataSymbol::future("PF_XBTUSD", "flexible_futures")]).unwrap();
    let second = SymbolRegistry::from_metadata([MetadataSymbol::future("PI_XBTUSD", "futures_inverse")]).unwrap();
    let mut session = SubscriptionSession::from_registry(MockTransport::new(), &first);
    let report = session.refresh().unwrap();
    assert_eq!(report.subscribed.len(), 4);
    let first_subscribe = session.transport().messages().to_vec();
    assert_eq!(first_subscribe.len(), 4);
    for key in session.desired().iter().cloned().collect::<Vec<_>>() {
        let feed = match key.channel { FeedChannel::Book => "book", FeedChannel::Trades => "trade", FeedChannel::Ticker => "ticker", FeedChannel::Funding => "funding_rate" };
        let ack = format!(r#"{{"event":"subscribed","feed":"{feed}","product_ids":["PF_XBTUSD"]}}"#);
        assert!(matches!(session.handle_message(&ack).unwrap(), SessionEvent::Acknowledged(_)));
    }
    session.reconcile(&second);
    let report = session.refresh().unwrap();
    assert_eq!(report.unsubscribed.len(), 4);
    assert_eq!(report.subscribed.len(), 4);
}

#[test]
fn public_config_defaults_are_explicit_and_spot_is_unauthenticated() {
    assert_eq!(FuturesWsConfig::default().endpoint.as_str(), "wss://futures.kraken.com/ws/v1");
    assert_eq!(SpotWsV2Config::default().endpoint.as_str(), "wss://ws.kraken.com/v2");
    assert!(MarketKey::spot("XBT/USD").is_spot());
}
