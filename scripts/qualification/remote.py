"""Offline Seafile, Sia s3d and GitHub recovery against disposable stores.

The signed modules run unmodified. Only the HTTPS service implementations
and GitHub control plane are simulated. No live vendor credentials or remotes.
"""

import datetime
import hashlib
import hmac
import json
import runpy
import secrets
import subprocess
import time
import uuid
from http.server import BaseHTTPRequestHandler
from pathlib import Path
from urllib.parse import parse_qs, urlencode, urlsplit

HERE = Path(__file__).resolve().parent
CI = HERE.parent / "ci"
multipart = runpy.run_path(str(HERE / "cloud.py"))["multipart"]
REPO = "12345678-1234-1234-1234-123456789abc"
ORIGIN = "https://127.0.0.1"
ACCESS = {
    "b-in": "backup-read",
    "b-out": "archive-write",
    "r-in": "recovery-read",
    "r-out": "restore-write",
}


def hosts(provider):
    # IP SAN and localhost are supplied by the isolated runner itself.
    require(provider in {"seafile", "sia", "github"})
    return []


def require(condition):
    if not condition:
        raise ValueError("Offline remote qualification check failed")


def github(lab):
    # Use the same isolated control plane as github-recovery-isolated.sh.
    base = lab.root / "mb-gh-lab.offline"
    fixture = base / "fixture.py"
    require(fixture.read_bytes() == (CI / "github-recovery-fixture.py").read_bytes())
    for name in ("git", "gh"):
        wrapper = f'#!/bin/sh\nexec /usr/bin/python3 -I "{fixture}" "{name}" "$@"\n'
        require((Path("/usr/bin") / name).read_bytes() == wrapper.encode())
    source = "mb-fixture/mb-field-source"
    target = "mb-fixture/restored-field-631-1"
    staged = base / "source.git"
    result = base / "target.git"

    def git(*args):
        return subprocess.run(
            ["/usr/lib/git-core/git", *args],
            cwd=base,
            env={
                "PATH": "/usr/bin:/bin",
                "HOME": str(base),
                "GIT_CONFIG_GLOBAL": "/dev/null",
                "GIT_CONFIG_NOSYSTEM": "1",
                "GIT_ALLOW_PROTOCOL": "file",
            },
            check=True,
            capture_output=True,
            timeout=30,
        ).stdout

    git("init", "-q", "--template=", "--initial-branch=main", "source")
    (base / "source/example.bin").write_bytes(lab.data)
    git("-C", "source", "add", "example.bin")
    git(
        "-C",
        "source",
        "-c",
        "user.name=Lab",
        "-c",
        "user.email=lab@example.invalid",
        "commit",
        "-qm",
        "isolated fixture",
    )
    git("-C", "source", "tag", "example")
    git("clone", "-q", "--bare", "--no-local", "source", staged)
    refs = git("-C", staged, "show-ref")
    require(len(refs.splitlines()) == 2)

    def verify(path):
        git("-C", path, "fsck", "--full")
        require(git("-C", path, "show-ref") == refs)
        for ref in ("refs/heads/main", "refs/tags/example"):
            require(git("-C", path, "show", ref + ":example.bin") == lab.data)

    def profile(grant, access):
        token = base / grant
        with token.open("x") as f:
            f.write(secrets.token_hex(24))
        config = lab.save(grant + "-config", {"token_file": token, "user_id": 401})
        return lab.save(
            grant + "-profile", {"provider": "github", "access": access, "config": config}
        )

    verify(staged)
    read = profile("read", "backup-read")
    write = profile("write", "restore-write")
    output = lab.root / "backup"
    backup = {
        "profile": read,
        "output": output,
        "identity": lab.key,
        "recipient": lab.recipient,
        "repository": source,
        "repository_id": 511,
    }
    lab.task("b-in", {**backup, "profile": write}, ok=False)
    require(not output.exists())
    # Supporting B-In operation. Only R-Out is part of the 118-role cohort.
    lab.task("b-in", backup)
    check = runpy.run_path(str(CI / "github-recovery-check.py"))
    archive, digest = check["archive"](output, source)
    verify(staged)
    restore = {
        "profile": write,
        "archive": archive,
        "archive_sha256": digest,
        "identity": lab.key,
        "source": source,
        "target": target,
        "confirm": "NEW-GITHUB-PRIVATE:mb-fixture:401:restored-field-631-1",
    }
    for changes in (
        {"confirm": "wrong"},
        {"profile": read},
        {"archive_sha256": "0" * 64},
        {"identity": lab.wrong},
    ):
        lab.task("r-out", {**restore, **changes}, ok=False)
        require(not result.exists() and not (base / "pushed").exists())
    lab.task("r-out", restore)
    require((base / "disabled").is_file() and (base / "pushed").is_file())
    verify(result)
    lab.task("r-out", restore, ok=False)
    require((base / "duplicate").is_file())
    verify(result)
    verify(staged)
    require(check["archive"](output, source) == (archive, digest))


