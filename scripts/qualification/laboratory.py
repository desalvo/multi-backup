"""Run signed provider tasks on a disposable, offline Linux machine."""

from collections import Counter
from contextlib import contextmanager
import hashlib
import http.server
import importlib.util
import json
import os
from pathlib import Path
import re
import runpy
import secrets
import ssl
import subprocess
import sys
import threading

HERE = Path(__file__).resolve().parent
ALL = ("b-in", "b-out", "r-in", "r-out")
CATALOG = runpy.run_path(str(HERE.parent / "ci/lab-generations.py"))
ROLES = CATALOG["ROLES"]
GROUPS = {
    "archive": "ad cmis gitlab gworkspace m365 mssql xen pbs ovirt",
    "remote": "seafile sia github",
    "cloud": "box google-drive dropbox onedrive pcloud gcs kdrive",
    "expansion": "azure-files b2-native oci-object mega proton-drive storj-native icloud afs",
    "storage": "beegfs daos dcache gpfs orangefs xrootd fc proxmox",
}
BACKENDS = {p: group for group, providers in GROUPS.items() for p in providers.split()}
ADAPTED = frozenset("beegfs daos dcache gpfs orangefs xrootd fc afs".split())


def require(ok, message):
    if not ok:
        raise ValueError(message)


def modeled(provider, role):
    return provider in ADAPTED and (provider, role) != ("fc", "r-out")


def module(provider):
    group = BACKENDS[provider]
    spec = importlib.util.spec_from_file_location(group, HERE / (group + ".py"))
    mod = importlib.util.module_from_spec(spec)
    sys.modules[group] = mod
    spec.loader.exec_module(mod)
    return mod


def names(items):
    for host in items:
        require(isinstance(host, str) and len(host) <= 253 and all(
            re.fullmatch(r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?", part)
            for part in host.split(".")), "Unusable lab hostname")
    return sorted(set(items))


def private(root, name, data):
    require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,174}", name), "Unsafe lab name")
    path = root / name
    if isinstance(data, (dict, list)):
        data = json.dumps(data, default=os.fspath, allow_nan=False, separators=(",", ":"))
    if isinstance(data, str):
        data = data.encode()
    with path.open("xb") as f:
        os.fchmod(f.fileno(), 0o600)
        f.write(data)
    return path


def tls_identity(root, hosts):
    dns = names(["localhost"] + list(hosts))
    private(root, "lab-hosts", "".join(f"127.0.0.1 {host}\n" for host in dns))
    san = ",".join(["IP:127.0.0.1"] + ["DNS:" + n for n in dns])
    private(root, "extensions", f"subjectAltName={san}\nbasicConstraints=critical,CA:FALSE\n"
            "keyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n"
            "subjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid:always\n")
    def openssl(*cmd):
        subprocess.run(["openssl", *cmd], cwd=root, check=True, timeout=30, capture_output=True)
    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
            "-subj", "/CN=Disposable offline lab", "-addext", "basicConstraints=critical,CA:TRUE,pathlen:0",
            "-addext", "keyUsage=critical,keyCertSign,cRLSign", "-addext", "subjectKeyIdentifier=hash",
            "-keyout", "ca.key", "-out", "ca.crt")
    openssl("req", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=localhost",
            "-keyout", "local.key", "-out", "local.csr")
    openssl("x509", "-req", "-in", "local.csr", "-CA", "ca.crt", "-CAkey", "ca.key",
            "-CAcreateserial", "-days", "1", "-out", "local.crt", "-extfile", "extensions")
    (root / "ca.key").unlink()
    openssl("verify", "-x509_strict", "-purpose", "sslserver", "-verify_hostname", "localhost",
            "-CAfile", "ca.crt", "local.crt")


def prepare(root, hosts):
    tls_identity(root, hosts)
    for name in ("owner", "wrong"):
        subprocess.run(["age-keygen", "-o", root / name], check=True, capture_output=True, timeout=15)


