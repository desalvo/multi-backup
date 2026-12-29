#!/usr/bin/env python3
"""Policy checks run inside the single Production Gate job.

These checks are independent of local signing credentials; signing/notarization
is tested for real by the platform-specific native jobs, before publication.
"""
from __future__ import annotations
from pathlib import Path
import sys
import yaml

ROOT=Path(__file__).resolve().parents[1]

def load(path):
    # PyYAML uses YAML 1.1, where an `on:` key becomes boolean True.
    data=yaml.safe_load((ROOT/path).read_text('utf-8'))
    if isinstance(data, dict) and True in data:
        data['on'] = data.pop(True)
    if not isinstance(data,dict):
        raise RuntimeError(f'{path} is not a YAML mapping')
    return data


def validate():
    if not __debug__:
        raise RuntimeError('Production Gate refuses Python optimized assertions')
    flow=load('.github/workflows/ci.yml')
    native=load('.github/workflows/build-native.yml')
    jobs=flow['jobs']; assert 'production-gate' in jobs
    assert jobs['signed-candidate-lifecycle']['uses']=='./.github/workflows/signed-candidate-packages.yml'
    assert 'signed-candidate-lifecycle' in jobs['production-gate']['needs']
    assert jobs['cloud-ram-fuse-contract']['uses']=='./.github/workflows/cloud-ram-fuse-lab.yml'
    assert 'cloud-ram-fuse-contract' in jobs['production-gate']['needs']
    branch='feature/r423-independent-virtual-storage'
    assert flow['on']['push']['branches']==['main',branch], 'Unexpected production push scope'
    for name in [*jobs['production-gate']['needs'],'production-gate']:
        condition=jobs[name]['if']
        assert "github.event_name != 'push'" in condition and "github.ref != 'refs/heads/"+branch+"'" in condition and "contains(github.event.head_commit.message, '[full-ci]')" in condition, 'Missing explicit candidate full CI opt-in: '+name
    for name in ('publish-container','native-release'):
        condition=jobs[name]['if']
        assert branch not in condition and "github.ref == 'refs/heads/main'" in condition and "startsWith(github.ref, 'refs/tags/v')" in condition, 'Unexpected candidate publication path: '+name
    assert "needs.cloud-ram-fuse-contract.result == 'success'" in jobs['production-gate']['if']
    cloud=load('.github/workflows/cloud-ram-fuse-lab.yml')
    assert 'workflow_call' in cloud['on']
    assert cloud['concurrency']['cancel-in-progress'] is False
    assert 'cloud-ram-fuse-lab.sh' in str(cloud['jobs']['ram-fuse']['steps'])
    assert 'timeout --signal=TERM --kill-after=30s 35m' in str(cloud['jobs']['ram-fuse']['steps']), 'RAM/FUSE lab must have a bounded outer watchdog'
    lab=(ROOT/'scripts/ci/cloud-ram-fuse-lab.sh').read_text('utf-8')
    for marker in ('timeout --signal=TERM --kill-after=10s 180s',
                   'run_case real_lazy_fuse_with_synthetic_dispatch',
                   'run_case real_lazy_tree_with_synthetic_dispatch',
                   'Nested fixture mount still present'):
        assert marker in lab, 'Missing bounded RAM/FUSE fixture protection: '+marker
    assert 'drop(output);drop(input);drop(view);' in (ROOT/'rust/src/bin/cloud_cache_lazy/implementation.rs').read_text('utf-8'), 'Lazy FUSE response EOF must precede teardown'
    for path in ('scripts/package-rust-debian-preview.sh','scripts/ci/cloud-ram-fuse-lab.sh'):
        assert 'stage-cloud-view-linux.sh' in (ROOT/path).read_text('utf-8')
    assert 'stage-cloud-view-linux.sh' in str(jobs['rust-desktop-smoke']['steps'])
    rpm_packager=(ROOT/'scripts/package-rust-rpm-preview.sh').read_text('utf-8')
    assert 'stage-cloud-view-linux.sh' in rpm_packager
    assert 'package-rust-rpm-preview.sh' in str(jobs['rust-linux-rpm-native-preview']['steps'])
    spec=(ROOT/'packaging/linux/multi-backup-rust.spec').read_text('utf-8')
    for name in ('multi-backup-cloud-cache-view','multi-backup-cloud-lazy-fuse','multi-backup-plugin-host','cloud-view/SHA256SUMS'):
        assert name in spec
    assert "needs.signed-candidate-lifecycle.result == 'success'" in jobs['production-gate']['if']
    # r039 native agent builds are release-critical across all supported OSes.
    for agent_job in ('rust-agent-macos','rust-agent-windows',
                      'rust-agent-debian','rust-agent-rpm'):
        assert agent_job in jobs, 'Missing native agent build matrix: '+agent_job
        assert 'production-gate' in jobs[agent_job].get('needs',[]), (
            'Agent installation must remain gated by security: '+agent_job)
    agent_macos=str(jobs['rust-agent-macos'])
    agent_windows=str(jobs['rust-agent-windows'])
    agent_debian=str(jobs['rust-agent-debian'])
    agent_rpm=str(jobs['rust-agent-rpm'])
    assert all(v in agent_macos for v in ('arm64','x86_64','package-rust-agent-unix.sh'))
    assert all(v in agent_windows for v in ('x64','package-rust-agent-windows.ps1'))
    assert all(v in agent_debian for v in ('12','13','amd64','arm64'))
    assert all(v in agent_rpm for v in ('rocky','alma','8','9','10'))
    gate_steps=str(jobs['production-gate']['steps'])
    assert 'check-dynamic-migration.py --require-complete' in gate_steps, 'Missing signed migration gate'
    assert 'check-agid-security.py --require-complete' in gate_steps, 'Missing mandatory AgID evidence gate'
    for evidence in ('agent_protocol','afs_volume','execution_policy',
                     'cluster_placement','check-documentation-consistency.py'):
        assert evidence in gate_steps, 'Agent/cluster Production Gate missing '+evidence
    # Kubernetes example must actually start as unprivileged hardened Rust
    # server; root-owned Secret projections with mode 0400 are unreadable to
    # UID 10001 unless the initContainer installs owner-only copies.
    manifest=list(yaml.safe_load_all(
        (ROOT/'k8s/multi-backup-cluster-r039.preview.yaml').read_text('utf-8')))
    resources={x.get('kind'):x for x in manifest if isinstance(x,dict)}
    for kind in ('Deployment','Service','PersistentVolumeClaim',
                 'HorizontalPodAutoscaler','PodDisruptionBudget'):
        assert kind in resources, 'Incomplete Kubernetes HA example: '+kind
    deploy=resources['Deployment']['spec']['template']['spec']
    assert deploy.get('securityContext',{}).get('runAsUser')==10001
    assert any(i.get('name')=='prepare-private-secrets'
               for i in deploy.get('initContainers',[]))
    server=next(c for c in deploy['containers'] if c['name']=='server')
    env={x['name']:x for x in server['env']}
    for key in ('MULTI_BACKUP_HARDENED_MODE',
                'MULTI_BACKUP_PRIVATE_GATE_SECRET_FILE',
                'MULTI_BACKUP_RECOVERY_SECRET_FILE',
                'MULTI_BACKUP_CLUSTER_DATABASE_URL',
                'MULTI_BACKUP_CLUSTER_TLS_CA_FILE',
                'MULTI_BACKUP_AGENT_PROXY_SECRET_FILE',
                'MULTI_BACKUP_REPLICA_ID'):
        assert key in env, 'Missing hardened cluster setting: '+key
    assert env['MULTI_BACKUP_HARDENED_MODE'].get('value')=='true'
    pg_source=(ROOT/'rust-server/src/cluster.rs').read_text('utf-8')
    for required in ('fn strict_tls_dsn', 'postgres.get_ssl_mode()',
                     'danger_accept_invalid_certs(false)',
                     'danger_accept_invalid_hostnames(false)',
                     'Protocol::Tlsv12','MULTI_BACKUP_CLUSTER_TLS_CA_FILE'):
        assert required in pg_source, 'PG verified TLS protection missing: '+required

    gate_steps=str(jobs['production-gate'].get('steps',[]))
    for cmd in ("--test afs_stream_roundtrip",
                "--test plugin_dispatch_roundtrip"):
        assert cmd in gate_steps, 'Compiled native provider acceptance missing: '+cmd
    for doc in ("docs/PLUGIN_EXECUTORS_R039_IT.md",
                "docs/PLUGIN_EXECUTORS_R039_EN.md"):
        assert (ROOT/doc).is_file(), 'Missing bilingual native provider guide: '+doc
    afs=(ROOT/'rust/src/afs_volume.rs').read_text('utf-8')
    for marker in ("backup_volume_to_store","restore_new_chain_from_store"):
        assert marker in afs, 'Missing compiled AFS adapter: '+marker
    broker=(ROOT/'rust/src/dynamic_plugins.rs').read_text('utf-8')
    executor=(ROOT/'rust/src/plugin_executor.rs').read_text('utf-8')
    assert 'signed_only_mounted(input)' in executor and 'signed_only_mounted(output)' in executor
    for provider in ("cephfs","glusterfs","lustre","sshfs","nfs","smb","gpfs","posix"):
        module=ROOT/'rust/plugins'/provider
        assert (module/'Cargo.toml').is_file(), 'Missing independent mounted module: '+provider
        assert f'const PROVIDER:&str="{provider}";' in (module/'src/lib.rs').read_text('utf-8')
    for provider in ("glusterfs","sshfs","nfs","smb","gpfs","cephfs","lustre","webdav","posix"):
        assert f'"{provider}"' in broker.split('SIGNED_ONLY_MOUNTED_IDS:&[&str]=&[',1)[1].split('];',1)[0], 'Missing signed-only mounted admission: '+provider
    for source in ('rust/src/bin/multi-backup-agent.rs',
                   'rust/src/afs_volume.rs',
                   'rust/src/agent_protocol.rs',
                   'rust/src/execution_policy.rs',
                   'rust/src/cluster_placement.rs',
                   'rust-server/src/cluster.rs',
                   'rust-server/src/cluster_worker.rs',
                   'rust-server/src/agent_registry.rs',
                   'rust-server/src/agent_api.rs',
                   'docs/AGENTS_AFS_R039_IT.md',
                   'docs/AGENTS_AFS_R039_EN.md',
                   'docs/CLUSTER_ORCHESTRATION_R039_IT.md',
                   'docs/CLUSTER_ORCHESTRATION_R039_EN.md'):
        assert (ROOT/source).is_file(), 'Missing native agent/cluster source or manual: '+source

    assert (ROOT/'scripts/check-confidential-artifacts.py').is_file()
    assert (ROOT/'docs/PRIVATE_ARCHITECTURE_WORKFLOW.md').is_file()
    assert 'native-release' in jobs
    assert (ROOT/'scripts/test-server-gateway-container.sh').is_file()
    assert 'test-server-gateway-container.sh' in str(jobs['rust-server-validation']['steps']), 'Missing runtime private-gateway security regression'
    assert jobs['macos-smoke']['needs']==['production-gate'], 'macOS smoke must follow the production gate'
    assert jobs['publications-smoke']['needs']==['production-gate'], 'GUI capture must follow the security gate'
    assert jobs['rust-desktop-smoke']['needs']==['production-gate'], 'Rust-only desktop must follow the security gate'
    assert jobs['rust-macos-native-preview']['needs']==['production-gate'], 'Rust-only macOS DMGs must follow production gate'
    assert jobs['rust-windows-native-preview']['needs']==['production-gate'], 'Rust-only Windows setup must follow production gate'
    assert jobs['rust-linux-rpm-native-preview']['needs']==['production-gate'], 'Rust-only EL RPMs must follow production gate'
    el_matrix=jobs['rust-linux-rpm-native-preview']['strategy']['matrix']['include']
    assert {(x['distro'],int(x['el'])) for x in el_matrix}=={
        ('rocky',8),('rocky',9),('rocky',10),('alma',8),('alma',9),('alma',10)
    }, 'Rust-only RPM builds must cover all six Rocky/Alma platforms'
    assert jobs['rust-linux-debian-native-preview']['needs']==['production-gate']
    deb_matrix=jobs['rust-linux-debian-native-preview']['strategy']['matrix']['include']
    assert {(int(x['version']),x['arch']) for x in deb_matrix}=={
        (12,'amd64'),(12,'arm64'),(13,'amd64'),(13,'arm64')
    }, 'Debian 12/13 AMD64/ARM64 matrix must be complete'
    assert 'package-rust-debian-preview.sh' in str(jobs['rust-linux-debian-native-preview']['steps'])
    assert (ROOT/'scripts/package-rust-debian-preview.sh').is_file()
    assert 'multi-backup-rust.spec' in rpm_packager, 'Native Rust RPM spec missing'
    mac_matrix=jobs['rust-macos-native-preview']['strategy']['matrix']['include']
    assert {x['arch'] for x in mac_matrix}=={'arm64','x86_64'}, 'Both native Mac architectures are mandatory'
    mac_steps = jobs['rust-macos-native-preview']['steps']
    mac_build = (ROOT / 'scripts/ci/build-native-dmg.sh').read_text('utf-8')
    assert any(step.get('run') == 'bash scripts/ci/build-native-dmg.sh' for step in mac_steps)
    assert 'brew install' not in str(mac_steps) + mac_build
    assert 'python3 scripts/ci/stage-macos-helpers.py --arch "$MAC_ARCH" --work "$work"' in mac_build
    assert 'MB_MAC_HELPER_DIR="$work/bin" PATH="$work/bin:$PATH" bash scripts/package-rust-macos-preview.sh' in mac_build, 'Native Mac DMG packaging missing'
    assert 'package-rust-windows-preview.ps1' in str(jobs['rust-windows-native-preview']['steps']), 'Native Windows installer packaging missing'
    assert 'multi-backup-rust-preview-ubuntu24-x64.tar.gz' in str(jobs['rust-desktop-smoke']['steps']), 'Native Linux preview archive missing'
    assert (ROOT/'packaging/windows/rust-native-preview.iss').is_file(), 'Native Windows installer definition missing'
    assert (ROOT/'scripts/package-rust-macos-preview.sh').is_file(), 'Native Mac packager missing'
    assert (ROOT/'scripts/package-rust-windows-preview.ps1').is_file(), 'Native Windows packager missing'
    mac_package = (ROOT / 'scripts/package-rust-macos-preview.sh').read_text('utf-8')
    if ('swiftc -O -target "${ARCH}-apple-macosx${MACOSX_DEPLOYMENT_TARGET}" packaging/macos/biometric.swift' not in mac_package
            or 'export MACOSX_DEPLOYMENT_TARGET=13.0' not in mac_package
            or 'export LZMA_API_STATIC=1' not in mac_package
            or '--bundle "$MOUNT/Multi Backup Rust Preview.app"' not in mac_package):
        raise AssertionError('Expected macOS 13 Touch ID, static liblzma and mounted bundle checks')
    assert (ROOT/'rust/tests/plugin_dispatch_roundtrip.rs').is_file(), 'Native plugin functional test missing'
    assert (ROOT/'rust/tests/incremental_chain_roundtrip.rs').is_file(), 'Incremental lineage acceptance missing'
    assert (ROOT/'rust/tests/garbage_collection_roundtrip.rs').is_file(), 'Repack GC recovery acceptance missing'
    assert (ROOT/'scripts/check-documentation-consistency.py').is_file(), 'Rust r038 documentation gate missing'
    assert 'scripts/check-documentation-consistency.py' in str(jobs['production-gate']['steps']), 'Operator docs check must block publication'
    assert 'garbage_collection_roundtrip' in str(jobs['production-gate']['steps']), 'Automatic 8+2 repack acceptance must remain a Production Gate test'
    assert 'plugin_dispatch_roundtrip' in str(jobs['production-gate']['steps']), 'Native plugin functional recovery must remain a blocking gate'
    assert 'archive::extract_from_memory' in (ROOT/'rust-desktop/src/main.rs').read_text('utf-8'), 'Native GUI uses an unprotected plaintext restore path'
    assert 'rust-desktop/Cargo.toml' in str(jobs['rust-desktop-smoke']['steps'])
    assert '--smoke' in str(jobs['rust-desktop-smoke']['steps'])

    doc_steps='\\n'.join(str(step.get('run','')) for step in
                        jobs['publications-smoke']['steps'])
    assert 'scripts/capture-ui.py' in doc_steps and 'scripts/build-publications.py' in doc_steps
    assert 'docs/screenshots/about.png' in doc_steps, 'About screenshot validation missing'
    # Prevent releasing outdated PDF manuals while Rust operations change.
    for path in ('docs/R038_OPERATIONS_IT.md', 'docs/R038_OPERATIONS_EN.md'):
        guide=(ROOT/path).read_text('utf-8')
        for token in ('gc-preview','gc-collect','verify-chain',
                      'delete-backup','--mode incremental','--target-account',
                      'schedule run'):
            assert token in guide, f'Operational reference missing {token}: {path}'
    publisher=(ROOT/'scripts/build-publications.py').read_text('utf-8')
    for token in ('append_r038_rust_preview_chapters','Rust r038:',
                  'gc-collect','verify-chain'):
        assert token in publisher, f'PDF manual generator missing Rust r038: {token}'
    assert "for manual in docs/manuals/*.pdf" in doc_steps, 'PDF r038 content smoke missing'
    assert 's3-vault-minio-real' in jobs, 'Missing real S3 WORM acceptance job'
    assert jobs['s3-vault-minio-real']['needs']==['production-gate'], 'S3 test bypasses Production Gate'
    assert 's3-worm-minio-live.sh' in str(jobs['s3-vault-minio-real']['steps']), 'Missing real MinIO test'
    assert jobs['virtual-tape-acceptance']['needs']==['production-gate']
    assert jobs['virtual-tape-acceptance']['uses']=='./.github/workflows/tape-vtl-live-r231.yml'
    assert jobs['native-release']['needs']==[
        'production-gate','virtual-tape-acceptance','s3-vault-minio-real','publications-smoke',
        'rust-server-validation','kubernetes-real-cluster','rust-desktop-smoke',
        'rust-macos-native-preview','rust-windows-native-preview',
        'rust-linux-rpm-native-preview','rust-linux-debian-native-preview',
        'rust-agent-macos','rust-agent-windows','rust-agent-debian','rust-agent-rpm'
    ], 'Native Rust release cannot bypass same-run GUI/agent gate'
    assert jobs['publish-container']['needs']==[
        'production-gate','virtual-tape-acceptance','s3-vault-minio-real','rust-server-validation','kubernetes-real-cluster','rust-desktop-smoke',
        'rust-macos-native-preview','rust-windows-native-preview',
        'rust-linux-rpm-native-preview','rust-linux-debian-native-preview','publications-smoke'
    ], 'Docker Hub publication cannot bypass Rust-only cross-platform acceptance'
    assert jobs['kubernetes-real-cluster']['needs']==[
        'production-gate','rust-server-validation'
    ], 'Kubernetes must start only after Production Gate and OCI validation'
    kind_steps=str(jobs['kubernetes-real-cluster']['steps'])
    for token in ('kind create cluster','kind load docker-image',
                  'test-kind-cluster.sh','kind delete cluster'):
        assert token in kind_steps, f'Real Kubernetes acceptance missing {token}'
    kind_manifest=(ROOT/'tests/kubernetes/ci-cluster.yaml').read_text('utf-8')
    for token in ('replicas: 2','podAntiAffinity','sslmode','MULTI_BACKUP_CLUSTER_DATABASE_URL',
                  'MULTI_BACKUP_CLUSTER_TLS_CA_FILE','MULTI_BACKUP_CLUSTER_EXECUTOR'):
        if token=='sslmode':
            assert 'sslmode=verify-full' in (ROOT/'tests/kubernetes/test-kind-cluster.sh').read_text('utf-8')
        else:
            assert token in kind_manifest, f'Kubernetes fixture contract missing {token}'
    assert 'ENABLE_STABLE_RUST' in jobs['native-release']['if']
    assert 'ENABLE_STABLE_RUST' in jobs['publish-container']['if']
    assert jobs['native-release']['uses']=='./.github/workflows/build-rust-release.yml'
    rust_release=load('.github/workflows/build-rust-release.yml')
    assert 'workflow_call' in rust_release['on'] and len(rust_release['on'])==1
    publish=str(rust_release['jobs']['rust-release']['steps'])
    for marker in ('actions/download-artifact@d3f86a106a0bac45b974a628896c90dbdf5c8093','rust-only-*','rust-agent-*',
                   'collect-rust-release.py','gh release upload','early-release',
                   'Developer ID','notarization','SHA256SUMS'):
        assert marker in publish,'Native Rust-only release gate missing '+marker
    assert not any(p in publish.lower() for p in ('pyinstaller','multi_backup.py','gui_launcher.py'))
    assert (ROOT/'scripts/ci/collect-rust-release.py').is_file()
    assert 'workflow_call' in native['on'] and len(native['on'])==1, 'Native workflow must not publish independently'
    release=native['jobs']
    for name in ('macos','windows','linux-rpm','linux-deb'):
        assert 'qualify' in release[name]['needs'],f'{name} skipped release qualification'
    assert {'qualify','macos','windows','linux-rpm','linux-deb'}.issubset(set(release['publish']['needs']))
    assert {'qualify','macos','windows','linux-rpm'}.issubset(set(release['rpm-repositories']['needs']))
    release_deb_matrix=release['linux-deb']['strategy']['matrix']['include']
    assert {(int(x['version']),x['arch']) for x in release_deb_matrix}=={
        (12,'amd64'),(12,'arm64'),(13,'amd64'),(13,'arm64')
    }, 'Release must package every supported Debian target'
    assert '.deb' in str(release['publish']['steps']), 'DEB release upload collection missing'
    assert 'if' in release['rpm-repositories'] and 'early-release' in release['rpm-repositories']['if']
    gate_steps='\n'.join(str(x.get('run','')) for x in jobs['production-gate']['steps'])
    for token in ('ruff check','bandit','pip_audit -r requirements.txt','pip_audit -r requirements-docs.txt',
                  'python -m unittest discover','check-production-gate.py','check-confidential-artifacts.py'):
        assert token in gate_steps,f'Production Gate missing {token}'
    build_macos=(ROOT/'scripts/build-macos-app.sh').read_text('utf-8')
    notarize=(ROOT/'scripts/notarize-macos.sh').read_text('utf-8')
    verify=(ROOT/'scripts/verify-macos-dmg.sh').read_text('utf-8')
    assert "--windowed --onedir" in build_macos, 'Missing relocatable GUI bundle'
    assert "Contents/Resources/bin" in build_macos, 'Native helper executables not embedded'
    assert 'MAC_UNSIGNED_SMOKE' in build_macos, 'Missing test app build mode'
    assert '--add-binary rust/target/release/libmulti_backup_core.dylib:rust-native' in build_macos, 'Mac CLI/GUI must embed the compiled Rust core'
    windows_steps=str(release['windows']['steps'])
    assert 'rust/target/release/multi_backup_core.dll;rust-native' in windows_steps, 'Windows CLI/GUI must embed the compiled Rust core'
    test_package=(ROOT/'scripts/package-macos-test-dmg.sh').read_text('utf-8')
    for token in ('Signature=adhoc','hdiutil create','hdiutil attach','ditto',
                  '--self-test','codesign --verify --deep --strict','checksums-macos-'):
        assert token in test_package, 'Missing TEST DMG invariant: '+token
    mac_steps=release['macos']['steps']
    for prefix in ('Import Developer ID','Notarize app','Mount DMG'):
        step=next(s for s in mac_steps if s.get('name','').startswith(prefix))
        assert step.get('if') == "needs.qualify.outputs.channel == 'stable'", 'Stable macOS trust requirement bypassed'
    test_step=next(s for s in mac_steps if s.get('name','').startswith('Create and verify early-release TEST DMG'))
    assert test_step.get('if') == "needs.qualify.outputs.channel == 'early-release'"
    assert 'MAC_UNSIGNED_SMOKE' in str(mac_steps), 'Missing early Mac test configuration'
    assert "--self-test" in build_macos, 'GUI smoke test missing'
    assert 'codesign --verify --deep --strict' in build_macos
    assert 'notarytool submit' in notarize and 'stapler staple' in notarize
    assert 'ditto "$APP" "$TMP/dmg-root/Multi Backup.app"' in notarize
    assert 'spctl --assess' in verify and 'hdiutil attach' in verify
    assert 'MAC_UNSIGNED_SMOKE' in str(jobs['macos-smoke']['steps']), 'Missing unsigned app boot test'
    smoke=str(jobs['macos-smoke']['steps'])
    assert 'macos-' in smoke and '-preview' in smoke, 'Missing clearly labeled macOS preview artifact'
    assert 'package-macos-test-dmg.sh' in smoke, 'Missing installable macOS preview DMG'
    assert 'TEST-ONLY' not in smoke, 'Legacy test-only image naming leaked'
    assert 'multi-backup-macos-' in test_package and '-test.dmg' not in test_package
    assert 'multi-backup-macos-arm64-test.dmg' in native['jobs']['publish']['steps'][-2].get('run','') or (
        'multi-backup-macos-arm64-test.dmg' in str(native['jobs']['publish']['steps'])), 'Old early images must be retired'
    assert 'gh release' not in smoke, 'Smoke job must never publish a GitHub release'
    native_macos_steps='\n'.join(x.get('name','') for x in release['macos']['steps'])
    for required in ('Developer ID','Notarize app','Mount DMG'):
        assert required in native_macos_steps
    for name in ('LICENSE','README.md','README.IT.md','docs/SECURITY.md',
                 'docs/manuals/Multi-Backup-Manuale-Utente-IT.pdf',
                 'docs/manuals/Multi-Backup-User-Manual-EN.pdf',
                 'docs/brochures/Multi-Backup-Brochure-IT.pdf',
                 'docs/brochures/Multi-Backup-Brochure-EN.pdf'):
        assert (ROOT/name).is_file() and (ROOT/name).stat().st_size,f'Missing release file: {name}'
    requirements=(ROOT/'requirements.txt').read_text('utf-8')
    assert 'cryptography>=50.0.0' in requirements, 'Unsupported vulnerable encryption dependency'
    assert 'certifi>=' in requirements, 'Portable CA trust roots must be shipped'
    vault=(ROOT/'secure_vault.py').read_text('utf-8')
    for token in ('hashlib.scrypt','AESGCM','migrate_legacy','export_recovery_copy',
                  'temporary_identity','biometry'):
        if token!='biometry':
            assert token in vault,'Protected vault missing '+token
    updater=(ROOT/'updater.py').read_text('utf-8')
    assert 'certifi.where()' in updater and 'ssl.create_default_context' in updater
    assert 'CERT_NONE' not in updater and 'unverified_context' not in updater
    restore=(ROOT/'restore_ops.py').read_text('utf-8')
    for token in ('validate_plugin','restore_github_new_repository','restore_dropbox_new_file',
                  'strict_conflict','upload_session/finish','RefuseRedirect'):
        assert token in restore,'Restore safety check missing '+token
    shell=(ROOT/'gui.py').read_text('utf-8')
    assert 'self.after(35,self._startup_security)' in shell
    assert 'Save encrypted recovery copy' in shell
    assert 'self._locked' in shell and "self.page_canvas" in shell
    assert 'Restore' in (ROOT/'sidebar_nav.py').read_text('utf-8')
    assert 'packaging/macos/biometric.swift' in build_macos
    native_helper=(ROOT/'packaging/macos/biometric.swift').read_text('utf-8')
    assert 'biometryCurrentSet' in native_helper and 'WhenUnlockedThisDeviceOnly' in native_helper
    assert '--gui-smoke' in (ROOT/'scripts/package-macos-test-dmg.sh').read_text('utf-8')
    print('Production Gate policy: PASS')

if __name__=='__main__':
    try:validate()
    except (KeyError, ValueError, AssertionError, OSError) as ex:
        import traceback
        traceback.print_exc()
        print(f'Production Gate policy: FAIL ({ex})',file=sys.stderr)
        sys.exit(1)
