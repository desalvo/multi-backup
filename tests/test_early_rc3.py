import base64
import hashlib
import io
import json
import os
from pathlib import Path
import runpy
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

ROOT = Path(__file__).resolve().parents[1]
EARLY = ROOT / "scripts/early"
A = runpy.run_path(str(EARLY / "assemble.py"))
C = runpy.run_path(str(EARLY / "catalog.py"))
U = runpy.run_path(str(EARLY / "mb-early.py"))
P = runpy.run_path(str(EARLY / "pillow_rc.py"))


class Early(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    @patch.dict(os.environ, GITHUB_RUN_ID="10000")
    def test_exact_run_selection(self):
        repo = {"full_name": A["PROJECT"]}
        rows = [dict(id=i, repository=repo, head_repository=repo, path=f".github/workflows/{name}.yml",
                     event="push", head_sha="a"*40, head_branch=A["BRANCH"], status="completed",
                     conclusion="success") for i, name in enumerate(sorted(A["REQUIRED"]), 1)]
        self.assertEqual(len(A["select"](rows, "a"*40)), 7)
        self.assertIsNone(A["select"](rows[1:], "a"*40))
        delegated = dict(rows[0], path=".github/workflows/signed-candidate-packages.yml",
                         id=900, conclusion="skipped")
        self.assertEqual(len(A["select"](rows+[delegated], "a"*40)), 7)
        self.assertIsNone(A["select"](rows[1:]+[delegated], "a"*40))
        self.assertIsNone(A["select"](rows+[dict(delegated, conclusion="failure")], "a"*40))
        self.assertIsNone(A["select"](rows+[dict(delegated, path="unknown.yml")], "a"*40))
        self.assertIsNone(A["select"](rows[1:]+[dict(rows[0], conclusion="failure")], "a"*40))
        for key, value in [("head_sha", "b"*40), ("event", "pull_request"), ("head_branch", "main"),
                           ("head_repository", {"full_name": "other/repo"})]:
            with self.assertRaises(ValueError):
                A["select"]([dict(rows[0], **{key: value})], "a"*40)
        with self.assertRaises(ValueError):
            A["select"](rows + rows, "a"*40)

    def test_retry_attempt_must_be_complete(self):
        self.assertEqual(A["choose"](["try-1-a", "try-1-b", "try-2-a"], ["a", "b"]), "1")
        with self.assertRaises(ValueError):
            A["choose"](["try-1-a", "try-2-b"], ["a", "b"])

    def test_traversal_and_bad_types(self):
        for i, name in enumerate(("../bad", "/bad", "sub/file", "a;cmd", ".env")):
            path = self.root / str(i)
            with zipfile.ZipFile(path, "w") as z:
                z.writestr(name, b"data")
            with self.assertRaises(ValueError):
                A["unpack"](path, self.root / "z", ".*")
        for kind in (tarfile.SYMTYPE, tarfile.LNKTYPE, tarfile.REGTYPE):
            archive = self.root / "x.tar.gz"
            with tarfile.open(archive, "w:gz") as t:
                info = tarfile.TarInfo("../bad" if kind == tarfile.REGTYPE else "file")
                info.type = kind
                t.addfile(info)
            with self.assertRaises(ValueError):
                U["extract"](archive, self.root)
        with tarfile.open(archive, "w:gz") as t:
            info = tarfile.TarInfo("./repodata/repomd.xml")
            info.size = 3
            t.addfile(info, io.BytesIO(b"abc"))
        U["extract"](archive, self.root)
        self.assertEqual((self.root / "repodata/repomd.xml").read_bytes(), b"abc")

    def test_signing_requires_exact_elf_digest_arch_and_roles(self):
        key = self.root/"key.pem"
        subprocess.run(["openssl", "genpkey", "-algorithm", "ED25519", "-out", key], check=True)
        pub = C["public"](key)
        raw = b"\x7fELF\x02\x01" + bytes(10) + b"\x03\x00\x3e\x00"
        binding = dict(roles=["b-in"], sha256=hashlib.sha256(raw).hexdigest())
        def make(data=raw, meta=binding, arch="x86_64"):
            return C["pack"](key, arch, "ad", meta, data, C["sha"](pub))
        bundle, release = make()
        self.assertEqual(release["channel"], "early-release")
        self.assertEqual(release["package_sha256"], C["sha"](bundle))
        package = json.loads(bundle)
        for k in ("manifest", "signature"):
            (self.root/k).write_bytes(base64.b64decode(package[k], validate=True))
        subprocess.run(["openssl", "pkeyutl", "-verify", "-inkey", key, "-rawin", "-in",
                        self.root/"manifest", "-sigfile", self.root/"signature"], check=True)
        for args in [dict(data=raw+b"x"), dict(arch="aarch64"), dict(meta=dict(binding,roles=["admin"])),
                     dict(meta=dict(binding,roles=["b-in", "b-in"]))]:
            with self.assertRaises(ValueError):
                make(**args)

    def test_rolling_repo_and_rollback(self):
        for n in ("1", "3"):
            (self.root/n).mkdir()
        with patch.dict(U["point"].__globals__, ROOT=self.root):
            U["point"]("current", "1")
            U["point"]("previous", "1")
            U["point"]("current", "3")
            self.assertEqual(os.readlink(self.root/"current"), "3")
            with self.assertRaises(ValueError):
                U["point"]("current", "2")
            self.assertEqual(os.readlink(self.root/"current"), "3")
            U["point"]("current", os.readlink(self.root/"previous"))
            self.assertEqual(os.readlink(self.root/"current"), "1")
        self.assertEqual(len(U["TARGETS"]), 11)

    def test_resume_interrupted_activation(self):
        for n in ("1", "3"):
            (self.root/n).mkdir()
        (self.root/"current").symlink_to("1")
        (self.root/"current.new").symlink_to("3")
        (self.root/"pending").write_text("3")
        (self.root/"floor").write_text("3")
        def save(path, content):
            if str(path).startswith("/etc/"):
                path = self.root/"config"
            U["atomic_text"](path, content)
        activate = U["activate"]
        with patch.dict(activate.__globals__, ROOT=self.root, atomic_text=save, verify=lambda *a: 2):
            with self.assertRaises(ValueError):
                activate("pin","debian-13-amd64",False)
            self.assertEqual(os.readlink(self.root/"current"),"1")
        with patch.dict(activate.__globals__, ROOT=self.root, atomic_text=save, verify=lambda *a: 3):
            with self.assertRaises(ValueError):
                activate("pin","debian-13-amd64",True)
            activate("pin","debian-13-amd64",False)
            self.assertEqual(os.readlink(self.root/"current"),"3")
            self.assertEqual(os.readlink(self.root/"previous"),"1")
            self.assertFalse((self.root/"pending").exists())
            self.assertIn("signed-by=", (self.root/"config").read_text())

    def test_pillow_is_offline_and_pinned(self):
        pins = json.loads(P["PINS"].read_bytes())
        self.assertEqual(len({r["zip"] for r in pins.values()}), 9)
        for k, row in pins.items():
            self.assertRegex(row["url"], r"^https://files[.]pythonhosted[.]org/packages/.+pillow-13[.]0[.]0-")
            with patch.object(subprocess, "check_output", return_value=b"changed"), self.assertRaises(ValueError):
                P["bundle"](k, self.root)
        self.assertFalse((self.root/P["NAME"]).exists())

    def test_mount_names_and_isolated_approvals(self):
        fixture = (ROOT / "scripts/ci/mounted-family-roundtrip.sh").read_text()
        self.assertRegex(fixture, r"server_write b-out archive-[a-z-]+[.]age ")
        self.assertRegex(fixture, r"server_write r-out restored-[a-z-]+[.]bin ")
        admin = (EARLY / "admin-lab.sh").read_text()
        self.assertIn('["b-out-isolated","r-out-isolated"]', admin)
        self.assertIn('"$roles" "$approval"', admin)
        self.assertIn("status=403", admin)
        self.assertIn("$local_only == 4", admin)

    def test_publication_boundaries(self):
        flow = (ROOT/".github/workflows/early-rc3.yml").read_text()
        self.assertEqual(flow.count("contents: write"), 1)
        self.assertIn("github.event.before ==", flow)
        self.assertIn("github.actor == 'desalvo'", flow)
        self.assertIn("needs: [reconcile, image, proxmox, authenticode]", flow)
        self.assertNotIn("secrets.", flow.split("  sign:\n")[0])
        release = (EARLY/"publish.sh").read_text()
        self.assertIn("force=false",release)
        self.assertIn("--prerelease",release)
        self.assertNotIn("--clobber",release)
        self.assertNotIn(":latest",release)
        self.assertNotIn(":stable",release)

    def test_only_local_rollback_can_select_rc2(self):
        target="debian-13-amd64"
        (self.root / "MB-Early.json").touch()
        self.assertEqual(U["selection"](self.root,target,True)[2],654)
        (self.root / "repo").mkdir()
        self.assertEqual(U["selection"](self.root,target)[2],654)
        legacy=U["selection"](self.root,target,True)
        self.assertEqual(legacy[2:],(649,"0.1.0-rc.2"))
        self.assertEqual(legacy[1].name,"MB-RC2-r649-debian-13-amd64.tar.gz")
        (self.root / "MB-Early-RC3.json").touch()
        self.assertEqual(U["selection"](self.root,target,True)[2],654)
        release=(EARLY/"publish.sh").read_text()
        self.assertLess(release.index("pending=()"),release.index("docker push"))
        self.assertIn("MB-Early-RC3.json",release)

    def test_role_observations(self):
        lab=runpy.run_path(str(EARLY/"role-proofs.py"))
        roles=lab["LAB"]["ROLES"]
        scope={k:dict(lab_only=v) for k,v in roles.items()}
        inventory={arch:{k:dict(roles=v,sha256="b"*64) for k,v in roles.items()} for arch in lab["LAB"]["TARGETS"]}
        lines=[f"{k} {r} {'b'*64} {403 if k in ('afs','icloud') and r.endswith('-out') else 422}"
               for k,v in roles.items() for r in v]
        def observe(rows):
            return list(lab["matrix"](scope,inventory,rows))
        self.assertEqual(len(observe(lines)),118)
        self.assertEqual(sum(row[-1]==403 for row in observe(lines)),4)
        for bad in [lines[:-1], lines+[lines[0]], [lines[0][:-3]+"200"]+lines[1:],
                    [lines[0].replace("b"*64,"a"*64)]+lines[1:]]:
            with self.assertRaises(ValueError):
                observe(bad)
        inventory["aarch64"]["proxmox"]["roles"]=[]
        with self.assertRaises(ValueError):
            observe(lines)
        policy=dict(approved=dict(afs=dict(roles=["b-out","b-out-isolated"],signer="x",sha256="y")))
        denials=list(lab["restrictions"](policy,"afs","b-out"))
        self.assertEqual([k for k,_,_ in denials],["role","digest","signer","isolated"])
        self.assertEqual(denials[-1][1]["approved"]["afs"]["roles"],["b-out"])
        self.assertEqual(len(policy["approved"]["afs"]["roles"]),2)

    def test_observation_database_must_match(self):
        import sqlite3
        from contextlib import closing
        module=runpy.run_path(str(EARLY/"role-proofs.py"))
        path=self.root/"data"
        with closing(sqlite3.connect(path)) as db:
            db.execute("CREATE TABLE evidence(role)")
            db.execute("INSERT INTO evidence VALUES ('r-out')")
            db.commit()
        module["inspect"](path,[("r-out",)])
        with self.assertRaises(ValueError):
            module["inspect"](path,[("b-in",)])
        link=self.root/"link"
        link.symlink_to(path)
        with self.assertRaises(ValueError):
            module["inspect"](link,[("r-out",)])

    def test_windows_signature_binding(self):
        import struct
        win=runpy.run_path(str(EARLY/"windows.py"))
        raw=bytearray(1024)
        raw[:2]=b"MZ"
        struct.pack_into("<I",raw,60,128)
        raw[128:132]=b"PE\0\0"
        raw[152:154]=b"\x0b\x02"
        before=win["normalized"](bytes(raw),False)
        struct.pack_into("<II",raw,152+144,len(raw),24)
        raw[152+64]=5
        raw+=bytes(24)
        self.assertEqual(win["normalized"](bytes(raw),True),before)
        raw[64]^=1
        self.assertNotEqual(win["normalized"](bytes(raw),True),before)
        for value,signed in ((raw,False),(raw[:-1],True),(raw+b"x",True)):
            with self.assertRaises(ValueError):
                win["normalized"](bytes(value),signed)
        for name in ("../age.exe","age.exe","AGE.exe"):
            path=self.root/"input.zip"
            with zipfile.ZipFile(path,"w") as archive:
                archive.writestr(name,b"data")
                if name=="AGE.exe":
                    archive.writestr("age.exe",b"data")
            with self.assertRaises(ValueError):
                win["members"](path,win["AGENT"])

    def test_isolated_lab_boundaries(self):
        flow=(ROOT/".github/workflows/early-rc3.yml").read_text()
        self.assertLess(flow.index("cmp expected-pve"),flow.index("secrets.MB_EARLY"))
        self.assertLess(flow.index("scripts/early/windows.py"),flow.index("secrets.MB_EARLY"))
        lab=(EARLY/"pve-lab.sh").read_text()
        guest=(EARLY/"pve-guest.sh").read_text()
        self.assertIn("-nic none",lab)
        self.assertIn("cmp expected proof",lab)
        self.assertIn("systemd-detect-virt --vm",guest)
        self.assertEqual(guest.count("--unprivileged 1"),2)
        self.assertIn('pct restore "$clone"',guest)
        windows=(EARLY/"windows.ps1").read_text()
        for item in ("NonExportable","-DeleteKey","HashMismatch","unins000.exe","/pa /q","--self-test"):
            self.assertIn(item,windows)
        self.assertNotIn("Export-PfxCertificate",windows)

    def test_pve_bootstrap_precedes_reconciliation_and_signed_trial(self):
        flow = (ROOT/".github/workflows/early-rc3.yml").read_text()
        for job, parent in [("trial-templates","source"),("trial-pve","trial-templates"),
                            ("reconcile","trial-pve"),("proxmox","reconcile")]:
            self.assertIn(f"  {job}:\n    needs: {parent}\n",flow)
        self.assertNotIn("upload-artifact", flow.split("  trial-pve:\n")[1].split("  reconcile:\n")[0])
        self.assertIn("rc3-reviewed", flow.split("  proxmox:\n")[1].split("  sign:\n")[0])
        self.assertIn("rc3-proxmox", flow.split("  sign:\n")[1])
        self.assertNotIn("debian:trixie-slim", (EARLY/"pve-lab.sh").read_text())
        self.assertIn("test -s /usr/share/doc/pve-manager/aplinfo.dat", (EARLY/"pve-build.sh").read_text())
        ct = (EARLY/"pve-ct.sh").read_text()
        self.assertLess(ct.index("native recovery create-registry"),ct.index("systemctl enable"))
        self.assertLess(ct.index("native recovery discover"),ct.index("healthz readyz"))
        self.assertIn("MULTI_BACKUP_LOCAL_RECOVERY_REGISTRY=",ct)

    def test_dpkg_retains_pve_manager_catalog(self):
        import shutil
        if not (shutil.which("dpkg-deb") and shutil.which("dpkg")):
            self.skipTest("Requires dpkg")
        # No maintainer scripts or host package state. Reproduce the lost file
        # on an isolated local package with the same payload path.
        src = self.root / "pkg"
        control = src/"DEBIAN"
        control.mkdir(parents=True)
        control.chmod(0o755)
        (control/"control").write_text(
            "Package: mb-catalog-test\nVersion: 1.0\nArchitecture: all\n"
            "Maintainer: Test <lab@example.invalid>\nDescription: Disposable local catalog fixture\n")
        path = "usr/share/doc/pve-manager/aplinfo.dat"
        (src/path).parent.mkdir(parents=True)
        (src/path).write_bytes(b"fixture")
        deb = self.root / "test.deb"
        subprocess.run(["dpkg-deb","--build",src,deb],check=True,capture_output=True)
        rules = [s.split("'")[1] for s in (EARLY/"pve-build.sh").read_text().splitlines()
                 if s.startswith("echo 'path-include=")]
        self.assertEqual(rules,["path-include=/usr/share/doc/pve-manager/*"])
        for case, flags in [("filtered",[]),("preserved",["--"+rules[0]])]:
            target = self.root / case
            db = target / "var/lib/dpkg"
            (db/"info").mkdir(parents=True)
            (db/"updates").mkdir()
            (db/"status").touch()
            subprocess.run(["dpkg","--force-not-root","--root="+str(target),"--log="+str(target/"dpkg.log"),"--path-exclude=/usr/share/doc/*",
                            *flags,"--unpack",deb],check=True,capture_output=True)
            if flags:
                self.assertEqual((target/path).read_bytes(),b"fixture")
            else:
                self.assertFalse((target/path).exists())

    def test_pve_network_and_guest_identity(self):
        import shutil
        script = EARLY/"pve-guest.sh"
        guest = script.read_text().split("systemctl start pve-cluster")[0]
        self.assertIn("product=MB-PVE-LAB,serial=$GITHUB_SHA", (EARLY/"pve-lab.sh").read_text())
        for check in ("product_serial", "MB-PVE-LAB", "mb.lab=$1", "--container",
                      "/sys/class/net/*/device", "ip -j -d link show | isolated_links",
                      'ip "$family" -j route show table all', "ip -j address show"):
            self.assertIn(check,guest)
        self.assertNotIn("ls /sys/class/net",guest)
        if not (shutil.which("jq") and shutil.which("bash")):
            self.skipTest("Requires jq and bash")
        def isolated(links):
            return subprocess.run(["bash",script,"--check-links"],input=json.dumps(links),
                                  text=True,capture_output=True).returncode == 0
        lo = dict(ifname="lo",link_type="loopback",flags=["LOOPBACK","UP"])
        bond = dict(ifname="bond0",link_type="ether",linkinfo={"info_kind":"bond"},
                    flags=["BROADCAST","MULTICAST","MASTER"],operstate="DOWN")
        self.assertTrue(isolated([lo]))
        self.assertTrue(isolated([lo,bond]))
        for links in ([],[bond],[lo,lo],[dict(lo,flags=[])],[lo,{}],
                      [dict(lo,flags="NOT_UP")],[lo,dict(lo,flags=[])],[lo,bond,bond],
                      [lo,dict(bond,flags=["UP"])],[lo,dict(bond,master="br0")],
                      [lo,dict(bond,ifname="eth0")],[lo,dict(bond,operstate="UNKNOWN")],
                      [lo,dict(bond,linkinfo={"info_kind":"veth"})]):
            self.assertFalse(isolated(links))

    def test_pve_first_boot_needs_a_configured_node(self):
        guest = (EARLY/"pve-guest.sh").read_text()
        lab = (EARLY/"pve-lab.sh").read_text()
        self.assertIn("openssh-client", (EARLY/"pve-build.sh").read_text())
        self.assertIn("ln -s /dev/null root/etc/systemd/system/pveproxy.service",lab)
        stages = ["product_serial", "ip -j -d link show | isolated_links", "sha256sum -c",
                  "systemctl start pve-cluster", "mountpoint -q /etc/pve",
                  "! -e /etc/pve/corosync.conf", "ssh-keygen -A", "pvecm updatecerts",
                  "-d /etc/pve/priv", "-d /etc/pve/nodes/pvelab/lxc",
                  "test -s /etc/pve/nodes/pvelab/pve-ssl.pem",
                  "systemctl is-active --quiet lxcfs", "pvesm add dir", "pct create"]
        lines = [guest.index(stage) for stage in stages]
        self.assertEqual(lines,sorted(lines))
        for forbidden in ("--force", "--silent", "pvecm expected", "pmxcfs -l"):
            self.assertNotIn(forbidden,guest)

        if not Path("/bin/bash").is_file():
            self.skipTest("Requires Bash")
        # Exercise only the isolated startup section with shell functions.
        # Fail before any storage use on a partially initialized node.
        block = guest[guest.index("systemctl start pve-cluster"):guest.index("modprobe loop")]
        stub = """
set -Eeuo pipefail
systemctl(){ [[ "$*" != "$failure" ]]; }
mountpoint(){ true; }
pveversion(){ true; }
install(){ true; }
ssh-keygen(){ true; }
timeout(){ [[ $* == '100s pvecm updatecerts' && $failure != init ]]; }
"""
        for condition, expected in [("init",False),("empty",False),("incomplete",False),
                                    ("is-active --quiet lxcfs",False),("ok",True),("cluster",False)]:
            root = self.root/condition
            root.mkdir()
            (root/"ssh_host_rsa_key.pub").write_text("fixture")
            if condition != "empty":
                (root/"priv").mkdir()
            if condition != "incomplete":
                (root/"nodes/pvelab/lxc").mkdir(parents=True)
                (root/"nodes/pvelab/pve-ssl.pem").write_text("fixture")
            if condition == "cluster":
                (root/"corosync.conf").touch()
            sample = (block.replace("/etc/pve",'"$base"').replace("/etc/ssh",'"$base"')
                      .replace("/srv/isolated",'"$base"/storage'))
            result = subprocess.run(["bash","-c",stub+sample],
                                    env=dict(base=str(root),failure=condition,PATH="/nonexistent"),
                                    capture_output=True,text=True,executable="/bin/bash")
            self.assertEqual(result.returncode == 0,expected,(condition,result.stderr))
            self.assertEqual("standalone node initialized" in result.stdout,expected)

    def test_pve_mapped_tar_parent_traversal(self):
        guest = (EARLY/"pve-guest.sh").read_text()
        self.assertIn("install -d -m 0700 /srv/isolated/dump",guest)
        self.assertIn('chmod 0600 "${dumps[0]}"',guest)
        self.assertIn("lxc-usernsexec -m u:0:100000:65536 -m g:0:100000:65536",guest)
        self.assertIn("--tmpdir /srv/isolated/work",guest)
        for action in ("pct create","pct start","pct restore","vzdump"):
            self.assertIn("pve_stage "+action+" ",guest)
        if not Path("/bin/bash").is_file():
            self.skipTest("Requires Bash")
        # Model PVE make_path with the real wrapper in a disposable tree.
        block = guest[guest.index("pve_stage() ("):guest.index("boot(){")]
        commands = """
umask 077
pct(){ mkdir -p "$1/rootfs"; }
vzdump(){ mkdir -p "$1/etc/vzdump"; }
pct control
for action in create start restore; do pve_stage pct "$action"; done
for id in 812 813; do pve_stage vzdump "$id"; done
if pve_stage pct push; then exit 1; fi
if pve_stage vzdump 900; then exit 1; fi
mkdir secrets
"""
        subprocess.run(["/bin/bash","-ec",block+commands],cwd=self.root,check=True)
        for name in ("control","secrets"):
            self.assertEqual((self.root/name).stat().st_mode & 0o777,0o700)
        for name in ("create","start","restore","812","813"):
            self.assertEqual((self.root/name).stat().st_mode & 0o777,0o755)
        for name in ("push","900"):
            self.assertFalse((self.root/name).exists())
