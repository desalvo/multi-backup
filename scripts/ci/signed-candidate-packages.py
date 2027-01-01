#!/usr/bin/env python3
"""Exercise all exact signed package candidates on Linux, without release keys.

Only disposable hosted fixtures; reports are CI evidence, not release approvals.
No task payloads, private signing key or installable binaries leave this lab.
"""
import argparse
import base64
import time
import hashlib
import json
import os
import platform
import runpy
import re
import shutil
import shlex
import subprocess
import stat
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SHARDS = 6
ROLES = {"b-in", "b-out", "r-in", "r-out"}
LOCAL_ONLY = {"afs", "icloud"}


def local_roles(name, roles):
    return sorted(set(roles) & {"b-out", "r-out"}) if name in LOCAL_ONLY else []


def scheduler_roles(name, roles):
    return sorted(set(roles) - set(local_roles(name, roles)))


def approval_roles(name, roles):
    return list(roles) + [r + "-isolated" for r in local_roles(name, roles)]
CHECKS = [
    "elf_full_relro_nx_stack_and_wx",
    "offline_catalog_matches_installed_and_signed_package",
    "wrong_sequence_and_wrong_catalog_pin_denied",
    "revoked_package_and_changed_envelope_denied",
    "untrusted_signature_denied",
    "unapproved_digest_denied",
    "modified_binary_denied",
    "install_and_native_probe",
    "installed_bytes_match",
    "duplicate_install_denied",
    "approved_removal_denied",
    "revoked_removal",
    "removed_package_absent",
    "admitted_role_routes_to_exact_native_worker",
    "invalid_request_denied_and_latched",
    "unadmitted_role_denied_before_worker",
    "wrong_pinned_module_digest_denied_before_worker",
    "revoked_module_denied_before_worker",
    "no_automatic_retry_after_failure",
    "local_only_roles_denied_to_scheduler_and_checked_on_local_route",
]
HEX = re.compile(r"[0-9a-f]{64}")
SHA = re.compile(r"[0-9a-f]{40}")


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def verify_elf(report):
    """GNU readelf -W -l -d. Require a shared object, full RELRO, NX stack and W^X."""
    lines = report.splitlines()
    segments = [s.split() for s in lines if s.lstrip().startswith(("LOAD ", "GNU_STACK ", "GNU_RELRO "))]
    stacks = [s for s in segments if s[0] == "GNU_STACK"]
    loads = [s for s in segments if s[0] == "LOAD"]
    require("Elf file type is DYN" in report and "BIND_NOW" in report and
            any(s[0] == "GNU_RELRO" for s in segments), "Missing ELF binding protection")
    require(len(stacks) == 1 and stacks[0][6:-1] == ["RW"], "Missing or executable stack")
    require(loads and all(len(s) >= 8 and not {"W", "E"} <= set("".join(s[6:-1])) for s in loads),
            "Missing or writable executable load segment")


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def write_json(path, value):
    path.write_text(json.dumps(value, sort_keys=True) + "\n", encoding="utf-8")
    path.chmod(0o600)


def run(args, *, denial=False):
    result = subprocess.run(
        [str(x) for x in args], cwd=ROOT, capture_output=True, timeout=180, check=False
    )
    if denial:
        require(result.returncode != 0, "Negative package case unexpectedly accepted")
    else:
        require(result.returncode == 0, f"Command failed: {args[0]} {result.stderr[-4000:]!r}")
    return result.stdout


def inventory():
    data = json.loads((ROOT / "docs/PLUGIN_DYNAMIC_MIGRATION.json").read_text())
    rows = {}
    for p in data["providers"]:
        name = p["id"]
        require(re.fullmatch(r"[a-z0-9-]+", name) and name not in rows, "Invalid provider ID")
        roles = sorted(p.get("dynamic_roles", p["roles"]))
        require(roles and len(roles) == len(set(roles)) and set(roles) <= ROLES, "Invalid roles")
        require(p["module"] == f"rust/plugins/{name}", "Unexpected module path")
        rows[name] = roles
    require(len(rows) == 90 and sum(map(len, rows.values())) == 284, "Inventory scope changed: review lab")
    return rows


def context():
    sha = run(["git", "rev-parse", "HEAD"]).decode().strip()
    require(SHA.fullmatch(sha) and sha == os.environ.get("GITHUB_SHA"), "Not exact CI source SHA")
    run_id = os.environ.get("GITHUB_RUN_ID", "")
    attempt = os.environ.get("GITHUB_RUN_ATTEMPT", "")
    require(run_id.isdigit() and attempt.isdigit(), "Missing CI run context")
    return {"source_sha": sha, "run_id": run_id, "run_attempt": attempt, "scope": "disposable_ci_signer"}


