# Multi Backup r221 — Proxmox LXC appliance / appliance LXC

## Download and creation / Download e creazione

The exact-source integrated RC workflow and the independently dispatchable `lxc-templates-r221.yml` workflow build two amd64 system-container rootfs archives (not OCI images or vzdump backups):

- `multi-backup-server_0.1.0-r224-debian12_amd64.tar.zst`
- `multi-backup-server_0.1.0-r224-debian13_amd64.tar.zst`

Download the artifact `multi-backup-lxc-templates-r224` from a successful Actions run, extract the outer artifact ZIP, check `SOURCE_SHA` against the requested commit and `sha256sum -c SHA256SUMS`. These are unsigned development artifacts, not a stable release. Do not rely on checksums obtained from an untrusted third party.

In Proxmox VE choose a storage supporting Container template (vztmpl), upload the selected .tar.zst via the UI or copy it to the template cache (default directory storage local: /var/lib/vz/template/cache). Create CT, set hostname and a unique root password or authorized SSH key, select the uploaded template, choose unprivileged, 2 cores, 2048–4096 MiB RAM, 16 GiB root disk as an initial estimate; add dedicated persistent data storage according to the backup workload. No privileged mode, nesting or device passthrough required. Set network/VLAN, DNS and firewall according to your site.

Example on the Proxmox host (choose an UNUSED CT ID and your own storage and bridge):

```bash
pct create 220 local:vztmpl/multi-backup-server_0.1.0-r224-debian13_amd64.tar.zst \
  --hostname multi-backup --ostype debian --unprivileged 1 \
  --cores 2 --memory 4096 --swap 512 --rootfs local-lvm:16 \
  --net0 name=eth0,bridge=vmbr0,ip=dhcp --onboot 1
pct start 220
pct enter 220
multi-backup-setup
```

Set a root password or SSH key using Proxmox's normal creation mechanism if remote administration is required. The template ships OpenSSH disabled and no default root/admin password, authorized key or pre-generated host keys. The native server and native CLI, age, systemd service and first-run wizard are included. No Python or Docker runtime.

## First-run / Configurazione iniziale

Inside the new guest as root run `multi-backup-setup`. Choose direct HTTPS (default), HTTP behind an external TLS terminator, local loopback-only, or an external hardened HTTPS/mTLS gateway, set the admin password through the native secure prompt, confirm INITIALIZE. The wizard generates a unique age key and initializes a NEW encrypted store. In hardened mode it creates separate 64-hex gate and recovery credentials. It refuses to overwrite an existing store/configuration; partial failure preserves any created keys. Never retry by deleting keys. The wizard enables the service only after configuration. The backend remains loopback-only. For local mode, add your own root public key through Create CT (SSH public key), or use `pct push` to install your own public key in /root/.ssh/authorized_keys inside the guest, owner root mode 0600. Then run `multi-backup-enable-ssh` inside the CT. It checks the authorized key file, generates unique host keys, validates the configuration, and explicitly enables key-only SSH. It disallows password and keyboard-interactive login, limits TCP forwarding to local 127.0.0.1:8080, and disallows agent/X11/tunnel forwarding. Restrict SSH with the PVE firewall to your administration network. On your workstation, ensure port 8080 is free and run `ssh -N -L 127.0.0.1:8080:127.0.0.1:8080 root@CT_IP`, then open http://127.0.0.1:8080. Verify the fresh SSH host key through the PVE console before trusting it. Never publish the HTTP backend. The direct HTTPS mode installs and configures the bundled NGINX proxy on TCP 443, with an explicit IPv4/IPv6 source CIDR allowlist (or the explicit choice ANY, which is not recommended outside a protected network). No HTTP port 80 in direct HTTPS mode and no direct Rust backend access in either network mode. Enter the DNS name or IPv4 address clients actually use. The wizard generates a unique self-signed TLS certificate with the correct SAN or imports a supplied certificate chain and private key. Self-signed certificate trust must be established on the client through a verified out-of-band fingerprint, not by ignoring TLS errors. The configured HTTPS origin must match the browser URL exactly. Reconfigure the network allowlist or certificate by running `multi-backup-https configure` as root; this does not change the stored age identity or admin password. The separate hardened mode still requires an independently configured trusted HTTPS/mTLS gateway. Direct HTTPS is NOT mTLS and does not replace network isolation or offline recovery authorization. No automatic public Route. The MOTD and the LXC web login page remind operators of multi-backup-setup and multi-backup-enable-ssh.

Store data under /var/lib/multi-backup/data, exports under /var/lib/multi-backup/exports, audit under /var/log/multi-backup. To mount additional PVE-managed storage, arrange ownership in the guest and persistent mount before setup. Back up /etc/multi-backup/secrets/age-identity separately and securely; never clone an initialized CT as a new independent appliance. Keep recovery authorization separately protected. A CT backup is not itself an independent anti-ransomware vault. For existing age stores use manual import/configuration (do not generate a replacement identity). PostgreSQL cluster deployment and gateway configuration remain separate.

## Acceptance / Collaudo

CI builds both complete Debian rootfs archives using the signed Debian repositories, compiles Rust binaries on Debian 12 for glibc compatibility, validates the extracted files, verifies absence of cloned credentials/identity and runs the actual server as a non-root account in a chroot with isolated test data. CI artifacts contain SOURCE_SHA and SHA256SUMS. This does not prove a real PVE unprivileged boot or systemd sandbox behavior; verify on PVE 8/9 before production. Run `pct exec 220 -- systemctl status multi-backup-server` and `pct exec 220 -- curl -fsS http://127.0.0.1:8080/healthz` after setup, then restart CT and verify persistence, actual authenticated backup/restore and gateway isolation. No signing or automatic stable publication yet.

