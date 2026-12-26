#!/usr/bin/env python3
"""Local-only Proxmox VM drill. Defaults to a read-only preflight.

The inventory and API token never travel to GitHub. Not a physical drill.
"""

import argparse
import http.client
import json
import os
import re
import ssl
import stat
import subprocess
import sys
import time
import uuid
from pathlib import Path
from urllib.parse import quote

LAB = Path("/etc/multi-backup")
NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9.-]{0,252}")
MARKER = "mb-ha-lab"
REMOTE = """set -eu
systemd-detect-virt --vm
hostname -s
cat /etc/machine-id /proc/sys/kernel/random/boot_id
sudo -n /usr/bin/cat /sys/class/dmi/id/product_uuid
systemctl is-active --quiet etcd
systemctl is-active --quiet patroni
patronictl -c /etc/multi-backup/patronictl.yml list -f json
"""
ROLES = """SELECT pg_is_in_recovery(),current_setting('synchronous_commit'),
 (SELECT string_agg(r.application_name, ',' ORDER BY r.application_name) FROM pg_stat_replication r JOIN pg_stat_ssl s USING(pid)
 WHERE s.ssl AND r.state='streaming'),
 (SELECT count(*) FROM pg_stat_replication r JOIN pg_stat_ssl s USING(pid)
 WHERE s.ssl AND r.state='streaming' AND r.sync_state IN ('sync','quorum'))"""


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def private(name):
    with os.fdopen(os.open(LAB / name, os.O_RDONLY | os.O_NOFOLLOW)) as f:
        info = os.fstat(f.fileno())
        require(
            info.st_uid == 0
            and stat.S_ISREG(info.st_mode)
            and stat.S_IMODE(info.st_mode) == 0o640
            and info.st_size < 16384,
            "Require a root-owned 0640 lab file",
        )
        return f.read().strip()


def uid(value):
    parsed = uuid.UUID(value)
    require(0 < parsed.int < 2**128 - 1, "Missing UUID")
    return str(parsed)


def inventory(config):
    vms = config["vms"]
    require(
        len(vms) == 3
        and NAME.fullmatch(config["api"])
        and NAME.fullmatch(config["scope"]),
        "Require one Proxmox hostname, a Patroni scope and three guests",
    )
    for v in vms:
        require(
            type(v["id"]) is int
            and 100 <= v["id"] < 1000000000
            and all(
                NAME.fullmatch(v[k]) and ".." not in v[k]
                for k in ("node", "name", "host")
            )
            and v["name"].startswith("mb-lab-")
            and uid(v["uuid"]) == v["uuid"],
            "Invalid or non-lab VM identity",
        )
    for key in ("id", "name", "host", "uuid"):
        require(
            len({str(v[key]).lower() for v in vms}) == 3, "Duplicate guest identity"
        )
    return vms


def wait(label, check, seconds):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        try:
            result = check()
            if result:
                return result
        except (OSError, subprocess.SubprocessError, http.client.HTTPException):
            pass
        time.sleep(3)
    raise RuntimeError("Timeout waiting for " + label)


class Proxmox:
    def __init__(self, host):
        self.host = host
        self.tls = ssl.create_default_context(cafile=str(LAB / "pve-ca.pem"))
        self.token = private("pve-token")
        require(
            re.fullmatch(r"[\w.-]+@[\w.-]+![\w.-]+=[\w.-]+", self.token),
            "Invalid token file",
        )

    def request(self, path, method="GET"):
        conn = http.client.HTTPSConnection(
            self.host, 8006, context=self.tls, timeout=10
        )
        try:
            conn.request(
                method,
                "/api2/json/nodes/" + path,
                headers={"Authorization": "PVEAPIToken=" + self.token},
            )
            response = conn.getresponse()
            require(
                response.status == 200,
                f"Proxmox HTTP {response.status}, check lab permissions",
            )
            return json.loads(response.read(262144))["data"]
        finally:
            conn.close()

    def state(self, vm):
        prefix = f"{vm['node']}/qemu/{vm['id']}/"
        cfg = self.request(prefix + "config?current=1")
        live = self.request(prefix + "status/current")
        ids = re.findall(r"(?:^|,)uuid=([^,]+)", cfg.get("smbios1", ""))
        require(
            len(ids) == 1
            and uid(ids[0]) == vm["uuid"]
            and cfg.get("name") == live.get("name") == vm["name"]
            and int(live["vmid"]) == vm["id"]
            and MARKER in re.split(r"[,; ]+", cfg.get("tags", ""))
            and not (
                cfg.get("lock")
                or live.get("lock")
                or int(cfg.get("template", 0))
                or int(live.get("ha", {}).get("managed", 0))
            ),
            "Refused changed, locked, HA-managed, unmarked or mismatched guest",
        )
        return live["status"]

    def power(self, vm, op):
        require(
            op in ("stop", "start")
            and self.state(vm) == ("running" if op == "stop" else "stopped"),
            "Unexpected power state or operation",
        )
        node = vm["node"]
        task = self.request(f"{node}/qemu/{vm['id']}/status/{op}", "POST")
        require(
            isinstance(task, str)
            and task.startswith(f"UPID:{node}:")
            and f":qm{op}:{vm['id']}:" in task,
            "Unexpected Proxmox task",
        )

        def done():
            row = self.request(f"{node}/tasks/{quote(task, safe='')}/status")
            if row["status"] != "stopped":
                return False
            require(row.get("exitstatus") == "OK", "Proxmox task failed")
            return True

        wait(op + " task", done, 100)
        expected = "stopped" if op == "stop" else "running"
        wait("guest " + expected, lambda: self.state(vm) == expected, 60)


