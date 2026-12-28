#!/usr/bin/env python3
"""Generate the deterministic dataset shared by both isolated UI prototypes."""

from __future__ import annotations

import json
from pathlib import Path

OUTPUT = Path(__file__).with_name("benchmark-items.jsonl")
KINDS = (("coin", "Монета"), ("banknote", "Бона"), ("stamp", "Марка"))
ISSUERS = ("Россия", "Франция", "СССР", "Германия")


def build_records() -> list[dict[str, object]]:
    records: list[dict[str, object]] = []
    for index in range(10_000):
        kind_id, kind_label = KINDS[index % len(KINDS)]
        if index == 0:
            name = f"{kind_label} Ёлка {1900 + index % 126} №{index:05}"
        elif index == 1:
            name = f"{kind_label} Елка {1900 + index % 126} №{index:05}"
        else:
            name = f"{kind_label} {1900 + index % 126} №{index:05}"
        records.append(
            {
                "id": f"specimen-{index:05}",
                "kind": kind_id,
                "name": name,
                "issuer": ISSUERS[index % len(ISSUERS)],
                "year": 1900 + index % 126,
            }
        )
    return records


def main() -> None:
    records = build_records()
    OUTPUT.write_text(
        "".join(json.dumps(record, ensure_ascii=False, separators=(",", ":")) + "\n" for record in records),
        encoding="utf-8",
    )
    ids = {record["id"] for record in records}
    if len(records) != 10_000 or len(ids) != len(records):
        raise SystemExit("fixture count or identity check failed")
    if "Ёлка" not in str(records[0]["name"]) or "Елка" not in str(records[1]["name"]):
        raise SystemExit("fixture is missing its deterministic е/ё search pair")
    print(f"wrote {len(records)} unique deterministic records to {OUTPUT.name}")


if __name__ == "__main__":
    main()
