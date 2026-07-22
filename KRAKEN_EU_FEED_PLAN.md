# Kraken EU/Spain public market-data feed — agent handoff plan

Private feed for **Kraken symbols that are valid to trade for clients in Europe, specifically Spain**. Data-only: public REST + WebSocket market data. No private/auth/OMS.

**Repo:** [`arathi-mercat/kraken-rs`](https://github.com/arathi-mercat/kraken-rs) (private)  
**Local path:** `/root/projects/kraken-rs`  
**Status:** [`docs/STATUS.md`](docs/STATUS.md)

---

## Goals (v1)

- Discover the Spain-filtered spot universe via Kraken public REST.
- Subscribe to public spot WebSocket v2 channels (book / trades / ticker).
- Normalize into `FeedEvent` and fan out length-prefixed MessagePack on TCP **`:6203`**.
- Expose health/metrics HTTP on **`:6204`**.
- Persist via append-only journal + ClickHouse database `kraken_eu` (name TBD at persist PR; keep distinct from hip-3 / deribit).

## Non-goals (all phases unless product explicitly expands)

- Private trading, API keys, account endpoints, OMS, order entry
- Authenticated WebSocket channels (`executions`, balances, etc.)
- Depending on `hip-3` or `deribit-btc` at **build/link** time
- Editing `/root/projects/hip-3` or `/root/projects/deribit-btc` (read-only references only)
- Sharing ports or ClickHouse DB names with sibling feeds
- Interfering with running `deribit-feed` / hip-3 systemd units

---

## Recommended v1 universe: **spot-only, Spain (`country_code=ES`)**

| Product | v1? | Rationale |
|---------|-----|-----------|
| Spot (currency pairs) | **Yes** | Public `AssetPairs?country_code=ES` returns a clear geo-filtered list. Snapshot 2026-07-22: **1350** pairs total, **1259 online**. |
| Spot margin / leverage metadata | Observe only | Same AssetPairs payload includes `leverage_buy` / `leverage_sell`; ~239 ES online pairs had leverage arrays. Margin **trading** is out of scope; do not require margin eligibility. |
| Tokenized assets (xStocks) | Optional later | `aclass_base=tokenized_asset` exists; not required for v1 crypto spot. Confirm ES eligibility before enabling. |
| Futures / perpetuals | **No (defer)** | See [Futures caveats](#futures-caveats-spain--eu) below. |

### How to discover the spot universe

1. **Primary filter (required):**  
   `GET https://api.kraken.com/0/public/AssetPairs?country_code=ES`  
   Docs: [Get Tradable Asset Pairs](https://docs.kraken.com/api-reference/market-data/get-tradable-asset-pairs) — `country_code` is ISO 3166-1 alpha-2; filters pairs available in that country/region.
2. **Keep online (and decide policy for others):**  
   Pair `status` ∈ `online` | `cancel_only` | `post_only` | `limit_only` | `reduce_only`.  
   **v1 recommendation:** subscribe only `status == online`. Log counts for non-online.
3. **WebSocket names:** use `wsname` (e.g. `XBT/USD`) for spot WS v2 subscriptions; keep internal pair key / `altname` in the registry for identity.
4. **Optional `assetVersion=1`:** display names (`BTC/USD`) vs legacy (`XXBTZUSD`). Pick one scheme early and stick to it in `MarketKey` / registry tests.
5. **Re-fetch on a timer** (mirror deribit/hip-3 metadata refresh): rebuild candidate registry off-path; publish snapshot/diff; never wipe the universe on a failed refresh.

### Empirical notes (public API, 2026-07-22 — re-verify at scaffold time)

| Query | Result |
|-------|--------|
| `AssetPairs` (no country) | 1517 pairs (1409 online) |
| `AssetPairs?country_code=ES` | 1350 pairs (1259 online); **167** pairs present globally but absent for ES |
| `AssetPairs?country_code=US` | 1327 pairs (contrast) |
| ES online by quote (via `wsname`) | USD ~585, EUR ~521, USDC ~35, … — **USDT: 0** |
| Global USDT pairs | ~56; **none** returned under `country_code=ES` |
| Futures `GET …/derivatives/api/v3/instruments` | 293 tradeable (`flexible_futures` 279, `futures_inverse` 14); **`country_code` / `countryCode` query params do not reduce the list** |

**Assumption (document in STATUS when implementing):** `country_code=ES` is the authoritative public signal for “tradeable in Spain” for **spot**. It is not a legal opinion; product/legal may further narrow (e.g. EUR-only). If product later requires “all EU” rather than Spain, re-run AssetPairs for other ISO codes and take intersection or union per explicit policy — do not invent a silent union.

---

## Futures caveats (Spain / EU)

Kraken operates **separate** engines:

| Engine | REST | WebSocket |
|--------|------|-----------|
| Spot | `https://api.kraken.com` | `wss://ws.kraken.com/v2` (v1 legacy: `wss://ws.kraken.com`) |
| Derivatives | `https://futures.kraken.com/derivatives/api/v3` | `wss://futures.kraken.com/ws/v1` |

### What is known (factual, public sources)

1. **EEA derivatives onboarding exists** under Kraken’s MiFID II entity (Payward Europe Digital Solutions (CY) Limited / CySEC). Retail access typically requires appropriateness questionnaire + TIN. Sources: [Derivatives offerings for EEA clients](https://support.kraken.com/articles/derivatives-offerings-for-eea-clients), [Questionnaire for EEA clients](https://support.kraken.com/articles/questionnaire-for-eea-clients).
2. **Kraken markets regulated EU perpetuals** (marketing: USD-margined perps, leverage limits advertised for EU). Source: [Kraken blog — crypto-collateral EU futures](https://blog.kraken.com/product/kraken-derivatives/crypto-collateral-eu-futures). Geographic restrictions still apply and can change.
3. **Spain (CNMV) treats spot-quoted / perpetual futures as CFD-like for retail intervention** (leverage caps, advertising/sales-practice restrictions). Trading is not a blanket ban for retail, but product classification and marketing rules are materially stricter than “plain futures.” Sources: CNMV product-intervention materials / CySEC notices summarizing CNMV view; ESMA CFD intervention backdrop.
4. **Public Futures instruments API has no working country filter** (same 293 instruments with or without `country_code=ES`). Therefore **you cannot derive a Spain-safe futures universe from the public list alone.**
5. **Eligibility to trade ≠ public book visibility.** Public market data may still stream for contracts a Spanish retail account cannot open. For a feed whose product intent is “symbols valid to be traded in Spain,” publishing futures without an eligibility source risks false coverage.

### Recommendation

- **v1:** spot-only with `country_code=ES`.
- **v2 (optional):** add futures only after an explicit product decision and an eligibility strategy, e.g.:
  - operator-maintained allowlist of symbols confirmed tradeable for ES retail under Kraken EU; or
  - authenticated account metadata (out of current non-goals — would need a new scoped decision); or
  - document that the feed is “global public futures MD” and **rename** the product intent away from Spain-tradeable.
- Until then, keep futures crates/modules unbuilt or behind a disabled feature flag; do not half-integrate a second WS stack in the first PRs.

---

## Architecture (mirror siblings; rewrite venue specifics)

```text
Kraken REST AssetPairs?country_code=ES → metadata discovery → SymbolRegistry
Kraken public WS v2 → session (reconnect / desired-set) → normalize → FeedCore
FeedCore → MessagePack TCP :6203 | journal | ClickHouse | health :6204
```

### Reference projects (READ-ONLY)

| Path | Remote | Use for |
|------|--------|---------|
| `/root/projects/hip-3` | `arathi-mercat/hip-3` | Original patterns: registry, WS session, MessagePack TCP, journal, ClickHouse, systemd, healthz/readyz/metrics |
| `/root/projects/deribit-btc` | `arathi-mercat/deribit-btc` | **Closest sibling:** venue rewrite from hip-3 shape, crate split, branch/PR order, deploy docs, port isolation |

**Bootstrap rule (same as deribit-btc):** copy architecture and patterns into `kraken-*` crates; **never** add path/git dependencies on hip-3 or deribit-btc; **never** edit those trees. Prefer reading deribit-btc first for “how we fork a venue,” then hip-3 for deeper design notes (`HIP_3_FEED_PLAN.md`, `docs/FEED_RUNTIME.md`).

### Suggested crates

| Crate | Role | Copy vs rewrite |
|-------|------|-----------------|
| `kraken-types` | Identity, registry, universe filter (`country_code=ES`), `FeedEvent`, framing types | Copy shape from `deribit-types` / `hip3-types`; rewrite keys for Kraken pair ids / `wsname` |
| `kraken-feed` | Runtime, REST discovery, normalize, TCP server, health, config | Copy orchestrator/runtime/tcp/health patterns; rewrite metadata + normalize |
| `kraken-feed-ws` | Spot WS v2 decode + subscription session | Copy session/reconnect/desired-set; rewrite codecs for Kraken WS v2 |
| `kraken-journal` | Append-only MessagePack journal | Mostly copy; rename package/paths |
| `kraken-clickhouse` | JSONEachRow + projections | Mostly copy; new DB name / table prefixes |

Do **not** introduce a futures WS crate until v2 is approved.

### Ports (host co-existence)

| Service | Feed TCP (MessagePack) | Health HTTP |
|---------|------------------------|------------|
| hip-3 | `6002` | `6003` |
| deribit-btc (production) | `6103` | `6104` |
| **kraken-rs (this project)** | **`6203`** | **`6204`** |

Bind loopback by default (`127.0.0.1`). Require an explicit allow-non-loopback env (mirror siblings) before binding `0.0.0.0`.

### Env / binary naming (suggested)

- Binary: `kraken-feed`
- Env prefix: `KRAKEN_` (e.g. `KRAKEN_FEED_PORT=6203`, `KRAKEN_HEALTH_PORT=6204`, `KRAKEN_COUNTRY_CODE=ES`, `KRAKEN_FEED_LIVE=true`)
- Journal dir: `/var/lib/kraken-feed/journal`
- systemd unit: `deploy/kraken-feed.service` (do not touch deribit/hip-3 units)

---

## Org / git workflow

- Remote: `git@github.com:arathi-mercat/kraken-rs.git` (private)
- Default branch: `main`
- Work on feature branches; open PRs into `main`
- **Merge gate:** `cargo test --workspace` green
- Prefer small PRs in the order below (same cadence as deribit-btc)
- Never force-push destructive history to `main`; never update git config from automation

### Phased PR merge order

1. **`feat/scaffold`** — workspace `Cargo.toml`, empty `kraken-*` crates, LICENSE, README pointer to this plan, CI-ready `cargo test` (even if no logic yet).
2. **`feat/types-registry`** — `MarketKey` / registry / Spain universe filter types + unit tests (fixture JSON from AssetPairs ES sample).
3. **`feat/ws-metadata`** — REST AssetPairs client + WS v2 session (reconnect, desired-set) with recorded/fixture tests; live optional behind `KRAKEN_FEED_LIVE`.
4. **`feat/normalize-tcp`** — book/trades/ticker → `FeedEvent`; length-prefixed MessagePack TCP on `:6203`; health on `:6204`.
5. **`feat/persist`** — journal + ClickHouse schema/projections for `kraken_eu` (or chosen DB name).
6. **`feat/deploy-docs`** — systemd unit, env example, `docs/FEED_RUNTIME.md`, update `docs/STATUS.md`.

Optional later: `feat/futures-v2` only after product sign-off on eligibility strategy.

---

## Implementation notes for the next agent

### Spot WS v2

- Prefer **WebSocket v2**: `wss://ws.kraken.com/v2`
- Public channels of interest: book, trade, ticker (confirm exact channel names in current Kraken docs before coding)
- Subscription set must track registry diffs (subscribe new / unsubscribe removed)
- Handle reconnect: resubscribe desired set; do not assume upstream snapshot continuity without explicit book snapshot handling

### Normalization

- Preserve sibling semantics where possible (`FeedEvent` variants, fixed decimals, symbol registry ids) so downstream consumers familiar with hip-3/deribit can adapt quickly
- Map Kraken pair identity → stable internal `SymbolId`
- Count `unknown_symbols` metrics like siblings; `/readyz` should fail closed until registry is non-empty and WS desired-set is applied

### Testing

- Unit tests with checked-in AssetPairs / WS fixtures (do not require network for merge gate)
- Optional ignored live tests behind env flag
- Never commit API secrets (there should be none for public MD)

### Validation baseline (after live enable)

- Registry size ≈ live `AssetPairs?country_code=ES` online count
- Zero or explained `unknown_symbols_total`
- TCP client receives MessagePack for a liquid ES pair (e.g. `XBT/USD` or `XBT/EUR` — confirm `wsname` present under ES)
- Confirm **no** USDT pairs appear under ES filter (current public behavior); do not “fix” by merging global USDT into the Spain universe

---

## Research log (handoff)

| Topic | Finding | Confidence |
|-------|---------|------------|
| Spot Spain filter | `country_code=ES` on AssetPairs works and shrinks universe | High (live API) |
| ES vs global gap | 167 pairs missing for ES vs unfiltered | High (live API) |
| USDT on ES | No USDT-quoted pairs in ES AssetPairs | High (live API); re-check periodically |
| Futures geo filter | Public instruments list ignores country query params | High (live API) |
| EEA futures trading | Offered under MiFID II entity with questionnaire | High (Kraken support docs) |
| Spain perpetual classification | CNMV/CySEC narrative: perps / SQFs treated under CFD-style intervention | Medium–high (regulator/secondary reporting); not a Kraken API flag |
| v1 = spot-only | Best match for “Spain-tradeable” with public data only | Product recommendation |

**Uncertainty to keep explicit in STATUS:** this plan is **not legal advice**. “Valid to be traded in Spain” is approximated by Kraken’s public `country_code=ES` spot listing plus exclusion of futures until an eligibility source exists.

---

## Deliverables checklist for implementers

- [ ] Scaffold workspace and crates
- [ ] Spain spot universe filter + registry tests
- [ ] WS v2 session + metadata refresh
- [ ] Normalize + TCP `:6203` + health `:6204`
- [ ] Journal + ClickHouse
- [ ] Deploy docs / systemd (isolated from siblings)
- [ ] Keep this plan and `docs/STATUS.md` updated as PRs merge
