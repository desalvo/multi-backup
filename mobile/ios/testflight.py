"""Only the owner can release the exact green console build to internal TestFlight."""
import base64
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import plistlib
import re
import runpy
import stat
import subprocess
import sys
import tempfile
import zipfile

archive_tools = runpy.run_path(str(Path(__file__).with_name("archive.py")))
REPO = "desalvo/multi-backup"
OWNER = "desalvo"
ENVIRONMENT = "apple-testflight"
BRANCHES = ("ci/xcode-27",)
FLOW = ".github/workflows/mobile-testflight.yml"
BUILD_FLOW = ".github/workflows/mobile-unsigned-preview.yml"
LIMIT = 256 * 1024**2


def api(path, binary=False):
    gh = {k: os.environ[k] for k in ("PATH", "HOME", "GH_TOKEN")}
    result = subprocess.run(["gh", "api", "--hostname", "github.com", f"repos/{REPO}/{path}"],
                            env=gh, check=True, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=120)
    return result.stdout if binary else json.loads(result.stdout)


def request(env):
    branch = env["GITHUB_REF_NAME"]
    rid, attempt = env["GITHUB_RUN_ID"], env["GITHUB_RUN_ATTEMPT"]
    ref = f"refs/heads/{branch}"
    if not (branch in BRANCHES and env["GITHUB_REPOSITORY"] == REPO and env["GITHUB_REF"] == ref
            and env["GITHUB_EVENT_NAME"] == "push" and env["RUNNER_ENVIRONMENT"] == "github-hosted"
            and env["GITHUB_WORKFLOW_REF"] == f"{REPO}/{FLOW}@{ref}"
            and env["GITHUB_ACTOR"] == env["GITHUB_TRIGGERING_ACTOR"] == OWNER
            and env["GITHUB_ACTOR_ID"] == "5843963" and env.get("RUNNER_DEBUG") != "1"
            and re.fullmatch("[0-9a-f]{40}", env["GITHUB_SHA"])
            and re.fullmatch("[1-9][0-9]*", rid) and re.fullmatch("[1-9][0-9]*", attempt)
            and int(attempt) >= 2):
        raise ValueError("Wrong actor, source or attempt")
    scope = env.get("TESTFLIGHT_SCOPE")
    if scope == "mac":
        if env.get("TESTFLIGHT_REQUEST") != f"mac-{rid}-{attempt}":
            raise ValueError(f"Mac recovery only. Set TESTFLIGHT_REQUEST to mac-{rid}-{attempt}")
        return ("mac",)
    if scope != "standard":
        raise ValueError("Missing or unexpected TestFlight scope")
    for mode, devices in [("internal", ("ios", "mac")), ("ios", ("ios",)), ("mac", ("mac",))]:
        if env.get("TESTFLIGHT_REQUEST") == f"{mode}-{rid}-{attempt}":
            return devices
    raise ValueError("Set TESTFLIGHT_REQUEST for this exact internal run and attempt")


def protection(env, policies, branch):
    rules = [r for r in env["protection_rules"] if r["type"] == "required_reviewers"]
    if (env["name"] != ENVIRONMENT or len(rules) != 1 or len(rules[0]["reviewers"]) != 1
            or env.get("can_admins_bypass") is True
            or env["deployment_branch_policy"] != {"protected_branches": False, "custom_branch_policies": True}
            or policies["total_count"] != 1 or len(policies["branch_policies"]) != 1):
        raise ValueError("Require one reviewer and one branch on apple-testflight")
    reviewer = rules[0]["reviewers"][0]
    policy = policies["branch_policies"][0]
    if (reviewer["type"] != "User" or reviewer["reviewer"]["login"] != OWNER
            or reviewer["reviewer"]["id"] != 5843963 or policy.get("type", "branch") != "branch"
            or policy["name"] != branch):
        raise ValueError("Wrong reviewer or branch")