class Lab:
    def __init__(self, provider, root):
        self.provider = provider
        self.root = root
        self.key = root / "owner"
        self.wrong = root / "wrong"
        self.recipient = subprocess.check_output(["age-keygen", "-y", self.key], text=True, timeout=15).strip()
        self.data = secrets.token_bytes(32768)
        self.success = Counter()
        self.refusal = Counter()
        self.routes = {}
        self.proofs = {}
        self.digest = self.sha((root / "modules" / provider / "plugin.so").read_bytes())
        self.native = root / "original" if provider in ADAPTED else root
        self.original = self.sha((self.native / "modules" / provider / "plugin.so").read_bytes())
        self.policies = {folder: self.sha((folder / "policy.json").read_bytes())
                         for folder in {self.native, self.root}}
        require((self.original != self.digest) == (provider in ADAPTED), "Unexpected module substitution")
        self.boundary = Counter()

    @staticmethod
    def sha(data):
        return hashlib.sha256(data).hexdigest()

    def save(self, name, data):
        return private(self.root, name, data)

    def decrypt(self, data):
        return subprocess.run(["age", "-d", "-i", self.key], input=data, capture_output=True,
                              check=True, timeout=30).stdout

    @contextmanager
    def https(self, handler, port=443):
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.minimum_version = ssl.TLSVersion.TLSv1_2
        context.load_cert_chain(self.root / "local.crt", self.root / "local.key")
        class Server(http.server.ThreadingHTTPServer):
            failed = False
            def handle_error(self, request, client_address):
                self.failed = True
        with Server(("127.0.0.1", port), handler) as server:
            server.socket = context.wrap_socket(server.socket, server_side=True)
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                yield server
            finally:
                server.shutdown()
                thread.join(timeout=5)
            require(not server.failed and not thread.is_alive(), "HTTPS fixture failed")

    def invoke(self, folder, role, request, route):
        path = self.save("input-" + secrets.token_hex(16), request)
        proc = subprocess.run(["bash", HERE / "invoke.sh", folder, self.provider, route, role, path],
                              capture_output=True, timeout=195)
        require(self.sha((folder / "policy.json").read_bytes()) == self.policies[folder], "Policy changed")
        return proc

    @staticmethod
    def denied(proc):
        return proc.returncode == 2 and b"Dynamic plugin task failed or interrupted" in proc.stderr and not proc.stdout

    def task(self, role, request, ok=True):
        require((role in ROLES[self.provider] or (self.provider == "github" and role == "b-in")) and isinstance(request, dict) and type(ok) is bool, "Invalid role request")
        local = self.provider in {"afs", "icloud"} and role.endswith("-out")
        route = ("isolated" if local else "admin") if ok else "cli"
        model = modeled(self.provider, role)
        if ok and model:
            # The stock build must refuse a modeled endpoint. Remove model-specific
            # profile fields so serde cannot reject a valid mount profile early.
            real = request.copy()
            profile = json.loads(Path(request["profile"]).read_bytes())
            if "lab_model_options" in profile:
                del profile["lab_model_options"]
                real["profile"] = self.save("stock-" + secrets.token_hex(16), profile)
            require(self.denied(self.invoke(self.native, role, real, "cli")),
                    f"{self.provider} {role}: stock build accepted a modeled endpoint")
            self.boundary[role] += 1
        proc = self.invoke(self.root if model else self.native, role, request, route)
        if not ok:
            require(self.denied(proc), f"{self.provider} {role}: expected a provider rejection")
            self.refusal[role] += 1
            return {}
        require(proc.returncode == 0, f"{self.provider} {role}: {route} operation failed")
        result = json.loads(proc.stdout)
        require(result["plugin"] == self.provider and result["direction"] == role, "Wrong receipt")
        self.success[role] += 1
        self.routes[role] = route
        self.proofs[role] = self.sha(proc.stdout)
        return result

    def finish(self):
        require(self.sha((self.root / "modules" / self.provider / "plugin.so").read_bytes()) == self.digest,
                "Module changed")
        require(self.sha((self.native / "modules" / self.provider / "plugin.so").read_bytes()) == self.original,
                "Stock module changed")
        rows = []
        for role in ROLES[self.provider]:
            require(self.success[role] >= 1 and self.refusal[role] >= 1, "Missing positive or negative trial")
            rows.append(dict(provider=self.provider, role=role, original=self.original,
                             module=self.digest if modeled(self.provider, role) else self.original,
                             boundary_refusals=self.boundary[role], route=self.routes[role],
                             receipt=self.proofs[role], successes=self.success[role], refusals=self.refusal[role]))
        return rows


def binding(cycle, row):
    # Raw receipts can be deterministic. Bind each observation to its cycle to
    # detect accidental row splices. This public checksum is not an attestation.
    return hashlib.sha256(json.dumps([cycle, row], sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def main():
    os.umask(0o077)
    action, provider, folder = sys.argv[1:]
    root = Path(folder)
    require(root.resolve() == root and root.is_dir() and root.stat().st_uid == os.geteuid() != 0
            and root.stat().st_mode & 0o777 == 0o700, "Private directory required")
    fixture = module(provider)
    if action == "prepare":
        prepare(root, fixture.hosts(provider))
        return
    require(action == "run" and os.readlink("/proc/self/ns/net") != os.environ["MB_PARENT_NET"]
            and os.readlink("/proc/self/ns/mnt") != os.environ["MB_PARENT_MNT"]
            and [line.split(":")[0].strip() for line in Path("/proc/net/dev").read_text().splitlines()[2:]]
            == ["lo"], "Isolated network and filesystem required")
    for test, actual in [("ca.crt", "/etc/ssl/certs/ca-certificates.crt"), ("lab-hosts", "/etc/hosts")]:
        require(os.path.samefile(root / test, actual), "Wrong trust or name bindings")
    lab = Lab(provider, root)
    fixture.run(lab)
    nonce = (root / "nonce").read_text().strip()
    require(re.fullmatch(r"[a-f0-9]{32}", nonce), "Invalid cycle identifier")
    rows = lab.finish()
    for row in rows:
        row["observation"] = binding(nonce, row)
    private(root, "observed.json", {"cycle": nonce, "rows": rows})
    print("PASS signed offline provider", provider, flush=True)


if __name__ == "__main__":
    main()
