"""Cross-check the isolated expansion protocol models independently of Rust."""

import hashlib
import os
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
LAB = ROOT / "scripts" / "qualification"
expansion = runpy.run_path(str(LAB / "expansion.py"))
client = runpy.run_path(str(LAB / "expansion-client.py"))
prepare = runpy.run_path(str(LAB / "expansion-prepare.py"))["prepare"]
PAYLOAD = bytes(range(256))


class Lab:
    data = PAYLOAD

    def __init__(self, provider):
        self.provider = provider

    @staticmethod
    def sha(data):
        return hashlib.sha256(data).hexdigest()

    @staticmethod
    def save(name, value):
        # Expose ephemeral capability values to the protocol driver, never to logs.
        return value


class CloudContracts(unittest.TestCase):
    def test_file_creation_is_conditional_and_readback_is_pinned(self):
        for provider in ("azure-files", "oci-object"):
            with self.subTest(provider=provider):
                fixture = expansion["Cloud"](Lab(provider))
                profile, _ = fixture.write("b-out", Lab.sha(PAYLOAD))
                key = profile["object"]
                put = {"Host": expansion["hosts"](provider)[0]}
                get = dict(put)
                if provider == "azure-files":
                    put_url = f"/lab/{key}?" + profile["create_sas_file"]
                    get_url = f"/lab/{key}?" + profile["read_sas_file"]
                    get["x-ms-version"] = "2026-02-06"
                    put.update(get)
                    put["x-ms-type"] = "file"
                    put["x-ms-content-length"] = str(len(PAYLOAD))
                else:
                    put_url = f"/p/{profile['write_par_file']}/n/mb/b/lab/o/{key}"
                    get_url = f"/p/{profile['read_par_file']}/n/mb/b/lab/o/{key}"
                    put["If-None-Match"] = "*"
                with self.assertRaises(ValueError):
                    fixture.serve("PUT", get_url, put, PAYLOAD)
                status, headers, _ = fixture.serve("PUT", put_url, put, PAYLOAD)
                self.assertEqual(status, 201)
                self.assertEqual(
                    fixture.serve("PUT", put_url, put, PAYLOAD[::-1])[0], 412
                )
                get["If-Match"] = '"stale"'
                with self.assertRaises(ValueError):
                    fixture.serve("GET", get_url, get, b"")
                get["If-Match"] = headers["ETag"]
                self.assertEqual(fixture.serve("GET", get_url, get, b"")[2], PAYLOAD)
                fixture.check_write(key)

    def test_b2_append_versions_do_not_substitute_for_one_another(self):
        fixture = expansion["Cloud"](Lab("b2-native"))
        p, _ = fixture.write("b-out", Lab.sha(PAYLOAD))
        grant = {"Host": expansion["API"], "Authorization": p["write_token_file"]}
        headers = {
            "Host": expansion["POD"],
            "X-Bz-File-Name": fixture.expected,
            "X-Bz-Content-Sha1": hashlib.sha1(
                PAYLOAD, usedforsecurity=False
            ).hexdigest(),
            "X-Bz-File-Retention-Mode": "compliance",
            "X-Bz-File-Retention-Retain-Until-Timestamp": str(fixture.until),
        }
        ids = set()
        for _ in range(2):
            token = fixture.serve(
                "POST", "/b2api/v4/b2_get_upload_url", grant, b'{"bucketId":"lab"}'
            )[2]
            headers["Authorization"] = token["authorizationToken"]
            path = "/b2api/v4/b2_upload_file/1"
            key = fixture.serve("POST", path, headers, PAYLOAD)[2]["fileId"]
            ids.add(key)
            with self.assertRaises(ValueError):
                fixture.serve("POST", path, headers, PAYLOAD)
            url = f"/b2api/v4/b2_download_file_by_id?fileId={key}"
            get = {
                "Host": expansion["DOWNLOAD"],
                "Authorization": p["write_token_file"],
            }
            with self.assertRaises(ValueError):
                fixture.serve("GET", url, get, b"")
            get["Authorization"] = p["read_token_file"]
            _, version, data = fixture.serve("GET", url, get, b"")
            self.assertEqual((version["X-Bz-File-Id"], data), (key, PAYLOAD))
        self.assertEqual(len(ids), 2)
        self.assertEqual(len(fixture.snapshot()), 3)

    def test_azure_snapshot_is_mandatory(self):
        fixture = expansion["Cloud"](Lab("azure-files"))
        profile, _ = fixture.read("b-in", "source.bin")
        url = "/lab/source.bin?" + profile["sas_file"]
        get = {"Host": expansion["AZURE"], "x-ms-version": "2021-12-02"}
        for suffix in (
            "",
            "&sharesnapshot=stale",
            "&sharesnapshot=12&sharesnapshot=34",
        ):
            with self.assertRaises(ValueError):
                fixture.serve("GET", url + suffix, get, b"")
        self.assertEqual(fixture.reads, [])


