"""Two-generation native recovery on disposable lab exports. Never authorize a service."""

import hashlib
import json
import os
from pathlib import Path
import runpy
import tempfile

HERE = Path(__file__).resolve().parent
LAB = runpy.run_path(str(HERE / "lab-role-data.py"))
require, canonical, digest = (LAB[k] for k in ("require", "canonical", "digest"))
run, private, binary = (LAB[k] for k in ("run", "private", "binary"))
PROFILE = "native-versioned-recovery-v1"
TARGETS = ("aarch64", "x86_64")
# Freeze membership, including the two partial modules. Compare with the
# independent per-role service catalog at both qualification gates.
GROUPS = {
    ("b-in", "b-out", "r-in", "r-out"): (
        "afs azure-files b2-native beegfs box daos dcache dropbox fc gcs google-drive "
        "gpfs icloud kdrive mega oci-object onedrive orangefs pcloud proton-drive "
        "proxmox seafile sia storj-native xrootd"
    ),
    ("b-in", "r-out"): "ad cmis gitlab gworkspace m365 mssql ovirt xen",
    ("r-out",): "github pbs",
}
ROLES = {name: list(roles) for roles, group in GROUPS.items() for name in group.split()}
MEDIA = {
    "ovirt": "ovirt/vm/12345678-1234-1234-1234-123456789abc/backup/"
             "12345678-1234-1234-1234-123456789abd/12345678-1234-1234-1234-123456789abe.raw",
    "pbs": "pbs/" + b"vm/101/2026-11-17T00:00:00Z".hex() + "/drive-scsi0.img.fidx",
    "proxmox": "pve/qemu/101/vzdump-qemu-101-2026_11_17-00_00_01.vma.zst",
}
DENIED = ["cross_namespace_parent", "wrong_identity", "substituted_manifest", "overwrite"]
MIB = 1024 * 1024


