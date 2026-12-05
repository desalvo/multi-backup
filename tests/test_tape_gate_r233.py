"""Source-level CI regression guards, not substitutes for emulator acceptance."""
from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]


class TapeGate(unittest.TestCase):
    def test_tape_scripts_parse_and_use_real_devices(self):
        for name in ("tape-mhvtl-r231.sh", "tape-ltfs-file-r231.sh"):
            script = ROOT / "scripts" / "ci" / name
            subprocess.run(["bash", "-n", str(script)], check=True)
            data = script.read_text()
            self.assertIn("GITHUB_SHA", data)
            self.assertIn("github-hosted", data)
        data = (ROOT / "scripts/ci/tape-mhvtl-r231.sh").read_text()
        self.assertIn("/sys/class/scsi_device/", data)
        self.assertIn('tape_task "tape-robot-$verb"', data)
        self.assertIn('cmp "$work/original.tar.gz.age"', data)
        data = (ROOT / "scripts/ci/tape-ltfs-file-r231.sh").read_text()
        self.assertIn("fuse.ltfs", data)
        self.assertIn("tape-span-assemble", data)
        self.assertIn("emulate_readonly", data)
        self.assertIn("submodule update --init --recursive --depth 1", data)
        self.assertIn("2031adfd8cd6f8f498e0f4a9055648b19496f12e", data)
        self.assertIn("src/libltfs/uthash_submodule/src/uthash.h", data)
        self.assertIn("ltfs-filedebug-owner-rw-r236.patch", data)
        self.assertIn('apply --check "$patch"', data)
        self.assertIn('stat.S_IMODE(p.stat().st_mode) == 0o600', data)
        patch = (ROOT / "scripts/ci/patches/ltfs-filedebug-owner-rw-r236.patch").read_text()
        self.assertIn("-\t\tarch_open", patch)
        self.assertIn("SHARE_FLAG_DENYWR, PERMISSION_READWRITE", patch)
        self.assertIn("SHARE_FLAG_DENYRW, PERMISSION_READWRITE", patch)
        self.assertIn("umask 077", data)
        self.assertIn("umask 022", data)
        self.assertIn('test -r /usr/local/etc/ltfs.conf.local', data)
        self.assertIn('install -o root -g root -m 0644', data)

    def test_lock_generated_before_locked_build_in_both_jobs(self):
        data = (ROOT / ".github/workflows/tape-vtl-live-r231.yml").read_text()
        for name in ("mhvtl", "ltfs"):
            self.assertIn(f"cp rust/Cargo.lock tape-evidence/{name}/Cargo.lock", data)
        self.assertNotIn("cargo generate-lockfile --manifest-path rust/Cargo.toml", data)
        self.assertEqual(data.count("cargo build --locked --manifest-path rust/Cargo.toml"), 2)
        self.assertEqual(data.count("cargo build --release --locked --manifest-path rust/Cargo.toml -p multi-backup-plugin-tape-library"), 2)
        helper = (ROOT / "scripts/ci/tape-dynamic-call.sh").read_text()
        self.assertIn("mb_sign_fixture tape-library", helper)
        self.assertIn('mb_task "$role" "$request"', helper)
        self.assertNotIn("continue-on-error: true", data)
        self.assertIn('test "$ROBOTICS" = success', data)
        self.assertIn('test "$LTFS" = success', data)

    def test_exact_gate_requires_tape(self):
        data = (ROOT / ".github/workflows/rc-preflight-r218.yml").read_text()
        self.assertIn("uses: ./.github/workflows/tape-vtl-live-r231.yml", data)
        self.assertIn('group: mb-r218-exact-source-', data)
        self.assertIn('cancel-in-progress: true', data)
        self.assertIn("nfs_smb_gluster, tape-virtual]", data)
        self.assertIn("'virtual_tape_scsi_and_ltfs':os.environ['TAPE_VIRTUAL']", data)
        self.assertIn("'physical_tape_library_verified':False", data)
        self.assertIn("'ltfs_over_scsi_verified':False", data)


if __name__ == "__main__":
    unittest.main()
