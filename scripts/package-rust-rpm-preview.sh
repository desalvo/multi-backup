#!/usr/bin/env bash
# Build and verify the actual native preview RPM on its target EL distribution.
set -euo pipefail
: "${RPM_DISTRO:?Set RPM_DISTRO to rocky or alma}"
: "${RPM_EL:?Set RPM_EL to 8, 9 or 10}"
case "$RPM_DISTRO:$RPM_EL" in rocky:8|rocky:9|rocky:10|alma:8|alma:9|alma:10) ;; *) exit 2 ;; esac
source /etc/os-release
test "${VERSION_ID%%.*}" = "$RPM_EL"
case "$RPM_DISTRO:$ID" in rocky:rocky|alma:almalinux) ;; *) exit 2 ;; esac
root=$(cd -- "$(dirname -- "$0")/.." && pwd -P)
cd "$root"
if [[ "$RPM_DISTRO:$RPM_EL" == rocky:10 && ${GITHUB_ACTIONS:-} == true && ${RUNNER_ENVIRONMENT:-} == github-hosted ]]; then
  bash scripts/ci/rocky10-build-deps.sh desktop
else
  dnf install -y dnf-plugins-core
  dnf config-manager --set-enabled crb || dnf config-manager --set-enabled powertools || true
  # Minimal EL9 images include curl-minimal; installing the full curl
  # package conflicts with it and fails the otherwise valid RPM job.
  dnf install -y python3 rpm-build cpio gcc gcc-c++ make findutils tar gzip git pkgconf-pkg-config             libX11-devel libXi-devel libXcursor-devel libXrandr-devel libXinerama-devel             libxkbcommon-devel wayland-devel mesa-libGL-devel fuse3-devel fuse3
  command -v curl >/dev/null || dnf install -y curl-minimal
fi
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
source "$HOME/.cargo/env"
cargo test --locked --manifest-path rust/Cargo.toml --lib
cargo build --locked --manifest-path rust/Cargo.toml --release
cargo build --locked --manifest-path rust-desktop/Cargo.toml --release
rust-desktop/target/release/multi-backup-desktop --self-test
rust/target/release/multi-backup-native --version
mkdir -p "$HOME/rpmbuild/"{BUILD,RPMS,SOURCES,SPECS,SRPMS} packages
cp rust-desktop/target/release/multi-backup-desktop "$HOME/rpmbuild/SOURCES/MultiBackupRust"
cp rust/target/release/multi-backup-native "$HOME/rpmbuild/SOURCES/"
cloud_stage=$(mktemp -d)
bash scripts/stage-cloud-view-linux.sh "$cloud_stage"
cp "$cloud_stage"/usr/bin/* "$HOME/rpmbuild/SOURCES/"
cp "$cloud_stage"/usr/share/multi-backup/cloud-view/SHA256SUMS "$HOME/rpmbuild/SOURCES/cloud-view-SHA256SUMS"
rm -rf "$cloud_stage"
cp LICENSE packaging/linux/multi-backup-rust.desktop "$HOME/rpmbuild/SOURCES/"
cp assets/icon-256.png "$HOME/rpmbuild/SOURCES/multi-backup.png"
python3 scripts/early/pillow_rc.py linux-amd64 "$HOME/rpmbuild/SOURCES"
rpmbuild --define "dist .el$RPM_EL" -bb packaging/linux/multi-backup-rust.spec --define "_topdir $HOME/rpmbuild"
while IFS= read -r rpm; do
  filename="multi-backup-rust-$RPM_DISTRO-el$RPM_EL-$(basename "$rpm")"
  cp "$rpm" "packages/$filename"
  rpm -qp --queryformat '%{NAME} %{VERSION} %{ARCH}\n' "packages/$filename"
  test "$(rpm -qp --queryformat '%{NAME}' "packages/$filename")" = multi-backup-rust
  ! rpm -qp --requires "packages/$filename" | grep -Ei 'python|pyinstaller|tkinter'
  extracted=$(mktemp -d)
  (cd "$extracted" && rpm2cpio "$root/packages/$filename" | cpio -idm --quiet)
  (cd "$extracted/usr/bin" && sha256sum -c "$extracted/usr/share/multi-backup/cloud-view/SHA256SUMS")
  test "$("$extracted/usr/bin/multi-backup-cloud-cache-view" --protocol-version)" = MBR2
  test "$("$extracted/usr/bin/multi-backup-cloud-lazy-fuse" --protocol-version)" = MBR2
  rm -rf "$extracted"
done < <(find "$HOME/rpmbuild/RPMS" -type f -name '*.rpm' | sort)
test -n "$(find packages -name '*.rpm' -print -quit)"
sha256sum packages/*.rpm > packages/checksums.txt
