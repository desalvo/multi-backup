#!/usr/bin/env python3
"""Verify and atomically switch local Early repository snapshots. Never install packages."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import stat
import subprocess
import tarfile
import tempfile
import time

URL = "https://github.com/desalvo/multi-backup/releases/download/early-release/"
ROOT = Path("/var/lib/multi-backup-early")
TARGETS = {"rocky-el" + x for x in "89"} | {"alma-el" + x for x in "89"} | {
    "rocky-el10", "alma-el10", "ubuntu-24.04-amd64",
    "debian-12-amd64", "debian-12-arm64", "debian-13-amd64", "debian-13-arm64"}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def machine():
    data = {}
    for line in Path("/etc/os-release").read_text().splitlines():
        if "=" in line:
            k, val = line.split("=", 1)
            data[k] = val.strip('"')
    cpu = {"x86_64": "amd64", "aarch64": "arm64"}[platform.machine()]
    system, version = data["ID"], data["VERSION_ID"]
    if system in ("rocky", "almalinux"):
        require(cpu == "amd64", "EL requires x86-64")
        return ("alma" if system == "almalinux" else "rocky") + "-el" + version.split(".")[0]
    return system + "-" + version + "-" + cpu


def download(directory, name, limit):
    require(re.fullmatch("[a-zA-Z0-9._-]+", name), "Bad filename")
    dst = directory / name
    subprocess.run(["curl", "-q", "--proto", "=https", "--proto-redir", "=https",
                    "-fsSL", "--max-time", "600", "--max-filesize", str(limit),
                    "-o", str(dst), URL + name], check=True)
    require(0 < dst.stat().st_size <= limit, "Bad length")
    return dst


def selection(home, target, previous=False):
    legacy = home / "MB-Early.json"
    current = home / "MB-Early-RC3.json"
    if previous and (home / "repo").is_dir() and legacy.is_file() and not current.exists():
        return legacy, home / ("MB-RC2-r649-" + target + ".tar.gz"), 649, "0.1.0-rc.2"
    return current, home / ("MB-RC3-r653-" + target + ".tar.gz"), 653, "0.1.0-rc.3"


def verify(home, bundle, fingerprint, target, floor=0):
    key = home / "MB-Early.gpg"
    listing = subprocess.check_output(["gpg", "--batch", "--homedir", str(home),
                                       "--with-colons", "--show-keys", str(key)]).decode()
    rows = listing.splitlines()
    require(sum(s.startswith("pub:") for s in rows) == 1 and
            next(s for s in rows if s.startswith("fpr:")).split(":")[9] == fingerprint, "Key changed")
    # Export only the independently pinned primary and certified subkeys.
    with tempfile.TemporaryDirectory() as isolated:
        args = ["gpg", "--no-options", "--batch", "--homedir", isolated,
                "--no-default-keyring", "--keyring", str(key)]
        pinned = subprocess.check_output(args + ["--export", fingerprint])
        require(0 < len(pinned) < 1048576, "Invalid public key")
        if not floor and (home / "repo").exists():
            require(pinned == key.read_bytes(), "Changed local keyring")
        else:
            key.write_bytes(pinned)
    path, expected, build, candidate = selection(home, target, not floor)
    subprocess.run(["gpgv", "--keyring", str(key), str(path)+".asc", str(path)], check=True)
    index = json.loads(path.read_bytes())
    require(index["build"] == build and index["candidate"] == candidate
            and index["expires"] <= 1799193600 and index["channel"] == "early-release" and index["production"] is False
            and re.fullmatch("[a-f0-9]{40}", index["source"])
            and type(index["sequence"]) is int and index["sequence"] > floor
            and index["issued"] <= time.time() < index["expires"] <= index["issued"]+7*86400,
            "Expired, replayed or foreign index")
    name = expected.name
    require(target in TARGETS and bundle.name == name and
            hashlib.sha256(bundle.read_bytes()).hexdigest() == index["sha256"][name], "Wrong repository")
    return index["sequence"]


def extract(bundle, directory):
    # No symlinks, parent traversal, device nodes, modes, owners or tar.extractall.
    remaining = 1024**3
    with tarfile.open(str(bundle), "r:gz") as archive:
        for i, member in enumerate(archive):
            name = member.name[2:] if member.name.startswith("./") else member.name
            require(i < 200, "Too many entries")
            if member.isdir() and name in (".", "", "repodata"):
                continue
            remaining -= member.size
            require(remaining >= 0 and member.isfile() and
                    re.fullmatch(r"(repodata/)?[a-zA-Z0-9][a-zA-Z0-9+~._-]*", name), "Unsafe entry")
            dest = directory / name
            dest.parent.mkdir(exist_ok=True, mode=0o755)
            with archive.extractfile(member) as src, dest.open("xb") as out:
                shutil.copyfileobj(src, out)
            dest.chmod(0o644)


def atomic_text(path, value):
    with tempfile.NamedTemporaryFile(dir=str(path.parent), mode="w", delete=False) as tmp:
        tmp.write(value)
        tmp.flush()
        os.fchmod(tmp.fileno(), 0o644)
        os.fsync(tmp.fileno())
    os.replace(tmp.name, str(path))


def point(slot, revision):
    require(re.fullmatch("[1-9][0-9]*", revision) and (ROOT / revision).is_dir(), "Bad snapshot")
    temp = ROOT / (slot + ".new")
    if temp.is_symlink():
        temp.unlink()  # A previous process stopped before the atomic rename.
    os.symlink(revision, str(temp))
    os.replace(str(temp), str(ROOT / slot))


def activate(fingerprint, target, rollback):
    current = os.readlink(str(ROOT/"current")) if (ROOT/"current").is_symlink() else None
    if rollback:
        require(not (ROOT / "pending").exists(), "Resume interrupted activation first")
        old = os.readlink(str(ROOT/"previous"))
        snapshot = ROOT / old
        # Explicit rollback within the original signed validity period only.
        require(current and int(old) < int(current), "No previous revision")
        require(verify(snapshot, selection(snapshot, target, True)[1], fingerprint, target) == int(old), "Wrong previous revision")
        point("current", old)
        print("Previous package repository selected. Installed packages unchanged.")
        return
    floor = int((ROOT/"floor").read_text()) if (ROOT/"floor").exists() else 0
    pending = ROOT / "pending"
    if pending.exists():
        # An interrupted activation may finish from its signed local archive.
        # Never lower the replay floor. Only the root-controlled marker may resume.
        revision = pending.read_text()
        require(re.fullmatch("[1-9][0-9]*", revision) and int(revision) >= floor, "Bad pending revision")
        snapshot = ROOT / revision
        archive = selection(snapshot, target, True)[1]
        require(verify(snapshot, archive, fingerprint, target) == int(revision), "Wrong pending index")
        finish(current, revision, target)
        return
    with tempfile.TemporaryDirectory(dir=str(ROOT)) as temp:
        stage = Path(temp)
        for name in ("MB-Early.gpg", "MB-Early-RC3.json", "MB-Early-RC3.json.asc"):
            download(stage, name, 1048576)
        name = "MB-RC3-r653-" + target + ".tar.gz"
        archive = download(stage, name, 512*1024*1024)
        number = verify(stage, archive, fingerprint, target, floor)
        repo = stage / "repo"
        repo.mkdir(mode=0o755)
        extract(archive, repo)
        rpm = "-el" in target
        key = stage / "MB-Early.gpg"
        key.chmod(0o644)
        if rpm:
            meta = repo / "repodata/repomd.xml"
            check_args = [str(meta)+".asc", str(meta)]
        else:
            check_args = [str(repo / "InRelease")]
        subprocess.run(["gpgv", "--keyring", str(key)] + check_args, check=True)
        if rpm:
            with (stage / "MB-Early.asc").open("xb") as asc:
                subprocess.run(["gpg", "--batch", "--homedir", str(stage), "--no-default-keyring",
                                "--keyring", str(key), "--armor", "--export", fingerprint], stdout=asc, check=True)
        for f in (key, stage / "MB-Early.asc"):
            if f.exists():
                f.chmod(0o644)
        stage.chmod(0o755)
        dest = ROOT / str(number)
        if dest.exists():
            # Crash after staging but before recording pending. Preserve the orphan.
            require(current != str(number) and not dest.is_symlink() and dest.is_dir(), "Bad staged revision")
            quarantine = Path(tempfile.mkdtemp(dir=str(ROOT)))
            os.rename(str(dest), str(quarantine / "interrupted"))
        os.rename(str(stage), str(dest))
    atomic_text(pending, str(number))
    finish(current, str(number), target)


def finish(current, revision, target):
    if current and current != revision:
        point("previous", current)
    atomic_text(ROOT/"floor", revision)
    point("current", revision)
    if "-el" in target:
        atomic_text(Path("/etc/yum.repos.d/multi-backup-early.repo"),
                    "[multi-backup-early]\nname=Multi Backup Early\nbaseurl=file:///var/lib/multi-backup-early/current/repo\n"
                    "enabled=1\ngpgcheck=1\nrepo_gpgcheck=1\nmetadata_expire=0\n"
                    "gpgkey=file:///var/lib/multi-backup-early/current/MB-Early.asc\n")
    else:
        atomic_text(Path("/etc/apt/sources.list.d/multi-backup-early.list"),
                    "deb [signed-by=/var/lib/multi-backup-early/current/MB-Early.gpg] file:/var/lib/multi-backup-early/current/repo ./\n")
    (ROOT / "pending").unlink()
    print("Selected", target, revision, "No package installed.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fingerprint")
    parser.add_argument("--rollback", action="store_true")
    args = parser.parse_args()
    require(os.geteuid() == 0 and args.fingerprint == "A19A20A4D28CC6F9C96539A8DA90E8EE7BA74433", "Root and independent GPG fingerprint required")
    target = machine()
    require(target in TARGETS, "Unsupported distribution")
    os.umask(0o022)
    ROOT.mkdir(mode=0o755, exist_ok=True)
    info = ROOT.lstat()
    require(stat.S_ISDIR(info.st_mode) and info.st_uid == 0 and not info.st_mode & 0o022, "Untrusted root")
    with (ROOT/"lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        activate(args.fingerprint, target, args.rollback)


if __name__ == "__main__":
    main()
