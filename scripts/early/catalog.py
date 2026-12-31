"""Sign reviewed ELF bytes for the offline Early channel. No auto-enrollment."""
import base64
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
import zipfile


def require(result):
    if not result:
        raise ValueError("Invalid Early catalog input")


def encode(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def public(key):
    der = subprocess.check_output(["openssl", "pkey", "-in", key, "-pubout", "-outform", "DER"])
    require(len(der) == 44 and der[:12].hex() == "302a300506032b6570032100")
    return der[12:]


def sign(message, key):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "in"
        path.write_bytes(message)
        signature = subprocess.check_output(["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", key, "-in", path])
        require(len(signature) == 64)
        return signature


def pack(key, arch, name, binding, raw, signer):
    roles = binding["roles"]
    require(re.fullmatch(r"[a-z0-9][a-z0-9-]*", name) and 0 < len(raw) <= 23 * 1024**2
            and raw[:6] == b"\x7fELF\x02\x01" and raw[16:18] == b"\x03\x00"
            and raw[18:20] == {"aarch64": b"\xb7\x00", "x86_64": b"\x3e\x00"}[arch]
            and sha(raw) == binding["sha256"] and 0 < len(roles) == len(set(roles))
            and set(roles) <= {"b-in", "b-out", "r-in", "r-out"})
    metadata = dict(id=name, version="0.1.0", abi=1, os="linux", arch=arch, roles=roles, sha256=sha(raw))
    manifest = encode(dict(metadata, library="plugin.so"))
    package = encode({"schema": 1, **{k: base64.b64encode(v).decode() for k, v in
                     [("manifest", manifest), ("signature", sign(manifest, key)), ("library", raw)]}})
    require(len(package) <= 16 * 1024**2)
    return package, dict(metadata, core_min="0.1.0", core_max_exclusive="0.2.0", signer=signer,
                         package_sha256=sha(package), package_bytes=len(package), channel="early-release")


def publish(work, key, sequence):
    pub = public(key)
    # Both raw Ed25519 and canonical SubjectPublicKeyInfo identify this exact key.
    spki = bytes.fromhex("302a300506032b6570032100") + pub
    require("cd85e26a5041c052be0e33d7936f80aa454a2ddc251660d1348404dac66ca3f4" in (sha(pub), sha(spki)))
    inventory = json.loads((work / "inventory.json").read_bytes())
    require(set(inventory) == {"aarch64", "x86_64"} and sequence > 0)
    scope = json.loads((work / "assets/TECHNICAL-SCOPE.json").read_bytes())["providers"]
    now = int(time.time())
    for arch, rows in inventory.items():
        require(len(rows) == 90 and rows.keys() == scope.keys() and sum(len(r["roles"]) for r in rows.values()) == 284)
        target = work / "assets" / f"multi-backup-plugins-0.1.0-rc3-r654-linux-{arch}.zip"
        releases = []
        with zipfile.ZipFile(target, "x", zipfile.ZIP_DEFLATED, compresslevel=5) as z:
            for name, binding in sorted(rows.items()):
                require(re.fullmatch("[a-z0-9-]+", name) and set(binding["roles"]) == set(scope[name]["lab_qualified"]))
                elf = (work / "modules" / arch / (name + ".so")).read_bytes()
                package, release = pack(key, arch, name, binding, elf, sha(pub))
                z.writestr("mbp-" + sha(package) + ".json", package)
                releases.append(release)
            payload = encode(dict(schema=1, sequence=sequence, issued_at=now,
                                  expires_at=min(1799193600, now + 6*86400), releases=releases))
            z.writestr("catalog.json", encode(dict(payload=payload.decode(), signature=sign(payload, key).hex())))
            z.writestr("public-key.hex", pub.hex() + "\n")
            z.write(work / "assets/TECHNICAL-SCOPE.json", "TECHNICAL-SCOPE.json")
    print("Public Early plugin signer SHA-256", sha(pub))


if __name__ == "__main__":
    publish(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]))
