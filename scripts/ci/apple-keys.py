"""Developer ID provisioning. Private bytes travel only via environment secrets and a temporary directory."""
import base64
import hashlib
import json
import os
import re
import secrets
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

KINDS = {"Application": "1.2.840.113635.100.6.1.13", "Installer": "1.2.840.113635.100.6.1.14"}
PENDING = "MB_APPLE_PENDING"
ACTIVE = "MB_APPLE_IDENTITIES"
REPO = "desalvo/multi-backup"
ENV = "apple-signing"
SSL = "/usr/bin/openssl"


def check(ok):
    if not ok:
        raise ValueError("Invalid Developer ID state")


def run(argv, data=None, password=None):
    # No inherited Apple, GitHub or repository credentials, no shell and no tool output in logs.
    env = {"HOME": os.environ["HOME"], "PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "LC_ALL": "C"}
    if password is not None:
        env["P12_PASS"] = password
    result = subprocess.run(argv, input=data, capture_output=True, timeout=90, env=env, check=False)
    check(result.returncode == 0)
    return result.stdout


def encode(raw):
    return base64.b64encode(raw).decode("ascii")


def decode(value):
    check(isinstance(value, str) and 0 < len(value) <= 46000)
    return base64.b64decode("".join(value.split()), validate=True)


def state(value, stage):
    row = json.loads(decode(value))
    check(row["stage"] == stage and row["repository"] == REPO and row["environment"] == ENV
          and set(row["keys"]) == set(KINDS))
    return row


def packed(stage, keys):
    value = encode(json.dumps({"stage": stage, "repository": REPO, "environment": ENV, "keys": keys}).encode())
    check(len(value) < 46000)
    return value


def private(path, data):
    with path.open("xb") as f:
        f.write(data)
    path.chmod(0o600)
    return path


def enroll(work, previous=None):
    keys = {}
    for kind in KINDS:
        key = work / (kind + ".key")
        if previous is None:
            run([SSL, "genrsa", "-out", str(key), "2048"])
        else:
            private(key, decode(previous["keys"][kind]))
        keys[kind] = encode(key.read_bytes())
        subject = "/CN=Multi Backup Developer ID " + kind
        csr = run([SSL, "req", "-new", "-sha256", "-key", str(key), "-subj", subject])
        check(csr.startswith(b"-----BEGIN CERTIFICATE REQUEST-----"))
        check(run([SSL, "req", "-pubkey", "-noout"], csr) == run([SSL, "rsa", "-pubout", "-in", str(key)]))
        private(work / (kind + ".certSigningRequest"), csr)
    check(len(set(keys.values())) == 2)
    return packed("pending", keys)


def validate_certificate(kind, key, cert, team):
    check(kind in KINDS and re.fullmatch("[A-Z0-9]{10}", team))
    cmd = [SSL, "x509", "-inform", "DER", "-in", str(cert), "-noout"]
    check(run(cmd + ["-pubkey"]) == run([SSL, "rsa", "-in", str(key), "-pubout"]))
    run(cmd + ["-checkend", "0"])
    lines = run(cmd + ["-subject", "-nameopt", "sep_multiline,sname,utf8"]).decode().splitlines()
    fields = [line.strip() for line in lines]
    check(fields.count("OU=" + team) == 1)
    names = [s[3:] for s in fields if s.startswith("CN=")]
    check(len(names) == 1 and names[0].startswith("Developer ID " + kind + ": ")
          and names[0].endswith(" (" + team + ")") and len(names[0]) < 256)
    body = run(cmd + ["-text"]).decode()
    for purpose, oid in KINDS.items():
        check(bool(re.search(r"(?m)^\s*" + re.escape(oid) + ":", body)) == (purpose == kind))
    return names[0]


def bundle_identity(key, pem, name, password):
    return run([SSL, "pkcs12", "-export", "-inkey", str(key), "-name", name,
                "-passout", "env:P12_PASS"], pem, password)


def issue(work, pending, certs, team):
    identities = {}
    for kind in KINDS:
        key = private(work / (kind + ".key"), decode(pending["keys"][kind]))
        der = decode(certs[kind])
        cert = private(work / (kind + ".cer"), der)
        name = validate_certificate(kind, key, cert, team)
        pem = run([SSL, "x509", "-inform", "DER", "-in", str(cert)])
        check(run([SSL, "x509", "-outform", "DER"], pem) == der)
        issuer = run([SSL, "x509", "-inform", "DER", "-in", str(cert), "-noout",
                      "-issuer", "-nameopt", "sep_multiline,sname,utf8"]).decode().splitlines()
        attrs = {line.strip() for line in issuer}
        check({"O=Apple Inc.", "CN=Developer ID Certification Authority"} <= attrs)
        run(["/usr/bin/security", "verify-cert", "-c", str(cert), "-p", "basic"])
        password = secrets.token_hex(32)
        bundle = bundle_identity(key, pem, name, password)
        identities[kind] = {"bundle": encode(bundle), "password": password, "name": name,
                                "fingerprint": hashlib.sha256(der).hexdigest(), "team": team}
    return packed("active", identities)


def gh(args, value=None):
    token = os.environ["APPLE_SETUP_TOKEN"]
    check(token.startswith("github_pat_") and len(token) > 40)
    env = {"GH_TOKEN": token, "GH_HOST": "github.com", "GH_PROMPT_DISABLED": "1",
           "HOME": os.environ["HOME"], "PATH": os.environ["PATH"]}
    proc = subprocess.run(["gh", *args], input=value, capture_output=True, env=env, timeout=60, check=False)
    check(proc.returncode == 0)
    return proc.stdout


def store(name, value):
    check(name in {PENDING, ACTIVE})
    path = f"repos/{REPO}/environments/{ENV}/secrets"
    listing = json.loads(gh(["api", path + "?per_page=100"]))
    check(len(listing["secrets"]) == listing["total_count"])
    check(all(s["name"].upper() != name for s in listing["secrets"]))
    gh(["secret", "set", name, "--env", ENV, "--repo", REPO], value.encode())
    check(json.loads(gh(["api", path + "/" + name]))["name"] == name)


def remove_pending():
    gh(["secret", "delete", PENDING, "--env", ENV, "--repo", REPO])


def provision(work, op, dest):
    pending, active = os.getenv(PENDING), os.getenv(ACTIVE)
    check(not active)
    if op in ("csr", "recover"):
        check(bool(pending) == (op == "recover"))
        value = enroll(work, state(pending, "pending") if pending else None)
        if not pending:
            store(PENDING, value)
        dest.mkdir(mode=0o700)
        for kind in KINDS:
            name = kind + ".certSigningRequest"
            shutil.copyfile(work / name, dest / name)
            print(name, hashlib.sha256((dest / name).read_bytes()).hexdigest())
    elif op == "import":
        certs = {k: os.environ["APPLE_" + k.upper() + "_CER"] for k in KINDS}
        value = issue(work, state(pending, "pending"), certs, os.environ["APPLE_TEAM_ID"])
        store(ACTIVE, value)
        remove_pending()
        for kind, row in state(value, "active")["keys"].items():
            print(kind, "certificate SHA256", row["fingerprint"])
    else:
        raise ValueError("Unexpected action")


if __name__ == "__main__":
    os.umask(0o077)
    try:
        with tempfile.TemporaryDirectory(dir=os.environ["RUNNER_TEMP"]) as temp:
            provision(Path(temp), sys.argv[1], Path(os.environ["RUNNER_TEMP"]) / "apple-csr")
    except Exception:  # noqa: BLE001 - prevent disclosure of inputs, tool arguments and private data
        sys.exit("Developer ID setup stopped. Check operation, previous state, token, team and certificate pair. No key material logged.")
