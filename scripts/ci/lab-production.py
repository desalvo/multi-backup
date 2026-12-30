"""Owner-selected production software qualification on disposable lab data."""

import os
import runpy
from pathlib import Path

HERE = Path(__file__).resolve().parent
RC = runpy.run_path(str(HERE / "verify-technical-rc.py"))
PKG = RC["script"]("signed-candidate-packages")
LAB = RC["script"]("lab-role-data")
require = LAB["require"]
BRANCH = "feature/r423-independent-virtual-storage"
PROJECT = "desalvo/multi-backup"
PROFILE = "production-software-lab-v1"
ARCHES = ("aarch64", "x86_64")


def caller(env):
    ref = "refs/heads/" + BRANCH
    identity = {
        "GITHUB_ACTIONS": "true",
        "RUNNER_ENVIRONMENT": "github-hosted",
        "GITHUB_REPOSITORY": PROJECT,
        "GITHUB_REF": ref,
        "GITHUB_EVENT_NAME": "push",
        "GITHUB_WORKFLOW_REF": PROJECT + "/.github/workflows/ci.yml@" + ref,
    }
    require(
        all(env.get(k) == v for k, v in identity.items())
        and env.get("GITHUB_JOB") in {"production-gate", "production-module-lab"},
        "Unauthorized laboratory profile",
    )
    require(
        env.get("GITHUB_WORKFLOW_SHA") == env["GITHUB_SHA"], "Workflow source mismatch"
    )
    LAB["binary"](env["LAB_MATRIX_SHA256"])
    return env["LAB_MATRIX_SHA256"]


def load_matrix(path, pin):
    require(
        path.is_file()
        and not path.is_symlink()
        and path.resolve() == path.absolute()
        and 0 < path.stat().st_size <= 4 * RC["MIB"],
        "Invalid laboratory input",
    )
    raw = path.read_bytes()
    require(LAB["digest"](raw) == pin, "Wrong same-run matrix digest")
    return RC["decode"](raw)


def summarize(matrix, service, meta, pin):
    inventory = PKG["inventory"]()
    RC["TRIAL"]["matrix"](matrix, PKG, inventory, meta)
    providers = matrix["providers"]
    keys = RC["script"]("trial-sbom")["cohort"](providers, inventory)
    generations = RC["script"]("lab-generations")
    generations["check"](meta, providers)
    indexed = {(p["id"], p["arch"]): p for p in providers}
    catalog = {p["id"]: p for p in service["providers"]}
    require(
        len(catalog) == len(service["providers"])
        and catalog.keys() == inventory.keys(),
        "Module inventory mismatch",
    )
    require({n: p["preview"] for n, p in catalog.items() if p["preview"]} == generations["ROLES"],
            "Service and laboratory scopes disagree")
    records, roles = [], []
    for name, declared in sorted(inventory.items()):
        group = {arch: indexed[name, arch] for arch in ARCHES}
        item = catalog[name]
        require(
            sorted(item["covered"] + item["preview"]) == declared,
            "Service role mismatch",
        )
        for role in declared:
            roles.append(
                {
                    "provider": name,
                    "role": role,
                    "route": "local"
                    if role in PKG["local_roles"](name, declared)
                    else "scheduler",
                    "status": "lab_qualified",
                    "versioned_recovery": role in item["preview"],
                    "service": "preview" if role in item["preview"] else "bounded",
                    "targets": {
                        a: {
                            "module_sha256": p["module_sha256"],
                            "payload_sha256": p["role_archives"][role][
                                "restored_sha256"
                            ],
                            "archive_sha256": p["role_archives"][role][
                                "archive_sha256"
                            ],
                        }
                        for a, p in group.items()
                    },
                }
            )
        for kind, fields in (
            ("recovery", ("recovery", "role_archives", "native_suite")),
            (
                "signed_package",
                (
                    "catalog_sha256",
                    "package_sha256",
                    "manifest_sha256",
                    "signer_sha256",
                    "update_sha256",
                    "rollback_sha256",
                    "checks",
                ),
            ),
            (
                "runtime_routing",
                (
                    "restored_routing",
                    "negative_routing",
                    "negative_local_routing",
                    "revoked_worker_launches",
                ),
            ),
        ):
            records.append(
                {
                    "provider": name,
                    "roles": declared,
                    "kind": kind,
                    "targets": {
                        a: dict(
                            module_sha256=p["module_sha256"],
                            signed_row_sha256=LAB["digest"](LAB["canonical"](p)),
                            **{key: p[key] for key in fields},
                            **({"versioned_lab": p["versioned_lab"]}
                               if kind == "recovery" and name in generations["ROLES"] else {}),
                        )
                        for a, p in group.items()
                    },
                }
            )
    require(
        len(records) == 270 and len(roles) == 284 and keys == 12,
        "Incomplete laboratory coverage",
    )
    return {
        "schema": 1,
        "profile": PROFILE,
        "build": meta,
        "source_sha256": service["source_sha256"],
        "matrix_sha256": pin,
        "qualified_modules": len(catalog),
        "qualified_roles": len(roles),
        "lab_profile": generations["PROFILE"],
        "lab_only_roles": sum(r["versioned_recovery"] for r in roles),
        "service_eligible_roles": sum(r["service"] == "bounded" for r in roles),
        "measurements": len(records),
        "signing_keys": keys,
        "archives": sum(len(r["targets"]) for r in roles),
        "archive_denials": sum(
            len(d["denied"]) for p in providers for d in p["role_archives"].values()
        ),
        "qualification_scope": "linux-module-lifecycle-routing-and-native-archive",
        "requires_separate_build_gate": True,
        "production_software_qualified": True,
        "service_qualification": service,
        "release_authorized": False,
        "stable_signatures": False,
        "physical_hardware_required": False,
        "external_operations": 0,
        "roles": roles,
        "records": records,
    }


def qualify(path, service, actual):
    pin = caller(os.environ)
    policy = RC["decode"](
        (HERE.parents[1] / "docs/RELEASE_QUALIFICATION_POLICY.json").read_bytes()
    )
    RC["same"](
        policy["production_software_lab"],
        {
            "profile": PROFILE,
            "branch": BRANCH,
            "targets": list(ARCHES),
            "modules": 90,
            "roles": 284,
            "service_promotion": False,
            "release_authorized": False,
        },
        "authorized lab profile",
    )
    require(
        all(
            p["migration"] in {"dynamic_candidate", "dynamic_qualified"}
            and p["static_execution_removed"] is True
            and sorted(p.get("dynamic_roles", p["roles"])) == sorted(p["roles"])
            for p in actual
        ),
        "Bridge, fallback or missing role",
    )
    report = summarize(load_matrix(path, pin), service, PKG["context"](), pin)
    print(
        "PASS production software lab:",
        report["qualified_modules"],
        "modules,",
        report["qualified_roles"],
        "roles,",
        report["archives"],
        "archives. Service tiers unchanged.",
    )
    return report
