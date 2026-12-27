#!/usr/bin/env python3
"""Manually approved PVE/PBS lab only. Never boot, overwrite or remove a guest.

The unprivileged checkout submits only identities. An independently installed
copy runs as root with fixed paths and rechecks every artifact before use.
The CLI stages and probes signed modules into a new private runtime.
"""
import hashlib
import json
import os
import re
import stat
import subprocess
import sys
import tempfile
import time
from datetime import datetime
from pathlib import Path

CONFIG = Path("/etc/multi-backup/pve-pbs-field-lab.json")
TOOLS = Path("/usr/local/libexec/multi-backup-field")
HELPER = TOOLS / "pve-pbs-real-field-r205.py"
STATE = Path("/var/lib/multi-backup-field")
CLI = "multi-backup-native"
HOST = "multi-backup-plugin-host"
ACCESS = "YES_ISOLATED_PVE_PBS_TEST_GUESTS"
PATH = "/usr/sbin:/usr/bin:/sbin:/bin"
PROVIDERS = ("proxmox", "pbs")
KINDS = {"vm": "qemu", "ct": "lxc"}
WORKER_ERROR = b"Multi Backup native archive error: Dynamic plugin task failed or interrupted"
# Each provider command has a tighter deadline than the signed worker.
TASK = 1200
OPERATION = 300


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def unique(pairs):
    result = dict(pairs)
    require(len(pairs) == len(result), "Ambiguous JSON")
    return result


def decode(raw):
    return json.loads(raw, object_pairs_hook=unique)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def protected(path, *, folder=False, tool=False):
    """Reject mutable ancestors, links and non-private profile directories."""
    path = Path(path)
    require(path.is_absolute() and path.resolve(strict=True) == path, "Noncanonical field path")
    for parent in path.parents:
        info = parent.lstat()
        require(info.st_uid == 0 and not info.st_mode & 0o022, "Untrusted ancestor")
    info = path.lstat()
    require(info.st_uid == 0 and not info.st_mode & (0o6022 if tool else 0o6077),
            "Insecure field owner or permissions")
    if folder:
        require(stat.S_ISDIR(info.st_mode), "Expected private directory")
    else:
        require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and info.st_size > 0,
                "Invalid field file")
        if not tool and path != CONFIG:
            require(not path.parent.stat().st_mode & 0o077, "Private parent required")
    return path


def private_json(path):
    p = protected(path)
    require(p.stat().st_size <= 65536, "Oversized private input")
    obj = decode(p.read_bytes())
    require(isinstance(obj, dict), "Expected JSON object")
    return obj


def invoke(args, timeout=60, payload=None):
    """Keep operator data, native diagnostics and provider responses off CI logs."""
    with tempfile.TemporaryFile() as output, tempfile.TemporaryFile() as errors:
        result = subprocess.run([str(s) for s in args], stdout=output, stderr=errors, timeout=timeout,
                                input=payload, stdin=subprocess.DEVNULL if payload is None else None,
                                check=False)
        output.seek(0)
        errors.seek(0)
        result.stdout, result.stderr = output.read(4_194_305), errors.read(4096)
        return result


def run(args, timeout=60, payload=None):
    result = invoke(args, timeout, payload)
    require(result.returncode == 0 and len(result.stdout) <= 4_194_304, "Field command failed")
    return result.stdout.decode().strip()


def refusal(cmd):
    # The worker deliberately suppresses provider-specific failure details.
    # Require the CLI to reach the worker. Syntax, policy and timeout failures
    # never count. The caller must independently verify unchanged state.
    result = invoke(cmd, TASK + 30)
    require(result.returncode == 2 and result.stderr.strip() == WORKER_ERROR
            and not result.stdout, "Missing signed worker refusal")


def receipt(cmd):
    result = decode(run(cmd, TASK + 30))
    require(isinstance(result, dict), "Expected a native receipt")
    return result


def matches(data, **expected):
    require(all(type(data.get(k)) is type(v) and data[k] == v for k, v in expected.items()),
            "Native receipt does not match the authorized operation")


