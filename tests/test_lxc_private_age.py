"""Contracts for the two disposable appliances. Successful build jobs supply live evidence."""
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


def script(name):
    return (ROOT / 'deploy/lxc' / (name + '.sh')).read_text()


class PrivateAgeAppliance(unittest.TestCase):
    def test_build_verifies_package_before_chroot(self):
        flow = (ROOT / '.github/workflows/lxc-templates-r221.yml').read_text()
        self.assertLess(flow.index('build-age-helper-deb-candidate.py'), flow.index('bash deploy/lxc/build-template.sh'))
        for term in ('sigsum-verify@v0.13.1', '--proof', '--verifier', 'for suite in bookworm trixie'):
            self.assertIn(term, flow)
        build = script('build-template')
        self.assertLess(build.index('dpkg -i /tmp/private-age.deb'), build.index('dpkg-query -W'))
        self.assertIn('test "$(dpkg-deb -f "$bins/private-age.deb" Version)" = \'1.4.0~candidate2\'', build)
        self.assertNotIn(' /usr/bin/age-keygen', build)

    def test_setup_uses_explicit_private_reader(self):
        setup = script('setup-server')
        self.assertIn('export MULTI_BACKUP_AGE_MODE=private-linux', setup)
        self.assertIn(r'MULTI_BACKUP_AGE_MODE=private-linux\nMULTI_BACKUP_LOCAL_RECOVERY_REGISTRY=', setup)
        self.assertLess(setup.index('sha256sum --status --strict'), setup.index('"$keygen" --version'))
        self.assertIn('if [[ "$storage_mode" == new ]]; then [[ "$recipient" == age1pq1* ]]', setup)
        self.assertNotIn('$(age-keygen', setup)
        self.assertNotIn('runuser -u multi-backup -- /usr/bin/multi-backup-native', setup)

    def test_extracted_image_checks_legacy_hybrid_and_no_fallback(self):
        for name in ('test-template', 'test-https', 'test-recovery'):
            self.assertIn('MULTI_BACKUP_AGE_MODE=private-linux', script(name))
        test = script('test-template')
        self.assertIn('/usr/bin/age -r "$old_recipient"', test)
        self.assertIn('"$age_base/bin/age" -d', test)
        self.assertIn('[[ "$recipient" == age1pq1* ]]', test)
        recovery = script('test-recovery')
        self.assertLess(recovery.index('mv "$proof" "$proof.held"'), recovery.index('Missing proof accepted'))
        self.assertLess(recovery.index('mv "$proof.held" "$proof"'), recovery.index('native storage restore'))
