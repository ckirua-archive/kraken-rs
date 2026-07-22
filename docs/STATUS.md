# kraken-rs implementation status

**Status date:** 2026-07-22  
**Branch:** `main`  
**Repo:** https://github.com/arathi-mercat/kraken-rs (private)

## Current scope

The v1 implementation is present across the Rust workspace: typed Futures
discovery and streaming, bounded Spain spot selection with Spot WS v2 live
orchestration, normalization and listeners, journal-first persistence fanout,
an optional ClickHouse transport, deterministic offline fault coverage, and
Prometheus/systemd deployment artifacts. `kraken-feed` remains the binary
target. This status records implemented repository code and observed
validation; it does not claim an external production deployment or legal/account
eligibility.

Live upstream discovery, WebSocket sessions, and the TCP/health runtime are
explicitly guarded by `KRAKEN_FEED_LIVE=true`. Non-live execution remains the
safe configuration-reporting path.

| Slice | Status |
|-------|--------|
| Private GitHub repo + handoff plan | done |
| Workspace scaffold (`kraken-*` crates) | done (implemented) |
| Futures typed registry, REST discovery + WS session | done (implemented; live guarded) |
| Bounded ES spot selection + Spot WS v2 orchestration | done (implemented; live guarded) |
| Normalize + MessagePack TCP + health/readiness/metrics | done (implemented; live guarded) |
| Journal-first persistence fanout | done (implemented) |
| Optional ClickHouse transport (`kraken_eu`) | done (implemented; direct DB smoke validated, feed-managed transport untested) |
| Deterministic offline fault coverage | done (implemented; included in 30 tests) |
| Prometheus / systemd / env / runtime artifacts | done (repository artifacts) |
 
## Live validation evidence

On 2026-07-22, a bounded live validation run exercised Futures ingestion,
bounded ES spot selection, and Spot WS v2 orchestration with isolated
validation-only ports `16303` (feed TCP) and `16304` (health HTTP). It used
`KRAKEN_FUTURES_MAX_INSTRUMENTS=2`, `KRAKEN_SPOT_ENABLED=true`, and
`KRAKEN_SPOT_MAX_PAIRS=2`; it wrote to the validation-only journal
`/tmp/kraken-feed-validation.journal`. These ports, settings, and journal path
are validation-only and are not production defaults.

- `/healthz` returned 200 and `/readyz` returned `ready=true`.
- After 8 seconds, `/metrics` reported `events=94` and `unknown=0`.
- The journal grew to `22,095` bytes and contained a framed MessagePack
  payload.

The approximately three-minute futures+spot soak used a live process on
isolated ports `16403` (feed TCP) and `16404` (health HTTP), with Futures max
10, spot enabled/max 5, journal
`/tmp/kraken-feed-long-soak.journal`, queue 4096, and batch 64. Twelve samples
every 15 seconds (~3 minutes) showed `ready=true` every sample, `unknown=0`
every sample, events `204→4716`, TCP frames `113–171` bytes, and journal
growth `39,112→808,869` bytes. After stopping and restarting with the same
journal, after 20 seconds `ready=true`, events were `824`, `unknown=0`, and
the journal was `974,096` bytes. Both processes were stopped. This exercised
feed futures+spot runtime continuity, not ClickHouse transport.

Observed using `~/.env` ClickHouse settings without exposing secrets:
`clickhouse-client` connected to `127.0.0.1:9000` as configured user; the
native ClickHouse endpoint responded with version `26.6.1.1193`. `schema.sql`
created `kraken_eu` and `feed_events` successfully. Validation row sequence
`900000001` round-tripped: it was inserted and queried back successfully. This
was a direct ClickHouse insertion smoke, not the feed's optional transport;
runtime ClickHouse transport remains disabled by default.

The live observations above are validation evidence, not production evidence.
Deterministic fault tests are offline-only and are included in the 30 passing
workspace tests; they cover failure behavior without forcing faults against
production. Production systemd installation and feed-managed ClickHouse
transport remain untested.

`systemd-analyze verify deploy/kraken-feed.service` reported only the expected
failure that the target binary is not installed at
`/opt/kraken-rs/bin/kraken-feed` in this workspace; this is not evidence of an
installed or running production unit.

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
5. `feat/ws-spot-fill` — landed (Spot WS v2 orchestration)
6. `feat/persist` — landed (journal-first fanout and optional ClickHouse transport)
7. `feat/deploy-docs` — landed (Prometheus/systemd artifacts)

Observed implementation gates: `cargo test --workspace` — 30 passed;
`cargo check --workspace` — OK.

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
