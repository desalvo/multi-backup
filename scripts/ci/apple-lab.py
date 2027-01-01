"""Disposable self-signed fixtures, no credentials, trust installation or network."""
import os
import platform
import runpy
import secrets
import tempfile
from pathlib import Path

KEYS = runpy.run_path(str(Path(__file__).with_name("apple-keys.py")))
run, check, ssl = KEYS["run"], KEYS["check"], KEYS["SSL"]
TEAM = "LAB0000000"


def fixture(folder, kind, key):
    # Simulate the leaf extension for offline parser tests. Never a trusted Apple chain.
    ext = folder / (kind + ".cnf")
    ext.write_text("[test]\n" + KEYS["KINDS"][kind] + "=ASN1:NULL\n")
    subject = "/OU=" + TEAM + "/CN=Developer ID " + kind + ": Multi Backup CI TEST (" + TEAM + ")"
    cert = folder / (kind + ".cer")
    args = [ssl, "req", "-new", "-key", str(key), "-subj", subject]
    csr = run(args)
    der = run([ssl, "x509", "-req", "-signkey", str(key), "-days", "1", "-sha256",
               "-extfile", str(ext), "-extensions", "test", "-outform", "DER"], csr)
    cert.write_bytes(der)
    return cert


def exercise(folder):
    pending = KEYS["state"](KEYS["enroll"](folder), "pending")
    recover = folder / "recover"
    recover.mkdir()
    KEYS["enroll"](recover, pending)
    for kind in KEYS["KINDS"]:
        request = kind + ".certSigningRequest"
        check((folder / request).read_bytes() == (recover / request).read_bytes())
        key = folder / (kind + ".key")
        cert = fixture(folder, kind, key)
        name = KEYS["validate_certificate"](kind, key, cert, TEAM)
        password = secrets.token_hex(32)
        pem = run([ssl, "x509", "-inform", "DER", "-in", str(cert)])
        p12 = KEYS["bundle_identity"](key, pem, name, password)
        check(run([ssl, "pkcs12", "-passin", "env:P12_PASS",
                   "-nokeys", "-clcerts"], p12, password).endswith(pem))
        if platform.system() == "Darwin":
            security = "/usr/bin/security"
            chain = str(folder / (kind + ".keychain-db"))
            export = KEYS["private"](folder / (kind + ".p12"), p12)
            run([security, "create-keychain", "-p", password, chain])
            try:
                run([security, "unlock-keychain", "-p", password, chain])
                run([security, "import", str(export), "-k", chain, "-P", password, "-T", "/usr/bin/codesign"])
                stored = run([security, "find-certificate", "-p", "-c", name, chain])
                check(run([ssl, "x509", "-outform", "DER"], stored) == cert.read_bytes())
            finally:
                run([security, "delete-keychain", chain])
        other = "Application" if kind == "Installer" else "Installer"
        for purpose, wrong, team in [(other, key, TEAM), (kind, folder / (other + ".key"), TEAM),
                                      (kind, key, "OTHER00000")]:
            try:
                KEYS["validate_certificate"](purpose, wrong, cert, team)
            except ValueError:
                continue
            raise ValueError("Invalid fixture accepted")


if __name__ == "__main__":
    os.umask(0o077)
    with tempfile.TemporaryDirectory() as work:
        exercise(Path(work))
    print("Both CSR and PKCS#12 round trips passed. Six invalid combinations refused. Lab only.")
