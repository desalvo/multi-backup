"""Storage qualification with generated data, isolated mounts and a local PVE service.

The PVE module is unmodified. FC and the six mounted modules have a distinct
test-only transport build. No vendor, fabric, Kerberos, guest creation or
boot evidence can be inferred from these trials.
"""

import io
import json
import os
import secrets
import subprocess
import tarfile
from http.server import BaseHTTPRequestHandler
from pathlib import Path
from urllib.parse import unquote

MOUNTS = {
    "beegfs": ("beegfs", "beegfs-lab"),
    "daos": ("fuse.daos", "dfuse"),
    "dcache": ("nfs4", "door.example.invalid:/pnfs/lab"),
    "gpfs": ("nfs4", "ces.example.invalid:/lab"),
    "orangefs": ("pvfs2", "tcp://orange.example.invalid:3334/lab"),
    "xrootd": ("fuse.eosxd", "eos.example.invalid:/eos/data"),
}
ACCESS = {
    "b-in": "backup-read",
    "b-out": "archive-write",
    "r-in": "recovery-read",
    "r-out": "restore-write",
}
PVE = "pve.example.invalid"
CLI = Path("rust/target/debug/multi-backup-native").resolve()


def hosts(provider):
    return [PVE] if provider == "proxmox" else []


def require(condition, message):
    if not condition:
        raise ValueError(message)


def pin(lab, payload):
    return {"bytes": len(payload), "sha256": lab.sha(payload)}


def new_file(path, payload):
    with path.open("xb") as out:
        os.fchmod(out.fileno(), 0o600)
        out.write(payload)


def unchanged(path, payload):
    require(
        not path.is_symlink() and path.is_file() and path.read_bytes() == payload,
        "Unexpected storage result",
    )


def create_once(lab, role, request, negative, destination, member=None):
    """Check rejection leaves no result, a successful transfer and a refused replay."""
    if "confirm" in request:
        lab.task(role, request | {"confirm": "wrong"}, ok=False)
        require(
            not os.path.lexists(destination), f"{role} ignored the target confirmation"
        )
    lab.task(role, request | negative, ok=False)
    require(not os.path.lexists(destination), f"{role} published rejected data")
    receipt = lab.task(role, request)
    path = destination / member if member else destination
    require(
        not path.is_symlink() and path.is_file(), f"{role} produced no regular file"
    )
    before = path.stat()
    payload = path.read_bytes()
    lab.task(role, request, ok=False)
    after = path.stat()
    require(
        os.path.samestat(before, after) and before.st_ctime_ns == after.st_ctime_ns,
        "Replay changed an inode",
    )
    unchanged(path, payload)
    return receipt, payload


def mount_id(path):
    return int(
        subprocess.check_output(
            ["/usr/bin/findmnt", "-rn", "--mountpoint", path, "--output", "ID"],
            timeout=10,
        )
    )