def routing(name, roles, sha, work, installed, pol, host, scheduler, policy, *, revoked=False):
    """Real scheduler -> broker -> exact native host. Negative requests only.

    The disposable wrapper is an observation point, not a replacement
    provider. It records only the role and SHA256 of the broker's private
    staged binary and then execs the actual native host. No payload logging.
    """
    marker = work / "worker-invocations"
    wrapper = work / "observed-native-host"
    wrapper.write_text(
        "#!/bin/sh\nset -eu\n"
        'test "$#" = 3 && test "$2" = --task-v2\n'
        'd=$(/usr/bin/sha256sum "$1")\n'
        'printf "%s %s\\n" "$3" "${d%% *}" >> ' + shlex.quote(str(marker)) + "\n"
        "exec " + shlex.quote(str(host)) + ' "$@"\n', encoding="utf-8"
    )
    wrapper.chmod(0o700)
    request = work / "malformed-request.json"
    write_json(request, {})
    request_sha = digest(request)
    if marker.exists():
        marker.unlink()
    tasks = []
    def task(role, label, pinned):
        return {"id": label, "enabled": True, "interval_seconds": 60,
                "plugin": name, "role": role, "module_sha256": pinned,
                "request": str(request), "request_sha256": request_sha,
                "timeout_seconds": 15, "repeat": False}
    for role in sorted(ROLES):
        tasks.append(task(role, "case-" + role, sha))
    wrong = "0" * 64 if sha != "0" * 64 else "1" * 64
    tasks.append(task(roles[0], "wrong-digest", wrong))
    cfg = work / ("revoked-schedule.json" if revoked else "routing-schedule.json")
    journal = work / ("revoked-journal.json" if revoked else "routing-journal.json")
    write_json(cfg, {"schema": 1, "tasks": tasks})
    args = [scheduler, cfg, journal, installed, pol, wrapper]
    scheduled = scheduler_roles(name, roles)
    expected = [] if revoked else [f"{role} {sha}" for role in scheduled]
    for _ in range(2):
        result = subprocess.run([str(x) for x in args], cwd=ROOT, capture_output=True,
                                timeout=120, check=False)
        require(result.returncode == 1, "Negative schedule did not fail closed")
        rows = json.loads(result.stdout)
        require(rows == [{"id": t["id"], "status": "blocked_reconciliation",
                          "attempt": 1} for t in tasks], "Incorrect durable denial or retry")
        launches = marker.read_text().splitlines() if marker.exists() else []
        require(launches == expected, "Unexpected worker invocation, module digest or retry")
        entries = json.loads(run([scheduler, "--inspect", journal]))
        require(len(entries) == len(tasks) and {e["id"] for e in entries} == {t["id"] for t in tasks}
                and all(e["status"] == "blocked_reconciliation" and e["attempt"] == 1
                        for e in entries), "Journal did not retain all exact denied attempts")
    require(digest(installed / name / "plugin.so") == sha, "Routing changed installed module")
    return {"admitted_roles_tested": scheduled if not revoked else [],
            "local_only_roles_denied_before_worker": local_roles(name, roles) if not revoked else [],
            "unadmitted_roles_tested": sorted(ROLES - set(roles)) if not revoked else [],
            "actual_worker_launches": len(expected), "revoked": revoked}


def local_routing(name, roles, sha, work, installed, pol, host, cli, policy):
    local = local_roles(name, roles)
    if not local:
        return {"local_roles_tested": [], "actual_worker_launches": 0, "missing_capability_launches": 0}
    marker = work / "worker-invocations"
    wrapper = work / "observed-native-host"
    request = work / "malformed-request.json"
    if marker.exists():
        marker.unlink()
    def invoke(role):
        return run([cli, "plugins", "dynamic-execute", "--module-root", installed,
                    "--policy", pol, "--module", name, "--role", role, "--host",
                    wrapper, "--request", request, "--timeout-seconds", "15", "--json"], denial=True)
    for role in local:
        invoke(role)
    expected = [f"{role} {sha}" for role in local]
    require(marker.read_text().splitlines() == expected,
            "Local isolated approval did not reach actual native worker")
    for role in local:
        reduced = json.loads(json.dumps(policy))
        reduced["approved"][name]["roles"].remove(role + "-isolated")
        write_json(pol, reduced)
        invoke(role)
        require(marker.read_text().splitlines() == expected,
                "Missing isolated capability reached worker")
    write_json(pol, policy)
    return {"local_roles_tested": local, "actual_worker_launches": len(local),
            "missing_capability_launches": 0}


HISTORY_DENIALS = [
    "uninitialized", "reinitialize", "check_ahead", "invalid_package", "stale_sequence",
    "same_sequence_different_pin", "wrong_channel", "state_locked", "state_alias",
    "state_corrupt", "state_hardlink", "state_permissions",
]
CHANGE_DENIALS = [
    "upgrade_as_rollback", "same_version", "downgrade_as_update", "wrong_confirmation",
    "revoked_target", "untrusted_installed_version", "active_lease", "wrong_previous", "failed_probe",
]


