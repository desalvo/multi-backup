#!/usr/bin/env bash
# Disposable GitHub-hosted CI only. No remote cluster credentials or public image push.
set -Eeuo pipefail
umask 077
[[ "$GITHUB_ACTIONS" == true && "$RUNNER_ENVIRONMENT" == github-hosted ]]
test "$(git rev-parse HEAD)" = "$GITHUB_SHA"
root="$PWD"
export MB_OKD_EVIDENCE="$root/okd-evidence"
mkdir -p "$MB_OKD_EVIDENCE"
work="$(mktemp -d)"
export KUBECONFIG="$work/kubeconfig"
export MB_OKD_CLI="$work/multi-backup-native"
export PATH="$HOME/.crc/bin/oc:$PATH"
crc_version=2.59.0
preset="$MB_CRC_PRESET"
case "$preset" in okd|openshift) ;; *) exit 2;; esac
cleanup(){
  code=$?
  set +e
  if test -s "$KUBECONFIG"; then
    oc get clusterversion,clusteroperators,nodes > "$MB_OKD_EVIDENCE/cluster-final.txt" 2>&1
    oc -n mb-okd-r237 get pods,pvc,events > "$MB_OKD_EVIDENCE/workloads-final.txt" 2>&1
  fi
  sudo -Hu "$USER" /usr/local/bin/crc status > "$MB_OKD_EVIDENCE/crc-status.txt" 2>&1
  sudo -Hu "$USER" /usr/local/bin/crc stop >/dev/null 2>&1
  sudo -Hu "$USER" /usr/local/bin/crc delete -f >/dev/null 2>&1
  rm -rf "$work"
  exit "$code"
}
trap cleanup EXIT
test -c /dev/kvm
# Reclaim only predefined unused hosted runner SDKs, never workspace or user files.
sudo rm -rf /usr/share/dotnet /usr/local/lib/android /opt/ghc /usr/local/share/boost
sudo apt-get update -qq
sudo apt-get install -y --no-install-recommends qemu-kvm qemu-system-x86 qemu-utils ovmf libvirt-daemon libvirt-daemon-system virtiofsd network-manager skopeo age jq
sudo usermod -aG libvirt,kvm "$USER"
# --no-install-recommends omits OVMF on minimal runners. The previous CRC
# setup and signed OKD bundle extraction succeeded but EFI VM creation failed.
command -v qemu-img
qemu-img --version > "$MB_OKD_EVIDENCE/qemu-img-version.txt"
dpkg-query -W ovmf qemu-system-x86 qemu-utils libvirt-daemon-system > "$MB_OKD_EVIDENCE/virtualization-packages.txt"
dpkg -L ovmf > "$MB_OKD_EVIDENCE/ovmf-files.txt"
sudo systemctl restart libvirtd
sudo virsh -c qemu:///system domcapabilities --virttype kvm --arch x86_64 --machine q35 > "$MB_OKD_EVIDENCE/kvm-domain-capabilities.xml"
python3 - "$MB_OKD_EVIDENCE/kvm-domain-capabilities.xml" <<'PY'
import sys, xml.etree.ElementTree as ET
root = ET.parse(sys.argv[1]).getroot()
firmware = [v.text for v in root.findall("./os/enum[@name='firmware']/value")]
assert "efi" in firmware, "libvirt KVM Q35 does not advertise EFI firmware"
assert root.find("./os/loader").get("supported") == "yes"
print("PASS: real KVM/Q35 EFI firmware advertised by libvirt")
PY
# Build the exact server image and native verifier before starting the VM.
cargo build --manifest-path rust/Cargo.toml --release --bin multi-backup-native
cp rust/target/release/multi-backup-native "$MB_OKD_CLI"
rm -rf rust/target
docker build --label "org.opencontainers.image.revision=$GITHUB_SHA" -t multi-backup:okd-r237 .
docker builder prune -af >/dev/null
docker image prune -f >/dev/null
df -h > "$MB_OKD_EVIDENCE/disk-before.txt"
free -m > "$MB_OKD_EVIDENCE/memory-before.txt"
# CRC version with OKD 4.21.0-okd-scos.5 and OCP 4.21.4; verify official checksum.
url="https://mirror.openshift.com/pub/openshift-v4/clients/crc/$crc_version/crc-linux-amd64.tar.xz"
curl --fail --location --retry 3 --max-time 900 "$url" -o "$work/crc.tar.xz"
curl --fail --location --retry 3 "$url.sha256" -o "$work/crc.sha256"
digest="$(awk 'NR==1 {print $1}' "$work/crc.sha256")"
[[ "$digest" =~ ^[a-fA-F0-9]{64}$ ]]
printf '%s  %s\n' "$digest" "$work/crc.tar.xz" | sha256sum -c
tar -C "$work" -xf "$work/crc.tar.xz"
sudo install -m 0755 "$work"/crc-linux-*-amd64/crc /usr/local/bin/crc
rm -rf "$work"/crc-linux-* "$work/crc.tar.xz"
crc version | tee "$MB_OKD_EVIDENCE/crc-version.txt"
if [[ "$preset" == openshift ]]; then
  test -n "$MB_CRC_PULL_SECRET" || { echo 'OCP requires repository secret CRC_PULL_SECRET; OKD does not.' >&2; exit 2; }
  printf '%s' "$MB_CRC_PULL_SECRET" > "$work/pull-secret"