def exports(meta, name):
    """Same logical input on both runners. Each role changes in generation two."""
    tag = canonical([PROFILE, meta, name, ROLES[name]])
    prefix = (tag * (MIB // len(tag) + 1))[:MIB]
    return [
        prefix + b"".join(
            hashlib.shake_256(canonical([PROFILE, meta, name, role, kind])).digest(16384)
            for role in ROLES[name]
        )
        for kind in ("full", "incremental")
    ]


def compare_file(target, logical, blob):
    file = target / logical
    require(all(not p.is_symlink() for p in (file, *file.parents))
            and file.is_file() and file.stat().st_nlink == 1
            and file.stat().st_size == len(blob) and file.read_bytes() == blob,
            "Unexpected recovered bytes or unsafe path")
    return digest(file.read_bytes())


def media_restore(cli, host, work, name, base, store, key, snap, blob):
    # Only the full generation matches the typed offline media contract.
    target = base / "media"
    request = base / "request.json"
    private(request, canonical(dict(root=str(store), identity=str(key), id=snap,
                                    destination=str(target),
                                    confirm=f"NEW-VIRTUAL-RECOVERY:{name}:{target}")))
    command = [cli, "plugins", "dynamic-execute", "--module-root", work / "second-install",
               "--policy", work / "policy.json", "--module", name, "--role", "r-out",
               "--host", host, "--request", request, "--timeout-seconds", "30", "--json"]
    result = json.loads(run(command))
    require(result["plugin"] == name and result["direction"] == "r-out"
            and result["verified"] is result["create_only"] is result["offline_only"] is True
            and result["guest_boot_certified"] is False and result["bytes"] == len(blob),
            "Wrong offline provider receipt")
    compare_file(target, MEDIA[name], blob)
    run(command, reject=True)
    return compare_file(target, MEDIA[name], blob)


def exercise(meta, name, cli, host, work):
    logical = MEDIA.get(name, "sample/export.bin")
    namespace, relative = logical.split("/", 1)
    data = exports(meta, name)
    with tempfile.TemporaryDirectory(prefix="mb-generation-") as raw:
        base = Path(raw).resolve()
        source, store, key, other, spec = (
            base / n for n in ("source", "store", "owner.key", "other.key", "sources.json")
        )
        origin = source / relative
        origin.parent.mkdir(parents=True, mode=0o700)
        private(spec, canonical([dict(namespace=namespace, directory=str(source))]))
        for identity in (key, other):
            run(["age-keygen", "-o", identity])
            identity.chmod(0o600)
        recipient = run(["age-keygen", "-y", key]).decode().strip()

        def storage(command, *args, reject=False):
            return run([cli, "storage", command, "--root", store, *args], reject=reject)

        storage("init", "--recipient", recipient, "--chunk-mib", "1")
        generations = []
        parent = None
        for kind, blob in zip(("full", "incremental"), data, strict=True):
            private(origin, blob)
            args = ["--identity", key, "--label", name, "--sources-json", spec, "--mode", kind]
            if parent:
                args.extend(["--parent", parent])
                storage("backup", *args, "--top-namespace", "foreign", reject=True)
            result = json.loads(storage("backup", *args))
            snap = result["id"]
            binary(snap)
            entry, = result["entries"]
            require(result["kind"] == kind and result["parent_id"] == parent
                    and entry["path"] == logical and entry["bytes"] == len(blob),
                    "Unexpected backup lineage")
            chunks = entry["chunks"]
            for chunk, block in zip(chunks, (blob[:MIB], blob[MIB:]), strict=True):
                require(chunk["bytes"] == len(block) and chunk["sha256"] == digest(block),
                        "Wrong chunk inventory")
            manifest = store / ".multi-backup-v1" / "manifests" / (snap + ".json.age")
            require(not manifest.is_symlink() and manifest.is_file()
                    and manifest.stat().st_nlink == 1, "Unsafe encrypted manifest")
            generations.append(dict(id=snap, parent=parent, kind=kind,
                                    chunks=[c["id"] for c in chunks],
                                    manifest_sha256=digest(manifest.read_bytes())))
            parent = snap
            origin.unlink()
        require(not os.path.lexists(origin), "Source still online")
        full, delta = generations
        target = base / "restored"
        args = ["--id", delta["id"], "--destination", target]
        storage("restore", *args, "--identity", other, reject=True)
        require(not os.path.lexists(target), "Wrong key published output")
        folder = store / ".multi-backup-v1" / "manifests"
        path = folder / (delta["id"] + ".json.age")
        saved = base / "saved.age"
        path.rename(saved)
        private(path, (folder / (full["id"] + ".json.age")).read_bytes())
        storage("restore", *args, "--identity", key, reject=True)
        require(not os.path.lexists(target), "Wrong generation published output")
        saved.replace(path)
        # Read the newest version first, then recover the previous bytes separately.
        for i in (1, 0):
            record = generations[i]
            args = ["--id", record["id"], "--identity", key]
            report = json.loads(storage("verify", *args))
            require(report["healthy"] is True and report["issues"] == []
                    and report["backup_id"] == record["id"] and report["logical_files"] == 1
                    and report["logical_bytes"] == len(data[i]) and report["unique_chunks"] == 2,
                    "Unhealthy generation")
            dest = target if i else base / "older"
            storage("restore", *args, "--destination", dest)
            record["restored_sha256"] = compare_file(dest, logical, data[i])
        storage("restore", *args, "--destination", target, reject=True)
        compare_file(target, logical, data[1])
        result = dict(roles=ROLES[name], generations=generations, denied=list(DENIED))
        if name in MEDIA:
            result["offline_r_out_sha256"] = media_restore(
                cli, host, work, name, base, store, key, full["id"], data[0])
            result["denied"].append("media_overwrite")
        return result



def validate(meta, name, proof, used):
    full, delta = proof["generations"]
    fixed, first = full["chunks"]
    again, second = delta["chunks"]
    pins = [fixed, first, second, full["id"], delta["id"],
            full["manifest_sha256"], delta["manifest_sha256"]]
    for pin in pins:
        binary(pin)
    data = [digest(blob) for blob in exports(meta, name)]
    require(fixed == again and len(set(pins + data)) == 9 and not used.intersection(pins),
            "Reused identity or missing chunk reuse")
    expected = dict(roles=ROLES[name], generations=[], denied=list(DENIED))
    for i, record in enumerate((full, delta)):
        expected["generations"].append(dict(
            kind=("full", "incremental")[i], parent=full["id"] if i else None,
            id=record["id"], chunks=record["chunks"], manifest_sha256=record["manifest_sha256"],
            restored_sha256=data[i]))
    if name in MEDIA:
        expected["offline_r_out_sha256"] = data[0]
        expected["denied"].append("media_overwrite")
    require(canonical(expected) == canonical(proof), "Incomplete versioned lab recovery")
    used.update(pins)


def check(meta, providers):
    # Call only after checking the exact inventory, package and routing evidence.
    LAB["check_all"](meta, providers)
    used = {p["recovery"]["ciphertext_sha256"] for p in providers}
    used.update(v[k] for p in providers for v in p["role_archives"].values()
                for k in ("seed", "archive_sha256"))
    seen = set()
    for row in providers:
        name = row["id"]
        if name not in ROLES:
            require("versioned_lab" not in row, "Unexpected laboratory grant")
            continue
        key = (name, row["arch"])
        require(key not in seen and set(ROLES[name]) <= set(row["roles"]),
                "Duplicate laboratory build or missing role")
        validate(meta, name, row["versioned_lab"], used)
        seen.add(key)
    require(seen == {(n, a) for n in ROLES for a in TARGETS}, "Incomplete laboratory matrix")


def scope(rows):
    """Report the exact allowed lab set independently of service permissions."""
    covered = {name: p["excluded_preview"] for name, p in rows.items() if p["excluded_preview"]}
    require(covered == ROLES and len(covered) == 35 and sum(map(len, covered.values())) == 118,
            "Changed laboratory role set")
    providers = {}
    for name, item in rows.items():
        bounded, extra = item["eligible"], item["excluded_preview"]
        roles = sorted(bounded + extra)
        require(roles and len(roles) == len(set(roles)), "Conflicting lab and service scope")
        providers[name] = dict(family=item["family"], scope=item["scope"],
                               recovery_fixture=item["recovery_fixture"],
                               service_eligible=bounded, lab_only=extra, lab_qualified=roles)
    total = sum(len(p["lab_qualified"]) for p in providers.values())
    require(len(providers) == 90 and total == 284, "Incomplete laboratory scope")
    return dict(schema=2, providers=providers, eligible_roles=total, excluded_preview_roles=0,
                service_eligible_roles=total - 118, lab_only_roles=118, lab_profile=PROFILE)
