"""Launch only a private copy of the simulator app on newly created test devices."""
import hashlib
import json
import os
from pathlib import Path
import re
import plistlib
import stat
import zipfile
import subprocess
import tempfile
import time


def sim(*args, timeout=180):
    print("simctl", args[0], flush=True)
    return subprocess.check_output(["xcrun", "simctl", *args], text=True, timeout=timeout).strip()


def select(devices, product):
    if product not in ("iPhone", "iPad"):
        raise ValueError("Unexpected device family")
    for runtime in sorted(devices, reverse=True):
        if not re.fullmatch(r"com\.apple\.CoreSimulator\.SimRuntime\.iOS-27(?:-\d+)*", runtime):
            continue
        for model in devices[runtime]:
            kind = model.get("deviceTypeIdentifier", "")
            if model.get("isAvailable") and kind.startswith("com.apple.CoreSimulator.SimDeviceType." + product + "-"):
                return kind, runtime
    raise RuntimeError("Missing iOS 27 simulator for " + product)


def unpack(source, folder, sha, digest):
    if (not re.fullmatch("[0-9a-f]{40}", sha)
            or (source / "SOURCE_SHA").read_text() != sha + "\n"):
        raise ValueError("Wrong simulator source")
    archive = source / "multi-backup-r218-ios-ipados-simulator.zip"
    app = folder / "MultiBackupMobile.app"
    # This app contains only flat resources and one executable. Revisit when adding frameworks.
    with archive.open("rb") as stream:
        if not 0 < os.fstat(stream.fileno()).st_size <= 64 * 1024**2:
            raise ValueError("Unexpected simulator archive size")
        if hashlib.sha256(stream.read()).hexdigest() != digest:
            raise ValueError("Simulator archive differs from producer output")
        stream.seek(0)
        app.mkdir(mode=0o755)
        with zipfile.ZipFile(stream) as z:
            entries = z.infolist()
            if len(entries) > 100 or sum(e.file_size for e in entries) > 96 * 1024**2:
                raise ValueError("Simulator payload too large")
            for entry in entries:
                if entry.filename == app.name + "/" and stat.S_ISDIR(entry.external_attr >> 16):
                    continue
                match = re.fullmatch(r"MultiBackupMobile\.app/([A-Za-z0-9][A-Za-z0-9@._~-]*)", entry.orig_filename)
                if (not match or entry.filename != entry.orig_filename
                        or not stat.S_ISREG(entry.external_attr >> 16)):
                    raise ValueError("Unexpected simulator bundle entry")
                file = app / match[1]
                with file.open("xb") as out:
                    out.write(z.read(entry))
                file.chmod(0o755 if file.name == "MultiBackupMobile" else 0o644)
    info = plistlib.loads((app / "Info.plist").read_bytes())
    if (info.get("CFBundleIdentifier") != "eu.desalvo.multibackup.mobile"
            or info.get("CFBundleExecutable") != "MultiBackupMobile"
            or info.get("CFBundleSupportedPlatforms") != ["iPhoneSimulator"]
            or info.get("ITSAppUsesNonExemptEncryption") is not False
            or not (app / "MultiBackupMobile").is_file() or not (app / "Assets.car").is_file()):
        raise ValueError("Not the expected simulator console")
    return app


def capture(product, app, out):
    devices = json.loads(sim("list", "devices", "available", "-j"))["devices"]
    model, runtime = select(devices, product)
    print("Testing", product, model, runtime)
    udid = sim("create", "MB-Welcome-" + product, model, runtime)
    if not re.fullmatch("[0-9A-Fa-f-]{36}", udid):
        raise ValueError("Unexpected simulator ID")
    try:
        sim("boot", udid)
        sim("bootstatus", udid, "-b", timeout=540)
        sim("install", udid, app, timeout=420)
        bundle = "eu.desalvo.multibackup.mobile"
        sim("launch", udid, bundle, "-AppleLanguages", "(it)", "-AppleLocale", "it_IT", timeout=300)
        time.sleep(12)
        if bundle not in sim("spawn", udid, "launchctl", "list"):
            raise RuntimeError("Welcome app did not stay running")
        png = out / (product + ".png")
        sim("io", udid, "screenshot", png)
        if png.stat().st_size < 50000:
            raise RuntimeError("Check missing artwork")
        print("Captured", product, model, runtime)
    finally:
        try:
            sim("shutdown", udid)
        finally:
            sim("delete", udid)


def main():
    temp = Path(os.environ["RUNNER_TEMP"])
    sha = os.environ["GITHUB_SHA"]
    out = Path("welcome-apple")
    out.mkdir()
    with tempfile.TemporaryDirectory(dir=temp) as private:
        app = unpack(temp / "welcome-source", Path(private), sha, os.environ["MB_SIMULATOR_SHA"])
        subprocess.run(["/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", app], check=True)
        capture(os.environ["MB_PRODUCT"], app, out)
    (out / "SOURCE_SHA").write_text(sha + "\n")


if __name__ == "__main__":
    main()
