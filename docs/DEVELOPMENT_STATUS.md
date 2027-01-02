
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

## r664 · MB-17 · [Console IT](MOBILE_CLIENTS_R218_IT.md) · [EN](MOBILE_CLIENTS_R218_EN.md)

r664 adds a separate installable Android preview and owner-approved internal TestFlight export for the iOS and Mac console on ci/xcode-27. The developer signing workflow remains isolated.

La r664 prepara l’APK di prova separato e gli archivi per iPhone, iPad e Mac. Solo il titolare può approvare un invio interno su TestFlight dopo la verifica della CI della console. Nessuna pubblicazione pubblica o modifica all’ambiente Developer ID.

## r662 · MB-16 · Xcode 27 · 2027-01-02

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

The GPFS protocol task uses the required archive and restore prefixes. Disposable AFS and iCloud policies allow isolated installation while all four service writes remain forbidden.

Il test GPFS usa i prefissi obbligatori per archivio e ripristino. Le policy provvisorie AFS e iCloud consentono l’installazione isolata e mantengono vietate le quattro scritture via server.

## r648 · [RC2 packaging / Pacchetti RC2](EARLY_RC2.md)

Staged RC2, restricted to laboratory testing. The documentation gate blocked publication. Preparata la RC2 per il laboratorio. Il controllo dei manuali ha impedito la pubblicazione.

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

## r637 · Historical scanner findings / Riscontri storici

[Three verified Go metadata hashes](QUALIFICATION_R636.md) now have exact historical fingerprints. Recheck all controls and build from one attempt.

[Tre impronte verificate dei metadati Go](QUALIFICATION_R636.md) hanno eccezioni storiche puntuali. Ricontrollare tutti i controlli e ricostruire in un singolo tentativo.

## r636 · Trial evidence / Prove di collaudo

[English and Italian instructions](QUALIFICATION_R636.md) cover the component list, desktop notices, module signing keys and the native ARM test split. Verify each attempt separately.

[Procedura IT e EN](QUALIFICATION_R636.md) per distinta dei componenti, attribuzioni, chiavi dei moduli e prove ARM native. Verificare ogni tentativo separatamente.

## r635 · OIDC

r635 stabilizes the OIDC regression fixture across second boundaries. Authentication and package behavior are unchanged. Recheck all decisions on the current source.

r634 passed all seven independent installer jobs on retry and the Windows–Unix trial. The first integrated attempt lost two hosted Mac jobs. Both Linux matrices agreed on all 180 module hashes. Reconcile subsequent attempts separately. No production authorization.

La r635 corregge un dato di prova OIDC dipendente dall’orologio. Restano invariati autenticazione e pacchetti. La r634 ha superato la verifica separata dei programmi di installazione, il collaudo Windows–Unix e il confronto di 180 impronte dei moduli. Tenere separati i tentativi integrati e controllare i nuovi pareri.

[Evidence / Evidenze](QUALIFICATION_R635.md)

## r634 · Windows portable test / Prova portabile Windows

r634 selects one installed Git for Windows launcher for the isolated ZIP test. Retain the three A-03 specialist reports and reassess the exact source. No field change or distribution.

The r633 Windows runner passed installed recovery and the 14-file inventory, then tried three Git paths as a single command. Repeat standalone recovery and all integrated checks on one attempt. Reconcile all seven packages and the remaining A-05 evidence.

La r633 ha superato il recupero installato e la verifica dei 14 file. PowerShell ha restituito tre percorsi Git come un solo comando. La r634 usa esclusivamente il programma in Git\cmd sotto Program Files e ne verifica la presenza prima della prova portabile. Ripetere il collaudo completo su un unico tentativo.

[Windows r633](https://github.com/desalvo/multi-backup/actions/runs/52266627211/job/161633865915) · [Review index / Indice delle revisioni](https://github.com/desalvo/multi-backup/actions/runs/52266626417)

## r633 · Internal security review / Revisione interna della sicurezza

r633 records three internal AI specialist assessments for A-03, pins Windows helpers, tests the portable copy, verifies package notices and queues scarce Apple ARM runners. Use the exact-source review matrix for decisions. No release or field action authorized.

r632 attempt 6 passed 98 jobs. No Apple ARM runner was assigned to the vault job. The trial gate failed. A separate vault job passed on the same SHA. Production stopped on A-03 and A-05. Repeat all checks on r633 and keep all attempts separate.

La r633 registra le tre valutazioni specialistiche IA per A-03, controlla i programmi Windows prima dell’avvio, prova lo ZIP portabile e verifica le note dei pacchetti. Il tentativo 6 della r632 non ha ottenuto un runner ARM per il vault. La riprova indipendente non sostituisce il collaudo integrato. Consultare le decisioni associate alla sorgente attuale. Nessun rilascio o intervento sul campo.

[Evidence / Evidenze](QUALIFICATION_R633.md) · [Decisions / Decisioni](AGID_SECURITY_CONTROLS.json)

## r632 · Pinned Windows Git LFS / Git LFS verificato su Windows

r632 validates the official Windows Git LFS 3.8.1 archive before extraction, binds the asset identity to the trial inventory and checks the executable at staging and installation. The r631 permission, inventory, GitHub and PVE/PBS checks remain mandatory.

r631 Windows job 161215057022 stopped on a missing Git installation path. Job 161214871706 passed the public GitHub read and disconnected restore. Repeat the entire trial on this commit. Laboratory scope is 166/284 roles, 118 Preview, 0/90 production modules and 270 missing receipts. Internal A-03 and A-05 require further evidence.

Il runner Windows della r631 non aveva il percorso atteso. La r632 usa lo ZIP ufficiale di Git LFS con dimensione e impronta bloccate. Rifiuta un archivio diverso, programmi multipli e modifiche dell’identità della release. Restano necessari Git e il runtime Visual C++ x64. Ripetere tutti i collaudi sullo stesso commit. Nessuna autorizzazione alla pubblicazione.

## r631 · Recovered permissions and runtime inventories / Permessi ripristinati e inventari

r631 checks permissions and revocation after encrypted recovery of all 90 module packages, reconciles platform and runtime inventories and updates GitHub and PVE/PBS trials. Production evidence is validated per module and role. No field actions or distribution signatures are authorized.

r630 trial 52069009001 passed 27/27 groups on attempt 1. All 180 Linux module hashes matched in two builds. Production job 161021699787 confirmed 16/18 internal approvals with A-03 and A-05 withheld. The lab admits 166/284 roles. 118 remain Preview and all 270 operational receipts are outstanding. Verify the new trial ledger, reviews and CI against the current branch head.

La r631 controlla dopo il ripristino ciascun ruolo dei 90 moduli, il rifiuto delle autorizzazioni revocate e degli archivi troncati. Riconcilia i sette pacchetti e il runtime OCI, include Git LFS per Windows e aggiorna le prove isolate GitHub e Proxmox/PBS. Le prove operative richiedono ambienti e autorizzazioni dedicate. Nessuna promozione o pubblicazione.

## r630 · Native installer checks and trial receipts / Installer nativi e ricevute

r630 targets macOS 13, removes the Homebrew xz build dependency from the Rust app and checks all seven native executables. Offline verification now checks the 21 recovery routes and script identities. The lab admits 166 of 284 roles. 118 remain Preview and none of the 90 modules is production-qualified.

r629 trial 52049788685 passed 27/27 groups on attempt 1. All 180 module hashes matched in two builds. Production job 160947654791 confirmed clean inputs, 16/18 internal approvals and withheld A-03 and A-05. All 270 production receipts remain outstanding. Check the new exact-source trial and native macOS results before using r630.

La r629 supera i controlli previsti ma i DMG dipendono da Homebrew e il componente biometrico richiede un sistema più recente di quello dichiarato. La r630 verifica i binari sul DMG e dopo la copia. Il controllo offline distingue il percorso locale SQLite dai 20 percorsi amministrativi. Nessuna promozione dei ruoli Preview o autorizzazione alla pubblicazione.

## r629 · Preserve reviewed sources / Conservazione dei sorgenti esaminati

r629 locks all production Cargo builds and tests. CI rejects tracked changes before evidence checks. Three internal AI reviewers cover 18 controls. 166/284 roles admitted within scope, 118 Preview, 0/90 production-qualified.

r628 trial 52044417078 attempt 1 passed 27/27 groups with seven verified assets and 16/16 age combinations. Production job 160933453625 changed Cargo.lock ordering and invalidated all reviews. Verify r629 on the exact CI run. A-03, A-05 and 270 operational receipts remain open.

La RC tecnica r628 ha superato le verifiche di ripristino. Il riordino del lockfile durante i test cambiava il digest dei sorgenti a parità di dipendenze. La r629 vincola le build e i test al lockfile esaminato e verifica il checkout prima delle decisioni IA. Restano necessari i riscontri operativi.

## r628 · Hybrid recovery on Debian / Recupero ibrido su Debian

r628 ships the upstream-verified age 1.4.0 helper in disposable Debian 12 and 13 images and tests classic and hybrid recovery. Review all 18 internal AI decisions for this source. 166 of 284 roles admitted within scope, 118 Preview, 0 of 90 production-qualified modules.

r627 revalidated all 156 expansion roles, passed 497 Python cases and 322 core tests. Its LXC readers failed two of 16 age combinations. Do not use those images with hybrid keys. Check r628 full CI and the exact trial receipts before using new images. A trial never authorizes release.

Le immagini r627 di Debian 12 e 13 non leggono le chiavi ibride. La r628 conserva gli strumenti Debian e usa una copia privata verificata di age per Multi Backup. Il laboratorio prova la lettura del formato classico, il ripristino ibrido e il rifiuto senza ricevuta. Nessun intervento sui sistemi esistenti.

## r627 · AI review and repeatable builds / Revisione IA e build verificabili

r627 refreshes the 18 internal AI control decisions for the updated source. The trial admits 166 of 284 roles within scope. The other 118 stay in Preview. None of the 90 modules has the complete production evidence. Read the current control matrix and individual reasons before any release decision.

r626 passed the isolated traffic test with five working paths and seven denials. r627 pins 40 action references and adds the verified r624 run to evidence reconciliation. Check the exact full CI run and receipt hashes separately. No production authorization or external attestation.

La prova r626 ha verificato il traffico di entrambe le repliche prima e dopo la regola di rete. La r627 vincola le azioni di build a revisioni precise e riesamina i controlli sul nuovo sorgente. Verificare sempre gli esiti IA, il risultato della CI e le prove specifiche per ciascun ruolo.

## r626 · Network isolation for replicas / Isolamento delle repliche

r626 adds a two-replica ingress and egress policy with an isolated gateway, catalogue and system DNS. Verify seven denied paths against the working baseline on disposable workers. The real application lab now applies the same policy.

r625 recorded all 18 internal AI decisions, with 15 approved within scope and A-03, A-05 and C-02 withheld. These decisions are historical on a changed source. Reassess after the traffic lab. Production remains blocked.

Le repliche possono raggiungere soltanto il catalogo e il DNS. La prova verifica anche il rifiuto fra repliche e da un namespace con etichette identiche. Il riesame r625 resta storico dopo una modifica del sorgente.

## r625 · Verified readback and AI review / Rilettura verificata e revisione IA

r625 moves eight Linux administrator roles to scoped readiness after four verified native exports and readbacks on r624. The unsigned lab policy covers 166 roles and excludes 118 Preview roles. All 90 independent modules remain candidates. Use the exact-source AI decisions for internal security review.

Native recovery run 52040080085 exercised Cassandra, InfluxDB, OpenSearch and Gitea. On r623, Windows interruption, cross-replica logout and 180 Linux packages passed with disposable keys. Local AgID regressions covered 195 tests. Verify the integrated and production runs on this commit before relying on any new candidate. Production requires all control decisions and 270 operational receipts, including authorized package signatures. No publication or deployment.

Il ciclo aggiunge otto ruoli di laboratorio, limitati a operazioni amministrative Linux x86_64 su archivi quiescenti. Le tre sessioni IA valutano separatamente i 18 controlli. Le motivazioni e le prove mancanti sono in docs/agid-evidence. Consultare lo stato effettivo con il validatore e controllare i job sullo stesso commit. La RC storica r618 mantiene la propria politica. Nessuna autorizzazione di rilascio.

## r624 · Security responsibilities and CI coverage / Responsabilità e copertura CI

r624 records the internal AI review process, lifecycle responsibilities, threat owners and incident response. Pin all common workflow triggers and independently check preserved data after a refused recovery.

r623 passed all four native readbacks, both Windows and Linux jobs, and the HTTP logout exercise across two application states with one PostgreSQL database. The native harness changed to verify preserved ciphertext after denial. Repeat before changing the trial scope.

La r623 ha superato i quattro laboratori, la prova NTFS e la revoca della sessione con cache obsoleta. La r624 esplicita nella CI le dipendenze condivise e ripete la rilettura dopo il rifiuto di un duplicato. Nessuna promozione prima del nuovo riscontro.

## r623 · Revocation and interruptions / Revoca e interruzioni

r623 adds a cross-replica HTTP session revocation and audit rotation test, controlled NTFS interruption checks and shared-library build protection checks. Count only structured evidence in the production receipt inventory. Recreate missing refs directories for Gitea dumps with packed Git references.

r622 hosted AgID checks and the PostgreSQL 16 quorum, stopped replay and replacement lab passed. Source-matched promotion awaits all native readback results. The unsigned r618 historical trial is unchanged.

Il job PostgreSQL 16 ha superato le prove di quorum e sostituzione. Per Gitea è stato riprodotto localmente il caso delle referenze Git compattate. Verificare nuovamente tutti i percorsi nativi e i controlli Windows e Linux. Nessuna promozione produttiva.

## r622 · Review decisions and recovery / Giudizi e ripristino

r622 binds separate internal AI reviews to the exact source, annex, scope and evidence. The migration checker verifies committed receipts, role checks and module digests. A Helm profile isolates offline readers. The HA job exercises PostgreSQL replay and replacement.

The r621 hosted InfluxDB and OpenSearch jobs passed. Cassandra exited during startup and Gitea lacked a temporary directory. Repeat all four on the corrected harness. No change to production status.

La revisione IA è interna. Il profilo Helm è facoltativo e verificato sul rendering. La CI ripete le prove con Cassandra su loopback e una directory temporanea dedicata a Gitea. Verificare separatamente tutte le ricevute prima della promozione.

## r621 · Native readback / Rilettura nativa

r621 exercises Cassandra, InfluxDB, OpenSearch and Gitea with disposable, network-isolated fixtures, pinned images and a fresh destination. The scoped test checks recovered data after signed CLI and administrator routes. Gitea covers Git history, excluding SQL replay.

r620 documentation and security checks passed. Await hosted native export, invalid input, digest, key, overwrite and isolated readback results. No promotion or production signatures. The verified trial remains r618.

La CI crea dati sintetici e distrugge la sorgente di laboratorio prima del ripristino. Rilegge il dato recuperato e conserva solo impronte e metadati di prova. Per Gitea controlla il repository Git senza eseguire SQL o hook. Nessuna credenziale esterna. Restano da verificare otto ruoli Preview.

## r620 · PDF build identity / Revisione sui PDF

r620 corrects the build revision on manuals and brochures. The unsigned 0.1.0 technical RC remains the verified r618 ZIP (9f7906dd4161). Use the r619 offline verifier or later with the matching role policy. All 126 Preview roles remain excluded.

The r618 integrated run 51959589852 attempt 2 passed 27/27 software families, package lifecycle and RAM checks. Seven package hashes matched. Separate production run 51959589823 attempt 3 ended when GitHub cancelled the unassigned macOS ARM64 module job. Its production gate did not execute. The r619 hosted policy, AgID evidence and documentation jobs passed. Both manifests and all eight r619 PDF covers carried an outdated r612 label. Use regenerated r620 PDFs after checking the new run. The r619 plan passed 170 local tests. All 18 formal approvals and 284 production role qualifications remain outstanding.

La RC tecnica resta lo ZIP non firmato della r618. Il generatore leggeva la prima intestazione del registro e indicava erroneamente r612 nei PDF della r619. La r620 seleziona la revisione numerica più recente. Una prova la confronta con il registro di consegna dello stesso commit. Controllare le copertine dei sei manuali e delle due brochure aggiornate. La pipeline di produzione separata non ha ricevuto il runner macOS ARM64 e il controllo finale non è partito. Le prove con dati sintetici restano limitate a 158 ruoli.

[Verified trial / Prova verificata](https://github.com/desalvo/multi-backup/actions/runs/51959589852/attempts/2) · [r619 documentation / Documenti r619](https://github.com/desalvo/multi-backup/actions/runs/52012406354)

## r619 · Trial verification / Verifica della RC tecnica

The unsigned 0.1.0 technical RC is verified on r618 (9f7906dd4161). r619 adds offline ZIP verification, recovery module hash matching and 72 automated checks covering 170 tests. The installer sources and production requirements are unchanged. Keep 126 Preview roles excluded.

Integrated run 51959589852 attempt 2 passed all 27 mandatory software families, lifecycle and RAM checks. All seven package digests matched. The r618 control receipt covers 132 tests. The 170-test plan and 485 Python tests were run locally for r619. Production remains blocked by 18 pending independent approvals and zero production-qualified roles. Do not sign, publish or deploy.

RC tecnica 0.1.0 non firmata verificata sul commit r618. Il secondo tentativo ha superato le 27 famiglie obbligatorie e le prove aggiuntive. Confermate le impronte di tutti i sette pacchetti e dei 21 moduli di recupero. Su 284 ruoli, 158 rientrano nella prova limitata e 126 Preview restano esclusi. La r619 aggiorna gli strumenti di verifica senza ricostruire gli installer. Restano aperte le 18 approvazioni formali e la qualifica produttiva.

[GitHub Actions](https://github.com/desalvo/multi-backup/actions/runs/51959589852/attempts/2) · [Evidence / Prove](https://github.com/desalvo/multi-backup/blob/feature/r423-independent-virtual-storage/docs/RC_VERIFICATION_R619.md)

[Original ZIP / ZIP originale](https://github.com/desalvo/multi-backup/actions/runs/51959589852/artifacts/17937395043) · SHA-256 `f6512b11b90e45a0b530679a1772cab9aac621f475a54eca35a6805cad50e7ea`

## r618 — Technical RC / RC tecnica

r618 isolates intermediate artifacts by Actions attempt. The technical assembler accepts exactly four current native receipts and four current evidence groups. Source, run and attempt matching remain mandatory. No change to production checks or role qualification.

r617 established that generic artifact names can select stale data after retries. The fourth attempt correctly rejected a previous x86-64 shard even though the current twelve existed. Other attempts encountered unassigned macOS runners and an upload timeout. Rebuild all evidence on r618. No r617 bundle was accepted.

Il prefisso di tentativo ora separa i risultati dei singoli gruppi Linux, le ricevute applicative, il guest PostgreSQL, i pacchetti, il catalogo e i template LXC. Le directory incomplete, inattese o miste impediscono l’assemblaggio. Confermare il successo della verifica integrata e le impronte del pacchetto sul commit corrente.

## r617 — Technical RC / RC tecnica

r617 staggers macOS work and adds a single retry entry point to regenerate every receipt at the same SHA and attempt after runner cancellation. No software check is optional. Only an integrated successful run with all seven assets qualifies the unsigned technical bundle for isolated testing.

r616 passed native Windows to Linux PG16, 21 recoveries, AgID automation and both Linux architectures for all 90 packages. The integrated ARM64 installer was cancelled before runner assignment. Separate native acceptance passed but cannot substitute for that receipt. The three technical reviews on r616 issued no formal approvals. Review and verify the r617 run before using any bundle.

La r616 ha superato 472 test Python e la riconciliazione dei 156 ruoli di espansione. Il pacchetto integrato richiede anche il DMG ARM64 dello stesso ciclo. Se un runner è indisponibile, ripetere il job iniziale e le dipendenze. Restano esclusi i 126 ruoli Preview. Firma, pubblicazione e uso produttivo non sono autorizzati.

## r616 — Technical RC / RC tecnica

r616 implements the owner-approved unsigned technical trial with explicit per-role limits and no production privileges. It reconciles the 53 source-bound expansion records after archive hardening. The 90 Linux candidates have 158 bounded and 126 excluded Preview roles. No production promotion.

r615 passed Ceph RGW and CephFS acceptance. All 156 expansion roles now have current source references, including Preview evidence. r613 native Windows and Linux PostgreSQL 16 both passed 34 cases. Local tests include 15 live PG cases, the native GUI, all 90 module suites, separate SAN recovery, Rust core and server regressions. The exact candidate requires a successful Integrated candidate verification (no publication) run, its seven installable or portable assets and TECHNICAL-SCOPE.json. Verify run status before use. Formal AgID approvals and production gates remain pending.

RC tecnica non firmata solo per prove isolate. I controlli ora verificano anche i pacchetti su entrambe le architetture Linux, le ricevute dello stesso tentativo, 21 prove dedicate e i riferimenti AgID. Il client desktop accetta lo stato aggregato e i server precedenti. Il filtro dei ruoli Preview delimita la qualifica. Restano obbligatori i controlli di autorizzazione. Il riesame tecnico AI non conferisce approvazioni formali.

## r615 — Technical RC / RC tecnica

r615 waits for Rook to create the RGW pod within the existing readiness deadline. The r614 module matrix passed all 14 jobs across six targets. Reconcile all source-bound records before trial assembly.

r614 reached the three-OSD Ceph quorum while the RGW pod was still absent. The r615 regression covers delayed creation, absent pods, API errors and failed readiness. All storage and restore checks remain mandatory.

L'attesa del gateway usa lo stesso limite di 900 secondi per creazione e disponibilità. La matrice dei moduli ha superato i 14 job. Ripetere le verifiche di storage e riconciliare le evidenze prima della RC tecnica.

## r614 — Technical RC / RC tecnica

r614 fixes cluster login saturation, private audit descriptor handling and aggregate REST monitoring with compatible desktop readback. The 53 expansion records require new evidence for the changed server. GitHub cancelled the previous macOS ARM64 module job before assigning a runner. Repeat the six-target matrix with macOS 26 ARM64 and the same Intel, Linux and Windows architectures.

r613 passed Windows native NTFS and Linux PG16 acceptance with 34 cases each. Its documentation and module verification did not pass. Local r614 tests passed 67 server unit cases, 15 PostgreSQL acceptance cases with concurrent admission, and 27 desktop cases. Technical trial assembly and AgID automation follow after requalification. No production authorization.

Il limite delle 100 sessioni è condiviso tramite PostgreSQL, le sessioni scadute vengono eliminate e i log Unix devono essere privati. Il desktop legge entrambi gli schemi REST. Verificare nuovamente tutti i moduli di espansione. Nessun avanzamento di stato sulla base di esecuzioni parziali.

## r613 — Technical RC / RC tecnica

r613 hardens encrypted archive extraction and starts the 53-provider requalification after a shared source change. Native Windows tests now cover an additional ACL trustee and a second NTFS name before signing.

r612 native Windows, automated control checks and CephFS passed. Current Unix loopback PostgreSQL 16 passed 34 cases locally. Treat previous expansion evidence as stale until fresh successful job receipts are reconciled. The owner accepts a separate unsigned technical RC excluding Preview roles. No production approval.

Il ripristino rifiuta i flussi NTFS nei sottopercorsi, evita di sostituire directory comparse durante l’estrazione e omette i dettagli diagnostici di age. Su filesystem privi di pubblicazione esclusiva il recupero si interrompe. I due casi Windows aggiuntivi devono rifiutare il confronto senza firmare. Riconvalidare le 53 schede prima della RC tecnica.

## r612 — Unsigned candidate / Candidata non firmata

r612 uses a disposable Python environment for isolated XML validation and verifies both pinned age helpers in the Tentacle pod without relying on EPEL metadata.

La r611 ha superato 32 scenari Windows, 34 Unix, 21 prove di recupero e 180 reinstallazioni cifrate. La r612 corregge l’ambiente isolato di Python e verifica i binari age prima dell’uso nel pod CephFS. Restano da verificare gli esiti sul nuovo commit.

[EN / IT](RC_EVIDENCE_R608.md)

## r611 — Unsigned candidate / Candidata non firmata

r611 binds 18 AgID control families to executable checks, adds package recovery and native suites for all 90 modules, and requires Windows/Linux and 21 bounded service or artifact labs in the combined software gate.

La r611 automatizza prove sulle 18 famiglie AgID e sui 90 moduli. Integra il laboratorio Windows e 21 prove aggiuntive di acquisizione e ripristino. La r610 ha superato 32 casi Windows verso Linux con 19 confronti.

[EN / IT](RC_EVIDENCE_R608.md)

## r610 — Unsigned candidate / Candidata non firmata

r610 sets and verifies private Windows fixture ownership and requires signed sequence advancement on every remote comparison.

La r610 imposta e verifica il proprietario dei soli file del laboratorio Windows e controlla ogni avanzamento del contatore firmato.

[EN / IT](RC_EVIDENCE_R608.md)

## r609 — Unsigned candidate / Candidata non firmata

r609 validates the guest runuser dependency and locates it in the restricted system path before starting unprivileged PostgreSQL.

La r609 controlla runuser nella fase di costruzione e lo rende disponibile al lancio di PostgreSQL senza privilegi.

[EN / IT](RC_EVIDENCE_R608.md)

## r608 — Unsigned candidate / Candidata non firmata

r608 adds an isolated native Windows client and Linux PostgreSQL 16 acceptance matrix with 32 HTTPS cases.

La r608 introduce 32 prove HTTPS tra il client Windows nativo e il server Linux con PostgreSQL 16, credenziali effimere e riscontro indipendente dei dati.

[EN / IT](RC_EVIDENCE_R608.md)

## r607 — Unsigned candidate / Candidata non firmata

r607 verifies the size of locked release libraries before signing for the GitHub and Kubernetes labs. The broker still caps every module at 16 MiB.

La r607 verifica la dimensione delle librerie release prima della firma nei laboratori GitHub e Kubernetes. Il limite del broker resta di 16 MiB.

[EN / IT](RC_CYCLE_R604.md)

## r606 — Unsigned candidate / Candidata non firmata

r606 runs scoped Kubernetes recovery through the signed module with named readback, provisions the required signed S3 and WORM libraries before CephFS and MinIO and checks the Windows portable companion beside the four installer receipts.

La r606 verifica il recupero dei Service Kubernetes con modulo firmato e rilettura nominativa, prepara S3 e WORM per CephFS e MinIO e controlla lo ZIP Windows insieme alle ricevute dei quattro installer.

[EN / IT](RC_CYCLE_R604.md)

## r605 — Unsigned candidate / Candidata non firmata

r605 binds Proxmox witnesses through psql, aligns desktop OpenAFS expectations and exercises signed, public-only GitHub mirrors with identity and visibility checks, anonymous Git/LFS and encrypted offline recovery.

La r605 parametrizza le query Proxmox, allinea i test OpenAFS sul desktop e collauda i mirror GitHub pubblici firmati con controllo di identità e visibilità, Git e LFS anonimi e recupero locale cifrato.

[EN / IT](RC_CYCLE_R604.md)

## r604 — Unsigned candidate / Candidata non firmata

r604 restores the unsigned integrated gate on the authorized development branch, verifies installer receipts separately, requires signed POSIX and AFS checks and exercises interruption of retained uploads. Stale AFS readiness is withdrawn.

La r604 riattiva il controllo integrato sul ramo autorizzato, verifica le ricevute degli installer e le interruzioni durante il recupero. POSIX e AFS richiedono le prove dei moduli firmati. OpenAFS torna in anteprima in attesa di nuove evidenze.

[EN / IT](RC_CYCLE_R604.md)

## r603 — Cluster acceptance / Verifiche cluster

r603 records five successful hosted cluster jobs on r602, including byte-exact recovery after restricted pod replacement. No application change or release action.

Tutti e cinque i job cluster della r602 sono superati. Il contenuto recuperato dopo la sostituzione del pod coincide con l’originale. Le prove su VM e su host indipendenti richiedono un laboratorio e autorizzazioni separate.

[EN / IT](CLUSTER_ACCEPTANCE_R599.md)

## r602 — Cluster acceptance / Verifiche cluster

r602 verifies randomized per-pod credential paths and full plaintext recovery from the replacement pod after comparing encrypted PVC files. Build the matching native CLI with the server.

La r602 verifica la directory privata casuale di ciascun pod e il contenuto ripristinato dal volume persistente del pod sostitutivo. Il confronto locale ha confermato il ripristino esatto del file.

[EN / IT](CLUSTER_ACCEPTANCE_R599.md)

## r601 — Cluster acceptance / Verifiche cluster

r601 adds a local Proxmox guest observer with read-only preflight, manual UI or separately confirmed API operation and two replicated witnesses. Offline journal tests resolve the temporary parent on macOS and still reject aliased store paths.

La r601 aggiunge il controllo Proxmox in sola lettura e una prova facoltativa con due scritture, gestibile dalla console o tramite API previa conferma. La correzione macOS riguarda solo i test. L’archivio continua a rifiutare i percorsi indiretti. Nessuno spegnimento eseguito.

[EN / IT](PROXMOX_VM_LAB.md)

## r600 — Cluster acceptance / Verifiche cluster

r600 supplies the missing public age key in the build stage and adds encrypted Patroni and signed Kubernetes restore to isolated acceptance.

La r600 include nella build la chiave pubblica di age mancante e aggiunge le verifiche di ripristino per Patroni e Kubernetes.

[EN / IT](CLUSTER_ACCEPTANCE_R599.md)

## r599 — Cluster acceptance / Verifiche cluster

r599 requires overlapping voter observations and checks configured synchrony, distinct TLS senders and WAL replay. Disposable jobs exercise replica loss, stalled replay, rolling cohorts, Patroni faults and Kubernetes recovery.

La r599 verifica la finestra comune di stabilità, il quorum configurato, le repliche TLS distinte e il replay del WAL. Le nuove prove coprono guasti alle repliche, aggiornamenti, Patroni e ripristino su Kubernetes.

[EN / IT](CLUSTER_ACCEPTANCE_R599.md)

## r598 — Windows agent recovery / Recupero agente Windows

r598 adds signed Windows client reconciliation on private NTFS, validates sequence replacement and checks the real CLI against a disposable HTTPS peer. The server still requires Unix. The Apple Silicon portability and no-upload installer jobs now use macOS 26.

La r598 aggiunge il confronto firmato dal client Windows su NTFS privato. Verifica proprietario, permessi, credenziali, blocchi e avanzamento del contatore. Il server resta Unix. La prova HTTPS locale rifiuta una risposta precedente e accetta quella esatta senza eliminare il file. Le verifiche Apple Silicon di portabilità e installazione senza pubblicazione passano a macOS 26.

## r597 — Offline comparison and RC status

r597 creates disposable Windows ACLs with .NET and checks the owner, inheritance protection and expected principals before testing offline comparison. The production reader is unchanged.

Il test Windows verifica proprietario, protezione delle ACL e utenti autorizzati prima di chiamare il lettore. Il programma non modifica i permessi. La prova Linux su 96 MiB cifrati ha conservato entrambe le copie in caso di interruzione, sostituzione del file o ampliamento dei permessi.

## r596 — Offline comparison and RC status

r596 adds compare-retained for offline byte comparison of a retained agent ciphertext and a separate export. Unix and fixed local NTFS use private file checks. Both copies stay in place. Windows online reconciliation remains disabled.

Il comando compare-retained verifica due file cifrati locali senza configurazione, credenziali o rete. Mantiene entrambe le copie. Su Windows richiede NTFS locale e permessi riservati al proprietario. Verificare sempre il ripristino autenticato separatamente. La riconciliazione online Windows resta disabilitata.

## r595 — Native portability and agent recovery

r595 provisions the installer-pinned Go 1.27.4 toolchain for both native macOS portability jobs and checks version and target before building the two age commands. A regression test requires setup before use. No product or release scope change.

La r595 predispone Go 1.27.4 su entrambi i runner macOS. La r594 aveva richiesto Go senza installarlo e il job Intel si è fermato prima della compilazione. Il test di regressione controlla ordine, versione e uso della toolchain locale. Le prove degli installer e le regole di rilascio rimangono invariate.

## r594 — Native portability and agent recovery

r594 builds only age and age-keygen v1.4.0 for the two macOS portability jobs. It checks the native CPU, command paths and Go module records before exposing the binaries. The six-runner matrix and separate installer verification remain in place.

La r593 ha superato i 34 casi PostgreSQL e HTTPS, compresi i cinque rifiuti con conservazione di entrambe le copie. Lettura locale cifrata da 256 MiB a 1 MiB/s completata in 256,626 secondi con impronta verificata. La r594 compila soltanto i due comandi age per le prove macOS e controlla architettura e versione. Restano sei piattaforme e verifiche separate per gli installer. Il confronto su Windows rimane disabilitato.

## r593 — Agent recovery and RC status

r593 binds each Unix recovery comparison to an open private directory and file. Both peers recheck identity and access during long reads. Five new PG16 and HTTPS cases cover unsafe locations without deleting either copy. No release or provider scope change.

Il confronto Unix mantiene aperti directory e file e ne ricontrolla identità e permessi durante la lettura. Cinque nuovi casi verificano i rifiuti lato agente e server. Entrambe le copie vanno conservate. Su Windows la funzione resta disabilitata fino alla verifica nativa delle autorizzazioni. Nessun cambiamento alle qualifiche dei provider o ai criteri di rilascio.

## r592 — Provider checks and RC status

r592 restores 24 scoped Linux x86_64 roles and 18 Preview roles across 18 providers with fresh r591 evidence. All 156 expansion roles now have current evidence within their existing scope, 66 scoped and 90 Preview. The reconciliation tool produces matching inventories with SHA-256 digests.

Ripristinati 24 ruoli limitati a Linux x86_64 e 18 in anteprima su 18 provider. Le prove coprono i 156 ruoli di espansione nei limiti dichiarati, 66 a perimetro ristretto e 90 in anteprima. Verificati 180 cicli di aggiornamento e ritorno alla versione precedente con chiavi temporanee. Il rapporto associa i due inventari allo stesso commit con impronte SHA-256. Restano aperte le revisioni indipendenti e la qualifica di produzione.

## r591 — Provider checks and RC status

r591 fixes all six remaining multiple imports and runs the same Ruff checks in lightweight CI. The 42 affected roles revert to candidate pending fresh evidence. Expansion totals are 42 scoped, 72 preview and 42 candidate roles. No provider was removed.

Risolti i sei errori Ruff residui. La CI veloce controlla tutti i file Python. In attesa delle nuove prove, 42 ruoli di 18 provider tornano candidati. Le funzioni e i permessi restano invariati. Nessun rilascio autorizzato.

## r590 — Security review and CI prerequisites

- Issue #58 closed after the r589 security review. One temporary development-only acceptance expires on 6 January 2027 at 00 UTC. Production requires remediation. The independent reviews, provider evidence and native release checks remain mandatory.
- La segnalazione #58 è chiusa. La deroga temporanea riguarda solo la candidata di sviluppo. La matrice di test Python 3.11–3.13 installa i moduli necessari alla verifica dei PDF e dei rapporti di sicurezza. Restano sei errori di importazione multipla in file legati alle prove dei provider.

## r535 — native Linux desktop local cloud mount controls

- r534 actual Debian13 AMD64/Rocky10 x86_64 package jobs both PASS, final lifecycle/docs PASS; corrected FUSE lab still running. r535 Linux Plugin page supports independently pinned manifest review, packaged MBR2 frontend/host and executable digest inventory, explicit confirmation after vault unlock, background fixed coordinator launch and graceful stop on lock/close/parent death, actual mount state/final receipt counters. No arbitrary shell, new provider bridge or web/scheduler grant. Desktop unit tests and bilingual workflow added; exact GUI/actual lazy FUSE/live accounts pending. 90/90 static-free; 284/284 candidates (280 scheduler routes), 0/90 production-qualified. See docs/CLOUD_DESKTOP_R535.md.

## r534 — Linux native cloud view packaging and mandatory FUSE gate

- r533 focused Rust, lifecycle, docs PASS; real FUSE lab cancelled. r534 common locked release staging for coordinator, plugin host and hardened libfuse3 frontend with MBR2 probes and checksums; native Linux desktop DEB/RPM/Ubuntu portable build integration, runtime deps and extracted/installed checks, candidate package revisions preview534. Shared RPM script and representative actual Debian13/Rocky10 feature CI. Reusable exact-source real RAM/FUSE lab now required by single Production Gate, using extracted disposable DEB payload. First lab failed package control-directory mode after passing initial RAM/coordinator tests; fixed and retest pending. No installer-wide live provider certification, GUI, web or RC publication. 90/90 static-free; 284/284 candidates (280 scheduler routes), 0/90 production-qualified. See docs/CLOUD_LINUX_PACKAGES_R534.md.

## r533 — independent reference-derived segment manifests

- r532 focused Rust and final lifecycle PASS; actual FUSE lab and final docs cancelled by newer source. r533 stops cancelling running dedicated FUSE labs (pending runs may still be superseded). New pin-tree offline command derives complete segment maps from exact independently whole-hash-pinned private reference files and a catalog-reviewed tree skeleton. Bounded streaming 64 KiB, stable file identity/metadata/size, exact whole hash and per-segment hashes, no remote access or auto-mount. Existing tree bounds unchanged. Unit and non-root no-swap integration tests added. Exact r533 CI, lazy FUSE and real provider acceptance pending. 90/90 static-free; 284/284 candidates (280 scheduler routes), 0/90 production-qualified. See docs/CLOUD_REFERENCE_PINS_R533.md.

## r532 — signed metadata discovery and reviewed lazy tree preparation

- r531 Rust, lifecycle, docs PASS; real lazy FUSE lab cancelled. r532 adds signed digest-pinned metadata discovery across <=32 explicitly provisioned linked folders, exact profile/config and snapshot pagination pins, reconstructed snapshot digest and aggregate metadata bounds. Separate prepare-tree command reviews independently pinned catalog against exact provider/account/drive/module/parent/object/version/length and independent complete segment maps. No automatically derived content hashes or mount authority, no unapproved descendant provisioning or atomic multi-folder snapshot. Added synthetic non-root pagination/child test and mismatch denial. Exact r532 CI, lazy FUSE and live account qualification pending. 90/90 static-free; 284/284 candidates (280 scheduler routes), 0/90 production-qualified. See docs/CLOUD_DISCOVERY_R532.md.

## r531 — manifest-authorized nested lazy cloud tree

- r530 Rust, lifecycle, docs PASS; lazy lab cancelled, not qualified. r531 adds optional lazy-tree up to 32 files with nested declared paths, independent signed scopes and separate per-object cache/LRU, aggregate <=512 MiB/4096 cache files and <=4096 segment pins. MBR2 indexed FUSE read frames, no provider bridge, single-object compatibility via rebuilt/repinned helper. Actual nested kernel synthetic-dispatch acceptance and path/conflict/cache alias denial tests added. Exact CI, real provider accounts, dynamic remote directory discovery, installer and GUI integration pending. 90/90 static-free; 284/284 candidates (280 scheduler routes), 0/90 production-qualified. See docs/CLOUD_LAZY_TREE_R531.md.

## r530 — native kernel lazy FUSE candidate

- r529 real RAM/FUSE, Rust and lifecycle PASS; documentation failed obsolete broker source assertion, corrected. Optional Linux lazy-mount for four native clouds, complete single-object independently pinned segment map (theoretical 32 GiB, manifest/provider limits), 1 MiB kernel read frame, existing bounded LRU. Minimal C libfuse3 transport plus Rust signed broker backend; misses invoke exact digest and current policy, hits serve verified local snapshot. No provider bridge, whole-object claim, live directory traversal or remote write. Actual kernel synthetic dispatch test and build wired into real RAM lab. Exact r530 CI/live account/packaging acceptance pending. 90/90 static-free, 284/284 candidates (280 scheduler routes), 0/90 production-qualified. See docs/CLOUD_LAZY_FUSE_R530.md.

## r529 — sparse signed cloud window reads and bounded session LRU

- New local windows command for four native clouds, independently pinned sparse segment/window manifest, on-demand missing segment dispatch within an ordered batch, verified cache reuse and LRU of known session files under exclusive lock, independent per-window SHA256 and create-only RAM output. Object contract <=16 TiB, segment <=8 MiB, window <=64 MiB, aggregate output <=512 MiB; no full-object assembly needed for sparse reads. No interactive lazy FUSE, persistent LRU, automatic retry or service/scheduler authority. Actual RAM synthetic dispatch tests for cross-segment offset beyond 100 MiB, hit, eviction/refetch, unused segment and gap denial. r528 focused/lab cancelled by newer source; exact new lab pending, latest confirmed real FUSE r527 PASS. 90/90 static-free; 284/284 candidates (280 scheduler routes), 0/90 production-qualified. See docs/CLOUD_CACHE_WINDOWS_R529.md.

## r528 — local signed range acquisition coordinator

- r527 actual RAM/FUSE acceptance 48381299090 PASS, Rust 48381299061 PASS. r528 adds narrowly scoped local digest-pinned range broker entry point and manifest-driven fetch command for four native clouds: independently pinned profile and exact identity/version/segment hashes, 128 segments <=8 MiB each, 64 MiB object cap, repeated signed admission, receipt/local membership verification, real bytes/count progress and bounded remote acquisition deadlines; final whole-object assembly. No service-pinned/plaintext scheduler grant, automatic retry, lazy mount or LRU. Actual no-swap synthetic coordinator tests and broker negative tests added. Exact r528 CI and genuine provider acceptance pending. 90/90 static-free; 284/284 candidates (280 scheduler routes), 0/90 production-qualified. See docs/CLOUD_CACHE_FETCH_R528.md.

## r527 — local verified range assembly and exact cache eviction

- r526 broker 29/32 PASS, 3 cancelled; signed range contract, final lifecycle and docs PASS. Actual FUSE lab failed solely at source identity check after positive RAM tests: kernel used canonical bindfs source path instead of custom fsname, correct protective flags. r527 fixes canonical source/owner/observed mount ID. New native assemble/evict commands with exact independent private manifests, no-swap and exclusive/shared leases, bounded streaming 64 MiB whole-object assembly, create-only 0400, explicit hash-pinned cache clearing. Real synthetic 12 MiB and eviction/lease test added. Exact CI pending; no remote live mount, auto-eviction, new role or production promotion. 90/90 static-free, 284/284 candidates (280 scheduler routes), 0/90 production-qualified.

## r526 — native signed cloud byte-range acquisition

- Four native cloud modules now have separate local-only bounded range operation using existing extra RAM-read authority, exact metadata/version/object size and independently pinned segment SHA256, two fresh strict 206 responses, no full-response fallback. Segment cap 8 MiB, total object protocol cap 16 TiB; existing aggregate cache limits. iCloud remains full-object only. No lazy FUSE/reassembly, web/scheduled grant or live provider claim. r525 cloud, independent storage, Rust, final package matrix and docs PASS; real Box/iCloud RAM streaming tests PASS, actual FUSE mount identity/protection FAIL. r526 explicit ro/subtype, kernel diagnostics and disconnected mount cleanup; exact CI pending. Prior r523 broker wave 27/32 PASS, 5 cancelled. 90/90 static-free; 284/284 candidates (280 scheduler routes), 0/90 production-qualified. See docs/CLOUD_RAM_RANGE_R526.md.

## r525 — larger streaming RAM acquisition and FUSE lab preflight

- Five signed cloud RAM-read modules now use two independently pinned full-object streams with bounded length/hash writers and descriptor-pinned RAM publication; 64 MiB per-file cap, unchanged cache aggregate bounds and ordinary encrypted operations. Local native FUSE view cap aligned. Regression tests for overflow, real 12 MiB publication, changed second read, FUSE checksum and seek. r524 Rust PASS 48246650956, real lab FAIL at silent prerequisite check 48246650940; r525 adds explicit diagnostics and disposable-hosted-only swap/FUSE preparation. New lab and exact signed cloud CI pending. r523 broker intermediate 26/32 runs successful, 5 cancelled, 1 in progress. No remote range/lazy fetching or qualification. 90/90 static-free; 284/284 candidates (280 scheduler routes), 0/90 production-qualified.

## r524 — bounded RAM cache and native pre-materialized FUSE view

- Configurable shared RAM cache capacity and nonblocking exclusive writer lease for five signed cloud modules; strict cache membership and no auto-eviction. Native local Linux FUSE view of independently pinned existing files with shared lease, verified manifest, read-only owner-only kernel options and bounded teardown. No remote lazy loading, large-file support, arbitrary paths or production packaging. Dedicated actual RAM/FUSE lab including positive publication and mutation denial; exact CI and live account testing pending. r523 intermediate broker regressions 11 observed PASS, not integrated certification. 90/90 static-free, 284/284 candidates (280 scheduler routes), 0/90 production-qualified.

## r523 — signed local cloud RAM materialization

- Five cloud providers now implement an opt-in bounded exact file read into a private RAM directory, with independently pinned SHA256, two reads, descriptor-pinned create-only publication and owner read-only mode. Separate local-only b-in-ram-read policy capability; scheduled/pinned/web routes denied. No FUSE, arbitrary paths, persistent plaintext spool by design, browser download or additional ABI role. Exact CI and positive RAM/live account acceptance pending. r522 signed cloud and SQLite regressions PASS on intermediate broker SHA. 90/90 static-free; 284/284 candidates (280 scheduler routes), 0/90 production-qualified. Guide: docs/CLOUD_RAM_READ_R523.md.

## r522 — isolated writer namespace fencing and reconciliation inspection

- Local persistent writer journal now serializes writers with exclusive nonblocking directory lease, refuses unresolved/invalid record pairs before any new target, and keeps create-only per-target claims. Linux read-only inspector and four self-tests; web task inventory marks AFS/iCloud B-Out/R-Out local-only and denies before service journal. No distributed fencing, automatic reconciliation, or new scheduler grants. r521 signed cloud and Rust server validation PASS. Exact r522 CI and real AFS/iCloud multi-client field tests pending. 90/90 static-free; 284/284 candidates (280 scheduler routes), 0/90 fully production-qualified. Bilingual operational guide: docs/ISOLATED_WRITER_JOURNAL_R522.md.

## r521 — authorized cloud folder graph and backward snapshot paging

- Independently provisioned signed B-In folder tasks may be linked via protected browse_parent metadata. Verify graph, scope, task revision and request pins; match listed folder ID/name in GUI and focus the existing authorized task, without automatic execution. Previous-page continuity including offset zero; iCloud snapshot digest additionally binds config and parent. New regression tests; r520 Rust validation PASS 48242640758. r521 exact CI and live provider acceptance pending. No new role admission or production promotion; 90/90 static-free, 284/284 candidates (280 schedulable), 0/90 fully qualified.

## r520 — administrator web integration of signed cloud snapshots

- Signed opt-in pagination in existing pinned B-In cloud tasks for five providers; only bounded offset/digest vary from owner-private template. Revision, request digest, approval, invocation journal, timeout and module policy preserved. Web explorer metadata and next-page controls; retired gateway controls hidden. Negative Rust tests and browser syntax CI check. Exact server validation pending; no live provider or mount qualification. 90/90 static-free; 284/284 admitted candidates, 280 scheduler routes; 0/90 production-qualified.

## r519 — bounded signed pagination for four native cloud providers

- Extend signed B-In browsing to bounded full-folder metadata snapshots (Google Drive, OneDrive, Dropbox and Box), two independent enumerations and exact scope digest continuity, internal-only continuation tokens, strict Graph endpoint reconstruction, negative tests. Preserve first-page compatibility; no static fallback or privilege expansion. Exact CI and real provider acceptance pending; no readiness promotion. 90/90 static-free, 284/284 admitted candidate roles (4 local-only), 0/90 production-qualified. r518 exact push workflows 5/5 successful.

## r518 — iCloud signed paginated metadata explorer

- Add exact signed B-In browse-read operation with pinned iCloud configuration SHA256 and remote parent, two isolated fresh no-swap RAM listings, strict direct-child normalization, bounded 4096-row/1 MiB snapshot, 40-row pages and metadata digest continuity. No raw provider URLs, content hashes, version or account identity claim beyond config, writes or mount. Unit/negative tests and bilingual docs; real Apple acceptance pending. All five major cloud modules now have bounded signed metadata browse; four native APIs still first-page only. No role or qualification promotion; exact CI pending.

## r517 — restore bounded signed cloud explorer metadata

- Add shared cloud-folder-browse-v1 B-In operation for Google Drive, OneDrive, Dropbox and Box. Dedicated browse-read profile, exact provider/account/drive/parent confirmation, first page 1–40 entries, direct-parent checks, normalized IDs/names/file versions/lengths, two fresh independent listing reads, bounded receipt and explicit truncation. No arbitrary continuation URLs, provider token/URL exposure, raw download or mutation. Unit/real signed negative tests; live account acceptance pending.
- Expose via existing native dynamic-execute; existing hardened provisioned server task pathway can invoke B-In but old generic explorer UI/API remains retired. Mount, navigation/pagination, iCloud browse and raw operations remain open. No static fallback or role/qualification promotion.

## r516 — qualification infrastructure across all 90 providers

- Fix signed candidate matrix for 284 ABI roles: 280 scheduler routes + four explicitly local-only AFS/iCloud writes, twice across x86_64/aarch64. Real package lifecycle, role-specific policy admission, actual local worker dispatch on malformed request, pre-worker denial for missing capabilities and scheduler write restriction. Schema 3 evidence; 568 negative dispatches expected, no positive provider certification claim. Make reusable matrix a mandatory dependency of the single Production Gate.
- Repair 53-provider expansion reconciler after r488 quarantine: recover historical scope as a test requirement, require exact source blobs and successful real run/job markers, preserve authoritative candidates until independently validated. Emit partial proposal for verified subsets without changing backlog. Add regression test and update bilingual qualification guide. Exact CI pending; no qualification promotion or publication.

## r515 — complete conditional local candidate role admission for AFS and iCloud

- r514 AFS signed boundary and documentation passed. Admit all four ABI roles for AFS/iCloud with separate administrator approval capabilities b-out-isolated and r-out-isolated, checked on package verification and fresh execution. Restrict candidate writes to explicit local dynamic-execute; pinned/scheduled aliases remain denied. Ordinary role approval cannot enable remote writes. No change to existing provider writer isolation, persistent attempt journal, bounded age verification, target confirmation or readback. No provider-side atomicity claim.
- Real signed package tests cover ordinary approval denial, isolated approval installation, incomplete requests and per-capability revocation; unit tests verify pinned route refusal and provider/role restrictions. Update source-bound inventory/manuals. 90/90 static-free; 284/284 ABI roles conditionally admitted as candidates (4 local-only); 0/90 fully qualified on current source. Exact CI and genuine cell/Apple qualification pending. No RC.

## r514 — align AFS acceptance gates with the final signed-only architecture

- Add hosted exact signed AFS package lifecycle, incomplete request and unadmitted write role denial, poisoned PATH alias tests and real encrypted chain fixture; no live-cell claim. Update old runner lint to disallow native subprocesses and field mutations.
- Replace obsolete real-cell static acceptance script with signed B-In full volume and exact file plus historical R-In proof; isolated owner-reviewed self-hosted lab, pre-provisioned dedicated nonroot identity/PAG, exact private fixture and independently supplied pins required. Missing fixture fails, no silent skip; preserve old pinned historical workflow as historical evidence only. No live dispatch or write admission.
- Document operator preparation in docs/AFS_SIGNED_FIELD_R514.md. Inventory remains 90/90 static-free, 280/284 admitted roles, zero fully qualified exact current providers. Exact r513/r514 CI and live lab acceptance pending; no RC.

## r513 — remove final catalog static AFS execution bridge

- r512 exact CI 15/15 successful. Move remaining native new-volume restore data plane into AFS internal R-Out candidate; existing CLI/core route pinned signed broker, no fallback. R-Out remains denied. Local candidate verifies full/incremental chain, pinned numeric site and dedicated authority, max byte/resource/deadline limits, persistent attempt journal, initial abort-create and fresh RW VLDB ID before/after every increment. No remote content readback or cross-client atomicity qualification. SSH R-Out not implemented. Synthetic chain/restore fixtures remain test-only, with explicit retired CLI denial.
- Add signed existing-token SSH B-In to native volume backup with fixed numeric volume, actual local FID proof, dedicated remote worker attestation, independent SSH key/known_hosts pins, absolute SSH/vos, no ambient config/forwarding and encrypted vos operation. Real SSH/cell test still pending. Keytab/localauth and old historical archive B-Out remain unavailable. Pass full caller resource limits to worker.
- Inventory now 90/90 physically static-free, 280/284 admitted roles. Four AFS/iCloud write roles remain blocked; full feature parity, real cell/account evidence, production qualification and RC remain open. No production release. Exact r513 CI pending.

## r512 — migrate AFS agent and historical recovery; repair regression fixtures

- r511 CI 4/5 green; focused test failed because synthetic CLI fixture still expected retired ambient vos dump. Move fake producer exclusively into integration harness, keep real encrypted full/incremental store, partial failure and legacy restore tests, and assert CLI fails closed without signed provision.
- Managed-agent push/pull now delegates local vos/age spool to approved signed AFS B-In module, exact agent/job/recipient/mount identity, local and server resource limits, byte cap and deadline. Independent ciphertext digest check before transport. Retire direct static vos producer/SSH dump execution. No silent fallback.
- Historical AFS archive recovery now signed R-In (32 GiB cap, FID/length/hash, two descriptors, age authentication, no-replace directory publish); static historical archive B-Out rejected because role not admitted. No live-cell claim. Remaining bridge is legacy new-volume restore; direct SSH source requires replacement. 89/90 static-free, 280/284 admitted roles. Exact-head tests pending.

## r511 — signed AFS stream finalizer compatibility

- Convert worker child-wait and root-proof errors to the chunk store finalizer's explicit String error contract. No change to authority, transfer or publication policy. Clean stale core GitHub header and redundant Dropbox reference. Exact CI pending; inventory 89/90 static-free, 280/284 admitted roles.

## r510 — close overlooked historical Dropbox plaintext restore gateway

- Eliminate ambient DropboxWriter and old remote token API from core. Native CLI/desktop now use a fixed protected signed R-Out provision, exact account/folder/target, independent ciphertext and payload sizes/SHA256, no-swap RAM extraction, bounded 1 GiB nonempty plaintext and exclusive upload session with pinned revision readback. Vault identity must match pre-provisioned key. Historical ciphertext paths unaffected. Add negative role and ambient-token denial tests. Exact and real account acceptance pending.
- Resolves the additional Dropbox bypass identified in r509 audit. Inventory remains 89/90 static-free, AFS only catalog bridge, 280/284 admitted roles. No RC; AFS legacy agent, archive and restore paths and four unadmitted write roles remain.

## r509 — close GitHub native bridge; signed local AFS volume dump

- r508 exact CI 34/34 successful. Route desktop and legacy private GitHub remote restore through fixed signed R-Out provision with independent ciphertext pin and staged verified copy, source/target/account pins and receipt validation. Vault memory must match pre-provisioned protected age key; no automatic export. Remove ambient gh and core remote Git execution; local Git fsck retained. GitHub static bridge classified retired, not live qualified. Exact-head tests pending.
- Native AFS volume backup now signed B-In via explicit profile, actual root FID, numeric vos volume, fixed local existing-token job, byte budget, rate and worker deadline; preserve chunk manifest and integrity verification. Existing agent stream, SSH migration, historical archive and new-volume restore remain open. No write admission. Inventory 89/90 static-free, 280/284 admitted roles; no RC.
- Audit caveat: separate historical Dropbox plaintext restore gateway still uses ambient write token (not the r507 raw explorer or r502 ciphertext archive paths); requires signed migration and inventory re-audit before claiming full independence.

## r508 — signed GitHub account orchestration and independent iCloud retirement accounting

- Move native full-account GitHub backup/resume data-plane into signed module: pinned account and repository IDs, isolated gh/git, verified encrypted mirror and metadata checkpoints, successful-run CI metadata, five-distinct-snapshot retention. Existing CLI and desktop account operation use a fixed explicit private signed provision. Direct legacy single-repository and remote restore APIs deny; offline recovery retained. No ambient remote fallback. Desktop remote restore replacement, caller audit and exact live acceptance pending; GitHub bridge not yet promoted.
- iCloud static execution retired independently of admission: B-In/R-In signed only, B-Out/R-Out not admitted. Track missing roles separately rather than counting a nonexistent static execution route. 88/90 static-free; two inventory bridges (GitHub, AFS), 280/284 admitted roles. No RC.
- r507 34/35 workflows successful including exact cloud and real Kerberos HDFS; documentation failed on obsolete iCloud command. Update source-bound provider command lists and descriptions. Exact r508 CI pending.

## r507 — close three shared cloud execution bridges and migrate portable recovery

- Retire ambient rclone explorer/read/upload/delete/mount and old portable recovery from core, CLI and web gateway; remove underlying transport code. Explicit disabled capabilities/410, no fallback. Retain pure validation/age primitives and retired compatibility symbols.
- Introduce signed native portable R-In inspect/restore for Google Drive, OneDrive, Dropbox and Box: independent exact per-member object ID/version/length/hash, pinned folder, bounded total budget, twice-read authenticated index, authenticated chunk verification and descriptor-pinned no-replace recovery. Negative contract tests and 49 historical CLI no-transport cases. No live cloud account acceptance. Raw explorer/mount/mutation not yet replaced; iCloud bundle recovery unavailable.
- Google Drive, OneDrive, Dropbox moved to signed-only catalog. iCloud remains partial due to two unadmitted write roles; do not inflate inventory. 87/90 static-free, three residual bridges (GitHub, iCloud, AFS), 280/284 admitted roles. Exact-head CI pending, no RC.

## r506 — close HDFS static execution bridge

- Retire static HDFS import/upload/recover and ambient Hadoop helper R-Out at CLI and core boundaries, before credentials or filesystem access. Signed-only catalog classification with four existing admitted roles; explicit profiles and approved signed module required. Add negative core and CLI checks.
- Migrate genuine Kerberos fixture to signed B-In for all modes, signed R-In with independently verified disposable setup, and genuine signed B-Out/R-Out after privacy restart. Retain independent Hadoop byte comparison and duplicate, wrong-role, digest, key and helper guards. Two independent signed CI jobs, triggered on current development branch; exact-head results pending.
- Inventory 84/90 static-free, six bridges, 280/284 admitted roles. No production qualification promotion, no RC.

## r505 — close anti-ransomware-vault bridge and repair structural cloud check

- Move anti-ransomware-vault into the migrated signed-only catalog (B-Out/R-In only). Local archive execution lives in the signed module; CLI/desktop/web/internal DB use pinned brokers. WORM and local legacy symbols deny; explicit credential-scoped shared S3 library is not a static dispatcher. Add structural assertions for retired API, signed module and absence of direct caller execution. No new role admission.
- Real MinIO job 147607596881 (run 48103146329, a2991164d936d2bae494d57503852193bd169534) passed signed WORM and local append-only content roundtrip/no overwrite. Overall run failed independent documentation qualification, so no production promotion. r504 documentation preflight failed on an obsolete Box literal assertion; update to the exact common five-provider rejection plus core regression markers. Gate remains strict.
- Inventory now 83/90 static-free, seven residual bridges, 280/284 admitted roles. Exact r505 CI pending; no RC.

## r504 — retire core iCloud transport and cloud exact-file bypass

- Remove static iCloud data-plane execution bodies, ambient subprocess launch, and legacy CLI dispatch. Preserve pure validation and fail-closed public compatibility symbols. B-In/R-In use the signed exact-object aliases; B-Out/R-Out remain unadmitted. No silent fallback.
- Deny the five migrated exact-file provider families in core backup_import/upload/recover before config or filesystem access; keep HDFS and separate generic explorer/bundle paths unchanged. Add core negative tests for 15 exact-file calls and two iCloud calls, plus sentinel CLI denial. Update obsolete historical iCloud fixture and bilingual operational note. Historical synthetic evidence is not current qualification.
- r503: all 14 observed exact-head workflows passed. r504 exact-head CI pending; 82/90 static-free, 280/284 admitted roles. No complete cloud bridge promotion, no RC.

## r503 — retire remaining native cloud exact-file CLI fallback

- Google Drive, OneDrive, Dropbox, Box and iCloud exact-file import/upload/recovery aliases now deny legacy rclone configuration before reading it; signed exact-object aliases remain supported (iCloud read-only admission). HDFS and unrelated legacy paths are unchanged. Remove obsolete exact-file command help.
- Extend installed signed cloud contract with 15 explicit denial cases, missing config and sentinel rclone; update historical r241 synthetic Drive/Graph CLI expectations. This does not substitute for real provider acceptance. Generic explorer/mount, portable bundle recovery and separate iCloud legacy paths still require migration.
- r502: 15 observed workflows succeeded, including signed cloud, integrated r423, documentation and Rust focused. r503 exact-head CI pending. No bridge or qualification promotion: 82/90 static-free, 280/284 admitted roles. No RC.

## r502 — retire native ambient Dropbox archive execution

- Route native dropbox-upload, dropbox-backup and dropbox-restore-pinned compatibility aliases through the exact digest-pinned signed module; remove legacy network client, ambient token discovery and static upload/recovery bodies. Separate private writer/recovery provision with explicit identity, source/target or destination parent, deadline and rate. Preserve historical receipt schema and archive format; require complete returned proof. Add CLI no-fallback tests with synthetic ambient token.
- Generic rclone cloud explorer/transfer paths still remain and real Dropbox account acceptance not available. No complete bridge retirement or qualification promotion; 82/90 static-free, 280/284 admitted roles. Exact-head tests pending.

## r501 — signed Dropbox historical archive upload and recovery

- Add independent signed B-Out archive upload and R-In historical recovery operations, explicit role profile, exact account/folder, bounded 32 GiB ciphertext, authenticated age archive, dual SHA256/Dropbox content hash, pinned revision and independent full remote readback. Upload uses 4 MiB create-only session chunks, no ambiguous commit retry; recovery verifies before descriptor-checked new directory publication. Offline negative role/bound tests added.
- Existing native archive aliases not yet switched; no live account qualification or bridge promotion. 82/90 static-free; 280/284 admitted roles. Exact-head tests pending.

## r500 — repair exact integrated cloud and qualification regression fixtures

- r499 signed exact-cloud CI and package lifecycle pass; r492 genuine PostgreSQL HA acceptance passes. Integrated r423 failed because the shared signed cloud fixture now requires an iCloud release build; include iCloud in its test/build matrix.
- Repair scoped readiness/Preview unit fixtures after r488 quarantine: reconstruct historical records only in tests, independently replay archived blob hashes for structural mutation checks, and keep actual current-source validation unmocked. Explicitly reject stale historical qualification on current sources. Production validators and qualification pins unchanged. No promotion.
- Exact-head CI pending; 82/90 static-free, 280/284 admitted roles. No RC.

## r499 — native recursive Dropbox clients signed-only

- Route native CLI backup/resume and desktop Dropbox tree backup through fixed digest-pinned private provision. Require exact selected remote path, output and age recipient, and confirm returned folder path against account/folder IDs. Remove legacy recursive ambient execution body from core; historical B-In aliases use broker only. Existing B-Out and historical archive recovery still static, not a fully retired bridge. Desktop polls actual worker telemetry and phase ETA, finalization separate.
- Existing archives remain readable; old recursive checkpoints/objects require separate reconciliation, no unverified reuse. Offline role tests pending, real Dropbox account acceptance not available. 82/90 static-free; 280/284 admitted roles. No RC.

## r498 — signed bounded recursive Dropbox backup candidate

- Add typed Dropbox tree backup B-In with exact account/folder confirmation, explicit private OAuth profile, bounded recursive pagination and independent provider content-hash/revision checks, no remote mutation. Plaintext file and manifest staging on verified ramfs/tmpfs-noswap only; encrypted archives retain existing object and manifest layout. Private per-object scope evidence and exact-listing resume checkpoint, exclusive store lock, no unreceipted legacy object reuse or overwrite. Real downloaded bytes feed numeric telemetry; final source listing rechecked before manifest creation.
- Offline role/request tests and signed negative fixture added; no live account qualification. Old CLI and desktop recursive callers remain until broker and positive qualification; no bridge count change. 82/90 static-free, 280/284 admitted roles. Exact-head tests pending.

## r497 — exact-head signed cloud CI and canonical iCloud receipt digest

- Add a dedicated branch-triggered cloud contract workflow compiling and testing seven actual modules, installing signed packages and exercising transfer aliases and role boundaries. Includes installed iCloud b-in/r-in admission and write denial. Existing full integrated production gate unchanged; this is offline boundary evidence, not live provider qualification.
- Canonicalize iCloud receipt source SHA256 to the independently checked lowercase digest, retaining a copy for recovery. No new bridge or qualification promotion. 82/90 static-free; 280/284 admitted roles. Exact-head tests pending.

## r496 — cloud exact-object evidence and measured transfer telemetry

- Native signed Google Drive, OneDrive, Dropbox and Box read receipts now bind immutable request object ID, provider version, independent SHA256 and length. iCloud binds path, byte count and hash with independent double read; no immutable provider version claim. CLI aliases check exact input/recovery proof and output readback proof.
- Native write receipt builder checks actual provider return fields instead of copying success from the request; rejects incorrect ID, size, hash, version or missing create-only/readback evidence. Negative unit coverage added.
- Actual remote read bytes feed existing numeric progress channel (source/restore transfer or independent write readback); finalization is explicitly indeterminate. No invented ETA for metadata, remote write publication or encryption. Existing web tracker can consume the task samples; legacy recursive paths still need migration. 82/90 static-free; 280/284 admitted roles. Exact-head tests pending.

## r495 — shared digest-pinned native cloud transfer aliases

- Add a common signed CLI exact-object route for Dropbox, Google Drive, OneDrive, Box and read-only iCloud: explicit provider, verb-bound role, private request, exact digest, approved runtime/policy and configurable timeout. Partial signed parameters cannot fall through to rclone. Reject mixed options, reservation/other operation envelopes and nonadmitted iCloud writes before execution; validate receipt provider/role.
- Extend actual installed signed cloud negative fixture across all transfer verbs; correct quoted jq digest selector in local Vault fixture. Bilingual provider commands updated. Existing legacy recursive and generic rclone paths remain distinct, not claimed removed; no live cloud account acceptance. 82/90 static-free, 280/284 admitted roles. Exact-head tests pending.

## r494 — route all native local Vault clients through signed provision

- Move the original local append-only archive implementation into the signed anti-ransomware-vault module, preserving on-disk format. Core compatibility symbols reject before touching storage. Add a shared fixed-root, digest-pinned signed local vault broker with private role profiles and bounded timeout; CLI vault-store aliases, native desktop and web endpoints use it. Server status/list run off async executor; existing admin/CSRF/recovery checks remain. No automatic export of session identity; Linux and explicit private key required for signed recovery.
- Existing configured local vault requires MULTI_BACKUP_LOCAL_VAULT_SIGNED_CONFIG; relocation requires updated approved profiles. Signed lab adds compatibility CLI and no-fallback controls; core negative tests cover retired APIs. Exact-head tests pending; inventory not yet promoted until full regression and caller audit. 82/90 static-free; 280/284 admitted roles.

## r493 — signed local append-only Vault adapter and real roundtrip

- Add typed Linux local-vault init/backup (b-out), status/list/verify/restore (r-in) to signed anti-ransomware-vault module, using distinct private role profiles, exact scope confirmations, bounded broker execution and create-only descriptor-checked recovery publication. Preserve existing local archive format; no external WORM or root-immune claim.
- Real signed MinIO workflow additionally runs an independent local encrypted archive roundtrip, content comparison, wrong-role and overwrite denials. Unit tests cover operation/role and malformed request denial. Legacy CLI, desktop and server callers remain until migrated; no bridge count change. Exact-head tests pending.
- 82/90 static-free, 280/284 admitted roles. No RC.

## r492 — bounded encrypted PostgreSQL dump pipeline

- Supervise actual pg_dump and age children concurrently under a configurable monotonic deadline (MULTI_BACKUP_DB_DUMP_TIMEOUT_SECONDS, default 300, range 1–1800). Failure, deadline or revoked lease cancels both helpers and denies publishing an incomplete snapshot; no blocking wait after cancellation, bounded cleanup. Age child receives no ambient database/cloud credentials. No plaintext staging.
- Added real subprocess success/failure, independent parallel timeout and lease-cancellation unit tests. Uninterruptible OS/filesystem I/O still requires operator attention; no end-to-end scheduler deadlock immunity claim. Exact-head tests pending.
- S3 signed-only count 82/90, 8 bridges; 280/284 admitted roles. No RC.

## r491 — S3 signed-only admission, WORM manuals and disjoint HA fixture keys

- S3 moves to the signed-only migrated catalog with explicit four-role admission. Native static object/archive symbols fail closed, ambient principal discovery removed, desktop/web/DB callers migrated; actual r488 MinIO native, RustFS, three-node Ceph RGW and two-principal WORM acceptance passed. Add structural checks; exact-head CI pending. Local append-only anti-ransomware-vault bridge remains distinct. 82/90 static-free, 8 bridges; 280/284 admitted roles.
- Fix operational S3/Vault command inventories to use actual signed module install/execute, with bilingual scope and receipt instructions; no retired command advertised as working. Correct compiled S3 scope description.
- Two HA tests use separate private key directories outside the source and store. The previous fixture put identity in a parent encompassing source, correctly denied by the signed plugin. Positive lease, timing and restore assertions remain. Exact qualification and RC pending.

## r490 — synchronize quarantined Preview labels and strict regression fixtures

- Remove 28 stale experimental Preview labels from dynamic migration manifest, aligned with r488 candidate downgrade and archived historical evidence. No admission or production qualification promotion.
- Preview cross-manifest unit tests check the current pair separately and reconstruct the historical consistent pair solely for negative regressions; explicitly reject leaked historical labels on current candidates. The strict gate is unchanged.
- r489 guarded PostgreSQL HA acceptance and r488 retired WORM APIs pending exact-head CI. 81/90 static-free; 280/284 admitted roles. No RC.

## r489 — migrate live PostgreSQL HA filesystem acceptance to signed POSIX

- Both failing historical positive acceptance tests now use the actual guarded cluster router with an independently installed signed POSIX module, exact digest, private mount profile and genuine PostgreSQL lease callbacks. Relocation uses a new explicit profile for the authenticated new source; two-job rate tests use actual authenticated store IDs. Existing elapsed-time, ciphertext verification, restored-content and fencing assertions remain.
- CI builds/signs/installs the real POSIX module and host, not a mock, and cleans disposable fixture material. No static fallback re-enabled. Exact SHA acceptance pending.
- r488 stale qualification evidence remains archived; no READY/Preview requalification or bridge count promotion. 81/90 static-free; 280/284 admitted roles. No RC.

## r488 — retire ambient WORM transport and quarantine stale qualifications

- Removed environment principal discovery and every static WORM archive execution body in s3_vault and worm_vault. Compatibility symbols fail before accessing a backend. Explicit signed client and signed S3 object client remain. Added negative tests for all legacy symbols.
- Archived source-bound qualification records for 53 expansion providers after comparing exact blob IDs against r487; 66 ready_scoped and 90 preview roles revert to candidate pending exact-source requalification. Historical records retained without altering pins or weakening the gate. Dynamic implementation/admission counts unchanged.
- PostgreSQL HA acceptance still fails two historical filesystem tests that call the retired dispatcher; signed fixtures need migration. S3/Vault complete retirement not claimed until local append-only execution and all remaining routes are audited. 81/90 static-free, 280/284 admitted roles. Exact-head tests pending.

## r487 — migrate web and internal database WORM callers

- Web status/backup/verify/restore now invoke the fixed digest-pinned signed broker under the existing admin, CSRF and recovery approval boundaries. The browser supplies only a snapshot ID; recovery uses a private independently escrowed full receipt, not the current manifest. New receipts are create-only and fsynced outside the source. No ambient fallback; legacy configuration alone fails startup.
- Internal PostgreSQL automatic backup uses the same signed broker with separate writer/recovery profiles, >=30-day policy, encrypted staging, receipt escrow before post-upload lease checks and pinned verification before database success. Same-host service possession of both profiles is not external IAM isolation. Existing pg_dump pipeline deadline remains a separate issue.
- Added server unit tests for path-safe IDs and signed recovery receipt binding. Legacy core WORM entrypoints and local preview remain, no complete bridge retirement or READY promotion. 81/90 static-free, 9 bridges, 280/284 admitted roles. Exact-head tests pending; no RC.

## r486 — fail-closed external field prerequisites and CI guard

- Fix shell group syntax, preserve exact configured WORM prefix, reject invalid timeout before creating the lab, and remove independent Ceph admin credentials from the signed worker environment. Admin credentials are injected via shell environment rather than command arguments. Sync escrowed receipt filesystem.
- Rust focused CI now runs external field script syntax and missing-approval denial tests without touching a backend. This is not a real external field qualification.
- Further inventory reveals ambient WORM paths in web server endpoints and automatic internal PostgreSQL backup; migrate both before retiring legacy core APIs. 81/90 static-free, 9 bridges, 280/284 admitted roles. Exact-head tests pending; no RC.

## r485 — signed desktop WORM and external Ceph field path

- Desktop WORM buttons now dispatch approved, digest-pinned signed roles via the broker with bounded owner-only requests, explicit role selection and configurable timeout. Backup/adoption require a new private independent receipt path; no ambient credentials or export of the session age identity. Non-Linux remote WORM controls are unavailable rather than static fallback. Operation matching unit tests added.
- External Ceph disposable field acceptance uses separately provisioned writer/recovery credential files and approved runtime, signed preflight, backup, pinned verify and create-only restore, with independent admin deletion control preserved. Lab identity remains disposable; receipt is retained outside temporary staging.
- Legacy core WORM APIs and local append-only preview still need retirement; 81/90 static-free, 9 bridges, 280/284 admitted roles. Exact r485 CI pending; no RC.

## r484 — remove ambient WORM archive CLI dispatch

- Retire both legacy CLI families (`s3-vault`, `vault-worm`) before opening configuration, credentials or paths. Use approved signed anti-ransomware-vault B-Out/R-In, explicit roles and independently pinned receipts; no automatic conversion of ambient credentials or mutable manifest lookup.
- Real backend fixture checks all eight old verb combinations fail with the explicit retirement error, including a nonexistent config. Signed lab paths from r483 remain unchanged.
- Desktop and field callers still require inventory and migration; legacy core APIs and local append-only preview remain. 81/90 static-free, 9 bridges, 280/284 admitted roles. Exact r484 CI pending; existing scoped source pins require requalification. No RC.

## r483 — three real WORM backend fixtures on signed execution

- Preserve r482 historical receipt adoption and paired database disaster recovery. Install the WORM module once per disposable backend lab, reuse the exact runtime for the RustFS database/data DR child.
- MinIO, RustFS and Ceph RGW preflight, backup, verify and recovery use signed explicit role profiles and independently escrowed receipts over trusted TLS. Retention and deletion controls, pinned recovery after delete marker, wrong key and duplicate destination, wrong role/profile and altered/missing receipt controls retained. Shared lab admin keys are not IAM separation certification.
- 81/90 static-free, 9 bridges, 280/284 admitted roles. Desktop, field and CLI vault callers and local append-only preview remain. Exact r483 CI pending; no RC.

## r482 — signed historical WORM receipt adoption and paired database disaster recovery

- r481 retired ambient S3 object APIs and converted real backend object fixtures; CI pending. r480 evidence/documentation gates still incomplete.
- Historical WORM manifests can be adopted through recovery-only signed role with explicit independently escrowed manifest version, confirmed ID, verified COMPLIANCE retention and authenticated age archive. No mutable latest fallback, no plaintext published during adoption. Subsequent recovery uses the full pinned receipt and exclusive new target.
- scripts/db-disaster-restore.sh now invokes only approved signed recovery tasks. Explicit private DB/data profiles, runtime policy/host, manifest pins and bounded timeout required. Both archives must pass receipt verification before restore or DB row changes; preserve private staging on uncertainty. Genuine PostgreSQL16/RustFS lab writes via signed WORM B-Out and recovers via signed R-In after independent delete markers. Synthetic tests verify order, missing pin, mismatched receipt, no ambient credentials and timeout; no synthetic HA certification.
- 81/90 static-free, 9 bridges, 280/284 admitted roles. Remaining static WORM archive desktop/field/backend callers and local preview scope need final retirement. No production qualification; exact-head r482 CI pending.

## r481 — retire ambient S3 object execution; migrate three real backends

- r480 signed POSIX retirement implemented; full CI still running at review. Historical requalification still incomplete.
- Remove operational bodies of old ambient S3 object import and restore APIs; old CLI verbs deny before reading configuration. Signed S3 chunk requests retain exact version/length/SHA, scope, store identity, target conditional creation and independent version readback. The already-authenticated Store is passed through instead of reopening it. This does not claim complete filesystem TOCTOU elimination.
- MinIO, RustFS and Ceph RGW object integration fixtures now install real signed S3 module, use a temporary trusted HTTPS endpoint, remove ambient credentials from broker subprocess and retain independent admin readback/negative controls. These lab admin credentials do not establish separate IAM principal certification. The dedicated MinIO two-principal WORM gate remains separate.
- 81/90 static-free, 9 bridges, 280/284 admitted roles. Legacy WORM archive and DR callers remain; no S3 or Vault full retirement or READY promotion claimed. Exact-head r481 CI pending.

## r480 — retire the POSIX bridge and the last generic static filesystem dispatcher

- r479 signed scheduler, real mounted tree and two-principal WORM IAM, Rust focused validation passed. Exact r480 validation pending.
- POSIX signed-only admission; old generic plugin APIs are terminal denial compatibility signatures and no longer contain filesystem/store operations. CLI old generic routes denied before accessing paths. Cluster worker requires existing guarded signed provision; desktop already signed. Generic plans no longer advertise a compiled execution capability. Provider-neutral local storage remains cross-platform, with explicit disjointness of source/store/identity and Linux local RENAME_NOREPLACE recovery; provider-internal staging semantics unchanged.
- Old backup schedules cannot execute; read-only migration-plan inventories job IDs, intervals, mode and advisory previous IDs, without generating or activating credentials/tasks. Existing storage verification schedules remain. Operator must independently authenticate initial parent and provision signed runtime before resuming backup.
- Convert native installed-package, independent SAN/virtual storage fixture and filesystem readback calls to storage backup/restore. Cross-platform local regression covers selection, parity repair, no overwrite, recursion, key inclusion, symlink and retired static command denials; genuine signed POSIX provider lab remains separate. Update production gate and migration inventory.
- 81/90 static-free (90%), 9 bridges, 280/284 admitted roles. Remaining S3, WORM, HDFS, AFS, GitHub, Dropbox, iCloud, Google Drive, OneDrive. No READY promotion/RC/release. Requalification still blocked until complete exact-source evidence is collected.

## r479 — desktop signed tree cutover, scheduler fix, WORM signed-only IAM fixture

- r477 native POSIX, two-principal WORM IAM and RustFS passed; r478 core 296 passed/1 failed/1 ignored. Recurring scheduler temp directory owner-only permissions now explicit before creating its private profile copy; exact-head tests pending.
- Desktop plugin-backup no longer calls compiled plugin_executor. Linux uses explicit administrator runtime root/policy/host, exact module and mount-profile digests, independently pinned private profile copy, authenticated store ID, chosen parent and configurable timeout; verifies receipt before reporting success. macOS/Windows local core storage remains available; signed plugin execution is Linux-only. No silent fallback.
- WORM signed preflight added for distinct writer/recovery roles. Real MinIO two-principal acceptance exclusively calls signed WORM HTTPS operations, including preflight, verification, recovery and all independent IAM denial checks; exact retained ciphertext readback is verified by SHA-256 and length. Other backend static acceptance and CLI remain pending.
- r478 reconciliation found 56/156 revalidated roles; 100 unresolved. No historical pins or qualification changed. 80/90 static-free, 10 bridges, 280/284 admitted roles. No production qualification or release.

## r478 — recurring signed POSIX chains and source-bound requalification

- r477 real signed POSIX full/incremental/selected recovery and explicit parity acceptance passed; real RustFS also passed. WORM IAM and remaining r477 jobs pending at review.
- Extend existing signed scheduler with opt-in recurring POSIX chain. Exact request template and profile SHA-256, module digest, role and store ID are pinned. The first cycle is full or uses an independently pinned initial parent; following cycles derive only the last successful authenticated receipt. Persist the attempted parent and last verified backup ID; invalid receipts and uncertain execution block retries. Add native signed scheduler full/incremental CI, mutation/deletion and independent recovery, wrong profile/role and ambiguous receipt unit tests. Existing fixed-request journal identities unchanged.
- Requalification audit now accepts a bounded list of explicit source SHAs, only reuses runs with identical required blobs and exact log markers; r476/r477 requested. Historical readiness not refreshed or promoted without complete evidence.
- 80/90 static-free, 10 bridges, 280/284 admitted roles. POSIX generic CLI/legacy scheduler/cluster cutover, S3 and WORM static entry points still outstanding; no production qualification or release.

## r477 — signed S3 chunk parity, WORM verify-only, POSIX exact fixture migration

- r476 genuine ownCloud/Nextcloud and mounted tree acceptance passed; WebDAV genuine acceptance now green. Full CI still active; source-bound documentation remains stale.
- S3: add typed signed version/size/SHA-pinned B-In streaming directly to encrypted chunk storage and R-Out from an authenticated store, scoped target credential only, separate source descriptor, versioned no-overwrite publication and independent version readback. Legacy native S3/WORM paths remain until migration.
- Anti-ransomware Vault: signed verify-only R-In on the exact retained manifest/archive receipt, no plaintext publication. Add real MinIO TLS front end, distinct non-admin writer/recovery signed role acceptance and independent IAM negatives; separate versioned non-WORM S3 recovery bucket lab. No physical root/storage-loss or cross-provider IAM claim.
- POSIX: genuine full, incremental chain, UTF-8/empty/binary files, selected restore, wrong key, symlink/FIFO, and explicit parity-repair fixture migrated to signed module. Existing core storage and old scheduler/CLI callers still need separation. 80/90 static-free; 10 bridges, 280/284 admitted roles. No READY promotion or production release; r477 CI pending.

## r476 — retire ownCloud/Nextcloud bridges; correct mounted acceptance

- r475 32/37 workflows passed, real ownCloud and Nextcloud four-role signed native acceptance green. CephFS PAX independent native extraction passed; signed fixture used prohibited restore filename, now uses restored-* and checks the same metadata/marker. WebDAV mounted fixture credentials/profile ancestor overlapped source, now private sibling and explicit negative. Cluster worker WebDAV admission aligned with broker; no fallback. RGW setup and stale documentation evidence remain separate failures.
- ownCloud/Nextcloud legacy native operations and all generic rclone access denied. Signed HTTPS portable ZIP64 inspection and selected recovery added using independently pinned encrypted index and backup ID, byte budget, postflight index reread, verified volumes and exclusive no-replace publication. Real vendor CI uploads portable artifacts independently and exercises success/negative cases. Generic explorer fault tests moved to OneDrive, still a legacy provider. Raw explorer CRUD/mount for retired providers is intentionally unavailable until separately scoped signed UI transport is implemented; no bypass.
- 80/90 static-free, 10 bridges, 280/284 admitted roles. Exact r476 tests pending; no READY promotion or production release.

## r475 — retire WebDAV static bridge

- r474 WebDAV workflow passed; vendor and CephFS runs still pending when this revision was prepared.
- WebDAV static mounted generic, mounted archive and direct native CLI paths now deny execution. Signed module adds RO davfs2 tree backup with exact HTTPS mount profile and explicit cache-exclusion attestation; native HTTPS is required for archive and remote recovery. Existing signed directory and chunk roles retained. Vendor wrappers remain temporarily for ownCloud/Nextcloud only.
- Genuine rclone/Apache script now exercises signed mounted input, pinned chunk source, concurrent locked R-Out and signed directory archive with explicit denial of old verbs. Exact r475 CI pending. 78/90 static-free, 12 bridges, 280/284 admitted roles. No production qualification; source-bound readiness still stale.

## r474 — signed DAV four-role chunk and directory parity

- r473 8/10 workflows green. Genuine Lustre QEMU all four signed roles, SSHFS and WebDAV full-directory signed archive passed. CephFS genuine signed native snapshot backup passed; PAX restore failed. Exercise explicit exclusive reservation rather than automatic rename, add independent native extraction preflight and require sibling completion marker; exact-head rerun pending.
- Added signed DAV chunk B-In and R-Out with exact authenticated storage ID, scoped private password, independent SHA/size, streaming and locked/conditional create-only readback. Real ownCloud/Nextcloud workflow now exercises four typed signed roles, negative credentials/product/store/digest/target checks, actual vendor service, no environment credential. Exact r474 vendor run pending.
- 77/90 static-free, 13 bridges, 280/284 admitted roles. DAV legacy generic/rclone and mounted input remain; do not mark retired yet. Source-bound evidence remains blocking, no production qualification or release.

## r473 — repair mounted labs; signed DAV directory archive parity

- r472 Rust focused/policy passed. Lustre actual QEMU boot, real striped source, Rocky 9 ABI and digest verification passed; shared shell script was corrupted by replacement-string dollar/quote expansion. Reconstruct from last verified r471 script with literal Lustre branch; no duplicated body. All affected exact labs must rerun.
- Add signed full-directory encrypted archive B-Out and digest/length-pinned R-In for WebDAV, ownCloud and Nextcloud with explicit private credential profile (no environment password), vendor status verification, checksum-last transport, existing generic lock protocol and Linux RENAME_NOREPLACE local publication. Genuine rclone and Apache signed directory cases plus negative confirmation/digest/key/duplicate controls added; vendor full-directory exact evidence pending.
- Provider-neutral storage backup/restore already available independently of POSIX plugin; many legacy callers still need migration. Do not mark POSIX or three DAV bridges retired yet. 77/90 static-free, 13 bridges, 280/284 admitted roles. No READY promotion or production release; stale source-bound evidence remains blocking.

## r472 — retire Lustre static bridge and repair metadata acceptance

- r471 30/33 workflows passed. Real CephFS four-role signed tree/archive lab passed, but native .snap PAX phase failed after bind mount fallback; precise cause not proven. Rust focused failed stale assertion requiring static CephFS. Update test to explicitly deny all retired metadata APIs; add independent libarchive preflight and phase markers to real PAX lab; no false qualification.
- Lustre signed-only generic, mounted archive, typed metadata, scheduler and cluster paths. QEMU fixture builds exact CLI/host/cdylib against Rocky 9 glibc, transfers verified digests via guest control channel, installs approved ephemeral module and exercises four data roles on genuine Lustre. Private field script uses operator-approved signed runtime and retains full/inc byte/fidelity tests. Exact QEMU/field run pending; no stripe or metadata fidelity certification.
- 77/90 static-free, 13 bridges, 280/284 admitted roles. POSIX remains to migrate. Source-bound evidence still stale; no READY/production promotion or release.

## r471 — retire CephFS static bridge

- r470: 33/34 workflows passed, including genuine SSHFS/CephFS and Rust focused/independent-module contract/policy. Source-bound document evidence remains stale.
- CephFS signed-only generic, mounted archive, typed metadata, scheduler and cluster paths. Hosted three-node lab requires signed four-role execution, tests old routes terminal, and converts genuine native immutable .snap PAX lab to signed backup/recovery while keeping independent data/ACL/xattr validation. Private CephFS/GPFS field script requires operator-approved installed runtime, no implicit fallback or ephemeral signer on that path.
- 76/90 static-free, 14 bridges; 280/284 admitted roles. Exact r471 acceptance pending. Lustre guest still depends on static musl executable and needs compatible dynamic host/module. POSIX remains provider-neutral store recovery dependency until callers migrate. No production qualification or release.

## r470 — retire SSHFS static bridge; repair prior CI contracts

- SSHFS generic/metadata/mounted paths denied by shared signed-only admission; signed scheduler and guarded cluster mandatory. Actual SSHFS test uses distinct RO source, RW output and RO output-view mount. Full signed encrypted archive, independent byte recovery and wrong key/digest/duplicate controls added to shared CephFS/SSHFS lab; complete PAX metadata fidelity not qualified.
- r469 genuine network filesystem CI 47727647148 PASS; focused Rust/independent-module contract failed because test fixtures used non-JSON bodies now rejected by guarded broker. Exercise valid JSON commands for worker crash/orphan/invalid receipt and package lifecycle; preserve malformed JSON denial. Update production gate and documentation source checks to require signed mounted modules rather than retired compiled GlusterFS route.
- 75/90 static-free, 15 bridges, 280/284 admitted roles. Exact r470 CI pending. Source-bound readiness evidence still stale (rust-server/Cargo.toml); do not refresh hashes without requalification. No production qualification or release.

## r469 — retire NFS, SMB and GlusterFS static mounted bridges on development branch

- Central signed-only mounted provider policy covers GPFS, NFS, SMB and GlusterFS. Deny former generic, mounted archive, typed metadata and scheduler routes; cluster requires guarded signed provision and never falls back. Read-only planning and mount probes remain.
- Genuine network protocol lab now exercises signed FULL/INC, exact-file and encrypted archive operations, plus typed PAX byte roundtrip and duplicate denial on the three newly retired providers. Old execution routes must explicitly reject. No claim of comprehensive remote metadata fidelity, physical fencing or production qualification.
- r468 repairs GPFS lab shell flow and expands signed archive fixture. r469 structural target 74/90 static-free, 16 bridges; 280/284 admitted roles. Exact CI pending; no READY/production promotion or release. Source-bound document evidence requires regeneration.

## r467 — retire GPFS static bridge on development branch

- GPFS provider-specific generic backup/restore and mounted archive entry points deny before provider I/O; unsupported legacy GPFS metadata remains denied. Legacy GPFS schedule requires pinned signed task; cluster always routes GPFS through guarded signed provision, no fallback. Planning/protocol probes retained read-only. Signed GPFS four data roles unchanged; exact GPFS CES NFS/SMB profile required. Historical six CLI verbs use explicit --signed-request and runtime flags.
- Genuine NFS/SMB compatibility fixture checks old static paths terminal, retains independent signed exact-file and FULL/INC tree tests, adds full encrypted archive B-Out/R-In, duplicate and wrong key/digest controls with real protocol. No native IBM Storage Scale CES certification. Exact CI pending; other unknown legacy external callers must migrate. Lustre historical guest still static; not retired.
- Structural count 71/90 static-free, 19 bridges; 280/284 admitted roles; historical scoped readiness unchanged, zero production-qualified. Document evidence remains stale, no release.

## r466 — signed PAX metadata reserved publication for seven mounted wrappers

- Add explicit reserved-directory-v1 and auto only on unsupported no-replace errors for authenticated PAX restoration; require private mount/parent and explicit exclusive writer attestation. New directory reservation, descriptor-checked child moves, no arbitrary existing-target rename fallback. Snapshot bounded root xattrs, restore owner/mode/ACL/xattrs/mtime, independent descriptor readback. Sibling completion marker only after root metadata and sync; partial/uncertain results retained. Root filesystem flags not certified in reserved mode. No atomic tree visibility claim. POSIX PAX candidate added.
- Mandatory signed genuine ext4 lab now checks root and file ACL/xattr, byte comparison, atomic and reserved metadata recovery and duplicate refusal using libarchive-tools, acl, attr. No real FUSE/remote root metadata qualification claim. Existing core legacy routes remain pending conversion and exact acceptance. 70/90 static-free; 20 bridges; no new retirement, production qualification or release.

## r465 — correct server runtime dependency

- r463 Azurite job 146320270413 and FTPS job 146320270299 failed compiling server: tempfile was dev-dependency only. Move already locked tempfile to runtime dependencies for private pinned cluster profile staging. No version or lockfile change. r463 signed mounted tree acceptance 47724745795 PASS; guarded integration test r464 not yet qualified. No bridge retirement or production qualification.

## r464 — exercise real signed checkpoint denial and quarantine uncertain cluster writes

- Mandatory actual mounted signed-worker integration test in existing genuine ext4 lab, using exact compiled test artifact and ephemeral signed fixture. Normal pinned execution of guarded request is rejected; test coordinator revokes before manifest, verifies store manifest count unchanged; then explicit positive authority verifies receipt, at least four forced checks, encrypted store integrity. Injected authority is not a PostgreSQL or physical storage fence test. CI not yet complete.
- For signed cluster failures leave fenced running record for existing expired-lease quarantine rather than ordinary failed status; no automatic retry. Conservative even for preflight failure. Legacy cluster execution still present for unconverted specs, no bridge retirement or production qualification. r463 callback timeout and 64 active coordinator service slots remain. Heartbeat/database connection I/O and independent atomic distributed write fencing remain limitations.

## r463 — cooperative coordinator checkpoints in signed filesystem workers

- New private invocation-scoped request/reply datagram channel, FD close-on-exec, sequence validation, sticky denial, explicit 1..60s checkpoint timeout (cluster default 5s), no lease token/DB credentials in worker. Bounded separate coordinator service slots (64); an unavailable callback cannot block service drop or worker checkpoint; a stuck callback retains its slot. Only exact digest-pinned mounted tree B-In may use guarded execution, request and channel must agree. Require forced checkpoints before success; deny absent channel before source access. Existing chunk-store pre-manifest guard calls retained, plus initial and post-verification check. Trusted code cooperative, not atomic distributed storage fencing or a guarantee against uninterruptible kernel I/O.
- Cluster filesystem spec accepts explicit signed {profile,module_sha256,timeout_seconds,checkpoint_timeout_seconds}. Operator runtime env MULTI_BACKUP_PLUGIN_DIR/POLICY/HOST; resolve authenticated recovery paths, exact profile provider/source/access, GPFS protocol and store ID checks; pin private profile bytes, preserve live lease and host/recovery path checks, rate cap, exact receipt. A present but invalid signed provision cannot fall back. Legacy spec without signed field still uses old path pending migration. No automatic retry or production exactly-once claim. DB heartbeat join and independent write fencing still pending. Three channel tests, missing channel and malformed cluster provision regressions.
- r462 12/13 CI green including signed mounted acceptance and Rust focused; documentation rejects stale evidence. 70/90 static-free; 20 bridges; no new retirement, production qualification or release.

## r462 — six historical mounted CLI verbs accept exact signed request mode

- backup, restore, mounted-backup, mounted-restore, metadata-snapshot-backup and metadata-snapshot-restore now have explicit signed mode using owner-only --signed-request plus module, module root, policy, host and timeout. Exact verb/operation/role/provider mapping, strict flags, verify receipt identity; any partial signed-runtime options fail closed and never fall back to static execution. No automatic mount/profile guessing or privilege broadening. Existing no-signed-option CLI mode retained pending migration of legacy lab and cluster callers. Eight filesystem providers affected; no full bridge retirement claimed.
- Extend real ext4 lab with historical restore verb through signed broker and negative wrong operation, missing runtime and mixed legacy flags. r460 signed mounted full archive acceptance 47722358670 PASS. r461 ordinary directory and repair tests pending. Strict documentation remains blocked by stale historical evidence. 70/90 static-free, 20 bridges; no promotion.

## r461 — ordinary POSIX directories and explicit parity recovery in signed tree module

- Add local_directory profile option only for POSIX tree backup/restore. Require independently attested stable/exclusive directory, exact descriptor mount/source/type/access, allow RW stable local source without pretending kernel RO, reject nested mounts, overlapping paths and same-device different-mount alias. Same-mount disjoint sibling directories permitted for local source/store/target. Existing remote exact mount RO/RW checks unchanged.
- All eight tree modules support explicit repair_before_restore option, authenticated parity repair only after failed verification and recheck before publication. Receipt reports opt-in, not proof repair was necessary. No implicit repair or overwrite. Add genuine ext4 signed ordinary sibling roundtrip and negative controls for overlap, duplicate and absent attestation to mandatory mounted lab.
- Legacy scheduler/cluster paths and metadata fallback parity remain unresolved. No complete bridge retired; 70/90 static-free, 20 bridges; 280/284 admitted roles. Exact CI required; no release.

## r460 — harden mounted archive publication and mandatory signed roundtrip

- Do not use archive extractor's ordinary final rename against a requested restore name. Extract only within a new private owner stage on the actual destination filesystem; verify full descriptor-bound tree, then explicit RENAME_NOREPLACE between pinned stage and destination parent, sync and recheck identity. No cleanup of final target, retain private stage on error. Add ciphertext SHA to signed B-Out receipt for pinned recovery.
- Extend existing genuine ext4 signed mounted laboratory to exercise full archive B-Out/R-In with signed package install, independently measured SHA/length, completion marker, wrong digest and duplicate refusal, byte-identical plaintext and existing empty target denial. No remote protocol simulation or qualification claim. Exact CI required. Static bridge count unchanged pending local directory/cluster and metadata publication parity.

## r459 — mounted filesystem shared archive and PAX migration candidates

- Eight signed mounted wrappers share archive-backup-v1 B-Out and archive-recover-v1 R-In. Exact role-bound mount profiles; source and exclusive writer attestations; local encrypted staging separate from mount and key, create-only remote ciphertext then independent SHA/length readback then checksum marker, pinned recovery through local ciphertext and authenticated extraction. Actual transfer-byte telemetry and optional rate limit; no atomic multi-object claim.
- Six network filesystem wrappers additionally share metadata-backup-v1 / metadata-restore-v1 for the existing typed filesystem-metadata/<provider>/snapshot.tar full store format, ACL/xattr/fflags/numeric-owner bsdtar, timeout foreground in signed broker group, bounded descriptor inventory, authenticated chunk read lease, measured restore bytes, private retained stage and strict RENAME_NOREPLACE. No metadata parity claim on unsupported clients; no weaker fallback. POSIX ordinary directory, GPFS metadata (previously unsupported), remote reserved metadata publication, cluster lease integration and positive exact tests remain separate. Existing static paths retained until parity; no full bridge retirement claimed.
- Quote FC CI run scalars containing Rust namespace separators to repair YAML syntax introduced in r458; Rust focused 47720579308 and independent virtual-storage 47720579418 PASS on r458. Strict documentation evidence gate remains blocked by changed pinned web source. 70/90 static-free, 20 bridges; no new qualification, no release.

## r458 — migrate FC positive regression to independent module

- Exact r456 Rust focused 47719412317 and FC preview job 146303318743 failed because core test still called retired static positive FC restore. Preserve valid authenticated fixture in core as terminal denial/no mutation test. Move positive age roundtrip (correct/wrong identity, exact bytes, duplicate denial, unrelated image denial) to independent FC module adapter test; mandatory SAN workflow runs module topology tests, age offline test and ignored raw-writer test from actual module, not removed core. No physical FC or full signed-package qualification claim; exact CI required.
- r456 real LVM job 146303318957 PASS and PBS laboratory 47719412438 PASS. Documentation gate 47719412218 correctly rejects changed pinned web source; no stale evidence pin overwritten. r457 PVE/PBS structural retirement unchanged: 70/90 static-free, 20 bridges; historical scoped readiness only; no production qualification.

## r457 — retire PVE and PBS execution bridges on development branch

- PVE data/media/archive and PVE/PBS direct guest core implementations terminal compatibility types; seven legacy CLI names now translate to signed requests only, requiring explicit --module-root, --policy, --host, --timeout-seconds. Existing PBS data tombstones unchanged. No ambient fallback. Signed PVE data adapters return original provider receipt nested for alias JSON compatibility. Scope is structural, not field acceptance; old field procedures must supply approved runtime before execution.
- PVE remote vzdump launch extracted from static inventory to signed proxmox module, fixed single-guest inventory/confirmation, no prune/remove, no redirects, bounded HTTPS timeout, UPID only (archive_verified=false), explicit local b-in-vzdump capability separate from B-In; deny service/scheduler and wrong provider/role. r-out-guest remains separate. Core read-only PVE/PBS inventory and status remain available; core POST removed. Tests for privilege separation and malformed launch. No automatic retry after uncertain provider response.
- 70/90 static-free providers (20 bridges), 280/284 admitted roles, 160/284 historically scoped READY, 90 historical expansion Preview, zero production-qualified. Structural cutover on development branch before genuine hypervisor field acceptance; production blocked. Shared evidence source pins remain stale, require independent revalidation. Filesystem ACL/xattr and cluster lease parity still unresolved; no filesystem bridge retired in this batch.

## r456 — retire FC static execution and move PVE/PBS guest candidates into signed modules

- Remove operational FC core implementation and three remaining legacy CLI dispatches. Terminal typed compatibility API only; signed SAN module retains all four data roles and explicit local blank-LUN raw recovery with r-out-raw approval. Historical signed synthetic/topology/raw-stream tests exist; no physical FC fabric certification. New structural checks and valid-confirmation terminal denial test. Exact CI required; physical field procedures must use signed runtime.
- Add module-local PVE and PBS guest-restore-v1 R-Out candidates, explicit separate r-out-guest policy approval, denied for pinned server/scheduler and wrong provider/role. Root-only, no force, exact target confirmation, no start, stopped/onboot checks retained, fixed executable paths and bounded per-helper operation_timeout_seconds default 300. Static guest paths remain for genuine field acceptance; direct new guest boot/content not certified. Existing data roles unchanged; policy regression tests.
- 68/90 static-free providers (22 bridges), 280/284 admitted roles, 160/284 historical scoped READY, 90 historical expansion Preview, zero production-qualified. Structural retirement is not production certification. Shared evidence pins remain historical and stale; no main merge or release.

## r455 — restore hardened HTTP admission contract

- r453 seven failed workflows; checked MongoDB, FTPS, Dovecot, OpenSSH and Azurite job logs all report hardened server expected 422 got 400 after r452 introduced a second preflight confirmation check. Preserve old semantic 422 for a validly formed but missing/unprovisioned or stale task confirmation, keep 400 for malformed invocation, 403 for authorization, 409 for replay/busy. Both preflight and execution call one confirmation validator, execution still re-reads configuration and verifies request/module pins. No worker launched on early rejection; audit failure recorded. Existing independent acceptance assertions unchanged. Extend unit test for valid, wrong, unknown and changed revision. Exact CI required.
- No new bridge retirement, production qualification or replacement of historical evidence pins. Includes r454 partitioned telemetry and bounded lock waits; no full-task or all-provider certification.

## r454 — finite storage contention and partitioned current-task telemetry

- Introduce configurable local lock and bandwidth-reservation deadlines via MULTI_BACKUP_LOCK_TIMEOUT_SECONDS (default 30, range 1..1800). Signed broker propagates bounded operator value, no larger than task deadline. Replace four blocking exclusive acquisitions in encrypted store and bound shared upload quota waiting without stealing leases or loosening aggregate rate. Kernel-blocked filesystem I/O and worker-tree cleanup remain separately constrained; no guarantee of interrupting uninterruptible I/O. Two regression tests.
- Fixed parallel plan (up to 256 unique, nonoverlapping partitions) uses atomic cumulative counters, rejects regressions, overflow and out-of-range values, nonblocking aggregate emission; no synthetic job completion. Three tests include parallel workers, exact reads, forward-only staging/publication phase transition. AFS and iCloud signed read roles now measure both required independent reads as distinct work partitions, preserve sequential authority and digest checks. Eight mounted tree adapters report reserved-publication bytes using descriptor-checked staged total; staging and publication separate, exact byte/file count before completion marker. Unknown final verification remains indeterminate; full task-wide and cluster totals not claimed.
- All shared source pins remain historical and unchanged; exact revalidation required. No bridge retirement or promotion. r453 CI still largely queued at checkpoint.

## r453 — live measured phase progress supersedes historical estimates

- New optional invocation-scoped numeric datagram channel, separate from diagnostics and receipts, nonblocking sender and bounded receiver drain, close-on-exec before module load, no user payload or paths. No change to signed task authority or receipt verification. Fixed cumulative byte counts, monotonic totals, recent rate smoothing, stale ETA suppression after ten seconds without progress. Historical estimates disappear as soon as current telemetry is available; distinguish measured phase % and ETA from unknown whole-task work. Finalizing is indeterminate; only terminal verified success sets job 100%.
- Instrument signed PBS/PVE source readers and shared authenticated chunk-store restore payload, including mounted tree staging. Counts reflect actual source read or restored chunk write, not inferred time. Unknown remaining parity, publication, and verification work is not fabricated. Parallel providers must aggregate unique current work before reporting, not add overlapping samples. Other provider phases, full multi-phase totals, cluster/web jobs still pending.
- Added three core regressions (numeric wire isolation, rate/stall, inconsistent counts). Exact compilation and acceptance pending. r452 shared source changes already invalidate historical expansion evidence; r453 preserves pins unchanged and cannot pass readiness gate until independent exact revalidation. No promotion or bridge retirement.

## r452 — configurable operation deadlines and live web task timing

- Add Linux bounded helper capture with monotonic 1..1800s configurable operation deadline, nonblocking stdout, byte cap and bounded direct-child cancellation; retain outer worker process group for descendant cleanup. AFS metadata commands and mounted-tree mount inventory (eight signed filesystem modules) use it; AFS/iCloud age and rclone helper deadlines configurable (default 60s), GNU timeout foreground to avoid escaping broker group. Legacy scheduler lock_timeout_seconds default 30s with bounded try-lock and RAII release. Existing signed task total timeout 1..1800s unchanged. Kernel uninterruptible I/O and other legacy helpers are not globally solved.
- Local signed web task API adds live process-local running state, monotonic elapsed and deadline countdown, median completed duration for exact revision as historical ETA; no fake work percentage, no ETA on first run or after exceeding estimate; success alone shows 100%. Durable journals retain revision and duration; old records remain readable. UI polls independently once per second with bounded fetch, per-task historical estimated percentage where available, indeterminate otherwise; verified success alone is 100%. Active invocation is recovered from server task list after refresh, with stale-state warning. Cluster and other task types, measured byte progress, configuration editor and full restart recovery remain pending.
- Core/web shared evidence change: server dynamic_inventory.rs and app.js are source-pinned for all 53 expansion providers. Historical pins intentionally preserved; strict gate must reject stale evidence until exact source revalidation or honest downgrade. No new promotion or bridge retirement. 67/90 static-free, 280/284 admitted, 160/284 historically scoped READY, 90 historical expansion Preview, zero production-qualified. Do not release this revision before revalidation.

## r451 — shared descriptor-pinned persistent write attempt journal

- Harden the four still-unadmitted AFS/iCloud write role candidates with a shared module-local journal. Persistent ext4/XFS/Btrfs on separate device from RAM; owner-private canonical directory, descriptor and mount identity, exclusive non-following claim creation, sync claim and directory before provider I/O; no retry on ambiguity. Completion after readback and authority recheck, exact claim content/identity validated. Existing iCloud case-folded claim key/record format retained. AFS adds required exclusive writer attestation and journal per isolated namespace, with no distributed fencing claim.
- Four shared regression tests (run in both modules): ambiguous/casefold retry, symlink/tamper rejection, journal path replacement, concurrent claim race. Add iCloud authority-loss regression; retain existing tests. No write role admitted or legacy route removed until exact live provider evidence; four missing admissions remain AFS/iCloud B-Out/R-Out.
- 67/90 static-free providers, 23 bridges, 280/284 admitted roles, 160/284 historical scoped READY, 90 expansion Preview, zero production-qualified modules. r450 laboratories still running at checkpoint. New exact CI required.

## r450 — bounded signed tree payload transfer across eight mounted providers and PBS/PVE parity

- r449 signed scheduler real acceptance 47715071812 PASS, focused Rust 47715071850 PASS, signed package lifecycle 47715071869 PASS. Documentation still running at checkpoint.
- Signed tree B-In and R-Out now accept optional max_transfer_bps on POSIX, NFS, SMB, CephFS, GlusterFS, Lustre, SSHFS and GPFS. Validate >=1024 before any mount/store access, pass cap to encrypted chunk-store payload reader/writer, and share a single write budget across recursive reserved-directory publication. Separate staging and publication phases; not an aggregate link/verification traffic limit. Preserve exact mount attestation, no-replace semantics, private stages, independent readback and completion marker. Extend existing byte/collision tests with bounded copy and new invalid-cap regression across both tree roles. Actual laboratory requalification required.
- PBS signed offline R-Out adds max_transfer_bps, using restore_many_limited; validate caps for all four PBS and PVE roles before profile/target/provider I/O (same minimum as core). New module regressions. Legacy bridges and direct guest creation unchanged. No promotion or production certification.
- Counts 67/90 static-free, 23 bridges, 280/284 admitted roles, 160/284 historical scoped READY, 90 expansion Preview, zero production-qualified modules. No main merge or release. New exact CI required.

## r449 — explicit signed scheduler unlock and bounded OAuth device polling

- r448 full operational documentation and release assembly PASS (47711019754), trigger PASS; Rust focused 47711019766 failed 273 passed/1 failed/2 ignored at signed_scheduler dependency_completion_requires_current_revision with WouldBlock. Replace file-close-only lock release with private RAII guard explicitly unlocking the open-file description, as in r440 module lease. No retries or weakened acquisition; journal transaction still exclusive, uncertainty remains latched. Two regression tests for retained duplicated descriptor and failure-path release; exact CI must confirm suspected fork inheritance cause.
- Extend interactive-auth with bounded device authorization polling: default five seconds, provider interval, one in-flight poll and exact per-poll ticket, slow_down plus five seconds, exponential timeout backoff, terminal denial/expiry, binding/monotonic expiry and restart invalidation. Generic callback cannot mark a device flow verified. Five tests; trusted adapter must independently validate provider and token response; no device codes/tokens stored, no live provider transport or user-facing integration yet.
- 67/90 static-free, 23 bridges, 280/284 admitted, 160/284 scoped READY, 90 expansion Preview, zero production-qualified modules. No production promotion, no bridge retirement or main merge. Exact r449 CI required.

## r448 — OAuth PKCE correlation and strict SAN preflight

- r447 Rust focused, real iSCSI and trigger policy PASS; all 16 new tests and eight PDF generation/layout steps passed, but the documentation gate failed on a literal string check for generic FC write_blank. Recognize actual declaration names with ordinary/generic syntax, preserve exact per-unit expected operations and add five positive/negative tests. Move compiled catalog and exact evidence/structural preflight ahead of expensive PDF generation; retain final publication checks.
- Extend volatile interactive-auth lifecycle with independent random OAuth state (HMAC verification), S256 PKCE, transient zeroized verifier, exact binding, one-shot callback claim, expiry and cancellation. Prevent provider-verified bookkeeping before OAuth callback claim; no verification or grant implied by callback. Add four tests including RFC 7636 vector. Provider endpoint/issuer verification, actual token exchange, device flow, secure credential storage, scheduler/IPC/UI remain pending. No new dependencies or change to provider execution paths.
- No new bridge retirement, production qualification or release. 67/90 static-free, 280/284 admitted, 160/284 scoped READY, 90 expansion Preview, zero production-qualified modules. Exact r448 CI required.

## r447 — interactive authentication lifecycle and early evidence consistency

- Add native in-memory, bounded interactive-auth lifecycle with cryptographically random challenge identifiers, exact principal/job/provider/role binding, monotonic expiry, duplicate prevention, cancellation, single-use completion and restart invalidation. Stores no secrets and returns no authorization grant. Six unit tests. Provider-response verification, token vault, authenticated IPC, scheduler/UI integration, real OAuth/MFA acceptance and restart-safe job checkpoints are still pending; no usable MFA flow or unattended claim.
- Extract strict Preview cross-manifest checks and add ten regression tests, executed before expensive document rendering, including stale fields, missing/duplicate providers, wrong origin/roles and attempted production upgrade. Existing strict evidence and release gates remain mandatory.
- No changes to the 211 explicitly pinned evidence paths found in the current expansion backlog; exact new CI required. No bridge retirement or promotion in this revision. 67/90 static-free providers, 280/284 admitted roles, 160/284 scoped READY, 90 expansion Preview, zero production-qualified modules. No main merge or release.

## r446 — synchronize migration Preview references after exact-source revalidation

- r445 documentation run 47663579255 failed in check-dynamic-migration.py, after 22 scoped readiness tests passed and the 90-provider/284-role catalog check passed. All 28 Preview provider labels (90 roles) still referenced old evidence after r444 reconciliation. Copy only basis/source_commit/run_id/job_id from the authoritative reconciled backlog, retaining identical roles, evidence basis and non-production flags. No runtime or qualification scope change; strict gate remains intact. Exact r446 CI required.
- 67/90 static-free providers, 23 bridges, 160 scoped READY including 66 expansion roles, 90 Preview expansion roles, 0 production qualified. MFA remains planned, 70 post-RC providers. No RC publication or main merge.

## r445 — gate release collection on all eight stamped PDFs and complete roadmap

- r444 independent audit 47663181128/146125137739 PASS, all 156 historical source pins match and all 156 roles revalidated against exact r440 successful job logs. No new promotion. r444 documentation workflow 47663181216 still running at checkpoint.
- Release collector now verifies actual first-page visible build/date metadata for every current PDF with PyMuPDF, rederives expected identity from exact checked-out Git source, verifies manual stamped raster fingerprint, requires matching layout audit, roadmap and both brochure manifest checksums. Collects all six manuals and both brochures plus both manifests and audit, no overwrite. New negative cases for stale build, missing/mismatched brochure, missing audit, invalid footer and roadmap count. Metadata fixtures mock only the actual renderer/source identity; real artifact assembly invokes the real checks with a PDF-capable environment. Release workflow provisions PyMuPDF in a dedicated venv. No publication or stable authorization.
- Current 90/284 candidate roles, 280/284 admitted, 67 static-free, 23 bridges, 160 scoped READY including revalidated 66 expansion roles, 90 Preview, 0 production qualified. Post-RC 70 planned / 154 proposed roles, MFA still planned. No runtime source changed; the r440 exact source-bound evidence remains reusable.

## r444 — reconcile every existing expansion role against exact completed r440 labs

- r443 read-only audit 47661861988 independently revalidated 94/156 roles, with report artifact 15993196511. Remaining 52 Preview roles had successful exact r440 jobs with Actions `##[group]Run` step headers, which were not recognized by the log parser; manually checked actual GCS/native-cloud/mounted-family job log lines (146111494611, 146111495123, 146111495801), including the exact native-cloud role-boundary test success. Signed Linux module matrix 146111495932 previously validated. The remaining 10 scoped roles (raw-disk, Redis, etcd, LDAP, libvirt) have exact r440 positive native and per-role hardened server markers, manually verified, with explicit limitations appended in the actual native log lines. Preserve those full markers, never accept arbitrary suffixes. Fix step-header parser and regression tests.
- Reconcile 53 records / 156 roles: 66 scoped READY and 90 Preview, same roles, same scope, no promotion. Verify each required pinned file, plus broker and dependency manifests/locks, identical between r440 evidence commit d18acc6d2211e17858cafafd2fd0c443a9d41c71 and r443 current tree. All referenced workflow runs successful and exact r440; record run/job/attempt/commit. Strict gate and independent repeated audit still required on r444; no production qualification. No runtime source changed, no lab rebuild needed solely for evidence metadata.
- r443 all eight PDF render and provenance tests passed before stale evidence gate. New r444 docs and audit triggered. 90/284 current providers/roles, 67 static-free, 23 bridges; historical scoped READY total 160, Preview 90. Post-RC 70 planned and MFA planned. No RC publication or main merge.

## r443 — mandatory first-page build/date provenance and evidence log retrieval fix

- Owner requires date and application build at bottom of first page of all documentation. Shared source-derived footer across all six current native manuals and two brochures (IT/EN), including future catalogue pages: document generation UTC date, native version + development revision, source commit UTC date and Git prefix. Full identity in both manifests. Original approved cover artwork remains unchanged in source bundle, proportionally fits above an 8 mm band; no crop or distortion. Verify visible footer and unchanged area above band; retain original cover verification and stamped fingerprint. Standalone current user guide also stamps when not reserving cover. Historic PDFs remain historic.
- r442 online evidence audit failed because gh refused ANSI escape sequences in job log response (not a failed native backup). Capture log bytes privately with --allow-escape-sequences and retain exact marker checking, no output of raw logs. Re-run pinned r440 audit; authoritative evidence not changed. r440 28/29 PASS; historical qualification gate remains open. Current 90/284 roles, 67 static-free, 23 bridges, 160 historical scoped READY, 90 historical Preview, 0 production qualified; post-RC 70 planned, MFA planned. No release or main merge. Exact PDF/qualification CI pending.

## r442 — trigger read-only exact-source reconciliation of r440 after full CI completion

- r440 completed 28/29 PASS; only historical qualification evidence gate failed, after successful rendered manuals/brochures. Explicit evidence request pins d18acc6d2211e17858cafafd2fd0c443a9d41c71. Existing read-only auditor checks all 53 expansion providers, native/server job log markers, exact blobs and dependency pins. No change to authoritative backlog until independently reviewed complete candidate exists. Audit workflow now also accepts a repository-pinned SHA on the integration branch push, without write permission or publishing. Report candidate records append exact revalidation run/job references while preserving scope.
- r441 identity and MFA planning remains unchanged. 90 current providers / 284 roles, 67 independent / 23 bridges, 160 historical scoped READY / 90 historical Preview, 0 production qualified. 70 post-RC planned providers / 154 proposed roles, 11 shared capabilities. No main merge or RC.

## r441 — identity provider roadmap and shared interactive MFA requirements

- Owner requested Bitwarden, Vaultwarden, privacyIDEA and similar products separately; add 25 distinct post-RC modules (tranche 7, target 0.5.0), 50 proposed roles; 70 planned post-RC modules / 154 roles, 160 total roadmap providers / 438 roles. All planned, no admission or qualification. Feasibility gates for vendor-locked or hardware-bound credentials. No promise of unsupported backup or extraction.
- Shared interactive MFA/OAuth broker is now an explicit planned RC foundation for affected existing routes, not a new provider. Document state machine, secure tokens, external browser/PKCE, device flow, scheduler waiting/expiry and safe restart/checkpoint, audit/RBAC and protected IPC. No MFA bypass; no production or unattended claim before tests. 11 shared capabilities total.
- All six manuals and both brochures include full 160-ID catalogue; brochure gains fifth identity/MFA page; first 90 matrix stays unchanged. Exact-source PDF rendering and qualification checks retained. No actual implementation or revalidation of new identity modules yet. Current RC remains 90/284; r440 iSCSI and focused Rust PASS, docs rendering PASS but historical evidence gate fails. No main merge or RC publication.

## r440 — retire final static iSCSI provisioning and explicitly release package leases

- r437 24/26 PASS, one cancelled docs, one focused test failed with WouldBlock at immediate exclusive lock after successful dynamic execution. Real signed iSCSI 47656364775 PASS, LVM2 47656364840 PASS, exact reusable module contract 47656364552 PASS. r438 6/7 PASS including all four additional labs and offline evidence reconciliation, docs historical source gate still fails.
- Retire last iSCSI static TGT operation and remaining static mount attestation. Compatibility types only; actual signed provisioning sole path, valid-target static denial before lab creation. No remote SAN qualification.
- Lease wrapper explicitly unlocks flock open-file description on Drop, including error paths; protects against transient inherited file descriptors delaying release after concurrent fork. Regression clones descriptor, verifies exclusive denial while live and immediate acquisition after drop. No retry or relaxed lock acquisition. Root cause plausible; exact CI still required.
- Counts 284/284 candidate roles, 280/284 admitted, 67/90 static-free candidates, 23 bridges, 160/284 historical scoped READY, 90 historical Preview, 0 production qualified. Separate roadmap 45 planned / 104 proposed roles and 10 shared capabilities remains unchanged. Broker/CLI source pins change, renewed evidence required. No RC or main merge.

## r439 — approved 45-provider post-RC roadmap and visible future catalogue in all manuals and brochures

- Owner approved all 45 proposals and 10 shared capabilities on 2026-12-06, plus explicit coverage of every planned plugin in all six bilingual manuals and both brochures. Tranches 4–6 target 0.2.0/0.3.0/0.4.0, 15 each, 104 proposed roles, 135 providers / 388 total proposed roles; current RC denominator unchanged (90/284). All future modules planned only, signed independent dynamic architecture, no broker admission or static bridges. Vendor API, edition and physical lab verification mandatory.
- Canonical JSON and readable roadmap with design, acceptance and exclusions per provider; shared capabilities distinct. User/server manuals add future tables, architecture also includes full current 90-ID inventory; brochure adds separate fourth page for all 45 names/IDs and 10 capabilities. Role definitions precede brochure matrix. PDF checks require all 135 IDs in every handbook, all future IDs in brochure, existing 90-cell matrix retained. Source manifest adds separate planned counts. Draft brochures now render before qualification gate, never published on failure. Approved covers unchanged.
- Development counts unchanged: 284/284 candidate roles, 280/284 admitted, 66/90 static-free candidates, 24 bridges, 160/284 historical scoped READY, 90 historical Preview, 0 production qualified. No new plugin implementation/qualification or RC publication. Exact rendering CI pending.

## r438 — exact-source expansion evidence reconciliation and missing lab coverage

- r437 initial acceptance remains queued/running, including real signed iSCSI and post-retirement LVM2. No premature static retirement. r436 iSCSI legacy-path acceptance PASS; LVM2 r436 superseded/cancelled, r437 repeats.
- Add read-only reconciliation tool: collect successful trusted-repository push/dispatch run/job/attempt metadata, compare every pinned file plus broker and dependency manifests/locks with target Git tree, require exact native and hardened server log markers and separate signed matrix where applicable. Preserve original roles, scopes and limitations; no promotion. Missing evidence yields unresolved, never rewrites authoritative backlog. Candidate JSON only when all 156 existing roles revalidate through existing strict gate. Offline audit and negative tests; workflow uploads only audit/candidate artifacts, does not publish.
- Activate rsync/OpenSSH and genuine Ceph RGW/RADOS workflows on current branch and ensure removable media and ZFS/Btrfs labs trigger for broker changes. Other r437 exact code tests may be reused only when all required source blobs match. The existing r423 reusable module-contract caller is retained. No code change to broker/providers in this revision to avoid unnecessary full revalidation churn.
- Counts unchanged: 284/284 candidate roles, 280/284 admitted, 66/90 static-free candidates, 24 bridges, 160/284 historical scoped READY, 90 historical Preview, 0 production qualified. Manual terminology/layout already passed r435; source qualification remains blocked. No main merge or RC.

## r437 — signed local iSCSI TGT provisioning candidate

- Migrate local TGT new-LUN recovery into the signed SAN module with explicit local r-out-raw approval and exact NEW-LOCAL-TGT confirmation. Keep legacy provisioning until exact real acceptance. Root-private backing directory, distinct source IQN, create-only backing, pinned target inventory and descriptor, full blank check, exclusive block descriptor through readback, retention lease, throttled write/readback and no automatic target deletion after ambiguous failure. Local loopback only, no remote fabric or CHAP/multipath qualification.
- Genuine iSCSI lab now exercises denied ordinary approval and wrong confirmation, signed successful local provisioning, independent backing bytes and duplicate denial. FC physical qualification remains open; LVM retirement awaiting exact CI.
- Counts unchanged from r436: 284/284 candidate roles, 280/284 admitted, 66/90 static-free candidates, 24 bridges, 160/284 historical scoped READY, 90 historical Preview, 0 production qualified. No production promotion or main merge.

## r436 — retire final LVM provider execution and preserve signed FC-backed profile scope

- r434 final 29/32 PASS, 3 superseded/cancelled, no failures. Genuine LVM2 signed raw and four-role acceptance 47654599987 PASS. r435 real NVMe 47655401762 PASS after complete retirement, and real iSCSI 47655401714 PASS; 10/13 successful, 2 running, documentation gate fails on historical exact source evidence after successful PDF generation and layout/terminology check.
- LVM static snapshot, image, new-LV and two FC+LVM aliases terminal; core compatibility types only. Signed LVM retains local/cluster-local new-LV recovery and FC-backed profile support, not physical FC qualification. Require actual valid-target retirement denials, positive signed roundtrip and no overwrite. New exact CI pending. No changes to FC raw static path.
- Counts: 284/284 candidate roles, 280/284 admitted, 66/90 static-free candidates, 24 bridges, 160/284 historical scoped READY, 90 historical Preview, 0 production qualified. Expansion historical evidence stale; no silent rebind, main merge or RC.

## r435 — define the four backup and restore roles before use and retire the last static NVMe operation

- Shared bilingual glossary before the table of contents in user, server and architecture handbooks (six PDFs); four full English names plus localized operational meanings and direction relative to Multi Backup. Extend introductory user content, preserve approved covers and add rendered PDF first-occurrence check including cover/index. Render and check draft PDFs before strict evidence gate so failed qualification still permits inspection of failed-only artifacts; publication remains blocked until all existing strict checks pass. No claim that PDFs have been rebuilt yet.
- Exact r434 81ebed7e0559b15c251625bd6b5633c1b219955a NVMe/TCP run 47654600004 job 146098009972 PASS genuine signed raw namespace restore and four signed roles. Exact r434 real LVM2/FC workflow 47654599987 PASS (FC synthetic only). 21/32 completed PASS, 6 in progress, 5 queued at last inspection. Retire remaining static NVMe raw recovery and core transport implementation; compatibility types/methods terminal, all five old operation names reject, signed module only. Add actual valid-confirmation retirement denial before signed raw lab, update bilingual workflows and migration manifest. Keep legacy admission alias for already-approved module, not execution bridge. No FC physical qualification. No LVM raw retirement in this batch.
- Counts: 284/284 implemented candidate roles, 280/284 admitted, 65/90 static-free candidates (new NVMe), 25 remaining bridge providers, 160/284 historical scoped READY, 90 historical Preview roles, 0 production-qualified modules. Exact new CI required. Expansion evidence stale; no silent rebind, main merge or RC.

## r434 — explicit local raw recovery authority and signed FC/NVMe/LVM candidates

- Exact r433 NVMe/TCP 47653966525 PASS after static image retirement; remaining workflows running at initial inspection.
- Introduce local administrator-only approval capability r-out-raw (not a manifest role). Existing approved R-Out stays offline-only; broker checks raw operation against explicit approval before worker launch and again after policy reload, denies pinned service/scheduler raw requests. Signed NVMe blank namespace, FC blank LUN and fresh local LVM LV recovery now have independent module-local candidates; preserve preflight, exact target confirmation, exclusive descriptor, full blank check where applicable, authenticated readback, retention/GC lease. Existing static raw routes retained pending exact acceptance. iSCSI target provisioning remains separate; no FC fabric qualification.
- Real NVMe/LVM labs now test denial without extra approval, wrong confirmation, successful signed raw recovery and duplicate/nonblank denial. Unit tests for policy capability and existing FC synthetic raw writer. No production promotion; signed module trusted code is not an OS sandbox.
- Counts unchanged: 284/284 implemented candidate roles, 280/284 admitted, 64/90 static-free candidates, 26 remaining bridge providers, 160/284 historical scoped READY, 90 Preview roles, 0 production-qualified modules. No main merge or RC.

## r433 — retire four static iSCSI and NVMe image operations

- Exact r431 04328819b99e4279cb7992aa3f71ad2920037563 real iSCSI 47653297551 and NVMe/TCP 47653297367 PASS including signed snapshot import, offline image, separately exercised raw recovery using signed input, archive roles, and negative controls. r432 CI remains pending; LVM2 not yet accepted on the new path.
- Remove operational static iSCSI and NVMe image import/offline recovery bodies, preserve terminal source-compatible entrypoints and explicit CLI retirement errors. Preserve distinct local TGT new LUN and blank NVMe namespace restore paths, kernel transport identity helpers and signed modules. Add mandatory no-side-effect retirement checks to genuine and synthetic signed SAN labs, structural migration gate and bilingual operations catalog. No changes to raw block writer admission.
- Counts unchanged: 284/284 implemented candidate roles, 280/284 admitted, 64/90 static-free candidates, 26 remaining bridge providers, 160/284 historical scoped READY, 90 Preview roles, 0 production-qualified modules. Four fewer operational static image entrypoints, but two distinct raw bridges remain. No production promotion, main merge or RC; exact new tests required.

## r432 — complete Proxmox signed transfer controls and activate genuine LVM acceptance

- r431 exact iSCSI and NVMe/TCP workflows still running at preparation. Do not remove the legacy image routes until exact signed replacement/interoperability acceptance; no cancellation of prior runs.
- Add branch-specific LVM2/FC caller of existing scoped SAN workflow, with NVMe duplicate disabled. It runs the real LVM lab and synthetic FC preview separately; no physical FC evidence.
- Proxmox signed four roles now accept optional positive max_transfer_bps: B-In throttled pinned reader, B-Out/R-In ciphertext transport budget, R-Out bounded output restore. Reject zero before any provider I/O. Use absolute native helper paths, sanitized environment and bounded command output. Verify the opened vzdump media inode/device, single-link status, length and timestamps before manifest publication. Ciphertext transport detects source and target identity changes and denies linked or preexisting files. Add unit and signed offline acceptance checks, not a genuine PVE hypervisor test.
- Counts unchanged: 284/284 implemented candidate roles, 280/284 admitted, 64/90 static-free candidates, 26 remaining bridge providers, 160/284 historical scoped READY, 90 Preview roles, 0 production-qualified modules. No main merge or RC.

## r431 — signed SAN snapshot inputs for genuine raw-target interoperability labs

- Exact r430 573e7d073e699c45e9c1276f1cf4943086c60ebf eight of eight triggered workflows PASS, including network filesystems 47651455359, signed mounted tree 47651455303, real CephFS 47651455339, real SSHFS 47651455341, Rust 47651455328, virtual storage 47651455329, signed package 47651455332, docs 47651455315. Regression closed in covered scope.
- Convert genuine iSCSI, NVMe/TCP and local LVM2 image acceptance (including the input backup consumed by separately tested raw-target creation) from static snapshot import/offline restore commands to an installed, explicitly approved signed B-In/R-Out module. Root-private fixture identity and policy, independent byte checks, wrong owner/mode/digest/device and writable source negatives as applicable. Preserve distinct raw restore commands for this interoperability acceptance; no raw writes added to the signed library. The second signed four-role archive lab remains mandatory. Exact new hosted acceptance required before terminal retirement of the six legacy image commands; no physical FC evidence.
- Counts unchanged: 284/284 implemented candidate roles, 280/284 admitted, 64/90 static-free candidates, 26 remaining bridge providers, 160/284 historical scoped READY, 90 Preview roles, 0 production-qualified modules. No main merge or RC.

## r430 — reclaim validated staging on rejected publication without touching the target

- Exact r429 c0dfe997936db0552aab0837fce21d844ae97970: six workflows PASS, CephFS pending at inspection; network filesystem 47650608965 FAIL all five jobs. Logs 146085539919 (SMB), 146085540157 (NFS), 146085540169 (GlusterFS) show successful genuine legacy recovery, four signed exact-file roles, full/incremental signed tree B-In and positive tree R-Out before final abandoned-cleartext-stage assertion. Strict atomic rejection on unsupported clients and concurrent reservation loser can leave validated private staging since r429; no claim that the exact stage origin was independently observed.
- Separate publication result from cleanup. On success or failure, after full initial stage validation, reclaim only the original pinned private staging copy after fresh mount, owner, identity and read-only bounded tree checks; never touch final destination. Missing staged tree allows only empty-stage removal, no destination traversal. Unknown or partially built stages remain private for explicit operator reconciliation. Preserve original publication error after successful cleanup; uncertain cleanup remains terminal. Add immediate no-stage assertion after strict atomic denial and another independent comparison of race winner bytes. Exact network lab rerun required.
- Counts unchanged: 284/284 implemented candidate roles, 280/284 admitted, 64/90 static-free candidates, 26 remaining bridge providers, 160/284 historical scoped READY, 90 Preview roles, 0 production-qualified modules. No main merge or RC.

## r429 — durable mounted-tree publication and bounded descriptor-checked cleanup

- Exact r428 8f2cf2f634ac2c9be5b9db31b368ab7cd624691b: six of six triggered workflows PASS, including real CephFS 47607695952 and PBS 47607695918, Rust 47607695946, virtual-storage 47607695944, package 47607695958 and docs 47607695921. Not the complete production gate.
- Shared signed mounted-tree implementation: validate ownership, exact mount IDs, regular single-link files, bounded depth/entry counts, reserved marker names and authenticated restored member count; sync every staged file and directory before atomic or reserved publication. Disarm outer recursive TempDir cleanup before restore, retain failed private stages, and remove only descriptor-checked same-mount staging content after verified success (atomic mode removes only the empty stage). Do not retry on uncertain cleanup after publication. Add regression tests for symlink/hardlink, reserved name, count and successful bounded cleanup.
- This hardens shared signed tree routes; does not retire legacy mounted archive/scheduler paths or establish metadata fidelity. New exact hosted signed mounted-tree and network filesystem CI required. Source-bound evidence not automatically promoted.
- Counts unchanged: 284/284 implemented candidate roles, 280/284 admitted, 64/90 static-free candidates, 26 remaining bridge providers, 160/284 historical scoped READY, 90 Preview roles, 0 production-qualified modules. No main merge or RC.

## r428 — retain failed recovery stages and eliminate blocked HA target leakage

- Exact r427 cbf8119a55346c80d783da77e4d81212e41ac2be: all six triggered workflows PASS (policy 47593785162, real iSCSI 47593785173, Rust focused 47593785199, real NVMe/TCP 47593785172, signed package lifecycle 47593785178, source docs 47593785143). This is not a full production gate.
- Shared local recovery publication across nine providers: disarm recursive TempDir cleanup before provider work, retain failed stages including provider errors and collision, check ownership and mount identity before chmod, reject extra staging objects, and remove only the empty pinned stage after a successful durable no-replace publication. Regression cases cover failure before provider return, extra stage members and collisions. Exact new Rust and package acceptance required; do not rebind evidence merely because r427 was green.
- HA placement returns only the primary and no actions on missing verified synchronous protection, as it already does for insufficient eligible nodes. Regression added; no physical fencing qualification.
- Counts unchanged: 284/284 implemented candidate roles, 280/284 admitted, 64/90 static-free candidates, 26 remaining bridge providers, 160/284 historical scoped READY, 90 Preview roles, 0 production-qualified modules. No main merge or RC.

## r427 — retire shared static SAN archive execution and close blocked-plan partial actions

- Exact r426 8/8 workflows PASS. PBS real 47592527562/145901959303 confirms four retired data operations and signed four-role acceptance. iSCSI 47592527570/145901959538, NVMe/TCP 47592527560/145901959335, local LVM2 47592527542/145901959481 PASS. Same SAN matrix verifies typed offline images for FC; no actual FC fabric. HA physical PostgreSQL test 47592527573/145901997536 PASS.
- Remove operational static block_archive implementation (eight old B-Out/R-In commands across iSCSI, FC, LVM, NVMe-oF) in favor of exact signed modules. Retain source-compatible terminal API tombstones and explicit retirement diagnostic. Native static snapshot paths and separate raw provision/restore paths remain; no loss of raw capabilities or claim that all four bridges are gone. Real signed labs become mandatory for hosted SAN archive acceptance; retain wrong identity, wrong key, duplicate, zero bandwidth, independent file comparison and actual mount loss checks. FC remains synthetic/negative only. New exact CI required.
- Prevent a blocked HA placement from leaking partial target or seed actions if eligible membership is insufficient; regression test covers failure after partial plan construction. Physical fencing still unqualified.
- 284/284 candidate roles; 280/284 admitted; 64/90 fully static-free candidates; 26 remaining providers with legacy operations; 160/284 scoped READY, 90 Preview, 0 production-qualified. No RC or main merge. Source-bound evidence pins unchanged.

## r426 — retire PBS static data execution, preserve transfer limits, repair HA integration

- Exact r425 8/9 workflows PASS. Genuine Ceph RBD 47589446663/145892105992 confirms all four static routes terminal and four signed roles with distinct CephX; actual PBS 47589446642/145892105769 passes four signed roles; actual iSCSI 47589446668/145892106249 and NVMe/TCP 47589446886/145892106082 pass signed four-role acceptance. Dynamic matrix 14/14 jobs, packaging and source docs PASS. Rust focused server integration failed because registered n5 was missing from test observations; add explicit ineligible n5 and prove missing observation blocks durable intent, with zero intent rows. Do not weaken HA safety.
- Replace legacy PBS native data code with terminal source-compatible tombstones for all four old CLI operations, preserve optional positive max_transfer_bps for B-In/B-Out/R-In. Actual vendor lab must verify old routes deny, signed positives, negative source catalog unchanged, no fallback. Distinct direct PBS-to-PVE VM/CT creation remains static Preview, not equivalent to age data recovery; no full bridge retirement count until that field path migrates. Existing protected PVE/PBS field script now uses exact approved signed PBS package and explicit root/policy; no automatic signing or self-hosted run.
- Add optional positive rate limits to signed iSCSI, FC, LVM, NVMe-oF B-In/B-Out/R-In, including throttled iSCSI snapshot reader, genuine SAN fixture tests. No raw target provisioning/mutation added to signed roles.
- 284/284 candidate roles; 280/284 admitted; 64/90 fully static-free candidates, 26 remaining bridge providers (PBS data operations now retired but distinct guest path remains); 160/284 scoped READY, 90 Preview, 0 production-qualified. Source evidence pins unchanged; no main merge or RC.

## r425 — shared atomic publication across nine providers and HA fail-closed decisions

- r424 Rust focused 47588399172, signed package matrix 47588399177, source-bound documentation 47588399179 PASS. All 90 Preview roles have valid exact source pins; no new READY or production promotion. PBS static baseline PASS; signed install probe rejected, investigate noexec tmpfs. Remaining r424 workflows still running at preparation.
- Unify SAN, virtual storage and service local recovery publication (RBD, PBS, Proxmox, GitHub, WORM, iSCSI, FC, LVM, NVMe-oF) in one shared implementation. Pin parent, stage and recovered mount IDs; reject nested mount crossings, symlinks, hardlinks and nonregular entries; bounded recursive file/directory sync; atomic no-replace publication. Retain suspicious private stage on validation error rather than traversing a possible foreign mount during cleanup. Add collision, parent replacement and nonregular member tests.
- HA decision model now denies promotion if any observed standby is potentially writable/unfenced, even when not selected; deny reconciliation actions when enrolled membership observation is incomplete. Add negative tests. Actual physical failover and fencing remain unqualified.
- iCloud read/write adapters use module-local config/path validation. Signed reads require new profile field ram_stage: canonical owner-private ramfs or tmpfs noswap, disjoint from inputs/output. Bound rclone invocation, fresh isolated RAM config/cache per read, verify RAM stage identity. Signed write admission stays denied; real Apple account and OpenAFS cell evidence unavailable.
- PBS lab uses private executable filesystem directory as broker TMPDIR, keeps /tmp noexec, exact direct ABI preflight with sanitized diagnostic. No production host protections weakened.
- r424 exact genuine RBD 47588399168/145888760598 PASS all four signed roles with distinct scoped CephX and independent bytes. Retire all four static RBD entrypoints with source-compatible terminal tombstones, preserve optional archive rate, require signed module in real lab, verify all old commands deny with specific retired reason and no side effects. Exact r425 new gate pending.
- 284/284 candidate roles; 280/284 admitted; 64/90 no operational static bridge; 26 remaining; 160/284 scoped READY; 0 production-qualified. No RC or main merge. Source-bound evidence pins remain unchanged.

## r424 — reconcile 90 Preview roles, correct real labs, isolate signed GitHub execution

- r423 30/33 workflows PASS; all 14 dynamic contract jobs and package matrix 47575950044/145852748397 PASS (180 packages, 560 negative dispatches), Rust focused PASS. Offline PVE/PBS exact byte recovery and no-replace 47575950036/145849177621 PASS. No production promotion.
- Reconcile all 28 experimental Preview providers (90 roles) with exact r423 successful native/guard/handoff markers and six-platform matrix. GCS uses r422 47574570710/145844835618 exact positive unit guard with all pinned source blobs identical to r423, plus r423 matrix. Only changed broker pin updated; source-bound role labels preserved, not READY. No blanket rebind.
- PBS genuine static baseline PASS, new broker lab failed missing /tmp fixture (Docker tmpfs copy). Copy into container layer and verify all three SHA256 hashes before execution. RBD genuine static baseline and signed B-In PASS; R-Out fixture passed unscoped pool/image confirmation instead of NEW-RBD:FSID:pool/image. Correct fixture, assert wrong confirmation leaves target absent; no write retry. New positive signed provider outcomes remain pending.
- Extract scoped GitHub execution into module-local code and separate fixed GitHub/WORM adapters, remove ambient credentials from signed GitHub path, bound API mutation response, stage verified GitHub output and WORM recovery with descriptor-pinned RENAME_NOREPLACE. Add local Git ref roundtrip and scope denial tests, no live GitHub account test. Static callers still remain, WORM transport shared.
- 284/284 implemented candidates, 280/284 admitted and last package-qualified, 63/90 no operational static bridge, 27 remaining, 160/284 historical READY; 0 production-qualified. No RC, no main merge.

## r423 — independent virtual-storage execution, bounded offline recovery

- Stack this revision on r422 in separate branch feature/r423-independent-virtual-storage; do not cancel r422 CI. Extract RBD, PBS and PVE provider execution into module-local implementations, split fixed provider adapters and retain only generic guards; PVE inventory API remains shared and old static callers remain pending migration. RBD explicit scoped Ceph credentials only and store GC read lease through import and independent readback. PBS absolute native client path; PVE generic bounded ciphertext transfer replaces AFS provider dependency.
- New descriptor-pinned private recovery stage with atomic Linux RENAME_NOREPLACE for all local RBD/PBS/PVE recovery operations, including offline images. Collision unit tests and signed offline PVE/PBS real encrypted-store fixtures. These are not live VM boot tests.
- Extend real disposable three-node Ceph RBD and vendor PBS datastore labs with installed signed four-role module, separate principal/profile, independent byte comparison and negative role, digest, credential and duplicate tests. No provider field claim until exact CI passes. PVE remains offline only pending a genuine hypervisor lab.
- Exact r422 HDFS 47574570727/145844835810 PASS both newly admitted writes with actual broker, independently read-back bytes, wrong helper/hash/key/confirmation and role/duplicate denial. All four HDFS jobs PASS. Exact r422 package/routing matrix 47574570741/145848051877 PASS 180 packages, 560 negative scheduler dispatches.
- Correct obsolete HDFS catalog-denial unit test (now requires exact signed approval, denies wrong role, no approval and revoked digest); AFS and iCloud denial unchanged. r422 six native reimport jobs PASS, reconcile 12 scoped READY roles (OpenStack, Hyper-V, Container, Registry, Bitbucket, IMAP) using exact successful logs and unchanged other pins. 90 experimental Preview role labels still have stale broker source pins; no automatic rebinding; await exact new six-platform matrix and provider lab evidence. Documentation validation remains intentionally fail-closed until these are reconciled. Reuse unchanged pinned dynamic-contract workflow through branch-specific caller.
- 284/284 candidate roles, 280/284 configured broker candidates (r422 signed HDFS lab and package/routing matrix PASS), 63/90 fully independent candidates, 27 remaining operational static bridges, 160/284 historical READY. No additional READY or production promotion; do not retire static callers until exact acceptance. No main merge or release.

## r422 — admit bounded HDFS signed writes and harden executable helper trust

- Exact r421 8161100bc0605a4c06332d3421556ae32622060d all five primary workflows PASS; HDFS 47542947204/145745085986 both native B-Out/R-Out direct pre-admission worker positive, independent Hadoop CLI compare, wrong key/hash/confirmation and duplicate refusal. Record historical source-bound package matrix 47542947203/145746732619 (180 packages and 556 negative scheduler dispatches).
- Admit HDFS four candidate roles through explicit signed local broker policy; do not retire static HDFS routes or claim READY. Root-owned non-writable canonical helper JAR, no task-owned executable, pinned bounded open-file digest, no symlink/hardlink. Convert hosted lab to genuine signed broker install/execute, negative untrusted helper, digest, cross-role, existing negative cases. Candidate package matrix must now cover 280 roles/arch and 560 negative dispatches; no production signing or positive scheduler claims.
- Broker source change invalidates exact scoped source pins for openstack, hyperv, container, registry, bitbucket, imap (12 historical READY roles); repeat genuine tests before rebinding. Add missing dedicated Hyper-V broker trigger. Last verified READY remains historical 160/284; exact-current evidence pending. 63/90 independent candidates, 27 bridges, 284/284 implemented, 280/284 configured broker candidates (CI pending), no production promotion/merge/release.

## r421 — isolate native HDFS readback bytes and reconcile signed SSH evidence

- Exact r420 HDFS 47516975892/145664591253: authorization, scope, trusted runtime, RAM stage, ticket, age integrity and candidate B-Out PUT PASS, GET failed; fixture cleanup reported busy mount. Isolate Java binary stdout from console logging, pin stderr-only Hadoop logger, reap bounded timeout supervisors even on stream errors; separate typed readback integrity and child/ram proof. Disposable fixture failure now observes target bytes independently without retry or mutation, bounded mount cleanup preserves failure. Logging contamination is a hypothesis; exact CI needed. No signed write admission.
- Exact r419 47516714377/145663774860 PASS signed-only SSH four roles, forced SFTP 12 MiB, retired static entrypoint denials, native rsync four roles and hardened server four routes. Reconcile rsync scoped evidence to exact r419 and its single changed fixture blob, all other pinned blobs unchanged. SSH/SSHFS 47516714538/145663775219 PASS real native mail Dovecot/Cyrus and pinned protocol regressions. r420 dynamic contract, signed candidate matrix and Rust focused PASS. 63/90 independent candidates, 27 bridges, 284/284 candidate roles, 278/284 admitted, 160/284 last qualified READY. No merge or release.

## r420 — isolate HDFS authorization failure before any provider mutation

- Exact r418 47516363971/145663500486 PASS 180 candidate packages and 556 negative scheduler dispatches, recorded source-bound historical matrix.
- HDFS r418 47516363977: baseline, signed reads, native SDK R-Out PASS. Candidate job 145662696302 typed authorization failure before remote operation. Separate private profile parsing, scope/confirmation and trusted runtime verification; add read-only exact disposable authorization test before direct worker. Install genuine copied Hadoop/JDK in prechecked root-owned non-writable /usr/lib hierarchy rather than runner /opt; do not alter ancestors. Hypothesis: runner installation ancestor not trusted; exact rerun needed, no write admission yet.
- r419 retires static SSH execution; new exact regression pending including mail and rsync. Last verified READY remains 160/284; changed rsync fixture pin must be reconciled only after exact positive lab. 63/90 independent candidates, 27 operational bridges, 284/284 candidate roles, 278/284 admitted. No main merge or release.

## r419 — retire operational SSH/SFTP static bridge and migrate mail transport

- Static ssh_input/ssh_output reduced to terminal typed compatibility tombstones. All four native SSH operations are independently signed, preserve original execution/rate limits and scoped receipts. R-In private stage and pinned parent, strict renameat2 NOREPLACE and collision test. Mail-server compiles the same module-local transport code directly; no static fallback. Original catalog admission alias only.
- Migrate genuine OpenSSH/forced SFTP/12 MiB multichunk and SSH/SSHFS protocol/mail fixtures to explicit signed requests, preserve rsync and hardened admin regression, assert all four retired entrypoints denied. Updated rsync test source pin requires exact successful requalification before refreshing readiness evidence. No silent evidence rebinding.
- 63/90 independent candidates, 180 independent roles, 27 operational bridges; 284/284 internal candidates, 278/284 admitted, 160/284 last qualified READY pending source-pin requalification. CI pending. No merge or release.

## r418 — record exact all-provider routing evidence, diagnose native HDFS and stabilize PG replay observation

- Exact r417 47513839851 signed candidate packaging and negative scheduler routing matrix PASS (180 native Linux packages, 556 exact negative dispatches); dynamic contract 47513839800, SSH four roles 47513839819, Kubernetes 47513839928, iSCSI 47513839894 and docs 47513839808 PASS. Rust focused 47513839795 failed in physical PG advisory HTTPS endorsement after five-second replay observation. Increase bounded replay observation to 20 seconds to accommodate default standby status interval; identical WAL barrier, sync count and fail-closed timeout, no replay of mutations and no promotion authority. Cause is a working hypothesis until exact physical test passes.
- HDFS r416 47513564505: baseline, signed reads, native SDK R-Out PASS; direct pre-admission candidate failure after genuine runtime and package signature checks (generic exit 2). Add native authorization/stage/ticket/age/PUT/GET typed observations and isolated direct worker datagram collector (no payload or native error logging, no automatic retry). No write admission or READY promotion.
- Record exact r417 candidate routing and SSH/Kubernetes lab evidence in migration inventory. 284/284 internal candidates, 278/284 admitted, 62/90 independent candidates, 28 bridges, 160/284 last qualified READY. No merge or release.

## r417 — native SSH/SFTP implementation extraction and generic authenticated store read interface

- Exact r414 Kubernetes 47513252347/145653062555 PASS five unit tests, real three-node Kind signed full six-resource B-In and exclusive sanitized internal Service R-Out with independent native GET, duplicate/wrong key/confirmation/budget negatives. Fixture CRDs only, no OKD/KubeVirt controller claim. Record historical scope, r417 read lease change requires repeat.
- New provider-neutral plugin_storage facade preserves existing core two-pass authenticated streaming and GC read lease without changing pinned chunk_store implementation. Kubernetes uses read lease during complete bounded bundle load. Signed SSH uses module-local native SSH/SFTP input/output implementation for all four roles, absolute /usr/bin/ssh and /usr/bin/sftp, distinct credential files and protected-path disjointness. Existing static routes retained pending caller migration; no bridge retirement counted. Genuine existing signed SSH/SFTP four-role lab and full contract triggered by changed plugin sources.
- 284/284 internal candidates, 278/284 admitted, 62/90 independent operational candidates, 28 bridges, 160/284 last qualified READY. No merge or release.

## r416 — fix actual HDFS JDK provisioning and pin JVM Kerberos config

- r413 HDFS 47512360851: baseline 145650298466, signed reads 145650298197 and native-r-out 145650298459 PASS. The write-candidates job 145650298450 passed genuine SDK archive and restore exclusive creates and independent reads, then failed before invoking the Rust module: Docker copy rejected the JRE docs symlink escaping JAVA_HOME. Copy genuine dereferenced runtime files using bounded disposable container extraction, excluding docs/man/source ZIP; require actual Java/Hadoop version and no symlink in copied JDK. Explicitly pin Java GSS configuration through HADOOP_OPTS generated from the private safe RAM path; retain RPC/data privacy, no simple-auth fallback. New exact module acceptance pending.
- No role admission or READY promotion; no main merge/release.

## r415 — all-provider exact scheduler routing negative qualification matrix

- Extend r409 signed package matrix to real local signed scheduler -> broker -> actual native host for all four role tokens per provider on both Linux architectures. CI-only wrapper records actual broker-staged module digest and role then execs actual host; no payload logging, no fake provider. All admitted malformed tasks must reach exact native worker and deny; unadmitted roles, wrong pinned digest and revoked modules must never launch. Durable journal blocks retries. Aggregate schema 2 checks 556 negative dispatches across both architectures, plus all pre-worker denials. Positive provider routing/GUI/cluster and release signing remain separate.
- Record historical exact r409 180/180 candidate package lifecycle evidence in migration inventory; no production promotion and no claim that newer builds already passed.
- 284/284 internal candidates, 278/284 admitted, 62/90 independent candidates, 28 bridges, 160/284 last qualified READY. No merge/release.

## r414 — correct Kubernetes signed recovery fixture execution budget

- Exact r412 47512168399/145649739497 compiled and tested the independent module, booted real 3-node Kind and passed B-In all six namespaced resource types, independent encrypted store restore and rejection cases. R-Out failed without receipt; restore fixture omitted limits and inherited global 4/4 defaults, which strict Config validation rejects. Supply explicit 1 job/1 thread plus bounded bandwidth/request rate, and assert missing limits denied before mutation. Unit test covers valid/invalid config. Exact follow-up CI pending.
- No new READY claim; 284/284 candidate implementations, 278/284 admitted, 62/90 independent candidates, 28 static bridges, 160/284 READY. No merge or release.

## r413 — fix genuine HDFS privacy fixture daemon lifecycle

- r411 HDFS matrix 47511816268: baseline 145648592405 and signed reads 145648592641 PASS. Native-r-out 145648592569 and write-candidates 145648592652 both passed original native R-Out then failed at disposable NameNode/DataNode restart before new candidate execution. Replace PID-wrapper restart with exact live Java main-class process scan in the isolated container, bounded stop and detached foreground daemon execution with separate logs, wait for real privacy NameNode and DataNode byte readback; never format or downgrade RPC privacy. HDFS write admission remains denied until exact positive candidate and broker lab.
- r412 Kubernetes independent implementation (62/90 candidates, 28 operational bridges) CI still pending. r409 all 180 candidate packages passed; exact newer packages pending. No production promotion, no release.

## r412 — remove Kubernetes operational bridge, preserve manifest scope and add real signed Kind qualification

- Move complete native Kubernetes manifest/Service implementation out of core into independently signed module. Preserve six-resource bounded paginated B-In (previous static scope); mandatory independent GET on create-only sanitized internal Service R-Out. Separate RBAC token, profile and identity; no Secret API, workload start, PVC bytes or VM disks. Complete authenticated bounded bundle is loaded before remote mutation; concurrent GC can deny recovery. No private core lock or disk plaintext spool.
- Retire old static Config/RestoreConfig/backup/restore APIs with terminal denial, remove service bridge arms, migration gate checks exact tombstone and module. Historical broker alias is nonoperational, no shared broker change. Add real Kind signed full manifest export and separate destination Service restore with native API comparison, negative key/confirmation/duplicate and static denial; fixture Route/VM CRDs not vendor controllers.
- 62/90 independent candidates, 176 independent roles, 28 operational bridges. 284/284 internal implemented candidates, 278/284 admitted, 160/284 last qualified READY. All r412 exact CI pending. No merge or release.

## r411 — genuine HDFS native write-candidate lab and write staging privacy

- Add separate hosted pre-admission HDFS matrix job: exact installed signature and byte-verified module; actual pinned HDFS container KDC/NameNode privacy, root-owned copied genuine Hadoop distribution/JDK on runner, exact role-specific profiles, direct native ABI worker for two non-admitted roles only inside disposable fixture. Wrong age key/digest/confirmation, broker denial, true exclusive duplicate refusal, independent actual HDFS CLI readback. No application bypass or admission until exact positive lab. Test-only worker invocation is deliberately not a broker acceptance claim.
- Explicit private RAM stage chmod before secret copies for HDFS and AFS. iCloud journal must be persistent local ext4/XFS/Btrfs, case-folded target identity prevents alternate-case retry. No provider atomicity claim.
- 284/284 internal candidates, 278/284 broker-admitted, 61/90 independent candidates, 29 static bridges, 160/284 last qualified READY. Exact r410/r411 CI pending. No merge or release.
 
## r410 — complete internal iCloud write candidates without unsafe broker admission

- r409 package matrix 47510961309: all 12 shards and aggregate 145646654560 PASS, 180/180 packages on Linux x86_64/aarch64, ephemeral CI signing only, 278 admitted roles per architecture. No production trust/routing promotion.
- Implement iCloud B-Out/R-Out candidates: authenticated bounded age payload, role-specific pinned config and exclusive namespace attestation, explicit 256-bit nonce and confirmation, non-swappable RAM stage, durable create-only attempt record before immutable copy, exact target listing and two independent hash readbacks. Uncertain results permanently latch local attempt; no delete or automatic retry. No provider atomicity claim; broker denies both writes, real Apple acceptance pending. Unit tests cover namespace scope, duplicate/case collision and lost acknowledgement.
- Internal candidate implementation now covers 284/284 applicable roles (new code exact CI pending); broker remains 278/284, independent candidates 61/90, READY 160/284. No release or merge. 
   
## r409 — complete r408 SAN evidence and all-provider package candidate qualification

- Exact r408 six workflows PASS, including 14-job dynamic native module contract (47510015985), real signed iSCSI four roles (47510015923/145643059973), real signed NVMe/TCP four roles (47510016006/145642904462), real signed local LVM2 four roles and four typed offline images (47510015985/145642979569). FC actual fabric not claimed. Record source-bound lab scope in migration inventory.
- Add native Linux x86_64/aarch64 6-shard-per-architecture matrix of all 90 module packages, exact inventory admitted roles, real Ed25519 signing, actual broker install/probe, byte matching, tampered signature/library, missing approval, duplicate, approved removal denial and revoked removal. Aggregate 180 exact per-module evidence rows by run/source/attempt; no private key or installable binary published. Disposable CI signer is not production release qualification. New workflow pending first execution.
- Document distinct counts and policy; 282/284 internal implemented, 278/284 admitted, 61/90 independent candidates, 29 bridges, 160/284 last qualified READY. No production promotion, no main merge/tag/release.
 
## r408 — exclusive offline SAN publication and migration guard

- Add shared atomic create-only publication for signed iSCSI/FC/LVM/NVMe-oF R-In and R-Out: private same-device stage, pinned parent/child directory descriptors, strict RENAME_NOREPLACE, postcommit identity check. No ordinary final rename or raw device write. Unit test creates an empty final target after initial check and proves its inode/content unchanged. Unsupported offline target clients deny rather than weaken atomicity.
- Extend dynamic migration gate to require the four module-local native implementations and absence of raw block write/provisioning functions. Historical core static paths still exist and are not represented as eliminated.
- Reject scheduler journal paths that alias the lock even in inspect/abandon operations. Tests ensure no lock file is created on invalid invocation. Retain revision-bound terminal reconciliation only.
- r407 exact CI was in progress at authoring; latest r408 qualification pending. 61/90 independent operational candidates, 29 static bridges, 160/284 last qualified READY. No merge or release.

## r407 — SAN extraction build fix, signed scheduler journal reconciliation, mounted evidence

- r406 iSCSI 47509477354 and NVMe 47509477318 failed at compile: shared LVM read-only attestation uses one_row, originally below the raw provisioning boundary. Extract only that parser; no raw write path imported. Repeat exact labs.
- r405 signed network matrix 5/5 PASS; CephFS actual Rook lab job 145636379439 PASS signed full-tree B-In and selected-file reserved R-Out; SSHFS FUSE job 145636504717 PASS same scope. 72 unit tests across eight mounted modules (145636379275), ext4 native and reserved recovery PASS. Record exact r405 evidence in migration inventory for seven providers; Lustre physical signed scope remains unqualified. No READY count change.
- Local signed scheduler: inspect protected journal, exact revision+attempt-bound terminal abandonment with operator evidence digest and timestamp, no retry or dependency release, no success assertion, path collision checks. Existing one-shot/dependency behavior retained; new unit/real signed scheduler tests and bilingual operational note. Evidence digest not automatic verification; distributed ownership and GUI integration still pending.
- 61/90 independent operational candidates, 29 static bridges, 160/284 last qualified READY. r406 extracted four SAN signed implementations but static raw provisioning and legacy commands remain; no false migration promotion. No merge or release.

## r406 — independent signed SAN native implementation extraction and genuine four-role labs

- Exact r405 CI 7/7 PASS: native network 47507932040, ext4 and eight modules 47507932050, CephFS Rook 47507931981, SSHFS 47507932062, native signed contract 47507932074, Rust 47507932006, documentation 47507932071. r401 34 PASS/2 superseded cancellations.
- Extract iSCSI, Fibre Channel, LVM and NVMe-oF snapshot/attestation/offline restore and mounted encrypted archive code into san-common modules used directly by all four signed libraries. Core provider implementations no longer called by the signed SAN adapter. Exclude all raw write/provisioning methods from signed code. Keep the existing static core routes and historical fixtures until full migration, so no change to 61/90 independent operational candidates or 29 bridge count. Source duplication is transitional, not production completion.
- Add actual signed four-role acceptance to genuine iSCSI and NVMe/TCP labs; independent raw/image and archive byte checks, wrong digest/key/confirmation and duplicates. Existing LVM signed lab preserved; independent typed encrypted offline R-Out for all four added to boundary fixture (not FC fabric qualification). Exact CI pending.
- No new READY claim (160/284), no merge or release.

## r405 — fix fresh staging privacy and preserve verified r403 evidence

- Exact r403 2676766d544f8da105a4785711d0b03a655cdf62 real network matrix 47507261760 5/5 PASS: NFS 145634268639, GlusterFS 145634268685 and GPFS NFS protocol compatibility 145634268659 actually returned EINVAL for native no-replace and completed auto reserved restore, independent bytes and collision controls. Samba 145634268487 and GPFS SMB compatibility 145634268678 used native rename and also passed forced reserved mode. POSIX ext4 47507261693/145634267557 PASS native and forced reserved, with seven cross-provider negatives. No IBM Storage Scale native claim. Rust focused PASS 47507261697. Record historical field evidence in migration inventory; no source-bound READY promotion from older code.
- r404 CephFS workflow 47507652489 and shared ext4 matrix 47507652502 failed three new unit fixture tests before actual provider execution: tempdir modes were not private under the test runner umask. Preserve owner-only guard, explicitly exercise a fresh-stage descriptor chmod to 0700; all tests use the corrected private fixture. Production new stage is opened, checked and made private before any plaintext restore, and restoration path is anchored to its descriptor. No chmod on existing final target. Re-run all eight module tests and real labs.
- r404 all 1054 readiness/preview source pins matched. Exact r405 CI pending; 61/90 independent candidates, 29 operational bridges, 160/284 last qualified READY. No merge or release.
 
## r404 — broader mounted-tree acceptance and bounded readback

- Harden reserved publication with exact bounded file readback, re-opened source and destination identity and permissions checks, error-aware directory counts and fail-closed marker-name probe. Add shared Rust tests for competing mkdir reservations, empty/existing/symlink/shared target rejection, byte/empty-file readback, partial copy and reserved-marker collision. These run for eight mounted modules.
- Add signed mounted-tree acceptance on actual SSHFS and CephFS mounts, using approved disposable signed module lifecycle, FULL tree B-In and selected-file reserved-directory R-Out, independent byte comparison and existing/empty/missing-attestation negatives. CephFS copies the exact module/worker into the disposable Rook client only in the explicit signed-tree lab. No Lustre field claim or full-metadata claim; genuine SSHFS/CephFS tests require exact CI. Documentation explicitly describes fsync requirements and possible retained plaintext staging after abrupt kill.
- r403 CI in progress; 1054 source evidence pins matched its Git tree. 61/90 independent candidates, 29 legacy bridges, 160/284 last qualified READY. No release or promotion without successful evidence. All new code remains on development branch.
 
## r403 — exclusive reserved-directory restore for eight mounted providers

- Fix lack of RENAME_NOREPLACE on NFS/GlusterFS/GPFS NFS compatibility without ordinary rename fallback. Shared signed tree adapter supports explicit publication atomic-rename (unchanged default), auto (native first, only known unsupported errors permit reservation) and reserved-directory-v1. The latter two require independent exclusive-writer attestation and owner-private mount root. Reserve destination with atomic mkdirat, never reopen EEXIST; pinned descriptor/mount checks, O_EXCL/no-follow files, SHA256 independent readback, file and directory sync, atomic empty completion marker. Partial/uncertain targets retained, never retried/deleted automatically; non-atomic whole-tree visibility explicit in receipt. No new production claim. Applies POSIX/NFS/SMB/CephFS/GlusterFS/Lustre/SSHFS/GPFS.
- Genuine network matrix now tests strict denial on unsupported clients, positive opt-in auto and forced reservation, independent FULL/INC bytes, duplicate/empty target inode preservation, wrong key, missing attestation and two competing requests. Real ext4 matrix also tests forced reservation, symlink and shared root denial. Network workflow triggers on shared tree changes. Docs MOUNTED_TREE_PUBLICATION_IT_EN.md describes trust boundary and failure handling.
- r401 VMware signed QEMU VMDK 47506362588 PASS (5 unit tests, real byte recovery), govc/vcsim 47506362562 PASS, oVirt HTTPS 47506362553 PASS; not real vendor host qualification. r402 protected field hosted safety 47506609109/47506609077 PASS and trigger policy 47506609122 PASS; physical execution skipped. No main merge or release. 61/90 independent candidates, 29 operational bridges, 160/284 last qualified READY; exact r403 CI pending.
 
## r402 — real hypervisor field scripts require independent signed approval

- Eliminate obsolete static CLI use from manually approved physical oVirt and VMware lab scripts. Both now require a preinstalled signed module in the provider-specific signed-runtime, an owner-only exact policy and private request staging, a compiled artifact identical to the approved installed library, b-in/r-out approval, verified broker execution with 1800s ceiling. No self-enrollment, no ephemeral signer on physical hosts, no implicit auto-install, no retries or static fallback.
- Existing self-hosted/non-root/explicit environment/sentinel/source and isolated target guards preserved. oVirt uses signed create-only offline disk R-Out for positive and wrong-key/duplicate denial. Hosted jobs test refusal and script syntax; actual vendor lab still requires an independently approved module and dedicated hardware, not executed or claimed READY. Manual operator must provision the signed-runtime directory, policy and package externally before dispatch.
- r401 exact candidate CI in progress; 61/90 independent candidates, 29 operational bridges, 160/284 last qualified READY. No merge/release.

## r401 — independent VMware OVF provider and signed hypervisor lab routing

- r400 checked 33 distinct source pins for four refreshed READY evidence records against the exact Git tree; all matched. r401 extracts native VMware OVF/govc implementation into independent Linux plugin and retires all three static core paths with terminal tombstones. Add explicit signed fingerprinted offline-package-v1 B-In, existing role-scoped export and new VM import R-Out; preserve offline-only/provenance/boot limitation fields. Remove VMware branches from shared adapter; broker historical alias is non-operational, retained for source pins, pending common broker migration.
- Real QEMU VMDK offline and official govc/vcsim TLS scripts now install signed modules and execute all backup/restore operations through signed broker; include wrong key, role, fingerprint, existing VM and running-source negative cases. oVirt HTTPS protocol fixture migrated to approved signed module too, including independent byte recovery and denial tests. Historical manually approved physical lab scripts still require conversion to pre-approved signed packages (static routes now deny); no physical lab claim.
- Candidate 61/90 independent modules (174 roles), 29 operational bridges (104 admitted roles), two historical admission aliases. 282 implemented dynamic roles, 278 admitted, 160/284 READY last qualified, 124 Preview; no new READY or production-qualified status claimed. Exact r401 CI pending. No merge or release.

## r400 — exact-source requalification of four artifact providers

- r399 exact 22560e31f04b54fb5fd1675b636b0da9ec69af07: native artifact reimport 47505450702 all 5/5 PASS; openstack 145628578111, container 145628578242, registry 145628578329, bitbucket 145628578309, hyperv 145628578373. Verified actual logs contain independent native content reimport and both hardened signed server markers for each. Hyper-V 9437184 bytes under its 16 MiB limit, others <=8 MiB. Refresh four scoped READY evidence records, exact source and changed fixture blob, leaving all other pins and scopes unchanged. Documentation 47505450706 correctly rejected stale fixture pins; exact gate must recheck all remaining pins.
- Real network filesystems 47505450843 5/5 PASS. Signed full/incremental tree B-In and independent local recovery verified. NFS, GPFS NFS compatibility and GlusterFS safely refuse unsupported native exclusive directory rename; no tree R-Out promotion. SMB native exclusive tree R-Out PASS. No IBM Storage Scale native qualification.
- 160/284 scoped/historical READY, 124 Preview, 282 dynamic implementation roles, 278 broker-admitted, 60/90 independent candidates, 30 operational bridges, 0 fully production-qualified modules. No main merge, release or production qualification.

## r399 — repair exact native acceptance failures without relaxing provider safety

- r398 head 5400989c527063c27e456d3f8ae0c48279449009: dynamic signed module gate 47478662706 passed all 14 jobs, including signed virtual storage boundaries (job 145544071839). oVirt operational bridge retirement and offline recovery are scoped PASS; actual Engine/guest boot remain unqualified. 30/32 push workflows green; no release.
- Native artifact reimport 47478662540: Hyper-V job 145544071057 failed with an undiagnosed exit immediately after entering the fixture. The script retained a universal 8 MiB assertion inconsistent with the existing Hyper-V-specific 16 MiB adapter. Align only Hyper-V's fixture bound and add explicit stage diagnostics. Exact retest required.
- Real network filesystems 47478662518: NFS, GPFS NFS compatibility and GlusterFS each passed bounded exact-file roles and signed full/incremental tree B-In with independent content verification, then failed the second native rename probe (EINVAL after EEXIST). Classify unsupported no-replace on both occupied and absent destinations, require unchanged identities/contents and explicit safe refusal, existing-empty target denial and no abandoned plaintext staging. No ordinary rename fallback and no unsupported tree R-Out qualification. SMB and GPFS SMB compatibility passed.
- Inventory remains 160/284 READY, 124 Preview, 282 dynamic roles, 278 broker-admitted; 60/90 independent candidates, 30 operational bridges. No new promotion until source-bound evidence and required security/runtime routing are reconciled. Infrastructure and RC remain incomplete. Exact r399 CI pending.

## r398 — first operational legacy bridge retirement: oVirt

- Move complete native Engine/IMAGEIO read implementation from core into independent oVirt plugin. Separate signed provider adapter handles B-In and offline disk R-Out; latter uses private staging and RENAME_NOREPLACE, rejects empty existing targets. Remove oVirt branches from shared virtual storage bridge. Old static CLI/API is a terminal migration notice (no reads, writes or fallback). Explicit approved module and role required. Add signed offline disk recovery fixture and old static CLI denial. This preserves current CLI and broker blob pins for unrelated providers; historical broker admission alias remains solely for compatibility, not operational dispatch, and is checked separately by gate. No actual oVirt Engine qualification. 
- 60 independent candidates / 172 roles and 30 operational legacy bridges /106 admitted roles; one historical broker alias (oVirt) still listed. 278 admitted /284 roles, 160 READY /124 Preview (r397 IMAP two scoped roles). Exact r398 CI pending, no production qualification or release.

## r397 — IMAP scoped READY; fix durable fencing and real filesystem labs

- r396 Dovecot native export/import and signed admin routes PASS exact run 47461893341 job 145489189672; two IMAP roles now source-bound READY scoped. 160 READY (94 historic +66 scoped), 124 Preview. No IMAP remote/UID/flags qualification.
- r396 physical PostgreSQL test failed because revoked external trust was checked only after consuming challenge; verify provisioned active key BEFORE mutation and keep post-replay check. Remote tree matrix failed at first signed tree B-In: fixture placed private key/profile in ancestor of remote mounts; place in separate owner-private sibling directory, keep worker separation guard.
- r396 HDFS native strict RPC lab still failed during daemon restart; baseline and signed reads PASS. No signed write admission. 31 catalog bridges, 278/284 admitted roles before next migration. No production release.

## r396 — genuine remote signed trees and independently pinned external fencing trust

- r395 exact 7d04abf: all six push workflows PASS. POSIX native tree 47458512615/145477922414 PASS full/incremental/no-replace restore, seven unrelated ext4 negative controls. Genuine NFS/Samba/GlusterFS/GPFS CES-compat matrix 47458512618 all five jobs PASS static full/inc and signed four bounded file roles; not yet signed remote tree. r396 extends the same real matrix with direct signed full/incremental tree B-In and independent local recovery; native R-Out tested only with actual atomic RENAME_NOREPLACE probe, otherwise safe denial and explicit limitation. No extra matrix or promotion. GPFS client protocol only.
- External fencer trust must be preprovisioned, exact cluster/old primary/fencer/key enabled, independent of peer keys. Recheck at issue, consume and durable ACK. Physical fixture now tests absent binding, wrong key and revoked binding. No challenge caller enrollment, no actual device, no consensus or promotion.
- Dovecot r394 145476608225 reached dsync and failed hierarchy separator; explicitly set namespace separator. HDFS r394 145476608832 completed baseline native restore then stopped on stale/unreaped Java daemon entry; filter actual live /proc commandline and non-zombie state before strict privacy restart. No security downgrade.
- 158 READY /126 Preview, 282/284 internal dynamic implementation candidates, 278/284 signed broker roles, 59 independent modules, 31 legacy bridges. No production qualification. r396 exact CI pending.

## r395 — signed whole-tree backup/restore candidates across eight mounted providers

- POSIX, NFS, SMB, CephFS, GlusterFS, Lustre, SSHFS and GPFS CES wrappers now dispatch explicit signed tree-backup-v1 and tree-restore-v1 requests to a new shared mounted-tree adapter rather than the static provider dispatcher. Retain existing exact-file B-In/B-Out/R-In/R-Out contracts. Tree B-In supports full and incremental encrypted chunk store with exact storage ID and snapshot/mount guard; tree R-Out verifies the stored backup, restores into private staging on the pinned mount, uses Linux RENAME_NOREPLACE without overwrite fallback. Reject nested mounts, wrong provider/source/type/access, overlapping store/credentials, wrong ID/confirmation. No ACL, ownership, empty directory or full metadata fidelity claim. POSIX genuine ext4 tree lab, all eight compile/unit checks and rejection of ext4 impersonation by other seven prepared; native remote filesystems still require real labs.
- r394 scheduler ordered dependency graph and native lab repairs CI pending at preparation. 158 READY /126 Preview; 282 internal dynamic implementation candidates, 278 broker-admitted roles, 59 independent modules, 31 legacy bridges. Sixteen existing role implementations expanded, not sixteen new roles or new READY. Static application paths remain. No release.

## r394 — signed dependency graph and native laboratory repairs

- r393 exact commit 07e3ac4: all four push workflows PASS. Scheduler 47450675214/145451327917 confirmed genuine signed Git bundle backup/restore, revocation and no retry; physical PostgreSQL 47450675139/145451523351 confirmed independent fixture signature, single-use challenge, standby replay. No real STONITH. r392 HDFS baseline and signed-read jobs PASS; strict native lab stopped because NameNode remained running. IMAP failed with unsupported Dovecot passdb deny driver.
- Add explicitly ordered signed one-shot task dependencies, exact upstream revision/complete state, reject forward dependencies, cycles, repeated or disabled upstream, fail closed after clock rollback/revocation/ambiguous completion. Extend real scheduler lab with downstream suppression. Fix disposable Hadoop daemon shutdown to match exact Java classes and keep privacy; Dovecot uses empty supported passwd-file and bounded lookup.
- 158 READY /126 Preview, 282/284 internal dynamic implementation candidates, 278/284 signed broker roles, 59 independent modules. No bridge removed or production qualification asserted; exact r394 CI pending.

## r393 — executable signed scheduler and physical challenge acceptance

- New native signed-only scheduler binary, default one-shot for fixed create-only requests, opt-in repeat for explicitly idempotent workloads. Real signed Git bundle backup/restore and independent clone/fsck, no-op rerun, revoked module and durable uncertain no-retry fixture. No legacy fallback. Existing scheduler/GUI and distributed routing not yet migrated.
- Extend physical PostgreSQL policy fixture with independently generated Ed25519 test key, admin/epoch/peer-key denial, tampered evidence, single-use consumption, standby replay and standby write rejection. Synthetic external device evidence only; not STONITH. Exact CI pending.
- 158 READY / 126 Preview, 282/284 internal dynamic implementation candidates, 278/284 signed broker roles, 59 independent modules. No production release.

## r392 — common signed scheduler and durable fence challenge, native lab fixes

- r391 Rust, dynamic contract, documentation, trigger policy PASS. HDFS baseline 145444689534 and independent signed reads 145444689163 PASS; native write helper lab stopped at disposable daemon restart, no new signed writes admitted. IMAP 145444689157 failed at local auth lookup before plugin; add bounded auth readiness, explicit local auth-userdb socket and diagnostic log. Preserve HDFS RPC privacy, preserve original server config and verify daemon stop before restart, log failure.
- Shared local signed scheduler: pinned module/request digest, private config/state, exclusive lock, fsync before invocation and after result, exact role receipt, durable uncertain state on crash/failure, no automatic retry/fallback, revision-change block and clock rollback guard. Unit tests for lost reply, crash, wrong receipt, revision change and interval. This is a new library path, not yet wired to legacy scheduler/GUI or distributed job ownership.
- Durable external fencing challenge schema/functions: exact current cluster-admin/membership/policy/epoch/old boot, random single-use challenge, dedicated trust key disjoint from enrolled peers, independent evidence verification, synchronous commit and ACK revalidation. Requires existing authoritative primary; not a quorum store or real STONITH, no automatic failover. Physical fixture integration pending.
- 158 READY / 126 Preview; 282 internal dynamic implementations, 278 broker-admitted roles, 59 independent modules, 31 legacy bridges. No production qualification or release.

## r391 — OpenAFS write candidates, independent fencing evidence and HDFS lab isolation

- r389 Rust 47446891102 and dynamic native contract 47446891166 PASS; r390 documentation 47447074721 PASS. HDFS 47446891052: baseline legacy encrypted upload failed (145438519331); native R-Out baseline succeeded but new strict helper failed with no common RPC protection layer (145438519760). Preserve RPC privacy; restart disposable NameNode/DataNode with matching strict client/server configuration and independently preflight actual byte reads. Separate signed-read job from legacy upload failure, never treat fixture upload as application B-Out PASS. Exact new lab pending.
- AFS internal B-Out/R-Out candidates now implement bounded private age and SHA checks, explicit RW cell/volume and exact rliw ACL (no delete/admin), separate PAG/modern transport attestation, pinned directory and exclusive open, FID and independent descriptor readback. O_EXCL cross-client atomicity is not yet demonstrated; signed broker still denies AFS writes. No volume dump/restore or full service claim. Remaining unimplemented dynamic write roles: iCloud only; six broker-denied roles unchanged.
- Independent external fencing evidence verification candidate: domain-separated Ed25519, dedicated external key disjoint from peer keys, exact cluster/epoch/old writer and boot/candidate/PG system identity/durable LSN/challenge, short validity, matching caught-up replica. Negative tests for stale context, peer key reuse, tampered kind, replay LSN. No actual STONITH, durable challenge consumption, consensus or promotion command; evidence verifier is not proof of real device action.
- 158 READY (94 historic +64 scoped), 126 Preview; 282/284 internal dynamic implementation candidates, 278/284 signed broker roles, 59 independent modules, 31 bridge candidates. Exact r391 CI pending. No merge or release.

## r390 — qualify two VHDX roles from independent successful exact job

- Exact r388 9a84879e8df2b92b166bafc903b62b1d96cc681d: Rust, documentation, ten bounded artifacts, isolated Hyper-V PASS. Dedicated 47446093979/145435804679 log contains 9437184-byte VHDX, both hardened role markers, independent native reimport/content verification. Promote two scoped roles with exact adapter, wrapper, helper/fixture and broker source pins; gate rejects missing dedicated sources/marker. Old five-provider matrix 47446094046 fails only obsolete Hyper-V fixture (8 MiB cap); other four independently passed. Existing READY pins unchanged; old workflow consolidation still required, no gate bypass. Dynamic six-target workflow not fully green at inspection (Windows ARM cancelled, macOS Intel ongoing).
- 158 READY (94 historic +64 scoped), 126 Preview, zero functional Candidate/Planned; 278/284 signed broker roles, 59 independent modules, 31 legacy bridges, 6 not admitted. r389 HDFS internal write candidates and live PG status validation pending; no additional dynamic broker admission or production qualification. No merge or release.

## r389 — native HDFS write candidates and live PostgreSQL status projection

- Add two HDFS internal dynamic write-role candidates: bounded age ciphertext B-Out and plaintext R-Out, strict role/pinned NameNode, Kerberos cache, helper and protected RAM staging, root-owned Hadoop/JDK, exact size/SHA/age and native NameNode create(overwrite=false) with independent readback. Separate Java SDK helper requires RPC privacy, scope-specific new names and bounded length. Genuine disposable HDFS SDK tests prepared for both scopes and duplicate denial; Rust role guard tests added. Broker write admission remains deliberately denied until a signed real worker lab passes; legacy routes are not removed. No iCloud/AFS write semantics fabricated. No change to signed admission/READY counts.
- PostgreSQL admin-only live status projection: actual streaming/TLS/sync/replay/lag with independently trusted node-to-application mapping, missing mappings and ambiguous names block readiness; physical fixture tests actual two standbys and wrong admin. No HTTP/UI route, independent distributed fencing or automated controller enabled. Exact CI pending.
- RC mandate remains 90 independent signed modules and 284 qualified READY roles, no bridge or static fallback, full infrastructure and security gate. 156 READY, 126 Preview, 2 Candidate; 278/284 signed broker roles, 59 independent modules, 31 bridges. r388 workflows still running at preparation. No merge or release.

## r388 — RC mandate, inventory reconciliation, bounded VHDX and retirement revalidation

- Exact r387 3ddba0f5ebc19b6186dcedf52bd9b14380529b56: Rust 47444192637 and trigger 47444192639 PASS; all 21 source-bound expansion tests and combined inventory PASS, documentation 47444192649 failed stale experimental_preview labels in migration inventory; remove labels for four promoted modules, retain exact scoped evidence and no production qualification. Hyper-V 47444192799/145429334465 failed at exact 9 MiB VHDX size; new dedicated 16 MiB Linux adapter preserves all common source pins, validates exact length/hash, bounded age, private key snapshot, create-only publication and header signatures; genuine QEMU fixture checks >8 MiB and <=16 MiB, rejects >16 MiB. Candidate until exact CI; old Preview evidence invalidated. Not VSS or VM restore.
- Retirement observation now revalidates exact head/epoch/controller, grant, legal hold, retention and live reader count after synchronous replay; physical fixture checks revoked grant and new hold. Historical observation is not a delete token. No production GC/fencing or automatic failover enabled.
- RC mandate: 90 independent signed dynamically routed plugins, all 284 applicable roles READY, zero legacy bridges/static fallback, complete infrastructure and unified production gate, independent AgID review. 156 READY (94 historic +62 scoped), 126 Preview, 2 Candidate, 0 Planned; 278/284 signed candidates-or-better. Exact r388 CI pending; no merge or release.

## r387 — eight scoped native artifact READY roles, isolated VHDX retry, release ACK authority recheck

- Exact r386 79eea41c2889897154ae0be9b715597031da2a38: 5/6 workflows PASS, including PostgreSQL physical HA 47442669999, Rust 47442670857, source-bound documentation 47442670732, AgID evidence contract and trigger policy. Native matrix 47442670544: independently successful container 145424148268, registry 145424148651, bitbucket 145424148262, openstack 145424147754. Each log contains genuine native reimport and both hardened role markers. Promote eight bounded signed Linux x86_64 local admin roles only; source pins and negative gate tests. Hyper-V job 145424148407 failed without diagnostic; isolated retry with explicit stage and artifact size/format diagnostics, smaller nonempty raw fixture, unchanged 8 MiB bound. Old successful fixture remains unchanged to preserve exact evidence. No live remote platform or account qualification.
- Lease release now rechecks current authority, synchronous policy, exact grant and persisted released flag after replay before ACK. Existing physical release tests cover the changed path; exact r387 CI pending. No new deletion/fencing/controller or production startup routing enabled.
- 284/284 bounded functional coverage, 90 modules, 278/284 dynamic roles. 156 READY (94 historic +62 scoped), 128 Preview (34 historic +94 experimental), zero Candidate/Planned. No production dynamic_qualified. External provider labs, legacy migration, independent fencing/controller, global routing/GC, UI/startup integration and independent AgID assessment remain incomplete. No merge or release.

## r386 — independent native qualification jobs, leased HTTPS EC reads, three-copy recovery

- Exact r385 86816e9acd5d84f69c1a2130d9763beac0700d1f: 5/6 workflows PASS; source-bound documentation 47438876109, Rust focused 47438876238 (physical server job 145411142584: HTTPS advisory control, mapped ciphertext and controlled promotion PASS), dynamic module contract 47438876035, trigger policy and AgID evidence contract PASS. Native reimport 47438876294 job 145411044829 failed at Skopeo OCI extraction ownership. Genuine Docker export/import and signed per-role server markers passed before failure, no READY promotion from unsuccessful combined job. r386 corrects OCI extraction without archive ownership restoration and separates five labs in a fail-fast-disabled matrix. No live cloud/provider claim.
- New dedicated lease-bound remote shard read on common HTTPS listener, canonical signed request, exact peer grant and reader grant/principal/lease, authoritative manifest and local target, durable anti-replay cursor, TLS synchronous standby count, bounded ciphertext verification and post-read authority/lease rechecks. Physical mTLS fixture prepared with wrong leaf/lease, replay, revoked grants and released lease, independent replica/replacement cursor. Old unleased experimental shard route remains isolated; no production routing or deletion enabled.
- Controlled PG promotion fixture restores two independently verified replacement replicas, requires ANY 2 TLS synchronous replay before first acknowledged new write, checks both independently and retains stopped old writer data. This is not an autonomous election or independent distributed fencing.
- 284/284 bounded functional coverage, 90 modules, 278/284 dynamic roles, 59 independent modules/170 roles, 31 bridge modules/108 roles, six static roles. 148 READY (94 historic +54 scoped), 136 Preview (34 historic +102 experimental), zero functional Candidate/Planned. All 387 READY and 635 Preview source pins unchanged. No promotion without successful job; production dynamic qualification, live provider accounts, distributed fencing/controller, global routing/GC, UI/startup integration and independent AgID assessment remain incomplete. Exact r386 CI pending.

## r385 — repair r384 CI regressions, native artifact reimport and advisory HTTPS transport

- Exact r384 4020f5e12ff96f34ee939e696b71545327939e80: 2/4 PASS, PostgreSQL live HA run 47435435221 job 145399272535 and AgID evidence contract PASS. Rust 47435435069 failed one lifecycle removal test with OS WouldBlock after unlocking; transient contention cause not conclusively established. Keep actual production lock nonblocking; isolated test drops explicit lock and retries only WouldBlock for 3s, checks package still exists, no arbitrary-error retries. Documentation 47435435210 failed KeyError preview; add bilingual expansion label/color and experimental scope explanation. Source-bound catalog tests in that job passed before rendering.
- New genuine artifact reimport CI for container/registry/bitbucket/openstack/hyperv (10 Preview roles): actual local Docker image save/load/export, Skopeo OCI archive import, Git bundle clone/fsck, QEMU QCOW2/VHDX conversion with exact raw bytes. Existing signed CLI/admin negative and roundtrip routes included. No cloud, hypervisor or remote registry/forge field claims. Exact CI pending, no promotion yet.
- Infrastructure: advisory placement endorsement route on existing mTLS HTTPS listener, typed exact vote and review, bounded request/worker budget, no forwarded client pin. Native sender reserves persistent sequence before network and checks exact digest/intent, distinct endorsers, explicit no execution. Actual mTLS physical PG fixture exercises client restart, wrong leaf, replay, spoof and oversize denial. No production startup wiring, independent writer fencing, autonomous promotion, global EC routing, GC or complete GUI.
- 284/284 bounded functional coverage, 90 modules, 278/284 signed dynamic roles, 59 independent modules/170 roles, 31 legacy bridges/108 roles, six static roles. 148 READY (94 historic +54 scoped), 136 Preview (34 historic +102 experimental), zero functional Candidate/Planned. All 387 READY and 635 Preview source pins unchanged. No production dynamic_qualified, merge or release; independent AgID assessment remains outstanding. Exact r385 CI pending.

## r384 — 102 experimental Preview roles, mapped EC read and irreversible HA intent withdrawal

- Exact r383 b644c7eb505ee4654812ecfcc3adea4f20e660bc: 26/26 workflows PASS, dynamic six-target contract 47426196778, cloud guard 47426197173, bounded artifacts 47426197219, service artifacts 47426197244, forge archives 47426197121, genuine PostgreSQL HA 47426196610, Azurite/GCS guard 47426196643. No promotion to READY.
- Promote all 102 expansion Candidate roles to explicit experimental Preview with exact r383 source blob pins and successful job evidence. 34 signed artifact handoff roles, 36 signed boundary roles, 32 unit guard roles. No live service qualification implied; no permission or release gate relaxed; 31 legacy bridges, six static roles, 0 production dynamic_qualified unchanged. 94 historic READY, 54 READY*, 34 historic Preview +102 expansion Preview, zero Candidate, zero Planned, zero LAB VERIFIED. Source-bound validation and negative regression tests added; future changed pinned sources require revalidation/downgrade. 100% bounded functional inventory, not production readiness.
- Infrastructure: read mapped local ciphertext with two exact independent leases and grants, authoritative old/new signed manifests and committed mapping, target storage read, verify original padded digest, recheck mapping and both leases. No implicit grant, parity substitution, global cutover or GC. Irreversible HA placement intent withdrawal audited, current admin/epoch and replay, denied reuse. Durable signed peer endorsements bind the exact current intent digest, authenticated mTLS pin/Ed25519 context, epoch, boot and monotonic cursor; distinct current majority is advisory only, never fencing or execution permission. Fixture exercises invalid pin/digest, replay, revocation/restart, withdrawal and replica persistence. Physical test extensions and independent standby/replacement checks prepared. Production distributed fencing, automatic controller and UI integration still incomplete.
- Exact r384 CI pending; independent AgID assessment remains outstanding.

## r383 — four remaining bounded write candidates, profile-changing EC publication and durable placement intents

- Exact r382 278ad55be77f09bdc24afe8b93b3b5fbac54ac1e: 35/36 workflows PASS, one running at initial check, no failures observed; cloud guard/role workflow 47422935748, documentation 47422935590, Rust focused 47422935676, dynamic 47422935648 PASS. Preserve 54 existing READY* source pins, no promotion.
- MEGA B-Out/R-Out: random 128-bit suffix generated inside plugin, dedicated operator-attested writable-folder session, bounded age/SHA and independent readback. NOT atomic create-only or WORM; real collision, permission and process isolation test mandatory. Sia B-Out/R-Out: official s3d conditional PUT (not renterd worker overwrite); exact short-lived private SigV4 GET/PUT capabilities, If-None-Match included in signed headers, ETag and independent SHA readback; added compatible s3d B-In/R-In profile. Native renterd remains read-only. Source references: https://github.com/SiaFoundation/s3d and https://github.com/meganz/MEGAcmd/blob/master/contrib/docs/commands/export.md. Live provider field tests and exact CI pending.
- Infrastructure: profile-changing EC publication of a bounded batch from current authoritative source manifests; recover ciphertext, derive new manifests/mapping, verify every actual staged shard, exact grants/epoch, ordered locks, atomic new catalog heads and mapping, exact retry and post-replay authority check. Retain all old heads, no automatic object-level cutover, no GC. Physical fixture 2+1 to 2+2, real disk readback, negative paths, replica/replacement persistence. Managed DB placement intent durable by UUID, epoch, admin and revisions, exact plan and live recheck before ACK; no executing controller. Autonomous promotion/seed/retire, distributed writer fencing, full UI and production startup wiring still blockers.
- 284/284 roles have implementation or bounded candidate coverage, 278/284 signed candidates-or-better, 90 modules (59 independent/170 roles, 31 bridge/108, six residual static roles). 94 historic READY +54 READY*, 34 Preview, 102 Candidate, 0 Planned, 0 LAB VERIFIED. These counts do not mean production completeness. No production dynamic_qualified, merge or release. AgID independent review pending.

## r382 — all 90 provider modules present, 14 additional bounded candidate roles, lease-mediated local shard read

- Exact r381 3ce3f5daea6c30704ca724e3322020fb5b957d53: 29/34 workflows PASS, remaining five in progress at start, no failures observed. Ten additional candidates workflow 47419561009, ten bounded artifacts 47419560471, docs 47419560406 PASS. Preserve all 54 READY* pins, no promotion.
- MEGA and Proton Drive official CLI native read candidates added; both preauthenticated dedicated account/session and nonswappable RAM staging. Add five write pairs: B2 content-addressed compliance-retained VERSION APPEND (not exclusive creation by name), Azure FileREST 2026-02-06 create-with-data <=4 MiB using file-scoped create-only SAS, OCI conditional PUT with separate read/write PAR, Storj temporary derived no-delete grant, Proton CLI skip and exact content readback (not atomic creation proof). Native provider account and conflict tests pending; no field qualification. MEGA/Sia B-Out/R-Out explicitly denied pending safe native write semantics. No destructive operation or arbitrary shell. No new dependency version (existing ring pinned for B2 wire SHA1 only).
- Infrastructure: guarded local Store::read checks active owned lease, authoritative signed generation and key ID, expected receipt, remaining lease and monotonic deadline, rechecks lease and catalog after actual disk read; discards stale results. Physical fixture old/new shard read, wrong key/generation/slot/released denial and independent released flag replication. PostgreSQL policy counts TLS synchronous peers for change and replay ACK. No remote lease token, distributed fencing, GC, failover controller or live UI.
- 280/284 functional candidates-or-better, 274/284 signed candidates, 90 modules (59 independent/166 roles, 31 bridge/108, six residual static), 4 planned writes in MEGA/Sia. 94 historic READY +54 READY*, 34 Preview, 98 Candidate, 4 Planned, 0 LAB VERIFIED. These counts include bounded candidates, not end-to-end integrations or production qualification. No production dynamic_qualified, merge or release. AgID independent review pending.

## r381 — ten further independent candidates, partial native reads, HA authority recheck

- Exact r380 e85570c8501a2be51bf27991ab2c6675785682ee: bounded ten artifact handoff workflow 47418041572/145338883505 PASS, source-bound documentation 47418041067 PASS; other exact-head workflows not all finished at preparation. No promotion; existing 54 READY* pins unchanged.
- Five independent native read candidates B-In/R-In only: b2-native, azure-files, oci-object, storj-native, sia. Provider-specific native REST or Uplink CLI, exact SHA/length, private profiles/credentials, age, bounded 8 MiB, local create-only; native writes not implemented or authorized. Azure snapshot/ETag, B2 file ID, OCI read PAR/ETag, renterd v2 GET/ETag and named Uplink access; no service field test yet. Gate distinguishes partial expansion roles from static legacy leftovers.
- Five additional independent B-In/R-Out bounded artifact handoff candidates: mssql, ad, m365, gworkspace, cmis. Provider-specific structural checks, no live API or automatic service restore; synthetic fixture and protected signed route tests prepared. Six-target build extended, no dependency version changes. Exact CI pending.
- Infrastructure: block any unmapped actual synchronous peer and re-read authoritative policy after replay before ACK, reject stale/revoked authority. No actual failover controller, UI or distributed fencing. Bilingual docs/AgID candidate evidence updated.
- 266/284 functional candidates-or-better, 260/284 signed candidates, 88 modules (57 independent/152 roles, 31 bridge/108, six residual static), 2 wholly planned modules/8 roles + 10 planned writes across five partial modules. 94 historic READY +54 READY*, 34 Preview, 84 Candidate, 18 Planned, 0 LAB VERIFIED. These counts include bounded candidates, not end-to-end integrations. No production dynamic_qualified, merge or release; independent AgID review pending.

## r380 — ten independent bounded artifact candidates and actual PostgreSQL identity/WAL placement checks

- Exact r379 a341f528edf35095f0b91b469835d2c5c0bcd168: Rust focused workflow 47415938878 PASS, including server physical test; documentation workflow still in progress at initial check. All 54 existing READY* role source pins unchanged. No promotion.
- Ten independent signed Linux B-In/R-Out candidate modules: opensearch, cassandra, influxdb, openstack, hyperv, xen, container, registry, bitbucket, imap. Provider-specific bounded structural checks for operator-produced private quiesced artifacts, exact hash/length, age, RAM, create-only recovery handoff. No service API, native snapshot creation, full DR, automatic live restore, or production qualification. Synthetic format fixtures plus actual qemu-img and git bundle tools; separate protected signed admin roundtrips and negative tests; six-target compile contract extended. No new dependency versions. Exact CI pending.
- Infrastructure: managed placement preview checks actual PostgreSQL system identifier, major and checkpoint timeline, actual TLS streaming synchronous peers and replay LSN against trusted fence; rejects inflated replay, foreign primary, insufficient or ambiguous observations. Physical test updated to read real primary identity, mapping still synthetic. No live controller, fencing, automatic promotion, GC or UI.
- 246/284 functional candidates-or-better, 240/284 signed candidates, 78 modules (47 independent/132 roles, 31 bridge/108, six residual static), 12 planned/38; 94 historic READY +54 READY*, 0 LAB VERIFIED, 34 Preview, 64 Candidate, 38 Planned. Counts refer only to bounded candidate handoffs for new modules, not end-to-end live provider integrations. Bilingual documentation and AgID candidate evidence updated; independent review pending. No merge or release.

## r379 — six scoped READY roles, revision-bound PostgreSQL placement preview

- Exact r378 c47df245cf86e96c0404e41549a7d30b50986df2 5/5 workflows PASS. Core 259 passed/0 failed/2 ignored; server job 145309505407 verified physical PostgreSQL EC lease admission/revocation/release/no revival, two physical standbys, HTTPS WAL and controlled replacement. Dynamic 47409643949 all six target builds and protected route jobs PASS. RADOS 47409643999/145309394262 native four-role and all hardened role markers PASS on genuine three virtual MON/OSD Ceph with aes256k and secure msgr2; ClickHouse 47409643998/145309393869 real TLS single-table Native import and both hardened routes PASS. Promote six narrow Linux x86_64 local admin signed roles, source pins checked for all 54 READY*. No scheduler/delegation, whole database or physical site HA qualification. Gitea/GitLab synthetic archive and both protected routes PASS; no real service acceptance or READY promotion.
- Harden copy placement: any observed foreign identity/unsafe writer or existing unobserved standby blocks all proposals, including ineligible existing nodes; reject synchronous nodes outside known standby observations. New revision-bound managed placement preview reads locked current registry and policy, verifies cluster admin/epoch/revisions and current synchronous PG, cross-checks independently trusted node-to-application mapping against distinct live sync names. Duplicate/unknown/stale mappings denied. No writes or side effects, no HTTP route. Physical PG test uses real sync names with synthetic per-node observation objects; controller identity broker, actual orchestration, fencing and UI still pending. Exact CI pending.
- 226/284 functional, 220/284 signed candidates, 68 modules (37 independent/112 roles, 31 bridge/108, six residual static), 22 planned/58; 94 historic READY +54 READY*, 0 LAB VERIFIED, 34 Preview, 44 Candidate, 58 Planned. No new dependencies, production dynamic_qualified, merge or release. Bilingual docs and AgID candidate evidence updated; independent AgID review pending.

## r378 — cross-front CI recovery and irreversible explicit reader release

- Exact r377 7361e5f48b714513b209b489a6f88ad289352f64: core and documentation PASS, Rust server and PG HA blocked by E0283 on expiry type inference. Explicit i64 fix. Add persistent released marker independent of wall-clock rollback; admission, renewal and retirement checks honor it. Extend physical fixture with attempted revival after simulated future expiry and idempotent release. Existing expired leases still require reliable clock; no production fencing, GC or physical deletion.
- r376 26/32 workflows PASS, four failure, two superseded. ClickHouse 47398809525/145271363676 real HTTPS Native single-table independent import and two hardened routes PASS; GitLab job 145271363052 synthetic structural and two hardened routes PASS only, no genuine service. Gitea Linux ZIP name API returned Result<Cow>; fix propagated error and owned name, preserving structural/size checks; caused native archive and Linux dynamic build failures. Mac diagnostics cancelled, not qualified by that run. No status promotions without complete exact source-bound evidence.
- RADOS real three-MON/three-OSD lab reached healthy placement but failed authentication on old Ubuntu Squid 19.2.3 client decoding aes256k. Install signed upstream Tentacle 20.2.5 Ubuntu Noble packages with exact version and pinned release-key fingerprint; explicitly generate aes256k disposable keys and mask them before client logging. Preserve msgr2 secure, Ceph cluster, role scopes and real independent checks. No global cipher downgrade, no production key rotation. Exact CI pending; package availability and full acceptance must be verified.
- No dependency lock changes or new provider modules. 226/284 functional, 220/284 signed candidates, 68 modules (37 independent/112 roles, 31 bridge/108, six residual static), 22 planned/58; 94 historic READY +48 READY*, 4 LAB VERIFIED, 34 Preview, 46 Candidate, 58 Planned. No merge or release; independent AgID review pending.

## r377 — exact EC reader admission and durable explicit lease release

- Baseline r376 52c17edcc0963da7bdf1424cfcd6028356e7a8f4: three archive candidates and rsync scoped READY; broad exact CI still in progress at preparation, no additional provider promotion. Keep provider implementations and source pins unchanged.
- Add exact generation/owner/epoch/scope admission check, including current grant, retirement observation and authoritative database clock. Acquire/renew recheck after synchronous replay before returning; expiry or conflicting mutation fails closed. Explicit release shortens only the exact owned lease, retains its durable row and is idempotent; revoked/old-epoch owners cannot release and must expire naturally. Point-in-time admission is not a distributed fence, production reads still need bounded I/O and protected routing. No GC or physical deletion.
- Extend physical primary and two standby/replacement fixture with cross-principal, wrong scope/epoch/generation, revoked grant, release retry, expired/released no revival and independent expired-row replay checks. Exact CI pending; no claim of production qualification or completed tests.
- 226/284 functional, 220/284 signed candidates, 68 modules (37 independent/112 roles, 31 bridge/108, six residual static), 22 planned/58; 94 historic READY +48 READY*, 4 LAB VERIFIED, 34 Preview, 46 Candidate, 58 Planned. No production dynamic_qualified, merge or release. No new dependencies; independent AgID review and production fencing remain pending.

## r376 — three independent native archive candidates, rsync scoped READY and RADOS ABI fix

- Exact r375 28c722f2f98e5627ba3460a6b586128fe744c20a: six of seven workflows PASS; PostgreSQL physical reader lease/retention/legal hold and no deletion verified (145262518292); docs PASS. Rsync 47396252996/145262429734 native four-role and all hardened role markers PASS; promote 4 narrow signed Linux local administrative roles. RADOS 47396253180/145262430343 native four-role marker passed but hardened server startup failed on host/container glibc ABI mismatch; fix client pod to Ubuntu 24.04 and distro librados, preserving genuine Ceph cluster, re-run, no promotion yet.
- Three independent signed B-In/R-Out candidates: ClickHouse single quiesced application table fixed HTTPS SELECT FORMAT Native with read-only identity, exact reference bytes/SHA and protected config/RAM, new .native handoff for operator-managed import. Gitea and GitLab exact private pre-produced quiesced vendor archives (ZIP/TAR), bounded format inspection, exact hash/age, no extraction, create-only recovery handoff. Real TLS ClickHouse fixture with independent Native import and read-only ACL; Gitea/GitLab synthetic layout negative tests and protected API only, not service-level qualification. Shared existing snapshot helpers unchanged. Three modules, no new dependency versions. Exact CI pending.
- 226/284 candidate functional coverage, 220/284 signed candidates, 68 modules (37 independent/112 roles, 31 bridge/108, six residual static), 22 planned/58; 94 historic READY +48 READY*, 4 LAB VERIFIED, 34 Preview, 46 Candidate, 58 Planned. No production dynamic_qualified. All 48 READY* pins checked. No merge or release. No additional cluster code this batch; production fencing/controller/resharding/GC remain pending. Bilingual docs/AgID candidate evidence updated.

## r375 — twelve scoped READY promotions, eight-role acceptance and EC reader leases

- Exact r374 6c342e975c2b726c7bab26714a43dd4221f11b36 all 7 workflows PASS; core 259 passed/0 failed/2 ignored; physical PostgreSQL catalog CAS, full disk readback, revocation, exact retry, old generation retained and two physical standbys independently replayed (job 145253816791). Promote removable 4, ZFS 4, Btrfs 4 narrowly scoped Linux local administrator roles using exact native and per-role hardened server log markers and source pins. Physical USB, incremental/large-scale snapshots, other OS, scheduler/delegation/RC not qualified. 44 scoped roles now pinned; new docs gate pending.
- Add separate fresh protected admin four-role tests for rsync and RADOS, with independent content/version readback and native acceptance retained. These eight roles are the remaining LAB VERIFIED; no advance in status until actual CI. Existing provider code unchanged; RADOS pod adds fixture dependencies for running the existing hardened server helper, no Rust dependency changes.
- Add candidate generation-bound durable PostgreSQL read leases and retirement eligibility observation. Exact principal/epoch/grant, current head acquisition, unexpired owned renewal, bounded TTL, sync replay, locked old-generation check, explicit retention policy, legal hold and live lease denial. Retirement record is historical observation only, no deletion or GC permit; hold can be imposed later, revalidate before future deletion, all production readers must use leases and fencing/reliable clocks required. Real physical PG fixture extends existing immutable disk/catalog test, independent standby/replacement checks, old bytes retained. CI pending.
- 220/284 functional, 214/284 signed candidates, 65 modules (34 independent/106 roles, 31 bridge/108, six residual static), 25 planned/64; 94 historic READY +44 READY*, 8 LAB VERIFIED, 34 Preview, 40 Candidate, 64 Planned. No new modules or production dynamic_qualified, merge or release. Bilingual docs/AgID candidate evidence updated.

## r374 — transactional EC catalog activation, MongoDB scoped READY and 12-role qualification batch

- r373 29/31 workflow PASS, two still running at batch preparation, zero failures. Source-bound docs 47391340822 PASS, previous 30 READY* traceability gate fixed. MongoDB 47391341100/145245222682 PASS native TLS single quiesced database archive, independent mongorestore data/index fidelity and distinct hardened signed B-In/R-Out. Promote two narrowly scoped Linux local administrator roles, R-Out archive handoff only (no automatic live restore). All 32 READY* pins verified; new doc gate pending.
- New isolated PostgreSQL immutable EC catalog activation candidate. Explicit controller/epoch/grant, authenticates content-preserving old/new manifests, independent full target readback, transactional head CAS + immutable history + audit, exact duplicate retry and postcommit synchronous replay; denies wrong authority/key/revoked scope/incomplete readback. Real immutable local disk fixture and two physical standbys/replacement checks, old generation retained. No distributed fencing, no automatic GC, no live route, no profile-changing resharding, CI pending.
- Separate fresh protected admin API roundtrips for removable media, ZFS and Btrfs all 12 applicable roles, while preserving native tests, negative paths, independent content/metadata verification. No promotion without exact passing logs; new CI pending. No new provider modules or dependencies this batch.
- 220/284 functional, 214/284 signed candidates, 65 modules (34 independent/106 roles, 31 bridge/108, six residual static), 25 planned/64; 94 historic READY +32 READY*, 20 LAB VERIFIED, 34 Preview, 40 Candidate, 64 Planned. No production dynamic_qualified, merge or release. Bilingual docs/AgID candidate evidence updated.

## r373 — MongoDB candidate, EC repair staging, scoped traceability fix

- r372 3/4 workflow PASS, core 258 passed/0 failed/2 ignored and actual immutable HTTPS shard publish/read, duplicate, revocation/replay, independent disk and two physical standby cursor replay PASS. Source-bound docs failed because the validator required an additional fixture outside mandatory pins, but all four network fixtures were already mandatory. Explicitly allow exact mandatory network primary fixture, retain all required pins, regression removes it and requires failure. 14 r371 promotions have real native/server evidence; documentation gate rerun pending.
- Add independent signed MongoDB B-In/R-Out candidate: native mongodump archive of a single operator-attested quiesced app database, direct TLS/CA and protected password config in nonswappable RAM, 8 MiB cap, age and hash. R-Out creates a new native archive for operator-managed isolated mongorestore; no live database writes. Disposable MongoDB TLS fixture with actual reader ACL, bad credentials/confirmation/key/duplicate denial, independent native mongorestore data/index fidelity, native and hardened admin routes. CI pending. Other engines/HA/oplog/PITR remain unqualified. One new module; no new dependencies.
- Add EC staging coordinator: authenticated old manifest and expected epoch; recover k valid shards; plan replacement; publish all slots under new epoch, exact receipts, independent readback of all, no activation or GC. Test failure/retry/new generation and preserve old objects. Existing HTTPS transport verified; coordinator uses trusted callbacks, no production binding/fencing/CAS yet. Copying retained bytes costs more space/traffic but avoids ambiguous old-object refs. New CI pending.
- 220/284 functional, 214/284 signed candidates, 65 modules (34 independent/106 roles, 31 bridge/108, six residual static), 25 planned/64; 94 historic READY +30 READY*, 20 LAB VERIFIED, 34 Preview, 42 Candidate, 64 Planned. READY* document gate pending. No new promotion, merge or release. Bilingual docs and AgID candidate evidence updated.

## r372 — 14 scoped READY promotions and authenticated HTTPS EC shard transport

- Exact r371 d14b10f1fe83650c76ced0e71f13a80aa8132181: all 9 workflows PASS. Core 257 passed/0 failed/2 ignored; immutable shard disk recovery PASS. Rust server job 145231587063 PASS clean native tunnel close, actual HTTPS basebackup/streamed WAL, manifest verification, read-only replica and reconnect, revocation and controlled replacement. Production bridge/controller/fencing/renewal pending.
- Promote 14 network roles to READY* from exact successful native and hardened server per-role log markers: HTTP 2, explicit FTPS 4, Swift 4 single authorized writer, local Azurite 4 (not real Azure). Pin exact provider adapter, fixture, shared broker, workflow and CI job evidence; add negative validator tests. No production dynamic_qualified. Counts 218/284 functional, 212/284 signed candidates, 64 modules (33 independent/104 roles, 31 bridge/108, six residual static), 26 planned/66; 94 historic READY +30 READY*, 20 LAB VERIFIED, 34 Preview, 40 Candidate, 66 Planned.
- Add bounded binary HTTPS shard publish/read candidate (16 MiB data, 4096 metadata). Actual TLS leaf and signed frame, per-peer/vault/stripe/epoch/slot/target/read-or-write grant, separate worker budget, monotonic PostgreSQL replay cursor and sync replay confirmation. Protected broker supplies trusted manifest and local immutable store; exact receipt/digest verification. Actual HTTPS fixture adds publish/duplicate/read, wrong cert, revoke read/write, independent disk readback, replay rejection and cursor verification on two standbys/replacement. DB commit uncertainty may leave immutable unreferenced shard; no automatic deletion or production activation. No new dependencies. Bilingual docs and AgID candidate evidence updated; exact CI pending. No merge or release.

## r371 — native WAL through HTTPS, immutable EC shards and 14-role server acceptance

- r370 3/4 workflow PASS, focused core PASS, physical server fixture failed after successful native IDENTIFY_SYSTEM on unclean outer TLS EOF. Add explicit bounded shutdown, monotonic grant expiry; only native verified command can establish success, unclean outer EOF reported separately. New actual pg_basebackup --wal-method=stream, two concurrent TLS connections, pg_verifybackup, read-only native replica, WAL after seed and reconnect, live grant revocation. Independently check final marker on both existing standbys and replacement. Production protected bridge, grant renewal/fencing/controller pending; no claim of clean TLS shutdown or actual test success until CI.
- New Unix local immutable encrypted shard persistence (signed manifest, expected epoch and exact enrolled target, owner-private root, no-clobber, independent digest readback, fsync, duplicate exact retry, no in-place overwrite of corruption). Test real files, corruption recovery and new epoch with old state retained. No network storage, fencing, catalog activation or GC yet.
- Extend actual signed native HTTPS/FTPS/Swift/Azurite labs with fresh hardened administrative server round trips for 14 roles; maintain native acceptance and separate per-role API markers, independent readback; build server only in these workflows. No promotion without exact successful evidence. Azure emulator not cloud, Swift single writer only. Counts unchanged 218/284 functional, 212/284 signed candidates, 64 modules (33 independent/104 roles, 31 bridge/108, six residual static), 26 planned/66; 94 historic READY +16 READY*, 34 LAB VERIFIED, 34 Preview, 40 Candidate, 66 Planned. Bilingual docs and AgID candidate evidence updated. No merge or release.

## r370 — connection-bound native PostgreSQL HTTPS tunnel candidate

- r369 focused, agent HA and operational docs still running at batch start. Add fixed loopback-target HTTP/1.1 upgrade on same TLS listener, actual leaf pin and Ed25519 signature bound to TLS exporter; no arbitrary proxy target, cross-session replay, or already-synchronous database dependency for bootstrap. Short-lived explicitly provisioned revocable grant (max 300s), active closure on revocation/expiry, 2 concurrent tunnels. Native client verifies server CA/SAN and enrolled leaf, no redirects/proxy, persists sequence before upgrade. Uses already locked hyper/hyper-util/tokio-rustls dependencies; no new crate versions. Real isolated test runs native replication IDENTIFY_SYSTEM through inner verify-full PG TLS, checks system identifier, wrong peer and live revocation. Full WAL streaming/seed, protected bridge, authoritative fenced grant issuer/renewal and reverse proxy pending. No production activation; CI pending.
- Existing heartbeat and event fixtures retained. Bilingual operational sources and candidate AgID evidence updated; no provider source changes or unearned promotion. 218/284 functional, 212/284 signed candidates, 64 modules (33 independent/104 roles, 31 bridge/108, six residual static), 26 planned/66; 94 historic READY +16 READY*, 34 LAB VERIFIED, 34 Preview, 40 Candidate, 66 Planned. No merge or release.

## r369 — authenticated native HTTPS outbox reconciliation candidate

- r367 29/30 workflows PASS, focused cancelled by superseding push; r368 all 4 PASS, core 256 passed/0 failed/2 ignored, journal lock and native sender regression PASS, exact physical HTTPS and two-standby replay PASS. dCache six OS/CPU builds and signed negative mount evidence PASS, remains candidate without actual provider.
- Connect native encrypted local outbox to candidate same-port TLS event route. Dedicated bounded worker budget, canonical typed event digest signed with durable sequence, actual TLS leaf; peer enrollment/epoch, wire sequence CAS, namespace grant and event/projection/head in one SQL transaction. Fresh wire sequence for lost ACK, exact historical event dedup; matching receipt required before local dequeue. Distinct sync application names, trusted scope key callback; no key accepted from wire. Lab tests actual HTTPS gap, spoof, wrong cert, lost ACK/reopen, scope and peer revocation, two physical standbys and replacement. No new dependencies; exact CI pending. No production broker, scheduler, fencing, reverse proxy, tunnel or legacy UI activation.
- Plugin counts unchanged 218/284 functional, 212/284 signed candidates, 64 modules (33 independent/104 roles, 31 bridge/108, six residual static), 26 planned/66; 94 historic READY +16 READY*, 34 LAB VERIFIED, 34 Preview, 40 Candidate, 66 Planned. No merge or release.

## r368 — durable native mTLS heartbeat sender

- r367 broad provider workflows still running at batch start; 15 completed successfully, no failures observed; exact core journal and dCache module qualification pending. Avoid further plugin workspace/registry changes while broad acceptance runs. Add Unix explicit HMAC-authenticated outgoing counter bound to cluster/node/epoch, owner-only lock with explicit release, atomic fsync before signing/network, no reset on missing/tampered state or overflow. New native mTLS heartbeat client bound to exact configured recipient/origin, strict 204, no redirects/proxy. Retry consumes new sequence; receiver rejects rollback/replays. Protected key provisioning/rollback recovery, scheduler, production listener/proxy/tunnel/fencing still pending.
- Existing real HTTPS/PG fixture extended with native sender: replayed 1/2 rejected but durably consumed, 3 accepted, store reopen 4 accepted; both physical standbys and replacement independently checked. No new dependencies. Exact CI pending; no claim of crash/failover automation or production activation.
- Bilingual sources, AgID candidate evidence and revision inventory updated. Plugin totals unchanged: 218/284 functional candidates-or-better, 212/284 signed candidates, 64 modules (33 independent/104 roles, 31 bridge/108, six residual static), 26 planned/66 roles; 94 historic READY +16 READY*, 34 LAB VERIFIED, 34 Preview, 40 Candidate, 66 Planned. No merge or release.

## r367 — checkpoint lock lifecycle and independent dCache candidate

- r366 exact server job 145085585482 / run 47345932387 passed real TLS heartbeat and independent physical standby replay/replacement; overall Rust focused failed core job 145085585398 (journal checkpoint lock contention, 253 pass/1 fail/2 ignored). Agent PG, AgID evidence contract, docs PASS. Explicit RAII unlock of acquired journal locks, including early returns; regression duplicates the descriptor to simulate inherited open-file description. No unlock of another owner; no retry/ignore of failed security test. Cause is plausible, exact CI pending.
- New independent dCache mounted NFSv4.1 signed candidate, four exact-file roles, private role profile, pinned mount ID/source/door FQDN/export, hard mount with Kerberos privacy, age/SHA and create-only readback. No provider-product attestation, real dCache service or tape/namespace/ACL qualification. Workspace/lock, reserved role catalog, native build and signed negative ext4 impersonation fixture extended; no new dependencies. Bilingual workflows and inventory updated. Actual CI pending.
- 218/284 functional candidates-or-better, 212/284 signed paths, 64/90 modules (33 independent/104 roles, 31 bridge/108, six residual static), 26 planned/66 roles; 94 historic READY +16 READY*, 34 LAB VERIFIED, 34 Preview, 40 Candidate, 66 Planned. No merge or release; production listener, proxy, tunnel, fencing, offline runtime, EC and independent AgID remain mandatory.

## r366 — real shared HTTPS heartbeat listener candidate

- r365 all four CI PASS. Add actual axum-server acceptor with TLS 1.3, explicit peer CA, browser optional client certificate, private per-connection extension from verified leaf SHA-256, no forwarded certificate trust and no resumption tickets. Heartbeat requires real cert plus signed envelope, bounded JSON/8 concurrent admissions; synchronous PG on blocking workers. Real curl fixture uses one ephemeral HTTPS TCP port for browser health and peer heartbeat, rejects wrong CA-signed identity, spoofed header, replay and oversized body; verifies cursor on both physical standbys and replacement. No new dependencies, no production startup, reverse proxy, controller/fencing or tunnel yet. Exact CI pending.
- Bilingual architecture/guide, AgID candidate evidence and inventory updated. Plugin totals unchanged: 214/284 functional, 208/284 signed, 32 independent/100 roles, 31 bridge/108, six static write roles, 27 planned/70; 94 historic READY +16 scoped READY*, 34 LAB VERIFIED, 34 Preview, 36 Candidate, 70 Planned. No merge/release.

## r365 — authenticated peer envelope and durable heartbeat admission candidate

- r364 Rust focused/agent PG/AgID PASS; exact physical lab logs confirm managed policy CAS/audit and independent replay on two standbys. Docs still running at batch start. Add domain-separated Ed25519 envelope, strict bounded fields and per-channel body sizes, pinned certificate/key/boot/epoch/recipient, DB-clock freshness and body hash. No new dependency. New explicit PostgreSQL heartbeat admission schema, atomic replay CAS, current enrollment/epoch, synchronous replay proof; empty heartbeat only. Genuine PG fixture tests concurrent replay, wrong cert/key/recipient, revoked boot and epoch, checks both standbys and replacement. Actual TLS adapter/HTTP routes, durable sender sequence, fencing and tunnel not yet integrated; no production activation. Exact CI pending.
- Bilingual architecture/guide, AgID candidate evidence and inventory updated. Plugin totals unchanged: 214/284 functional, 208/284 signed, 32 independent/100 roles, 31 bridge/108, six static write roles, 27 planned/70; 94 historic READY +16 scoped READY*, 34 LAB VERIFIED, 34 Preview, 36 Candidate, 70 Planned. No merge/release.

## r364 — durable managed PostgreSQL replica policy and three-copy lab

- r363 implementation Rust focused and corrective agent PG/CI trigger policy PASS; docs rerun still in progress at start. Add explicit isolated copy-policy schema, trusted controller authority (cluster ID, immutable principal, epoch), validated registry snapshot, row-locked revision CAS, transactional audit, managed/external distinction, synchronous replay proof. No public endpoint, no legacy-admin grant, no automatic resize/retirement or fenced controller integration. Ambiguous commit requires authoritative reread.
- Extend existing disposable physical PG16 lab to primary + two TLS standbys; concurrent policy writers, stale revisions, bounds, admin denial, external mode and read-only standby denial; independent policy/audit replay on both standbys and replacement after manual promotion. Exact CI pending; no claim of actual automatic scale-up/down or failover.
- Update bilingual architecture/operations sources, AgID candidate evidence and revision inventory. Plugin totals unchanged: 214/284 functional, 208/284 signed, 32 independent/100 roles, 31 bridge/108, six static write roles, 27 planned/70; 94 historic READY +16 scoped READY*, 34 LAB VERIFIED, 34 Preview, 36 Candidate, 70 Planned. No merge or release; authenticated peer transport, controller, offline runtime, EC and independent AgID remain mandatory.

## r363 — isolate physical PostgreSQL acceptance and qualify four signed media roles

- r362 exact 1fe375e9e0801249c4b0cf41cc505eca08ce8696: five of six push workflows PASS, including Rust focused physical HA (47335513669), AgID evidence contract, source-bound docs and signed RDX/Restic/Borg acceptance (47335513585/145049733366). Agent PG workflow 47335513647 failed solely because broad ignored-test selection ran the physical fixture without its private socket (14 other tests passed). Rename the physical test and use exact selection from the dedicated fixture, add explicit read-only standby rejection and independent cursor check. Do not waive mandatory PG acceptance.
- Promote four READY* roles: optical-rdx B-Out/R-In on loop-backed RDX-class media, restic-borg-import B-In/R-In for local RO Restic and Borg 1.x exact-file import. Exact logs include native readback and distinct hardened server markers. Source pin records include shared adapter, common source, signed fixture, workflow and independent native lab; add negative pin tests. No physical RDX/optical, Kopia, whole trees, Borg 2.x, delegation, scheduler, non-Linux or RC claim.
- 214/284 functional, 208/284 signed, 32 independent/100 roles, 31 bridge/108, six static write roles, 27 planned/70; 94 historic READY +16 scoped READY*, 34 LAB VERIFIED, 34 Preview, 36 Candidate, 70 Planned. No merge or release; exact r363 CI pending. Production peer transport, durable identity/key broker, real HA and EC integration and independent AgID review remain mandatory.

## r362 — transactional offline reconciliation and media qualification tranche

- r360 4/4 PASS; r361 Rust focused PASS, exact docs status checked before push. New receiver in rust-server/src/cluster_reconcile.rs, explicit isolated PostgreSQL schema, node/stream/epoch and current scope grant, sealed per-namespace event payload, immutable backup/job projection plus locked cursor in one transaction. Historical exact duplicate handling, gaps/forks/revoked grants reject, verify required sync standby WAL replay before ACK. Core event sealing/context binding. Controller authentication, key broker, live HTTP and legacy migration not wired; no new public route. 
- Existing genuine PostgreSQL lab extended with actual Rust receiver/local-store restart, lost ACK, stale epoch, revoked grant, conflict rollback, independent physical standby and replacement proof. Reuse server-focused job, no standalone PG CI.
- Extend signed RDX loop-media B-Out/R-In and Restic/Borg read-only B-In/R-In through hardened server route, preserving CLI negative tests. Separate CI fixture leaves existing scoped READY source pins unchanged. Four prospective roles remain LAB VERIFIED until exact real job evidence. No physical RDX/optical/Kopia qualification.
- Counts unchanged: 214/284 functional, 208/284 signed, 32 independent/100 roles, 31 bridge/108, six static write roles, 27 planned/70; 94 historic READY +12 scoped READY*, 38 LAB VERIFIED, 34 Preview, 36 Candidate, 70 Planned. No merge/release; production cluster routes, true HA/fencing/EC, privacy and independent AgID remain blocking.

## r361 — configurable managed PostgreSQL copy count

- Cluster admin only, default 2 standbys + primary, min 3 total/max enrolled membership. Pure revision-bound policy and placement planning, prefer sites, preserve verified copies, seed/catch-up before retirement, require sync protection, never lower desired count on shortage. Unit tests for authorization, bounds, stale revisions, scale up/down and unavailable capacity. Runtime DB CAS/controller and common UI remain pending; external HA externally managed. Offline catalogue on all servers unchanged.
- r360 CI was still running when this batch began; no unverified pass claim. No new providers or READY promotions; plugin inventory unchanged. No merge/release.

## r360 — single-port peer HTTPS and encrypted local offline catalogue foundations

- r359 5/5 PASS including Rust, dynamic contract, source-bound manuals, AgID and trigger policy; PostgreSQL physical replication/replacement lab passed in Rust focused. 
- New user requirements: one configurable application port per node for UI, heartbeat, synchronization, database and EC; native HTTPS or HTTPS reverse proxy with isolated HTTP backend; prefer private IP/VPN, WAN explicit. Added cluster_transport.rs canonical HTTPS origin and per-channel routes, dedicated CA and mTLS TLS1.3 client, no proxy/redirect. PostgreSQL requires full-duplex HTTPS tunnel on same port; not implemented. No extra peer DB port. 
- Every node must hold local-owned durable encrypted catalogue/outbox even with external DB, no need full replica per node. Added Unix bounded AES-GCM encrypted snapshot store, lock, atomic durable writes, typed event hash chain, durable job intents, exact ACK and receiver admission, node/owner local listing and restart/tamper tests. 15 MiB/10k pending prototype; no live DB receiver, signed grants/receipts, actual backup integration, offline restore or automatic failover. No arbitrary SQL replay or destructive offline changes. Independent local disk protection mandatory; no loss guarantee for physical destruction of unsynchronized disk. 
- Bilingual architecture/manual sources, binding specification, AGENTS and AgID candidate evidence updated. Plugin counts unchanged; no new READY or provider extraction this batch. No release or merge. Exact r360 CI pending.

## r359 — common UI, site privacy and replicated database foundations

- r358 CI 1/4 PASS (AgID); Rust, dynamic and docs failed on cluster_vault.rs digest expecting bytes. Fixed exact type conversion. New exact CI pending.
- User requirements: one common authorized UI from any server, immutable ID/unique alias/site, bootstrap default cluster admin, last admin protection, admins of approved site pool share site resources, cluster administration independent of resource access, users own items only, physical migration never changes logical ownership. Added pure cluster_access.rs with revision-bound explicit join/site grants, privacy checks and detach safety; no live identity/DB/HTTP integration yet. Existing unscoped cluster backup catalog and username-based shared identity are explicit release blockers; do not expose clustered mode to untrusted tenants. Infrastructure root/DB superuser boundary requires protected keys and encrypted sensitive metadata.
- Database HA: one fenced authoritative primary with physical standbys; default 3 copies, at least one synchronous standby; additional replicas on eligible nodes, external HA option, no stale ACL authorization or async downgrade. Added cluster_database_ha.rs verified seed/identity/major/timeline/LSN and promotion proposal; no real automatic controller. New genuine PostgreSQL 16 disposable CI lab (TLS, verified base backup, sync remote_apply, controlled old writer stop/promotion and replacement seed/catch-up). Actual CI pending; no claim of automatic failover or real application ACL replication.
- New bilingual architecture/operations sources, dedicated binding specification and governance, AgID candidate evidence. No new provider/bridge extraction or READY promotion this batch; 94 historic READY +12 scoped READY*, 38 LAB VERIFIED, 34 Preview, 36 Candidate, 70 Planned; 214/284 functional, 208/284 signed, 32 independent/100 roles, 31 bridge/108, six static write roles, 27 planned/70. No RC/merge or production dynamic_qualified.

## r358 — cluster compatibility and EC self-healing foundations; four READY* roles

- r357 5/5 PASS; exact native/server logs checked: Raw Disk 47325763023/145016415915 and libvirt 47325763272/145016416514 both B-In/R-Out and independent native readback PASS. Promote four roles to READY* local Linux x86_64 administrative signed tasks, 16 MiB loop ext4 and 32 MiB offline QCOW2 fixtures, larger implemented bounds not fully tested. No physical device writes, bare-metal, VM boot/live/multi-disk or RC claim.
- User mandatory cluster design: compatible mixed versions; incompatible servers suspend, newest approved generation wins stable quorum min 3 and majority, automatic recovery without additional restart, old nodes excluded. Joint membership join/detach, only independent backups on suspended/detached nodes, plugin role compatibility and blocking Web UI/email notices. New rust/src/cluster_control.rs implements pure validated policy with monotonic proposals, node states, fencing prerequisite, joint quorum, exact signed artifact compatibility, local proof predicate, alert deltas and tunable repair/rebalance hysteresis. Not integrated into live PostgreSQL claims or delivery; no active control-plane change until old writers can be fenced.
- Vault: rust/src/cluster_vault.rs authenticated same-profile repair/rebalance planners, keep valid placements, reconstruct exact missing slots in eligible independent domains, full readback before commit, no destructive calls. Explicit retained epoch references, no automatic reduction of redundancy. Catalog per-slot object references, durable epoch CAS, actual transport/repair queue, budgets/GC and live failover acceptance pending.
- Added bilingual architecture diagrams, server guide, detailed cluster specification, permanent governance and AgID evidence. No new provider/bridge extraction in this batch; 94 historic READY + 12 READY*, 38 LAB VERIFIED, 34 Preview, 36 Candidate, 70 Planned; 214/284 functional, 208/284 signed, 32 independent/100 roles, 31 bridge/108, six static write roles, 27 planned/70. No RC/merge or production dynamic_qualified.

## r357 — six scoped READY* promotions and native-media server acceptance

- r355 all 30/30 PASS; r356 all 5/5 PASS including genuine Redis RDB/etcd mTLS/OpenLDAP MDB labs and source-bound documentation. Checked exact r356 bf0162c981554cb0201875958bd3ea8abaaafee5 job logs: Redis 47320277026/144997696130, etcd 47320277026/144997696699, OpenLDAP 47320277108/144997695540. Each contains distinct B-In/R-Out hardened signed server PASS markers and independent recovered native service proof. Promote six roles to READY* for documented Linux x86_64 local administrator signed tasks only. AOF, Valkey, multi-member etcd, live LDAP config/ACL/replication and 389 DS excluded. No production dynamic_qualified, release, broad delegated users, scheduler or other OS claim.
- Canonical records pin provider/shared database code, common authorization/crypto path, lab fixture/workflows and exact historical jobs; same-job native/server evidence must have distinct per-role log markers. Expanded negative tests; existing SQLite pins unchanged. Manuals, matrix and brochure derive new status automatically. Runtime receipt still preview; status does not authorize execution.
- Extend genuine raw-disk loop-backed ext4 and offline libvirt/QEMU labs to run both positive roles through existing hardened administrator server fixture, retaining CLI negative checks and independent recovery readback. Raw-disk new regular image only, never physical device writes; libvirt new package and independent inactive domain definition, no VM boot or live snapshot. Four prospective READY* roles pending actual new CI; no new module implementation or bridge removal in this qualification batch.
- Inventory: 94 historical READY + 8 operational READY*, 42 expansion LAB VERIFIED, 34 Preview, 36 Candidate, 70 Planned. 214/284 functional, 208/284 signed, 32 independent/100 roles, 31 bridge/108, six static write roles, 27 planned/70. No release or merge. Independent AgID review still mandatory.

## r356 — operational READY* and hardened database route qualification

- First expansion operational promotion: SQLite B-In/R-Out READY* (Linux x86_64 local administrator signed task), not RC. Exact r354 native WAL lab 47315099241/144979988745 and server-live 47315099248/144979989357 both PASS, logs checked; provider/core security and server route source blobs verified unchanged through r355. No production dynamic_qualified, release, broad delegated users, scheduler or other OS claim.
- Canonical scoped readiness record with successful native/server evidence, roles, explicit IT/EN limits and source pins. CI rejects missing, stale or mismatched scope, negative unit tests, manual and brochure status derived from canonical state. Shared broker/workspace regression and mandatory production security gates remain. Worker receipt still reports preview; scope metadata is an operational evidence classification, not a package admission claim.
- Expand existing genuine Redis, etcd and OpenLDAP labs with their own authenticated hardened local server routes and independent recovery-service checks. Preserve native wrong-input/credential/overwrite tests; no READY promotion until results verified. No new standalone workflow.
- Inventory: 94 historical READY + 2 operational READY*, 48 expansion LAB VERIFIED, 34 Preview, 36 Candidate, 70 Planned. 214/284 functional, 208/284 signed, 32 independent/100 roles, 31 bridge/108, six static write roles, 27 planned/70. No release or merge. AgID independent review still mandatory.

## r355 — independent Seafile and pCloud native API candidates and genuine HDFS evidence

- r354 exact bcc043bdb0b255f8d798e183c43d283bc9257825: all 31 push workflows PASS. Genuine HDFS 47315099396 baseline/native-r-out jobs PASS; actual signed B-In/R-In log independently verified. Separate cache copies of same disposable principal, no delegated privilege qualification. Historical native R-Out remains legacy. Alfresco repeat PASS; OpenAFS signed negative boundaries PASS, real cell pending.
- Two independent signed Linux native API candidates: Seafile library-token UUID scope and exact content ID, pCloud OAuth regional API, numeric user/folder/file IDs and content hash version. Shared orchestration only; separate provider-specific sources and manifests, no static execution. Four roles each, bounded 8/16 MiB, age, pinned SHA and double exact read, protected separate role credentials, no token forwarding to capability hosts, strict origin validation/no redirects. Write preflight exact absent target, Seafile replace=0 and pCloud renameifexists=1/nopartial=1, exact response name/size and independent readback. Both APIs may create a renamed object on a race: reject receipt and require manual reconciliation, never delete or retry. No genuine provider acceptance, whole-account backup, history, E2EE or scheduler qualification. pCloud OAuth may be broad; dedicated account and privilege attestation, not independently verified least privilege.
- Added package lifecycle/broker/role/origin negative CI, unit validation of multipart and provider capability scope, existing dependencies only. No new standalone workflow. Exact r355 CI pending.
- Inventory: 32 independent/100 roles, 31 bridge/108 signed roles, six static write roles (AFS/HDFS/iCloud), 27 planned/70. 214/284 functional candidates-or-better, 208/284 signed paths, 63/90 providers with signed module, 32/90 independent. No READY promotion or production release. Bilingual manual sources and AgID candidate evidence updated.

## r354 — OpenAFS signed exact reads, genuine HDFS signed lab and Alfresco evidence

- r353 exact e59083fb7e0cce8eb6c72dc61946b2e932258593 all 30 CI workflows PASS. Actual signed Alfresco Community four-role roundtrip 47307970256, evidence artifact 15827332531, passed all positive/negative controls and independent content checks. Record scoped field evidence, not production qualification; lab admin rather than delegated accounts, scheduler/production gates remain.
- Add OpenAFS signed Linux exact-file B-In/R-In candidate with explicit cell/volume/root and file FID, genuine OpenAFS filesystem magic, pinned non-root worker UID and matching numeric AFS token, read/list-only ACL, crypt enabled plus operator-attested modern protected transport and isolated worker/PAG/snapshot. Two independently opened descriptors, exact bytes/SHA, age and exclusive local publication; no remote writes or claim of cache freshness, no managed PAG provisioning. Real cell and full native volume/write migration pending. fcrypt alone is obsolete; modern protected network transport required, not independently verified by the module.
- Extend actual HDFS/Kerberos upstream integration fixture to sign/install the exact module and test positive B-In/R-In, wrong digest/key and duplicate destination, independent plaintext/ciphertext comparisons. Dedicated nonswappable RAM cache staging, same disposable lab principal in separate caches (not distinct privileges). Retain historical native write fixture; no signed write claim. Explicit service-host override localhost only for loopback 127.0.0.1, otherwise equals NameNode. Exact new CI pending.
- Inventory: 30 independent/92 roles, 31 bridge candidates/108 signed roles, no fully static provider, six static write roles (AFS, HDFS, iCloud), 29 planned/78 roles. 206/284 functional candidates-or-better, 200/284 signed paths, 61/90 providers with signed module, 30/90 independent. No READY promotion or production release. Bilingual manual sources and AgID evidence updated.

## r353 — signed Kerberos HDFS reads and exact Alfresco whole-object HTTP range

- r352 all 29/30 CI PASS except genuine signed Alfresco four-role lab 47292805033. Retrieved actual anonymous artifact 15821765197: metadata and identity verification succeed; first GET response validation fails before integrity reading. Implement explicit whole-object Range per native API, accept only complete 200/no range or exact complete 206, strict encoding/length, independent SHA256 and metadata verification; apply to readback after publication too. Add negative header tests and numeric HTTP diagnostic evidence. Exact root cause and actual lab outcome remain pending.
- Signed HDFS B-In/R-In candidate: independent Linux module generates dedicated rclone HDFS and Kerberos configuration, explicit NameNode/KDC/realm, pinned FILE cache digest and klist principal/validity, private nonswappable RAM staging, isolated process environment, service principal hdfs/NameNode and privacy, two independent pinned exact reads, 8/16 MiB, age authentication and exclusive local publication. No signed writes, no arbitrary backend, no fallback. Real KDC/HDFS service acceptance and runtime interoperability remain pending; historical static large-file and native write paths retained.
- Inventory: 30 independent/92 roles, 30 bridge candidates/106 roles, AFS fully static/4 roles plus iCloud and HDFS two static write roles each, 29 planned/78 roles. 206/284 candidate-or-better, 198/284 signed paths, 60/90 signed providers, 30/90 independent. No READY promotion or production release.
- Persistent engineering guidance: prefer substantial cumulative batches, minimize redundant CI, never mark untested paths READY. Update bilingual operational sources, inventory, architecture and AgID evidence.

## r352 — signed kDrive candidate and Alfresco exact read verification

- r351 29/30 CI PASS including dynamic contract, Rust focused, source-bound docs and AgID evidence contract. Alfresco real signed B-In failed; retrieved anonymous artifact 15817091939 establishes successful authorization, HTTPS product discovery, metadata and GET call; subsequent transfer failed, precise substep not yet proven. Retain all security checks; use shared bounded pinned-copy with separate header, integrity and metadata verification phases, fresh connection and independent second content GET. Actual fixture preflight waits for stable metadata and independently compares original bytes. Exact new lab still pending.
- Add independent signed kDrive exact-file four-role candidate using documented Infomaniak numeric drive HTTPS endpoint, strict dedicated folder, protected role credentials, ETag and SHA256, age, generic DAV locks with fail-closed behavior and independent readback. No real account or vendor lock qualification. Negative signed origin tests and six-target build wired. No static provider added.
- Inventory: 30 independent/92 roles, 29 bridges/104 roles, 2 fully static providers/8 roles plus 2 iCloud write roles static, 29 planned/78 roles. 206/284 candidate-or-better, 196/284 signed paths. No new READY, no merge/release. Updated bilingual workflow and AgID control evidence.

## r351 — native cloud protocol extraction and Alfresco failure triage

- r349 exact e183eee: all 29 push workflows passed. r350 Alfresco compilation passed but genuine signed Community execution failed (47282007596), generic worker failure during first positive acceptance, root cause not yet established. Add anonymous phase telemetry in role profile, API request, transfer and encryption paths, fixed-stage CI labels and failure-only enum event evidence. No qualification or unsafe diagnostic disclosure.
- Extract shared native Google Drive / Graph / Dropbox / Box protocol source from core into signed plugin family. Remove native direct CLI reservation and restore. Google reservation explicitly authorized only via signed B-Out or R-Out with role-specific profile and exact confirmation; no file creation. Bound provider to compiled module identity even inside REST client. Negative tests for role/operation/provider/ambiguous request and obsolete CLI. Preserve other legacy large-file, directory recovery and Dropbox-specific flows until equivalent signed replacement; no bridge removed from inventory in this batch.
- 29 independent candidates/88 roles, 29 bridges/104 scoped roles, two fully static providers/8 roles plus two iCloud static write roles; 30 planned/82. 202/284 candidate-or-better, 192/284 signed paths. No new READY or release; exact CI and actual account acceptance pending. Bilingual manual source and AgID control evidence updated.

## r350 — Alfresco protocol extraction and signed real acceptance

- Move native REST protocol from core to independent signed Alfresco module; all four bounded document roles preserved. Remove ambient environment password and old direct CLI dispatch, deny generic rclone Alfresco backup/recovery. Existing age ciphertext format unchanged; old command callers must use signed dynamic-execute with private role profiles. This is a development branch, not production release.
- Convert genuine Community 25.2 lab to sign/install the actual independent package and exercise all four roles, wrong role profile, wrong digest/key, duplicate output, wrong confirmation, independent content comparison. New exact-head CI pending; earlier static Community acceptance historical only. Delegated least privilege, whole repository, ACL/version history and full scheduler routing remain pending.
- Inventory: 29 independent candidates/88 roles, 29 bridge candidates/104 scoped roles, two fully static providers (eight roles) and two iCloud static write roles; 30 planned/82. 202/284 candidate-or-better, 192/284 signed paths. No new READY or production qualification. Bilingual operational sources and AgID control evidence updated.

## r349 — independent HPC candidates and exact expansion authorization

- r348 exact 2f1394cd: 29/29 push workflows PASS, including six-target signed module contract 47277879661, source-bound docs 47277879487 and AgID evidence contract 47277879474.
- Add independent DAOS dfuse and EOS explicit FUSE subtype mounted-file candidates, eight roles. Require pinned mount ID, distinct role profile, provider-specific source/type and RO/RW, no generic FUSE impersonation; bounded age/SHA and exclusive local or mounted publish/readback. Direct XRootD protocol, native DAOS pool/container identity, real EOS subtype/atomic creation, metadata and real service qualification pending. No READY promotion.
- Harden shared mounted-file adapter for role/ID binding, path separation, private single-link ciphertext; negative checks against actual ext4 and forged HPC claims. Reserve all 53 expansion IDs in signed broker, deny planned IDs and unsupported roles; inventory gate checks exact allowlist. Add mandatory independent architecture to AGENTS.md. All new providers independent; no bridge removed in this batch.
- Inventory: 28 independent candidates/84 roles, 30 bridge candidates/108 scoped roles, two fully static providers (eight roles) plus two iCloud static write roles; 30 planned providers/82 roles. 202/284 candidate-or-better, 192/284 signed paths, 58/90 providers with signed module, 28/90 independent. Update bilingual operational sources, architecture and AgID evidence candidates. No merge or release; exact CI pending.

## r348 — signed iCloud read-only candidate and credential hardening

- Prior follow-up df003be5: Rust focused validation 47276729854 and source-bound documentation 47276729883 PASS. r347 dynamic module contract 47275818539 and AgID evidence contract 47275818501 PASS; full exact-head acceptance is separate.
- Introduce signed Linux iCloud B-In/R-In only. Pinned protected dedicated configuration SHA256, fresh private copy for each independently pinned exact-object read, cleared inherited environment, mandatory TLS verification, bounded zeroized memory, authenticated age R-In and exclusive local publication. Remote writes denied at broker and ABI. No account-ID proof or genuine Apple acceptance yet; Apple session refresh requires operator-managed original configuration.
- Migration gate now counts partial bridge roles explicitly: 26 independent candidates/76 roles, 30 bridge candidates/108 scoped roles, two fully static providers (HDFS/AFS, eight roles) plus two iCloud write roles static, 32 planned/90 roles. 184/284 roles with signed paths, 56/90 providers, 194/284 candidate-or-better. No READY promotion or production release.
- Update bilingual iCloud workflow and AgID candidate evidence; six-platform build, signed negative broker/ABI tests pending. No claim of independent AgID certification.

## r347 — three signed service bridges and canonical Box manual source

- r346 observed 24 push workflows PASS, 4 still in progress (including dynamic contract), one document workflow failed because Box was absent from canonical expansion workflow input. All six native builds, mounted and signed DAV jobs passed; AgID evidence contract PASS. Fix Box bilingual workflow input, drive independent module labels from migration inventory, validate expansion documentation coverage before PDF build. No PDF generation success claimed yet.
- Add signed GitHub, Kubernetes, anti-ransomware-vault (6 scoped roles). Explicit scoped GitHub token/account/repository IDs, isolated Git/gh environment, fixed LFS URL, bounded read output. Kube Service-only export and different namespace create-only ClusterIP restore with dry-run/independent GET. WORM explicit HTTPS writer/recovery capability, writer never receives private age identity, escrowed full immutable receipt, active retention and authenticated age recovery. Negative broker/request tests added; real signed field qualification pending. No new READY.
- Update IT/EN source and AgID evidence candidates. 26 independent candidates/76 roles, 29 bridges/106 roles, 3 static-only/12 roles (iCloud, HDFS, AFS), 32 planned/90 roles. 194/284 candidate-or-better, 182/284 dynamic. Full independent AgID review and runtime SBOM pending; no merge or release. Exact CI pending.

## r346 — four signed native cloud providers, first planned closure in this batch

- r345 exact implementation 8ea9314: 26 successful push workflows, two cancelled by YAML-only correction, one invalid workflow; c826f1e replacement: all three workflows PASS. Dynamic contract 12/12 jobs PASS including six OS/CPU targets, real Apache DAV, signed SAN/LVM, mounted filesystem, server and virtual-storage boundaries. AgID evidence contract PASS, not certification.
- Add native Google Drive, OneDrive, Dropbox signed bridge candidates and new independent Box module: 16 bounded exact-file roles, protected role-specific tokens, exact account/folder/file/version, SHA256, authenticated age, create-only publication and readback. Box planned -> candidate for all four roles; no READY promotions. Real cloud account qualification pending. Box generic browser remains distinct; old generic backup and legacy native restore reject Box so no unsigned Box backup path.
- Add native cloud negative signed profile/role tests and URL/ID guards; update bilingual legacy manual sources, dedicated Box chapter source and expansion status. 26 independent candidates/76 roles, 26 bridges/100 roles, 6 static-only/18 roles, 32 planned/90 roles; 194/284 implemented/candidate-or-better, 176/284 dynamic. Exact CI pending; no merge or release.
- AgID evidence mapping updated for native OAuth boundaries, signed URL handling, independent version/digest checks and scoped broker execution. Complete runtime SBOM, detailed official clause mapping and independent review remain outstanding.

## r345 — six signed provider bridges and iSCSI compile repair

- r344: AgID evidence contract and CI policy PASS. 27 other workflows failed; common Rust E0277 regression in iSCSI prepublication callback (two errors converting io/boxed errors to String). Map to fixed sanitized errors, retain descriptor and kernel identity checks. Linux compilation and all affected tests must be rerun.
- Add signed RBD, Proxmox, PBS, VMware, oVirt and Alfresco candidates: 20 scoped roles. Ceph explicit non-admin client, protected conf/keyring, FSID and secure messenger; separate archive writer/readback; immutable snapshot recheck before commit. PVE/PBS offline media, VMware create-only new VM, oVirt typed offline disk. Alfresco explicit protected role-specific password, pre/post metadata, reject partial responses. VMware/oVirt broker rejects unsupported roles.
- DAV synthetic lab waits for strong ETag; previous error after B-In/B-Out remains unconfirmed. Keep strict checks, no READY promotion. Signed malformed-request and broker authorization tests added; genuine provider qualification remains pending.
- Pin checkout references in selected production/release and WebDAV workflows to existing project-approved immutable v4.2.2 commit. Remaining mutable action references, complete SBOM, detailed AgID clause mapping and independent review remain open.
- Inventory: 25 independent candidates/72 roles, 23 bridges/88 roles, 9 static-only/30 roles, 33 planned/94 roles. 48/90 with scoped dynamic path, 160/284 roles; 190/284 functional roles unchanged. Bilingual manual source updated. No merge or release; exact CI pending.

## r344 — four signed SAN bridges and AgID evidence binding

- r343 exact 0b8d36e: five push workflows PASS, dynamic six-platform builds and server/mounted-family jobs PASS; signed Apache HTTPS lab failed after two successful operations. Add role markers, sanitized method/status logging, explicit strong ETag and direct independent read proof; no DAV READY promotion.
- Four signed iSCSI, FC, LVM and NVMe-oF packages: typed native snapshot B-In, attested mounted archive B-Out/R-In, create-only offline-image R-Out (never raw block write); test real unrelated loop device rejection, malformed requests and no writes. Add genuine LVM2 signed four-role roundtrip using existing disposable real LVM lab; other native provider roundtrip and clustered qualification remain required. RBD explicit cluster credential binding pending. Harden iSCSI descriptor identity at open and prepublication.
- AgID evidence digest binds policy fields, git executable modes and streaming tracked bytes, excluding only bounded review records and mutable review fields. Add focused evidence CI, digest mutation tests and locked Rust component inventory (not complete SBOM). No independent review claimed. 25 independent candidates/72 roles, 17 bridges/68 roles, 15 static-only/50 roles, 33 planned/94 roles. No READY promotion. Exact CI pending.

## r343 — mandatory AgID secure software development compliance

- Permanent requirement for all source, native apps, server, plugins, scripts, packaging and CI. Official catalogue 2024 annexes A-D. Add AGENTS.md, bilingual policy and 18 internal control families pending independent review; detailed official mapping and substantive assurance outstanding.
- Add fail-closed exact-source evidence checker and negative tests; reusable security scan validates schema; Production Gate blocks publication until reviewed. Existing assertion gate refuses optimized Python.
- Harden owner-only credential descriptor read against changes; SSH input rejects expansion, hardlinks and wrong owner. DAV test credentials moved to stdin, htpasswd restricted. Preserve provider counts: 38/90 dynamic candidates; 124/284 scoped dynamic roles. No READY promotions, no release. Exact CI pending.

## r342 — signed S3/WebDAV/ownCloud/Nextcloud bridges

- r341 exact b83ef8e: dynamic contract six targets, genuine NFS/Samba/GlusterFS, signed SSH/SFTP, PostgreSQL/MariaDB, SQLite, LDAP, libvirt and other labs PASS; remaining workflows running when checked, no observed failure.
- Add four independent signed Linux task candidates with four roles each; protected private config and role-specific credentials, exact immutable version/strong ETag, SHA256, authenticated age, create-only publication and independent readback. S3 ciphertext COMPLIANCE Object Lock; plaintext restore only versioned bucket with explicit no-lock proof. DAV generic lock or vendor identity/conditional create. No inherited credential environment or static fallback.
- Add real Apache HTTPS signed four-role lab and negative profile/ETag/SHA/key/overwrite tests; retain actual vendor-specific and S3 lab qualification as pending, not certified. Scope 8 MiB plaintext / 16 MiB ciphertext, no whole tree, full native scheduler migration or cross-platform execution claim. 25 independent candidates/72 roles, 13 bridges/52 roles, 19 static-only/66 roles, 33 planned/94 roles. No READY promotions. Bilingual manual source updated. Exact CI pending.

## r341 — repair mounted wrapper generation and extend signed SSH/GPFS family

- r340 exact 216fa48: focused Rust core, documentation and CI policy passed. Dynamic module compilation failed on all six targets due to two substring substitutions corrupting PROVIDER/FS_TYPES constants. Correct all nine wrappers; add inventory-bound static wrapper checks in migration validation.
- Add separate signed GPFS CES NFS/SMB client bridge (not native IBM Storage Scale) and SSH/SFTP four-role bridge around the existing scoped native operations, with private paths, exact target confirmation, redacted receipts and no automatic fallback. Disable inherited OpenSSH config for B-In. 25 independent candidates/72 roles, 9 bridges/36 roles, 23 static-only/82 roles, 33 planned/94 roles. No READY promotions. Extend existing NFS/SMB CES and real OpenSSH/SFTP labs to the signed routes, with wrong host, key, confirmation, duplicate and independent readback checks. Update bilingual manual sources. Exact r341 retest pending.

## r340 — nine signed mounted-filesystem modules in one batch

- Immediate preflight correction: network lab explicitly builds the signed plugin host; local protected paths must be on a different filesystem device as well as a different mount ID, rejecting bind aliases conservatively. This is intentionally more restrictive than checking path prefixes alone.

- r339 exact d2bfaa3: Rust focused 47234057487, signed native contract 47234057508, RDX/Restic/Borg 47234057498 and source-bound documentation 47234057484 PASS.
- Implement nine independently signed Linux mounted exact-file adapters (POSIX, NFS, SMB, CephFS, GlusterFS, Lustre, SSHFS, BeeGFS, OrangeFS) with fixed module identity, canonical exact mount, pinned source/type/descriptor mount ID, read-only attested input, 8 MiB plaintext / 16 MiB ciphertext, SHA256, age authentication, private local encrypted staging, explicit NEW-MOUNT confirmation, create-only output and independent readback. No automatic remote delete; interrupted output requires reconciliation. No whole-tree/incremental/ACL or cluster lease migration claimed.
- Seven legacy modules are explicit bridge candidates; existing static jobs remain separate pending complete scheduler/lease/UI routing migration, no automatic fallback. BeeGFS and OrangeFS four roles each move planned to candidate; real providers still require field labs. Added actual local mount and existing NFS/SMB/GlusterFS lab integration plus negative cases and six native build targets. 25 independent modules/72 roles, 7 bridge modules/28 roles, 25 static-only/90 roles, 33 planned/94 roles. No READY/dynamic_qualified promotion. One batch commit, no merge or release; exact r340 CI pending.

## r339 — pinned Restic manifest and fail-closed migration validation

- Verified exact r338 baeddf91: 30 successful push workflows, one successful PR documentation review, one intentionally skipped duplicate; corrected Galera 47232157810, Oracle Free 47232157498, raw disk 47232157381 and RDX/Restic/Borg 47232157362 PASS. Historical readiness remains unchanged.
- Restic B-In/R-In now checks the full native snapshot fingerprint and exact ordinary-file type/size from bounded JSON metadata both before extraction and before publication; rejects absent/duplicate/wrong-type items. Adds native lab negative cases for symlink, directory, wrong snapshot and wrong byte count plus parser regression tests. No expansion of scope or production READY claim; exact r339 retest pending.
- Migration gate explicitly rejects Python optimized mode and verifies independent module manifests for every extracted provider; all 90 providers and 284 roles remain mandatory. Record Oracle and corrected Galera/Borg evidence without promoting candidates. One batched commit; no merge or release.

## r338 — signed Oracle migration, Borg import and recovery hardening

- r337 exact 099deffe: 32 success, one intentionally skipped duplicate, one Galera failure. PostgreSQL16/MariaDB11.4 signed roundtrip 47229185741, MySQL8.4 47229185768, Patroni TLS 3-node 47229185712, WAL/binlog 47229185733 and six-target native contract 47229186076 PASS. Galera rejected the degraded 2/3-node backup but test expected a legacy stderr string; replace with no success receipt, independent native quorum size and unchanged encrypted snapshot count; full corrected Galera run pending.
- Oracle RMAN B-In/R-Out: move bounded closed-piece preservation outside compiled core, independent signed module, owner-only age identity, canonical paths, exact new destination confirmation, prepublication complete piece fingerprint guard, no legacy CLI. Actual Oracle Free PDB/CDB restore, SCN PITR and RMAN RESTORE VALIDATE lab now routes through signed installation. It is not live Oracle orchestration, RAC/ASM/TDE or production qualification. Existing historical READY scope unchanged; exact r338 qualification pending.
- Borg 1.x native repokey single-file B-In/R-In extends the existing interoperability module: pin archive name/full fingerprint, exact ordinary item size/type, enforce local offline read-only mount identity, private passcommand/cache/security directory, no repository writes, authenticated digest and create-only publication. Same combined RDX/Restic lab extended with actual Borg and negative cases, no additional standalone workflow. Restic remains lab_verified scoped; Borg new evidence pending, Kopia and full-tree import open.
- Raw block B-In stages encrypted data privately and publishes only after final block identity/read-only verification; no plaintext staging on backup. Full production CI now passes full_suite=true to require actual source-bound PDFs even on same-repo PR; draft dedup unchanged. One push, no merge. 23 modules/64 roles, 21 with prior scoped lab evidence (Galera rerun pending); 32 compiled legacy/118 roles, 35 planned/102 roles. 50 expansion lab_verified, 4 GCS candidate, 102 planned. No new READY or dynamic_qualified.

## r337 — engine-bound PostgreSQL and MySQL signed migration

- r335 signed LTFS/FUSE and mhVTL acceptance 47224097860 PASS, r336 signed RDX/Restic acceptance 47225289012 PASS, six native platform + server contract 47225288678 and core 47225288704 PASS; r336 25 successful, one duplicate skipped and one running at initial check. Tape, RDX and Restic evidence consolidated; 50 expansion lab_verified, 4 GCS candidate, 102 planned. Evidence is bounded to tested scope; no new READY or production dynamic_qualified.
- Move shared logical DB adapter outside core, remove static CLI dispatch and build separate signed postgresql and mysql cdylibs with fixed engine and role authorization, owner-only profile/credential/key validation, no inherited DB env and suppressed client stderr. Keep full logical streaming encrypted store, exact target confirmation, native create-new restore, Galera/Patroni leader guards; reject wrong engine and existing target. PostgreSQL/MySQL/MariaDB real native test, Galera, binlog PITR, MySQL 8.4 and Patroni labs use actual signed installation via CI-only request adapter. No native physical WAL/GTID orchestration or new production readiness claim. 22 modules/62 roles, 19 prior field evidence; 33 legacy/120 roles still compiled and 35 expansion/102 roles planned. Exact r337 CI pending. RC preflight now explicitly requires signed Patroni and RDX/Restic laboratories and the strict complete-dynamic migration check before assembling RC artifacts.

## r336 — batched independent RDX and native Restic import candidates; avoid duplicate CI

- r335 exact 78fd52c8 partial native regressions green at initial check; virtual tape and remaining checks not yet confirmed. Preserve historical scope; no dynamic READY promotion.
- Two independent signed modules added together: optical-rdx B-Out/R-In mounted RDX-class filesystem (shared removable guards; optical WORM and physical RDX pending), restic-borg-import B-In/R-In native Restic local read-only pinned snapshot file import (Borg/Kopia pending). Both have explicit bounded candidate scopes, negative role tests and real disposable acceptance configured. 20 independent modules/58 roles, 16 prior signed field evidence, 35 legacy still compiled/124 roles, 35 new planned/102 roles. Expansion 46 lab_verified, 8 candidate, 102 planned. No merge or release.
- Single batch push; avoid duplicated expensive diagnostics and PDF generation for this same-repository integration PR, retain lightweight PR documentation review, full gate unchanged. Provider labs remain triggered by changed common dependencies and actual affected provider paths; no skipped-as-PASS claim.

## r335 — migrate Tape Library to an independent signed native module

- r334 exact b3c1954c: all six workflows PASS, including eight-job dynamic native contract and real HTTP SQLite replay/status 47222350627, Rust core 47222350702, diagnostic and operational PDF checks. No new READY claim.
- Tape Library B-Out/R-In: move LTFS create-only ciphertext, receipt inventory, encrypted multi-cartridge plan/write/read/assembly and Linux SCSI changer inventory/movement into independent cdylib; remove old core modules and direct CLI commands, restrict collision exception to exact catalog roles. B-Out includes expressly confirmed robot load/unload, R-In inventory/read/assembly only. Existing native guards preserved; no raw tape write by module, no formatting or physical certification. CI real LTFS and mhVTL scripts migrated to signed install/task adapter; exact tests pending. 18 independent modules/54 roles, 16 prior signed field evidence, 35 legacy still compiled/124 roles, 37 new planned/106 roles. Catalog scoped READY 94 unchanged, not dynamic production qualification.

## r334 — durable standalone dynamic invocation reconciliation

- r333 initial exact code 7befab03: Raw Disk, OpenLDAP, SQLite, Redis/etcd, Libvirt, SSH/SSHFS, FTPS, Swift, HTTPS and Azurite native acceptance PASS; final e259a634 Linux x86_64/aarch64, macOS x86_64/aarch64 module contracts and server unit/inventory PASS when checked; Windows and new HTTP lab still running. Superseded diagnostic macOS job cancelled, not failed test.
- Local dynamic service requires separate canonical owner-private MULTI_BACKUP_DYNAMIC_JOURNAL directory. Every client-generated 128-bit invocation ID is recorded create-only and fsynced before any provider side effect; separate terminal record is fsynced after worker cleanup. Duplicate ID returns conflict; missing/partial terminal record remains unresolved, never automatically replayed. Admin-only status GET and GUI lookup by invocation ID; no request, profile, receipt, credential, or error stored in journal. Journal bounded to 8192 entries, manual archive after reconciliation; not distributed fencing or durable queue. Tests include duplicate admission, terminal immutability, unresolved record, path validation and HTTP replay/status with native SQLite. Exact r334 CI pending. Counts unchanged, no READY promotions or merge.

## r333 — pinned standalone server task routing and Raw Disk qualification

- r332 exact implementation 9977f66a: 21 technical workflows PASS, including raw block 47218019941, Rust focused 47218019777, six-platform native contract 47218019757, real WebDAV 47218019887, LDAP 47218019657, PostgreSQL/MariaDB 47218019728 and Oracle RMAN 47218019748. Final docs-only head 640d037a: docs 47218184090 and diagnostics 47218184101 PASS. Superseded documentation runs cancelled. Raw Disk B-In/R-Out now lab_verified; 46 expansion lab_verified, 4 GCS candidate, 106 planned. 17 dynamic-only modules/52 roles, 16 prior field evidence. No new production READY.
- Standalone Linux server opt-in task service: MULTI_BACKUP_DYNAMIC_TASKS owner-only schema-1 JSON, MULTI_BACKUP_PLUGIN_HOST canonical provisioned host, existing module root/policy; cluster mode refuses configuration. At most 64 preconfigured tasks, one running at a time; each binds module, exact signed digest, role, owner-only request and SHA256, deadline. Browser gets only ID/plugin/role/digest/opaque revision; explicit confirmation, owner admin session, same-origin and CSRF required. Re-read allowlist and policy per invocation; pin checked inside shared package lease. Receipt to owner admin only, no request/receipt/error in audit. HTTP disconnect does not cancel the task. Minimal GUI list/run and configuration/negative tests. Independent recovery authorization is mandatory for every task in hardened mode. Added real HTTP acceptance using signed installed SQLite, authenticated backup/restore and independent native readback, missing gate/session/CSRF/recovery approval, stale revision, request tamper and revocation denial. No arbitrary payload, per-user credential broker, durable job queue, automatic retries, hostile-code sandbox or cluster routing. Exact CI pending; no merge or release.

## r332 — independent offline raw disk/partition image candidate

- r331 exact 63b6eebb: signed installation + native OpenLDAP 47217155749, mounted removable media 47217155797 and HTTPS 47217155785 PASS; remaining workflows still active at initial check. No production READY promotion.
- New raw-disk independent signed module B-In/R-Out: Linux canonical offline read-only block node, exclusive read-only open, pinned major/minor, exact size (up to 4 GiB) and SHA256. Stream into create-only age; restore authenticated data into a private new regular image, independently hash before publishing and refuse existing destinations. No direct writes to devices, no mounting, no bare-metal or physical-media qualification. Real disposable loop/ext4 CI includes signed install, wrong pin/key/confirmation and mounted/writeable device denial, independent restored filesystem readback. Exact CI pending.
- Planned decreases 108 to 106, 17 independent dynamic candidates/52 roles, 15 with prior real lab evidence. Expansion 44 lab_verified, 6 candidate, 106 Planned; legacy 94 scoped READY/34 Preview unchanged. Updated migration gate, six-platform build, diagnostic provider allowlist and bilingual source manuals. No merge or release.

## r331 — OpenLDAP qualification and actual signed installation across real labs

- r330 exact 7e5b3cea: OpenLDAP 47215649674 PASS with independent isolated native LDAP search, encrypted backup/restore and typed diagnostic export. Both roles promoted to lab_verified. Expansion now 44 lab_verified, 4 candidate (GCS), 108 Planned. Sixteen dynamic-only candidates/50 roles; fifteen have prior real signed lab evidence. No new production READY.
- r330 core 47215648284, diagnostic 47215660294, docs 47215648731, libvirt 47215652981, Redis/etcd 47215652190, SQLite 47215648101, Swift 47215648123, FTPS 47215649756, HTTPS 47215648848, Azurite 47215648352, SSH 47215648099 and SSH/SSHFS 47215651821 PASS; six-platform contract and Ceph RGW not yet complete when checked.
- Shared CI signing fixture and independent Swift/FTPS/HTTPS labs now stage exact signed packages separately and use the real dynamic-install CLI, check the receipt, unchanged policy, byte-for-byte installed files and duplicate rejection before provider tasks. No direct copy into installed modules, no production signer. Existing native service and negative backup/restore tests remain; exact r331 CI pending. This tests local Linux packaging, not remote distribution or integrated server/desktop routing.
- Source-bound manuals and inventory synchronized; no merge or release. Remaining common gates: integrated routing, per-user credential isolation, worker sandbox, cross-platform execution and production signed delivery.

## r330 — coordinate signed task admission with package mutation

- r329 source 247398bb: Rust focused validation 47214482747 PASS and all six native contract platforms plus server inventory 47214482811 PASS. Source 4a63de1f: diagnostics 47214582776 and source-bound documentation 47214582786 PASS. These are historical exact-source results, not r330 certification.
- Local Linux signed execution now takes a shared root-wide lifecycle lock before policy verification and holds it through child receipt and cleanup. Install/update/remove require the same exclusive lock, fail immediately if busy; unresolved private transactions deny new tasks as well as mutations. No automatic drain queue, active revocation, hostile-worker containment or cross-node enforcement. Tests cover exclusive mutation blocking admission, shared lock blocking removal, interrupted transaction and re-admission. Exact r330 CI pending.
- LDAP 47214582851 got past socket bind but failed writing its nonstandard PID file. Keep AppArmor and private network namespace, add private mount namespace with a disposable bind-mounted runtime directory at /run/slapd and canonical PID/args paths. Independent content verification and negative cases unchanged. Exact rerun pending.
- Counts unchanged: 94 historical scoped READY, 34 Preview, 42 expansion lab_verified, 6 candidate, 108 Planned. Sixteen dynamic candidates/50 roles, 14 with prior lab evidence; no fully production-qualified module. No code merge or release.

## r329 — unblock six-target contract, isolate LDAP readback and record libvirt qualification

- r328 code source 0353b426: signed libvirt native offline backup/recovery acceptance 47208933379 PASS; both expansion roles become lab_verified, not READY. 14/16 independent dynamic candidates now have earlier signed lab evidence. Expansion 42 lab_verified, 6 candidate, 108 Planned. No production promotion.
- Rust focused 47208933191 and six-platform dynamic contract 47208933335 failed the same mixed-CPU drift regression: the fixture already uses version 1.0.1. Correct the test to use genuinely distinct 2.0.0, assert inequality, and add signer/role/rejection drift cases. Do not weaken cluster comparison or authorization. Exact CI required.
- LDAP 47208933316 successfully completed authenticated backup and create-only restore but independent slapd bind failed with errno 13 on the Unix socket. Use a private network namespace and loopback TCP, leaving AppArmor enabled; keep independent LDAP content verification and all negative cases. Exact CI required.
- r328 documentation-only source b7ceaece: diagnostics 47209218146 and documentation 47209217960 PASS. Refresh stale full provider matrix from the authoritative expansion and migration inventories. No code merge on main, no RC release. Remaining common gates: integrated signed routing/worker isolation, credentials, lifecycle and exact-source native qualification.

## r328 — qualify mail collision exception and fix independent LDAP service startup

- First corrected mail dynamic lab PASS 47207627204 on ad992c07. Record exact evidence without claiming current-source or production qualification.
- Libvirt independent Linux offline QEMU candidate B-In/R-Out: pinned actual shutoff domain and inactive XML, single standalone BIOS x86_64 QCOW2 (64 GiB cap), streaming encrypted store, verified create-only recovery directory and new validated XML, independent native libvirt define in isolated lab; no automatic registration, boot, live or multi-disk certification. Planned 110 to 108; 16 dynamic candidates / 50 roles, 13 previous real lab passes.
- Require real ABI probe before package publication, reject signed wrong ABI without replacing old package, verify newly installed fixture task. Interrupted lifecycle state is flagged by inventory, and user/admin manuals and architecture track CLI workflow. No automatic authorization, live job drain or package distribution.

- Add Linux local signed package install/update/remove CLI and broker lifecycle: fresh independent approval, exact digest/confirmation, private staging and lock, atomic no-clobber/exchange, removal after revocation, strict known-file cleanup. Interrupted transaction blocks further mutations. Unit/integration fixture covers tamper, stale approval, duplicate, update, revocation and preservation. No automatic policy mutation, remote delivery, cluster or GUI execution; exact CI pending.

- r327 exact 4d0fa6a: core 47192363620, signed native matrix 47192363659, diagnostics 47192363704, SQLite 47192363780, Redis/etcd 47192363687, Ceph 47192363762, documentation 47192363601 PASS. Eight PDFs verified on main. LDAP 47192363886 failed only at independent service contact after successful encrypted backup/restore. Mail 47192363740 failed at broker legacy ID collision; SSHFS job passed.
- Permit only the fully extracted mail-server catalog ID, only B-In/R-Out; other compiled IDs remain reserved. Signed fixture tests wrong role and still-reserved SSH ID. Inventory gate enforces exact agreement with removed legacy routes.
- LDAP independent lab uses disposable private directories in standard distribution AppArmor paths, foreground service, explicit readiness and synthetic-only startup log on error; no security policy disabled. Exact rerun pending.

# Multi Backup development status

**Last existing working release:** 0.1.0-r018-rc1 (Python/Tk); **main development baseline:** Rust-native r037 preview  
**Repository:** https://github.com/desalvo/multi-backup  
**Baseline:** migrated from desalvo/github-backup 0.1.0-r001; new project namespace and plugin architecture.

## r327 — verified Redis/etcd and OpenLDAP offline candidate

- Linux worker no-new-privileges guard before task load, waitid WNOWAIT process-group cleanup before reaping, explicit error for lingering receipt channels, and negative signed fixture for surviving descendants. Does not sandbox existing privileges or code escaping the group. CI required.

- Migrate existing mail-server B-In/R-Out to independent signed module, remove direct static mail functions/CLI, retain shared SSH/store primitives and native Dovecot/Cyrus operator import. Existing real SSH native mail tests now use dynamic-execute; exact migration qualification pending. 15 dynamic-only candidates / 48 applicable roles; no READY promotion based on extraction alone.

- Exact r326 source 5bf046c0: Redis and etcd native labs 47188443547 PASS; SQLite encrypted worker telemetry 47188443458 PASS; core 47188443684, diagnostics 47188443874, six-platform contract 47188443779, documentation 47188443541 PASS. Eight PDFs published on main, no code merge. Redis/etcd 4 candidate roles promoted to lab_verified.
- OpenLDAP signed independent offline MDB B-In/R-Out candidate: exact pinned offline snapshot copy, fixed standard schema, bounded private RAM, native LDIF export, age and digest authentication, native import into new directory, independent isolated LDAP search CI and anonymized telemetry. No live database, config, ACL, replication or 389 DS certification. Planned 112 to 110; 14 dynamic candidates / 46 roles.
 
## r326 — two more second-tranche candidates and verified documentation

- Instrument Redis and etcd transfer, integrity, authorization and native restore phases; verify real SQLite worker integrity events via encrypted support export in the live test. Architecture diagrams and manuals track 13 dynamic candidates and typed worker channel. No production qualification claim until exact CI.

- Add opt-in Linux worker telemetry transport: fixed 8-byte typed datagrams, strict broker decoding, max 256 messages/task, canonical provider assigned by broker, origin tagged, no text or operational receipt. Close-on-exec prevents helper inheritance; synthetic signed fixture tests malformed message and crash capture. Best-effort transport, not a hostile-code anonymity guarantee or sandbox. etcd native restore allows bounded 128 MiB file segments for its preallocated WAL while snapshot stays <=8 MiB.

- r325 exact source f23996f5: SQLite signed WAL online/restore lab 47172938627 PASS, six native target builds 47172938651 PASS, Rust core 47172938778 PASS, diagnostics push 47172938682 PASS. Duplicate PR diagnostic 47172949484 had macOS cancelled (no test failure), Linux/Windows PASS. Signed Azurite 47172801695 and ZFS/Btrfs 47172801708 PASS on 4b866e2e. GCS field, actual Azure and physical media pending.
- Main documentation-only publication verified: six manuals/architecture PDFs and two brochures from 47172938681, source f23996f5. No code merge or stable release.
- New real native candidates: Redis RDB via pinned private Unix socket, owner-private credential, native checker and new-file restore; etcd v3 mTLS loopback, exact cluster ID, snapshot and isolated member restore. Both use private nonswappable RAM, age, bounded 8 MiB and strict role-specific schemas. Two genuine-service CI labs independently start recovered servers and verify values; no PASS until CI finishes. AOF, Valkey, cluster, Kubernetes and large-scale scope not qualified.
- 13 independent dynamic candidates, 44 applicable roles. Planned decreases 116 to 112; SQLite 2 candidate roles promoted to lab_verified only. No READY promotion.

## r325 — first second-tranche provider candidate

- Mounted media signed Linux lab 47172282167 PASS on 1aae09bf (four roles, disposable ext4 image; no USB/macOS/Windows qualification). Standalone SQLite RAM snapshot normalized to DELETE journal mode before digest/encryption, leaving source WAL untouched. 11 independent dynamic-only candidates (40/284 applicable roles); 6 candidates have earlier real signed lab evidence, 5 await qualification. Production routing/package/sandbox still open.

- SQLite independent signed module, B-In and R-Out: system SQLite online backup API, real WAL snapshot with 8 MiB limit, private nonswappable RAM staging, integrity_check, age encryption, exact new-file recovery and independent digest. Dedicated real SQLite WAL writer CI and negative tests. 2 planned roles become candidates, not READY. No previous static SQLite adapter; dynamic-only from inception.

## r324 — verified dynamic-only labs and document reflow

- Unix local diagnostic retention (30d default, 1–365 configurable), 64 sessions per owner-private root, 2 MiB / 4096 events per session; root/session locks, no recursive arbitrary deletion, skip active sessions and exports. New quota/cleanup regression tests. Server-wide quota, export retention, GUI/ACL and child events remain pending. Worker fixed trusted system command search path includes sbin for storage utilities; no inherited PATH.

- All ten tranche-one providers (38 roles) now have independent task modules, with no former direct native CLI route. Azure Blob/GCS and ZFS/Btrfs share protocol source outside core, but bind profile identity to the separately signed provider. Mounted removable media retains UUID/device/detach protections. Existing generic attached-store services remain core; no raw disk partition/format or Windows/macOS media certification is claimed. Existing real labs reworked to exercise signed module task receipts; real GCS, Azure cloud, native task sandbox, lifecycle and exact-head CI still pending.

- On source 04cd6aac2869fddc1d5409b3259a8ba07f18cba4: real signed Swift (47151433521), HTTPS (47151432929), FTPS (47151432878), rsync (47151433056), three-node RADOS (47151432732) and native six-target contract (47151432783) all PASS. On 0bc55827 diagnostics PASS (47151617606). No production promotion: packaging, isolation and application routing remain incomplete.
- Documentation 47151617563 failed only after PDF rendering at English server guide page 62 (39% vertical use). Anchor the expansion matrix heading to four rows rather than the whole 53-row table; preserve all entries, repeat headers, keep final independent layout threshold unchanged. Exact-source rebuild required.

## r323 — dynamic-only cutover, no historical compatibility requirement

- Owner confirmed that no historical plugin has actually been used. No unused provider or archive compatibility fallback is required. Actual protocol source and embedded helpers now live solely in independent Swift, HTTP, FTP/FTPS, rsync and RADOS crates. Removed static imports, feature flags, direct CLI dispatch and old field-lab paths for all five; 18/284 applicable roles have static execution removed, 5/90 provider candidates. Shared streaming/archive helpers are core services.
- Introduce task ABI v2 with bounded 64 KiB private operational JSON receipts over a nonblocking pipe; invalid/oversize results fail closed and neither receipt nor stderr enters diagnostics. No older task ABI fallback. Receipts may contain private remote object identifiers; authorized job metadata must remain protected.
- Signed real Swift four-role tests passed on earlier candidate runs 47143272205 and 47147211366. HTTP previous CI 47147210947 failed on missing dev dependency hex; explicitly added dependency and lock entry. Native contract previous run 47147211423 failed because of duplicate fixture symbol; corrected fixture and retained crash/role/receipt tests. Re-run latest SHA; no claim of latest qualification.
- Real FTPS STOU, OpenSSH rsync and three-node RADOS field tests invoke only signed modules. Test signers are ephemeral and never published. Cross-platform native compilation and new ABI execution tests configured. No production package publication.
- Updated source-bound user, server and architecture manuals, complete brochure data, and migration gate. 85 providers remain to be migrated or implemented. Restricted worker, child telemetry, UI, lifecycle, signing trust, cluster routing and full qualification pending. No READY promotion or production RC.

## r322 — crash-safe diagnostic support and second native provider candidate

- Verified Swift dynamic Linux parity on earlier SHA: 47143272205, actual service, signed Ed25519 native module all four roles PASS including unauthorized role denial. Native contract 47143935347: Linux x86_64/ARM64, Windows x86_64/ARM64 and macOS Intel PASS; macOS ARM64 pending. Earlier evidence retained; new exact-head tests required.
- User PDF layout uses bounded deterministic typography/illustration reflow retries on measured density failure; final strict six-PDF gate unchanged. Main documentation-only publication workflow awaits valid source-bound artifact.

- Signed task broker uses a sealed anonymous Linux memory descriptor, no regular request spool. Worker prevents conventional core dumps and zeroizes request on normal exits. Signal termination is classified without signal number, raw stderr or request contents. Added real subprocess crash/revocation/role denial regression.
- Add encrypted diagnostic export with an explicit public age recipient and create-only destination; CI checks independent decryption and duplicate/invalid recipient denial. Raw local archive remains an explicit option. Windows persistence still fail-closed. Child detailed events, quotas, GUI/API, ACL and full sandbox remain pending.
- Extract actual HTTP/HTTPS protocol B-In/R-In into independent cdylib; transitional legacy-http feature remains enabled until signed real TLS parity and routing are qualified. Two providers / six applicable roles now have independent module candidates (Swift 4 + HTTP 2), zero fully migrated. Add six-platform build and real HTTPS signed roundtrip CI. Canonical expansion diagnostic provider names replace command aliases.
- No role-readiness promotion, no stable release, no main source merge. Eight exact-source public PDFs still gated on rendered layout and complete final brochure matrix.

## r321 — mandatory signed dynamic migration and anonymous-by-design diagnostics

- Swift static live TLS four-role acceptance 47140350333 PASS, core 249 unit tests PASS in 47140350472. Expansion 34 lab_verified, 4 GCS candidates, 118 Planned; legacy 94 READY/34 Preview unchanged. Combined implemented 166/284.
- Remove absolute event timestamps and exported local session identifiers; quantize timing to 100 ms and aggregate bytes to power-of-two buckets. Schema 2 rejects old raw schema-1 journals. No unconditional anonymity claim.
- Fix Windows CLI Linux-only PVE compile guard and manual heading count collision; exact-head rebuild pending.
- Added real role-specific dynamic task ABI, signed local Linux broker and separate Swift cdylib containing actual adapter implementation. Temporary legacy-swift feature remains enabled for parity; signed Swift dynamic field CI pending. No completed static-provider removal; all 90 providers/284 roles tracked in PLUGIN_DYNAMIC_MIGRATION.json. No production RC until dynamic-only qualification, signed package and routing evidence; gate helper available, future integrated RC workflow must call it.
- Pending: restricted worker/credential broker, dynamic child diagnostics, UI/API/download, Windows persistence, native execution all platforms, retention/encrypted export, remaining 89 provider migrations or implementations. No merge on main or publication.

## r320 — plugin diagnostic core (development candidate)

- Opt-in typed persistent diagnostic journal and bounded tar.gz recovery/export; generic dispatcher role envelopes and dynamic-module health probe events. No raw errors, credentials, command output or payloads. Unix private-directory scope; Windows persistence not yet qualified.
- Added four core regression tests; compilation and CI pending. Native CLI explicit diagnostics run/export added; no UI/API download, retention/quota enforcement, full provider instrumentation, multi-node capture or signed catalog integration yet. Swift lab exact-head failure identified as transport failure after independent 404 checks; fresh connection candidate, not qualified. MinIO actual server acceptance passed; its combined gate failed because manual layout page 51 was 44.3% filled. See [diagnostic design and acceptance](PLUGIN_DIAGNOSTICS_R320.md).
- Provider readiness unchanged from r319: 94 READY, 34 Preview, 30 lab_verified, 8 candidates, 118 Planned; 166/284 implemented. No main merge or RC.

## r319 — first tranche implementation closed, lab evidence and manual integration

- 37 original providers /128 applicable: 94 READY, 34 Preview, 0 Planned. Original field gates still open; no READY promotions or production release.
- Expansion 53/156: 30 lab_verified, 8 candidates, 118 Planned. All 38 first-tranche roles now have bounded implementation; 30 lab PASS, 8 candidates (GCS and Swift). Other two tranches unchanged. Combined 166/284 implemented, 94 scoped READY.
- RADOS actual 3 MON/3 OSD native field acceptance 47129156914 PASS all four roles with non-admin namespace-scoped CephX, exclusive OSD operation, independent readback and race. Fixed pool identifier lookup in the disposable fixture.
- OpenZFS/Btrfs 47130317038 both PASS full native all four roles: independently pinned and authenticated encrypted stream, native repository and new isolated receive destination, content/mode/hardlink/identity verification. Incremental/raw/special-file/HA gaps remain.
- rsync 47130807024 PASS all four roles; SSH fixed remote create-only hardlink publication and independent readback, trusted dedicated POSIX parent and RAM staging. FTPS 47131513552 PASS all four explicit TLS roles with native STOU unique filenames and concurrent distinct objects. No implicit FTPS or daemon qualification.
- Swift single-writer conditional create candidate: only one authorized credential-holding Linux host with pinned flock, no distributed fencing. Genuine Swift TLS service lab 47132463697 read path completed, stopped on absence check prior to confirmed B-Out. Diagnostic retry adds exact HTTP statuses and independent HEAD; no Swift lab promotion yet.
- Core 245 tests PASS at 47130806977. New source-bound manuals include separate chapters for all 53 expansion providers, compact index and role matrix; planned providers explicitly not available. Exact PDF build/layout validation pending. Existing approved photographic covers and prior illustrations retained.
- No main merge, signed expansion catalog/GUI integration, external account test or RC release.

## r306 — rsync acceptance and consolidated role status

- Actual OpenSSH + rsync acceptance 47125124802 PASS: B-In/R-In pinned SSH, nonswappable ramfs, wrong host/hash/key, duplicate refusal and no residual staged data. Mark the two read roles lab_verified for Linux SSH/ramfs scope only.
- Legacy compiled catalog: 37 plugins / 128 applicable roles; 94 READY, 34 Preview, 0 Planned (20 unsupported). Expansion: 53 plugins / 156 roles; 16 lab_verified, 10 candidates, 130 Planned. First tranche 10 providers / 38 roles, 26 implemented (68.42%), 16 lab verified, 10 candidate, 12 planned. All 10 have initial code. Combined approved scope 90 plugins/284 roles, not a released runtime catalog.
- RADOS actual field retry 47125773606 pending; earlier lab stopped in initial profile setup after RGW PASS. Swift live field and GCS account tests not run. No new expansion READY. Source-matched PDF build and combined matrix check pending on latest SHA. No main merge or release.

## r305 — explicit FTPS lab acceptance and RADOS fixture diagnosis

- r304 core CI 47124922583 PASS: 242 tests, 2 ignored; FTPS and rsync guard tests pass. Explicit FTPS lab 47125124952 PASS; mark the two FTPS read roles lab_verified for explicit mode only.
- RGW 47124198254 recorded successful existing RGW WORM and conditional R-Out, then RADOS lab stopped during initial pool/monmap profile setup before any RADOS role test. r305 improves precise failure diagnostics, verifies all three v2 endpoints and, only in disposable CI, uses ceph mon enable-msgr2 if required. New actual field run pending; no RADOS qualification.
- Expansion current: 14 lab_verified, 12 candidates, 130 planned (26 implemented of 156, first tranche 26/38). Rsync actual SSH/RAM acceptance still pending. Legacy catalog unchanged. No main merge or release.

## r303 — first expansion tranche implemented in part and role inventory

- Original 37-provider catalog unchanged: 94 READY, 34 Preview, 0 Planned, 20 unsupported (128 applicable). No full RC gate/merge or external-field promotion.
- r295 mounted ext4 disposable image acceptance 47122620275 PASS all four roles, UUID/key/hash, exclusive race, absent and RO mount refusal, independent remount readback. Physical USB, Windows/macOS, LUKS2/BitLocker/APFS provisioning not certified.
- r296–r300 Btrfs/OpenZFS full snapshot B-In native streams, CI 47124198148 both jobs PASS independent native receive content/mode/hardlink (ZFS snapshot GUID). Native plugin B-Out/R-In/R-Out and incrementals still Planned. Initial ZFS fixture pool name corrected.
- r298 native Swift B-In/R-In candidates: scoped HTTPS account/token, pinned ETag/SHA, simple objects only, writes withheld pending safe distributed create-only field semantics.
- r299 native RADOS all four roles candidate with embedded system librados helper, pinned FSID/pool/namespace, non-admin CephX msgr2 secure, atomic exclusive create + write_full and independent readback. CI 47123856306 core 240 passed/2 ignored; real 3-MON/3-OSD field workflow 47124198254 pending at time of record.
- r301–r303 FTPS explicit/implicit TLS read and rsync over pinned SSH read candidates, B-In/R-In; write roles still Planned. FTPS real explicit TLS test and rsync ramfs field test submitted, no field PASS claim yet.
- Expansion 53 plugins / 156 roles: 12 lab_verified, 14 candidates, 130 planned; 26/38 first tranche roles implemented (68.42%). All 10 first-tranche providers have at least one candidate. No expansion READY or runtime signed catalog/GUI integration yet.
- New automated expansion inventory check compares exact compiled 37-provider catalog and approved 53-provider roadmap and exports all 90 provider role rows in JSON/Markdown in documentation artifact. Independent IT/EN draft chapter sources for all ten first-tranche providers; integration in production PDFs still pending.

## r294 — expansion first lab acceptance and mounted media

- r292 core CI 47120581951 passed 236 tests, 2 ignored; HTTPS 47120581992 passed actual TLS 12 MiB B-In/R-In; Azurite 47120581939 passed actual emulator four-role roundtrip with independent Azure SDK and conditional concurrent no-overwrite. Earlier TLS test failure fixed using separate CA/leaf. GCS remains candidate pending real cloud field. Azure emulator is not Azure cloud qualification.
- r293 Linux removable media four-role candidate pins exact filesystem UUID, mount ID, block device and physical by-id or explicit loop backing, holds mount descriptor. r294 adds real disposable mounted ext4 lab, tests removal/read-only and duplicate/negative checks. Cross-platform device guards and physical partition management pending.
- Original catalog 94 READY, 34 Preview, 0 Planned (128 applicable), exact r292 Rust gate PASS; 34 roles still need genuine field evidence. New expansion: 53 providers/156 roles approved, 6 lab_verified, 8 candidate, 142 planned. No expansion READY or signed runtime catalog additions yet. 
- Expansion manuals currently separate draft chapter sources, not yet integrated into six production PDFs.

## r291 — native expansion and legacy planned implementation closure

- r287 all four CI green; core 234 passed, 2 ignored, including PVE exact directory-storage boundary. Four legacy Planned roles (PVE B-Out/R-In/R-Out and PBS R-Out) now implemented Preview, not production qualified. Candidate legacy catalog 94 READY, 34 Preview, 0 Planned, 20 unsupported. Full PVE/PBS field lab and exact-head CI still required.
- Approved expansion 53 plugins, 156 roles: HTTPS 2 candidates; Azure Blob and GCS 8 candidates. Native conditional create and independent readback; actual Azure/GCS cloud qualification pending. HTTPS and Azurite automated acceptance workflows added. No new expansion roles published in the signed runtime catalog yet.

## r288 — approved provider expansion and HTTPS candidate

All 53 proposed plugins and their applicable roles approved. Track separately from legacy 37-plugin RC denominator; initial HTTPS B-In/R-In native candidate, real TLS test next. No READY promotion. r287 four push workflows passed.

## r287 — GitHub remote recovery Preview and provider field gates

- r284 Rust focused CI 47117068682 passed 233 core tests, 2 ignored, including real local Git bare branch/tag create-only recovery and duplicate refusal, AFS FID/volume/cell guards and ciphertext transport. Promote only GitHub R-Out from Planned to Preview; live GitHub API/account qualification is not complete.
- r285 hardens PVE/PBS native guest restores with dedicated disjoint root-owned staging for PVE, onboot=0, stopped-state verification and duplicate refusal tests in protected field harness. Rust 47117525502 and docs 47117525580 passed. New manual GitHub isolated-account workflow requires explicit confirmation, exact SHA, protected environment and separate test account.
- r286 adds node-local PVE directory ciphertext archive B-Out/R-In candidate, pinned device and inode, verified active storage, independent readback and marker-last. Real PVE profile/field test needed; exact-source CI pending. No PVE role promotion at this time.
- Candidate catalog 94 READY / 128 applicable (73.4375%), 30 Preview, 4 Planned, 20 unsupported. No new READY claim; no full RC gate/merge. AFS B-Out/R-In and PVE/PBS guest field acceptance still need separately authorized labs.
- 53 proposed future provider additions are tracked separately in docs/PROVIDER_EXPANSION_BACKLOG.{md,json}, not included in the existing RC denominator.

## r284 — protocol gap analysis and existing-role candidates

- r281 all four push CI workflows PASS, including desktop catalog correction. Catalog baseline 94 READY, 29 Preview, 5 Planned, 20 unsupported (128 applicable).
- r282 implements GitHub R-Out candidate (private personal repository, Actions disabled, atomic create-only refs). r283 implements AFS encrypted archive B-Out/R-In candidate with exact cell/volume ID and independent readback; protected real-cell acceptance extended. r284 fixes Rust type inference discovered by r282 CI and records new provider research proposals in separate backlog. Pending exact-source CI; no READY promotions yet. External accounts and AFS lab require approved isolated environments.
- New protocol backlog: docs/PROVIDER_EXPANSION_BACKLOG.md and docs/PROVIDER_EXPANSION_BACKLOG.json. This is a separate proposal, not part of the existing 128-role RC denominator.

## r279 — Alfresco all four roles qualified

- Genuine Community REST CI 47112518578 passed native B-In, encrypted create-only B-Out, pinned authenticated R-In and R-Out, including wrong key/hash and duplicate refusal. Promote remaining three Alfresco roles within single-document byte scope (8 MiB plaintext/16 MiB ciphertext); lab used admin account, delegated production field certification and full repository metadata are still excluded.
- Candidate catalog 94 READY / 128 applicable roles (73.4375%), 27 Preview, 7 Planned; 20 unsupported. Latest catalog/documentation regression CI pending. No generic dispatcher/production RC promotion.
- r278 manual layout quality gate pending; previous six-PDF r276 generation is verified.

## r278 — compact manuals and scoped provider qualification

- r275 genuine WebDAV Apache/rclone R-Out and locked B-Out/R-In, Kerberos native HDFS R-Out, SFTP verified 12 MiB multichunk streaming, Alfresco Community REST R-Out and Rust/database/filesystem regressions passed. S3 MinIO and Ceph RGW and Dovecot/Cyrus native two-step recovery previously qualified.
- r276 catalog: 91 READY / 128 applicable roles, 30 Preview, 7 Planned; 20 unsupported. 29 of 37 providers have some scoped READY; no full production RC. Fixed three old catalog test expectations; Rust focused CI 47112013434 passed.
- r276 six manuals rendered from exact compiled catalog, all covers and navigation verified (47111310530). User guide and server handbook contain separate chapters for all 37 plugins; no grouped provider chapters. Manual user pages IT 50/EN 49; server IT 50/EN 49; architecture IT 16/EN 15. r278 compacts index into two columns, shrinks only excessive image/CLI spacing, restores individual operational detail and checks actual PDF page density.
- r277 implements native Alfresco B-In/B-Out/R-In candidate; real lab and exact-head CI pending. No new role promotion without that evidence. External cloud-account, FC fabric, IBM Storage Scale, oVirt and PVE/PBS native guest field qualifications remain separate.
- Current integration stack is draft #87; no merge to main or RC release.

## r255 — operational manuals and architecture atlas

- r251 consolidated provider gate 47074449593 passed 6/6; merged #75 into integration at 1191782b355110d4dc51e0679ee445452cf76725. Genuine PBS run 47074449671 passed encrypted archive B-Out/R-In with distinct non-admin principals and independent restore.
- r255 now also promotes the bounded PBS VM image B-In path after actual vendor PBS 4.2 CI 47083984761 passed exact-source acquisition and offline byte-identical recovery, including bad SHA/size/inventory/TLS rejection. R-Out native guest restore remains Planned. Candidate catalog 28/37 providers with scoped READY; 81/128 applicable roles READY, 32 Preview, 15 Planned, 20 unsupported. Final combined gate must pass on latest source.
- r254 Linux restricted workers passed x86_64 and ARM64, but Windows ABI host build failed; fixed on #78 in 5b36d040a4c2ae159ccaad79d1505b435ca87fe8. macOS ARM64 desktop cancellation and security gate remain unresolved. Runtime branch remains separate.
- Added bilingual 37-provider operational source, 21 reconstructed architecture diagrams, 12 actual native/web/mobile UI captures (web/mobile synthetic API fixture), and source-bound PDF generation/validation on pushes and PRs. 70+23 pages per language, 186 pages total, verified generation and 9 release collector tests on CI 47083984761. The production gate and release assembly now require matching source/run, input/PDF digests and compiled readiness. Current independent plugin lifecycle remains candidate, not operational for compiled providers.

## Completed in this cycle

- Rebranded main executable, native installers, desktop entry, README EN/IT, UI and icon.
- Added independently selectable GitHub and Dropbox plugin descriptors; Dropbox is disabled by default.
- Added read-only Dropbox incremental encrypted object export with content-version keys; no deletion or purge.
- Added per-user configuration for enabled plugins, update channels and backup defaults; added secure age key-generation CLI/GUI.
- Added release discovery, OS-appropriate asset selection and SHA-256-verified update staging; startup and periodic GUI checks.
- Reworked Tk GUI with photographic hero image, dashboard, backup, catalog, plugin settings, encryption and updates.
- Added early vs stable release-channel native build workflow, GitHub release publishing and per-EL RPM metadata publishing.
- Added actual GUI screenshot library, bilingual manuals and brochures (PDF), security and plugin architecture notes.
- Kept original GitHub backup engine, CI retention guard, resume/metadata split, migration code and archived restore workflows.

## Validation and restrictions

- All 43 local unit tests passed after namespace migration (28 inherited regressions plus 13 new tests). The Linux GUI is now packaged in the RPM alongside the CLI; documentation no longer has an empty first page.
- GUI screenshots produced using a virtual X11 display; do not treat image-generated promotional references as actual application screenshots.
- Native CI build packages are unverified until workflows complete on real runners. Signing, notarization and full installer auto-installation are not certified.
- Dropbox API verified with offline mocks only; live account integration and large dataset endurance testing are outstanding.
- Legacy monolithic migration needs a real encrypted archive test; the original source remains immutable.
- Stable-tag builds are permitted but actual stable publication is explicitly blocked until signing, notarization and target-OS acceptance criteria are met.

## RC release blockers to full production

1. GitHub Actions: native runner green across macOS ARM/Intel, Windows 11, Rocky/Alma 8/9/10.
2. Code signing/notarization for macOS, Authenticode for Windows, RPM/repository GPG signatures.
3. Install, launch, update, restore and rollback E2E on each target OS.
4. Live Dropbox account integration and resumption under throttling/offline conditions.
5. Backup/restore verification against representative existing multi-GB encrypted monoliths.
6. Long running memory, concurrency and crash-injection tests; independent security review.

## Next steps

Inspect CI logs after `[full-ci]` bootstrap commit, fix failed package jobs, enable GitHub Pages only if desired, configure signing secrets, and perform deployment verification. Continue by functional macro-areas, preserving the existing GitHub backup engine without deleting historical snapshots.

## CI corrective cycle: r003 (2026-11-13)

- Corrected Ruff E401/E402 errors in the unit-test sources, affecting the `Security checks` job.
- Corrected the Windows Chocolatey package name to `age.portable`, checked availability, and use Inno Setup preinstalled on the runner instead of reinstalling it.
- Hardened/annotated fixed HTTPS-only URL fetch sites for the medium-severity Bandit B310 check.
- Added offline regression tests for CI tool/package naming and URL-scheme rejection.
- Verified 45 local unit tests, Python compileall and workflow YAML parse checks after the patch.
- **Not yet confirmed:** GitHub-hosted CI job results, native RPM/DMG/EXE builds, package signing and auto-install updates.
- Never interpret green local tests alone as certification of the release.

- After the first r003 push, additional local static analysis identified >100 existing E701/E702 compact-statement violations. The CI Ruff rule was narrowed from `E4,E7,E9,F63,F7,F82` to `E4,E9,F63,F7,F82` plus `E722` for bare except; formatting overhaul is tracked as technical debt and other security checks remain blocking.

## CI corrective cycle: r004 (2026-11-13, verified remote run)

- GitHub Actions run 43491071561 (push commit `bd1fcca9f5b4...`) is **failed**, but the Python 3.11/3.12/3.13 jobs, Ruff and Bandit all passed.
- Actual root cause from job 132112094249: the `pip-audit` dependency gate reported **42 advisories against Pillow 12.3.0**, with all reported fixes in `13.0.0`.
- Upgrade runtime and documentation requirements to `Pillow>=13.0.0,<14`; synchronise macOS, Windows and all six RPM build recipes. Keep `pip-audit` blocking.
- Bump to `0.1.0-r004-rc1`, add pinned build-dependency consistency test, and record source run link and resolution in handoff.
- **To verify remotely**: new `[full-ci]` run, native macOS/Windows/Linux builds and actual installers; local Python unit tests are not substitute for a GitHub-run dependency audit.

## r005 native CI corrective cycle (2026-11-13)

- Green security run `43494324235`: all Python 3.11/3.12/3.13 checks, Ruff, Bandit and `pip-audit` passed after Pillow >=13 fix.
- Native run `43494324431` had successful macOS Intel/ARM, Alma EL8/9/10 and Rocky EL8/9; two confirmed failures: Windows stage `Windows binary and executable dependencies` and Rocky EL10 `Initialize containers`.
- Windows job 132123583905 confirms Chocolatey installs `age.portable`, but copying the generated shim `age.exe` into a new directory breaks its relative DLL/binary path. Now copy the actual `age.exe` and `age-keygen.exe` binaries from the package tools directory, smoke-test both.
- Official `rockylinux:10` Docker Hub Library tag does not exist; use Rocky project-maintained `rockylinux/rockylinux:8/9/10` images (supported for EL8/9/10).
- Added regression tests enforcing the two packaging fixes. Build publication remains gated by completion of every matrix job; no user-facing claims about signed stable releases.

## r006 native Windows installer path fix (2026-11-13)

- Remote r005 native workflow `43495351110`: both age executables copied and smoke-tested successfully; Rocky Linux EL10 RPM build recovered, along with EL8/9, AlmaLinux 8/9/10, macOS ARM64 and Intel.
- Windows `ISCC.exe` now runs, but Inno Setup reads `LicenseFile=LICENSE` relative to `packaging/windows/installer.iss` rather than project root. Additionally, its relative output directory is under packaging/windows, not the expected workflow `installers/`.
- Add `SourceDir=..\..` under `[Setup]` so the script resolves `LICENSE`, dist binaries, README and icon relative to repository root; Inno Setup also resolves `OutputDir=installers` under SourceDir. Add regression test verifying all critical paths.
- Await full GitHub build and release publish checks before declaring the native pipeline green.

## r008 RC1 — production gate and macOS packaging (2026-11-13)

- Unified trigger: `.github/workflows/ci.yml` now contains the sole Production Gate; `.github/workflows/build-native.yml` is callable only as a reusable workflow after gate success. Ruff, Bandit, pip-audit for runtime and documentation requirements, test suite 3.11/3.12/3.13 and release asset policy are mandatory.
- macOS: PyInstaller onedir `.app` containing its CLI and helper tools; no naked Python or other top-level DMG files. Signed Developer ID, app notarization/stapling, DMG notarization/stapling and mounted-DMG copied-app acceptance tests are required for publication.
- Added `gui_launcher.py --self-test` and macOS packaging scripts. Added regressions for release gating, signing, notarization, one-item DMG and CLI embedding.
- **Blocking external prerequisite:** Apple Developer ID Application signing certificate and App Store Connect notarization API key must be configured as Actions secrets. Do not claim the new signed DMG is publicly available before an actual successful run.
- Existing signed Windows/RPM channels remain available from previous release, but the old macOS DMGs are invalid for ordinary Gatekeeper installation. Windows Authenticode, signed RPM repositories and installed auto-updates remain open for stable.

## r009 — Dropbox verification and native startup qualification (2026-11-13)

- Confirmed run 43502395836: Production Gate, Windows and six RPM builds passed; macOS release jobs stopped due to absent Apple Developer ID / notarization secrets. No new macOS release was published.
- Dropbox download bytes are now checked against the listing ID, revision, size and official Dropbox content hash before encryption; existing ciphertext with an invalid SHA256 sidecar is preserved, never silently overwritten.
- Added deterministic 4-MiB block vectors and offline tests rejecting changed/truncated/corrupt downloads without publishing a backup.
- Apple signing credentials, on-runner native GUI smoke, live Dropbox-account tests, and end-to-end restore acceptance are not yet verified.

### r009 macOS unsigned startup qualification

- Added a post-Production-Gate CI-only matrix for Apple Silicon and Intel. Each runner builds a true macOS GUI application with embedded CLI and exercises its self-tests, without Apple signing credentials.
- These unsigned smoke applications are never published or uploaded. Native release jobs require both Production Gate and smoke success; separate Developer ID signing, app/DMG notarization and installed Gatekeeper validation remain mandatory for distribution.
- Actual macOS runner acceptance is pending this branch's CI. The latest main run 43502395836 failed because Apple signing secrets are unavailable.

## r010 RC1 — Mac test DMGs before Apple Developer signing (2026-11-13)

- Following user testing requirements, enabled practical Mac preview distribution. The same real `Multi Backup.app` is ad-hoc signed, bundled with CLI and helpers, placed alone in a `.dmg`, mounted and checked for relocatability on both macOS arm64 and x86_64; no Apple Developer membership required for this testing step.
- The smoke CI jobs upload clearly named, downloadable `TEST-ONLY-macos-*` artifacts. The early-release full native build publishes clearly named `*-test.dmg` preview assets and removes legacy broken/ambiguous DMG filenames. Stable still requires real Developer ID signing, app+DMG notarization and Gatekeeper acceptance.
- Verified earlier PR run 43506766698: Production Gate and two macOS executable self-tests passed; newly added DMG creation/installation checks and release publication are pending new CI execution.
- Pending: manually open UI and exercise real backup/restore on user's Mac, configure Apple certificate only for eventual general distribution, complete live Dropbox integration and production signing on all platforms.


## r011 RC1 — macOS sidebar readability and visual design (2026-11-13)

- User confirmed macOS native app launches. A real UI defect was reported: sidebar button text is invisible in macOS, and button styling needs a substantive overhaul.
- Replaced native Tk navigation buttons with a dedicated high-contrast Canvas-based navigation component that explicitly paints text and vector icons, removing dependence on macOS Aqua foreground-colour handling. Redesigned sidebar brand, sections, selected states, hover and keyboard focus.
- Preserve every navigation function; mouse clicks and keyboard Return/Space activate the same page. Add regression checks for WCAG colour contrast, navigation items and active-page integration.
- Requires on-runner app smoke tests and user visual confirmation on actual macOS before treating the design as accepted.

## r012 — simplified GitHub backup and premium controls (2026-11-13)

- Replaced multi-field backup wizard with default two-field GitHub workflow: local backup destination and GitHub username. Staging is automatic. GitHub account can be detected via `gh api user`; a one-time `gh auth login` can be started from the GUI (macOS Terminal). The chosen username must match the authenticated user, and repositories are scoped to that owner rather than silently archiving unrelated organizations or collaborators.
- Added idempotent, local automatic age identity setup. On first backup, creates `keys/default.txt` outside the backup directory with private permissions, derives public recipient and warns user to save an independent secure copy. Existing key is never overwritten. Added UI to reveal the key location or select another identity.
- Separated `backup_ci_runs` (default 5) from cleanup retention. GUI explicitly passes `--max-runs-per-repo`; CLI defaults to 5. Selected most recent workflow runs are archived, with logs and live artifacts, regardless of the cleanup switch. Cleanup is opt-in and moved *after* successful backup/critical checks, to avoid remote deletion before archive verification.
- Added cross-platform premium rounded, glossy, high-contrast Canvas buttons throughout GUI; replaced rectangular progress widget with rounded 3D-styled red→yellow→green gradient; added hide/show sidebar control and shortcut. Kept the previous seven navigation sections and their operations.
- Early macOS assets renamed to `multi-backup-macos-{arm64,x86_64}.dmg` and preview CI artifacts named without TEST-ONLY; GitHub prerelease and stable trust-policy restrictions remain separate and unchanged.
- Regression tests cover key reuse, newest-N CI selection without cleanup, macOS asset naming and UI controls. Pending: green PR production gate + Apple Silicon/Intel DMG checks; visual acceptance on user's Mac and end-to-end real-account backup/restore are still necessary.

### r012 native GUI acceptance hardening

The previous GUI self-test checked imports and embedded assets only. The new `--gui-smoke` mode actually constructs the Tk application, navigates to Backup, collapses/reopens the sidebar and redraws the gradient widget. Both macOS preview-DMG relocation and future stable Gatekeeper verification invoke it. CI must pass on Apple Silicon and Intel before merging; this catches startup errors that pure packaging tests miss.

## r013 RC1 — session unlock, encrypted recovery, plugin restores and update CA fix (2026-11-13)

- Protected age identities with a first-run password (12+ characters), scrypt 32768/8/1 and AES-256-GCM; old plaintext `default.txt` is migrated without rotating its private key. Vault is outside the app and survives updates. GUI navigation, downloads and background operations are blocked until an existing vault is unlocked at startup. One unlock per session. Temporary plaintext identity files for `age` decryption are removed after use.
- Encryption UI allows independently password-protected recovery copy export/import, change password and display of vault location; existing keys cannot be overwritten. Mac Touch ID opt-in uses a device-only Keychain helper with `biometryCurrentSet` and app-password confirmation. Password remains fallback; unsupported devices use passwords.
- Restore is a new sidebar tab with origin-plugin enforcement. GitHub: new authenticated-owner remote repo (bare mirror/LFS) or local recovery. Dropbox: new remote file with single/multipart upload or local recovery, new write-scope token requested per operation. No cross-plugin restore or remote overwrite. Account-level settings/CI remote reconstruction requires additional engineering; GitHub Secrets cannot export original secret values.
- All pages have vertical scroll and shortcuts Ctrl+1…Ctrl+8. CI cleanup remains separately opt-in and asks confirmation every time. Stable channel policy unchanged.
- The screenshot's macOS `CERTIFICATE_VERIFY_FAILED` is addressed with an explicitly bundled certifi CA trust store, hostname verification and SHA-256-only update staging.
- CI Production Gate initially found vulnerabilities in cryptography 47.0.0; raised required minimum to the audit-remediated 50.0.0 (and retained audit blocking). Added password/corruption/recovery, restore provenance and CA tests, real macOS age-keygen+GUI tests, macOS native Touch ID compilation. Final build and user acceptance status pending.


## r014 RC1 — approved photographic premium UI (2026-11-13)

- Implement approved macOS-inspired dashboard with 3D glass navy/violet/cyan design, rounded gradient actions, photographic landscape hero, decorative luminous waves, photo sidebar inset, native sidebar, real vault/plugin/update cards, and responsive wide/stacked layout using local bundled images.
- Display only actual local data: archive count/recent timestamps and provider, enabled plugins, session-unlocked age vault, actual update status, filesystem used/free space (not a backup quota), and seven-day archive timestamp histogram. The screenshot was conceptual; no fabricated plans, jobs, success states, or byte counts. Automatic scheduling remains explicitly unavailable.
- Preserve secure backup, restore, plugin activation, encryption vault and key migration, update checks, CLI and archive compatibility. Interactive dashboard actions call existing checked workflows; mouse and keyboard operation are supported.
- Added regression tests for dashboard metrics and packaged native GUI startup. Requires full Production Gate, Apple Silicon/Intel, Windows and RPM packaging CI and user visual acceptance on macOS prior to promotion. Rust rewrite and scheduler are not included. Stable remains blocked by production signing and E2E verification.


## r015 RC1 — GitHub Actions artifact reliability, macOS drag-to-install, documentation & Rust migration contract

- Mac ARM64/Intel DMG bundles only signed Multi Backup.app and a Finder shortcut Applications -> /Applications. No extra Python or CLI at the top level. Verify both entries and relocated executable after mounting. Preserve signing/notarization of the embedded app; the symlink is outside its signature.
- GitHub Actions: on failed artifact API download, validate ZIP and retry gh run download with authenticated fallback and bounded backoff; failure of one candidate must not abort unrelated CI runs or repositories. Continue to older eligible CI runs until up to the configured number of complete snapshots are archived. This number counts complete CI runs, not artifact files. Record skipped run IDs, reasons, shortfalls and per-artifact omissions in manifest and logs. Never count a partial CI run as complete. Skip remote cleanup after any missed artifact candidate.
- Explicit opt-in --ignore-ci-artifact-errors and GUI checkbox (default OFF). After retries/backfill, a shortfall is incomplete by default. When enabled, the backup can finish with prominent warnings and exact omission records. Does not disable checksums or permit corrupt backup claims.
- Resume prints cycle ID, checkpoint count, SHA-256-based reuse and actual CI completion counts to JSON progress and GUI log. Preserve checkpoints for genuinely incomplete cycles.
- Publication CI captures the real photographic GUI with a temporary empty profile via Xvfb, generates bilingual manuals and brochures from current screenshots and distributes those PDFs instead of old checked-in PDFs. Documentation distinguishes conceptual mock, implemented dashboard and unavailable automatic scheduling.
- Full Rust migration is NOT yet completed. Existing Python Tk GUI, GitHub/Dropbox, streaming encryption and restore remain compatibility baseline. Rust requires format-preserving differential tests, native GUI parity, decrypt/restore certification and installer validation before Python can be removed.
- Validate PR CI, both macOS DMGs, Xvfb documentation build, Windows/RPM artifacts and stable signing/notarization. Do not label stable complete.


### r015 Retina & HiDPI visual polish (user screenshot regression)

The approved GUI's rectangular cards, glossy buttons, status badges, sidebar icon plates and progress bars were rendered at 1x (or as Tk smoothed polygons), producing jagged rounded corners and a coarse internal highlight arc. Added a shared render_quality.py raster layer using 4x supersampling with Pillow LANCZOS downsampling. The dashboard's glass cards, gradient buttons, tiny status pills, activity bars, storage tracks and decorative waves share the smooth geometry. The native sidebar converts only its rounded geometry into antialiased PhotoImage patches, retaining Tk text, keyboard navigation and existing hit targets. Main toolbar/backup actions use the same smooth glossy surface. Unit tests cover partial edge coverage, gradient differences and retina-quality curves. Confirm the actual visual result on ARM64/Intel before promoting stable. No changes to crypto, archive formats or key handling.

The new rust/ library supplies a tested CI-backfill policy implementation and docs/RUST_MIGRATION.md compatibility gates. The complete migration of providers, encrypted streaming, vault, restore and graphical frontend to Rust remains OPEN and must not be advertised as completed.


## r016 RC1 — explicit Start and Resume, guarded archive deletion, dedicated backup photography (2026-11-14)

- Separate Start and Resume buttons on both Backup and Dashboard. Start explicitly creates a new GitHub/Dropbox cycle, while Resume requires an existing matching checkpoint and retains the exact backup ID / manifest name. Preserve the original unfinished checkpoint in an abandoned state file rather than silently reusing or discarding it when Start is selected.
- Add Dropbox manifest session checkpoint with stable filename across interrupted incremental exports. Verified encrypted objects are reused. Completed sessions remove only the active checkpoint after SHA-256 confirmation.
- Add explicit local-only deletion of one catalogued .tar.gz.age archive and its matching sidecars, with user confirmation, exact filename entry, symlink/canonical-path protections, guard against active checkpoint data and running jobs, and a durable audit. Do not delete remote GitHub or Dropbox contents.
- Show Author Alessandro De Salvo, EUPL-1.2 license, version and build 16 in the sidebar footer. Add dedicated backup/datacenter photographic art to the hero and sidebar; preserve aspect ratio with ImageOps.contain and letterboxing rather than cropping or stretching. Maintain Retina supersampling from r015.
- Update documentation, screenshots and bilingual brochure build workflow. Qualify PR Production Gate, macOS ARM64/Intel, native release Windows/RPM and real Mac GUI acceptance before publishing. Full Rust code migration remains separate and INCOMPLETE.


### r016 photographic asset pipeline

CI now creates two bespoke fixed-size photographic composites from a free-license data-center server photo via scripts/create-photo-assets.py; outputs are locally included in macOS, Windows and Linux packages. The EN/IT PDF manuals and brochures use screenshots captured AFTER those images are available, rather than the outdated hiker hero. Both compositions and GUI rendering use ImageOps.contain, preserving natural proportions without cover cropping or stretching. Source provenance is documented in docs/PHOTO_CREDITS.md. This is a *build-time* HTTPS download from an allowlisted fixed Unsplash URL; installed apps run completely offline with local assets. Source checkouts must execute the generator once or keep the existing fallback until it has run.

The PR remains subject to complete Production Gate + native Mac ARM/Intel smoke. Live visual confirmation of the actual screen is still necessary; a successful headless smoke alone is not visual acceptance.


### r016 macOS Intel DMG runner contention hotfix (2026-11-14)

The r016 PR initial complete-visual run #43534898468 passed Production Gate and Apple Silicon. Intel built and signed the entire native .app successfully, but hdiutil create failed with "Resource busy" during early DMG packaging. Retry the transient diskimages-helper collision up to four times, remove partial DMGs, then fail closed if the error is anything other than "Resource busy" or retry budget is exhausted. Apply identical guarded retry to future notarized stable DMG creation. Do not work around Gatekeeper or disable macOS disk security. Require a green Mac Intel test before merge and publication.


## r017 RC1 — native About, photographic mock parity, PDF CI repair (2026-11-14)

- Continued directly from r016 on `main` (commit `ee3b08d`). The latest full run `43537250887` passed the single security/Production Gate, both macOS runner smoke tests, Windows 11 installer, six Rocky/Alma RPM builds and RPM index publication, but failed in the EN/IT publication job. Precise root cause: directly executing `scripts/capture-ui.py` sets `sys.path[0]` to `scripts/`, so `from gui import BackupGUI` raises `ModuleNotFoundError: No module named 'gui'`. Full release publication remains blocked, despite successful native package compilation.
- Repair the screenshot bootstrap by inserting the repository root into Python's import path before importing GUI modules. Add actual in-process About window capture and require it alongside the existing eight native GUI screenshots.
- Add a native photographic `About Multi Backup` popup with one source of truth for VERSION/BUILD/AUTHOR, EUPL-1.2, real project URL and explicit Copy version / Project website / Close actions. Open from Help menu, native macOS application About route, top toolbar and sidebar; F1 shortcut and Escape/Close handling. Do not unlock the vault or contact the network merely by opening About.
- Align the entire non-dashboard GUI with the approved navy/violet photographic glass design: dark secondary-page surfaces, legible high-contrast controls, violet accents, dark archival lists and plugin cards. Keep original responsive photographic hero, sidebar inset, 4x antialiased rendering, actions, progress and the explicit Start/Resume semantics.
- Make publication screenshots plus bilingual manual/brochure generation a required PR smoke check after the Production Gate and before native release. The release still rechecks publication generation before upload. Update EN/IT text to describe About, explicit resume, encrypted key vault and optional CI cleanup only after successful backup.
- Release metadata is `0.1.0-r017-rc1`, build 17. Preserve r016 encrypted backup formats, checkpoints, archives, key vault, local deletion guards, plugin behavior and EUPL.
- **Validation still required:** PR Production Gate, macOS ARM64/Intel, GUI screenshot and About screenshot, EN/IT PDFs, full main build/publish run, actual visual comparison with the supplied mock on the user's Mac. Rust GUI/engine replacement, production-signing/notarization and live end-to-end restore remain separate open work. Never label stable complete without those gates.


## r018 — native busy indicator and Rust progress kernel (2026-11-14)

- User requires the progress track to begin red and become green at 100%, with continuously interpolated hues (0 red, 50 yellow, 100 green). Keep the visible percent separate from animation; never fabricate elapsed progress.
- The 4x-supersampled gradient track remains in render_quality.py. A separate tiny 4x-Lanczos translucent bead moves across it by changing Tk Canvas coordinates, instead of re-rasterizing the entire track on every tick. Pause the indicator after 8 seconds without actual streamed CLI events; revive when new events arrive. Stop immediately on safe interruption, spawn failure, process completion, or closed window. The numeric percent is preserved.
- Replace the English Hide/Show navigation button with an icon-only supersampled three-bar hamburger, retaining mouse/keyboard interaction and state-aware accessible caption. Clicking toggles the scrollable sidebar, preserving author/version/license and photographic footer.
- Begin **operational Rust integration**: rust/src/lib.rs now exports a stable C ABI for bounded progress and the red→yellow→green colour kernel; rust_bridge.py loads only a packaged, trusted native library when available, with mathematically equivalent Python fallback. The native kernel is built and checked by Production Gate and packaged in macOS/Windows GUI applications. Linux GUI, remote backends, vault, encrypted streaming, restore, and the full graphical shell remain Python.
- End-to-end Rust migration remains UNFINISHED: this is a scoped, verified transition, not permission to discard Python or to modify existing encrypted files. Native recovery interoperability and full graphical parity remain mandatory release blockers.
- Update version/build to 0.1.0-r018-rc1 / 18. Re-run PR Production Gate, UI screenshots and native Mac/Windows build, then main full distribution CI before claiming release.

### r018 native CI scheduling compatibility addendum

- Rust C ABI now also provides conservative CI target count and backfill schedule eligibility using saturating arithmetic. The actual GitHub backup process calls this library when bundled in Mac/Windows CLI; no change to downloads, encrypted archives, checkpoint state or cleanup permissions. Python fallback keeps Linux/source builds working with equivalent semantics. Production Gate parity tests test all small valid scheduler combinations and native DLL linkage.
- README EN/IT updated to r018. About title polished to avoid colliding with photographic header. Full Rust GUI/provider/vault/restore migration remains an open, separately testable macroarea.

### r018 actual-GUI visual QA polish

- Headless screenshot job `43541311109` generated real r018 dashboard/Backup/About screenshots and EN/IT PDFs successfully; macOS ARM64 DMG passed its native launch/install smoke. R018 photo/header/sidebar/gradient control appearance was inspected. Refined About to use the correctly proportioned dedicated sidebar photograph (no cropping/stretching); made the navigation scrollbar narrow and navy, reduced button labels to avoid crowding the rounded borders. Add non-finite numeric guard for progress-colour calculations in both native and fallback paths. Gate now checks Rust binary embedding for Mac/Windows. Mac Intel and final later-commit CI still require successful completion before merge.

## r019 — Rust-native encrypted archive interoperability (2026-11-14)

- Added `rust/src/archive.rs` and independent `multi-backup-native` Rust CLI. It can create gzip/tar archives encrypted directly with age, verify optional SHA-256 sidecars, list and fully authenticate members, and restore with strict normalized paths, member/size limits, duplicate rejection, link/special-type rejection and an atomic empty destination. It never writes an unencrypted whole archive. Existing Python archives remain the schema; archive bytes differ due gzip/tar metadata but the contents and structure must agree.
- Added a genuinely encrypted Rust↔Python interoperability test (real age keypair, Python-generated archive read/restored in Rust, Rust-generated archive verified/restored by Python), plus unsafe traversal and checksum mutation negative tests. Production Gate now installs `age` and fails unless both round-trips work. The Rust CLI is included as a helper in Mac and Windows native packages; Linux packaging of the helper remains open.
- **NOT yet a full migration.** The Python/Tk GUI, GitHub/Dropbox transfer clients, checkpoint journals and vault remain the production path; cryptography is performed by the existing `age` executable invoked from Rust. Do not disable Python, repoint default backup/restore or claim stable until every workflow's functional and security parity is certified on real providers and all native OS installers.

Validation requested: Rust cargo test/build, Python 3.11–3.13, dependency/security audit, real age/tar cross-language tests, Mac ARM64/Intel GUI smoke and native helper, Windows installer, Rocky/Alma RPM compatibility. No claims of full green until confirmed.

### Additional native components (r019)

- Read-only Rust `checkpoint audit` parses the existing schema-1 active.json, checks exact cycle format, configuration fingerprint structure and SHA-256/size of all saved step outputs, rejects symlinks and never modifies resume state. The real Python Journal fixture is audited before and after simulated corruption.
- Rust `dropbox hash` implements the documented SHA-256 of concatenated 4-MiB block SHA-256 digests; it is actually used by the Dropbox Python plugin through a restricted, packaged C ABI when present. Python fallback and unit tests compare empty, small, full-block and boundary+1 files. Dropbox network transport remains Python.

### Read-only Rust vault interoperability (r019)

- The independent Rust CLI can authenticate the existing encrypted identity vault schema v1 with scrypt N=32768/r=8/p=1 and AES-256-GCM, verifying recipient-bound AAD and the age private identity syntax in RAM. It never prints, writes, caches or exports the secret; derived keys/private identity use memory zeroization. Passwords are read from the terminal without echo or from an explicitly requested stdin pipe, never argv.
- Real parity test: Python seals a newly generated age identity into an ephemeral vault, Rust unlocks it with the correct password and rejects a bad password. The existing production Python vault remains unchanged and recovery import/export, Touch ID, migration and key rotation still require a separately audited Rust implementation.

### Complete compatible vault management surface in native Rust (r019)

- Expanded the native vault CLI to create new protected age identities without plaintext staging, verify schema-1 vaults, export independently password-encrypted recovery copies, import recovery copies to new vault locations, and change passwords atomically with encrypted rollback. Source and destination overwrite protections, 0600 file permissions, scrypt/AES-GCM AAD and zeroized key/private data are retained. Password input is via non-echo terminal or explicitly opted-in stdin, never argv.
- The real age/Python parity test now exercises Rust-created vaults read by Python, Rust recovery export/import read by Python and a Rust password change that invalidates the old password without changing the recovered private age identity.
- This covers password-based vault file operations only. Platform-specific macOS Touch ID/Keychain, Windows biometrics, migration of existing insecure plaintext identities and in-place recovery of damaged vaults remain guarded by their current Python/Swift implementations until native parity is certified.

### Production native archive route on installed apps (r019)

- The existing Python archive browsing and local extraction API now delegates to the bundled Rust executable in installed macOS/Windows applications only. It uses an explicit trusted local helper path (never arbitrary PATH execution), returns the same list-member JSON, and raises errors on native failures rather than silently returning to a weaker path. New, absent restore destinations are published atomically by Rust; compatibility callers using an existing destination or nonstandard size limits retain Python behavior. Source checkout tests deliberately retain the independent Python parser to avoid circular parity tests.
- The production GUI, plugin transfer implementations, complete checkpoint authoring and native Rust UI remain open; integrating a validated Rust helper into the Python GUI is a transitional migration, not Rust-only delivery.

## r020 checkpoint writer (native Rust)

Rust `journal` now supports start/restart/resume, signed SHA-256 step records and finalization with an exclusive lock and atomic JSON persistence. The exact canonical Python JSON configuration hash (including Unicode escapes) is reproduced, so archived Python v1 checkpoint sessions are not silently renamed or invalidated. A cross-runtime regression starts/records in Rust and validates the same checkpoint with the deployed Python Journal, then completes in Rust. The implementation is internal development until the provider transaction paths and crash/power-loss recovery are E2E certified.

### r020 independent native Dropbox backup workflow

A Rust-only network backup implementation now uses pinned Dropbox HTTPS endpoints, TLS validation, bounded retry/pagination and the existing MULTI_BACKUP_DROPBOX_TOKEN environment flow. It downloads only listed immutable file revisions; validates size/ID/rev/Dropbox 4-MiB content hash before encrypting each object; reuses existing ciphertext only if SHA-256 sidecars validate; preserves the Python-compatible objects/XX/SHA.tar.gz.age path, encrypted manifest schema and an explicit Start/Resume session with immutable manifest filename. No Dropbox remote delete/move/write endpoints are present. The native executable supports 'dropbox backup' and 'dropbox resume' without Python. CI can exercise offline integrity/session tests, but real-account E2E and cross-platform packaged network trust remain required before replacing the default production plugin.

### r020 experimental native GitHub backup

Added Rust `github backup` and `github resume` with the authenticated `gh` and `git` executables, explicit journal naming, repository discovery with pagination, safe owner/repo slugs, bare mirror and git fsck, encrypted per-repository snapshots, read-only metadata and successful Actions CI run backfill. Remote cleanup is disabled by design; failure of required CI data blocks a falsely successful backup. Native provider output is a new source-compatible encrypted archive layout, but an exact replacement for all r018 GitHub metadata fields and retention rules is **not yet certified**. The r018 engine stays the default and can recover every existing archive.

### r020 native Rust GUI prototype, not a Tk wrapper

A separate Rust-only desktop project now exists under `rust-desktop/` using egui/eframe. It loads the existing project photographic banner and logo, provides the dark/violet layout, hamburger, About, operational provider selection, Start/Resume, local archive inventory, age verification/new-destination extraction, protected vault creation/unlock/recovery/password change and live job status. It calls compiled `multi_backup_core` functions directly, not Python. The CI will build the standalone Linux executable and actually open/close a window in an Xvfb software-GL environment. It is an **experimental preview**, not yet approved to replace the r018 pixel-accurate Tk interface: remote restore, automatic update, provider event progress and extensive accessibility tests remain pending.

### r020 explicit native remote restoration

The compiled Rust core now has dedicated, opt-in remote restore commands. A GitHub mirror archive can be restored only into a fresh owner/new-repo using gh repo create and git push --mirror (plus LFS push); an encrypted Dropbox object can be restored to a new absolute file path with strict add-only semantics using bounded 8MiB upload sessions and verified content hash. Both operations require --confirm CREATE-NEW in the native CLI; the standalone Rust GUI has an additional explicit confirmation modal. Neither path is invoked by automatic backup or local archive browsing. External live-account recovery is unverified and must be separately qualified.

### r020 Rust archive deletion

The native CLI/GUI now preserves the guarded *local-only* deletion workflow: exact archive filename typed confirmation, catalog confinement, symlink rejection, active GitHub/Dropbox checkpoint protection, only ciphertext and same-directory metadata companions, and append-only fsynced JSONL audit. No remote delete method is invoked. Unit tests assert refusal of out-of-root, wrong confirmation and deletions during an operation. Full GUI acceptance remains pending.

## r020 — Native Rust-only preview packaging, three operating systems

- Native Rust desktop binaries now have separate runnable preview packaging without Python/Tk/PyInstaller. The Rust entrypoint resolves helpers in a trusted app-local bin folder for Finder/Explorer launches.
- macOS: the new packager builds Apple Silicon and Intel app bundles, native age/gh/git-lfs helpers, icon and Info.plist, ad-hoc signs, creates a single-app DMG, mounts and tests it. Preview is not Developer ID notarized and must not replace stable.
- Windows: the preview packager creates a Rust executable, CLI and native helpers as a ZIP and a per-user Inno Setup installer plus SHA-256 checksums; not production signed.
- Ubuntu 24.04: CI creates a tar.gz with GUI, CLI and native helpers and smoke-tests the packaged GUI with Xvfb/software GL.
- None of the Rust preview packaging jobs publish releases. Actual platform installs, Rocky/Alma RPMs, provider E2E, security audits and upgrade/rollback still require qualification.

### r020 private vault identity in memory — no plaintext identity file

The native GUI now keeps a Zeroizing<age-identity> allocation shared through Arc only for the current application session after a successful vault password unlock. Vault identity paths are never written to plaintext temporary files for local verify/restore: Rust sends the decrypted private identity into age's supported `-i -` stdin pipe, with the encrypted archive a separate named input, and fully authenticates the returned stream. The CLI also supports `archive list/verify/extract --vault PROTECTED.agevault --password-stdin`; integration tests decrypt and restore a real Python-generated encrypted archive directly from a protected vault, and refuse an incorrect password. This covers local restore; remote-provider identity reuse and Touch ID enrollment are still separate acceptance items.

### r020 remote restore with an in-memory protected identity

GitHub fresh-repo mirror restore and Dropbox add-only file restore share the same Rust age reader. Both can now consume the private identity from an already unlocked protected vault via a private stdin pipe without creating a plaintext identity file, or use the external identity-file legacy path. The Rust CLI accepts `restore github|dropbox --vault PROTECTED.agevault` with interactive password or explicit stdin, and the native desktop reuses its zeroizing in-memory session key for all local/remote restores. Explicit remote creation confirmation and existing-data protection remain mandatory.

## r020 native feature closure addendum — 14 November 2026

- **Protected session key:** native Rust desktop now unlocks a schema-1 AES-256-GCM vault once, retains only a `Zeroizing` RAM identity until the app closes and sends the age secret to the child process over `age -i -` standard input. Both local verify/extract and remote CREATE-NEW restore can work without creating or exporting a plaintext key file. Real Python->Rust round-trip with a protected password vault and wrong-password denial is a mandatory gate.
- **Native provider safeguards:** GitHub mirror fetch now requires all Git LFS objects and aborts when unavailable. Reused Git and metadata ciphertext must have a valid SHA-256 sidecar. Only after finalizing a successful cycle, older distinct snapshots above the default five are deleted locally using the same typed-confirmation audit engine; invalid archives are never automatically deleted. The native summary marks missing metadata as incomplete instead of falsely asserting success. No provider remote delete operation is added.
- **Rust UI biometry:** Mac preview bundle compiles the Swift Keychain/Touch ID adapter and offers explicit enrollment only after password-based vault authentication, device-biometric unlock and disable. Passwords are exchanged only through local pipes; the Rust vault independently verifies the retrieved password. Hardware Touch ID is unavailable in hosted CI and **physical-device verification remains required**. Windows Hello not yet ported.
- **RPM qualification:** six additional Python-free Rust-native RPM CI matrix builds now target Rocky Linux and AlmaLinux 8/9/10 directly with each distribution's libc; no Ubuntu-built binary is mislabeled as an EL package. RPMs require native `git`, `git-lfs`, `gh`, `age`, and runtime graphics libraries. RPM builds are in PR CI only, not released or signed.
- **macOS compatibility smoke flake:** the legacy r018 early-DMG check occasionally returned a transient `hdiutil verify: Resource temporarily unavailable` after successful signing. Added bounded retry only for this exact transient error; corruption/signature errors still fail closed.
- **Release gate:** no merge, stable tag, package replacement or claim of fully qualified Rust-only software before all six OS builds, real-account GitHub/Dropbox backup and restoration, upgrade/rollback, physical biometry and signing/notarization pass. No Python has been removed from `main`.

## r020 native startup lock and native update workflow (14 November 2026)

- Rust standalone desktop now resolves the same protected vault path as Python 0.1.0 on macOS (`~/Library/Application Support/multi-backup/keys/default.agevault`), Windows (`%APPDATA%/multi-backup/keys/default.agevault`) and Linux (`$XDG_CONFIG_HOME/multi-backup/keys/default.agevault`), independent of the user-selected backup destination. If that vault already exists (including a rejected symlink), startup is locked; only an authenticated password or already enrolled Mac Touch ID can unlock backup UI. For a new installation without a vault, Start/Resume takes the user to the Vault panel and requires generation/unlock rather than permitting unsecured backups. An identity already unlocked for the current application session is held exclusively in a zeroized Rust allocation.
- Added the new Rust updater module and operational CLI/UI controls. They retrieve the official fixed GitHub Releases endpoint by stable/early-release, select native architecture-specific Rust-only assets, reject non-HTTPS/off-domain URL hops and missing official SHA-256 digests, bound redirects/file sizes and stage the bytes atomically. No downloaded executable is installed/launched automatically. Physical system signing and version-by-version upgrade/rollback remain separate release acceptance tests.
- Existing r018 Python GUI and archives on `main` have not changed. The r020 feature branch is **not** yet a fully certified replacement: external provider E2E with private authenticated accounts, UI/pixel/accessibility review, physical biometry, signed/notarized distribution and end-to-end upgrade/rollback still fail to have sufficient verified evidence.


## r021 experimental Rust storage and server macroarea (2026-11-14)

**Branch:** feature/r019-rust-native-encrypted-archive, PR #9 (draft).
**Do not promote main r018 or stable.** The following are implemented
development commits, not qualified stable functionality:

- New opt-in chunk-store v1, keyed content addresses, age/zstd objects,
  encrypted per-cycle unified manifest, selective new-directory restore.
- 8+2 encrypted-ciphertext Reed–Solomon parity with authenticated stripe
  indexes, health repair, checksum checks and quarantine.
- Rust web server prototype, responsive browser, Argon2id login, sessions,
  CSRF/origin validation, audit, selective server-side export.
- Docker image build recipe, Compose, Helm/Kustomize manifests and Rust wizard.
  GitHub Actions gated Docker Hub publishing is defined but NOT triggered
  until credentials are configured and main CI passes.
- Original offline project artwork replaces former Unsplash/imgix source.
  Legacy brochures/old screenshots require a fresh licensed-asset audit.
- Rust/Python + end-to-end corruption test source added. Remote CI results,
  image publication and cross-OS installation still unverified in this cycle.

**Open critical gaps:** full legacy Python-to-Rust feature parity, vault
in-memory unlock for chunk store and web, CI metadata/preservation policy
parity, real provider backups, original folder restore, FUSE/WinFsp, ZIP64
multipart, storage migration/GC, LDAP/SSO, SMTP(S), audit retention and
security/penetration testing. No numeric overall completion estimate until
a verified inventory with explicit scope and acceptance gates exists.


## r022 — cross-platform native fixes, integrity and portable v1 (2026-11-14)

- Repaired invalid Rust egui drawing syntax and API on the native desktop branch; full native matrix requalification requested.
- Added storage verify health report with parity checks, ZIP64 encrypted object volumes, transactional import, multi-select restore, and authenticated streaming conversion from legacy age/tar members into unified chunk manifest.
- Responsive web browser now supports nested folders, search, list/grid and selection across a single logical backup.
- Publication policy now gates both OCI and native images on the Rust cross-platform matrix, and keeps stable opt-in disabled by default.
- Never claim completed certification on a compile-only gate; details in docs/RC_CERTIFICATION_MATRIX.md.


## r023 — v1 relocation and desktop GUI; SMTP(S), LDAPS, OIDC (2026-11-14)

- Implemented v1 storage relocation to a new directory with dry-run and
  source/destination SHA-256, age/HMAC and parity verification. The source
  is never deleted by relocation.
- Added Rust native GUI storage pane showing ONE logical backup per cycle,
  selectable virtual files, restore, parity check/repair, ZIP64 portable
  archive, legacy streaming import and storage relocation.
- Added optional server SMTP(S) with secret file and authenticated test,
  optional LDAPS verified TLS and allow-list/group policy, and OIDC code
  flow with PKCE/state/nonce and explicit authorized subjects.
- Hardened macOS Rust DMG to include native app and Applications shortcut,
  and retry only transient DiskImages contention.
- Outstanding: mount live FUSE/WinFsp; in-memory age vault for new storage;
  direct GitHub/Dropbox chunk ingest; complete reverse format conversion;
  production signing; audited user/role model and external IdP acceptance.
- CI needs requalification on latest head, not older 43615775732 green run.


## r024 — on-demand read-only live mount prototype

- Added opt-in WebDAV over HTTPS with separate token, authenticated PROPFIND/GET/HEAD and deny-all mutating requests.
- Streaming reads authenticated age/HMAC chunk objects without staging plaintext to disk.
- One backup ID maps to one virtual tree spanning all source namespaces.
- Helm auth.dav flag defaults OFF. Real macOS/Windows/Linux WebDAV client acceptance and kernel FUSE/WinFsp mounts remain open.


## r025 streaming reverse archive conversion

The v1 Store exports a complete unified logical backup to a new encrypted tar.gz.age using age/tar/gzip streaming, authenticated contents and a roundtrip test; no plaintext tar file is staged. Native GUI exposes the action. Tests on real large archives remain part of the release gate.


## r027 -- Debian and confidential architecture safeguard (2026-11-14)

- Added native Debian 12/13 AMD64/ARM64 package builder for compiled Rust GUI
  and CLI. Four .deb CI jobs test installability and use explicit release
  publication dependencies. Debian packages have SHA-256 sidecar files.
- Production Gate asserts all four Debian targets and blocks release
  publishing if the matrix or .deb artifacts are missing. Signing, platform
  runtime testing and external restore drills remain acceptance gates.
- Added docs/PRIVATE_ARCHITECTURE_WORKFLOW.md and a CI check that rejects
  plaintext or non-AES-256-R6 documents under docs/private. Only the named
  encrypted PDF may be committed; no password, private diagram source or
  vault topology is kept in Git.
- The private architecture PDF generator is delivered separately to the
  operator as an offline kit; the final encrypted PDF has NOT been published
  because the operator must choose the password on their own computer.
- Do not mark Debian or the security architecture as production certified
  until the latest GitHub Actions run passes all required jobs.


## r028 — OCI private-gateway boundary regression (2026-11-14)

- Verified the previous PR HEAD `a10a40e8` passes Production CI run 43625695818 (all 19 executed jobs). Draft PR does not push Docker images or publish installers.
- Server startup now fails closed on public HTTPS origins unless hardened mode is explicitly enabled; its two 256-bit gateway/recovery credentials must be present and **different**, preventing accidental privilege collapse through copied secrets.
- Added unit regressions for remote-origin downgrade, absent credentials and reused secrets. The OCI validation job additionally starts the actual Rust server and verifies the private-gateway/login/export HTTP boundary.
- Does not implement immutable WORM, independent key authority, mTLS, multi-person recovery approvals or real-account disaster recovery; no stable certification claim. CI on this new HEAD still requires review.


## r029 — bidirectional input/output plugin catalogue (2026-11-14)

- Added a **static Rust role/capability registry** for 18 input providers and 7 output providers, with exact inverse restore roles (7 restore input, 18 restore output). Roles cover GitHub, Dropbox, Google Drive, OneDrive, POSIX, S3 AWS/Ceph, WebDAV, NFSv3+, CIFS/Samba, CephFS, Ceph RADOS Block Device (RBD), Proxmox VE/PBS/VM/CT, Kubernetes/OpenShift/OKD, VMware, oVirt, MySQL/MariaDB, PostgreSQL, SSH/SCP/SFTP.
- Added read-only `multi-backup-native plugins list/plan` with JSON output and strict role validation; absent/unwired adapters cannot execute or overwrite data.
- Preserved existing direct Rust GitHub/Dropbox/FS commands and the legacy Python plugin registry. A catalog entry is not an adapter implementation.
- Added tests for the full 18+7 matrix, inverse role mapping, unknown or unsupported roles, and fail-closed non-executable plans.
- New public docs `docs/PLUGIN_API.md` and `docs/PLUGIN_MATRIX.md` define consistency contracts, encrypted transfer, restore confirmation, and acceptance gates. No provider credentials or private infrastructure details are committed.
- **Progress rebaseline:** 25/25 requested plugin role definitions represented; operational generalized provider-pair certification 0/25. The old 57.5% whole-product maturity indicator is not comparable after this scope expansion; recalculate only after an audited expanded inventory, never label this scope as delivered.

## r030 — SAN transports and immutable-vault plugin scope (2026-11-14)

- Expanded static Rust plugin registry with `iscsi`, `fc`, and `nvmeof`
  in **both** backup input/output roles and `anti-ransomware-vault` as
  backup output **only**. Restore roles are automatically reversed.
- Introduced typed safety profiles for BlockTransport, BlockDevice and
  ProtectedVault to distinguish raw block snapshots and immutable vault
  operations from filesystem adapters. No direct block-device writes,
  targets, or dangerous command-line mounts are exposed.
- Added unit tests for SAN snapshot safety profiles, all role counts,
  inverse restore mapping, and immutable vault direction rejection.
- New scope: 21 backup inputs, 11 backup outputs, 11 restore inputs,
  21 restore outputs, 22 distinct plugin IDs. Catalog 32/32 (100%) by
  definition; 0/32 unified adapters certified; 0/231 generic backup pairs
  certified. Previous overall RC percentage is obsolete after expansion.
- iSCSI/FC/NVMe-oF block transport adapters and WORM vault are Planned,
  **not implemented**. Safety gates must include storage-consistent snapshots,
  WWID/NGUID/NSID identification, multipath fencing, restore to new isolated
  LUNs/namespaces only, independent immutable retention and recovery approval.
- All source code and public docs remain on GitHub; private architecture
  and handoff remain solely in approved Dropbox folder.

## r031 — GlusterFS and SAN LVM profiles (2026-11-14)

- Added `glusterfs` as both input and output of backups, with inverse
  restore roles. Distinct plugin ID; requires mounted Gluster client,
  topology and consistency verification and preserves GFID/ACL/xattr.
- iSCSI and FC each support independently configurable optional LVM layouts:
  `local`, `cluster-local`, `shared-exclusive`, `ha-exclusive`,
  `cluster-shared`. The raw-LUN mode remains available by omission.
- New read-only Rust `plugins plan --input-lvm/--output-lvm` validates
  the profile independently per endpoint and emits snapshot, multipath
  WWID/PV/VG/LV, cluster quorum, fencing/locking and isolated-new-target
  acceptance requirements. Misapplied profiles fail closed.
- Added Rust unit tests for all 5 LVM profiles on both transports,
  inverse restore mapping, rejection on non-SAN plugins, clustered
  locking/fencing guardrails and GlusterFS both directions.
- Updated scope: **23 plugin IDs, 22 backup sources and 12 destinations**,
  34 backup-role contracts plus 34 inverse restore contracts.
  Catalogue coverage: 34/34 (100%); unified certified role adapters:
  0/34 (0%); certified generic provider-pair combinations: 0/264 (0%).
- Do NOT claim that catalogued SAN LVM, GlusterFS or WORM operations are
  implemented, or that unsafe live-device writes are supported.

## r032 — AFS and enterprise storage/content plugins (2026-11-14)

- Added **AFS / OpenAFS** as two-way plugin, with AFS cell/volume/VLDB,
  Kerberos token, backup/readonly snapshots, full/incremental `vos`
  chain, ACL/mountpoint preservation and restore to **new** volume preflight.
- Added Lustre, IBM Storage Scale / GPFS, HDFS, Alfresco, ownCloud and
  Nextcloud as *planned* input/output plugin roles; extended existing
  Google Drive and OneDrive inputs to also have output roles.
- Added access-gate metadata to the Rust contract: licensed external
  client for GPFS, OAuth scope review for Google Drive/OneDrive, and
  externally installed mounted/API clients for other integrations.
  No proprietary runtime, kernel module, OpenAFS code, or credentials
  have been packaged. Vendor license and API rights require acceptance.
- Plan preflight adds provider-aware AFS volume/ACL/dump-chain rules,
  HDFS TLS/Kerberos/snapshot, Lustre/GPFS snapshot and storage
  entitlement, remote document version/permission checks.
- Added Rust unit tests for all new bidirectional roles, AFS restore
  isolation, licensing/OAuth gates and fail-closed pairing.
- New inventory: **30 plugin IDs, 29 backup inputs, 21 backup outputs**
  and exact inverse restore roles (21 inputs/29 outputs); **50 declared
  backup roles and 50 inverse**, zero generic pairs certified of 609
  possibilities. Catalogue definition 50/50 (100%) is *not* product
  completion. Existing older overall RC percentage must be rebaselined.
- No unqualified vendor adapter is enabled; latest CI must verify this
  commit before declaring the new code/test matrix green.

## r034 — SSHFS and open CES GPFS client support (2026-11-14)

- Added bidirectional `sshfs` provider, distinct from `ssh` (SCP/SFTP
  transfer). Client is an independently installed, patched GNU GPL-2.0
  SSHFS/FUSE package, not bundled into Multi Backup.
- Switched GPFS plugin to **CES NFS/SMB profiles** `ces-nfs` and
  `ces-smb`, using open-source distribution client tools; IBM Storage
  Scale server/CES nodes retain their own license requirements.
  Direct native GPFS mount via a free client is not assumed available.
- Added Rust `mount_probe` module and read-only CLI `plugins probe`,
  checking Linux exact pre-mounted NFS/CIFS/FUSE.SSHFS mountpoint and
  filesystem type without mounting, file reads, authentication or writes.
  Kernel rw flag does not prove access privileges/GPFS provenance.
- CLI `plugins plan` now supports input/output GPFS CES protocol profiles
  separately, with preflight for consistent snapshots, ACLs, patched SSHFS,
  host-key pinning, symlink containment, isolated encrypted-only output.
  All newly cataloged adapters remain `planned`.
- Inventory **31 plugin IDs, 30 backup inputs, 22 backup outputs**, reverse
  restore roles 22/30. Declarative contracts 52/52, certified generic
  adapter roles 0/52, qualified provider pairs 0/660; rebaseline overall
  completion before reporting a new product-wide percentage.
- No change to main/stable. Production CI for this commit must complete.

## r036 — user-controlled protection of individual backup instances

- Native content-addressed logical backups can be **protected/unprotected**
  explicitly. Protection state is an age-encrypted per-backup marker, not
  8+2 parity and not the WORM vault. `Store::load/list` now surfaces
  protection status, with corrupted marker fail-closed.
- New CLI commands `storage protect-backup/unprotect-backup/delete-backup`.
  Unprotect and delete require exact full ID confirmation. Protected backup
  deletion is rejected. Manifest deletion deliberately does **not** remove
  shared ciphertext chunks/parity pending a safe, independently verified GC.
- Desktop Storage displays a protected lock and offers Protect, confirmed
  Unprotect and confirmed Delete only when unprotected.
- ZIP64 transport and full-storage relocation carry the encrypted hold,
  preserving the protected status across imports or copies.
- Legacy encrypted `.tar.gz.age` archives gained a separate per-archive
  protection marker with CLI `archive protect/unprotect`, and deletion
  is blocked while protected. Mutation uses an exclusive root lock.
- The policy-only retention planner honors an explicit `protected` flag
  regardless of age or default 30-day expiry. Autonomous recurring
  retention and GC remain **not implemented**; no automatic deletion has
  been enabled by this change.
- Added integration/unit tests for shared chunks, protected ZIP import,
  corrupt holds, wrong-ID rejection and protected legacy archive deletion.
- No claim of immutable hardware WORM protection or completed remote plugin
  enforcement; independent vault and provider certification remain pending.

## r036 corrected inventory — Oracle and explicit protection

- `oracle` is registered as a planned consistent-online RMAN input,
  taking the plugin inventory to 32 plugin IDs, 31 backup input roles and
  22 backup output roles; restore is the exact reverse (22 / 31).
  **53** backup role definitions are present, and **682** possible pairs
  are not yet certified as generic integrated jobs.
- New user-requested protection is separate from 8+2 parity and WORM:
  encrypted per-backup hold survives portable transport/relocation,
  blocks manual logical delete and retention preview. Legacy local
  archives have their own guarded protection sidecars. The runtime
  scheduler and safe chunk GC are not yet certified or activated.

## r037 — nested top-level namespaces and retention preview

- The chunk store now offers `Store::backup_in_namespace` and CLI
  `storage backup --top-namespace PATH`; GUI has an optional namespace
  field supporting nested segments (e.g. `Rome/Cluster/VM`).
  Existing `Store::backup` and manifests remain backwards compatible.
- New manifests store creation Unix time and optional top namespace.
  Migrated/legacy manifests with unknown timestamps are preserved
  indefinitely by automatic retention until classified explicitly.
- Added `Store::preview_retention` and CLI `storage retention-preview`:
  read-only age-authenticated snapshot load/integrity checks followed by
  the 30-day retention policy. The protection flag is read directly
  from encrypted hold state, NEVER trusted from user-provided records.
- Test checks nested source paths, traversal rejection, future 30-day
  expiry preview still preserves a protected backup, and restored data
  under the nested namespace. Rust focused CI `43638279897` passed
  all 3 jobs for commit `901608a5`; full CI on that revision is pending.
- Automatic scheduler execution and real mark-and-sweep GC are NOT
  enabled; protected shared chunks may not be reclaimed by an unsafe
  age-based cleanup. Output plugin-level capacity is partially supported
  for pre-mounted filesystems; cloud API quotas/namespace index
  persistence still require integration and live verification.


## r038 integration / RC-preparation checkpoint (2026-11-14)

- PR [#9](https://github.com/desalvo/multi-backup/pull/9), containing Rust-native development r019-r037 and the native CLI acceptance matrix, **squash-merged to main** as commit `b7e757d9378d2503b57fa43267577a3a55f60fd2`.
- Its exact premerge feature head `860d390a0de6655ceafa6f7ea3eaeb376a1bf046` passed [Actions run 43640869549](https://github.com/desalvo/multi-backup/actions/runs/43640869549): **19 of 19 verification jobs successful, 0 failed; 2 release/registry publication jobs correctly skipped on PR**. All 17 nonexpired preview artifact groups were present. This confirms CI tests/builds, not live-provider or installer usability certification.
- Mandatory compiled CLI restore regression `rust/tests/native_cli_restore_matrix.rs` runs against Linux, macOS ARM/Intel, Windows and Debian 12/13 AMD64/ARM64; it tests encrypted archive create/verify/byte-for-byte restore, wrong-key/sidecar corruption rejection, no overwrite, namespace restore and protected-backup deletion refusal.
- The merge commit deliberately omits `[full-ci]` and does not request public early release or stable publication. The previous working r018 early-release assets must remain available, and experimental server/plugin/mount features must remain opt-in, not advertised production-ready.
- The next main-branch CI for this integration/documentation snapshot must be observed independently; the green premerge PR is not proof that follow-up commits passed.
- **Remaining RC acceptance:** real authenticated GitHub+Dropbox backups/restores (CI/LFS and interruptions), installed native GUI/user visual and access checks, legacy migration recovery, Apple Developer ID/notarization, Windows Authenticode/RPM signatures, update/rollback, mounted WebDAV server hardening, scheduler and protected GC certification, live provider plugin adapters and independent security assessment. No stable tag or promoted Docker image is authorized on these results alone.

## r043 — ADSNET GPFS real VM handoff (16 Nov 2026)

- Operator provisioned three RHEL 9.8 6-vCPU/16GB nodes with separate 80GB OS + 150GB data disks: github-runner-01.vm.adsnet.it, github-runner-02.vm.adsnet.it, github-runner-03.vm.adsnet.it. Fourth node github-runner-04.vm.adsnet.it runs Ubuntu 24.04.5 with 4 vCPU, 8GB and 80GB OS; it is the sole GitHub private CI runner candidate. CES VIP DNS: github-runner-vip-01.vm.adsnet.it and github-runner-vip-02.vm.adsnet.it. No NSD/protocol or actual GPFS test yet.
- Operator states SSH public keys have been crossed among 01/02/03; no live verification claim. New non-mutating scripts in scripts/gpfs-lab/06-adsnet-vm-preflight.sh, 07-adsnet-dns-check.sh and 08-adsnet-verify-ssh-mesh.sh validate OS, disk inventory, DNS, and FQDN/short-name root SSH 3×3 (18 checks across three nodes). Use existing keys and manually validated host fingerprints only.
- User created private github.com/desalvo/multi-backup-labs, verified private, initialized README and private GPFS CES workflow. Register ONLY Ubuntu node 04 there, not the three IBM nodes or public Multi Backup repo. Protect execution with out-of-band root-owned exact main SHA, and do not execute private runner until source r042 passes review and is merged.
- Detailed instructions docs/GPFS_ADSNET_LAB_R043_IT.md. Keep RHEL 9.8 kernel/IBM release compatibility and Developer Edition license check; never initialize data disks automatically.
- Latest r042 commit aa69920c45 full Production CI and real NFS/CIFS/GlusterFS workflows completed SUCCESS, but independent GPFS field run remains PENDING.

## r044 — ADSNET operator VM findings and IBM build/NSD gate (16 Nov 2026)

- Operator supplied live read-only preflight from all three RHEL 9.8 nodes. Each: 6 vCPU, ~16 GiB, NTP synchronized, Red Hat registration, subscription release locked 9.8, running kernel 5.14.0-687.5.3.el9_8.x86_64; distinct DNS and reported SSH mesh 18/18 PASS.
- All nodes lack kernel-devel for the EXACT running kernel, ksh, gcc, gcc-c++, cpp; make not yet checked. This is NOT GPFS build readiness despite the VM identification preflight returning PASS. Install only matching kernel-devel and compiler packages from supported RHEL 9.8 channels, after `dnf --assumeno` inspection; do not blindly upgrade kernels or RHEL.
- NSD candidate disks according to operator lsblk: 01 /dev/sdb 150GB; 02 /dev/sdb 150GB; **03 /dev/sda 150GB** (OS on /dev/sdb). These are inventory observations ONLY, not proof of no disk signatures. New scripts/gpfs-lab/09-adsnet-dependency-nsd-audit.sh fails closed on missing packages or visible signatures and never formats or writes disks.
- The IBM FAQ documents CES capacity of 64 GiB for NFS-only and 128 GiB for SMB or multi-protocol, 10 GbE access plus socket recommendations. Prior 16 GiB recommendation for CES was incorrect for qualified hardware; existing 01/02 16 GiB VMs are experimental and need hardware sizing review before any genuine supported-profile CES acceptance.
- DNS forward checks on 04 PASS for all four VM names and VIPs; CES not yet configured and VIPs are not yet proof of HA. Do not claim IBM field certification, authentic GPFS backup, or NSD installation.

### Operator EUS 9.8 dependency availability and fixed-RAM plan (r044)

- Three DNF --assumeno transactions revealed exact matching kernel-devel 5.14.0-687.5.3.el9_8, gcc/gcc-c++/cpp/ksh/make available from RHEL 9.8 EUS repositories; kernel-headers newer build is a separate userspace package and not a running-kernel upgrade. A few gcc runtime libraries may upgrade *within* el9_8. The simulations ended in expected Operation aborted and no package installation has been reported yet.
- Operator reports no additional RAM available. Proceed with three-node **IBM GPFS core-only** small-data proof on existing 16GiB nodes; CES 64GiB for NFS / 128GiB for SMB or multi-protocol hardware criteria not met, so do not use hardware CES certification as a core blocker or claim support certification. See docs/GPFS_ADSNET_16GB_CORE_ONLY_R044_IT.md.
- Read-only 10-adsnet-observe-gpfs-core.sh verifies actual IBM commands and local FSTYPE=gpfs when installed, but does not execute any backup or format disks. No IBM GPFS field PASS has been produced.

## Aggiornamento operatore — CES funzionale anche su 16 GiB (16 novembre 2026)

L'operatore ha installato e verificato su tutti e tre i nodi RHEL 9.8 **kernel-devel esatto, gcc, gcc-c++, cpp, ksh e make**; gli stessi kernel RHEL 9.8 rimangono in esecuzione. Su ogni disco candidato NSD `wipefs --no-act` non rileva firme visibili (nessuna prova di assenza di dati nascosti o di identita hypervisor). **Decisione aggiornata:** testare CES autentico NFSv4 poi SMB3 anche con 16 GiB, un client e carico minimo; registrare PASS esclusivamente per funzionalita reale, non per hardware/performance IBM. L'evento IBM `total_memory_small` e un TIP e non necessariamente blocca il servizio, ma OOM, servizi unhealthy e perdita VIP invalidano il test. Il nuovo piano si trova in `docs/GPFS_ADSNET_CES_16GB_FUNCTIONAL_R044_IT.md` e il monitor read-only e `scripts/gpfs-lab/11-adsnet-observe-ces-lowmem.sh`. L'installazione IBM, NSD e CES non e stata ancora eseguita dall'assistente.

## r047 — Ceph RGW S3 / MinIO S3 vault and parallel RC gates (16 Nov 2026)

- Stacked on experimental r046 Rust candidate branch (NOT merged to main).
- New direct Rust S3 SigV4 transport: config validation, HTTPS-only remote,
  versioning+bucket COMPLIANCE default preflight, create-only encrypted archive
  upload, response version ID, per-version GetObjectRetention check, manifest-last
  snapshot publish, digest+age verify and new-directory restore.
- Provider configuration allows ceph-rgw/minio; AWS keys from environment only.
  HTTP restricted to explicitly enabled local loopback tests.
- The real MinIO integration workflow is gated after Production Gate and blocks
  package/container publication; negative test attempts to delete a locked
  object version with MinIO admin privileges. Test is NOT PASS until CI finishes.
- Ceph RGW live Object Lock qualification remains NOT RUN; do not assume
  MinIO's observed behavior proves Ceph RGW compatibility.
- New doc docs/S3_WORM_VAULT_R047_IT.md includes the explicit threat model,
  required independent storage administration and remaining feature gaps.
- Open RC blockers: native CLI compilation and MinIO live test; Ceph field test;
  S3 multipart/resume; desktop/server/agent/HA S3 integration; signed manifest
  catalog and delete-marker recovery; GitHub+Dropbox live account acceptance;
  strict fencing/limits and signed cross-platform artifacts. GPFS remains
  experimental and NON-BLOCKING.
- No stable tag, early-release publication or WORM certification on this
  development-only branch until real CI and security evidence is reviewed.

- Ulteriore integrazione r047: la GUI Rust espone i comandi S3 preflight,
  backup, verify e restore con identità age sbloccata in memoria; il server
  Rust espone status/backup/verify/restore protetti da sessione, CSRF,
  origin e approvazione recovery. Ancora da certificare con CI e ambiente
  reale: nessuna dichiarazione di WORM/RC sulla sola presenza delle API.
- Primo Production Gate r047 fallito per asserzioni statiche della vecchia
  dependency list; aggiornati scripts/check-production-gate.py e
  tests/test_multibackup.py. Real WebDAV CI ha fallito senza dettaglio:
  aggiunti messaggi diagnostici fail-closed sull'attestazione FSTYPE/RO.
  Il CI più recente deve essere riesaminato, senza considerare i lavori
  skipped come PASS.

## r048 — WebDAV davfs2 and MinIO S3 WORM CI repairs (16 Nov 2026)

- Hosted WebDAV initially failed from davfs2 Linux readdir EINVAL.
  The CI runner now configures buf_size 64 before mounting (upstream
  davfs2 1.7.2 fixes this kernel compatibility regression).
  Subsequent CI progressed into the Rust scanner but failed on the
  local davfs2 virtual lost+found recovery directory (EACCES), not on
  an actual remote WebDAV object.
- Rust chunk storage has a narrowly scoped exclusion only for the
  top-level davfs2 virtual lost+found and only when an operator explicitly
  sets --davfs-cache-not-on-remote on an attested WebDAV input.
  Hosted CI verifies via HTTPS PROPFIND that the directory is absent on
  the REMOTE server before opt-in. Any other unreadable path remains a
  fatal backup error; no silent partial success.
- Added contextual mounted source scan/open/read errors for diagnosis.
- MinIO image quay.io/minio/minio:latest is unavailable (registry
  unauthorized following upstream withdrawal). Hosted S3 CI now builds
  the pinned official MinIO source RELEASE.2025-10-15T17-29-55Z using
  Go, starts an isolated temporary real MinIO server, and uses awscli.
  It checks bucket versioning, Object Lock COMPLIANCE, encrypted backup,
  pinned-version verification/restore, bad age identity, working delete
  control on the unlocked test bucket, and denied version-specific delete
  of the WORM-retained object.
- No certification claim from code alone. The newest feature head must
  finish real WebDAV, MinIO, and Production Gate acceptance successfully.
  Ceph RGW requires its own independent field test; not certified here.
- All work remains in draft PR #20 on r047; no release or merge promoted.

## r050 — Supporto RustFS S3 WORM e CI reale (16 Nov 2026)

- Nuovo provider di storage vault S3 `rustfs` nel core Rust e nella GUI,
  con identici requisiti di sicurezza di MinIO e Ceph: HTTPS o HTTP solo
  su loopback per test, bucket versioning Enabled, Object Lock COMPLIANCE,
  versionId valido, retention sulle versioni, archivio cifrato age e
  restore sicuro.
- Nuovo test CI con server reale, non mock:
  .github/workflows/s3-rustfs-live-r050.yml e
  scripts/ci/s3-worm-rustfs-live.sh. Usa l'immagine ufficiale versionata
  rustfs/rustfs:1.0.3, storage tmpfs effimero, account S3 generato per
  il job, due bucket, verifica object lock, backup/restore, bad key,
  rifiuto DELETE su versione WORM e rifiuto accorciamento retention.
- La matrice multi-backend è in docs/S3_VAULT_STORAGE_MATRIX_R050_IT.md.
  MinIO: PASS reale precedente. Ceph: NOT PASS finché il nuovo workflow
  con Rook v1.20.9 non è verde; corretto l'errore d'installazione delle
  CR CSI non necessarie per object-store-only. RustFS: NOT PASS fino
  all'esito reale del workflow dedicato.
- Il PASS RustFS qualifica solo il percorso server singolo e API
  COMPLIANCE testate, non storage distribuito né resistenza ad
  amministratore host/root o cancellazione distruttiva del cluster.
- Ramo feature/r049-ceph-rgw-real-cluster-s3-certification e PR #21:
  nessun merge/RC prima dei test Ceph e RustFS e delle verifiche
  rimanenti di production gate.

## r052 — CI minutes optimization (16 Nov 2026)

CI trigger policy corrected to use actual changed files in feature push events, not the cumulative pull request diff. Fast component selection now compares the pushed SHA range. Heavy real protocol/database/Oracle checks run automatically only on relevant push modifications; Ceph RGW and duplicate independent MinIO run only on explicit PR labels / workflow_dispatch. Full Production CI for draft PR is opt-in and required on the final SHA before RC, but still runs for code on main and v* tags. Lightweight static CI policy validation replaces expensive automatic workflow-self-change acceptance runs. Current Ceph RGW genuine 3 MON/3 OSD qualification remains FAIL after timeout, do not mark certified or retry without diagnosis. RustFS/MinIO real S3 WORM last tested successfully. Details: docs/CI_MINUTES_POLICY_R051_IT.md. No release or merge performed.

## r055 — Rust RC evidence inventory (16 Nov 2026)

Rust S3 vault native dedicated plugin catalog PREVIEW on destination/restore-source only; no generic S3 input certification. Rust core/server/agent/desktop builds previously PASS, but provider parity not complete. Explicit verified real test coverage and missing provider gaps: docs/PLUGIN_CERTIFICATION_R055_IT.md. RC candidate scope and blockers: docs/RC_R055_CANDIDATE_SCOPE_IT.md. Ceph RGW diagnostic real CI 43829457157 has been started; no Ceph certification until PASS. Avoid broad real NFS/SMB and Lustre CI on plugin registry metadata-only changes (focused Rust tests suffice). PR #21 remains draft, no RC published.

## r067 — fix and targeted RC validation (16 Nov 2026)

- Corrected live PostgreSQL 16 monitoring-token issuance failure: `$4::integer * INTERVAL '1 day'` explicitly types token lifetime; prior run 43839136135 failed with PostgreSQL Float8 vs Rust i32 (`ToSql(3)`).
- Extended real PostgreSQL test with exactly 4 checksum-pinned migrations, repeated initializer preserving versions/checksums, token revocation and out-of-range validation. This is real PostgreSQL, not an offline mock.
- Monitoring REST (scope `monitor.read`) now removes encrypted-backup manifests from the returned status JSON. Full detailed manifests remain within the authenticated admin-only backup UI.
- Narrowed real PostgreSQL HA acceptance workflow triggers to DB/monitoring/agent modules; Rust focused compile covers unrelated server Rust files. Do not repeat full CI on every small patch.
- Latest upstream Ceph run 43832467180 is **FAIL despite 3 MON quorum, 3 OSD UP+IN and RGW running**, because the three OSDs are reported under a single kind worker/CRUSH host. The multi-node placement attestation is mandatory; a green MinIO/RustFS result is not Ceph certification. Need truly isolated per-worker OSD devices or a PVC-backed Ceph lab.
- The stack of draft PRs (#10–14, #20–22) remains unmerged; no RC tag or new stable assets. For exact gate evidence see `docs/RC_READINESS_R067_IT.md`.

## r071-r082 — evidenza RC verificata, 16 novembre 2026

- PostgreSQL: r071 aggiunge heartbeat lease 45s e fencing anti-replay per backup DB nel WORM; CI PostgreSQL reale https://github.com/desalvo/multi-backup/actions/runs/43843182470 e Rust https://github.com/desalvo/multi-backup/actions/runs/43843182685 sono PASS. SNMP standalone read-only evita le migrazioni dello schema al polling; PG https://github.com/desalvo/multi-backup/actions/runs/43846716012 e Rust https://github.com/desalvo/multi-backup/actions/runs/43846715919 PASS nei job eseguiti.
- Bare metal: RPM nativo Rust installato, testato con vere dipendenze DNF e disinstallato su Rocky Linux 9 x86_64, preservando dati: PASS https://github.com/desalvo/multi-backup/actions/runs/43846119136. Matrice 12 OS/CPU, aggiornamenti e certificazioni firma non ancora finali.
- RustFS: real server 1.0.3 con backup/verify/restore age e Object Lock COMPLIANCE PASS https://github.com/desalvo/multi-backup/actions/runs/43844964347. MinIO PASS precedente. Ceph RGW https://github.com/desalvo/multi-backup/actions/runs/43846329965 FAIL nonostante MON, OSD e RGW reali: pod OSD non collocati sulle rispettive allocazioni disco-worker; correzione guardata r079 e singolo collaudo reale https://github.com/desalvo/multi-backup/actions/runs/43848726571 avviato. NON dichiarare Ceph certificato prima di esito positivo.
- PVE/PBS: Rust API read-only per inventario QEMU/LXC e datastore, con HTTPS e token scoped, test focused https://github.com/desalvo/multi-backup/actions/runs/43845460116 PASS. Nessun backup live/offline/restauro PVE/PBS pronto. VMware/oVirt VM-only Planned, CT solo su API native vendor documentate e validate per versione.
- Distribuzione Rust: il workflow release ora raccoglie senza ricompilazione PyInstaller i veri artefatti GUI/CLI/agent prodotti dalla stessa Production CI, con matrice obbligatoria, checksum e manifest; stable resta bloccata fino alle firme. Workflow legacy mantenuto soltanto come riferimento e non chiamato dal nuovo publisher. Non ancora eseguita full CI di release sul SHA finale.
- Sicurezza: gate statici anti-esposizione PostgreSQL 5432, Patroni 8008, etcd 2379/2380 e HAProxy loopback 6432, TLS verificato, guard OSD. CI leggera https://github.com/desalvo/multi-backup/actions/runs/43849085464 PASS. Non sostituisce scansioni reali dall'esterno né failover Patroni.
- RC: ancora necessari DR combinato database+dati su cluster vuoto, real Patroni 3-nodi/split-brain/failback, test sicurezza monitoring REST/SNMPv3 e rete esterna, installer/update/rollback e firme, ultima full Production CI sullo SHA finale, merge ordinato della catena PR. GitHub/Dropbox test-account e hypervisor non qualificati restano fuori da RC limitata.

One-line English commit summary: Harden PostgreSQL WORM leases, certify Rocky 9 Rust RPM installation, replace Python release repackaging with verified Rust artifacts, gate private database networking, and extend guarded Ceph/PVE-PBS acceptance.


## r083 — WORM-pinned isolated disaster recovery script hardening (16 Nov 2026)

- Fixed offline `scripts/db-disaster-restore.sh`: pinned S3 manifest versions must be used for **both verify and restore**. The DB variable `MULTI_BACKUP_DR_DB_MANIFEST_VERSION` now reaches restore; the paired data archive supports `MULTI_BACKUP_DR_DATA_MANIFEST_VERSION` on verify and restore. This permits access to retained versions hidden by S3 delete markers when the operator supplies the recorded version IDs.
- Fail closed if the stage root is not operator-owned or is not empty, and reject a data manifest pin without a paired data snapshot. Existing guards still require isolated NEW EMPTY PostgreSQL primary, explicit opt-in, local service stopped, private 0700 staging, and no overwrite.
- Seven isolated shell drill tests verify pinned flags, unpinned mode, empty-root, standby, existing user objects, missing confirmation, and unmatched data receipt; all 7 PASS locally. The lightweight CI policy workflow runs `bash -n` plus the drill on relevant changes.
- **Not a live DR qualification**: these tests use mocked commands. Combined DB+data consistency and genuine pg_dump→age→S3 WORM→pg_restore in an isolated PostgreSQL cluster remain a blocking RC acceptance. Patroni HA / split brain / release signing / final Production Gate also remain outstanding.

One-line English commit summary: Preserve pinned WORM manifest versions across database and data disaster restores, refuse unsafe staging, and add seven isolated RC regression drills.


## r084 — disposable real DB+data disaster-restore acceptance lab (16 Nov 2026)

- Added `scripts/ci/db-disaster-rustfs-live.sh` to the existing **real RustFS S3 WORM** CI suite (reuses its actual disposable RustFS 1.0.3 bucket/container to avoid a second expensive provider spin-up). The test provisions a separate ephemeral PostgreSQL 16 instance and a source/empty target database; streams a real `pg_dump -Fc` into age, commits both the encrypted PostgreSQL dump and associated data archive through the native Rust S3 WORM adapter.
- The test creates unversioned S3 delete markers over **both** retained manifests, invokes the hardened offline DR script with independent pinned `manifest_version` receipts, compares restored SQL rows and files byte-for-byte, and checks refusal of a second restore to a now-populated target. Host-only credentials, loopback-only ports, container cleanup, ephemeral keys and fresh data.
- **Qualification is pending** until the real GitHub Actions job completes successfully on this SHA. A syntactically correct script does NOT count as a successful PostgreSQL/RustFS test. Even PASS will certify only this ephemeral RustFS+PG16 lab, not synchronized production DB+data snapshots, Patroni failover, Ceph RGW, physical failure domains, release signing or cross-OS installers.

One-line English commit summary: Add a real ephemeral PostgreSQL-to-RustFS WORM disaster-restore drill with pinned DB/data receipts and fail-closed repeated-restore checks.


## r085 — real PG16 + RustFS WORM disaster-recovery evidence (16 Nov 2026)

- **PASS on exact functional SHA `aca51a4ed6d126b3e2af7e1c94a8fbfea412995e`**: GitHub Actions https://github.com/desalvo/multi-backup/actions/runs/43866257791 ran real RustFS 1.0.3 S3 Object Lock COMPLIANCE plus ephemeral real PostgreSQL 16. The logs confirm `DB logical restore completed into new empty cluster`, `PASS real isolated PG16 -> age -> RustFS WORM -> pinned DB+data restore`, and final RustFS negative-delete/retention suite PASS. The current lightweight static CI https://github.com/desalvo/multi-backup/actions/runs/43866257960 is also **PASS**.
- Scope of certification: encrypted PostgreSQL logical dump, separate data backup, S3 WORM retained-version recovery after paired manifest delete markers, byte-exact data/row verification and fail-closed repeat restore, all on **one disposable GitHub-hosted runner**, not a live production environment.
- Does NOT certify coordinated transactional point-in-time snapshots of a production DB with an independently running filesystem data backup, server application resume, three-node Patroni/etcd, recovery on distinct failure-domain hosts, Ceph RGW, OS installer signatures or native update/rollback.
- Remaining narrow RC release gates: final SHA full Production Gate, release installation/update/rollback/firma on supported native target platforms, HTTPS monitor token revocation/SNMPv3 and network isolation acceptance, review of PR stacking/mergeability and a documented limited-provider scope. HA RC additionally requires real 3-node primary kill, DCS partition, fencing, synchronous standby promotion, no split brain, node rejoin and client failover.
- Ceph 3-node kind RGW trial https://github.com/desalvo/multi-backup/actions/runs/43848726571 remains **FAIL** despite running MON/OSD/RGW; 89 PG remained remapped and a 320s readiness deadline expired after CRUSH reconciliation. Ceph remains outside limited RC, GPFS experimental and non-blocking; PVE/PBS backup engines, VMware/oVirt, GitHub/Dropbox authenticated field integrations are not certified.

One-line English commit summary: Record real PostgreSQL and RustFS WORM disaster-recovery PASS evidence while keeping HA, Ceph and signed RC publication gated.


## r086–r112 — Ceph RGW and real HA acceptance engineering (16 Nov 2026)

- **Ceph RGW**: r086–r088 repair the Rook OSD pod's *actual* `ROOK_CRUSHMAP_HOSTNAME` as well as its Kubernetes nodeSelector and require three distinct CRUSH hosts, real OSD IDs/devices, 3 MON quorum, 3 OSD UP/IN and all PGs `active+clean` without remapping. The real Rook/Ceph 20.2.4 lab [43868812396](https://github.com/desalvo/multi-backup/actions/runs/43868812396) confirmed three distributed OSDs/89 clean PGs, but the first guard incorrectly read `num_remapped_pgs` from `pgmap` rather than `osdmap`: false-negative. r097 repaired this with negative tests. [43870989879](https://github.com/desalvo/multi-backup/actions/runs/43870989879) again proved 3 MON, 3 real OSD, 89 clean PG, RGW live but was blocked by another conservative false-negative: Ceph 20.2.4 status contains `monmap.num_mons=3` without optional `monmap.mons`. r107 repaired the strict MON count/quorum parser and added compact-format regression tests; cheap CI [43873254293](https://github.com/desalvo/multi-backup/actions/runs/43873254293) PASS. One-shot real Ceph [43873411605](https://github.com/desalvo/multi-backup/actions/runs/43873411605) checks genuine RGW Object Lock COMPLIANCE, denied retained-version deletion/shortening and age encrypted pinned manifest rescue after delete marker. **Do not certify Ceph WORM without the final end-to-end job PASS.** Three kind workers share one physical runner, not independent physical failure domains.
- **HAProxy**: r089–r090 add actual HAProxy/TLS three-backend test verifying `GET /primary`, valid server CA/SNI, automatic routing change, no stale write fallback and invalid-SAN refusal. [43869197926](https://github.com/desalvo/multi-backup/actions/runs/43869197926) PASS, but responders intentionally simulate Patroni.
- **Patroni PostgreSQL16 / etcd**: r091–r112 introduce a real disposable three-process PG16/Patroni + three-member mutually authenticated TLS etcd test. Once the loopback certificate included its actual 127.0.0.1 source IP SAN (without disabling verification), real etcd quorum and three genuine PostgreSQL instances with streaming replicas were achieved [43871725242](https://github.com/desalvo/multi-backup/actions/runs/43871725242). The HA release gate remains FAIL: a leader crash happened before DCS publication of a sync candidate or the test incorrectly interpreted PostgreSQL/Patroni readiness. r103–r111 separate elected write primary from DCS-confirmed sync election and accept real `streaming` state, with independent `GET /sync` check; one-shot [43874152163](https://github.com/desalvo/multi-backup/actions/runs/43874152163) still requires final examination. Do not claim failover, rejoin or split-brain fencing certified until the actual code path passes.
- r105/r106 add cheap fail-closed CI regression guards for HTTPS/mTLS/private PostgreSQL/etcd, synchronous strict, one-shot targeted real HA tests, no synthetic PASS, and Python syntax. Lightweight runs [43872963782](https://github.com/desalvo/multi-backup/actions/runs/43872963782) and [43873629288](https://github.com/desalvo/multi-backup/actions/runs/43873629288) PASS.
- Earlier isolated PG16+RustFS WORM database/data disaster restore [43866257791](https://github.com/desalvo/multi-backup/actions/runs/43866257791) remains PASS within its real single-runner profile. Final candidate SHA full Production Gate, native installers/signatures/notarization, monitoring REST HTTPS/SNMPv3, private network field acceptance, HA three-independent-host validation and PR-stack reconciliation **still block an HA RC**. GPFS experimental/nonblocking. PVE/PBS backup engines and VMware/oVirt VM integrations remain planned/unqualified; inventory-only is not backup.

One-line English commit summary: Repair real Ceph CRUSH and compact status attestation, add Patroni HTTPS primary routing and genuine mTLS etcd/PG HA fault-injection gates, and preserve fail-closed RC qualification.


## r115 — GENUINE Ceph RGW S3 WORM multi-node virtual acceptance PASS (16 Nov 2026)

- **CERTIFIED for the EXACT tested Ceph/Rook profile:** [real GitHub Actions #43873411605](https://github.com/desalvo/multi-backup/actions/runs/43873411605), tested SHA `05c128a57f4050c927d975bf59b390005d0471b0`, **SUCCESS**, including actual Rook 1.20.9 / Ceph 20.2.4, three MON in quorum, 3 real UP/IN OSDs on three distinct virtual kind worker/CRUSH host nodes and 89 placement groups all `active+clean` (zero remapped).
- The very same real S3 RGW account confirms delete of unprotected control object, Ceph S3 bucket versioning and Object Lock COMPLIANCE preflight; Rust CLI age-encrypted backup, authenticated verify and byte-identical restore; denies deletion of retained object *version* and shortening of retention, verifies retention unchanged, rejects wrong age identity and overwrite, creates malicious unversioned manifest delete marker, verifies unpinned lookup fails and pinned manifest version restores ciphertext byte-for-byte. Logs include `CEPH REAL CLUSTER: PASS`, `PASS: real Ceph RGW S3 COMPLIANCE retention, denied deletion, Rust age restore and pinned recovery after delete marker`, and `PASS: real multi-node Ceph RGW S3 native Rust WORM acceptance`.
- **Scope limitation:** 3 virtual kind workers on one physical hosted runner, ephemeral loop-backed OSD devices, not 3 physically independent hosts, server/admin-root compromise certification, sustained multi-TB resilience or Ceph storage fault-domain disaster recovery. This is genuine Ceph RGW S3 interoperability/WORM functional evidence; it must not be described as physical HA certification.
- Remaining RC/HA release blockers are real Patroni failure+rejoin and quorum fencing, full Production Gate on final SHA, signed/notarized native installers, live HTTP REST+SNMPv3/network security acceptance and PR mergeability. GPFS experimental; hypervisor backup/restore and live Dropbox/GitHub accounts unqualified.

One-line English commit summary: Certify genuine three-worker Ceph RGW Object Lock WORM backup, deletion denial and pinned age restore with real CI PASS.


## r116–r121 — Patroni sync-mode fault injection and real SNMPv3 transport acceptance (16 Nov 2026)

- Real Net-SNMP v3 SHA/AES **authPriv** on `127.0.0.1:11611` with owner-only ephemeral credential files, correct scoped read-only view and extend output: actual hosted CI [43875372585](https://github.com/desalvo/multi-backup/actions/runs/43875372585) **PASS**. Actual wrong auth-key rejected; v2c `public` rejected with v3-only configuration; process bound only on loopback. The metrics producer in this isolated protocol test is a synthetic echo replacement, so it does **not** qualify full Rust-native metrics delivery or external SNMPv3 network deployments.
- Patroni real 3-etcd mTLS and 3-PG16 HA [43874152163](https://github.com/desalvo/multi-backup/actions/runs/43874152163) **FAIL** as a complete gate, but the log confirms a pre-crash Patroni DCS-approved synchronous standby and automatic new-primary promotion after the former leader crash. The strict-mode CI originally demanded a new synchronous standby immediately before allowing former-primary rejoin. r114 corrected the acceptance order: verify durable acknowledged row on newly elected primary, reject unsafe writes when no synchronous standby, rejoin old leader and wait for DCS-qualified sync, then test protected writes and DCS majority-loss fencing.
- Subsequent complete real test [43874914217](https://github.com/desalvo/multi-backup/actions/runs/43874914217) **FAIL** during startup due inconsistent role/state representation of the DCS sync standby. r119 now consults actual Patroni `GET /sync` 200 as the authoritative DCS role check, retains PostgreSQL sync-state confirmation before crashing primary, waits for safe initial election and records redacted /cluster/replication diagnostics on a failure. One-shot real run [r120 one-shot run pending confirmation](https://github.com/desalvo/multi-backup/actions/workflows/patroni-etcd-real-ha-r093.yml) is NOT CERTIFIED in this status document until its exact run ID and outcome are checked. Never equate HAProxy mock-responder acceptance with full Patroni/etcd distributed failover.
- Ceph real Rook-Ceph RGW WORM [43873411605](https://github.com/desalvo/multi-backup/actions/runs/43873411605) remains PASS on exact SHA and scope in r115; full signed RC and physical-host HA acceptance remain separate.

One-line English commit summary: Qualify real Ceph RGW WORM and SNMPv3 authPriv, and harden genuine Patroni synchronous failover and quorum-fencing acceptance without relaxing release gates.


## r127 — Production Gate Python matrix PyYAML bootstrap repair

- The exact [full Production CI failure 43881879293](https://github.com/desalvo/multi-backup/actions/runs/43881879293) on the security fix PR is a reproducible **CI environment error**: Python 3.11 test discovery loads `tests/test_db_network_isolation_r081.py` which imports `scripts/ci/check-private-db-exposure.py`, requiring `yaml`, but PyYAML was installed only *later* in the security-audit setup. The 158 discovered tests stopped with `ModuleNotFoundError: No module named 'yaml'`.
- Install `PyYAML>=6,<7` in the **three existing Python runtime setup steps** (3.11, 3.12, 3.13) before their unit suite, avoiding CI-only dependency additions to the shipped application. Added an independent cheap workflow-regression test that checks all three environment setups.
- Full Production Gate remains **NOT CERTIFIED** until a successful exact-candidate-SHA run; this repair only removes the evidenced environment blocker. The previously verified PostgreSQL/MinIO/RustFS/Ceph test results and HA failures retain their own scope. GPFS remains suspended/outside the RC.

One-line English commit summary: Install CI-only PyYAML before all Python test suites and prevent production-gate dependency regression.


## r128 — eliminate HA strict-mode race by genuine two-standby kill (16 November 2026)

- The latest real [Patroni/etcd job #43876968124](https://github.com/desalvo/multi-backup/actions/runs/43876968124) reached automatic promotion and recovered the pre-crash acknowledged row, but incorrectly inferred an unsafe new-primary write solely from a missing DCS `/sync` response immediately before a SQL commit. Its own diagnostics show PostgreSQL's new synchronous sender was already connected by the error report (`mb-node1|sync|streaming`), a **time-of-check/time-of-use ambiguity**.
- The r128 acceptance drill now explicitly terminates the **remaining second standby** and its PostgreSQL process in addition to the old primary, independently confirms the new primary has **zero streaming synchronous senders** and no DCS `/sync` endpoint, then submits a timed write while BOTH peers remain down. Any successful commit under this controlled absence remains a blocking real HA FAIL, never silently reclassified as success.
- The old primary must rejoin and become a DCS-qualified synchronous standby, an acknowledged write must survive, then the other standby must rejoin before an independent DCS-quorum-loss write-fencing drill. No mock. Existing real mTLS etcd and private PG guards remain mandatory; one-shot CI request r128 is bounded to the disposable GitHub-hosted runner.
- Scope: three real PG/Patroni processes and three actual TLS etcd members on one runner, not physical three-host failure domains. No RC or HA certification unless this entire exact-SHA real job passes.

One-line English commit summary: Prove strict Patroni fencing with both genuine standbys stopped and require both nodes to rejoin before quorum fault injection.


## r130 — HA strict-sync client timeout vs real write fence

- The exact [real HA r128 run 43882693772](https://github.com/desalvo/multi-backup/actions/runs/43882693772) proved a new PostgreSQL primary held `synchronous_standby_names='*'` and `synchronous_commit='remote_apply'` after **both physical standby PostgreSQL processes were stopped**; the timed INSERT never ACKed and `subprocess.run` raised `TimeoutExpired` after nine seconds. Thus the prior complete CI job is **FAIL because the test harness did not handle a blocked client**, not because a committed write bypassed strict replication.
- The negative probe now configures statement timeout before SQL via `PGOPTIONS`; a PostgreSQL cancellation is accepted only when it specifically reports statement timeout/cancellation. If the backend continues waiting until the client deadline, only this deliberate subprocess timeout is accepted. In both cases the test independently proves the elected primary still answers read-only SQL and no DCS synchronous replica returned. A successful write or unrelated TLS/auth/permission failure remains an immediate HA failure.
- The test continues after this negative fence and must verify old-leader rejoin, the former second standby's rejoin, acknowledged post-rejoin writes, and failure of stale writes after etcd majority loss. No change to production Patroni strict settings or emergency fail-open override; run one focused bounded real lab r130. GPFS unchanged suspended/out of RC.

One-line English commit summary: Treat validated strict PostgreSQL commit blocking as expected and complete rejoin plus DCS-majority fault injection.


## r134 — integrate reviewed native Proxmox PVE/PBS Rust workstreams into RC development branch

- Consolidates the three executable Rust files that passed [r125 real Rust CI 43881321237](https://github.com/desalvo/multi-backup/actions/runs/43881321237) and [r129 real Rust CI 43883196245](https://github.com/desalvo/multi-backup/actions/runs/43883196245) from stacked draft PRs #24/#25 into active `feature/r060-baremetal-server-cluster-vault`. The two provider paths are independent and neither allows deleting existing archives.
- **PVE preview:** explicitly confirmed one-guest native QEMU VM/LXC CT `vzdump` task trigger (snapshot/suspend/stop), exact HTTPS inventory+node+kind+VMID match, `remove=0`, scoped token, protected UPID and read-only task status; task success is **not** a Multi Backup archive verification.
- **PBS preview:** scoped TLS read-only datastore snapshot inventory `vm`, `ct`, `host`, strict namespace/identity validation and provenance: PBS verification OK is NOT independently verified encrypted backup or restore.
- Field work still required: PVE live/offline backup archive ingestion, PBS export verification, create-only restores of VM/CT, test account and real hypervisor certification. VMware/oVirt VM adapters remain planned; CT disabled without documented native support. GPFS suspended/excluded from RC.
- Production Gate on the final release candidate is mandatory; the integration is a development branch commit, not a stable tag or a released installer.

One-line English commit summary: Integrate passed native PVE vzdump and PBS snapshot inventory Rust adapters into the RC development line.


## r138 — verified native HTTPS metrics and TLS cryptoprovider in main RC line

- Integrate previously reviewed secure native Rust monitor+TLS runtime fixes from the r131–r135 branch. Focused Rust [43885772022](https://github.com/desalvo/multi-backup/actions/runs/43885772022) **PASS**; real PostgreSQL [43885772144](https://github.com/desalvo/multi-backup/actions/runs/43885772144) **PASS**; native server HTTPS Prometheus with X.509 CA verification, correct/wrong/missing bearer and plaintext-denial [43885771957](https://github.com/desalvo/multi-backup/actions/runs/43885771957) **PASS**. The test caught and led to a fix for a real rustls multi-provider startup panic.
- Remote/private VLAN Prometheus now requires TLS **and** bearer; HTTP only loopback. Both REST and Prometheus use owner-only (0600), regular, non-symlinked private TLS keys. One-shot CI request r138 revalidates the integrated development branch SHA (not a stable release).
- Outstanding: genuine 3-independent-host Patroni split-brain/network partitions, PostgreSQL-backed live REST monitor.read HTTPS, PVE/PBS actual backup-media/restore qualification, VMware/oVirt real backup/restore, signed installers and full final Production Gate. GPFS suspended and excluded.

One-line English commit summary: Consolidate real native Rust HTTPS monitoring, TLS key hardening and cryptoprovider startup fix.


## r140 — real SNMPv3 polling now reads the native Rust server's monitoring output

- The earlier real [SNMPv3 acceptance 43875372585](https://github.com/desalvo/multi-backup/actions/runs/43875372585) already verified real Net-SNMP authPriv SHA/AES, wrong auth key rejection, loopback-only bind and v2c denial, but replaced the actual Rust metrics producer with a synthetic `/bin/echo` fixture.
- The r140 CI compiles the **real Rust `multi-backup-server`** and configures Net-SNMP `extend` to execute its native `monitor-snmp-status`; assertions now require real standalone counters `multi_backup_cluster_nodes_total=1`, `multi_backup_database_primary=0`, plus all previous negative network/auth checks.
- A PASS proves end-to-end local SNMPv3 → real Rust metrics producer, not cluster-backed remote polling or production host network separation. No fake readings. The change is a targeted CI acceptance gate; release remains blocked until exact final Production Gate and remaining field tests.

One-line English commit summary: Verify SNMPv3 authPriv against the genuine Rust monitoring producer instead of a synthetic echo.


## r141 — tested VMware/oVirt native read-only VM inventory merged into active RC development

- Integrated the Rust native `hypervisor-inventory` CLI and module from [r137/PR #27](https://github.com/desalvo/multi-backup/pull/27); source [Rust CI #43886521933](https://github.com/desalvo/multi-backup/actions/runs/43886521933) **PASS**, including native core, desktop and server component tests. vCenter `GET /api/vcenter/vm` with session header and oVirt Engine REST v4 `GET /ovirt-engine/api/vms` with Bearer use TLS, 0600 owner-only config, bounded responses, no redirects or mutation. **VM-only inventory**; CT remains disabled and provider-specific live/offline backup+restore needs real field tests. Remote list may be paginated/incomplete; output explicitly says `inventory_complete=false`.
- Consolidated PVE QEMU/LXC native `vzdump` task start/status and PBS vm/ct/host snapshot read-only inventory in r134; both previously passed real Rust unit CI and are in active branch. These are not certified encrypted archives or create-only restores.
- Independent confirmed tests: Ceph RGW Rook 3 virtual workers full S3 COMPLIANCE WORM [43873411605](https://github.com/desalvo/multi-backup/actions/runs/43873411605) PASS; PostgreSQL16/RustFS age+paired DB/data WORM offline disaster restore [43866257791](https://github.com/desalvo/multi-backup/actions/runs/43866257791) PASS; functional 3x actual Patroni PG16 + 3x TLS etcd promotion/strict fencing/rejoin/quorum-loss [43883579584](https://github.com/desalvo/multi-backup/actions/runs/43883579584) PASS, **same ephemeral host** (not 3 distinct physical host/network-fault certification). Integrated real native Rust Prometheus HTTPS/bearer/X.509 [43886988152](https://github.com/desalvo/multi-backup/actions/runs/43886988152), focused Rust [43886988008](https://github.com/desalvo/multi-backup/actions/runs/43886988008), real PostgreSQL [43886987919](https://github.com/desalvo/multi-backup/actions/runs/43886987919) PASS on r138.
- New SNMPv3 with genuine native Rust metric generator requested in r140; its own job result must be checked (earlier SNMPv3 transport-only [43875372585](https://github.com/desalvo/multi-backup/actions/runs/43875372585) PASS). **No release**: final Production Gate has not passed on the latest branch; earlier full workflow [43881879293](https://github.com/desalvo/multi-backup/actions/runs/43881879293) failed on missing Python PyYAML fixed in r127, but a fresh final-sha Production run must confirm.
- Remaining RC gates: true independent 3-host network isolation, split-brain/fencing and failback/rejoin; real HTTPS REST monitor.read token lifecycle and external VLAN TLS; real PVE/PBS backup archive/restore and VMware/oVirt native VM backup/restore, or explicitly excluded from a limited RC; macOS/Windows/Linux native install/update/rollback including signature+notarization; end-to-end Production/security gate on exact final SHA; manual operator acceptance. GPFS suspended and excluded from all RC gates.

One-line English commit summary: Consolidate tested VMware and oVirt native VM inventory and refresh evidence-based release gate inventory.


## r142 — final targeted acceptance ledger and RC gating, 16 November 2026

The latest consolidated source SHA is r141 `8ebfcde4c12f0212111fab462af19ba722db715f`, with **all three Rust focused component jobs PASS** in [#43887673635](https://github.com/desalvo/multi-backup/actions/runs/43887673635): encrypted core, native desktop compile and server tests. The r140 genuine SNMPv3 authPriv + **actual Rust native monitor-snmp-status** acceptance [#43887445516](https://github.com/desalvo/multi-backup/actions/runs/43887445516) is also **PASS**; wrong key and SNMPv2c were rejected on the isolated loopback lab. The earlier SNMP-only test's synthetic metric limitation is now addressed.

Consolidated code-level acceptance:
- Real 3-process Patroni/PG16 + 3-process etcd mTLS strict synchronous leader crash/promotion/rejoin/DCS fencing: [#43883579584](https://github.com/desalvo/multi-backup/actions/runs/43883579584) PASS; single host only
- Rook/Ceph RGW actual 3 virtual Kubernetes worker/OSD+MON WORM COMPLIANCE/negative deletes: [#43873411605](https://github.com/desalvo/multi-backup/actions/runs/43873411605) PASS
- PostgreSQL16 and RustFS WORM age encrypted paired database/data disaster restore: [#43866257791](https://github.com/desalvo/multi-backup/actions/runs/43866257791) PASS
- Native Rust Prometheus HTTPS verified CA + bearer and wrong-token/CA/plaintext rejections on integrated r138: [#43886988152](https://github.com/desalvo/multi-backup/actions/runs/43886988152) PASS
- Native Rust PVE QEMU/LXC single-VM/CT backup task submit/poll and PBS VM/CT/host snapshots: [#43885350815](https://github.com/desalvo/multi-backup/actions/runs/43885350815) PASS, integration r134
- Native Rust VMware and oVirt VM-only read-only inventories: [#43887673635](https://github.com/desalvo/multi-backup/actions/runs/43887673635) PASS, integration r141; no CT claims
- Genuine Net-SNMPv3 with native Rust producer: [#43887445516](https://github.com/desalvo/multi-backup/actions/runs/43887445516) PASS, integration r140

**No complete RC:** entire full Production/security gate still NOT PASS on final SHA (earlier failed environment bootstrap fixed in r127 but no final full run); signed/notarized cross-platform native installers and update/rollback, 3-independent-host PostgreSQL/etcd partition/fencing, real REST monitor.read HTTPS+PG lifecycle, and real native hypervisor backup archive+create-only restore remain open. GPFS suspended and excluded from required RC gates. No main merge, release tag or stable publication occurred.

One-line English commit summary: Record green native Rust/SNMP integration evidence and explicit remaining RC release gates.


## r154 — integrate parallel tested Rust GUI, server/agents and GPFS protocol plugin (16 Nov 2026)

- GUI r147/r150: real Rust eframe all-provider searchable registry and safe navigation, nonsecret native prefs atomic owner-only 0600. Native GUI focused compile CI [#43897809149](https://github.com/desalvo/multi-backup/actions/runs/43897809149) PASS; updated prefs [#43900053687](https://github.com/desalvo/multi-backup/actions/runs/43900053687) PASS. This is not a finished signed installer/GUI E2E.
- Server r148: Rust cluster replica now obtains a bounded 1..64 job execution permit **before** claim; default max 4, queued work left durable in PostgreSQL when at capacity. Focused Rust server CI [#43897999559](https://github.com/desalvo/multi-backup/actions/runs/43897999559) PASS. Distributed actual multi-machine and storage manifest fencing remain RC gates.
- Plugin r143–r145: GPFS client compatibility using standard NFS or Samba mounted protocol, FULL/INC age encrypted and create-only network recovery. Real five-job [#43891408917](https://github.com/desalvo/multi-backup/actions/runs/43891408917) PASS and focused Rust core [#43891649347](https://github.com/desalvo/multi-backup/actions/runs/43891649347) PASS. Explicitly **NOT** real IBM CES/native GPFS certification.
- Created `docs/PLUGIN_READINESS_R154_IT.md` with all 33 registered input/output source/target statuses and verified CI references. No claims that catalog-only Planned stages imply executable backup.
- Dedicated Patroni separate-stack netns fault injection being debugged in independent branch; latest documented original functional three-process same-host HA remains PASS #43883579584, physical host HA unqualified. This integration deliberately excludes unpassed netns script.
- Repeat focused Rust GUI+server+core tests and real NFS/SMB matrix on this exact SHA before any RC promotion. No publication/merge to main.

One-line English commit summary: Integrate verified Rust desktop, guarded server workers and GPFS protocol-only NFS/SMB with a complete 33-plugin readiness matrix.


## r157 — genuine three-namespace real network Patroni/etcd acceptance integrated

- [Real HA run 43901963939](https://github.com/desalvo/multi-backup/actions/runs/43901963939) **PASS** with three actual PostgreSQL 16/Patroni and three mutually TLS-authenticated etcd members, each on an independently routed Linux network namespace and point-to-point veth stack on one disposable hosted runner.
- Six namespace reachability probes PASS; witness transaction ACKed on strict synchronous primary; real `iptables DROP` severed the primary from both peers; surviving etcd majority elected a new primary; previously ACKed WAL remained readable; old isolated primary did NOT acknowledge a write; after healing the old leader rejoined as replica and exactly one primary remained. Explicit teardown cleans only ephemeral host subnetwork/forwarding and namespaces.
- Earlier [functional HA 43883579584](https://github.com/desalvo/multi-backup/actions/runs/43883579584) remains PASS for leader process crash, strict no-sync write fencing, both standby rejoin and DCS majority-loss blocking.
- This is **NOT 3 physical hosts/racks or certified external network appliance fault domains**; it certifies genuine isolated Linux network stacks and real peer network partitions. This new integration triggers a one-shot exact-SHA rerun on the active RC feature branch.
- This r157 work does not complete native installer notarization/signatures, hypervisor backup media+restore or final Production Gate. No main merge or release tag.

One-line English commit summary: Integrate real isolated Patroni PG16 and TLS etcd partition, strict fencing and confirmed failover acceptance.


## r158 — server/agent replica capacity and admission startup fail-closed (16 Nov 2026)

- Rust server validates `MULTI_BACKUP_REPLICA_MAX_JOBS` is 1..64 and, when execution is explicitly enabled, that `MULTI_BACKUP_CLUSTER_MAX_ACTIVE_JOBS` is a valid 1..64 number **not exceeding the replica's published PostgreSQL worker capacity**. Invalid configurations abort the server startup instead of accepting jobs the process cannot safely execute.
- Actual native worker already obtains and holds a local semaphore permit before any durable PG job claim and through lease heartbeat and final status commit (r148). A saturated replica leaves pending jobs in PostgreSQL for other eligible workers. Rust unit tests cover boundary/rejection cases. [Focused server CI 43902435010](https://github.com/desalvo/multi-backup/actions/runs/43902435010) **PASS**.
- This is admission control, not a certified global exactly-once transaction/storage write fence; real multi-replica network failure testing and manifest atomic fencing remain open. No signed RC/stable release has been issued.

One-line English commit summary: Reject mismatched replica admission limits at server startup before distributing jobs.


## r160 — extend PVE Rust recovery prerequisites with actual remote backup media inventory

- Native `plugins pve-backup-media --config-json CONFIG --node NODE --storage STORAGE --guest-id VMID --json` lists provider-identified PVE `vzdump` backup media using the read-only endpoint `GET /api2/json/nodes/NODE/storage/STORAGE/content?content=backup&vmid=VMID`. Bounded HTTPS/no redirect, owner-only scoped token; rejects other guest's VMID, another datastore, unsafe volume paths, duplicates, oversized or malformed responses and cross-provider credentials.
- Information includes VM/CT subtype when source explicitly provides it, format, volume ID, size/time, protected flag and provider verification outcome. Crucially `multibackup_archive_verified=false`, `exported_to_multibackup=false` and `multibackup_restore_certified=false` regardless of the provider state.
- [Focused Rust core unit CI 43904400603](https://github.com/desalvo/multi-backup/actions/runs/43904400603) **PASS** on source r159. A real authenticated Proxmox cluster, ciphertext archive capture, restore-new VM/CT and verification against source remain RC/field blockers.
- Integrated into current Rust RC development line, not main or a release tag; full final Production Gate remains mandatory.

One-line English commit summary: Integrate tested PVE native backup-media inventory with strict per-guest verification provenance.


## r161 — native GUI secure provider inventory panels (PVE/PBS/VMware/oVirt)

- The real Rust egui Plugin page now offers owner-only JSON API configuration paths (never persisted in native settings) and read-only actions: PVE/PBS inventory, native PVE per-VMID backup media listing, PBS datastore/namespace snapshot list and VMware/oVirt native VM inventory. Uses actual typed Rust adapters, verified HTTPS and bounded response; no subprocess, shell, destructive VM actions or hidden automatic backup claims.
- Async worker keeps UI responsive and writes only sanitized/redacted, at most 12k characters, into local inventory preview; a separate success message explicitly says not archived/restored/verified by Multi Backup. Native GUI tests reject persistence of API config path and other credentials, and guard all unavailable operations.
- PVE per-VMID backup media parser and direct CLI came from r159 and have separate [Rust core CI 43904400603](https://github.com/desalvo/multi-backup/actions/runs/43904400603) PASS. A real physical PVE/PBS/VMware/oVirt lab and create-only VM/CT restore are still unqualified; compile and native GUI runtime acceptance must pass on this branch before merge.

One-line English commit summary: Expose typed read-only PVE/PBS and VMware/oVirt inventories in native Rust GUI without persisting API secrets.


## r163 — genuine native Rust egui/Xvfb runtime acceptance

- An opt-in disposable GitHub-hosted runner compiles the actual Rust desktop app, runs its built-in artwork/gradient/catalog self-test, and executes `--smoke` against an actual Xvfb X11 framebuffer and Mesa software OpenGL. This exercises the eframe application loop, native window creation, three rendered frames and graceful close, rather than only `cargo check`.
- The job uses isolated temporary HOME/XDG config, no real credentials or production archives, and deletes all temporary files on exit. A startup panic, broken graphics/OpenGL setup or inability to close fails CI.
- A passing job is limited to native Linux GUI runtime. It is not a visual screenshot certification, signed/notarized macOS/Windows installer qualification or complete UI backup and restore journey.

One-line English commit summary: Verify native Rust egui GUI startup and rendering through isolated Xvfb CI.


## r164 — secure Rust native hypervisor credential reads (16 Nov 2026)

- On branch `feature/r164-protected-hypervisor-config` (based on r163 Xvfb), all four VMware/oVirt/PVE/PBS read-only inventory adapters now consume token/session files with a common bounded reader. On Unix this opens with O_NOFOLLOW/O_NONBLOCK, checks the descriptor's device/inode against lstat, enforces owner-only mode and verifies maximum size after read; symlink swapping, group-readable tokens and growing files fail closed. Token JSON input buffers are zeroized on drop. Windows permission/TOCTOU parity is still a separate OS acceptance requirement.
- The first focused CI #43908977857 compiled 115 tests: 114 passed and a NEW fixture failed because it wrote a test file with 0644 rather than required 0600. r164 corrects the fixture without reducing production protections; a new exact-SHA Rust CI PASS is mandatory before claiming certification.
- r163 separate native Linux GUI Xvfb run #43906909522 PASS, but no cross-platform signing, UI E2E or release acceptance is implied.
- Keep draft/stacked branch; do not merge to main, tag RC or publish installers until the final unified Production Gate and remaining field acceptance.

One-line English commit summary: Harden native hypervisor credential loading against symlink races and oversized token files, and correct permission test fixture.


## r166 — GUI Rust server/agent monitor, atomically fenced agent upload and three-host HA field preflight (16 Nov 2026)

- Branch: `feature/r166-ha-gui-agents-acceptance`, based on exact-SHA tested r164 `adb14dd0`. New GUI page "Server e agenti" connects to a verified HTTPS monitor.read REST endpoint, reads a token from a bounded owner-only file (not persisted) and displays aggregate agent/replica/job/DB health. This is not a native agent job-management GUI, and no credentials are stored in preferences.
- Server extends the read-only authenticated REST with `GET /v1/agents` returning only counts (online/approved/revoked), not agent identities or profile secrets. Separate read-only API admin access remains scoped and protected.
- Agent-to-server ciphertext publication uses atomic, same-directory hard link with **no replace** instead of `exists()` followed by `rename()`; concurrency tests verify exactly one winner for a colliding backup ID. An uncommitted ciphertext is retained for reconciliation rather than silently declaring a successful receipt. Agent credential reads use the bounded secure native reader and new agent identity files use no-clobber persistence.
- New `scripts/ci/ha-three-host-field-r166.py` and manual self-hosted field workflow validate three distinct kernel boot IDs, machine identities, service state and consistent single-leader Patroni membership across independently connected SSH hosts; automatic safe fixture tests are separate. They are **read-only preflight only**, not an executed physical three-node failure test.
- REQUIRE exact-SHA Rust core/server/desktop focused CI, actual Linux Xvfb GUI runtime, real separate physical host Patroni+etcd failover/fencing/rejoin, agent multi-machine encrypted transfer/restore, signed installers/rollback, production/security CI before RC. Legacy GPFS native certification remains deferred; the NFS/SMB protocol subset is the only supported profile.
- Do not merge to main, tag RC or distribute unverified installers based on focused tests.

One-line English commit summary: Add native Rust server-agent monitoring, atomic no-clobber encrypted uploads and guarded three-host HA field preflight.


### r166 native signed-agent encrypted transfer E2E extension

- Added an ignored-only live PostgreSQL16 test `real_pg_agent_encrypted_upload_no_clobber_and_restore` to the existing disposable DB workflow: generates a real age recipient and ciphertext with the native age CLI; enrolls and approves an Ed25519 device/profile in PG; calls the actual streaming Rust upload handler with signed hash; attests one PostgreSQL receipt and byte-identical age decrypt; blocks duplicate backup ID overwrite and rejects a revoked device. The job installs `age` explicitly; no real account secrets.
- This tests an in-process handler with genuine PostgreSQL and cryptography, **NOT independent physical agent/server machines, WAN TLS proxy or recovery to a live AFS/VM source**. A passing CI remains scope-limited. Exact SHA CI evidence is needed.


## r168 — single-SHA software gate and private self-hosted three-physical-host lab orchestration (16 Nov 2026)

- New **single-SHA** software gate `.github/workflows/software-readiness-r168.yml` on dedicated branch `ci/r168-software-field-gates`: calls the existing Rust unit, real PG16 signed-age agent receipt/restore and native Linux Rust egui Xvfb workflows as **reusable** jobs; builds **one** OCI image for existing gateway and three-Kind-node Kubernetes PostgreSQL verify-full, two-server-replica recovery scripts. Final aggregation requires all four job families SUCCESS; any skipped/failed/cancelled job rejects closure.
- Existing workflows gain `workflow_call`; full-suite option on Rust-focused workflow reuses its existing jobs, without modifying the original push-path fast filters. Explicit separate concurrency groups avoid calls cancelling one another; on the CI gate branch, old feature-only push workflows are not redundantly triggered.
- Existing physical three-host HA workflow stays manual; redundant negative fixtures removed from self-hosted execution (already covered by hosted `r166-validation-fast`), runner must be non-root with trusted SSH host fingerprints, serializes lab runs. Added private-repo wrapper and setup guide rather than registering a sensitive lab runner to a public repo; self-hosted is **not installed/connected** here.
- Real three-physical-host failover/partition fencing and multi-host agent transport still open. Software gate results must be recorded from CI exact commit before any component can be promoted. No main merge, tag or distribution merely because workflow exists.

One-line English commit summary: Reuse single-SHA Rust, PostgreSQL agent, OCI Kubernetes and GUI gates while isolating physical HA on a private ephemeral runner.


## r170 — REST monitoring agent/PG integration and full native GUI page render sweep (16 Nov 2026)

- On top of r168 single-SHA software gate, the existing **real PostgreSQL16 signed-age agent upload test** now also calls the same read-only `/v1/status` and `/v1/agents` Rust Axum handlers used by the native GUI, validates schema and aggregate counts, rejects missing/wrong/revoked `monitor.read` token and verifies no secrets/agent profiles or identities are exposed. This extends the existing test fixture, **not a duplicate test job**. It remains an in-process HTTP handler test on genuine PG16, **not remote HTTPS TLS certification**.
- Native egui GUI monitor response parsing is now separately unit-tested for schema, fail-closed missing counters and actual multiline display, fixing literal escaped `\\n` text. In the **existing** Xvfb smoke job, a single GUI process visits all **ten** sidebar pages and About (three animation/render frames per page), checking visited page labels and successful exit. This is real Linux GUI render acceptance, still not screenshot-perfect UX or Windows/macOS installer acceptance.
- The existing focused Rust workflow executes full desktop **unit tests**, not only `cargo check`. Existing r168 single-SHA workflow now triggers on changed core/server/desktop/test scripts and still reuses existing PostgreSQL, egui and Kind jobs. Full gate PASS must be confirmed for the new exact SHA.
- The authoritative **33-plugin and 4-direction RC readiness matrix** is in `docs/RC_READINESS_R170_IT.md`; no untested plugin was promoted to production `Ready`. Field-only items (three independent physical machines, HA disruption, full remote agent TLS, vendor authentication, signed installers, root-resistant WORM) remain open. No release, tag or main merge.

One-line English commit summary: Exercise PostgreSQL-backed monitoring and every Rust GUI page with existing CI suites while retaining honest 33-plugin RC readiness gates.


## r173 — fix agent native packaging revision gates without disabling checks (16 Nov 2026)

- The full Production CI primary **security/compatibility gate** passed on exact commit `daec34bb7a951908b322359fbf156b9d5d64c50c` (workflow [#43930325464](https://github.com/desalvo/multi-backup/actions/runs/43930325464)), after fixing Ruff E401 and Bandit B310 without changing their thresholds.
- Its release matrix uncovered a deterministic obsolete **agent package version assertion**: `scripts/package-rust-agent-unix.sh` and Debian post-install CI demanded literal `r039`, but the compiled Rust agent's reported revision is `0.1.0-r057-native-preview`. Successful Cargo release compilation was being rejected with exit 1 before packaging. Replace both fixed markers with a checked native-preview semantic version plus a numeric revision. This does not change the agent's source version or claim production packaging certification.
- The r173 fix requires **exact SHA** rerun of the full packaging matrix and pass of every required packaging job. Until the new CI passes, packaging/RC readiness remains open. Physical 3-host Patroni failover and remote TLS agent field acceptance remain open.

One-line English commit summary: Fix stale hardcoded agent revision assertions so native DEB/RPM/PKG packaging validates current Rust preview versions.


## r174 — complete software RC1, keep macOS notarization optional ONLY for prerelease (16 Nov 2026)

- **Production CI is now fully green** after the r173 fix: [#43932195582](https://github.com/desalvo/multi-backup/actions/runs/43932195582), final run attempt #2, 32 successful required jobs, 3 intentionally skipped publication/legacy jobs, no failed/cancelled jobs; all **27 Rust-native GUI/agent artifact families** exist, including Darwin arm64/x86_64 DMG and agent PKG, Windows x64, Debian 12/13 amd64+arm64, Rocky/Alma EL8/9/10.
- Operator explicitly accepted **non-notarized macOS apps in RC only**, not stable. `docs/RELEASE_CANDIDATE_R174_IT.md` declares Gatekeeper limitations, SHA validation and scope. Stable signing policy is unchanged.
- New `scripts/ci/validate-rc-evidence.py` and negative fixture unit suite `tests/test_rc_evidence_r174.py` pin source commit r173 and CI run #43932195582, require all 32 mandatory jobs, require permitted 3 skip jobs, and check all 27 authentic Rust artifacts from the existing collector. No repeated source test or package compilation.
- `.github/workflows/rc-candidate-r174.yml` calls **existing distinct** live native Prometheus HTTPS, real SNMPv3 authPriv and real Patroni/etcd netns partition/fencing suites once on the RC policy commit, aggregates them with exact source evidence, collects previously built native Rust outputs and only then publishes immutable `rc-0.1.0-rc.1` **prerelease**. It cannot promote stable, main or legacy code.
- All 33 plugin stages remain unchanged: do not invent `Ready` for provider plans. Physical three-host network/DR, remote agent TLS field, root-resistant vault and stable signing still require external infrastructure evidence.

One-line English commit summary: Release gated Rust-native RC1 from proven one-SHA artifacts while qualifying monitoring and Patroni netns without requiring notarization in prerelease.


## r175 — recover Windows artifact directory layout without retesting qualified binaries (16 Nov 2026)

- RC1 qualification [#43945759433](https://github.com/desalvo/multi-backup/actions/runs/43945759433) passed **four independent jobs** on commit `f314bc3b5043e9ef70fe43c573d6ba84f360158d`: exact native r173 32-job/27-artifact provenance, real Rust Prometheus HTTPS, Net-SNMPv3 authPriv with native Rust producer, and real Patroni/etcd PostgreSQL16 netns network-partition failover/fencing. Its fifth job **correctly denied publishing** because native Windows EXEs from real GitHub artifacts live inside `installers/`, whereas the strict collector accepts only root-level native archives. No RC release was created by the failed job.
- Added `scripts/ci/normalize-rust-native-artifacts-r175.sh`: checks the *known, exact* two Windows native EXE names and expected artifact directories, rejects symlink/destination overwrite, copies bytes without modification and checks both content and SHA-256; `tests/test_rc_windows_normalize_r175.py` verifies positive, overwrite rejection and symlink rejection.
- r174 workflow is now manual-only and shares this normalization step. **New** `.github/workflows/rc-publish-r175.yml` reuses the exact four successful r174 jobs through GitHub-provided status at pinned SHA, revalidates **all 32 successful r173 production jobs and 27 native artifacts** without repeating them, and assembles/publicizes only a prerelease in distinct `rc-0.1.0-rc.1` tag namespace (not `v*`, avoiding a duplicate stable full CI). Stable release policy and production notarization requirement remain unchanged.
- RC is a **software prerelease scope**. Three independent physical hosts, remote multi-machine TLS for agents, root-resistant vault trust-domain separation and vendor plugin integrations remain outside the certified CI scope and must stay described explicitly as open.

One-line English commit summary: Normalize nested Windows installer artifacts byte-for-byte and publish only the already qualified native Rust RC without re-running monitored HA tests.


## r177 — RC1 PUBLISHED, exact evidence and remaining external qualification (16 Nov 2026)

- GitHub prerelease **published and API-verified** at https://github.com/desalvo/multi-backup/releases/tag/rc-0.1.0-rc.1 . It is an actual non-draft GitHub release with `prerelease=true` and `target_commitish=1f1a726a3ffed7b46a7498b99891bfb935570865`.
- Production source CI https://github.com/desalvo/multi-backup/actions/runs/43932195582 **PASS** (32 required successful build/security/platform jobs); additional functional RC run https://github.com/desalvo/multi-backup/actions/runs/43945759433 individually **PASS** for Prometheus HTTPS, SNMPv3 authPriv and real PostgreSQL16/Patroni/etcd NetNS partition/fencing. Its old publisher failed on Windows artifact path; after byte-identical nested/flat layout normalization and regression tests, the final RC publisher https://github.com/desalvo/multi-backup/actions/runs/43947524553 completed **SUCCESS** (2/2 jobs). No duplicated service/HA/production tests in publisher continuation.
- GitHub release API verified **31 uploaded, nonempty assets**: 12 RPM, 8 DEB, 2 macOS DMG, 2 macOS PKG, 2 Windows EXE, 1 Linux tar.gz, 1 Windows zip, `SHA256SUMS`, `release-manifest.json`, `README-RC-IT.md`. All 27 Rust-native artifact groups are included and all executable binaries are sourced from the one previously certified SHA.
- **RC-only** exception: macOS notarization and publisher signing omitted per operator request, tagged prerelease (not `v*` stable), stable Production Gate unchanged. `main` unchanged, PR #30 remains Draft for further field work.
- **Field qualification OPEN:** independent 3-physical-host HA failover, external machine-to-machine agent HTTPS field, WORM Linux root-resistant trust-domain security, full vendor authenticated plugin E2E, Windows/macOS stable-code-signing/notarization and updater rollback. Do not promote such components to physical-production `Ready` based on the software RC.

One-line English commit summary: Record published native Rust RC1 with 31 verified release assets and preserve clear physical/third-party qualification exclusions.


## r176 — RC-aware updater, native GUI runtime, queue safety and WORM confirmation

See `docs/RC2_READINESS_R176_IT.md`. Release RC1 is immutable and already published; all new functionality is pending CI on r176 SHA. One-line English commit summary: Add RC-aware native update and rollback groundwork, independent GUI runtime checks, PostgreSQL remote queue safety and WORM manifest readback.


## r177 — Native Windows hardware-neutral renderer qualification (16 Nov 2026)

- r176 core/GUI Rust all-target suites PASS #43951219206, live PostgreSQL lease/agent acceptance PASS #43951219113, real RustFS S3 WORM #43951219262 PASS, real MinIO Object Lock #43951357852 PASS.
- RC1 published macOS GUI window tests arm64 and Intel x86_64 PASS #43951219161; Windows RC1 OpenGL/Glow GUI window **FAIL code 1** on hosted Windows-2025 runner. Do not suppress or reclassify this outcome.
- New r177 **candidate** switches Windows Rust desktop to native WGPU (DirectX12 capable) while leaving Mac/Linux proven Glow; tests current WGPU build on real Windows-2025 runner, exercising all ten tabs and About, emitting stderr on actual window failure. The published RC1 Windows exe is unchanged; this backend fix must qualify a *new* RC to affect downloadable binaries.
- Until actual Windows WGPU window CI passes, Mac/Windows GUI cross-platform remains partial. Protected vault under compromised local root, remote distributed dispatcher and privileged system-wide auto-update/rollback remain outstanding; no false global Ready.
- One-line English commit summary: Add native DirectX/WGPU Windows renderer with real-window CI diagnostics while preserving verified macOS/Linux Glow backend.


## r178 — S3/Ceph RGW/RustFS B-In and Dropbox B-Out native Rust previews

Implemented the dedicated S3 version-pinned, independently SHA256-validated streamed input to encrypted age chunks and Dropbox new-object-only, encrypted output with Dropbox metadata content-hash readback. Real RustFS integration test extended for newer-version drift and age restore. A manual, explicitly owner-approved isolated Dropbox test-account workflow is prepared but NOT run automatically. Both registry stages are Preview, never global Ready; direct restore to cloud, multipart resume, physical Ceph field and verified Dropbox credentials remain open. See `docs/PLUGIN_S3_DROPBOX_R178_IT.md`.

One-line English commit summary: Add pinned S3 input and create-only Dropbox output backed by encryption, digest verification and scoped live-test gates.


## r179 — protocol-mounted encrypted backup output and restore source

See `docs/PROVIDER_PLUGIN_READINESS_R179_IT.md`. Added dedicated Rust exact-mounted NFS/SMB/WebDAV/CephFS/GlusterFS/Lustre/GPFS-CES/SSHFS encrypted create-only output and remote encrypted readback into a new local directory; instrumented existing NFS/Samba/GlusterFS live workflow. The remaining requested SAN, Oracle, Proxmox, cloud E2E requirements are **not** complete. No overall Ready or RC2 claim. One-line English commit summary: Add safe ciphertext-only mounted output with real network field tests and fail-closed restore.


## r180 — pinned SSH stream adapter

Native `ssh_input.rs` streams an exact remote read-only file over strict pinned OpenSSH host keys into encrypted chunk store. The supplied SHA256/length and SSH process success must pass before publish. Existing real OpenSSH CI expanded to test encrypted byte-identical restore and wrong-digest fail-closed. SCP/SFTP B-In batch and any direct SSH B-Out are still Planned; no cross-remote backups claimed. One-line English commit summary: Add strictly pinned SSH B-In streaming encryption, independent digest checks and real-sshd acceptance.


## r181 — RBD/PVE output planning, pinned SSH argument compatibility

RBD and PVE B-Out can now be selected in the planner but remain non-executable Stage::Planned, requiring RBD immutable snapshot + new unmapped image / PVE verified vzdump media and non-overwrite restore. Fixed OpenSSH UserKnownHostsFile=KEYFILE argument after real-sshd refusal. Await exact SHA live SSH tests; no fake PASS. One-line English commit summary: Declare secure RBD/PVE output prerequisites and fix pinned OpenSSH known-hosts option.


## r182 — Genuine Rook/CephFS 3-OSD field CI, Lustre/KVM native Rust roundtrip and Oracle Free verification

Created genuine CephFS Rook MDS/OSD/Kubernetes FUSE client E2E and genuine Lustre Rocky9 KVM Rust static native FULL/verify/restore + mounted-output E2E CI. Reuses proven Ceph and Lustre labs; no fake mounts or green PASS without actual CI. Oracle Free RMAN/PDB real CI previously PASS; now verifies wrong-age-key refusal and retriggers. OpenAFS **was field-certified** at #43747477666 with exact unchanged AFS Rust module and field script; preserve scope. See docs/PLUGIN_FIELD_READINESS_R182_IT.md. One-line English commit summary: Exercise CephFS and Lustre real lab encrypted backup and recovery, requalify Oracle Free, and recognize verified OpenAFS cell acceptance.


## r183 — Real WebDAV and SSHFS mounted B-Out acceptance

Existing authenticated TLS rclone WebDAV/davfs2 live workflow extended with a genuine second writable server/mount, create-only age remote B-Out, independently fetched HTTPS ciphertext, age restore, RO denial and overwrite checks. Existing OpenSSH/SSHFS live workflow extended with real SSHFS RW age B-Out/readback/restore, no-overwrite. No claim before exact-SHA CI. See docs/PLUGIN_FIELD_READINESS_R182_IT.md. One-line English commit summary: Qualify genuine WebDAV and SSHFS encrypted output against writable authenticated remote services.


## r187 — Scoped real Lustre and SSHFS PASS; WebDAV DAVFS2 writeback verification

Verified real QEMU Rocky9 Lustre Rust encrypted B-In/B-Out and bytewise create-only recovery (#43993244568 PASS), and authenticated SSHFS RW B-Out (#43992703261 PASS); Oracle Free PDB RMAN pieces (#43992293341 PASS), AFS genuine cell (#43747477666 PASS with identical adapter). WebDAV davfs2 could not use hardlink rename; native WebDAV B-Out now writes ciphertext-only through O_EXCL and its SHA256 marker LAST; CI verifies independently over HTTPS with bounded retries because FUSE writeback can be deferred. Do not call WebDAV independent durability PASS before the next CI completes. CephFS Rook 3-OSD field still running. See docs/PLUGIN_FIELD_READINESS_R182_IT.md.

One-line English commit summary: Add fail-closed DAVFS2 ciphertext publication and real HTTP verification after proven Lustre/SSHFS acceptance.


## r188 — Real Ceph RGW versioned S3 input acceptance prepared

Existing 3-MON/3-OSD Rook Ceph RGW S3 WORM live acceptance now includes dedicated S3 B-In from an explicitly pinned old version under a newer current version, independent SHA256, age chunks and bytewise restore; wrong hash refuses commit. Lab execution on the updated SHA is still pending; keep source role Preview. This extends the same lab, never starts a duplicate mock. See docs/PLUGIN_FIELD_READINESS_R182_IT.md.

One-line English commit summary: Extend genuine multi-OSD Ceph RGW lab with version-pinned S3 encrypted input and byte-verified recovery.


## r189 — Native HTTPS WebDAV ciphertext B-Out and R-In

Real davfs2 RW CI failed independent remote GET even after bounded 120s, demonstrating deferred FUSE writeback is not sufficient as verified B-Out. Native \`webdav_output.rs\` now uses strict HTTPS BasicAuth scoped config, age-encrypted local-only staging, conditional create-only PUT, exact encrypted remote GET SHA256/size verification and checksum-marker-last. Dedicated CLI also restores remote verified ciphertext to NEW local directory. Real HTTPS rclone server CI rerun required. See docs/PLUGIN_FIELD_READINESS_R182_IT.md. One-line English commit summary: Implement encrypted WebDAV native conditional PUT with independent HTTPS GET and safe create-only restore after FUSE writeback failure.


## r190 — Fix Ceph Tentacle actual-MDS status parser
CephFS first real cluster lab #43992291655 provisioned 3 real OSDs, MON quorum, 1 active MDS, PGs active+clean but CI falsely failed on JSON output shape (`mdsmap` list rather than dict). Fix readiness detection recursively across Ceph versions and rerun genuine Lustre/CephFS field with S3 Ceph RGW B-In. Preserve fail-closed on no active MDS; no synthetic skips. One-line English commit summary: Accept Ceph Tentacle list/dict MDS status while requiring an actual active CephFS daemon.


## r191 — WebDAV OS trust-store TLS (strict verification)

First native HTTPS WebDAV test [#43994967648](https://github.com/desalvo/multi-backup/actions/runs/43994967648) **FAILED CLOSED** at \`HEAD\` before any remote write. The native ureq 2.x \`tls\` feature trusts bundled Mozilla roots by default and does not see the disposable CA installed by \`update-ca-certificates\`. Enable the supported ureq \`native-certs\` feature, retaining TLS certificate validation and zero redirects. Transport failures now report ONLY the safe error kind, not URL credentials or token; no \`danger_accept_invalid_certs\` or insecure HTTP fallback. Retest the real TLS WebDAV provider on new SHA before any PASS. Independent PUT/GET and checksum-last remain mandatory.

One-line English commit summary: Honor system-trusted CA certificates for native WebDAV HTTPS without relaxing TLS verification.


## r192 — WebDAV native IPv4 lab preflight

The new direct HTTP/WebDAV adapter compiled successfully, but CI [#43995446149](https://github.com/desalvo/multi-backup/actions/runs/43995446149) still failed closed at HEAD with \`ureq::Transport::ConnectionFailed\` (before any writes). The disposable HTTPS server is explicitly bound to \`127.0.0.1\`, while the URL used \`localhost\` and may select IPv6 ::1; the server certificate includes IP SAN 127.0.0.1. The lab now targets the explicit HTTPS **IPv4 loopback** and logs the safe ureq transport reason. TLS remains validated with OS-installed CA, no insecure fallbacks. Await real HTTPS conditional PUT/GET CI PASS before promotion. The registered WebDAV mounted B-In remains separately proven on davfs2 RO.

One-line English commit summary: Pin real WebDAV TLS field host to IPv4 loopback while retaining certificate validation and safe diagnostics.

## r193 — CephFS CephX-v20 and WebDAV certificate chain corrective acceptance
- Genuine 3-MON / 3-OSD CephFS lab on run 43995191250 had an active MDS but **FAILED** on its Ubuntu 24.04 Ceph 19.2.3 client, incompatible with Ceph Tentacle 20.2.4 aes256k key material. Use a version-pinned Ceph 20.2.4 client image; retain strong keys and actual FUSE mounts; do not log keyring parsing errors or mark E2E PASS until green.
- Real WebDAV TLS native output on run 43995889270 **FAILED CLOSED** at HEAD without uploads. Replace CI's self-signed leaf used as a root certificate with a distinct disposable CA:TRUE issuer and CA:FALSE server TLS certificate with DNS/IP SAN and serverAuth EKU. Continue strict native root verification, independently download ciphertext and checksum; no insecure fallback.
- Tests must run on the exact new SHA and complete before RC2 promotion. No release/merge from this change alone.

One-line English commit summary: Fix real CephFS client CephX compatibility and WebDAV trust-chain fixtures without relaxing security.


## r194 — native Oracle RMAN-media adapter and Oracle Free CI
A dedicated Rust Oracle RMAN media provider now rejects non-.bkp and symlinked/empty inputs, encrypts a full verified set in age chunk storage and supports create-only restoration of the pieces. The existing **real Oracle Free RMAN PDB** workflow is updated to exercise the native Rust plugin in both directions, ensure a wrong age key fails, and finish with RMAN RESTORE VALIDATE using only recovered pieces. CI must pass on the exact branch SHA before counting as qualified. The adapter does not yet directly orchestrate RMAN backup, restore a live PDB, perform SCN/redo PITR or preserve advanced Oracle metadata. There is no broad RC2 promotion or physical HA certification by this change.

One-line English commit summary: Add fail-closed native Rust Oracle RMAN media backup and create-only restore with real Oracle Free acceptance.


## r195 — native Ceph RBD immutable snapshot provider (CI qualification)
Implemented a Rust rbd CLI adapter (not raw shell) for a separately approved snapshot with pinned numeric ID, size and SHA256. Uses age chunks, insists on verified source export, restores only into a NEW RBD image with explicit confirmation and exports the result remotely for independent byte verification; refuses overwrite. One actual 3-MON/3-OSD Rook CI cluster is reused to run CephFS and RBD; no false PASS until exact-SHA CI is green. Consistent snapshots for running VM disks, CephFS/RBD cross-service atomicity and host physical loss remain OPEN. One-line English commit summary: Add genuine pinned RBD snapshot encrypted backup and new-image restore to existing three-OSD field acceptance.


## r196 — concurrent CephFS .snap and ACL/xattr encrypted metadata path
New Rust fs_metadata_archive provider streams an ACL/xattr/owner/mtime capable PAX archive from an exact externally attested RO filesystem mount into age chunks without local plaintext staging. Restore uses verified archive into a private RW-mount staging area and Linux renameat2 RENAME_NOREPLACE; never replace existing paths. Genuine Rook/CephFS CI now creates a .snap subtree, mutates the live tree concurrently, mounts the immutable subtree via native ceph-fuse -r, captures ACL/xattrs through libarchive, and verifies restored file bytes, named UID ACL and user xattr. This is **pending exact-SHA CI**; physical-host resilience and coordinated CephFS+RBD/VM snapshots remain unqualified.

One-line English commit summary: Add real CephFS concurrent snapshot ACL/xattr-preserving native Rust PAX backups with create-only recovery tests.

## r196.4 — actual CephFS ACL/xattr lab failure and strict prerequisite correction
Run [#44000523851](https://github.com/desalvo/multi-backup/actions/runs/44000523851) failed immediately after the proven CephFS/RBD phases because the metadata tools were installed conditionally on MB_FSMETA_LAB inside the client container, but this variable existed only on the GitHub runner. The real metadata acceptance script's silent command -v guard then exited without diagnosis. The pinned client installs bsdtar, acl, attr unconditionally; now missing tools report an explicit error, and Rust rejects symlinks/special file entries before passing source trees to libarchive. No PASS until the new exact-SHA lab finishes fully and verifies ACL/xattr after restore.

One-line English commit summary: Install real CephFS metadata tools in the pod and fail closed on symlinked snapshot entries with clear CI diagnostics.

## r209 — anti-ransomware vault WORM, real DB/PITR and oVirt IMAGEIO Preview (2026-11-17)
- Native `worm_vault.rs` and CLI `vault-worm` only certify externally enforced S3 Object Lock COMPLIANCE ciphertext, versioned manifest-last, pinned receipt version escrow and age-verified create-only recovery. Separate local `immutable_vault` is **not** root-proof. Genuine RustFS external-service test [#44070336929](https://github.com/desalvo/multi-backup/actions/runs/44070336929) **PASS**, including deletion denial, attacker delete marker and pinned recovery. Neither physical independent host nor root/remote-service takeover was field tested.
- PostgreSQL 16 native Rust encrypted logical backup/create-only restore [#44072156248](https://github.com/desalvo/multi-backup/actions/runs/44072156248) **PASS**; genuine PostgreSQL WAL PITR plus MariaDB ROW-binlog PITR [#44072156266](https://github.com/desalvo/multi-backup/actions/runs/44072156266) **PASS**. MariaDB Galera 11.4 three-server HA/PITR [#44072156212](https://github.com/desalvo/multi-backup/actions/runs/44072156212) **PASS**; genuine Oracle MySQL 8.4 native InnoDB encrypted B-In/new restore with 150 row/BLOB comparison [#44072156604](https://github.com/desalvo/multi-backup/actions/runs/44072156604) **PASS**. Do not infer complete GTID/PITR or DDL snapshot consistency.
- Optional native Patroni `Profile.patroni_api` and `patroni_expected_members` enforce leader-lock /primary, trusted HTTPS same host, 3-member healthy cluster and pinned leader/timeline before-and-after the dump and restore. Exact real integrated hosted lab uses three independently running PG16 Patroni/etcd TLS processes and new DB age recovery, without any three-physical-host claim. Real integrated native Patroni database acceptance [#44073298429](https://github.com/desalvo/multi-backup/actions/runs/44073298429) **PASS**: 3 genuine PG16 Patroni/etcd TLS members, leader HTTP /primary (role master in Patroni3), verified encrypted age backup, negative replica gate, create-only new-db restore with SQL witness, leader crash/promotion and PostgreSQL sync safety. Real test does not prove three physical hosts or Patroni coordinated physical WAL PITR.
- New Rust `ovirt_imageio.rs` and CLI B-In for an independently pre-authorized oVirt READY VM backup and exact IMAGEIO DOWNLOAD ticket, SHA256+bytes before age commit; no remote writes, no native CT, no direct PVE-like VM restore, no OVF/multi-disk. Focused Rust [#44071509315](https://github.com/desalvo/multi-backup/actions/runs/44071509315) **PASS**; hosted-safe preflight [#44071743748](https://github.com/desalvo/multi-backup/actions/runs/44071743748) **PASS**, but real oVirt self-hosted job SKIPPED until a genuine VM backup fixture/approved runner exists.
- Exact per-provider qualification, limitations, real service and security boundaries are in `docs/PROVIDER_READINESS_R209_IT.md`. No release tag, merge or broad RC2 readiness from these draft paths. 33 total plugin catalog entries remain; other planned adapters are not retroactively implemented.

One-line English commit summary: Implement externally enforced WORM vault and real MySQL/MariaDB/PostgreSQL recovery gates, add strict Patroni leader-lock checks and guarded oVirt IMAGEIO source preview.


## r209.5 — Patroni integrated native acceptance green
On SHA `16b25052a507ee92535be2dc9919e43be040c249`, [CI #44073298429](https://github.com/desalvo/multi-backup/actions/runs/44073298429) **PASS**. Live Patroni 3.2.2 returned `role=master` with `GET /primary HTTP 200`; our adapter now accepts Patroni 3.x `master` OR newer `primary` only when the independent /cluster DCS leader, healthy full membership and timeline agree. Exact real run validated encrypted new-db recovery and fencing before and after a leader crash; all adjacent real database, Galera, WAL/PITR, Oracle, MySQL8.4 and Rust focused suites [#44073214298](https://github.com/desalvo/multi-backup/actions/runs/44073214298), [#44073214023](https://github.com/desalvo/multi-backup/actions/runs/44073214023), [#44073214010](https://github.com/desalvo/multi-backup/actions/runs/44073214010), [#44073213992](https://github.com/desalvo/multi-backup/actions/runs/44073213992), [#44073213941](https://github.com/desalvo/multi-backup/actions/runs/44073213941) **PASS**. Scope remains three real services on one hosted runner, not physical HA test or all-plugins RC gate.


## r209.6 — oVirt IMAGEIO format correction
Do not label an arbitrary imageio byte stream QCOW2. Strict `expected_format` ("raw" or "qcow2") mandatory; use exact extension in encrypted manifest. The field lab independently probes `qemu-img info` (and `qemu-img check` for QCOW2), compares byte SHA and denies wrong key/overwrite. Real oVirt Engine field acceptance remains unperformed absent protected fixture.

One-line English commit summary: Preserve explicit oVirt RAW versus QCOW2 IMAGEIO format through encrypted import and offline verification.


## r210 — Vault WORM role separation and oVirt backup-evidence hardening (2026-11-17)

- r209 inherited without merging to `main`. Development on `feature/r210-vault-credential-isolation-ovirt`. Protected release/RC status is unchanged.
- Native Rust WORM writer now requires only public age recipient and separately scoped `MB_WORM_WRITER_*` S3 credentials, NOT a private age recovery identity. `vault-worm backup --identity` is rejected.
- Native Rust WORM recovery requires separate `MB_WORM_RECOVERY_*` principal and private age identity. The signed S3 client rejects wrong-role operations, unscoped AWS credentials and the opposite principal in one process. Existing ambient `s3-vault` transport remains compatible.
- New attestation distinguishes remotely locked ciphertext receipt from **independently verified recoverability**. External IAM and same-host root-compromise guarantees are still explicitly false until field certification.
- New IAM example policies (separate writer/recovery, prefix scoping, explicit deny on delete/admin) with static CI policy validator and an Italian three-domain (A writer / B Vault / C recovery) real-fault and negative-authentication field qualification runbook in `docs/VAULT_HARDENING_R210_IT.md`.
- oVirt IMAGEIO pre-issued READ-ONLY backup checks now require actual Engine backup disk membership, snapshot image UUID, exact transfer-to-backup binding, exact disk-format mapping and refuse incomplete incremental checkpoint chains; no actual Engine field test or VM creation/boot/complete restoration.
- VERIFIED GitHub Actions: RustFS S3 WORM real provider [#44079837799](https://github.com/desalvo/multi-backup/actions/runs/44079837799) PASS; Rust core [#44079974782](https://github.com/desalvo/multi-backup/actions/runs/44079974782) PASS; oVirt Rust/hosted fail-closed [#44080039584](https://github.com/desalvo/multi-backup/actions/runs/44080039584) PASS (**real oVirt job not executed**); static IAM [#44080781351](https://github.com/desalvo/multi-backup/actions/runs/44080781351) PASS. Earlier superseded per-push workflow cancellations are not failures on latest tested code.
- NOT VERIFIED: provider-side IAM denial under two independently created non-admin credentials, end-to-end oVirt Engine+IMAGEIO genuine VM guest recovery, 3 distinct physical vault/HA hosts, full 33-provider readiness. Remote backup/restore, Oracle/PVE/PBS/VMware and other planned field roles remain explicitly incomplete where no authentic acceptance exists.

One-line English commit summary: Separate WORM writer and recovery authority without age private keys on backup hosts, validate scoped IAM policies, and harden oVirt disk and transfer provenance.


## r211 — integrated provider recovery + genuine split IAM field gate (2026-11-17)

- Integration branch `feature/r211-provider-field-certification` stacks on r210/r209/r194; **not merged to main, no release**.
- Reused and integrated native Rust iSCSI source snapshot, create-only loopback TGT new-LUN restore, PVE vzdump media, PBS image, PVE QEMU/LXC new VM/CT restore and PBS→PVE guest restore. Linux-only commands and pre-existing age store contracts; preview until real PVE/PBS hosts and guest boots. Protected provider runner and field handbook from r205 included. Rust native core [#44083776753](https://github.com/desalvo/multi-backup/actions/runs/44083776753) **PASS**.
- Real Linux TGT iSCSI network target/initiator B-In and new-LUN B-Out, independent SHA and no overwrite **PASS** [#44084216177](https://github.com/desalvo/multi-backup/actions/runs/44084216177). Earlier [#44083604870](https://github.com/desalvo/multi-backup/actions/runs/44083604870) failed on an intermediate integration commit before the CLI wiring was added; now superseded.
- Actual Oracle Free PDB/CDB physical RMAN RESTORE/RECOVER and SCN PITR age-roundtrip **PASS** [#44083604906](https://github.com/desalvo/multi-backup/actions/runs/44083604906) from r202 test script integrated into r211.
- **Real independent IAM principals**: pinned-source MinIO server + mc and two genuinely separate non-admin IAM users, writer create-only and recovery version-specific GET, negative AccessDenied direct S3 GET/DELETE/LIST/PUT/bucket admin, COMPLIANCE retention, exact-age verified NEW restore and wrong-key/overwrite deny **PASS** [#44083904597](https://github.com/desalvo/multi-backup/actions/runs/44083904597). Initial [#44082724618](https://github.com/desalvo/multi-backup/actions/runs/44082724618) rejected unsupported `s3:PutObjectAcl` in disposable MinIO policy; only the MinIO fixture was adjusted, production IAM example retains explicit deny. Not evidence of three independent physical root/host domains.
- Real RBD 3 OSD, CephFS .snap concurrency ACL/xattr and Lustre QEMU kernel/MDS/OST remain based on verified inherited source and referenced exact test runs: [RBD #44000026264](https://github.com/desalvo/multi-backup/actions/runs/44000026264), [CephFS #44040852185](https://github.com/desalvo/multi-backup/actions/runs/44040852185), [Lustre #43996885195](https://github.com/desalvo/multi-backup/actions/runs/43996885195). Missing physical fault and some metadata fidelity constraints remain.
- Reused protected bare-metal Redfish HA field tool and corrected callable software readiness workflow. Real PVE/PBS, oVirt Engine and VMware vCenter guest restore field tests remain **NOT EXECUTED**, therefore not READY. The hosted PVE/PBS safety [#44083604986](https://github.com/desalvo/multi-backup/actions/runs/44083604986) PASS proves only denial/syntax, not hypervisor VM/CT execution.
- Full per-area status, proof scope, external lab prerequisites and explicit noncertifications in `docs/PROVIDER_FIELD_CERTIFICATION_R211_IT.md`.

One-line English commit summary: Integrate genuine iSCSI new-LUN and Oracle PDB/CDB/PITR recovery, qualify separate MinIO WORM IAM principals, and wire protected PVE/PBS and physical HA field gates.

## r212 — native VMware vSphere offline full OVF encryption and create-only recovery (2026-11-17)

- Branch `feature/r212-vmware-native-provider-and-field-gates`, draft PR #49 on r211; no main merge/release.
- New `rust/src/vmware_ovf.rs` and three native commands: `vmware-ovf-backup` (real powered-off VM only), `vmware-ovf-package-backup` (pre-exported locally fingerprinted OVF+VMDK with **NO VM provenance**), `vmware-ovf-restore-new` (create-only VM import, remain powered-off). Source exact VMware MoRef, owner-only role-scoped VMware credentials, govc SHA256 executable pin, authenticated TLS CA, no ambient proxy/GOVC, strict temporary package member validation, streaming age encrypted chunks/restore, fresh VM name/datastore confirmation and no overwrite. **Offline only**, not full VADP/CBT, online snapshot or live incremental.
- Rust focused PASS on integrated package path: [#44092243993](https://github.com/desalvo/multi-backup/actions/runs/44092243993). Guarded genuine vCenter/ESXi field workflow hosted-safety PASS [#44091122559](https://github.com/desalvo/multi-backup/actions/runs/44091122559); its real self-hosted job **SKIPPED/NOT RUN** without provider VM and dedicated runner.
- Upstream official govmomi `vcsim` does not implement actual `ExportVm` NFC. Simulator CI tests a genuine tagged `govc` binary over verified TLS with a deterministic `qemu-img` streamOptimized VMDK/OVF package, age store and `govc import.ovf` NEW simulator VM; it cannot certify true export or vendor guest data. CI result must be checked for exact SHA before claiming simulator PASS.
- Status is VMware **Preview**, not globally Collaudato; verified field vCenter/ESXi, guest boot/data, VADP/CBT, runtime snapshot/failure modes and license/api permissions remain missing. Same honest flags apply to PVE/PBS, oVirt Engine, 3 real physical HA hosts and physical WORM root resilience; see `docs/PROVIDER_FIELD_CERTIFICATION_R211_IT.md`.
- Full operator instructions `docs/VMWARE_VSPHERE_NATIVE_R212_IT.md`. No fake VM boot certifications or unsupported CT claims.

One-line English commit summary: Add role-scoped VMware offline OVF encrypted backup and create-only VM restore, independently pinned package import, and protected official provider acceptance gates.

## r212 verifiche finali su GitHub Actions (17 novembre 2026)
- **PASS** <https://github.com/desalvo/multi-backup/actions/runs/44092243993> — Rust native focused compilation/unit/regression sull'adapter VMware e i plugin integrati.
- **PASS** <https://github.com/desalvo/multi-backup/actions/runs/44095177198> — official `govc/vcsim` v0.56.2, trusted TLS, generazione OVF e VMDK streamOptimized, fingerprint indipendente, backup age, importazione VM nuova in simulator e controlli negativi. Il simulator non supporta il reale `ExportVm` NFC; il suo manifest lease SHA-1 legacy è usato **esclusivamente nella fixture**. Il SHA256 indipendente del pacchetto e age rimangono obbligatori.
- **PASS** <https://github.com/desalvo/multi-backup/actions/runs/44095656045> — vero file VMDK `qemu-img` passato da OVF-package B-In a chunk encryption age, restore OVF/VMDK, confronto binario contro la fonte e conversione a RAW con confronto del disco originale; digest errato, chiave errata, overwrite e symlink rifiutati.
- **PASS hosted SAFETY ONLY** <https://github.com/desalvo/multi-backup/actions/runs/44091122559> — il test distruttivo vCenter rifiuta un runner ordinario. **SKIPPED** vera esecuzione ESXi/vCenter fino a un self-hosted runner autorizzato e una VM usa-e-getta predisposta.
- **Non collaudati / non implementati completamente**: VMware VADP/CBT, full/incremental live VM, snapshot coerenti con guest application, vero ESXi/vCenter export NFC e clone/new guest boot/integrity; analoghi field per PVE/PBS, oVirt, 3 host fisici, WAL+Patroni e Lustre MDT/OST coordinated restano aperti.
- La PR r212 è <https://github.com/desalvo/multi-backup/pull/49>, **DRAFT**; non viene promosso alcun plugin universale a READY sulla base di test simulati.

## r213 — nested oVirt and VMware disposable lab provisioning (2026-11-17)

- On cumulative feature branch `feature/r213-ovirt-vmware-laboratories` above r212, no merge to main, no release.
- New disposable read-only TLS oVirt Engine/IMAGEIO protocol fixture `scripts/ci/ovirt-https-imageio-fixture-r213.py` + native byte-exact encrypted client test `scripts/ci/ovirt-https-imageio-r213.sh`. Strict READY backup, disk membership, bound transfer ticket, independent SHA-256 length, native age ciphertext, new-path recovery; negative wrong-phase/disk/chain/direction/body and owner-only JSON. Hosted CI **PASS** [#44134574398](https://github.com/desalvo/multi-backup/actions/runs/44134574398). **Simulated protocol, NOT genuine oVirt Engine, multi-disk, new VM or boot.**
- Isolated create-only KVM nested lab provisioner `scripts/labs/provision-hypervisor-r213.py` with safe plan and guarded actual provision. Prebuilt oVirt EL9 Engine VM (8GiB) and EL9 host VM (16GiB) from operator-supplied SHA256-pinned qcow2; optionally nested ESXi VM (16GiB) from legally obtained ISO, NEVER bundles licenses/media. Requires pre-existing non-forwarding isolated libvirt network, 0600 cloud-init, root-owned physical sentinel and dedicated self-hosted nonroot runner, GitHub protected environment plus typed approval. Tests refuse existing VM/disks. No automatic Engine install, ESXi/VCSA install, backup VM restore, running guest modification or cleanup.
- Hosted plan + negative unsafe-provision checks **PASS** [#44135600536](https://github.com/desalvo/multi-backup/actions/runs/44135600536); actual provisioning job **SKIPPED**, no target KVM host connected.
- VMware govc simulator and VMDK-age integrity inherited **PASS** [#44095177198](https://github.com/desalvo/multi-backup/actions/runs/44095177198), [#44095656045](https://github.com/desalvo/multi-backup/actions/runs/44095656045). Free Broadcom ESXi U3e is insufficient for VADP/CBT; require licensed vSphere API on genuine host for provider certification.
- Read full deployment/operator and gating instructions `docs/OVIRT_VMWARE_LABS_R213_IT.md`. Neither oVirt nor VMware is universally READY; actual API versions, VM multi-disk content, VM restore and boot remain unqualified, as do three physically independent HA nodes.

One-line English commit summary: Prepare isolated oVirt and VMware nested KVM laboratories with verified TLS IMAGEIO protocol tests and protected create-only provisioning gates.

## r214 — scoped POSIX and PostgreSQL16 Ready + exact-SHA RC preflight (2026-11-17)

- Branch feature/r214-ready-posix-rc-gate is stacked on r213, NOT merged to main and NOT published as release/tag.
- Native Rust catalog: 33 plugin IDs, exactly **2 narrowly scoped READY**: POSIX quiesced ordinary regular-file CONTENT-only age backup/restore into new directory (all four roles), PostgreSQL16 single-database FULL logical age backup with create-only restore (input and dedicated restore-output roles ONLY). None of the other 31 provider IDs is Ready.
- Machine-readable ready_scope guarantees POSIX excludes ACL/xattr, uid/gid, modes, timestamps, hardlinks/symlinks/empty dirs and live consistency; PostgreSQL excludes global roles/ACL, physical PITR/Patroni DCS orchestration and HA. Separate database logical restore is dedicated CLI, NOT a generic filesystem plugin.
- Generic executable flag now requires two actual Ready roles AND compiled allowlisted POSIX/posix dispatcher; dedicated provider previews cannot acquire generic write rights from stage alone.
- POSIX encrypted roundtrip unit/integration includes wrong age key, overwrites, symlinks, fake NFS and parity repair. Real PostgreSQL16/MariaDB11 encrypted restore workflow reused from database-live-integration.yml via workflow_call on exact SHA.
- New rc-preflight-r214.yml fans out full Rust/server/PG agents/GUI/Kubernetes OCI acceptance, actual POSIX age + SQL container suites, Python RC false-READY tests, and only if all positive creates source-matched Linux CLI/agent pre-RC artifact with SHA256SUMS and machine-readable limitations. Never publishes a GitHub Release, stable or tag. Older r174/r175 RC publisher is pinned to old source commit and must NOT be reused.
- Actual first CI found a test type ambiguity (fixed at 1d1f1fa) and Python RC policy stage-values shadowing (fixed at c86cb817). Follow only the latest exact-SHA Actions run, not superseded failures/cancellations.
- Operator instructions: docs/RC_READINESS_R214_IT.md. Real full VMware ESXi/VADP, oVirt VM, PVE/PBS and three physical host HA still not accepted and MUST remain Preview.
- No release, main merge or artifact promotion until all mandatory gates pass.

One-line English commit summary: Qualify scoped POSIX data and PostgreSQL16 logical recovery as Ready and enforce one-source RC preflight across Rust, DB, GUI and Kubernetes.

## r215 — expand nine narrowly scoped Ready paths, exact-SHA real-provider RC gate (2026-11-18)

- Branch feature/r215-scoped-provider-ready-and-rc, stacked above **r214 full CI PASS** run 44187545286 and r213 VMware/oVirt. Draft PR #52; no main merge, tag or official release.
- 33 catalog plugins. Exactly 9 intended READY only in explicitly declared roles: posix (regular file bytes), s3 (MinIO pinned one versioned object B-In), cephfs (snapshot-attested mounted regular file content B-In + new-directory restore), rbd (pinned full snapshot -> separate NEW RBD image readback), iscsi (kernel RO pinned LUN -> new local loopback TGT LUN), mysql (single MariaDB11.4/MySQL8.4 database full InnoDB logical create-only recovery), postgresql (PG16 single DB logical), oracle (ONLY pre-created RMAN media pieces age/new directory; not auto DB restore), anti-ransomware-vault (MinIO genuine COMPLIANCE ciphertext/manifest versioning, distinct writer/recovery principals, no root-immune claim).
- Each READY has a public ready_scope with unsupported capability exclusions. 24 other provider IDs remain Preview/Planned/Unsupported. This is NOT complete vendor certification. Native GUI displays the scope.
- Generic plugin execution stays exclusively compiled POSIX↔POSIX, preventing database/RBD/iSCSI/S3/vault READY role combinations from becoming unsafe arbitrary copy/restore workflows.
- New scripts/ci/rc-preflight-r215.py validates exact 9 role matrices/33 catalog IDs and same GitHub source SHA/run ID; six field-lab outcomes are mandatory and non-skippable: MySQL8.4, 3OSD CephFS+RBD, kernel TGT iSCSI, Oracle Free RMAN PDB/CDB/PITR, two-principal S3 MinIO WORM.
- New reusable workflows: scoped-ready-r215.yml (native compiled unit and age test), plus workflow_call on original real-provider workflows for the six field labs (no duplicate scripts). New rc-preflight-r215.yml inherits r214 full software test, SQL live, security audits and adds all six authentic field gates. If every job SUCCESS, builds ONLY same-SHA Linux CLI/agent *CI pre-RC artifact* and machine-readable attested boundaries. No actual publication or Mac/Win binaries.
- CI first identified outdated Oracle parser expectations in old plugin unit tests (fixed in b779246... and 07c2d3a...) and Oracle/SQL reusable job concurrency collision (fixed in ef0461... / 6a94dd...), neither was ignored.
- Most recent gate for branch source 07c2d3af137fd4f56bfd71a056c2aa16e84455ed: https://github.com/desalvo/multi-backup/actions/runs/44201723457. Use real run conclusion; when appended it was RUNNING, not yet certified.
- Remaining provider blockers: genuine VMware vCenter/ESXi VADP+CBT and VM boot; oVirt Engine VM full recovery boot, PVE/PBS VM+CT restore; 3 separate physical HA hosts/fencing; remote SAN multipath/CHAP; GTID/PITR full orchestration, Oracle RAC/ASM/TDE; full filesystem metadata/ACL on generic exports; multi-vendor S3 Object Lock and root/physical ransomware protections.
- Remaining official cross-platform RC blockers: Mac Silicon+Intel native installer same SHA and verified GUI, Windows installer and actual Windows launch, complete Debian/RPM package installation, signed/provenance/checksums and distribution channels. r174/r175 publisher pinned to old SHA must NOT be invoked as r215.
- Handoff source of truth: docs/RC_READINESS_R215_IT.md, .github/workflows/rc-preflight-r215.yml, docs/HANDOFF.md and docs/DEVELOPMENT_STATUS.md.

One-line English commit summary: Expand qualified provider READY scopes to nine with five authentic same-SHA field labs and fail-closed pre-RC gates.

- Sixth independent real same-SHA lab added: official MinIO version-pinned single S3 object B-In, independently supplied SHA256, age encrypted store and restore, wrong SHA/version denied. The separate MinIO two-principal IAM WORM lab does not substitute for this test. Workflow run #44202462665 is the exact code SHA 76b34f781b12072ee7682ca4ba442613a55fef33; do not mark success before all six vendor labs complete.

## r216 — 13 scoped READY candidates, 9 vendor labs, true four-platform installable RC0 preview (2026-11-18)

- Branch feature/r216-installable-rc-and-provider-field based on r215; Draft PR #53 https://github.com/desalvo/multi-backup/pull/53 . NO main merge, stable tag, GitHub Release or signed official RC.
- **CERTIFIED BASELINE**: r215 exact-source full CI 18/18 PASS https://github.com/desalvo/multi-backup/actions/runs/44202991407, nine scoped Ready IDs and Linux CLI+agent CI artifact.
- Native Rust catalog/GUI expanded four new scoped Ready CANDIDATES: ssh (one hash/length-pinned known_hosts remote file, B-In ONLY); sshfs (exact authenticated FUSE mount quiesced regular bytes; new remote dir + encrypted ciphertext B-Out); webdav (actual TLS Basic Auth davfs2 RO snapshot-attested bytes, conditional ciphertext HTTPS PUT+independent GET+NEW local restore, not generic plaintext output); lustre (real Rocky9 KVM MDT+OST full ordinary-file byte content, new restore and ciphertext B-Out, not full coherent live snapshot or metadata). Catalog total 13 scoped Ready out of 33, remaining 20 not Ready; generic dispatcher remains only POSIX->POSIX.
- Current run #44210280386 https://github.com/desalvo/multi-backup/actions/runs/44210280386, exact tested source SHA c3a930dc530ea6116238694952242c956506a16b. At last query PASS: Python security/Ruff/Bandit/pip-audit, native 13 Ready Rust contract, genuine OpenSSH, SSHFS FUSE, TLS WebDAV, real MySQL 8.4, PG16/MariaDB11.4, Linux TGT iSCSI, independent MinIO WORM IAM + S3 vault, encrypted chunk/core, signed software agents/PG, genuine 3-node OCI Kubernetes, plus actual native **Ubuntu24 amd64 DEB install/GUI Xvfb/age authenticated recovery/overwrite denial/uninstall**. Native Ubuntu installer artifact #14384928896 (GitHub artifact name rc216-ubuntu24-amd64-native-deb) is available on run.
- Exact-source remaining when recorded: macOS arm64+x86_64 native Rust Preview.app copied from ad-hoc-signed DMGs with genuine GUI smoke; Windows2025 x64 real Rust Inno installer installed and GUI smoke; Oracle Free physical RMAN PDB/CDB/PITR; KVM Lustre guest; Rook 3 OSD CephFS/RBD; Linux desktop unit/Xvfb. Do NOT promote full r216 RC unless the final Actions conclusion is success. Inspect latest run and avoid treating superseded cancelled runs as certification.
- .github/workflows/rc-preflight-r216.yml fan-in gates all 9 genuine current-SHA field labs, full Rust+server/agent/GUI/Kubernetes software acceptance, security checks, plus .github/workflows/native-installers-r216.yml on Ubuntu24, macOS Apple+Intel, Windows. On all-green only: 4 platform artifacts, checksum/provenance verification by scripts/ci/verify-platform-artifacts-r216.py, exact-source gate by scripts/ci/rc-preflight-r216.py, and combined Actions RC-preview tarball. No tag/release. Doc docs/RC_READINESS_R216_IT.md and tests/test_rc_preflight_r216.py / tests/test_platform_artifacts_r216.py.
- **Still NOT READY as a whole infrastructure**: genuine VMware ESXi/vCenter VADP/CBT and guest boot, full oVirt/PVE/PBS VM/CT recovery, three distinct physical hosts HA/fencing, authentic remote SAN CHAP/multipath, complete POSIX ACL/xattr file metadata, Oracle RAC/ASM/TDE, MySQL GTID PITR, provider/host/root physical ransomware immunity, signed Apple Developer ID notarization, Windows Authenticode, Rocky/Alma10 RPM Debian12/13 signed distro matrices and safe auto-update/rollback. Do not mislabel an ad-hoc-signed or unsigned installer as stable/trusted.
- Earlier c3 build fixed legacy Rust test asserting Lustre=Preview, adjusted to bounded Lustre Ready and kept GPFS/AFS Preview. The first r216 run #44209906643 failed this outdated test and was superseded; #44210280386 is the correct source run.
- Critical remaining known bug in r213 physical nested lab: root-owned 0600 sentinel required while non-root runner must read it. An operator-owned protected-runner root-owned 0644 public approval marker + protected environment is a possible fix; NOT yet implemented or field-qualified. Keep the physical lab flagged BLOCKED.

One-line English commit summary: Qualify four narrow SSH SSHFS WebDAV Lustre operations and gate installable Rust RC preview on genuine labs and OS installers.

### r216 exact SHA patch and resuming native installation field proof (2026-11-18)

- Full run #44210280386 on c3a930dc530ea6116238694952242c956506a16b proved genuine Ubuntu24 AMD64 DEB install, macOS arm64 ad-hoc DMG GUI app copy, real Oracle Free PDB/CDB/SCN PITR, CephFS/RBD, HTTPS WebDAV, SSH/SSHFS, Rust 13 Ready policy and server Kubernetes software; macOS Intel, Windows and Lustre were not concluded when revised source superseded this run. Do NOT call cancelled final run fully green.
- Identified deterministically that the Ubuntu installer generator produces SHA256SUMS recorded as packages/filename.deb before artifact upload flattens the path. Hardened scripts/ci/verify-platform-artifacts-r216.py allows only that precise packages/ prefix in the Ubuntu record, still excludes all arbitrary paths/traversal and independently hashes every installer. The test fixture now matches real output.
- Corrected historical native install metadata: macOS Rust CFBundleVersion 216 (was 38), Windows Rust Inno AppVersion 0.1.0-r216-rc0 and VersionInfoVersion 0.1.0.216 (was r038).
- Correct current source full test: GitHub Actions #44211992378 at source SHA 059ebcd3906f77c435748282ae86a2883ab3d3f5. Status at this handoff still QUEUED/RUNNING; do not predeclare success. Last fully green baseline r215 #44202991407.
- No main merge, stable tag, release, Apple Developer ID notarization or Windows Authenticode. Real VM/hypervisor/three physical host HA remain outside certified scope.

One-line English commit summary: Normalize Ubuntu SHA checksum path and version native Mac and Windows RC0 installers with exact-source evidence.

## 2026-11-18 — r217 Ceph CRUSH fail-closed repair and RC resumption

- Exact source branch: `feature/r217-win-warp-installable-rc`; open draft PR #54, based on r216; do not merge to main/tag/stable without full gate.
- CI #44235174489: 30/32 jobs green, Ceph 3 MON / 3 OSD Rook field job failed, and the final RC artifact fan-in failed closed. All four actual native installation jobs and remaining software/provider field jobs passed on that prior SHA.
- Evidence: Rook Ceph OSD placement corrected, then startup of a replacement OSD reverted the CRUSH host. Final Ceph status: 3 MON quorum, 3 OSD UP+IN, but CRUSH only two populated hosts, 89 PGs active+clean+remapped. Properly NOT READY.
- Implemented patch in `scripts/ci/ceph-rgw-kind-cluster.sh`: bounded guarded CRUSH corrections with independent OSD/pod proof, kind-only context guard; final assertion still requires three actual hosts and zero remapped PGs.
- Implemented `scripts/ci/ceph-osd-crush-align.py` validation of actual OSD container ready/running; added negative tests rejecting unready/restarting/missing status. Added these code paths to full r217 workflow path filter.
- Next step: wait for latest exact-SHA r217 full CI, inspect Ceph and final artifact jobs. No claims of r217 readiness/RC publication until complete. Still open: signed/notarized native installers, true physical 3-host HA, hypervisor VM boot restores and vendor-specific provider gaps.
- Commit one-line summary: Repair real Ceph OSD CRUSH convergence with bounded fail-closed retries and exact-source r217 RC validation.

## 2026-11-18 — r218 universal cloud mount and server explorer; iCloud B-In/B-Out; mobile apps

- Fully green r217 exact-source CI #44246558178, SHA b085abc81f986e053fd0655e0fb24656a47665aa. All mandatory native installer, CephFS/RBD, Oracle/MySQL/PostgreSQL, S3 WORM, iSCSI, Lustre, NFS/SMB/Gluster, SSH/WebDAV and final installable unsigned CI RC0 job succeeded. No signed public stable release/physical HA certification.
- r218 branch feature/r218-mobile-clients adds unsigned native SwiftUI+WKWebView iPhone/iPad and Android Java/WebView server remotes, responsive section navigation. iOS/iPadOS device+Simulator actual build succeeded #44250859335; Android initial setup failed due missing Android cmdline SDK, switched to maintained setup-android@v4 with explicit SDK package list; verify next run before claiming APK.
- iCloud Drive new Rust B-In single pinned SHA256 file streamed directly into age ciphertext; B-Out verifies local age archive and uploads to random remote name with independent SHA256 readback. Requires external authenticated rclone iclouddrive 2FA config, no private Apple credentials in process args, no iCloud Photos. Independent iCloud Rust+age integration with synthetic rclone passed #44250859598. Apple live credentials/2FA/remote tests NOT performed; iCloud B-In/B-Out = Preview, not Ready.
- Generic cloud_drive Rust module supports validated rclone configurations for Dropbox, Google Drive, iCloud Drive, OneDrive, ownCloud, Nextcloud and Box. Provides foreground FUSE/WinFsp mount default read-only, directory listing, bounded plain download, create-random-name upload, exact-object SHA256-gated delete. CLI commands: cloud-list/download/upload/delete/mount.
- Rust server authenticated cloud_api requires provider and config registered by operator; remote credentials NEVER go to browser. Read allowed for authorized browser users. Upload/delete disabled default; require hardened HTTPS, admin, CSRF, offline recovery token and separate env switches. Delete never recursive, not atomic against concurrent edits, preview only. Responsive web has Cloud Drive browser, download/upload/delete controls.
- Existing /api/backups and /api/export already implement verified local encrypted manifest browsing/selected local restore. Cloud drive browsing/download/mount is NOT yet same as cloud encrypted backup internal browsing. End-to-end cloud archive-to-store/manifest-selection-to-restore remains open and mandatory for full Ready.
- CI r218 source patches: added plugin changes forced legacy counts 32/25 to 33/26, fixed live_pg_acceptance AppConfig test fixtures with new cloud fields, Android SDK setup action upgraded. Rust cloud core and fake rclone E2E passed in initial run #44250859538, server test compile failed on missing AppConfig fields and was corrected. Check new exact-SHA run before Ready; do not merge unvalidated r218.
- Updated source-driven bilingual r218 brochures, readmes, platform matrix, mobile and cloud guides. The old tracked PDF brochures belong to previous edition; use independent PDF artifact from same r218 SHA, not old files.
- Separate local sample-data server demo (Python standard-library) with real browse/upload/delete/download/selective restore API simulation; tests 3/3 PASS. It is NOT the production Rust server or a hosted Internet website; never expose it with real secrets.
- Preserve EUPL-1.2, exact-source CI, independent mobile/cloud release scope, final approval for stable signing/physical HA tests. One-line commit: Add fail-closed multicloud POSIX mounts and authorized browser operations while retaining exact-source r217 RC success.


### r218 — aggiornamento corrente 18 novembre 2026: UI Rust, cloud recovery, compression
- Nuovo motore di ispezione bundle ZIP64 cloud: scarica ciphertext con limiti, autentica indice age, verifica i volumi SHA-256 e il chunk store, permette restore selettivo SOLO in nuova directory locale. API server indipendentemente protette e opt-in; lab rclone simulato, non certificazione account reali.
- Compressori nuovi per chunk store: zstd di default, xz/LZMA2 livello 6, gzip, none, configurabili alla creazione da CLI o GUI Rust. Vecchi storage senza campo codec = zstd. Test round-trip e negative decompress in CI.
- Nuove pubblicazioni IT/EN: raccolta screenshot desktop reali egui da Xvfb, frontend server HTML/CSS/JS attuale con fixture sintetica marcata, mobile responsive; generate manuali e brochure PDF solo dopo verifiche reali; vecchie schermate Tk restano storiche.
- r218 permane preview in PR #55 draft; r217 RC0 green indipendente; firme, provider reali, restore cloud-to-cloud e HA a tre host fisici restano aperti. Leggere le evidenze della CI sullo SHA esatto prima di dichiarare READY.


### r218 — publication closure 18 November 2026 (current Rust UI PDFs)
- **CI GREEN:** [run #44295235864](https://github.com/desalvo/multi-backup/actions/runs/44295235864), source `1ea5c44b4c6c447c3c36ad7ea4de2421fe993042`. All stages succeeded: Ubuntu native deps/compilation/self-test, seven real Rust egui desktop captures, four actual current web/mobile-view captures with labelled synthetic API fixture, bilingual manuals and brochures, image/text/page acceptance, SHA256SUMS, artifact upload, and Git push of PDF/PNG files.
- **Published commit:** `10ace3d15cfb3136ad3cf5a4a5738a477de77979`. The published PDFs are `docs/manuals/Multi-Backup-Manuale-Utente-IT.pdf`, `Multi-Backup-User-Manual-EN.pdf` (9 pages each), and `docs/brochures/Multi-Backup-Brochure-IT.pdf`, `Multi-Backup-Brochure-EN.pdf` (5 pages each). Original screenshot set in `docs/screenshots-current/` with `SOURCE_SHA`.
- **Visual QA:** render-reviewed A4 brochure, removed almost-blank orphan page and heading widow; 5-page IT brochure verified from final artifact. All four PDF SHA-256 checks pass. The full artifact is reproducible and kept by CI for 30 days. Legacy Python/Tk screenshots must not be used for current UI.
- **r218 code:** ZIP64 remote age-authenticated inspect/selective local restore, bounded SHA256 volume verification; per-store zstd/xz-LZMA2/gzip/none fixed compressor, legacy zstd fallback; server/CLI/desktop UI tests. Prior synthetic rclone+real age/xz lab passed [run #44256037007](https://github.com/desalvo/multi-backup/actions/runs/44256037007).
- **Not certified:** physical multi-site/three-host HA, external real cloud account remote fencing/OAuth, mobile physical device sign/install, stable package signing and notarization. PR #55 remains draft; r217 RC0 remains independently green.


### r218 — unified exact-source gate (18 November 2026)
- New `.github/workflows/rc-preflight-r218.yml` aggregates r218 exact-SHA bounded READY, rust/PG/agent/K8s software, cloud age/xz ZIP64 and four native installers; denies skipped/failed and never publishes stable. First run #44297591424 exposed test-environment dependency `defusedxml` and old r217 catalog count 33; corrected on `c8e05cdf` by new 34-item scoped-ready-r218 workflow, pip dependency and real-AGE all-codec smoke. Corrected run #44298666402; verify actual conclusion before qualifying.
- Cloud after-transfer ciphertext index revalidation + simulated concurrent catalog-swap failure on `f2cc3f08` passed #44296979122; all four codec real-age CLI smoke passed cloud CI #44298666614. Remote atomic provider fencing remains unsupported.
- Authoritative limitation/status and next commands: [`docs/RC_READINESS_R218_IT.md`](RC_READINESS_R218_IT.md). r218 remains draft PR #55; 16 tightly bounded READY scopes of 34 catalog records, never product-wide certification.


### 2026-12-02 — approved photographic covers and main preview documentation
- The owner approved photographic AI-generated covers for Multi Backup brochure and manual. License review: https://openai.com/policies/eu-terms-of-use/ (Europe, 16 Jan 2026) assigns outputs to the user as between user and OpenAI, subject to law; no third-party stock image license purchased/needed, but exclusivity and non-infringement are not guaranteed. Photographic persons and laptop UI on the cover are synthetic, NOT real screenshots.
- Four actual cover-first PDFs were generated and visually reviewed locally on 2 Dec 2026: IT/EN manuals 10 pages each, IT/EN brochures 6 pages each, with exact previous current-Rust technical pages preserved. Bundle `Multi-Backup-r218-Documentazione-Fotografica-IT-EN.zip` contains four photo PDFs, provenance, SHA-256; user can download it in the chat.
- GitHub `main` doc-only commit `b7475256` now publishes the VERIFIED earlier Rust technical PDFs in `docs/previews/r218/` (9/9/5/5 pages), rights note, README and `scripts/ci/apply-photo-covers-r218.py` without merging draft code or replacing stable docs.
- **Outstanding publication step:** binary photo PDF ZIP is attached in ChatGPT, not yet available in GitHub as binary input. The GitHub connector can manage text and refer to existing Git blob SHAs but cannot ingest arbitrary local binary in this session. Thus main's preview PDFs remain clearly labeled TECHNICAL BASELINE, not the new approved photographic edition. Once photo bundle is placed in an accessible repo/workflow artifact, run the supplied apply-photo-covers script and commit the regenerated 4 photo PDFs to `docs/previews/r218/` after validation.
- Do NOT claim photographic PDFs are on main before their Git blob SHAs are verified. No stable software release, main code merge, or PR #55 promotion was performed.


## r219 development: endpoint limits, tape and mail previews (2026-12-02)
- Add 36 catalog entries (34 B-In, 27 B-Out), retain 16 bounded READY providers. New dedicated commands are Preview only; generic dispatcher unchanged.
- Reuse ExecutionLimits for pinned SSH and mail export streams; tape has single-transfer cap. Existing server/agent host thresholds and AFS caps retained. Universal per-provider enforcement, per-endpoint parallelism, API/IOPS quotas, GUI settings and distributed limits remain incomplete; do not claim enforcement for adapters not wired.
- Tape requires an externally managed exact Linux fuse.ltfs mount, preprovisioned .multi-backup-volume-id marker, independent exclusive cartridge ownership and matching confirmation; writes verified age archive create-only, sync, independent readback and receipt last. Retrieve ciphertext to fresh local archive and verify age. No raw device or library robot actions, spanning, durable unload/reload or hardware acceptance yet.
- Mail profile accepts Dovecot/Cyrus administrator-generated immutable server-side export, exact digest/size through pinned SSH to encrypted chunks. No automatic native dump, agent job dispatch or native mailbox restore yet; no live mail lab certification.
- Main photographic PDFs published by commit 2a3f6b9 (Actions 46868708926). Previous r218 exact-source gate 44298666402 all 17 jobs successful; new source requires new CI. Do not merge draft or tag stable.


### Follow-up: job-wide payload bandwidth for mounted and local data
- Generic POSIX/NFS/SMB/SSHFS/GPFS/WebDAV/CephFS/GlusterFS/Lustre B-In now accepts `--input-max-transfer-bps`; one monotonic budget is shared across all ordinary-file reads in the job. Generic supported R-Out targets accept `--output-max-transfer-bps` for restored plaintext writes, with a single shared budget across files. Old APIs retain defaults and existing admission/lease gates. These are payload I/O caps, not OS/remote metadata/verification, parity, ciphertext write or aggregate cross-job quotas. Dedicated database and AFS commands already support `--max-transfer-bps`. Parallel job admission remains existing server/agent policy; per-endpoint cross-job semaphores are not implemented. Mail account namespace uses SHA256 of mailbox ID to accommodate `@` safely and avoid exposing names in the namespace. New tests require current-SHA CI.


## Mandatory photographic documentation refresh (2026-12-02)
- Main canonical PDFs promoted from verified r218 photographic blobs by commit 52a5bbb. Preserve approved cover bundle in docs/assets/approved-photographic-covers.zip; never reuse old technical pages when software changes.
- r219 bilingual source documents now cover 36 plugins, bandwidth policies, LTFS tape preview and pre-generated Dovecot/Cyrus SSH export preview. The docs CI captures current Rust UI, merges one approved cover into each regenerated document, validates and publishes default PDF paths on branch and main only, without merging code. Check exact-source workflow and docs/PUBLICATION_STATUS.md before claiming updated binaries are published. Future features require updating both generators and publication policy.

## r219 — RC gate and mail transport acceptance (2026-12-02)

- Default photographic IT/EN manuals and brochures were promoted to canonical paths on branch and main; publication source `34dde732e28c1688512fc342a9162c2efbf350d7`, [successful documentation run 46871379933](https://github.com/desalvo/multi-backup/actions/runs/46871379933). Development preview, not stable; no code merge into main.
- `eaf132d2388dea9eb7953385067c94db134e7b51` restores the ten genuine provider field groups, real PostgreSQL/MariaDB roundtrip, mandatory Ruff/Bandit/pip-audit, and independent same-SHA native installer manifest checks to the integrated unsigned RC gate. No stable publication or release mutation. The initial gate run was cancelled, not passed.
- `ea516f2111edce2f57f137a4e4b077b7febe6189` extends the existing real OpenSSH fixture lab with both Dovecot/Cyrus mail profiles, SHA256 mailbox namespaces, encrypted export recovery, and negative cases (unattested export, wrong digest/length/host key, invalid bandwidth cap). Failed inputs must not publish a manifest. This is a genuine SSH transport test against synthetic pre-exported bytes, not a live Dovecot/Cyrus server or native mail restore.
- Exact-source [integrated RC gate 46873016690](https://github.com/desalvo/multi-backup/actions/runs/46873016690), [SSH/mail test 46873016550](https://github.com/desalvo/multi-backup/actions/runs/46873016550), [document regeneration 46873016615](https://github.com/desalvo/multi-backup/actions/runs/46873016615) were pending/running at handoff. Verify final job conclusions and manifests before declaring any new acceptance. The r217 baseline is retained.
- Still open: real mail-server export/discovery/agent/native restore, LTFS physical unload/reload and robotic library tests, distributed endpoint-wide bandwidth/concurrency and IOPS/API ceilings, full physical HA, live cloud accounts and full VM recovery. Catalog has 36 providers, 16 with bounded READY scope (44.4% of providers, not product completion). New tape/mail roles remain Preview. Do not tag stable or merge draft PR #55 until appropriate gates and review pass.

## r219 RC corrective cycle — 2026-12-02
- Run 46873016690: provider labs, four native installers, scoped catalog and core software jobs passed; release security failed at Ruff E402 in scripts/build-brochure-r218.py. Bandit and pip-audit were not reached. Move os import to the module header; no rule suppression.
- Run 46873016550: PASS genuine OpenSSH fixture import and encrypted recovery for both mail profiles plus negative cases. Still not a native Dovecot/Cyrus export or mailbox restore qualification.
- Run 46873016615: all four photographic PDF validations passed and artifact 15597274918 uploaded, but branch publication rejected non-fast-forward after handoff-only commits. Publication now verifies ancestry, allows only intervening HANDOFF/DEVELOPMENT_STATUS changes, replays the generated doc commit onto the current remote head and retries bounded fast-forward pushes; refuses substantive concurrent changes. No force pushes. Verify new runs before asserting green.

### Mounted archive B-Out bandwidth
`plugins mounted-backup --output-max-transfer-bps N` now applies one job-local monotonic byte budget to ciphertext archive and SHA256 sidecar writes for NFS, SMB, WebDAV, CephFS, GlusterFS, Lustre, GPFS via NFS/SMB and SSHFS. When configured, stage only encrypted archives in local private temporary storage, then copy create-only; the existing unlimited path remains the default. Requires sufficient temporary disk space. Readback verification, metadata, kernel caches and other jobs are not capped. Age key must stay outside the source and destination trees. Unit test checks elapsed time and create-only behavior; genuine SSHFS fixture now exercises the new flag. Await exact-source CI before claiming PASS.

## r220 — LXC and OpenShift/OKD deployment and cluster inventory (2026-12-02)
- Add native server installation into existing Debian 12/13 unprivileged LXC (Proxmox or LXC/LXD/Incus), using checksum-checked matching-architecture executable, service user, hardened systemd, no auto-start, no host privileges/nesting. Actual LXC engine lab still required.
- Add restricted-v2-compatible OpenShift/OKD deployment preview using arbitrary UID, SCC-provided groups, read-only root, private runtime credentials copied from projected Secret, PVC and ClusterIP. Expose only via separately configured trusted mTLS gateway; optional Route targets that gateway, not the backend. No privileged SCC or cluster-admin permission.
- Extend existing kubernetes catalog ID (still 36 providers, 16 bounded READY) with dedicated TLS-authenticated, explicit namespace manifest backup for Kubernetes/OpenShift/OKD and KubeVirt. Excludes Secret objects, captures no VM disk/PVC data, uses bounded sequential API requests and age-encrypted storage; local export recovery only. Native VM/volume restore, CSI, OADP integration and real OpenShift cluster acceptance pending. Static tests and arbitrary UID runtime smoke are mandatory same-source CI; no claim of actual SCC/LXC hardware certification before evidence.

- Mandatory same-source software CI additionally exercises the cluster manifest adapter against a real disposable multi-worker Kind Kubernetes API using a namespace-only service-account token and trusted CA, verifies age recovery and rejects Secret, cross-namespace and invalid-limit profiles without publishing a new manifest. No OpenShift Route/KubeVirt disk acceptance is implied. Await actual CI conclusion.

## r221 — native Proxmox LXC appliance templates
- Build Debian 12/bookworm and Debian 13/trixie amd64 system-container rootfs .tar.zst artifacts, native Rust server and CLI built against Debian 12 libc, no Python/Docker runtime. Standard Proxmox CT creation, unprivileged, no nesting or privileged devices; deployment scripts for existing guest remain available.
- Fresh credentials and age store initialized per CT through interactive multi-backup-setup; no default password, identity, machine ID, SSH host keys or enabled server in distributed archive. Local loopback-only setup or hardened HTTPS/mTLS gateway mode, no automatic public exposure. Setup refuses any existing configuration/data and does not silently rotate keys.
- CI builds both archives, extracts and checks rootfs, starts actual server as unprivileged service account in a chroot with ephemeral fixture keys, verifies storage init, health and login; checksums/source SHA and both archives required by integrated RC gate. Chroot smoke is NOT an actual Proxmox CT boot/systemd/SCC certification. Manual PVE field acceptance remains pending. Documentation and approved photographic PDF sources updated; no stable publish.

See [LXC templates and first-run guide](LXC_TEMPLATES_R221.md).

- LXC rootfs build explicitly checks Debian Release signatures using the updated archive keyring obtained from signed Bookworm packages, applies signed security updates, records installed Debian package versions and uses a private mount namespace. Extraction smoke also tests authenticated login and backup list; actual PVE boot and interactive first-run remain pending.

## r221 — focused appliance preview delivery
- r220 exact-source integrated gate 46882249847 PASS at 04096cd0; r221 documentation run 46884156545 PASS and published. r221 integrated gate 46884156635 queued, no LXC artifact at time of verification.
- Allow focused LXC workflow to run independently when its own workflow file changes (or manual dispatch), so users need not wait for all unrelated provider labs before testing an unsigned isolated CT. Only successful archive tests upload the artifact. Integrated RC still requires same-source LXC acceptance.
- Bundle OpenSSH disabled, with key-only access opt-in via multi-backup-enable-ssh; fresh host keys generated inside guest only. Local HTTP remains bound to loopback; tunnel forwarding limited to 127.0.0.1:8080. Static/effective sshd tests and credential absence checks added. Serialize first-run with flock. Actual PVE boot and interactive first-run are not yet certified.

## r222 — direct TLS access for LXC appliances
- Default first-run mode https: NGINX inside CT on port 443; Rust stays bound to 127.0.0.1:8080 and retains hardened gateway/recovery checks. Explicit DNS or IPv4 HTTPS origin, self-signed SAN certificate generated per CT or existing trusted certificate/key supplied, IPv4/IPv6 CIDR source allowlist or explicit ANY. No plain HTTP exposure. No client certificate or tunnel required in this mode. Existing external mTLS and local tunnel modes remain available.
- Root-only configuration, no automatic recovery authorization header injection; incoming private gateway header replaced by trusted NGINX value. Existing certificate/allowlist can be updated via multi-backup-https configure without touching store credentials. MOTD (console/SSH) and LXC-only web login reminders: multi-backup-setup and multi-backup-enable-ssh.
- CI exercises actual TLS, name/IP SAN, source denial and explicit recovery header separation inside extracted rootfs. PVE actual boot still pending. Documentation and brochures refreshed. Previous focused build 46885900423 in progress at start; r222 source must be separately validated.

- r222 adds HTTP listener mode for external TLS termination: explicit exact trusted proxy IPs (/32 or /128), no ANY, external HTTPS Host/Origin and Secure cookies, mandatory X-Forwarded-Proto=https, private Rust loopback gate and separate restore authorization unchanged. HTTPS is default with per-CT self-signed certificate, configurable from CT console via multi-backup-https configure (validated PEM/key or regenerate, access list, listener switch preserving public origin). Artifacts/filenames use r222 to distinguish the already green r221 builds; CI adds HTTP denial and TLS recovery header tests. Real PVE boot still pending.

- LXC r222 access policy accepts mixed IPv4/IPv6 single IPs, strict CIDR subnets and inclusive ranges separated by whitespace, commas or semicolons in both HTTPS and trusted HTTP proxy modes. A small dependency-free native Rust utility normalizes ranges to exact CIDR covers, rejects unsafe input and unrestricted HTTP, no Python runtime required. Unit tests plus actual NGINX source boundary tests are required before template upload.

## r223 — portable local storage recovery
- Add stable HMAC-derived native store ID from the authenticated existing encrypted store key, no format migration. Recovery registry records IDs and old paths, searches bounded explicitly configured directories, checks actual age decryption and marker IDs, reports matched/moved/missing/ambiguous/unreadable and refuses incomplete startup. Generic explicitly marked local directories are discoverable, not arbitrary block devices. No auto-mount, formatting, recreation or ownership reassignment. External storage adapters remain independent of host identity; their own credentials and metadata still required.
- Server resolves primary root before starting replicas/jobs, checks identity again on listing/export/readiness, can remap an explicitly registered immutable vault root. Cluster executor with absolute persisted jobs is deliberately refused when registry is enabled until safe explicit job path/replica reconciliation is implemented; no automatic split-brain takeover. LXC setup offers new or recover, original age identity + off-host registry, explicit fencing confirmation, exact recovered path systemd write permission. Keep credentials and control-plane DB backups independently. Actual VM/CT reattachment, provider-specific local entities and distributed job remapping still require qualification.

- r223 recovery follow-up: inspect Linux mountinfo for nonstandard local mountpoints; require kind as well as ID, report inaccessible roots, add real encrypted store move/duplicate/wrong-key/missing/restore tests to appliance CI. Correct r222 TLS chroot failure (cmp /dev/fd/63 missing) by comparing successful openssl public-key outputs without process substitution. Version LXC artifact and filenames r223; no published binaries until exact-source build passes.

## r224 — fenced node-local job recovery
- Enable registry-aware filesystem executor: registered POSIX source and node-local encrypted store paths resolve from stable identities, original key, checked current path and publication checkpoints. External mounts retain provider checks. Introduce explicit offline recover-local-storage command with full snapshot verification and PostgreSQL transactional owner transfer, heartbeat/active lease denial, pending job validation, no automatic release of quarantined jobs. Normal storage registration cannot overwrite owner/visibility. Actual PG acceptance added; physical hypervisor fencing and raw-provider identity adapters pending. r223 exact-source LXC build 46889752536 PASS, artifact 15607949480; Rust focused 46889752535 PASS; docs 46889752388 PASS.

- r224 additional live PG16 + age test: old source/store paths, new paths, wrong data at old source, fenced owner transfer, actual worker backup/verify/restore and changed marker denial. Optional registry scan_local_mounts=false limits discovery to explicit roots; default true. No physical takeover claim.

- r224 fix: allow original path reattachment in recover mode while refusing any existing store in new mode; resolve all authenticated store roots and generate exact systemd write/mount dependencies; no blanket writable directories. Added resolve-stores smoke assertion.

## Editorial handbook redesign
- Replace chronological engineering notes with bilingual task-oriented user and administrator handbook: 23 chapters plus navigable contents and 2 catalogue reference pages, procedure steps, original approved photographic details, diagrams and source-matched desktop/web captures. No revision/CI gate/language-of-implementation banners inside handbook. Actual limitations described at point of use; engineering status remains in handoff. Canonical files unchanged. Publication gate checks PDF structure, outline/index links, image count, text bounds, feature coverage and absence of development metadata. r224 gate on c0f1c614 is still pending; earlier r223 failure was the test AppConfig missing expected_storage_id, fixed in c0f1c614.

- Handbook covers redesigned from owner-approved photographic panels, not legacy cover text; render all handbook pages to contact sheets for review. Fix actual r224 gate regressions: extraction chroot lacks /proc (explicit fixture search roots only, production defaults preserved) and POSIX fixture must not claim remote snapshot attestation. Latest known integrated run 46894863658 had these two failures; compile error previously fixed. Revalidation required.

- Expand bilingual handbook to 28 task-oriented chapters (including practical file restore, cloud bundle recovery, LDAP/OIDC/SMTP configuration, monitoring and DB backup, environment reference) plus 2 catalogue pages and contents. Add real SMTP/monitoring frontend screenshots and responsive cloud view. Replace brochure engineering changelog with five illustrated product overview pages; preserve approved photographic brochure cover. Canonical publication still CI-gated.

- Redesign IT/EN brochure as exactly two A4 pages including the photographic hero (no separate cover), original vector flow, real UI screenshots, compact platform and connector matrix, free/open-source call to action. Source-approved synthetic art only, checksum verified; no stock images. CI enforces exactly two pages, preserves manuals, renders both brochures for visual review. r224 LXC failure after successful registry creation likely due to empty relative join adding a trailing separator; normalize exact-root return in recovery and add unit regression plus explicit shell diagnostic. PostgreSQL and Rust focused acceptance passed 46896900927 / 46896900923. New gate required.

- RC hardening: nested recovery root discovery no longer drops the remaining depth budget of an explicit root; added regression for an entity at depth four of the parent and depth two of its explicit root. LXC recover preflight runs as service account before publishing credentials to catch UID/GID and mount access issues early. Two-page promotional brochure now requires photographic artwork plus authentic UI on each page, with a second large approved synthetic photo panel and checksum validation; no external stock art. Exact-source Rust focused validation 46900529920 PASS; integrated gate, LXC and docs still pending at inspection.

## r225 — priority media, cluster and load acceptance
- Tape: read-only receipt inventory, safe non-following descriptor open, shared transfer/readback budget, recheck volume before publication, real age archive roundtrip with injected private media guard (ordinary directory still rejected by public API), corruption/duplicate/incomplete/wrong volume negatives. Not a physical LTFS or robotics qualification.
- Mail: actual Dovecot dsync fixture through existing pinned SSH, encrypted store and new-mailbox recovery; no automated native source dispatch or live Cyrus engine claim. Cyrus pre-export test retained.
- Kubernetes/OpenShift/KubeVirt: bounded pagination, stable per-kind resourceVersion, exact unique names, request pacing 1..100/s, existing payload cap, real Kind API fixture Route/VM CRDs. Real OKD SCC/CSI and VM disks still pending. All tests reuse mandatory Rust, SSH and software gate jobs. r224 exact-source focused Rust, LXC and docs PASS (46901599191, 46901599512, 46901599318); new SHA requires validation. Manuals updated in functional chapters, no changelog inside PDF.

- r225 additional RC gates: actual restricted Kubernetes namespace deployment from OpenShift manifest with test-only high UID/GID and fsGroup, real PVC, age store upload and authenticated listing before/after Pod replacement, secret permissions and read-only root. Host agent upload accounting persists configured rate and rejects conflicting processes, non-following descriptor and link validation; test covers higher/lower mismatched caps. Dovecot version probe corrected. Actual SCC/hardware remain field gates.

## r226 — media workflows
- Implement encrypted multi-cartridge span plan, exact barcode-bound segment write/read receipts, shared bandwidth cap per command, no-clobber assembly and complete age verification. Real age test simulates two cartridges, rejects missing/corrupt segments and overwrite; no raw tape or autonomous robotics. Production LTFS mount probe remains mandatory. Add reusable non-root Dovecot dsync export helper with private staging, independently supplied receipt, no-clobber tar; mandatory live SSH acceptance now invokes the production helper. Latest r225 core 46905025943, SSH/Dovecot 46905026117 and publications 46905025992 PASS; integrated gate 46905025980 still running. All new tests require exact-source CI.

## r227 — aggregate cluster storage admission
- PostgreSQL per-storage policy, atomic cross-replica claims serialized before quota snapshot, reservations include expired and quarantined writers. Unknown/unlimited jobs cannot consume capped storage. Explicit admin console configure-storage-budget, changes only when no active/quarantined jobs. Worker now uses actual logical input stream cap and periodic host checks, lease guard checked between bounded reads. Added actual PostgreSQL concurrent claims/fencing/reconciliation acceptance. Scope is logical input rate grouped by storage ID, not physical destination IOPS or agent network QoS; homogeneous worker upgrade required. r226 focused Rust and SSH/Dovecot acceptance PASS 46907532667 / 46907532579; r225 Kind restricted PVC restart and paginated Route/VM CRD acceptance PASS. Exact-source r227 CI pending.

- r227 Cyrus native cold-instance preview: reusable bounded non-root export/restore helper, single partition, native ctl_mboxlist inventory, offline attestation, fresh restore directory and validated tar paths, no service auto-stop, no mailbox merge. Actual Cyrus 3.8 disposable container creates messages over local IMAP; cold export is ingested via genuine pinned SSH and age, restored into a separate instance and checked for message bytes, flags and UIDVALIDITY. Mandatory SSH lab updated; actual new run must pass. No deprecated Cyrus Backups protocol. Server config/auth secrets and external metadata remain separate.

- r227 PostgreSQL aggregate admission and core PASS at 086bb3b2 (46908789133 / 46908789160). Extend live PG relocated job test with >2 bandwidth windows and elapsed-time assertion, not only configured quota. Cyrus extraction negatives: path traversal, symlinks, duplicate member, oversized data, existing destination; explicit non-alternative IMAP namespace in engine fixture. Actual new engine run pending.

- r227 first native Cyrus CI 46909459697 failed in disposable engine initialization before backup: Ubuntu makedirs ignored its positional config and initialized package default paths. Install isolated fixture config at /etc/imapd.conf, set package CONF, assert correct state/spool structure and capture daemon syslog. No production recovery claim until new engine test passes. r225 integrated gate completed 29/30 successful, macOS ARM64 cancelled (not a qualified RC). r226 publications successfully updated canonical main PDFs (46907532608).


## r228 — independent endpoint load policies
- Add opt-in PostgreSQL source and destination endpoint groups with independently optional maximum active jobs and logical input bytes/s. Administrator command configure-endpoint-budget source|destination GROUP MAX_JOBS|- MAX_LOGICAL_BPS|- [ALIAS ...]; both '-' with no aliases deletes policy. Source aliases are exact configured paths, destination aliases registered storage IDs. Operators must group all paths/IDs referring to the same physical endpoint; no automatic canonicalization, descendant matching or provider account discovery. All replicas must run the same upgraded build. Unconfigured resources retain existing behavior.
- Atomic admission under the common PostgreSQL transaction lock; inherited per-job effective rate is the minimum of configured job rate and each endpoint's static share (total divided by configured job count, or total if count absent). Persist reservation separately; never mutate job request. Both groups count running and quarantined jobs. Policy changes reject affected active/quarantined jobs; unrelated groups remain independent. Existing legacy storage policy is unchanged.
- Add ignored genuine PostgreSQL acceptance for aliases spanning distinct storage IDs, concurrent claims, inherited caps, policy independence, quarantine, removal and uncapped behavior; exact-source CI has not yet been verified. Update both handbook sources; rebuilt default PDFs require successful publication CI.
- Scope only server-local cluster filesystem backup logical input. No claim of physical destination/network bandwidth, dynamic fair sharing, restore, autonomous CLI, agents, cloud, tape, per-transfer parallelism, physical IOPS/API ceilings or GUI integration. These remain RC work; policy is not a security fence against unmanaged workloads. Do not mark READY or publish RC until actual tests and release gate pass.


## r229 — endpoint policy console and real RGW gate repair
- r228 source e9c5073b: actual PG16 10/10 including independent endpoint quota test PASS (46912695586 job 143573239578); native Cyrus 3.8 UID/UIDVALIDITY/flags/content, real pinned SSH age backup and cold restore PASS (job 143573235386); all four native installer jobs PASS. Integrated gate failed in RGW WORM test after real three-MON/three-OSD attestation and pinned S3 B-In PASS. AWS CLI rejected an opaque version ID as an option; bind version flags with equals, strictly reject missing/sentinel/whitespace IDs, retain all real compliance/retention/delete/restore checks.
- Add authenticated admin GET/POST endpoint-budget console; use same-origin/CSRF and independent recovery approval for writes, bounded list, exact alias fields, independent optional caps and removal. Show reserved logical input and active/quarantined jobs; not measured network rate. No default policies. New live PG+age test runs two independent inherited-rate jobs concurrently and verifies encrypted restores and elapsed-time cap. Exact r229 CI not yet verified.
- Update bilingual handbook source and documentation revision r229. No promotion without full gate; cloud/agent/tape/restore aggregate limits and physical endpoint identity/fair sharing remain incomplete, physical qualification still required.


## r230 — durable endpoint transfers and upgrade safety
- r229 exact-source integrated unsigned gate 46919065004 PASS 34/34, PG live 11/11 including two concurrent encrypted jobs, real Ceph RGW and CephFS PASS; cloud 46919065028 and canonical documents 46919064957 PASS. Android unsigned job 143595233077 failed Maven Central HTTP 429; iOS/iPadOS and mobile contract passed. Add bounded retry only for observed HTTP 429/502/503/504, never suppress compile errors.
- Restore immutable pre-r227 schema migration 1 exactly; recognize only reconstructed known r227/r228 preview checksums, normalize ledger and append idempotent migration 5 in one transaction. Unknown checksums still fail closed. New live PG migration test checks all three known variants, retained data and tampered ledger. Stop ALL older replicas before upgrading; do not downgrade.
- PostgreSQL durable external transfer reservations for authenticated server agent uploads and cloud-console operations incl ZIP64 read/restore. Aliases agent:ID source, agent:spool destination, cloud:PROVIDER source/destination. Atomic group quotas with optional count and static payload rate; cloud rclone command uses rounded-down KiB/s and one transfer/checker, agent writer paces every chunk including oversized frames. Cloud writes/readback reserve both directions. No policy by default; when PG configured track active transfers even uncapped so policy changes cannot race. Reject mixing logical filesystem and external aliases. Abandoned tickets remain until console operator verifies all old I/O stopped; list-endpoint-transfers and release-endpoint-transfer TICKET FENCED. No lease-expiry bypass.
- Add actual PG concurrency/alias/directional/fencing tests and scoped rclone argument unit test, update manuals. Exact r230 CI pending. No claim of provider network/API-rate physical enforcement, independent CLI/cloud backup adapters, local restore targets, agent acquisition or real hardware acceptance. GUI metrics are reservations, not measured traffic. Keep unsigned release gate separate from field/signing qualification.


## r231 — dedicated virtual tape lab
- Add two separate actual-runtime CI jobs: pinned mhVTL kernel SCSI changer and 2 LTO-8 drives, barcode inventory, multi-cartridge raw age write/reload/swapped-drive read/restore; reference LTFS file backend with real fuse.ltfs mount and production tape CLI single and spanning recovery, wrong media, duplicate/no-clobber, missing and corrupt data negatives. Strict disposable runner, explicit source/emulator SHA evidence; no simulated command fallback. See docs/labs/TAPE_VTL_R231.md.
- Dedicated virtual tape gate added; exact-source first run not yet verified. Not combined LTFS-over-SCSI or physical qualification, no autonomous production robotics. Keep separate from integrated RC gate until first acceptance evidence is reviewed; QUADStor/physical lab still required for combined qualification.


## r232 — native SCSI changer operations and mandatory virtual tape gate
- Add Linux native inventory, explicit load/unload, SCSI generic type and serial attestation, local nonblocking lock, exact barcode/empty destination and post-move validation. No erase/format/force/automatic retry; independent operator fencing remains mandatory. Unit parser negatives plus actual mhVTL CLI calls with independent mtx evidence and wrong serial/barcode/occupied drive refusal. Add LTFS reference file backend write-protect negative.
- Include virtual tape gate as mandatory exact-SHA integrated family, with physical tape and LTFS-over-SCSI explicitly false. Update IT/EN manuals and r232 revision. No observed r231 CI result yet; r232 runtime and compilation unverified, no release promotion. Remaining: automatic library scheduler, cross-host reservation/fencing, iSCSI and combined LTFS-on-SCSI, EOM and physical qualification.


## r232 follow-up — observed r230 PostgreSQL gate repair
- Observed r230 integrated run 46922967080: 31/34 success, the only original failure PG job 143609485314 was stale assertion expected 4 schema versions instead of 5; downstream aggregate jobs failed as designed. Live PG: 13/14; the migration upgrade, external/source/destination reservations, concurrent encrypted jobs and real agent receipt/restore tests all passed. Correct exact ledger count to 5 in existing restart/monitor test, retain version and checksum equality checks.
- Strengthen actual signed HTTP upload test: independent reservation saturates endpoint, request refused 429 with no spool writes, release then new signed nonce, inherited 4096 B/s cap on >10 KiB actual age stream, exact ciphertext/decryption proof and asynchronous release before duplicate/revoked negatives. Keep dedicated tape workflow dispatchable but use mandatory integrated gate for push to avoid duplicate expensive labs. No current-source PASS yet.


## r232 Android CI dependency transport
- Observed r230 optional mobile 46922966815: mobile contract and iOS/iPadOS unsigned PASS; Android 143609573183 failed after all bounded retries with Maven Central HTTP 429. Add CI-only opt-in fixed HTTPS Google Cloud-hosted Maven Central mirror before canonical Maven Central; no arbitrary mirror URL, no TLS bypass, local default unchanged, no version or signing changes. Mirror is documented at https://docs.cloud.google.com/docs/buildpacks/java and is not an officially supported Google product. Fresh unsigned APK build still required.


## r233 — tape CI build unblock and verified r232 evidence
- Actual r232 PG acceptance run 46925676566, job 143619634388: 14/14 live tests PASS including real signed HTTP quota and five-version ledger. Android/iOS/iPadOS and source-contract run 46925841418: 3/3 PASS. Docs run 46925841405 PASS; source 43e7b7bc, bot publication 7479221b.
- Actual r231/r232 tape standalone runs 46924711447 and 46925433971 failed BOTH labs at cargo --locked before emulator launch because rust/Cargo.lock was absent. Resolve once using cargo generate-lockfile in each job, retain dependency lock and SHA in evidence, build/test locked. Add bash syntax and gate contract checks, explicit file-backed LTFS cartridge config, diagnostic logs, module info and kernel version. No claim of emulator runtime success yet. Keep native tape mandatory and add mobile paths to integrated gate so the final Android source change also triggers exact-source acceptance.


## r233 CI isolation follow-up
- Observed r231 integrated 46924711473 Rust focused family cancelled while a later commit launched its standalone focused suite. Separate concurrency by caller workflow, exclude the integrated RC branch from standalone Rust/PG push triggers, retain reusable calls and PG manual dispatch. Cloud standalone push removed on same branch; manual dispatch and exact gate reuse remain. Add CI cost policy regression. Integrated exact gate remains mandatory, not weakened. No claim of current full gate success.


## r233 candidate supersession
- Direct run lookup showed obsolete integrated r231 46924711473 still in progress at Lustre after PG failed and four Rust unit jobs were cancelled. Root exact-source gate now cancels only superseded runs in the same dedicated branch group (not independent subworkflows); only a fully green current-SHA run can produce evidence. This avoids queueing new candidates behind a known-failing obsolete run. No direct workflow cancellation/dispatch permission exposed in the connected API; use the normal push trigger. Full r233 acceptance pending.


## r234 — verified native virtual robotics, repair LTFS upstream checkout
- r233 integrated 46928130077 observed 34/37 check runs green, LTFS job and tape aggregate failed; macOS Intel still running at observation. Native mhVTL 143628964162 passed actual changer LTO-8, three guard tests, native movement, barcode checks, cartridge swap and byte-identical age recovery (artifact 15632223335). Actual r233 PG also passed. LTFS failed before runtime at missing uthash_submodule header. Initialize pinned submodule and attest gitlink/HEAD 2031adfd8cd6f8f498e0f4a9055648b19496f12e; retain build log and submodule list. No weakened checks or mock fallback.
- r233 documentation artifact 15631863112 generated; publication intentionally refused because later commits changed source. Regenerate once for r234 via documentation revision. No claim of full current SHA gate or physical qualification.


## r235 — user-approved simulator-first RC/production policy and LTFS permission repair
- Explicit decision 2026-12-02: no physical hardware availability requirement for either RC or production; mandatory software/virtual labs, restore, integrity and security remain fail-closed. Field evidence separate, never fabricated, corrective releases for issues discovered. Signing/trust and explicit publication authorization unchanged. Add bilingual policy and JSON, regressions, exact-source gate metadata, production virtual tape prerequisite for both OCI/native publishing, static production checks and lightweight tests. Historical documents superseded where physical availability previously blocked.
- r234 integrated 46930251961: 35/38 commit checks success; only upstream LTFS configuration permission failure (job 143636853270, LTFS11268E -13 reading ltfs.conf.local) plus two dependent gates. mhVTL and PG PASS, all native installer jobs PASS. LTFS compilation/submodule succeeded. Scope public build umask 022 and explicitly install public configs root:root 0644, retain private key/workspace umask 077, enforce unprivileged readability and explicit LTFS subtype. New runtime acceptance pending. Update bilingual manual source and revision r235. No tag/merge/release mutation.


## r236 — LTFS virtual record permission fix and installable RC bundle
- r235 exact gate 46932932776: 34/37 jobs PASS, one root failure LTFS job 143646603323, plus two aggregate gates. Both mkltfs volumes formatted successfully, but fresh-process mount failed EOD with -20301 (EDEV_RW_PERM). Pinned upstream Linux arch_open maps its fourth parameter to POSIX mode; filedebug_write uses SHARE_FLAG_DENYWR (0220), creates write-only data records under private umask 077, then filedebug_search_eod reopens O_RDWR. Apply one-line version-pinned virtual-backend-only patch using SHARE_FLAG_DENYRW (0664, masked 0600), preserve patch diff/hash, assert real records are regular owner-only 0600 and readable/writable. No root mount, chmod workaround, or physical driver modification. Re-run real LTFS mount/read/write/protect and native recovery.
- Add installable exact-SHA RC artifact (4 native installers, 2 LXC archives, manifest, complete gate evidence and SHA256SUMS), assembled only after all 18 mandatory families green, independent binary hash and source verification. Add negative tests. The RC candidate is not signed stable and no physical hardware gate is required. No merge/tag or stable publication. Current complete gate not yet green; only new CI can qualify bundle. r235 documentation bot completed at 6bc540bc.

- r236 bundle contract follow-up: actual LXC producer hashes both .tar.zst and SOURCE_SHA; require exactly this inventory and independently verify the source receipt digest. Require the exact 18 gate family names (not only count), regression rejects substitution. No functional scope change.


## r238 — r236 all software families PASS, finalization repair and exact-artifact recovery
- Original integrated run 46939357931 on f2e160710b6453190e19ed97a5cffabef9b7346b: 36/37 Actions jobs PASS; 38/39 commit checks PASS including separate documentation and security checks. Both mhVTL and LTFS genuine labs green. All 18 required families accepted, all four installer hashes and both LXC archives plus SOURCE_SHA independently checked. Final assembly job 143680195326 failed ONLY because checkout ran after generating untracked evidence/r218-exact-source-gate.json and deleted it. Move checkout to start, require receipt, add regression. No software test skipped or reclassified. Docs published on bot commit 53ce066c, matched source r236.
- One-time read-only recovery workflow pins exact original source, run attempt, all 37 job IDs and all artifact IDs/digests; validates GitHub API and original final gate/checksum steps, runs original r236 assembler on original six packages, verifies and includes four source-matched IT/EN PDFs, records original failure explicitly and hashes all bytes. No new-source, physical, signed stable or OKD certification. Recovery artifact only after workflow success; no tag/merge.
- OKD branch ci/r237-okd-crc: original run 46941621903 compiled OCI/CLI and verified/extracted official OKD bundle; VM creation failed on missing EFI. Lab branch commit c69f6696b7fd28392c8b4308c6571cca6e23cadc installs OVMF, requires EFI-capable KVM/Q35 and preserves evidence; actual SCC/restore still pending. Commercial OCP requires separate pull secret.


## r240 — bounded provider readiness expansion
- r238 gate 46948715572 PASS 37/37; RC artifact 15642679154 SHA256 8569437a90a3df74ede5cca3dd89d4542cbbe64ba10e7aa9aec8d6a3daa4528e. r239 gate 46950876140 PASS 7/7: govc/vcsim, VMDK, oVirt HTTPS fixture, Galera, Patroni, iCloud synthetic. Promote only tape B-Out/R-In, mail B-In, VMware offline B-In/R-Out; 19 scoped READY, no generic dispatcher escalation. Add simulator workflows to mandatory scoped gate and generate exact-source JSON/MD matrix. Current r240 CI not yet verified. OKD EFI succeeded but missing qemu-img fixed in branch b98b19ff. Documentation capture retries increased with X11 diagnostics; no fake pixels. No main merge/tag.


## r241 — dedicated streaming cloud backup adapters
- Google Drive, OneDrive, ownCloud and Nextcloud Planned -> Preview for B-In/B-Out/R-In; native plaintext R-Out remains Planned. New typed commands stream remote byte file into age ciphertext with independent source digest, stage only encrypted upload bytes, authenticate age before unique object upload, re-read exact SHA256/length, and restore authenticated encrypted object create-only. Optional per-job rate-bps and max-bytes. No automatic server dispatch, standalone cluster quota, native metadata or atomic provider write guarantee. Private config and HTTPS for WebDAV; refuse duplicate selected config keys, insecure flags and environment override. Reusable required lab uses real rclone TLS transport plus explicit synthetic Google/Microsoft fixture; exact-source CI pending. 19 READY, 13 Preview, 4 Planned. Preserve older qualified r238 bundle. Revision r241.


## r242 — HDFS and Alfresco bounded file previews and persistent CI readiness
- Add backup-only HDFS native rclone backend, requires explicit NameNode, hdfs Kerberos principal and data transfer privacy; no simple-auth fallback. Add Alfresco HTTPS WebDAV vendor=other; no repository native metadata claim. Reuse typed B-In/B-Out/R-In, R-Out remains Planned. Genuine upstream HDFS/Kerberos integration image CI (record resolved digest, independent Hadoop CLI byte comparison and fail-closed negatives), separate preview qualification; extend real WebDAV transport lab for Alfresco. Both actual lab results pending. Fix stale catalog assertions and sync output through write handle on import. Exactly 19 READY declarations, 15 Preview, 2 Planned (FC/NVMe-oF), further role gaps remain. Include exact-source compiled and independently validated matrix in new RC artifact SHA256SUMS. Bilingual manual source updated. No hardware prerequisite, no tag/main merge or false ready from pending CI. Preserve previous r238 candidate.

### r242 follow-up: desktop readiness regression

The r241 real cloud laboratory passed for Google Drive, OneDrive, ownCloud and Nextcloud (Actions run 46955742738, job 143729914902). The r241 full gate exposed stale catalog expectations, not a cloud transfer failure. Core expectations were updated in r242; desktop exact-ID assertions now match the 19 scoped READY entries, without changing generic dispatcher privileges. The r241 manual publication succeeded (run 46955742580). The r242 HDFS and Alfresco laboratories and full exact-source gate still require their own results.

## r243 — personal/delegated access foundation and verified HDFS lab

- User-approved model: encrypted backup and restore are common to personal, delegated and administrative contexts; resource use and administration are separate. New native catalog access classes 10 personal, 16 hybrid, 10 administrative (delegatable); no readiness escalation. Core resource policy requires trusted principal, immutable resource/profile version, exact plugin, operation and grant. Archive ownership is independently checked: permission to use shared storage is not permission to read all stored archives. Admin personal context does not inherit another user's credentials. Tests cover owner isolation, role/resource/provider matching, tape/vault delegation and archive grants.
- Desktop shows default access class; authenticated GET /api/plugins/catalog exposes capability metadata only, explicitly reports personal/delegated server execution disabled. The compiled matrix independently validates classifications. LDAP session identities now use ldap: namespace, OIDC remains oidc:, and local admin names cannot contain colon; legacy bare-name LDAP sessions require fresh login. Existing system cloud/restore/admin gates remain unchanged. Durable per-user credential isolation, immutable LDAP directory identities, profile/grant persistence, per-archive metadata and checks at every dispatcher/worker/agent, quota and revocation enforcement are still OPEN. No claim of multi-tenant production execution.
- r242 integrated CI 46957987679 PASS, source 8d3f26b0b78a44603b2e709f7765aceaa3804c49, RC artifact 15649557453 (SHA256 c91cc1120a3594b0333c6b8fc34fd94a1a9ba68e697ff471eab3d9be3c46130b). Subsequent HDFS-required gate 46962241847 failed at first DataNode addBlock, not the native compiler. Pin observed upstream HDFS fixture digest and require bounded successful Kerberos/privacy block-write/read probe plus independent Hadoop CLI before app acceptance. Actual dedicated HDFS CI 46966029914 PASS, job 143767086847, evidence artifact 15651981885. Keep HDFS Preview until current exact-source integrated gate verifies it, then promote bounded B-In/B-Out/R-In only; R-Out remains Planned. No hardware prerequisite.
- Real OKD CRC run 46954426998 booted and stabilized all operators; kubeconfig failed because original shell did not refresh libvirt groups. Fix uses same unprivileged user with refreshed groups for kubeconfig and cleanup on separate branch cdd0efba; retest 46962214706 still pending at observation. Do not equate OKD boot with workload/SCC/restore qualification.
- Integration PR #57 opened draft to main; comparison at creation was diverged (580 ahead, 34 behind) and GitHub reported not mergeable. No main merge or release publication. Resolve integration conflicts and qualify merged source before merging; old r242 RC remains usable. Bilingual manual source updated, new compiled catalog and all-source gate pending.


## r243 security hardening follow-up — 2026-12-02

- User mandates maximum credential protection for every user and administrator and weekly owner-directed security reviews. See [SECURITY_CREDENTIALS_AND_RISK.md](SECURITY_CREDENTIALS_AND_RISK.md). This is a persistent architectural/release requirement, not a declaration of full credential certification.
- New weekly-security.yml: Monday 03:37 UTC, manual and development push validation; separate read-only scanning job and default-branch-only issues:write notification job; no provider credentials, raw scanner logs or source lines published. Dependabot weekly update proposals for pip, three Cargo manifests and Actions. Scheduled operation requires merge to default branch. The owner must enable/check private security alerts and notification settings; time-bounded documented risk acceptance does not waive the existing production gate automatically.
- First weekly scan 46968923225: Python/static step PASS, Rust audit FAIL (all three committed Cargo.lock files absent, resolution-only is not reproducible), Gitleaks FAIL (no secret values emitted; cause not yet determined), aggregate FAIL. Notification job skipped on feature branch as designed. Scanner revision pins Gitleaks to published immutable v8.30.1 digest and executes without network/credentials; current scan still requires verified result. Resolve lockfiles and investigate redacted Gitleaks status before qualifying. Remaining scan coverage includes container/OS/mobile dependencies and binaries; no full security certification.
- Native credential reader now checks effective UID, restrictive Unix mode, exact descriptor inode/device and single hard link; zeroizes partial reads on failure. Native age vault unlock/verify and encrypted rollback reads reuse this descriptor-based path rather than path-check-then-open. New synthetic regression tests for symlink/hard-link/permission rejection; current native/full CI not yet verified. Windows ACL and parent-directory trust, per-identity encrypted persistence/KMS, grants and worker enforcement remain open. No user/admin secrets touched.
- OKD real CRC acceptance 46962214706 now PASS (SCC admission, encrypted PVC and native restore); dedicated qualification on separate branch, not yet integrated on exact merged source. HDFS dedicated acceptance remains PASS and integrated promotion pending. No plugin readiness promotion yet; 19 READY / 15 Preview / 2 Planned. Keep PR #57 draft until conflicts resolved and current merged software gate qualified. Physical hardware remains optional for RC/production.

## r244 continuation — 2026-12-03: security, parity and provider qualification

- Owner requirements persist: maximum credential protection for ALL principals including admins; personal credentials cannot become shared admin credentials; backup and restore depend on exact grant and technical role. Weekly security scan owner notification, no implicit acceptance. Real software/emulators mandatory where feasible; physical hardware optional for RC and production.
- Issue #58: owner local Gitleaks and CI scan clean after seven exact historical fingerprint exceptions (no broad rule/path exclusions). Original 28 Rust advisory/warning entries reduced to 9 across components by combined audit 46991035238 and weekly review 46991708865: core 2 (chrono, rustls-pemfile); server 3 (same plus RSA RUSTSEC-2023-0071); desktop 4 (same two plus paste, ttf-parser). No accepted risk; issue stays open. RSA is only remaining vulnerability-class entry in those audits; unmaintained warnings still block. OIDC uses external identity-provider public signature verification; no conclusion of exploitability or waiver until full call-path review and owner decision or removal. Full per-user vault/tenant execution remains unqualified.
- PR #59 LDAP 0.12.1/OIDC 4.1.0 merged into development at 5ec960dc; PR #60 agent Ed25519 Ring migration merged at 8a29b460. PR #61 erasure coding migration to rusty_erasure 0.4.4 merged at 624726b3, after independent real legacy 8+2 exact-byte differential and bidirectional loss recovery plus combined server/agent/parity tests. lru and instant removed from all production locks. CI 46989564981 and 46990192176 qualified differential and lock publication; combined 46991035238 tests passed, overall failed on residual audit. Do not equate unit tests (36 server passed/14 ignored) to full integration.
- PR #62 NVMe/TCP adapter merged at 29c35e20 after genuine Linux kernel target/initiator run 46991740201 and focused Rust validation 46991740200 PASS. Read-only externally attested single-controller NQN/NSID/WWID/device/size/hash, encrypted backup, create-new offline image recovery and negative checks. No target writes, FC/RDMA/multi-controller, or plaintext remote namespace restore. Catalog remains Planned until scoped role audit and new integrated gate. NVMe lab added to mandatory RC receipt (b2563d75). HDFS READY candidate PR #64 runs full scoped lab on B-In/B-Out/R-In only, R-Out Planned; certified matrix unchanged pending full gate. PR #63 owner-only OIDC/SMTP credential file read hardening (zeroized buffers; no claim third-party API zeroization) awaiting tests; deployment must provision service-owned private regular secret files rather than symlink projections for these two credentials.
- Read-only committed Cargo lockfile preflight now replaces temporary automated writer (55c374b7). Prior lockfiles and merge-preview passed, old publisher correctly refused unexpected changes. Galera image build failure 46991708896 addressed by verbose logs, package retries, exact provider verification and no clobber (2d55ef21/4cd2f73d); retest required, not certified. Main reconciliation passed and PR #57 mergeable at last inspection, not merged. Mandatory RustSec/Gitleaks/Python scan applies to exact-source RC and stable production gates, including artifact verification. RC/stable not released; no automatic risk acceptance. Preserve approved photographic docs and regenerate source-matched docs on successful candidate.
- Current certified readiness remains 19/36 bounded READY (52.8%), 15 Preview, 2 Planned (r242 evidence 46957987679). Candidate HDFS and NVMe advances not formal promotions. FC and all remaining Preview scopes, credential/grant dispatch, platform/OKD and other integration tests still need qualification. Next: review #63/#64 CI, combined new exact-source gate, resolve remaining RSA/maintenance advisories, retest Galera, update matrix with precise scopes, merge only when gate green.

### r244 — independent installations, public boundary and HDFS qualification (2026-12-03)

- Owner confirmed Multi Backup is open-source and independently self-hosted for anyone: no developer-controlled universal credential, escrow, mandatory telemetry, registration, private runtime dependency, or implicit access to users' credentials. Each installation owns its secrets and recovery. Public code/security implementation remains inspectable; confidential deployment documents stay outside public Git, even encrypted. Updated public policy and guard, tests and reusable weekly/RC audit (105b57af, 3365c66d, d3999c60, f6e189df, ce9e9346, ed2cb8d3). Path/name guard is supplementary to history/secret scan, not proof no sensitive contents. No private source, PDF or operational credentials copied into public repo.
- PR #64 HDFS scoped provider gate 46997259373 passed all 5 jobs after test-only nested throttled ciphertext transport readiness and real single application upload, independent readback. Merged c78a68e0 into RC development. Candidate 20 READY/14 Preview/2 Planned, baseline 19/15/2 still last fully qualified. HDFS remote plaintext R-Out stays Planned. PR #66 integrated 86632c52 after CI 46997554421 PASS (protected config 3 tests, security 6, full server 39 passed/14 ignored), descriptor-verified trusted secret projection and rejection of other installation's gateway/recovery tokens. Actual Kubernetes/OKD projected mount and full platform gate remain mandatory; no claim complete user vault isolation. No live secrets used.
- Issue #58 remains open; 9 previously observed combined Rust advisory/warning entries, TLS listener path fixed but ureq/native-certs PEM path, RSA, chrono and desktop warnings need remediation. No waiver. Earlier gate 46997776991 and security 46997776904 were scheduled for previous source, not a qualification of new merges. New exact-source gate required. Four earlier Actions on automated documentation commit requested fresh approval (46995496392, 46995496436, 46995496497, 46995496234); check latest PR before requesting more. No main merge or publication. Physical hardware optional, real software/emulators mandatory within scope.

### r245 continuation — dynamic signed plugins and release notifications (2026-12-03)

- Owner requirements: every provider should become a separately deployable native module; x86_64 and ARM64 across server/native apps, bundled at build, signed and authorized before activation, hot install/remove/rescan without server restart, cluster per-node version/role/ABI inventory and capability-aware durable job placement, mismatch warning and convergence. GitHub discovery and early/stable channels, startup/periodic update notice after login and native launch, default channel based on stable tagged build provenance. Every successfully qualified package publication produces rolling early-release; stable only tagged and signed. No unauthenticated arbitrary code, hidden universal credentials or developer escrow. Private operational design remains outside public Git.
- PR #67 dynamic module foundation: six native architecture fixtures passed in run 47001008772 (Linux, macOS, Windows each x86_64/aarch64). Signed manifest, locally approved exact signer/version/hash/role, revocation, actual cdylib isolated-process probe, mixed-architecture logical inventory comparison. Added Registry atomic snapshot and fail-closed policy reload, optional server startup and 60-second discovery, authenticated administrator rescan and read-only inventory UI; run 47001740816 on be19ed86 tests extended source, not fully qualified at checkpoint. These are discovery/probe only; no external provider work admitted. Worker OS sandbox/least privilege, Windows ACL and process-tree enforcement, native execution/data ABI, authenticated durable inventory/placement, signed feed and atomic install/drain/remove, adapter extraction and default bundle remain unimplemented/unqualified. Existing compiled adapters remain functional, cannot be shadowed by external ID.
- PR #68 release notices: exact official release tag commit resolution, stable vX.Y.Z provenance default or early otherwise, persistent local server settings, asynchronous six-hour poll and authenticated bottom banner, nonblocking native startup check, OCI build provenance and locked builds. Initial workflow failed before jobs due YAML updater:: scalar, fixed 21237f28. Retest required. Local build with unknown SHA cannot be compared; differing build is not necessarily newer (channel switch can downgrade). All native package provenance, Windows ARM64 installer mapping, shared cluster settings, stable signing and complete publication orchestration remain outstanding. No auto-install. No risk waiver.
- RC run 46998118094 failed: desktop READY allowlist omitted HDFS (fixed 408b3ea7), OCI early stop likely due untrusted mount directory owner after #66 (fixture root-owner and logs fixed 74104820; retest needed), remaining 9 RustSec entries (1 vulnerability + 8 maintenance entries incl shared duplicates). Many real provider jobs passed, including NVMe/TCP, Galera, Oracle, iSCSI, CephFS, MinIO WORM and tape. New gate 47001503046 on 74104820; docs bot advanced to acbcd716, PR #57 mergeable false at latest inspection; check actual conflict and reconcile without discarding reviewed documentation. No release/main merge. Certified baseline 19/36 bounded READY; development HDFS candidate 20/36, 14 Preview, 2 Planned. New dynamic architecture does not confer provider READY. Check latest CI, approvals, #58 audit and PR #67/#68; preserve both handoffs. Hardware physical tests remain optional; real software/emulators within scope mandatory.

### r246 continuation — integrated previews and fail-closed RC (2026-12-03)
- PR #67 merged d85619ee and PR #69 merged 295cc976 into development, not main. Independent native signed module and EC/removable encrypted storage contracts verified on Linux/macOS/Windows x86_64 and ARM64. The user-facing Vault manuals have eight bilingual illustrated chapters, paginated linked index and clear planned availability. Publication preview CI 47013900326 PASS, artifact 15675248978; integrated source-matched publication still required before default PDFs are replaced. No confidential deployment material in public docs.
- #68 overlapped three additive server/frontend changes with #67; reconciled them without dropping either feature in #70. Local authenticated immutable topology generation snapshots, explicit externally committed epoch and no-clobber/replay/conflict regressions are added; no consensus, network enrollment, live shard I/O or distributed reshard qualification. Manual sources refined for topology staging. New RC and production gates require exact-source signed module, Vault native and release notification contracts; RC assembler rejects missing/skipped/cancelled/failing family evidence. No hardware-physical gate added.
- Integrated preview contract run 47015560292 (source 3dd8ed38): 6/6 Vault native, 6/6 module native, server inventory, notification policy + desktop tests, actual OCI arbitrary-UID smoke and RC policy test all PASS. The OpenShift runtime correction creates service-owned 0700 private directory beneath emptyDir, 0600 copies and no security relaxation; actual OpenShift SCC/OKD cluster remains unqualified. Overall integrated contract FAIL on RustSec, not a release. Subsequent policy and manual changes require exact-source integrated gate.
- Security issue #58 remains open. Last confirmed scanner 47001503046: no history secret findings, Python/static and public confidentiality pass, Rust scan fails (9 component advisory/warning entries, no waivers). New draft #71 migrates native CA loading to maintained 0.8.5, explicit Ring, no embedded-store fallback or verification bypass; dedicated actual HTTPS trust/hostname negative fixture and lockfile graph check. First run 47016196902 correctly found cluster_resources direct AgentBuilder; fixed 15bb1da6 and rerun. Candidate locks must be reviewed/committed before locked full CI. RSA, chrono, desktop maintenance findings still require remediation.
- Certified baseline remains 19/36 bounded READY (52.8%), 15 Preview/2 Planned, candidate 20/36 HDFS (55.6%). No new readiness claim or tag. No signing waiver, no merge to main. Complete durable distributed placement/consensus, live shard repair/reshard, detachable namespace dump, native removable-device provisioning, signed module execution/sandbox/installation and remaining provider scopes before claiming full readiness.

### r247 — PR consolidation, current manuals and SAN provider candidates (2026-12-03)
- 39 open PRs at start. Closed 23 superseded PRs with explicit evidence: #20, #22, #28–#35, #46–#55 by complete ancestry; #37, #40, #42 after source/workflow comparison. No branch deleted. 17 open after new #72; #57 remains sole integration into main. Divergent #10–#14, #21, #36, #38, #39, #41, #43–#45, #56 remain for audit; #43 SSH/SFTP and #45 product-specific cloud DAV contain useful non-integrated source.
- Manuals including eight illustrated Vault chapters are on main, latest source 22dc679642d8a7cb59f8b05d27faea3adee16f07, CI 47018503988 PASS including both publication steps; receipt/checksums match development. Main history integrated into development by 47019680343 PASS, candidate d4f734d96e6edcff1c069a5fd7c23c93d35ecdcd; #57 mergeable, remains draft. No main code merge, no new release.
- #71 strict maintained native CA: 47018428920 six successful jobs (Linux/Windows both architectures, macOS Intel, and private CA/negative verification + core/server/desktop checks); macOS ARM in progress at inspection. Windows Unix-only live DB fixture corrected with cfg(unix), preserving secure Unix permissions. Merge after exact complete native gate and reconcile current base; four remaining distinct dependency findings need remediation. Full candidate 47016628571 failed mandatory Rust audit; no waiver.
- #72 consolidates FC read-only single-path preview and bounded NVMe/TCP READY candidate (B-In only; remote write remains Planned), bandwidth limit for FC, encrypted typed offline recovery, synthetic FC sysfs negative tests + real age restore PASS, actual NVMe/TCP lab PASS. Initial catalog CI failed on explicit old role/count assertions; corrected at 18756382a373b1b9488fe9176714887b569fadf8. Retest 47019879066 and Rust focused 47019879096 in progress; no READY promotion pending tests. Candidate would be 21 READY /15 Preview /0 entirely Planned; individual Planned operations remain. Last qualified baseline 19/36 (52.8%). Manuals IT/EN source updated; new SAN material not yet published. See #72 docs/RC_CONSOLIDATION_R247.md. Continue completing all providers and distributed Vault/reshard/removable and dynamic signed execution, full OKD software, security, exact-source packages; do not make physical hardware tests mandatory.

### r248 — FC B-In/B-Out and standalone LVM local/clustered (2026-12-03)
- #71 merged after exact native trust CI 47018428920 PASS (all six architectures/OS targets plus CA verification), merge 18a0643b61147c8317a5d8979ca16e571133e014. New weekly security scan 47021310164 FAIL: six entries across four distinct dependencies (chrono in all three components, rsa in server via openidconnect, paste via metal and ttf-parser via owned_ttf_parser in desktop). Native PEM warning removed. No waiver. Integrated RC 47021310308 remains failed on mandatory dependency audit; no release.
- #72 expanded, latest candidate 753ff737916e97381c59eebac949b62613533c3d, exact CI 47022831786 queued at checkpoint. Dedicated Linux FC raw B-In, encrypted archive B-Out/R-In (direct mounted ext4/XFS and FC-backed LVM), standalone administrative LVM provider (catalog 37 IDs; 35 B-In, 28 B-Out). LVM pinned VG/LV UUID/device mapper/RO snapshot/type/origin/bytes/digest; optional all FC backing leaves. Local/cluster-local, DLM/sanlock shared-exclusive/HA-exclusive, cluster-shared with exclusive raw snapshot and guarded GFS2 lock_dlm B-Out/R-In only when DLM lock, quorum, configured STONITH and pinned mount evidence agree. No automatic fencing; real multi-node cluster/failover still unqualified. Local raw R-Out creates new mbrestore_ LV in pinned VG, explicit confirmation, exact extent alignment, transaction tag, O_EXCL, store GC lock, verified chunk streaming/readback, optional pinned FC PV allocation. No raw FC direct or clustered raw provisioning, no multipath/OCFS2/clvmd, no generic dispatch qualification. No existing target write.
- Prior focused FC/NVMe gate 47019879066 PASS before expansion; first expanded 47021167438 FC/catalog and NVMe PASS, LVM unit tests/compilation PASS but genuine local LVM2 live fixture FAIL on classic COW segment classifier; corrected using snapshot LV type and origin (1821d37b), later added local new-LV and GFS2 guard, exact full retest queued. Do not mark new paths READY or merge #72 until successful relevant tests. Candidate 21/37 bounded READY (56.8%), 16 Preview, no entirely Planned providers, individual planned roles remain; last qualified 19/36. Gate requires san_volume_contract, separate NVMe lab reused by RC. Current full RC/production not reached.
- Added bilingual illustrated handbook chapters and docs/FC_LVM_OPERATIONS_IT_EN.md with public diagrams, configuration examples and boundaries on #72. Latest changes not yet published on main; default earlier manuals remain available. No private information in public docs. Continue remaining provider roles, recovery of historical SSH/DAV/GitHub branches, clustered Vault, detachable export, signed runtime, actual OKD, security fixes. All physical hardware tests optional; exact simulator/software acceptance mandatory.

### r249 — consolidated provider completion (2026-12-03)
- #73 reverse-sync merged development into #72 (5e058a7467313f7d9964d081a526523ce26c786f), retaining qualified TLS source/locks and SAN implementation. No main code merge. #72 remains consolidated draft; historical #43/#44/#45 retained until their recovered code is verified and integrated.
- Prior exact SAN 47022831786: all 3 jobs PASS, including genuine local LVM2 snapshot, age import, new raw LV byte recovery, ext4 encrypted B-Out/R-In and rejection cases. The new NVMe/TCP three-namespace lab 47031501021 PASS, proving actual read-only input, new offline image, separate blank namespace raw restore and ext4 B-Out/R-In, denial of nonblank target and unmounted fallback. FC now includes explicit external blank LUN raw R-Out preview, O_EXCL, complete zero scan before write, store GC lock, pinned kernel identity, independent streamed readback and transfer limits; no genuine FC fabric/multipath/array provisioning or clustered failover claim. The shared raw writer is exercised with actual NVMe block I/O; FC synthetic topology/age raw stream tests require final exact gate.
- Restored #43 SSH/SFTP B-Out/R-In (strict host keys, no global config, no agent forwarding, unique remote directory, ciphertext only, independent readback, bandwidth cap, Unix child file size bound, no overwrite) and #45 product-specific ownCloud/Nextcloud HTTPS (same origin status+DAV, maintained TLS, conditional creation and readback, rate limits). SSH real shell and ForceCommand internal-sftp-only suite 47031832010 PASS including wrong host key, duplicate denial, wrong age key, tampered archive. Actual vendor DAV CI 47031837511 still running at checkpoint. SFTP-only execution currently Unix, no remote plaintext R-Out.
- Restored #44 single authorized GitHub repo B-In, mirror+LFS fetch command, separately versioned encrypted metadata, preflight requested repo prefix, staged Git fsck before fresh destination publication. Genuine public octocat/Hello-World repo CI 47030650690 PASS including wrong repo/key and duplicate restore; consolidated previous source GitHub 47031625680 PASS. Does not certify nonempty LFS, private organization scopes, full metadata/Actions, remote repo creation or complete transfer throttling. Local private git staging required.
- Current compiled catalog candidate: 37 providers, 23 bounded READY (62.16%), 14 Preview, 0 entirely Planned; new ready IDs GitHub (bounded B-In) and local LVM (four bounded roles); NVMe/TCP upgraded to four bounded roles. FC all Preview, SSH B-In READY, new B-Out/R-In Preview pending final exact-source policy, no generic dispatch grant. Last fully qualified baseline 19/36 (52.8%). Mandatory scoped readiness now includes real GitHub/SSH/DAV labs; SAN acceptance in RC and production gate. Old catalog NVMe R-In assertion failed (222 pass, one fail) and was fixed 738eef63, then revised for real four-role NVMe evidence. Reusable workflow concurrency isolated from standalone branch triggers. Exact consolidated source e227d592c58847f8ea2a50e55d3acca1509f0f41 CI 47032036044 running at checkpoint: six native hosts, desktop catalog test, FC/LVM/NVMe/SSH/ownCloud/Nextcloud/GitHub. Prior consolidated 47031625680 had desktop, LVM, NVMe, GitHub PASS; older role regression failed, SSH/DAV cancelled by overlapping concurrency, not treated as failures in providers or evidence of readiness. Do not merge #72 until successful relevant exact-source checks.
- Updated bilingual illustrated manual chapters for SAN and GitHub/SSH/vendor DAV; preview publication CI 47032029301 active, no new default PDFs claimed on main. Existing main publications remain. Public FC/LVM operations document updated with explicit blank target contract.
- Overall RC still blocked by remaining six dependency audit entries across chrono, rsa, paste, ttf-parser (47021310164); no waiver. Other incomplete provider roles, clustered LVM lab/cluster raw recovery, distributed Vault, detachable export, signed module execution and OKD cluster require work. Physical hardware tests optional; real software/emulators acceptable, do not claim readiness without evidence.

#### r249 final scoped candidate update
Both genuine vendor HTTPS application labs completed successfully (ownCloud and Nextcloud 2/2, 47031837511); SSH/SFTP 47031832010 also PASS. Candidate role matrix now 25/37 bounded READY (67.57%), 12 Preview, no wholly Planned providers: ownCloud/Nextcloud B-Out/R-In scoped READY, B-In Preview/R-Out Planned; SSH B-In/B-Out/R-In scoped READY/R-Out Planned; NVMe/TCP and local LVM all four bounded roles. These are candidate declarations from successful separate labs, not a fully qualified release. Exact combined gate 47032384250 on 55c8d38622bd2a453f00bdee87648334ce1ba626 pending; earlier 47032036044 native filter also selected two media_plugins tests and lacked age binaries. Corrected by building pinned age and age-keygen v1.3.2 on all six native hosts, not skipping tests. Manual preview 47032288499 running. No merge to main, no RC tag, #72 remains draft; require complete combined checks and security remediation. Prior historical count 23/37 superseded by this candidate. Historical PR closure only after merge. 

### r250 additional provider checkpoint (2026-12-03)
- r249 exact consolidated provider gate 47032384250: 15/15 jobs PASS, including six native targets, desktop, actual vendor labs and SAN. #72 merged into integration at 4f234a43c3a54d2ba659b195476a41f65bce211c. Historical #43/#44/#45 closed as superseded. Default manuals published to main, source 4f234a43..., workflow 47057929110 verified PASS; not a stable release.
- #74 adds pinned mounted iSCSI ciphertext B-Out/R-In, actual separate TGT archive LUN lab with raw source/new-target recovery. Initial lab 47058274470 succeeded in data paths and duplicate denial but failed reading root-only negative fixture; fixed with sudo jq. Consolidated 47059149235 actual iSCSI job PASS; catalog cancelled by newer source, aggregate NOT passed. Four iSCSI roles now scoped READY candidate; no multipath/CHAP/fencing/remote-array provisioning claim.
- Dropbox owner-only pinned revision receipt (id, rev, bytes, SHA256, Dropbox content hash); revision download, bounded ciphertext verification and age recovery into fresh directory. Local negative/positive fixture test pending current gate, no real Dropbox account qualification. Official Dropbox revision-in-path semantics checked. No credentials or external user files used.
- Reconcile CephFS mounted B-Out/R-In and S3 Object Lock archive B-Out/R-In against genuine 3-OSD Rook/Ceph RGW and MinIO proof 47021310308. These are bounded candidate declarations; no unlocked S3 buckets, generic metadata fidelity, or plaintext remote S3 write. AFS actual cell 43747477666 KDC/VLDB/volserver FULL+incremental/new volume PASS; unchanged source and fixture git blobs 2df693ce5b6dac442f836abbf0f87b4bffbd1fd9 and 98cbdd9d0b2dc27912a18a759dd003e65de0c707 are enforced by readiness CI. AFS B-In/R-Out candidate, B-Out/R-In Preview.
- Catalog r250: 26/37 providers with at least one bounded READY role (70.27%); 11 Preview-only; 74 READY/34 Preview/18 Planned/22 Unsupported roles across 148 slots, or 74/126 applicable roles (58.73%). r249 integrated scoped gate: 25/37 (67.57%); not full RC. Latest exact-source candidate gate 47059549564 on 410bbf0b00e9ec671ff24dde28ee6edd1c26fa02 active; final handoff-only additions follow. No merge #74 yet. PVE/PBS/ovirt genuine VM/CT guest acceptance, FC physical/simulated fabric beyond synthetic topology, clustered LVM, cloud OAuth live account, full metadata and other roles still outstanding. PVE/PBS existing guarded direct restore code already integrated; do not claim new live tests.
- Integrated RC gate 47057929247 remains blocked: mandatory security job 144085889029 confirms six findings across chrono, rsa, paste, ttf-parser. No waiver. New public manuals source chapters and docs/PROVIDER_OPERATIONS_R250_IT_EN.md updated, not published for r250. Exact data-path gate and full production security still required.

### r251 checkpoint — RBD, Kubernetes and PBS archive paths (2026-12-03)
- r250 exact additional provider gate 47059549564: 3/3 PASS; #74 merged into integration at 4139c74b9eb0123da1b1fde3c3e143d8987453a8. Default manual/brochure publication to main from that source PASS 47061210321. Integrated 26/37 scoped READY, 74/126 applicable roles. Overall integrated RC 47061210705 mandatory security scan failed; no waiver, stable release or main code merge.
- #75 feature/rc-provider-r251: dedicated RBD encrypted archive image B-Out/R-In, new image only, exact FSID/image ID, bounded stream, independent readback/hash/age, no raw guest disk mapping. Genuine Rook Ceph 47061524640 PASS, marker explicitly verified, wrong confirmation/key, changed image ID and duplicate denial. RBD four bounded roles candidate; excludes arbitrary existing image overwrite, guest consistency, CBT/diff and namespaces.
- Kubernetes native create-only internal ClusterIP Services to a different namespace. Encrypted typed manifest, sanitized spec, separate RBAC principal, server dry-run before mutations, no overwrite/force/cleanup. Genuine kind HTTPS 47063013693 PASS including read-only principal denied, cross-namespace permission denial and duplicate unchanged UID. Candidate B-In/R-Out scoped to Service only. Other resource types, PVC data, workload restore and real OKD/OpenShift still unqualified. First lab failed on missing fully qualified CLI module; next failed on incorrect --config instead of --profile-json; both fixed.
- PBS new encrypted image archive B-Out/R-In with separate writer/recovery principals and owner-only profiles, unique host group, pinned TLS fingerprint and snapshot, official-client rate and independent bounded SHA256+age readback. Corrected source VM image restore to use official archive name without .fidx suffix. Preview only. Initial PBS 47062518643 returned success after package install without running heredoc (docker exec lacked -i), NOT field evidence; fixed 35f9ea82 and require final marker. Genuine retry 47062910864 failed during daemon startup; fdb26618 adds runtime directory owner/mode, tmpfiles, safe pre-credential startup diagnostics. No live PBS qualification or VM/CT guest certification claimed. Corrected lab still active.
- Candidate 27/37 bounded READY (72.97%), 10 Preview-only, 78 READY/35 Preview/15 Planned/20 Unsupported roles, 78/128 applicable (60.94%). Earlier 74/126 baseline preserved; RBD B-Out/R-In now applicable, Kubernetes Service B-In/R-Out newly bounded READY. Exact final consolidated gate on eb1a492a6cae3fb77bdb68fcd9106ff489fea378 pending; includes real Ceph, PBS, kind, compiled catalog and desktop matrix. Prior 47062797911 catalog job PASS before promotion, other jobs not a full acceptance. Do not merge #75 until genuine checks passed. Scope-specific readiness never grants generic dispatcher.
- Updated bilingual manual source chapters; r250 default PDFs on main verified. No r251 PDF publication yet. Current remaining work: PVE/PBS/ovirt VM/CT, FC fabric and clustered LVM, cloud OAuth, metadata and incomplete roles, Vault distribution and signed runtime, actual OKD, mandatory RustSec findings chrono/rsa/paste/ttf-parser. Physical hardware tests optional, software/emulator proof required. Always report full 37-provider role matrix and overall infrastructure/RC status, not just provider count.