else
  printf '%s\n' '{"auths":{"fake":{"auth":"Zm9vOmJhcgo="}}}' > "$work/pull-secret"
fi
unset MB_CRC_PULL_SECRET
crc config set consent-telemetry no
crc config set preset "$preset"
crc config set cpus 4
crc config set memory 11264
crc config set disk-size 35
crc config set pull-secret-file "$work/pull-secret"
# Refresh supplementary groups via sudo as the same unprivileged user.
sudo -Hu "$USER" /usr/local/bin/crc setup
sudo -Hu "$USER" /usr/local/bin/crc start
# The original runner shell predates usermod and cannot access libvirt.
# Use the same non-root identity with refreshed supplementary groups as start.
sudo -Hu "$USER" /usr/local/bin/crc generate-kubeconfig > "$KUBECONFIG"
test -s "$KUBECONFIG"
test "$(oc config view --minify -o jsonpath='{.clusters[0].cluster.server}')" = https://api.crc.testing:6443
oc get clusterversion version -o json > "$MB_OKD_EVIDENCE/clusterversion.json"
oc get scc restricted-v2 -o json > "$MB_OKD_EVIDENCE/restricted-v2.json"
oc get nodes -o wide > "$MB_OKD_EVIDENCE/nodes.txt"
oc wait --for=condition=Ready nodes --all --timeout=300s
oc create namespace mb-okd-r237
oc -n mb-okd-r237 create serviceaccount image-publisher
oc -n mb-okd-r237 create imagestream multi-backup
oc -n mb-okd-r237 adm policy add-role-to-user system:image-builder -z image-publisher
oc patch configs.imageregistry.operator.openshift.io/cluster --type=merge -p '{"spec":{"defaultRoute":true}}'
oc -n openshift-image-registry rollout status deployment/image-registry --timeout=300s
host="$(oc -n openshift-image-registry get route default-route -o jsonpath='{.spec.host}')"
[[ "$host" == default-route-openshift-image-registry.apps-crc.testing ]]
mkdir "$work/certs"
# CA from the authenticated local cluster, no TLS downgrade.
oc -n openshift-config-managed get configmap default-ingress-cert -o jsonpath='{.data.ca-bundle\.crt}' > "$work/certs/ca.crt"
test -s "$work/certs/ca.crt"
token="$(oc -n mb-okd-r237 create token image-publisher --duration=20m)"
echo "::add-mask::$token"
printf '%s' "$token" | skopeo login --cert-dir "$work/certs" --authfile "$work/auth.json" --username image-publisher --password-stdin "$host"
unset token
skopeo copy --dest-cert-dir "$work/certs" --dest-authfile "$work/auth.json" docker-daemon:multi-backup:okd-r237 "docker://$host/mb-okd-r237/multi-backup:$GITHUB_SHA"
rm -f "$work/auth.json"
for attempt in $(seq 1 30); do
  digest="$(oc -n mb-okd-r237 get imagestreamtag "multi-backup:$GITHUB_SHA" -o jsonpath='{.image.metadata.name}' 2>/dev/null || true)"
  if [[ "$digest" =~ ^sha256:[a-f0-9]{64}$ ]]; then break; fi
  sleep 2
done
[[ "$digest" =~ ^sha256:[a-f0-9]{64}$ ]]
export MB_OKD_IMAGE="image-registry.openshift-image-registry.svc:5000/mb-okd-r237/multi-backup@$digest"
printf '%s\n' "$MB_OKD_IMAGE" > "$MB_OKD_EVIDENCE/image.txt"
bash tests/kubernetes/test-okd-crc-r237.sh
cat "$MB_OKD_EVIDENCE/PASS" >> "$GITHUB_STEP_SUMMARY"
