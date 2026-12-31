"""Measure the exact local OCI image and LXC archives without starting them."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[2]
IMAGE = "multi-backup:ci-kind"
LABEL = "org.opencontainers.image.revision"
OCI = {"usr/local/bin/multi-backup-server", "usr/bin/age", "usr/bin/age-keygen", "usr/bin/tini"}
PRIVATE = "usr/lib/multi-backup/age/1.4.0/"
LXC = {"usr/bin/" + name for name in ("multi-backup-server", "multi-backup-native",
       "multi-backup-net-allowlist", "age", "age-keygen")} | {
       PRIVATE + "bin/age", PRIVATE + "bin/age-keygen", PRIVATE + "provenance.json",
       "usr/sbin/multi-backup-setup", "usr/sbin/multi-backup-https", "usr/sbin/multi-backup-enable-ssh"}
DB = "var/lib/dpkg/status"
DIGEST = re.compile("sha256:[0-9a-f]{64}")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def checksum(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def image_identity(spec, source):
    config = spec["Config"]
    layers = spec["RootFS"]["Layers"]
    require(DIGEST.fullmatch(spec["Id"]) and spec["Architecture"] == "amd64" and
            spec["Os"] == "linux" and config["Labels"][LABEL] == source and
            config["User"] == "10001:10001" and spec["RootFS"]["Type"] == "layers" and
            isinstance(layers, list) and layers and all(DIGEST.fullmatch(v) for v in layers),
            "Wrong OCI source, user or layers")
    return {"image_id": spec["Id"], "diff_ids": layers, "user": config["User"]}


def package_list(status, notices):
    result = {}
    for paragraph in status.decode("utf-8").split("\n\n"):
        fields = {}
        for key, value in re.findall(r"^(Package|Version|Architecture|Status): (.+)$", paragraph, re.M):
            require(key not in fields, "Duplicate dpkg identity")
            fields[key] = value
        if fields.get("Status") != "install ok installed":
            continue
        name, version, arch = (fields[k] for k in ("Package", "Version", "Architecture"))
        require(re.fullmatch(r"[a-z0-9][a-z0-9.+-]{0,159}", name)
                and re.fullmatch(r"[0-9A-Za-z][0-9A-Za-z.+:~-]{0,255}", version)
                and arch in ("amd64", "all") and name not in result, "Invalid Debian package")
        result[name] = dict(name=name, version=version, architecture=arch,
                            copyright_file_sha256=notices.get(name))
    require({"libc6", "age", "ca-certificates"} <= result.keys(), "Incomplete runtime packages")
    return [result[name] for name in sorted(result)]


def inventory(stream, targets):
    """Select known files only. Do not follow links or unpack the root filesystem."""
    files, notices, aliases, seen = {}, {}, {}, set()
    status = None
    size = 0
    with tarfile.open(fileobj=stream, mode="r|") as archive:
        for index, item in enumerate(archive):
            size += item.size
            require(index < 200000 and 0 <= item.size and size <= 4 * 1024**3, "Unbounded rootfs")
            name = item.name.removeprefix("./")
            require(not name.startswith("/") and ".." not in name.split("/"), "Unsafe member")
            # Debian packages may share a documentation directory. Resolve a
            # single basename only, in the archive index, never on a host.
            doc = re.fullmatch(r"usr/share/doc/([a-z0-9][a-z0-9.+-]{0,159})", name)
            if doc:
                require(name not in seen, "Duplicate documentation path")
                seen.add(name)
                if item.issym():
                    target = item.linkname
                    require(re.fullmatch(r"[a-z0-9][a-z0-9.+-]{0,159}", target)
                            and target != doc[1], "Invalid documentation alias")
                    aliases[doc[1]] = target
                else:
                    require(item.isdir(), "Expected documentation directory")
                continue
            notice = re.fullmatch(r"usr/share/doc/([a-z0-9][a-z0-9.+-]*)/copyright", name)
            if name not in targets and name != DB and not notice:
                continue
            require(name not in seen, "Duplicate runtime metadata")
            seen.add(name)
            if notice and not item.isfile():
                continue
            require(item.isfile() and 0 < item.size <= 256 * 1024**2, "Invalid runtime file")
            with archive.extractfile(item) as src:
                if name == DB:
                    require(item.size <= 16 * 1024**2, "Oversized dpkg database")
                    status = src.read()
                    continue
                h = hashlib.sha256()
                prefix = src.read(4)
                h.update(prefix)
                for chunk in iter(lambda: src.read(256 * 1024), b""):
                    h.update(chunk)
            if notice:
                notices[notice[1]] = h.hexdigest()
                continue
            if "/bin/" in name:
                require(prefix == b"\x7fELF", "Expected Linux executable")
            files[name] = dict(bytes=item.size, sha256=h.hexdigest())
    require(files.keys() == targets and status, "Missing runtime files")
    packages = package_list(status, notices)
    by_name = {p["name"]: p for p in packages}
    for owner, target in aliases.items():
        require(owner not in notices and target not in aliases, "Conflicting or chained documentation alias")
        if owner in by_name:
            require(target in by_name and target in notices and
                    by_name[owner]["version"] == by_name[target]["version"],
                    "Missing or inconsistent shared documentation")
            by_name[owner].update(copyright_package=target, copyright_file_sha256=notices[target])
    return {"files": files, "dpkg_sha256": hashlib.sha256(status).hexdigest(),
            "packages": packages}


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, timeout=180, text=True).strip()


def measure_oci(source):
    def identify():
        spec, = json.loads(command("docker", "image", "inspect", IMAGE))
        return image_identity(spec, source)
    identity = identify()
    container = command("docker", "create", "--network", "none", identity["image_id"])
    require(re.fullmatch("[0-9a-f]{64}", container), "Unexpected container ID")
    try:
        with tempfile.TemporaryFile() as output:
            subprocess.run(["docker", "export", container], check=True, stdout=output, timeout=180)
            output.seek(0)
            report = inventory(output, OCI)
    finally:
        subprocess.run(["docker", "rm", "-v", container], check=True, timeout=60, stdout=subprocess.DEVNULL)
    require(identity == identify(), "OCI tag changed")
    return {"platform": "linux-amd64", **identity, **report}


def measure_lxc(folder, source):
    require((folder / "SOURCE_SHA").read_text().strip() == source, "Foreign LXC source")
    result = {}
    for version in (12, 13):
        name = f"multi-backup-server_0.1.0-rc3-r651-debian{version}_amd64.tar.zst"
        path = folder / name
        require(not path.is_symlink() and path.is_file(), "Missing LXC archive")
        digest = checksum(path)
        with tempfile.TemporaryFile() as output:
            subprocess.run(["zstd", "-dc", "--", path], check=True, stdout=output, timeout=180)
            output.seek(0)
            report = inventory(output, LXC)
        require(digest == checksum(path), "LXC file changed")
        result[name] = {"sha256": digest, **report}
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--oci", action="store_true")
    group.add_argument("--lxc", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    source = command("git", "rev-parse", "HEAD")
    require(source == os.environ["GITHUB_SHA"] and re.fullmatch("[0-9a-f]{40}", source), "Source mismatch")
    command("git", "diff", "--exit-code", "--name-only", "HEAD", "--")
    run, attempt = os.environ["GITHUB_RUN_ID"], os.environ["GITHUB_RUN_ATTEMPT"]
    require(all(re.fullmatch("[1-9][0-9]*", v) for v in (run, attempt)), "Run identity required")
    report = {"schema": 1, "source_commit": source, "run_id": run, "run_attempt": attempt,
              "dockerfile_sha256": checksum(ROOT / "Dockerfile"), "production_qualified": False,
              "scope": "Local trial runtime files and dpkg records. No distribution signatures or license approval."}
    if args.oci:
        report["oci"] = measure_oci(source)
    else:
        report["lxc"] = measure_lxc(args.lxc, source)
    command("git", "diff", "--exit-code", "--name-only", "HEAD", "--")
    with args.output.open("x", encoding="utf-8") as output:
        json.dump(report, output, indent=2, sort_keys=True)
        output.write("\n")


if __name__ == "__main__":
    main()