def init_store(cli, store, public):
    store.mkdir(mode=0o700)
    # This command emits text, unlike the plugin commands.
    text = run([cli, "storage", "init", "--root", store, "--recipient", public, "--compressor", "zstd"])
    require(text == "Initialized age-encrypted chunk store (zstd); legacy archives untouched",
            "Unexpected storage init output")


def validate_ids(c):
    sources = set()
    targets = set()
    for kind in KINDS:
        snap = c["pbs_" + kind]
        stamp = snap["time"]
        require(re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z", stamp),
                "Invalid PBS timestamp")
        datetime.strptime(stamp, "%Y-%m-%dT%H:%M:%SZ")
        src, dst = c["source_" + kind + "_id"], c["new_" + kind + "_id"]
        for value in (src, dst, snap["source_vmid"], snap["new_vmid"]):
            require(type(value) is int and 100 <= value <= 999999999, "Invalid VMID")
        sources.update((src, snap["source_vmid"]))
        targets.update((dst, snap["new_vmid"]))
    require(c["source_vm_id"] != c["source_ct_id"] and
            c["pbs_vm"]["source_vmid"] != c["pbs_ct"]["source_vmid"] and
            len(targets) == 4 and not targets & sources, "Overlapping guest reservations")
    for name in ("node", "backup_storage", "restore_storage", "pbs_storage"):
        require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,63}", c[name]) and ".." not in c[name],
                "Invalid node or storage identifier")
    require(c["pbs_storage"] not in (c["backup_storage"], c["restore_storage"]),
            "Separate PBS storage required")
    return targets


def roles(provider, archive):
    normal = {"b-in", "r-out"}
    extra = {"r-out-guest"}
    if provider == "proxmox":
        extra.add("b-in-vzdump")
        if archive:
            normal.update(("b-out", "r-in"))
    return normal, extra


def check_roles(provider, archive, manifest, policy, expected):
    normal, extra = roles(provider, archive)
    matches(manifest, id=provider, sha256=expected, library="plugin.so")
    approval = policy["approved"][provider]
    matches(approval, sha256=expected)
    require(normal <= set(manifest["roles"]) and normal | extra <= set(approval["roles"]),
            "Missing field roles or separate local operation approval")


def stage(cli, host, root, source, policy, provider, expected, archive):
    """Install from the approved package pool, never load the checkout library."""
    require(0 < OPERATION < TASK <= 1800, "Invalid field deadlines")
    root.mkdir(mode=0o700)
    result = receipt([cli, "plugins", "dynamic-install", "--module", provider,
                      "--module-root", root, "--source-root", source, "--policy", policy,
                      "--host", host, "--digest", expected,
                      "--confirm-target", f"INSTALL:{provider}:{expected}", "--json"])
    matches(result, id=provider, operation="install", new_digest=expected, requires_rescan=True)
    module = root / provider
    require(digest(module / "plugin.so") == expected, "Installed plugin differs from exact build")
    check_roles(provider, archive, decode((module / "manifest.json").read_bytes()),
                decode(policy.read_bytes()), expected)
    return ["--module-root", root, "--policy", policy, "--host", host, "--timeout-seconds", str(TASK)]


def alias(cli, runtime, name, *args):
    provider = "pbs" if name.startswith("pbs-") else "proxmox"
    return [cli, "plugins", name, *args, *runtime[provider], "--json"]


def pbs_request(cli, runtime, base, role, payload):
    path = base / ("pbs-" + role + ".json")
    with path.open("x", encoding="utf-8") as request:
        os.fchmod(request.fileno(), 0o600)
        json.dump(payload, request, default=str)
    return [cli, "plugins", "dynamic-execute", "--module", "pbs", "--role", role,
            "--request", path, *runtime["pbs"], "--json"]


def cluster():
    rows = decode(run(["pvesh", "get", "/cluster/resources", "--type", "vm", "--output-format", "json"]))
    require(isinstance(rows, list) and 0 < len(rows) <= 100000, "No trustworthy cluster inventory")
    inventory = {}
    for row in rows:
        number = row["vmid"]
        require(type(number) is int and number not in inventory and row["type"] in KINDS.values(),
                "Ambiguous cluster inventory")
        inventory[number] = row
    return inventory


