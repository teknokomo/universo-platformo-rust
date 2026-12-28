#!/usr/bin/env python3
"""Fast traceability check for the current collections change and spec."""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPEC = ROOT / "docs/specs/collections-mvp/spec.md"
SPEC_RU = ROOT / "docs/specs/collections-mvp/spec.ru.md"
SCENARIO_FILES = (
    ROOT / "docs/changes/collections-desktop-foundation/scenarios.md",
    ROOT / "docs/changes/distribution-package-v1/scenarios.md",
)
TASK_FILES = (
    ROOT / "docs/changes/collections-desktop-foundation/tasks.md",
    ROOT / "docs/changes/distribution-package-v1/tasks.md",
)
REGISTRY = ROOT / "docs/invariants/regression-registry.md"

REQ = re.compile(r"\bREQ-COLL-(\d{3})\b")
SCN = re.compile(r"\bSCN-COLL-(\d{3})\b")
TASK = re.compile(r"\bTASK-COLL-(\d{3})\b")
PKG_TASK = re.compile(r"\bTASK-PKG-(\d{3})\b")
REG = re.compile(r"\bREG-COLL-(\d{3})\b")


def fail(message: str) -> None:
    print(f"spec check: {message}", file=sys.stderr)
    raise SystemExit(1)


def ids(pattern: re.Pattern[str], text: str, prefix: str) -> set[str]:
    return {f"{prefix}{item}" for item in pattern.findall(text)}


def main() -> None:
    spec = SPEC.read_text(encoding="utf-8")
    spec_ru = SPEC_RU.read_text(encoding="utf-8")
    scenarios = "\n".join(path.read_text(encoding="utf-8") for path in SCENARIO_FILES)
    tasks = "\n".join(path.read_text(encoding="utf-8") for path in TASK_FILES)
    registry = REGISTRY.read_text(encoding="utf-8")
    requirements = ids(REQ, spec, "REQ-COLL-")
    if len(requirements) != 12:
        fail(f"expected 12 requirements, found {len(requirements)}")
    requirement_headings = re.findall(r"(?m)^## (REQ-COLL-\d{3}) — ", spec)
    if len(requirement_headings) != len(set(requirement_headings)) or set(requirement_headings) != requirements:
        fail("English requirement headings are duplicate or malformed")
    translated_requirements = ids(REQ, spec_ru, "REQ-COLL-")
    if translated_requirements != requirements:
        fail("English and Russian requirement IDs differ")
    scenario_ids = ids(SCN, scenarios, "SCN-COLL-")
    if len(scenario_ids) != 16:
        fail(f"expected 16 acceptance scenarios, found {len(scenario_ids)}")
    scenario_headings = re.findall(r"(?m)^## (SCN-COLL-\d{3}) — ", scenarios)
    if len(scenario_headings) != len(set(scenario_headings)) or set(scenario_headings) != scenario_ids:
        fail("scenario headings are duplicate or malformed")
    for path, document in ((SPEC, spec), (SPEC_RU, spec_ru)):
        refs = ids(SCN, document, "SCN-COLL-")
        for start, end in re.findall(
            r"`SCN-COLL-(\d{3})`(?: through |–)`SCN-COLL-(\d{3})`", document
        ):
            if int(start) > int(end):
                fail(f"{path.name} has a reversed scenario range")
            refs.update(f"SCN-COLL-{index:03d}" for index in range(int(start), int(end) + 1))
        if refs != scenario_ids:
            fail(f"{path.name} scenario references differ from the accepted scenarios")
    task_ids = ids(TASK, tasks, "TASK-COLL-")
    if len(task_ids) != 12:
        fail(f"expected 12 collections tasks, found {len(task_ids)}")
    package_task_ids = ids(PKG_TASK, tasks, "TASK-PKG-")
    if len(package_task_ids) != 3:
        fail(f"expected 3 package tasks, found {len(package_task_ids)}")
    package_task_headings = re.findall(r"\|\s*(TASK-PKG-\d{3})\s*\|", tasks)
    if len(package_task_headings) != len(set(package_task_headings)) or set(package_task_headings) != package_task_ids:
        fail("package task IDs are duplicate or malformed")
    task_headings = re.findall(r"\|\s*(TASK-COLL-\d{3})\s*\|", tasks)
    if len(task_headings) != len(set(task_headings)) or set(task_headings) != task_ids:
        fail("task IDs are duplicate or malformed")
    registry_ids = ids(REG, registry, "REG-COLL-")
    if len(registry_ids) != 5:
        fail(f"expected 5 regression rules, found {len(registry_ids)}")
    registry_headings = re.findall(r"\|\s*(REG-COLL-\d{3})\s*\|", registry)
    if len(registry_headings) != len(set(registry_headings)) or set(registry_headings) != registry_ids:
        fail("regression IDs are duplicate or malformed")

    sections = re.split(r"(?m)^## (SCN-COLL-\d{3}) — .+$", scenarios)
    scenario_sections = {
        sections[i]: sections[i + 1]
        for i in range(1, len(sections) - 1, 2)
    }
    if set(scenario_sections) != scenario_ids:
        fail("scenario headings are not unique or sections are malformed")
    referenced_requirements: set[str] = set()
    for scenario_id, body in scenario_sections.items():
        refs_line = next((line for line in body.splitlines() if line.startswith("Requirements:")), "")
        refs = ids(REQ, refs_line, "REQ-COLL-")
        if not refs or not refs <= requirements:
            fail(f"{scenario_id} has missing or unknown requirement references")
        referenced_requirements.update(refs)
        for keyword in ("Given", "When", "Then"):
            if not re.search(rf"(?m)^{keyword} ", body):
                fail(f"{scenario_id} is missing a {keyword} clause")
    if referenced_requirements != requirements:
        fail("one or more requirements have no acceptance scenario")

    task_rows = [
        line for line in tasks.splitlines() if TASK.search(line) or PKG_TASK.search(line)
    ]
    for row in task_rows:
        refs = ids(SCN, row, "SCN-COLL-")
        if not refs or not refs <= scenario_ids:
            fail(f"task row has missing or unknown scenario references: {row}")

    registry_rows = [line for line in registry.splitlines() if REG.search(line)]
    for row in registry_rows:
        refs = ids(SCN, row, "SCN-COLL-")
        if not refs or not refs <= scenario_ids:
            fail(f"regression row has missing or unknown scenario references: {row}")

    print(
        "spec check: OK "
        f"({len(requirements)} requirements, {len(scenario_ids)} scenarios, "
        f"{len(task_ids) + len(package_task_ids)} tasks, {len(registry_ids)} regression rules)"
    )


if __name__ == "__main__":
    main()
