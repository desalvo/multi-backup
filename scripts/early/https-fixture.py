"""Protocol fixtures for the real Seafile and Sia modules, loopback only."""

import datetime
import email.parser
import email.policy
import hashlib
import hmac
import http.server
import json
import os
import secrets
import ssl
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse as u
from pathlib import Path

D = Path(sys.argv[1])
roles = ["b-in", "b-out", "r-in", "r-out"]


def sha(data):
    return hashlib.sha256(data).hexdigest()


def require(value):
    if not value:
        raise ValueError("Unexpected isolated HTTPS operation")


require(
    os.geteuid() != 0
    and sys.argv[2] in ("seafile", "sia")
    and set(
        line.split(":")[0].strip()
        for line in Path("/proc/net/dev").read_text().splitlines()[2:]
    )
    == {"lo"}
)


def execute(provider, role, req, ok=True):
    path = save("task.json", req)
    result = subprocess.run(
        [
            "bash",
            "scripts/early/https-task.sh",
            D,
            provider,
            "admin" if via_admin and ok else "cli",
            role,
            path,
        ],
        capture_output=True,
        timeout=180,
        check=False,
    )
    if ok:
        require(result.returncode == 0)
        receipt = json.loads(result.stdout)
        require(receipt["plugin"] == provider and receipt["direction"] == role)
        return receipt
    require(
        result.returncode == 2
        and b"Dynamic plugin task failed or interrupted" in result.stderr
        and not result.stdout
    )


payload = secrets.token_bytes(32768)
key = str(D / "owner")
recipient = subprocess.check_output(["age-keygen", "-y", key], text=True).strip()
store = {"source.bin": payload}
access = ["backup-read", "archive-write", "recovery-read", "restore-write"]
grants = {}
apiTokens = {}
links = {}
repo = "12345678-1234-1234-1234-123456789abc"
audit = []
etag = lambda b: '"' + sha(b) + '"'
idof = lambda b: sha(b)[:40]


def meta(n):
    b = store[n]
    return dict(id=idof(b), name=n, type="file", size=len(b))


def save(name, v):
    p = D2 / name
    p.write_text(v if isinstance(v, str) else json.dumps(v))
    return str(p)


def presign(method, path):
    now = datetime.datetime.now(datetime.timezone.utc)
    day = now.strftime("%Y%m%d")
    stamp = now.strftime("%Y%m%dT%H%M%SZ")
    scope = day + "/lab/s3/aws4_request"
    hdrs = "host;if-none-match" if method == "PUT" else "host"
    fields = {
        "X-Amz-Algorithm": "AWS4-HMAC-SHA256",
        "X-Amz-Date": stamp,
        "X-Amz-Expires": str(300),
        "X-Amz-SignedHeaders": hdrs,
        "X-Amz-Credential": "fixture/" + scope,
    }
    query = u.urlencode(sorted(fields.items()))
    canonical = (
        "host:" + origin[8:] + "\n" + ("if-none-match:*\n" if method == "PUT" else "")
    )
    req = "\n".join([method, path, query, canonical, hdrs, "UNSIGNED-PAYLOAD"])
    msg = "\n".join([fields["X-Amz-Algorithm"], stamp, scope, sha(req.encode())])
    k = b"AWS4" + test_secret
    for v in [day, "lab", "s3", "aws4_request", msg]:
        k = hmac.digest(k, v.encode(), "sha256")
    return path + "?" + query + "&X-Amz-Signature=" + k.hex()


test_secret = secrets.token_bytes(32)


class Server(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def reply(self, code, content=b"", **headers):
        if not isinstance(content, bytes):
            headers["Content-Type"] = "application/json"
            content = json.dumps(content).encode()
        self.send_response(code)
        for k, v in headers.items():
            self.send_header(k, v)
        self.send_header("Content-Length", str(len(content)))
        self.end_headers()
        self.wfile.write(content)

    def dispatch(self):
        uri = u.urlsplit(self.path)
        name = uri.path
        q = u.parse_qs(uri.query)
        if name.startswith("/lab/"):
            obj = name[5:]
            if grants.get((self.command, self.path), 0) < time.time():
                return self.reply(403)
            if self.command == "PUT":
                if self.headers.get("If-None-Match") != "*" or obj in store:
                    return self.reply(412)
                store[obj] = self.rfile.read(int(self.headers["Content-Length"]))
                return self.reply(200, ETag=etag(store[obj]))
            if self.command == "GET" and obj in store:
                if self.headers.get("If-Match") != etag(store[obj]):
                    return self.reply(412)
                return self.reply(200, store[obj], ETag=etag(store[obj]))
            return self.reply(404)
        if name.startswith("/api/v2.1/via-repo-token/"):
            perm = apiTokens.get(self.headers.get("Authorization"))
            if not perm:
                return self.reply(403)
            if name.endswith("/repo-info/"):
                return self.reply(200, dict(repo_id=repo))
            if name.endswith("/dir/") and q.get("path") == ["/lab"]:
                return self.reply(
                    200,
                    dict(
                        user_perm=perm,
                        dir_id="0" * 40,
                        dirent_list=[meta(k) for k in store],
                    ),
                )
            import uuid

            cap = str(uuid.uuid4())
            if name.endswith("/download-link/"):
                obj = q["path"][0][5:]
                if obj not in store:
                    return self.reply(404)
                url = "/seafhttp/files/" + cap + "/" + obj
                links[url] = obj
                return self.reply(200, origin + url)
            if (
                name.endswith("/upload-link/")
                and perm == "rw"
                and q.get("replace") == ["0"]
            ):
                url = "/seafhttp/upload-api/" + cap
                links[url] = "upload"
                return self.reply(200, origin + url)
        if name in links and self.headers.get("Authorization") is None:
            obj = links.pop(name)
            if self.command == "GET" and obj in store:
                return self.reply(200, store[obj])
            if (
                self.command == "POST"
                and obj == "upload"
                and q.get("ret-json") == ["1"]
            ):
                data = self.rfile.read(int(self.headers["Content-Length"]))
                msg = email.parser.BytesParser(policy=email.policy.default).parsebytes(
                    b"Content-Type: "
                    + self.headers["Content-Type"].encode()
                    + b"\r\n\r\n"
                    + data
                )
                fields = {
                    part.get_param("name", header="content-disposition"): part
                    for part in msg.iter_parts()
                }
                obj = fields["file"].get_filename()
                if (
                    fields["parent_dir"].get_payload() != "/lab"
                    or fields["replace"].get_payload() != "0"
                    or obj in store
                ):
                    return self.reply(409)
                store[obj] = fields["file"].get_payload(decode=True)
                return self.reply(200, [meta(obj)])
        return self.reply(400)

    def do_GET(self):
        audit.append((self.command, u.urlsplit(self.path).path.split("/")[1]))
        return self.dispatch()

    do_POST = do_GET
    do_PUT = do_GET


serv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Server)
origin = "https://127.0.0.1:" + str(serv.server_port)
ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
ctx.load_cert_chain(D / "local.crt", D / "local.key")
serv.socket = ctx.wrap_socket(serv.socket, server_side=True)
threading.Thread(target=serv.serve_forever, daemon=True).start()