def mounted(lab):
    writer, reader = lab.root / "writer", lab.root / "reader"
    source = "input.bin"
    new_file(writer / source, lab.data)
    unchanged(reader / source, lab.data)
    ids = {view: mount_id(view) for view in (reader, writer)}
    require(ids[reader] != ids[writer], "Missing distinct read-only mount")
    provider = lab.provider
    fs_type, model_source = MOUNTS[provider]
    profiles = {}
    for role, access in ACCESS.items():
        view = writer if role.endswith("-out") else reader
        profiles[role] = {
            "provider": provider,
            "mount": view,
            "source": model_source,
            "fs_type": fs_type,
            "snapshot_attested": view == reader,
            "access": access,
            "expected_mount_id": ids[view],
            "lab_model_options": "vers=4.1,hard,sec=krb5p"
            if provider == "dcache"
            else "",
        }

    def profile(role, **changes):
        return lab.save(
            f"model-{role}-{next(iter(changes), 'exact')}", profiles[role] | changes
        )

    local = lab.root / "sealed.age"
    request = dict(
        profile=profile("b-in"),
        filename=source,
        recipient=lab.recipient,
        destination=local,
        **pin(lab, lab.data),
    )
    lab.task(
        "b-in",
        request | {"profile": profile("b-in", expected_mount_id=ids[writer])},
        ok=False,
    )
    if provider == "dcache":
        weak = profile("b-in", lab_model_options="vers=4.1,hard,sec=sys")
        lab.task("b-in", request | {"profile": weak}, ok=False)
    receipt, sealed = create_once(
        lab, "b-in", request, {"sha256": lab.sha(b"wrong")}, local
    )
    require(
        receipt["ciphertext_sha256"] == lab.sha(sealed)
        and lab.decrypt(sealed) == lab.data,
        "B-In ciphertext or input bytes differ",
    )

    archive = "archive-lab.age"
    request = dict(
        profile=profile("b-out"),
        filename=archive,
        archive=local,
        identity=lab.key,
        confirm=f"NEW-MOUNT:{provider}:{ids[writer]}:{archive}",
        **pin(lab, sealed),
    )
    lab.task(
        "b-out",
        request | {"profile": profile("b-out", access="restore-write")},
        ok=False,
    )
    _, published = create_once(
        lab, "b-out", request, {"identity": lab.wrong}, writer / archive
    )
    require(published == sealed, "B-Out changed ciphertext")
    unchanged(reader / archive, sealed)

    recovered = lab.root / "recovered.age"
    request = dict(
        profile=profile("r-in"),
        filename=archive,
        identity=lab.key,
        destination=recovered,
        **pin(lab, published),
    )
    lab.task(
        "r-in",
        request | {"profile": profile("r-in", source=model_source + ".other")},
        ok=False,
    )
    _, downloaded = create_once(
        lab, "r-in", request, {"identity": lab.wrong}, recovered
    )
    require(
        downloaded == sealed and lab.decrypt(downloaded) == lab.data,
        "R-In recovery differs",
    )

    target = "restored-lab.bin"
    request = dict(
        profile=profile("r-out"),
        filename=target,
        archive=recovered,
        identity=lab.key,
        confirm=f"NEW-MOUNT:{provider}:{ids[writer]}:{target}",
        **pin(lab, lab.data),
    )
    _, restored = create_once(
        lab, "r-out", request, {"identity": lab.wrong}, writer / target
    )
    require(restored == lab.data, "R-Out bytes differ")
    unchanged(reader / source, lab.data)
    unchanged(reader / archive, sealed)


def zstd(data, decompress=False):
    mode = "-d" if decompress else "-z"
    return subprocess.run(
        ["/usr/bin/zstd", mode, "-q", "-c"],
        input=data,
        capture_output=True,
        check=True,
        timeout=15,
    ).stdout


def offline(lab, fields, rejected, payload, member):
    """Import one snapshot, check its actual encrypted chunk, recover to a new directory."""
    root = lab.root / "store"
    subprocess.run(
        [CLI, "storage", "init", "--root", root, "--recipient", lab.recipient],
        check=True,
        capture_output=True,
        timeout=30,
    )
    store = root / ".multi-backup-v1"
    request = dict(root=root, identity=lab.key, label="offline-lab", **fields)
    for mutation in rejected:
        lab.task("b-in", request | mutation, ok=False)
        require(
            not list((store / "manifests").glob("*")),
            "Rejected source published a manifest",
        )
    receipt = lab.task("b-in", request)
    require(
        receipt["verified"]
        and receipt["encrypted"]
        and receipt["bytes"] == len(payload),
        "Wrong snapshot receipt",
    )
    (manifest_path,) = (store / "manifests").glob("*.json.age")
    manifest = json.loads(lab.decrypt(manifest_path.read_bytes()))
    (entry,) = manifest["entries"]
    (chunk,) = entry["chunks"]
    (path,) = (store / "chunks").glob("*/*/*.age")
    require(
        manifest["id"] == receipt["id"]
        and entry["path"] == member
        and entry["bytes"] == len(payload)
        and chunk["id"] == path.stem
        and chunk["sha256"] == lab.sha(payload)
        and zstd(lab.decrypt(path.read_bytes()), decompress=True) == payload,
        "Snapshot chunk differs",
    )

    target = lab.root / "offline-recovery"
    prefix = "NEW-BLOCK-IMAGE" if lab.provider == "fc" else "NEW-VIRTUAL-RECOVERY"
    request = {
        "root": root,
        "id": receipt["id"],
        "identity": lab.key,
        "destination": target,
        "confirm": f"{prefix}:{lab.provider}:{target}",
    }
    receipt, restored = create_once(
        lab, "r-out", request, {"identity": lab.wrong}, target, member
    )
    require(
        restored == payload
        and receipt.get("offline_image_only", receipt.get("offline_only")) is True,
        "Offline image was not recovered exactly",
    )


