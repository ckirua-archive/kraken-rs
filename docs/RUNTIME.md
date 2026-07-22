# Kraken EU feed runtime

This guide describes the runtime contract for the public, data-only Kraken feed.
It does not add private API access, trading, or account integration. The current
workspace is still being implemented in slices; the status page is authoritative
for what is actually live. Until the listener and discovery slices land, the
`kraken-feed` binary only validates its environment and reports its configuration.

## Build and run

Build the workspace and run the feed binary locally:

```sh
cargo build --workspace
KRAKEN_FEED_LIVE=false cargo run -p kraken-feed
```

The default ports are the loopback-only target endpoints:

| Listener | Address |
|---|---|
| MessagePack feed TCP | `127.0.0.1:6203` |
| Health, readiness, metrics HTTP | `127.0.0.1:6204` |

`KRAKEN_FEED_LIVE=false` is the safe default. Set it to `true` only in an
explicitly reviewed deployment. The complete example is
[`../deploy/kraken-feed.env.example`](../deploy/kraken-feed.env.example).

## Universe and readiness contract

The primary universe is public Kraken Futures instruments from
`/derivatives/api/v3/instruments`. Discovery is **futures first** and accepts
only `type` values `flexible_futures` and `futures_inverse` by default, with
`tradeable=true` and `isExpired=false`. This is a public market-data universe,
not proof that every contract is eligible for an individual Spain/EU account;
there is no reliable public country filter on the futures endpoint.

Spot is a secondary, budgeted fill. After futures discovery is healthy, use
`AssetPairs?country_code=ES`, retain `status=online`, prefer liquid EUR/USD
majors, and enforce `KRAKEN_SPOT_MAX_PAIRS` (the example uses `50`). Never
subscribe to the complete online ES list by default. Do not assume USDT pairs
exist merely because another venue offers them.

Readiness is fail-closed: `/readyz` must remain non-ready until the futures
registry has been loaded and the desired subscription set has been applied.
A running process, a successful TCP bind, or a liveness response is not enough.
Discovery, subscription, and upstream errors must not be hidden by reporting
ready.

## Observability

When the health listener is implemented, expose:

- `/healthz` for process liveness;
- `/readyz` for the fail-closed discovery/subscription gate; and
- `/metrics` for subscription counts by futures `type`, admitted spot count,
  discovery rejects, upstream throttles/reconnects, and unknown-symbol events.

Alert on loss of readiness, repeated reconnect/throttle activity, unexpected
unknown symbols, and a spot count above its configured hard cap. Keep logs in
`journalctl -u kraken-feed`; include the selected futures types, discovery
counts, spot budget, and readiness transitions without logging credentials.

The append-only local journal is `/var/lib/kraken-feed/journal`. If a ClickHouse
sink is enabled, use the distinct database name `kraken_eu`; it must not share a
database with the hip-3 or deribit-btc feeds.

## Deployment

The unit in [`../deploy/kraken-feed.service`](../deploy/kraken-feed.service)
expects a root-owned environment file and an installed binary:

```sh
install -Dm0640 deploy/kraken-feed.env.example \
  /etc/kraken-feed/kraken-feed.env
# Review the file, create the kraken-feed:kraken-feed service account, and
# install target/release/kraken-feed as /opt/kraken-rs/bin/kraken-feed.
systemctl daemon-reload
systemctl enable --now kraken-feed.service
journalctl -u kraken-feed.service -f
```

Keep the service and ClickHouse paths unique to `kraken-feed`/`kraken_eu`.
The unit binds loopback ports and grants write access only to its journal state.
The example deliberately contains no passwords, tokens, API keys, or other
credentials; inject any separately managed sink credential out of band if a
future persistence implementation requires one.

## Non-goals

- private trading, API keys, account endpoints, OMS, or order entry;
- authenticated WebSocket channels such as executions or balances;
- claiming public futures metadata proves Spain/EU retail eligibility;
- full-universe spot subscription or an unbounded spot fallback;
- build/link dependencies on, edits to, or shared ports/DB names with
  `/root/projects/hip-3` or `/root/projects/deribit-btc`.
