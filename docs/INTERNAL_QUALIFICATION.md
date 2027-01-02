# Internal review and qualification / Revisione e qualifica interne

## r671 · MB-18 · [Google Play](https://github.com/desalvo/multi-backup/blob/ci/google-play/docs/GOOGLE_PLAY.md) · 2027-01-02

r671 prepares the Android 16 Play bundle for the HTTPS console. The separate preview and both Apple distribution routes remain independent.

La r671 prepara la console HTTPS per Android 16. Il pacchetto Play è separato dall’anteprima e dalle due procedure Apple.

r670 console, Xcode and documentation passed. Candidate tests passed locally. Verify the Play workflow on this commit. No Play submission or production approval.

## r670 · MB-17 · [Simulator checks / Prove sui simulatori](https://github.com/desalvo/multi-backup/actions/runs/53290924652/job/165040077078)

r670 isolates iPhone and iPad welcome captures on separate runners. Both check the same source and producer SHA-256 before simulator installation. The app code and the TestFlight workflow are unchanged.

La r670 separa le prove iPhone e iPad su runner distinti. Entrambi controllano il sorgente e l’impronta SHA-256 del pacchetto prodotto dalla CI prima dell’installazione. Codice delle app e procedura TestFlight invariati.

## r669 · MB-17 · [Console / TestFlight](https://github.com/desalvo/multi-backup/actions/runs/53283887625/job/165028651919)

r669 adds an offline welcome screen for iPhone, iPad and Android with original server artwork, a language selector, a connection guide and local version details. Both Apple console archives must declare exempt encryption as a Boolean.

La r669 introduce su iPhone, iPad e Android una pagina iniziale con immagine originale, selettore della lingua, guida alla connessione e versione disponibili offline. Verifica la dichiarazione di crittografia esente nei due archivi della console Apple.

## r668 · MB-17 · [TestFlight Mac](https://github.com/desalvo/multi-backup/actions/runs/53236613854/job/164934441323)

r668 restores the Mac app permissions during private TestFlight extraction and verifies both extracted archives on the Mac runner. The recovery commit permits only a single macOS export.

La r668 ripristina i permessi del pacchetto Mac durante l’estrazione privata e verifica entrambi gli archivi estratti sul runner Mac. Il commit di recupero permette un solo invio per macOS per tentativo.

## r666 · MB-17 · [Xcode 27](https://github.com/desalvo/multi-backup/actions/runs/53235140927/job/164857266245)

r666 requests XML from codesign when inspecting the Mac console. The signed entitlements must enable only the sandbox and outbound client access.

La r666 richiede a codesign i permessi della console Mac in formato XML. La firma deve consentire solo la sandbox e le connessioni in uscita.

## r665 · MB-17 · [Xcode 27](https://github.com/desalvo/multi-backup/actions/runs/53233378083/job/164851518414)

r665 verifies executable architectures when creating the console archives and again before TestFlight export. Require exactly arm64 on iOS and both arm64 and x86_64 on Mac.

La r665 controlla le architetture degli eseguibili sia alla creazione degli archivi sia prima dell’invio a TestFlight. Sono obbligatori arm64 per iPhone e iPad ed entrambe le architetture arm64 e x86_64 per Mac.

## MB-17 · [Console IT](MOBILE_CLIENTS_R218_IT.md) · [EN](MOBILE_CLIENTS_R218_EN.md)

r664 adds a separate installable Android preview and owner-approved internal TestFlight export for the iOS and Mac console on ci/xcode-27. The developer signing workflow remains isolated.

La r664 prepara l’APK di prova separato e gli archivi per iPhone, iPad e Mac. Solo il titolare può approvare un invio interno su TestFlight dopo la verifica della CI della console. Nessuna pubblicazione pubblica o modifica all’ambiente Developer ID.

## MB-16 · Xcode 27 · 2027-01-02

