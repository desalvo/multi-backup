#!/usr/bin/env python3
"""Emit only strictly validated Bandit rule/severity counts; fail closed."""
import json
import re
import sys
from collections import Counter
from pathlib import Path

MAX_REPORT = 32_000_000
SEVERITIES = {"MEDIUM", "HIGH"}


def summarize(report, scanner_rc):
    if type(scanner_rc) is not int or scanner_rc not in (0, 1):
        raise ValueError("scanner execution failed")
    if not isinstance(report, dict):
        raise ValueError("report unavailable")
    errors = report["errors"]
    results = report["results"]
    if not isinstance(errors, list) or errors or not isinstance(results, list):
        raise ValueError("incomplete scan")
    # Require positive scan coverage, but never output metrics keys or paths.
    metrics = report["metrics"]
    total = metrics["_totals"]
    if type(total["loc"]) is not int or total["loc"] <= 0:
        raise ValueError("empty scan")
    counts = Counter()
    for entry in results:
        rule = entry["test_id"]
        severity = entry["issue_severity"]
        if not isinstance(rule, str) or not re.fullmatch(r"B[0-9]{3}", rule):
            raise ValueError("invalid rule")
        if not isinstance(severity, str) or severity not in SEVERITIES:
            raise ValueError("unexpected severity")
        counts[(rule, severity)] += 1
    if bool(results) != (scanner_rc == 1):
        raise ValueError("inconsistent scanner exit")
    return sorted(counts.items())


def main():
    try:
        filename, raw_rc = sys.argv[1:]
        path = Path(filename)
        if path.stat().st_size > MAX_REPORT:
            raise ValueError("oversized report")
        rows = summarize(json.loads(path.read_text(encoding="utf-8")), int(raw_rc))
    except (OSError, ValueError, TypeError, KeyError, AttributeError):
        print("Bandit report unavailable or incomplete; private review required")
        return 2
    for (rule, severity), count in rows:
        print(f"Bandit: {rule} {severity} {count}")
    print(f"Bandit medium/high findings: {sum(count for _, count in rows)}")
    return int(bool(rows))


if __name__ == "__main__":
    sys.exit(main())
