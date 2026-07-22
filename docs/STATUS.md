# kraken-rs implementation status

**Status date:** 2026-07-22  
**Branch:** `main`  
**Repo:** https://github.com/arathi-mercat/kraken-rs (private)

## Current scope

The v1 implementation is present across the Rust workspace: scaffolded
`kraken-*` crates, futures-first discovery and streaming, normalization and
listeners, budgeted spot fill, persistence, and local deployment artifacts.
`kraken-feed` remains the binary target. This status records implementation
that is present in the repository; it does not claim an external production
deployment or legal/account eligibility.

Live upstream discovery, WebSocket sessions, and the TCP/health runtime are
explicitly guarded by `KRAKEN_FEED_LIVE=true`. Non-live execution remains the
safe configuration-reporting path.

| Slice | Status |
|-------|--------|
| Private GitHub repo + handoff plan | done |
| Workspace scaffold (`kraken-*` crates) | done (implemented) |
| Futures `type`-filter registry + spot budget | done (implemented) |
| Futures REST discovery + WS session | done (implemented; live guarded) |
| Normalize + MessagePack TCP `:6203` + health `:6204` | done (implemented; live guarded) |
| Budgeted ES spot fill | done (implemented after futures) |
| Journal + ClickHouse (`kraken_eu`) | done (implemented) |
| systemd / env / runtime docs | done (repository artifacts) |

## Recommended v1 universe (revised)

- **Futures first**, via `GET …/derivatives/api/v3/instruments`, filter by `type`:
  - `flexible_futures` (PF_/FF_) — ~279
  - `futures_inverse` (PI_/FI_) — ~14
  - Snapshot total ~293 tradeable; no public Spain country filter on this list
- **Spot as fill**, `AssetPairs?country_code=ES` + hard `KRAKEN_SPOT_MAX_PAIRS` (majors / EUR+USD). Do **not** default-subscribe ~1259 online pairs.
- Public futures MD ≠ proven ES-retail eligibility; spot ES filter remains the only solid public geo signal.

## Ports

- Feed TCP MessagePack: `127.0.0.1:6203`
- Health HTTP: `127.0.0.1:6204` (`/healthz`, `/readyz`, `/metrics`)

## Implementation order

1. `feat/scaffold` — landed
2. `feat/types-registry` — landed
3. `feat/ws-futures` — landed
4. `feat/normalize-tcp` — landed
5. `feat/ws-spot-fill` — landed
6. `feat/persist` — landed
7. `feat/deploy-docs` — landed

Workspace gate: `cargo test --workspace` is green.

## Non-goals

- Private trading, API keys, account endpoints, OMS, or order entry
- Authenticated WebSocket channels (`executions`, balances, etc.)
- Depending on `hip-3` or `deribit-btc` at build/link time
- Editing `/root/projects/hip-3` or `/root/projects/deribit-btc` (read-only references only)
- Sharing ports or ClickHouse DB names with sibling feeds
- Interfering with running `deribit-feed` / hip-3 systemd units
- Blind full-universe spot subscription (about 1.2k pairs)

## References

Full handoff: [`../KRAKEN_EU_FEED_PLAN.md`](../KRAKEN_EU_FEED_PLAN.md)
