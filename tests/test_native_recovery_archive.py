import runpy
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path

helper = runpy.run_path(str(Path(__file__).parents[1] / 'scripts/ci/native-recovery-archive.py'))


class Recovery(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_roundtrip(self):
        p = self.root / 'proof'
        p.mkdir()
        (p / 'data').write_bytes(b'test')
        target = self.root / 'native.tar'
        helper['pack'](p, target)
        with tarfile.open(target) as t:
            self.assertEqual(t.getnames(), ['data'])
            self.assertEqual(t.extractfile('data').read(), b'test')
        (p / 'link').symlink_to('data')
        with self.assertRaises(ValueError):
            helper['pack'](p, self.root / 'bad.tar')

    def test_git_subset(self):
        for i, member in enumerate(('HEAD', '../bad', 'objects/../../bad')):
            path = self.root / f'proof{i}.zip'
            with zipfile.ZipFile(path, 'w') as archive:
                archive.writestr('repos/demo/proof.git/' + member, b'test')
                archive.writestr('repos/demo/proof.git/hooks/pre-commit', b'ignored')
                archive.writestr('gitea-db.sql', b'ignored')
            out = self.root / str(i)
            if i:
                with self.assertRaises(ValueError):
                    helper['git_fixture'](path, out)
            else:
                helper['git_fixture'](path, out)
                self.assertEqual(list(out.iterdir()), [out / 'HEAD'])
