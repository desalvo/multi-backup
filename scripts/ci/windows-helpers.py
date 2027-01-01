"""Pin Windows trial helpers before execution. Never use runner-installed tools."""
import argparse
import hashlib
import io
from pathlib import Path
import stat
import subprocess
import tempfile
import zipfile


# Official upstream release archives. Only the listed regular files are copied.
ARCHIVES = {
    "age": {
        "asset": "FiloSottile/age/releases/download/v1.4.0/age-v1.4.0-windows-amd64.zip",
        "id": 817765409, "bytes": 20272849,
        "sha256": "127128b0b996b289f83515cf623665c720260cbfbb3546fbf5954e5f50b7b45f",
        "members": ["age/age.exe", "age/age-keygen.exe"],
    },
    "gh": {
        "asset": "cli/cli/releases/download/v2.107.0/gh_2.107.0_windows_amd64.zip",
        "id": 862567091, "bytes": 15381716,
        "sha256": "c3614688f33174151507c695fecdcf6cb66455106a6c6bcd765d6b1ef71c2135",
        "members": ["bin/gh.exe"],
    },
}
# Git LFS is separately extracted by the existing pinned PowerShell step.
PROGRAMS = {
    "age.exe": (7209984, "9524968f96e3295ff5366c722aa60270e6833f3e4f6886660558fba34fc377a7"),
    "age-keygen.exe": (4366336, "79a2c0a7be8146525a883ce1e2614289f158bc33607e4d5d7f9b4cad6056ef43"),
    "gh.exe": (42402104, "76f889ffbbae5ea459b92e11208bcf1d88a60f915655b5c39100e4033d900cf3"),
    "git-lfs.exe": (13727008, "7b38b496056a452ef1ce7df3e3b5f18ef5e252c943f754cf22bfddb59ca4db1c"),
}


def check(data, size, digest):
    if len(data) != size or hashlib.sha256(data).hexdigest() != digest:
        raise ValueError("Unexpected Windows component identity")


def unpack(data, pin):
    check(data, pin["bytes"], pin["sha256"])
    selected = {}
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        for path in pin["members"]:
            name = path.split("/")[-1]
            candidates = [m for m in archive.infolist() if m.orig_filename.casefold() == path.casefold()]
            if len(candidates) != 1 or candidates[0].orig_filename != path:
                raise ValueError("Missing or ambiguous pinned program")
            item = candidates[0]
            size, digest = PROGRAMS[name]
            if (item.file_size != size or item.flag_bits & 1 or
                    stat.S_IFMT(item.external_attr >> 16) not in (0, stat.S_IFREG)):
                raise ValueError("Unsupported Windows archive member")
            with archive.open(item) as src:
                contents = src.read(size + 1)
            check(contents, size, digest)
            selected[name] = contents
    return selected


def regular(path):
    item = path.lstat()
    if getattr(item, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT:
        raise ValueError("Windows reparse point")
    return item


def stage(folder, agent=False):
    if not stat.S_ISDIR(regular(folder).st_mode):
        raise ValueError("Missing Windows build directory")
    programs = {}
    with tempfile.TemporaryDirectory() as work:
        for key, pin in ARCHIVES.items():
            if agent and key != "age":
                continue
            dest = Path(work) / (key + ".zip")
            subprocess.run(["curl.exe", "--disable", "--fail", "--silent", "--show-error", "--location",
                            "--proto", "=https", "--proto-redir", "=https", "--max-time", "120",
                            "--retry", "2", "--max-filesize", str(pin["bytes"]), "--output", str(dest),
                            "https://github.com/" + pin["asset"]], timeout=390, check=True)
            meta = regular(dest)
            if not stat.S_ISREG(meta.st_mode) or meta.st_size != pin["bytes"]:
                raise ValueError("Unexpected release archive size")
            programs.update(unpack(dest.read_bytes(), pin))
    expected = {"age.exe", "age-keygen.exe"} if agent else PROGRAMS.keys() - {"git-lfs.exe"}
    if set(programs) != expected:
        raise ValueError("Incomplete Windows helpers")
    for name, content in programs.items():
        with (folder / name).open("xb") as out:
            out.write(content)


def verify(folder):
    if not stat.S_ISDIR(regular(folder).st_mode):
        raise ValueError("Expected Windows helper directory")
    for name, (size, digest) in PROGRAMS.items():
        path = folder / name
        info = regular(path)
        if not stat.S_ISREG(info.st_mode) or info.st_size != size or info.st_nlink != 1:
            raise ValueError("Expected a single regular Windows helper")
        check(path.read_bytes(), size, digest)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=("stage", "verify", "agent"))
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    if args.operation == "verify":
        verify(args.folder)
    else:
        stage(args.folder, agent=args.operation == "agent")