r662 selects Xcode 27 on Apple Silicon with separate native Intel tests. Verify the SDK and the device, simulator and universal Mac console archives alongside the existing desktop and agent jobs. No upload to Apple or new signing environment in this checkpoint.

La r662 verifica Xcode 27 e gli SDK su Apple Silicon mantenendo i test Intel. La CI include gli archivi della console per iPhone, iPad e Mac e le prove native del desktop e dell’agente. La console usa il server HTTPS. La firma TestFlight e gli APK di prova restano separati.

## r661 · [Apple Developer ID](./APPLE_SIGNING.md)

r661 checks the exact Developer ID Installer status, certificate chain and leaf fingerprint. A signing failure reports only the exception category and source locations. The first run explains how to sign with existing identities without reading secrets.

La r661 riconosce lo stato valido di Developer ID Installer e verifica la catena e l’impronta del certificato finale. Gli errori di firma indicano solo la categoria e le righe del codice. Il primo tentativo spiega come riutilizzare le identità senza leggere segreti.

## r660 · [Apple Developer ID](./APPLE_SIGNING.md)

r660 prepares an owner-controlled Apple Developer ID workflow, paired CSRs and key recovery, Rust DMG and agent PKG signing and notarization for both Mac architectures. A push registers the environment without provisioning private identities.

La r660 prepara da iPhone le richieste Developer ID, la firma e la notarizzazione dei candidati Rust per Intel e Apple Silicon. Prima delle credenziali servono le protezioni dell’ambiente. La registrazione non genera identità né invia richieste ad Apple.

## r659 · [Windows signing / Firma Windows](SIGNPATH.md)

r659 corrects the r658 Windows lab metadata check. Accept only the exact Rust fields or Inno 6.7.1 space padding and require the four matching numeric product fields. The package under test stays at 0.1.0.658. No public signing or publication.

La prima prova Windows si è fermata prima della firma. Il nuovo controllo ammette solo i campi esatti o il riempimento di Inno e richiede anche la versione numerica completa. Versione del pacchetto invariata. Nessuna candidatura o pubblicazione.

## r658 · [Windows signing and update checks / Firma Windows e controlli degli aggiornamenti](SIGNPATH.md)

Verify both Inno installers and their removal, the three Rust applications and two generated uninstallers. Require the exact reviewed SHA, matching payloads and negative tamper test. New server and desktop settings require explicit consent for automatic release checks. Keep lab and public identities separate.

Verificare i sette programmi, le due disinstallazioni, i componenti esterni e il rifiuto della copia alterata. Il desktop e i nuovi server richiedono consenso per i controlli automatici. Nessuna candidatura, firma pubblica o pubblicazione. Restano aperti MB-58 e i requisiti della stabile.

## r657 · [Recovery before use / Ripristino prima dell’uso](QUALIFICATION_R657.md)

Require both native post-recovery reports before accepting each full candidate matrix. Verify the twelve original archives from the two runs. Keep 118 roles in the isolated lab and 166 under their existing limits. Recheck the reviewed wheel bytes and notices at collection after the r656 pycparser mismatch. The RC3 package recovery results are separate.

Entrambe le CI complete richiedono i rapporti firmati delle operazioni successive alla reinstallazione. Verificare i dodici archivi originali, le 70 impronte dei moduli e i rifiuti previsti per ruolo. Dopo la discrepanza di pycparser sulla r656 verificare anche impronte e licenze delle wheel al momento della raccolta. I risultati della RC3 restano distinti dalle prove della nuova revisione. Nessun permesso aggiuntivo sui servizi.

## r656 · [Rocky Linux 10 and role evidence / Rocky Linux 10 e prove dei ruoli](QUALIFICATION_R656.md)

Both native Linux reports passed on r655. All 70 original module hashes matched the production matrix. Two later Rocky 10 installer jobs failed to obtain a BaseOS mirror. Test direct HTTPS repository access with the image signing key in disposable build containers. Recheck every required workflow from the same commit.