def source_check(c, kind, inventory):
    source = c["source_" + kind + "_id"]
    matches(inventory[source], type=KINDS[kind], node=c["node"])
    config = run(["qm" if kind == "vm" else "pct", "config", source])
    tags = re.findall(r"^tags:[ \t]*(.*)$", config, re.MULTILINE)
    require(len(tags) == 1 and "mb-field-fixture" in re.split(r"[,;\s]+", tags[0]),
            "Untagged guest is never a disposable fixture")


def volume_list(storage):
    rows = decode(run(["pvesm", "list", storage, "--content", "backup", "--output-format", "json"]))
    require(isinstance(rows, list) and len(rows) <= 100000, "Invalid backup media inventory")
    volumes = {r["volid"]: r for r in rows}
    require(len(volumes) == len(rows), "Ambiguous volume inventory")
    return volumes


def pbs_volume(c, kind):
    snap = c["pbs_" + kind]
    return f"{c['pbs_storage']}:backup/{kind}/{snap['source_vmid']}/{snap['time']}"


def preflight(c, targets):
    require(run(["hostname", "-s"]) == c["node"], "Wrong PVE node")
    for name in ("qm", "pct", "qmrestore", "pvesh", "pvesm", "age", "age-keygen", "proxmox-backup-client"):
        binary = Path("/usr/sbin" if name in ("pvesm", "pct", "qm", "qmrestore") else "/usr/bin") / name
        require(binary.is_file() and os.access(binary, os.X_OK), "Missing field prerequisite")
    inventory = cluster()
    require(not targets & inventory.keys(), "Reserved guest ID already in use")
    for storage in {c["backup_storage"], c["restore_storage"], c["pbs_storage"]}:
        status = decode(run(["pvesh", "get", f"/nodes/{c['node']}/storage/{storage}/status",
                             "--output-format", "json"]))
        require(status["enabled"] in (True, 1) and status["active"] in (True, 1), "Inactive lab storage")
        if storage == c["pbs_storage"]:
            matches(status, type="pbs")
    pbs = volume_list(c["pbs_storage"])
    for kind in KINDS:
        source_check(c, kind, inventory)
        snap = c["pbs_" + kind]
        row = pbs[pbs_volume(c, kind)]
        require(row.get("vmid", snap["source_vmid"]) == snap["source_vmid"], "Wrong PBS VMID")
    disk = private_json(c["pbs_source_config"])
    require(disk["snapshot"] == pbs_volume(c, "vm").split(":backup/", 1)[1] and
            re.fullmatch(r"[A-Za-z0-9_.-]+\.img\.fidx", disk["filename"]) and
            re.fullmatch(r"[a-f0-9]{64}", disk["sha256"]) and disk["expected_bytes"] > 0
            and disk["tls_fingerprint"], "Unpinned PBS fixture")
    protected(disk["password_file"])
    matches(private_json(c["pve_api_config"]), provider="proxmox")
    return disk


def backup_start(cli, runtime, c, kind):
    guest = c["source_" + kind + "_id"]
    storage = c["backup_storage"]
    return alias(cli, runtime, "pve-start-backup", "--config-json", c["pve_api_config"],
                 "--node", c["node"], "--guest-kind", KINDS[kind], "--guest-id", guest,
                 "--storage", storage, "--mode", "snapshot", "--confirm-remote-backup",
                 f"{KINDS[kind]}:{guest}:snapshot:{storage}", "--operation-timeout-seconds", 60)


def media_command(cli, runtime, c, kind, base, task, volume, size, sha):
    return alias(cli, runtime, "pve-media-backup", "--config-json", c["pve_api_config"],
                 "--node", c["node"], "--guest-kind", KINDS[kind],
                 "--guest-id", c["source_" + kind + "_id"], "--storage", c["backup_storage"],
                 "--upid", task, "--volid", volume, "--sha256", sha, "--bytes", size,
                 "--root", base / "store", "--identity", base / "identity",
                 "--label", "field-pve-" + kind)


