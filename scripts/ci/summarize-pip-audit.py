"""Cross-check two private pip-audit JSON reports and emit counts only."""
import json
import os
import sys
from datetime import UTC, date, datetime
from pathlib import Path

from packaging.requirements import Requirement
from packaging.utils import canonicalize_name
from packaging.version import Version

ROOT = Path(__file__).resolve().parents[2]
MANIFESTS = ("requirements.txt", "requirements-docs.txt")
MAX_REPORT = 32_000_000


def require(condition):
    if not condition:
        raise ValueError("incomplete audit")


def unique_keys(items):
    result = {}
    for key, value in items:
        require(key not in result)
        result[key] = value
    return result


def summarize(report, scanner_rc, requirements):
    require(type(scanner_rc) is int and scanner_rc in (0, 1))
    deps = report["dependencies"]
    require(isinstance(deps, list) and deps and report["fixes"] == [])
    versions = {}
    findings = {}
    for dep in deps:
        require(isinstance(dep, dict) and "skip_reason" not in dep)
        name = canonicalize_name(dep["name"], validate=True)
        require(name not in versions)
        version = Version(dep["version"])
        versions[name] = version
        require(isinstance(dep["vulns"], list))
        for advisory in dep["vulns"]:
            identifier = advisory["id"]
            require(isinstance(identifier, str) and identifier.strip())
            key = (name, version, identifier)
            require(key not in findings)
            if key == RC_KEY:
                require(dep["version"] == "13.0.0" and advisory.get("aliases") == [RC_ALIAS])
            fixes = advisory["fix_versions"]
            require(isinstance(fixes, list))
            findings[key] = frozenset(Version(fix) for fix in fixes)
    direct = set()
    for line in requirements.splitlines():
        line = line.partition("#")[0].strip()
        if not line:
            continue
        req = Requirement(line)
        require(req.url is None)
        if req.marker and not req.marker.evaluate():
            continue
        name = canonicalize_name(req.name)
        require(name in versions and versions[name] in req.specifier)
        direct.add(name)
    require(direct and bool(findings) == (scanner_rc == 1))
    return findings


# MB-58, approved 2026-12-23, extended to the RC3 Early offline wheel 2026-12-31. Candidate branch only.
RC_REF = "refs/heads/feature/r423-independent-virtual-storage"
RC_FIRST = date(2026, 12, 23)
RC_END = date(2027, 1, 6)  # exclusive, UTC
RC_KEY = ("pillow", Version("13.0.0"), "CVE-2026-137940")
RC_ALIAS = "GHSA-rr9w-vmjp-9cg9"


def current_release_unchanged():
    # pip-audit includes requests. Recheck the latest stable release independently
    # of the resolver's Python version and the scanner's advisory cache.
    import requests

    try:
        with requests.get("https://pypi.org/pypi/pillow/json", timeout=15,
                          allow_redirects=False, stream=True) as response:
            require(response.status_code == 200)
            raw = bytearray()
            for chunk in response.iter_content(65536):
                raw.extend(chunk)
                require(len(raw) <= MAX_REPORT)
            data = json.loads(raw, object_pairs_hook=unique_keys)
    except requests.RequestException:
        return False
    info = data["info"]
    if info["name"].lower() != "pillow" or info["version"] != "13.0.0":
        return False
    alerts = data["vulnerabilities"]
    return (isinstance(alerts, list) and len(alerts) == 1
            and alerts[0]["id"] == RC_ALIAS and alerts[0]["aliases"] == [RC_KEY[2]]
            and alerts[0]["fixed_in"] == [] and alerts[0]["withdrawn"] is None)


def no_direct_use():
    # A conservative source tripwire, not a proof of absence of dynamic calls.
    def fail(error):
        raise error

    for directory, dirs, files in os.walk(ROOT, onerror=fail):
        if ".git" in dirs:
            dirs.remove(".git")
        for filename in files:
            path = Path(directory) / filename
            if path.suffix in (".py", ".pyw") and path != Path(__file__).resolve():
                source = path.read_bytes().lower()
                if b"imagemath" in source or b"_imagingmath" in source:
                    return False
    return True


def rc_accepted(runtime, docs, today):
    return (os.environ.get("GITHUB_REPOSITORY") == "desalvo/multi-backup"
            and os.environ.get("GITHUB_REF") == RC_REF
            and os.environ.get("GITHUB_EVENT_NAME") in ("push", "workflow_dispatch")
            and RC_FIRST <= today < RC_END
            and runtime == docs == {RC_KEY: frozenset()}
            and no_direct_use() and current_release_unchanged())


def main(args):
    try:
        require(len(args) == 4)
        reports = []
        for i, manifest in enumerate(MANIFESTS):
            path = Path(args[2*i])
            require(not path.is_symlink() and path.is_file() and 0 < path.stat().st_size <= MAX_REPORT)
            report = json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_keys)
            requirements = (ROOT / manifest).read_text(encoding="utf-8")
            reports.append(summarize(report, int(args[2*i + 1]), requirements))
        runtime, docs = reports
        shared = runtime.keys() & docs.keys()
        require(all(runtime[k] == docs[k] for k in shared))
        combined = {**runtime, **docs}
        accepted = rc_accepted(runtime, docs, datetime.now(UTC).date())
    except (OSError, ValueError, TypeError, KeyError, AttributeError, RecursionError, OverflowError):
        print("Python audit incomplete or inconsistent. Private review required.")
        return 2
    print("Dependency advisories: runtime", len(runtime), "docs", len(docs))
    print("Shared package/version/advisory matches:", len(shared))
    print("Distinct package/version/advisory findings:", len(combined))
    print("Distinct findings without a reported fix version:", sum(not v for v in combined.values()))
    if accepted:
        print(f"::warning::MB-58 temporary RC acceptance: 1. Expires {RC_END} UTC. Production blocked.")
        return 0
    return int(bool(combined))


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
