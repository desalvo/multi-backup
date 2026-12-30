"""Recover real signed module files and per-role SQLite observations, without a live grant."""

import copy
import hashlib
import json
import os
import runpy
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from contextlib import closing
from pathlib import Path

LAB = runpy.run_path(str(Path(__file__).resolve().parents[1] / "ci/lab-generations.py"))
run, require, private = LAB["run"], LAB["require"], LAB["private"]
CLI = Path("rust/target/debug/multi-backup-native").resolve()
HOST = CLI.with_name("multi-backup-plugin-host")
ISOLATED = {"afs", "icloud"}


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def restrictions(policy, name, role):
    for mode in ("role", "digest", "signer", "isolated"):
        row = copy.deepcopy(policy)
        grant = row["approved"][name]
        if mode == "role":
            grant["roles"] = [
                s for s in grant["roles"] if s not in (role, role + "-isolated")
            ]
            reason = "Module differs from approved version, digest, signer or roles"
        elif mode == "isolated":
            if name not in ISOLATED or not role.endswith("-out"):
                continue
            grant["roles"].remove(role + "-isolated")
            reason = "Isolated candidate write role requires separate explicit local approval"
        else:
            row["revoked_" + mode + "s"] = [
                grant["sha256" if mode == "digest" else "signer"]
            ]
            reason = "Module or signer revoked"
        yield mode, row, reason


def arguments(target, policy, name):
    return [
        "--module-root",
        target,
        "--policy",
        policy,
        "--module",
        name,
        "--host",
        HOST,
    ]


def refuse(target, policy, name, role, req, reason):
    proc = subprocess.run(
        [
            CLI,
            "plugins",
            "dynamic-execute",
            *arguments(target, policy, name),
            "--role",
            role,
            "--request",
            req,
            "--timeout-seconds",
            "20",
            "--json",
        ],
        timeout=50,
        capture_output=True,
        check=False,
    )
    require(
        proc.returncode == 2 and not proc.stdout and reason.encode() in proc.stderr,
        f"Missing {reason} rejection for {name} {role}",
    )


def inspect(path, expected):
    require(not path.is_symlink() and path.is_file(), "Missing database")
    with closing(
        sqlite3.connect(path.as_uri() + "?mode=ro&immutable=1", uri=True)
    ) as db:
        db.execute("PRAGMA trusted_schema=OFF")
        require(
            db.execute("PRAGMA integrity_check").fetchall() == [("ok",)],
            "Invalid database",
        )
        require(
            db.execute("SELECT * FROM evidence ORDER BY rowid").fetchall() == expected,
            "Changed observation",
        )


def install(source, target, policy, name, role, sha, request):
    incoming = source / "packages"
    target.mkdir(mode=0o700)
    for folder in (incoming, incoming / name):
        require(
            not folder.is_symlink() and folder.is_dir(),
            "Bad recovered package directory",
        )
        folder.chmod(0o700)
    cmd = [
        CLI,
        "plugins",
        "dynamic-install",
        *arguments(target, policy, name),
        "--source-root",
        incoming,
        "--digest",
        sha,
        "--confirm-target",
        f"INSTALL:{name}:{sha}",
        "--json",
    ]
    receipt = json.loads(run(cmd))
    require(
        receipt["new_digest"] == sha
        and receipt["id"] == name
        and receipt["requires_rescan"] is True,
        "Wrong installation",
    )
    run(cmd, reject=True)
    require(digest(target / name / "plugin.so") == sha, "Installed module changed")
    refuse(
        target, policy, name, role, request, "Dynamic plugin task failed or interrupted"
    )


