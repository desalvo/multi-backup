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

    def test_packed_only_heads_survive_native_git_readback(self):
        import subprocess
        source = self.root / 'work'
        def git(*args):
            return subprocess.check_output(['git', '-c', 'user.email=ci@example.invalid',
                                            '-c', 'user.name=CI', '-c', 'commit.gpgsign=false',
                                            *args], cwd=self.root)
        git('init', '-q', '-b', 'main', 'work')
        (source / 'marker').write_text('retained')
        git('-C', 'work', 'add', 'marker')
        git('-C', 'work', 'commit', '-qm', 'Fixture')
        git('clone', '--quiet', '--bare', 'work', 'bare')
        git('--git-dir=bare', 'pack-refs', '--all')
        path = self.root / 'native.zip'
        with zipfile.ZipFile(path, 'w') as archive:
            for file in (self.root / 'bare').rglob('*'):
                if file.is_file():
                    archive.write(file, 'repos/demo/proof.git/' + file.relative_to(self.root/'bare').as_posix())
        helper['git_fixture'](path, self.root/'readback')
        git('--git-dir=readback', 'fsck', '--full')
        self.assertEqual(git('--git-dir=readback', 'show', 'HEAD:marker'), b'retained')
