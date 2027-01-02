"""Check both device archives before upload. No private credentials needed."""
import os
from pathlib import Path
import plistlib
import re
import subprocess
import sys

BUNDLE = "eu.desalvo.multibackup.mobile"
VERSION = "0.1.0"
PRODUCTS = {"ios": "MultiBackupMobile", "mac": "MultiBackupMac"}
ENTITLEMENTS = {"com.apple.security.app-sandbox": True, "com.apple.security.network.client": True}


def number(run, attempt):
    if not (1 <= int(run) <= 9337 and 1 <= int(attempt) <= 99):
        raise ValueError("Invalid run or attempt for CFBundleVersion")
    return f"{662 + int(run)}.{int(attempt)}"


def verify_slices(binary, platform, safe):
    # Inspect the same file at build time and again before cloud export.
    expected = {"mac": ["arm64", "x86_64"], "ios": ["arm64"]}[platform]
    actual = subprocess.check_output(["/usr/bin/lipo", "-archs", binary], text=True, env=safe)
    if sorted(actual.split()) != expected:
        raise ValueError(f"Unexpected {platform} executable architectures")


def verify(archive, platform, build):
    mac = platform == "mac"
    name = PRODUCTS[platform]
    products = archive / "Products" / "Applications"
    app = products / (name + ".app")
    if list(products.iterdir()) != [app] or any(p.is_symlink() for p in archive.rglob("*")):
        raise ValueError("Unexpected product or symlink")
    base = app / "Contents" if mac else app
    resources = base / "Resources" if mac else base
    binary = base / "MacOS" / name if mac else base / name
    props = plistlib.loads((archive / "Info.plist").read_bytes())["ApplicationProperties"]
    data = plistlib.loads((base / "Info.plist").read_bytes())
    if (props.get("ApplicationPath") != "Applications/" + app.name
            or not binary.is_file() or binary.stat().st_size == 0
            or data.get("CFBundleExecutable") != name or data.get("CFBundlePackageType") != "APPL"
            or data.get("CFBundleSupportedPlatforms") != (["MacOSX"] if mac else ["iPhoneOS"])
            or not re.fullmatch(("macosx" if mac else "iphoneos") + r"27(?:\.[0-9]+)*", data.get("DTSDKName", ""))
            or not re.fullmatch(r"27[0-9]{2}", data.get("DTXcode", ""))
            or not (resources / "Assets.car").is_file() or not data.get("NSLocalNetworkUsageDescription")
            or data.get("NSAppTransportSecurity", {}).get("NSAllowsArbitraryLoads")):
        raise ValueError("Wrong executable, SDK, icon catalog, platform or transport")
    for plist in (props, data):
        if (plist.get("CFBundleIdentifier") != BUNDLE or plist.get("CFBundleShortVersionString") != VERSION
                or plist.get("CFBundleVersion") != build):
            raise ValueError("Unexpected console identity or version")
    privacy = plistlib.loads((resources / "PrivacyInfo.xcprivacy").read_bytes())
    if privacy.get("NSPrivacyTracking") is not False or privacy.get("NSPrivacyAccessedAPITypes") != [
            {"NSPrivacyAccessedAPIType": "NSPrivacyAccessedAPICategoryUserDefaults",
             "NSPrivacyAccessedAPITypeReasons": ["CA92.1"]}]:
        raise ValueError("Unexpected privacy manifest")
    safe = {k: os.environ[k] for k in ("PATH", "HOME", "LANG", "TMPDIR") if k in os.environ}
    verify_slices(binary, platform, safe)
    if mac:
        if data.get("LSApplicationCategoryType") != "public.app-category.utilities":
            raise ValueError("Wrong Mac app category")
        subprocess.run(["/usr/bin/codesign", "--verify", "--strict", app], check=True, env=safe)
        # Request a machine-readable plist explicitly. The display default can be human-readable.
        raw = subprocess.check_output(["/usr/bin/codesign", "-d", "--entitlements", "-", "--xml", app], env=safe)
        try:
            entitlements = plistlib.loads(raw, fmt=plistlib.FMT_XML)
        except Exception as exc:
            raise ValueError("Unreadable Mac sandbox entitlement XML") from exc
        if (not isinstance(entitlements, dict) or entitlements.keys() != ENTITLEMENTS.keys()
                or any(entitlements[k] is not enabled for k, enabled in ENTITLEMENTS.items())):
            raise ValueError("Mac sandbox entitlements differ")
    elif set(data.get("UIDeviceFamily", [])) != {1, 2}:
        raise ValueError("Expected iPhone and iPad")
    # Both consoles rely on system HTTPS. Review this if their use of encryption changes.
    if (data.get("ITSAppUsesNonExemptEncryption") is not False
            or "ITSEncryptionExportComplianceCode" in data):
        raise ValueError("Unexpected console encryption export declaration")


if __name__ == "__main__":
    if sys.argv[1:] == ["number"]:
        print(number(os.environ["GITHUB_RUN_NUMBER"], os.environ["GITHUB_RUN_ATTEMPT"]))
    elif len(sys.argv) == 5 and sys.argv[1] == "verify":
        verify(Path(sys.argv[2]), sys.argv[3], sys.argv[4])
    else:
        sys.exit("Use number or verify ARCHIVE ios|mac BUILD")
