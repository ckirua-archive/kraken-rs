# Kraken EU feed runtime

This guide describes the implemented runtime contract for the public, data-only
Kraken feed. It does not add private API access, trading, or account
integration. The binary includes Futures-first discovery, WebSocket ingestion,
normalization, TCP output, health/readiness endpoints, metrics, and the
fail-closed live-mode guard described below. This guide distinguishes those
implemented paths from the live validation evidence and from production
deployment, which has not been tested.

## Live validation evidence

On 2026-07-22, a bounded live smoke/soak run exercised the implemented
Futures-first runtime with isolated validation ports `16203` (feed TCP) and
`16204` (health HTTP), `KRAKEN_FUTURES_MAX_INSTRUMENTS=2`, and
`KRAKEN_SPOT_ENABLED=false`. These settings were validation-only and are not
production defaults.

- Public Futures REST discovery succeeded.
- A direct Futures WebSocket `/ws/v1` connection returned HTTP 101 and a
  subscription acknowledgement for `PI_XBTUSD`; the wired `kraken-feed`
  runtime launched Futures WebSocket ingestion.
- `/healthz` returned 200 and `/readyz` reached `ready=true`.
- Six five-second metrics samples showed events increasing from 21 through
  297, with zero unknown events.
- TCP `16203` returned valid length-prefixed MessagePack frames of 113–171
  bytes.
- After a process restart, readiness recovered to `ready=true` with events at
  21 and another valid TCP frame.

The ClickHouse sink was not live-tested. An upstream disconnect-triggered
reconnect was covered by offline WebSocket tests; it was not forced against
production.

Production deployment remains untested; the deployment section below records
the intended service contract, not production evidence.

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

The implemented health listener exposes:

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
