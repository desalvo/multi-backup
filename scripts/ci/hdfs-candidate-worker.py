#!/usr/bin/env python3
"""Disposable pre-admission native worker observer. No request/body logging."""
import json
import os
import pathlib
import socket
import subprocess
import sys

PHASES = ["plugin_command", "backup", "restore", "backup_input", "backup_output",
          "restore_input", "restore_output", "module_probe", "authorization",
          "launch", "verify", "timeout", "transfer", "cleanup", "manual",
          "request_head", "request_get", "request_put", "lock", "integrity", "worker_crash"]
OUTCOMES = ["started", "success", "failed", "interrupted"]


def main():
    if os.environ.get("GITHUB_ACTIONS") != "true" or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        raise RuntimeError("Disposable hosted fixture only")
    if len(sys.argv) != 4 or sys.argv[3] not in ("b-out", "r-out"):
        raise RuntimeError("Exact pre-admission worker arguments required")
    host, lib = map(pathlib.Path, sys.argv[1:3])
    if not host.is_absolute() or not lib.is_absolute() or lib.name != "plugin.so":
        raise RuntimeError("Expected installed fixture module")
    reader, writer = socket.socketpair(socket.AF_UNIX, socket.SOCK_DGRAM)
    reader.setblocking(False)
    # This process owns FD 198. No descriptor passed to an external helper.
    if reader.fileno() == 198 or writer.fileno() == 198:
        raise RuntimeError("Unexpected descriptor collision")
    os.dup2(writer.fileno(), 198, inheritable=True)
    env = {"PATH": "/usr/sbin:/usr/bin:/sbin:/bin", "LC_ALL": "C",
           "MB_INTERNAL_WORKER_DIAGNOSTICS_V1": "1"}
    try:
        # timeout supervises the whole process group, as in the previous lab.
        result = subprocess.run(["/usr/bin/timeout", "--kill-after=5s", "240s",
                                 str(host), str(lib), "--task-v2", sys.argv[3]],
                                stdin=sys.stdin.buffer, stdout=sys.stdout.buffer,
                                stderr=subprocess.DEVNULL, env=env, pass_fds=(198,),
                                timeout=250, check=False)
    finally:
        os.close(198)
        writer.close()
    events = []
    for _ in range(129):
        try:
            frame = reader.recv(9)
        except BlockingIOError:
            break
        if (len(frame) != 8 or frame[7] != 0xA7 or
                not 1 <= frame[0] <= len(PHASES) or not 1 <= frame[1] <= len(OUTCOMES)):
            raise RuntimeError("Invalid bounded worker telemetry")
        events.append({"phase": PHASES[frame[0] - 1], "outcome": OUTCOMES[frame[1] - 1]})
    reader.close()
    if len(events) > 128:
        raise RuntimeError("Excess worker telemetry")
    print("HDFS typed worker phases: " + json.dumps(events), file=sys.stderr)
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())