def exercise_history(work, inspector, config, request, key, target, expected):
    import fcntl
    state = work / "history"
    state.mkdir(mode=0o700)
    floor = state / "floor.json"
    cases = []

    def invoke(action, label=None, directory=state, sequence=7, changed=False):
        cmd = [inspector, f"--{action}-state", directory, config]
        if label:
            result = subprocess.run(cmd, cwd=ROOT, timeout=60, capture_output=True, check=False)
            require(result.returncode == 1 and not result.stdout and
                    result.stderr.strip() == b"Offline catalog verification failed", label)
            cases.append(label)
        else:
            report = json.loads(run(cmd))
            require(report == {**expected, "sequence": sequence, "read_only": not changed},
                    "Incorrect tracked catalog receipt")

    invoke("advance", "uninitialized")
    require(not floor.exists(), "Implicit state bootstrap")
    invoke("initialize", changed=True)
    require(floor.is_file() and not floor.is_symlink() and floor.stat().st_mode & 0o077 == 0,
            "Unsafe floor file")
    first = digest(floor)
    invoke("initialize", "reinitialize")
    invoke("advance")
    invoke("check")
    original = json.loads(Path(request["catalog"]).read_bytes())
    payload = json.loads(original["payload"])

    def newer(extra):
        source = work / "sequence.json"
        write_json(source, {**payload, "sequence": 8, "expires_at": payload["expires_at"] + extra})
        signature = run(["openssl", "pkeyutl", "-sign", "-inkey", key, "-rawin", "-in", source])
        catalog = work / f"catalog-next-{extra}.json"
        write_json(catalog, {"payload": source.read_text(encoding="utf-8"), "signature": signature.hex()})
        return {**request, "catalog": str(catalog), "catalog_sha256": digest(catalog), "sequence": 8}

    advanced = newer(0)
    write_json(config, advanced)
    invoke("check", "check_ahead")
    saved = target.read_bytes()
    target.write_bytes(saved + b" ")
    invoke("advance", "invalid_package")
    target.write_bytes(saved)
    require(first == digest(floor), "Rejected catalog moved floor")
    invoke("advance", sequence=8, changed=True)
    second = digest(floor)
    require(second != first, "Catalog sequence not persisted")
    write_json(config, request)
    invoke("advance", "stale_sequence")
    write_json(config, newer(1))
    invoke("advance", "same_sequence_different_pin")
    write_json(config, {**advanced, "channel": "early-release"})
    invoke("check", "wrong_channel")
    write_json(config, advanced)
    fd = os.open(state, os.O_DIRECTORY | os.O_RDONLY)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        invoke("advance", "state_locked")
    finally:
        os.close(fd)
    alias = work / "history-alias"
    alias.symlink_to(state, target_is_directory=True)
    invoke("check", "state_alias", directory=alias)
    require(second == digest(floor), "Rejected replay changed state")
    intact = floor.read_bytes()
    floor.write_bytes(intact[:-1])
    invoke("advance", "state_corrupt")
    require(floor.read_bytes() == intact[:-1], "Automatic corrupt floor recovery")
    floor.write_bytes(intact)
    link = work / "floor-link"
    os.link(floor, link)
    invoke("check", "state_hardlink")
    link.unlink()
    floor.chmod(0o644)
    invoke("advance", "state_permissions")
    floor.chmod(0o600)
    invoke("check", sequence=8)
    require(second == digest(floor) and cases == HISTORY_DENIALS, "Incomplete history validation")
    write_json(config, request)
    return {"floor_sha256": second, "advanced_catalog_sha256": advanced["catalog_sha256"],
            "sequence": 8, "history_denials": cases}


def exercise_changes(work, cli, host, installed, pol, policy, key, folder):
    import fcntl
    current = json.loads((folder / "manifest.json").read_bytes())
    name = current["id"]
    old = current["sha256"]
    source = work / "update-source"
    source.mkdir(mode=0o700)
    stage = source / name
    stage.mkdir(mode=0o700)
    # A disposable ELF metadata section makes a distinct real library, without
    # changing the provider's executable code or claiming a new product release.
    marker = work / "revision.txt"
    marker.write_bytes(b"CI lifecycle fixture")
    binary = stage / "plugin.so"
    run(["objcopy", "--add-section", f".mb_ci_revision={marker}", folder / "plugin.so", binary])
    binary.chmod(0o600)
    new = digest(binary)
    require(new != old, "Indistinguishable module fixture")
    cases = []

    def version(ver):
        write_json(stage / "manifest.json", {**current, "sha256": new, "version": ver})
        sig = stage / "manifest.sig"
        run(["openssl", "pkeyutl", "-sign", "-inkey", key, "-rawin", "-in",
             stage / "manifest.json", "-out", sig])
        sig.chmod(0o600)
        write_json(pol, {**policy, "approved": {name: {**policy["approved"][name],
                                                     "version": ver, "sha256": new}}})

    def change(action, previous, dest, label=None, confirmation=None, previous_arg=None, probe=host):
        command = [cli, "plugins", "dynamic-" + action, "--module-root", installed,
                   "--policy", pol, "--module", name, "--digest", dest, "--source-root",
                   source if dest == new else folder.parent, "--host", probe,
                   "--previous-digest", previous_arg or previous,
                   "--confirm-target", confirmation or f"{action.upper()}:{name}:{previous}:{dest}"]
        before = digest(pol)
        if label:
            denied = subprocess.run(command, cwd=ROOT, timeout=60, capture_output=True, check=False)
            require(denied.returncode == 2 and not denied.stdout and
                    denied.stderr.startswith(b"Multi Backup native archive error:"), label)
        else:
            result = run(command)
        require(before == digest(pol), "Trust policy changed in lifecycle")
        if label:
            require(digest(installed / name / "plugin.so") == previous, "Denial changed library")
            cases.append(label)
        else:
            require(json.loads(result) == {"id": name, "operation": action, "old_digest": previous,
                    "new_digest": dest, "requires_rescan": True}, "Incorrect lifecycle receipt")
            expected = stage if dest == new else folder
            for part in ("manifest.json", "manifest.sig", "plugin.so"):
                require(digest(installed / name / part) == digest(expected / part), "Partial replacement")

    version("0.1.1")
    change("rollback", old, new, "upgrade_as_rollback")
    version("0.1.0")
    change("update", old, new, "same_version")
    version("0.1.1")
    change("update", old, new)
    write_json(pol, policy)
    change("update", new, old, "downgrade_as_update")
    change("rollback", new, old, "wrong_confirmation", confirmation=f"UPDATE:{name}:{new}:{old}")
    write_json(pol, {**policy, "revoked_digests": [old]})
    change("rollback", new, old, "revoked_target")
    write_json(pol, policy)
    mf = installed / name / "manifest.json"
    saved = mf.read_bytes()
    write_json(mf, {**json.loads(saved), "version": "0.1.2"})
    change("rollback", new, old, "untrusted_installed_version")
    mf.write_bytes(saved)
    with (installed / ".mb-package-state/lock").open("rb") as lock:
        fcntl.flock(lock, fcntl.LOCK_SH | fcntl.LOCK_NB)
        change("rollback", new, old, "active_lease")
    wrong = "1" * 64 if "1" * 64 not in (old, new) else "2" * 64
    change("rollback", new, old, "wrong_previous", previous_arg=wrong,
           confirmation=f"ROLLBACK:{name}:{wrong}:{old}")
    change("rollback", new, old, "failed_probe", probe=Path("/usr/bin/false"))
    change("rollback", new, old)
    require(cases == CHANGE_DENIALS, "Missing change denial")
    return {"update_sha256": new, "rollback_sha256": digest(installed / name / "plugin.so"),
            "change_denials": cases}


