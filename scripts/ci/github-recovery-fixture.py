#!/usr/bin/env python3
"""Disconnected GitHub API double backed by two real local bare repositories.

Copied next to the throwaway repositories. The signed release plugin, CLI and
broker are unchanged. Test-specific URLs and grants are valid only in this lab.
"""
import json
import os
from pathlib import Path
import subprocess
import sys

LAB = Path(__file__).resolve().parent
USER = {"id": 401, "login": "mb-fixture", "type": "User"}
SOURCE = "mb-fixture/mb-field-source"
TARGET = "mb-fixture/restored-field-631-1"
GIT = "/usr/lib/git-core/git"


def require(condition):
    if not condition:
        raise SystemExit(1)


def pinned(role):
    return os.environ.get("GH_TOKEN") == (LAB / role).read_text().strip()


def repository(name, ident):
    return {"id": ident, "owner": USER, "full_name": name,
            "private": True, "visibility": "private"}


def api(args):
    require(args[:4] == ["api", "--hostname", "github.com", "--method"])
    method, route = args[4:6]
    extra = args[6:]
    if method == "GET" and route == "/user":
        require(not extra and (pinned("read") or pinned("write")))
        return USER
    if method == "GET" and route == "/repos/" + SOURCE:
        require(not extra and pinned("read"))
        return repository(SOURCE, 511)
    require(pinned("write"))
    target = LAB / "target.git"
    disabled = LAB / "disabled"
    if method == "POST" and route == "/user/repos":
        require(extra == ["--input", "-"])
        require(json.load(sys.stdin) == {
            "name": TARGET.split("/")[1], "private": True, "auto_init": False,
            "has_issues": False, "has_projects": False, "has_wiki": False,
        })
        if target.exists():
            (LAB / "duplicate").touch(exist_ok=False)
            raise SystemExit(1)
        target.mkdir(mode=0o700)
        subprocess.run([GIT, "init", "--bare", "--template=", "-q", str(target)],
                       check=True, env={"PATH": "/usr/bin:/bin", "GIT_CONFIG_NOSYSTEM": "1"})
        return repository(TARGET, 612)
    if method == "GET" and route == "/repos/" + TARGET:
        if not target.exists():
            require(extra == ["--include"])
            print("HTTP/2.0 404 Not Found")
            raise SystemExit(1)
        require(not extra)
        return repository(TARGET, 612)
    require(target.is_dir() and route == "/repos/" + TARGET + "/actions/permissions")
    if method == "PUT":
        require(extra == ["--input", "-"] and json.load(sys.stdin) == {"enabled": False})
        disabled.touch(exist_ok=False)
        return None
    require(method == "GET" and not extra)
    return {"enabled": not disabled.is_file()}


def git(args):
    # Only the two exact test URLs can reach the bare repositories.
    for i, value in enumerate(args):
        if value == "https://github.com/" + SOURCE + ".git":
            require(pinned("read") and "push" not in args)
            args[i] = (LAB / "source.git").as_uri()
        elif value == "https://github.com/" + TARGET + ".git":
            require(pinned("write") and (LAB / "disabled").is_file())
            args[i] = (LAB / "target.git").as_uri()
            if "push" in args:
                require("--atomic" in args)
                require("--force-with-lease=refs/heads/main:" in args)
                require("--force-with-lease=refs/tags/example:" in args)
                (LAB / "pushed").touch(exist_ok=False)
        elif value == "lfs.url=https://github.com/" + SOURCE + ".git/info/lfs":
            require(pinned("read"))
            args[i] = "lfs.url=" + (LAB / "source.git").as_uri()
        else:
            require("https://" not in value)
    os.environ.pop("GH_TOKEN", None)
    os.environ["GIT_ALLOW_PROTOCOL"] = "file"
    os.execv(GIT, [GIT, *args])


if __name__ == "__main__":
    require(LAB.name.startswith("mb-gh-lab."))
    helper, *arguments = sys.argv[1:]
    if helper == "git":
        git(arguments)
    require(helper == "gh")
    print(json.dumps(api(arguments)))