def backup(cli, runtime, c, kind, base):
    guest, storage, node = c["source_" + kind + "_id"], c["backup_storage"], c["node"]
    before = volume_list(storage)
    inventory = cluster()
    source_check(c, kind, inventory)
    require(c["new_" + kind + "_id"] not in inventory, "Destination changed before backup")
    # Only the signed launcher can start vzdump. It requires a separate
    # b-in-vzdump approval, sets remove=0, and never retries a POST.
    start = receipt(backup_start(cli, runtime, c, kind))
    matches(start, provider="proxmox", node=node, guest_id=guest, guest_kind=KINDS[kind],
            mode="snapshot", storage=storage, task_accepted=True, archive_verified=False)
    task = start["upid"]
    require(re.fullmatch(r"UPID:" + re.escape(node) + r":[A-Za-z0-9._:@!-]{1,500}", task)
            and ":vzdump:" in task, "Unexpected PVE task")
    deadline = time.monotonic() + TASK
    while time.monotonic() < deadline:
        status = receipt([cli, "plugins", "pve-task-status", "--config-json", c["pve_api_config"],
                          "--node", node, "--upid", task, "--json"])
        matches(status, provider="proxmox", upid=task)
        if status["finished"] is True:
            matches(status, state="stopped", remote_task_ok=True)
            break
        matches(status, state="running", finished=False)
        time.sleep(3)
    else:
        raise RuntimeError("Inspect unfinished provider task before retry")
    after = volume_list(storage)
    prefix = f"{storage}:backup/vzdump-{KINDS[kind]}-{guest}-"
    suffix = ".vma.zst" if kind == "vm" else ".tar.zst"
    new = [v for v in after.keys() - before.keys() if v.startswith(prefix) and v.endswith(suffix)]
    require(len(new) == 1, "Missing or ambiguous new PVE media")
    volume = new[0]
    name = volume.split(":backup/", 1)[1]
    require(re.fullmatch(r"[a-zA-Z0-9_.-]+", name) and ".." not in name, "Unsafe media name")
    path = Path(run(["pvesm", "path", volume]))
    info = path.lstat()
    require(path.is_absolute() and path.resolve(strict=True) == path and path.name == name and
            stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and
            0 < info.st_size == after[volume]["size"] <= 1 << 40, "Invalid PVE media")
    result = receipt(media_command(cli, runtime, c, kind, base, task, volume, info.st_size, digest(path)))
    matches(result, provider="proxmox", guest_kind=KINDS[kind], vmid=guest, archive=name,
            encrypted=True, bytes=info.st_size, restore_new_guest_certified=False)
    require(re.fullmatch("[0-9a-f]{64}", result["id"]), "Invalid encrypted backup ID")
    return result["id"]


def guest_command(cli, runtime, c, kind, base, snapshot=None):
    storage = c["restore_storage"]
    if snapshot is not None:
        dest = c["new_" + kind + "_id"]
        return alias(cli, runtime, "pve-restore-new-guest",
                     "--root", base / "store", "--identity", base / "identity", "--id", snapshot,
                     "--new-guest-id", dest, "--storage", storage, "--stage-root", base / "guest-stage",
                     "--confirm-new-guest", f"{KINDS[kind]}:{dest}:{storage}",
                     "--operation-timeout-seconds", OPERATION)
    snap = c["pbs_" + kind]
    dest = snap["new_vmid"]
    return alias(cli, runtime, "pbs-restore-new-pve-guest",
                 "--source-storage", c["pbs_storage"], "--kind", kind,
                 "--source-vmid", snap["source_vmid"], "--snapshot-time", snap["time"],
                 "--new-vmid", dest, "--destination-storage", storage,
                 "--confirm-new-guest", f"{kind}:{dest}:{storage}",
                 "--operation-timeout-seconds", OPERATION)


def stopped(node, kind, dest):
    matches(cluster()[dest], type=KINDS[kind], node=node)
    program = "qm" if kind == "vm" else "pct"
    config = run([program, "config", dest])
    flags = re.findall(r"^onboot:[ \t]*(.*)$", config, re.MULTILINE)
    require(config and flags in ([], ["0"]) and run([program, "status", dest]) == "status: stopped",
            "New guest may be running or scheduled to start")
    return config


