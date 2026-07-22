#!/usr/bin/env python3
"""Compare the append-only journal with kraken_eu.feed_events."""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import urllib.parse
import urllib.request
from pathlib import Path


def journal_summary(path: Path) -> dict:
    root = Path(__file__).resolve().parents[1]
    result = subprocess.run(
        ["cargo", "run", "--quiet", "-p", "kraken-journal", "--bin", "journal-summary", "--", str(path)],
        cwd=root,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode:
        raise RuntimeError(result.stderr.strip() or "journal-summary failed")
    return json.loads(result.stdout)


def clickhouse_query(sql: str) -> str:
    host = os.environ.get("CLICKHOUSE_HOST", "127.0.0.1")
    port = os.environ.get("CLICKHOUSE_HTTP_PORT", "8123")
    database = os.environ.get("CLICKHOUSE_DATABASE", "kraken_eu")
    query = f"{sql} FORMAT JSONEachRow"
    url = f"http://{host}:{port}/?{urllib.parse.urlencode({'database': database})}"
    request = urllib.request.Request(url, data=query.encode(), method="POST")
    user = os.environ.get("CLICKHOUSE_USER")
    password = os.environ.get("CLICKHOUSE_PASSWORD")
    if user is not None:
        import base64

        token = base64.b64encode(f"{user}:{password or ''}".encode()).decode()
        request.add_header("Authorization", f"Basic {token}")
    with urllib.request.urlopen(request, timeout=15) as response:
        return response.read().decode()


def clickhouse_summary() -> dict:
    rows = clickhouse_query(
        "SELECT count() AS count, min(sequence) AS min_sequence, "
        "max(sequence) AS max_sequence FROM feed_events"
    )
    totals = json.loads(rows)
    grouped = clickhouse_query(
        "SELECT event, count() AS count FROM feed_events GROUP BY event ORDER BY event"
    )
    event_counts = {row["event"]: int(row["count"]) for row in map(json.loads, grouped.splitlines())}
    grouped = clickhouse_query(
        "SELECT symbol, count() AS count FROM feed_events GROUP BY symbol ORDER BY symbol"
    )
    symbol_counts = {row["symbol"]: int(row["count"]) for row in map(json.loads, grouped.splitlines())}
    total = totals
    return {
        "count": int(total["count"]),
        "min_sequence": int(total["min_sequence"]) if total["min_sequence"] is not None else None,
        "max_sequence": int(total["max_sequence"]) if total["max_sequence"] is not None else None,
        "event_counts": event_counts,
        "symbol_counts": symbol_counts,
    }


def compare(left: dict, right: dict) -> list[str]:
    failures = []
    for key in ("count", "min_sequence", "max_sequence", "event_counts", "symbol_counts"):
        if left[key] != right[key]:
            failures.append(f"{key}: journal={left[key]!r} clickhouse={right[key]!r}")
    return failures


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("journal", type=Path)
    parser.add_argument("--json", action="store_true", help="emit machine-readable output")
    args = parser.parse_args()

    try:
        journal = journal_summary(args.journal)
        clickhouse = clickhouse_summary()
    except Exception as error:  # operational tool: retain actionable context
        print(f"reconciliation failed: {error}", file=sys.stderr)
        return 2

    failures = compare(journal, clickhouse)
    result = {"journal": journal, "clickhouse": clickhouse, "match": not failures, "differences": failures}
    if args.json:
        print(json.dumps(result, sort_keys=True))
    else:
        print(json.dumps(result, indent=2, sort_keys=True))
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
