# Failover su tre VM Proxmox / Three-guest failover

## Italiano

Il percorso più semplice usa la console web Proxmox. L'osservatore legge lo stato delle VM e indica esattamente quando usare **Stop** e **Start**. Non ha bisogno del permesso di spegnimento in questa modalità. Non configurare Redfish. Non condividere accessi, IP privati, certificati o token in chat, nel repository o in GitHub Actions.

### Preparazione

1. Creare tre VM QEMU/KVM usa e getta su una rete privata isolata. Come dimensionamento iniziale suggeriamo Ubuntu Server 24.04, 2 vCPU, 4 GiB di RAM e 30 GiB di disco per VM. Usare nomi brevi `mb-lab-1`, `mb-lab-2`, `mb-lab-3`, tre IP fissi e il tag Proxmox `mb-ha-lab`. Impostare UUID SMBIOS, machine-id, chiavi SSH e dischi distinti. Evitare dischi condivisi, migrazioni, ripristino automatico e gestione HA Proxmox delle tre VM. Una VM per hypervisor è preferibile. Anche tre VM sullo stesso host possono verificare il guasto di un guest.
2. Su ogni guest predisporre PostgreSQL 16 controllato solo da Patroni, etcd e TLS. Usare i modelli [etcd](../packaging/ha/etcd-node.env.example) e [Patroni](../packaging/ha/patroni-node.yaml.example) adattando nomi, indirizzi, certificati e segreti locali. Usare scope dedicato `mb-lab`, nomi Patroni uguali agli hostname brevi e ai nomi Proxmox, replica TLS, modalità sincrona strict con un partner e `synchronous_commit=remote_apply`. I servizi systemd `etcd` e `patroni` devono avviarsi al boot. Verificare che il nodo precedente riparta sotto Patroni e possa riallinearsi prima di accedere ai dati. Usare solo dati sintetici sacrificabili.
3. Usare un computer Linux esterno alle tre VM, anche già esistente, con Python 3.11+, SSH e accesso HTTPS alla porta 8006. Non serve un runner GitHub. Seguire la configurazione comune più sotto. Il programma non installa i servizi.
4. Dalla radice del checkout verificato, eseguire il controllo di sola lettura. Confermare a vista VMID, UUID e nome del leader nel pannello Proxmox. Se la verifica fallisce fermarsi.

```bash
python3 scripts/ci/ha-three-vm-proxmox.py
```

Solo in una finestra di laboratorio approvata, usare il comando seguente sostituendo il VMID mostrato dal controllo. Il comando richiede un'ulteriore conferma digitata sul terminale. Lo Stop brutale può danneggiare i dati.

```bash
python3 scripts/ci/ha-three-vm-proxmox.py --operator-vmid VMID
```

Attendere la richiesta di **Stop** prima di intervenire sulla sola VM indicata. Non usare Shutdown e non spegnere l'hypervisor. Attendere la richiesta di **Start** prima di riaccenderla. Se il comando si interrompe, controllare localmente lo stato delle operazioni, il quorum e l'esclusione del vecchio scrittore prima del recupero. Il programma può lasciare la VM spenta se l'elezione è incerta. Non ripetere una richiesta ambigua. In modalità automatica facoltativa, sostituire `--operator-vmid` con `--power-vmid` solo dopo aver abilitato localmente il permesso temporaneo descritto sotto.

## English

Use three disposable, isolated QEMU/KVM guests with distinct disks, SMBIOS UUIDs, machine IDs, SSH host keys and fixed addresses. Suggested starting point per guest is Ubuntu Server 24.04 with 2 vCPUs, 4 GiB RAM and 30 GiB disk. Match the short hostname, Proxmox name and Patroni member name as in the inventory. Add the exact tag `mb-ha-lab`. Disable migration, automatic restart and Proxmox HA for these guests. Separate hypervisors are preferable. Never use production guests or data.

Prepare PostgreSQL 16 under Patroni only, etcd and TLS from the [etcd](../packaging/ha/etcd-node.env.example) and [Patroni](../packaging/ha/patroni-node.yaml.example) templates. Adapt all addresses, names, credentials and certificates. Use a dedicated scope, strict synchronous mode, one synchronous partner and remote_apply. The etcd and patroni units must start on boot. Validate safe rejoin under Patroni. Run the observer outside the guests on a Linux host with Python 3.11+, SSH and HTTPS access to Proxmox on port 8006. No GitHub runner or Redfish required. The observer does not provision infrastructure.

