#!/usr/bin/env bash
# No private keys on this host. Advance only the rolling prerelease.
set -Eeuo pipefail
out=$(realpath "$1")
repo=desalvo/multi-backup
branch=feature/r423-independent-virtual-storage
ref="repos/$repo/git/refs/tags/early-release"
[[ $GITHUB_REPOSITORY == "$repo" && $GITHUB_REF == "refs/heads/$branch" && $GITHUB_ACTOR == desalvo ]]
[[ $(git rev-parse HEAD) == "$GITHUB_SHA" && $GITHUB_EVENT_NAME == push ]]
guard(){
 [[ $(gh api "repos/$repo/git/ref/heads/$branch" --jq .object.sha) == "$GITHUB_SHA" ]]
 [[ $(date -u +%s) -lt $(jq -er .expires "$out/MB-Early-RC3.json") ]]
}
cd "$out"
gpg --batch --show-keys --with-colons MB-Early.gpg | awk -F: '$1=="pub"{n++} $1=="fpr" && !fp{fp=$10} END{exit !(n==1 && fp=="A19A20A4D28CC6F9C96539A8DA90E8EE7BA74433")}'
gpgv --keyring "$out/MB-Early.gpg" SHA256SUMS-RC3.asc SHA256SUMS-RC3
sha256sum -c --strict SHA256SUMS-RC3
jq -e --arg sha "$GITHUB_SHA" '.source==$sha and .channel=="early-release" and .production==false and .build==654' MB-Early-RC3.json
guard
tag=$(gh api "repos/$repo/git/ref/tags/early-release" --jq .object.sha)
[[ $tag == a583e6943c5e4f84c0fbf9acbd0c12a3fc124f8d || $tag == "$GITHUB_SHA" ]]
rel="repos/$repo/releases/tags/early-release"
gh api "$rel" | jq -e '.prerelease and (.draft|not)'
# Never delete unrelated historical assets. Retries reuse identical uploads.
gh api --paginate --slurp "repos/$repo/releases/$(gh api "$rel" --jq .id)/assets?per_page=100" | jq '{assets: add}' > "$2/release.json"
pending=()
for asset in *; do
 [[ -f "$asset" && ! -L "$asset" ]]
 prior=$(jq -r --arg a "$asset" '.assets[]|select(.name==$a)|.digest' "$2/release.json")
 if [[ -z "$prior" ]]; then
  pending+=("$asset")
 else
  [[ "$prior" == "sha256:$(sha256sum "$asset"|cut -d' ' -f1)" ]]
 fi
done
image=desalvo/multi-backup
for arch in amd64 arm64; do
 docker load --input "$2/$arch.tar"
 local_tag="multi-backup:rc3-$arch"
 [[ $(docker inspect --format '{{.Architecture}}' "$local_tag") == "$arch" ]]
 [[ $(docker inspect --format '{{index .Config.Labels "org.opencontainers.image.revision"}}' "$local_tag") == "$GITHUB_SHA" ]]
 [[ $(docker inspect --format '{{.Id}}' "$local_tag") == "$(cat "RC3-image-$arch.id")" ]]
 docker tag "$local_tag" "$image:early-rc3-$GITHUB_SHA-$arch"
done
for arch in amd64 arm64; do
 dest="$image:early-rc3-$GITHUB_SHA-$arch"
 docker push "$dest" | tee "$2/$arch.push"
 digest=$(sed -nE 's/.*digest: (sha256:[0-9a-f]{64}) .*/\1/p' "$2/$arch.push")
 [[ $digest =~ ^sha256:[0-9a-f]{64}$ ]]
 echo "$digest" > "$2/$arch.digest"
done
guard
docker buildx imagetools create --tag "$image:early-release" "$image@$(cat "$2/amd64.digest")" "$image@$(cat "$2/arm64.digest")"
docker buildx imagetools inspect "$image:early-release" --raw |
 jq -e '[.manifests[].platform|select(.os=="linux")|.architecture]|sort==["amd64","arm64"]'
guard
if (( ${#pending[@]} )); then gh release upload early-release "${pending[@]}" --repo "$repo"; fi
gh api --paginate --slurp "repos/$repo/releases/$(gh api "$rel" --jq .id)/assets?per_page=100" | jq '{assets: add}' > "$2/published.json"
for asset in *; do
 digest=$(sha256sum "$asset"|cut -d' ' -f1)
 jq -e --arg a "$asset" --arg d "sha256:$digest" 'any(.assets[];.name==$a and .digest==$d)' "$2/published.json" >/dev/null
done
guard
gh api -X PATCH "$ref" -f sha="$GITHUB_SHA" -F force=false --jq .object.sha | grep -Fx "$GITHUB_SHA"
gh release edit early-release --repo "$repo" --prerelease --title "Multi Backup 0.1.0 RC3 Early · r654" --notes-file EARLY_RC3.md
