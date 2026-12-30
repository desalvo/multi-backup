"""Private, synthetic archive exercises for each signed module role. No service credentials."""

import hashlib
import io
import json
import os
import re
import subprocess
import tarfile
import tempfile
from pathlib import Path


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(blob):
    return hashlib.sha256(blob).hexdigest()


def canonical(obj):
    return json.dumps(
        obj, sort_keys=True, separators=(",", ":"), allow_nan=False
    ).encode()


def binding(meta, row, role):
    return {
        **meta,
        "provider": row["id"],
        "target": row["arch"],
        "role": role,
        "module": row["module_sha256"],
        "package": row["package_sha256"],
        "signer": row["signer_sha256"],
        "manifest": row["manifest_sha256"],
    }


def payload(context, seed):
    # A unique challenge for this build, package, platform, signer and role.
    header = canonical(context)
    return (
        header + b"\n" + hashlib.shake_256(bytes.fromhex(seed) + header).digest(65537)
    )


def run(argv, reject=False):
    try:
        result = subprocess.run(argv, capture_output=True, timeout=60, check=False)
    except subprocess.TimeoutExpired:
        # Keep runner paths, key locations and public recipients out of the traceback.
        raise ValueError("Native laboratory operation timed out") from None
    require(
        result.returncode == (2 if reject else 0), "Unexpected native archive result"
    )
    return result.stdout


def private(path, data):
    with path.open("xb") as stream:
        os.fchmod(stream.fileno(), 0o600)
        stream.write(data)


def independent_read(encrypted, identity, data):
    # Read a bounded fixture created here. No tar member is extracted by this reader.
    raw = run(["age", "-d", "-i", identity, encrypted])
    require(len(raw) <= 160 * 1024, "Unexpected fixture size")
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as archive:
        members = archive.getmembers()
        regular = [item for item in members if item.isfile()]
        require(
            len(regular) == 1
            and len(members) <= 2
            and all(
                item.isfile() or (item.isdir() and item.name == "sample")
                for item in members
            ),
            "Unexpected archive entries",
        )
        entry = regular[0]
        require(
            entry.name == "sample/data.bin" and entry.size == len(data),
            "Unexpected archive payload",
        )
        with archive.extractfile(entry) as stream:
            observed = stream.read(len(data) + 1)
        require(observed == data, "Independent archive readback mismatch")
        return digest(observed)


def exercise(cli, context):
    seed = os.urandom(32).hex()
    data = payload(context, seed)
    with tempfile.TemporaryDirectory(prefix="mb-roundtrip-") as raw:
        base = Path(raw).resolve()
        source = base / "input"
        source.mkdir(mode=0o700)
        private(source / "data.bin", data)
        identity, other = (base / n for n in ("owner.agekey", "other.agekey"))
        for key in (identity, other):
            run(["age-keygen", "-o", key])
            key.chmod(0o600)
        recipient = run(["age-keygen", "-y", identity]).decode().strip()
        archive = base / "sample.tar.gz.age"
        run(
            [
                cli,
                "archive",
                "create",
                "--source",
                source,
                "--prefix",
                "sample",
                "--recipient",
                recipient,
                "--output",
                archive,
            ]
        )
        require(
            archive.is_file()
            and not archive.is_symlink()
            and 0 < archive.stat().st_size <= 160 * 1024,
            "Invalid synthetic archive",
        )
        ciphertext = archive.read_bytes()
        run([cli, "archive", "verify", "--archive", archive, "--identity", identity])
        independent = independent_read(archive, identity, data)
        broken = base / "truncated.tar.gz.age"
        private(broken, ciphertext[:-1])
        target = base / "fresh"

        def restore(blob, key, reject):
            run(
                [
                    cli,
                    "archive",
                    "extract",
                    "--archive",
                    blob,
                    "--destination",
                    target,
                    "--identity",
                    key,
                ],
                reject=reject,
            )

        for blob, key in ((archive, other), (broken, identity)):
            restore(blob, key, True)
            require(not os.path.lexists(target), "Failed restore published a target")
        restore(archive, identity, False)
        result = target / "sample/data.bin"
        require(
            not any(p.is_symlink() for p in (target, result.parent, result))
            and result.is_file()
            and result.stat().st_nlink == 1
            and result.stat().st_mode & 0o077 == 0,
            "Unsafe restored file",
        )
        restored = result.read_bytes()
        require(restored == data, "Mismatched recovered data")
        guard = target / "existing"
        private(guard, b"preserve")
        restore(archive, identity, True)
        require(
            guard.read_bytes() == b"preserve"
            and result.read_bytes() == data
            and (source / "data.bin").read_bytes() == data
            and archive.read_bytes() == ciphertext,
            "Overwrite or source mutation",
        )
        return {
            "seed": seed,
            "input_sha256": digest(data),
            "readback_sha256": independent,
            "restored_sha256": digest(restored),
            "archive_sha256": digest(ciphertext),
            "denied": ["wrong_identity", "truncation", "overwrite"],
        }


