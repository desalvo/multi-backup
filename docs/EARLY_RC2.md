# Multi Backup 0.1.0 RC2 · Early Release · r649

Solo laboratorio con dati sacrificabili. Usare esclusivamente i file elencati nel manifesto firmato della RC2. Gli asset storici sul canale possono appartenere ad altre build. Nessun aggiornamento automatico della stabile.

La versione dei pacchetti è RC2 r649. I comandi interni possono ancora mostrare le revisioni storiche r057 e r066. Verificare lo SHA della build nel manifesto.

Internal version output can still display historical r057 and r066 identifiers. Identify RC2 r649 by the signed build manifest.

For isolated testing with disposable data. Select only files from the signed RC2 index. Other assets on the rolling channel may belong to older builds. Stable upgrades remain disabled.

## Verifica prima di installare / Verify before installation

Controllare l’impronta GPG su un canale indipendente. Eseguire i comandi da una directory privata appena creata. Servono Bash, curl, GnuPG, sha256sum e Python 3. Confrontare anche il nome di ogni file scaricato con il manifesto.

Confirm the GPG fingerprint independently. Start in a fresh private directory with Bash, curl, GnuPG, sha256sum and Python 3. Verify every additional asset against the signed list.

```bash
set -euo pipefail
umask 077
cd "$(mktemp -d)"
fp=A19A20A4D28CC6F9C96539A8DA90E8EE7BA74433
url=https://github.com/desalvo/multi-backup/releases/download/early-release
for f in MB-Early.gpg SHA256SUMS-RC2 SHA256SUMS-RC2.asc mb-early.py; do
  curl -q --proto '=https' --proto-redir '=https' -fsSLO "$url/$f"
done
gpg --batch --with-colons --show-keys MB-Early.gpg |
  awk -F: -v expected="$fp" '$1=="pub"{n++} $1=="fpr" && !k{k=$10} END{exit !(n==1 && k==expected)}'
gpgv --keyring "$PWD/MB-Early.gpg" SHA256SUMS-RC2.asc SHA256SUMS-RC2
grep '  mb-early.py$' SHA256SUMS-RC2 | sha256sum --strict -c -
```

## DNF e APT / DNF and APT

Su una delle piattaforme Linux elencate eseguire una volta per ogni nuova revisione firmata. Il programma verifica origine, firma, scadenza, progressivo e archivio per piattaforma. Seleziona un repository locale sotto `/var/lib/multi-backup-early`. Attiva una sorgente dedicata in DNF o APT. Non installa pacchetti.

Run once per new signed revision on a supported Linux system. The helper validates the signature, expiry, sequence and platform archive, then enables a local file repository under `/var/lib/multi-backup-early`. It leaves installed packages untouched.

```bash
sudo python3 -I mb-early.py "$fp"
```

| Sistema / System | CPU | Installazione a scelta / Choose a package |
|---|---|---|
| AlmaLinux, Rocky Linux 8, 9, 10 | x86_64 | `sudo dnf --refresh install multi-backup-server` |
| Debian 12, 13 | amd64, arm64 | `sudo apt update && sudo apt install multi-backup-server` |
| Ubuntu 24.04 | amd64 | `sudo apt update && sudo apt install multi-backup-rust-rc` |

Su EL e Debian scegliere anche `multi-backup-rust` per il desktop o `multi-backup-agent` per l’agente. Ubuntu unisce desktop, CLI e agente. Verificare che i repository della distribuzione forniscano le dipendenze, tra cui age e, per il desktop, gh e Git LFS. Su EL possono servire repository aggiuntivi. Mantenere i controlli GPG. Il server rimane disattivato finché non si configurano segreti, autorizzazioni, TLS e `/etc/multi-backup/server.env`.

On EL and Debian, use `multi-backup-rust` for desktop or `multi-backup-agent` for the agent. Ubuntu combines desktop, CLI and agent. Check distribution dependencies including age and, for the desktop, gh and Git LFS. EL may need additional repositories. Keep signature checks enabled. Configure credentials, permissions, TLS and `/etc/multi-backup/server.env` before starting the server.

## Altri sistemi / Other systems