def ssh(vm, command, stdin=""):
    result = subprocess.run(
        [
            "ssh",
            "-oBatchMode=yes",
            "-oStrictHostKeyChecking=yes",
            "-oConnectTimeout=5",
            "-oForwardAgent=no",
            "-oClearAllForwardings=yes",
            vm["host"],
            command,
        ],
        input=stdin,
        text=True,
        capture_output=True,
        timeout=20,
        check=True,
    )
    require(len(result.stdout) < 65536, "Unexpected SSH output")
    return result.stdout.strip()


WITNESS_INSERT = "INSERT INTO public.mb_vm_witness(id) VALUES (:'witness')"
WITNESS_COUNT = "SELECT count(*) FROM public.mb_vm_witness WHERE id=:'witness'"


def sql(vm, query, witness=None):
    binding = ""
    if query in (WITNESS_INSERT, WITNESS_COUNT):
        require(
            isinstance(witness, str) and re.fullmatch(r"[a-f0-9]{32}", witness),
            "Invalid witness identifier",
        )
        # psql quotes :'witness' as a literal. Keep identifiers off the command line.
        binding = "\\set witness " + witness + "\n"
    else:
        require(query == ROLES and witness is None, "Unexpected probe")
    return ssh(
        vm,
        "psql -XAtq -h /var/run/postgresql -p 5432 -d postgres -v ON_ERROR_STOP=1",
        binding + "SET statement_timeout='10s';\n" + query + ";\n",
    )


def guest(vm, scope, active):
    virt, name, machine, boot, product, data = ssh(vm, "sh -s", REMOTE).split("\n", 5)
    require(
        virt in ("kvm", "qemu") and name == vm["name"] and uid(product) == vm["uuid"],
        "SSH guest does not match the Proxmox identity",
    )
    rows = json.loads(data)
    if len(rows) != len(active) or {r["Member"] for r in rows} != active:
        return None
    if any(
        r["Cluster"] != scope or r["State"].lower() not in ("running", "streaming")
        for r in rows
    ):
        return None
    leaders = [r["Member"] for r in rows if r["Role"].lower() in ("leader", "primary")]
    require(len(leaders) <= 1, "Multiple Patroni primaries")
    if not leaders:
        return None
    pg, mode, streams, sync = sql(vm, ROLES).split("|")
    primary = name == leaders[0]
    if pg != ("f" if primary else "t"):
        return None
    if primary and (
        mode != "remote_apply"
        or sorted(streams.split(",")) != sorted(active - {name})
        or int(sync) < 1
    ):
        return None
    require(
        uid(machine) != uid(Path("/etc/machine-id").read_text().strip()),
        "Observer must be outside the three guests",
    )
    return leaders[0], uid(machine), uid(boot)


def snapshot(api, vms, scope):
    active = {v["name"] for v in vms}
    result = {}
    for vm in vms:
        require(api.state(vm) == "running", "Expected running lab guest")
        row = guest(vm, scope, active)
        if not row:
            return None
        result[vm["name"]] = row
    if len({r[0] for r in result.values()}) != 1:
        return None
    for i in (1, 2):
        require(
            len({r[i] for r in result.values()}) == len(vms),
            "Cloned machine or boot identity",
        )
    return result


