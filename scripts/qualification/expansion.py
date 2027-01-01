"""Isolated protocol tests for the native expansion, iCloud and AFS adapters.

Only generated data, credentials and local state. No vendor account, vendor CLI,
live retention guarantee or distributed atomicity is exercised. AFS uses a
distinct laboratory build and a ramfs-backed pair of mounts, never OpenAFS.
"""

import hashlib
import json
import os
import re
import secrets
import stat
import threading
import time
from contextlib import ExitStack
from http.server import BaseHTTPRequestHandler
from pathlib import Path
from urllib.parse import parse_qsl, urlsplit

AZURE = "mblab.file.core.windows.net"
OCI = "objectstorage.eu-lab-1.oraclecloud.com"
DOWNLOAD, API, POD = (
    "f1.backblazeb2.com",
    "api1.backblazeb2.com",
    "pod-1.backblazeb2.com",
)
SNAPSHOT = "2026-01-01T00:00:00Z"
SOURCE = "source.bin"
AFS_RW = Path("/mnt/afs/.qualification.invalid/fixture")
AFS_RO = Path("/mnt/afs/qualification.invalid/fixture")
ACCESS = {
    "b-in": "backup-read",
    "r-in": "recovery-read",
    "b-out": "archive-write",
    "r-out": "restore-write",
}


def hosts(provider):
    return {
        "azure-files": [AZURE],
        "oci-object": [OCI],
        "b2-native": [DOWNLOAD, API, POD],
    }.get(provider, [])


def require(ok, message="Unexpected fixture protocol"):
    if not ok:
        raise ValueError(message)


def named(role, identifier):
    return (
        f"archive-{identifier}.age" if role == "b-out" else f"restored-{identifier}.bin"
    )


def fixed(role):
    return "archive/backup.age" if role == "b-out" else "restored/output.bin"


