"""Assemble the Rust-only Developer ID candidate. Never run candidate code with credentials."""
import hashlib
import io
import json
import os
import platform
import plistlib
import re
import runpy
import secrets
import stat
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
INV = runpy.run_path(str(HERE / "native-payload-inventory.py"))
MACH = runpy.run_path(str(HERE / "stage-macos-helpers.py"))
KEYS = runpy.run_path(str(HERE / "apple-keys.py"))
require = INV["require"]
BIN = "multi-backup-agent"
MAIN = "Contents/MacOS/Multi Backup"
FILES = {"desktop": INV["MAC_PROGRAMS"] | set(INV["MAC_NOTICES"]) |
         {"Contents/Info.plist", "Contents/Resources/MultiBackup.icns"}, "agent": {BIN}}
DOCS = {"LICENSE": "LICENSE", "AGENT-README-IT.md": "docs/AGENTS_AFS_R039_IT.md",
        "AGENT-README-EN.md": "docs/AGENTS_AFS_R039_EN.md",
        "launchagent.plist.example": "packaging/macos/multi-backup-agent.plist.example"}
PRODUCT = "Multi Backup Rust Preview.app"
APP_ID = "net.adsnet.multibackup.rust-preview"
PKG_ID = "eu.adsnet.multi-backup-agent.preview"
CAP = 96 * 1024**2
TEAM = re.compile("[A-Z0-9]{10}")
TOKEN_ID = re.compile("[A-Z0-9]{10}")
UUID = re.compile("[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}")


def unpack(blob, kind):
    files = {}
    with zipfile.ZipFile(blob) as z:
        for i in z.infolist():
            require(i.filename == i.orig_filename and i.filename in FILES[kind] and i.filename not in files
                    and stat.S_IFMT(i.external_attr >> 16) in (0, stat.S_IFREG)
                    and not i.flag_bits & 1 and 0 < i.file_size <= CAP
                    and i.compress_type in (zipfile.ZIP_DEFLATED, zipfile.ZIP_STORED), "Untrusted ZIP entry")
            files[i.filename] = z.read(i)
        require(files.keys() == FILES[kind], "Incomplete component set")
    return files


def validate(files, kind, arch):
    require(files.keys() == FILES[kind], "Unknown input")
    for name in (INV["MAC_PROGRAMS"] if kind == "desktop" else [BIN]):
        MACH["native_imports"](io.BytesIO(files[name]), arch)
    if kind == "desktop":
        INV["describe"](files, INV["MAC_NOTICES"])
        INV["OBS"]["inspect"](files, "macos-" + arch, INV["OBS"]["pins"]())
        info = plistlib.loads(files["Contents/Info.plist"])
        require(info["CFBundleIdentifier"] == APP_ID and info["CFBundleExecutable"] == "Multi Backup"
                and info["CFBundleShortVersionString"] == "0.1.0" and info["LSMinimumSystemVersion"] == "13.0"
                and info["CFBundleVersion"] == "667" and info["CFBundlePackageType"] == "APPL",
                "Unexpected Rust app metadata")


def materialize(files, root):
    root.mkdir(parents=True, mode=0o700)
    for name, data in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as out:
            out.write(data)
        path.chmod(0o755 if name in INV["MAC_PROGRAMS"] or name == BIN else 0o644)