Run the two commands above from a verified checkout. The first is read-only. Before a separately approved destructive drill, verify the VMID, name and UUID in Proxmox, substitute that VMID in the second command and type the confirmation. Wait for the explicit Stop prompt. Stop only that VM in the web UI, never the hypervisor. A hard stop can damage data. Use Start only when prompted after election. On failure inspect task status, quorum and fencing before recovery. The guest may be left off if election is uncertain. Never repeat an ambiguous request. Optional API control uses `--power-vmid` instead of `--operator-vmid`.

## Configurazione comune / Shared setup

- **Proxmox** · Creare un utente di laboratorio e un token a privilegi separati e scadenza breve. Assegnare a entrambi `VM.Audit` sui soli tre percorsi `/vms/<vmid>`. Per la modalità API aggiungere temporaneamente `VM.PowerMgmt` solo sul primario identificato e rimuoverlo subito dopo la prova. / Grant the lab user and its short-lived, privilege-separated token VM.Audit only on the three VM paths. Temporarily grant VM.PowerMgmt on the confirmed primary only for API control. Revoke after use. See [Proxmox permissions](https://github.com/proxmox/pve-docs/blob/master/pveum.adoc) and [QEMU operations](https://github.com/proxmox/qemu-server/blob/master/src/PVE/API2/Qemu.pm).
- **Observer** · In `/etc/multi-backup` creare i file indicati sotto. Directory e CA di root protette da scrittura. Usare un gruppo dedicato per l'osservatore non privilegiato. / Keep the directory and trust bundle root-owned and non-writable by others. Use a dedicated group for the unprivileged observer.

| File | Mode | Contenuto / Content |
| --- | --- | --- |
| proxmox-ha-lab.json | root:lab 0640 | [Modello / Template](../packaging/ha/proxmox-ha-lab.json.example). Sostituire tutti i dati / Replace all example values. |
| pve-ca.pem | root:lab 0640 | CA attendibile per il nome DNS API / Trusted CA for API DNS name |
| pve-token | root:lab 0640 | Una sola riga locale / One local line `user@realm!tokenid=secret` |

- **SSH** · Usare un account dedicato `mbprobe` con chiavi host verificate e alias SSH come in inventario. Autorizzare in sudo solo il comando esatto `/usr/bin/cat /sys/class/dmi/id/product_uuid` senza password. Su ogni VM predisporre `/etc/multi-backup/patronictl.yml` con scope, namespace ed endpoint etcd TLS accessibili in sola lettura. / Pin the guest host keys out of band. Use SSH aliases for the dedicated mbprobe login. Permit only that exact DMI read via passwordless sudo. Supply a separate read-only patronictl configuration with the matching scope, namespace and TLS etcd endpoints. Do not expose Patroni administration secrets.
- **PostgreSQL** · Autenticazione locale peer per mbprobe sulla base postgres, socket `/var/run/postgresql`, porta 5432. Aggiungere `local postgres mbprobe peer` alla configurazione gestita su ogni nodo. Sul solo primario di laboratorio eseguire una volta i comandi SQL seguenti. / Configure the same peer rule on every guest. Run once in the postgres database on the lab primary only.

```sql
CREATE ROLE mbprobe LOGIN;
GRANT pg_read_all_stats TO mbprobe;
GRANT CONNECT ON DATABASE postgres TO mbprobe;
GRANT USAGE ON SCHEMA public TO mbprobe;
CREATE TABLE public.mb_vm_witness (id uuid PRIMARY KEY);
GRANT INSERT, SELECT ON public.mb_vm_witness TO mbprobe;
```

## Evidenza / Evidence

Il primo UUID deve arrivare su tre nodi prima dello Stop. Il nuovo leader deve confermare un secondo UUID con la VM originale ancora spenta. Al rientro, il solo boot-id del vecchio primario deve cambiare. Tutti e tre devono conservare entrambe le righe con un unico leader e il vecchio primario in replica. Conservare log e task ID solo nel laboratorio.

The first row must reach all guests before Stop. The successor must commit a second row with the original guest off. Only the original primary must reboot. Both rows must survive on all guests, with a single new leader and the old primary in recovery. Retain logs and task IDs privately. No automatic cleanup or blind power retry. This VM drill does not prove physical isolation, rack failure, distributed storage fencing or production readiness. La prova fisica Redfish resta indipendente.