class Cloud:
    """Single-test FileREST, OCI PAR and B2 version stores with exact capabilities."""

    def __init__(self, lab):
        self.lab = lab
        self.objects = {SOURCE: lab.data}
        self.names = {SOURCE: SOURCE}
        self.caps = {}
        self.reads = []
        self.collisions = 0
        self.denials = 0
        self.lock = threading.Lock()
        self.until = int(time.time() * 1000) + 9 * 86400000
        self.upload = None

    def snapshot(self):
        return self.objects.copy()

    def etag(self, key):
        return '"' + self.lab.sha(self.objects[key]) + '"'

    def grant(self, role, key, permission):
        value = secrets.token_hex(32)
        if self.lab.provider == "azure-files":
            value = f"sp={permission}&sr=f&spr=https&sig={value}&se=2030-01-01T00%3A00%3A00Z"
        self.caps[key, permission] = value
        return self.lab.save(f"cap-{role}-{permission}", value)

    def read(self, role, key):
        cap = self.grant(role, key, "r")
        if self.lab.provider == "azure-files":
            details = {
                "account": "mblab",
                "share": "lab",
                "object": key,
                "snapshot": SNAPSHOT,
                "etag": self.etag(key),
                "sas_file": cap,
            }
        elif self.lab.provider == "oci-object":
            details = {
                "region": "eu-lab-1",
                "namespace": "mb",
                "bucket": "lab",
                "object": key,
                "etag": self.etag(key),
                "par_file": cap,
            }
        else:
            details = {
                "download_host": DOWNLOAD,
                "file_id": key,
                "file_name": self.names[key],
                "token_file": cap,
            }
        return dict(provider=self.lab.provider, **details), {}

    def write(self, role, digest):
        key = fixed(role)
        self.expected = key
        if self.lab.provider == "azure-files":
            profile = {
                "account": "mblab",
                "share": "lab",
                "object": key,
                "create_sas_file": self.grant(role, key, "c"),
                "read_sas_file": self.grant(role, key, "r"),
            }
            confirm = f"NEW-AZURE-FILE:mblab:lab:{key}"
        elif self.lab.provider == "oci-object":
            profile = {
                "region": "eu-lab-1",
                "namespace": "mb",
                "bucket": "lab",
                "object": key,
                "write_par_file": self.grant(role, key, "w"),
                "read_par_file": self.grant(role, key, "r"),
            }
            confirm = f"NEW-OCI:eu-lab-1:mb:lab:{key}"
        else:
            self.expected = named(role, digest)
            profile = {
                "api_host": API,
                "download_host": DOWNLOAD,
                "bucket_id": "lab",
                "write_token_file": self.grant(role, self.expected, "w"),
                "read_token_file": self.grant(role, self.expected, "r"),
                "retain_until_ms": self.until,
            }
            confirm = f"APPEND-B2:lab:{self.expected}:{self.until}"
        return profile, {"confirm": confirm}

    def serve(self, method, uri, headers, body):
        host = headers.get("Host", "").removesuffix(":443")
        require(host in hosts(self.lab.provider))
        require(method in ("GET", "PUT", "POST"))
        url = urlsplit(uri)
        require(not url.scheme and not url.netloc and not url.fragment)
        path, query = url.path, url.query
        if self.lab.provider == "b2-native":
            return self.b2(method, host, path, query, headers, body)
        require(method in ("GET", "PUT"))
        if host == AZURE:
            require(path.startswith("/lab/"))
            key = path.removeprefix("/lab/")
            permission = "r" if method == "GET" else "c"
            cap = self.caps[key, permission]
            version = headers["x-ms-version"]
            if version == "2021-12-02":
                require(method == "GET" and query.startswith(cap + "&"))
                require(
                    parse_qsl(query[len(cap) + 1 :]) == [("sharesnapshot", SNAPSHOT)]
                )
            else:
                require(version == "2026-02-06" and query == cap)
                if method == "PUT":
                    require(
                        headers["x-ms-type"] == "file"
                        and headers["x-ms-content-length"] == str(len(body))
                    )
                else:
                    require(headers["If-Match"] == self.etag(key))
        else:
            match = re.fullmatch(r"/p/([a-f0-9]{64})/n/mb/b/lab/o/(.+)", path)
            require(match is not None and not query)
            cap, key = match.groups()
            require(cap == self.caps[key, "r" if method == "GET" else "w"])
            if method == "GET":
                require(headers["If-Match"] == self.etag(key))
            else:
                require(headers["If-None-Match"] == "*")
        if method == "GET":
            self.reads.append(key)
            return 200, {"ETag": self.etag(key)}, self.objects[key]
        require(key == self.expected and body)
        if key in self.objects:
            self.collisions += 1
            return 412, {}, b""
        self.objects[key] = body
        self.names[key] = key
        return 201, {"ETag": self.etag(key)}, b""

    def b2(self, method, host, path, query, headers, body):
        token = headers["Authorization"]
        retention = {
            "X-Bz-File-Retention-Mode": "compliance",
            "X-Bz-File-Retention-Retain-Until-Timestamp": str(self.until),
        }
        if method == "GET":
            require(host == DOWNLOAD and path == "/b2api/v4/b2_download_file_by_id")
            [(field, key)] = parse_qsl(query)
            require(field == "fileId" and token == self.caps[key, "r"])
            self.reads.append(key)
            return (
                200,
                {"X-Bz-File-Id": key, "X-Bz-File-Name": self.names[key], **retention},
                self.objects[key],
            )
        require(method == "POST" and not query)
        if host == API:
            require(
                path == "/b2api/v4/b2_get_upload_url"
                and token == self.caps[self.expected, "w"]
            )
            require(json.loads(body) == {"bucketId": "lab"})
            self.upload = secrets.token_hex(32)
            return (
                200,
                {},
                {
                    "bucketId": "lab",
                    "uploadUrl": f"https://{POD}/b2api/v4/b2_upload_file/1",
                    "authorizationToken": self.upload,
                },
            )
        require(
            host == POD
            and path == "/b2api/v4/b2_upload_file/1"
            and self.upload
            and token == self.upload
        )
        self.upload = None
        # The B2 protocol's legacy wire field only. All content checks use SHA-256 and exact bytes.
        wire = hashlib.sha1(body, usedforsecurity=False).hexdigest()
        require(
            body
            and headers["X-Bz-Content-Sha1"] == wire
            and headers["X-Bz-File-Name"] == self.expected
        )
        require(all(headers[name] == value for name, value in retention.items()))
        key = secrets.token_hex(16)
        require(key not in self.objects)
        self.objects[key] = body
        self.names[key] = self.expected
        self.caps[key, "r"] = self.caps[self.expected, "r"]
        return (
            200,
            {},
            {
                "bucketId": "lab",
                "fileId": key,
                "fileName": self.expected,
                "contentLength": len(body),
                "contentSha1": wire,
                "action": "upload",
            },
        )

    def handler(self):
        cloud = self

        class Endpoint(BaseHTTPRequestHandler):
            def log_message(self, *args):
                # Capabilities in URL paths and queries must never reach CI logs.
                pass

            def dispatch(self):
                try:
                    length = int(self.headers.get("Content-Length", "0"))
                    require(
                        0 <= length <= 1024 * 1024
                        and "Transfer-Encoding" not in self.headers
                    )
                    body = self.rfile.read(length)
                    require(len(body) == length)
                    with cloud.lock:
                        status, headers, data = cloud.serve(
                            self.command, self.path, self.headers, body
                        )
                except (KeyError, ValueError):
                    cloud.denials += 1
                    status, headers, data = 403, {}, b""
                if isinstance(data, dict):
                    headers["Content-Type"] = "application/json"
                    data = json.dumps(data).encode()
                self.send_response(status)
                for name, value in headers.items():
                    self.send_header(name, value)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            do_GET = do_PUT = do_POST = dispatch

        return Endpoint

    def check_authority(self, role, request, profile):
        # Revoke the locally issued scopes. A request that never reached the
        # endpoint, or that retried after rejection, must fail this test.
        original = self.caps
        self.caps = {key: "revoked" for key in original}
        before = self.denials
        try:
            self.lab.task(role, request, ok=False)
            require(self.denials == before + 1, "Missing single capability refusal")
        finally:
            self.caps = original

    def check_write(self, key):
        require(
            self.names[key] == self.expected and self.reads[-1:] == [key],
            "Missing independent pinned cloud readback",
        )

    def check_duplicate(self, role, request):
        if self.lab.provider != "b2-native":
            before = self.collisions
            self.lab.task(role, request, ok=False)
            require(self.collisions == before + 1, "Missing create-only collision")


