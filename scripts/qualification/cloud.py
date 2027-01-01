"""Signed exact-object transfers against seven isolated HTTPS protocol fixtures.

The runner supplies a private network/mount namespace and ephemeral trust store.
No provider credentials are needed. This tests the real module and transport,
without claiming that a vendor account, OAuth grant or service was exercised.
"""

import base64
import json
import re
import secrets
from dataclasses import dataclass, field
from email import policy
from email.parser import BytesParser
from http.server import BaseHTTPRequestHandler
from urllib.parse import parse_qs, unquote, urlsplit

_HOSTS = {
    "box": ("api.box.com", "upload.box.com"),
    "dropbox": ("api.dropboxapi.com", "content.dropboxapi.com"),
    "google-drive": ("www.googleapis.com",),
    "onedrive": ("graph.microsoft.com", "lab.1drv.com"),
    "pcloud": ("eapi.pcloud.com", "c63.pcloud.com"),
    "kdrive": ("888.connect.kdrive.infomaniak.com",),
    "gcs": ("storage.googleapis.com",),
}
_ACCESS = {
    "b-in": "backup-read",
    "b-out": "archive-write",
    "r-in": "recovery-read",
    "r-out": "restore-write",
}
_DAV = f"https://{_HOSTS['kdrive'][0]}/lab/"


def hosts(provider):
    return list(_HOSTS[provider])


def require(condition, reason="unexpected cloud fixture request"):
    if not condition:
        raise ValueError(reason)


@dataclass
class Reply:
    status: int
    payload: bytes | dict = b""
    headers: dict = field(default_factory=dict)


def multipart(headers, body):
    kind = headers["Content-Type"].encode("ascii")
    message = BytesParser(policy=policy.default).parsebytes(
        b"Content-Type: " + kind + b"\r\n\r\n" + body
    )
    require(message.is_multipart() and not message.defects)
    *fields, file = message.iter_parts()
    require(file.get_content_type() == "application/octet-stream")
    return fields, file.get_filename(), file.get_payload(decode=True)