def restore_guest(cli, runtime, c, kind, base, snapshot=None):
    snap = c["pbs_" + kind]
    dest = snap["new_vmid"] if snapshot is None else c["new_" + kind + "_id"]
    cmd = guest_command(cli, runtime, c, kind, base, snapshot)
    require(dest not in cluster(), "Target is no longer available")
    result = receipt(cmd)
    if snapshot is not None:
        matches(result, provider="proxmox", backup_id=snapshot, guest_kind=KINDS[kind],
                source_id=c["source_" + kind + "_id"], new_guest_id=dest, storage=c["restore_storage"],
                created_new_guest=True, guest_started=False, boot_verified=False, guest_data_verified=False)
    else:
        matches(result, provider="pbs", source_storage=c["pbs_storage"], source_volid=pbs_volume(c, kind),
                kind=kind, source_vmid=snap["source_vmid"], new_vmid=dest,
                destination_storage=c["restore_storage"], native_pve_guest_created=True,
                guest_boot_verified=False, guest_content_verified=False, age_roundtrip_verified=False)
    config = stopped(c["node"], kind, dest)
    refusal(cmd)
    require(stopped(c["node"], kind, dest) == config, "Guest changed after duplicate attempt")


def offline_disk(cli, runtime, c, profile, base):
    args = {"root": base / "pbs-store", "identity": base / "identity"}
    created = receipt(pbs_request(cli, runtime, base, "b-in", {
        **args, "profile": c["pbs_source_config"], "label": "field-pbs-real-vm-disk"}))
    matches(created, plugin="pbs", direction="b-in", verified=True, encrypted=True,
            bytes=profile["expected_bytes"])
    require(re.fullmatch("[a-f0-9]{64}", created["id"]), "Invalid PBS backup ID")
    dest = base / "recovered"
    cmd = pbs_request(cli, runtime, base, "r-out", {
        **args, "id": created["id"], "destination": dest, "confirm": f"NEW-VIRTUAL-RECOVERY:pbs:{dest}"})
    restored = receipt(cmd)
    matches(restored, plugin="pbs", direction="r-out", verified=True, create_only=True,
            offline_only=True, bytes=created["bytes"], guest_boot_certified=False)
    image = dest / "pbs" / profile["snapshot"].encode().hex() / profile["filename"]
    require(image.is_file() and image.stat().st_size == created["bytes"] and
            digest(image) == profile["sha256"], "PBS image readback failed")
    refusal(cmd)
    require(digest(image) == profile["sha256"], "PBS image changed on duplicate attempt")


def archive_commands(cli, runtime, c, base, public, name, profile, existing=None):
    shared = ["--config", c["pve_archive_profile"], "--filename", name, "--identity", base / "identity"]
    if existing is None:
        confirm = (f"NEW-PVE-ARCHIVE:{c['node']}:{profile['storage']}:"
                   f"{profile['archive_dev']}:{profile['archive_ino']}:{name}")
        return alias(cli, runtime, "pve-archive-backup", *shared, "--source", base / "source",
                     "--recipient", public, "--confirm-target", confirm)
    return alias(cli, runtime, "pve-archive-recover", *shared,
                 "--expected-bytes", existing["ciphertext_bytes"],
                 "--expected-sha256", existing["ciphertext_sha256"],
                 "--destination", base / "archive-recovered")