def mkdir(path):
    path.mkdir(mode=0o700)
    return path


class Clients:
    """The CLI doubles persist actual objects, independent of the plugin's receipts."""

    def __init__(self, lab):
        self.lab = lab
        self.provider = lab.provider
        ram = lab.root / "ram"
        self.stage = mkdir(ram / "stage")
        self.state = mkdir(ram / "state")
        self.profile = {"ram_stage": self.stage}
        if self.provider == "afs":
            require(
                AFS_RO.samefile(AFS_RW) and os.statvfs(AFS_RO).f_flag & os.ST_RDONLY,
                "Expected the isolated AFS fixture mounts",
            )
            self.store = AFS_RW
        else:
            ram.joinpath("client-role").write_text(self.provider)
            self.store = mkdir(ram / "remote")
            for name in ("archive", "restored"):
                if self.provider != "icloud":
                    mkdir(self.store / name)
        with (self.store / SOURCE).open("xb") as f:
            f.write(lab.data)

        if self.provider == "mega":
            self.profile.update(home=self.state)
        elif self.provider == "proton-drive":
            # Inert socket inode for the UID/type checks. No system D-Bus or keyring.
            os.mknod(ram / "bus", stat.S_IFSOCK | 0o600)
            self.profile.update(cache_dir=self.state, session_bus=ram / "bus")
        elif self.provider == "storj-native":
            config = self.state / "access.json"
            config.write_text('{"lab":"offline-fixture"}')
            config.chmod(0o600)
            self.profile.update(config_dir=self.state, access_name="lab", bucket="lab")
        elif self.provider == "icloud":
            config = b"[icloud]\ntype=iclouddrive\nservice=drive\n"
            self.profile.update(
                provider="icloud",
                config=lab.save("icloud.conf", config),
                config_sha256=lab.sha(config),
            )
        elif self.provider == "afs":
            uid = os.geteuid()
            require(uid > 0, "Dedicated non-root worker required")
            self.profile.update(
                provider="afs",
                cell="qualification.invalid",
                volume="fixture",
                volume_id=42,
                afs_id=uid,
                worker_uid=uid,
                identity_isolated_attested=True,
                protected_transport_attested=True,
                snapshot_attested=True,
            )
        else:
            raise ValueError("Unsupported CLI fixture")
        if self.provider in {"afs", "icloud"}:
            self.journal = mkdir(lab.root / "journal")

    def snapshot(self):
        return {
            str(p.relative_to(self.store)): p.read_bytes()
            for p in self.store.rglob("*")
            if p.is_file()
        }

    def read(self, role, key):
        p = dict(self.profile)
        p["provider"] = self.provider
        if self.provider == "afs":
            p.update(access=ACCESS[role], mount=AFS_RO)
            return p, {
                "filename": key,
                "vnode": (AFS_RO / key).stat().st_ino,
                "unique": 1,
            }
        if self.provider == "icloud":
            p.update(access=ACCESS[role])
            return p, {"remote": f"icloud:lab/{key}"}
        if self.provider == "storj-native":
            p["object"] = key
        else:
            p["remote_path"] = "/my-files/lab/" + key
        return p, {}

    def write(self, role, digest):
        p = dict(self.profile)
        folder = fixed(role).split("/")[0]
        if self.provider == "storj-native":
            p["object"] = self.expected = fixed(role)
            return p, {"confirm": f"NEW-STORJ:lab:{self.expected}"}
        if self.provider in {"mega", "proton-drive"}:
            p["folder"] = "/my-files/lab/" + folder
            self.expected = folder + "/" + named(role, digest)
            if self.provider == "mega":
                p["append_session_attested"] = True
                return p, {"confirm": f"APPEND-MEGA:{p['folder']}"}
            return p, {"confirm": f"PRESENT-PROTON:/my-files/lab/{self.expected}"}
        access = ACCESS[role]
        p.update(access=access, journal=self.journal, exclusive_writer_attested=True)
        if self.provider == "icloud":
            p["remote_parent"] = "icloud:lab"
            nonce = secrets.token_hex(32)
            self.expected = named(role, nonce)
            return p, {
                "nonce": nonce,
                "confirm": f"NEW-ICLOUD:{access}:icloud:lab/{self.expected}",
            }
        p["mount"] = AFS_RW
        self.expected = named(role, digest)
        return p, {
            "filename": self.expected,
            "confirm": f"NEW-AFS:{access}:{p['cell']}:42:{p['afs_id']}:{self.expected}",
        }

    def check_write(self, key):
        if self.provider == "mega":
            stem, ext = self.expected.rsplit(".", 1)
            require(
                re.fullmatch(re.escape(stem) + r"-[0-9a-f]{32}\." + ext, key),
                "Unexpected MEGA append name",
            )
        else:
            require(key == self.expected, "Wrong fixture object")
        if self.provider == "afs":
            require(
                (AFS_RO / key).samefile(AFS_RW / key),
                "AFS fixture readback identity differs",
            )
        else:
            marker = (self.lab.root / "ram" / "last-read").read_text()
            require(marker == key, "Missing CLI readback")
        if self.provider in {"afs", "icloud"}:
            target = (
                f"afs:qualification.invalid:42:{key}"
                if self.provider == "afs"
                else f"icloud:lab/{key}"
            )
            prefix = self.lab.sha(target.lower().encode())
            data = (self.store / key).read_bytes()
            digest = self.lab.sha(data)
            attempt = json.loads((self.journal / f"{prefix}.attempt").read_bytes())
            require(
                attempt
                == {"schema": 1, "target": target, "sha256": digest, "bytes": len(data)}
                and (self.journal / f"{prefix}.complete").read_text() == digest,
                "Incorrect persistent writer journal records",
            )

    def check_authority(self, role, request, profile):
        invalid = dict(profile)
        if self.provider == "afs":
            invalid["afs_id"] += 1
        elif self.provider == "icloud":
            invalid["config_sha256"] = self.lab.sha(b"different config")
        elif self.provider == "storj-native":
            invalid["access_name"] = "unprovisioned"
        elif self.provider == "proton-drive":
            invalid["session_bus"] = self.state
        elif self.provider == "mega":
            invalid["home"] = self.stage
        path = self.lab.save(f"unapproved-{role}.json", invalid)
        self.lab.task(role, dict(request, profile=path), ok=False)

    def check_duplicate(self, role, request):
        if self.provider in {"afs", "icloud", "storj-native"}:
            self.lab.task(role, request, ok=False)
        elif self.provider == "proton-drive":
            # 'skip' is exact presence, not atomic creation. A conflicting object
            # must remain intact and cannot pass the signed module's readback.
            path = self.store / self.expected
            old = path.read_bytes()
            different = bytes([old[0] ^ 1]) + old[1:]
            path.write_bytes(different)
            self.lab.task(role, request, ok=False)
            require(path.read_bytes() == different, "Proton conflict overwritten")
            path.write_bytes(old)


