"""Launch only a private copy of the simulator app on newly created test devices."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time


def sim(*args, timeout=90):
    return subprocess.check_output(["xcrun", "simctl", *args], text=True, timeout=timeout).strip()


def select(devices, product):
    for runtime in sorted(devices, reverse=True):
        if not re.fullmatch(r"com\.apple\.CoreSimulator\.SimRuntime\.iOS-27(?:-\d+)*", runtime):
            continue
        for model in devices[runtime]:
            kind = model.get("deviceTypeIdentifier", "")
            if model.get("isAvailable") and kind.startswith("com.apple.CoreSimulator.SimDeviceType." + product + "-"):
                return kind, runtime
    raise RuntimeError("Missing iOS 27 simulator for " + product)


def main():
    temp = Path(os.environ["RUNNER_TEMP"])
    source = temp / "mb-simulator/Build/Products/Release-iphonesimulator/MultiBackupMobile.app"
    out = Path("welcome-apple")
    out.mkdir()
    with tempfile.TemporaryDirectory(dir=temp) as private:
        app = shutil.copytree(source, Path(private) / source.name)
        subprocess.run(["/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", app], check=True)
        devices = json.loads(sim("list", "devices", "available", "-j"))["devices"]
        for product in ("iPhone", "iPad"):
            model, runtime = select(devices, product)
            udid = sim("create", "MB-Welcome-" + product, model, runtime)
            if not re.fullmatch("[0-9A-Fa-f-]{36}", udid):
                raise ValueError("Unexpected simulator ID")
            try:
                sim("boot", udid)
                sim("bootstatus", udid, "-b", timeout=360)
                sim("install", udid, app)
                bundle = "eu.desalvo.multibackup.mobile"
                sim("launch", udid, bundle, "-AppleLanguages", "(it)", "-AppleLocale", "it_IT")
                time.sleep(7)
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
    (out / "SOURCE_SHA").write_text(os.environ["GITHUB_SHA"] + "\n")


if __name__ == "__main__":
    main()
