# kraken-rs

Private **public market-data** feed for Kraken instruments relevant to Europe /
Spain clients. It is data-only: no private API keys, account access, OMS, or
order entry.

## Current state

The workspace includes futures-first discovery and streaming, normalized
MessagePack TCP, health/readiness/metrics, budgeted Spain spot selection, and
journal/ClickHouse adapters. Live upstream work is explicitly guarded by
`KRAKEN_FEED_LIVE=true`; production deployment and ClickHouse have not been
live-tested. [`docs/STATUS.md`](docs/STATUS.md) records the implemented slices.

## Build and run

```sh
cargo build --workspace
KRAKEN_FEED_LIVE=false cargo run -p kraken-feed
```

The binary exercises only the slices represented by the current implementation
status; configuring an endpoint does not imply that its network listener or
upstream discovery is live. For the intended runtime and deployment procedure,
see [`docs/RUNTIME.md`](docs/RUNTIME.md).

## Configuration

The safe default is `KRAKEN_FEED_LIVE=false`. The target loopback endpoints
are:

| Listener | Address |
|----------|---------|
| Feed TCP (length-prefixed MessagePack) | `127.0.0.1:6203` |
| Health, readiness, and metrics HTTP | `127.0.0.1:6204` |

Override the ports with `KRAKEN_FEED_PORT` and `KRAKEN_HEALTH_PORT`. The
deployment example is [`deploy/kraken-feed.env.example`](deploy/kraken-feed.env.example);
the unit is [`deploy/kraken-feed.service`](deploy/kraken-feed.service).
The local journal target is `/var/lib/kraken-feed/journal`; the configured
ClickHouse database is `kraken_eu`. These names and ports are distinct from
hip-3 (`6002`/`6003`) and deribit-btc (`6103`/`6104`).

## Runtime behavior

The primary universe is **futures first**, discovered from the public
instruments endpoint and filtered by typed
`flexible_futures`/`futures_inverse`, `tradeable`, and expiry state. Spain spot
is a later, **budgeted fill** from `AssetPairs?country_code=ES`, capped by
`KRAKEN_SPOT_MAX_PAIRS` and biased toward liquid EUR/USD pairs. Public futures
metadata is not a claim of Spain/EU retail trading eligibility.

The runtime contract includes fail-closed readiness: `/readyz` stays non-ready
until discovery and the desired subscription set are applied. Metrics cover
futures counts by type, spot count, rejects/throttles, reconnects, and unknown
symbols. The status and runtime docs distinguish implemented code from
production deployment evidence.

## Docs and references

- **Handoff plan:** [`KRAKEN_EU_FEED_PLAN.md`](KRAKEN_EU_FEED_PLAN.md)
- **Runtime, observability, and deployment:** [`docs/RUNTIME.md`](docs/RUNTIME.md)
- **Status:** [`docs/STATUS.md`](docs/STATUS.md)

Read-only sibling references:

- `/root/projects/hip-3` — Hyperliquid feed architecture
- `/root/projects/deribit-btc` — closest sibling venue rewrite