class Fixture:
    """One owned folder per run. Metadata and readbacks derive from stored bytes."""

    def __init__(self, provider, data):
        self.provider = provider
        self.api = hosts(provider)[0]
        self.token = secrets.token_hex(24)
        self.names = ("source.bin", "archive-lab.age", "restored-lab.bin")
        if provider == "gcs":
            self.names = ("source.bin", "archive/lab.age", "restored/lab.bin")
        self.ids = {
            name: ("id:" if provider == "dropbox" else "") + str(i)
            for i, name in enumerate(self.names, 101)
        }
        self.versions = {name: str(i) for i, name in enumerate(self.names, 1101)}
        if provider == "kdrive":
            self.versions = {name: f'"{v}"' for name, v in self.versions.items()}
        self.objects = {self.names[0]: data}
        self.locks = {}
        self.sessions = set()
        self.downloads = []
        self.reject_auth = False
        self.denials = 0
        self.failed = False

    def name_for(self, identifier):
        for name, value in self.ids.items():
            if identifier == value:
                return name
        raise ValueError("unrecognized cloud object ID")

    def read(self, name, headers=None):
        data = self.objects[name]
        if data:
            self.downloads.append(name)
        return Reply(200, data, headers or {})

    def create(self, name, data):
        require(name in self.names[1:] and data)
        if name in self.objects:
            return False
        self.objects[name] = data
        return True

    def request(self, method, raw_path, headers, body):
        host = headers["Host"].removesuffix(":443")
        require(host in hosts(self.provider))
        auth = headers.get("Authorization")
        if host in ("lab.1drv.com", "c63.pcloud.com"):
            require(auth is None, "credential forwarded to a content capability")
        else:
            expected = f"Bearer {self.token}"
            if self.provider == "kdrive":
                pair = f"lab:{self.token}".encode()
                expected = "Basic " + base64.b64encode(pair).decode()
            require(auth == expected, "wrong fixture credential")
            if self.reject_auth:
                self.denials += 1
                return Reply(401)
        uri = urlsplit(raw_path)
        require(not uri.scheme and not uri.netloc and not uri.fragment)
        query = parse_qs(uri.query, strict_parsing=True)
        route = {
            "box": self.box,
            "google-drive": self.google,
            "onedrive": self.graph,
            "dropbox": self.dropbox,
            "gcs": self.gcs,
            "pcloud": self.pcloud,
            "kdrive": self.dav,
        }[self.provider]
        return route(method, host, unquote(uri.path), query, headers, body)

    def metadata(self, name):
        identifier, version = self.ids[name], self.versions[name]
        size = len(self.objects[name])
        item = {"id": identifier, "name": name, "size": size}
        if self.provider == "box":
            return {
                **item,
                "type": "file",
                "item_status": "active",
                "file_version": {"id": version},
                "parent": {"id": "888"},
            }
        if self.provider == "google-drive":
            return {
                **item,
                "size": str(size),
                "version": version,
                "trashed": False,
                "mimeType": "application/octet-stream",
                "parents": ["888"],
            }
        if self.provider == "onedrive":
            return {
                **item,
                "file": {},
                "eTag": version,
                "parentReference": {"id": "888", "driveId": "dd01"},
                "@microsoft.graph.downloadUrl": f"https://lab.1drv.com/read/{identifier}",
            }
        if self.provider == "dropbox":
            return {**item, ".tag": "file", "rev": version, "path_lower": "/lab/" + name}
        if self.provider == "pcloud":
            return {
                "name": name,
                "size": size,
                "fileid": int(identifier),
                "hash": int(version),
                "isfolder": False,
                "ismine": True,
                "isshared": False,
                "parentfolderid": 888,
            }
        raise ValueError("unexpected metadata request")

    def box(self, method, host, path, query, headers, body):
        if host != self.api:
            require(method == "POST" and path == "/api/2.0/files/content")
            fields, name, data = multipart(headers, body)
            (attributes,) = fields
            require(
                json.loads(attributes.get_payload(decode=True))
                == {"name": name, "parent": {"id": "888"}}
            )
            if not self.create(name, data):
                return Reply(409)
            return Reply(201, {"entries": [self.metadata(name)]})
        require(method == "GET")
        if path == "/2.0/users/me":
            return Reply(200, {"id": "555"})
        if path == "/2.0/folders/888":
            return Reply(200, {"id": "888", "type": "folder", "item_status": "active"})
        match = re.fullmatch(r"/2\.0/files/(\d+)(/content)?", path)
        require(match)
        name = self.name_for(match[1])
        if match[2]:
            require(query == {"version": [self.versions[name]]})
            return self.read(name)
        return Reply(200, self.metadata(name))

    def google(self, method, host, path, query, headers, body):
        if method == "POST":
            require(path == "/upload/drive/v3/files" and query["uploadType"] == ["multipart"])
            fields, _, data = multipart(headers, body)
            (attributes,) = fields
            item = json.loads(attributes.get_payload(decode=True))
            name = self.name_for(item["id"])
            require(item["parents"] == ["888"] and item["name"] == name)
            if not self.create(name, data):
                return Reply(409)
            return Reply(201, self.metadata(name))
        require(method == "GET")
        if path == "/drive/v3/about":
            return Reply(200, {"user": {"permissionId": "555"}})
        if path == "/drive/v3/files/888":
            return Reply(
                200,
                {
                    "id": "888",
                    "mimeType": "application/vnd.google-apps.folder",
                    "trashed": False,
                    "capabilities": {"canAddChildren": True},
                },
            )
        require(path.startswith("/drive/v3/files/"))
        name = self.name_for(path.removeprefix("/drive/v3/files/"))
        if name not in self.objects:
            return Reply(404)
        if query.get("alt") == ["media"]:
            return self.read(name)
        return Reply(200, self.metadata(name))

    def graph(self, method, host, path, query, headers, body):
        if host != self.api:
            if method == "GET" and path.startswith("/read/"):
                return self.read(self.name_for(path.removeprefix("/read/")))
            name = path.removeprefix("/upload/")
            require(method == "PUT" and path.startswith("/upload/") and name in self.sessions)
            require(headers["Content-Range"] == f"bytes 0-{len(body) - 1}/{len(body)}")
            self.sessions.remove(name)
            if not self.create(name, body):
                return Reply(409)
            return Reply(201, self.metadata(name))
        drive = "/v1.0/drives/dd01"
        parent = drive + "/items/888"
        if method == "POST":
            name = json.loads(body)["item"]["name"]
            require(name in self.names[1:] and path == f"{parent}:/{name}:/createUploadSession")
            require(json.loads(body)["item"]["@microsoft.graph.conflictBehavior"] == "fail")
            self.sessions.add(name)
            return Reply(200, {"uploadUrl": f"https://lab.1drv.com/upload/{name}"})
        require(method == "GET")
        if path == "/v1.0/me":
            return Reply(200, {"id": "555"})
        if path == drive:
            return Reply(200, {"id": "dd01"})
        if path == parent:
            return Reply(200, {"id": "888", "folder": {}})
        if path.startswith(parent + ":/"):
            name = path.removeprefix(parent + ":/")
            require(name in self.names[1:])
            if name not in self.objects:
                return Reply(404)
        else:
            require(path.startswith(drive + "/items/"))
            name = self.name_for(path.removeprefix(drive + "/items/"))
        return Reply(200, self.metadata(name))

    def dropbox(self, method, host, path, query, headers, body):
        require(method == "POST")
        if host == self.api:
            if path == "/2/users/get_current_account":
                return Reply(200, {"account_id": "dbid:555"})
            require(path == "/2/files/get_metadata")
            identifier = json.loads(body)["path"]
            if identifier == "id:888":
                return Reply(200, {".tag": "folder", "id": identifier, "path_lower": "/lab"})
            return Reply(200, self.metadata(self.name_for(identifier)))
        arg = json.loads(headers["Dropbox-API-Arg"])
        if path == "/2/files/download":
            for name, version in self.versions.items():
                if arg["path"] == f"rev:{version}":
                    return self.read(name, {"Dropbox-API-Result": json.dumps(self.metadata(name))})
            return Reply(409)
        require(path == "/2/files/upload" and arg["path"].startswith("id:888/"))
        require(
            arg["mode"] == "add" and arg["autorename"] is False and arg["strict_conflict"] is True
        )
        name = arg["path"].removeprefix("id:888/")
        if not self.create(name, body):
            return Reply(409)
        return Reply(200, self.metadata(name))

    def gcs(self, method, host, path, query, headers, body):
        require(headers["x-goog-user-project"] == "labproject")
        bucket = "/storage/v1/b/lab-bucket/o"
        if method == "GET":
            require(path.startswith(bucket + "/"))
            name = path.removeprefix(bucket + "/")
            version = self.versions[name]
            if query != {"alt": ["media"], "generation": [version], "ifGenerationMatch": [version]}:
                return Reply(412)
            return self.read(name)
        require(method == "POST" and path == "/upload" + bucket)
        require(query["uploadType"] == ["media"] and query["ifGenerationMatch"] == ["0"])
        (name,) = query["name"]
        if not self.create(name, body):
            return Reply(412)
        return Reply(
            200,
            {
                "bucket": "lab-bucket",
                "name": name,
                "generation": self.versions[name],
                "size": str(len(body)),
            },
        )

    def pcloud(self, method, host, path, query, headers, body):
        if host != self.api:
            require(method == "GET" and path.startswith("/read/"))
            return self.read(self.name_for(path.removeprefix("/read/")))
        result = {"result": 0}
        if method == "POST":
            require(path == "/uploadfile")
            fields, name, data = multipart(headers, body)
            options = {
                part.get_param("name", header="Content-Disposition"): part.get_payload(decode=True)
                for part in fields
            }
            require(options == {"folderid": b"888", "nopartial": b"1", "renameifexists": b"1"})
            if not self.create(name, data):
                return Reply(409)
            return Reply(
                200, {**result, "fileids": [int(self.ids[name])], "metadata": [self.metadata(name)]}
            )
        require(method == "GET")
        if path == "/userinfo":
            return Reply(200, {**result, "userid": 555})
        if path == "/listfolder":
            require(query == {"folderid": ["888"], "recursive": ["0"], "nofiles": ["0"]})
            folder = {
                "folderid": 888,
                "isfolder": True,
                "ismine": True,
                "isshared": False,
                "contents": [self.metadata(name) for name in self.objects],
            }
            return Reply(200, {**result, "metadata": folder})
        (identifier,) = query["fileid"]
        name = self.name_for(identifier)
        if path == "/stat":
            return Reply(200, {**result, "metadata": self.metadata(name)})
        require(path == "/getfilelink" and query["forcedownload"] == ["1"])
        return Reply(200, {**result, "hosts": ["c63.pcloud.com"], "path": "/read/" + identifier})

    def dav(self, method, host, path, query, headers, body):
        require(path.startswith("/lab/") and not query)
        name = path.removeprefix("/lab/")
        probe = re.fullmatch(r"mb-lock-probe-[0-9a-f]{32}\.txt", name)
        require(probe or name in self.names)
        if method == "HEAD":
            return Reply(200 if name in self.objects else 404)
        if method == "GET":
            if name not in self.objects:
                return Reply(404)
            if name in self.locks or probe:
                return self.read(name)
            if headers.get("If-Match") != self.versions[name]:
                return Reply(412)
            return self.read(name, {"ETag": self.versions[name]})
        if method == "LOCK":
            require(headers["Depth"] == "0" and b"<D:exclusive/>" in body)
            if name in self.locks or name in self.objects:
                return Reply(423)
            self.locks[name] = f"<opaquelocktoken:{secrets.token_hex(16)}>"
            self.objects[name] = b""
            return Reply(201, headers={"Lock-Token": self.locks[name]})
        if method == "PUT":
            if name not in self.locks or headers.get("If") != f"({self.locks[name]})":
                return Reply(423)
            require(not self.objects[name] and body)
            self.objects[name] = body
            return Reply(204)
        if method == "UNLOCK":
            require(headers["Lock-Token"] == self.locks[name])
            del self.locks[name]
            return Reply(204)
        require(method == "DELETE" and probe and name not in self.locks)
        del self.objects[name]
        return Reply(204)