@unittest.skipUnless(os.name == "posix", "Linux CLI fixtures")
class OfflineClients(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.ram = Path(temp.name).resolve() / "ram"
        self.ram.mkdir(mode=0o700)
        for directory in ("remote", "state", "stage"):
            (self.ram / directory).mkdir(mode=0o700)
        (self.ram / "remote" / "archive").mkdir()
        self.stage = self.ram / "stage" / "worker"
        self.stage.mkdir(mode=0o700)

    def test_mega_never_replaces_and_rejects_traversal(self):
        (self.ram / "client-role").write_text("mega")
        with patch.dict(os.environ, HOME=str(self.ram / "state")):
            store = client["Store"]("mega")
        src = self.stage / "item.age"
        src.write_bytes(PAYLOAD)
        args = [str(src), "/my-files/lab/archive/"]
        store.drive("mega-put", args)
        src.write_bytes(b"overwrite")
        with self.assertRaises(FileExistsError):
            store.drive("mega-put", args)
        self.assertEqual(store.get("archive/item.age"), PAYLOAD)
        with self.assertRaises(ValueError):
            store.drive(
                "mega-get", ["/my-files/lab/../state/item.age", str(self.stage)]
            )
        (self.ram / "remote" / "link").symlink_to(src)
        with self.assertRaises(ValueError):
            store.get("link")

    def test_storj_requires_a_restricted_grant_for_the_exact_object(self):
        (self.ram / "client-role").write_text("storj-native")
        with patch.dict(os.environ, HOME=str(self.stage)):
            store = client["Store"]("storj-native")
        config = self.stage / "config"
        config.mkdir()
        (config / "access.json").write_text('{"lab":"offline-fixture"}')
        base = ["--config-dir", str(config), "--interactive=false", "--analytics=false"]
        uri = "sj://lab/archive/backup.age"
        grant = [
            "access",
            "restrict",
            "--access",
            "lab",
            "--readonly=false",
            "--disallow-deletes=true",
            "--disallow-lists=true",
            "--disallow-writes=false",
            "--not-after",
            "+10m",
            "--prefix",
            uri,
            "--import-as",
            "mb-create",
        ]
        with self.assertRaises(ValueError):
            store.uplink(
                base + [s.replace("deletes=true", "deletes=false") for s in grant]
            )
        store.uplink(base + grant)
        src = self.stage / "new-object"
        src.write_bytes(PAYLOAD)
        cp = base + ["cp", "--access", "mb-create", "--progress=false", str(src)]
        with self.assertRaises(ValueError):
            store.uplink(cp + [uri + ".other"])
        store.uplink(cp + [uri])
        self.assertEqual(store.get("archive/backup.age"), PAYLOAD)

    def test_afs_adapter_requires_a_separate_unmodified_copy(self):
        relative = Path("plugins/afs/src/lib.rs")
        rust = self.ram / "rust"
        target = rust / relative
        target.parent.mkdir(parents=True)
        original = (ROOT / "rust" / relative).read_bytes()
        target.write_bytes(original + b"\n")
        with self.assertRaises(ValueError):
            prepare(rust)
        target.write_bytes(original)
        link = self.ram / "shared"
        os.link(target, link)
        with self.assertRaises(ValueError):
            prepare(rust)
        link.unlink()
        prepare(rust)
        adapted = target.read_text()
        self.assertIn("multi_backup_lab_ramfs_fixture", adapted)
        self.assertEqual(adapted.count("!=LAB_RAMFS_MAGIC"), 5)
        self.assertIn("==AFS_MAGIC", adapted)
        self.assertEqual((ROOT / "rust" / relative).read_bytes(), original)
        with self.assertRaises(ValueError):
            prepare(rust)