def qualified(runs, sha, branch):
    if runs["total_count"] != 1 or len(runs["workflow_runs"]) != 1:
        raise ValueError("Missing or ambiguous console run")
    run = runs["workflow_runs"][0]
    if not (run["repository"]["full_name"] == run["head_repository"]["full_name"] == REPO
            and run["event"] == "push" and run["head_branch"] == branch and run["path"] == BUILD_FLOW
            and run["head_sha"] == sha and run["status"] == "completed" and run["conclusion"] == "success"
            and type(run["id"]) is int and run["id"] > 0):
        raise ValueError("Require a successful console CI run for this exact source")
    return run


def admit(env):
    devices = request(env)
    branch, sha = env["GITHUB_REF_NAME"], env["GITHUB_SHA"]
    git_env = {"PATH": os.environ["PATH"]}
    if (subprocess.check_output(["git", "rev-parse", "HEAD"], text=True, env=git_env).strip() != sha
            or api("git/ref/heads/" + branch)["object"]["sha"] != sha):
        raise ValueError("Source changed")
    path = "environments/" + ENVIRONMENT
    protection(api(path), api(path + "/deployment-branch-policies"), branch)
    runs = api(f"actions/workflows/mobile-unsigned-preview.yml/runs?event=push&head_sha={sha}")
    run = qualified(runs, sha, branch)
    rid = run["id"]
    listing = api(f"actions/runs/{rid}/artifacts?per_page=100")
    matches = [a for a in listing["artifacts"] if a["name"] == f"console-archives-{run['run_attempt']}"]
    if len(matches) != 1 or listing["total_count"] != len(listing["artifacts"]):
        raise ValueError("Expected one pair of Mac and iOS archives")
    item = matches[0]
    if (item["expired"] or item["workflow_run"]["id"] != rid or item["workflow_run"]["head_sha"] != sha
            or type(item["id"]) is not int or item["id"] <= 0 or not 0 < item["size_in_bytes"] <= LIMIT
            or not re.fullmatch(r"sha256:[0-9a-f]{64}", item["digest"])):
        raise ValueError("Invalid artifact metadata")
    build = archive_tools["number"](run["run_number"], run["run_attempt"])
    identity = f"{sha}/{rid}/{item['id']}/{item['digest']}/{build}/{'-'.join(devices)}"
    return identity, item, build, devices


def unpack(raw, item, folder, sha):
    if len(raw) != item["size_in_bytes"] or "sha256:" + hashlib.sha256(raw).hexdigest() != item["digest"]:
        raise ValueError("Digest mismatch")
    with zipfile.ZipFile(io.BytesIO(raw)) as outer:
        if outer.namelist() != ["console.zip"] or outer.infolist()[0].file_size > LIMIT:
            raise ValueError("Wrong artifact layout")
        inner = outer.read("console.zip")
    extract_console(io.BytesIO(inner), folder, sha)


def extract_console(source, folder, sha):
    with zipfile.ZipFile(source) as bundle:
        entries = bundle.infolist()
        if len(entries) > 4000 or sum(e.file_size for e in entries) > LIMIT:
            raise ValueError("Excessive archive contents")
        seen = set()
        for e in entries:
            path = PurePosixPath(e.filename)
            key = str(path).casefold()
            kind = stat.S_IFMT(e.external_attr >> 16)
            if (e.filename != e.orig_filename or e.flag_bits & 1 or not path.parts or path.parts[0] not in ("ios.xcarchive", "mac.xcarchive", "SOURCE_SHA")
                    or ".." in path.parts or "\\" in e.filename or ":" in e.filename or key in seen
                    or e.filename.rstrip("/") != str(path) or kind not in (0, stat.S_IFREG, stat.S_IFDIR)):
                raise ValueError("Unsafe path or file type")
            seen.add(key)
            target = folder / path
            if e.is_dir():
                target.mkdir(exist_ok=True, parents=True)
            else:
                target.parent.mkdir(exist_ok=True, parents=True)
                with target.open("xb") as stream:
                    stream.write(bundle.read(e))
                target.chmod(0o700 if e.external_attr >> 16 & 0o111 else 0o600)
        if (folder / "SOURCE_SHA").read_text() != sha + "\n":
            raise ValueError("Unexpected source SHA")