def review_catalog(work, installed, policy_path, policy, key, folder, inspector):
    """Test the actual offline reader on the exact bytes installed by the broker."""
    manifest = json.loads((folder / "manifest.json").read_bytes())
    name = manifest["id"]
    package = {"schema": 1}
    for label, file in (("manifest", "manifest.json"), ("signature", "manifest.sig"),
                        ("library", "plugin.so")):
        package[label] = base64.b64encode((folder / file).read_bytes()).decode("ascii")
    blob = work / "envelope.json"
    write_json(blob, package)
    package_hash = digest(blob)
    target = work / ("mbp-" + package_hash + ".json")
    blob.rename(target)
    release = {k: v for k, v in manifest.items() if k != "library"}
    release.update(core_min="0.1.0", core_max_exclusive="0.2.0", channel="stable",
                   signer=policy["approved"][name]["signer"], package_sha256=package_hash,
                   package_bytes=target.stat().st_size)
    now = int(time.time())
    source = work / "payload.json"
    write_json(source, {"schema": 1, "sequence": 7, "issued_at": now,
                        "expires_at": now + 600, "releases": [release]})
    signature = run(["openssl", "pkeyutl", "-sign", "-inkey", key, "-rawin", "-in", source])
    catalog = work / "catalog.json"
    write_json(catalog, {"payload": source.read_text(encoding="utf-8"), "signature": signature.hex()})
    config = work / "inspect.json"
    request = {"policy": str(policy_path), "modules": str(installed), "packages": str(work),
               "catalog": str(catalog), "catalog_sha256": digest(catalog),
               "sequence": 7, "channel": "stable"}
    cmd = [inspector, config]
    write_json(config, request)
    report = json.loads(run(cmd))
    expected = {"sequence": 7, "read_only": True, "installation_authorized": False,
                "packages_checked": 1, "offers": [{"release": release, "status": "current",
                                                    "installed_version": manifest["version"]}]}
    require(report == expected, "Signed catalog does not match installed module")
    history = exercise_history(work, inspector, config, request, key, target, expected)

    def reject():
        result = subprocess.run(cmd, cwd=ROOT, timeout=60, capture_output=True, check=False)
        require(result.returncode == 1 and not result.stdout and
                result.stderr.strip() == b"Offline catalog verification failed",
                "Catalog denial missing, crashed or disclosed details")
    write_json(config, {**request, "sequence": 8})
    reject()
    wrong = "1" * 64 if request["catalog_sha256"] != "1" * 64 else "2" * 64
    write_json(config, {**request, "catalog_sha256": wrong})
    reject()
    write_json(config, request)
    # A separate policy fixture leaves the installed policy untouched.
    denied = work / "revoked-policy.json"
    write_json(denied, {**policy, "revoked_digests": [package_hash]})
    write_json(config, {**request, "policy": str(denied)})
    reject()
    write_json(config, request)
    with target.open("ab") as stream:
        stream.write(b" ")
    reject()
    require(digest(installed / name / "plugin.so") == manifest["sha256"]
            and digest(catalog) == request["catalog_sha256"], "Review modified trusted inputs")
    return {**history, "catalog_sha256": request["catalog_sha256"], "package_sha256": package_hash}


def expect_restore_denial(args):
    """Only the native CLI rejection counts. Never log paths or private output."""
    try:
        result = subprocess.run([str(x) for x in args], cwd=ROOT, capture_output=True,
                                timeout=180, check=False)
    except (OSError, subprocess.TimeoutExpired):
        raise RuntimeError("Archive rejection could not be verified") from None
    require(result.returncode == 2 and not result.stdout, "Expected a native archive rejection")


def restored_state(directory, name, files, source):
    folder = directory / name
    require(not directory.is_symlink() and not folder.is_symlink() and
            set(directory.iterdir()) == {folder} and
            set(folder.iterdir()) == {folder / item for item in files}, "Unexpected restore path")
    state = []
    for path in (directory, folder, *(folder / part for part in files)):
        meta = path.lstat()
        if path in (directory, folder):
            require(stat.S_ISDIR(meta.st_mode), "Unsafe restored directory")
        else:
            require(stat.S_ISREG(meta.st_mode) and meta.st_nlink == 1
                    and meta.st_mode & 0o077 == 0 and digest(path) == digest(source / path.name),
                    "Restored package changed or permissions too broad")
        state.append((meta.st_dev, meta.st_ino, meta.st_mode, meta.st_size, meta.st_ctime_ns))
    return state


