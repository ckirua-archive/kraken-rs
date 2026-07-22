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
