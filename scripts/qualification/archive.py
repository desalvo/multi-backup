"""Verify isolated archive handoffs, IMAGEIO transfers and offline recovery."""
import gzip
import io
import json
import os
from pathlib import Path
import runpy
import secrets
import socket
import subprocess
import sys
import tarfile
import time

CI = Path(__file__).resolve().parents[1] / "ci"


def hosts(provider):
    return []


def require(test, message):
    if not test:
        raise ValueError(message)


def inputs(lab):
    if lab.provider == "gitlab":
        with tarfile.open(lab.root / "reference.tar", "x") as archive:
            for name, data in [("backup_information.yml", b"gitlab_version: fixture\n"),
                               ("db/database.sql.gz", gzip.compress(b"CREATE TABLE proof(id int);"))]:
                item = tarfile.TarInfo(name)
                item.size = len(data)
                item.mode = 0o600
                archive.addfile(item, io.BytesIO(data))
        lab.save("invalid.tar", b"invalid")
        return "tar"
    family = "bounded" if lab.provider == "xen" else "service"
    return subprocess.check_output([sys.executable, "-I", CI / f"{family}-artifact-fixture.py",
                                    lab.provider, lab.root], text=True, timeout=15).strip()


def handoff(lab):
    ext = inputs(lab)
    stage, age = lab.root / "ram", lab.root / "backup.age"
    target = lab.root / f"destination.{ext}"
    data = (lab.root / f"reference.{ext}").read_bytes()
    source = dict(source=lab.root / f"reference.{ext}", ram_stage=stage, quiesced=True,
                  bytes=len(data), sha256=lab.sha(data))
    invalid = lab.root / f"invalid.{ext}"
    for i, bad in enumerate([dict(source, source=invalid, bytes=invalid.stat().st_size,
                                   sha256=lab.sha(invalid.read_bytes())),
                             dict(source, quiesced=False), dict(source, sha256="0" * 64)]):
        lab.task("b-in", dict(profile=lab.save(f"bad{i}", bad), recipient=lab.recipient,
                              destination=age), ok=False)
        require(not age.exists(), "Rejected backup left an archive")
    lab.task("b-in", dict(profile=lab.save("source", source), recipient=lab.recipient, destination=age))
    require(lab.decrypt(age.read_bytes()) == data, "Archived bytes differ")
    restore = dict(profile=lab.save("target", dict(ram_stage=stage, destination=target)),
                   identity=lab.key, archive=age, bytes=len(data), sha256=lab.sha(data),
                   confirm=f"NEW-{lab.provider.upper()}-ARCHIVE:{target}")
    recover(lab, restore, target, target, data)


def recover(lab, request, dest, recovered, data):
    for bad in (dict(request, identity=lab.wrong), dict(request, confirm="wrong")):
        lab.task("r-out", bad, ok=False)
        require(not dest.exists(), "Rejected recovery changed destination")
    result = lab.task("r-out", request)
    if lab.provider in {"pbs", "ovirt"}:
        require(all(result[name] is True for name in ("verified", "create_only", "offline_only"))
                and result["guest_boot_certified"] is False, "Unverified image receipt")
    require(recovered.read_bytes() == data, "Wrong restored bytes")
    lab.task("r-out", request, ok=False)
    require(recovered.read_bytes() == data, "Overwrote previous recovery")


def imageio(lab, store):
    ids = {key: str(i) * 8 + ("-" + str(i) * 4) * 3 + "-" + str(i) * 12
           for i, key in enumerate(("VM", "BACKUP", "DISK", "IMAGE", "TRANSFER"), 1)}
    base = "https://localhost:18734/"
    token = secrets.token_hex(24)
    config = lab.save("imageio", dict(engine_endpoint=base, bearer_token=token, vm_id=ids["VM"],
                      backup_id=ids["BACKUP"], disk_id=ids["DISK"], transfer_id=ids["TRANSFER"],
                      transfer_url=base + "images/" + ids["TRANSFER"], expected_bytes=len(lab.data),
                      expected_format="raw", expected_sha256=lab.sha(lab.data)))
    mode = lab.save("mode", {"mode": "correct"})
    req = dict(profile=config, root=store, identity=lab.key, label="offline")
    lab.save("disk.raw", lab.data)
    with subprocess.Popen([sys.executable, "-I", Path(__file__).resolve(), lab.root],
                          env={**os.environ, **{"MB_OVIRT_" + k: v for k, v in ids.items()}}) as server:
        try:
            for _ in range(100):
                with socket.socket() as sock:
                    if sock.connect_ex(("127.0.0.1", 18734)) == 0:
                        break
                time.sleep(0.05)
            else:
                raise RuntimeError("IMAGEIO did not start")
            require(server.poll() is None, "IMAGEIO stopped")
            for bad in ("not-ready", "wrong-disk", "incomplete-chain", "wrong-direction", "bad-body", "short-body"):
                mode.write_text(json.dumps({"mode": bad}))
                lab.task("b-in", req, ok=False)
            mode.write_text(json.dumps({"mode": "correct"}))
            snap = lab.task("b-in", req)["id"]
        finally:
            server.terminate()
            server.wait(timeout=10)
    return snap, f'ovirt/vm/{ids["VM"]}/backup/{ids["BACKUP"]}/{ids["DISK"]}.raw'


def run(lab):
    if lab.provider not in {"ovirt", "pbs"}:
        return handoff(lab)
    store, dest = lab.root / "store", lab.root / "recovery"

    def storage(op, *args):
        return subprocess.check_output(["rust/target/debug/multi-backup-native", "storage", op,
                                        "--root", store, *args], timeout=30)

    storage("init", "--recipient", lab.recipient, "--chunk-mib", "1")
    if lab.provider == "ovirt":
        snap, path = imageio(lab, store)
    else:
        path = runpy.run_path(str(CI / "lab-generations.py"))["MEDIA"]["pbs"]
        source = lab.root / "source"
        image = source / path.split("/", 1)[1]
        image.parent.mkdir(parents=True)
        image.write_bytes(lab.data)
        spec = lab.save("spec", [dict(namespace="pbs", directory=source)])
        snap = json.loads(storage("backup", "--identity", lab.key, "--label", "pbs",
                                  "--sources-json", spec, "--mode", "full"))["id"]
    request = dict(root=store, identity=lab.key, id=snap, destination=dest,
                   confirm=f"NEW-VIRTUAL-RECOVERY:{lab.provider}:{dest}")
    recover(lab, request, dest, dest / path, lab.data)


if __name__ == "__main__":
    # Keep even the disposable bearer value out of OS arguments and timeout logs.
    root = Path(sys.argv[1])
    fixture = CI / "ovirt-https-imageio-fixture-r213.py"
    sys.argv = [str(fixture), "--cert", str(root / "local.crt"), "--key", str(root / "local.key"),
                "--data", str(root / "disk.raw"), "--state", str(root / "mode"),
                "--token", json.loads((root / "imageio").read_bytes())["bearer_token"]]
    runpy.run_path(str(fixture), run_name="__main__")
