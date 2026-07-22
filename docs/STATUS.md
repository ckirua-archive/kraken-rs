# kraken-rs implementation status

**Status date:** 2026-07-22  
**Branch:** `main`  
**Repo:** https://github.com/arathi-mercat/kraken-rs (private)

## Current scope

Plan-only bootstrap. No Rust crates yet.

| Slice | Status |
|-------|--------|
| Private GitHub repo + handoff plan | done |
| Workspace scaffold (`kraken-*` crates) | pending |
| Registry / futures `type` filter + spot budget | pending |
| Futures REST discovery + WS session | pending |
| Normalize + MessagePack TCP `:6203` + health `:6204` | pending |
| Budgeted ES spot fill | pending (after futures) |
| Journal + ClickHouse | pending |
| systemd / env / runtime docs | pending |

## Recommended v1 universe (revised)

- **Futures first**, via `GET …/derivatives/api/v3/instruments`, filter by `type`:
  - `flexible_futures` (PF_/FF_) — ~279
  - `futures_inverse` (PI_/FI_) — ~14
  - Snapshot total ~293 tradeable; no public Spain country filter on this list
- **Spot as fill**, `AssetPairs?country_code=ES` + hard `KRAKEN_SPOT_MAX_PAIRS` (majors / EUR+USD). Do **not** default-subscribe ~1259 online pairs.
- Public futures MD ≠ proven ES-retail eligibility; spot ES filter remains the only solid public geo signal.

## Planned ports

- Feed TCP MessagePack: `127.0.0.1:6203`
- Health HTTP: `127.0.0.1:6204` (`/healthz`, `/readyz`, `/metrics`)

## Merge order (planned)

1. `feat/scaffold`
2. `feat/types-registry`
3. `feat/ws-futures`
4. `feat/normalize-tcp`
5. `feat/ws-spot-fill`
6. `feat/persist`
7. `feat/deploy-docs`

Gate: `cargo test --workspace` green before merge.

## References

Full handoff: [`../KRAKEN_EU_FEED_PLAN.md`](../KRAKEN_EU_FEED_PLAN.md)
