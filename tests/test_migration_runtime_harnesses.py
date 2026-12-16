import importlib.util
import pathlib
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
def load(name, file):
    s = importlib.util.spec_from_file_location(name, ROOT / "scripts/ci" / file)
    m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m)
    return m

gui = load("gui", "run-desktop-migration-smoke.py")
locks = load("locks", "stage-migration-lock.py")

def output(pages=gui.PAGES, renderer=""):
    return "\n".join([renderer, *("RUST_GUI_PAGE_SMOKE="+p for p in pages)])

def lock(component, extra=""):
    return (f'[[package]]\nname="multi-backup-{component}"\nversion="0.1.0"\n'
            '[[package]]\nname="multi-backup-core"\nversion="0.1.0"\n'
            '[[package]]\nname="test-registry-dep"\nversion="1.0.0"\n'
            'source="registry+https://github.com/rust-lang/crates.io-index"\n'
            f'checksum="{"a"*64}"\n' + extra).encode()

class RuntimeHarnesses(unittest.TestCase):
    def test_exact_pages_and_renderer(self):
        gui.verify_output(output(), "linux-xvfb")
        gui.verify_output(output(renderer="MULTI_BACKUP_GUI_RENDERER=Windows_Mesa_LLVMpipe actual=llvmpipe (test)"), "windows-llvmpipe")
        gui.verify_output(output(renderer="MULTI_BACKUP_GUI_RENDERER=Windows_D3D12_WARP name=fixture"), "windows-warp")
        for pages in (gui.PAGES[:-1], (*gui.PAGES, "About"), tuple(reversed(gui.PAGES))):
            with self.assertRaises(ValueError):
                gui.verify_output(output(pages), "macos-native")
        for renderer in ("", "MULTI_BACKUP_GUI_RENDERER=Windows_D3D12_WARP name=fixture",
                         "MULTI_BACKUP_GUI_RENDERER=Windows_Mesa_LLVMpipe actual=hardware"):
            with self.assertRaises(ValueError):
                gui.verify_output(output(renderer=renderer), "windows-llvmpipe")

    def test_lock_rejects_untrusted_or_unchecked_sources(self):
        for component in ("desktop", "server"):
            locks.validate_lock(lock(component), component)
            for raw in (lock(component).replace(b'registry+https://', b'git+https://'),
                        lock(component).replace(b'a'*64, b'broken'),
                        lock(component, '[[package]]\nname="unknown"\nversion="0.1.0"\n')):
                with self.assertRaises(ValueError):
                    locks.validate_lock(raw, component)

    def test_stage_exact_public_files_and_hashes(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            crate = root / "rust-server"
            (crate / "src").mkdir(parents=True)
            (crate / "src/oidc.rs").write_text("candidate")
            (crate / "Cargo.toml").write_text("[package]\nname='multi-backup-server'\n")
            (crate / "Cargo.lock").write_bytes(lock("server"))
            (crate / "private-token").write_text("excluded-fixture")
            target = root / "artifact"
            locks.stage(root, "server", "a"*40, "ubuntu-24.04", target)
            self.assertEqual({p.name for p in target.iterdir()}, {"Cargo.toml", "Cargo.lock", "receipt.json"})
            self.assertEqual((target / "Cargo.lock").read_bytes(), lock("server"))
            self.assertIn(locks.checksum(b"candidate"), (target / "receipt.json").read_text())
            with self.assertRaises(ValueError):
                locks.stage(root, "server", "bad", "job", root / "invalid")

if __name__ == "__main__":
    unittest.main()