def handler_for(fixture):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            # Capability paths, credentials and object names stay in the lab.
            pass

        def serve(self):
            try:
                require(self.client_address[0] == "127.0.0.1")
                require(not self.headers.get_all("Transfer-Encoding"))
                for name in ("Host", "Authorization", "Content-Length"):
                    require(len(self.headers.get_all(name, [])) <= 1)
                size = int(self.headers.get("Content-Length", "0"))
                require(0 <= size <= 128 * 1024)
                body = self.rfile.read(size)
                require(len(body) == size)
                result = fixture.request(self.command, self.path, self.headers, body)
            except (KeyError, ValueError, TypeError, IndexError, AttributeError):
                fixture.failed = True
                result = Reply(400)
            data = result.payload
            kind = "application/octet-stream"
            if isinstance(data, dict):
                data = json.dumps(data).encode()
                kind = "application/json"
            self.send_response(result.status)
            self.send_header("Content-Type", kind)
            if result.status != 204:
                self.send_header("Content-Length", str(len(data)))
            for key, value in result.headers.items():
                self.send_header(key, value)
            self.end_headers()
            if data and self.command != "HEAD":
                self.wfile.write(data)

        do_GET = do_POST = do_PUT = do_LOCK = do_UNLOCK = do_HEAD = do_DELETE = serve

    return Handler