Su r655 i 118 ruoli hanno superato le prove isolate su entrambe le architetture. Per ciascuna, 31 prove positive usano modelli di laboratorio. Nei container temporanei Rocky 10 verificare la compilazione dei due RPM con gli archivi HTTPS ufficiali e la chiave della distribuzione. Ripetere tutti i controlli sulla stessa revisione. Restano invariati i permessi sui servizi.

## r655 · [Offline qualification / Qualifica isolata](QUALIFICATION_R655.md)

The r654 RC3 Early release passed both container restores. Local x86-64 trials now require positive data operations and refusals for all 118 restricted roles. Separate 87 original module operations from 31 modeled positives. Keep full CI, signed Linux evidence, service scope and stable release trust independent.

La RC3 Early ha superato i due ripristini dei container. Le prove locali x86-64 sui 118 ruoli comprendono 114 percorsi amministrativi e quattro scritture da CLI isolata. Verificare anche la CI su ARM64 e le condizioni per la stabile. Restano invariati i permessi sui servizi.

## r654 · [RC3 Early](EARLY_RC3.md)

The [r653 lab](https://github.com/desalvo/multi-backup/actions/runs/52897579962/job/163767634274) initialized the PVE node and storage. Extraction into the Debian 12 CT failed when mapped tar could not enter its root directory. Limit the normal PVE umask to CT creation, start, restore and the two dumps. Require mapped traversal, private dump storage and both unprivileged recovery proofs before signing.

La directory del primo CT impediva il passaggio a tar nel namespace non privilegiato. Verificare il passaggio come UID rimappato, separare i percorsi temporanei dagli archivi riservati e mantenere privati credenziali e dump. Il laboratorio usa solo il nodo temporaneo isolato e richiede entrambi i ripristini sui file candidati.

## r653 · [RC3 Early](EARLY_RC3.md)

The [r652 lab](https://github.com/desalvo/multi-backup/actions/runs/52895654130/job/163760908146) confirmed KVM and loopback isolation and verified both archive hashes. An uninitialized pmxcfs rejected the storage lock. Initialize the disposable standalone node with pvecm, check the certificate, private hierarchy and LXC service, then use normal storage locking. The VM console needs no web proxy or SSH daemon.

La VM ha verificato KVM, loopback e i due archivi. La richiesta del blocco per lo storage è fallita prima dei CT. Completare il primo avvio del nodo isolato e controllare certificato e directory. Rifiutare nodi già associati a un cluster, inizializzazioni incomplete e servizi inattivi. Nessun cambio del quorum. Restano obbligatori i due ripristini sui file candidati.

## r652 · [RC3 Early](EARLY_RC3.md)

The [r651 lab](https://github.com/desalvo/multi-backup/actions/runs/52891975796/job/163752814403) booted the PVE kernel and stopped at a combined VM and interface check. Check the QEMU identity and commit in both SMBIOS and the command line. Inspect actual kernel links. Reject hardware interfaces, unexpected links and off-loopback addresses or routes before storage operations. Repeat both restores before publication.

Il kernel Proxmox si è avviato. La prova si è fermata prima della creazione dei CT. Verificare separatamente identità della VM, commit e isolamento di rete. Una voce di controllo in sysfs non identifica una scheda di rete. La prova ammette solo loopback e dispositivi virtuali predefiniti inattivi e scollegati, senza indirizzi né rotte esterne. Ripetere i due ripristini sui file candidati prima della firma.

## r651 · [RC3 Early](EARLY_RC3.md)

The [r650 lab](https://github.com/desalvo/multi-backup/actions/runs/52863933348/job/163740894649) stopped while configuring pve-manager 9.3.1 because the slim image filtered its appliance catalog. The Windows installation and tamper checks passed on r650. Nothing was published. Use Debian trixie with the catalog retained and tested, then exercise the networkless VM before reconciliation. Repeat the two CT restores on the actual staged templates. Reject stale, unsigned or partial evidence.

Il laboratorio isola la VM e i container, riserva la seriale alle verifiche e configura il nodo su loopback prima di pmxcfs. Controllare le autorizzazioni dello storage e la disponibilità del registro anche dopo il ripristino. Nessun accesso agli host del titolare. Le prove degli archivi preliminari sono separate dalla firma. La RC2 rimane il riferimento fino alla verifica di entrambi i canali.

## r650 · [RC3 Early](EARLY_RC3.md)

The r649 Early run published the signed RC2 assets. Require a new source-bound run before advancing. RC3 exercises 118 restricted roles with full and incremental recovery of signed modules and lab observations. It separately records 28 provider operations, including local HTTPS emulation. No change to live grants, native plugin dispatch, public trust or production scope.

Controllare digest e provenienza dei file prima delle prove Windows e Proxmox. Separare i test dai segreti di pubblicazione. Rifiutare archivi ambigui, modifiche ai binari, riuso di ricevute, revoche ignorate e sovrascritture. Il laboratorio usa un certificato temporaneo e una VM PVE senza rete. Nessun accesso ai sistemi del cliente. Richiedere i due ripristini CT e tutte le verifiche di firma prima di pubblicare solo su Early.

## r649 · [RC2 Early](EARLY_RC2.md)

The r648 documentation job rejected a stale r647 build identifier. Check the committed development log against the handoff before any Early job. Verify the signed repository again when resuming an interrupted switch.

La verifica dei manuali r648 ha respinto l’identificativo r647. Confrontare il registro di sviluppo del commit con l’Handoff prima della build Early. Ricontrollare le firme quando si riprende una sincronizzazione interrotta.


## r648 · Early RC2

[RC2 Early installation and rollback](EARLY_RC2.md) · Verify signed assets before testing. The 118 lab-only roles still require synthetic data.

[Installazione e ripristino RC2 Early](EARLY_RC2.md) · Verificare le firme prima delle prove. Per i 118 ruoli di laboratorio usare solo dati sintetici.

## r647 · [Paired verification / Verifica congiunta](QUALIFICATION_R647.md)

Use the original eight ZIPs from the two successful workflows on one commit. Check the 180 module hashes and the exact 118 lab-only roles before accepting the technical trial.

Usare gli otto ZIP originali delle due CI riuscite sul medesimo commit. Prima di accettare la prova tecnica verificare le 180 impronte dei moduli e i 118 ruoli riservati al laboratorio.

## r646 · [Versioned recovery / Recupero di due versioni](QUALIFICATION_R646.md)

Require the two-generation lab on the 118 additional roles and the signed receipts on both native architectures. Check the schema 2 scope before using any role. Service limits remain unchanged.

Richiedere la prova di due versioni per i 118 ruoli aggiuntivi e le ricevute firmate su entrambe le architetture native. Consultare lo schema 2 prima di usare un ruolo. Restano i limiti dei servizi.

## r645 · [Mac installer retries / Riavvio degli installer Mac](QUALIFICATION_R645.md)

Retry only isolated Go DNS timeouts. Require the exact vault desktop proof on production RC pushes. Keep packaging retries separate from laboratory receipts.

Riprovare solo in caso di timeout DNS isolato di Go. Nei push RC la CI di produzione richiede la ricevuta desktop esatta del vault. Tenere separati i riavvii degli installer dalle ricevute del laboratorio.

## r644 · [Native Mac module checks / Prove native dei moduli Mac](QUALIFICATION_R644.md)

Verify the Mac module tests on the vault hosts and both receipts before the two workflows start service labs. The Linux lab now follows the six native targets.

Verificare le prove dei moduli sui Mac del vault e le due ricevute prima dei laboratori dei servizi. Il laboratorio Linux segue le sei piattaforme native.

## r643 · [Native installations before service labs / Installazioni prima dei laboratori](QUALIFICATION_R643.md)

The integrated trial installs the ARM DMG on the vault runner. Verify all four installer receipts before service labs. Production DMGs use the same pinned helpers.

La CI integrata installa il DMG ARM sul runner del vault. Verificare le quattro ricevute prima dei laboratori. I DMG di produzione usano gli stessi strumenti con versione e impronta verificate.

## r642 · [Apple Silicon checks / Prove su Apple Silicon](QUALIFICATION_R642.md)

The macOS 26 ARM vault runner also tests the desktop. Each workflow repeats that check separately if it lacks a matching result. Both r641 vault jobs ended before assignment.

Il runner del vault su macOS 26 ARM verifica anche il desktop. Ogni CI ripete la prova separatamente se manca il riscontro del medesimo tentativo. Entrambi i job del vault r641 sono terminati prima dell’assegnazione.

## r641 · [Native checks and retries / Controlli nativi e riavvio](QUALIFICATION_R641.md)

Apple Silicon jobs share one queue. Restart each failed scheduling attempt from its source job and require all mandatory evidence on the same commit.

I job Apple Silicon condividono una coda. Se manca un runner, ripartire dal job sorgente di ogni flusso interessato. Tutte le prove obbligatorie devono riferirsi al medesimo commit.

## r640 · Galera quorum and security scan / Quorum Galera e scansione di sicurezza

The lab checks all 40 records and primary quorum on both survivors before rejoin. The security job detects stalled Git transfers while retaining a full-history checkout.

Il laboratorio verifica tutti i 40 record e il quorum primario su entrambi i nodi superstiti prima del rientro del terzo. La scansione di sicurezza rileva gli stalli di Git e mantiene la cronologia completa.

## r639 · Production software lab / Laboratorio per la qualifica produttiva

The read-only Linux job preserves its signed module results if macOS runners are unavailable. All native platforms remain mandatory for the full build.

Il job Linux in sola lettura conserva i risultati firmati dei moduli se mancano runner macOS. Per la build completa restano obbligatorie tutte le piattaforme native.

[Read the acceptance criteria and limits](QUALIFICATION_R638.md). The branch profile checks signed lifecycle, restored role dispatch and native archive roundtrips for 284 roles on both Linux targets. The service tiers and release checks below remain separate.

[Perimetro e criteri di accettazione](QUALIFICATION_R638.md). La CI del ramo verifica pacchetti firmati, instradamento dei ruoli dopo il recupero e ripristino di dati sintetici per i 284 ruoli su entrambe le architetture Linux. Restano separati i livelli operativi dei servizi e i controlli di rilascio.

## English

The owner selected three AI review sessions separate from the implementation session. Session review_a covers A, review_b covers B and review_c covers C and D. Each checks the mapped sections and exact tracked digest. A decision identifies its scope, inspected files and grounds. Only an explicit APPROVE covers a verified family. WITHHOLD remains pending. Automated test runs issue zero approvals. These records do not represent decisions by AgID or a third party. Protect the development and release branches and verify reviewer provenance separately before publication.

For an offline reader enable protection.networkPolicy.enabled and isolatedReader, provide non-empty gatewayNamespaceLabels and gatewayPodLabels and retain the hardened read-only vault. Only the matching gateway pods in the matching namespace can initiate TCP 8080 traffic. No outbound connection or external identity service is intended. Use an enforcing network plugin and check every other additive policy before use. Verify actual traffic in the intended environment. This profile is unsuitable for replicas and connected backups.

Run the migration checker with --catalog and --qualification-report against a clean commit. Each provider needs a summary for each of dynamic_field_evidence, signed_package_evidence and runtime_routing_evidence under docs/production-evidence as PROVIDER-KIND.json. Include schema 1, the exact identity fields from the manifest except receipt_sha256, distinct tested module digests in modules for x86_64 and aarch64, and positive boolean checks by role from RECEIPTS. The checker requires the same module bytes across the three reports, an explicit production scope, job, attempt, run and source. Bind the raw file digest in the manifest. Commit only sanitized summaries. Verify original jobs and signed artifacts separately. Never issue production records for development keys.

## Italiano

Il titolare ha scelto tre sessioni IA separate da quella di sviluppo. review_a valuta A, review_b valuta B e review_c valuta C e D. Ogni decisione indica perimetro, sezioni, motivazione, file esaminati e impronta. Solo APPROVE verifica una famiglia. WITHHOLD lascia il controllo aperto. Le prove automatiche non rilasciano approvazioni. Le decisioni sono interne al progetto. La provenienza dei giudizi e la protezione dei rami vanno verificate prima di pubblicare.

Per il lettore offline attivare enabled e isolatedReader in protection.networkPolicy e indicare entrambi i selettori del gateway. Mantenere la protezione del deposito in sola lettura. Il profilo ammette il gateway specificato sulla TCP 8080 e blocca le connessioni in uscita, incluso il DNS. Verificare che il plugin di rete applichi le regole e che altre policy non concedano accessi aggiuntivi. Provare i flussi prima dell'uso. Escludere repliche e servizi esterni.

Il rapporto --qualification-report elenca i ruoli e le ricevute mancanti per ogni modulo. Occorrono tre riepiloghi tracciati, relativi a recupero, pacchetto firmato e instradamento. Le impronte devono coincidere sulle due architetture tra le tre prove. Verificare i job originali e le firme separatamente. Conservare nel repository solo i metadati indispensabili. Le chiavi monouso del laboratorio restano escluse dalla qualifica produttiva.

## Recovery regressions / Regressioni di recupero

The NTFS test interrupts a sequence reservation on both sides of replacement. It reopens the counter, verifies retained bytes and staged-file cleanup, then retries without reusing a committed sequence. This models cooperative failure, excluding power loss. A PostgreSQL test checks an HTTP logout on two loopback listeners, one with stale local state, then rotates the private audit file and checks that no cookie or anti-forgery token was stored. Linux module checks inspect the actual shared library for a non-executable stack, non-writable executable segments, RELRO and immediate binding before installation.

Il test NTFS interrompe la prenotazione prima e dopo la sostituzione del contatore. Controlla la copia trattenuta e la pulizia dei file temporanei prima di riprovare. Resta esclusa la perdita di alimentazione. Due repliche HTTP di laboratorio condividono PostgreSQL. La prova verifica la revoca anche con cache obsoleta, la rotazione del registro e l'assenza di cookie e token CSRF. Sulle librerie Linux si verificano protezione dello stack, separazione scrittura ed esecuzione, RELRO e risoluzione immediata dei simboli. I riferimenti storici in testo libero restano esclusi dal conteggio delle ricevute produttive.

## Reading the result / Lettura dell’esito

Run `python3 scripts/ci/check-agid-security.py` from the exact checkout. A review is current only for its tracked source digest. Each WITHHOLD is recorded with its reason and required follow-up. Unresolved decisions block production. Changing a verdict alone or reusing an unrelated report fails validation. The records are internal and integrity checked. They do not authenticate the reviewer outside the project.

Eseguire il validatore sul checkout esatto. Ogni WITHHOLD conserva la motivazione e le condizioni per un nuovo giudizio. Il rapporto distingue fra decisioni ricevute, approvazioni e controlli sospesi. Le decisioni mancanti o superate dalle modifiche al codice impediscono la qualifica produttiva. Per il rilascio verificare anche la provenienza delle decisioni.

The OIDC file test rotates an owner-only value, removes the store and checks redacted refusal. The registry test corrects a server alias after a site grant has been revoked. The Dropbox test changes the first restored copy locally, checks duplicate refusal and restores the original encrypted object in another directory. No external tenant is contacted.

La prova OIDC sostituisce un segreto privato, rimuove il deposito e controlla che l’errore non riveli dati. La prova del registro modifica un alias dopo la revoca fra siti. La prova Dropbox controlla che le modifiche locali persistano dopo un duplicato rifiutato, poi ripristina di nuovo l’originale in una cartella diversa. Nessun accesso a servizi esterni.

## Remaining laboratory coverage at r625 / Prove di laboratorio ancora necessarie alla r625

The four native readbacks leave 118 Preview roles on 35 providers. GitHub and PBS each have just one outstanding role. Keep all Preview roles out of the unsigned technical trial. The role list comes from the compiled catalogue and the 53 proposals. Recalculate using the qualification report after each change.

| Providers / Moduli | Roles / Ruoli | Evidence for reassessment / Evidenza per il riesame |
|---|---:|---|
| azure-files, b2-native, box, dropbox, gcs, google-drive, icloud, kdrive, mega, oci-object, onedrive, pcloud, proton-drive, seafile, sia, storj-native | 64 | Provider-specific version and grant, authenticated readback, duplicate refusal and revocation. Check each promised direction. |
| afs, beegfs, daos, dcache, fc, gpfs, orangefs, xrootd | 32 | Prove backend identity, protected mount or isolated volume, interruption and content recovery. Enforce local-only permissions. |
| ovirt, pbs, proxmox, xen | 9 | Recover a fresh guest or service artifact with the corresponding tools. Check remote identity, storage target and independent content. |
| ad, cmis, gitlab, gworkspace, m365, mssql | 12 | Export natively, consume recovered data with a separate reader and verify content and applicable metadata in an empty destination. |
| github | 1 | Verify restore output in a fresh authorized repository, comparing refs and preserving existing content. |

Restano 118 ruoli Preview su 35 moduli. Per i servizi cloud verificare versione, autorizzazioni, revoca e duplicati. Per i file system provare identità del backend, interruzione e ripristino in isolamento. Per virtualizzazione e applicazioni occorre rileggere i dati con gli strumenti nativi e verificare i metadati applicabili. Per GitHub e PBS resta la sola uscita di ripristino. Ricalcolare il dettaglio per ruolo dal rapporto dopo ogni modifica. Anche un ruolo ammesso alle prove richiede le tre ricevute del proprio modulo prima della qualifica produttiva.

## Replicated service / Servizio replicato

The lab's two API replicas share the TLS-protected PostgreSQL catalogue. Apply deploy/replica-network.yaml in the dedicated application namespace before starting workloads. Only the mb-ci-gateway pods in mb-ci-edge can initiate TCP 8080 to either API. Replicas have no direct connection to each other. They reach the catalogue on TCP 5432 in their own namespace and kube-dns in kube-system on port 53. Catalogue pods cannot initiate connections. Reserve label assignment and namespace administration to trusted operators. Verify every additional policy, DNS topology, node access and port forwarding separately.

The isolated traffic job checks the allowed and forbidden flows before and after applying the policy with labelled test listeners on different workers. A timeout counts only after a working baseline. A failed command or an unavailable listener is insufficient. The application lab separately exercises real login, database access and pod replacement.

Nel laboratorio due repliche condividono il catalogo PostgreSQL protetto da TLS. Solo i pod del gateway indicato nel namespace mb-ci-edge possono iniziare una connessione TCP 8080. Le repliche non comunicano direttamente. Le uscite sono limitate al catalogo nello stesso namespace sulla TCP 5432 e al DNS di sistema sulla porta 53. Il catalogo non avvia connessioni. Riservare agli operatori fidati l’assegnazione delle etichette e l’amministrazione dei namespace. Verificare anche le altre policy, il DNS, gli accessi dai nodi e gli inoltri di porta.

La prova di rete verifica i collegamenti prima e dopo l’applicazione delle regole. Il laboratorio applicativo verifica separatamente il login, il catalogo e la sostituzione del pod. Entrambi usano infrastruttura monouso.
