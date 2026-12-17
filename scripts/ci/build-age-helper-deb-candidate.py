#!/usr/bin/env python3
"""Verify the exact upstream archive and Sigsum proof, then build a private Debian candidate.

No network, package install, runtime search path change, or release signing here.
The caller supplies the pinned Sigsum verifier built on a trusted CI runner.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("age_stage", ROOT / "scripts/ci/stage-age-hybrid-test.py")
STAGE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(STAGE)
VERSION = "1.4.0"
PKG_VERSION = VERSION + "~candidate2"
PKG_NAME = "multi-backup-age-helper"
PRIVATE_ROOT = Path("usr/lib/multi-backup/age") / VERSION
PRIVATE = PRIVATE_ROOT / "bin"
RECEIPT = PRIVATE_ROOT / "provenance.json"
DOC = Path("usr/share/doc") / PKG_NAME
ASSETS = ROOT / "packaging/linux/age-helper"
UPSTREAM_COMMIT = "27282b6f4feedd127d810e21e119d1ca61fcbadb"
POLICY = "sigsum-generic-2025-1"
VERIFIER_MODULE = "sigsum.org/sigsum-go"
VERIFIER_VERSION = "v0.13.1"
PROOFS = {
    "amd64": (1996, "ceca6514c1e74e3e17de97e17736b0b1cfc59deab9a11bb9ac12ef4b2477f865"),
    "arm64": (1921, "a44288eeefa0fa2a03dcd2bab72ad44224964c9511aabbe02c56f64fce43df2e"),
}


def copy_pinned(src, dst, size, digest):
    # Linux-only; refuse symlinks, pipes, devices and growth while copying.
    fd = os.open(src, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    try:
        info = os.fstat(fd)
        if not stat.S_ISREG(info.st_mode) or info.st_size != size:
            raise ValueError("Pinned input is not a regular file of expected size")
        h = hashlib.sha256()
        with os.fdopen(fd, "rb", closefd=False) as read, dst.open("xb") as write:
            remaining = size
            while remaining:
                part = read.read(min(remaining, 1024 * 1024))
                if not part:
                    raise ValueError("Truncated pinned input")
                write.write(part)
                h.update(part)
                remaining -= len(part)
            if read.read(1) or h.hexdigest() != digest:
                raise ValueError("Pinned input digest or length mismatch")
    finally:
        os.close(fd)


def verifier_receipt(verifier):
    if not verifier.is_absolute() or verifier.is_symlink() or not verifier.is_file():
        raise ValueError("Explicit absolute ordinary Sigsum verifier required")
    if verifier.name != "sigsum-verify":
        raise ValueError("Wrong verifier executable name")
    out = subprocess.check_output(["go", "version", "-m", str(verifier)], text=True)
    records = [line.split() for line in out.splitlines()]
    modules = [r for r in records if r and r[0] == "mod"]
    if (len(modules) != 1 or modules[0][:3] != ["mod", VERIFIER_MODULE, VERIFIER_VERSION]
            or len(modules[0]) != 4 or not modules[0][3].startswith("h1:")):
        raise ValueError("Verifier Go module provenance/version mismatch")
    paths = [r for r in records if r and r[0] == "path"]
    if paths != [["path", VERIFIER_MODULE + "/cmd/sigsum-verify"]]:
        raise ValueError("Verifier Go command provenance mismatch")
    if any(r and r[0] == "=>" for r in records):
        raise ValueError("Verifier module replacements are forbidden")
    with verifier.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    return {"module": VERIFIER_MODULE, "version": VERIFIER_VERSION,
            "module_checksum": modules[0][3], "sha256": digest}


def verify_stage(arch, archive, proof, verifier, work):
    # Both files are copied to a fresh private working directory before use.
    ap = work / "age.tar.gz"
    pp = work / "age.tar.gz.proof"
    size, digest = STAGE.PINS[arch]
    psize, pdigest = PROOFS[arch]
    copy_pinned(archive, ap, size, digest)
    copy_pinned(proof, pp, psize, pdigest)
    receipt = verifier_receipt(verifier)
    with ap.open("rb") as data:
        subprocess.run([str(verifier), "-k", str(ASSETS / "age-sigsum-key.pub"),
                        "-P", POLICY, str(pp)], stdin=data, check=True)
    # No upstream helper is extracted or run until cryptographic proof succeeds.
    bin_dir = work / "verified-bin"
    STAGE.stage(ap, bin_dir, size, digest)
    hashes = {}
    for name in ("age", "age-keygen"):
        helper = bin_dir / name
        with helper.open("rb") as f:
            hashes[name] = hashlib.file_digest(f, "sha256").hexdigest()
        version = subprocess.check_output([str(helper), "--version"], text=True).strip()
        if version != "v" + VERSION:
            raise ValueError("Verified helper version mismatch")
    return bin_dir, {
        "schema": 1, "upstream_commit": UPSTREAM_COMMIT,
        "upstream_release": "v" + VERSION, "architecture": arch,
        "archive": {"size": size, "sha256": digest},
        "proof": {"size": psize, "sha256": pdigest},
        "sigsum_policy": POLICY, "sigsum_verifier": receipt,
        "upstream_keys_sha256": hashlib.sha256((ASSETS / "age-sigsum-key.pub").read_bytes()).hexdigest(),
        "helpers": hashes, "scope": "verified upstream bytes; unsigned local candidate package",
    }


def package(arch, bin_dir, receipt, stage, output):
    if subprocess.check_output(["dpkg", "--print-architecture"], text=True).strip() != arch:
        raise ValueError("Candidate must be built and qualified on native architecture")
    stage.mkdir(mode=0o755)
    control = stage / "DEBIAN"
    control.mkdir(mode=0o755)
    private = stage / PRIVATE
    private.mkdir(parents=True, mode=0o755)
    doc = stage / DOC
    doc.mkdir(parents=True, mode=0o755)
    for name in ("age", "age-keygen"):
        target = private / name
        shutil.copyfile(bin_dir / name, target)
        target.chmod(0o755)
        with target.open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != receipt["helpers"][name]:
                raise ValueError("Verified helper changed before packaging")
    shutil.copyfile(ASSETS / "LICENSE.age", doc / "copyright")
    shutil.copyfile(ASSETS / "age-sigsum-key.pub", doc / "age-sigsum-key.pub")
    (stage / RECEIPT).write_text(json.dumps(receipt, sort_keys=True, indent=2) + "\n")
    (control / "control").write_text(
        f"Package: {PKG_NAME}\nVersion: {PKG_VERSION}\nArchitecture: {arch}\n"
        "Section: utils\nPriority: optional\n"
        "Maintainer: Multi Backup project <desalvo@users.noreply.github.com>\n"
        "Description: Private age 1.4 helper (unsigned development candidate)\n"
        " Versioned directory only; does not replace system age or configure services.\n"
        " Not for production distribution; independent supply-chain review pending.\n")
    # CI runs with restrictive umask. Packages must have readable dirs/docs,
    # regardless of caller umask, and no secret-bearing private source input.
    for p in stage.rglob("*"):
        if p.is_dir():
            p.chmod(0o755)
        elif p.parent != private:
            p.chmod(0o644)
    stage.chmod(0o755)
    subprocess.run(["dpkg-deb", "--build", "--root-owner-group", str(stage), str(output)], check=True)
    # Verify actual package payload bytes before the disposable runner installs it.
    extracted = stage.parent / "extracted"
    subprocess.run(["dpkg-deb", "-x", str(output), str(extracted)], check=True)
    for name in ("age", "age-keygen"):
        with (extracted / PRIVATE / name).open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != receipt["helpers"][name]:
                raise ValueError("Candidate archive changed verified helper bytes")
    if (extracted / RECEIPT).read_bytes() != (stage / RECEIPT).read_bytes():
        raise ValueError("Candidate archive changed provenance receipt")
    if (extracted / RECEIPT).stat().st_mode & 0o777 != 0o644:
        raise ValueError("Candidate provenance receipt has unexpected mode")
    if (extracted / DOC / "provenance.json").exists():
        raise ValueError("Candidate must not contain a legacy documentation receipt")
    if (extracted / "usr/bin").exists():
        raise ValueError("Candidate must not write system binaries")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--arch", choices=sorted(PROOFS), required=True)
    parser.add_argument("--archive", type=Path, required=True)
    parser.add_argument("--proof", type=Path, required=True)
    parser.add_argument("--verifier", type=Path, required=True)
    parser.add_argument("--output-directory", type=Path, required=True)
    args = parser.parse_args()
    args.output_directory.mkdir(mode=0o700)  # fail if preexisting, including symlink
    try:
        output = args.output_directory / f"{PKG_NAME}_{PKG_VERSION}_{args.arch}.deb"
        with tempfile.TemporaryDirectory(prefix="mb-age-provenance-") as work:
            work = Path(work)
            bin_dir, receipt = verify_stage(args.arch, args.archive, args.proof, args.verifier, work)
            package(args.arch, bin_dir, receipt, work / "package", output)
        print("PASS age upstream Sigsum proof, pinned bytes and private Debian candidate")
    except Exception:
        shutil.rmtree(args.output_directory)
        raise


if __name__ == "__main__":
    main()
