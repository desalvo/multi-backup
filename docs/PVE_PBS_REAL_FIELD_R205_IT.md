# Proxmox VE e PBS · Collaudo manuale / Manual field trial

## Italiano

Questa prova crea backup e quattro nuovi guest nel laboratorio isolato. Si attiva solo con approvazione esplicita, runner dedicato e configurazione del gestore. La CI ordinaria esegue il contratto offline. Non usare dati, credenziali o sistemi di produzione.

### Preparazione del laboratorio

1. Scegliere una VM e un CT piccoli con il tag esatto `mb-field-fixture`. Riservare quattro VMID nuovi a livello di cluster. Devono essere diversi da tutti gli ID sorgente, inclusi quelli degli snapshot PBS. Isolare la rete, escludere HA e avvii automatici e sospendere altre allocazioni e backup sui guest di prova.
2. Usare un runner Linux non privilegiato sul nodo PVE dedicato, con le etichette `self-hosted`, `linux` e `multi-backup-pve-pbs-field`. Proteggere l’ambiente GitHub `multi-backup-pve-pbs-disruptive-lab` con approvazione manuale e limitare i riferimenti ammessi. Servono Python 3.11 o successivo, age, gli strumenti PVE e il client ufficiale PBS. Verificare spazio disponibile, protezione del disco temporaneo e autorità TLS.
3. Il gestore installa in `/usr/local/libexec/multi-backup-field/` la copia esaminata di `pve-pbs-real-field-r205.py`, `multi-backup-native` e `multi-backup-plugin-host`. Tutti devono appartenere a root e coincidere byte per byte con i file del commit e della compilazione release vincolata al lockfile. Nessun componente del percorso può essere scrivibile da gruppo o altri. I binari devono essere eseguibili. Il runner può richiedere esclusivamente il comando fisso indicato sotto. Non concedere accesso generico a Python, ai comandi di amministrazione, a file della checkout o a una shell come root.
4. Creare `/var/lib/multi-backup-field` privata di root con permessi 0700. Proteggere allo stesso modo i percorsi dei profili e dei pacchetti. I file dei profili, i criteri locali, le firme e le librerie devono essere ordinari, senza link, di root con permessi 0600 o più restrittivi. Il file di autorizzazione è `/etc/multi-backup/pve-pbs-field-lab.json`, anch’esso 0600. Rimuovere le vecchie deleghe sudo per singoli strumenti dopo la migrazione.
5. Fornire pacchetti firmati e criteri approvati separatamente per `proxmox` e `pbs`. Verificare le impronte delle librerie contro la build della stessa revisione. Ogni directory sorgente contiene il sottoalbero `ID/manifest.json`, `ID/manifest.sig`, `ID/plugin.so`. Il programma esegue `dynamic-install` in directory nuove, controlla il modulo e avvia la verifica ABI prima di qualsiasi richiesta al provider. Le firme temporanee di CI sono riservate alla prova offline.

Comando amministrativo esatto ammesso per il gestore dedicato, senza altri argomenti o variabili personalizzate

```text
/usr/bin/python3 -I -S /usr/local/libexec/multi-backup-field/pve-pbs-real-field-r205.py --approved
```

| Modulo | Ruoli del manifesto e autorizzazioni ordinarie | Autorizzazioni locali aggiuntive |
|---|---|---|
| proxmox | `b-in`, `r-out`. Aggiungere `b-out`, `r-in` per l’archivio facoltativo. | `b-in-vzdump`, `r-out-guest` |
| pbs | `b-in`, `r-out` | `r-out-guest` |

La policy deve autorizzare tutti i ruoli effettivamente presenti nel manifesto. Le capacità aggiuntive compaiono solo nella policy. La configurazione dell’API PVE deve riferirsi al cluster isolato, con HTTPS verificato e un token limitato all’inventario, alla lettura di task e media e al backup delle sole fixture. Il profilo PBS usa il client ufficiale, un file password distinto, impronta TLS, nome del disco `.img.fidx`, dimensione e SHA-256 indipendenti. Lo snapshot VM deve coincidere con quello selezionato sullo storage PBS. Per la prova facoltativa aggiungere il percorso `pve_archive_profile` del profilo directory con nodo, storage locale, percorso, device e inode della directory e del sottoalbero privato `multi-backup-archives`.

### Esempio del file di autorizzazione

Gli ID e gli orari sono illustrativi. Prima di approvare l’ambiente del workflow manuale [PVE/PBS](../.github/workflows/pve-pbs-live-field-r205.yml), sostituire i tre segnaposto con SHA completo del commit, ID dell’esecuzione Actions e numero del tentativo. Tutti e tre sono stringhe. L’input di conferma deve essere `YES_ISOLATED_PVE_PBS_TEST_GUESTS`. Ogni tentativo valido riserva una directory esclusiva. Non riutilizzare l’autorizzazione.

