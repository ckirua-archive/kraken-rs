# kraken-rs

Private **public market-data** feed for Kraken symbols tradeable in **Europe / Spain**.

Data-only: no private API keys, no OMS, no order entry.

## Docs

- **Agent handoff plan:** [`KRAKEN_EU_FEED_PLAN.md`](KRAKEN_EU_FEED_PLAN.md) — start here
- **Status:** [`docs/STATUS.md`](docs/STATUS.md)

## References (read-only — do not modify)

- `/root/projects/hip-3` → [`arathi-mercat/hip-3`](https://github.com/arathi-mercat/hip-3) — Hyperliquid feed architecture
- `/root/projects/deribit-btc` → [`arathi-mercat/deribit-btc`](https://github.com/arathi-mercat/deribit-btc) — closest sibling venue rewrite

## Ports (planned)

| Listener | Port |
|----------|------|
| Feed TCP (MessagePack) | `6203` |
| Health HTTP | `6204` |

Distinct from hip-3 (`6002`/`6003`) and deribit-btc (`6103`/`6104`).

## v1 scope (planned)

Spain-filtered **spot** via `AssetPairs?country_code=ES`. Futures deferred — see plan.
