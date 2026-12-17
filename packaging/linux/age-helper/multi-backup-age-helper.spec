Name: multi-backup-age-helper
Version: 1.4.0
Release: 0.1.candidate
Summary: Private age helper development candidate
License: BSD-3-Clause
URL: https://github.com/FiloSottile/age
Source0: age
Source1: age-keygen
Source2: copyright
Source3: provenance.json
Source4: age-sigsum-key.pub

# These are independently verified, pre-built upstream artifacts. Do not
# strip/build-id-adjust them. Verify payload bytes and modes after install.
%global debug_package %{nil}
%global _build_id_links none
%global __os_install_post %{nil}

%description
Private versioned age 1.4 helpers. Unsigned development qualification only;
no system age replacement or service configuration. Full compiled dependency
license inventory and independent supply-chain review remain pending.

%prep
%build
%install
install -Dpm0755 %{SOURCE0} %{buildroot}/usr/lib/multi-backup/age/1.4.0/bin/age
install -Dpm0755 %{SOURCE1} %{buildroot}/usr/lib/multi-backup/age/1.4.0/bin/age-keygen
install -Dpm0644 %{SOURCE2} %{buildroot}/usr/share/doc/multi-backup-age-helper/copyright
install -Dpm0644 %{SOURCE3} %{buildroot}/usr/share/doc/multi-backup-age-helper/provenance.json
install -Dpm0644 %{SOURCE4} %{buildroot}/usr/share/doc/multi-backup-age-helper/age-sigsum-key.pub

%files
%defattr(-,root,root,-)
%dir /usr/lib/multi-backup
%dir /usr/lib/multi-backup/age
%dir /usr/lib/multi-backup/age/1.4.0
%dir /usr/lib/multi-backup/age/1.4.0/bin
/usr/lib/multi-backup/age/1.4.0/bin/age
/usr/lib/multi-backup/age/1.4.0/bin/age-keygen
%dir /usr/share/doc/multi-backup-age-helper
%license /usr/share/doc/multi-backup-age-helper/copyright
/usr/share/doc/multi-backup-age-helper/provenance.json
/usr/share/doc/multi-backup-age-helper/age-sigsum-key.pub