def profiles(lab, fixture):
    provider = lab.provider
    if provider == "kdrive":
        config = {"drive_id": "888", "endpoint": _DAV, "username": "lab"}
        base = {"credential": lab.save("credential.json", {"password": fixture.token})}
    else:
        token = lab.save("bearer", fixture.token)
        if provider == "gcs":
            profile = lab.save(
                "profile.json",
                {
                    "provider": provider,
                    "account": "labproject",
                    "bucket": "lab-bucket",
                    "credential_file": token,
                },
            )
            return dict.fromkeys(_ACCESS, profile)
        if provider == "pcloud":
            config = {
                "region": "eu",
                "user_id": 555,
                "folder_id": 888,
                "write_privilege_attested": True,
            }
            base = {"token_file": token}
        else:
            principal = "dbid:555" if provider == "dropbox" else "555"
            parent = "id:888" if provider == "dropbox" else "888"
            config = {
                "provider": provider,
                "principal_id": principal,
                "parent_id": parent,
                "token_file": token,
            }
            if provider == "onedrive":
                config["drive_id"] = "dd01"
            base = {}
    base.update(provider=provider, config=lab.save("config.json", config))
    return {
        role: lab.save(f"{role}.json", {**base, "access": access})
        for role, access in _ACCESS.items()
    }


