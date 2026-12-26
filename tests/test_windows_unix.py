import importlib.util
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('driver', ROOT / 'scripts/ci/windows-unix-driver.py')
driver = importlib.util.module_from_spec(spec)
spec.loader.exec_module(driver)


class WindowsUnix(unittest.TestCase):
    def test_exact_windows_cases(self):
        matrix = (ROOT / 'rust-server/src/agent_https_acceptance.rs').read_text()
        names = set(re.findall(r'\("([a-z_]+)",&\[\d', matrix))
        self.assertEqual(len(names), 34)
        self.assertEqual(driver.CASES - driver.LOCAL, names - {'check_local_mode', 'check_local_symlink'})
        self.assertEqual(len(driver.COMPARE - driver.LOCAL), 19)
        self.assertTrue(driver.MATCH < driver.COMPARE)

    def test_windows_acl_and_second_name_refused_without_signing(self):
        self.assertEqual(len(driver.CASES), 34)
        self.assertEqual(driver.LOCAL, {"check_local_acl", "check_local_link"})
        for case in driver.COMPARE:
            current = 7 if case in driver.LOCAL else 8
            match = case in driver.MATCH
            driver.check_comparison(case, 7, current, match, b"")
            with self.assertRaises(RuntimeError):
                driver.check_comparison(case, 7, 15-current, match, b"")
            with self.assertRaises(RuntimeError):
                driver.check_comparison(case, 7, current, not match, b"")
            if not match:
                with self.assertRaises(RuntimeError):
                    driver.check_comparison(case, 7, current, False, b"disclosure")

    def test_validate_exchange_rejects_path_and_port_substitutions(self):
        valid = dict(case="lost", agent="agent" + "0"*32, backup="e"*64, port=49152)
        self.assertEqual(driver.validate_request('lost-upload', valid), 'upload')
        self.assertEqual(driver.validate_request('lost-compare', valid), 'compare')
        for change in (dict(backup='../bad'), dict(agent='a/b'), dict(case='other'),
                       dict(port=0), dict(port=True), dict(port=65536)):
            with self.assertRaises(RuntimeError):
                driver.validate_request('lost-upload', dict(valid, **change))
        with self.assertRaises(RuntimeError):
            driver.validate_request('push-compare', dict(valid, case='push'))
