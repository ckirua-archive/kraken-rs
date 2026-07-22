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
| Registry / Spain (`country_code=ES`) universe filter | pending |
| Spot REST discovery + WS v2 session | pending |
| Normalize + MessagePack TCP `:6203` + health `:6204` | pending |
| Journal + ClickHouse | pending |
| systemd / env / runtime docs | pending |
| Futures integration | deferred (see plan) |

## Recommended v1 universe

- **Spot only**, filtered with `GET /0/public/AssetPairs?country_code=ES`, `status == online`
- Snapshot 2026-07-22: ~1259 online ES pairs; **no USDT-quoted pairs** under ES filter
- **Futures out of v1** — public instruments API has no Spain filter; ES retail eligibility is gated (MiFID questionnaire) and CNMV treats many crypto perps under CFD-style rules

## Planned ports

- Feed TCP MessagePack: `127.0.0.1:6203`
- Health HTTP: `127.0.0.1:6204` (`/healthz`, `/readyz`, `/metrics`)

## Merge order (planned)

1. `feat/scaffold`
2. `feat/types-registry`
3. `feat/ws-metadata`
4. `feat/normalize-tcp`
5. `feat/persist`
6. `feat/deploy-docs`

Gate: `cargo test --workspace` green before merge.

## References

Full handoff: [`../KRAKEN_EU_FEED_PLAN.md`](../KRAKEN_EU_FEED_PLAN.md)