def exercise_recovery(name, cli, host, work, source, policy, module_digest):
    """Recover the exact signed distribution, then install and probe a second time."""
    archive = work / "plugin.tar.gz.age"
    identity = work / "recovery.agekey"
    wrong = work / "other.agekey"
    for dest in (identity, wrong):
        run(["age-keygen", "-o", dest])
        dest.chmod(0o600)
    recipient = run(["age-keygen", "-y", identity]).decode("ascii").strip()
    run([cli, "archive", "create", "--source", source, "--prefix", name,
         "--recipient", recipient, "--output", archive])
    run([cli, "archive", "verify", "--archive", archive, "--identity", identity])
    recovered = work / "restored"
    extract = [cli, "archive", "extract", "--archive", archive, "--destination", recovered, "--identity"]
    expect_restore_denial([*extract, wrong])
    require(not os.path.lexists(recovered), "A wrong key published files")
    # Do not let a successful first chunk mask an interrupted archive.
    incomplete = work / "incomplete.tar.gz.age"
    shutil.copyfile(archive, incomplete)
    with incomplete.open("r+b") as out:
        out.truncate(incomplete.stat().st_size - 1)
    expect_restore_denial([cli, "archive", "extract", "--archive", incomplete,
                           "--destination", recovered, "--identity", identity])
    require(not os.path.lexists(recovered),
            "Truncated ciphertext published a destination")
    run([*extract, identity])
    folder = recovered / name
    files = ("manifest.json", "manifest.sig", "plugin.so")
    before = restored_state(recovered, name, files, source)
    expect_restore_denial([*extract, identity])
    require(restored_state(recovered, name, files, source) == before,
            "Refused replay changed recovered objects")
    replay = work / "second-install"
    replay.mkdir(mode=0o700)
    receipt = json.loads(run([cli, "plugins", "dynamic-install", "--module-root", replay,
        "--policy", policy, "--module", name, "--digest", module_digest, "--source-root", recovered,
        "--host", host, "--confirm-target", f"INSTALL:{name}:{module_digest}"]))
    require(receipt == {"id": name, "operation": "install", "old_digest": None,
                        "new_digest": module_digest, "requires_rescan": True},
            "Recovered package did not pass the native installer")
    for item in files:
        require(digest(replay / name / item) == digest(source / item), "Installed content mismatch")
    return {"ciphertext_sha256": digest(archive), "reinstalled_sha256": digest(replay / name / "plugin.so"),
            "restored_manifest_sha256": digest(folder / "manifest.json"),
            "wrong_key_rejected": True, "truncation_rejected": True, "overwrite_rejected": True}


def restored_routing(name, roles, sha, work, pol, cli, policy):
    """Check admission on the *recovered* copy, outside the scheduler and its journal.

    The wrapper produced by routing records the private staged digest before exec.
    Only malformed, inert requests are sent. The receipt measures dispatch, never
    a successful external operation. Check both sides of each policy change.
    """
    restored = work / "second-install"
    wrapper = work / "observed-native-host"
    marker = work / "worker-invocations"
    request = work / "malformed-request.json"
    initial = digest(pol)
    require(json.loads(request.read_bytes()) == {} and digest(restored / name / "plugin.so") == sha,
            "Unexpected post-recovery inputs")
    signer = policy["approved"][name]["signer"]
    observed = []
    marker.unlink(missing_ok=True)

    def invoke(role, config, admitted):
        write_json(pol, config)
        config_hash = digest(pol)
        run([cli, "plugins", "dynamic-execute", "--module-root", restored, "--policy", pol,
             "--module", name, "--role", role, "--host", wrapper, "--request", request,
             "--timeout-seconds", "15", "--json"], denial=True)
        if admitted:
            observed.append(f"{role} {sha}")
        require(marker.is_file() and marker.read_text().splitlines() == observed
                and digest(pol) == config_hash, "Restored worker or policy mismatch")

    try:
        for role in roles:
            invoke(role, policy, True)
            limited = json.loads(json.dumps(policy))
            granted = limited["approved"][name]["roles"]
            limited["approved"][name]["roles"] = [s for s in granted if s not in (role, role + "-isolated")]
            invoke(role, limited, False)
            invoke(role, dict(policy, revoked_signers=[signer]), False)
            invoke(role, dict(policy, revoked_digests=[sha]), False)
            invoke(role, policy, True)
    finally:
        write_json(pol, policy)
    require(digest(pol) == initial and digest(restored / name / "plugin.so") == sha,
            "Recovery test left different trust or module bytes")
    return {"tested_roles": list(roles), "module_sha256": sha, "signer_sha256": signer,
            "worker_launches": len(observed), "removed_role_denials": len(roles),
            "revoked_signer_denials": len(roles), "revoked_digest_denials": len(roles),
            "external_operations": 0}


def validate_restored_routing(row, roles):
    proof = row.get("restored_routing")
    expected = {"tested_roles": roles, "module_sha256": row["module_sha256"],
                "signer_sha256": row["signer_sha256"], "worker_launches": 2 * len(roles),
                "removed_role_denials": len(roles), "revoked_signer_denials": len(roles),
                "revoked_digest_denials": len(roles), "external_operations": 0}
    require(row["recovery"].get("truncation_rejected") is True
            and json.dumps(proof, sort_keys=True) == json.dumps(expected, sort_keys=True),
            "Missing or inconsistent restored role checks")


def native_suite(name):
    result = run(["cargo", "test", "--offline", "--locked", "--manifest-path", "rust/Cargo.toml",
                  "--lib", "-p", "multi-backup-plugin-" + name])
    summary = re.findall(rb"^test result: ok[.] (\d+) passed; 0 failed; (\d+) ignored; 0 measured; 0 filtered out;", result, re.M)
    require(len(summary) == 1 and int(summary[0][0]) > 0, "Empty or incomplete native plugin suite")
    return {"passed": int(summary[0][0]), "ignored": int(summary[0][1])}


def validate_recovery(reports):
    ciphertexts = set()
    for row in reports:
        proof = row.get("recovery", {})
        archive = proof.get("ciphertext_sha256")
        require(isinstance(archive, str) and HEX.fullmatch(archive) and archive not in ciphertexts
                and proof.get("reinstalled_sha256") == row["module_sha256"]
                and proof.get("restored_manifest_sha256") == row["manifest_sha256"]
                and proof.get("wrong_key_rejected") is True and proof.get("overwrite_rejected") is True,
                "Invalid or reused recovery evidence")
        ciphertexts.add(archive)
        suite = row.get("native_suite", {})
        require(type(suite.get("passed")) is int and suite["passed"] > 0
                and type(suite.get("ignored")) is int and suite["ignored"] >= 0,
                "Missing native provider tests")


