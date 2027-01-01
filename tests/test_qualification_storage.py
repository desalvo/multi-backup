"""Reject invalid storage lab boundaries without mounting or accessing hardware."""

import json
import os
import runpy
import shutil
import socket
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

REPO = Path(__file__).resolve().parents[1]
LAB = REPO / "scripts" / "qualification"
PREPARE = runpy.run_path(str(LAB / "storage-prepare.py"))
FIXTURE = runpy.run_path(str(LAB / "storage.py"))
PVE = runpy.run_path(str(LAB / "storage-pve.py"))


@unittest.skipUnless(sys.platform == "linux", "Linux-only storage fixtures")
class StorageBoundary(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()
        self.rust = self.root / "rust"
        self.plugins = self.rust / "plugins"

    def copy_sources(self):
        for relative in PREPARE["ADAPTERS"]:
            target = self.plugins / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(REPO / "rust/plugins" / relative, target)

    def test_release_checkout_is_never_an_adapter_target(self):
        with mock.patch("tempfile.NamedTemporaryFile", side_effect=AssertionError):
            for folder in (REPO / "rust", Path("rust")):
                with self.assertRaises(ValueError):
                    PREPARE["prepare"](folder)

    def test_changed_linked_or_rerun_workspaces_are_rejected(self):
        self.copy_sources()
        first = self.plugins / "mounted-file-common/adapter.rs"
        untouched = first.read_bytes()
        last = self.plugins / "san-common/adapter.rs"
        original = last.read_bytes()
        last.write_bytes(original + b"\n")
        with self.assertRaises(ValueError):
            PREPARE["prepare"](self.rust)
        self.assertEqual(first.read_bytes(), untouched)
        last.write_bytes(original)
        link = self.root / "link"
        link.hardlink_to(last)
        with self.assertRaises(ValueError):
            PREPARE["prepare"](self.rust)
        last.unlink()
        last.symlink_to(link)
        with self.assertRaises(ValueError):
            PREPARE["prepare"](self.rust)
        last.unlink()
        last.write_bytes(original)
        PREPARE["prepare"](self.rust)
        self.assertNotEqual(first.read_bytes(), untouched)
        self.assertEqual(
            (REPO / "rust/plugins/mounted-file-common/adapter.rs").read_bytes(),
            untouched,
        )
        self.assertIn("lab_model_options", first.read_text())
        for provider, (fs_type, source) in FIXTURE["MOUNTS"].items():
            self.assertIn(f'("{provider}","{fs_type}","{source}")', first.read_text())
        self.assertIn("mount_id(&self.dir)?!=self.id", first.read_text())
        self.assertNotIn("return raw_restore(id,body)", last.read_text())
        self.assertIn(
            "topology_mode(s, &model",
            (self.plugins / "san-common/fc_snapshot.rs").read_text(),
        )
        with self.assertRaises(ValueError):
            PREPARE["prepare"](self.rust)

    def test_topology_stays_under_private_test_directory(self):
        model = {
            "bytes": 32768,
            "initiator_wwpn": "0x1000000000000001",
            "target_wwpn": "0x2000000000000002",
            "expected_wwid": "test-lun",
        }
        for view, expected in (("reader", "1"), ("writer", "0")):
            FIXTURE["fc_model"](self.root, view, model)
            base = self.root / f"model-{view}"
            block = base / "class/block/sdz"
            self.assertEqual((block / "ro").read_text(), expected)
            self.assertEqual((block / "device/wwid").read_text(), "test-lun")
            self.assertEqual((block / "size").read_text(), "64")
            for link in base.rglob("device"):
                self.assertFalse(link.readlink().is_absolute())
                self.assertTrue(link.resolve(strict=True).is_relative_to(base))

    def test_pve_read_only_commands_bound_to_existing_local_media(self):
        resolve = PVE["resolve"]
        node = socket.gethostname().split(".")[0]
        storage = self.root / "pve-local"
        storage.mkdir()
        media = storage / "vzdump-lxc-101-2026_11_17-00_00_01.tar.zst"
        args = ["path", f"local:backup/{media.name}"]
        status = [
            "get",
            f"/nodes/{node}/storage/local/status",
            "--output-format",
            "json",
        ]
        with mock.patch("os.geteuid", return_value=0), self.assertRaises(ValueError):
            resolve(self.root, "pvesh", status)
        if os.geteuid() == 0:
            return
        with self.assertRaises(ValueError):
            resolve(self.root, "pvesm", args)
        media.write_bytes(b"fixture")
        self.assertEqual(resolve(self.root, "pvesm", args), str(media))
        self.assertEqual(json.loads(resolve(self.root, "pvesh", status))["active"], 0)
        (storage / "multi-backup-archives").mkdir()
        self.assertEqual(json.loads(resolve(self.root, "pvesh", status))["active"], 1)
        for command, params in (
            ("pvesm", ["path", "local:backup/../other"]),
            ("pvesh", ["delete", *status[1:]]),
            (
                "pvesh",
                ["get", f"/nodes/{node}-other/storage/local/status", *status[2:]],
            ),
            ("pvesm", args + ["--extra"]),
        ):
            with self.assertRaises(ValueError):
                resolve(self.root, command, params)
        media.unlink()
        media.symlink_to(self.root / "other")
        (self.root / "other").write_bytes(b"not media")
        with self.assertRaises(ValueError):
            resolve(self.root, "pvesm", args)

    def test_probe_detects_mutation_even_if_replay_reports_failure(self):
        target = self.root / "output"

        def task(role, request, ok=True):
            if ok:
                target.write_bytes(b"first")
            elif target.exists():
                target.write_bytes(b"mutated")
            return {}

        with self.assertRaises(ValueError):
            FIXTURE["create_once"](
                mock.Mock(task=task), "r-in", {}, {"key": "wrong"}, target
            )