def archives(lab, profile, folder, authorization, member):
    source = lab.root / "source"
    source.mkdir(mode=0o700)
    new_file(source / "payload.bin", lab.data)
    name = "proof.tar.gz.age"
    target = folder / name
    request = {
        "profile": profile,
        "source": source,
        "filename": name,
        "identity": lab.key,
        "recipient": lab.recipient,
        "confirm": authorization + name,
    }
    receipt, sealed = create_once(
        lab, "b-out", request, {"identity": lab.wrong}, target
    )
    marker = folder / f"{name}.sha256"
    digest = lab.sha(sealed)
    require(
        receipt["verified"] and marker.read_text().split()[0] == digest,
        "Missing archive commitment",
    )
    with tarfile.open(fileobj=io.BytesIO(lab.decrypt(sealed)), mode="r:gz") as archive:
        (item,) = archive.getmembers()
        require(
            item.name == member
            and item.isfile()
            and item.size == len(lab.data)
            and archive.extractfile(item).read() == lab.data,
            "Exported tar member differs",
        )

    dest = lab.root / "archive-recovery"
    prefix = "NEW-BLOCK-RECOVERY" if lab.provider == "fc" else "NEW-VIRTUAL-RECOVERY"
    request = {
        "profile": profile,
        "identity": lab.key,
        "filename": name,
        "destination": dest,
        "confirm": f"{prefix}:{lab.provider}:{dest}",
    }
    if lab.provider == "proxmox":
        request.update(pin(lab, sealed))
        lab.task("r-in", request | {"sha256": lab.sha(b"wrong")}, ok=False)
    else:
        # Simulate a damaged completion marker inside the disposable FC volume.
        original = marker.read_bytes()
        marker.write_bytes(lab.sha(b"wrong").encode() + original[64:])
        try:
            lab.task("r-in", request, ok=False)
        finally:
            marker.write_bytes(original)
    receipt, recovered = create_once(
        lab, "r-in", request, {"identity": lab.wrong}, dest, member
    )
    require(
        receipt["verified"] and recovered == lab.data,
        "Recovered archive member differs",
    )
    unchanged(target, sealed)


