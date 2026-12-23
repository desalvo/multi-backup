"""Cross-check two private pip-audit JSON reports and emit counts only."""
import json
import sys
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
    except (OSError, ValueError, TypeError, KeyError, AttributeError, RecursionError, OverflowError):
        print("Python audit incomplete or inconsistent. Private review required.")
        return 2
    print("Dependency advisories: runtime", len(runtime), "docs", len(docs))
    print("Shared package/version/advisory matches:", len(shared))
    print("Distinct package/version/advisory findings:", len(combined))
    print("Distinct findings without a reported fix version:", sum(not v for v in combined.values()))
    return int(bool(combined))


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