def read(lab, fixture, role, key):
    before = fixture.snapshot()
    data = before[key]
    dest = lab.root / (role + ".age")
    profile, fields = fixture.read(role, key)
    req = dict(
        profile=lab.save(f"{role}.json", profile),
        bytes=len(data),
        sha256=lab.sha(data),
        destination=dest,
        **fields,
    )
    if role == "b-in":
        req["recipient"] = lab.recipient
        lab.task(role, dict(req, sha256=lab.sha(data + b"!")), ok=False)
    else:
        req["identity"] = lab.key
        lab.task(role, dict(req, identity=lab.wrong), ok=False)
    if lab.provider == "afs":
        lab.task(role, dict(req, unique=2), ok=False)
    fixture.check_authority(role, req, profile)
    require(not dest.exists(), "Rejected read published a local object")
    lab.task(role, req)
    cipher = dest.read_bytes()
    require(
        lab.decrypt(cipher) == lab.data and (role == "b-in" or cipher == data),
        "Read roundtrip differs",
    )
    info = dest.stat()
    lab.task(role, req, ok=False)
    require(
        dest.stat().st_ino == info.st_ino and dest.read_bytes() == cipher,
        "Read overwrote existing destination",
    )
    require(fixture.snapshot() == before, "Read modified remote objects")
    return dest


