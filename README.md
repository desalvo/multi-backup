# Multi Backup

[macOS Developer ID from iPhone](docs/APPLE_SIGNING.md) · [Code signing policy](CODE_SIGNING.md) · [Privacy](PRIVACY.md) · [Windows RC3](docs/EARLY_RC3.md)

The Rust desktop checks GitHub when you ask. To check on startup, enable the option in Settings and save. Windows RC3 uses a temporary laboratory certificate. Verify the signed checksums before testing.

[RC2 Early installation and rollback](docs/EARLY_RC2.md) · Verify signed assets before testing. The 118 lab-only roles still require synthetic data.

## 0.1.0 development · RC status

The working branch has 90 independent provider candidates covering 284 roles. Production qualification is still open. Previous release notes below describe their original builds. The current [handoff](HANDOFF.md) tracks tested commits and outstanding work.

Of the 156 expansion roles, [66 are READY* and 90 are in preview](docs/MODULE_QUALIFICATION_IT_EN.md). READY* applies only to the reviewed local administrative tasks on Linux x86-64.

- **Missing upload confirmation?** Pause the affected profile and [compare the two encrypted copies](docs/RC_RECOVERY_CATALOG_R578.md). Keep both files and verify recovery separately.
- **Review a plugin update** with the [offline catalog inspector](docs/RC_RECOVERY_CATALOG_R578.md). It checks signed metadata and optional package bytes without installing anything.
- **Linux plugin maintenance** supports [tracking signed sequences and reverting a module](docs/RC_RECOVERY_CATALOG_R578.md#r582--catalog-history-and-operator-rollback-on-linux). Inspect the catalog in Plugins before an explicit CLI change.
- **Before release**, review [module qualification](docs/MODULE_QUALIFICATION_IT_EN.md), [independent security controls](docs/AGID_SECURE_DEVELOPMENT.md) and [release policy](docs/RELEASE_QUALIFICATION_POLICY.md).

**Future roadmap:** 90 current RC-scope providers, 70 additional planned providers (160 target total) and 11 shared capabilities. See [approved post-RC roadmap](docs/POST_RC_EXPANSION_ROADMAP.md). Planned providers are not available or qualified.

## r218 — Cloud Drive, iCloud B-In/B-Out and native mobile server consoles

**r217 installable RC0 CI: PASS** [full CI #44246558178](https://github.com/desalvo/multi-backup/actions/runs/44246558178), exact SHA b085abc. Four genuine native installer smoke tests, CephFS/RBD and required field groups passed. The CI-produced unsigned RC0 bundle is not a signed stable public release.

**r218 development preview** adds universal unsigned iOS/iPadOS and Android remote-server clients, responsive server GUI, and seven rclone-backed cloud-drive explorers/mounts (Dropbox, Google Drive, iCloud Drive, OneDrive, ownCloud, Nextcloud, Box). Linux/macOS FUSE and Windows WinFsp mounts are read-only by default; the authenticated server browser exposes directory listing, bounded downloads, and separately opt-in admin upload/delete. iCloud Drive now has native Rust single-file age-encrypted B-In and encrypted create-new B-Out, **PREVIEW, not READY**. Backup catalog is now **34** entries, **16** bounded READY scopes. Non-atomic cloud object deletion/creation and mobile unsigned install require further qualification.

Guides: [platforms](docs/PLATFORMS_R218_EN.md), [mobile](docs/MOBILE_CLIENTS_R218_EN.md), [cloud mount + restore (IT)](docs/CLOUD_DRIVES_MOUNT_RESTORE_R218_IT.md), [iCloud backup (IT)](docs/ICLOUD_B_IN_OUT_R218_IT.md), [optional fresh bilingual brochures](docs/brochures/README.md).



### r039+ Native Rust filesystem and OpenAFS executors (development preview)

Eight generic input filesystem paths to encrypted POSIX chunk storage now include CephFS, GlusterFS and Lustre, requiring an exact pre-mounted Linux RO filesystem and explicit snapshot attestation. Six verified POSIX-store restore outputs can create new directories on POSIX, NFS, SSHFS, CephFS, GlusterFS and Lustre, with exact RW mount checks. The separate OpenAFS plugin streams typed local/SSH-agentless full/incremental vos dump into age/zstd/8+2 protected chunks, and can restore a verified volume dump chain to a NEW AFS volume only, with explicit confirmation. See [IT](docs/PLUGIN_EXECUTORS_R039_IT.md) and [EN](docs/PLUGIN_EXECUTORS_R039_EN.md). These are NOT production certified; provider credentials/keytab, remote recovery and live AFS/ACL/VLDB/HA tests remain open.


## r039 Rust agent and HA cluster work — PREVIEW

[Parallelism and Kubernetes (IT)](docs/CLUSTER_ORCHESTRATION_R039_IT.md), [cluster operations EN](docs/CLUSTER_ORCHESTRATION_R039_EN.md), [AFS agents IT](docs/AGENTS_AFS_R039_IT.md), [AFS agents EN](docs/AGENTS_AFS_R039_EN.md). r039 PR #11 remains draft. Native agent PKG/EXE/DEB/RPM and multi-replica shared PostgreSQL scheduling are under CI; local storage is pinned to one replica. Full platform/AFS recovery and lease write-fencing are NOT certified.


## Manuali operativi e stato r038

La documentazione valida per la corrente anteprima Rust r038 è l'[indice documentale](docs/DOCUMENTATION_INDEX_R038.md), il [manuale IT](docs/OPERATIONS_R038_IT.md), l'[operational manual EN](docs/OPERATIONS_R038_EN.md) e l'[inventario delle funzionalità](docs/FEATURE_INVENTORY_R038.md). I manuali e gli screenshot Python/Tk delle versioni precedenti sono storici; il repack automatico 8+2 è ancora in qualificazione, non certificato come funzione stabile.


**Multi Backup `0.1.0-r018-rc1`** is the last published Python/Tk compatibility build. **Rust-native `0.1.0-r038`** is the active development preview, not yet a certified public RC. License: **EUPL-1.2**.

> **Documentazione predefinita:** i manuali e le brochure fotografiche IT/EN
> sono pubblicati nei percorsi canonici [docs/manuals](docs/manuals/) e
> [docs/brochures](docs/brochures/). Descrivono la Preview Rust corrente,
> non una promozione della release stabile. La baseline r218 approvata
> rimane in [docs/previews/r218](docs/previews/r218/). Vedere anche
> [stato e sorgente dei PDF](docs/PUBLICATION_STATUS.md) e
> [policy di aggiornamento obbligatorio](docs/DOCUMENTATION_POLICY.md).

![Multi Backup dashboard](docs/screenshots/dashboard.png)

**Release-candidate status:** GitHub backup and archive browsing are inherited from the previous `github-backup` tool. Dropbox incremental export and release discovery are new and require integration testing with real accounts. Native packages and RPM repository publishing are defined by CI but are not certified until their complete runners, installer validation, and signing checks have passed.

## Capabilities

- **GitHub plugin (enabled by default):** mirror repositories with Git LFS, retain distinct snapshots, back up metadata, issues/PRs, workflow runs, logs, release assets, GitHub settings and optional user-supplied credentials. All exported backup archives use `age` encryption. The CI artifact cleanup is **opt-in** and conservatively protects distributable artifacts; it can simulate actions before deletion.
- **Dropbox plugin (disabled by default):** read-only Dropbox API, list file revisions and back up changed versions as individual encrypted archives, reuse already verified objects, create timestamped encrypted manifests. **Never modifies or deletes files in Dropbox; never purges local backups.** Dropbox integration is an RC feature requiring live-account testing.
- **Resumable backups:** atomic archives, SHA-256 verification, checkpoint journals, explicit `--restart` to start an independent cycle and `--resume` to retain the interrupted backup identity.
- **Archive explorer:** list, display, extract, Git checkout and optional read-only FUSE mounting.
- **Native GUI:** photographic navy/violet glass Dashboard, Backup, Archives, Restore, Plugins, Encryption, Updates and Settings, plus a native About popup from Help, the toolbar, the sidebar or the macOS application menu. Explicit Start/Resume, local archive deletion with confirmation and real-time progress.
- **Progress:** continuous 4x-antialiased red-to-yellow-to-green progress track and an independently animated busy bead driven by recent backup events. A compact hamburger toggles the navigation. macOS/Windows native builds bundle a tested Rust kernel for progress and conservative CI backfill policy; the Python GUI/backup providers and Linux fallback remain operational until full parity is proven.
- **Two release channels:** `early-release` after a `[full-ci]` commit to `main`, and eventually `stable` after a stable version tag (for example `v0.1.0`). RC1 blocks stable publication until signed native packages and repositories are available. New versions are checked at launch and every six hours by default. Verified installers are staged but never executed without explicit approval.

## Requirements

Python **3.11+** for source execution; `pip install -r requirements.txt` for the graphical interface. GitHub backup additionally requires **Git, Git LFS, GitHub CLI (`gh`), and `age`**; `gh auth login` must have access to the requested repositories. Dropbox requires **age**, an `age1...` recipient, and an access token supplied via the `MULTI_BACKUP_DROPBOX_TOKEN` environment variable or an OS keyring entry (`service=multi-backup`, `username=dropbox`). Never put tokens in CLI arguments or settings files.

For native distributions, package dependencies are checked per platform. Linux RPM package builds are designed for **Rocky/Alma 8, 9 and 10 (x86_64)**, macOS builds target **Ventura 13+ on Apple Silicon and Intel**, and Windows builds target **Windows 11 x64**. Unverified CI builds and unsigned installers must not be treated as production-certified releases.

## Quick start

```bash
# From the source checkout
python3 -m pip install -r requirements.txt
python3 multi_backup.py --version
python3 multi_backup.py plugins
python3 multi_backup.py keys generate --name primary
python3 multi_backup.py backup --backend github --recipient age1YOURPUBLICKEY --progress
python3 multi_backup.py backup --backend github --cleanup-ci-artifacts --keep-ci-runs 5 --cleanup-ci-dry-run --progress
python3 multi_backup.py gui
```

Resume any interrupted GitHub cycle by repeating the same command and settings. Use `--restart` for a brand new cycle; existing complete archives are never silently overwritten.

For Dropbox (explicitly enable the plugin first):

```bash
python3 multi_backup.py plugin enable dropbox
export MULTI_BACKUP_DROPBOX_TOKEN='YOUR_TOKEN'  # Prefer your OS keyring if available
python3 multi_backup.py backup --backend dropbox --recipient age1YOURPUBLICKEY --dropbox-path ''
```

The plugin uses read-only Dropbox permissions and never calls a delete API. Each changed file revision is stored once; repeated cycles reuse SHA-256-verified encrypted archives. Private tokens are never added to a backup by this plugin.

## Browse and recover

```bash
python3 multi_backup.py list --output-dir "$HOME/Multi-Backups"
python3 multi_backup.py browse --identity "$HOME/.config/multi-backup/keys/primary.txt"
python3 multi_backup.py view /path/to/archive.tar.gz.age --identity /path/to/identity.txt
python3 multi_backup.py show /path/to/archive.tar.gz.age path/inside.tar --identity /path/to/identity.txt
python3 multi_backup.py extract /path/to/archive.tar.gz.age /safe/directory --identity /path/to/identity.txt
python3 multi_backup.py checkout /path/to/git-archive.tar.gz.age /fresh/checkout --identity /path/to/identity.txt
```

Use `mount`/`unmount` with `bindfs` on Linux/macOS, or `subst` on Windows; mounting requires a decrypted temporary working copy and therefore a private encrypted storage volume. Never expose decrypted temporary files to shared workstations.

## Release channels and updates

```bash
python3 multi_backup.py settings channel stable
python3 multi_backup.py settings channel early-release
python3 multi_backup.py updates check
python3 multi_backup.py updates download --download-dir "$HOME/Downloads"
```

Update discovery uses the public GitHub Releases API. Binary downloads require a GitHub-provided SHA-256 digest and enforce an HTTPS allowlist. **The RC does not silently install unsigned updates**. Trusted OS code signing, macOS notarization and signing keys for RPM repositories must be configured before enabling unattended upgrades.

The early release points to [GitHub Releases: early-release](https://github.com/desalvo/multi-backup/releases/tag/early-release); stable releases appear in [GitHub Releases](https://github.com/desalvo/multi-backup/releases). RPM `repodata` is generated for each Rocky/Alma version and channel on the `gh-pages` branch. Its `.repo` definitions are deliberately **disabled** (`enabled=0`, `gpgcheck=1`) until RPM and repo metadata signing is available.

## Documentation

- [Rust r038 documentation index and verification status](docs/DOCUMENTATION_INDEX_R038.md)
**Guide operative Rust r038, anteprima di sviluppo:** [Italiano](docs/R038_OPERATIONS_IT.md) · [English](docs/R038_OPERATIONS_EN.md). La r018 Python/Tk rimane l'ultima release distribuita. I manuali PDF generati includeranno un'appendice r038 separatamente identificata; gli screenshot storici sono della r018.

- [User manual, English (PDF)](docs/manuals/Multi-Backup-User-Manual-EN.pdf)
- [Manuale utente, italiano (PDF)](docs/manuals/Multi-Backup-Manuale-Utente-IT.pdf)
- [Brochure, English (PDF)](docs/brochures/Multi-Backup-Brochure-EN.pdf)
- [Brochure, italiano (PDF)](docs/brochures/Multi-Backup-Brochure-IT.pdf)
- [Release channels](docs/RELEASE_CHANNELS.md)
- [Plugin architecture](docs/PLUGIN_API.md)
- [Security engineering](docs/SECURITY.md)
- [Development status and handoff](docs/DEVELOPMENT_STATUS.md)

## Security and limitations

- GitHub Secrets API **does not return the original secret values**. External storage, registries, and services need separate backup policies.
- Network and file errors are reported and archived only when safe; verify the completion report and restore a sample backup periodically.
- CI artifact deletions are **irreversible**, always opt-in, and not provably safe for external systems with undeclared dependencies. Keep a dry run first.
- Dropbox support only backs up file data and basic revision metadata in this RC, not complete Dropbox team/admin settings or sharing ACLs.
- Do not store encryption identities beside backup ciphertext; keep a separate encrypted/offline copy.
- Native GUI and installers are RC builds, not security-audited production software. See [security](docs/SECURITY.md).

### Development

```bash
python3 -m compileall -q .
python3 -m unittest discover -s tests -v
```

**License:** [EUPL-1.2](LICENSE). Contributions: see repository issues and the development handoff.

### Production Gate and macOS drag-and-drop installation (RC)

Every push first runs a single **Production Gate**, including security scanning; native jobs and publication run **only after it passes**. A commit with `[full-ci]` on `main` triggers early-release binaries, while an ordinary version tag targets stable (still blocked pending platform signing policies). You can manually trigger a full release from **Actions → Multi Backup - Production CI → Run workflow**.

The corrected macOS DMG contains only **`Multi Backup.app`**. Drag it into **Applications** and launch from Finder. The application bundle includes the CLI and cryptography helpers; `git` must be available on macOS. The **stable** macOS package requires Developer ID signing, notarization and Gatekeeper testing. Early-release builds use ad-hoc signatures solely for prerelease evaluation and may require explicit macOS Privacy & Security approval. See [Release channels and required GitHub secrets](docs/RELEASE_CHANNELS.md). Previously published, unsigned RC DMGs are not guaranteed to open and should not be installed. Do not bypass Gatekeeper.

### Dropbox integrity verification (r009)

Each newly downloaded Dropbox revision must match its listing file ID, revision, byte count and official Dropbox content hash before encrypted archive creation. A damaged pre-existing ciphertext is preserved and reported, never silently replaced. Dropbox objects without a valid content hash are not accepted.

### Try the macOS app without an Apple Developer account (r010)

To test the native app before general distribution, download `macos-arm64-preview` (Apple Silicon) or `macos-x86_64-preview` (Intel) from the successful **Multi Backup - Production CI** Actions run's Artifacts, or `multi-backup-macos-<arch>.dmg` from the `early-release` prerelease after a completed full CI on main. Verify the SHA-256 checksum included alongside the DMG; open the image and drag its **only visible item, `Multi Backup.app`**, into `/Applications`. No Python installation is required.

**Testing only:** the Mac app is ad-hoc signed, **not** Apple Developer ID signed or notarized. Gatekeeper can block its first launch. First attempt to open the app, then choose **System Settings → Privacy & Security → Open Anyway** if you trust the GitHub Actions build (labels vary by macOS release). Never disable Gatekeeper globally or use a command to strip quarantine. Do not use the preview as a generally trusted software distribution; `stable` still requires developer signing/notarization and all the other platform acceptance tests.


### Native navigation refresh (r011)

The desktop sidebar uses a high-contrast dark-navy design with clean rounded navigation surfaces, vector-drawn icons and explicit white text. This avoids the macOS Aqua Tk button foreground-colour override that could make sidebar labels unreadable. The active page has a vivid blue accent, hover and keyboard-focus feedback. Buttons are operable with mouse or Tab + Return/Space, and the same sidebar renders across macOS, Windows and Linux.

### Simplified GitHub backup (r012)

The desktop app now defaults to just **Backup destination** (the folder where encrypted archives are stored) and **GitHub username**. A one-time GitHub authorization is still necessary for private repositories: use **Connect GitHub account** to run `gh auth login` securely, then **Detect** to fill the name of the authenticated account. The app never stores GitHub access tokens in its settings. The selected account must match the signed-in login; other owners' repositories are not silently included.

**No staging or encryption configuration is required.** Staging is managed automatically inside the selected destination. **Changed in r013:** the first backup asks the user to create a password-protected age X25519 identity. The application now stores `default.agevault`, not `default.txt` (macOS: `~/Library/Application Support/multi-backup/keys/default.agevault`); existing unprotected keys are migrated without rotating the identity. The public recipient is derived from the key automatically. Use **Encryption → Save encrypted recovery copy** to create a separately password-encrypted recovery file, which is required to restore encrypted data if the local vault is lost. If the destination is not on an encrypted volume, temporary decrypted staging data may be exposed to local disk recovery; prefer an encrypted filesystem.

**GitHub Actions CI runs:** Preferences → **CI runs to back up per repo** (default 5) controls recent runs saved, including logs and available artifacts, even with cleanup disabled. **CI runs to keep if cleaning** is a different value and has no effect until the user explicitly selects cleanup in Advanced options. Cleanup runs only after a successful backup; an incomplete backup prevents deletion. The advanced controls can be expanded when necessary.

All GUI action buttons now have rounded glossy rendering and explicit readable labels independently of the macOS Aqua native theme. The sidebar can be collapsed with **Hide navigation** (or Ctrl+B) and reopened with **Show navigation**. Progress is presented as a rounded 3D-style bar with a red→yellow→green position gradient from 0% to 100%.

**Early-release macOS images:** `multi-backup-macos-arm64.dmg` and `multi-backup-macos-x86_64.dmg`, without test-only filename labels. The release is still a clearly marked prerelease, ad-hoc signed and not Apple-notarized. General distribution remains gated on the separate stable signing policy.

## R013 — Password-protected age key and session unlock

The first backup asks to generate a new age encryption key and to set/confirm a strong password of at least 12 characters. The age private key is **not left as a plaintext file**: an AES-256-GCM/scrypt password-protected `default.agevault` is stored outside the application under the private per-user app support directory. Whenever the app opens and a vault exists, it must be unlocked before navigating pages, checking updates or performing operations. The password is required only once in each application session. Software upgrades **do not overwrite the key**. On the first launch after upgrading from a previous version, the old `default.txt` identity is migrated into the vault while retaining the original private key, so older encrypted backup archives remain recoverable.

The **Encryption** page provides *Save encrypted recovery copy*, *Import recovery copy*, *Change vault password* and the vault location. Saving a copy requires re-entering the current password and choosing another password for the new encrypted recovery copy. Copies cannot overwrite existing vault files. No plaintext private key is sent to a destination or stored in preferences. Store the recovery file separately, with its password saved safely. Without the local vault or a recovery copy, backup contents cannot be decrypted.

On macOS devices with Touch ID enrolled, an **optional** biometric shortcut can be enabled **after** the app password has been verified. A signed helper uses a device-only macOS Keychain item protected by the current biometric enrolment; no fingerprints or OS login passwords are captured by Multi Backup. On the next launch, the user can select Touch ID or password. Changing the application vault password disables the previous biometric enrolment. Windows/Linux continue to use password access.

## R013 — Plugin-bound restore and navigation

The new **Restore** sidebar page lets the user select a locally stored encrypted GitHub or Dropbox archive. Both support recovery to a new local destination. Only the original plugin may be used: GitHub backups cannot be restored to Dropbox, and vice versa. For remote GitHub restoration, the app requires the GitHub CLI sign-in and confirmation of a **new** repository belonging to the authenticated owner; it restores the Git mirror and LFS content, never overwriting an existing repository. For remote Dropbox, an access token with `files.content.write` is requested only for the operation, not saved; the upload uses new-file-only semantics and resumable sessions for larger files. The backup archive remains unchanged. Remote reconstruction of all GitHub user settings, Actions metadata and secret values is **not** automated: GitHub Secrets API cannot export secret values. For those archives, local recovery remains available.

The interface uses scrollable content on all pages, preserves the collapsible sidebar and adds keyboard navigation (Ctrl+1 through Ctrl+8). Optional CI cleanup still requires explicit confirmation and runs after successful backup, never before.

## R013 — macOS early-release SSL validation

Update checks and downloads use a trusted `certifi` CA trust bundle packaged inside the actual app, with TLS certificate and host-name validation intact. The previous frozen-Python `CERTIFICATE_VERIFY_FAILED` issue must be resolved without disabling certificate verification. Release asset downloads also require SHA-256 digest verification.


## Explicit Start, Resume, and local archive deletion (r016)

The Backup screen offers **Start - New backup** and **Resume - Continue backup** as independent operations. Start passes --restart and always creates a new cycle ID/name; the previous incomplete checkpoint is safely archived for manual recovery. Resume passes --resume and requires a matching incomplete checkpoint. It never silently starts a new cycle or changes the original cycle ID. Dropbox also preserves its original timestamped manifest name and reuses already verified immutable encrypted objects.

From Archives, choose **Elimina archivio** to remove one explicitly selected local encrypted archive and same-name integrity/metadata companions. Deletion requires an unlocked vault, two-step confirmation including typing the filename, and is blocked while a backup is running or if the archive is referenced by the active GitHub checkpoint. An audit is stored in .state/archive-deletions.jsonl. The command never deletes remote objects or complete backup cycles. Deleting a Dropbox object required by an older manifest can make restoration from that manifest impossible.

The approved dashboard provides separate Start/Resume controls. The sidebar footer lists EUPL-1.2, author Alessandro De Salvo, version and build. Photographic backup storage/server compositions maintain natural aspect ratio with letterboxing as required; they are never stretched to fit.


### Photographic artwork generation

The native installers bundle two **local** server-storage photographic composites made specifically for the hero and bottom sidebar. The approved design preserves the source photo's aspect ratio in both the build and the runtime; no cropped or stretched subjects. For an unpackaged source checkout, with network access run:

    python scripts/create-photo-assets.py

This fetches the free-license photo from a pinned Unsplash URL **at build time**. It is not a runtime dependency, and the installed app never contacts Unsplash. For credited artwork details see docs/PHOTO_CREDITS.md. If building without network access, pre-generate the two local JPG assets before invoking the native packaging script.

### Rust desktop previews — installation tests

The r020 PR CI builds standalone **Python-free** Rust desktop previews alongside the r018 compatibility installers: single-app ad-hoc signed macOS DMGs (Apple Silicon / Intel), Windows x64 Inno Setup installer and ZIP, and an Ubuntu 24.04 x64 archive. These are **not signed stable releases**; real-account provider parity, Mac notarization, Windows code-signing and EL8/9/10 RPM builds remain open.

The r020 Rust desktop now keeps the age identity only in zeroizing memory after vault unlock, supports authenticated local and remote restore without a plaintext key file, bundles a Mac Touch ID adapter (hardware certification pending), and includes Python-free preview RPM build jobs for Rocky/AlmaLinux EL8–10. These previews are not signed stable installers. See [native migration acceptance inventory](docs/RUST_PORT_INVENTORY.md).

The native Rust GUI now enforces vault unlock at startup using the exact legacy OS-specific application settings location, supports native read-only update discovery and verified (never auto-installed) download staging, and requires a vault before starting backups. The r020 branch remains a preview requiring real-account functional parity and production trust qualification.


## Experimental r021 chunk store and Rust server (draft PR #9)

A separate, opt-in Rust storage format can create **one logical backup**
containing GitHub repositories, CI, metadata and Dropbox namespaces. Objects
are HMAC-addressed, zstd-compressed and individually encrypted with age, with
optional/automatic 8+2 Reed–Solomon parity and selective restore to new paths.
Existing tar.gz.age backups and Python release builds are left untouched.

Rust native CLI: storage init / backup / list / protect / repair / restore.
The experimental Rust web server has responsive read-only browsing, authenticated
selective export to a fresh server-side directory, Argon2id local login,
CSRF checks and append-only audit. Dockerfile, Compose, Helm, Kustomize and a
compiled Kustomize wizard are included **as development artifacts**, not as a
production-certified/public image. LDAP/OIDC/SMTP, ZIP volumes, storage
conversion, live mounts, GUI configuration and provider parity remain open.

- [Storage architecture, object diagram, repair and migration](docs/CHUNK_STORAGE_V1.md)
- [Server deployment, identity/security and registry CI](docs/SERVER_DEPLOYMENT.md)
- [Original visual asset provenance](docs/PHOTO_CREDITS.md)

**PR #9 was merged to main as a development-only source baseline after green production CI. Do not publish a stable installer, server image or recovery guarantee before full real-provider restored-data acceptance, signing, update/rollback validation and secure configuration.**


### Rust storage v1 — certified behavior vs development-only functionality

The new experimental branch supports keyed deduplicated age+zstd chunks,
an encrypted logical manifest across ALL provider namespaces, 8+2 erasure
protection, read-only verification, ZIP64 portable-volume export/import,
multi-file and folder restore, and streaming migration of **multiple legacy
tar.gz.age archives into one logical backup**. Migration does not delete
the old archives, and no plaintext full tar staging file is created.

Commands (from the Rust binary, not the legacy Python launcher):

```bash
# Storage must already exist and be decryptable with the identity.
multi-backup-native storage verify --root ~/Multi-Backups --identity /keys/age.txt --id BACKUP_ID
multi-backup-native storage export-zip \
  --root ~/Multi-Backups --identity /keys/age.txt \
  --id BACKUP_ID --destination ~/backup-portable --volume-mib 2048
multi-backup-native storage import-zip \
  --root ~/imported-storage --identity /keys/age.txt --bundle ~/backup-portable

# JSON array includes all legacy parts of ONE backup cycle:
# [{"namespace":"github","archive":"/path/repo.tar.gz.age"},
#  {"namespace":"ci","archive":"/path/ci.tar.gz.age"},
#  {"namespace":"metadata","archive":"/path/metadata.tar.gz.age"}]
multi-backup-native storage migrate-legacy \
  --root ~/Multi-Backups --identity /keys/age.txt \
  --label "Imported legacy cycle" --archives-json sources.json
```

Only the future full qualification suite can warrant complete certification:
signed installers, production identity vault compatibility, real provider
backup+restore, signed/verified releases, TLS/OIDC/LDAP/SMTP integration,
live filesystem mounts and migration/upgrade rollback are still missing.
See [certification matrix](docs/RC_CERTIFICATION_MATRIX.md).


### r023 development: storage UI and server identity backends

Rust native desktop includes a Storage chunk section for one logical backup
per cycle, with encrypted chunk verification, selective restore, ZIP64
import/export, migration and non-destructive relocation. It currently
requires an external age identity file, pending vault memory integration.

Server optional authentication: local Argon2id, LDAPS, and OIDC
authorization-code/PKCE. SMTP(S) can send a session/CSRF-protected test email.
No external providers are enabled by default; see SERVER_DEPLOYMENT.md
and RC_CERTIFICATION_MATRIX.md for required secrets and acceptance tests.


### Experimental read-only live mount

The Rust web server can optionally expose one logical backup as a read-only WebDAV volume over HTTPS, mapping all provider namespaces into the same virtual tree. Enable using auth.dav.enabled in Helm and a separate dav-password Secret (32+ characters). Default disabled. This is an experimental OS WebDAV mount, not a FUSE/WinFsp filesystem driver. See docs/SERVER_DEPLOYMENT.md.


**Reverse compatibility:** the Rust Storage chunk page and CLI can export a complete logical v1 backup to one age-encrypted legacy tar.gz.age stream. Existing source data is never overwritten. The multipart ZIP64 format remains the preferred portable transport.


## Debian 12 / 13 native Rust packages (experimental)

The Production CI and early-release workflow now build and install verified
native Rust **.deb** packages on Debian 12 Bookworm (LTS) and Debian 13 Trixie
(stable), for **amd64** and **arm64**. Each binary is compiled on the target
architecture and Debian runtime, and packaging checks the exact executables,
desktop entry, license, runtime library dependencies and SHA-256.
The package is named multi-backup-rust and installs the GUI executable
multi-backup-rust and CLI multi-backup-native. These are preview artifacts;
signatures and independent recovery certification are not yet complete.

## Private anti-ransomware architecture handoff

See docs/PRIVATE_ARCHITECTURE_WORKFLOW.md for the offline AES-256-encrypted
PDF workflow. The diagram source and any actual topology, credentials, keys
or infrastructure parameters must remain **outside this public repo**.
GitHub CI rejects plaintext/private artifacts under docs/private. The
operator chooses the PDF password locally; no password is sent to CI or
ChatGPT. No encrypted final PDF can be committed until the operator has
created and validated it with their chosen password.


## Rust native r038 — real plugin execution preview

The release focus is the compiled Rust GUI/CLI and functionally tested **new** backups. Old Python-created archive byte compatibility is optional, not an RC blocker; no old data or keys are automatically deleted.

The common Rust executor implements POSIX → encrypted POSIX chunk storage and verified restore into a **new** directory. On Linux, read-only **NFS, SMB/CIFS, SSHFS and GPFS CES** mounts can be experimental input sources to the POSIX encrypted store. These require the *exact* read-only mount and an explicit snapshot-attestation flag. The operator's attestation cannot prove backend snapshot or metadata consistency; production qualification remains open.

```bash
age-keygen -o /private/keys/backup-age.txt
multi-backup-native storage init --root /private/backup-store --recipient age1PUBLIC_KEY
multi-backup-native plugins backup --input posix --output posix --source /home/user/data --root /private/backup-store --identity /private/keys/backup-age.txt --label "Native backup" --json
multi-backup-native plugins restore --input posix --output posix --root /private/backup-store --identity /private/keys/backup-age.txt --id BACKUP_ID --destination /home/user/new-restore
# On Linux, for a separately prepared read-only NFS snapshot source:
multi-backup-native plugins backup --input nfs --output posix --source /mnt/nfs-snapshot --source-snapshot-attested --root /private/backup-store --identity /private/keys/backup-age.txt --label "NFS snapshot"
```

For GPFS CES use `--input gpfs --input-gpfs-access ces-nfs|ces-smb`. No remote mounts, proprietary clients, overwrite or automatic remote deletion are performed. See [plugin architecture](docs/PLUGIN_API.md) and [RC gates](docs/RC_CERTIFICATION_MATRIX.md).


## Rust r038 — full/incremental backups, chain-preserving purge and GC

A new Rust backup can be **full** (`--mode full`) or **incremental**
(`--mode incremental --parent BACKUP_ID`). Incremental manifests retain
a complete logical file inventory but only introduce new immutable chunks
when bytes change. File statistics include count, uncompressed size,
compressed size, compressed+deduplicated size and new compressed increment
data. `storage info` also shows the complete chain and reference full.

```bash
multi-backup-native storage backup --root /private/backup-store --identity /private/keys/backup-age.txt --sources-json sources.json --label "Full" --mode full
multi-backup-native storage backup --root /private/backup-store --identity /private/keys/backup-age.txt --sources-json sources.json --label "Increment" --mode incremental --parent FULL_OR_PREVIOUS_INCREMENT_ID
multi-backup-native storage info --root /private/backup-store --identity /private/keys/backup-age.txt --id INCREMENT_ID
multi-backup-native storage verify-chain --root /private/backup-store --identity /private/keys/backup-age.txt --id INCREMENT_ID
multi-backup-native storage delete-backup --root /private/backup-store --identity /private/keys/backup-age.txt --id OLD_BACKUP_ID --confirm-id OLD_BACKUP_ID
multi-backup-native storage gc-preview --root /private/backup-store --identity /private/keys/backup-age.txt
# Only after reviewing preview and explicitly confirming:
multi-backup-native storage gc-collect --root /private/backup-store --identity /private/keys/backup-age.txt --confirm ERASE-ORPHANS
```

A confirmed deletion automatically re-links direct descendants or promotes
incremental successors to full when the deleted ancestor was a full.
Protected successors must be explicitly unprotected first. **Purge does not
free physical chunk space**. The separate manually confirmed GC only
removes old unreferenced encrypted data after a grace period (default 48h).
Partially live parity groups cannot yet be repacked safely, so their
obsolete member chunks are temporarily retained. Native scheduler
`schedule run/daemon` supports full/incremental jobs and periodic
chain verification, defaulting to complete-chain checks; production
deployment and UI-based schedule persistence still require acceptance.
These r038 features are development previews, not a published stable RC.
### Proxmox LXC server appliances (preview)

[Debian 12/13 amd64 template build, Create CT and secure first-run guide](docs/LXC_TEMPLATES_R221.md). CI generates exact-source `.tar.zst` templates; actual PVE boot is pending field qualification.