def remote_fields(fixture, name, writing):
    provider = fixture.provider
    identifier = fixture.ids[name]
    if provider == "kdrive":
        fields = {"object": name}
        confirmation = f"NEW-DAV:kdrive:{_DAV}:lab:{name}"
    elif provider == "gcs":
        fields = {"object": name}
        confirmation = f"NEW-OBJECT:gcs:labproject:lab-bucket:{name}"
    elif provider == "pcloud":
        fields = {"name": name}
        if not writing:
            fields["id"] = identifier
        confirmation = f"NEW-PCLOUD:eu:555:888:{name}"
    else:
        fields = {"name": name} if writing else {"id": identifier}
        if provider == "google-drive" and writing:
            fields["new_id"] = identifier
        drive = "dd01" if provider == "onedrive" else "-"
        principal = "dbid:555" if provider == "dropbox" else "555"
        parent = "id:888" if provider == "dropbox" else "888"
        confirmation = (
            f"NEW-CLOUD:{provider}:{principal}:{drive}:{parent}:{name}:{fields.get('new_id', '-')}"
        )
    if writing:
        fields["confirm"] = confirmation
    else:
        fields["version"] = fixture.versions[name]
    return fields


def transfer(lab, fixture, role, request, name, data):
    request = {
        **request,
        **remote_fields(fixture, name, role.endswith("-out")),
        "bytes": len(data),
        "sha256": lab.sha(data),
    }
    destination = request.get("destination")

    def refuse(**changes):
        snapshot = fixture.objects.copy()
        local = destination.read_bytes() if destination and destination.exists() else None
        lab.task(role, {**request, **changes}, ok=False)
        require(not fixture.failed, "invalid cloud fixture exchange")
        require(
            not fixture.sessions and not fixture.locks and fixture.objects == snapshot,
            "refused transfer changed remote state",
        )
        if destination:
            if local is None:
                require(
                    not destination.exists() and not destination.is_symlink(),
                    "refused input published a local file",
                )
            else:
                require(destination.read_bytes() == local, "refused input changed a local file")

    # Exercise an actual HTTP authorization failure as well as local input checks.
    previous = fixture.denials
    fixture.reject_auth = True
    refuse()
    fixture.reject_auth = False
    require(fixture.denials > previous, "missing provider authorization denial")
    refuse(sha256=lab.sha(data + b"wrong"))
    if "identity" in request:
        refuse(identity=lab.wrong)
    if destination:
        refuse(version='"9999"' if fixture.provider == "kdrive" else "9999")
    else:
        refuse(confirm=request["confirm"] + "-wrong")

    expected = fixture.objects.copy()
    expected[name] = data
    fixture.downloads.clear()
    lab.task(role, request)
    require(
        not fixture.failed and not fixture.locks and not fixture.sessions,
        "incomplete cloud protocol exchange",
    )
    require(
        name in fixture.downloads and fixture.objects == expected,
        "missing remote readback or unexpected object contents",
    )
    if destination:
        sealed = destination.read_bytes()
        require(lab.decrypt(sealed) == lab.data, "incorrect decrypted input")
        if role == "r-in":
            require(sealed == data, "recovery changed archive bytes")
    refuse()  # Duplicate publication must leave the existing target intact.


def run(lab):
    fixture = Fixture(lab.provider, lab.data)
    profile = profiles(lab, fixture)
    source, archive, restored = fixture.names
    first = lab.root / "backup.age"
    second = lab.root / "recovery.age"
    with lab.https(handler_for(fixture)):
        transfer(
            lab,
            fixture,
            "b-in",
            {"profile": profile["b-in"], "destination": first, "recipient": lab.recipient},
            source,
            lab.data,
        )
        transfer(
            lab,
            fixture,
            "b-out",
            {"profile": profile["b-out"], "archive": first, "identity": lab.key},
            archive,
            first.read_bytes(),
        )
        transfer(
            lab,
            fixture,
            "r-in",
            {"profile": profile["r-in"], "destination": second, "identity": lab.key},
            archive,
            fixture.objects[archive],
        )
        transfer(
            lab,
            fixture,
            "r-out",
            {"profile": profile["r-out"], "archive": second, "identity": lab.key},
            restored,
            lab.data,
        )
