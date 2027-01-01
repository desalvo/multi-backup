"""Read-only admission for the dedicated development-branch workflow."""
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = "desalvo/multi-backup"
OWNER = "desalvo"
BRANCH = "feature/r423-independent-virtual-storage"
ENVIRONMENT = "apple-signing"
FLOW = ".github/workflows/apple-signing.yml"
RUNS = ("ci.yml", "rc-qualification.yml")
ARCHES = ("arm64", "x86_64")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def api(suffix, binary=False):
    result = subprocess.run(["gh", "api", "--hostname", "github.com", f"repos/{REPO}/{suffix}"],
                            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=180, check=True)
    return result.stdout if binary else json.loads(result.stdout)


def environment():
    data = api("environments/" + ENVIRONMENT)
    require(data["name"] == ENVIRONMENT and data["id"] > 0, "Wrong GitHub environment")
    return data


def restrictions(data, policies):
    rules = [r for r in data["protection_rules"] if r["type"] == "required_reviewers"]
    require(len(rules) == 1 and len(rules[0]["reviewers"]) == 1, "Require one owner reviewer")
    reviewer = rules[0]["reviewers"][0]
    require(reviewer["type"] == "User" and reviewer["reviewer"]["login"] == OWNER
            and reviewer["reviewer"]["id"] == 5843963, "Wrong reviewer")
    require(data["deployment_branch_policy"] == {"protected_branches": False, "custom_branch_policies": True}
            and policies["total_count"] == 1 and len(policies["branch_policies"]) == 1, "Restrict branches")
    branch = policies["branch_policies"][0]
    # Older list responses omit type. Only one exact name is allowed and the
    # environment job itself must have been admitted on the exact branch ref.
    require(branch["name"] == BRANCH and branch.get("type", "branch") == "branch", "Wrong deployment branch")
    require(data.get("can_admins_bypass") is not True, "Disable administrator bypass")


def request(env):
    sha, rid, attempt = env["GITHUB_SHA"], env["GITHUB_RUN_ID"], env["GITHUB_RUN_ATTEMPT"]
    require(env["GITHUB_REPOSITORY"] == REPO and env["GITHUB_EVENT_NAME"] == "push"
            and env["GITHUB_REF"] == "refs/heads/" + BRANCH and env["RUNNER_ENVIRONMENT"] == "github-hosted"
            and env["GITHUB_WORKFLOW_REF"] == f"{REPO}/{FLOW}@refs/heads/{BRANCH}"
            and env["GITHUB_ACTOR"] == env["GITHUB_TRIGGERING_ACTOR"] == OWNER
            and env["GITHUB_ACTOR_ID"] == "5843963", "Wrong workflow source or actor")
    require(re.fullmatch("[0-9a-f]{40}", sha) and re.fullmatch("[1-9][0-9]*", rid)
            and re.fullmatch("[1-9][0-9]*", attempt) and int(attempt) >= 2, "Explicit re-run required")
    require(env.get("RUNNER_DEBUG") != "1", "Do not enable debug logging")
    op = env["APPLE_REQUEST"].partition("-")[0]
    require(op in ("csr", "recover", "import", "sign")
            and env["APPLE_REQUEST"] == f"{op}-{rid}-{attempt}", "Set APPLE_REQUEST for this exact attempt")
    return op


def verify_run(run, sha, filename):
    require(run["head_sha"] == sha and run["head_branch"] == BRANCH and run["event"] == "push"
            and run["head_repository"]["full_name"] == REPO and run["repository"]["full_name"] == REPO
            and run["path"] == ".github/workflows/" + filename
            and "[full-ci]" in run["head_commit"]["message"]
            and run["status"] == "completed" and run["conclusion"] == "success"
            and run["run_attempt"] == 1 and type(run["id"]) is int and run["id"] > 0,
            "Require a successful first-attempt full workflow for this SHA")
    return run["id"]


def qualified(sha):
    ids = []
    for filename in RUNS:
        results = api(f"actions/workflows/{filename}/runs?head_sha={sha}&event=push")
        require(results["total_count"] == len(results["workflow_runs"]) == 1, "Missing or ambiguous run")
        ids.append(verify_run(results["workflow_runs"][0], sha, filename))
    return ids


def authorize(env):
    op = request(env)
    sha = env["GITHUB_SHA"]
    require(subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() == sha
            and api("git/ref/heads/" + BRANCH)["object"]["sha"] == sha, "Development branch changed")
    data = environment()
    require(data.get("deployment_branch_policy", {}) and data["deployment_branch_policy"].get("custom_branch_policies"),
            "Configure Selected branches and tags first")
    restrictions(data, api(f"environments/{ENVIRONMENT}/deployment-branch-policies"))
    return op, qualified(sha) if op == "sign" else []


def download(arch, run, sha, dest):
    require(arch in ARCHES, "Unexpected architecture")
    listing = api(f"actions/runs/{run}/artifacts?per_page=100")
    require(listing["total_count"] == len(listing["artifacts"]), "Incomplete CI inventory")
    for kind in ("desktop", "agent"):
        name = f"apple-input-{kind}-{arch}"
        matches = [f for f in listing["artifacts"] if f["name"] == name]
        require(len(matches) == 1, "Missing or ambiguous input")
        row = matches[0]
        require(not row["expired"] and row["workflow_run"]["id"] == run
                and row["workflow_run"]["head_sha"] == sha and type(row["id"]) is int
                and 0 < row["size_in_bytes"] <= 300 * 1024**2, "Invalid source artifact")
        raw = api(f"actions/artifacts/{row['id']}/zip", binary=True)
        require(len(raw) == row["size_in_bytes"] and
                row["digest"] == "sha256:" + hashlib.sha256(raw).hexdigest(), "Actions digest mismatch")
        with (dest / (kind + ".zip")).open("xb") as stream:
            stream.write(raw)
        print("Checked", name, row["id"], row["digest"])


if __name__ == "__main__":
    if sys.argv[1:] == ["registered"]:
        print("GitHub environment", environment()["name"], "exists. No credentials used.")
    else:
        action, runs = authorize(os.environ)
        if sys.argv[1:] == ["plan"]:
            with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as file:
                print("operation=" + action, file=file)
            print("Authorized operation", action, "on", os.environ["GITHUB_SHA"], "CI", runs)
        elif sys.argv[1:] == ["fetch"] and action == "sign":
            folder = Path(os.environ["RUNNER_TEMP"]) / "apple-input"
            folder.mkdir(mode=0o700)
            download(os.environ["MAC_ARCH"], runs[0], os.environ["GITHUB_SHA"], folder)
            (folder / "ci.json").write_text(json.dumps(runs))
        elif sys.argv[1:] != ["check", action]:
            raise ValueError("Unexpected action")