def write(lab, fixture, role, archive):
    cipher = archive.read_bytes()
    expected = cipher if role == "b-out" else lab.data
    profile, fields = fixture.write(role, lab.sha(expected))
    if lab.provider in {"afs", "icloud"}:
        fields.update(cipher_bytes=len(cipher), cipher_sha256=lab.sha(cipher))
        pin = lab.data
    else:
        pin = expected
    req = dict(
        profile=lab.save(f"{role}.json", profile),
        archive=archive,
        identity=lab.key,
        bytes=len(pin),
        sha256=lab.sha(pin),
        **fields,
    )
    before = fixture.snapshot()
    lab.task(role, dict(req, identity=lab.wrong), ok=False)
    lab.task(role, dict(req, confirm=req["confirm"] + "!"), ok=False)
    fixture.check_authority(role, req, profile)
    require(fixture.snapshot() == before, "Rejected write mutated remote state")
    lab.task(role, req)
    after = fixture.snapshot()
    added = after.keys() - before.keys()
    require(
        len(added) == 1 and all(after.get(k) == v for k, v in before.items()),
        "Write must add exactly one object",
    )
    key = added.pop()
    require(after[key] == expected, "Stored bytes differ")
    fixture.check_write(key)
    fixture.check_duplicate(role, req)
    require(
        fixture.snapshot() == after and archive.read_bytes() == cipher,
        "Duplicate or write altered existing data",
    )
    return key


def run(lab):
    with ExitStack() as stack:
        if hosts(lab.provider):
            fixture = Cloud(lab)
            stack.enter_context(lab.https(fixture.handler()))
        else:
            fixture = Clients(lab)
        archive = read(lab, fixture, "b-in", SOURCE)
        key = write(lab, fixture, "b-out", archive)
        fetched = read(lab, fixture, "r-in", key)
        restored = write(lab, fixture, "r-out", fetched)
        require(
            fixture.snapshot()[restored] == lab.data,
            "Restored content differs from original",
        )
