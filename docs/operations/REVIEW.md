# r256 documentation review

## r660 · [Apple Developer ID](../APPLE_SIGNING.md)

r660 prepares an owner-controlled Apple Developer ID workflow, paired CSRs and key recovery, Rust DMG and agent PKG signing and notarization for both Mac architectures. A push registers the environment without provisioning private identities.

La r660 prepara da iPhone le richieste Developer ID, la firma e la notarizzazione dei candidati Rust per Intel e Apple Silicon. Prima delle credenziali servono le protezioni dell’ambiente. La registrazione non genera identità né invia richieste ad Apple.

## r658 · [Windows signing and update checks / Firma Windows e controlli degli aggiornamenti](../SIGNPATH.md)

Verify both Inno installers and their removal, the three Rust applications and two generated uninstallers. Require the exact reviewed SHA, matching payloads and negative tamper test. New server and desktop settings require explicit consent for automatic release checks. Keep lab and public identities separate.

Verificare i sette programmi, le due disinstallazioni, i componenti esterni e il rifiuto della copia alterata. Il desktop e i nuovi server richiedono consenso per i controlli automatici. Nessuna candidatura, firma pubblica o pubblicazione. Restano aperti MB-58 e i requisiti della stabile.

## r654 · [RC3 Early](../EARLY_RC3.md)