def execute(*args, timeout=180, allowed=(0,)):
    # Do not log argv, stdout or exceptions with arguments from security or notarytool.
    env = {"HOME": os.environ["HOME"], "PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "LC_ALL": "C"}
    proc = subprocess.run(list(args), env=env, stdin=subprocess.DEVNULL, capture_output=True,
                          timeout=timeout, check=False)
    if proc.returncode not in allowed:
        raise ValueError(f"{Path(args[0]).name} failed ({proc.returncode})")
    if len(args) > 1 and args[1] == "notarytool":
        return proc.stdout
    return proc.stdout + proc.stderr


def sign(path, identity=None, disk=False):
    flags = [] if disk else ["--options", "runtime"]
    if identity:
        flags += ["--timestamp", "--sign", identity["name"]]
    else:
        flags += ["--timestamp=none", "--sign", "-"]
    execute("/usr/bin/codesign", "--force", *flags, path)
    verify(path, identity, disk)


def verify(path, identity, disk=False):
    execute("/usr/bin/codesign", "--verify", "--deep", "--strict", path)
    if identity:
        rule = ('anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.13] exists '
                'and certificate leaf[subject.OU] = "' + identity["team"] + '"')
        execute("/usr/bin/codesign", "--verify", "-R=" + rule, path)
        details = execute("/usr/bin/codesign", "-dv", "--verbose=4", path).decode()
        require("TeamIdentifier=" + identity["team"] in details.splitlines()
                and "Authority=" + identity["name"] in details.splitlines()
                and "Timestamp=" in details and (disk or "runtime" in details), "Missing signing proof")
        with tempfile.TemporaryDirectory() as d:
            prefix = Path(d) / "signer"
            execute("/usr/bin/codesign", "-d", "--extract-certificates=" + str(prefix), path)
            require(hashlib.sha256((Path(d) / "signer0").read_bytes()).hexdigest() == identity["fingerprint"],
                    "Unexpected signing certificate")


def public_modes(root):
    # Normalize only public payloads, never the temporary keychain or its parent.
    INV["ordinary"](root, directory=True)
    for entry in [root, *root.rglob("*")]:
        info = entry.lstat()
        if stat.S_ISDIR(info.st_mode):
            entry.chmod(0o755)
        else:
            require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1, "Unexpected payload link")
            executable = entry.relative_to(root).as_posix() in INV["MAC_PROGRAMS"] | {"usr/local/bin/" + BIN}
            entry.chmod(0o755 if executable else 0o644)


def prepare(kind, files, arch, work, identity=None):
    validate(files, kind, arch)
    if kind == "desktop":
        app = work / "image" / PRODUCT
        materialize(files, app)
        public_modes(app)
        for name in sorted(INV["MAC_PROGRAMS"] - {MAIN}):
            sign(app / name, identity)
        sign(app, identity)
        public_modes(app)
        for name in INV["MAC_PROGRAMS"]:
            verify(app / name, identity)
        return app
    root = work / "payload"
    materialize(files, root / "usr/local/bin")
    materialize({name: INV["read"](ROOT / p) for name, p in DOCS.items()},
                root / "usr/local/share/multi-backup-agent")
    public_modes(root)
    sign(root / "usr/local/bin" / BIN, identity)
    return root


def check_installer(proof, installer):
    # pkgutil has distinct, successful trust messages for Developer ID and system trust.
    # Never accept a substring of a negative, expired or otherwise qualified verdict.
    lines = [line.strip() for line in proof.splitlines()]
    statuses = [line for line in lines if line.startswith("Status:")]
    require(len(statuses) == 1 and statuses[0] in {
        "Status: signed by a developer certificate issued by Apple for distribution",
        "Status: signed by a certificate trusted by macOS",
        "Status: signed by a certificate trusted by Mac OS X",
    }, "Untrusted PKG status")
    require(lines.count("Certificate Chain:") == 1, "Missing PKG chain")
    chain = lines[lines.index("Certificate Chain:") + 1:]
    names = [line for line in chain if re.match(r"^\d+\.", line)]
    require(names == ["1. " + installer["name"], "2. Developer ID Certification Authority",
                      "3. Apple Root CA"], "Wrong PKG identity")
    # Match the first certificate only, never an intermediate or a root fingerprint.
    leaf = chain[chain.index(names[0]) + 1:chain.index(names[1])]
    labels = [i for i, line in enumerate(leaf) if line.startswith("SHA256 Fingerprint:")]
    require(len(labels) == 1, "Missing installer fingerprint")
    pos = labels[0]
    raw = leaf[pos].removeprefix("SHA256 Fingerprint:") + "".join(
        line for line in leaf[pos + 1:] if not re.fullmatch(r"-{3,}", line))
    fingerprint = "".join(raw.split()).replace(":", "").lower()
    require(re.fullmatch(r"[a-f0-9]{64}", fingerprint) and fingerprint == installer["fingerprint"],
            "Installer certificate mismatch")


