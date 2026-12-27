"""Pack only regular lab files. Materialize only the fixture's bare Git repository."""
import stat
import sys
import tarfile
import zipfile
from pathlib import Path

LIMIT = 8 * 1024 * 1024


def check(name):
    if any(c in name for c in ('\\', ':')) or any(
        item in ('', '.', '..') for item in name.split('/')
    ) or not name.isprintable():
        raise ValueError('Unsafe archive path')


def pack(source, target):
    total = 0
    with tarfile.open(target, 'x', format=tarfile.USTAR_FORMAT) as archive:
        for path in sorted(source.rglob('*')):
            name = path.relative_to(source).as_posix()
            check(name)
            if path.is_symlink() or not (path.is_dir() or path.is_file()):
                raise ValueError("Special file")
            if path.is_file():
                total += path.stat().st_size
                if total > LIMIT or len(archive.members) >= 4096:
                    raise ValueError("Oversize")
                info = tarfile.TarInfo(name)
                info.size = path.stat().st_size
                with path.open('rb') as stream:
                    archive.addfile(info, stream)
    if total == 0 or target.stat().st_size > LIMIT:
        raise ValueError("Empty or oversize snapshot")


def git_fixture(source, target):
    prefix = 'repos/demo/proof.git/'
    total = 0
    target.mkdir(mode=0o700)
    with zipfile.ZipFile(source) as archive:
        for entry in archive.infolist():
            if not entry.filename.startswith(prefix) or entry.is_dir():
                continue
            name = entry.filename[len(prefix):]
            check(name)
            total += entry.file_size
            if total > LIMIT or stat.S_IFMT(entry.external_attr >> 16) not in (0, stat.S_IFREG):
                raise ValueError("Unsupported Git member")
            if name in ('HEAD', 'packed-refs') or name.startswith(('refs/heads/', 'objects/')):
                dest = target / name
                dest.parent.mkdir(parents=True, exist_ok=True)
                with dest.open('xb') as output:
                    output.write(archive.read(entry))
    if not (target / 'HEAD').is_file():
        raise ValueError('No fixture repository')
    # A bare clone can store every head in packed-refs. Empty directories
    # are absent from this allowlisted extraction but required by Git.
    if (target / 'packed-refs').is_file():
        (target / 'refs/heads').mkdir(parents=True, exist_ok=True)


if __name__ == '__main__':
    {'pack': pack, 'git': git_fixture}[sys.argv[1]](*map(Path, sys.argv[2:]))
