#!/usr/bin/env bash
# Real packet enforcement on disposable labelled listeners only. No cluster credentials or external data.
set -Eeuo pipefail
umask 077
[[ ${GITHUB_ACTIONS:-} = true && ${RUNNER_ENVIRONMENT:-} = github-hosted ]] || exit 2
kind="$RUNNER_TEMP/kind"
name="proof-$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
export KUBECONFIG="$RUNNER_TEMP/$name.kubeconfig"
test ! -e "$KUBECONFIG"
trap '"$kind" delete cluster --name "$name" >/dev/null 2>&1 || true; rm -f "$KUBECONFIG"' EXIT
sed "s/^name: multi-backup-ci$/name: $name/" tests/kubernetes/kind-config.yaml > "$RUNNER_TEMP/$name.yaml"
"$kind" create cluster --name "$name" --config "$RUNNER_TEMP/$name.yaml" --wait 240s
test "$(kubectl config current-context)" = "kind-$name"
image=busybox@sha256:5b0da975d434fb4475a57a353c505122dffbe8b066b7414a3a4391e20bc41028
docker pull "$image"
docker tag "$image" mb-traffic:fixture
"$kind" load docker-image mb-traffic:fixture --name "$name"
app=multi-backup-ci
edge=mb-ci-edge
for space in "$app" "$edge" mb-ci-outsider; do kubectl create namespace "$space";done
listener(){
 local ns="$1" pod="$2" label="$3" node="$4" port="$5"
 kubectl -n "$ns" apply -f - <<YAML
apiVersion: v1
kind: Pod
metadata:
  name: $pod
  labels: {app: $label}
spec:
  nodeSelector: {kubernetes.io/hostname: "$name-$node"}
  automountServiceAccountToken: false
  securityContext: {runAsNonRoot: true, runAsUser: 10001, seccompProfile: {type: RuntimeDefault}}
  containers:
    - name: probe
      image: mb-traffic:fixture
      imagePullPolicy: Never
      securityContext:
        allowPrivilegeEscalation: false
        capabilities: {drop: ["ALL"]}
        readOnlyRootFilesystem: true
      command: ["sh","-ec","echo $pod > /tmp/index.html; exec httpd -f -p $port -h /tmp"]
      readinessProbe:
        tcpSocket: {port: $port}
        periodSeconds: 2
      volumeMounts: [{name: work, mountPath: /tmp}]
  volumes:
    - name: work
      emptyDir: {medium: Memory, sizeLimit: 1Mi}
YAML
}
listener "$app" one mb-ci-server worker 8080
listener "$app" two mb-ci-server worker2 8080
listener "$app" catalog mb-ci-postgres worker2 5432
listener "$app" unrelated other worker 5432
listener "$edge" gateway mb-ci-gateway worker 8080
listener "$edge" observer other worker2 8080
listener mb-ci-outsider impostor mb-ci-gateway worker2 8080
for space in "$app" "$edge" mb-ci-outsider; do kubectl -n "$space" wait --for=condition=Ready pod --all --timeout=90s; done
kubectl -n "$app" expose pod catalog --name pg-cluster --port=5432
declare -A addr
for pod in one two catalog unrelated; do
 addr[$pod]=$(kubectl -n "$app" get pod "$pod" -o jsonpath='{.status.podIP}')
 test -n "${addr[$pod]}"
done
addr[pg-cluster]=pg-cluster.multi-backup-ci.svc.cluster.local
# The helper must actually execute in the source pod. A broken exec, empty response,
# wrong target or missing listener can never count as a successful denial.
flow(){
 local expected="$1" from="$2" pod="$3" to="$4" port="$5" reply
 reply=$(kubectl -n "$from" exec "$pod" -- sh -ec '
   command -v wget >/dev/null
   if data=$(wget -T 3 -O - "$1" 2>/tmp/diagnostics); then
     echo "$data"
   elif grep -qi "timed out" /tmp/diagnostics; then
     echo denied
   else
     echo unexpected
   fi' sh "http://${addr[$to]}:$port/")
 [[ "$reply" = "$expected" ]] || { echo "FAIL $pod to $to expected $expected got $reply"; return 1; }
 echo "PASS $pod to $to $reply"
}
check(){
 local denied="$1"
 flow one "$edge" gateway one 8080
 flow two "$edge" gateway two 8080
 flow catalog "$app" one catalog 5432
 flow catalog "$app" two pg-cluster 5432
 flow "${denied:-one}" mb-ci-outsider impostor one 8080
 flow "${denied:-two}" "$edge" observer two 8080
 flow "${denied:-two}" "$app" one two 8080
 flow "${denied:-one}" "$app" two one 8080
 flow "${denied:-catalog}" "$edge" gateway catalog 5432
 flow "${denied:-unrelated}" "$app" one unrelated 5432
 flow "${denied:-unrelated}" "$app" catalog unrelated 5432
 flow unrelated "$edge" observer unrelated 5432
}
check ""
kubectl -n "$app" apply -f deploy/replica-network.yaml
sleep 5
check denied
echo "PASS two replica identities, restricted gateway, database and DNS access, seven enforced denials"
