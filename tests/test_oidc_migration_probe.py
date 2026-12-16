import importlib.util
import pathlib
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("probe", pathlib.Path(__file__).resolve().parents[1] / "scripts/ci/probe-oidc-migration.py")
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

BASE = '[dependencies]\n' + m.OLD + '\nserde = "1"\n'

def lock(extra=()):
    packages = [*m.PINNED.items(), *extra]
    return "".join(f'[[package]]\nname = "{n}"\nversion = "{v}"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "{"a"*64}"\n' for n, v in packages)

def metadata(features=("aws_lc_rs",)):
    return {"packages": [{"name": "jsonwebtoken", "version": "12.0.0", "id": "test-registry-id"}],
            "resolve": {"nodes": [{"id": "test-registry-id", "features": list(features)}]}}

class OidcMigrationProbe(unittest.TestCase):
    def test_exact_manifest_only_changes(self):
        new = m.prepare_manifest(BASE)
        self.assertIn(m.NEW, new)
        self.assertIn(m.DEV, new)
        self.assertIn('serde = "1"', new)
        self.assertNotIn("openidconnect", new)

    def test_reject_unexpected_manifest(self):
        for changed in (BASE.replace("4.1.0", "4.2.0"), BASE + 'reqwest = "0.12"\n',
                        BASE + '[dev-dependencies]\n', BASE.replace("true", "false")):
            with self.assertRaises(ValueError):
                m.prepare_manifest(changed)

    def test_stale_source_never_writes(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            manifest, source, candidate = [root / n for n in ("manifest", "source", "candidate")]
            manifest.write_text(BASE)
            source.write_text("changed")
            candidate.write_text("new")
            with self.assertRaises(ValueError):
                m.prepare(manifest, source, candidate)
            self.assertEqual(source.read_text(), "changed")
            self.assertEqual(manifest.read_text(), BASE)

    def test_actual_lock_and_backend(self):
        self.assertTrue(m.inspect(lock(), metadata())["original_blockers_removed"])
        for name in m.BLOCKERS:
            self.assertEqual(m.inspect(lock([(name, "1.0.0")]), metadata())["remaining_original_blockers"], [name])
        for bad in (metadata(("rust_crypto",)), metadata(("aws_lc_rs", "rust_crypto")),
                    metadata(("aws_lc_rs", "use_pem"))):
            with self.assertRaises(ValueError):
                m.inspect(lock(), bad)
        for bad in (lock().replace("12.0.0", "11.1.0"), lock().replace("registry+https://", "git+https://"),
                    lock([("jsonwebtoken", "11.1.0")])):
            with self.assertRaises(ValueError):
                m.inspect(bad, metadata())

if __name__ == "__main__":
    unittest.main()
