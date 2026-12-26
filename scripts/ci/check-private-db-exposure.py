#!/usr/bin/env python3
"""Fail-closed deployment contract: database and consensus ports stay private.

Offline static preflight only; it is NOT a live firewall or penetration test.
"""
from pathlib import Path
import ipaddress
import re
import sys
import yaml

ROOT=Path(__file__).resolve().parents[2]
PORTS={5432,2379,2380,8008}

def check_kubernetes(resources):
    if not isinstance(resources,list) or not resources:
        raise ValueError("Kubernetes deployment manifest missing")
    for obj in resources:
        if not isinstance(obj,dict):
            continue
        kind=obj.get("kind")
        if kind=="Service":
            spec=obj.get("spec") or {}
            if spec.get("type","ClusterIP") in ("NodePort","LoadBalancer"):
                raise ValueError("Backup service may not expose a public Service")
            for p in spec.get("ports") or []:
                for k in ("port","targetPort","nodePort"):
                    v=p.get(k)
                    if isinstance(v,int) and v in PORTS:
                        raise ValueError("PostgreSQL, etcd or Patroni port exposed by Service")
        if kind in ("Deployment","StatefulSet","DaemonSet"):
            for container in (((obj.get("spec") or {}).get("template") or {})
                     .get("spec") or {}).get("containers") or []:
                for p in container.get("ports") or []:
                    if p.get("containerPort") in PORTS or p.get("hostPort") in PORTS:
                        raise ValueError("Database cluster control port exposed on a pod")
            spec=((obj.get("spec") or {}).get("template") or {}).get("spec") or {}
            if spec.get("hostNetwork") is True:
                raise ValueError("Application pod must not use hostNetwork")
    return True

VLAN = ipaddress.ip_network("10.70.0.0/24")


def vlan_host(value, port):
    host, sep, given = value.rpartition(":")
    if not sep or given != str(port):
        raise ValueError("Unexpected cluster port")
    ip = ipaddress.IPv4Address(host)
    if ip not in VLAN or ip in (VLAN.network_address, VLAN.broadcast_address):
        raise ValueError("Expected a single host on the cluster VLAN")
    return ip


def env_values(text):
    result = {}
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        name, sep, value = line.partition("=")
        if not sep or not re.fullmatch(r"[A-Z_][A-Z_0-9]*", name) or name in result:
            raise ValueError("Malformed or duplicate environment assignment")
        result[name] = value
    return result


def check_private_config(haproxy, patroni, etcd, server_env):
    lines = [line.partition("#")[0].split() for line in haproxy.splitlines()]
    binds = [parts[1:] for parts in lines if parts and parts[0] == "bind"]
    if binds != [["127.0.0.1:6432"]]:
        raise ValueError("Expected exactly one loopback database bind")
    nodes = set()
    for parts in lines:
        if not parts or parts[0] != "server":
            continue
        if len(parts) < 3 or parts[1] in nodes:
            raise ValueError("Unexpected HAProxy database backend")
        nodes.add(parts[1])
        vlan_host(parts[2], 5432)
        options = parts[3:]
        if (options.count("verify") != 1 or options[options.index("verify")+1:][:1] != ["required"]
                or not {"check-ssl", "ca-file", "verifyhost"}.issubset(options)):
            raise ValueError("Patroni TLS checks must be verified")
    if not nodes:
        raise ValueError("Missing database backends")
    data = yaml.safe_load(patroni)
    if not isinstance(data, dict):
        raise ValueError("Invalid Patroni YAML")
    for section, port in (("restapi", 8008), ("postgresql", 5432)):
        for field in ("listen", "connect_address"):
            vlan_host(data[section][field], port)
    values = env_values(etcd)
    for name in ("ETCD_CLIENT_CERT_AUTH", "ETCD_PEER_CLIENT_CERT_AUTH"):
        if values.get(name) != "true":
            raise ValueError("etcd requires mutual TLS")
    def endpoint(uri, port):
        if not uri.startswith("https://"):
            raise ValueError("etcd requires a private HTTPS endpoint")
        return vlan_host(uri[len("https://"):], port)
    for name, port in (("LISTEN_CLIENT", 2379), ("LISTEN_PEER", 2380),
                       ("ADVERTISE_CLIENT", 2379), ("INITIAL_ADVERTISE_PEER", 2380)):
        endpoint(values.get("ETCD_" + name + "_URLS", ""), port)
    peers = set()
    for entry in values.get("ETCD_INITIAL_CLUSTER", "").split(","):
        peer, _, uri = entry.partition("=")
        if peer not in nodes or peer in peers:
            raise ValueError("Invalid etcd member")
        peers.add(peer)
        endpoint(uri, 2380)
    if peers != nodes:
        raise ValueError("Incomplete etcd membership")
    server = env_values(server_env)
    if not re.fullmatch(r"postgresql://[a-zA-Z0-9_]+@db-ha\.internal:6432/[a-zA-Z0-9_]+\?sslmode=verify-full",
                        server.get("MULTI_BACKUP_CLUSTER_DATABASE_URL", "")):
        raise ValueError("Application DB requires verified private primary router TLS")
    if any(server.get("MULTI_BACKUP_" + key + "_ENABLED") != "false"
           for key in ("REST_API", "PROMETHEUS")):
        raise ValueError("Monitoring must default disabled")
    return True

def main():
    path=ROOT/"k8s/multi-backup-cluster-r039.preview.yaml"
    resources=list(yaml.safe_load_all(path.read_text()))
    check_kubernetes(resources)
    check_private_config(
        (ROOT/"packaging/ha/haproxy-postgres.cfg.example").read_text(),
        (ROOT/"packaging/ha/patroni-node.yaml.example").read_text(),
        (ROOT/"packaging/ha/etcd-node.env.example").read_text(),
        (ROOT/"packaging/linux/server.env.example").read_text())
    print("PASS: no external DB/DCS/Patroni port in declared manifests and private HA endpoints")


if __name__=="__main__":
    try:main()
    except (ValueError,KeyError,OSError,TypeError) as exc:
        print(f"FAIL: private DB isolation: {exc}",file=sys.stderr)
        raise SystemExit(1) from None