def run(lab):
    if lab.provider == "github":
        github(lab)
    else:
        https(lab)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def etag(data):
    return f'"{sha(data)}"'


def presign(method, path, secret):
    # Same short-lived S3 capabilities as the isolated Early Release fixture.
    now = datetime.datetime.now(datetime.UTC)
    day = now.strftime("%Y%m%d")
    stamp = now.strftime("%Y%m%dT%H%M%SZ")
    scope = f"{day}/lab/s3/aws4_request"
    signed = "host;if-none-match" if method == "PUT" else "host"
    fields = {
        "X-Amz-Algorithm": "AWS4-HMAC-SHA256",
        "X-Amz-Date": stamp,
        "X-Amz-Expires": "300",
        "X-Amz-SignedHeaders": signed,
        "X-Amz-Credential": "fixture/" + scope,
    }
    query = urlencode(sorted(fields.items()))
    canonical = "host:127.0.0.1\n" + ("if-none-match:*\n" if method == "PUT" else "")
    request = f"{method}\n{path}\n{query}\n{canonical}\n{signed}\nUNSIGNED-PAYLOAD"
    message = "\n".join([fields["X-Amz-Algorithm"], stamp, scope, sha(request.encode())])
    key = b"AWS4" + secret
    for part in (day, "lab", "s3", "aws4_request", message):
        key = hmac.digest(key, part.encode(), "sha256")
    return f"{path}?{query}&X-Amz-Signature={key.hex()}"