def mac_payload(archive):
    # Only the installable app needs public modes. Its enclosing archive stays private.
    app = archive / "Products/Applications/MultiBackupMac.app"
    binary = app / "Contents/MacOS/MultiBackupMac"
    for parent in (archive, archive / "Products", app.parent, app):
        if not stat.S_ISDIR(parent.lstat().st_mode):
            raise ValueError("Unexpected Mac archive path")
    targets = {}
    for entry in [app, *app.rglob("*")]:
        st = entry.lstat()
        if stat.S_ISDIR(st.st_mode):
            targets[entry] = 0o755
        elif stat.S_ISREG(st.st_mode) and st.st_nlink == 1:
            if bool(st.st_mode & 0o111) != (entry == binary):
                raise ValueError("Unexpected Mac executable permissions")
            targets[entry] = 0o755 if entry == binary else 0o644
        else:
            raise ValueError("Unexpected Mac bundle entry")
    if not binary.is_file():
        raise ValueError("Missing Mac executable")
    for entry, mode in targets.items():
        entry.chmod(mode)
        if stat.S_IMODE(entry.lstat().st_mode) != mode:
            raise ValueError("Incorrect Mac payload permissions")


def verify_archives(folder, build):
    mac_payload(folder / "mac.xcarchive")
    for platform in ("ios", "mac"):
        archive_tools["verify"](folder / f"{platform}.xcarchive", platform, build)


def settings(team):
    return dict(method='app-store-connect', destination='upload', signingStyle='automatic',
                teamID=team, manageAppVersionAndBuildNumber=False, testFlightInternalTestingOnly=True,
                uploadSymbols=True)


def credentials(env):
    team, kid, issuer = (env.get(name, '').strip() for name in ('APPLE_TEAM_ID', 'ASC_KEY_ID', 'ASC_ISSUER_ID'))
    if not all(re.fullmatch('[A-Z0-9]{10}', value) for value in (team, kid)):
        raise ValueError('Set the ten-character APPLE_TEAM_ID and ASC_KEY_ID in apple-testflight')
    if not re.fullmatch(r'[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}', issuer, re.I):
        raise ValueError('Expected the App Store Connect team issuer UUID in ASC_ISSUER_ID')
    try:
        pem = base64.b64decode(''.join(env.pop('ASC_PRIVATE_KEY_BASE64', '').split()), validate=True)
    except ValueError:
        raise ValueError('Check the encoded App Store Connect key') from None
    if not re.fullmatch(rb'-----BEGIN PRIVATE KEY-----\r?\n[A-Za-z0-9+/=\r\n]+\n-----END PRIVATE KEY-----\s*', pem):
        raise ValueError('Expected a Base64-encoded App Store Connect .p8 file')
    return team, kid, issuer, pem


def export_error(output):
    # Never echo Xcode lines, certificate names, account IDs, paths or query strings.
    data = output.lower()
    codes = sorted(set(re.findall(rb"\bitms-[0-9]{5}\b", data)))[:4]
    hints = (
        (b"itms-90189", "duplicate-build"), (b"already been uploaded", "duplicate-build"),
        (b"bundle version must be higher", "duplicate-build"), (b"bad file permissions", "file-modes"),
        (b"invalid permissions", "file-modes"), (b"permission denied", "file-modes"),
        (b"no suitable application records", "app-record"), (b"no app record", "app-record"),
        (b"platform has not been added", "app-platform"), (b"bundle identifier", "bundle-id"),
        (b"app sandbox", "sandbox"), (b"entitlement", "entitlements"),
        (b"installer distribution", "installer-signing"), (b"mac installer", "installer-signing"),
        (b"cloud signing", "cloud-signing"), (b"provisioning", "provisioning"),
        (b"no profiles for", "provisioning"), (b"signing certificate", "certificate"),
        (b"invalid signature", "signature"), (b"application loader", "transport"),
        (b"not authorized", "authorization"), (b"unauthorized", "authorization"),
        (b"http 401", "authentication"), (b"http 403", "authorization"), (b"agreement", "agreement"),
        (b"app icon", "icon"), (b"info.plist", "metadata"), (b"validation failed", "validation"),
        (b"invalid bundle", "bundle"), (b"invalid package", "package"),
        (b"invalid binary", "binary"), (b"invalid code signing", "signature"),
        (b"failed to upload", "upload"), (b"timed out", "timeout"),
    )
    labels = list(dict.fromkeys(label for tag, label in hints if tag in data))
    return " ".join([c.decode("ascii").upper() for c in codes] + labels[:5]) or "unclassified"


