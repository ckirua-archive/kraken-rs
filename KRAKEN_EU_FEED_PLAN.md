# Kraken EU/Spain public market-data feed — agent handoff plan

Private feed for **Kraken market data relevant to Europe / Spain clients**. Data-only: public REST + WebSocket. No private/auth/OMS.

**Repo:** [`arathi-mercat/kraken-rs`](https://github.com/arathi-mercat/kraken-rs) (private)  
**Local path:** `/root/projects/kraken-rs`  
**Status:** [`docs/STATUS.md`](docs/STATUS.md)

---

## Goals (v1)

- **Primary universe = Kraken Futures**, discovered via public instruments REST and filtered by **instrument `type`** (and optional category / allowlist).
- Subscribe futures public WS (book / trades / ticker; funding where useful for perps).
- **Secondary = spot fill**: only after futures are wired, add a **budgeted** Spain spot set (`country_code=ES`) — majors / high-liquidity first. Do **not** subscribe ~1259 ES online shitcoin pairs by default; rate limits make that wasteful.
- Normalize into `FeedEvent` and fan out length-prefixed MessagePack on TCP **`:6203`**.
- Expose health/metrics HTTP on **`:6204`**.
- Persist via append-only journal + ClickHouse database `kraken_eu` (keep distinct from hip-3 / deribit).

## Non-goals (all phases unless product explicitly expands)

- Private trading, API keys, account endpoints, OMS, order entry
- Authenticated WebSocket channels (`executions`, balances, etc.)
- Depending on `hip-3` or `deribit-btc` at **build/link** time
- Editing `/root/projects/hip-3` or `/root/projects/deribit-btc` (read-only references only)
- Sharing ports or ClickHouse DB names with sibling feeds
- Interfering with running `deribit-feed` / hip-3 systemd units
- Blind full-universe spot subscription (~1.2k pairs)

---

## Recommended v1 universe: **futures-first, typed; spot as budgeted fill**

| Product | v1? | Rationale |
|---------|-----|-----------|
| Futures (`type` filter) | **Yes — first** | Public list is small (~293) and **filterable by `type`**. Know exactly which contracts exist. |
| Spot (`country_code=ES`) | **Yes — fill later** | ES filter works, but **~1259 online** pairs; most are unnecessary if WS/REST budget is tight. Add majors / EUR+USD liquid set under a hard cap. |
| Spot margin metadata | Observe only | Out of scope for trading; ignore for universe selection. |
| Tokenized / xStocks | Optional later | Confirm need + ES eligibility before enabling. |

### Futures: filter by `type` (yes)

`GET https://futures.kraken.com/derivatives/api/v3/instruments`

Each instrument has a **`type`** field. Snapshot 2026-07-22 (all `tradeable=true`, `isExpired=false`):

| `type` | Count | Symbol prefixes | Notes |
|--------|------:|-----------------|-------|
| `flexible_futures` | 279 | **PF_*** (~269 multi-collateral perps), **FF_*** (~10 fixed/flexible dated) | Linear / flexible USD-margined family |
| `futures_inverse` | 14 | **PI_*** (4 inverse perps: XBT/ETH/LTC/XRP), **FI_*** (10 dated inverse) | Classic inverse contracts |

**v1 default discovery policy (implement as config, not hardcode counts):**

1. Include `type ∈ { flexible_futures, futures_inverse }` and `tradeable == true` and `!isExpired`.
2. Prefer starting with **both types** (full ~293) — still ≪ spot. If rate limits bite, drop by:
   - exclude `category == Meme` (and optionally DeFi long-tail), or
   - **tier A:** all `futures_inverse` (14) + majors PF (`XBT`,`ETH`,`SOL`,`XRP`,`LTC`,…) + Layer 1 PF; defer rest.
3. Optional knobs: `KRAKEN_FUTURES_TYPES=flexible_futures,futures_inverse`, `KRAKEN_FUTURES_CATEGORIES=…`, `KRAKEN_FUTURES_MAX_INSTRUMENTS=N`.
4. **No working public country filter** on this endpoint (`?country_code=ES` still returns 293). Document as: *public futures MD universe*, not “proven ES-retail-tradeable.” Eligibility for *trading* remains a product/legal concern separate from MD.

### Spot fill (after futures are green)

1. `GET https://api.kraken.com/0/public/AssetPairs?country_code=ES`
2. Keep `status == online`.
3. Apply a **hard budget** (env), e.g. `KRAKEN_SPOT_MAX_PAIRS=50` (tune after measuring WS limits):
   - Prefer quote `EUR` / `USD` (ES has **0 USDT** pairs today — do not invent USDT).
   - Prefer liquid bases: XBT/BTC, ETH, SOL, XRP, … then expand.
   - Explicit deny / no “subscribe everything online.”
4. Use `wsname` for spot WS v2.

### Empirical notes (public API, 2026-07-22 — re-verify at scaffold)

| Query | Result |
|-------|--------|
| Futures instruments | 293 tradeable; types as above |
| Futures + `country_code=ES` | Still 293 (param ignored) |
| Spot `AssetPairs?country_code=ES` | 1350 pairs (1259 online) |
| Spot unfiltered | 1517 pairs (1409 online) |
| ES USDT pairs | **0** |

---

## Engines (two stacks)

| Engine | REST | WebSocket |
|--------|------|-----------|
| **Futures (v1 primary)** | `https://futures.kraken.com/derivatives/api/v3` | `wss://futures.kraken.com/ws/v1` |
| Spot (v1 fill) | `https://api.kraken.com` | `wss://ws.kraken.com/v2` |

Expect **two WS sessions** in the feed process (or two modules behind one orchestrator), same pattern as venues with multiple public endpoints. Shared: registry, normalize → FeedCore → TCP/journal/CH.

### Spain / EU caveats (keep explicit)

- EEA derivatives onboarding exists (MiFID II entity, questionnaire). Sources: Kraken support “Derivatives offerings for EEA clients.”
- Public instruments list ≠ account eligibility. For MD we still subscribe public books; do not claim every contract is ES-retail-tradeable.
- Spot `country_code=ES` remains the only solid **public** geo filter — use it for the spot fill only.

---

## Architecture (mirror siblings; rewrite venue specifics)

```text
Futures REST /instruments → type(+budget) filter → SymbolRegistry (futures)
Spot REST AssetPairs?country_code=ES → budgeted filter → SymbolRegistry (spot)
Futures WS v1 + Spot WS v2 → sessions → normalize → FeedCore
FeedCore → MessagePack TCP :6203 | journal | ClickHouse | health :6204
```

### Reference projects (READ-ONLY)

| Path | Remote | Use for |
|------|--------|---------|
| `/root/projects/hip-3` | `arathi-mercat/hip-3` | Registry, WS session, MessagePack TCP, journal, CH, systemd, health |
| `/root/projects/deribit-btc` | `arathi-mercat/deribit-btc` | Closest sibling venue rewrite + PR cadence |

**Bootstrap rule:** copy patterns into `kraken-*` crates; never path/git-depend on siblings; never edit those trees.

### Suggested crates

| Crate | Role |
|-------|------|
| `kraken-types` | Identity, registry, futures `type` filter + spot ES budget filter, `FeedEvent` |
| `kraken-feed` | Runtime, dual discovery, normalize, TCP, health, config |
| `kraken-feed-ws` | Futures WS v1 + spot WS v2 sessions (or split later if file size warrants) |
| `kraken-journal` | Append-only MessagePack journal |
| `kraken-clickhouse` | JSONEachRow + projections; DB `kraken_eu` |

### Ports

| Service | Feed TCP | Health HTTP |
|---------|----------|-------------|
| hip-3 | `6002` | `6003` |
| deribit-btc | `6103` | `6104` |
| **kraken-rs** | **`6203`** | **`6204`** |

Bind `127.0.0.1` by default.

### Env / binary (suggested)

- Binary: `kraken-feed`
- `KRAKEN_FEED_PORT=6203`, `KRAKEN_HEALTH_PORT=6204`, `KRAKEN_FEED_LIVE=true`
- `KRAKEN_FUTURES_TYPES=flexible_futures,futures_inverse`
- `KRAKEN_FUTURES_MAX_INSTRUMENTS=` (empty = all matching types)
- `KRAKEN_SPOT_COUNTRY_CODE=ES`, `KRAKEN_SPOT_MAX_PAIRS=50`, `KRAKEN_SPOT_ENABLED=true` (default on only after futures path proven — implementers may ship futures-only first PR slice)
- Journal: `/var/lib/kraken-feed/journal`
- Unit: `deploy/kraken-feed.service`

---

## Org / git workflow

- Remote: `git@github.com:arathi-mercat/kraken-rs.git` (private)
- Feature branches → PRs → `main`; gate `cargo test --workspace`
- Prefer small PRs (deribit-btc cadence)

### Phased PR merge order

1. **`feat/scaffold`** — workspace, empty crates, LICENSE, README → plan, CI `cargo test`.
2. **`feat/types-registry`** — futures instrument types + `type` filter + spot budget filter; fixtures from live snapshots.
3. **`feat/ws-futures`** — futures REST discovery + futures WS session (reconnect, desired-set); live behind `KRAKEN_FEED_LIVE`.
4. **`feat/normalize-tcp`** — normalize futures MD → `FeedEvent`; TCP `:6203`; health `:6204`.
5. **`feat/ws-spot-fill`** — spot WS v2 + ES budgeted universe; same normalize/TCP path.
6. **`feat/persist`** — journal + ClickHouse.
7. **`feat/deploy-docs`** — systemd, env example, runtime docs, STATUS.

---

## Implementation notes

### Futures WS

- Confirm current public channel names in Kraken Futures WS docs before coding (book, trade, ticker, and any funding/mark channels for PF/PI).
- Desired-set driven by registry; resubscribe on reconnect.
- Symbol identity: futures `symbol` (e.g. `PF_XBTUSD`, `PI_XBTUSD`, `FI_XBTUSD_260925`) → stable `SymbolId`.

### Spot WS v2

- `wss://ws.kraken.com/v2`; book / trade / ticker.
- Only pairs admitted by the budgeted ES filter.

### Rate-limit / universe policy

- **Default priority:** all typed futures first → then spot up to `KRAKEN_SPOT_MAX_PAIRS`.
- If upstream throttles: shrink spot before shrinking inverse majors / PF majors.
- Metrics: subscribed futures count by `type`, subscribed spot count, reject/throttle counters.

### Testing

- Fixtures for instruments + AssetPairs; no network in merge gate.
- Optional ignored live tests.

### Validation baseline

- Registry futures count matches filtered instruments query.
- Spot count ≤ configured max; no USDT under ES unless API changes.
- TCP MessagePack for `PF_XBTUSD` / `PI_XBTUSD` and one budgeted spot (e.g. `XBT/USD` or `XBT/EUR`).
- `unknown_symbols_total` explained or zero; `/readyz` fail-closed until registry + desired-set applied.

---

## Research log

| Topic | Finding | Confidence |
|-------|---------|------------|
| Futures `type` filter | `flexible_futures` vs `futures_inverse` on instruments API | High (live API) |
| Futures prefixes | PF/FF vs PI/FI | High |
| Futures geo filter | Country query params do not shrink list | High |
| Spot ES filter | Works; ~1259 online | High |
| ES USDT | None | High |
| v1 priority | Futures-first; spot budgeted fill | Product direction (this revision) |

**Not legal advice.** Public MD coverage ≠ retail trading eligibility in Spain.

---

## Deliverables checklist

- [ ] Scaffold workspace and crates
- [ ] Futures `type` filter + registry tests
- [ ] Futures WS session + metadata refresh
- [ ] Normalize + TCP `:6203` + health `:6204`
- [ ] Budgeted ES spot fill
- [ ] Journal + ClickHouse
- [ ] Deploy docs / systemd
- [ ] Keep this plan and `docs/STATUS.md` updated as PRs merge