def fc_model(root, view, model):
    """Generate a topology tree for the same parser used by the kernel-facing module."""
    base = root / f"model-{view}"
    host = base / "devices/host2"
    target = host / "rport-2:0-1/target2:0:1"
    lun = target / "2:0:1:7"
    block = base / "class/block/sdz"
    transport = base / "class/fc_transport/target2:0:1"
    port = base / "class/fc_host/host2"
    for path in (lun, block / "holders", transport, port):
        path.mkdir(mode=0o700, parents=True)
    for entry, directory in ((block, lun), (transport, target), (port, host)):
        (entry / "device").symlink_to(os.path.relpath(directory, entry))
    dev = root.stat().st_dev
    for path, value in {
        block / "dev": f"{os.major(dev)}:{os.minor(dev)}",
        block / "ro": "1" if view == "reader" else "0",
        block / "size": str(model["bytes"] // 512),
        lun / "state": "running",
        lun / "wwid": model["expected_wwid"],
        port / "port_name": model["initiator_wwpn"],
        port / "port_state": "Online",
        transport / "port_name": model["target_wwpn"],
    }.items():
        new_file(path, value.encode("ascii"))


def fibre_channel(lab):
    writer, reader = lab.root / "writer", lab.root / "reader"
    new_file(writer / "sdz", lab.data)
    model = {
        "initiator_wwpn": "0x1000000000000001",
        "target_wwpn": "0x2000000000000002",
        "expected_wwid": "mb-lab-1",
        "lun": 7,
        "bytes": len(lab.data),
    }
    for view in ("reader", "writer"):
        fc_model(writer, view, model)
    snapshot = dict(model, device=reader / "sdz", sha256=lab.sha(lab.data))
    wrong_digest = lab.save("bad-pin", snapshot | {"sha256": lab.sha(b"wrong")})
    wrong_lun = lab.save("bad-lun", snapshot | {"lun": 9})
    offline(
        lab,
        {"profile": lab.save("image-profile", snapshot)},
        [{"profile": wrong_lun}, {"profile": wrong_digest}],
        lab.data,
        "fc/0x2000000000000002/lun_7.raw",
    )
    device = {"kind": "fc", "device": dict(model, device=writer / "sdz")}
    profile = lab.save("volume-profile", {"mountpoint": writer, "device": device})
    archives(
        lab,
        profile,
        writer,
        f"NEW-BLOCK-ARCHIVE:fc:{writer}/",
        "multi-backup/block-volume/payload.bin",
    )
    unchanged(reader / "sdz", lab.data)


def proxmox(lab):
    node = subprocess.check_output(
        ["/usr/bin/hostname", "-s"], text=True, timeout=5
    ).strip()
    folder = lab.root / "pve-local"
    archive = folder / "multi-backup-archives"
    archive.mkdir(mode=0o700, parents=True)
    name = "vzdump-lxc-101-2026_11_17-00_00_01.tar.zst"
    volid = f"local:backup/{name}"
    upid = f"UPID:{node}:00000001:00000002:00000003:vzdump:101:lab@pve:"
    running = f"UPID:{node}:00000002:00000003:00000004:vzdump:101:lab@pve:"
    # A real zstd-compressed tar for the offline media path. No guest or VM is launched.
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w") as tar:
        item = tarfile.TarInfo("payload.bin")
        item.size = len(lab.data)
        tar.addfile(item, io.BytesIO(lab.data))
    payload = zstd(buf.getvalue())
    new_file(folder / name, payload)
    token = secrets.token_hex(24)
    api = lab.save(
        "api-profile",
        {
            "provider": "proxmox",
            "endpoint": f"https://{PVE}",
            "token_id": "lab@pve!scope",
            "token_secret": token,
        },
    )
    prefix = f"/api2/json/nodes/{node}"
    active = f"{prefix}/tasks/{running}/status"
    completed = f"{prefix}/tasks/{upid}/status"
    inventory = f"{prefix}/storage/local/content?content=backup&vmid=101"
    requests = []

    class Service(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            if (
                self.headers.get("Authorization")
                != f"PVEAPIToken=lab@pve!scope={token}"
                or self.headers.get("Host", "").removesuffix(":443") != PVE
            ):
                self.send_error(403)
                return
            path = unquote(self.path)
            requests.append(path)
            if path == active:
                data = {"status": "running"}
            elif path == completed:
                data = {"status": "stopped", "exitstatus": "OK"}
            elif path == inventory and requests[-2:-1] == [completed]:
                data = [
                    {
                        "content": "backup",
                        "vmid": 101,
                        "volid": volid,
                        "subtype": "lxc",
                        "format": "tar.zst",
                        "size": (folder / name).stat().st_size,
                    }
                ]
            else:
                self.send_error(404)
                return
            body = json.dumps({"data": data}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    fields = dict(
        profile=api,
        node=node,
        storage="local",
        kind="lxc",
        vmid=101,
        upid=upid,
        volid=volid,
        **pin(lab, payload),
    )
    with lab.https(Service):
        offline(
            lab,
            fields,
            [{"upid": running}, {"sha256": lab.sha(b"wrong")}],
            payload,
            f"pve/lxc/101/{name}",
        )
    require(
        requests == [active, completed, inventory, completed, inventory],
        "Wrong media API sequence",
    )
    volume, namespace = folder.stat(), archive.stat()
    profile = lab.save(
        "dir-profile",
        {
            "node": node,
            "storage": "local",
            "storage_path": folder,
            "storage_dev": volume.st_dev,
            "storage_ino": volume.st_ino,
            "archive_dev": namespace.st_dev,
            "archive_ino": namespace.st_ino,
        },
    )
    confirmation = (
        f"NEW-PVE-ARCHIVE:{node}:local:{namespace.st_dev}:{namespace.st_ino}:"
    )
    archives(
        lab, profile, archive, confirmation, "multi-backup/pve-archive/payload.bin"
    )
    unchanged(folder / name, payload)


def run(lab):
    if lab.provider in MOUNTS:
        mounted(lab)
    elif lab.provider == "fc":
        fibre_channel(lab)
    elif lab.provider == "proxmox":
        proxmox(lab)
    else:
        raise ValueError("Unsupported storage fixture")
