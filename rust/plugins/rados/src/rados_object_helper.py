# Embedded official Python librados helper. stdin header + bounded payload,
# stdout receipt + optional bytes. No shell, external command or key argv.
import hashlib
import json
import sys
import rados
def require(ok):
    if not ok: raise ValueError("identity or content refused")
def read_object(io,obj,version,size,sha):
    length,_=io.stat(obj)
    require(length==size and io.get_last_version()==version)
    data=io.read(obj,size+1,0)
    require(len(data)==size and io.get_last_version()==version and hashlib.sha256(data).hexdigest()==sha)
    length,_=io.stat(obj)
    require(length==size and io.get_last_version()==version)
    return data
def main():
    hdr=sys.stdin.buffer.readline(32769)
    require(len(hdr)<=32768 and hdr.endswith(b"\n"))
    cfg=json.loads(hdr)
    size=cfg["bytes"]; obj=cfg["object"]; sha=cfg["sha256"]
    require(type(size) is int and 0<size<=16*1024*1024)
    require(cfg["operation"] in ("read","create"))
    payload=sys.stdin.buffer.read(size+1) if cfg["operation"]=="create" else sys.stdin.buffer.read(1)
    if cfg["operation"]=="create":
        require(len(payload)==size and hashlib.sha256(payload).hexdigest()==sha)
    else:
        require(payload==b"")
    # conffile=None intentionally never loads ceph.conf or arbitrary options.
    options={"mon_host":",".join(cfg["monitors"]),"key":cfg["key"],
        "auth_client_required":"cephx","ms_client_mode":"secure","ms_mon_client_mode":"secure",
        "rados_mon_op_timeout":"30","rados_osd_op_timeout":"60"}
    cluster=rados.Rados(rados_id=cfg["client"][7:],conffile=None,conf=options)
    with cluster:
        require(cluster.get_fsid().lower()==cfg["fsid"].lower())
        require(cluster.pool_lookup(cfg["pool"])==cfg["pool_id"])
        with cluster.open_ioctx(cfg["pool"]) as io:
            require(io.get_pool_id()==cfg["pool_id"])
            io.set_namespace(cfg["namespace"])
            if cfg["operation"]=="read":
                version=cfg["version"]; data=read_object(io,obj,version,size,sha)
            else:
                # The exclusive create and write_full are one atomic OSD op.
                # Never use separate stat/create or unconditional write_full.
                with rados.WriteOpCtx() as op:
                    op.new(1)
                    op.write_full(payload)
                    io.operate_write_op(op,obj)
                version=io.get_last_version()
                require(version>0)
                data=None
        if cfg["operation"]=="create":
            with cluster.open_ioctx(cfg["pool"]) as check:
                require(check.get_pool_id()==cfg["pool_id"])
                check.set_namespace(cfg["namespace"])
                read_object(check,obj,version,size,sha)
        require(cluster.get_fsid().lower()==cfg["fsid"].lower() and cluster.pool_lookup(cfg["pool"])==cfg["pool_id"])
    sys.stdout.buffer.write(json.dumps({"version":version,"bytes":size,"sha256":sha},separators=(",",":")).encode()+b"\n")
    if data is not None:sys.stdout.buffer.write(data)
    sys.stdout.buffer.flush()
try:
    main()
except Exception:
    # Never print token, Ceph address or exception details.
    sys.stderr.write("RADOS pinned operation refused or unconfirmed\n")
    sys.exit(2)