def recover(root, name, role, sha, code, source_sha):
    policy = root / "policy.json"
    initial = digest(policy)
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp).resolve()
        src, store, spec, key, wrong, request = (
            base / p for p in ("src", "store", "spec", "key", "wrong", "request")
        )
        origin = src / "packages" / name
        origin.mkdir(mode=0o700, parents=True)
        for file in ("plugin.so", "manifest.json", "manifest.sig"):
            private(origin / file, (root / "modules" / name / file).read_bytes())
        require(digest(origin / "plugin.so") == sha, "Wrong module")
        private(request, b"{}")
        checks = []
        for mode, modified, reason in restrictions(
            json.loads(policy.read_bytes()), name, role
        ):
            path = base / (mode + ".json")
            private(path, json.dumps(modified).encode())
            refuse(root / "modules", path, name, role, request, reason)
            checks.append(mode)
        private(spec, json.dumps([dict(namespace="lab", directory=str(src))]).encode())
        for path in (key, wrong):
            run(["age-keygen", "-o", path])
        public = run(["age-keygen", "-y", key]).decode().strip()

        def storage(verb, *args, reject=False):
            return run([CLI, "storage", verb, "--root", store, *args], reject=reject)

        storage("init", "--recipient", public, "--chunk-mib", "1")
        records = []
        rows = []
        db_path = src / "observations.db"
        for kind in ("full", "incremental"):
            observation = (
                name,
                role,
                source_sha,
                sha,
                code,
                "admin" if not rows else ",".join(checks),
            )
            with closing(sqlite3.connect(db_path)) as db:
                db.execute(
                    "CREATE TABLE IF NOT EXISTS evidence(provider, role, source, module, status, checks)"
                )
                db.execute("INSERT INTO evidence VALUES (?,?,?,?,?,?)", observation)
                db.commit()
            rows.append(observation)
            inspect(db_path, rows)
            parent = records[0]["id"] if records else None
            args = [
                "--identity",
                key,
                "--label",
                name,
                "--sources-json",
                spec,
                "--mode",
                kind,
            ]
            if parent:
                args.extend(["--parent", parent])
            snapshot = json.loads(storage("backup", *args))
            require(
                snapshot["kind"] == kind and snapshot["parent_id"] == parent,
                "Wrong lineage",
            )
            LAB["binary"](snapshot["id"])
            files = {
                str(f.relative_to(src)): digest(f)
                for f in src.rglob("*")
                if f.is_file()
            }
            records.append(dict(kind=kind, id=snapshot["id"], files=files))
        require(
            records[0]["files"]["observations.db"]
            != records[1]["files"]["observations.db"],
            "Unchanged lab database",
        )
        shutil.rmtree(src)
        target = base / "restored"
        storage(
            "restore",
            "--id",
            records[1]["id"],
            "--identity",
            wrong,
            "--destination",
            target,
            reject=True,
        )
        require(not os.path.lexists(target), "Wrong key published files")
        for i in (1, 0):
            record = records[i]
            args = ["--identity", key, "--id", record["id"]]
            result = json.loads(storage("verify", *args))
            require(
                result["healthy"] is True
                and result["logical_files"] == 4
                and result["backup_id"] == record["id"]
                and not result["issues"],
                "Bad verification",
            )
            dest = target if i else base / "older"
            storage("restore", *args, "--destination", dest)
            storage("restore", *args, "--destination", dest, reject=True)
            data = dest / "lab"
            paths = list(dest.rglob("*"))
            require(
                all(
                    not f.is_symlink()
                    and (f.is_dir() or f.is_file() and f.stat().st_nlink == 1)
                    for f in paths
                ),
                "Unsafe output",
            )
            require(
                {str(f.relative_to(data)): digest(f) for f in paths if f.is_file()}
                == record["files"],
                "Changed module or database",
            )
            inspect(data / "observations.db", rows[: i + 1])
            install(data, base / record["kind"], policy, name, role, sha, request)
            require(digest(policy) == initial, "Policy changed")
        return dict(
            provider=name,
            role=role,
            module=sha,
            admin_http=code,
            refusals=checks,
            recovered=records,
            live_qualified=False,
        )


def matrix(scope, inventory, lines):
    expected = {(name, role) for name, roles in LAB["ROLES"].items() for role in roles}
    observed = {(name, role) for name, p in scope.items() for role in p["lab_only"]}
    require(expected == observed and len(observed) == 118, "Wrong scope")
    for line in lines:
        name, role, sha, status = line.split()
        require((name, role) in observed, "Unexpected or repeated role")
        observed.remove((name, role))
        denied = name in ISOLATED and role.endswith("-out")
        require(status == ("403" if denied else "422"), "Unexpected HTTP result")
        for arch in LAB["TARGETS"]:
            require(
                role in inventory[arch][name]["roles"],
                "Missing role on an architecture",
            )
        require(sha == inventory["x86_64"][name]["sha256"], "Wrong binary")
        yield name, role, sha, int(status)
    require(not observed, "Incomplete observations")


def main(stage, root):
    assets = stage / "assets"
    scope = json.loads((assets / "TECHNICAL-SCOPE.json").read_bytes())["providers"]
    inventory = json.loads((stage / "inventory.json").read_bytes())
    rows = list(
        matrix(
            scope, inventory, (assets / "admin-denials.txt").read_text().splitlines()
        )
    )
    source = os.environ["GITHUB_SHA"]
    results = [
        recover(root / name, name, role, sha, status, source)
        for name, role, sha, status in rows
    ]
    require(sum(len(r["refusals"]) for r in results) == 358, "Missing policy refusals")
    report = dict(
        source=source,
        run=os.environ["GITHUB_RUN_ID"],
        architecture="x86_64",
        results=results,
        production_qualified=False,
    )
    (assets / "RC3-roles.json").write_text(
        json.dumps(report, indent=2, sort_keys=True) + "\n"
    )
    print(
        "PASS 118 exact admin denials, 358 authorization checks and 236 signed module recoveries"
    )


if __name__ == "__main__":
    os.umask(0o077)
    main(Path(sys.argv[1]), Path(sys.argv[2]))