- LXC rootfs build explicitly checks Debian Release signatures using the updated archive keyring obtained from signed Bookworm packages, applies signed security updates, records installed Debian package versions and uses a private mount namespace. Extraction smoke also tests authenticated login and backup list; actual PVE boot and interactive first-run remain pending.

## HTTP behind external TLS termination / HTTP dietro reverse proxy
Select `http` in the first-run wizard. Enter the **public HTTPS name** (not the internal CT address) and trusted proxy IPv4/IPv6 source addresses, subnet CIDRs or inclusive ranges. The CT NGINX listener is port 80, no local certificate is necessary. It accepts only configured peers with `X-Forwarded-Proto: https` and the configured public Host; it still injects the internal private gate and never injects recovery approval. The Rust backend remains 127.0.0.1:8080, the browser origin remains HTTPS and cookies remain Secure. No public plain HTTP login. Restrict port 80 at the PVE firewall to the same proxy IPs/subnets/ranges; use a private VLAN or isolated network because the proxy-to-CT hop is plaintext. The proxy must terminate TLS, redirect or reject HTTP clients, overwrite forwarded headers, and preserve the original Host. Example NGINX location on the external TLS virtual host:

```nginx
location / {
    proxy_pass http://CT_PRIVATE_IP:80;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Proto https;
    proxy_set_header X-Forwarded-For $remote_addr;
    proxy_set_header X-Multi-Backup-Private-Gate "";
}
```

In HTTPS mode the default certificate is generated uniquely during setup (self-signed, SAN, 365 days); use `multi-backup-https configure` as root **inside the CT** to regenerate or import a replacement PEM chain and matching key, adjust the access list, or switch between direct HTTPS and HTTP proxy for the same public origin. A candidate is checked before activation; no change to age identity or backup store. No web upload of root-owned TLS keys yet. Actual PVE boot and deployment behind a real external proxy remain field acceptance tasks.

### Access-list syntax (both HTTPS and HTTP-proxy modes)
Enter a space-, comma- or semicolon-separated list, for example `192.168.10.5, 192.168.20.0/24, 192.168.30.10-192.168.30.25; fd00::5 fd00:1::/64 fd00:2::10-fd00:2::20`. Both ends of a range are included. A native Rust utility validates IPv4/IPv6 and emits exact equivalent NGINX CIDRs, rejecting reversed/mixed-family ranges, malformed IPs, noncanonical subnets, universal networks and malformed/injected directives. HTTP proxy mode forbids ANY or full-family access, including combinations covering all addresses. HTTPS allows explicit ANY only. Prefer a dedicated subnet containing only trusted reverse proxies: every allowed source can present forwarded HTTPS headers on the plaintext hop. Use the same restrictions at the PVE firewall. Change the list from inside the guest using multi-backup-https configure.

## r628 · Reading hybrid archives / Lettura degli archivi ibridi

In r627, the Debian 12 and 13 images carried distribution age 1.1.1 and 1.2.1 respectively. Both refused a test file encrypted to a default age 1.4.0 hybrid identity. Treat those images as classic-only. Preserve the original identity and registry. A different key cannot recover old ciphertext.

The r628 trial adds the versioned private helper only to newly built appliances. The build checks the archive and upstream Sigsum proof. Setup selects the root-owned helper, checks its manifest and requires hybrid recipients for new stores. Recovery accepts the original classic or hybrid key. The server and installed setup use MULTI_BACKUP_AGE_MODE=private-linux. Set this variable for manual Multi Backup CLI operations in the new guest as well. Distribution tools remain available separately. A missing or invalid receipt stops private operations. Never change modes to work around an integrity failure. This does not upgrade existing guests or qualify the standalone server install.

Le immagini r627 di Debian 12 e 13 contenevano rispettivamente age 1.1.1 e 1.2.1. Entrambi hanno rifiutato il file di prova cifrato per una chiave ibrida predefinita di age 1.4.0. Usare quelle immagini solo per il formato classico. Conservare identità originale e registro. Una chiave diversa non consente il recupero dei dati esistenti.

Le nuove immagini di prova aggiungono age 1.4.0 in un percorso riservato. La build verifica archivio e prova Sigsum del fornitore. Il primo avvio verifica il manifesto e richiede una chiave ibrida per i nuovi archivi. Il recupero conserva la chiave originale classica o ibrida. La procedura di configurazione e il servizio impostano MULTI_BACKUP_AGE_MODE=private-linux. Impostare la stessa variabile nelle operazioni manuali con la CLI Multi Backup nel nuovo ambiente. Gli strumenti di distribuzione restano separati. In caso di errore di integrità, ripristinare il pacchetto verificato. Nessun aggiornamento automatico delle installazioni esistenti o qualifica del server installato separatamente.

In each extracted root, test classic-to-private recovery, hybrid backup and restore, rejection with a missing receipt, wrong key and duplicate location. The fixture runs in a disposable chroot. Actual Proxmox boot and distribution signing remain outside this trial.

In ciascuna immagine estratta la prova copre il recupero del formato classico con il nuovo lettore, il ciclo ibrido e il rifiuto in assenza della ricevuta o con chiave errata o destinazione duplicata. Il test usa un ambiente chroot temporaneo. Restano esclusi l’avvio effettivo su Proxmox e la firma di distribuzione.
