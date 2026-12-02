#!/usr/bin/env python3
"""Allowlisted public RustSec metadata only; never echo raw scanner output."""
import json
import re
import sys
from pathlib import Path


def summarize(component, report):
    if component not in {"rust", "rust-server", "rust-desktop"}:
        raise ValueError("invalid component")
    vulnerabilities = report["vulnerabilities"]["list"]
    warnings = report["warnings"]
    if not isinstance(vulnerabilities, list) or not isinstance(warnings, dict):
        raise ValueError("invalid report")
    if report["vulnerabilities"]["count"] != len(vulnerabilities):
        raise ValueError("inconsistent vulnerability count")
    rows = []
    groups = [("vulnerability", vulnerabilities)] + sorted(warnings.items())
    for category, entries in groups:
        if not re.fullmatch(r"[a-z_-]{1,32}", category) or not isinstance(entries, list):
            raise ValueError("invalid warning group")
        for entry in entries:
            package = entry["package"]
            name, version = package["name"], package["version"]
            if not re.fullmatch(r"[A-Za-z0-9_-]{1,128}", name):
                raise ValueError("invalid crate name")
            if not re.fullmatch(r"[0-9][A-Za-z0-9.+-]{0,80}", version):
                raise ValueError("invalid crate version")
            advisory = entry.get("advisory") or {}
            identifier = advisory.get("id", "NO-ADVISORY-ID")
            if not re.fullmatch(r"RUSTSEC-[0-9]{4}-[0-9]{4,8}|NO-ADVISORY-ID", identifier):
                raise ValueError("invalid advisory identifier")
            rows.append(f"{component}: {category} {identifier} {name} {version}")
    return sorted(set(rows))


def main():
    try:
        component, filename = sys.argv[1:]
        path = Path(filename)
        if path.stat().st_size > 32_000_000:
            raise ValueError("oversized report")
        rows = summarize(component, json.loads(path.read_text(encoding="utf-8")))
    except (OSError, ValueError, TypeError, KeyError, AttributeError):
        print("Rust audit report unavailable or invalid; review required", file=sys.stderr)
        return 2
    for row in rows:
        print(row)
    print(f"{component}: {len(rows)} distinct advisory/warning entries")
    return int(bool(rows))


if __name__ == "__main__":
    sys.exit(main())
