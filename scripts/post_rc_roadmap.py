"""Future catalogue is deliberately separate from current runtime and readiness."""
import json
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def load_roadmap():
    plan=json.loads((ROOT/"docs/POST_RC_EXPANSION_ROADMAP.json").read_text(encoding="utf-8"))
    rows=plan["proposals"]
    assert len(rows)==45 and len({p["id"] for p in rows})==45
    assert len(plan["shared_capabilities"])==10
    assert all(p["role_status"]==dict.fromkeys(p["roles"],"planned") and not p["production_qualified"] and p["evidence"] is None for p in rows)
    return plan
