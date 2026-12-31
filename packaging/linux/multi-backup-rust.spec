Name:           multi-backup-rust
Version:        0.1.0
Release:        653.rc3%{?dist}
Summary:        Native Rust encrypted multi-provider backup desktop (preview)
License:        EUPL-1.2
URL:            https://github.com/desalvo/multi-backup
BuildArch:      x86_64
Source90:       Pillow-13.0.0.zip
Source0:        MultiBackupRust
Source1:        multi-backup-native
Source2:        LICENSE
Source3:        multi-backup-rust.desktop
Source4:        multi-backup.png
Source5:        multi-backup-cloud-cache-view
Source6:        multi-backup-cloud-lazy-fuse
Source7:        multi-backup-plugin-host
Source8:        cloud-view-SHA256SUMS
Requires:       git
Requires:       git-lfs
Requires:       gh
Requires:       age
Requires:       fuse3
Requires:       util-linux
Recommends:     bindfs

%description
Fully compiled Rust preview for encrypted GitHub/Dropbox backup, authenticated
archive restore, protected vault and native graphical interface. Python,
Tk and PyInstaller are not included. Requires the documented native helper
packages. This package is an early preview, not a signed stable build.

%prep
%build
%install
install -Dpm0644 %{SOURCE90} %{buildroot}%{_datadir}/%{name}/offline/Pillow-13.0.0.zip
install -Dpm 0755 %{SOURCE0} %{buildroot}%{_bindir}/multi-backup-rust
install -Dpm 0755 %{SOURCE1} %{buildroot}%{_bindir}/multi-backup-native
install -Dpm 0755 %{SOURCE5} %{buildroot}%{_bindir}/multi-backup-cloud-cache-view
install -Dpm 0755 %{SOURCE6} %{buildroot}%{_bindir}/multi-backup-cloud-lazy-fuse
install -Dpm 0755 %{SOURCE7} %{buildroot}%{_bindir}/multi-backup-plugin-host
install -Dpm 0644 %{SOURCE8} %{buildroot}%{_datadir}/multi-backup/cloud-view/SHA256SUMS

install -Dpm 0644 %{SOURCE2} %{buildroot}%{_licensedir}/multi-backup-rust/LICENSE
install -Dpm 0644 %{SOURCE3} %{buildroot}%{_datadir}/applications/multi-backup-rust.desktop
install -Dpm 0644 %{SOURCE4} %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/multi-backup-rust.png

%check
# RPM buildroot policy may strip ELF files; pin the actual packaged bytes.
(cd %{buildroot}%{_bindir} && sha256sum multi-backup-cloud-cache-view multi-backup-cloud-lazy-fuse multi-backup-plugin-host) > %{buildroot}%{_datadir}/multi-backup/cloud-view/SHA256SUMS
[ "$(%{buildroot}%{_bindir}/multi-backup-cloud-cache-view --protocol-version)" = MBR2 ]
[ "$(%{buildroot}%{_bindir}/multi-backup-cloud-lazy-fuse --protocol-version)" = MBR2 ]

%files
%{_datadir}/%{name}/offline/Pillow-13.0.0.zip
%{_bindir}/multi-backup-rust
%{_bindir}/multi-backup-native
%{_bindir}/multi-backup-cloud-cache-view
%{_bindir}/multi-backup-cloud-lazy-fuse
%{_bindir}/multi-backup-plugin-host
%dir %{_datadir}/multi-backup
%dir %{_datadir}/multi-backup/cloud-view
%{_datadir}/multi-backup/cloud-view/SHA256SUMS
%{_datadir}/applications/multi-backup-rust.desktop
%{_datadir}/icons/hicolor/256x256/apps/multi-backup-rust.png
%license %{_licensedir}/multi-backup-rust/LICENSE
