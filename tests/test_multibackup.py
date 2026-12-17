"""Offline plugin, settings and update security tests."""
import argparse
import hashlib
import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from backends import available
from backends.dropbox_backend import (object_key, DropboxAPI, run as dropbox_run,
                                      dropbox_content_hash, verify_downloaded_revision)
from settings import load_settings,save_settings,set_backend_enabled
from updater import release_endpoint,detect_asset_prefix,select_asset,verified_asset_from_release,download_asset
from key_management import private_key_path,ensure_default_identity
from version import VERSION


class PluginTests(unittest.TestCase):
    def test_cli_global_help_includes_plugins_and_backup(self):
        import subprocess
        import sys
        completed=subprocess.run([sys.executable, str(Path(__file__).resolve().parents[1]/'multi_backup.py'), '--help'],
                                 capture_output=True,text=True,check=True)
        self.assertIn('plugins', completed.stdout)
        self.assertIn('backup', completed.stdout)
        self.assertIn('updates', completed.stdout)

    def test_rpm_has_graphical_executable(self):
        root=Path(__file__).resolve().parents[1]
        spec=(root/'packaging/linux/multi-backup.spec').read_text('utf-8')
        desktop=(root/'packaging/linux/multi-backup.desktop').read_text('utf-8')
        self.assertIn('Source4:        multi-backup-gui',spec)
        self.assertIn('%{_bindir}/multi-backup-gui',spec)
        self.assertIn('Exec=/usr/bin/multi-backup-gui',desktop)

    def test_registers_both_backends(self):
        backends=available()
        self.assertEqual(set(backends),{'github','dropbox'})
        self.assertFalse(backends['dropbox'].destructive_actions)
        self.assertTrue(backends['github'].default_enabled)
        self.assertFalse(backends['dropbox'].default_enabled)

    def test_plugin_is_off_by_default_and_can_be_toggled(self):
        with tempfile.TemporaryDirectory() as tmp:
            path=Path(tmp)/'settings.json'
            self.assertEqual(load_settings(path)['enabled_backends'],['github'])
            cfg=set_backend_enabled('dropbox',True,path)
            self.assertEqual(cfg['enabled_backends'],['github','dropbox'])
            set_backend_enabled('dropbox',False,path)
            self.assertEqual(load_settings(path)['enabled_backends'],['github'])

    def test_reject_invalid_channels_and_no_plaintext_secrets(self):
        with tempfile.TemporaryDirectory() as tmp:
            path=Path(tmp)/'settings.json'
            with self.assertRaises(ValueError):save_settings({'update_channel':'nightly'},path)
            with self.assertRaises(ValueError):set_backend_enabled('arbitrary',True,path)
            self.assertFalse(path.exists())

    def test_sane_public_version(self):
        self.assertRegex(VERSION,r'^\d+\.\d+\.\d+-r\d+-rc\d+$')

    def test_sidebar_navigation_uses_explicit_high_contrast_canvas_text(self):
        from sidebar_nav import (NAV_ITEMS,NAV_TEXT,NAV_NORMAL,NAV_HOVER,
                                 NAV_ACTIVE,SidebarNavItem,contrast_ratio)
        self.assertEqual([name for name,_ in NAV_ITEMS],
                         ['Dashboard','Backup','Archives','Restore','Plugins',
                          'Encryption','Updates','Settings'])
        for background in (NAV_NORMAL,NAV_HOVER,NAV_ACTIVE):
            self.assertGreaterEqual(contrast_ratio(NAV_TEXT,background),7.0)
        self.assertTrue(issubclass(SidebarNavItem,__import__('tkinter').Canvas))
        root=Path(__file__).resolve().parents[1]
        gui=(root/'gui.py').read_text('utf-8')
        sidebar=(root/'sidebar_nav.py').read_text('utf-8')
        self.assertIn('SidebarNavItem(self.nav_content,translated[name],icon',gui)
        self.assertIn("'Encryption':'Vault e chiavi'",gui)
        self.assertIn('self.nav[key].set_active(key==name)',gui)
        self.assertIn("fill=NAV_TEXT",sidebar)
        self.assertIn("self.bind('<Return>'",sidebar)
        self.assertIn("self.bind('<space>'",sidebar)
        self.assertIn("self.bind('<Button-1>'",sidebar)

    def test_simple_backup_defaults_and_ci_retention_are_independent(self):
        from multi_backup import build_parser
        from settings import DEFAULTS
        args=build_parser().parse_args(['backup'])
        self.assertEqual(args.max_runs_per_repo,5)
        self.assertFalse(args.cleanup_ci_artifacts)
        self.assertEqual(DEFAULTS['backup_ci_runs'],5)
        self.assertEqual(DEFAULTS['keep_ci_runs'],5)
        self.assertEqual(args.keep_ci_runs,5)
        root=Path(__file__).resolve().parents[1]
        src=(root/'gui.py').read_text('utf-8')
        core=(root/'multi_backup.py').read_text('utf-8')
        self.assertIn("'--max-runs-per-repo',self.backup_ci_runs.get()",src)
        self.assertIn("'--github-user',chosen",src)
        self.assertIn('self._metadata(repos)',core)
        self.assertLess(core.index('self._metadata(repos)'),core.index('self._cleanup(repos)',core.index('def run(self):')))
        self.assertIn("if self.counts['errors']==0 and not self.ci_issues:",core)

    def test_ci_index_retains_older_runs_for_backfill_without_cleanup(self):
        from multi_backup import ResumableBackup
        with tempfile.TemporaryDirectory() as folder:
            backup=object.__new__(ResumableBackup)
            backup.cycle_dir=Path(folder)
            backup.args=argparse.Namespace(max_runs_per_repo=2)
            backup.journal=mock.Mock()
            backup.journal.done.return_value=False
            backup.cleanup_reports={}
            backup.backup=mock.Mock()
            backup.backup.api.return_value=[
                {'id':8,'created_at':'2026-11-09T01:00:00Z'},
                {'id':10,'created_at':'2026-11-13T01:00:00Z'},
                {'id':9,'created_at':'2026-11-12T01:00:00Z'},
            ]
            selected=backup._ci_index('account/repo')
            self.assertEqual([item['id'] for item in selected],[10,9,8])
            # Only the requested two successful runs count; the third is a
            # candidate if a recent run loses an artifact.
            backup.journal.record.assert_called_once()

    def test_key_identity_is_discovered_or_generated_without_overwrite(self):
        with tempfile.TemporaryDirectory() as folder:
            root=Path(folder)
            dest=private_key_path('default',root)
            with mock.patch('key_management.generate_key',return_value={
                'private_key_file':str(dest),'public_recipient':'age1test'
            }) as generated:
                data=ensure_default_identity(root)
            self.assertTrue(data['created'])
            generated.assert_called_once()
            dest.write_text('AGE-SECRET-KEY-EXAMPLE\n')
            if os.name!='nt':dest.chmod(0o600)
            with mock.patch('key_management.recipient_for_identity',return_value='age1existing') as existing:
                data=ensure_default_identity(root)
            self.assertFalse(data['created'])
            self.assertEqual(data['private_key_file'],str(dest))
            self.assertEqual(data['public_recipient'],'age1existing')
            existing.assert_called_once_with(dest)

    def test_private_backup_destination_requires_no_manual_chmod(self):
        from backup_paths import prepare_destination
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            chosen=root/'selected'
            chosen.mkdir()
            if os.name!='nt':
                chosen.chmod(0o755)
                actual=prepare_destination(chosen)
                self.assertEqual(actual,chosen/'Multi-Backup')
                self.assertEqual(actual.stat().st_mode & 0o077,0)
                self.assertEqual(prepare_destination(actual),actual)
                existing=root/'old-backup'
                existing.mkdir(mode=0o755)
                existing.chmod(0o755)
                (existing/'.state').mkdir()
                with self.assertRaises(PermissionError):
                    prepare_destination(existing)
            else:
                self.assertEqual(prepare_destination(chosen),chosen)
            if os.name!='nt':
                shortcut=root/'alias'
                shortcut.symlink_to(chosen,target_is_directory=True)
                with self.assertRaises(ValueError):
                    prepare_destination(shortcut)

    def test_native_buttons_progress_and_sidebar_are_not_aqua_dependent(self):
        from ui_widgets import PremiumButton,GradientProgress,progress_color
        import tkinter
        self.assertTrue(issubclass(PremiumButton,tkinter.Canvas))
        self.assertTrue(issubclass(GradientProgress,tkinter.Canvas))
        self.assertEqual(progress_color(0),progress_color(-10))
        self.assertEqual(progress_color(100),progress_color(125))
        red=progress_color(0)
        green=progress_color(100)
        self.assertGreater(int(red[1:3],16),int(red[3:5],16))
        self.assertGreater(int(green[3:5],16),int(green[1:3],16))
        root=Path(__file__).resolve().parents[1]
        gui=(root/'gui.py').read_text('utf-8')
        self.assertNotIn('ttk.Button(',gui)
        self.assertIn('self.sidebar.pack_forget()',gui)
        self.assertIn("self.progress.set_percent(",gui)
        self.assertIn('self._prepare_identity()',gui)
        self.assertIn('self.after(35,self._startup_security)',gui)
        self.assertIn('self._export_recovery',gui)
        self.assertIn('self._enable_biometrics',gui)
        self.assertIn('self._build_restore',gui)
        self.assertIn('restore_github_new_repository',gui)

    def test_mac_early_release_uses_clean_file_names_without_bypassing_stable(self):
        root=Path(__file__).resolve().parents[1]
        script=(root/'scripts/package-macos-test-dmg.sh').read_text('utf-8')
        native=(root/'.github/workflows/build-native.yml').read_text('utf-8')
        self.assertIn('DMG="multi-backup-macos-${MAC_ARCH}.dmg"',script)
        self.assertNotIn('-test.dmg"',script)
        self.assertIn("needs.qualify.outputs.channel == 'stable'",native)
        self.assertIn('multi-backup-macos-arm64-test.dmg',native)
        self.assertIn("gh release edit",native)
        self.assertIn("--prerelease --title 'Multi Backup - Early Release'",native)

    def test_age_vault_encrypts_identity_and_produces_independent_recovery(self):
        from secure_vault import (seal_identity,open_identity,export_recovery_copy,
                                  load_vault,_write_vault,change_password,VaultError)
        private=b'# test identity\nAGE-SECRET-KEY-'+b'A'*24+b'\n'
        public='age1'+'q'*50
        encoded=seal_identity(private,'super-secret-password-123',public)
        self.assertNotIn(private,repr(encoded).encode())
        self.assertEqual(open_identity(encoded,'super-secret-password-123'),(private,public))
        with self.assertRaises(VaultError):
            open_identity(encoded,'wrong-password')
        with tempfile.TemporaryDirectory() as directory:
            primary=Path(directory)/'default.agevault'
            recovery=Path(directory)/'recovery.agevault'
            _write_vault(primary,encoded)
            if os.name!='nt':self.assertEqual(primary.stat().st_mode&0o077,0)
            self.assertEqual(export_recovery_copy('super-secret-password-123',
                'backup-password-987654',recovery,primary),recovery)
            self.assertEqual(open_identity(load_vault(recovery),'backup-password-987654'),
                             (private,public))
            with self.assertRaises(FileExistsError):
                export_recovery_copy('super-secret-password-123',
                    'backup-password-987654',recovery,primary)
            change_password('super-secret-password-123','changed-password-12345',primary)
            with self.assertRaises(VaultError):
                open_identity(load_vault(primary),'super-secret-password-123')
            self.assertEqual(open_identity(load_vault(primary),'changed-password-12345'),
                             (private,public))

    def test_age_vault_creates_identity_without_plaintext_key_file(self):
        from secure_vault import create_identity,VaultError,unlock
        private=b'# age-keygen fixture\nAGE-SECRET-KEY-'+b'A'*24+b'\n'
        public='age1'+'q'*50
        def fake_keygen(argv,**kwargs):
            if argv==['age-keygen']:
                return mock.Mock(returncode=0,stdout=private)
            if argv==['age-keygen','-y']:
                self.assertEqual(kwargs['input'],private)
                return mock.Mock(returncode=0,stdout=(public+'\n').encode())
            raise AssertionError(argv)
        with tempfile.TemporaryDirectory() as directory:
            file=Path(directory)/'keys'/'default.agevault'
            with mock.patch('secure_vault.subprocess.run',side_effect=fake_keygen):
                self.assertEqual(create_identity('strong-passphrase-12345',file),
                                 (private,public))
            self.assertEqual(unlock('strong-passphrase-12345',file),(private,public))
            self.assertFalse((file.parent/'default.txt').exists())
            with self.assertRaises(VaultError):
                create_identity('strong-passphrase-12345',file)

    def test_encrypted_recovery_preserves_previous_vault_and_checks_recipient(self):
        from secure_vault import (seal_identity,_write_vault,unlock,
                                  recover_existing_vault,VaultError)
        with tempfile.TemporaryDirectory() as d:
            base=Path(d)
            target=base/'default.agevault'
            rescue=base/'rescue.agevault'
            secret=b'AGE-SECRET-KEY-'+b'A'*24+b'\n'
            pub='age1'+'q'*50
            _write_vault(target,seal_identity(secret,'old-vault-password-123',pub))
            _write_vault(rescue,seal_identity(secret,'recovery-password-456',pub))
            self.assertEqual(recover_existing_vault(
                rescue,'recovery-password-456','new-vault-password-789',target),(secret,pub))
            self.assertEqual(unlock('new-vault-password-789',target),(secret,pub))
            self.assertEqual(unlock('old-vault-password-123',
                             target.with_name(target.name+'.previous')),(secret,pub))
            with self.assertRaises(VaultError):
                recover_existing_vault(rescue,'recovery-password-456',
                                       'another-password-987',target)
            wrong=base/'wrong.agevault'
            _write_vault(wrong,seal_identity(secret,'other-vault-password-456',
                                              'age1'+'p'*50))
            with self.assertRaises(VaultError):
                recover_existing_vault(wrong,'other-vault-password-456',
                                       'new-password-987654',target)

    def test_restores_are_strictly_bound_to_original_plugin(self):
        from restore_ops import restore_provider,validate_plugin,RestoreError,restore_local
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory)
            gh=root/'repositories'/'a'/'b'/'git'/'backup.tar.gz.age'
            db=root/'dropbox'/'objects'/'ab'/'object.tar.gz.age'
            gh.parent.mkdir(parents=True);db.parent.mkdir(parents=True)
            gh.write_bytes(b'ciphertext');db.write_bytes(b'ciphertext')
            self.assertEqual(restore_provider(gh,root),'github')
            self.assertEqual(restore_provider(db,root),'dropbox')
            for file,wrong in ((gh,'dropbox'),(db,'github')):
                with self.assertRaises(RestoreError):
                    validate_plugin(file,root,wrong)
            old=root/'existing';old.mkdir()
            with self.assertRaises(RestoreError):
                restore_local(gh,root,'github',root/'identity',old)

    def test_https_update_uses_verified_embedded_certificates(self):
        import ssl
        from updater import _get_json,_verified_https_context
        ctx=_verified_https_context()
        self.assertTrue(ctx.check_hostname)
        self.assertEqual(ctx.verify_mode,ssl.CERT_REQUIRED)
        class Response:
            def __enter__(self):return self
            def __exit__(self,*a):return False
            def read(self,n):return b'{"tag_name":"early-release","assets":[]}'
        with mock.patch('updater.urllib.request.urlopen',return_value=Response()) as opened:
            self.assertEqual(_get_json(release_endpoint('early-release'))['tag_name'],
                             'early-release')
        assert opened.call_args.kwargs['context'].check_hostname
        self.assertEqual(opened.call_args.kwargs['context'].verify_mode,ssl.CERT_REQUIRED)

    def test_age_vault_legacy_migration_and_import_preserve_identity(self):
        from secure_vault import (migrate_legacy,unlock,export_recovery_copy,
                                  import_recovery_copy,VaultError)
        secret=b'# legacy age identity\nAGE-SECRET-KEY-'+b'A'*24+b'\n'
        recipient='age1'+'q'*50
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory)/'keys'
            root.mkdir(mode=0o700)
            plaintext=root/'default.txt'
            plaintext.write_bytes(secret)
            if os.name!='nt':plaintext.chmod(0o600)
            vault=root/'default.agevault'
            with mock.patch('secure_vault.subprocess.run',
                            return_value=mock.Mock(returncode=0,
                                stdout=(recipient+'\n').encode())):
                clear,public=migrate_legacy('strong-migration-password',vault)
            self.assertEqual((clear,public),(secret,recipient))
            self.assertFalse(plaintext.exists())
            self.assertEqual(unlock('strong-migration-password',vault),
                             (secret,recipient))
            recovery=Path(directory)/'saved.agevault'
            export_recovery_copy('strong-migration-password',
                                 'separate-backup-password',recovery,vault)
            with self.assertRaises(VaultError):
                import_recovery_copy(recovery,'separate-backup-password',
                                     'fresh-local-password',vault)
            vault.unlink()
            imported=import_recovery_copy(recovery,'separate-backup-password',
                                          'fresh-local-password',vault)
            self.assertEqual(imported,(secret,recipient))
            self.assertEqual(unlock('fresh-local-password',vault),(secret,recipient))

    def test_large_dropbox_restore_uses_bounded_upload_sessions(self):
        from restore_ops import restore_dropbox_new_file
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory)
            archive=root/'dropbox'/'objects'/'cc'/'object.tar.gz.age'
            archive.parent.mkdir(parents=True)
            archive.write_bytes(b'ciphertext')
            endpoints=[]
            def fake_extract(source,identity,destination):
                file=destination/'multi-backup'/'dropbox'/'payload'
                file.parent.mkdir(parents=True)
                with file.open('wb') as stream:stream.truncate(17*1024*1024)
                return destination
            def fake_upload(endpoint,token,argument,bytesdata,*,required='id'):
                self.assertEqual(token,'temporary-write-token-123')
                self.assertLessEqual(len(bytesdata),8*1024*1024)
                endpoints.append(endpoint)
                return {'session_id':'session-abc'} if endpoint.endswith('start') else (
                    {'id':'id:restored'} if endpoint.endswith('finish') else {})
            with mock.patch('restore_ops.extract_archive',side_effect=fake_extract), \
                 mock.patch('restore_ops._dropbox_upload',side_effect=fake_upload), \
                 mock.patch('restore_ops.DIRECT_UPLOAD_LIMIT',1024):
                result=restore_dropbox_new_file(
                    archive,root,root/'identity','/new/restore.bin',
                    'temporary-write-token-123')
            self.assertEqual(result['id'],'id:restored')
            self.assertEqual(endpoints,['upload_session/start',
                                        'upload_session/append_v2',
                                        'upload_session/finish'])

    def test_dropbox_keys_are_stable_and_revision_sensitive(self):
        a={'.tag':'file','id':'id:aaa','rev':'ab12'}
        self.assertEqual(object_key(a),object_key(a))
        self.assertNotEqual(object_key(a),object_key(dict(a,rev='ab13')))
        with self.assertRaises(ValueError):object_key({'id':'id:a'})

    def test_dropbox_content_hash_vectors(self):
        with tempfile.TemporaryDirectory() as tmp:
            source=Path(tmp)/'file'
            source.write_bytes(b'')
            self.assertEqual(dropbox_content_hash(source),hashlib.sha256(b'').hexdigest())
            first=b'A'*(4*1024*1024)
            source.write_bytes(first+b'B')
            expected=hashlib.sha256(hashlib.sha256(first).digest()+
                                    hashlib.sha256(b'B').digest()).hexdigest()
            self.assertEqual(dropbox_content_hash(source),expected)
            source.write_bytes(b'example')
            self.assertEqual(dropbox_content_hash(source),
                             'f0a7447cc7c8ab136c4c253e224377ac108af790d55cd9a9dd372bf2a7a3e737')

    def test_dropbox_corrupted_revision_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            source=Path(tmp)/'payload'
            source.write_bytes(b'example')
            item={'.tag':'file','id':'id:abc','rev':'rev1','size':7,
                  'content_hash':dropbox_content_hash(source)}
            meta={key:item[key] for key in ('id','rev','size','content_hash')}
            verify_downloaded_revision(source,item,meta)
            for bad in (dict(meta,rev='other'),dict(meta,id='id:other'),
                        dict(meta,size=6),dict(meta,content_hash='0'*64)):
                with self.assertRaises(RuntimeError):
                    verify_downloaded_revision(source,item,bad)
            source.write_bytes(b'EXAMPLE')
            with self.assertRaises(RuntimeError):
                verify_downloaded_revision(source,item,meta)
            source.write_bytes(b'short')
            with self.assertRaises(RuntimeError):
                verify_downloaded_revision(source,item,meta)

    def test_dropbox_corrupted_download_does_not_publish(self):
        class CorruptAPI:
            def list_entries(self,path):
                yield {'.tag':'file','id':'id:abc','rev':'rev1','size':7,
                       'content_hash':'0'*64,'name':'example'}
            def download(self,file_id,revision,dst):
                dst.write_bytes(b'example')
                return {'id':file_id,'rev':revision,'size':7}
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)/'backup'
            args=argparse.Namespace(cleanup_ci_artifacts=False,purge_obsolete_metadata=False,
                    max_copies_per_repo=5,recipient='age1test',output_dir=root,staging_dir=None,
                    dropbox_path='')
            with mock.patch('backends.dropbox_backend.shutil.which',return_value='/usr/bin/age'):
                with self.assertRaises(RuntimeError):
                    dropbox_run(args,api=CorruptAPI())
            self.assertFalse(list(root.rglob('*.age')))
            self.assertFalse(list(root.rglob('*.partial')))

    def test_dropbox_rejects_remote_purge_options(self):
        args=argparse.Namespace(cleanup_ci_artifacts=True,purge_obsolete_metadata=False,
                                max_copies_per_repo=5,recipient='age1test')
        with self.assertRaises(ValueError):dropbox_run(args)

    def test_dropbox_requires_public_recipient(self):
        args=argparse.Namespace(cleanup_ci_artifacts=False,purge_obsolete_metadata=False,
                                max_copies_per_repo=5,recipient=None)
        with self.assertRaises(ValueError):dropbox_run(args)

    def test_release_channel_endpoints(self):
        self.assertTrue(release_endpoint('stable').endswith('/latest'))
        self.assertTrue(release_endpoint('early-release').endswith('/tags/early-release'))
        with self.assertRaises(ValueError):release_endpoint('nightly')

    def test_native_asset_prefixes(self):
        self.assertEqual(detect_asset_prefix('Darwin','arm64'),'multi-backup-macos-arm64')
        self.assertEqual(detect_asset_prefix('Darwin','x86_64'),'multi-backup-macos-x86_64')
        self.assertEqual(detect_asset_prefix('Windows','amd64'),'multi-backup-windows11-x64')
        self.assertEqual(detect_asset_prefix('Linux','x86_64','rocky','9.4'),'multi-backup-rocky-el9-')
        self.assertEqual(detect_asset_prefix('Linux','x86_64','almalinux','10'),'multi-backup-alma-el10-')
        with self.assertRaises(RuntimeError):detect_asset_prefix('Linux','x86_64','ubuntu','24.04')

    def test_package_filter_does_not_pick_unrelated_architecture(self):
        assets=[{'name':'multi-backup-macos-x86_64.dmg'},
                {'name':'multi-backup-macos-arm64.dmg'}]
        self.assertEqual(select_asset({'assets':assets},'Darwin','arm64')['name'],assets[1]['name'])

    def test_unverified_update_cannot_be_downloaded(self):
        info={'asset':{'name':'multi-backup-windows11-x64.exe','browser_download_url':'https://github.com/x/y'}}
        with self.assertRaises(RuntimeError):verified_asset_from_release(info)
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(ValueError):download_asset(info['asset'],tmp,'')
            with self.assertRaises(ValueError):download_asset(dict(info['asset'],browser_download_url='http://evil.example/file'),tmp,'a'*64)

    def test_security_workflow_enforces_correctness_checks_without_legacy_layout_gate(self):
        text=(Path(__file__).resolve().parents[1]/'.github/workflows/ci.yml').read_text('utf-8')
        self.assertIn('ruff check --select E4,E9,F63,F7,F82 --extend-select E722 .',text)
        self.assertIn('bandit -q -r .',text)
        self.assertIn('python -m pip_audit -r requirements.txt',text)

    def test_security_audit_dependency_policy_covers_all_native_builds(self):
        """Pillow <13 has 42 upstream advisories; never ship a vulnerable pinned binary."""
        root = Path(__file__).resolve().parents[1]
        requirements = (root/'requirements.txt').read_text('utf-8')
        documentation_requirements = (root/'requirements-docs.txt').read_text('utf-8')
        native = (root/'.github/workflows/build-native.yml').read_text('utf-8')
        security = (root/'.github/workflows/ci.yml').read_text('utf-8')
        self.assertIn('Pillow>=13.0.0,<14', requirements)
        self.assertIn('certifi>=', requirements)
        self.assertIn('cryptography>=', requirements)
        self.assertIn('Pillow>=13.0.0,<14', documentation_requirements)
        self.assertEqual(native.count(' -r requirements.txt'),3)
        self.assertIn('Capture current GUI and generate bilingual publications',native)
        self.assertIn('python -m pip install -r requirements.txt', (root/'scripts/build-macos-app.sh').read_text('utf-8'))
        self.assertNotIn('Pillow>=10', native)
        self.assertNotIn('Pillow>=10', requirements)
        self.assertIn('python -m pip_audit -r requirements.txt', security)

    def test_single_production_gate_and_release_dependency(self):
        root=Path(__file__).resolve().parents[1]
        ci=(root/'.github/workflows/ci.yml').read_text('utf-8')
        native=(root/'.github/workflows/build-native.yml').read_text('utf-8')
        # Pure standard-library test: the full YAML parse runs later in the
        # security gate after PyYAML is installed, not in each Python matrix.
        self.assertIn('  production-gate:',ci)
        self.assertIn('  native-release:',ci)
        self.assertIn('    needs: [production-gate]',ci)
        self.assertIn('  publications-smoke:',ci)
        # Bind direct prerequisites to the actual publication jobs, not
        # an order-sensitive string anywhere in the workflow. Preserve every
        # required gate, including the subsequently added virtual tape lab.
        import re
        def direct_needs(job):
            block=re.search(r'(?m)^  '+re.escape(job)+r':\n((?:    .*\n|\n)*)',ci)
            self.assertIsNotNone(block,job)
            line=re.search(r'(?m)^    needs: \[([^\]]+)\]',block.group(1))
            self.assertIsNotNone(line,job)
            return {name.strip() for name in line.group(1).split(',')}
        required={'production-gate','virtual-tape-acceptance','s3-vault-minio-real',
                  'publications-smoke','rust-server-validation','kubernetes-real-cluster',
                  'rust-desktop-smoke','rust-macos-native-preview','rust-windows-native-preview',
                  'rust-linux-rpm-native-preview','rust-linux-debian-native-preview'}
        self.assertTrue(required <= direct_needs('publish-container'))
        self.assertTrue(required | {'rust-agent-macos','rust-agent-windows',
                                    'rust-agent-debian','rust-agent-rpm'} <= direct_needs('native-release'))
        self.assertIn('  kubernetes-real-cluster:',ci)
        self.assertIn('kind create cluster --name multi-backup-ci',ci)
        self.assertIn('bash tests/kubernetes/test-kind-cluster.sh',ci)
        self.assertIn('  rust-linux-debian-native-preview:',ci)
        self.assertIn('package-rust-debian-preview.sh',ci)
        self.assertIn('linux-deb',native)
        self.assertIn("-name '*.deb'",native)
        self.assertIn('ENABLE_STABLE_RUST',ci)
        self.assertIn('MAC_UNSIGNED_SMOKE',ci)
        self.assertIn('macos-${{ matrix.arch }}-preview',ci)
        self.assertNotIn('TEST-ONLY-macos-',ci)
        self.assertIn('package-macos-test-dmg.sh',ci)
        self.assertIn('    uses: ./.github/workflows/build-rust-release.yml',ci)
        self.assertIn('on:\n  workflow_call:',native)
        self.assertNotIn('on:\n  push:',native)
        for step in ('pip_audit -r requirements.txt','pip_audit -r requirements-docs.txt',
                     'ruff check','bandit','unittest discover'):
            self.assertIn(step,ci)

    def test_mac_disk_image_has_drag_to_applications_link_and_nothing_unsigned(self):
        root=Path(__file__).resolve().parents[1]
        build=(root/'scripts/build-macos-app.sh').read_text('utf-8')
        notarize=(root/'scripts/notarize-macos.sh').read_text('utf-8')
        verify=(root/'scripts/verify-macos-dmg.sh').read_text('utf-8')
        workflow=(root/'.github/workflows/build-native.yml').read_text('utf-8')
        self.assertIn('--windowed --onedir',build)
        self.assertIn('--osx-bundle-identifier',build)
        self.assertIn('Contents/MacOS/multi-backup',build)
        self.assertIn('Contents/Resources/bin',build)
        self.assertIn('MAC_UNSIGNED_SMOKE',build)
        self.assertIn('SIGN_ARGS',build)
        self.assertIn('packaging/macos/biometric.swift',build)
        self.assertIn('multi-backup-biometric',build)
        packager=(root/'scripts/package-macos-test-dmg.sh').read_text('utf-8')
        self.assertIn('Signature=adhoc',packager)
        self.assertIn("grep -qi 'Resource busy'",packager)
        self.assertIn('sleep "$((attempt * 3))"',packager)
        self.assertIn('Resource busy',notarize)
        self.assertIn('ln -s /Applications',packager)
        self.assertIn('ln -s /Applications',notarize)
        self.assertIn('readlink "$MOUNT/Applications"',verify)
        self.assertIn('hdiutil attach',packager)
        self.assertIn('ditto "$MOUNT/Multi Backup.app"',packager)
        self.assertIn('checksums-macos-',packager)
        self.assertIn('codesign --verify --deep --strict',build)
        self.assertIn('notarytool submit',notarize)
        self.assertIn('stapler staple "$APP"',notarize)
        self.assertIn('stapler staple "$DMG"',notarize)
        self.assertIn('ditto "$APP" "$TMP/dmg-root/Multi Backup.app"',notarize)
        self.assertNotIn('cp dist/multi-backup-cli dmg-root',workflow)
        self.assertIn('hdiutil attach',verify)
        self.assertIn('Applications -> /Applications',verify)
        self.assertIn('spctl --assess',verify)
        self.assertIn('"$APP/Contents/MacOS/Multi Backup" --self-test',verify)
        self.assertIn('APPLE_SIGN_P12_B64',workflow)

    def test_gui_bundle_entrypoint_has_explicit_self_test(self):
        content=(Path(__file__).resolve().parents[1]/'gui_launcher.py').read_text('utf-8')
        self.assertIn('def bundle_self_test',content)
        self.assertIn("'--self-test'",content)
        self.assertIn("def gui_smoke()",content)
        self.assertIn("'--gui-smoke'",content)
        pkg=(Path(__file__).resolve().parents[1]/'scripts/package-macos-test-dmg.sh').read_text('utf-8')
        self.assertIn(' --gui-smoke',pkg)

    def test_ci_workflow_uses_installable_windows_encryption_package(self):
        workflow=(Path(__file__).resolve().parents[1]/'.github/workflows/build-native.yml').read_text('utf-8')
        self.assertIn('choco install age.portable', workflow)
        self.assertNotIn('choco install age -y', workflow)
        self.assertIn('age.exe --version', workflow)

    def test_inno_setup_resolves_files_from_repository_root(self):
        root = Path(__file__).resolve().parents[1]
        text = (root/'packaging/windows/installer.iss').read_text('utf-8')
        self.assertIn('SourceDir=..\\..', text)
        self.assertIn('LicenseFile=LICENSE', text)
        self.assertIn('SetupIconFile=assets\\multi-backup.ico', text)
        self.assertIn('OutputDir=installers', text)
        self.assertIn('Source: "dist\\multi-backup.exe"', text)
        self.assertIn('Source: "dist\\MultiBackupGUI.exe"', text)

    def test_native_build_uses_real_age_binary_and_supported_rocky_images(self):
        workflow = (Path(__file__).resolve().parents[1]/'.github/workflows/build-native.yml').read_text('utf-8')
        self.assertIn("Join-Path $chocoRoot 'lib\\age.portable\\tools'", workflow)
        self.assertIn('Copy-Item -LiteralPath $real.FullName', workflow)
        self.assertIn('& dist/bin/age-keygen.exe --version', workflow)
        for release in (8,9,10):
            self.assertIn(f"image: 'rockylinux/rockylinux:{release}'", workflow)
            self.assertNotIn(f"image: 'rockylinux:{release}'", workflow)

    def test_dropbox_rejects_non_allowlisted_api_endpoints(self):
        from backends.dropbox_backend import DropboxAPI
        api=DropboxAPI('some-long-enough-token')
        for endpoint in ('file:///etc/passwd', 'https://evil.example/2/files/download'):
            with self.assertRaises(ValueError):
                api._request(endpoint, {})

    def test_age_key_path_sanitized(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(private_key_path('alpha',Path(tmp)).name,'alpha.txt')
            with self.assertRaises(ValueError):private_key_path('../danger',Path(tmp))

    def test_settings_file_not_world_readable(self):
        if os.name=='nt':self.skipTest('POSIX permissions test')
        with tempfile.TemporaryDirectory() as tmp:
            path=Path(tmp)/'cfg'/'settings.json'
            save_settings(load_settings(path),path)
            self.assertEqual(path.stat().st_mode&0o077,0)
            self.assertEqual(path.parent.stat().st_mode&0o077,0)

if __name__=='__main__':unittest.main()
