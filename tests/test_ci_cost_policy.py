"""Static regression checks: costly CI jobs must not trigger on unrelated PR commits."""
from pathlib import Path
import unittest
ROOT=Path(__file__).resolve().parents[1]/'.github'/'workflows'
class CostPolicyTests(unittest.TestCase):
    def read(self,name): return (ROOT/name).read_text(encoding='utf-8')
    def test_lightweight_lint_matches_production_on_all_python_changes(self):
        import yaml
        fast = yaml.safe_load(self.read("ci-policy-fast-r052.yml"))
        push = fast.get("on", fast.get(True))["push"]
        self.assertIn("**/*.py", push["paths"])
        self.assertIn("feature/**", push["branches"])
        self.assertEqual(fast["permissions"], {"contents": "read"})
        prod = yaml.safe_load(self.read("ci.yml"))
        def lint(job):
            return [line.strip() for step in job["steps"] for line in step.get("run", "").splitlines()
                    if line.strip().startswith("ruff check ")]
        expected = ["ruff check --select E4,E9,F63,F7,F82 --extend-select E722 ."]
        self.assertEqual(lint(prod["jobs"]["production-gate"]), expected)
        self.assertEqual(lint(fast["jobs"]["ci-policy"]), expected)

    def test_full_ci_opt_in_and_required_minio(self):
        s=self.read('ci.yml')
        self.assertIn('types: [ready_for_review, labeled]',s)
        self.assertIn("github.event.label.name == 'full-ci'",s)
        self.assertIn('s3-vault-minio-real:',s)
        self.assertIn('native-release:',s)
        self.assertIn('build-rust-release.yml',s)
        release=self.read('build-rust-release.yml')
        self.assertNotIn('  push:',release)
        self.assertNotIn('  pull_request:',release)
        self.assertIn('rust-only-*',release)
        self.assertIn('rust-agent-*',release)
        self.assertNotIn('cargo build',release)
    def test_exact_candidate_production_ci_is_opt_in_and_nonpublishing(self):
        import yaml
        workflow=yaml.safe_load(self.read('ci.yml'))
        triggers=workflow.get('on',workflow.get(True))
        branch='feature/r423-independent-virtual-storage'
        self.assertEqual(triggers['push']['branches'],['main',branch])
        jobs=workflow['jobs']
        prereqs=jobs['production-gate']['needs']
        self.assertEqual(len(prereqs),8)
        for job in [*prereqs,'production-gate']:
            with self.subTest(job=job):
                condition=jobs[job]['if']
                self.assertIn("github.event_name != 'push'",condition)
                self.assertIn("github.ref != 'refs/heads/"+branch+"'",condition)
                self.assertIn("contains(github.event.head_commit.message, '[full-ci]')",condition)
                self.assertIn("github.event.label.name == 'full-ci'",condition)
        for job in ('publish-container','native-release'):
            condition=jobs[job]['if']
            self.assertIn("github.ref == 'refs/heads/main'",condition)
            self.assertIn("startsWith(github.ref, 'refs/tags/v')",condition)
            self.assertNotIn(branch,condition)
        self.assertEqual(workflow['permissions'],{'contents':'read'})

    def test_python_matrix_provisions_yaml_before_loading_all_tests(self):
        # The PostgreSQL isolation suite imports scripts/ci/check-private-db-exposure.py
        # which imports yaml at module load time. Installing it only in the later
        # security-audit environment is too late for Python 3.11/3.12/3.13.
        s=self.read('ci.yml')
        for minor in ('11','12','13'):
            name=f"Install runtime dependencies for Python 3.{minor}"
            self.assertIn(name,s)
            section=s.split(name,1)[1].split("      - name:",1)[0]
            self.assertIn("requirements.txt 'PyYAML>=6,<7'",section,
                          f"Missing PyYAML before Python 3.{minor} unittest discovery")

    def test_python_matrix_provisions_pdf_and_audit_parsers_before_discovery(self):
        import yaml
        steps = yaml.safe_load(self.read("ci.yml"))["jobs"]["production-gate"]["steps"]
        for version in ("3.11", "3.12", "3.13"):
            start = next(i for i, step in enumerate(steps)
                         if step.get("name") == "Test Python " + version)
            end = next(i for i in range(start + 1, len(steps))
                       if "unittest discover" in steps[i].get("run", ""))
            commands = [s.get("run", "") for s in steps[start + 1:end]]
            installs = [c for c in commands if c.startswith("python -m pip install -r requirements.txt ")]
            self.assertEqual(len(installs), 1, version)
            for requirement in ("PyMuPDF>=1.24.3,<2", "packaging>=24.2,<27"):
                self.assertIn(requirement, installs[0], version)

    def test_rc_native_provider_requalification_is_explicit_and_scoped(self):
        import yaml
        marker='.github/ci-requests/rc-provider-native-qualification.request'
        targeted=["azure-object-live.yml","snapshot-send-live.yml","ceph-rgw-s3-real-r049.yml","media-object-live.yml","hyperv-reimport-r387.yml"]
        for name in targeted:
            with self.subTest(workflow=name):
                flow=yaml.safe_load(self.read(name))
                trigger=flow.get('on',flow.get(True))
                self.assertIn(marker,trigger['push']['paths'])
                self.assertEqual(trigger['push']['paths'].count(marker),1)
                self.assertNotIn('rust/**',trigger['push']['paths'])
                self.assertEqual(flow['permissions'],{'contents':'read'})
                self.assertTrue(all('publish' not in job for job in flow['jobs']))
        for file in ROOT.glob('*.yml'):
            if file.name not in targeted:
                self.assertNotIn(marker,file.read_text(encoding='utf-8'),file.name)

    def test_heavy_s3_is_manual_or_labeled(self):
        for wf,label in [('ceph-rgw-s3-real-r049.yml','run-ceph-ci'),('s3-minio-live-r048.yml','run-minio-ci')]:
            with self.subTest(wf=wf):
                s=self.read(wf)
                self.assertIn('types: [labeled]',s)
                self.assertIn(label,s)
                self.assertNotIn("- 'rust/**'",s)
    def test_provider_integrations_are_scoped(self):
        files=['database-galera-integration.yml','database-live-integration.yml','database-pitr-integration.yml','oracle-free-live.yml','network-filesystems-live-r042.yml','posix-real-integration.yml','ssh-sshfs-live-integration.yml','webdav-live-r046.yml','lustre-oracle-guards.yml','s3-rustfs-live-r050.yml']
        for wf in files:
            with self.subTest(wf=wf):
                s=self.read(wf)
                self.assertNotIn("- 'rust/**'",s)
                self.assertNotIn('      - "rust/**"',s)
                self.assertIn('workflow_dispatch:',s)
                self.assertNotIn('rust/src/bin/multi-backup-native.rs',s)
                self.assertIn('  push:',s)
                self.assertNotIn("      - '.github/workflows/"+wf+"'",s)
                if wf == 's3-rustfs-live-r050.yml':
                    self.assertNotIn("      - 'rust/src/lib.rs'",s)
    def test_same_repo_batch_deduplicates_heavy_pr_jobs_without_skipping_review(self):
        for name in ('operational-documentation.yml','plugin-diagnostics-r320.yml'):
            s=self.read(name)
            self.assertIn("github.head_ref != 'feature/r320-plugin-diagnostics'",s)
            self.assertIn("github.event.pull_request.head.repo.full_name != github.repository",s)
            self.assertIn("github.event_name != 'pull_request'",s)
        s=self.read('operational-documentation.yml')
        self.assertIn("if: github.event_name == 'pull_request'",s)
        self.assertIn('rust/plugins/',s)
        self.assertIn('workflow_call:',s)
        self.assertIn('inputs.full_suite == true',s)
        self.assertIn('full_suite: true',self.read('ci.yml').split('  operational-documentation:',1)[1].split('  production-gate:',1)[0])
    def test_mounted_wrapper_constants(self):
        import json
        root=ROOT.parents[1]
        inv=json.loads((root/'docs/PLUGIN_DYNAMIC_MIGRATION.json').read_text())
        for p in inv['providers']:
            if p['id'] in ('posix','nfs','smb','cephfs','glusterfs','lustre','sshfs','gpfs','beegfs','orangefs'):
                with self.subTest(provider=p['id']):
                    s=(root/p['module']/'src/lib.rs').read_text()
                    self.assertIn('const PROVIDER:&str="'+p['id']+'";',s)
                    self.assertRegex(s,r'const FS_TYPES:&\[&str\]=&\["[a-z0-9._-]+"(?:,"[a-z0-9._-]+")*\];')
                    self.assertNotIn('[TYPES]',s)
    def test_catalog_verification_tracks_shared_source_and_runs_on_six_targets(self):
        import yaml
        portable=yaml.safe_load(self.read('r260-portability.yml'))
        for workflow in [portable,yaml.safe_load(self.read('signed-candidate-packages.yml'))]:
            paths=workflow.get('on',workflow.get(True))['push']['paths']
            for required in ('rust/src/plugin_catalog.rs','rust/src/bin/multi-backup-plugin-catalog.rs',
                             'rust/src/dynamic_plugins.rs'):
                self.assertIn(required,paths)
        job=portable['jobs']['native']
        self.assertCountEqual(job['strategy']['matrix']['os'],[
            'ubuntu-24.04','ubuntu-24.04-arm','macos-15','macos-15-intel','windows-2025','windows-11-arm'])
        commands=[step.get('run','') for step in job['steps'] if 'if' not in step]
        self.assertIn('cargo check --locked --manifest-path rust/Cargo.toml --bin multi-backup-plugin-catalog',commands)
        self.assertIn('cargo test --locked --manifest-path rust/Cargo.toml --lib plugin_catalog::',commands)
        watched = portable.get('on',portable.get(True))['push']['paths']
        for target in ('rust/src/agent_protocol/**', 'rust/src/bin/multi-backup-agent.rs',
                       'rust/tests/retained_copy.rs'):
            self.assertIn(target, watched)
        self.assertIn('cargo test --locked --manifest-path rust/Cargo.toml --test retained_copy', commands)
        shared=(ROOT.parents[1]/'rust/src/plugin_catalog.rs').read_text(encoding='utf-8')
        self.assertIn('fn signature_expiry_rollback_revocation()',shared)
        self.assertIn('fn verify_package_before_reporting_a_match()',shared)

    def test_native_macos_age_tools_are_pinned_and_checked_before_path_change(self):
        import shutil
        import subprocess
        import yaml
        steps = yaml.safe_load(self.read("r260-portability.yml"))["jobs"]["native"]["steps"]
        setup, mac = [s for s in steps if s.get("if") == "runner.os == 'macOS'"]
        self.assertEqual(setup["uses"], "actions/setup-go@44694675825211faa026b3c33043df3e48a5fa00")
        self.assertEqual(setup["with"], {"go-version": "1.27.4", "cache": False})
        self.assertEqual(mac["env"]["GOTOOLCHAIN"], "local")
        self.assertIn('test "$(go env GOVERSION)" = go1.27.4', mac["run"])
        self.assertEqual(mac["env"]["NATIVE_ARCH"], "${{ runner.arch }}")
        script = mac["run"]
        self.assertNotIn("brew ", script)
        self.assertIn('test "$(uname -m)" = "$cpu"', script)
        self.assertIn('test "$(go env GOHOSTARCH)" = "$goarch"', script)
        self.assertIn("GOSUMDB=sum.golang.org", script)
        self.assertIn('mktemp -d "$RUNNER_TEMP/mb-age.', script)
        self.assertIn("X64) cpu=x86_64; goarch=amd64", script)
        self.assertIn("ARM64) cpu=arm64; goarch=arm64", script)
        self.assertIn("*) exit 1", script)
        install, = [line.split() for line in script.splitlines() if line.startswith("go install ")]
        self.assertEqual(install, ["go", "install", "-trimpath",
            "filippo.io/age/cmd/age@v1.4.0", "filippo.io/age/cmd/age-keygen@v1.4.0"])
        self.assertIn('test ! -L "$bin"', script)
        self.assertEqual(script.count("GITHUB_PATH"), 1)
        for check in ('/usr/bin/lipo -archs', 'go version -m', '"$bin" --version', 'done'):
            self.assertLess(script.index(check), script.index('GITHUB_PATH'))
        if shutil.which("bash"):
            subprocess.run(["bash", "-n"], input=script, text=True, check=True)

    def test_macos_age_metadata_rejects_wrong_module_version_command_and_redirects(self):
        import shutil
        import subprocess
        import yaml
        if not shutil.which("awk"):
            self.skipTest("Requires awk")
        steps = yaml.safe_load(self.read("r260-portability.yml"))["jobs"]["native"]["steps"]
        mac, = [s["run"] for s in steps if "run" in s and s.get("if") == "runner.os == 'macOS'"]
        program = mac.split('awk -v cmd="filippo.io/age/cmd/$tool" ', 1)[1].split("'")[1]
        for tool in ("age", "age-keygen"):
            cmd = "filippo.io/age/cmd/" + tool
            good = f"path {cmd}\nmod filippo.io/age v1.4.0 h1:fixture\n"
            def accepts(data):
                return subprocess.run(["awk", "-v", "cmd="+cmd, program],
                                      input=data, text=True).returncode == 0
            self.assertTrue(accepts(good))
            for bad in ("", good+good, good.replace(cmd, cmd+"x"), good.replace("v1.4.0", "v1.3.2"),
                        good.replace("mod filippo", "mod other"), good.replace("h1:", ""),
                        good+"=> other v1.4.0\n"):
                self.assertFalse(accepts(bad))

    def test_fast_component_selection(self):
        s=self.read('rust-focused.yml')
        self.assertIn('dorny/paths-filter@v3',s)
        self.assertIn('  push:',s)
        self.assertIn('github.event.before',s)
        self.assertNotIn('  pull_request:',s)
        self.assertIn("needs.changes.outputs.core == 'true'",s)
        self.assertIn("needs.changes.outputs.server == 'true'",s)
        self.assertIn("needs.changes.outputs.desktop == 'true'",s)
        self.assertIn('  push:',self.read('agent-cluster-live-pg.yml'))
    def test_integrated_rc_owns_expensive_reusable_suites(self):
        for name in ('rust-focused.yml','agent-cluster-live-pg.yml'):
            data=self.read(name)
            self.assertIn('!feature/r218-mobile-clients',data)
            self.assertIn('github.workflow',data)
            self.assertIn('workflow_call:',data)
        data=self.read('cloud-explorer-preview-r218.yml')
        self.assertNotIn('  push:',data)
        self.assertIn('workflow_call:',data)
        self.assertIn('workflow_dispatch:',data)
        gate=self.read('rc-preflight-r218.yml')
        self.assertIn('uses: ./.github/workflows/software-readiness-r168.yml',gate)
        self.assertIn('uses: ./.github/workflows/cloud-explorer-preview-r218.yml',gate)
        self.assertIn('uses: ./.github/workflows/tape-vtl-live-r231.yml',gate)
if __name__=='__main__': unittest.main()