def candidate(name, roles, arch, base, cli, host, scheduler, key, pub, meta, generations):
    work = base / name
    work.mkdir(mode=0o700)
    incoming = work / "incoming"
    installed = work / "installed"
    incoming.mkdir(mode=0o700)
    installed.mkdir(mode=0o700)
    folder = incoming / name
    folder.mkdir(mode=0o700)
    binary = folder / "plugin.so"
    lib = ROOT / "rust/target/release" / f"libmulti_backup_plugin_{name.replace('-', '_')}.so"
    require(lib.is_file() and not lib.is_symlink(), f"Missing actual module {name}")
    verify_elf(run(["env", "LC_ALL=C", "readelf", "-W", "-l", "-d", lib]).decode("utf-8"))
    shutil.copyfile(lib, binary)
    binary.chmod(0o600)
    sha = digest(binary)
    signer = hashlib.sha256(pub).hexdigest()
    manifest = {"id": name, "version": "0.1.0", "abi": 1, "os": "linux",
                "arch": arch, "library": "plugin.so", "sha256": sha, "roles": roles}
    mf = folder / "manifest.json"
    sig = folder / "manifest.sig"
    write_json(mf, manifest)
    run(["openssl", "pkeyutl", "-sign", "-inkey", key, "-rawin", "-in", mf, "-out", sig])
    sig.chmod(0o600)
    original_sig = sig.read_bytes()
    require(len(original_sig) == 64, "Not an Ed25519 detached signature")
    approval = {"version": "0.1.0", "sha256": sha, "signer": signer, "roles": approval_roles(name, roles)}
    policy = {"schema": 1, "keys": [pub.hex()], "approved": {name: approval},
              "revoked_signers": [], "revoked_digests": []}
    pol = work / "policy.json"
    write_json(pol, policy)
    prefix = [cli, "plugins"]
    common = ["--module-root", installed, "--policy", pol, "--module", name, "--digest", sha]
    install = prefix + ["dynamic-install"] + common + [
        "--source-root", incoming, "--host", host, "--confirm-target", f"INSTALL:{name}:{sha}"
    ]
    remove = prefix + ["dynamic-remove"] + common + ["--confirm-target", f"REMOVE:{name}:{sha}"]

    # All negatives precede real installation. Require absence, not merely nonzero exit.
    sig.write_bytes(bytes([original_sig[0] ^ 1]) + original_sig[1:])
    run(install, denial=True)
    require(not (installed / name).exists(), "Tampered signature installed")
    sig.write_bytes(original_sig)

    write_json(pol, {**policy, "approved": {}})
    run(install, denial=True)
    require(not (installed / name).exists(), "Unapproved module installed")
    write_json(pol, policy)

    with binary.open("r+b") as stream:
        original = stream.read(1)
        require(len(original) == 1, "Empty library")
        stream.seek(0)
        stream.write(bytes([original[0] ^ 1]))
    run(install, denial=True)
    require(not (installed / name).exists(), "Tampered library installed")
    with binary.open("r+b") as stream:
        stream.write(original)
    require(digest(binary) == sha, "Fixture restoration failed")

    if local_roles(name, roles):
        ordinary = json.loads(json.dumps(policy))
        ordinary["approved"][name]["roles"] = roles
        write_json(pol, ordinary)
        run(install, denial=True)
        require(not (installed / name).exists(), "Ordinary write approval installed isolated module")
        write_json(pol, policy)
    policy_sha = digest(pol)
    receipt = json.loads(run(install))
    require(receipt == {"id": name, "operation": "install", "old_digest": None,
                        "new_digest": sha, "requires_rescan": True}, "Unexpected install receipt")
    require(digest(pol) == policy_sha, "Installer mutated trust policy")
    for filename in ("manifest.json", "manifest.sig", "plugin.so"):
        src, dst = folder / filename, installed / name / filename
        require(dst.is_file() and not dst.is_symlink() and digest(src) == digest(dst),
                "Installed bytes differ from package")
        require(dst.stat().st_mode & 0o077 == 0, "Installed package permissions unsafe")
    recovery = exercise_recovery(name, cli, host, work, folder, pol, sha)
    reviewed = review_catalog(work, installed, pol, policy, key, folder,
                              cli.with_name("multi-backup-plugin-catalog"))
    require(digest(pol) == policy_sha, "Review changed trust policy")
    reviewed.update(exercise_changes(work, cli, host, installed, pol, policy, key, folder))
    require(digest(pol) == policy_sha, "Rollback left an unexpected policy")
    run(install, denial=True)
    require(digest(installed / name / "plugin.so") == sha, "Duplicate changed installed bytes")
    run(remove, denial=True)
    require(digest(installed / name / "plugin.so") == sha, "Approved package removed")
    route = routing(name, roles, sha, work, installed, pol, host, scheduler, policy)
    local = local_routing(name, roles, sha, work, installed, pol, host, cli, policy)
    replay = restored_routing(name, roles, sha, work, pol, cli, policy)
    versioned = {}
    if name in generations["ROLES"]:
        print(f"Testing native full and incremental lab recovery {arch} {name}", flush=True)
        versioned["versioned_lab"] = generations["exercise"](meta, name, cli, host, work)
        require(digest(work / "second-install" / name / "plugin.so") == sha,
                "Recovered module changed during lab exercise")
    require(digest(pol) == policy_sha, "Scheduler modified authorization policy")
    write_json(pol, {**policy, "revoked_digests": [sha]})
    revoked_sha = digest(pol)
    revoked = routing(name, roles, sha, work, installed, pol, host, scheduler, policy, revoked=True)
    require(revoked["actual_worker_launches"] == 0 and digest(pol) == revoked_sha,
            "Revoked routing changed authorization or launched a worker")
    receipt = json.loads(run(remove))
    require(receipt == {"id": name, "operation": "remove", "old_digest": sha,
                        "new_digest": None, "requires_rescan": True}, "Unexpected removal receipt")
    require(not (installed / name).exists(), "Revoked package still installed")
    result = {**reviewed, **versioned, "restored_routing": replay, "recovery": recovery, "id": name, "roles": roles, "arch": arch, "os": "linux", "abi": 1,
              "module_sha256": sha, "manifest_sha256": digest(mf), "signer_sha256": signer,
              "checks": CHECKS, "negative_routing": route, "negative_local_routing": local,
              "revoked_worker_launches": revoked["actual_worker_launches"]}
    shutil.rmtree(work)
    return result