def package(root, dest, installer=None, keychain=None):
    opts = ["--sign", installer["name"], "--keychain", str(keychain), "--timestamp"] if installer else []
    execute("/usr/bin/pkgbuild", "--root", root, "--identifier", PKG_ID, "--version", "0.1.0.667",
            "--install-location", "/", "--ownership", "recommended", *opts, dest)
    if installer:
        proof = execute("/usr/sbin/pkgutil", "--check-signature", dest).decode()
        check_installer(proof, installer)
    expanded = root.parent / "expanded"
    execute("/usr/sbin/pkgutil", "--expand-full", dest, expanded)
    expected = {"usr/local/bin/" + BIN} | {"usr/local/share/multi-backup-agent/" + k for k in DOCS}
    require(INV["installed"](expanded / "Payload", expected) == INV["installed"](root, expected),
            "Package differs from signed root")


def image(app, dmg, identity):
    INV["ordinary"](app.parent, directory=True)
    app.parent.chmod(0o755)
    (app.parent / "Applications").symlink_to("/Applications")
    for trial in range(4):
        try:
            execute("/usr/bin/hdiutil", "create", "-fs", "HFS+", "-volname", "Multi Backup Rust Preview",
                    "-srcfolder", app.parent, "-format", "UDZO", dmg)
            break
        except ValueError:
            if trial == 3:
                raise
            dmg.unlink(missing_ok=True)
            time.sleep(3 * (trial + 1))
    sign(dmg, identity, True)


def policy_tool():
    for path in ("/usr/bin/syspolicy_check", "/usr/sbin/syspolicy_check"):
        if os.access(path, os.X_OK):
            return path
    raise FileNotFoundError("Missing macOS distribution checker")


def policy_reason(output):
    # Return only fixed labels. Tool text can include paths, names and signing details.
    data = output.lower()
    for marker, category in (
        (b"assessments disabled", "policy-disabled"),
        (b"security disabled", "policy-disabled"),
        (b"override=", "policy-override"),
        (b"revoked", "revoked"),
        (b"unnotarized", "unnotarized"),
        (b"notary ticket", "ticket"),
        (b"no usable signature", "signature"),
        (b"invalid signature", "signature"),
        (b"sealed resource", "resource"),
        (b"does not seem to be an app", "bundle"),
        (b"bundle format", "bundle"),
        (b"insufficient user context", "session"),
        (b"permission denied", "permissions"),
        (b"operation not permitted", "permissions"),
        (b"internal error", "system-error"),
        (b"rejected", "rejected"),
    ):
        if marker in data:
            return category
    return "unclassified"