def drill(api, vms, scope, execute=None, manual=False):
    before = snapshot(api, vms, scope)
    require(before, "Inconsistent membership, role, synchronous replay or TLS")
    leader = next(iter(before.values()))[0]
    old = next(v for v in vms if v["name"] == leader)
    peers = [v for v in vms if v != old]
    print(f"VM LAB primary {leader} on {old['node']} VMID {old['id']}", flush=True)
    if execute is None:
        print("PASS read-only preflight only")
        return
    require(execute == old["id"], "Only the confirmed current primary is eligible")

    def witness(writer, targets):
        nonce = uuid.uuid4().hex
        sql(writer, WITNESS_INSERT, nonce)
        wait(
            "witness on active guests",
            lambda: all(sql(v, WITNESS_COUNT, nonce) == "1" for v in targets),
            60,
        )
        return nonce

    check = witness(old, vms)
    require(snapshot(api, vms, scope) == before, "Cluster changed before stop")
    print("Witness present on three guests", flush=True)
    require(api.state(old) == "running", "Guest changed before stop")
    if manual:
        print(f"Operator: STOP only VMID {execute} now", flush=True)
        wait("operator stop", lambda: api.state(old) == "stopped", 120)
    else:
        api.power(old, "stop")
    print(f"Confirmed VMID {execute} stopped. Checking election.", flush=True)

    def elected():
        require(api.state(old) == "stopped", "Unexpected old primary restart")
        pair = snapshot(api, peers, scope)
        if not pair or not all(sql(v, WITNESS_COUNT, check) == "1" for v in peers):
            return None
        require(
            all(pair[k][1:] == before[k][1:] for k in pair), "Unexpected peer reboot"
        )
        return next(iter(pair.values()))[0]

    successor = wait("surviving primary and witness", elected, 180)
    require(elected() == successor, "Unstable election")
    writer = next(v for v in peers if v["name"] == successor)
    second = witness(writer, peers)
    require(elected() == successor, "Leader changed after second witness")
    print(f"Surviving primary {successor} has both witnesses", flush=True)
    require(api.state(old) == "stopped", "Guest changed before start")
    if manual:
        print(f"Operator: START VMID {execute} now", flush=True)
        wait("operator start", lambda: api.state(old) == "running", 120)
    else:
        api.power(old, "start")

    def recovered():
        after = snapshot(api, vms, scope)
        if not after or after[leader][0] != successor:
            return False
        for key, (_, machine, boot) in after.items():
            require(
                machine == before[key][1]
                and (boot != before[key][2]) == (key == leader),
                "Machine or boot evidence inconsistent",
            )
        return all(
            sql(v, WITNESS_COUNT, nonce) == "1"
            for nonce in (check, second)
            for v in vms
        )

    wait("old primary rejoining as replica", recovered, 300)
    print("PASS VM-only failover, witness and replica recovery")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--operator-vmid", type=int, help="operator uses the Proxmox UI")
    mode.add_argument(
        "--power-vmid", type=int, help="perform API stop/start on this disposable VM"
    )
    args = parser.parse_args()
    require(
        os.geteuid() != 0 and not os.getenv("CI") and not os.getenv("GITHUB_ACTIONS"),
        "Dedicated unprivileged local observer required",
    )
    for folder in (LAB, LAB.parent):
        info = folder.lstat()
        require(
            stat.S_ISDIR(info.st_mode)
            and info.st_uid == 0
            and not info.st_mode & 0o022,
            "Lab directory must be protected by root",
        )
    ca = (LAB / "pve-ca.pem").lstat()
    require(
        stat.S_ISREG(ca.st_mode) and ca.st_uid == 0 and not ca.st_mode & 0o022,
        "Lab CA must be protected by root",
    )
    config = json.loads(private("proxmox-ha-lab.json"))
    vms = inventory(config)
    choice = args.operator_vmid if args.operator_vmid is not None else args.power_vmid
    if choice is not None:
        require(
            choice in {v["id"] for v in vms} and sys.stdin.isatty(),
            "Invalid VM or no terminal",
        )
        token = f"STOP-START-LAB-VM-{choice}"
        require(
            input(f"Data loss possible. Type {token} to authorize this trial: ")
            == token,
            "Authorization denied",
        )
    drill(
        Proxmox(config["api"]),
        vms,
        config["scope"],
        choice,
        args.operator_vmid is not None,
    )


if __name__ == "__main__":
    try:
        main()
    except (
        RuntimeError,
        ValueError,
        KeyError,
        TypeError,
        OSError,
        subprocess.SubprocessError,
        http.client.HTTPException,
        KeyboardInterrupt,
    ) as exc:
        # Never blindly retry a POST or boot a stale writer after an ambiguous failure.
        print(
            "FAIL",
            str(exc) if isinstance(exc, RuntimeError) else type(exc).__name__,
            "Check VM tasks, power and fencing locally before recovery.",
            file=sys.stderr,
        )
        sys.exit(1)
