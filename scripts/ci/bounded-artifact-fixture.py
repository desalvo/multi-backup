#!/usr/bin/env python3
"""Synthetic format fixtures; git and disk images use actual native tools."""
import gzip
import hashlib
import io
import json
import os
import subprocess
import sys
import tarfile
from pathlib import Path
kind=sys.argv[1]
root=Path(sys.argv[2])
def tar(path, entries, invalid=False):
    with tarfile.open(path,"w") as t:
        for name,data in entries.items():
            i=tarfile.TarInfo(name);i.size=len(data);i.mode=0o600
            t.addfile(i,io.BytesIO(data))
        if invalid:
            i=tarfile.TarInfo("unsafe");i.type=tarfile.SYMTYPE;i.linkname="/etc/passwd";t.addfile(i)
def j(v):return json.dumps(v).encode()
if kind in ("openstack","hyperv"):
    ext="qcow2" if kind=="openstack" else "vhdx"
    args=["qemu-img","create","-f",ext]
    if ext=="vhdx":args+=["-o","block_size=1048576"]
    subprocess.run(args+[str(root/("reference."+ext)),"1M"],check=True,stdout=subprocess.DEVNULL)
    (root/("invalid."+ext)).write_bytes(b"not an image")
elif kind=="bitbucket":
    ext="bundle"; repo=root/"git-fixture"
    env=dict(os.environ,GIT_CONFIG_NOSYSTEM="1",GIT_CONFIG_GLOBAL="/dev/null")
    def git(*args):subprocess.run(["git","-C",str(repo),*args],check=True,env=env,stdout=subprocess.DEVNULL)
    repo.mkdir();git("init","-b","main");(repo/"proof").write_text("fixture\n")
    git("add","proof");git("-c","user.name=Fixture","-c","user.email=fixture@example.invalid","commit","-m","fixture")
    git("bundle","create",str(root/"reference.bundle"),"--all");git("bundle","verify",str(root/"reference.bundle"))
    (root/"invalid.bundle").write_bytes(b"# v2 git bundle\n-not-standalone\n\nPACK")
elif kind=="imap":
    ext="mbox"
    (root/"reference.mbox").write_bytes(b"From sender@example.invalid Thu Jan  1 00:00:00 1970\nFrom: sender@example.invalid\nSubject: fixture\n\nhello\n")
    (root/"invalid.mbox").write_bytes(b"not an mbox\n")
else:
    ext="tar"
    if kind=="opensearch":entries={"index.latest":(1).to_bytes(8,"big"),"index-1":b"{}","indices/id/meta-fixture.dat":b"fixture"}
    elif kind=="cassandra":entries={"schema.cql":b"CREATE TABLE proof(id int PRIMARY KEY);","nb-1-big-Data.db":b"fixture","nb-1-big-Statistics.db":b"fixture"}
    elif kind=="influxdb":entries={"fixture.manifest":j({"version":2}),"fixture.tar.gz":gzip.compress(b"fixture")}
    elif kind=="xen":entries={"ova.xml":b"<value><struct/></value>","Ref:1/00000000":b"fixture"}
    elif kind=="container":entries={"manifest.json":j([{"Config":"config.json","Layers":["layer.tar"]}]),"config.json":j({"architecture":"amd64"}),"layer.tar":b"fixture"}
    elif kind=="registry":
        blob=j({"schemaVersion":2});h=hashlib.sha256(blob).hexdigest()
        entries={"oci-layout":j({"imageLayoutVersion":"1.0.0"}),"index.json":j({"schemaVersion":2,"manifests":[{"digest":"sha256:"+h,"size":len(blob)}]}),"blobs/sha256/"+h:blob}
    else:raise SystemExit("unknown provider")
    tar(root/"reference.tar",entries);tar(root/"invalid.tar",entries,True)
for name in ("reference","invalid"):
    p=root/(name+"."+ext);p.chmod(0o600)
    assert 0<p.stat().st_size<=8*1024*1024
print(ext)