def assess(kind, target):
    modes = {"app": "execute", "mounted-app": "execute", "dmg": "open", "pkg": "install"}
    mode = modes[kind]
    target = target.resolve(strict=True)
    flags = ["--context", "context:primary-signature"] if kind == "dmg" else []
    # Neither consume a pre-stapling assessment nor seed the next one.
    command = ["/usr/sbin/spctl", "--assess", "--ignore-cache", "--no-cache",
               "--verbose=2", "--type", mode, *flags, target]
    checks = [("spctl", command)]
    if mode == "execute":
        checks.append(("distribution", [policy_tool(), "distribution", target]))
    env = {"HOME": os.environ["HOME"], "PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "LC_ALL": "C"}
    for check, argv in checks:
        try:
            proc = subprocess.run(argv, env=env, stdin=subprocess.DEVNULL, capture_output=True,
                                  timeout=180, check=False)
        except (OSError, subprocess.TimeoutExpired):
            print(f"Gatekeeper {kind} {check} unavailable-or-timeout", flush=True)
            raise
        output = proc.stdout + b"\n" + proc.stderr
        reason = policy_reason(output)
        if proc.returncode != 0 or reason in ("policy-disabled", "policy-override"):
            print(f"Gatekeeper {kind} {check} exit={proc.returncode} reason={reason}", flush=True)
            raise ValueError("macOS assessment failed")
        if check == "spctl":
            lines = [line.strip() for line in output.splitlines()]
            # A local rule or disabled assessment is not Developer ID acceptance.
            if (reason != "unclassified"
                    or [x for x in lines if x.endswith(b": accepted")] != [os.fsencode(target) + b": accepted"]
                    or [x for x in lines if x.startswith(b"source=")] != [b"source=Notarized Developer ID"]
                    or b"rejected" in output.lower()):
                print(f"Gatekeeper {kind} spctl unexpected-verdict reason={reason}", flush=True)
                raise ValueError("Missing notarized Developer ID verdict")
        print(f"Gatekeeper {kind} {check} passed", flush=True)


def payload_digest(app):
    require(stat.S_IMODE(INV["ordinary"](app, directory=True).st_mode) == 0o755, "App mode")
    records = {}
    for entry in app.rglob("*"):
        info = entry.lstat()
        name = entry.relative_to(app).as_posix()
        mode = stat.S_IMODE(info.st_mode)
        if stat.S_ISDIR(info.st_mode):
            require(mode == 0o755, "App directory mode")
            records[name] = (mode, None)
            continue
        require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1, "Unexpected app entry")
        require(mode == (0o755 if name in INV["MAC_PROGRAMS"] else 0o644), "App file mode")
        records[name] = (mode, hashlib.sha256(INV["read"](entry, CAP)).hexdigest())
    require(FILES["desktop"] <= records.keys(), "Incomplete application")
    return records


def verify_image(dmg, app, signer):
    # A private mount point outside the signing tree. Never launch the app here.
    expected = payload_digest(app)
    mount = Path(tempfile.mkdtemp(prefix="mb-readonly-"))
    attached = False
    try:
        try:
            execute("/usr/bin/hdiutil", "attach", "-readonly", "-nobrowse", "-noautoopen",
                    "-owners", "on", "-mountpoint", mount, dmg)
            attached = True
            require(os.path.ismount(mount) and os.statvfs(mount).f_flag & os.ST_RDONLY,
                    "Expected a read-only mount")
            require({p.name for p in mount.iterdir() if not p.name.startswith(".")} ==
                    {PRODUCT, "Applications"} and os.readlink(mount / "Applications") == "/Applications",
                    "Unexpected image layout")
            installed = mount / PRODUCT
            require(payload_digest(installed) == expected, "Mounted app differs")
            verify(installed, signer)
            if signer is not None:
                execute("/usr/bin/xcrun", "stapler", "validate", installed)
                assess("mounted-app", installed)
        finally:
            if attached or os.path.ismount(mount):
                execute("/usr/bin/hdiutil", "detach", mount)
    finally:
        # Never recursively remove a mount, including on an unsuccessful detach.
        if mount.exists() and not os.path.ismount(mount):
            mount.rmdir()