def run(provider):
    print(provider, "admin" if via_admin else "cli", flush=True)
    archive = "archive-test.age" if provider == "seafile" else "archive/test.age"
    output = "restored-test.bin" if provider == "seafile" else "restored/test.bin"
    downloaded = D2 / "incoming.age"
    restored = D2 / "recover.age"
    for i, role in enumerate(roles):
        read = i in (0, 2)
        obj = ["source.bin", archive, archive, output][i]
        body = payload if i in (0, 3) else downloaded.read_bytes()
        req = {"bytes": len(body), "sha256": sha(body)}
        if read:
            dest = [downloaded, None, restored, None][i]
            req["destination"] = str(dest)
            if i == 0:
                req["recipient"] = recipient
            else:
                req["identity"] = key
        else:
            req["archive"] = str(downloaded if i == 1 else restored)
            req["identity"] = key
        if provider == "sia":
            p = dict(origin=origin, bucket="lab", object=obj)

            def grant(method):
                signed = presign(method, "/lab/" + obj)
                grants[(method, signed)] = time.time() + 300
                return save(role + "-" + method, origin + signed)

            p["get_url_file"] = grant("GET")
            if read:
                p.update(provider="sia-s3d", etag=etag(body))
            else:
                p.update(put_url_file=grant("PUT"), conditional_s3d_attested=True)
                req["confirm"] = "NEW-SIA-S3D:lab:" + obj
        else:
            tok = secrets.token_hex(18)
            apiTokens["Token " + tok] = "r" if read else "rw"
            conf = save(
                role + "-config.json",
                dict(origin=origin, repo_id=repo, directory="/lab"),
            )
            p = dict(
                provider="seafile",
                access=access[i],
                config=conf,
                token_file=save(role + "-token", tok),
            )
            req["name"] = obj
            if read:
                req.update(id=idof(body), version=idof(body))
            else:
                req["confirm"] = "NEW-SEAFILE:" + origin + ":" + repo + ":/lab:" + obj
        req["profile"] = save(role + "-profile.json", p)
        save(role + "-request.json", req)
        if read:
            if provider == "seafile":
                bad = dict(req, version="1" * 40)
            else:
                bad = dict(
                    req, profile=save(role + "-bad.json", dict(p, etag='"wrong"'))
                )
            execute(provider, role, bad, False)
            require(not dest.exists())
        else:
            execute(provider, role, dict(req, confirm="wrong"), False)
            require(obj not in store)
        before = len(audit)
        execute(provider, role, req)
        require(len(audit) > before)
        if read:
            require(
                subprocess.check_output(["age", "-d", "-i", key, str(dest)]) == payload
            )
            if i == 2:
                require(dest.read_bytes() == body)
        else:
            require(store[obj] == body)
        previous = store.copy()
        execute(provider, role, req, False)
        require(previous == store)
        if read:
            require(
                subprocess.check_output(["age", "-d", "-i", key, str(dest)]) == payload
            )
        if provider == "sia":
            grants.clear()
        else:
            apiTokens.clear()
        if read:
            execute(provider, role, dict(req, destination=str(D2 / "revoked")), False)
            require(not (D2 / "revoked").exists())
        print(provider, role, "OK", flush=True)
    require(store[output] == payload)
    print("PASS", provider, len(audit), "requests")


try:
    for via_admin in [False, True]:
        D2 = Path(tempfile.mkdtemp(dir=D))
        store = {"source.bin": payload}
        grants.clear()
        apiTokens.clear()
        links.clear()
        audit.clear()
        run(sys.argv[2])
finally:
    serv.shutdown()
    serv.server_close()