```json
{
  "source_commit": "<40 lowercase hex digits>",
  "run_id": "<Actions run ID>",
  "run_attempt": "<Actions attempt number>",
  "node": "pve-lab-01",
  "source_vm_id": 1100,
  "source_ct_id": 1101,
  "new_vm_id": 2100,
  "new_ct_id": 2101,
  "backup_storage": "local",
  "restore_storage": "local-lvm",
  "pbs_storage": "pbs-ci",
  "pve_api_config": "/etc/multi-backup/field/pve-api.json",
  "pbs_source_config": "/etc/multi-backup/field/pbs-disk.json",
  "proxmox_signed_module_root": "/etc/multi-backup/field/packages",
  "proxmox_signed_policy": "/etc/multi-backup/field/proxmox-policy.json",
  "pbs_signed_module_root": "/etc/multi-backup/field/packages",
  "pbs_signed_policy": "/etc/multi-backup/field/pbs-policy.json",
  "pbs_vm": {"source_vmid": 1200, "new_vmid": 2200, "time": "2026-11-17T07:30:00Z"},
  "pbs_ct": {"source_vmid": 1201, "new_vmid": 2201, "time": "2026-11-17T07:30:00Z"}
}
```

### Criteri e limiti

Il collaudo controlla l’inventario del cluster e i percorsi firmati, genera l’identità age come root e verifica il disco PBS con un recupero offline. Per PVE avvia `vzdump` in modalità snapshot tramite il modulo firmato, attende il completamento del task e confronta l’inventario prima e dopo. Per ogni nuovo volume confronta nome, dimensione e SHA-256 con la lettura del modulo. I due percorsi nativi di creazione VM/CT usano solo VMID liberi. Il ripristino nativo da PBS usa lo snapshot già presente sullo storage PVE. Il disco recuperato tramite age resta un risultato separato.

Il worker ha un limite di 1200 secondi. I singoli comandi di ripristino hanno un limite di 300 secondi. Un errore di sintassi, autorizzazione o timeout non supera il controllo del duplicato. Il worker protegge i dettagli dell’errore. La prova registra il fallimento della stessa richiesta e confronta configurazione e stato dei guest oppure impronte dei file. Non attribuisce una causa certa al rifiuto. I guest restano fermi e con avvio automatico disabilitato. Per certificare avvio e dati serve un collaudo distinto in rete isolata.

In caso di errore o interruzione, controllare task, guest e volumi anche parziali prima di autorizzare un nuovo tentativo. La pulizia riguarda la sola area di lavoro temporanea. Le chiavi temporanee vengono eliminate con tale area. Eliminare soltanto a mano i dati del laboratorio identificati con certezza. Nessuna cancellazione automatica di guest, backup o volumi del provider.

## English

The real trial creates backups and four stopped guests. Use only a dedicated isolated PVE node with two disposable guests bearing the exact `mb-field-fixture` tag. Reserve four free cluster-wide IDs distinct from every source VMID. Disable external scheduling, HA, automatic startup and competing backup or allocation tasks. Ensure that secure scratch space is available. The lab needs Python 3.11 or newer, age, PVE utilities, the official PBS client, a trusted TLS configuration and a verified PBS storage entry.

Select a non-root self-hosted Linux runner labeled `multi-backup-pve-pbs-field`. Protect the environment `multi-backup-pve-pbs-disruptive-lab` with manual approval and authorized refs. Provision the reviewed script, CLI and plugin host in `/usr/local/libexec/multi-backup-field/` as root. The script and native binaries must match the checkout and locked release builds by hash. Permit only the exact fixed command shown above through non-interactive sudo. Never grant a privileged interpreter with arbitrary arguments or execute checkout files as root. Use root-owned 0700 private directories for `/var/lib/multi-backup-field`, signed package roots, approved policy and profile parents. Use regular single-link root-owned 0600 files for approvals, profiles and packages. Each signed package contains the provider-specific manifest, signature and library. Both libraries must match the exact build. The native installer checks signatures, pins, revocations and ABI in separate private staging directories.

Authorize both `b-in` and `r-out` in each manifest and policy. Add `r-out-guest` to both local policies and `b-in-vzdump` for Proxmox. The optional `pve_archive_profile` uses Proxmox `b-out` and `r-in` plus a pinned local directory and private archive namespace. Give the PVE profile only the required inventory, task, media and fixture backup permissions. Provide a separate private PBS credential file, TLS fingerprint, exact VM snapshot, disk index name, size and independently verified digest.

Manually dispatch the workflow with `YES_ISOLATED_PVE_PBS_TEST_GUESTS`. Before environment approval, replace the placeholders above with the exact commit, run ID and attempt. Save as `/etc/multi-backup/pve-pbs-field-lab.json`. Each authorization is single-use. The trial verifies the PBS disk through a separate encrypted offline recovery. It launches signed snapshot backups and checks the completed UPID and new volume identity before guest recovery. The PBS guest path uses existing native snapshots. Repeating the same signed command must reach the worker and fail while the observed state stays unchanged. The worker conceals the underlying reason. Syntax, admission and timeout failures do not count. The worker deadline is 1200 seconds and individual restore commands are limited to 300 seconds.

Inspect tasks, guests and volumes after any interruption before authorizing a fresh attempt. Only the private temporary workspace and its ephemeral identity are cleaned automatically. New guests remain stopped with automatic boot disabled. Boot, guest contents and production qualification require separate evidence.

## Prove offline / Offline checks

```sh
python3 tests/test_pve_pbs_field.py
bash scripts/ci/pve-pbs-offline-contract.sh
```

La seconda prova usa i binari debug e i moduli release compilati nel job Linux `signed-virtual-storage-boundaries`. Usa firme locali temporanee e input volutamente non validi. Nessun accesso a servizi reali.

The second check uses the debug binaries and release modules built by the Linux signed storage job. Disposable keys and invalid inputs exercise both stores, all six signed aliases, two PBS requests, revocation and operation capabilities without contacting any provider.