def stage(kind, arch, dest):
    if kind == "desktop":
        original = ROOT / "dist-rust" / PRODUCT
        files = INV["installed"](original, INV["MAC_FILES"])
        # The historical trial contains an inert lab-only wheel. Rust does not need it.
        wheel = files.pop("Contents/Resources/Pillow-13.0.0.zip")
        pins = json.loads((ROOT / "scripts/early/pillow.json").read_bytes())
        require(hashlib.sha256(wheel).hexdigest() == pins["macos-" + arch]["zip"], "Unexpected lab wheel")
        del files["Contents/_CodeSignature/CodeResources"]
        info = plistlib.loads(files["Contents/Info.plist"])
        info["CFBundleVersion"] = "667"
        files["Contents/Info.plist"] = plistlib.dumps(info)
    else:
        files = {BIN: INV["read"](ROOT / "rust/target/release" / BIN)}
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        artifact = prepare(kind, files, arch, work)
        if kind == "agent":
            package(artifact, work / "agent.pkg")
        else:
            policy_tool()
            disk = work / "desktop.dmg"
            image(artifact, disk, None)
            verify_image(disk, artifact, None)
            marker = artifact / "Contents/Resources/licenses/LICENSE"
            with marker.open("ab") as out:
                out.write(b"altered")
            execute("/usr/bin/codesign", "--verify", "--deep", "--strict", artifact, allowed=(1, 3))
    materialize(files, dest)
    print("Checked Rust signing inputs", kind, arch, len(files), "files, no production identity")


def load_keys(work, team, identities):
    require(TEAM.fullmatch(team), "Invalid team")
    keychain = work / "apple.keychain-db"
    password = secrets.token_hex(32)
    security = "/usr/bin/security"
    execute(security, "create-keychain", "-p", password, keychain)
    execute(security, "set-keychain-settings", "-lut", "10800", keychain)
    execute(security, "unlock-keychain", "-p", password, keychain)
    for kind in KEYS["KINDS"]:
        row = identities[kind]
        require(row["team"] == team and row["name"].startswith(f"Developer ID {kind}: ")
                and row["name"].endswith(" (" + team + ")")
                and re.fullmatch("[0-9a-f]{64}", row["fingerprint"]), "Wrong team or purpose")
        p12 = KEYS["private"](work / (kind + ".p12"), KEYS["decode"](row["bundle"]))
        execute(security, "import", p12, "-k", keychain, "-P", row["password"],
                "-T", "/usr/bin/codesign", "-T", "/usr/bin/pkgbuild", "-T", "/usr/bin/productsign")
        p12.unlink()
    execute(security, "set-key-partition-list", "-S", "apple-tool:,apple:", "-s", "-k", password, keychain)
    execute(security, "list-keychains", "-d", "user", "-s", keychain)
    return keychain


def accepted(proof):
    require(proof.get("status") == "Accepted" and UUID.fullmatch(proof.get("id", "")), "Apple rejected submission")
    return proof["id"]


def notarize(target, submission, key, key_id, issuer):
    args = ["/usr/bin/xcrun", "notarytool", "submit", submission, "--key", key, "--key-id", key_id,
            "--issuer", issuer, "--wait", "--timeout", "40m", "--output-format", "json"]
    result = accepted(json.loads(execute(*args, timeout=2500)))
    execute("/usr/bin/xcrun", "stapler", "staple", target)
    execute("/usr/bin/xcrun", "stapler", "validate", target)
    return result


