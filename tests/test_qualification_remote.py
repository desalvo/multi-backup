"""Offline-only checks for the three remote qualification contracts."""

import runpy
import tempfile
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from urllib.parse import parse_qs, urlsplit

REMOTE = runpy.run_path(
    str(Path(__file__).resolve().parents[1] / "scripts/qualification/remote.py")
)
Store = REMOTE["Store"]
PAYLOAD = bytes(range(256)) + b"\x00\r\n\xff\r\n"


class RemoteContracts(unittest.TestCase):
    def test_github_rejects_modified_fixture_before_running_git(self):
        with tempfile.TemporaryDirectory() as root:
            directory = Path(root) / "mb-gh-lab.offline"
            directory.mkdir()
            (directory / "fixture.py").write_text("raise RuntimeError")
            with self.assertRaises(ValueError):
                REMOTE["run"](SimpleNamespace(provider="github", root=Path(root)))
            self.assertEqual(list(directory.iterdir()), [directory / "fixture.py"])

    def test_seafile_requires_matching_grant_and_single_use_link(self):
        fixture = Store("seafile", PAYLOAD)
        token = {"Authorization": "Token local"}
        route = "/api/v2.1/via-repo-token/download-link/?path=%2Flab%2Fsource.bin"
        self.assertEqual(fixture.seafile("GET", route, token, b"")[0], 403)
        fixture.grants["Token local"] = "r"
        status, link = fixture.seafile("GET", route, token, b"")
        self.assertEqual(status, 200)
        path = urlsplit(link).path
        with self.assertRaises(ValueError):
            fixture.seafile("GET", path, token, b"")
        self.assertEqual(fixture.seafile("GET", path, {}, b""), (200, PAYLOAD))
        self.assertEqual(fixture.seafile("GET", path, {}, b"")[0], 403)
        self.assertEqual(fixture.reads, ["source.bin"])

    def test_seafile_write_requires_role_and_no_replacement(self):
        fixture = Store("seafile", PAYLOAD)
        token = {"Authorization": "Token local"}
        route = "/api/v2.1/via-repo-token/upload-link/?path=%2Flab&from=api&replace=0"
        fixture.grants["Token local"] = "r"
        with self.assertRaises(ValueError):
            fixture.seafile("GET", route, token, b"")
        fixture.grants["Token local"] = "rw"
        with self.assertRaises(ValueError):
            fixture.seafile("GET", route[:-1] + "1", token, b"")
        body = (
            b'--part\r\nContent-Disposition: form-data; name="parent_dir"\r\n\r\n/lab\r\n'
            b'--part\r\nContent-Disposition: form-data; name="replace"\r\n\r\n0\r\n'
            b'--part\r\nContent-Disposition: form-data; name="file"; filename="archive-test.age"\r\n'
            b"Content-Type: application/octet-stream\r\n\r\n" + PAYLOAD + b"\r\n--part--\r\n"
        )
        headers = {"Content-Type": "multipart/form-data; boundary=part"}
        for data, expected in ((body, 200), (body.replace(PAYLOAD, b"overwrite"), 409)):
            _, link = fixture.seafile("GET", route, token, b"")
            status, _ = fixture.seafile("POST", urlsplit(link).path + "?ret-json=1", headers, data)
            self.assertEqual(status, expected)
        self.assertEqual(fixture.objects["archive-test.age"], PAYLOAD)

    def test_sia_exact_method_and_scoped_writes(self):
        fixture = Store("sia", PAYLOAD)
        path = "/lab/archive/test.age"
        put = REMOTE["presign"]("PUT", path, b"fixture")
        get = REMOTE["presign"]("GET", path, b"fixture")
        for method, url in (("PUT", put), ("GET", get)):
            fields = parse_qs(urlsplit(url).query)
            self.assertEqual(
                fields["X-Amz-SignedHeaders"], ["host;if-none-match" if method == "PUT" else "host"]
            )
            fixture.grants[method, url] = time.monotonic() + 300
        self.assertEqual(fixture.sia("PUT", get, {}, PAYLOAD)[0], 403)
        self.assertEqual(fixture.sia("PUT", put, {}, PAYLOAD)[0], 412)
        head = {"If-None-Match": "*"}
        self.assertEqual(fixture.sia("PUT", put, head, PAYLOAD)[0], 200)
        self.assertEqual(fixture.sia("PUT", put, head, b"overwrite")[0], 412)
        self.assertEqual(fixture.sia("GET", get, {"If-Match": '"wrong"'}, b"")[0], 412)
        pin = {"If-Match": REMOTE["etag"](PAYLOAD)}
        self.assertEqual(fixture.sia("GET", get, pin, b""), (200, PAYLOAD))
        fixture.grants["GET", get] = time.monotonic() - 1
        self.assertEqual(fixture.sia("GET", get, pin, b"")[0], 403)