def archive_trial(cli, runtime, c, base, public):
    profile = private_json(c["pve_archive_profile"])
    matches(profile, node=c["node"], storage=c["backup_storage"])
    name = f"mb-field-{c['run_id']}-{c['run_attempt']}.tar.gz.age"
    target = Path(profile["storage_path"]) / "multi-backup-archives" / name
    marker = Path(str(target) + ".sha256")
    require(not os.path.lexists(target) and not os.path.lexists(marker), "Archive already exists")
    src = base / "source"
    src.mkdir(mode=0o700)
    original = src / "fixture.bin"
    original.write_bytes(os.urandom(1048576))
    put = archive_commands(cli, runtime, c, base, public, name, profile)
    output = receipt(put)
    matches(output, plugin="proxmox", direction="b-out", filename=name, encrypted=True,
            create_only=True, independent_readback=True, native_vzdump=False)
    require(target.stat().st_size == output["ciphertext_bytes"] and
            digest(target) == output["ciphertext_sha256"], "PVE archive readback failed")
    checksum = digest(marker)
    restore = archive_commands(cli, runtime, c, base, public, name, profile, output)
    matches(receipt(restore), plugin="proxmox", direction="r-in", create_only=True,
            age_authenticated=True, native_guest_restored=False,
            ciphertext_sha256=output["ciphertext_sha256"])
    recovered = base / "archive-recovered/multi-backup/pve-archive/fixture.bin"
    require(digest(recovered) == digest(original), "PVE archive recovery mismatch")
    for cmd in (put, restore):
        refusal(cmd)
        require(digest(recovered) == digest(original) and digest(marker) == checksum and
                digest(target) == output["ciphertext_sha256"], "PVE archive changed after duplicate")


def installed_runtime(c, base, hashes):
    cli = protected(TOOLS / CLI, tool=True)
    host = protected(TOOLS / HOST, tool=True)
    for binary in (cli, host):
        require(os.access(binary, os.X_OK) and digest(binary) == hashes[binary.name],
                "Installed CLI or module host differs from local build")
    runtime = {}
    for provider in PROVIDERS:
        module_dir = protected(c[provider + "_signed_module_root"], folder=True)
        policy = protected(c[provider + "_signed_policy"])
        protected(module_dir / provider, folder=True)
        for f in ("manifest.json", "manifest.sig", "plugin.so"):
            protected(module_dir / provider / f)
        runtime[provider] = stage(cli, host, base / provider, module_dir, policy, provider,
                                  hashes[provider], bool(c.get("pve_archive_profile")))
    return cli, runtime


def field(c, hashes, base):
    targets = validate_ids(c)
    cli, runtime = installed_runtime(c, base, hashes)
    disk = preflight(c, targets)
    inventory = receipt([cli, "plugins", "virtualization-inventory", "--config-json",
                         c["pve_api_config"], "--json"])
    matches(inventory, provider="proxmox", read_only=True)
    for kind, guest_kind in KINDS.items():
        guest = str(c["source_" + kind + "_id"])
        rows = [r for r in inventory["items"] if r["id"] == guest]
        require(len(rows) == 1, "Missing or ambiguous source guest")
        matches(rows[0], kind=guest_kind, node=c["node"])
    identity = base / "identity"
    run(["age-keygen", "-o", identity])
    public = run(["age-keygen", "-y", protected(identity)])
    for store in ("store", "pbs-store"):
        init_store(cli, base / store, public)
    (base / "guest-stage").mkdir(mode=0o700)
    # Complete the read-only PBS disk import and isolated restore before
    # permitting the first external write. Never auto-retry a mutation.
    offline_disk(cli, runtime, c, disk, base)
    if c.get("pve_archive_profile"):
        archive_trial(cli, runtime, c, base, public)
    for kind in KINDS:
        snapshot = backup(cli, runtime, c, kind, base)
        restore_guest(cli, runtime, c, kind, base, snapshot)
    for kind in KINDS:
        restore_guest(cli, runtime, c, kind, base)
    for kind in KINDS:
        for target in (c["new_" + kind + "_id"], c["pbs_" + kind]["new_vmid"]):
            stopped(c["node"], kind, target)
    return {
        "source_commit": c["source_commit"], "run_id": c["run_id"], "run_attempt": c["run_attempt"],
        "module_sha256": {p: hashes[p] for p in PROVIDERS}, "new_guests_stopped": 4,
        "guest_boot_certified": False, "guest_data_certified": False,
        "pbs_disk_bytes_verified": True, "pbs_guest_from_age": False,
        "archive": "verified" if c.get("pve_archive_profile") else "not run",
        "repeat_worker_failed_with_unchanged_observations": True, "production_qualified": False,
    }