def release(arch, work, inp, out, original_search):
    team, key_id, issuer = (os.environ["APPLE_" + k] for k in ("TEAM_ID", "NOTARY_API_KEY_ID", "NOTARY_API_ISSUER_ID"))
    require(TOKEN_ID.fullmatch(key_id) and UUID.fullmatch(issuer), "Invalid notary identity")
    raw = KEYS["decode"](os.environ["APPLE_NOTARY_API_KEY_BASE64"])
    require(raw.strip().startswith(b"-----BEGIN PRIVATE KEY-----")
            and raw.strip().endswith(b"-----END PRIVATE KEY-----"), "Invalid notary key")
    key = KEYS["private"](work / "AuthKey.p8", raw)
    identities = KEYS["state"](os.environ["MB_APPLE_IDENTITIES"], "active")["keys"]
    parts = {kind: unpack(inp / (kind + ".zip"), kind) for kind in FILES}
    for kind, files in parts.items():
        validate(files, kind, arch)
    chain = load_keys(work, team, identities)
    signer = identities["Application"]
    app = prepare("desktop", parts["desktop"], arch, work, signer)
    root = prepare("agent", parts["agent"], arch, work, signer)
    out.mkdir(mode=0o700)
    desktop = work / "app.zip"
    execute("/usr/bin/ditto", "-c", "-k", "--keepParent", app, desktop)
    dmg = out / f"multi-backup-preview-{arch}.dmg"
    pkg = out / f"multi-backup-agent-preview-{arch}.pkg"
    package(root, pkg, identities["Installer"], chain)
    verify(root / "usr/local/bin" / BIN, signer)
    proof = {"app": notarize(app, desktop, key, key_id, issuer)}
    public_modes(app)
    verify(app, signer)
    # Assess outside the temporary signing search list. Restore it only for DMG signing.
    security = "/usr/bin/security"
    execute(security, "list-keychains", "-d", "user", "-s", *original_search)
    assess("app", app)
    execute(security, "list-keychains", "-d", "user", "-s", chain)
    image(app, dmg, signer)
    execute(security, "list-keychains", "-d", "user", "-s", *original_search)
    for target in [dmg, pkg]:
        proof[target.suffix] = notarize(target, target, key, key_id, issuer)
    verify(dmg, signer, True)
    assess("dmg", dmg)
    verify_image(dmg, app, signer)
    assess("pkg", pkg)
    receipt = {"gatekeeper": ["app", "dmg", "mounted-app", "pkg"],
                   "source": os.environ["GITHUB_SHA"], "run": os.environ["GITHUB_RUN_ID"],
                   "attempt": os.environ["GITHUB_RUN_ATTEMPT"], "ci": json.loads((inp / "ci.json").read_bytes()),
                   "arch": arch, "notarizations": proof, "certificates": {k: v["fingerprint"] for k, v in identities.items()},
                   "sha256": {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in (dmg, pkg)}}
    (out / "receipt.json").write_text(json.dumps(receipt, indent=2))


def main():
    os.umask(0o077)
    arch = platform.machine()
    require(arch in ("arm64", "x86_64") and arch == os.environ["MAC_ARCH"]
            and platform.system() == "Darwin", "Expected exact native Mac runner")
    folder = Path(os.environ["RUNNER_TEMP"])
    if sys.argv[1:] in (["stage", "desktop"], ["stage", "agent"]):
        stage(sys.argv[2], arch, folder / "apple-export")
        return
    require(sys.argv[1:] == ["sign"] and int(os.environ["GITHUB_RUN_ATTEMPT"]) >= 2, "Manual operation only")
    security = "/usr/bin/security"
    old = [s.strip().strip('"') for s in execute(security, "list-keychains", "-d", "user").decode().splitlines()]
    with tempfile.TemporaryDirectory(dir=folder) as temp:
        work = Path(temp)
        try:
            release(arch, work, folder / "apple-input", folder / "apple-verified", old)
        finally:
            chain = work / "apple.keychain-db"
            try:
                execute(security, "list-keychains", "-d", "user", "-s", *old)
            finally:
                if chain.exists():
                    execute(security, "delete-keychain", chain)


def diagnostic(error):
    # Only source locations in this checked-in script. Never format exception text,
    # subprocess arguments, local variables, tool output or credential material.
    steps = []
    frame = error.__traceback__
    while frame is not None:
        code = frame.tb_frame.f_code
        if code.co_filename == __file__ and code.co_name != "<module>":
            steps.append(f"{code.co_name} line {frame.tb_lineno}")
        frame = frame.tb_next
    category = type(error).__name__ if type(error) in {
        ValueError, KeyError, OSError, FileNotFoundError, subprocess.TimeoutExpired, json.JSONDecodeError,
    } else "Error"
    return f"Apple signing stopped ({category}) at " + (" -> ".join(steps) or "entry")


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        if sys.argv[1:2] == ["stage"]:
            raise
        sys.exit(diagnostic(error))
