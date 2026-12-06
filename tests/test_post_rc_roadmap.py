import json
from pathlib import Path
import unittest
ROOT=Path(__file__).resolve().parents[1]
class Roadmap(unittest.TestCase):
    def test_inventory(self):
        plan=json.loads((ROOT/"docs/POST_RC_EXPANSION_ROADMAP.json").read_text())
        current=json.loads((ROOT/"docs/PLUGIN_DYNAMIC_MIGRATION.json").read_text())["providers"]
        rows=plan["proposals"];ids={p["id"] for p in rows}
        self.assertEqual(len(current),90)
        self.assertEqual(sum(len(p["roles"]) for p in current),284)
        self.assertEqual(len(rows),70)
        self.assertEqual(len(ids),70)
        self.assertFalse(ids & {p["id"] for p in current})
        self.assertEqual(sum(len(p["roles"]) for p in rows),154)
        for tranche in plan["tranches"]:
            selected=[p for p in rows if p["tranche"]==tranche["tranche"]]
            self.assertEqual(len(selected),tranche["providers"])
            self.assertEqual(sum(len(p["roles"]) for p in selected),tranche["roles"])
            self.assertTrue(all(p["release"]==tranche["target_release"] for p in selected))
        for p in rows:
            self.assertEqual(p["role_status"],dict.fromkeys(p["roles"],"planned"))
            self.assertFalse(p["production_qualified"])
            self.assertIsNone(p["evidence"])
            self.assertEqual(p["implementation"],"independent_signed_dynamic_only")
            self.assertTrue(p["design"] and p["acceptance"] and p["exclusions"])
        self.assertEqual(len(plan["shared_capabilities"]),11)
        self.assertTrue(all(p["status"]=="planned" and not p["production_qualified"] for p in plan["shared_capabilities"]))
        identity=[p for p in rows if p["tranche"]==7]
        self.assertEqual(len(identity),25)
        self.assertTrue({"bitwarden","vaultwarden","privacyidea","proton-authenticator"}<=ids)
        self.assertTrue(all(p["authentication"]=="shared-auth-mfa-broker" for p in identity))
        self.assertTrue(all(p["feasibility_gate"] for p in identity))
        self.assertTrue(any(p["id"]=="shared-auth-mfa-broker" for p in plan["shared_capabilities"]))
if __name__=="__main__":unittest.main()