def build_shard(args, rows, meta):
    require(os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted"
            and os.environ.get("GITHUB_ACTIONS") == "true", "Disposable hosted CI only")
    require(platform.system() == "Linux" and platform.machine() == args.arch, "Wrong native runner")
    require(0 <= args.shard < SHARDS, "Invalid shard")
    names = sorted(rows)[args.shard::SHARDS]
    packages = ["-p" + f"multi-backup-plugin-{name}" for name in names]
    subprocess.run(["cargo", "build", "--release", "--locked", "--manifest-path",
                    "rust/Cargo.toml", *packages], cwd=ROOT, check=True, timeout=1800)
    subprocess.run(["cargo", "build", "--locked", "--manifest-path", "rust/Cargo.toml",
                    "--bin", "multi-backup-native", "--bin", "multi-backup-plugin-host",
                    "--bin", "multi-backup-signed-scheduler", "--bin", "multi-backup-plugin-catalog"],
                   cwd=ROOT, check=True, timeout=900)
    cli = ROOT / "rust/target/debug/multi-backup-native"
    host = ROOT / "rust/target/debug/multi-backup-plugin-host"
    scheduler = ROOT / "rust/target/debug/multi-backup-signed-scheduler"
    subprocess.run(["cargo", "test", "--locked", "--manifest-path", "rust/Cargo.toml",
                    "--lib", "--no-run", *packages], cwd=ROOT, check=True, timeout=900)
    lab = runpy.run_path(str(ROOT / "scripts/ci/lab-role-data.py"))
    generations = runpy.run_path(str(ROOT / "scripts/ci/lab-generations.py"))
    suites = {name: native_suite(name) for name in names}
    with tempfile.TemporaryDirectory(prefix="mb-package-ci-") as tmp:
        base = Path(tmp).resolve()
        base.chmod(0o700)
        key = base / "ephemeral-ed25519.pem"
        run(["openssl", "genpkey", "-algorithm", "ED25519", "-out", key])
        key.chmod(0o600)
        der = run(["openssl", "pkey", "-in", key, "-pubout", "-outform", "DER"])
        require(len(der) == 44, "Unexpected Ed25519 public key encoding")
        pub = der[-32:]
        results = []
        for name in names:
            results.append(candidate(name, rows[name], args.arch, base, cli, host, scheduler, key, pub, meta, generations))
            row = results[-1]
            row["native_suite"] = suites[name]
            row["role_archives"] = {role: lab["exercise"](cli, lab["binding"](meta, row, role))
                                    for role in rows[name]}
            lab["sign"](meta, row, key, pub)
            print(f"PASS signed package lifecycle {args.arch} {name}", flush=True)
    args.output.mkdir(parents=True, exist_ok=True)
    report = args.output / f"package-{args.arch}-{args.shard}.json"
    require(not report.exists(), "Report already exists")
    write_json(report, {**meta, "schema": 3, "arch": args.arch,
                        "shard": args.shard, "providers": results})


def validate_catalog_pins(reports):
    # Each descriptor contains a unique (provider, native target) and each
    # package a signed, target-specific manifest. Pins cannot be shared.
    for field in ("catalog_sha256", "package_sha256"):
        values = [row.get(field) for row in reports]
        require(all(isinstance(value, str) and HEX.fullmatch(value) for value in values),
                "Missing catalog or package digest")
        require(len(set(values)) == len(reports), "Reused catalog or package digest")


def validate_lifecycle(reports):
    for row in reports:
        require(row.get("history_denials") == HISTORY_DENIALS and row.get("change_denials") == CHANGE_DENIALS
                and type(row.get("sequence")) is int and row["sequence"] == 8,
                "Incomplete lifecycle evidence")
        require(row.get("rollback_sha256") == row.get("module_sha256")
                and row.get("update_sha256") != row.get("module_sha256")
                and row.get("advanced_catalog_sha256") != row.get("catalog_sha256"),
                "Unexpected lifecycle digests")
    for field in ("floor_sha256", "advanced_catalog_sha256", "update_sha256", "rollback_sha256"):
        values = [r.get(field) for r in reports]
        require(all(isinstance(v, str) and HEX.fullmatch(v) for v in values)
                and len(set(values)) == len(reports), "Missing or reused lifecycle digest")


