"""Loopback-free lab tests. Do not contact SSH, PostgreSQL or Proxmox."""

import importlib.util
import io
import json
import unittest
import uuid
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import Mock, patch

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/ci/ha-three-vm-proxmox.py"
spec = importlib.util.spec_from_file_location("proxmox_lab", SCRIPT)
lab = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lab)


class WitnessBinding(unittest.TestCase):
    def test_only_bounded_parameters_on_stdin(self):
        token = uuid.uuid4().hex
        with patch.object(lab, "ssh") as ssh:
            for query in (lab.WITNESS_INSERT, lab.WITNESS_COUNT):
                lab.sql({}, query, token)
                _, command, data = ssh.call_args.args
                self.assertNotIn(token, command)
                self.assertEqual(data.count(token), 1)
                self.assertTrue(data.startswith("\\set witness " + token + "\n"))
                self.assertIn(":'witness'", data)
                self.assertTrue(data.endswith(query + ";\n"))

    def test_rejects_malformed_witness_and_unknown_query_before_ssh(self):
        with patch.object(lab, "ssh") as ssh:
            for token in (None, "0" * 31, "a" * 33, "b" * 32 + "\n", "'"):
                with self.assertRaises(RuntimeError):
                    lab.sql({}, lab.WITNESS_INSERT, token)
            with self.assertRaises(RuntimeError):
                lab.sql({}, "unexpected", uuid.uuid4().hex)
            ssh.assert_not_called()


def fixture():
    return {
        "api": "pve.invalid",
        "scope": "mb-lab",
        "vms": [
            {
                "node": "pve1",
                "id": i + 700,
                "name": f"mb-lab-{i}",
                "host": f"guest{i}",
                "uuid": str(uuid.UUID(int=i)),
            }
            for i in [1, 2, 3]
        ],
    }


