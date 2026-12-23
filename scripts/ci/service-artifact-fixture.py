#!/usr/bin/env python3
"""Synthetic service archive shapes, not evidence of live service recovery."""
import hashlib
import io
import json
import sys
import tarfile
from pathlib import Path
kind=sys.argv[1];root=Path(sys.argv[2])
def tar(path,entries,bad=False):
    with tarfile.open(path,"w") as t:
        for name,data in entries.items():
            i=tarfile.TarInfo(name);i.mode=0o600;i.size=len(data);t.addfile(i,io.BytesIO(data))
        if bad:
            i=tarfile.TarInfo("unsafe");i.type=tarfile.SYMTYPE;i.linkname="/etc/passwd";t.addfile(i)
if kind in ("mssql","m365"):
    ext="bak" if kind=="mssql" else "pst"
    data=bytearray(4096)
    if kind=="mssql":data[:4]=b"TAPE"
    else:data[:4]=b"!BDN";data[8:10]=b"SM"
    (root/("reference."+ext)).write_bytes(data)
    (root/("invalid."+ext)).write_bytes(b"invalid")
else:
    ext="tar"
    if kind=="ad":entries={"backup.txt":b"synthetic backup","private/sam.ldb":b"fixture","etc/smb.conf":b"[global]"}
    elif kind=="gworkspace":entries={"Takeout/Drive/example.txt":b"fixture"}
    elif kind=="cmis":
        content=b"fixture"
        props={k:{"value":v} for k,v in (("cmis:objectId","id1"),("cmis:objectTypeId","cmis:document"),("cmis:name","proof"),("cmis:baseTypeId","cmis:document"))}
        entries={"cmis-object.json":json.dumps({"properties":props,"content_bytes":len(content),"content_sha256":hashlib.sha256(content).hexdigest()}).encode(),"content.bin":content}
    else:raise SystemExit("unknown")
    tar(root/"reference.tar",entries);tar(root/"invalid.tar",entries,True)
for name in ("reference","invalid"):
    p=root/(name+"."+ext);p.chmod(0o600)
print(ext)
