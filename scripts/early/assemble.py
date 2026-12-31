"""Read-only Early staging. Reconcile Actions artifacts before any key is available."""
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import stat
import subprocess
import sys
import time
import zipfile

ROOT = Path(__file__).resolve().parents[2]
CI = ROOT / "scripts/ci"
PAIR = runpy.run_path(str(CI / "verify-lab-pair.py"))
RUST = runpy.run_path(str(CI / "collect-rust-release.py"))
BRANCH = "feature/r423-independent-virtual-storage"
PROJECT = "desalvo/multi-backup"
REQUIRED = {"ci", "rc-qualification", "ci-policy-fast-r052", "expansion-requalification",
            "agid-evidence-contract", "operational-documentation", "native-adopted-installer-qualification"}
DISTROS = [f"{d}-el{v}" for d in ("rocky", "alma") for v in (8, 9, 10)]
DEBS = [f"debian-{v}-{a}" for v in (12, 13) for a in ("amd64", "arm64")]
BUILDS = {**RUST["GUI"], **RUST["AGENT"], **{"rc3-server-" + k: ".deb" if k in DEBS else ".rpm"
          for k in DISTROS + DEBS}}


def check(condition, msg):
    if not condition:
        raise ValueError(msg)


def api(route, dest=None):
    cmd = ["gh", "api", f"repos/{PROJECT}/" + route]
    if dest is None:
        return json.loads(subprocess.check_output(cmd, timeout=100))
    with dest.open("xb") as f:
        subprocess.run(cmd, stdout=f, check=True, timeout=480)


def head(sha):
    check(re.fullmatch("[a-f0-9]{40}", sha) and
          api("git/ref/heads/" + BRANCH)["object"]["sha"] == sha, "Branch advanced")


def select(runs, sha):
    result = {}
    for run in runs:
        if run["id"] == int(os.environ["GITHUB_RUN_ID"]):
            continue
        path = Path(run["path"]).stem
        check(path not in result and run["head_sha"] == sha and run["head_branch"] == BRANCH
              and run["event"] == "push" and run["repository"]["full_name"] == PROJECT
              and run["head_repository"]["full_name"] == PROJECT, "Wrong run identity")
        # On [full-ci] this standalone trigger deliberately delegates both
        # matrices to ci and rc-qualification. Verify both original ZIPs below.
        if (run["path"] == ".github/workflows/signed-candidate-packages.yml" and
                run["status"] == "completed" and run["conclusion"] == "skipped"):
            continue
        if run["status"] != "completed" or run["conclusion"] != "success":
            print("Waiting for", path, run["status"], run["conclusion"], flush=True)
            return None
        result[path] = run["id"]
    return result if REQUIRED <= result.keys() else None


def wait(sha):
    for _ in range(240):
        head(sha)
        page = api(f"actions/runs?head_sha={sha}&event=push&per_page=100")
        check(page["total_count"] == len(page["workflow_runs"]) < 100, "Incomplete workflow list")
        runs = select(page["workflow_runs"], sha)
        if runs:
            return runs
        time.sleep(60)
    raise RuntimeError("Other workflow(s) missing or unsuccessful. Retry after all gates pass.")


def records(run):
    result = {}
    for number in range(1, 11):
        page = api(f"actions/runs/{run}/artifacts?per_page=100&page={number}")
        for a in page["artifacts"]:
            check(a["name"] not in result, "Duplicate artifact")
            result[a["name"]] = a
        if len(result) == page["total_count"]:
            break
    check(len(result) == page["total_count"], "Incomplete artifact list")
    return result


def fetch(items, name, path):
    row = items[name]
    check(not row["expired"] and 0 < row["size_in_bytes"] <= 1024**3
          and re.fullmatch("sha256:[a-f0-9]{64}", row["digest"]), "Bad artifact")
    api(f'actions/artifacts/{int(row["id"])}/zip', path)
    with path.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    check(path.stat().st_size == row["size_in_bytes"] and "sha256:" + digest == row["digest"],
          "Actions digest mismatch")
    return digest


def unpack(src, folder, pattern, required=None):
    folder.mkdir(parents=True, exist_ok=True)
    names = set()
    with zipfile.ZipFile(src) as z:
        check(len(z.infolist()) <= 80 and sum(x.file_size for x in z.infolist()) <= 2**30, "Large ZIP")
        for item in z.infolist():
            name = item.filename
            check(name == item.orig_filename and re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_.+~-]*", name)
                  and name not in names and stat.S_IFMT(item.external_attr >> 16) in (0, stat.S_IFREG),
                  "Unsafe member")
            names.add(name)
            if re.fullmatch(pattern, name):
                with z.open(item) as source, (folder / name).open("xb") as dest:
                    shutil.copyfileobj(source, dest)
    if required:
        check(any(n.endswith(required) for n in names), "Required asset missing")


def choose(items, kinds):
    for n in sorted({int(m[1]) for name in items if (m := re.match(r"try-([1-9][0-9]*)-", name))}, reverse=True):
        if all(f"try-{n}-{kind}" in items for kind in kinds):
            return str(n)
    raise ValueError("No complete evidence attempt")


