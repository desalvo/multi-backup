"""Run a native Windows agent and CLI against a disposable Linux PG16 service."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import time

CASES = frozenset("""
untrusted push pull revoked_queued changed_queued revoked device expired reissued altered
short collision during during_lease empty lost lost_push check_extended check_ceiling
check_reply check_local check_remote check_link check_device check_profile check_owner
check_local_acl check_local_link check_pin check_path check_source check_server_mode check_server_symlink check_server_spool
""".split())
COMPARE = {case for case in CASES if case.startswith("check_")} | {"lost", "lost_push", "empty", "during_lease"}
LOCAL = frozenset({"check_local_acl", "check_local_link"})
MATCH = {"lost", "lost_push", "empty", "check_extended"}


def require(condition, reason):
    if not condition:
        raise RuntimeError(reason)


def validate_request(folder, request):
    case = request["case"]
    require(case in CASES, "Unknown fixture")
    require(re.fullmatch("[a-f0-9]{64}", request["backup"]), "Invalid backup")
    if folder == case + "-upload":
        require(re.fullmatch("agent[a-f0-9]{32}", request["agent"]), "Invalid identity")
        require(type(request["port"]) is int and 0 < request["port"] <= 65535, "Invalid port")
        return "upload"
    require(case in COMPARE and folder == case + "-compare", "Unexpected comparison")
    return "compare"


def check_comparison(case, previous, current, ok, output):
    require(case in COMPARE and previous > 0, "Invalid comparison")
    increment = 0 if case in LOCAL else 1
    require(current == previous + increment, "Unexpected number of signed comparisons")
    require(ok == (case in MATCH), "Unexpected native reconciliation status")
    require(ok or not output, "Refusal disclosed output")


def run_case(channel, args):
    request = json.loads((channel / "request.json").read_bytes())
    phase = validate_request(channel.name, request)
    case, backup = request["case"], request["backup"]
    print(f"Native Windows {case} {phase}", flush=True)
    root = args.lab / case
    local = root / ("pending-afs-" + backup + ".age")
    config = root / "agent.json"
    env = dict(os.environ, SSL_CERT_FILE=str(root / "trust.pem"))
    if phase == "upload":
        root.mkdir()
        for name in ("key", "token", "daily.json", local.name, "trust.pem"):
            src = channel / name
            require(src.is_file() and not src.is_symlink() and 0 < src.stat().st_size <= 65536, "Bad fixture")
            shutil.copyfile(src, root / name)
        agent, port = request["agent"], request["port"]
        (root / ".backup-slot-000.lock").touch(exist_ok=False)
        config.write_text(json.dumps(dict(agent_id=agent, user="operator",
            server_url=f"https://127.0.0.1:{port}", signing_key=str(root / "key"),
            token_file=str(root / "token"), sequence_file=str(root / "sequence"),
            profiles_dir=str(root), spool_dir=str(root))), encoding="utf-8")
        env.update(MB_TEST_DIR=str(root), MB_TEST_AGENT=agent, MB_TEST_CASE=case,
                   MB_TEST_PORT=str(port), MB_TEST_BACKUP=backup)
        cmd = [args.test, "--ignored", "--exact", "tests::loopback_agent_upload", "--nocapture"]
    else:
        # Only the test harness provisions credentials. The agent still
        # rejects any untrusted file or ACL before accessing the network.
        subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-File",
                        Path(__file__).with_name("windows-unix-acl.ps1")],
                       env=dict(env, MB_WINDOWS_CASE=str(root),
                                MB_TEST_ACL_FILE=local.name if case == "check_local_acl" else ""),
                       check=True, timeout=30)
        previous = int((root / "sequence").read_text(encoding="ascii"))
        if case == "check_local_link":
            alias = root / "second-name.age"
            os.link(local, alias)
            require(local.stat().st_nlink == 2 and local.samefile(alias), "Missing NTFS alias")
        if case == "check_local":
            data = bytearray(local.read_bytes())
            data[-1] ^= 1
            local.write_bytes(data)
        cmd = [args.cli, "reconcile", "--config", config, "--profile", "daily", "--backup-id", backup]
        if case in {"check_extended", "check_ceiling"}:
            cmd.extend(["--server-seconds", "900" if case == "check_extended" else "901"])
    before = local.read_bytes()
    result = subprocess.run(cmd, env=env, capture_output=True, timeout=60, check=False)
    ok = result.returncode == 0
    retained = phase == "compare" or case not in {"push", "pull"}
    require(local.exists() == retained, "Unexpected spool state")
    if retained:
        require(local.read_bytes() == before, "Ciphertext changed")
    if phase == "upload":
        require(ok and b"MB_AGENT_FIXTURE_OK" in result.stdout, "Native Windows upload test failed")
    else:
        check_comparison(case, previous, int((root / "sequence").read_text(encoding="ascii")),
                         ok, result.stdout)
        if case == "check_local_link":
            require(local.stat().st_nlink == 2 and local.samefile(alias), "NTFS alias changed")
    report = dict(case=case, phase=phase, success=ok, retained=retained,
                  sequence=int((root / "sequence").read_text(encoding="ascii")),
                  sha256=hashlib.sha256(before).hexdigest(),
                  stdout=result.stdout.decode("utf8") if phase == "compare" else "")
    (channel / "result.json").write_text(json.dumps(report), encoding="utf8")
    (channel / "complete").touch(exist_ok=False)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--lab", required=True, type=Path)
    parser.add_argument("--test", required=True, type=Path)
    parser.add_argument("--cli", required=True, type=Path)
    args = parser.parse_args()
    require(os.name == "nt" and re.fullmatch("mb-ci-[0-9a-f]{32}", args.lab.name), "Not a Windows lab")
    require(args.test.is_file() and args.cli.is_file(), "Missing Windows executable")
    exchange = args.lab / "exchange"
    exchange.mkdir()
    guest = ["wsl.exe", "-d", args.lab.name, "-u", "root", "--exec", "/bin/bash",
             "/opt/guest.sh", "/mnt/c/" + args.lab.name + "/exchange", os.environ["GITHUB_SHA"]]
    expected = {case + "-upload" for case in CASES} | {case + "-compare" for case in COMPARE}
    done = set()
    guest_process = subprocess.Popen(guest, cwd=args.lab, stdin=subprocess.DEVNULL)
    try:
        until = time.monotonic() + 600
        while guest_process.poll() is None:
            require(time.monotonic() < until, "Linux fixture timed out")
            for marker in exchange.glob("*/ready"):
                channel = marker.parent
                if channel.name not in done:
                    require(channel.name in expected, "Unexpected request")
                    run_case(channel, args)
                    done.add(channel.name)
            time.sleep(0.1)
        require(guest_process.returncode == 0 and (exchange / "server-ok").is_file(), "PG16 server rejected results")
        require(done == expected and len(CASES) == 34, "Incomplete native coverage")
    finally:
        if guest_process.poll() is None:
            guest_process.terminate()
            guest_process.wait(timeout=20)
    evidence = dict(source_commit=os.environ["GITHUB_SHA"], cases=sorted(CASES),
                    run_id=os.environ["GITHUB_RUN_ID"], run_attempt=os.environ["GITHUB_RUN_ATTEMPT"],
                    comparisons=sorted(COMPARE), local_denials=sorted(LOCAL), matches=sorted(MATCH), platform="windows-native-linux-pg16",
                    agent_sha256=hashlib.sha256(args.cli.read_bytes()).hexdigest())
    with Path("windows-unix.json").open("x", encoding="ascii") as output:
        json.dump(evidence, output, sort_keys=True)
    print("Windows to Linux PG16 acceptance passed", len(CASES), len(COMPARE))


if __name__ == "__main__":
    main()
