"""Contract checks for the offline cloud fixtures, independent of signed module runs."""

import base64
import json
import runpy
import unittest
from pathlib import Path

cloud = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scripts/qualification/cloud.py"))
Fixture = cloud["Fixture"]
PAYLOAD = bytes(range(256)) + b"\x00\r\n\xff\r\n"


def request(fixture, method, path, body=b"", **headers):
    headers.setdefault("Host", fixture.api)
    headers.setdefault("Authorization", "Bearer " + fixture.token)
    return fixture.request(method, path, headers, body)


class CloudProtocol(unittest.TestCase):
    def test_auth_failure_does_not_expose_data(self):
        for provider in ("box", "dropbox", "google-drive", "onedrive", "pcloud", "gcs"):
            with self.subTest(provider=provider):
                fixture = Fixture(provider, PAYLOAD)
                with self.assertRaises(ValueError):
                    request(fixture, "GET", "/", Authorization="Bearer wrong")
                fixture.reject_auth = True
                self.assertEqual(request(fixture, "GET", "/").status, 401)
                self.assertEqual(fixture.denials, 1)
                self.assertEqual(fixture.downloads, [])

    def test_capability_hosts_must_receive_no_credentials(self):
        for provider in ("onedrive", "pcloud"):
            fixture = Fixture(provider, PAYLOAD)
            host = cloud["hosts"](provider)[1]
            with self.assertRaises(ValueError):
                request(fixture, "GET", "/read/101", Host=host)
            self.assertEqual(
                fixture.request("GET", "/read/101", {"Host": host}, b"").payload, PAYLOAD
            )

    def test_box_and_drive_multipart_roundtrip(self):
        for provider, route, info in [
            ("box", "/api/2.0/files/content", {"parent": {"id": "888"}}),
            (
                "google-drive",
                "/upload/drive/v3/files?uploadType=multipart",
                {"id": "102", "parents": ["888"]},
            ),
        ]:
            fixture = Fixture(provider, PAYLOAD)
            name = fixture.names[1]
            head = {
                "Content-Type": "multipart/related; boundary=example",
                "Host": cloud["hosts"](provider)[-1],
            }
            body = (
                b"--example\r\nContent-Type: application/json\r\n\r\n"
                + json.dumps({**info, "name": name}).encode()
                + b'\r\n--example\r\nContent-Disposition: form-data; name="file"; filename="'
                + name.encode()
                + b'"\r\nContent-Type: application/octet-stream\r\n\r\n'
                + PAYLOAD
                + b"\r\n--example--\r\n"
            )
            self.assertEqual(request(fixture, "POST", route, body, **head).status, 201)
            conflict = body.replace(PAYLOAD, b"wrong")
            self.assertEqual(request(fixture, "POST", route, conflict, **head).status, 409)
            self.assertEqual(fixture.objects[name], PAYLOAD)

    def test_graph_requires_creation_session(self):
        fixture = Fixture("onedrive", PAYLOAD)
        name = fixture.names[1]
        headers = {
            "Host": "lab.1drv.com",
            "Content-Range": f"bytes 0-{len(PAYLOAD) - 1}/{len(PAYLOAD)}",
        }
        route = f"/upload/{name}"
        with self.assertRaises(ValueError):
            fixture.request("PUT", route, headers, PAYLOAD)
        session = f"/v1.0/drives/dd01/items/888:/{name}:/createUploadSession"
        body = json.dumps(
            {"item": {"name": name, "@microsoft.graph.conflictBehavior": "fail"}}
        ).encode()
        self.assertEqual(request(fixture, "POST", session, body).status, 200)
        self.assertEqual(fixture.request("PUT", route, headers, PAYLOAD).status, 201)
        with self.assertRaises(ValueError):
            fixture.request("PUT", route, headers, PAYLOAD)
        self.assertEqual(fixture.objects[name], PAYLOAD)

    def test_dropbox_revision_and_conflict(self):
        fixture = Fixture("dropbox", PAYLOAD)
        head = {
            "Host": "content.dropboxapi.com",
            "Dropbox-API-Arg": json.dumps(
                {
                    "path": "id:888/archive-lab.age",
                    "mode": "add",
                    "autorename": False,
                    "strict_conflict": True,
                }
            ),
        }
        self.assertEqual(request(fixture, "POST", "/2/files/upload", PAYLOAD, **head).status, 200)
        self.assertEqual(
            request(fixture, "POST", "/2/files/upload", b"overwrite", **head).status, 409
        )
        for version, status in (("1102", 200), ("9999", 409)):
            head["Dropbox-API-Arg"] = json.dumps({"path": "rev:" + version})
            reply = request(fixture, "POST", "/2/files/download", **head)
            self.assertEqual(reply.status, status)
            if status == 200:
                self.assertEqual(reply.payload, PAYLOAD)

    def test_gcs_requires_zero_generation_then_exact_pin(self):
        fixture = Fixture("gcs", PAYLOAD)
        head = {"x-goog-user-project": "labproject"}
        path = "/storage/v1/b/lab-bucket/o"
        route = f"/upload{path}?uploadType=media&name=archive%2Flab.age&ifGenerationMatch=0"
        self.assertEqual(request(fixture, "POST", route, PAYLOAD, **head).status, 200)
        self.assertEqual(request(fixture, "POST", route, b"overwrite", **head).status, 412)
        pin = f"{path}/archive%2Flab.age?alt=media&generation=1102&ifGenerationMatch="
        self.assertEqual(request(fixture, "GET", pin + "1101", **head).status, 412)
        self.assertEqual(request(fixture, "GET", pin + "1102", **head).payload, PAYLOAD)

    def test_kdrive_reservation_excludes_competitors(self):
        fixture = Fixture("kdrive", PAYLOAD)
        pair = base64.b64encode(f"lab:{fixture.token}".encode()).decode()
        head = {"Authorization": "Basic " + pair}
        path = "/lab/archive-lab.age"
        lock = request(fixture, "LOCK", path, b"<D:exclusive/>", Depth="0", **head)
        self.assertEqual(lock.status, 201)
        self.assertEqual(
            request(fixture, "LOCK", path, b"<D:exclusive/>", Depth="0", **head).status, 423
        )
        self.assertEqual(request(fixture, "PUT", path, PAYLOAD, **head).status, 423)
        head["If"] = f"({lock.headers['Lock-Token']})"
        self.assertEqual(request(fixture, "PUT", path, PAYLOAD, **head).status, 204)
        self.assertEqual(request(fixture, "UNLOCK", path, **head, **lock.headers).status, 204)
        self.assertEqual(request(fixture, "GET", path, **head).status, 412)
        head["If-Match"] = '"1102"'
        self.assertEqual(request(fixture, "GET", path, **head).payload, PAYLOAD)
        with self.assertRaises(ValueError):
            request(fixture, "DELETE", path, **head)

    def test_pcloud_multipart_and_stat_agree(self):
        fixture = Fixture("pcloud", PAYLOAD)
        fields = b"".join(
            f'--example\r\nContent-Disposition: form-data; name="{k}"\r\n\r\n{v}\r\n'.encode()
            for k, v in (("folderid", "888"), ("nopartial", "1"), ("renameifexists", "1"))
        )
        body = (
            fields
            + b'--example\r\nContent-Disposition: form-data; name="file"; filename="archive-lab.age"\r\n'
            + b"Content-Type: application/octet-stream\r\n\r\n"
            + PAYLOAD
            + b"\r\n--example--\r\n"
        )
        headers = {"Content-Type": "multipart/form-data; boundary=example"}
        result = request(fixture, "POST", "/uploadfile", body, **headers)
        self.assertEqual(result.status, 200)
        stat = request(fixture, "GET", "/stat?fileid=102")
        self.assertEqual(result.payload["metadata"], [stat.payload["metadata"]])
        self.assertEqual(fixture.objects["archive-lab.age"], PAYLOAD)
        with self.assertRaises(ValueError):
            request(fixture, "POST", "/uploadfile", body.replace(b"888", b"777"), **headers)
