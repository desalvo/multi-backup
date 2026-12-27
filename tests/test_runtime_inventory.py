"""Small archive fixtures, no guest or Docker daemon required."""
import io
from pathlib import Path
import runpy
import tarfile
import unittest


mod = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scripts/ci/runtime-inventory.py"))
SHA = "1" * 40
D = "sha256:" + "2" * 64


def database():
    return b"\n\n".join(("Package: " + k + "\nVersion: 1:2.3-1+deb12u5\nArchitecture: amd64\n"
                          "Status: install ok installed").encode()
                         for k in ("libc6", "age", "ca-certificates"))


def probe(entries):
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w") as archive:
        for path, content in entries:
            info = tarfile.TarInfo(path)
            if content is None:
                info.type = tarfile.SYMTYPE
                info.linkname = "/absent"
            else:
                info.size = len(content)
            archive.addfile(info, io.BytesIO(content or b""))
    data.seek(0)
    return mod["inventory"](data, {"usr/bin/tini"})


class RuntimeInventory(unittest.TestCase):
    def setUp(self):
        self.items = [("./usr/bin/tini", b"\x7fELF..."), (mod["DB"], database()),
                      ("usr/share/doc/age/copyright", b"fixture")]

    def test_exact_files_no_other_material(self):
        r = probe([*self.items, ("etc/example", b"omit")])
        self.assertEqual(set(r["files"]), {"usr/bin/tini"})
        self.assertEqual(len(r["packages"]), 3)
        self.assertEqual(len(r["packages"][0]["copyright_file_sha256"]), 64)
        self.assertNotIn("omit", str(r))

    def test_empty_incomplete_and_duplicate_database_denied(self):
        for db in (b"", b"Package: age", database() + b"\n\n" + database(),
                   database() + b"\nArchitecture: all", database().replace(b"amd64", b"arm64")):
            with self.assertRaises(ValueError):
                probe([self.items[0], (mod["DB"], db)])

    def test_links_duplicates_escapes_and_invalid_format(self):
        for items in (self.items[1:], self.items * 2, [*self.items, ("../untrusted", b"bad")],
                      [("usr/bin/tini", None), self.items[1]], [("usr/bin/tini", b"test"), self.items[1]]):
            with self.assertRaises(ValueError):
                probe(items)

    def test_image_must_match_source_identity_and_user(self):
        spec = {"Id": D, "Architecture": "amd64", "Os": "linux",
                "Config": {"User": "10001:10001", "Labels": {mod["LABEL"]: SHA}},
                "RootFS": {"Type": "layers", "Layers": [D]}}
        self.assertEqual(mod["image_identity"](spec, SHA)["diff_ids"], [D])
        for bad in (dict(spec, Id="latest"), dict(spec, Architecture="arm64"),
                    dict(spec, RootFS={"Type": "layers", "Layers": []}),
                    dict(spec, Config=dict(spec["Config"], User="0"))):
            with self.assertRaises(ValueError):
                mod["image_identity"](bad, SHA)
        with self.assertRaises(ValueError):
            mod["image_identity"](spec, "3" * 40)