def upload(archive, folder, auth, run=subprocess.run):
    team, kid, issuer, pem = auth
    options = folder / 'ExportOptions.plist'
    options.write_bytes(plistlib.dumps(settings(team)))
    key = folder / f'AuthKey_{kid}.p8'
    fd = os.open(key, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
    try:
        with os.fdopen(fd, 'wb') as stream:
            stream.write(pem)
        # Never pass the key contents in arguments, subprocess environments or build logs.
        safe_env = {k: os.environ[k] for k in ('HOME','PATH','TMPDIR','LANG','DEVELOPER_DIR') if k in os.environ}
        # Xcode creates new signature resources and the installer in a private workspace.
        # Apply the normal distribution mask only to its Mac subprocess.
        temp = folder / "xcode-tmp"
        temp.mkdir(mode=0o700)
        safe_env["TMPDIR"] = str(temp) + "/"
        try:
            result = run(['/usr/bin/xcodebuild', '-exportArchive', '-archivePath', archive,
                          '-exportPath', folder / 'export', '-exportOptionsPlist', options,
                          '-allowProvisioningUpdates', '-authenticationKeyPath', key,
                          '-authenticationKeyID', kid, '-authenticationKeyIssuerID', issuer],
                         env=safe_env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                         umask=0o022 if archive.name == "mac.xcarchive" else 0o077, timeout=1200)
        except (OSError, subprocess.SubprocessError):
            raise ValueError("Xcode export could not finish. Check Apple processing before retrying.") from None
        if result.returncode:
            raise ValueError(f"Xcode export/upload failed ({result.returncode}). {export_error(result.stdout)}")
    finally:
        key.unlink(missing_ok=True)


def main():
    os.umask(0o077)
    secret = os.environ.pop("ASC_PRIVATE_KEY_BASE64", "")
    if sys.argv[1:] == ["check-archive"]:
        # Exercise the actual ZIP handoff on the unprivileged Mac before requesting a review.
        build = archive_tools["number"](os.environ["GITHUB_RUN_NUMBER"], os.environ["GITHUB_RUN_ATTEMPT"])
        temp = Path(os.environ["RUNNER_TEMP"])
        with tempfile.TemporaryDirectory(dir=temp) as private:
            folder = Path(private)
            extract_console(temp / "console/console.zip", folder, os.environ["GITHUB_SHA"])
            verify_archives(folder, build)
        print(f"Verified extracted Mac payload and both console archives for {build}")
        return
    identity, item, build, devices = admit(os.environ)
    if sys.argv[1:] == ["plan"]:
        with open(os.environ["GITHUB_OUTPUT"], "a") as out:
            print("identity=" + identity, file=out)
        print("Review source, run, artifact, digest, build and platforms", identity)
        return
    if sys.argv[1:] != ["upload"] or identity != os.environ["REVIEWED_IDENTITY"]:
        sys.exit("Review the current source, build and target platforms again")
    raw = api(f"actions/artifacts/{item['id']}/zip", binary=True)
    with tempfile.TemporaryDirectory(dir=os.environ["RUNNER_TEMP"]) as private:
        folder = Path(private)
        unpack(raw, item, folder, os.environ["GITHUB_SHA"])
        verify_archives(folder, build)
        auth = credentials(dict(os.environ, ASC_PRIVATE_KEY_BASE64=secret))
        for platform in devices:
            if os.environ["TESTFLIGHT_SCOPE"] == "mac" and platform != "mac":
                sys.exit("Mac recovery forbids iOS uploads")
            if admit(os.environ)[0] != identity:
                sys.exit("Source, protections or reviewed artifacts changed")
            export = folder / ("export-" + platform)
            export.mkdir()
            print(f"Starting internal upload for {platform} build {build}", flush=True)
            upload(folder / f"{platform}.xcarchive", export, auth)
            print(f"Uploaded {platform} build {build}. Check Apple processing before testing.", flush=True)


if __name__ == "__main__":
    main()