class Drill(unittest.TestCase):
    def setUp(self):
        self.vms = lab.inventory(fixture())
        self.old = self.vms[0]
        self.api = Mock()
        self.api.state.return_value = "running"
        self.start = {v["name"]: ("mb-lab-1", i, i + 9) for i, v in enumerate(self.vms)}
        self.pair = {k: ("mb-lab-2", m, b) for k, (_, m, b) in self.start.items() if m}
        self.final = dict(self.pair, **{"mb-lab-1": ("mb-lab-2", 0, 44)})
        self.views = [
            self.start,
            self.start,
            self.pair,
            self.pair,
            self.pair,
            self.final,
        ]
        self.api.power.side_effect = lambda v, op: setattr(
            self.api.state, "return_value", "stopped" if op == "stop" else "running"
        )
        self.sql = self.enterContext(patch.object(lab, "sql", return_value="1"))
        self.enterContext(redirect_stdout(io.StringIO()))

    def run_lab(self, vmid=701, manual=False):
        with patch.object(lab, "snapshot", side_effect=self.views):
            lab.drill(self.api, self.vms, "mb-lab", vmid, manual)

    def test_inventory_template(self):
        template = SCRIPT.parents[2] / "packaging/ha/proxmox-ha-lab.json.example"
        self.assertEqual(len(lab.inventory(json.loads(template.read_text()))), 3)

    def test_preflight_has_no_side_effect(self):
        self.run_lab(None)
        self.sql.assert_not_called()
        self.api.power.assert_not_called()

    def test_correct_primary_and_rejoin(self):
        self.run_lab()
        self.assertEqual(
            [(c.args[0]["id"], c.args[1]) for c in self.api.power.call_args_list],
            [(701, "stop"), (701, "start")],
        )
        self.assertEqual(
            [
                c.args[0]["id"]
                for c in self.sql.call_args_list
                if c.args[1].startswith("INSERT")
            ],
            [701, 702],
        )

    def test_operator_without_api_write(self):
        self.api.state.side_effect = [
            "running",
            "stopped",
            "stopped",
            "stopped",
            "stopped",
            "stopped",
            "running",
        ]
        self.run_lab(manual=True)
        self.api.power.assert_not_called()

    def test_new_data_must_reach_returning_guest(self):
        writes = []

        def readback(vm, query, nonce):
            if query.startswith("INSERT"):
                writes.append(nonce)
            elif (
                len(writes) == 2 and vm is self.old and nonce == writes[1]
            ):
                return "0"
            return "1"

        self.sql.side_effect = readback

        def once(label, check, seconds):
            value = check()
            if not value:
                raise RuntimeError(label)
            return value

        with (
            patch.object(lab, "wait", side_effect=once),
            self.assertRaisesRegex(RuntimeError, "rejoining"),
        ):
            self.run_lab()

    def test_invalid_operation_cannot_post(self):
        api = object.__new__(lab.Proxmox)
        api.request = Mock()
        with self.assertRaises(RuntimeError):
            api.power(self.old, "reset")
        api.request.assert_not_called()

    def test_failed_or_wrong_task_does_not_count(self):
        for vmid in (701, 702):
            api = object.__new__(lab.Proxmox)
            api.state = Mock(return_value="running")
            api.request = Mock(
                side_effect=[
                    f"UPID:pve1:01:02:03:qmstop:{vmid}:user@pve:",
                    {"status": "stopped", "exitstatus": "failed"},
                ]
            )
            with self.assertRaises(RuntimeError):
                api.power(self.old, "stop")
            self.assertEqual(api.request.call_count, 2 if vmid == 701 else 1)

    def test_no_redirect_or_token_in_error(self):
        api = object.__new__(lab.Proxmox)
        api.host = "pve.invalid"
        api.token = "test-only"
        api.tls = object()
        with patch.object(lab.http.client, "HTTPSConnection") as factory:
            conn = factory.return_value
            conn.getresponse.return_value.status = 302
            with self.assertRaisesRegex(RuntimeError, "HTTP 302") as failure:
                api.request("pve1/qemu/701/status/current")
            self.assertNotIn(api.token, str(failure.exception))
            conn.request.assert_called_once()
            conn.close.assert_called_once()

    def test_wrong_primary(self):
        with self.assertRaises(RuntimeError):
            self.run_lab(702)
        self.sql.assert_not_called()
        self.api.power.assert_not_called()

    def test_changed_leader(self):
        self.views[1] = self.final
        with self.assertRaisesRegex(RuntimeError, "changed"):
            self.run_lab()
        self.api.power.assert_not_called()

    def test_stale_witness_or_missing_copy(self):
        self.sql.return_value = "0"
        with (
            patch.object(lab.time, "monotonic", side_effect=[0, 1, 100]),
            patch.object(lab.time, "sleep"),
            self.assertRaisesRegex(RuntimeError, "witness"),
        ):
            self.run_lab()
        self.api.power.assert_not_called()

    def test_do_not_restart_without_election(self):
        self.views[2] = None
        with (
            patch.object(lab.time, "monotonic", side_effect=[0, 1, 2, 3, 200]),
            patch.object(lab.time, "sleep"),
            self.assertRaisesRegex(RuntimeError, "surviving"),
        ):
            self.run_lab()
        self.api.power.assert_called_once_with(self.old, "stop")

    def test_reboot_proof_required(self):
        self.final["mb-lab-1"] = ("mb-lab-2", 0, 9)
        with self.assertRaisesRegex(RuntimeError, "boot"):
            self.run_lab()

    def test_identity_change_or_wrong_target(self):
        for key in ["name", "uuid", "host", "id"]:
            cfg = fixture()
            cfg["vms"][1][key] = self.old[key]
            with self.subTest(key=key), self.assertRaises(RuntimeError):
                lab.inventory(cfg)

    def test_vm_attestation(self):
        api = object.__new__(lab.Proxmox)
        cfg = {
            "smbios1": "uuid=" + self.old["uuid"],
            "name": self.old["name"],
            "tags": "mb-ha-lab;test",
        }
        live = {"name": self.old["name"], "vmid": 701, "status": "running"}
        for change in (
            {"tags": "mb-ha-lab-other"},
            {"lock": "migrate"},
            {"template": 1},
            {"smbios1": "uuid=" + self.vms[2]["uuid"]},
            {"name": "real"},
        ):
            api.request = Mock(side_effect=[cfg | change, live])
            with self.assertRaises(RuntimeError):
                api.power(self.old, "stop")
            self.assertTrue(all(len(c.args) == 1 for c in api.request.call_args_list))
        api.request = Mock(side_effect=[cfg, live | {"ha": {"managed": 1}}])
        with self.assertRaises(RuntimeError):
            api.power(self.old, "stop")

    def test_status_task_and_post(self):
        api = object.__new__(lab.Proxmox)
        api.state = Mock(side_effect=["running", "stopped"])
        api.request = Mock(
            side_effect=[
                "UPID:pve1:01:02:03:qmstop:701:user@pve:",
                {"status": "stopped", "exitstatus": "OK"},
            ]
        )
        api.power(self.old, "stop")
        self.assertEqual(
            api.request.call_args_list[0].args, ("pve1/qemu/701/status/stop", "POST")
        )
        self.assertIn("tasks/UPID%3A", api.request.call_args_list[1].args[0])

    def test_ambiguous_request_never_retried(self):
        api = object.__new__(lab.Proxmox)
        api.state = Mock(return_value="running")
        api.request = Mock(side_effect=TimeoutError)
        with self.assertRaises(TimeoutError):
            api.power(self.old, "stop")
        api.request.assert_called_once()

    def test_tls_and_guest_binding(self):
        names = {v["name"] for v in self.vms}
        members = [
            {
                "Cluster": "mb-lab",
                "Member": v["name"],
                "Role": "Leader" if i == 0 else "Replica",
                "State": "running",
            }
            for i, v in enumerate(self.vms)
        ]
        raw = "\n".join(
            [
                "kvm",
                self.old["name"],
                uuid.uuid4().hex,
                str(uuid.uuid4()),
                self.old["uuid"],
                json.dumps(members),
            ]
        )
        with (
            patch.object(lab.Path, "read_text", return_value=uuid.uuid4().hex),
            patch.object(lab, "ssh", return_value=raw) as ssh,
        ):
            self.sql.return_value = "f|remote_apply|mb-lab-2,mb-lab-3|1"
            self.assertEqual(lab.guest(self.old, "mb-lab", names)[0], self.old["name"])
            for state in (
                "t|remote_apply|mb-lab-2,mb-lab-3|1",
                "f|on|mb-lab-2,mb-lab-3|1",
                "f|remote_apply|mb-lab-2,mb-lab-2|2",
                "f|remote_apply|mb-lab-2,mb-lab-3|0",
            ):
                self.sql.return_value = state
                self.assertIsNone(lab.guest(self.old, "mb-lab", names))
            ssh.return_value = raw.replace(self.old["uuid"], self.vms[1]["uuid"])
            with self.assertRaises(RuntimeError):
                lab.guest(self.old, "mb-lab", names)


if __name__ == "__main__":
    unittest.main()