def approved():
    require(sys.platform == "linux" and os.geteuid() == 0 and sys.flags.isolated and sys.flags.no_site and
            Path(__file__) == HELPER, "Refusing unapproved field run")
    os.umask(0o077)
    os.chdir("/")
    os.environ.clear()
    os.environ.update(PATH=PATH, LANG="C", LC_ALL="C", HOME="/root")
    raw = sys.stdin.buffer.read(4097)
    require(len(raw) <= 4096, "Oversized field request")
    ticket = decode(raw)
    c = private_json(CONFIG)
    check_ticket(c, ticket, digest(protected(HELPER, tool=True)))
    # Reserve once, before any provider I/O. Only an administrator can enable a
    # different attempt after inspecting uncertain tasks, guests and volumes.
    state = protected(STATE, folder=True)
    claim = state / f"run-{c['run_id']}-{c['run_attempt']}"
    claim.mkdir(mode=0o700)
    with tempfile.TemporaryDirectory(prefix="scratch-", dir=claim) as work:
        result = field(c, ticket["hashes"], Path(work))
    print(json.dumps(result, sort_keys=True))


def check_ticket(c, ticket, script_digest):
    require(set(ticket["hashes"]) == {CLI, HOST, *PROVIDERS} and
            all(re.fullmatch("[a-f0-9]{64}", v) for v in ticket["hashes"].values()),
            "Invalid build identity")
    require(re.fullmatch("[a-f0-9]{40}", c["source_commit"]) and
            re.fullmatch("[1-9][0-9]{0,19}", c["run_id"]) and
            re.fullmatch("[1-9][0-9]{0,9}", c["run_attempt"]), "Unbound field approval")
    matches(ticket, source_commit=c["source_commit"], run_id=c["run_id"], run_attempt=c["run_attempt"],
            confirm=ACCESS, helper=script_digest)


def launch():
    require(sys.platform == "linux" and os.getenv("GITHUB_ACTIONS") == "true" and
            os.getenv("GITHUB_REPOSITORY") == "desalvo/multi-backup" and
            os.getenv("GITHUB_EVENT_NAME") == "workflow_dispatch" and
            os.getenv("RUNNER_ENVIRONMENT") == "self-hosted" and
            os.getenv("MB_PVE_PBS_FIELD") == ACCESS and os.geteuid() != 0,
            "Refusing unapproved field run")
    sha = os.environ["GITHUB_SHA"]
    require(run(["git", "rev-parse", "HEAD"]) == sha, "Checkout mismatch")
    release = Path("rust/target/release")
    hashes = {name: digest(release / name) for name in (CLI, HOST)}
    hashes.update({p: digest(release / f"libmulti_backup_plugin_{p}.so") for p in PROVIDERS})
    ticket = {"confirm": ACCESS, "source_commit": sha, "run_id": os.environ["GITHUB_RUN_ID"],
              "run_attempt": os.environ["GITHUB_RUN_ATTEMPT"], "helper": digest(Path(__file__)),
              "hashes": hashes}
    # Never run binaries, profiles or Python sources from the checkout as root.
    result = run(["/usr/bin/sudo", "-n", "--", "/usr/bin/python3", "-I", "-S", HELPER, "--approved"],
                 timeout=6000, payload=json.dumps(ticket).encode())
    data = decode(result)
    matches(data, source_commit=sha, run_id=ticket["run_id"], run_attempt=ticket["run_attempt"],
            new_guests_stopped=4, guest_boot_certified=False, guest_data_certified=False,
            production_qualified=False)
    print(json.dumps(data, sort_keys=True))


if __name__ == "__main__":
    try:
        if sys.argv[1:] == ["--approved"]:
            approved()
        else:
            require(len(sys.argv) == 1, "Refusing unapproved field run")
            launch()
    except (RuntimeError, ValueError, TypeError, LookupError, OSError, subprocess.SubprocessError):
        # CLI output and configuration exceptions can expose private identifiers.
        print("Refusing unapproved field run or incomplete PVE/PBS evidence. Inspect the lab before retry.",
              file=sys.stderr)
        sys.exit(1)