- Windows x64, EXE e ZIP desktop, EXE agente. macOS Intel e Apple Silicon, DMG desktop e PKG agente. Verificare gli hash. Nessuna attestazione Authenticode o notarizzazione Apple. Rispettare i controlli del sistema operativo.
- Windows x64 desktop EXE and ZIP, agent EXE. macOS Intel and Apple Silicon desktop DMG, agent PKG. Verify file hashes. No Authenticode or Apple notarization claim. Keep platform protections enabled.
- Docker Hub, server Linux amd64 e arm64. Usare `docker pull desalvo/multi-backup:early-release` e confrontare `docker image inspect --format '{{.Id}}' desalvo/multi-backup:early-release` con il file firmato `image-amd64.id` o `image-arm64.id`. Configurare segreti personali, dati persistenti e accesso HTTPS prima dell’avvio.
- For Docker Hub, compare the local image ID with the signed platform ID before running the server. Provide private credentials, persistent storage and secure HTTPS ingress. Never use public test credentials.
- Proxmox VE, importare il template CT Debian 12 o 13 amd64 `.tar.zst` in uno storage per template. Creare un nuovo CT non privilegiato e avviare `multi-backup-setup` dalla console. La verifica del filesystem non certifica l’avvio su un host PVE.
- Import the Debian 12 or 13 amd64 system template to Proxmox VE template storage. Create a fresh unprivileged container and run `multi-backup-setup` in its console. Root filesystem checks do not certify a live PVE boot.

In caso di interruzione ripetere lo stesso comando di sincronizzazione. Il client verifica lo snapshot firmato in sospeso. Disabilitare la sorgente alla revoca o alla scadenza. La verifica temporale riguarda l’attivazione e il ripristino, non le transazioni successive del gestore pacchetti.

After interruption repeat the sync command to verify and complete the pending selection. Disable the source at revocation or expiry. Expiry is enforced during activation and rollback. Installed packages and already enabled local metadata do not automatically expire.

## Aggiornamento e ripristino / Upgrade and rollback

Prima di aggiornare salvare configurazione, chiavi, database e dati in una copia verificata. Dopo la sincronizzazione controllare la transazione con `dnf --refresh upgrade --assumeno multi-backup-server` o `apt update` e `apt -s install multi-backup-server`. Provare autenticazione, backup e recupero in una nuova directory. `sudo python3 -I mb-early.py "$fp" --rollback` riseleziona solo lo snapshot RC2 precedente, se presente e ancora valido. La prima installazione non ne ha. Non modifica binari, database o dati.

Save and verify configuration, keys, database and data before upgrading. Inspect the package transaction and test login, backup and restore to a fresh directory. The explicit rollback command switches only the repository pointer to a previous, still valid RC2 snapshot. A first installation has none. Recover installed binaries and state from a compatible verified backup. No automatic data downgrade.

## Ambito e rischio / Scope and risk

- Cataloghi Linux x86_64 e aarch64 con 90 moduli indipendenti ciascuno. Verificare l’impronta SHA-256 della chiave pubblica Ed25519 `cd85e26a5041c052be0e33d7936f80aa454a2ddc251660d1348404dac66ca3f4`. Autorizzare localmente chiave, impronta del modulo e ruoli. Nessuna abilitazione automatica. Dei 284 ruoli di laboratorio, 166 hanno prove di servizio circoscritte e 118 restano limitati ai dati sintetici. Consultare `TECHNICAL-SCOPE.json`.
- Each Linux catalog carries 90 modules. Verify the Ed25519 public key, then explicitly authorize the signer, module digest and roles locally. Of 284 lab roles, 166 have bounded service evidence and 118 remain synthetic-only. Negative admin checks, offline media recovery and shared filesystem tests do not certify live providers or physical hardware.
- MB-58 include Pillow 13.0.0 come wheel offline nell’archivio `Pillow-13.0.0.zip` dei pacchetti applicativi. Nessuna importazione o installazione automatica. CVE-2026-137940, evitare ImageMath e immagini non fidate. Deroga Early fino alle 00 UTC del 6 gennaio 2027, con revoca anticipata se cambiano i presupposti.
- MB-58 covers the offline Pillow 13.0.0 wheel only for this candidate. No automatic activation. Avoid ImageMath and untrusted images. The exception ends 2027-01-06 00 UTC or earlier if the risk changes. Signed metadata can expire earlier. Stable release and production remain blocked.
