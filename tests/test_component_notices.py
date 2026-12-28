"""Small inert inputs for the offline crate and wheel inspector."""
import io
import runpy
import tarfile
import unittest
import zipfile
from pathlib import Path


tools = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scripts/ci/component-notices.py"))
digest = tools["digest"]
manifest = b'[package]\nname="example"\nversion="1.0"\nlicense="MIT"\n'
metadata = b"Name: Example\nVersion: 1.0\nLicense-Expression: MIT\n\n"


def make(kind, files):
    stream = io.BytesIO()
    if kind == "crate":
        with tarfile.open(fileobj=stream, mode="w:gz") as archive:
            for path, data in files:
                row = tarfile.TarInfo("example-1.0/" + path)
                row.size = len(data)
                archive.addfile(row, io.BytesIO(data))
    else:
        with zipfile.ZipFile(stream, "w") as archive:
            for path, data in files:
                archive.writestr(path, data)
    return stream.getvalue()


class ComponentNotices(unittest.TestCase):
    examples = (("crate", ("Cargo.toml", manifest)), ("wheel", ("example-1.0.dist-info/METADATA", metadata)))

    def test_hash_and_identity_checked_before_acceptance(self):
        for kind, doc in self.examples:
            data = make(kind, [doc, ("LICENSE.txt", b"fixture")])
            self.assertEqual(tools[kind](data, "example", "1.0", digest(data)),
                             dict(declaration="MIT", notices={"LICENSE.txt": digest(b"fixture")}))
            for version, sha in [("1.0", "0" * 64), ("1.1", digest(data))]:
                with self.subTest(kind=kind, version=version), self.assertRaises(ValueError):
                    tools[kind](data, "example", version, sha)

    def test_no_invented_notices(self):
        for kind, doc in self.examples:
            data = make(kind, [doc])
            self.assertEqual(tools[kind](data, "example", "1.0", digest(data))["notices"], {})

    def test_ambiguous_metadata_or_path_rejected(self):
        for kind, doc in self.examples:
            for files in [[doc, ("../LICENSE", b"a")], [("LICENSE", b"a")], [doc, ("LICENSE", b"")]]:
                data = make(kind, files)
                with self.subTest(kind=kind), self.assertRaises(ValueError):
                    tools[kind](data, "example", "1.0", digest(data))
        for files in [[self.examples[1][1], ("other.dist-info/METADATA", metadata)],
                      [("example-1.0.dist-info/METADATA", b"Name: Example\n" + metadata)]]:
            data = make("wheel", files)
            with self.assertRaises(ValueError):
                tools["wheel"](data, "example", "1.0", digest(data))