def reconcile(base, sha, runs, prod):
    pins, ids = {}, []
    for side, run, types, rows in [
        ("production", runs["ci"], PAIR["PRODUCTION"], prod),
        ("integrated", runs["rc-qualification"], PAIR["RC"]["RECEIPTS"], records(runs["rc-qualification"])),
    ]:
        attempt = choose(rows, types)
        ids.append([str(run), attempt])
        (base / side).mkdir()
        names = [f"try-{attempt}-{k}" for k in types]
        if side == "integrated":
            names.append(PAIR["BUNDLE"][:-4])
        for name in names:
            key = side + "/" + name + ".zip"
            pins[key] = fetch(rows, name, base / key)
    result = PAIR["verify"](base, sha, *ids, pins)
    return ids[0][1], dict(runs=runs, attempts=ids, digests=pins, laboratory=result)


def stage(work, sha):
    runs = wait(sha)
    prod = records(runs["ci"])
    attempt, report = reconcile(work, sha, runs, prod)
    stage = work / "stage"
    out = stage / "assets"
    out.mkdir(parents=True)
    trial = work / "integrated" / PAIR["BUNDLE"]
    with zipfile.ZipFile(trial) as z:
        for name in PAIR["RC"]["ASSETS"] | {"TECHNICAL-SCOPE.json", "TECHNICAL_RC.md", "SERVER_TRIAL_R614.md"}:
            public = name.replace("rust-preview-windows", "0.1.0-rc3-r652-windows")
            if public.endswith(".deb"):
                public = "multi-backup-rust-rc-0.1.0-rc3-r652-ubuntu24.04-amd64.deb"
            with z.open(name) as part, (out / public).open("xb") as dest:
                shutil.copyfileobj(part, dest)
    scope = json.loads((out / "TECHNICAL-SCOPE.json").read_bytes())
    # Private trial stays intact. Only the approved native payloads are staged.
    sources = {}
    for key, ext in BUILDS.items():
        if key.startswith("rust-only-") and ext in (".exe", ".dmg"):
            continue  # The matching native trial is separately verified by verify-lab-pair.
        path = work / (key + ".zip")
        sources[key] = fetch(prod, key, path)
        folder = stage / "packages" / key
        unpack(path, folder, r"multi-backup-[a-zA-Z0-9_.+~-]+[.](?:exe|zip|tar.gz|deb|rpm|pkg|dmg)", ext)
        files = list(folder.iterdir())
        check(any(p.name.endswith(ext) for p in files), "Empty native artifact")
        for f in files:
            if ext in (".deb", ".rpm"):
                check(f.name.endswith(ext) and f.stat().st_size > 0, "Invalid native package")
            elif key.startswith("rust-agent-") or ext == ".tar.gz":
                f.rename(out / f.name.replace("-preview-", "-0.1.0-rc3-r652-"))
            else:
                # The integrated installer with a verified per-file inventory wins.
                f.unlink()
        path.unlink()
    name = f"try-{attempt}-signed-candidate-package-matrix.zip"
    with zipfile.ZipFile(work / "production" / name) as z:
        matrix = json.loads(z.read("candidate-package-matrix.json"))["providers"]
    inventory = {arch: {} for arch in ("x86_64", "aarch64")}
    for arch in inventory:
        folder = work / arch
        for shard in range(6):
            key = f"try-{attempt}-rc3-elf-{arch}-{shard}"
            path = work / (key + ".zip")
            sources[key] = fetch(prod, key, path)
            unpack(path, folder, r"libmulti_backup_plugin_[a-z0-9_]+[.]so", ".so")
            path.unlink()
        target = stage / "modules" / arch
        target.mkdir(parents=True)
        for row in matrix:
            if row["arch"] != arch:
                continue
            provider = row["id"]
            check(re.fullmatch("[a-z0-9-]+", provider), "Invalid module ID")
            module = folder / ("libmulti_backup_plugin_" + provider.replace("-", "_") + ".so")
            check(hashlib.sha256(module.read_bytes()).hexdigest() == row["module_sha256"]
                  and set(scope["providers"][provider]["lab_qualified"]) == set(row["roles"]), "Unmatched module")
            module.rename(target / (provider + ".so"))
            inventory[arch][provider] = dict(roles=row["roles"], sha256=row["module_sha256"])
        check(len(inventory[arch]) == 90 and not list(folder.iterdir()), "Module set mismatch")
    (stage / "inventory.json").write_text(json.dumps(inventory, sort_keys=True))
    windows = work / "windows-input"
    windows.mkdir()
    sources["rc3-agent-files"] = fetch(prod, "rc3-agent-files", windows / "agent.zip")
    runpy.run_path(str(ROOT / "scripts/early/windows.py"))["prepare"](windows, stage)
    report.update(source=sha, channel="early-release", version="0.1.0-rc.3", revision=652,
                  production_qualified=False, artifacts=sources)
    (out / "RC3-evidence.json").write_text(json.dumps(report, indent=2, sort_keys=True))
    head(sha)


if __name__ == "__main__":
    stage(Path(sys.argv[1]).resolve(strict=True), os.environ["GITHUB_SHA"])