def binary(value, size=32):
    require(
        type(value) is str
        and len(value) == size * 2
        and re.fullmatch(r"[a-f0-9]+", value),
        "Malformed evidence bytes",
    )
    return bytes.fromhex(value)


def validate(context, observed, used):
    seed, archive = observed["seed"], observed["archive_sha256"]
    binary(seed)
    binary(archive)
    expected = digest(payload(context, seed))
    require(
        seed != archive
        and not used.intersection((seed, archive))
        and archive != expected,
        "Replayed or unencrypted challenge",
    )
    require(
        canonical(observed)
        == canonical(
            {
                "seed": seed,
                "input_sha256": expected,
                "readback_sha256": expected,
                "restored_sha256": expected,
                "archive_sha256": archive,
                "denied": ["wrong_identity", "truncation", "overwrite"],
            }
        ),
        "Incomplete or inconsistent role recovery",
    )
    used.update((seed, archive))


def message(meta, row):
    body = {k: v for k, v in row.items() if k != "lab_signature"}
    return canonical(
        {"purpose": "multi-backup/lab-role-data/v1", "build": meta, "evidence": body}
    )


def sign(meta, row, key, public):
    require(
        "lab_signature" not in row and digest(public) == row["signer_sha256"],
        "Wrong module signer",
    )
    with tempfile.TemporaryDirectory() as raw:
        path = Path(raw) / "observations"
        private(path, message(meta, row))
        signature = run(
            ["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", key, "-in", path]
        )
        require(len(signature) == 64, "Invalid Ed25519 signature length")
        row["lab_signature"] = {"public": public.hex(), "signature": signature.hex()}


def verify(meta, row):
    proof = row["lab_signature"]
    public = binary(proof["public"])
    require(
        set(proof) == {"public", "signature"}
        and digest(public) == row["signer_sha256"],
        "Unexpected laboratory signer",
    )
    with tempfile.TemporaryDirectory() as raw:
        base = Path(raw)
        pub, path, sig = (base / n for n in ("public.der", "observations", "signature"))
        private(pub, bytes.fromhex("302a300506032b6570032100") + public)
        private(path, message(meta, row))
        private(sig, binary(proof["signature"], 64))
        run(
            [
                "openssl",
                "pkeyutl",
                "-verify",
                "-pubin",
                "-keyform",
                "DER",
                "-inkey",
                pub,
                "-rawin",
                "-in",
                path,
                "-sigfile",
                sig,
            ]
        )


def check_all(meta, rows):
    used = {row["recovery"]["ciphertext_sha256"] for row in rows}
    for row in rows:
        verify(meta, row)
        require(
            type(row["role_archives"]) is dict
            and sorted(row["role_archives"]) == row["roles"],
            "Missing or unexpected archive role",
        )
        for role, observation in row["role_archives"].items():
            validate(binding(meta, row, role), observation, used)