The [r653 lab](https://github.com/desalvo/multi-backup/actions/runs/52897579962/job/163767634274) initialized the PVE node and storage. Extraction into the Debian 12 CT failed when mapped tar could not enter its root directory. Limit the normal PVE umask to CT creation, start, restore and the two dumps. Require mapped traversal, private dump storage and both unprivileged recovery proofs before signing.

La directory del primo CT impediva il passaggio a tar nel namespace non privilegiato. Verificare il passaggio come UID rimappato, separare i percorsi temporanei dagli archivi riservati e mantenere privati credenziali e dump. Il laboratorio usa solo il nodo temporaneo isolato e richiede entrambi i ripristini sui file candidati.

## r653 · [RC3 Early](../EARLY_RC3.md)

The [r652 lab](https://github.com/desalvo/multi-backup/actions/runs/52895654130/job/163760908146) confirmed KVM and loopback isolation and verified both archive hashes. An uninitialized pmxcfs rejected the storage lock. Initialize the disposable standalone node with pvecm, check the certificate, private hierarchy and LXC service, then use normal storage locking. The VM console needs no web proxy or SSH daemon.

La VM ha verificato KVM, loopback e i due archivi. La richiesta del blocco per lo storage è fallita prima dei CT. Completare il primo avvio del nodo isolato e controllare certificato e directory. Rifiutare nodi già associati a un cluster, inizializzazioni incomplete e servizi inattivi. Nessun cambio del quorum. Restano obbligatori i due ripristini sui file candidati.

## r652 · [RC3 Early](../EARLY_RC3.md)

The [r651 lab](https://github.com/desalvo/multi-backup/actions/runs/52891975796/job/163752814403) booted the PVE kernel and stopped at a combined VM and interface check. Check the QEMU identity and commit in both SMBIOS and the command line. Inspect actual kernel links. Reject hardware interfaces, unexpected links and off-loopback addresses or routes before storage operations. Repeat both restores before publication.

Il kernel Proxmox si è avviato. La prova si è fermata prima della creazione dei CT. Verificare separatamente identità della VM, commit e isolamento di rete. Una voce di controllo in sysfs non identifica una scheda di rete. La prova ammette solo loopback e dispositivi virtuali predefiniti inattivi e scollegati, senza indirizzi né rotte esterne. Ripetere i due ripristini sui file candidati prima della firma.

## r651 · [RC3 Early](../EARLY_RC3.md)

The [r650 lab](https://github.com/desalvo/multi-backup/actions/runs/52863933348/job/163740894649) stopped while configuring pve-manager 9.3.1 because the slim image filtered its appliance catalog. The Windows installation and tamper checks passed on r650. Nothing was published. Use Debian trixie with the catalog retained and tested, then exercise the networkless VM before reconciliation. Repeat the two CT restores on the actual staged templates. Reject stale, unsigned or partial evidence.

Il laboratorio isola la VM e i container, riserva la seriale alle verifiche e configura il nodo su loopback prima di pmxcfs. Controllare le autorizzazioni dello storage e la disponibilità del registro anche dopo il ripristino. Nessun accesso agli host del titolare. Le prove degli archivi preliminari sono separate dalla firma. La RC2 rimane il riferimento fino alla verifica di entrambi i canali.

## r650 · [RC3 Early](../EARLY_RC3.md)

The r649 Early run published the signed RC2 assets. Require a new source-bound run before advancing. RC3 exercises 118 restricted roles with full and incremental recovery of signed modules and lab observations. It separately records 28 provider operations, including local HTTPS emulation. No change to live grants, native plugin dispatch, public trust or production scope.

Controllare digest e provenienza dei file prima delle prove Windows e Proxmox. Separare i test dai segreti di pubblicazione. Rifiutare archivi ambigui, modifiche ai binari, riuso di ricevute, revoche ignorate e sovrascritture. Il laboratorio usa un certificato temporaneo e una VM PVE senza rete. Nessun accesso ai sistemi del cliente. Richiedere i due ripristini CT e tutte le verifiche di firma prima di pubblicare solo su Early.

## r649 · [RC2 Early](../EARLY_RC2.md)

The r648 documentation job rejected a stale r647 build identifier. Check the committed development log against the handoff before any Early job. Verify the signed repository again when resuming an interrupted switch.

La verifica dei manuali r648 ha respinto l’identificativo r647. Confrontare il registro di sviluppo del commit con l’Handoff prima della build Early. Ricontrollare le firme quando si riprende una sincronizzazione interrotta.


## r648 · Early RC2

[RC2 Early installation and rollback](../EARLY_RC2.md) · Verify signed assets before testing. The 118 lab-only roles still require synthetic data.

[Installazione e ripristino RC2 Early](../EARLY_RC2.md) · Verificare le firme prima delle prove. Per i 118 ruoli di laboratorio usare solo dati sintetici.

The core-only dependency migration replaces chrono with time 0.3.55.
No user-facing command, archive layout, retention policy, date syntax, identity,
plugin version or compatibility claim changes. Wire formats are explicitly
regression-tested: archive/journal RFC3339 AutoSi +00:00 and six-digit Z,
compact microsecond names, AWS date/stamp, and Object Lock expiry comparisons
in UTC. The previous qualification of source and destination providers is unchanged.
The architecture manual's release security gate remains blocked pending server OIDC
chrono/RSA and desktop GUI dependencies. Do not mark the RC qualified.

## r258 server audit timestamp
Direct server chrono use is removed by reusing the r256 core UTC formatter. The audit timestamp wire representation is unchanged; no CLI, UI, auth flow, retention policy or provider readiness changes. OIDC's transitive chrono/RSA remain explicitly unresolved. No advisory is waived. The CI checks locked resolution, audit/auth/security tests and the remaining dependency tree.

## r260

Four cloud DAV roles are scoped READY after real r259 provider tests. Manual provider workflows identify the new limits. Linux-only PBS backup command has matching compile guard; no Windows/macOS PBS native capability claimed. The Kind fixture now provisions service-owned 0700 private directory and 0600 files, preserving the strict secret validator. No security waiver.


## r423 — signed virtual storage / storage virtuale firmato

EN: RBD, PBS and PVE signed execution is now module-local. Request JSON and bounded scope remain unchanged. Local recovery is staged privately and published with kernel no-replace semantics. Legacy static callers remain pending migration; actual Ceph/PBS four-role signed laboratory and PVE offline media tests must pass before any new readiness claim. HDFS r422 signed four-role acceptance is historical bounded evidence, not production release qualification.

IT: L'esecuzione firmata RBD, PBS e PVE è ora interna ai moduli. Il formato delle richieste JSON e il perimetro operativo restano invariati. Il recupero locale usa uno staging privato e pubblicazione atomica senza sovrascrittura. I chiamanti statici preesistenti restano da migrare; occorrono i collaudi reali Ceph/PBS nei quattro ruoli e il recupero PVE offline prima di ulteriori qualificazioni. Il collaudo HDFS r422 è un'evidenza limitata al laboratorio, non una certificazione di produzione.


## r424 — evidence and provider laboratory review / verifica evidenze e laboratori

EN: Reconcile source-bound Preview evidence, not production qualification. Correct disposable PBS fixture placement and explicit FSID confirmation for signed RBD restore; user-facing contracts unchanged. IT: riconciliazione delle evidenze Preview, non certificazione di produzione. Correzione del posizionamento dei file del laboratorio PBS e conferma esplicita FSID per il ripristino RBD firmato; contratti utente invariati.

EN: GitHub signed single-repository tasks use explicit scoped authority and publish their verified local output without replacement. WORM signed recovery likewise uses an exclusive new local destination. Requests and receipts remain compatible; legacy static callers are not retired. IT: i task firmati GitHub usano credenziali esplicite e pubblicazione esclusiva dei risultati verificati; il recupero WORM usa una nuova destinazione locale senza sovrascrittura. Contratti invariati, chiamanti statici ancora presenti.


## r425 — shared publication and HA / pubblicazione condivisa e HA

EN: Signed iCloud B-In/R-In now require an explicit ram_stage field (canonical owner-private ramfs or tmpfs with noswap); credentials and caches are isolated from persistent destination paths. The shared local publication for nine providers checks mount identity and syncs regular files and directories before the exclusive rename. Suspicious recovery stages can remain private for operator inspection; do not retry an uncertain publication. HA planning denies actions on incomplete membership or a potentially writable standby. No new production certification.

IT: i ruoli firmati iCloud B-In/R-In richiedono ora il campo ram_stage (ramfs o tmpfs noswap, canonico e privato); credenziali e cache restano separate dal disco di destinazione. La pubblicazione locale condivisa di nove provider verifica l'identità dei mount e sincronizza file regolari e directory prima della rinomina esclusiva. Uno staging sospetto può rimanere privato per ispezione; non ripetere una pubblicazione incerta. Il modello HA nega azioni con membership incompleta o standby potenzialmente scrivibile. Nessuna nuova certificazione di produzione.

EN: Static RBD execution is retired; use dynamic-install and dynamic-execute with the approved rbd module, distinct scoped CephX profiles and exact FSID/image confirmations. B-Out and R-In optionally accept max_transfer_bps in the signed request. IT: esecuzione statica RBD ritirata; usare dynamic-install e dynamic-execute con modulo rbd approvato, profili CephX distinti e conferme esatte di FSID/immagine. B-Out e R-In accettano max_transfer_bps facoltativo. No guest boot or production certification.


## r426 — PBS and SAN signed data paths / percorsi dati firmati PBS e SAN

EN: PBS four static data commands are retired; use signed dynamic-execute. Direct native PBS-to-PVE VM/CT creation remains a separate unqualified field candidate. For the protected PVE/PBS field lab, configure administrator-approved pbs_signed_module_root and pbs_signed_policy, with module bytes identical to the exact built source. PBS and SAN B-In/B-Out/R-In accept optional positive max_transfer_bps. No raw device write added to the signed SAN task. IT: ritirati i quattro comandi dati statici PBS; usare dynamic-execute firmato. Il ripristino diretto VM/CT PBS-to-PVE resta candidato field separato. Per il laboratorio protetto configurare pbs_signed_module_root e pbs_signed_policy approvati dall'amministratore, modulo identico al build esatto. B-In/B-Out/R-In PBS e SAN accettano max_transfer_bps positivo facoltativo. Nessuna nuova scrittura raw firmata.


## r427 — signed SAN archives / archivi SAN firmati

EN: B-Out/R-In mounted archive operations for iSCSI, FC, LVM and NVMe-oF now require dynamic-execute with the approved module, private configuration, exact confirmation and new archive/destination. Eight static commands reject without accessing the provider. Static snapshot and direct raw-device operations remain separate. FC has no physical fabric acceptance. IT: B-Out/R-In degli archivi montati per iSCSI, FC, LVM e NVMe-oF richiedono ora dynamic-execute con modulo approvato, configurazione privata, conferma esatta e archivio/destinazione nuovi. Otto comandi statici rifiutati senza accesso al provider. Snapshot statici e operazioni raw dirette restano separati. FC non collaudato su fabric fisico.

## r447 — interactive authentication foundation / fondazione autenticazione interattiva

EN: New internal volatile lifecycle only. Exact principal/job/provider/role binding, expiration, cancellation, one-time consumption, capacity limits and restart invalidation; no credentials, token handling, external authentication, user commands or scheduler/UI behaviour yet. A trusted adapter must independently verify provider responses and caller permissions; lifecycle state never grants access. No change to existing provider workflows or qualification.

IT: Nuovo ciclo di vita interno e volatile. Vincolo esatto utente/job/provider/ruolo, scadenza, annullamento, consumo singolo, capacità limitata e invalidazione al riavvio; nessuna gestione credenziali/token, autenticazione esterna, comando utente o integrazione scheduler/UI. Un adapter fidato deve verificare separatamente risposte del provider e autorizzazioni; lo stato non conferisce accesso. Nessuna modifica ai flussi dei provider o alla qualificazione.

## r448 — OAuth correlation foundation / fondazione correlazione OAuth

EN: Internal S256 PKCE and one-shot callback state validation; ephemeral verifier zeroized. No provider connection, token exchange, user-facing command, automatic MFA or authority grant yet. Trusted integration must validate endpoints, registered redirect, issuer, token response and caller rights. IT: correlazione interna S256 PKCE e validazione singola dello stato del callback; verificatore volatile azzerato. Nessuna connessione al provider, scambio token, comando utente, MFA automatico o concessione di autorizzazioni. L'integrazione fidata deve verificare endpoint, redirect registrato, issuer, risposta token e diritti del chiamante. No change to operational provider scope.

## r449 — scheduler lease and device polling / lease scheduler e polling device

EN: Explicit journal unlock on all exits, same exclusive acquisition and uncertainty policy. Device polling internal only, bounded interval and correlated outcomes, no token handling, no provider connection or user-facing commands. IT: rilascio esplicito del lock del journal a ogni uscita, stessa esclusività e politica di incertezza. Polling device soltanto interno, intervalli limitati e risposte correlate; nessuna gestione token, connessione provider o comando utente. No operational readiness change.

## r450 — signed transfer limits / limiti trasferimento firmati

EN: Optional max_transfer_bps (integer >=1024) on signed tree-backup-v1/tree-restore-v1 for POSIX/NFS/SMB/CephFS/GlusterFS/Lustre/SSHFS/GPFS and PBS offline R-Out. Staging and reserved publication have separate capped payload phases; metadata and verification/readback are not a link-wide traffic cap. PVE/PBS reject subminimum values before provider I/O. No bridge retirement or production qualification. IT: max_transfer_bps opzionale (intero >=1024) per backup/ripristino albero firmato degli otto filesystem indicati e R-Out offline PBS. Staging e pubblicazione riservata hanno fasi di trasferimento distinte; metadati e verifica/rilettura non sono soggetti a un limite globale del link. PVE/PBS negano valori inferiori al minimo prima di I/O. Nessun bridge ritirato o qualifica di produzione.

## r451 — write candidates / candidati scrittura AFS e iCloud

EN: AFS B-Out/R-Out development profiles require exclusive_writer_attested and journal (private persistent local ext4/XFS/Btrfs, separate from RAM and inputs). iCloud retains its journal format. Both use descriptor-pinned durable refusal records; never retry the same target after an uncertain attempt. Dedicated single writer and journal per namespace remain administrator responsibilities; not distributed fencing. Broker still denies these four write roles. IT: profili di scrittura candidati AFS richiedono exclusive_writer_attested e journal locale persistente privato, separato da RAM e input. Formato journal iCloud invariato. Entrambi usano registri durevoli vincolati al descrittore; mai riprovare lo stesso target dopo esito incerto. Writer unico e journal per namespace a carico dell’amministratore, non fencing distribuito. Quattro ruoli di scrittura ancora negati dal broker.

## r452 — task deadlines and live timing / timeout e tempi task

EN: AFS/iCloud and signed tree private profiles accept operation_timeout_seconds (default 60, 1..1800); legacy scheduler config lock_timeout_seconds defaults to 30. Existing signed total deadline remains. The local signed web task shows measured elapsed, deadline remaining and historical ETA only for the same task revision; explicitly historical estimated percent when possible, indeterminate otherwise; 100% only on verified completion. No universal work counter or cluster ETA yet. IT: profili privati AFS/iCloud e alberi firmati accettano operation_timeout_seconds (60 predefinito, 1..1800); configurazione scheduler legacy lock_timeout_seconds (30). Timeout totale firmato invariato. UI task firmati locali con trascorso, limite residuo ed ETA storica della stessa revisione; percentuale esplicitamente stimata su durata storica se disponibile, altrimenti barra indeterminata; 100% soltanto a completamento verificato. Contatori globali e ETA cluster non ancora disponibili. Source-bound evidence must be revalidated before release.

## r453 — measured current progress / progresso misurato corrente

EN: Current signed PBS/PVE acquisition and chunk-store restore emit numeric phase bytes. The web view prioritizes measured phase percentage and recent throughput ETA, suppresses stale estimates, distinguishes finalization from completion. Parallel modules must aggregate nonoverlapping work; other phases and cluster integration remain pending. IT: acquisizione firmata PBS/PVE e recupero chunk-store emettono byte reali della fase. La UI privilegia percentuale di fase e ETA dalla velocità corrente, rimuove stime obsolete, distingue finalizzazione da completamento. I moduli paralleli devono aggregare lavoro non duplicato; altre fasi e integrazione cluster ancora da completare.

## r454 — partitioned live progress / progresso partizionato

EN: MULTI_BACKUP_LOCK_TIMEOUT_SECONDS defaults to 30 (1..1800), propagated into signed workers and bounded by their task timeout. Local storage and aggregate bandwidth wait are finite; no lease theft. AFS/iCloud reads track two actual independent passes; mounted reserved publication is a distinct byte-counted phase. Atomic unique worker partitions prevent cumulative double counting. IT: timeout lock e attesa banda locale configurabile, predefinito 30 secondi; nessun furto di lease. AFS/iCloud misurano entrambe le letture reali; pubblicazione riservata dei filesystem è una fase separata. Contatori atomici per partizioni univoche, senza doppi conteggi. Altre fasi, cluster e qualificazione esatta ancora da completare.

## r455 — hardened HTTP confirmation / conferma HTTP

EN: Valid HTTP with missing/stale task confirmation is rejected as 422 before execution; malformed invocation 400, unauthorized 403, replay/busy 409. Same revision validator used at preflight and fresh execution admission; original lab checks remain unchanged. IT: richiesta HTTP valida ma conferma task mancante/obsoleta rifiutata con 422, prima dell'esecuzione; invocazione malformata 400, non autorizzato 403, replay/occupato 409. Validatore unico, controlli originali invariati.

## r456 — FC retirement and local guest creation / ritiro FC e creazione guest

EN: FC execution is signed-module-only; old CLI and core operations deny without fallback. Raw blank LUN recovery requires r-out-raw. Physical FC unqualified. PBS/PVE signed guest-restore-v1 candidates use separate r-out-guest local approval, never scheduled/pinned service execution; fixed helpers with bounded deadlines. Existing static guest field paths retained pending live hypervisor acceptance. IT: FC soltanto modulo firmato; vecchie operazioni negate senza fallback. Ripristino LUN vuota richiede r-out-raw. Fabric reale non qualificato. Candidati PBS/PVE guest-restore-v1 richiedono approvazione locale r-out-guest distinta; no esecuzione schedulata/server. Helper fissi con timeout; percorsi guest statici mantenuti fino al collaudo hypervisor reale.

## r457 — signed-only virtual aliases / alias virtuali soltanto firmati

EN: Legacy PVE media/archive/start/guest commands and PBS native guest creation are signed request aliases. Supply --module-root DIR --policy FILE --host HOST --timeout-seconds N; guest control requires local r-out-guest and remote vzdump start requires local b-in-vzdump in addition to the base role. A UPID is only launch acceptance. No fallback; no hypervisor boot/content certification. IT: i vecchi comandi PVE media/archivio/avvio/guest e PBS guest sono alias di richieste firmate; indicare --module-root DIR --policy FILE --host HOST --timeout-seconds N. Creazione guest richiede r-out-guest locale; avvio vzdump richiede b-in-vzdump locale oltre al ruolo base. UPID prova solo l'accettazione dell'avvio; nessun fallback o certificazione del boot/contenuto. I laboratori sul campo devono usare il runtime firmato.

## r458 — FC regression migration / migrazione test FC

EN: Positive age offline recovery and raw-writer regressions execute in the independent FC module; the core checks terminal rejection of an authenticated fixture. Physical FC remains unqualified. IT: ripristino offline age positivo e regressioni raw nel modulo FC indipendente; il core verifica il rifiuto terminale di un backup autenticato. Fabric FC reale non qualificato.

## r459 — mounted archive and metadata candidates / candidati archivi e metadata

EN: Eight mounted signed modules now share full ciphertext archive B-Out/R-In requests, explicit role profiles, independent source/exclusive-writer attestations, exact SHA/length recovery, checksum-last publication and measured transfer. Six network providers add typed PAX metadata B-In/R-Out with bounded bsdtar and no-replace publication only. Existing static routes remain until parity and exact acceptance. IT: otto moduli condividono archivi cifrati completi B-Out/R-In, profili per ruolo, attestazioni sorgente/writer esclusivo, ripristino SHA/lunghezza, checksum pubblicato per ultimo e telemetria reale. Sei provider di rete aggiungono PAX metadata B-In/R-Out con bsdtar a timeout e pubblicazione esclusiva. Percorsi statici mantenuti fino a parità e collaudo esatto.

## r460 — archive publication / pubblicazione archivi

EN: Signed archive recovery uses a private destination-side staging tree and descriptor-bound RENAME_NOREPLACE. B-Out emits exact SHA; genuine ext4 CI tests signed B-Out/R-In and denial cases. IT: ripristino in staging privato sul filesystem destinazione e pubblicazione esclusiva RENAME_NOREPLACE; B-Out restituisce SHA esatto. Laboratorio ext4 reale con B-Out/R-In firmati e rifiuti.

## r461 — ordinary POSIX directories / directory POSIX ordinarie

EN: local_directory=true only for signed POSIX tree profiles; explicit independent stable/exclusive directory attestation and actual mount identity required. Same-filesystem siblings allowed, bind aliases denied. All eight tree modules support explicit repair_before_restore (default false). IT: local_directory=true solo POSIX firmato, attestazione indipendente di stabilità/esclusività e identità mount reale. Directory sorelle sullo stesso filesystem ammesse, alias bind negati. repair_before_restore esplicito, predefinito false, per tutti gli otto moduli. Collaudi esatti e migrazione cluster ancora da completare.

## r462 — signed filesystem CLI transition / transizione CLI filesystem

EN: Six historical filesystem commands support --signed-request OWNER_ONLY.json --module PROVIDER --module-root DIR --policy FILE --host HOST --timeout-seconds N. Operation/role/provider fixed, no fallback on partial signed configuration, no mixed legacy flags. Old invocation without signed options retained until callers migrate. IT: sei comandi storici supportano richiesta firmata esatta e runtime esplicito; nessun fallback con opzioni firmate incomplete, nessun flag legacy misto. Vecchie invocazioni senza opzioni firmate mantenute fino alla migrazione dei chiamanti.

## r463 — signed cluster lease checkpoints / checkpoint lease cluster

EN: Explicit cluster signed profile and module digest opt-in; cooperative private request/reply checkpoints with bounded timeout and service capacity. No database tokens in plugin. Preserve current lease checks before manifest and after verification; no distributed atomic write fence. Legacy unprovisioned jobs retained for migration; malformed signed provisions deny. IT: configurazione cluster firmata esplicita con profilo e digest; checkpoint cooperativi privati con timeout e capacità limitata. Nessun token DB nel plugin. Controlli lease prima del manifest e dopo verifica; non costituisce fencing distribuito atomico. Job legacy non migrati mantenuti, configurazioni firmate errate negate.

## r464 — guarded worker acceptance / collaudo checkpoint

EN: Mandatory genuine ext4 signed process test rejects absent authority, denies the pre-manifest checkpoint without creating a manifest and verifies positive execution. Injected authority, not a PostgreSQL/HA storage fence. Signed cluster errors leave durable lease record for quarantine and reconciliation, no automatic retry. IT: test firmato ext4 reale nega autorità assente, rifiuta checkpoint pre-manifest senza creare manifest e verifica esecuzione positiva. Autorità di test, non fencing PostgreSQL/HA. Errori cluster firmati lasciano lease durevole per quarantena e riconciliazione, nessun retry automatico.

## r465 — server build / build server

EN/IT: tempfile promoted from dev-only to runtime dependency for private pinned profile staging; existing lockfile version retained. Exact CI required.

## r466 — PAX reserved metadata publication / pubblicazione metadata riservata

EN: Explicit exclusive-writer reserved directory for signed PAX recovery, sibling completion marker, root owner/mode/ACL/xattr/mtime readback; not atomic visibility or certified root file flags. POSIX real ext4 ACL/xattr laboratory added. IT: directory riservata esplicita con writer esclusivo, marker laterale, verifica proprietario/mode/ACL/xattr/mtime radice; visibilità non atomica e flag root non certificati. Laboratorio ext4 reale POSIX con ACL/xattr aggiunto.

## r467 — GPFS signed-only / GPFS solo firmato

EN: GPFS CES-protocol operations require installed signed module and exact profile. Legacy schedules migrate to pinned signed tasks; cluster requires guarded signed provision. Old CLI verbs require --signed-request and explicit runtime. NFS/SMB compatibility lab retains signed data tests and adds full archive roundtrip. No native IBM qualification. IT: GPFS via CES richiede modulo firmato e profilo esatto. Scheduler legacy da migrare, cluster richiede checkpoint firmati. CLI storica con --signed-request e runtime esplicito. Test compatibilità NFS/SMB con roundtrip archivio completo; nessuna qualifica IBM nativa.

## r469 — NFS/SMB/GlusterFS signed-only / solo moduli firmati

EN: New mounted tasks require installed approved module and exact profile; migrate legacy schedules to pinned signed tasks and cluster jobs to guarded provision. PAX typed backup/restore remains signed and fail-closed; full remote metadata qualification pending. IT: task montati tramite modulo approvato e profilo esatto; migrare scheduler e cluster alle modalità firmate e con lease. PAX tipizzato senza fallback; qualifica metadati remoti non ancora completata.

## r470 — SSHFS signed-only / SSHFS solo firmato

EN: use the approved signed SSHFS module with exact RO/RW profiles; no implicit bridge. Ciphertext recovery requires a separate RO view of the output share and pinned digest/length. IT: usare modulo SSHFS approvato con profili RO/RW esatti; nessun bridge implicito. Recupero ciphertext tramite vista RO separata dell'output, digest e lunghezza fissati. Qualificazione metadati remoti pendente.

## r471 — CephFS signed-only / CephFS solo firmato

EN: use the approved signed module, exact mount profiles and guarded cluster/scheduler paths. Native .snap PAX recovery uses signed typed requests; private field coordinator must provision the signed host, root and policy explicitly. IT: usare modulo CephFS approvato, mount esatti e modalità scheduler/cluster firmate; PAX .snap tramite richieste tipizzate, laboratorio privato con runtime firmato esplicitamente predisposto. No production qualification.

## r472 — Lustre signed-only / Lustre solo firmato

EN: use the approved signed Lustre module and exact profiles; QEMU requires matching dynamic host and library ABI. Field lab requires operator-approved runtime and explicit exclusive writer; metadata and stripe fidelity are not certified. IT: usare modulo Lustre approvato con profili esatti; QEMU richiede host e libreria con ABI compatibile. Collaudo sul campo con runtime approvato e attestazione di scrittura esclusiva; fedeltà metadati e striping non ancora qualificata.

## r473 — signed DAV directory archives / archivi directory DAV firmati

EN: use typed dav-directory-backup-v1 and dav-directory-recover-v1 with owner-only archive-write/recovery-read profiles; exact confirmation, stable source attestation and independent ciphertext size/SHA-256 required. No legacy retirement claim yet. IT: usare richieste tipizzate e profili privati, conferma esatta, attestazione sorgente stabile e verifica indipendente dimensione/SHA-256; bridge ancora da ritirare dopo collaudo.

## r474 — signed DAV chunk roles / ruoli DAV a chunk firmati

EN: dav-chunk-backup-v1 and dav-chunk-restore-v1 require private provider/role profile, authenticated store ID, independent size/hash and exact new-target confirmation. IT: ruoli a chunk firmati con profili privati, identificazione autenticata dello store, dimensione/hash indipendenti e conferma esatta; collaudo vendor e ritiro dei bridge residui ancora da completare.

## r475 — WebDAV signed-only / WebDAV solo firmato

EN: use the approved WebDAV module with typed native HTTPS or RO mount tree request; davfs2 writes cannot establish durable remote publication. IT: usare il modulo WebDAV firmato con richieste HTTPS native o albero montato RO; scritture via cache davfs2 non qualificano la pubblicazione remota. Exact-head CI pending.

## r476 — ownCloud and Nextcloud signed-only / solo firmati

EN: use the approved module for directory, chunk, exact object and portable ZIP64 recovery. Portable R-In requires independent index SHA-256, authenticated backup ID, private workspace and explicit new-target confirmation. Legacy rclone explorer CRUD/mount is unavailable for these providers pending a separate signed interface. IT: usare i moduli approvati per directory, chunk, oggetti e ZIP64 portabili con digest indice e ID backup indipendenti, workspace privato e conferma esatta; explorer CRUD/mount legacy disabilitato in attesa di interfaccia firmata dedicata. Exact-head tests pending.

## r477 — S3, WORM and POSIX / S3, WORM e POSIX

EN: s3-chunk-backup-v1 and s3-chunk-restore-v1 use explicit TLS scoped profiles, authenticated storage ID and independent source evidence. worm-verify-v1 authenticates the escrowed retained receipt without publishing plaintext. POSIX full/incremental, selection and explicit parity recovery now have signed acceptance. Legacy caller retirement remains pending. IT: profili TLS espliciti, identificazione store, evidenza indipendente e verifica WORM senza pubblicare dati in chiaro; test POSIX firmati con ripristino parità esplicito. Collaudi esatti r477 e ritiro dei chiamanti residui pendenti.

## r478 — recurring signed POSIX chain / catena POSIX firmata ricorrente

EN: use the existing signed scheduler, repeat=true, chain_previous=true, exact request_sha256, profile_sha256 and module_sha256. First run is full unless an explicit parent is pinned; next parent derives solely from last verified receipt. Inspect durable last_backup_id and attempt_parent_id; uncertainty blocks retries. This is a local administrative Linux scope, not automatic legacy schedule migration. IT: usare lo scheduler firmato con repeat=true e chain_previous=true e hash esatti di richiesta, profilo e modulo. Primo backup completo salvo parent esplicito, incrementi dal solo ultimo esito verificato. Il journal mostra ID backup e parent tentato; esito incerto blocca ogni retry. Migrazione dei vecchi scheduler e collaudo esatto ancora pendenti.

## r479 — desktop signed tree and WORM preflight / albero desktop firmato e preflight WORM

EN: Desktop plugin backup requires Linux, the administrator-provisioned signed runtime, owner-private mount JSON, exact profile/module SHA-256, explicit quiescence attestation, authenticated store, and timeout 1–1800 s. Local storage primitives remain separate and available across supported desktop platforms. WORM preflight uses signed b-out/r-in role and exact endpoint/bucket/prefix/direction confirmation; it checks versioning and default COMPLIANCE, not external IAM policy certification. IT: backup plugin desktop solo runtime firmato Linux con profilo privato, hash esatti e timeout; le operazioni locali dello storage restano distinte. Preflight WORM firmato verifica versioning e COMPLIANCE, senza pretendere di certificare IAM. Collaudi esatti r479 pendenti.

## r480 — POSIX bridge retired / bridge POSIX ritirato

EN: generic plugin backup/restore now requires signed module runtime and typed request. Local storage remains explicitly provider-neutral: storage backup --sources-json and storage restore. Existing archives and chunk schema are unchanged. Run schedule migration-plan --config JOBS.json --state PRIVATE_STATE.json to inspect old schedules, then independently verify/pin the initial parent and approve the new signed schedule before resuming. Legacy verification jobs remain supported; old backup jobs fail closed. Cluster requires signed guarded provision. Linux-only signed runtime; native local storage still cross-platform. IT: i vecchi comandi generici plugin sono ritirati; usare modulo firmato oppure le operazioni esplicite storage, che non sono esecuzione plugin. Il piano di migrazione delle pianificazioni è in sola lettura e non autorizza il parent; verificare e approvare prima di riattivare. Il worker cluster richiede modulo firmato con guardia lease. Collaudi esatti r480 pendenti, nessuna qualificazione produttiva.

## r481 — signed S3 objects / oggetti S3 firmati

EN: old s3-object-backup/restore commands deny. Use approved s3 module, b-in with s3-chunk-backup-v1 or r-out with s3-chunk-restore-v1, independently pinned byte length/SHA and version or backup ID, private profile and exact authenticated store ID. R-Out requires a new restored/ key in a versioned non-WORM destination bucket. IT: usare il modulo firmato S3, richieste tipizzate, versione o ID backup, dimensione e digest indipendenti, profilo privato, store autenticato; ripristino esclusivo in bucket versionato non WORM. Restano da migrare i chiamanti archivio WORM/DR; nessuna promozione produttiva. Exact-head CI pending.

## r482 — signed paired disaster recovery / disaster recovery firmato

EN: require MULTI_BACKUP_DR_DB_WORM_PROFILE (and DATA_WORM_PROFILE for paired data), MULTI_BACKUP_DR_PLUGIN_DIR, MULTI_BACKUP_DR_PLUGIN_POLICY, MULTI_BACKUP_DR_PLUGIN_HOST, independently escrowed DB/DATA_MANIFEST_VERSION, and matching IDs; MULTI_BACKUP_DR_TASK_TIMEOUT_SECONDS defaults to 300. Older raw WORM configs/ambient credentials are no longer execution authority for this DR script. Signed adoption verifies exact retained version and age before exporting receipt; both receipts verified before restoring either archive. IT: usare profili WORM di recupero firmati e runtime approvato, versioni manifest conservate indipendentemente, timeout configurabile; nessun lookup latest o fallback statico. I due archivi devono essere verificati prima del ripristino. Il vecchio formato resta leggibile attraverso la versione manifest conservata, senza migrare i dati. Collaudi esatti pendenti.

## r483 — real signed WORM labs / laboratori WORM firmati reali

EN: use the full independent retained receipt, not the current manifest; MinIO/RustFS/Ceph RGW labs use signed B-Out/R-In, TLS and independent retention controls. IT: usare la ricevuta indipendente, non il manifest corrente; verifica reale di ritenzione e recupero firmato. Shared admin lab credentials do not certify IAM separation. Exact-head tests pending.

## r484 — static WORM CLI retirement / ritiro CLI WORM statica

EN: `s3-vault` and `vault-worm` legacy native commands now deny. Use `plugins dynamic-execute --module anti-ransomware-vault` with approved policy/host, explicit B-Out or R-In and a private typed request. Recover using an independently escrowed full receipt or signed historical receipt adoption. No ambient or unpinned fallback. IT: usare il modulo firmato approvato con ruolo esplicito, richiesta privata e ricevuta conservata indipendentemente; i vecchi comandi negano l'esecuzione. Desktop and field callers still require migration; exact-head qualification pending.

## r485 — desktop and external Ceph signed WORM / WORM firmato desktop e Ceph esterno

EN: provision MULTI_BACKUP_PLUGIN_DIR, MULTI_BACKUP_PLUGIN_POLICY and MULTI_BACKUP_PLUGIN_HOST; Linux desktop requires a private typed JSON request, approved module digest and explicit new independent receipt file for backup/adoption. Recovery requires a private identity file and pinned receipt; no RAM identity export or non-Linux fallback. External Ceph lab additionally requires CEPH_WORM_FIELD_MODULE_DIR, CEPH_WORM_FIELD_POLICY, CEPH_WORM_FIELD_HOST, CEPH_WORM_FIELD_WRITER_CREDENTIAL, CEPH_WORM_FIELD_RECOVERY_CREDENTIAL and CEPH_WORM_FIELD_RECEIPT_DIR; optional CEPH_WORM_FIELD_TIMEOUT_SECONDS (default 300). Disposable lab only. IT: usare runtime approvato, richiesta privata e digest esatto; conservare la ricevuta indipendente. Nessun fallback statico; il laboratorio richiede profili writer/recovery distinti e directory ricevute privata. Collaudi esatti pendenti.

## r486 — field prerequisite checks / controlli prerequisiti campo

EN/IT: exact configured prefix, timeout 1–1800 s, mandatory disposable-lab approval, separate admin environment and durable receipt; CI validates syntax and missing approval rejection without backend access. This does not certify external field operation. Ambient web and internal DB backup callers remain.

## r487 — signed web and DB WORM / WORM firmato web e database

EN: set MULTI_BACKUP_S3_VAULT_SIGNED_CONFIG or MULTI_BACKUP_DB_BACKUP_SIGNED_CONFIG to an absolute owner-only JSON provision: {module_root,policy,host,module_digest,writer_profile,recovery_profile,receipt_dir,timeout_seconds}. Each profile is the existing anti-ransomware-vault typed role profile (archive-write or recovery-read), pointing to a private inner config+credential; same HTTPS scope/config, distinct credential files. Receipt dir must be canonical, owner-only, outside source/export/staging and independently preserved; restore by ID requires that full pinned receipt. DB requires >=30-day retention and existing private age identity. Legacy MULTI_BACKUP_S3_VAULT_CONFIG or MULTI_BACKUP_DB_BACKUP_S3_CONFIG alone is rejected. IT: predisporre runtime firmato e digest approvato, profili distinti, directory ricevute indipendente; conservare le ricevute anche in caso di perdita lease. Non costituisce certificazione IAM separata sullo stesso host. Exact-head CI pending.

## r488 — ambient WORM retirement and evidence quarantine / ritiro WORM ambientale e quarantena evidenze

EN/IT: historical static WORM API symbols return a retirement error; only explicit signed client operations remain. Expansion provider evidence is retained in PROVIDER_EXPANSION_HISTORICAL_R488.json with exact changed blob IDs; all stale labels downgraded to candidate, not requalified. PostgreSQL HA signed fixture migration remains necessary.

## r489 — guarded live PostgreSQL acceptance / collaudo PostgreSQL con broker firmato

EN/IT: migrate relocated POSIX and concurrent endpoint-rate positive tests to the actual signed router, using a disposable independently installed module, private local-directory profiles, exact digest, real lease callbacks and authenticated store IDs. Existing positive assertions retained; CI result pending. No static fallback.

## r490 — synchronized Preview quarantine / quarantena Preview sincronizzata

EN/IT: remove the 28 obsolete cross-manifest labels; historical evidence is only reconstructed in regression fixtures, never current qualification. Strict source and consistency validators remain unchanged.

## r491 — S3 signed-only and HA key isolation / S3 solo firmato e isolamento chiavi HA

EN/IT: native S3 execution is signed-only; use dynamic-install and dynamic-execute for S3 object operations and anti-ransomware-vault for WORM directory archives. Retired static commands never execute. HA disposable fixtures use private sibling key directories instead of a common ancestor of the source. 82/90 static-free, exact-head CI pending; no RC.

## r492 — internal DB dump deadline / timeout dump DB interno

EN/IT: MULTI_BACKUP_DB_DUMP_TIMEOUT_SECONDS defaults to 300, range 1–1800. Both actual pg_dump and age subprocesses are supervised concurrently; a failure, deadline or revoked lease aborts before WORM publication. This does not certify cancellation of uninterruptible kernel I/O. Tests pending exact-head CI.

## r493 — signed local preview / preview locale firmata

EN/IT: local-vault-* operations use the existing archive format, private profile {provider:anti-ransomware-vault,access:local-archive-write or local-recovery-read,root:absolute-private-directory}, exact LOCAL-* confirmations and signed broker. Local append-only is not external WORM. Legacy callers still require migration. Exact-head CI pending.

## r494 — native local Vault broker / broker Vault locale nativo

EN/IT: set MULTI_BACKUP_LOCAL_VAULT_SIGNED_CONFIG to a private absolute JSON file with root, module_root, policy, host, module_digest, writer_profile, recovery_profile, timeout_seconds. Both private profiles bind the same canonical root with local-archive-write or local-recovery-read access. Native vault-store aliases and desktop/web use signed execution only. Relocated root requires updated approved profiles; explicit private age identity for restore; no RAM export or non-Linux fallback. Existing archive layout preserved. Local append-only is not WORM. CI pending.

## r495 — signed cloud transfer aliases / alias trasferimenti cloud firmati

EN/IT: plugins cloud-file-import|cloud-file-upload|cloud-file-recover|cloud-file-restore with explicit --provider, --signed-request, --module-digest, --module-root, --policy, --host, --timeout-seconds. Request follows the selected adapter schema; Google Drive reservation is a separate dynamic-execute operation, not a transfer. iCloud only import/recover. No fallback on incomplete signed provision. Existing recursive legacy workflows remain until equivalent signed implementations are qualified.

## r496 — cloud evidence and progress / evidenze e progresso cloud

EN/IT: exact cloud source receipts include the independently pinned object, version (except iCloud), length and digest. Signed native write evidence validates actual provider response. Numeric progress reports real bytes of the read or post-write independent readback phase, not overall job completion; no synthetic ETA before measurements. Full provider qualification remains pending.

## r497 — exact cloud contract CI / CI contratto cloud esatto

EN/IT: dedicated signed-cloud-exact workflow builds and tests seven modules and installs signed fixtures, including explicit iCloud read-only admission. No real cloud account qualification or change to mandatory integrated production gate.

## r498 — Dropbox signed tree backup / backup ricorsivo Dropbox firmato

EN/IT: operation dropbox-tree-backup-v1 with explicit recursive-backup-read profile {provider,access,config,ram_stage}, private native account/folder/token config, output, recipient, resume, max_entries, max_file_bytes, max_total_bytes, optional rate, confirmation DROPBOX-TREE:account:folder:output:recipient. RAM stage ramfs or tmpfs noswap, disjoint private output. Existing archive layout retained; old objects without signed scope evidence require reconciliation or separate new store. Exact listing must match on resume; no remote writes. Candidate; live account and native clients pending.

## r499 — Dropbox recursive clients / client ricorsivi Dropbox

EN/IT: set MULTI_BACKUP_DROPBOX_TREE_SIGNED_CONFIG to private JSON {module_root,policy,host,module_digest,profile,output,remote_path,recipient,timeout_seconds,max_entries,max_file_bytes,max_total_bytes,rate}. Both CLI and desktop require exact path/output/recipient; signed request additionally checks actual account/folder path and independent revisions. Existing B-In aliases never discover an ambient token. B-Out and historical archive recovery remain separate; Linux only, no live account qualification.

## r500 — integrated regression repair / correzione regressioni integrate

EN/IT: add iCloud to integrated signed cloud test/build; historical archived qualification fixtures are tested with archived hash observations only inside unit tests, real current-source validation remains mandatory. No change to production gate or readiness status.

## r501 — signed historical Dropbox archive / archivio storico Dropbox firmato

EN/IT: typed dropbox-archive-upload-v1 (B-Out) and dropbox-archive-recover-v1 (R-In) require separate role profiles, exact confirmations, private identity, bounded ciphertext, pinned account/folder and revision/content hash/SHA256. Upload is create-only with full independent readback; recovery publishes a new directory only. Old CLI aliases still require migration. No real account qualification.

## r502 — signed Dropbox archive aliases / alias archivi Dropbox firmati

EN/IT: MULTI_BACKUP_DROPBOX_ARCHIVE_WRITER_CONFIG is private JSON {runtime:{module_root,policy,host,module_digest,profile,identity,timeout_seconds,rate},input,remote_path,recipient,max_bytes}; recipient null for existing archive. MULTI_BACKUP_DROPBOX_ARCHIVE_RECOVERY_CONFIG uses {runtime,destination_parent}. Explicit identity, exact role profile and digest, no ambient Dropbox token. Existing receipt format retained, 32 GiB bound. Generic cloud explorer/rclone paths still separate; no live account qualification.

## r535 — desktop cloud mount / mount cloud desktop

EN/IT: Linux Plugin page local mount panel accepts only packaged MBR2 coordinator, owner-private independently pinned manifest, exact packaged frontend/host and explicit confirmation after preview. Vault unlock required; lock, close and stop request graceful child teardown. Session status and final measured cache counters, no credential persistence or scheduler grant. See docs/CLOUD_DESKTOP_R535.md; exact desktop CI and live provider qualification pending.

## r582 · Signed catalog review and version direction

EN — The Linux Plugins panel compares offline offers asynchronously. Operators can check the recorded catalog without advancing it. Explicit state changes and package rollback remain administrative CLI operations. See [procedure and recovery limits](../RC_RECOVERY_CATALOG_R578.md).

IT — La pagina Plugin su Linux confronta in background le offerte firmate e controlla la sequenza registrata. La CLI amministrativa gestisce l’avanzamento e il ripristino esplicito di un pacchetto. Consultare [procedura e limiti di recupero](../RC_RECOVERY_CATALOG_R578.md).

## r590 · Test prerequisites / Prerequisiti dei test

No user-visible change. The three CI test environments install the PDF and requirement parsers before discovery. The libvirt XML helper and evidence checks only separate import statements. Keep the existing XML rejection and native acceptance checks.

Nessuna variazione per l’utente. I tre ambienti CI installano le dipendenze dei test PDF e degli audit prima della raccolta dei test. Nel componente XML libvirt e nei controlli delle evidenze cambiano solo le righe di importazione. Restano obbligatorie le verifiche XML e native.

## r591 · RC

r591 fixes all six remaining multiple imports and runs the same Ruff checks in lightweight CI. The 42 affected roles revert to candidate pending fresh evidence. Expansion totals are 42 scoped, 72 preview and 42 candidate roles. No provider was removed.

Risolti i sei errori Ruff residui. La CI veloce controlla tutti i file Python. In attesa delle nuove prove, 42 ruoli di 18 provider tornano candidati. Le funzioni e i permessi restano invariati. Nessun rilascio autorizzato.

## r592 · RC

r592 restores 24 scoped Linux x86_64 roles and 18 Preview roles across 18 providers with fresh r591 evidence. All 156 expansion roles now have current evidence within their existing scope, 66 scoped and 90 Preview. The reconciliation tool produces matching inventories with SHA-256 digests.

Ripristinati 24 ruoli limitati a Linux x86_64 e 18 in anteprima su 18 provider. Le prove coprono i 156 ruoli di espansione nei limiti dichiarati, 66 a perimetro ristretto e 90 in anteprima. Verificati 180 cicli di aggiornamento e ritorno alla versione precedente con chiavi temporanee. Il rapporto associa i due inventari allo stesso commit con impronte SHA-256. Restano aperte le revisioni indipendenti e la qualifica di produzione.

## r593 · RC

r593 binds each Unix recovery comparison to an open private directory and file. Both peers recheck identity and access during long reads. Five new PG16 and HTTPS cases cover unsafe locations without deleting either copy. No release or provider scope change.

Il confronto Unix mantiene aperti directory e file e ne ricontrolla identità e permessi durante la lettura. Cinque nuovi casi verificano i rifiuti lato agente e server. Entrambe le copie vanno conservate. Su Windows la funzione resta disabilitata fino alla verifica nativa delle autorizzazioni. Nessun cambiamento alle qualifiche dei provider o ai criteri di rilascio.

## r594 · RC

r594 builds only age and age-keygen v1.4.0 for the two macOS portability jobs. It checks the native CPU, command paths and Go module records before exposing the binaries. The six-runner matrix and separate installer verification remain in place.

La r593 ha superato i 34 casi PostgreSQL e HTTPS, compresi i cinque rifiuti con conservazione di entrambe le copie. Lettura locale cifrata da 256 MiB a 1 MiB/s completata in 256,626 secondi con impronta verificata. La r594 compila soltanto i due comandi age per le prove macOS e controlla architettura e versione. Restano sei piattaforme e verifiche separate per gli installer. Il confronto su Windows rimane disabilitato.

## r595 · RC

r595 provisions the installer-pinned Go 1.27.4 toolchain for both native macOS portability jobs and checks version and target before building the two age commands. A regression test requires setup before use. No product or release scope change.

La r595 predispone Go 1.27.4 su entrambi i runner macOS. La r594 aveva richiesto Go senza installarlo e il job Intel si è fermato prima della compilazione. Il test di regressione controlla ordine, versione e uso della toolchain locale. Le prove degli installer e le regole di rilascio rimangono invariate.

## r596 · RC

r596 adds compare-retained for offline byte comparison of a retained agent ciphertext and a separate export. Unix and fixed local NTFS use private file checks. Both copies stay in place. Windows online reconciliation remains disabled.

Il comando compare-retained verifica due file cifrati locali senza configurazione, credenziali o rete. Mantiene entrambe le copie. Su Windows richiede NTFS locale e permessi riservati al proprietario. Verificare sempre il ripristino autenticato separatamente. La riconciliazione online Windows resta disabilitata.

## r597 · RC

r597 creates disposable Windows ACLs with .NET and checks the owner, inheritance protection and expected principals before testing offline comparison. The production reader is unchanged.

Il test Windows verifica proprietario, protezione delle ACL e utenti autorizzati prima di chiamare il lettore. Il programma non modifica i permessi. La prova Linux su 96 MiB cifrati ha conservato entrambe le copie in caso di interruzione, sostituzione del file o ampliamento dei permessi.

## r598 — Windows agent recovery / Recupero agente Windows

r598 adds signed Windows client reconciliation on private NTFS, validates sequence replacement and checks the real CLI against a disposable HTTPS peer. The server still requires Unix. The Apple Silicon portability and no-upload installer jobs now use macOS 26.

La r598 aggiunge il confronto firmato dal client Windows su NTFS privato. Verifica proprietario, permessi, credenziali, blocchi e avanzamento del contatore. Il server resta Unix. La prova HTTPS locale rifiuta una risposta precedente e accetta quella esatta senza eliminare il file. Le verifiche Apple Silicon di portabilità e installazione senza pubblicazione passano a macOS 26.

## r599 — Cluster acceptance / Verifiche cluster

r599 requires overlapping voter observations and checks configured synchrony, distinct TLS senders and WAL replay. Disposable jobs exercise replica loss, stalled replay, rolling cohorts, Patroni faults and Kubernetes recovery.

La r599 verifica la finestra comune di stabilità, il quorum configurato, le repliche TLS distinte e il replay del WAL. Le nuove prove coprono guasti alle repliche, aggiornamenti, Patroni e ripristino su Kubernetes.

[EN / IT](../CLUSTER_ACCEPTANCE_R599.md)

## r600 — Cluster acceptance / Verifiche cluster

r600 supplies the missing public age key in the build stage and adds encrypted Patroni and signed Kubernetes restore to isolated acceptance.

La r600 include nella build la chiave pubblica di age mancante e aggiunge le verifiche di ripristino per Patroni e Kubernetes.

[EN / IT](../CLUSTER_ACCEPTANCE_R599.md)

## r601 — Cluster acceptance / Verifiche cluster

r601 adds a local Proxmox guest observer with read-only preflight, manual UI or separately confirmed API operation and two replicated witnesses. Offline journal tests resolve the temporary parent on macOS and still reject aliased store paths.

La r601 aggiunge il controllo Proxmox in sola lettura e una prova facoltativa con due scritture, gestibile dalla console o tramite API previa conferma. La correzione macOS riguarda solo i test. L’archivio continua a rifiutare i percorsi indiretti. Nessuno spegnimento eseguito.

[EN / IT](../PROXMOX_VM_LAB.md)

## r602 — Cluster acceptance / Verifiche cluster

r602 verifies randomized per-pod credential paths and full plaintext recovery from the replacement pod after comparing encrypted PVC files. Build the matching native CLI with the server.

La r602 verifica la directory privata casuale di ciascun pod e il contenuto ripristinato dal volume persistente del pod sostitutivo. Il confronto locale ha confermato il ripristino esatto del file.

[EN / IT](../CLUSTER_ACCEPTANCE_R599.md)

## r603 — Cluster acceptance / Verifiche cluster

r603 records five successful hosted cluster jobs on r602, including byte-exact recovery after restricted pod replacement. No application change or release action.

Tutti e cinque i job cluster della r602 sono superati. Il contenuto recuperato dopo la sostituzione del pod coincide con l’originale. Le prove su VM e su host indipendenti richiedono un laboratorio e autorizzazioni separate.

[EN / IT](../CLUSTER_ACCEPTANCE_R599.md)

## r604 — Unsigned candidate / Candidata non firmata

r604 restores the unsigned integrated gate on the authorized development branch, verifies installer receipts separately, requires signed POSIX and AFS checks and exercises interruption of retained uploads. Stale AFS readiness is withdrawn.

La r604 riattiva il controllo integrato sul ramo autorizzato, verifica le ricevute degli installer e le interruzioni durante il recupero. POSIX e AFS richiedono le prove dei moduli firmati. OpenAFS torna in anteprima in attesa di nuove evidenze.

[EN / IT](../RC_CYCLE_R604.md)

## r605 — Unsigned candidate / Candidata non firmata

r605 binds Proxmox witnesses through psql, aligns desktop OpenAFS expectations and exercises signed, public-only GitHub mirrors with identity and visibility checks, anonymous Git/LFS and encrypted offline recovery.

La r605 parametrizza le query Proxmox, allinea i test OpenAFS sul desktop e collauda i mirror GitHub pubblici firmati con controllo di identità e visibilità, Git e LFS anonimi e recupero locale cifrato.

[EN / IT](../RC_CYCLE_R604.md)

## r606 — Unsigned candidate / Candidata non firmata

r606 runs scoped Kubernetes recovery through the signed module with named readback, provisions the required signed S3 and WORM libraries before CephFS and MinIO and checks the Windows portable companion beside the four installer receipts.

La r606 verifica il recupero dei Service Kubernetes con modulo firmato e rilettura nominativa, prepara S3 e WORM per CephFS e MinIO e controlla lo ZIP Windows insieme alle ricevute dei quattro installer.

[EN / IT](../RC_CYCLE_R604.md)

## r607 — Unsigned candidate / Candidata non firmata

r607 verifies the size of locked release libraries before signing for the GitHub and Kubernetes labs. The broker still caps every module at 16 MiB.

La r607 verifica la dimensione delle librerie release prima della firma nei laboratori GitHub e Kubernetes. Il limite del broker resta di 16 MiB.

[EN / IT](../RC_CYCLE_R604.md)

## r608 — Unsigned candidate / Candidata non firmata

r608 adds an isolated native Windows client and Linux PostgreSQL 16 acceptance matrix with 32 HTTPS cases.

La r608 introduce 32 prove HTTPS tra il client Windows nativo e il server Linux con PostgreSQL 16, credenziali effimere e riscontro indipendente dei dati.

[EN / IT](../RC_EVIDENCE_R608.md)

## r609 — Unsigned candidate / Candidata non firmata

r609 validates the guest runuser dependency and locates it in the restricted system path before starting unprivileged PostgreSQL.

La r609 controlla runuser nella fase di costruzione e lo rende disponibile al lancio di PostgreSQL senza privilegi.

[EN / IT](../RC_EVIDENCE_R608.md)

## r610 — Unsigned candidate / Candidata non firmata

r610 sets and verifies private Windows fixture ownership and requires signed sequence advancement on every remote comparison.

La r610 imposta e verifica il proprietario dei soli file del laboratorio Windows e controlla ogni avanzamento del contatore firmato.

[EN / IT](../RC_EVIDENCE_R608.md)

## r611 — Unsigned candidate / Candidata non firmata

r611 binds 18 AgID control families to executable checks, adds package recovery and native suites for all 90 modules, and requires Windows/Linux and 21 bounded service or artifact labs in the combined software gate.

La r611 automatizza prove sulle 18 famiglie AgID e sui 90 moduli. Integra il laboratorio Windows e 21 prove aggiuntive di acquisizione e ripristino. La r610 ha superato 32 casi Windows verso Linux con 19 confronti.

[EN / IT](../RC_EVIDENCE_R608.md)

## r612 — Unsigned candidate / Candidata non firmata

r612 uses a disposable Python environment for isolated XML validation and verifies both pinned age helpers in the Tentacle pod without relying on EPEL metadata.

La r611 ha superato 32 scenari Windows, 34 Unix, 21 prove di recupero e 180 reinstallazioni cifrate. La r612 corregge l’ambiente isolato di Python e verifica i binari age prima dell’uso nel pod CephFS. Restano da verificare gli esiti sul nuovo commit.

[EN / IT](../RC_EVIDENCE_R608.md)

## r613 — Technical RC / RC tecnica

r613 hardens encrypted archive extraction and starts the 53-provider requalification after a shared source change. Native Windows tests now cover an additional ACL trustee and a second NTFS name before signing.

r612 native Windows, automated control checks and CephFS passed. Current Unix loopback PostgreSQL 16 passed 34 cases locally. Treat previous expansion evidence as stale until fresh successful job receipts are reconciled. The owner accepts a separate unsigned technical RC excluding Preview roles. No production approval.

Il ripristino rifiuta i flussi NTFS nei sottopercorsi, evita di sostituire directory comparse durante l’estrazione e omette i dettagli diagnostici di age. Su filesystem privi di pubblicazione esclusiva il recupero si interrompe. I due casi Windows aggiuntivi devono rifiutare il confronto senza firmare. Riconvalidare le 53 schede prima della RC tecnica.

## r614 — Technical RC / RC tecnica

r614 fixes cluster login saturation, private audit descriptor handling and aggregate REST monitoring with compatible desktop readback. The 53 expansion records require new evidence for the changed server. GitHub cancelled the previous macOS ARM64 module job before assigning a runner. Repeat the six-target matrix with macOS 26 ARM64 and the same Intel, Linux and Windows architectures.

r613 passed Windows native NTFS and Linux PG16 acceptance with 34 cases each. Its documentation and module verification did not pass. Local r614 tests passed 67 server unit cases, 15 PostgreSQL acceptance cases with concurrent admission, and 27 desktop cases. Technical trial assembly and AgID automation follow after requalification. No production authorization.

Il limite delle 100 sessioni è condiviso tramite PostgreSQL, le sessioni scadute vengono eliminate e i log Unix devono essere privati. Il desktop legge entrambi gli schemi REST. Verificare nuovamente tutti i moduli di espansione. Nessun avanzamento di stato sulla base di esecuzioni parziali.

## r615 — Technical RC / RC tecnica

r615 waits for Rook to create the RGW pod within the existing readiness deadline. The r614 module matrix passed all 14 jobs across six targets. Reconcile all source-bound records before trial assembly.

r614 reached the three-OSD Ceph quorum while the RGW pod was still absent. The r615 regression covers delayed creation, absent pods, API errors and failed readiness. All storage and restore checks remain mandatory.

L'attesa del gateway usa lo stesso limite di 900 secondi per creazione e disponibilità. La matrice dei moduli ha superato i 14 job. Ripetere le verifiche di storage e riconciliare le evidenze prima della RC tecnica.

## r616 — Technical RC / RC tecnica

r616 implements the owner-approved unsigned technical trial with explicit per-role limits and no production privileges. It reconciles the 53 source-bound expansion records after archive hardening. The 90 Linux candidates have 158 bounded and 126 excluded Preview roles. No production promotion.

r615 passed Ceph RGW and CephFS acceptance. All 156 expansion roles now have current source references, including Preview evidence. r613 native Windows and Linux PostgreSQL 16 both passed 34 cases. Local tests include 15 live PG cases, the native GUI, all 90 module suites, separate SAN recovery, Rust core and server regressions. The exact candidate requires a successful Integrated candidate verification (no publication) run, its seven installable or portable assets and TECHNICAL-SCOPE.json. Verify run status before use. Formal AgID approvals and production gates remain pending.

RC tecnica non firmata solo per prove isolate. I controlli ora verificano anche i pacchetti su entrambe le architetture Linux, le ricevute dello stesso tentativo, 21 prove dedicate e i riferimenti AgID. Il client desktop accetta lo stato aggregato e i server precedenti. Il filtro dei ruoli Preview delimita la qualifica. Restano obbligatori i controlli di autorizzazione. Il riesame tecnico AI non conferisce approvazioni formali.

## r617 — Technical RC / RC tecnica

r617 staggers macOS work and adds a single retry entry point to regenerate every receipt at the same SHA and attempt after runner cancellation. No software check is optional. Only an integrated successful run with all seven assets qualifies the unsigned technical bundle for isolated testing.

r616 passed native Windows to Linux PG16, 21 recoveries, AgID automation and both Linux architectures for all 90 packages. The integrated ARM64 installer was cancelled before runner assignment. Separate native acceptance passed but cannot substitute for that receipt. The three technical reviews on r616 issued no formal approvals. Review and verify the r617 run before using any bundle.

La r616 ha superato 472 test Python e la riconciliazione dei 156 ruoli di espansione. Il pacchetto integrato richiede anche il DMG ARM64 dello stesso ciclo. Se un runner è indisponibile, ripetere il job iniziale e le dipendenze. Restano esclusi i 126 ruoli Preview. Firma, pubblicazione e uso produttivo non sono autorizzati.

## r618 — Technical RC / RC tecnica

r618 isolates intermediate artifacts by Actions attempt. The technical assembler accepts exactly four current native receipts and four current evidence groups. Source, run and attempt matching remain mandatory. No change to production checks or role qualification.

r617 established that generic artifact names can select stale data after retries. The fourth attempt correctly rejected a previous x86-64 shard even though the current twelve existed. Other attempts encountered unassigned macOS runners and an upload timeout. Rebuild all evidence on r618. No r617 bundle was accepted.

Il prefisso di tentativo ora separa i risultati dei singoli gruppi Linux, le ricevute applicative, il guest PostgreSQL, i pacchetti, il catalogo e i template LXC. Le directory incomplete, inattese o miste impediscono l’assemblaggio. Confermare il successo della verifica integrata e le impronte del pacchetto sul commit corrente.

## r619 · Trial verification / Verifica della RC tecnica

The unsigned 0.1.0 technical RC is verified on r618 (9f7906dd4161). r619 adds offline ZIP verification, recovery module hash matching and 72 automated checks covering 170 tests. The installer sources and production requirements are unchanged. Keep 126 Preview roles excluded.

Integrated run 51959589852 attempt 2 passed all 27 mandatory software families, lifecycle and RAM checks. All seven package digests matched. The r618 control receipt covers 132 tests. The 170-test plan and 485 Python tests were run locally for r619. Production remains blocked by 18 pending independent approvals and zero production-qualified roles. Do not sign, publish or deploy.

RC tecnica 0.1.0 non firmata verificata sul commit r618. Il secondo tentativo ha superato le 27 famiglie obbligatorie e le prove aggiuntive. Confermate le impronte di tutti i sette pacchetti e dei 21 moduli di recupero. Su 284 ruoli, 158 rientrano nella prova limitata e 126 Preview restano esclusi. La r619 aggiorna gli strumenti di verifica senza ricostruire gli installer. Restano aperte le 18 approvazioni formali e la qualifica produttiva.

[GitHub Actions](https://github.com/desalvo/multi-backup/actions/runs/51959589852/attempts/2) · [Evidence / Prove](https://github.com/desalvo/multi-backup/blob/feature/r423-independent-virtual-storage/docs/RC_VERIFICATION_R619.md)

[Original ZIP / ZIP originale](https://github.com/desalvo/multi-backup/actions/runs/51959589852/artifacts/17937395043) · SHA-256 `f6512b11b90e45a0b530679a1772cab9aac621f475a54eca35a6805cad50e7ea`

## r620 · PDF build identity / Revisione sui PDF

r620 corrects the build revision on manuals and brochures. The unsigned 0.1.0 technical RC remains the verified r618 ZIP (9f7906dd4161). Use the r619 offline verifier or later with the matching role policy. All 126 Preview roles remain excluded.

The r618 integrated run 51959589852 attempt 2 passed 27/27 software families, package lifecycle and RAM checks. Seven package hashes matched. Separate production run 51959589823 attempt 3 ended when GitHub cancelled the unassigned macOS ARM64 module job. Its production gate did not execute. The r619 hosted policy, AgID evidence and documentation jobs passed. Both manifests and all eight r619 PDF covers carried an outdated r612 label. Use regenerated r620 PDFs after checking the new run. The r619 plan passed 170 local tests. All 18 formal approvals and 284 production role qualifications remain outstanding.

La RC tecnica resta lo ZIP non firmato della r618. Il generatore leggeva la prima intestazione del registro e indicava erroneamente r612 nei PDF della r619. La r620 seleziona la revisione numerica più recente. Una prova la confronta con il registro di consegna dello stesso commit. Controllare le copertine dei sei manuali e delle due brochure aggiornate. La pipeline di produzione separata non ha ricevuto il runner macOS ARM64 e il controllo finale non è partito. Le prove con dati sintetici restano limitate a 158 ruoli.

[Verified trial / Prova verificata](https://github.com/desalvo/multi-backup/actions/runs/51959589852/attempts/2) · [r619 documentation / Documenti r619](https://github.com/desalvo/multi-backup/actions/runs/52012406354)

## r621 · Native readback / Rilettura nativa

r621 exercises Cassandra, InfluxDB, OpenSearch and Gitea with disposable, network-isolated fixtures, pinned images and a fresh destination. The scoped test checks recovered data after signed CLI and administrator routes. Gitea covers Git history, excluding SQL replay.

r620 documentation and security checks passed. Await hosted native export, invalid input, digest, key, overwrite and isolated readback results. No promotion or production signatures. The verified trial remains r618.

La CI crea dati sintetici e distrugge la sorgente di laboratorio prima del ripristino. Rilegge il dato recuperato e conserva solo impronte e metadati di prova. Per Gitea controlla il repository Git senza eseguire SQL o hook. Nessuna credenziale esterna. Restano da verificare otto ruoli Preview.

## r622 · Review decisions and recovery / Giudizi e ripristino

r622 binds separate internal AI reviews to the exact source, annex, scope and evidence. The migration checker verifies committed receipts, role checks and module digests. A Helm profile isolates offline readers. The HA job exercises PostgreSQL replay and replacement.

The r621 hosted InfluxDB and OpenSearch jobs passed. Cassandra exited during startup and Gitea lacked a temporary directory. Repeat all four on the corrected harness. No change to production status.

La revisione IA è interna. Il profilo Helm è facoltativo e verificato sul rendering. La CI ripete le prove con Cassandra su loopback e una directory temporanea dedicata a Gitea. Verificare separatamente tutte le ricevute prima della promozione.

## r623 · Revocation and interruptions / Revoca e interruzioni

r623 adds a cross-replica HTTP session revocation and audit rotation test, controlled NTFS interruption checks and shared-library build protection checks. Count only structured evidence in the production receipt inventory. Recreate missing refs directories for Gitea dumps with packed Git references.

r622 hosted AgID checks and the PostgreSQL 16 quorum, stopped replay and replacement lab passed. Source-matched promotion awaits all native readback results. The unsigned r618 historical trial is unchanged.

Il job PostgreSQL 16 ha superato le prove di quorum e sostituzione. Per Gitea è stato riprodotto localmente il caso delle referenze Git compattate. Verificare nuovamente tutti i percorsi nativi e i controlli Windows e Linux. Nessuna promozione produttiva.

## r624 · Security responsibilities and CI coverage / Responsabilità e copertura CI

r624 records the internal AI review process, lifecycle responsibilities, threat owners and incident response. Pin all common workflow triggers and independently check preserved data after a refused recovery.

r623 passed all four native readbacks, both Windows and Linux jobs, and the HTTP logout exercise across two application states with one PostgreSQL database. The native harness changed to verify preserved ciphertext after denial. Repeat before changing the trial scope.

La r623 ha superato i quattro laboratori, la prova NTFS e la revoca della sessione con cache obsoleta. La r624 esplicita nella CI le dipendenze condivise e ripete la rilettura dopo il rifiuto di un duplicato. Nessuna promozione prima del nuovo riscontro.

## r625 · Verified readback and AI review / Rilettura verificata e revisione IA

r625 moves eight Linux administrator roles to scoped readiness after four verified native exports and readbacks on r624. The unsigned lab policy covers 166 roles and excludes 118 Preview roles. All 90 independent modules remain candidates. Use the exact-source AI decisions for internal security review.

Native recovery run 52040080085 exercised Cassandra, InfluxDB, OpenSearch and Gitea. On r623, Windows interruption, cross-replica logout and 180 Linux packages passed with disposable keys. Local AgID regressions covered 195 tests. Verify the integrated and production runs on this commit before relying on any new candidate. Production requires all control decisions and 270 operational receipts, including authorized package signatures. No publication or deployment.

Il ciclo aggiunge otto ruoli di laboratorio, limitati a operazioni amministrative Linux x86_64 su archivi quiescenti. Le tre sessioni IA valutano separatamente i 18 controlli. Le motivazioni e le prove mancanti sono in docs/agid-evidence. Consultare lo stato effettivo con il validatore e controllare i job sullo stesso commit. La RC storica r618 mantiene la propria politica. Nessuna autorizzazione di rilascio.

## r626 · Network isolation for replicas / Isolamento delle repliche

r626 adds a two-replica ingress and egress policy with an isolated gateway, catalogue and system DNS. Verify seven denied paths against the working baseline on disposable workers. The real application lab now applies the same policy.

r625 recorded all 18 internal AI decisions, with 15 approved within scope and A-03, A-05 and C-02 withheld. These decisions are historical on a changed source. Reassess after the traffic lab. Production remains blocked.

Le repliche possono raggiungere soltanto il catalogo e il DNS. La prova verifica anche il rifiuto fra repliche e da un namespace con etichette identiche. Il riesame r625 resta storico dopo una modifica del sorgente.

## r627 · AI review and repeatable builds / Revisione IA e build verificabili

r627 refreshes the 18 internal AI control decisions for the updated source. The trial admits 166 of 284 roles within scope. The other 118 stay in Preview. None of the 90 modules has the complete production evidence. Read the current control matrix and individual reasons before any release decision.

r626 passed the isolated traffic test with five working paths and seven denials. r627 pins 40 action references and adds the verified r624 run to evidence reconciliation. Check the exact full CI run and receipt hashes separately. No production authorization or external attestation.

La prova r626 ha verificato il traffico di entrambe le repliche prima e dopo la regola di rete. La r627 vincola le azioni di build a revisioni precise e riesamina i controlli sul nuovo sorgente. Verificare sempre gli esiti IA, il risultato della CI e le prove specifiche per ciascun ruolo.

## r628 · Hybrid recovery on Debian / Recupero ibrido su Debian

r628 ships the upstream-verified age 1.4.0 helper in disposable Debian 12 and 13 images and tests classic and hybrid recovery. Review all 18 internal AI decisions for this source. 166 of 284 roles admitted within scope, 118 Preview, 0 of 90 production-qualified modules.

r627 revalidated all 156 expansion roles, passed 497 Python cases and 322 core tests. Its LXC readers failed two of 16 age combinations. Do not use those images with hybrid keys. Check r628 full CI and the exact trial receipts before using new images. A trial never authorizes release.

Le immagini r627 di Debian 12 e 13 non leggono le chiavi ibride. La r628 conserva gli strumenti Debian e usa una copia privata verificata di age per Multi Backup. Il laboratorio prova la lettura del formato classico, il ripristino ibrido e il rifiuto senza ricevuta. Nessun intervento sui sistemi esistenti.

## r629 · Preserve reviewed sources / Conservazione dei sorgenti esaminati

r629 locks all production Cargo builds and tests. CI rejects tracked changes before evidence checks. Three internal AI reviewers cover 18 controls. 166/284 roles admitted within scope, 118 Preview, 0/90 production-qualified.

r628 trial 52044417078 attempt 1 passed 27/27 groups with seven verified assets and 16/16 age combinations. Production job 160933453625 changed Cargo.lock ordering and invalidated all reviews. Verify r629 on the exact CI run. A-03, A-05 and 270 operational receipts remain open.

La RC tecnica r628 ha superato le verifiche di ripristino. Il riordino del lockfile durante i test cambiava il digest dei sorgenti a parità di dipendenze. La r629 vincola le build e i test al lockfile esaminato e verifica il checkout prima delle decisioni IA. Restano necessari i riscontri operativi.

## r630 · Native installer checks and trial receipts / Installer nativi e ricevute

r630 targets macOS 13, removes the Homebrew xz build dependency from the Rust app and checks all seven native executables. Offline verification now checks the 21 recovery routes and script identities. The lab admits 166 of 284 roles. 118 remain Preview and none of the 90 modules is production-qualified.

r629 trial 52049788685 passed 27/27 groups on attempt 1. All 180 module hashes matched in two builds. Production job 160947654791 confirmed clean inputs, 16/18 internal approvals and withheld A-03 and A-05. All 270 production receipts remain outstanding. Check the new exact-source trial and native macOS results before using r630.

La r629 supera i controlli previsti ma i DMG dipendono da Homebrew e il componente biometrico richiede un sistema più recente di quello dichiarato. La r630 verifica i binari sul DMG e dopo la copia. Il controllo offline distingue il percorso locale SQLite dai 20 percorsi amministrativi. Nessuna promozione dei ruoli Preview o autorizzazione alla pubblicazione.

The policy test now runs both downstream checks even when production stops at the evidence gate. It rejects a missing biometric build, a newer macOS target, an absent static liblzma setting or an unlocked OpenAFS test.

La prova esegue entrambi i controlli finali anche quando la produzione si ferma prima. Verifica il rifiuto della build senza adattatore biometrico o liblzma statica, di un requisito macOS superiore e del test OpenAFS senza lockfile vincolante.

## r631 · Recovered permissions and runtime inventories / Permessi ripristinati e inventari

r631 checks permissions and revocation after encrypted recovery of all 90 module packages, reconciles platform and runtime inventories and updates GitHub and PVE/PBS trials. Production evidence is validated per module and role. No field actions or distribution signatures are authorized.

r630 trial 52069009001 passed 27/27 groups on attempt 1. All 180 Linux module hashes matched in two builds. Production job 161021699787 confirmed 16/18 internal approvals with A-03 and A-05 withheld. The lab admits 166/284 roles. 118 remain Preview and all 270 operational receipts are outstanding. Verify the new trial ledger, reviews and CI against the current branch head.

La r631 controlla dopo il ripristino ciascun ruolo dei 90 moduli, il rifiuto delle autorizzazioni revocate e degli archivi troncati. Riconcilia i sette pacchetti e il runtime OCI, include Git LFS per Windows e aggiorna le prove isolate GitHub e Proxmox/PBS. Le prove operative richiedono ambienti e autorizzazioni dedicate. Nessuna promozione o pubblicazione.

## r632 · Pinned Windows Git LFS / Git LFS verificato su Windows

r632 validates the official Windows Git LFS 3.8.1 archive before extraction, binds the asset identity to the trial inventory and checks the executable at staging and installation. The r631 permission, inventory, GitHub and PVE/PBS checks remain mandatory.

r631 Windows job 161215057022 stopped on a missing Git installation path. Job 161214871706 passed the public GitHub read and disconnected restore. Repeat the entire trial on this commit. Laboratory scope is 166/284 roles, 118 Preview, 0/90 production modules and 270 missing receipts. Internal A-03 and A-05 require further evidence.

Il runner Windows della r631 non aveva il percorso atteso. La r632 usa lo ZIP ufficiale di Git LFS con dimensione e impronta bloccate. Rifiuta un archivio diverso, programmi multipli e modifiche dell’identità della release. Restano necessari Git e il runtime Visual C++ x64. Ripetere tutti i collaudi sullo stesso commit. Nessuna autorizzazione alla pubblicazione.

## r633 · Internal security review / Revisione interna della sicurezza

r633 records three internal AI specialist assessments for A-03, pins Windows helpers, tests the portable copy, verifies package notices and queues scarce Apple ARM runners. Use the exact-source review matrix for decisions. No release or field action authorized.

r632 attempt 6 passed 98 jobs. No Apple ARM runner was assigned to the vault job. The trial gate failed. A separate vault job passed on the same SHA. Production stopped on A-03 and A-05. Repeat all checks on r633 and keep all attempts separate.

La r633 registra le tre valutazioni specialistiche IA per A-03, controlla i programmi Windows prima dell’avvio, prova lo ZIP portabile e verifica le note dei pacchetti. Il tentativo 6 della r632 non ha ottenuto un runner ARM per il vault. La riprova indipendente non sostituisce il collaudo integrato. Consultare le decisioni associate alla sorgente attuale. Nessun rilascio o intervento sul campo.

[Evidence / Evidenze](../QUALIFICATION_R633.md) · [Decisions / Decisioni](../AGID_SECURITY_CONTROLS.json)

## r634 · Windows portable test / Prova portabile Windows

r634 selects one installed Git for Windows launcher for the isolated ZIP test. Retain the three A-03 specialist reports and reassess the exact source. No field change or distribution.

The r633 Windows runner passed installed recovery and the 14-file inventory, then tried three Git paths as a single command. Repeat standalone recovery and all integrated checks on one attempt. Reconcile all seven packages and the remaining A-05 evidence.

La r633 ha superato il recupero installato e la verifica dei 14 file. PowerShell ha restituito tre percorsi Git come un solo comando. La r634 usa esclusivamente il programma in Git\cmd sotto Program Files e ne verifica la presenza prima della prova portabile. Ripetere il collaudo completo su un unico tentativo.

[Windows r633](https://github.com/desalvo/multi-backup/actions/runs/52266627211/job/161633865915) · [Review index / Indice delle revisioni](https://github.com/desalvo/multi-backup/actions/runs/52266626417)

## r635 · OIDC

r635 stabilizes the OIDC regression fixture across second boundaries. Authentication and package behavior are unchanged. Recheck all decisions on the current source.

r634 passed all seven independent installer jobs on retry and the Windows–Unix trial. The first integrated attempt lost two hosted Mac jobs. Both Linux matrices agreed on all 180 module hashes. Reconcile subsequent attempts separately. No production authorization.

La r635 corregge un dato di prova OIDC dipendente dall’orologio. Restano invariati autenticazione e pacchetti. La r634 ha superato la verifica separata dei programmi di installazione, il collaudo Windows–Unix e il confronto di 180 impronte dei moduli. Tenere separati i tentativi integrati e controllare i nuovi pareri.

[Evidence / Evidenze](../QUALIFICATION_R635.md)

## r636 · Trial evidence / Prove di collaudo

[English and Italian instructions](../QUALIFICATION_R636.md) cover the component list, desktop notices, module signing keys and the native ARM test split. Verify each attempt separately.

[Procedura IT e EN](../QUALIFICATION_R636.md) per distinta dei componenti, attribuzioni, chiavi dei moduli e prove ARM native. Verificare ogni tentativo separatamente.

## r637 · Historical scanner findings / Riscontri storici

[Three verified Go metadata hashes](../QUALIFICATION_R636.md) now have exact historical fingerprints. Recheck all controls and build from one attempt.

[Tre impronte verificate dei metadati Go](../QUALIFICATION_R636.md) hanno eccezioni storiche puntuali. Ricontrollare tutti i controlli e ricostruire in un singolo tentativo.

## r640 · Galera quorum and security scan / Quorum Galera e scansione di sicurezza

The lab checks all 40 records and primary quorum on both survivors before rejoin. The security job detects stalled Git transfers while retaining a full-history checkout.

Il laboratorio verifica tutti i 40 record e il quorum primario su entrambi i nodi superstiti prima del rientro del terzo. La scansione di sicurezza rileva gli stalli di Git e mantiene la cronologia completa.

## r639 · Production software lab / Laboratorio per la qualifica produttiva

The read-only Linux job preserves its signed module results if macOS runners are unavailable. All native platforms remain mandatory for the full build.

Il job Linux in sola lettura conserva i risultati firmati dei moduli se mancano runner macOS. Per la build completa restano obbligatorie tutte le piattaforme native.

[Read the acceptance criteria and limits](../QUALIFICATION_R638.md). The branch profile checks signed lifecycle, restored role dispatch and native archive roundtrips for 284 roles on both Linux targets. The service tiers and release checks below remain separate.

[Perimetro e criteri di accettazione](../QUALIFICATION_R638.md). La CI del ramo verifica pacchetti firmati, instradamento dei ruoli dopo il recupero e ripristino di dati sintetici per i 284 ruoli su entrambe le architetture Linux. Restano separati i livelli operativi dei servizi e i controlli di rilascio.

## r641 · [Native checks and retries / Controlli nativi e riavvio](../QUALIFICATION_R641.md)

Apple Silicon jobs share one queue. Restart each failed scheduling attempt from its source job and require all mandatory evidence on the same commit.

I job Apple Silicon condividono una coda. Se manca un runner, ripartire dal job sorgente di ogni flusso interessato. Tutte le prove obbligatorie devono riferirsi al medesimo commit.

## r642 · [Apple Silicon checks / Prove su Apple Silicon](../QUALIFICATION_R642.md)

The macOS 26 ARM vault runner also tests the desktop. Each workflow repeats that check separately if it lacks a matching result. Both r641 vault jobs ended before assignment.

Il runner del vault su macOS 26 ARM verifica anche il desktop. Ogni CI ripete la prova separatamente se manca il riscontro del medesimo tentativo. Entrambi i job del vault r641 sono terminati prima dell’assegnazione.

## r643 · [Native installations before service labs / Installazioni prima dei laboratori](../QUALIFICATION_R643.md)

The integrated trial installs the ARM DMG on the vault runner. Verify all four installer receipts before service labs. Production DMGs use the same pinned helpers.

La CI integrata installa il DMG ARM sul runner del vault. Verificare le quattro ricevute prima dei laboratori. I DMG di produzione usano gli stessi strumenti con versione e impronta verificate.

## r644 · [Native Mac module checks / Prove native dei moduli Mac](../QUALIFICATION_R644.md)

Verify the Mac module tests on the vault hosts and both receipts before the two workflows start service labs. The Linux lab now follows the six native targets.

Verificare le prove dei moduli sui Mac del vault e le due ricevute prima dei laboratori dei servizi. Il laboratorio Linux segue le sei piattaforme native.

## r645 · [Mac installer retries / Riavvio degli installer Mac](../QUALIFICATION_R645.md)

Retry only isolated Go DNS timeouts. Require the exact vault desktop proof on production RC pushes. Keep packaging retries separate from laboratory receipts.

Riprovare solo in caso di timeout DNS isolato di Go. Nei push RC la CI di produzione richiede la ricevuta desktop esatta del vault. Tenere separati i riavvii degli installer dalle ricevute del laboratorio.

## r646 · [Versioned recovery / Recupero di due versioni](../QUALIFICATION_R646.md)

Require the two-generation lab on the 118 additional roles and the signed receipts on both native architectures. Check the schema 2 scope before using any role. Service limits remain unchanged.

Richiedere la prova di due versioni per i 118 ruoli aggiuntivi e le ricevute firmate su entrambe le architetture native. Consultare lo schema 2 prima di usare un ruolo. Restano i limiti dei servizi.

## r647 · [Paired verification / Verifica congiunta](../QUALIFICATION_R647.md)

Use the original eight ZIPs from the two successful workflows on one commit. Check the 180 module hashes and the exact 118 lab-only roles before accepting the technical trial.

Usare gli otto ZIP originali delle due CI riuscite sul medesimo commit. Prima di accettare la prova tecnica verificare le 180 impronte dei moduli e i 118 ruoli riservati al laboratorio.