def check_row(r, arch, rows, seen):
    name = r["id"]
    require(all(type(n) is int for n in (r["abi"], r["revoked_worker_launches"],
                r["negative_routing"]["actual_worker_launches"],
                r["negative_local_routing"]["actual_worker_launches"],
                r["negative_local_routing"]["missing_capability_launches"]))
            and r["negative_routing"]["revoked"] is False, "Invalid counter or revocation type")
    require((arch, name) not in seen and r["arch"] == arch and r["os"] == "linux"
            and r["abi"] == 1 and r["roles"] == rows[name] and r["checks"] == CHECKS,
            "Incorrect per-provider evidence")
    require(all(HEX.fullmatch(r[k]) for k in ("module_sha256", "manifest_sha256", "signer_sha256")),
            "Missing exact evidence digests")
    scheduled = scheduler_roles(name, rows[name])
    local = local_roles(name, rows[name])
    require(r["negative_routing"] == {"admitted_roles_tested": scheduled,
            "local_only_roles_denied_before_worker": local,
            "unadmitted_roles_tested": sorted(ROLES - set(rows[name])),
            "actual_worker_launches": len(scheduled), "revoked": False}
            and r["negative_local_routing"] == {"local_roles_tested": local,
            "actual_worker_launches": len(local), "missing_capability_launches": 0}
            and r["revoked_worker_launches"] == 0, "Incorrect routing evidence")
    validate_restored_routing(r, rows[name])
    seen.add((arch, name))


def package_matrix(reports, rows, meta):
    validate_catalog_pins(reports)
    validate_lifecycle(reports)
    validate_recovery(reports)
    for row in reports:
        validate_restored_routing(row, rows[row["id"]])
    for key in ("module_sha256", "manifest_sha256"):
        require(len({row[key] for row in reports}) == len(reports), "Reused package identity")
    tested = sum(len(row["restored_routing"]["tested_roles"]) for row in reports)
    return {**meta, "restored_role_checks": tested, "restored_pre_worker_denials": 3 * tested,
               "truncation_denials": len(reports), "schema": 3,
               "package_recoveries": len(reports),
               "native_tests": sum(row["native_suite"]["passed"] for row in reports),
               "native_ignored": sum(row["native_suite"]["ignored"] for row in reports),
               "stateful_catalogs": len(reports), "updates": len(reports), "rollbacks": len(reports),
               "history_denials": len(HISTORY_DENIALS) * len(reports),
               "change_denials": len(CHANGE_DENIALS) * len(reports),
               "catalog_packages_checked": len(reports),
               "catalog_negative_checks": 4 * len(reports),
               "providers_per_arch": 90, "admitted_roles_per_arch": 284,
               "scheduled_roles_per_arch": sum(len(scheduler_roles(n, r)) for n, r in rows.items()),
               "local_only_roles_per_arch": sum(len(local_roles(n, r)) for n, r in rows.items()),
               "negative_scheduler_dispatches": 2 * sum(len(scheduler_roles(n, r)) for n, r in rows.items()),
               "negative_local_dispatches": 2 * sum(len(local_roles(n, r)) for n, r in rows.items()),
               "negative_worker_dispatches": 2 * sum(map(len, rows.values())),
               "production_qualified": False, "providers": reports}


def aggregate(args, rows, meta):
    paths = sorted(args.input.rglob("package-*.json"))
    require(len(paths) == SHARDS * 2, "Incomplete package matrix")
    seen = set()
    shards = set()
    reports = []
    decode = runpy.run_path(str(ROOT / "scripts/ci/verify-technical-rc.py"))["decode"]
    for path in paths:
        require(not path.is_symlink() and path.is_file() and path.stat().st_size <= 524288,
                "Invalid shard input")
        doc = decode(path.read_bytes())
        require(all(doc.get(k) == v for k, v in meta.items()) and doc.get("schema") == 3,
                "Mixed source, run or trust scope")
        arch, shard = doc["arch"], doc["shard"]
        require(arch in ("x86_64", "aarch64") and type(shard) is int and 0 <= shard < SHARDS,
                "Invalid architecture or shard")
        require((arch, shard) not in shards, "Duplicate shard")
        shards.add((arch, shard))
        expected = sorted(rows)[shard::SHARDS]
        require([r["id"] for r in doc["providers"]] == expected, "Incomplete or reordered shard")
        for r in doc["providers"]:
            check_row(r, arch, rows, seen)
            reports.append(r)
    require(seen == {(a, p) for a in ("x86_64", "aarch64") for p in rows}, "Missing provider package")
    args.output.mkdir(parents=True, exist_ok=True)
    verifier = runpy.run_path(str(ROOT / "scripts/ci/trial-sbom.py"))
    keys = verifier["cohort"](reports, rows, SHARDS)
    generations = runpy.run_path(str(ROOT / "scripts/ci/lab-generations.py"))
    generations["check"](meta, reports)
    print("PASS 118 lab-only roles, 70 full/incremental pairs and six offline virtual media recoveries")
    print("PASS signed per-role archive challenges on both native architectures")
    write_json(args.output / "candidate-package-matrix.json", package_matrix(reports, rows, meta))
    print("PASS isolated signing cohorts", keys, "across both architectures")
    print("PASS 568 restored role checks, 1704 pre-worker denials and 180 incomplete archive denials")
    print("PASS 180 encrypted package restores, independent reinstalls and native suites")
    print("PASS 180 tracked catalogs and native update/rollback cycles")
    print("PASS 180 exact catalogs and 720 offline rejection cases")
    print("PASS 180/180 independently installed signed candidate packages; not production signing")
    print("PASS 560 scheduler + 8 isolated local exact native negative dispatches; all pre-admission denial/no-retry checks")


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser()
    parser.add_argument("--arch", choices=("x86_64", "aarch64"))
    parser.add_argument("--shard", type=int)
    parser.add_argument("--input", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows, meta = inventory(), context()
    if args.input is not None:
        require(args.arch is None and args.shard is None, "Choose one mode")
        aggregate(args, rows, meta)
    else:
        require(args.arch is not None and args.shard is not None, "Missing shard arguments")
        build_shard(args, rows, meta)


if __name__ == "__main__":
    main()