class Store:
    def __init__(self, provider, data):
        require(provider in ("seafile", "sia"))
        self.provider = provider
        self.names = ("source.bin", "archive-test.age", "restored-test.bin")
        if provider == "sia":
            self.names = ("source.bin", "archive/test.age", "restored/test.bin")
        self.objects = {"source.bin": data}
        self.links = {}
        self.grants = {}
        self.reads = []
        self.refusals = 0
        self.revoked = False

    def metadata(self, name):
        data = self.objects[name]
        return {"id": sha(data)[:40], "type": "file", "name": name, "size": len(data)}

    def deny(self):
        self.refusals += 1
        return 403, b""

    def sia(self, method, path, headers, body):
        require("Authorization" not in headers)
        if self.revoked or self.grants.get((method, path), 0) <= time.monotonic():
            return self.deny()
        name = urlsplit(path).path.removeprefix("/lab/")
        require(name in self.names)
        if method == "PUT":
            if headers.get("If-None-Match") != "*" or name in self.objects:
                return 412, b""
            require(name in self.names[1:] and body)
            self.objects[name] = body
            return 200, b""
        require(method == "GET")
        if headers.get("If-Match") != etag(self.objects[name]):
            return 412, b""
        self.reads.append(name)
        return 200, self.objects[name]

    def seafile(self, method, path, headers, body):
        uri = urlsplit(path)
        query = parse_qs(uri.query, strict_parsing=True)
        prefix = "/api/v2.1/via-repo-token/"
        if uri.path.startswith(prefix):
            permission = self.grants.get(headers.get("Authorization"))
            if not permission or self.revoked:
                return self.deny()
            require(method == "GET")
            route = uri.path.removeprefix(prefix)
            if route == "repo-info/":
                return 200, {"repo_id": REPO}
            if route == "dir/":
                require(query == {"path": ["/lab"], "recursive": ["0"]})
                return 200, {
                    "user_perm": permission,
                    "dir_id": "0" * 40,
                    "dirent_list": [self.metadata(n) for n in self.objects],
                }
            if route == "download-link/":
                (path,) = query["path"]
                name = path.removeprefix("/lab/")
                require(path.startswith("/lab/") and name in self.objects)
                link = f"/seafhttp/files/{uuid.uuid4()}/{name}"
            else:
                require(
                    route == "upload-link/"
                    and permission == "rw"
                    and query == {"path": ["/lab"], "replace": ["0"], "from": ["api"]}
                )
                name = None
                link = f"/seafhttp/upload-api/{uuid.uuid4()}"
            self.links[link] = name
            return 200, ORIGIN + link
        require("Authorization" not in headers)
        if uri.path not in self.links or self.revoked:
            return self.deny()
        name = self.links.pop(uri.path)
        if name is not None:
            require(method == "GET" and not query)
            self.reads.append(name)
            return 200, self.objects[name]
        require(method == "POST" and query == {"ret-json": ["1"]})
        fields, name, data = multipart(headers, body)
        options = {
            part.get_param("name", header="Content-Disposition"): part.get_payload(decode=True)
            for part in fields
        }
        require(
            options == {"parent_dir": b"/lab", "replace": b"0"} and name in self.names[1:] and data
        )
        if name in self.objects:
            return 409, b""
        self.objects[name] = data
        return 200, [self.metadata(name)]

    def handler(self):
        store = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *args):
                # Query strings and capabilities are intentionally never logged.
                pass

            def serve(self):
                require(
                    self.client_address[0] == "127.0.0.1"
                    and self.headers["Host"] in ("127.0.0.1", "127.0.0.1:443")
                )
                require(not self.headers.get_all("Transfer-Encoding"))
                for name in ("Host", "Authorization", "Content-Length"):
                    require(len(self.headers.get_all(name, [])) <= 1)
                length = int(self.headers.get("Content-Length", 0))
                require(0 <= length <= 128 * 1024)
                body = self.rfile.read(length)
                require(len(body) == length)
                route = store.sia if store.provider == "sia" else store.seafile
                status, payload = route(self.command, self.path, self.headers, body)
                self.send_response(status)
                if status == 200 and store.provider == "sia":
                    self.send_header("ETag", etag(body if self.command == "PUT" else payload))
                if not isinstance(payload, bytes):
                    self.send_header("Content-Type", "application/json")
                    payload = json.dumps(payload).encode()
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                self.wfile.write(payload)

            do_GET = do_POST = do_PUT = serve

        return Handler

    def prepare(self, lab, role, name, data):
        # Deliberately separate each role's capabilities and authority.
        self.grants.clear()
        req = {"bytes": len(data), "sha256": sha(data)}
        reading = role.endswith("-in")
        if self.provider == "sia":
            secret = secrets.token_bytes(32)

            def grant(method):
                path = presign(method, "/lab/" + name, secret)
                self.grants[method, path] = time.monotonic() + 300
                return lab.save(f"{role}-{method}", ORIGIN + path)

            profile = {
                "origin": ORIGIN,
                "bucket": "lab",
                "object": name,
                "get_url_file": grant("GET"),
            }
            if reading:
                profile.update(provider="sia-s3d", etag=etag(data))
                bad = {"profile": lab.save(role + "-stale", {**profile, "etag": '"wrong"'})}
            else:
                profile.update(put_url_file=grant("PUT"), conditional_s3d_attested=True)
                req["confirm"] = "NEW-SIA-S3D:lab:" + name
        else:
            token = secrets.token_hex(24)
            self.grants["Token " + token] = "r" if reading else "rw"
            config = lab.save(
                role + "-config", {"origin": ORIGIN, "repo_id": REPO, "directory": "/lab"}
            )
            profile = {
                "provider": "seafile",
                "access": ACCESS[role],
                "config": config,
                "token_file": lab.save(role + "-token", token),
            }
            req["name"] = name
            if reading:
                req.update(id=sha(data)[:40], version=sha(data)[:40])
                bad = {"version": "0" * 40}
            else:
                req["confirm"] = f"NEW-SEAFILE:{ORIGIN}:{REPO}:/lab:{name}"
        req["profile"] = lab.save(role + "-profile", profile)
        return req, bad if reading else {"confirm": "wrong"}


def https(lab):
    store = Store(lab.provider, lab.data)
    source, archive, restored = store.names
    first = lab.root / "incoming.age"
    second = lab.root / "recover.age"
    with lab.https(store.handler()):
        for role, name, local in (
            ("b-in", source, first),
            ("b-out", archive, first),
            ("r-in", archive, second),
            ("r-out", restored, second),
        ):
            data = lab.data if role in ("b-in", "r-out") else first.read_bytes()
            req, bad = store.prepare(lab, role, name, data)
            reading = role.endswith("-in")
            req["destination" if reading else "archive"] = local
            if role == "b-in":
                req["recipient"] = lab.recipient
            else:
                req["identity"] = lab.key
            before = store.objects.copy()
            denials = store.refusals
            store.revoked = True
            lab.task(role, req, ok=False)
            require(store.refusals > denials)
            store.revoked = False
            lab.task(role, {**req, **bad}, ok=False)
            lab.task(role, {**req, "sha256": sha(data + b"wrong")}, ok=False)
            if role != "b-in":
                lab.task(role, {**req, "identity": lab.wrong}, ok=False)
            require(
                store.objects == before
                and (not reading or (not local.exists() and not local.is_symlink()))
            )
            store.reads.clear()
            lab.task(role, req)
            expected = {**before, name: data}
            require(store.objects == expected and name in store.reads and not store.links)
            sealed = local.read_bytes()
            require(lab.decrypt(sealed) == lab.data)
            if role == "r-in":
                require(sealed == data)
            lab.task(role, req, ok=False)
            require(store.objects == expected and local.read_bytes() == sealed)
