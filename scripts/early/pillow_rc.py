"""Bundle an inert, digest-pinned Pillow wheel. No installation or import."""
import hashlib
import io
import json
from pathlib import Path
import re
import subprocess
import sys
import zipfile

PINS = Path(__file__).with_name("pillow.json")
NAME = "Pillow-13.0.0.zip"
NOTICE = Path(__file__).with_name("PILLOW-NOTICE.txt").read_text(encoding="utf-8").encode()



def digest(data):
    return hashlib.sha256(data).hexdigest()


def wrap(name, raw):
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, "w") as archive:
        for path, data in [(name, raw), ("README.txt", NOTICE)]:
            info = zipfile.ZipInfo(path)
            info.create_system = 3
            info.external_attr = 0o100644 << 16
            archive.writestr(info, data)
    return stream.getvalue()


def bundle(target, folder):
    pin = json.loads(PINS.read_bytes())[target]
    url = pin["url"]
    if not re.fullmatch(r"https://files\.pythonhosted\.org/packages/[a-f0-9/]+/pillow-13\.0\.0-cp31[123]-cp31[123]-[a-z0-9_.]+\.whl", url):
        raise ValueError("Unexpected wheel origin")
    raw = subprocess.check_output(["curl", "-q", "--proto", "=https", "--retry", "3",
                                   "--max-time", "90", "--max-filesize", "16777216", "-fsS", url], timeout=400)
    if digest(raw) != pin["wheel"]:
        raise ValueError("Pillow digest mismatch")
    payload = wrap(url.rsplit("/", 1)[-1], raw)
    if digest(payload) != pin["zip"]:
        raise ValueError("Pillow envelope mismatch")
    folder.mkdir(exist_ok=True, parents=True)
    with (folder / NAME).open("xb") as file:
        file.write(payload)
    (folder / NAME).chmod(0o644)


if __name__ == "__main__":
    bundle(sys.argv[1], Path(sys.argv[2]))
